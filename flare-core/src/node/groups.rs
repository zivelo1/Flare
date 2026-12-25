//! Groups. The person who creates a group decides who is in it.
//!
//! A group message is encrypted for each member separately, with the same
//! sessions as direct messages. So groups have the same protection, and one
//! stolen key opens nothing for the others. The price is one packet per member,
//! which is why groups are small.

use super::incoming::{Outcome, Received};
use super::messages::Send;
use super::{received_id, Event, Node};
use crate::crypto::identity::{device_id, from_hex, parse_key, to_hex};
use crate::crypto::random;
use crate::error::{CoreError, Result};
use crate::protocol::content::{clean_name, new_id, Body, GroupId, GroupMember, GroupState};
use crate::storage::database::{Contact, Group, Relationship};

#[derive(Debug, Clone)]
pub struct GroupInfo {
    pub id: String,
    pub name: String,
    pub i_am_admin: bool,
    pub active: bool,
    /// (ID, name), yourself included.
    pub members: Vec<(String, String)>,
}

impl Node {
    pub fn create_group(&mut self, name: &str, members: &[String]) -> Result<GroupInfo> {
        let name = clean_name(name);
        if name.is_empty() {
            return Err(CoreError::Rejected("the group needs a name"));
        }
        let group = Group {
            id: to_hex(&random::<16>()),
            name,
            admin_id: self.my_id.clone(),
            revision: 1,
            active: true,
            created_at: self.now(),
        };
        self.atomic(|| {
            let mut list = vec![(self.my_id.clone(), self.name()?)];
            for id in members {
                list.push(self.member_entry(id)?);
            }
            self.save_and_send(&group, list, &[])
        })?;
        self.flush()?;
        self.group(&group.id)
    }

    pub fn add_group_member(&mut self, group_id: &str, contact_id: &str) -> Result<()> {
        self.change_group(group_id, |members| {
            if members.iter().any(|(id, _)| id == contact_id) {
                return Err(CoreError::Rejected("this person is already in the group"));
            }
            members.push(self.member_entry(contact_id)?);
            Ok(vec![])
        })?;
        self.flush()
    }

    pub fn remove_group_member(&mut self, group_id: &str, member_id: &str) -> Result<()> {
        if member_id == self.my_id {
            return Err(CoreError::Rejected("use \"leave group\" for yourself"));
        }
        self.change_group(group_id, |members| {
            members.retain(|(id, _)| id != member_id);
            Ok(vec![member_id.to_string()])
        })?;
        self.flush()
    }

    /// Leaves a group. If you created it, the group ends for everybody.
    pub fn leave_group(&mut self, group_id: &str) -> Result<()> {
        self.atomic(|| {
            let mut group = self.active_group(group_id)?;
            let others = self.others(group_id)?;
            group.active = false;
            if group.admin_id == self.my_id {
                group.revision += 1;
                self.save_and_send(&group, vec![], &others)
            } else {
                self.db.save_group(&group, &[])?;
                let leave = Body::GroupLeave {
                    group: from_hex(group_id)?,
                };
                for member in others {
                    // The creator must know it: they tell all the others.
                    if member == group.admin_id || self.contact(&member)?.has_session {
                        self.queue_for_group(&member, group_id, &leave)?;
                        self.open_session(&member)?;
                    }
                }
                Ok(())
            }
        })?;
        self.flush()
    }

    /// Deletes a group that you already left, with its messages.
    pub fn delete_group(&mut self, group_id: &str) -> Result<()> {
        let group = self
            .db
            .group(group_id)?
            .ok_or(CoreError::Rejected("this group does not exist"))?;
        if group.active {
            return Err(CoreError::Rejected("leave the group first"));
        }
        self.atomic(|| {
            self.retire(self.db.delete_group(group_id)?);
            Ok(())
        })?;
        self.flush()
    }

    pub fn groups(&self) -> Result<Vec<GroupInfo>> {
        self.db
            .groups()?
            .into_iter()
            .map(|group| self.describe(group))
            .collect()
    }

    pub fn group(&self, id: &str) -> Result<GroupInfo> {
        let group = self
            .db
            .group(id)?
            .ok_or(CoreError::Rejected("this group does not exist"))?;
        self.describe(group)
    }

    fn describe(&self, group: Group) -> Result<GroupInfo> {
        let mut members = self.db.group_members(&group.id)?;
        for (id, name) in &mut members {
            if let Some(contact) = self.db.contact(id)? {
                *name = contact.name().to_string();
            }
        }
        Ok(GroupInfo {
            i_am_admin: group.admin_id == self.my_id,
            id: group.id,
            name: group.name,
            active: group.active,
            members,
        })
    }

