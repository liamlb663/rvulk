use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use parking_lot::{MappedRwLockReadGuard, MappedRwLockWriteGuard, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};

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
*   Destruction policy decides when a destroyed value is dropped:
*     DeferredDestruction - Destruction queued and collected later
*     InstantDestruction  - Destruction done instantly
*/
pub struct Arena<K: Key, V: Send + Sync + 'static, D> {
    map: RwLock<SlotMap<K, Entry<V>>>,
    destruction: D,
}

pub struct DeferredDestruction<K> {
    pending_free: Mutex<DestroyQueue<K>>,
    next_submission: Arc<AtomicU64>,
}

pub struct InstantDestruction;

pub type DeferredArena<K, V> = Arena<K, V, DeferredDestruction<K>>;
pub type InstantArena<K, V>  = Arena<K, V, InstantDestruction>;

impl<K: Key, V: Send + Sync + 'static, D> Arena<K, V, D> {
    pub fn insert(&self, value: V) -> Handle<K, V> {
        let mut map = self.map.write();
        let key = map.insert(Entry { value });
        Handle { key, _marker: PhantomData }
    }

    pub fn contains(&self, h: &Handle<K, V>) -> bool {
        self.map.read()
            .contains_key(h.key)
    }

    /// Read-only access
    pub fn get(&self, h: &Handle<K, V>) -> Result<MappedRwLockReadGuard<'_, V>, ArenaError> {
        RwLockReadGuard::try_map(self.map.read(), |m| m.get(h.key).map(|e| &e.value))
            .map_err(|_| ArenaError::InvalidHandle)
    }

    /// Write access
    pub fn get_mut(&self, h: &Handle<K, V>) -> Result<MappedRwLockWriteGuard<'_, V>, ArenaError> {
        RwLockWriteGuard::try_map(self.map.write(), |m| m.get_mut(h.key).map(|e| &mut e.value))
            .map_err(|_| ArenaError::InvalidHandle)
    }

    /// Read-only access
    pub fn with<R>(&self, h: &Handle<K, V>, f: impl FnOnce(&V) -> R) -> Result<R, ArenaError> {
        Ok(f(&*self.get(h)?))
    }

    /// Write access
    pub fn with_mut<R>(
        &self,
        h: &Handle<K, V>,
        f: impl FnOnce(&mut V) -> R,
    ) -> Result<R, ArenaError> {
        Ok(f(&mut *self.get_mut(h)?))
    }

    pub fn collect_all(&self) -> Vec<V> {
        let mut lock = self.map.write();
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

impl<K: Key, V: Send + Sync + 'static> DeferredArena<K, V> {
    #[must_use]
    pub fn new(next_submission: Arc<AtomicU64>) -> Self {
        Self {
            map: RwLock::new(SlotMap::with_key()),
            destruction: DeferredDestruction {
                pending_free: Mutex::new(DestroyQueue::new()),
                next_submission,
            },
        }
    }

    /// Logical destroy now - physical destroy later
    pub fn destroy(&self, h: Handle<K, V>) -> Result<(), ArenaError> {
        let submission = self.destruction.next_submission.load(Ordering::Acquire);
        self.destruction.pending_free.lock()
            .push(submission, h.key);
        Ok(())
    }

    /// Gather pending resources for destruction
    pub fn collect_ready(&self, free_before: u64) -> Vec<V> {
        // take ready keys
        let keys: Vec<K> = {
            let mut q = self.destruction.pending_free.lock();
            let split = q.items.partition_point(|it| it.timeline_value <= free_before);
            q.items.drain(..split).map(|it| it.key).collect()
        };

        // remove from map and extract values
        let mut map = self.map.write();
        let mut out = Vec::with_capacity(keys.len());

        for k in keys {
            if let Some(entry) = map.remove(k) {
                out.push(entry.value);
            }
        }

        out
    }
}

impl<K: Key, V: Send + Sync + 'static> Default for InstantArena<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Key, V: Send + Sync + 'static> InstantArena<K, V> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            map: RwLock::new(SlotMap::with_key()),
            destruction: InstantDestruction,
        }
    }

    /// Both logical and physical destroy now
    pub fn destroy(&self, h: Handle<K, V>) -> Result<(), ArenaError> {
        let entry = self.map.write()
            .remove(h.key)
            .ok_or(ArenaError::InvalidHandle)?;

        // Dropped after the lock is released, so the value's Drop may use other arenas
        drop(entry);
        Ok(())
    }
}
