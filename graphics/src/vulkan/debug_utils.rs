use std::ffi::CString;

use ash::{ext::debug_utils, vk};

use crate::{util::logging::gfx_warn, vulkan::{device::Device, image::Image, image_view::ImageView, instance::Instance}};

pub struct DebugUtils {
    vk: Option<debug_utils::Device>,
}

impl DebugUtils {
    pub fn new(instance: &Instance, device: &Device) -> Self {
        if instance.debug_utils.is_none() { return Self { vk: None}; }

        let vk = Some(debug_utils::Device::new(&instance.vk, &device.vk));
        Self { vk }
    }

    #[inline]
    fn name<T: vk::Handle>(&self, object_type: vk::ObjectType, object: T, name: &str) {
        if self.vk.is_none() { return; }

        // Vulkan takes a *const c_char; we must keep CString alive until the call returns.
        let cname = match CString::new(name) {
            Ok(s) => s,
            Err(_) => return {
                gfx_warn!("[{:?}] contains interior NUL", name);
            },
        };

        let info = {
            let mut info = vk::DebugUtilsObjectNameInfoEXT::default()
                .object_name(cname.as_c_str())
                .object_handle(object);
            info.object_type = object_type;
            info
        };

        unsafe {
            let _ = self.vk.clone().unwrap_unchecked().set_debug_utils_object_name(&info);
        }
    }

    pub fn name_image(&self, image: &Image, name: &str) {
        self.name(vk::ObjectType::IMAGE, image.vk, name);
    }

    pub fn name_image_view(&self, image_view: &ImageView, name: &str) {
        self.name(vk::ObjectType::IMAGE_VIEW, image_view.vk, name);
    }
}

