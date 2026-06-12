use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};

use slotmap::{SlotMap, new_key_type};

use crate::id::AssetId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetEvent {
    /// Form value was inserted for the first time.
    Created,
    /// Form value was updated in-place (resource shape unchanged).
    Updated,
    /// Form value was replaced — the old value could not be updated
    /// in-place (e.g., texture dimensions changed). The displaced
    /// value is in the form store's garbage queue.
    Recreated,
    /// Form value was removed during asset destruction. The removed
    /// value is in the form store's garbage queue.
    Destroyed,
    /// A bridge targeting this form type failed for this asset.
    Failed,
}

new_key_type! { pub struct ReaderId; }

/// Hard limit on buffered events. If the buffer exceeds this, `gc`
/// forcibly advances stalled readers so the oldest events can be
/// dropped. A stalled reader missing events is preferable to OOM.
const MAX_EVENTS: usize = 10_000;

pub struct EventRingBuffer {
    events: VecDeque<(AssetId, AssetEvent)>,
    /// Cursors are `AtomicUsize` so that `read` only needs `&self`,
    /// allowing `read_events` to take a read lock on the form store
    /// instead of a write lock.
    ///
    /// SAFETY INVARIANT: `gc()` mutates the deque and adjusts cursors,
    /// so it must only be called under a write lock on the owning
    /// `FormStore`. `read()` under a read lock and `gc()` under a
    /// write lock are mutually exclusive via the `RwLock`.
    readers: SlotMap<ReaderId, AtomicUsize>,
}

impl Default for EventRingBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl EventRingBuffer {
    pub fn new() -> Self {
        Self {
            events: VecDeque::new(),
            readers: SlotMap::with_key(),
        }
    }

    pub fn emit(
        &mut self,
        id: AssetId,
        event: AssetEvent,
    ) {
        self.events.push_back((id, event));
    }

    /// Register a new reader. The reader starts at the current end
    /// of the buffer (it won't see events emitted before registration).
    pub fn register_reader(&mut self) -> ReaderId {
        self.readers.insert(AtomicUsize::new(self.events.len()))
    }

    pub fn unregister_reader(
        &mut self,
        reader: ReaderId,
    ) {
        self.readers.remove(reader);
        self.gc();
    }

    /// Return all events since this reader's last read, advancing
    /// the cursor atomically. Only requires `&self`.
    pub fn read(
        &self,
        reader: ReaderId,
    ) -> Vec<(AssetId, AssetEvent)> {
        let cursor = &self.readers[reader];
        let start = cursor.swap(self.events.len(), Ordering::AcqRel);
        let (head, tail) = self.events.as_slices();
        let head_start = start.min(head.len());
        let tail_start = start.saturating_sub(head.len());
        head[head_start..]
            .iter()
            .chain(tail[tail_start..].iter())
            .copied()
            .collect()
    }

    /// Drop events that all readers have already consumed. If the
    /// buffer exceeds `MAX_EVENTS`, forcibly advances stalled readers.
    ///
    /// Must only be called under a write lock on the owning `FormStore`.
    pub(crate) fn gc(&mut self) {
        let mut min_cursor = self
            .readers
            .values()
            .map(|c| c.load(Ordering::Acquire))
            .min()
            .unwrap_or(self.events.len());

        if self.events.len() > MAX_EVENTS {
            let force_advance = self.events.len() - MAX_EVENTS;
            if force_advance > min_cursor {
                for cursor in self.readers.values() {
                    cursor.fetch_max(force_advance, Ordering::AcqRel);
                }
                min_cursor = force_advance;
            }
        }

        if min_cursor > 0 {
            self.events.drain(..min_cursor);
            for cursor in self.readers.values() {
                cursor.fetch_sub(min_cursor, Ordering::AcqRel);
            }
            debug_assert!(
                self.readers
                    .values()
                    .all(|c| c.load(Ordering::Acquire) <= self.events.len()),
                "EventRingBuffer cursor exceeds event count after gc"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slotmap::SlotMap;

    fn make_id() -> AssetId {
        let mut sm = SlotMap::<AssetId, ()>::with_key();
        sm.insert(())
    }

    #[test]
    fn emit_and_read() {
        let mut rb = EventRingBuffer::new();
        let reader = rb.register_reader();
        let id = make_id();

        rb.emit(id, AssetEvent::Created);
        rb.emit(id, AssetEvent::Updated);

        let events = rb.read(reader);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].1, AssetEvent::Created);
        assert_eq!(events[1].1, AssetEvent::Updated);

        // Second read returns empty.
        let events = rb.read(reader);
        assert!(events.is_empty());
    }

    #[test]
    fn reader_starts_at_end() {
        let mut rb = EventRingBuffer::new();
        let id = make_id();
        rb.emit(id, AssetEvent::Created);

        // Reader registered after emit — should not see the event.
        let reader = rb.register_reader();
        let events = rb.read(reader);
        assert!(events.is_empty());
    }

    #[test]
    fn gc_drops_consumed_events() {
        let mut rb = EventRingBuffer::new();
        let reader = rb.register_reader();
        let id = make_id();

        rb.emit(id, AssetEvent::Created);
        rb.emit(id, AssetEvent::Updated);
        let _ = rb.read(reader);

        rb.gc();
        assert_eq!(rb.events.len(), 0);
    }

    #[test]
    fn gc_does_not_drop_unconsumed() {
        let mut rb = EventRingBuffer::new();
        let _reader = rb.register_reader();
        let id = make_id();

        rb.emit(id, AssetEvent::Created);
        rb.gc();
        assert_eq!(rb.events.len(), 1);
    }

    #[test]
    fn unregistered_reader_does_not_block_gc() {
        let mut rb = EventRingBuffer::new();
        let reader_a = rb.register_reader();
        let reader_b = rb.register_reader();
        let id = make_id();

        rb.emit(id, AssetEvent::Created);
        let _ = rb.read(reader_a);
        // reader_b hasn't read — gc should be blocked.
        rb.gc();
        assert_eq!(rb.events.len(), 1);

        // Unregister the stalled reader.
        rb.unregister_reader(reader_b);
        // gc runs inside unregister_reader, events should be gone.
        assert_eq!(rb.events.len(), 0);
    }

    #[test]
    fn overflow_forces_stalled_readers_forward() {
        let mut rb = EventRingBuffer::new();
        let stalled = rb.register_reader();
        let active = rb.register_reader();
        let id = make_id();

        for _ in 0..(MAX_EVENTS + 100) {
            rb.emit(id, AssetEvent::Updated);
        }
        // Active reader consumes all.
        let _ = rb.read(active);

        rb.gc();
        // Buffer should be trimmed to MAX_EVENTS.
        assert!(rb.events.len() <= MAX_EVENTS);

        // Stalled reader should still be able to read (forced forward).
        let events = rb.read(stalled);
        assert!(!events.is_empty());
        assert!(events.len() <= MAX_EVENTS);
    }
}
