use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use parking_lot::{MappedRwLockReadGuard, MappedRwLockWriteGuard, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};

use slotmap::{Key, SlotMap};

pub mod keys;
pub use keys::*;

#[derive(Debug)]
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

// By key only, like `PartialEq`; a derive would require `V: Hash`.
impl<K: Key, T> std::hash::Hash for Handle<K, T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}

impl<K: Key, T> Copy for Handle<K, T> {}

#[derive(Debug)]
struct Entry<V> {
    value: V,
    refs: AtomicU32,
}

impl<V> Entry<V> {
    fn add_ref(&self) -> Result<(), ArenaError> {
        self.refs.try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
            (n != 0).then(|| n.checked_add(1)).flatten()
        })
        .map(|_| ())
        .map_err(|_| ArenaError::AlreadyReleased)
    }

    fn drop_ref(&self) -> Result<bool, ArenaError> {
        self.refs.try_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_sub(1))
            .map(|prev| prev == 1)
            .map_err(|_| ArenaError::AlreadyReleased)
    }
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
    #[error("Handle was already released (more releases than references)")]
    AlreadyReleased,
}

/*
* Multi-threaded Arena:
*   Destruction policy decides when a released value is dropped:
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
        let key = map.insert(Entry { value, refs: AtomicU32::new(1) });
        Handle { key, _marker: PhantomData }
    }

    /// Another reference to the value: it lives until every handle is `release()`d
    pub fn share(&self, h: &Handle<K, V>) -> Result<Handle<K, V>, ArenaError> {
        self.map.read()
            .get(h.key)
            .ok_or(ArenaError::InvalidHandle)?
            .add_ref()?;
        Ok(*h)
    }

    /// Drop one reference, returns true if it was the last
    fn drop_ref(&self, h: &Handle<K, V>) -> Result<bool, ArenaError> {
        self.map.read()
            .get(h.key)
            .ok_or(ArenaError::InvalidHandle)?
            .drop_ref()
    }

    pub fn ref_count(&self, h: &Handle<K, V>) -> Result<u32, ArenaError> {
        Ok(self.map.read()
            .get(h.key)
            .ok_or(ArenaError::InvalidHandle)?
            .refs.load(Ordering::Acquire))
    }

    pub fn is_unique(&self, h: &Handle<K, V>) -> Result<bool, ArenaError> {
        Ok(self.ref_count(h)? == 1)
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

    /// Release a reference; the last one queues the value to be dropped later
    pub fn release(&self, h: Handle<K, V>) -> Result<(), ArenaError> {
        if !self.drop_ref(&h)? {
            return Ok(());
        }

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

    /// Release a reference; the last one drops the value now
    pub fn release(&self, h: Handle<K, V>) -> Result<(), ArenaError> {
        if !self.drop_ref(&h)? {
            return Ok(());
        }

        let entry = self.map.write()
            .remove(h.key)
            .ok_or(ArenaError::InvalidHandle)?;

        // Dropped after the lock is released, so the value's Drop may use other arenas
        drop(entry);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    slotmap::new_key_type! { struct TestKey; }

    #[test]
    fn instant_drops_on_last_reference() -> Result<(), ArenaError> {
        let arena: InstantArena<TestKey, u32> = InstantArena::new();
        let a = arena.insert(7);
        let b = arena.share(&a)?;

        arena.release(a)?;
        assert!(arena.contains(&b));

        arena.release(b)?;
        assert!(!arena.contains(&b));
        assert!(matches!(arena.share(&b), Err(ArenaError::InvalidHandle)));
        Ok(())
    }

    #[test]
    fn unique_tracks_shares() -> Result<(), ArenaError> {
        let arena: InstantArena<TestKey, u32> = InstantArena::new();
        let a = arena.insert(7);
        assert!(arena.is_unique(&a)?);

        let b = arena.share(&a)?;
        assert!(!arena.is_unique(&a)?);
        assert_eq!(arena.ref_count(&a)?, 2);

        arena.release(b)?;
        assert!(arena.is_unique(&a)?);
        Ok(())
    }

    #[test]
    fn deferred_queues_on_last_reference() -> Result<(), ArenaError> {
        let clock = Arc::new(AtomicU64::new(5));
        let arena: DeferredArena<TestKey, u32> = DeferredArena::new(Arc::clone(&clock));
        let a = arena.insert(7);
        let b = arena.share(&a)?;

        arena.release(a)?;
        assert_eq!(arena.collect_ready(u64::MAX), [] as [u32; 0]);

        arena.release(b)?;
        // Queued, but can't be revived or released again
        assert!(matches!(arena.share(&b), Err(ArenaError::AlreadyReleased)));
        assert!(matches!(arena.release(b), Err(ArenaError::AlreadyReleased)));

        assert_eq!(arena.collect_ready(4), [] as [u32; 0]);
        assert_eq!(arena.collect_ready(5), vec![7]);
        assert!(!arena.contains(&b));
        Ok(())
    }
}

