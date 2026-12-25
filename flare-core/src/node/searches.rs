//! Finding people with a shared phrase or two phone numbers.

use super::{Event, Node};
use crate::config::MILLIS_PER_SECOND;
use crate::crypto::identity::{from_hex, to_hex};
use crate::crypto::seal::open_public;
use crate::error::{CoreError, Result};
use crate::protocol::content::{decode, encode, new_id, Public, Token};
use crate::protocol::search::{Announcement, Reply, Search, SearchId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchInfo {
    pub id: String,
    pub label: String,
    pub expires_at_ms: u64,
}

impl Node {
    pub fn search_phrase(&mut self, phrase: &str) -> Result<SearchInfo> {
        let search = Search::by_phrase(phrase, self.config.min_phrase_chars, self.search_end())?;
        self.start_search(search)
    }

    pub fn search_phone(&mut self, mine: &str, theirs: &str) -> Result<SearchInfo> {
        let search = Search::by_phone(mine, theirs, self.config.phone_digits, self.search_end())?;
        self.start_search(search)
    }

    fn search_end(&self) -> u64 {
        self.now() + self.config.packet_ttl_secs * MILLIS_PER_SECOND
    }

    fn start_search(&mut self, search: Search) -> Result<SearchInfo> {
        if self.searches.borrow().len() >= self.config.max_active_searches {
            return Err(CoreError::Rejected("too many searches are running"));
        }
        let info = describe(&search);
        self.atomic(|| {
            self.db.save_search(&search.id, &encode(&search)?)?;
            self.queue_public(&search.id, &encode(&Public::Search(search.announce()))?)?;
            self.searches.borrow_mut().push(search);
            // The other person may have started first. Their announcement came
            // before this search and does not come again.
            for announcement in self.carried_announcements() {
                self.on_announcement(&announcement)?;
            }
            Ok(())
        })?;
        self.flush()?;
        Ok(info)
    }

    fn carried_announcements(&self) -> Vec<Announcement> {
        let packets = self.relay.list();
        let packets = packets.iter().filter_map(|id| self.relay.get(id));
        packets
            .filter_map(|packet| match decode(&open_public(&packet)?).ok()? {
                Public::Search(announcement) => Some(announcement),
                _ => None,
            })
            .collect()
    }

    pub fn searches(&self) -> Vec<SearchInfo> {
        self.searches.borrow().iter().map(describe).collect()
    }

    pub fn cancel_search(&mut self, id: &str) -> Result<()> {
        let id: SearchId = from_hex(id)?;
        self.atomic(|| self.remove_search(&id))?;
        self.flush()
    }

    fn remove_search(&self, id: &SearchId) -> Result<()> {
        self.searches.borrow_mut().retain(|search| search.id != *id);
        self.retire(self.db.delete_search(id)?);
        Ok(())
    }

    /// Ends a search, with the person that was found if there is one.
    pub(super) fn finish_search(&self, id: &SearchId, found: Option<&str>) -> Result<()> {
        self.remove_search(id)?;
        let search_id = to_hex(id);
        self.event(match found {
            Some(contact) => Event::SearchMatched {
                search_id,
                contact_id: contact.to_string(),
            },
            None => Event::SearchEnded { search_id },
        });
        Ok(())
    }

    pub(super) fn end_old_searches(&self, now: u64) -> Result<()> {
        for search in self.running() {
            if search.expires_at_ms <= now {
                self.finish_search(&search.id, None)?;
            }
        }
        Ok(())
    }

    pub(super) fn search_with_token(&self, token: &Token) -> Option<SearchId> {
        let searches = self.searches.borrow();
        let search = searches.iter().find(|search| search.token == *token)?;
        Some(search.id)
    }

    fn running(&self) -> Vec<Search> {
        self.searches.borrow().clone()
    }

    fn save(&self, changed: Search) -> Result<()> {
        self.db.save_search(&changed.id, &encode(&changed)?)?;
        for search in self.searches.borrow_mut().iter_mut() {
            if search.id == changed.id {
                *search = changed;
                break;
            }
        }
        Ok(())
    }

    pub(super) fn on_announcement(&self, theirs: &Announcement) -> Result<()> {
        let running = self.running();
        if running.iter().any(|search| search.id == theirs.id) {
            return Ok(());
        }
        for mut search in running {
            if !search.should_answer(theirs) {
                continue;
            }
            if !search.use_attempt(self.config.max_search_attempts) {
                self.finish_search(&search.id, None)?;
                continue;
            }
            let invite = self.invite_with(search.token)?;
            let reply = search.answer(theirs, &invite)?;
            self.queue_public(&new_id(), &encode(&Public::SearchReply(reply))?)?;
            self.save(search)?;
        }
        Ok(())
    }

    pub(super) fn on_search_reply(&self, reply: &Reply) -> Result<()> {
        let Some(mut search) = self.running().into_iter().find(|s| s.id == reply.to) else {
            return Ok(());
        };
        if !search.use_attempt(self.config.max_search_attempts) {
            return self.finish_search(&search.id, None);
        }
        let Some(invite) = search.open(reply) else {
            return self.save(search);
        };
        // Never "verified": a match proves the phrase, not the person.
        let contact = self.add_invited(&invite, false)?;
        self.finish_search(&search.id, Some(&contact))
    }
}

fn describe(search: &Search) -> SearchInfo {
    SearchInfo {
        id: to_hex(&search.id),
        label: search.label.clone(),
        expires_at_ms: search.expires_at_ms,
    }
}
