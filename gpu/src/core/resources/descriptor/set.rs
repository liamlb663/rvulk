use std::sync::Arc;

use ash::vk;

use crate::{context::Context, core::device::Device, prelude::*};

#[derive(Debug, thiserror::Error)]
pub enum DescriptorSetError {
    #[error("Descriptor pool handle is invalid")]
    InvalidPool,
    #[error("Pipeline layout handle is invalid")]
    InvalidLayout,
    #[error("Set index {0} is out of range for the provided layout")]
    SetIndexOutOfRange(u32),
    #[error("Descriptor set allocation failed: {0}")]
    Allocate(vk::Result),
}

pub struct DescriptorSet {
    pub(crate) vk: vk::DescriptorSet,
    pool: vk::DescriptorPool,
    free_on_drop: bool,
    device: Arc<Device>,
    pub name: Option<String>,
}

impl DescriptorSet {
    pub fn new(context: &Context, info: &DescriptorSetInfo) -> Result<DescriptorSetHandle, DescriptorSetError> {
        let (pool_vk, free_on_drop) = context.resources.descriptor_pools
            .with(&info.pool, |p| (p.vk, p.allow_individual_free))
            .map_err(|_| DescriptorSetError::InvalidPool)?;

        let set_layout = context.resources.pipeline_layouts
            .with(&info.layout, |l| l.set_layouts.get(info.set_index as usize).copied())
            .map_err(|_| DescriptorSetError::InvalidLayout)?
            .ok_or(DescriptorSetError::SetIndexOutOfRange(info.set_index))?;

        let alloc_info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(pool_vk)
            .set_layouts(std::slice::from_ref(&set_layout));

        // SAFETY: `alloc_info` and everything it points to outlive the call.
        let sets = unsafe {
            context.device.vk.allocate_descriptor_sets(&alloc_info)
                .map_err(DescriptorSetError::Allocate)?
        };

        let descriptor_set = Self {
            vk: sets[0],
            pool: pool_vk,
            free_on_drop,
            device: Arc::clone(&context.device),
            name: info.name.clone(),
        };

        if let Some(name) = &info.name {
            context.debug_utils.name_descriptor_set(&descriptor_set, name);
        }

        Ok(context.resources.descriptor_sets.insert(descriptor_set))
    }

    pub fn update(&self, context: &Context, writes: &[DescriptorWrite]) {
        struct Entry {
            binding: u32,
            array_element: u32,
            ty: vk::DescriptorType,
            buffer_range: Option<std::ops::Range<usize>>,
            image_range: Option<std::ops::Range<usize>>,
        }

        let mut buffer_infos: Vec<vk::DescriptorBufferInfo> = Vec::new();
        let mut image_infos: Vec<vk::DescriptorImageInfo> = Vec::new();

        let entries: Vec<Entry> = writes.iter().filter_map(|w| match w {
            DescriptorWrite::UniformBuffer { binding, array_element, buffer, offset, range } => {
                let vk_buf = context.resources.buffers.with(buffer, |b| b.vk).ok()?;
                let start = buffer_infos.len();
                buffer_infos.push(vk::DescriptorBufferInfo::default()
                    .buffer(vk_buf).offset(*offset).range(*range));
                Some(Entry {
                    binding: *binding,
                    array_element: *array_element,
                    ty: vk::DescriptorType::UNIFORM_BUFFER,
                    buffer_range: Some(start..buffer_infos.len()),
                    image_range: None,
                })
            },
            DescriptorWrite::StorageBuffer { binding, array_element, buffer, offset, range } => {
                let vk_buf = context.resources.buffers.with(buffer, |b| b.vk).ok()?;
                let start = buffer_infos.len();
                buffer_infos.push(vk::DescriptorBufferInfo::default()
                    .buffer(vk_buf).offset(*offset).range(*range));
                Some(Entry {
                    binding: *binding,
                    array_element: *array_element,
                    ty: vk::DescriptorType::STORAGE_BUFFER,
                    buffer_range: Some(start..buffer_infos.len()),
                    image_range: None,
                })
            },
            DescriptorWrite::SampledImage { binding, array_element, view, layout } => {
                let vk_view = context.resources.image_views.with(view, |v| v.vk).ok()?;
                let start = image_infos.len();
                image_infos.push(vk::DescriptorImageInfo::default()
                    .image_view(vk_view).image_layout((*layout).into()));
                Some(Entry {
                    binding: *binding,
                    array_element: *array_element,
                    ty: vk::DescriptorType::SAMPLED_IMAGE,
                    buffer_range: None,
                    image_range: Some(start..image_infos.len()),
                })
            },
            DescriptorWrite::StorageImage { binding, array_element, view, layout } => {
                let vk_view = context.resources.image_views.with(view, |v| v.vk).ok()?;
                let start = image_infos.len();
                image_infos.push(vk::DescriptorImageInfo::default()
                    .image_view(vk_view).image_layout((*layout).into()));
                Some(Entry {
                    binding: *binding,
                    array_element: *array_element,
                    ty: vk::DescriptorType::STORAGE_IMAGE,
                    buffer_range: None,
                    image_range: Some(start..image_infos.len()),
                })
            },
            DescriptorWrite::Sampler { binding, array_element, sampler } => {
                let vk_sampler = context.resources.samplers.with(sampler, |s| s.vk).ok()?;
                let start = image_infos.len();
                image_infos.push(vk::DescriptorImageInfo::default().sampler(vk_sampler));
                Some(Entry {
                    binding: *binding,
                    array_element: *array_element,
                    ty: vk::DescriptorType::SAMPLER,
                    buffer_range: None,
                    image_range: Some(start..image_infos.len()),
                })
            },
            DescriptorWrite::CombinedImageSampler { binding, array_element, sampler, view, layout } => {
                let vk_sampler = context.resources.samplers.with(sampler, |s| s.vk).ok()?;
                let vk_view = context.resources.image_views.with(view, |v| v.vk).ok()?;
                let start = image_infos.len();
                image_infos.push(vk::DescriptorImageInfo::default()
                    .sampler(vk_sampler).image_view(vk_view).image_layout((*layout).into()));
                Some(Entry {
                    binding: *binding,
                    array_element: *array_element,
                    ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    buffer_range: None,
                    image_range: Some(start..image_infos.len()),
                })
            },
        }).collect();

        let vk_writes: Vec<vk::WriteDescriptorSet> = entries.iter().map(|e| {
            let mut w = vk::WriteDescriptorSet::default()
                .dst_set(self.vk)
                .dst_binding(e.binding)
                .dst_array_element(e.array_element)
                .descriptor_type(e.ty);
            if let Some(r) = &e.buffer_range { w = w.buffer_info(&buffer_infos[r.clone()]); }
            if let Some(r) = &e.image_range  { w = w.image_info(&image_infos[r.clone()]); }
            w
        }).collect();

        // SAFETY: `vk_writes` points into `buffer_infos`/`image_infos`, which outlive the call,
        // and every handle was looked up live from the store.
        unsafe { context.device.vk.update_descriptor_sets(&vk_writes, &[]); }
    }
}

impl Drop for DescriptorSet {
    fn drop(&mut self) {
        if self.free_on_drop {
            // SAFETY: `free_on_drop` is only set when the pool has `FREE_DESCRIPTOR_SET`. The
            // arena drops sets before their pools, once the GPU is done with them.
            unsafe {
                self.device.vk.free_descriptor_sets(self.pool, &[self.vk]).ok();
            }
        }
    }
}

