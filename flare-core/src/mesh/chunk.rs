//! Cuts a frame into pieces that fit into one Bluetooth write, and joins them.
//!
//! ```text
//! first piece:  flags(1) | frame length(4) | data
//! other pieces: flags(1) | data
//! ```
//! `flags`: bit 7 = first piece, bits 0-6 = piece counter.
//! A link delivers pieces in order. If a piece is lost, the counter or the
//! length does not match and the whole frame is dropped. The next "have" list
//! repairs the loss.

const FIRST: u8 = 0x80;
const COUNTER: u8 = 0x7F;
const FIRST_HEADER: usize = 1 + 4;
const HEADER: usize = 1;
/// Smallest piece that can carry data.
pub const MIN_MTU: usize = FIRST_HEADER + 1;

/// A frame on its way out.
pub struct Outgoing {
    frame: Vec<u8>,
    position: usize,
    counter: u8,
}

impl Outgoing {
    pub fn new(frame: Vec<u8>) -> Self {
        Outgoing {
            frame,
            position: 0,
            counter: 0,
        }
    }

    pub fn is_done(&self) -> bool {
        self.position == self.frame.len()
    }

    pub fn next(&mut self, mtu: usize) -> Vec<u8> {
        let mtu = mtu.max(MIN_MTU);
        let mut piece = Vec::with_capacity(mtu);
        if self.position == 0 {
            piece.push(FIRST);
            piece.extend_from_slice(&(self.frame.len() as u32).to_be_bytes());
        } else {
            self.counter = (self.counter + 1) & COUNTER;
            piece.push(self.counter);
        }
        let end = self.frame.len().min(self.position + mtu - piece.len());
        piece.extend_from_slice(&self.frame[self.position..end]);
        self.position = end;
        piece
    }
}

/// Joins the pieces of one link. Holds at most one unfinished frame.
#[derive(Default)]
pub struct Incoming {
    frame: Vec<u8>,
    expected: usize,
    counter: u8,
}

impl Incoming {
    /// Returns the frame when its last piece arrives.
    pub fn add(&mut self, piece: &[u8], max_frame: usize) -> Option<Vec<u8>> {
        let flags = *piece.first()?;
        if flags & FIRST != 0 {
            self.reset();
            let length: [u8; 4] = piece.get(HEADER..FIRST_HEADER)?.try_into().ok()?;
            let expected = u32::from_be_bytes(length) as usize;
            if expected == 0 || expected > max_frame {
                return None;
            }
            // Memory is used only for data that really arrived.
            self.expected = expected;
            self.frame.extend_from_slice(&piece[FIRST_HEADER..]);
        } else {
            if self.expected == 0 || flags != (self.counter + 1) & COUNTER {
                self.reset();
                return None;
            }
            self.counter = flags;
            self.frame.extend_from_slice(&piece[HEADER..]);
        }
        if self.frame.len() > self.expected {
            self.reset();
            return None;
        }
        if self.frame.len() < self.expected {
            return None;
        }
        self.expected = 0;
        self.counter = 0;
        Some(std::mem::take(&mut self.frame))
    }

    fn reset(&mut self) {
        *self = Incoming::default();
    }
}
