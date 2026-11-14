use std::marker::PhantomData;
use std::sync::Arc;

use smallvec::SmallVec;

use gpu::{
    context::Context,
    core::resources::buffer::Buffer,
    prelude::*,
};

use super::BindingError;
use crate::ResourceManager;

pub struct UniformBuffer<T: Copy> {
    ctx:       Arc<Context>,
    buffers:   SmallVec<[BufferHandle; 3]>,
    is_static: bool,
    _marker:   PhantomData<T>,
}

impl<T: Copy> UniformBuffer<T> {
    const SIZE: u64 = std::mem::size_of::<T>() as u64;

    pub fn new(rm: &ResourceManager, name: &str) -> Result<Self, BindingError> {
        create_per_frame(rm, Some(name))
    }

    pub fn unnamed(rm: &ResourceManager) -> Result<Self, BindingError> {
        create_per_frame(rm, None)
    }

    pub fn new_static(rm: &ResourceManager, data: &T, name: &str) -> Result<Self, BindingError> {
        create_static(rm, data, Some(name))
    }

    pub fn unnamed_static(rm: &ResourceManager, data: &T) -> Result<Self, BindingError> {
        create_static(rm, data, None)
    }

    pub fn write(&self, frame_index: usize, data: &T) -> Result<(), BindingError> {
        if self.is_static {
            return Err(BindingError::StaticUniformWrite);
        }

        self.ctx.resources.buffers.with(&self.buffer(frame_index), |b| {
            b.memory_guard().write_slice(0, std::slice::from_ref(data))
        })??;

        Ok(())
    }

    #[inline] #[must_use]
    pub fn buffer(&self, frame_index: usize) -> BufferHandle {
        self.buffers[frame_index % self.buffers.len()]
    }

    #[inline] #[must_use]
    pub fn copies(&self) -> usize { self.buffers.len() }

    #[inline] #[must_use]
    pub const fn size(&self) -> u64 { Self::SIZE }
}

impl<T: Copy> Drop for UniformBuffer<T> {
    fn drop(&mut self) {
        for &buffer in &self.buffers {
            let _ = self.ctx.resources.buffers.release(buffer);
        }
    }
}

fn create_per_frame<T: Copy>(rm: &ResourceManager, name: Option<&str>) -> Result<UniformBuffer<T>, BindingError> {
    // Built up in place so `Drop` releases any buffers already created if a later one fails.
    let mut uniform = UniformBuffer {
        ctx:       Arc::clone(&rm.ctx),
        buffers:   SmallVec::new(),
        is_static: false,
        _marker:   PhantomData,
    };

    for i in 0..rm.frames_in_flight() {
        uniform.buffers.push(Buffer::new(&rm.ctx, &BufferDescription {
            name:              name.map(|n| format!("{n}[{i}]")),
            size:              UniformBuffer::<T>::SIZE,
            minimum_alignment: None,
            buffer_usage:      BufferUsage::UNIFORM_BUFFER,
            memory_usage:      MemoryUsage::CpuToGpu,
            memory_flags:      MemoryFlags::NONE,
        })?);
    }

    Ok(uniform)
}

fn create_static<T: Copy>(rm: &ResourceManager, data: &T, name: Option<&str>) -> Result<UniformBuffer<T>, BindingError> {
    let buffer = rm.create_buffer(
        std::slice::from_ref(data),
        BufferUsage::UNIFORM_BUFFER,
        MemoryUsage::GpuOnly,
        name,
    )?;

    Ok(UniformBuffer {
        ctx:       Arc::clone(&rm.ctx),
        buffers:   SmallVec::from_slice(&[buffer]),
        is_static: true,
        _marker:   PhantomData,
    })
}

