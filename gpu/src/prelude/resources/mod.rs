use std::{marker::PhantomData, sync::{Mutex, PoisonError, RwLock}};

use slotmap::{Key, SlotMap};

pub mod keys;
pub use keys::*;

#[derive(Hash, Debug)]
pub struct Handle<K: Key, V> {
    key: K,
    _marker: PhantomData<fn() -> V>,
}

impl<K: Key, V> Clone for Handle<K, V> {
    fn clone(&self) -> Self { *self }
}

impl<K: Key, T> PartialEq for Handle<K, T> {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
impl<K: Key, T> Eq for Handle<K, T> {}

impl<K: Key, T> Copy for Handle<K, T> {}

#[derive(Debug)]
struct Entry<V> {
    value: V,
}

#[derive(Debug)]
struct DestroyItem<K> {
    timeline_value: u64,
    key: K,
}

#[derive(Debug)]
struct DestroyQueue<K> {
    items: Vec<DestroyItem<K>>,
}

impl<K> DestroyQueue<K> {
    fn new() -> Self {
        Self { items: Vec::new() }
    }

    fn push(&mut self, timeline_value: u64, key: K) {
        let idx = self.items.partition_point(|it| it.timeline_value <= timeline_value);
        self.items.insert(idx, DestroyItem { timeline_value, key });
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
    // TODO: consider `parking_lot` locks crate-wide; they don't poison, which would drop the
    // `unwrap_or_else(PoisonError::into_inner)` at every lock site.
    map: RwLock<SlotMap<K, Entry<V>>>,
    pending_free: Mutex<DestroyQueue<K>>,
}

impl<K: Key, V: Send + Sync + 'static> Default for Arena<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Key, V: Send + Sync + 'static> Arena<K, V> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            map: RwLock::new(SlotMap::with_key()),
            pending_free: Mutex::new(DestroyQueue::new()),
        }
    }

    pub fn insert(&self, value: V) -> Handle<K, V> {
        let mut map = self.map.write().unwrap_or_else(PoisonError::into_inner);
        let key = map.insert(Entry { value });
        Handle { key, _marker: PhantomData }
    }

    pub fn contains(&self, h: &Handle<K, V>) -> bool {
        self.map.read().unwrap_or_else(PoisonError::into_inner)
            .contains_key(h.key)
    }

    /// Read-only access
    pub fn with<R>(&self, h: &Handle<K, V>, f: impl FnOnce(&V) -> R) -> Result<R, ArenaError> {
        let map = self.map.read().unwrap_or_else(PoisonError::into_inner);
        let v = map.get(h.key).ok_or(ArenaError::InvalidHandle)?;

        Ok(f(&v.value))
    }

    /// Write access
    pub fn with_mut<R>(
        &self,
        h: &Handle<K, V>,
        f: impl FnOnce(&mut V) -> R,
    ) -> Result<R, ArenaError> {
        let mut map = self.map.write().unwrap_or_else(PoisonError::into_inner);
        let v = map.get_mut(h.key).ok_or(ArenaError::InvalidHandle)?;
        Ok(f(&mut v.value))

    }

    /// Logical destroy now - physical destroy at next `collect_ready()`
    pub fn destroy_next(&self, h: Handle<K, V>) -> Result<(), ArenaError> {
        self.pending_free.lock().unwrap_or_else(PoisonError::into_inner)
            .push(0, h.key);
        Ok(())
    }

    /// Logical destroy now - physical destroy later
    pub fn destroy(&self, h: Handle<K, V>, free_after: u64) -> Result<(), ArenaError> {
        self.pending_free.lock().unwrap_or_else(PoisonError::into_inner)
            .push(free_after, h.key);
        Ok(())
    }

    /// Gather pending resources for destruction
    pub fn collect_ready(&self, free_before: u64) -> Vec<V> {
        // take ready keys
        let keys: Vec<K> = {
            let mut q = self.pending_free.lock().unwrap_or_else(PoisonError::into_inner);
            let split = q.items.partition_point(|it| it.timeline_value <= free_before);
            q.items.drain(..split).map(|it| it.key).collect()
        };

        // remove from map and extract values
        let mut map = self.map.write().unwrap_or_else(PoisonError::into_inner);
        let mut out = Vec::with_capacity(keys.len());

        for k in keys {
            if let Some(entry) = map.remove(k) {
                out.push(entry.value);
            }
        }

        out
    }

    pub fn collect_all(&self) -> Vec<V> {
        let mut lock = self.map.write().unwrap_or_else(PoisonError::into_inner);
        let keys: Vec<K> = lock.keys().collect();

        let mut out = Vec::with_capacity(keys.len());
        for k in keys {
            if let Some(entry) = lock.remove(k) {
                out.push(entry.value);
            }
        }

        out
    }
}

