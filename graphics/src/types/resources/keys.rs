use super::Handle;
use slotmap::new_key_type;

// Image Handle
use crate::vulkan::image::Image;
new_key_type! { pub struct ImageKey; }
pub type ImageHandle = Handle<ImageKey, Image>;

