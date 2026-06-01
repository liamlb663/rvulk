use std::marker::PhantomData;
use std::sync::Arc;

use graphics::{
    context::Context,
    core::resources::buffer::Buffer,
    prelude::*,
};

pub struct FrameData<T: Copy> {
    buffers: [BufferHandle; super::FRAMES_IN_FLIGHT],
    _marker: PhantomData<T>,
}

impl<T: Copy> FrameData<T> {
    pub fn new(ctx: &Arc<Context>, name: Option<&str>) -> anyhow::Result<Self> {
        let size = std::mem::size_of::<T>() as u64;

        let make = |i: usize| -> anyhow::Result<BufferHandle> {
            Ok(Buffer::new(ctx, &BufferDescription {
                name:              name.map(|n| format!("{n}[{i}]").into()),
                size,
                minimum_alignment: None,
                buffer_usage:      BufferUsage::UNIFORM_BUFFER,
                memory_usage:      MemoryUsage::CpuToGpu,
                memory_flags:      MemoryFlags::NONE,
            })?)
        };

        Ok(Self {
            buffers: [make(0)?, make(1)?],
            _marker: PhantomData,
        })
    }

    pub fn write(
        &self,
        ctx:         &Arc<Context>,
        frame_index: usize,
        data:        &T,
    ) -> anyhow::Result<()> {
        ctx.resources.buffers.with(&self.current(frame_index), |b| {
            b.memory_guard().write_slice(0, std::slice::from_ref(data))
        })??;
        Ok(())
    }

    pub fn current(&self, frame_index: usize) -> BufferHandle {
        self.buffers[frame_index % super::FRAMES_IN_FLIGHT]
    }
}
