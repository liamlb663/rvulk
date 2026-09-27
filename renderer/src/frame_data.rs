use std::marker::PhantomData;
use std::sync::Arc;

use gpu::{
    context::Context,
    core::resources::buffer::{Buffer, BufferCreateError},
    prelude::*,
};

#[derive(Debug, thiserror::Error)]
pub enum FrameDataCreateError {
    #[error("Failed to create uniform buffer: {0}")]
    Buffer(#[from] BufferCreateError),
}

#[derive(Debug, thiserror::Error)]
pub enum FrameDataWriteError {
    #[error("Invalid buffer handle: {0}")]
    InvalidHandle(#[from] ArenaError),
    #[error("Failed to write to mapped memory: {0}")]
    Map(MapError),
}

pub struct FrameData<T: Copy, const N: usize> {
    buffers: [BufferHandle; N],
    _marker: PhantomData<T>,
}

impl<T: Copy, const N: usize> FrameData<T, N> {
    pub fn new(ctx: &Arc<Context>, name: Option<&str>) -> Result<Self, FrameDataCreateError> {
        let size = std::mem::size_of::<T>() as u64;

        // length is always N by construction (Vec built from 0..N).
        let buffers: [BufferHandle; N] = (0..N)
            .map(|i| Buffer::new(ctx, &BufferDescription {
                name:              name.map(|n| format!("{n}[{i}]")),
                size,
                minimum_alignment: None,
                buffer_usage:      BufferUsage::UNIFORM_BUFFER,
                memory_usage:      MemoryUsage::CpuToGpu,
                memory_flags:      MemoryFlags::NONE,
            }))
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .unwrap_or_else(|_| unreachable!());

        Ok(Self { buffers, _marker: PhantomData })
    }

    pub fn write(
        &self,
        ctx:         &Arc<Context>,
        frame_index: usize,
        data:        &T,
    ) -> Result<(), FrameDataWriteError> {
        ctx.resources.buffers.with(&self.current(frame_index), |b| {
            b.memory_guard().write_slice(0, std::slice::from_ref(data))
        })?
        .map_err(FrameDataWriteError::Map)
    }

    #[must_use]
    pub fn current(&self, frame_index: usize) -> BufferHandle {
        self.buffers[frame_index % N]
    }
}

