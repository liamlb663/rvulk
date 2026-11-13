use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::sync::Arc;
use parking_lot::Mutex;

use gpu::{
    context::Context,
    core::{
        commands::{
            buffer::CommandError,
            pool::{CommandPool, CommandPoolCreateInfo, CommandPoolError},
            submit::{SubmitError, SubmitInfo},
        },
        device::QueueType,
        pipelines::{
            cache::{PipelineCache, PipelineCacheError},
            shaders::compile::ShaderCompiler,
        },
        resources::{
            buffer::{Buffer, BufferCreateError},
            image::ImageCreateError,
            image_view::ImageViewError,
        },
        sync::fence::{Fence, FenceError},
    },
    prelude::*,
};

use crate::{assets::AssetStore, descriptors::{BlockSizing, HeapAllocator}};

#[derive(Debug, thiserror::Error)]
pub enum ResourceError {
    #[error("Failed to create buffer: {0}")]
    Buffer(#[from] BufferCreateError),
    #[error("Buffer handle was invalid: {0}")]
    Arena(#[from] ArenaError),
    #[error("Failed to map/upload buffer memory: {0}")]
    Map(#[from] MapError),
    #[error("Command recording error: {0}")]
    Command(#[from] CommandError),
    #[error("Command pool error: {0}")]
    Pool(#[from] CommandPoolError),
    #[error("Queue submit error: {0}")]
    Submit(#[from] SubmitError),
    #[error("Fence error: {0}")]
    Fence(#[from] FenceError),
    #[error("Pipeline cache error: {0}")]
    PipelineCache(#[from] PipelineCacheError),
    #[error("Push constant size {requested} must be a multiple of 4 and at most the device's {max}")]
    PushConstantSize { requested: u32, max: u32 },
    #[error("Push constant stages must not be empty")]
    PushConstantStages,
    #[error("Failed to create image: {0}")]
    Image(#[from] ImageCreateError),
    #[error("Failed to create image view: {0}")]
    ImageView(#[from] ImageViewError),
}

pub struct ResourceManager {
    pub ctx:            Arc<Context>,
    pub assets:         ManuallyDrop<AssetStore>,
    pub compiler:       ShaderCompiler,
    pub pipeline_cache: PipelineCache,
    pub descriptors:    HeapAllocator,
    frames_in_flight: u32,
    push_constant_size: u32,
    push_constant_stages: ShaderStages,
    uploader:       Mutex<Uploader>,
    cache_path:     Option<PathBuf>,
}

impl ResourceManager {
    pub fn new(
        ctx:              &Arc<Context>,
        frames_in_flight: u32,
        cache_path:       Option<PathBuf>,
    ) -> Result<Self, ResourceError> {
        let uploader = Uploader::new(ctx)?;

        let pipeline_cache = match &cache_path {
            Some(path) => PipelineCache::load(ctx, path)?,
            None       => PipelineCache::new(ctx)?,
        };

        Ok(Self {
            ctx:      Arc::clone(ctx),
            assets:   ManuallyDrop::new(AssetStore::new()),
            compiler: ShaderCompiler::new(),
            pipeline_cache,
            descriptors: HeapAllocator::new(ctx, BlockSizing::default()),
            frames_in_flight: frames_in_flight.max(1),
            push_constant_size: 128,
            push_constant_stages: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
            uploader: Mutex::new(uploader),
            cache_path,
        })
    }

    #[inline] #[must_use]
    pub fn frames_in_flight(&self) -> u32 { self.frames_in_flight }

    pub fn with_push_constant_size(mut self, size: u32) -> Result<Self, ResourceError> {
        let max = self.ctx.device.properties.limits.max_push_constants_size;
        if !size.is_multiple_of(4) || size > max {
            return Err(ResourceError::PushConstantSize { requested: size, max });
        }
        self.push_constant_size = size;
        Ok(self)
    }

    pub fn with_push_constant_stages(mut self, stages: ShaderStages) -> Result<Self, ResourceError> {
        if stages.is_empty() {
            return Err(ResourceError::PushConstantStages);
        }
        self.push_constant_stages = stages;
        Ok(self)
    }

    #[inline] #[must_use]
    pub fn push_constant_size(&self) -> u32 { self.push_constant_size }

    #[inline] #[must_use]
    pub fn push_constant_stages(&self) -> ShaderStages { self.push_constant_stages }

    #[inline] #[must_use]
    pub fn push_constant_ranges(&self) -> [PushConstantRange; 1] {
        [ PushConstantRange {
            stages: self.push_constant_stages,
            offset: 0,
            size: self.push_constant_size
        } ]
    }

    pub fn save_pipeline_cache(&self) -> std::io::Result<()> {
        match &self.cache_path {
            Some(path) => self.pipeline_cache.save(path),
            None       => Ok(()),
        }
    }

    pub fn create_buffer<T: Copy>(
        &self,
        data:         &[T],
        usage:        BufferUsage,
        memory_usage: MemoryUsage,
        name:         Option<&str>,
    ) -> Result<BufferHandle, ResourceError> {
        let size = std::mem::size_of_val(data) as u64;

        let handle = Buffer::new(&self.ctx, &BufferDescription {
            name:              name.map(String::from),
            size,
            minimum_alignment: None,
            buffer_usage:      usage | BufferUsage::COPY_DST,
            memory_usage,
            memory_flags:      MemoryFlags::NONE,
        })?;

        let mappable = self.ctx.resources.buffers.get(&handle)?.memory_guard().info().is_mappable;

        if mappable {
            self.write_host(handle, data)?;
        } else {
            let staging = Buffer::new(&self.ctx, &BufferDescription {
                name:              Some(format!("{}_staging", name.unwrap_or("buffer"))),
                size,
                minimum_alignment: None,
                buffer_usage:      BufferUsage::COPY_SRC,
                memory_usage:      MemoryUsage::CpuToGpu,
                memory_flags:      MemoryFlags::NONE,
            })?;
            self.write_host(staging, data)?;

            self.uploader
                .lock()
                .copy_buffer(&self.ctx, staging, handle, size)?;

            // there is a fence in copy making this safe
            self.ctx.resources.buffers.release(staging)?;
        }

        Ok(handle)
    }

    pub fn upload_image(
        &self,
        image:      ImageHandle,
        data:       &[u8],
        regions:    &[BufferImageCopy],
        old_layout: ImageLayout,
        new_layout: ImageLayout,
    ) -> Result<(), ResourceError> {
        let (name, aspect, mips, layers) = self.ctx.resources.images.with(&image, |img| {
            let desc = &img.image_description;
            (desc.name.clone(), desc.format.aspect(), desc.mip_levels, desc.image_type.num_layers())
        })?;

        let staging = Buffer::new(&self.ctx, &BufferDescription {
            name:              Some(format!("{}_staging", name.as_deref().unwrap_or("image"))),
            size:              data.len() as u64,
            minimum_alignment: None,
            buffer_usage:      BufferUsage::COPY_SRC,
            memory_usage:      MemoryUsage::CpuToGpu,
            memory_flags:      MemoryFlags::NONE,
        })?;

        let uploaded = self.write_host(staging, data).and_then(|()| {
            let barrier = || ImageBarrier::new(image, aspect).with_subresource(0, mips, 0, layers);
            self.uploader.lock().copy_image(&self.ctx, staging, image, regions, [
                barrier().with_layouts(old_layout, ImageLayout::CopyDst)
                    .with_src(SyncPoint::NONE)
                    .with_dst(SyncPoint::TRANSFER_WRITE),
                barrier().with_layouts(ImageLayout::CopyDst, new_layout)
                    .with_src(SyncPoint::TRANSFER_WRITE)
                    .with_dst(SyncPoint::NONE),
            ])
        });

        // copy_image waits on its fence, so the staging buffer is no longer in use
        let _ = self.ctx.resources.buffers.release(staging);
        uploaded
    }

    fn write_host<T: Copy>(&self, handle: BufferHandle, data: &[T]) -> Result<(), ResourceError> {
        self.ctx.resources.buffers.get(&handle)?.memory_guard().write_slice(0, data)?;
        Ok(())
    }
}

impl Drop for ResourceManager {
    fn drop(&mut self) {
        if let Err(e) = self.save_pipeline_cache() {
            tracing::warn!(target: "gfx", "Failed to save pipeline cache: {e}");
        }

        // SAFETY: this is the end of the manager's life, so `assets` is
        // dropped exactly once and never touched again. Dropping it here, while `ctx` is
        // still held, lets each asset destroy its GPU resources through the context.
        unsafe { ManuallyDrop::drop(&mut self.assets); }
    }
}

struct Uploader {
    pool:  CommandPool,
    fence: Fence,
}

impl Uploader {
    fn new(ctx: &Arc<Context>) -> Result<Self, ResourceError> {
        let mut pool = CommandPool::new(ctx, CommandPoolCreateInfo {
            queue:     ctx.device.queues.get_queue(QueueType::Transfer),
            transient: true,
        })?;
        pool.allocate_primary_buffers(1)?;

        let fence = Fence::new(ctx)?.with_name("resource_upload_fence");

        Ok(Self { pool, fence })
    }

    fn copy_buffer(
        &mut self,
        ctx:  &Context,
        src:  BufferHandle,
        dst:  BufferHandle,
        size: u64,
    ) -> Result<(), ResourceError> {
        self.pool.reset()?;
        self.fence.reset()?;

        let mut bufs = self.pool.buffers_mut();
        let mut rec  = bufs.get(0).begin(ctx)?;
        rec.copy_buffer(&src, &dst, &[BufferCopy { src_offset: 0, dst_offset: 0, size }])?;
        let cb_done = rec.end()?;

        ctx.device.queues
            .get_queue(QueueType::Transfer)
            .submit(
                &ctx.device,
                &[SubmitInfo {
                    wait_semaphores:   &[],
                    command_buffers:   &[&cb_done],
                    signal_semaphores: &[],
                }],
                Some(&self.fence),
            )?;

        self.fence.wait(u64::MAX)?;
        Ok(())
    }

    fn copy_image(
        &mut self,
        ctx:      &Context,
        src:      BufferHandle,
        dst:      ImageHandle,
        regions:  &[BufferImageCopy],
        barriers: [ImageBarrier; 2],
    ) -> Result<(), ResourceError> {
        self.pool.reset()?;
        self.fence.reset()?;

        let [before, after] = barriers;
        let mut bufs = self.pool.buffers_mut();
        let mut rec  = bufs.get(0).begin(ctx)?;

        rec.pipeline_barrier(&[before])?;
        rec.copy_buffer_to_image(&src, &dst, ImageLayout::CopyDst, regions)?;
        rec.pipeline_barrier(&[after])?;

        let cb_done = rec.end()?;

        ctx.device.queues
            .get_queue(QueueType::Transfer)
            .submit(
                &ctx.device,
                &[SubmitInfo {
                    wait_semaphores:   &[],
                    command_buffers:   &[&cb_done],
                    signal_semaphores: &[],
                }],
                Some(&self.fence),
            )?;

        self.fence.wait(u64::MAX)?;
        Ok(())
    }
}

