use std::marker::PhantomData;

use gpu::{
    context::Context,
    core::resources::buffer::Buffer,
    prelude::*,
};

use super::BufferError;
use crate::{ResourceManager, frame::PerFrame};

/// A host-visible buffer where the contents are cleared before each write.
/// Grows to fit if too small for a write.
pub struct DynamicBuffer<T: Copy> {
    handle:   Option<BufferHandle>,
    capacity: u64,
    len:      usize,
    usage:    BufferUsage,
    name:     Option<String>,
    _marker:  PhantomData<T>,
}

impl<T: Copy> DynamicBuffer<T> {
    #[must_use]
    pub fn new(usage: BufferUsage, name: &str) -> Self {
        Self::create(usage, Some(name.to_owned()))
    }

    #[must_use]
    pub fn unnamed(usage: BufferUsage) -> Self {
        Self::create(usage, None)
    }

    #[must_use]
    pub fn per_frame(rm: &ResourceManager, usage: BufferUsage, name: &str) -> PerFrame<Self> {
        PerFrame::new(rm, |slot| Self::create(usage, Some(format!("{name}[{slot}]"))))
    }

    fn create(usage: BufferUsage, name: Option<String>) -> Self {
        Self {
            handle:   None,
            capacity: 0,
            len:      0,
            usage,
            name,
            _marker:  PhantomData,
        }
    }

    pub fn replace(&mut self, ctx: &Context, data: &[T]) -> Result<(), BufferError> {
        self.len = 0;
        let size = size_of_val(data) as u64;
        if size == 0 {
            return Ok(());
        }

        let handle = match self.handle {
            Some(handle) if size <= self.capacity => handle,
            _ => self.grow(ctx, size)?,
        };

        ctx.resources.buffers.with(&handle, |b| b.memory_guard().write_slice(0, data))??;
        self.len = data.len();
        Ok(())
    }

    fn grow(&mut self, ctx: &Context, size: u64) -> Result<BufferHandle, BufferError> {
        self.release(ctx);
        let capacity = size.next_power_of_two();
        let handle = Buffer::new(ctx, &BufferDescription {
            name:              self.name.clone(),
            size:              capacity,
            minimum_alignment: None,
            buffer_usage:      self.usage,
            memory_usage:      MemoryUsage::CpuToGpu,
            memory_flags:      MemoryFlags::NONE,
        })?;
        self.handle = Some(handle);
        self.capacity = capacity;
        Ok(handle)
    }

    pub fn release(&mut self, ctx: &Context) {
        if let Some(handle) = self.handle.take() {
            let _ = ctx.resources.buffers.release(handle);
        }

        self.capacity = 0;
        self.len = 0;
    }

    #[inline] #[must_use]
    pub fn handle(&self) -> Option<BufferHandle> { self.handle }

    #[inline] #[must_use]
    pub fn len(&self) -> usize { self.len }

    #[inline] #[must_use]
    pub fn is_empty(&self) -> bool { self.len == 0 }

    #[inline] #[must_use]
    pub fn capacity_bytes(&self) -> u64 { self.capacity }
}

