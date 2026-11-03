use std::sync::Arc;

use ash::vk;

use crate::{context::Context, core::device::Device, prelude::*};

#[derive(Debug, thiserror::Error)]
pub enum DescriptorSetError {
    #[error("Descriptor pool handle is invalid")]
    InvalidPool,
    #[error("Descriptor set layout handle is invalid")]
    InvalidSetLayout,
    #[error("Descriptor pool is out of space")]
    PoolExhausted,
    #[error("Descriptor set allocation failed: {0}")]
    Allocate(vk::Result),
}

pub struct DescriptorSet {
    pub(crate) vk: vk::DescriptorSet,
    pub(crate) layout: DescriptorSetLayoutHandle,
    pub(crate) pool_handle: DescriptorPoolHandle,
    pool: vk::DescriptorPool,
    free_on_drop: bool,
    device: Arc<Device>,
    pub name: Option<String>,
}

impl DescriptorSet {
    pub fn new(
        context: &Context,
        pool:    DescriptorPoolHandle,
        layout:  DescriptorSetLayoutHandle,
        name:    Option<String>,
    ) -> Result<DescriptorSetHandle, DescriptorSetError> {
        let (pool_vk, free_on_drop) = context.resources.descriptor_pools
            .with(&pool, |p| (p.vk, p.allow_individual_free))
            .map_err(|_| DescriptorSetError::InvalidPool)?;

        let pools = &context.resources.descriptor_pools;
        let pool = pools.share(&pool).map_err(|_| DescriptorSetError::InvalidPool)?;

        let set_layouts = &context.resources.descriptor_set_layouts;
        let Ok(layout) = set_layouts.share(&layout) else {
            let _ = pools.release(pool);
            return Err(DescriptorSetError::InvalidSetLayout);
        };

        let allocated = set_layouts.with(&layout, |l| {
            let alloc_info = vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(pool_vk)
                .set_layouts(std::slice::from_ref(&l.vk));

            // SAFETY: `alloc_info` and everything it points to outlive the call.
            unsafe { context.device.vk.allocate_descriptor_sets(&alloc_info) }
        });

        let sets = match allocated {
            Ok(Ok(sets)) => sets,
            Ok(Err(e)) => {
                let _ = set_layouts.release(layout);
                let _ = pools.release(pool);
                return Err(match e {
                    vk::Result::ERROR_OUT_OF_POOL_MEMORY | vk::Result::ERROR_FRAGMENTED_POOL => {
                        DescriptorSetError::PoolExhausted
                    }
                    e => DescriptorSetError::Allocate(e),
                });
            }
            Err(_) => {
                let _ = set_layouts.release(layout);
                let _ = pools.release(pool);
                return Err(DescriptorSetError::InvalidSetLayout);
            }
        };

        let descriptor_set = Self {
            vk: sets[0],
            layout,
            pool_handle: pool,
            pool: pool_vk,
            free_on_drop,
            device: Arc::clone(&context.device),
            name,
        };

        if let Some(name) = &descriptor_set.name {
            context.debug_utils.name_descriptor_set(&descriptor_set, name);
        }

        Ok(context.resources.descriptor_sets.insert(descriptor_set))
    }

    #[inline] #[must_use]
    pub fn layout(&self) -> DescriptorSetLayoutHandle {
        self.layout
    }

    pub fn update(&self, context: &Context, writes: &[DescriptorWrite]) {
        struct Entry {
            binding: u32,
            array_element: u32,
            descriptor_type: vk::DescriptorType,
            buffer_range: Option<std::ops::Range<usize>>,
            image_range: Option<std::ops::Range<usize>>,
        }

        let mut buffer_infos: Vec<vk::DescriptorBufferInfo> = Vec::new();
        let mut image_infos: Vec<vk::DescriptorImageInfo> = Vec::new();

        let entries: Vec<Entry> = writes.iter().filter_map(|w| match w {
            DescriptorWrite::UniformBuffer { binding, array_element, buffer, offset, range }
            | DescriptorWrite::StorageBuffer { binding, array_element, buffer, offset, range }
            | DescriptorWrite::UniformBufferDynamic { binding, array_element, buffer, offset, range }
            | DescriptorWrite::StorageBufferDynamic { binding, array_element, buffer, offset, range } => {
                let descriptor_type = match w {
                    DescriptorWrite::UniformBuffer { .. }        => vk::DescriptorType::UNIFORM_BUFFER,
                    DescriptorWrite::StorageBuffer { .. }        => vk::DescriptorType::STORAGE_BUFFER,
                    DescriptorWrite::UniformBufferDynamic { .. } => vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC,
                    _                                            => vk::DescriptorType::STORAGE_BUFFER_DYNAMIC,
                };
                let vk_buf = context.resources.buffers.with(buffer, |b| b.vk).ok()?;
                let start = buffer_infos.len();
                buffer_infos.push(vk::DescriptorBufferInfo::default()
                    .buffer(vk_buf).offset(*offset).range(*range));
                Some(Entry {
                    binding: *binding,
                    array_element: *array_element,
                    descriptor_type,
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
                    descriptor_type: vk::DescriptorType::SAMPLED_IMAGE,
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
                    descriptor_type: vk::DescriptorType::STORAGE_IMAGE,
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
                    descriptor_type: vk::DescriptorType::SAMPLER,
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
                    descriptor_type: vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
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
                .descriptor_type(e.descriptor_type);
            if let Some(r) = &e.buffer_range { w = w.buffer_info(&buffer_infos[r.clone()]); }
            if let Some(r) = &e.image_range  { w = w.image_info(&image_infos[r.clone()]); }
            w
        }).collect();

        // SAFETY: `vk_writes` points into `buffer_infos`/`image_infos`, which outlive the call.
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

