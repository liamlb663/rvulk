use super::Handle;
use slotmap::new_key_type;

// Image Handle
use crate::vulkan::image::Image;
new_key_type! { pub struct ImageKey; }
pub type ImageHandle = Handle<ImageKey, Image>;
impl Copy for ImageHandle {}

// Image View Handle
use crate::vulkan::image_view::ImageView;
new_key_type! { pub struct ImageViewKey; }
pub type ImageViewHandle = Handle<ImageViewKey, ImageView>;
impl Copy for ImageViewHandle {}

// Buffer Handle
use crate::vulkan::buffer::Buffer;
new_key_type! { pub struct BufferKey; }
pub type BufferHandle = Handle<BufferKey, Buffer>;
impl Copy for BufferHandle {}