    fn active_group(&self, id: &str) -> Result<Group> {
        self.db
            .group(id)?
            .filter(|group| group.active)
            .ok_or(CoreError::Rejected("this group is not active"))
    }

    fn others(&self, group_id: &str) -> Result<Vec<String>> {
        let mut members: Vec<String> = self
            .db
            .group_members(group_id)?
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        members.retain(|id| *id != self.my_id);
        Ok(members)
    }

    fn member_entry(&self, id: &str) -> Result<(String, String)> {
        let contact = self.contact(id)?;
        if contact.relationship != Relationship::Contact {
            return Err(CoreError::Rejected("only contacts can join a group"));
        }
        // The profile name. Your private name for a person stays private.
        Ok((contact.id, contact.profile_name))
    }

    /// Changes the member list. `change` returns the people who were removed.
    fn change_group(
        &self,
        id: &str,
        change: impl FnOnce(&mut Vec<(String, String)>) -> Result<Vec<String>>,
    ) -> Result<()> {
        self.atomic(|| {
            let mut group = self.active_group(id)?;
            if group.admin_id != self.my_id {
                return Err(CoreError::Rejected("only the group's creator can do this"));
            }
            let mut members = self.db.group_members(id)?;
            let removed = change(&mut members)?;
            group.revision += 1;
            self.save_and_send(&group, members, &removed)
        })
    }

    fn save_and_send(
        &self,
        group: &Group,
        members: Vec<(String, String)>,
        removed: &[String],
    ) -> Result<()> {
        if members.len() > self.config.max_group_members {
            return Err(CoreError::Rejected("the group is too large"));
        }
        self.db.save_group(group, &members)?;
        if group.active {
            self.retire(self.db.drop_former_receivers(&group.id)?);
        }
        for id in removed {
            if self.contact(id)?.has_session {
                self.send_state(group, vec![], id)?;
            }
        }
        for (id, _) in members.iter().filter(|(id, _)| *id != self.my_id) {
            self.send_state(group, members.clone(), id)?;
            self.open_session(id)?;
        }
        self.event(Event::GroupChanged {
            group_id: group.id.clone(),
        });
        Ok(())
    }

    /// An empty member list tells the receiver: you are out.
    fn send_state(&self, group: &Group, members: Vec<(String, String)>, to: &str) -> Result<()> {
        let members = members
            .into_iter()
            .map(|(id, name)| {
                let identity_key = if id == self.my_id {
                    self.me.identity_key().serialize().to_vec()
                } else {
                    self.contact(&id)?.identity_key
                };
                Ok(GroupMember { identity_key, name })
            })
            .collect::<Result<_>>()?;
        let state = GroupState {
            id: from_hex(&group.id)?,
            name: group.name.clone(),
            revision: group.revision,
            members,
        };
        self.queue_for_group(to, &group.id, &Body::Group(state))
    }

    /// Only the newest news about a group is worth sending.
    fn queue_for_group(&self, to: &str, group_id: &str, body: &Body) -> Result<()> {
        self.retire(self.db.clear_outbox_about(to, group_id)?);
        self.queue(to, new_id(), body, Send::UntilConfirmed, Some(group_id))
    }

    /// For a new session: the other phone may have missed the member lists.
    pub(super) fn send_my_groups_to(&self, contact_id: &str) -> Result<()> {
        for group in self.db.groups()? {
            let members = self.db.group_members(&group.id)?;
            let is_member = members.iter().any(|(id, _)| id == contact_id);
            if group.active && group.admin_id == self.my_id && is_member {
                self.send_state(&group, members, contact_id)?;
            }
        }
        Ok(())
    }

    /// A member list that did not arrive in time is sent again for as long as
    /// the person is in the group. Without it, they never see its messages.
    pub(super) fn renew_state(&self, member: &str, group_id: &str) -> Result<()> {
        let Some(group) = self.db.group(group_id)? else {
            return Ok(());
        };
        let is_mine = group.active && group.admin_id == self.my_id;
        if is_mine && self.is_member(group_id, member)? {
            self.send_state(&group, self.db.group_members(group_id)?, member)?;
            self.open_session(member)?;
        }
        Ok(())
    }

