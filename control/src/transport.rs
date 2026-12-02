//! Where bytes come from and go to. Two small traits, so that the rest of
//! the crate (and its tests) never names a MIDI library; and the bounded
//! queue that takes messages off a MIDI callback thread.
//!
//! No backend is here: the studio opens the device itself, through
//! `midir` (the ALSA sequencer on Linux), and does not use these traits
//! yet.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    /// The device is not there (any more). Not fatal: the application runs
    /// on without its surface and tries again.
    Disconnected,
    Other(String),
}

/// Something that takes whole MIDI messages.
pub trait MidiOutput {
    fn send(&mut self, bytes: &[u8]) -> Result<(), TransportError>;
}

/// A channel-voice message as it leaves a callback: three bytes at most,
/// no heap. SysEx does not travel this way (see [`inbox`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Short {
    bytes: [u8; 3],
    len: u8,
}

impl Short {
    pub fn new(bytes: &[u8]) -> Option<Self> {
        if bytes.is_empty() || bytes.len() > 3 {
            return None;
        }
        let mut out = [0; 3];
        out[..bytes.len()].copy_from_slice(bytes);
        Some(Short {
            bytes: out,
            len: bytes.len() as u8,
        })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.len)]
    }
}

/// The callback's end of the queue.
#[derive(Debug, Clone)]
pub struct InboxSender {
    tx: SyncSender<Short>,
    dropped: Arc<AtomicU64>,
}

impl InboxSender {
    /// Never blocks and never allocates: a full queue drops the message
    /// and counts it. Longer messages (SysEx) are dropped the same way;
    /// a device that must be heard in SysEx needs its own path.
    pub fn push(&self, bytes: &[u8]) {
        let sent = Short::new(bytes).map(|m| self.tx.try_send(m));
        if !matches!(sent, Some(Ok(()))) {
            // Full, too long, or the receiver is gone: all are "not delivered".
            let _: Option<Result<(), TrySendError<Short>>> = sent;
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// The application's end.
#[derive(Debug)]
pub struct Inbox {
    rx: Receiver<Short>,
    dropped: Arc<AtomicU64>,
}

impl Inbox {
    pub fn pop(&self) -> Option<Short> {
        self.rx.try_recv().ok()
    }

    /// Messages lost to a full queue so far. Above zero, the consumer is
    /// too slow or the capacity too small: say so, do not hide it.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

/// A bounded queue from a MIDI callback to whoever decodes: `capacity`
/// messages, allocated once, here.
pub fn inbox(capacity: usize) -> (InboxSender, Inbox) {
    let (tx, rx) = sync_channel(capacity);
    let dropped = Arc::new(AtomicU64::new(0));
    (
        InboxSender {
            tx,
            dropped: dropped.clone(),
        },
        Inbox { rx, dropped },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_arrive_in_order() {
        let (tx, rx) = inbox(8);
        tx.push(&[0x99, 32, 100]);
        tx.push(&[0xD0, 5]);
        assert_eq!(rx.pop().unwrap().bytes(), &[0x99, 32, 100]);
        assert_eq!(rx.pop().unwrap().bytes(), &[0xD0, 5]);
        assert!(rx.pop().is_none());
        assert_eq!(rx.dropped(), 0);
    }

    #[test]
    fn a_full_queue_drops_and_counts_instead_of_blocking() {
        let (tx, rx) = inbox(2);
        for value in 0..5 {
            tx.push(&[0xB1, 23, value]);
        }
        assert_eq!(rx.dropped(), 3);
        assert_eq!(rx.pop().unwrap().bytes(), &[0xB1, 23, 0]);
        assert_eq!(rx.pop().unwrap().bytes(), &[0xB1, 23, 1]);
        assert!(rx.pop().is_none());
    }

    #[test]
    fn sysex_does_not_fit_and_is_counted() {
        let (tx, rx) = inbox(2);
        tx.push(&[0xF0, 1, 2, 3, 0xF7]);
        assert!(rx.pop().is_none());
        assert_eq!(rx.dropped(), 1);
    }
}
