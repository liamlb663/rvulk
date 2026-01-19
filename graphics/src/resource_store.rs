use std::sync::Arc;

use crate::types::*;
use crate::context::Context;
use crate::vulkan::image::Image;

pub struct ResourceStore {
    images: Arena<ImageKey, Image>,
    context: Arc<Context>,
}

impl ResourceStore {
    pub fn new(context: Arc<Context>) -> Self {
        Self {
            images: Arena::new(),
            context,
        }
    }
}
