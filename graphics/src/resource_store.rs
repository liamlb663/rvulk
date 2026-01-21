use std::sync::Arc;

use slotmap::new_key_type;

use crate::types::*;
use crate::context::Context;
use crate::vulkan::image::Image;

new_key_type! { pub struct ImageKey; }

pub struct ResourceStore {
    pub images: Arena<ImageKey, Image>,
    _context: Arc<Context>,
}

impl ResourceStore {
    pub fn new(context: Arc<Context>) -> Self {
        Self {
            images: Arena::new(),
            _context: context,
        }
    }

    pub fn collect_ready(&self, completed: u64) {
        for img in self.images.collect_ready(completed) {
            drop(img);
        }
    }
}
