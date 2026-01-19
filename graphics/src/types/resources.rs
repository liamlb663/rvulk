use std::{marker::PhantomData, sync::{Mutex, RwLock}};

use slotmap::{Key, SlotMap};

#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct Handle<K: Key, V> {
    key: K,
    _marker: PhantomData<fn() -> V>,
}

#[derive(Debug)]
struct Entry<V> {
    value: V,
}

#[derive(Debug)]
struct DestroyItem<V> {
    timeline_value: u64,
    value: V,
}

#[derive(Debug)]
struct DestroyQueue<V> {
    items: Vec<DestroyItem<V>>,
}

impl<V> DestroyQueue<V> {
    fn new() -> Self {
        Self { items: Vec::new() }
    }

    fn push(&mut self, timeline_value: u64, value: V) {
        let idx = self.items.partition_point(|it| it.timeline_value <= timeline_value);
        self.items.insert(idx, DestroyItem { timeline_value, value });
    }
}

#[derive(thiserror::Error, Debug)]
pub enum ArenaError {
    #[error("Invalid or stale handle")]
    InvalidHandle,
}

/*
* Multi-threaded Arena:
*   Map behind RwLock
*   Destruction Queue behind mutex
*/
pub struct Arena<K: Key, V: Send + Sync + 'static> {
    map: RwLock<SlotMap<K, Entry<V>>>,
    pending_free: Mutex<DestroyQueue<V>>,
}

impl<K: Key, V: Send + Sync + 'static> Arena<K, V> {
    pub fn new() -> Self {
        Self {
            map: RwLock::new(SlotMap::with_key()),
            pending_free: Mutex::new(DestroyQueue::new()),
        }
    }

    pub fn insert(&self, value: V) -> Handle<K, V> {
        let mut map = self.map.write().expect("RwLock write() to not panic!");
        let key = map.insert(Entry { value });
        Handle { key, _marker: PhantomData }
    }

    pub fn contains(&self, h: &Handle<K, V>) -> bool {
        self.map.read().expect("RwLock read() to not panic!")
            .contains_key(h.key)
    }

    /// Read-only access
    pub fn with<R>(&self, h: &Handle<K, V>, f: impl FnOnce(&V) -> R) -> Result<R, ArenaError> {
        let map = self.map.read().expect("RwLock read() to not panic!");
        let v = map.get(h.key).ok_or(ArenaError::InvalidHandle)?;

        Ok(f(&v.value))

    }

    /// Write access
    pub fn with_mut<R>(
        &self,
        h: &Handle<K, V>,
        f: impl FnOnce(&mut V) -> R,
    ) -> Result<R, ArenaError> {
        let mut map = self.map.write().expect("RwLock write() to not panic!");
        let v = map.get_mut(h.key).ok_or(ArenaError::InvalidHandle)?;
        Ok(f(&mut v.value))

    }

    /// Logical destroy now - physical destroy later
    pub fn destroy(&self, h: Handle<K, V>, free_after: u64) -> Result<(), ArenaError> {
        // Remove under map write lock
        let entry = {
            let mut map = self.map.write().expect("RwLock write() to not panic!");
            map.remove(h.key).ok_or(ArenaError::InvalidHandle)?
        };

        // Push into destroy queue under mutex
        self.pending_free.lock().expect("Mutex to lock!")
            .push(free_after, entry.value);
        Ok(())
    }

    /// Gather pending resources for destruction
    pub fn collect_ready(&self, free_before: u64) -> Vec<V> {
        let mut pending_free = self.pending_free.lock().expect("Mutex");

        let split = pending_free
            .items
            .partition_point(|it| it.timeline_value <= free_before);

        pending_free.items
            .drain(..split)
            .map(|it| it.value)
            .collect()
    }
}

