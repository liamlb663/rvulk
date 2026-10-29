use std::ffi::CString;

use ash::{ext::debug_utils, vk};

use crate::core::pipelines::raster::GraphicsPipeline;
use crate::core::pipelines::compute::ComputePipeline;
use crate::core::pipelines::shader_object::ShaderObject;
use crate::util::logging::gfx_warn;
use crate::core::{
    resources::{
        buffer::Buffer,
        image::Image,
        image_view::ImageView,
        sampler::Sampler,
        descriptor::{layout::DescriptorSetLayout, pool::DescriptorPool, set::DescriptorSet},
    },
    sync::{fence::Fence, semaphore::{BinarySemaphore, TimelineSemaphore}},
    pipelines::layout::PipelineLayout,
};
use super::{Device, instance::Instance};

pub struct DebugUtils {
    vk: Option<debug_utils::Device>,
}

impl DebugUtils {
    #[must_use]
    pub fn new(instance: &Instance, device: &Device) -> Self {
        if instance.debug_utils.is_none() { return Self { vk: None}; }

        let vk = Some(debug_utils::Device::new(&instance.vk, &device.vk));
        Self { vk }
    }

    #[inline]
    fn name<T: vk::Handle>(&self, object_type: vk::ObjectType, object: T, name: &str) {
        let Some(du) = self.vk.as_ref() else { return };

        // Vulkan takes a *const c_char; we must keep CString alive until the call returns.
        let Ok(cname) = CString::new(name) else {
            gfx_warn!("[{:?}] contains interior NUL", name);
            return;
        };

        let info = {
            let mut info = vk::DebugUtilsObjectNameInfoEXT::default()
                .object_name(cname.as_c_str())
                .object_handle(object);
            info.object_type = object_type;
            info
        };

        // SAFETY: `object` is a live handle owned by `device`, and `info` borrows
        // `cname`, which outlives the call.
        let _ = unsafe { du.set_debug_utils_object_name(&info) };
    }

    pub(crate) fn name_buffer(&self, buffer: &Buffer, name: &str) {
        self.name(vk::ObjectType::BUFFER, buffer.vk, name);
    }

    pub(crate) fn name_image(&self, image: &Image, name: &str) {
        self.name(vk::ObjectType::IMAGE, image.vk, name);
    }

    pub(crate) fn name_image_view(&self, image_view: &ImageView, name: &str) {
        self.name(vk::ObjectType::IMAGE_VIEW, image_view.vk, name);
    }

    pub(crate) fn name_binary_semaphore(&self, sema: &BinarySemaphore, name: &str) {
        self.name(vk::ObjectType::SEMAPHORE, sema.vk, name);
    }

    pub(crate) fn name_timeline_semaphore(&self, sema: &TimelineSemaphore, name: &str) {
        self.name(vk::ObjectType::SEMAPHORE, sema.vk, name);
    }

    pub(crate) fn name_fence(&self, fence: &Fence, name: &str) {
        self.name(vk::ObjectType::FENCE, fence.vk, name);
    }

    pub(crate) fn name_pipeline_layout(&self, layout: &PipelineLayout, name: &str) {
        self.name(vk::ObjectType::PIPELINE_LAYOUT, layout.vk, name);
    }

    pub(crate) fn name_graphics_pipeline(&self, layout: &GraphicsPipeline, name: &str) {
        self.name(vk::ObjectType::PIPELINE, layout.vk, name);
    }

    pub(crate) fn name_compute_pipeline(&self, pipeline: &ComputePipeline, name: &str) {
        self.name(vk::ObjectType::PIPELINE, pipeline.vk, name);
    }

    pub(crate) fn name_shader_object(&self, shader: &ShaderObject, name: &str) {
        self.name(vk::ObjectType::SHADER_EXT, shader.vk, name);
    }

    pub(crate) fn name_sampler(&self, sampler: &Sampler, name: &str) {
        self.name(vk::ObjectType::SAMPLER, sampler.vk, name);
    }

    pub(crate) fn name_descriptor_pool(&self, pool: &DescriptorPool, name: &str) {
        self.name(vk::ObjectType::DESCRIPTOR_POOL, pool.vk, name);
    }

    pub(crate) fn name_descriptor_set(&self, set: &DescriptorSet, name: &str) {
        self.name(vk::ObjectType::DESCRIPTOR_SET, set.vk, name);
    }

    pub(crate) fn name_descriptor_set_layout(&self, layout: &DescriptorSetLayout, name: &str) {
        self.name(vk::ObjectType::DESCRIPTOR_SET_LAYOUT, layout.vk, name);
    }
}

