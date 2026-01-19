use std::sync::{
    Arc,
    RwLock,
    atomic::AtomicU32
};

use slotmap::{
    SlotMap,
    Key,
    new_key_type,
};

pub struct Entry<V> {
    value: Arc<RwLock<V>>,
    ref_count: AtomicU32,
}

struct ArenaInner<K: Key, V> {
    map: RwLock<SlotMap<K, Entry<V>>>,
}

pub struct Arena<K: Key, V> {
    inner: Arc<ArenaInner<K, V>>,
}

pub struct Handle<K: Key, V> {
    key: K,
    arena: Arc<ArenaInner<K, V>>,
}

impl<K: Key, V> Arena<K, V> {
    pub fn new() -> Self {
        let inner = Arc::new(ArenaInner {
            map: RwLock::new(SlotMap::with_key()),
        });

        Self { inner: inner.clone() }
    }

    pub fn insert(&mut self, value: V) -> Handle<K, V> {
        let entry = Entry::<V>{
            value: Arc::new(RwLock::new(value)),
            ref_count: AtomicU32::new(0),
        };

        let key = self.inner.map.write().unwrap().insert(entry);

        Handle {
            key,
            arena: self.inner.clone(),
        }
    }
}

impl<K: Key, V> Handle<K, V> {
    
}

new_key_type! { pub struct ImageKey; }
