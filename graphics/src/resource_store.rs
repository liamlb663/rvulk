use crate::types::*;
use crate::util::logging::gfx_warn;

use crate::vulkan::{
    buffer::Buffer,
    image::Image,
    image_view::ImageView,
};

// Key Types
pub struct ResourceStore {
    pub buffers: Arena<BufferKey, Buffer>,
    pub images: Arena<ImageKey, Image>,
    pub image_views: Arena<ImageViewKey, ImageView>,
}

impl ResourceStore {
    pub fn new() -> Self {
        Self {
            buffers: Arena::new(),
            images: Arena::new(),
            image_views: Arena::new(),
        }
    }

    pub fn free_ready(&self, completed: u64) {
        for img in self.images.collect_ready(completed) {
            drop(img);
        }
    }
}

impl Drop for ResourceStore {
    fn drop(&mut self) {
        let images_left = self.images.collect_all();
        for image in images_left {
            gfx_warn!("Image: {:?} not properly destroyed!",
                image.image_description.name.clone().unwrap_or("[unnamed]".into()));

            drop(image);
        }
    }
}
