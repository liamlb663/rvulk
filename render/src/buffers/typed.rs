use std::marker::PhantomData;

use gpu::prelude::*;

use crate::{ResourceError, ResourceManager};

#[derive(Clone, Copy)]
pub struct TypedBuffer<T: Copy> {
    handle:  BufferHandle,
    _marker: PhantomData<fn() -> T>,
}

impl<T: Copy> TypedBuffer<T> {
    pub const RANGE: u64 = size_of::<T>() as u64;

    pub fn create(
        rm:      &ResourceManager,
        initial: &T,
        usage:   BufferUsage,
        memory:  MemoryUsage,
        name:    Option<&str>,
    ) -> Result<Self, ResourceError> {
        let handle = rm.create_buffer(std::slice::from_ref(initial), usage, memory, name)?;
        Ok(Self { handle, _marker: PhantomData })
    }

    pub fn write(self, rm: &ResourceManager, data: &T) -> Result<(), ResourceError> {
        rm.write_host(self.handle, std::slice::from_ref(data))
    }

    pub fn release(self, rm: &ResourceManager) {
        let _ = rm.ctx.resources.buffers.release(self.handle);
    }

    #[inline] #[must_use]
    pub fn handle(self) -> BufferHandle { self.handle }
}