    pub(super) fn on_group_state(&self, sender: &Contact, state: GroupState) -> Result<()> {
        let id = to_hex(&state.id);
        let known = self.db.group(&id)?;
        let allowed = match &known {
            Some(group) => group.admin_id == sender.id && state.revision > group.revision,
            // Only a contact can put you into a new group.
            None => sender.relationship == Relationship::Contact && !state.members.is_empty(),
        };
        if !allowed || state.members.len() > self.config.max_group_members {
            // Confirmed but not used, for example an old state that came late.
            return Ok(());
        }

        let mut members = Vec::with_capacity(state.members.len());
        for member in &state.members {
            let key = parse_key(&member.identity_key)?;
            members.push((device_id(&key), clean_name(&member.name), key));
        }
        let has = |wanted: &str| members.iter().any(|(id, _, _)| id == wanted);
        let active = has(&self.my_id);
        if active && !has(&sender.id) {
            return Err(CoreError::InvalidData("a group without its creator"));
        }
        let list: Vec<(String, String)> = members
            .iter()
            .map(|(id, name, _)| (id.clone(), name.clone()))
            .collect();
        self.db.save_group(
            &Group {
                id: id.clone(),
                name: clean_name(&state.name),
                admin_id: sender.id.clone(),
                revision: state.revision,
                active,
                created_at: known.map_or_else(|| self.now(), |group| group.created_at),
            },
            &list,
        )?;
        if active {
            self.retire(self.db.drop_former_receivers(&id)?);
            for (member, name, key) in &members {
                self.meet_member(member, name, key)?;
            }
            self.release_held(&id)?;
        }
        self.event(Event::GroupChanged { group_id: id });
        Ok(())
    }

    fn meet_member(
        &self,
        id: &str,
        name: &str,
        key: &libsignal_protocol::IdentityKey,
    ) -> Result<()> {
        if id == self.my_id {
            return Ok(());
        }
        match self.db.contact(id)? {
            None => {
                self.new_contact(key, name, Relationship::GroupPeer)?;
            }
            // This member's hello came before the member list.
            Some(mut contact) if contact.waiting_hello.is_some() => {
                contact.relationship = Relationship::GroupPeer;
                self.db.update_contact(&contact)?;
                self.open_session(id)?;
            }
            Some(_) => {}
        }
        Ok(())
    }

    fn release_held(&self, group_id: &str) -> Result<()> {
        for (sender, stored) in self.db.take_held(group_id)? {
            let contact = self.contact(&sender)?;
            let message = Node::unhold(&stored)?;
            let id = message.id;
            let outcome = self.on_group_chat(&contact, &from_hex(group_id)?, message)?;
            if outcome == Outcome::Confirm {
                self.db
                    .first_time_seen(&received_id(&sender, &id), true, self.now())?;
                self.confirm(&sender, &id)?;
            }
        }
        Ok(())
    }

    pub(super) fn on_group_chat(
        &self,
        contact: &Contact,
        group: &GroupId,
        message: Received,
    ) -> Result<Outcome> {
        let id = to_hex(group);
        let known = self.db.group(&id)?;
        if known.as_ref().is_some_and(|group| !group.active) {
            // The sender does not know yet that you are out.
            if !self.db.has_outbox_about(&contact.id, &id)? {
                self.queue_for_group(&contact.id, &id, &Body::GroupLeave { group: *group })?;
            }
            return Ok(Outcome::NotShown);
        }
        if self.is_member(&id, &contact.id)? {
            self.store_received(&id, contact, message)?;
            return Ok(Outcome::Confirm);
        }
        match known {
            // The sender does not know yet that they are out.
            Some(group) if group.admin_id == self.my_id => {
                if !self.db.has_outbox_about(&contact.id, &id)? {
                    self.send_state(&group, vec![], &contact.id)?;
                }
            }
            // The message was faster than the member list.
            _ => self.hold(&contact.id, group, &message)?,
        }
        Ok(Outcome::NotShown)
    }

    fn is_member(&self, group_id: &str, id: &str) -> Result<bool> {
        let members = self.db.group_members(group_id)?;
        Ok(members.iter().any(|(member, _)| member == id))
    }

    pub(super) fn on_group_leave(&self, member: &str, group: &GroupId) -> Result<()> {
        let id = to_hex(group);
        let Some(mut group) = self.db.group(&id)?.filter(|group| group.active) else {
            return Ok(());
        };
        if !self.is_member(&id, member)? {
            return Ok(());
        }
        if group.admin_id == self.my_id {
            let mut members = self.db.group_members(&id)?;
            members.retain(|(known, _)| known != member);
            group.revision += 1;
            // Also to the person who left. An older list of ours can arrive
            // after they left, and would bring the group back on their phone.
            return self.save_and_send(&group, members, &[member.to_string()]);
        }
        self.db.remove_group_member(&id, member)?;
        self.retire(self.db.drop_former_receivers(&id)?);
        self.event(Event::GroupChanged { group_id: id });
        Ok(())
    }
}
