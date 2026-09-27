use std::path::PathBuf;
use std::sync::{Arc, Mutex};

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
        resources::buffer::{Buffer, BufferCreateError},
        sync::fence::{Fence, FenceError},
    },
    prelude::*,
};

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
}

pub struct ResourceManager {
    ctx:            Arc<Context>,
    compiler:       ShaderCompiler,
    uploader:       Mutex<Uploader>,
    pipeline_cache: PipelineCache,
    cache_path:     Option<PathBuf>,
}

impl ResourceManager {
    pub fn new(ctx: &Arc<Context>, cache_path: Option<PathBuf>) -> Result<Self, ResourceError> {
        let uploader = Uploader::new(ctx)?;

        let pipeline_cache = match &cache_path {
            Some(path) => PipelineCache::load(ctx, path)?,
            None       => PipelineCache::new(ctx)?,
        };

        Ok(Self {
            ctx:      Arc::clone(ctx),
            compiler: ShaderCompiler::new(),
            uploader: Mutex::new(uploader),
            pipeline_cache,
            cache_path,
        })
    }

    #[inline] pub fn ctx(&self)            -> &Arc<Context>   { &self.ctx }
    #[inline] pub fn compiler(&self)       -> &ShaderCompiler { &self.compiler }
    #[inline] pub fn pipeline_cache(&self) -> &PipelineCache  { &self.pipeline_cache }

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

        let mappable = self.ctx.resources.buffers.with(&handle, |b| {
            b.memory_guard().info().is_mappable
        })?;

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
                // The uploader resets its pool and fence before every copy, so
                // state left behind by a panicked holder is harmless.
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .copy(&self.ctx, staging, handle, size)?;

            // there is a fence in copy making this safe
            self.ctx.resources.buffers.destroy_next(staging)?;
        }

        Ok(handle)
    }

    fn write_host<T: Copy>(&self, handle: BufferHandle, data: &[T]) -> Result<(), ResourceError> {
        self.ctx.resources.buffers.with(&handle, |b| {
            b.memory_guard().write_slice(0, data)
        })??;
        Ok(())
    }
}

impl Drop for ResourceManager {
    fn drop(&mut self) {
        if let Err(e) = self.save_pipeline_cache() {
            tracing::warn!(target: "gfx", "Failed to save pipeline cache: {e}");
        }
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

    fn copy(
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
}

