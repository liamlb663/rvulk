use std::sync::Arc;

use ash::vk;
use crate::{
    context::Context, prelude::*, util::logging::gfx_trace, core::device::Device
};

#[derive(Debug, thiserror::Error)]
pub enum ImageViewError {
    #[error("Invalid Image Handle")]
    InvalidHandle(ArenaError),
    #[error("Error with Image View creation: {0}")]
    CreationError(vk::Result),
}

pub struct ImageViewCreateInfo {
    pub name_override: Option<String>,
    pub image_type_override: Option<ImageType>,
    pub base_mip: u32,
    pub mip_count: Option<u32>,     // None = “all remaining”
    pub base_layer: u32,
    pub layer_count: Option<u32>,   // None = “all remaining”
}

pub struct ImageView {
    pub vk: vk::ImageView,
    device: Arc<Device>,
    pub(crate) image: ImageHandle,
    pub(crate) name: Option<String>,
}

impl ImageView {
    pub fn new(image_handle: ImageHandle, context: &Context, cfg: &ImageViewCreateInfo) -> Result<ImageViewHandle, ImageViewError> {
        let (image_view, image_name) = {
            let image = context.resources.images.get(&image_handle)
                .map_err(ImageViewError::InvalidHandle)?;
            let desc = &image.image_description;

            let view_type = match cfg.image_type_override {
                Some(image_type) => image_type,
                None => desc.image_type,
            };

            let component_mapping = vk::ComponentMapping::default()
                .r(vk::ComponentSwizzle::IDENTITY)
                .g(vk::ComponentSwizzle::IDENTITY)
                .b(vk::ComponentSwizzle::IDENTITY)
                .a(vk::ComponentSwizzle::IDENTITY);

            let mip_count = cfg.mip_count.unwrap_or(desc.mip_levels - cfg.base_mip);
            let layer_count = cfg.layer_count.unwrap_or(desc.image_type.num_layers() - cfg.base_layer);

            let subresource_range = vk::ImageSubresourceRange::default()
                .base_array_layer(cfg.base_layer)
                .layer_count(layer_count)
                .base_mip_level(cfg.base_mip)
                .level_count(mip_count)
                .aspect_mask(desc.format.aspect().into());

            let info = vk::ImageViewCreateInfo::default()
                .image(image.vk)
                .view_type(view_type.vk_default_view_type())
                .format(image.image_description.format.into())
                .subresource_range(subresource_range)
                .components(component_mapping);

            // SAFETY: `info` and everything it points to outlive the call.
            let image_view = unsafe {
                context.device.vk.create_image_view(&info, None)
            }.map_err(ImageViewError::CreationError)?;

            (image_view, image.image_description.name.clone())
        };

        if let Err(e) = context.resources.images.retain(&image_handle) {
            // SAFETY: the view was just created and nothing else has seen it.
            unsafe { context.device.vk.destroy_image_view(image_view, None) };
            return Err(ImageViewError::InvalidHandle(e));
        }

        let mut image_view = Self {
            vk: image_view,
            device: Arc::clone(&context.device),
            image: image_handle,
            name: None,
        };

        if let Some(name) = &cfg.name_override {
            context.debug_utils.name_image_view(&image_view, name.as_str());
            image_view.name = Some(name.clone());
        } else if let Some(name) = image_name {
            let view_name = format!("{name}'s Image View");
            context.debug_utils.name_image_view(&image_view, view_name.as_str());
            image_view.name = Some(view_name);
        }

        Ok(context.resources.image_views.insert(image_view))
    }
}

impl Drop for ImageView {
    fn drop(&mut self) {
        let name = self.name.clone().unwrap_or("N/A".to_string());
        gfx_trace!("Dropped Image View: {name}");

        // SAFETY: `self.vk` was created from `self.device`, which we keep alive. The arena only
        // drops us once the GPU timeline has passed the last frame that used it.
        unsafe { self.device.vk.destroy_image_view(self.vk, None) }
    }
}

