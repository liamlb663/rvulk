use std::{ptr::NonNull, sync::{Arc, MutexGuard}};

use crate::{prelude::*, core::device::allocator::Allocator};

pub struct BufferMemory {
    pub(crate) allocation: vk_mem::Allocation,
    pub(crate) memory_description: MemoryInfo,
    pub(crate) allocator: Arc<Allocator>,
}

unsafe impl Send for BufferMemory {}
unsafe impl Sync for BufferMemory {}

impl BufferMemory {
    fn check_range(&self, offset: u64, size: u64) -> Result<(), MapError> {
        let total = self.memory_description.size;

        if size == 0 {
            return Ok(());
        }

        match offset.checked_add(size) {
            Some(end) if end <= total => Ok(()),
            _ => Err(MapError::InvalidDataSize(offset, size)),
        }

    }

    pub fn map(&mut self) -> Result<NonNull<u8>, MapError> {
        if !self.memory_description.is_mappable {
            return Err(MapError::NotMappable);
        }
        if self.memory_description.is_mapped {
            return Err(MapError::AlreadyMapped);
        }


        let ptr = unsafe { self.allocator.vk.map_memory(&mut self.allocation)? };
        let nn = NonNull::new(ptr).expect("VMA map_memory returned null pointer");

        self.memory_description.is_mapped = true;
        self.memory_description.mapped_ptr = Some(nn);

        Ok(nn)
    }

    pub fn unmap(&mut self) -> Result<(), MapError> {
        if !self.memory_description.is_mapped {
            return Err(MapError::NotMapped);

        }

        unsafe {
            self.allocator.vk.unmap_memory(&mut self.allocation);
        }

        self.memory_description.is_mapped = false;
        self.memory_description.mapped_ptr = None;
        Ok(())
    }

    fn ensure_mapped(&mut self) -> Result<NonNull<u8>, MapError> {
        if !self.memory_description.is_mappable {
            return Err(MapError::NotMappable);
        }

        if !self.memory_description.is_mapped {
            self.map()?;
        }

        self.memory_description

            .mapped_ptr
            .map(std::ptr::NonNull::cast)
            .ok_or(MapError::NotMapped)
    }

    pub fn write_bytes(&mut self, offset: u64, data: &[u8]) -> Result<(), MapError> {
        self.check_range(offset, data.len() as u64)?;

        let base = self.ensure_mapped()?;

        unsafe {
            let dst = base.as_ptr().add(offset as usize);
            std::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
        }

        Ok(())
    }

    pub fn write_slice<T: Copy>(&mut self, offset: u64, data: &[T]) -> Result<(), MapError> {
        let elem_size = std::mem::size_of::<T>();
        if elem_size == 0 {
            return Err(MapError::ZeroSizedType);
        }

        let byte_len = elem_size
            .checked_mul(data.len())
            .ok_or(MapError::InvalidDataSize(offset, u64::MAX))?;

        self.check_range(offset, byte_len as u64)?;

        let align = std::mem::align_of::<T>();
        if !(offset as usize).is_multiple_of(align) {
            return Err(MapError::InvalidAlignment(align));

        }

        let base = self.ensure_mapped()?;

        unsafe {
            let dst = base.as_ptr().add(offset as usize).cast::<T>();
            std::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
        }

        Ok(())
    }

    pub fn read_bytes(&mut self, offset: u64, out: &mut [u8]) -> Result<(), MapError> {
        self.check_range(offset, out.len() as u64)?;

        // Make GPU writes visible to the CPU on non-coherent memory.
        self.invalidate(offset, out.len() as u64)?;

        let base = self.ensure_mapped()?;

        unsafe {
            let src = base.as_ptr().add(offset as usize);
            std::ptr::copy_nonoverlapping(src, out.as_mut_ptr(), out.len());
        }

        Ok(())
    }

    pub fn flush(&mut self, offset: u64, size: u64) -> Result<(), MapError> {
        self.check_range(offset, size)?;

        if self.memory_description.is_coherent {
            return Ok(());

        }

        self.allocator
            .vk
            .flush_allocation(&self.allocation, offset, size)?;

        Ok(())
    }

    pub fn invalidate(&mut self, offset: u64, size: u64) -> Result<(), MapError> {
        self.check_range(offset, size)?;
        if self.memory_description.is_coherent {
            return Ok(());
        }

        self.allocator
            .vk
            .invalidate_allocation(&self.allocation, offset, size)?;

        Ok(())
    }
}

pub struct BufferMemoryGuard<'a> {
    lock: MutexGuard<'a, BufferMemory>,
}

impl<'a> BufferMemoryGuard<'a> {
    pub fn from_lock(lock: MutexGuard<'a, BufferMemory>) -> Self {
        Self { lock }
    }

    pub fn inner(&self) -> &BufferMemory {
        &self.lock
    }

    pub fn inner_mut(&mut self) -> &mut BufferMemory {
        &mut self.lock
    }

    pub fn info(&self) -> &MemoryInfo {
        &self.lock.memory_description
    }

    pub fn map(&mut self) -> Result<NonNull<u8>, MapError> {
        self.lock.map()
    }

    pub fn unmap(&mut self) -> Result<(), MapError> {
        self.lock.unmap()
    }

    pub fn write_bytes(&mut self, offset: u64, data: &[u8]) -> Result<(), MapError> {
        self.lock.write_bytes(offset, data)
    }

    pub fn write_slice<T: Copy>(&mut self, offset: u64, data: &[T]) -> Result<(), MapError> {
        self.lock.write_slice(offset, data)
    }

    pub fn read_bytes(&mut self, offset: u64, out: &mut [u8]) -> Result<(), MapError> {
        self.lock.read_bytes(offset, out)
    }

    pub fn flush(&mut self, offset: u64, size: u64) -> Result<(), MapError> {
        self.lock.flush(offset, size)
    }

    pub fn invalidate(&mut self, offset: u64, size: u64) -> Result<(), MapError> {
        self.lock.invalidate(offset, size)
    }
}
