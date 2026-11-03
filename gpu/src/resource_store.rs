use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;
use crate::util::logging::gfx_warn;

use crate::core::resources::{
    buffer::Buffer,
    image::Image,
    image_view::ImageView,
    sampler::Sampler,
    descriptor::{
        layout::DescriptorSetLayout,
        pool::DescriptorPool,
        set::DescriptorSet,
    },
};
use crate::core::pipelines::{
    layout::PipelineLayout,
    raster::GraphicsPipeline,
    compute::ComputePipeline,
    shader_object::ShaderObject,
};

// Key Types
pub struct ResourceStore {
    pub buffers: DeferredArena<BufferKey, Buffer>,
    pub images: DeferredArena<ImageKey, Image>,
    pub image_views: DeferredArena<ImageViewKey, ImageView>,
    pub samplers: DeferredArena<SamplerKey, Sampler>,
    pub pipeline_layouts: DeferredArena<PipelineLayoutKey, PipelineLayout>,
    pub graphics_pipelines: DeferredArena<GraphicsPipelineKey, GraphicsPipeline>,
    pub compute_pipelines: DeferredArena<ComputePipelineKey, ComputePipeline>,
    pub shader_objects: DeferredArena<ShaderObjectKey, ShaderObject>,
    pub descriptor_pools: DeferredArena<DescriptorPoolKey, DescriptorPool>,
    pub descriptor_sets: DeferredArena<DescriptorSetKey, DescriptorSet>,
    pub descriptor_set_layouts: DeferredArena<DescriptorSetLayoutKey, DescriptorSetLayout>,
    next_submission: Arc<AtomicU64>,
}

impl Default for ResourceStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ResourceStore {
    #[must_use]
    pub fn new() -> Self {
        let next_submission = Arc::new(AtomicU64::new(0));
        let clock = &next_submission;

        Self {
            buffers: DeferredArena::new(Arc::clone(clock)),
            images: DeferredArena::new(Arc::clone(clock)),
            image_views: DeferredArena::new(Arc::clone(clock)),
            samplers: DeferredArena::new(Arc::clone(clock)),
            pipeline_layouts: DeferredArena::new(Arc::clone(clock)),
            graphics_pipelines: DeferredArena::new(Arc::clone(clock)),
            compute_pipelines: DeferredArena::new(Arc::clone(clock)),
            shader_objects: DeferredArena::new(Arc::clone(clock)),
            descriptor_pools: DeferredArena::new(Arc::clone(clock)),
            descriptor_sets: DeferredArena::new(Arc::clone(clock)),
            descriptor_set_layouts: DeferredArena::new(Arc::clone(clock)),
            next_submission,
        }
    }

    pub fn begin_submission(&self) -> u64 {
        self.next_submission.fetch_add(1, Ordering::AcqRel)
    }

    pub fn free_ready(&self, completed: u64) {
        // Views before images
        for view in self.image_views.collect_ready(completed) {
            let _ = self.images.release(view.image);
            drop(view);
        }
        drop(self.images.collect_ready(completed));
        drop(self.samplers.collect_ready(completed));
        drop(self.buffers.collect_ready(completed));
        // Pipeline layouts and sets before the set layouts
        for layout in self.pipeline_layouts.collect_ready(completed) {
            self.release_set_layouts(&layout);
            drop(layout);
        }
        drop(self.graphics_pipelines.collect_ready(completed));
        drop(self.compute_pipelines.collect_ready(completed));
        drop(self.shader_objects.collect_ready(completed));
        for set in self.descriptor_sets.collect_ready(completed) {
            let _ = self.descriptor_set_layouts.release(set.layout);
            let _ = self.descriptor_pools.release(set.pool_handle);
            drop(set);
        }
        drop(self.descriptor_pools.collect_ready(completed));
        drop(self.descriptor_set_layouts.collect_ready(completed));
    }

    fn release_set_layouts(&self, layout: &PipelineLayout) {
        for &set_layout in &layout.set_layout_handles {
            let _ = self.descriptor_set_layouts.release(set_layout);
        }
    }

