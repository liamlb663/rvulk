use crate::prelude::*;
use crate::util::logging::gfx_warn;

use crate::core::resources::{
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

impl Default for ResourceStore {
    fn default() -> Self {
        Self::new()
    }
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

        for view in self.image_views.collect_ready(completed) {
            drop(view);
        }

        for buf in self.buffers.collect_ready(completed) {
            drop(buf);
        }
    }
}

impl Drop for ResourceStore {
    fn drop(&mut self) {
        // Shutdown hook for debug purposes. This will catch all resources not dropped correctly
        // (aka if a resource holder were to shutdown without dropping it's resources it'll end up
        // here)

        let images_left = self.images.collect_all();
        for image in images_left {
            gfx_warn!("Image: {:?} not properly destroyed!",
                image.image_description.name.clone().unwrap_or("[unnamed]".into()));

            drop(image);
        }

        let image_views_left = self.image_views.collect_all();
        for view in image_views_left {
            gfx_warn!("Image View: {:?} not properly destroyed!",
                view.name.clone().unwrap_or("[unnamed]".into()));

            drop(view);
        }

        let buffers_left = self.buffers.collect_all();
        for buffer in buffers_left {
            gfx_warn!("Buffer: {:?} not properly destroyed!",
                buffer.buffer_description.name.clone().unwrap_or("[unnamed]".into()));

            drop(buffer);
        }
    }
}
