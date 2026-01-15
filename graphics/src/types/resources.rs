use slotmap::{DefaultKey, SlotMap};

pub struct Entry<T> {
    value: T,
    ref_count: u32,
    pending_delete: bool,
}

pub struct Arena<T> {
    map: SlotMap<DefaultKey, Entry<T>>,
}

impl<T> Arena<T> {
    fn new() -> Self {
        Self { map: SlotMap::with_key() }
    }
}

