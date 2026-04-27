use std::any::{Any, TypeId};
use std::collections::HashMap;

use parking_lot::Mutex;
use slotmap::SecondaryMap;

use crate::bridge::Bridge;
use crate::event::{AssetEvent, EventRingBuffer};
use crate::id::AssetId;
use crate::tracked::Tracked;

pub struct FormStore<T: 'static> {
    pub arena: SecondaryMap<AssetId, Tracked<T>>,
    pub dirty_queues: HashMap<TypeId, Mutex<Vec<AssetId>>>,
    pub events: EventRingBuffer,
    pub garbage: Vec<(AssetId, T)>,
}

impl<T: 'static> FormStore<T> {
    pub fn drain_dirty<B: Bridge>(&self) -> Vec<AssetId> {
        self.dirty_queues
            .get(&TypeId::of::<B>())
            .map(|q| q.lock().drain(..).collect())
            .unwrap_or_default()
    }

    /// Insert a new form value. Emits `Created`.
    pub fn create(
        &mut self,
        id: AssetId,
        value: T,
    ) {
        self.arena.insert(id, Tracked::new(value));
        self.events.emit(id, AssetEvent::Created);
        for queue in self.dirty_queues.values() {
            queue.lock().push(id);
        }
    }

    /// Signal that an existing form value was updated in-place.
    /// Bumps the generation counter, emits `Updated`, and enqueues
    /// into all dirty queues.
    pub fn mark_updated(
        &mut self,
        id: AssetId,
    ) {
        debug_assert!(
            self.arena.contains_key(id),
            "mark_updated called for asset not present in this form store"
        );
        if let Some(tracked) = self.arena.get_mut(id) {
            tracked.touch();
            self.events.emit(id, AssetEvent::Updated);
            for queue in self.dirty_queues.values() {
                queue.lock().push(id);
            }
        }
    }

    /// Replace a form value. If the old value exists, its data is
    /// pushed to the garbage queue and a `Recreated` event is emitted.
    /// If no previous value existed, emits `Created` instead.
    pub fn recreate(
        &mut self,
        id: AssetId,
        value: T,
    ) {
        let old = self.arena.insert(id, Tracked::new(value));
        match old {
            Some(old) => {
                self.garbage.push((id, old.into_inner()));
                self.events.emit(id, AssetEvent::Recreated);
            },
            None => {
                self.events.emit(id, AssetEvent::Created);
            },
        }
        for queue in self.dirty_queues.values() {
            queue.lock().push(id);
        }
    }
}

pub(crate) trait FormStoreErased: Any + Send + Sync {
    fn remove_id(
        &mut self,
        id: AssetId,
    );
    fn has_garbage(&self) -> bool;
    fn gc_events(&mut self);
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Send + Sync + 'static> FormStoreErased for FormStore<T> {
    fn remove_id(
        &mut self,
        id: AssetId,
    ) {
        if let Some(tracked) = self.arena.remove(id) {
            self.garbage.push((id, tracked.into_inner()));
            self.events.emit(id, AssetEvent::Destroyed);
        }
    }

    fn has_garbage(&self) -> bool {
        !self.garbage.is_empty()
    }

    fn gc_events(&mut self) {
        self.events.gc();
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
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

    fn empty_store<T: 'static>() -> FormStore<T> {
        FormStore {
            arena: SecondaryMap::new(),
            dirty_queues: HashMap::new(),
            events: EventRingBuffer::new(),
            garbage: Vec::new(),
        }
    }

    #[test]
    fn create_emits_created_event() {
        let mut store = empty_store::<i32>();
        let reader = store.events.register_reader();
        let id = make_id();

        store.create(id, 42);

        let events = store.events.read(reader);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].1, AssetEvent::Created);
        assert_eq!(*store.arena[id], 42);
    }

    #[test]
    fn recreate_with_existing_pushes_garbage() {
        let mut store = empty_store::<String>();
        let reader = store.events.register_reader();
        let id = make_id();

        store.create(id, "old".into());
        let _ = store.events.read(reader);

        store.recreate(id, "new".into());
        assert_eq!(store.garbage.len(), 1);
        assert_eq!(store.garbage[0].1, "old");
        assert_eq!(*store.arena[id], "new");

        let events = store.events.read(reader);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].1, AssetEvent::Recreated);
    }

    #[test]
    fn recreate_without_existing_emits_created() {
        let mut store = empty_store::<i32>();
        let reader = store.events.register_reader();
        let id = make_id();

        store.recreate(id, 100);
        assert!(store.garbage.is_empty());

        let events = store.events.read(reader);
        assert_eq!(events[0].1, AssetEvent::Created);
    }

    #[test]
    fn remove_id_emits_destroyed_and_pushes_garbage() {
        let mut store = empty_store::<i32>();
        let reader = store.events.register_reader();
        let id = make_id();
        store.create(id, 42);
        let _ = store.events.read(reader);

        store.remove_id(id);

        assert!(!store.arena.contains_key(id));
        assert_eq!(store.garbage.len(), 1);
        assert_eq!(store.garbage[0].1, 42);

        let events = store.events.read(reader);
        assert_eq!(events[0].1, AssetEvent::Destroyed);
    }
}
