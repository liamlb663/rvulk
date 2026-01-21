use crate::types::*;
use crate::vulkan::image::Image;

use slotmap::new_key_type;

// Key Types
new_key_type! { pub struct ImageKey; }

pub struct ResourceStore {
    pub images: Arena<ImageKey, Image>,
}

impl ResourceStore {
    pub fn new() -> Self {
        Self {
            images: Arena::new(),
        }
    }

    pub fn free_ready(&self, completed: u64) {
        for img in self.images.collect_ready(completed) {
            drop(img);
        }
    }
}