    /// # Safety
    /// Drops all resources immediately.
    pub unsafe fn force_drop_all(&self) {
        // Shutdown hook for debug purposes. This will catch all resources not dropped correctly
        // (aka if a resource holder were to shutdown without dropping it's resources it'll end up
        // here)

        // Released but not yet collected; the GPU is idle by now.
        self.free_ready(u64::MAX);

        let image_views_left = self.image_views.collect_all();
        for view in image_views_left {
            gfx_warn!("Image View: {:?} not properly released!",
                view.name.clone().unwrap_or("[unnamed]".into()));

            let _ = self.images.release(view.image);
            drop(view);
        }

        // Release the image references from the leaked views
        drop(self.images.collect_ready(u64::MAX));

        let images_left = self.images.collect_all();
        for image in images_left {
            gfx_warn!("Image: {:?} not properly released!",
                image.image_description.name.clone().unwrap_or("[unnamed]".into()));

            drop(image);
        }

        let samplers_left = self.samplers.collect_all();
        for sampler in samplers_left {
            gfx_warn!("Sampler: {:?} not properly released!",
                sampler.name.clone().unwrap_or("[unnamed]".into()));

            drop(sampler);
        }

        let buffers_left = self.buffers.collect_all();
        for buffer in buffers_left {
            gfx_warn!("Buffer: {:?} not properly released!",
                buffer.buffer_description.name.clone().unwrap_or("[unnamed]".into()));

            drop(buffer);
        }

        let layouts_left = self.pipeline_layouts.collect_all();
        for layout in layouts_left {
            gfx_warn!("PipelineLayout: {:?} not properly released!",
                layout.name.clone().unwrap_or("[unnamed]".into()));

            self.release_set_layouts(&layout);
            drop(layout);
        }

        let gfx_pipelines_left = self.graphics_pipelines.collect_all();
        for gfx_pipeline in gfx_pipelines_left {
            gfx_warn!("Graphics Pipeline: {:?} not properly released!",
                gfx_pipeline.name.clone().unwrap_or("[unnamed]".into()));

            drop(gfx_pipeline);
        }

        let compute_pipelines_left = self.compute_pipelines.collect_all();
        for compute_pipeline in compute_pipelines_left {
            gfx_warn!("Compute Pipeline: {:?} not properly released!",
                compute_pipeline.name.clone().unwrap_or("[unnamed]".into()));

            drop(compute_pipeline);
        }

        let shader_objects_left = self.shader_objects.collect_all();
        for shader in shader_objects_left {
            gfx_warn!("Shader Object: {:?} not properly released!",
                shader.name.clone().unwrap_or("[unnamed]".into()));

            drop(shader);
        }

        // Sets before pools
        let descriptor_sets_left = self.descriptor_sets.collect_all();
        for set in descriptor_sets_left {
            gfx_warn!("Descriptor Set: {:?} not properly released!",
                set.name.clone().unwrap_or("[unnamed]".into()));

            let _ = self.descriptor_set_layouts.release(set.layout);
            let _ = self.descriptor_pools.release(set.pool_handle);
            drop(set);
        }

        let descriptor_pools_left = self.descriptor_pools.collect_all();
        for pool in descriptor_pools_left {
            gfx_warn!("Descriptor Pool: {:?} not properly released!",
                pool.name.clone().unwrap_or("[unnamed]".into()));

            drop(pool);
        }

        // Release the set layout references from leaked layouts and sets
        drop(self.descriptor_set_layouts.collect_ready(u64::MAX));

        let set_layouts_left = self.descriptor_set_layouts.collect_all();
        for layout in set_layouts_left {
            gfx_warn!("Descriptor Set Layout: {:?} not properly released!",
                layout.name.clone().unwrap_or("[unnamed]".into()));

            drop(layout);
        }
    }
}

impl Drop for ResourceStore {
    fn drop(&mut self) {
        // SAFETY: the store only drops with the last `Arc<Context>`, so nothing can
        // reference these resources any more. The GPU must be idle by then; `Context`
        // doesn't wait itself, so its owner has to (e.g. `Device::wait_idle`).
        unsafe { self.force_drop_all() };
    }
}

