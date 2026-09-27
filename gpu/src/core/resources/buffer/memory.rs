use std::{ptr::NonNull, sync::Arc};
use parking_lot::MutexGuard;

use crate::{prelude::*, core::device::allocator::Allocator};

pub struct BufferMemory {
    pub(crate) allocation: vk_mem::Allocation,
    pub(crate) memory_description: MemoryInfo,
    pub(crate) persistent: bool,
    pub(crate) allocator: Arc<Allocator>,
}

// SAFETY: the raw `mapped_ptr` is the only non-Send field. It points into this allocation, VMA
// is internally synchronised, and `Buffer` hands out access through a `Mutex`.
unsafe impl Send for BufferMemory {}
// SAFETY: shared access never touches the mapping. Every read or write of the mapped memory
// goes through `&mut self`.
unsafe impl Sync for BufferMemory {}

impl BufferMemory {
    /// Checks `offset..offset + size` lies inside the allocation and returns `offset` as a
    /// host-addressable `usize`.
    fn check_range(&self, offset: u64, size: u64) -> Result<usize, MapError> {
        let total = self.memory_description.size;
        let host_offset =
            usize::try_from(offset).map_err(|_| MapError::InvalidDataSize(offset, size))?;

        if size == 0 {
            return Ok(host_offset);
        }

        match offset.checked_add(size) {
            Some(end) if end <= total => Ok(host_offset),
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


        // SAFETY: `self.allocation` belongs to `self.allocator`, and `is_mapped` was checked
        // above so we don't map twice.
        let ptr = unsafe { self.allocator.vk.map_memory(&mut self.allocation)? };
        let nn = NonNull::new(ptr).ok_or(MapError::NullMapping)?;

        self.memory_description.is_mapped = true;
        self.memory_description.mapped_ptr = Some(nn);

        Ok(nn)
    }

    pub fn unmap(&mut self) -> Result<(), MapError> {
        if !self.memory_description.is_mapped {
            return Err(MapError::NotMapped);
        }
        if self.persistent {
            return Err(MapError::PersistentlyMapped);
        }

        // SAFETY: `is_mapped` was checked above, so this balances the earlier `map_memory`.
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
        let host_offset = self.check_range(offset, data.len() as u64)?;

        let base = self.ensure_mapped()?;
        let dst = base.as_ptr().wrapping_add(host_offset);

        // SAFETY: `check_range` proved `offset..offset + data.len()` lies inside the
        // mapped allocation, and `data` is host memory so the two can't overlap.
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len()) };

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

        let host_offset = self.check_range(offset, byte_len as u64)?;

        let align = std::mem::align_of::<T>();
        if !host_offset.is_multiple_of(align) {
            return Err(MapError::InvalidAlignment(align));

        }

        let base = self.ensure_mapped()?;
        let dst = base.as_ptr().wrapping_add(host_offset);

        // SAFETY: `check_range` proved `offset..offset + byte_len` lies inside the
        // mapped allocation, and `data` is host memory so the two can't overlap.
        // Copying as bytes means the mapping needn't be aligned for `T`.
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr().cast::<u8>(), dst, byte_len) };

        Ok(())
    }

    pub fn read_bytes(&mut self, offset: u64, out: &mut [u8]) -> Result<(), MapError> {
        let host_offset = self.check_range(offset, out.len() as u64)?;

        // Make GPU writes visible to the CPU on non-coherent memory.
        self.invalidate(offset, out.len() as u64)?;

        let base = self.ensure_mapped()?;
        let src = base.as_ptr().wrapping_add(host_offset);

        // SAFETY: `check_range` proved `offset..offset + out.len()` lies inside the
        // mapped allocation, and `out` is host memory so the two can't overlap.
        unsafe { std::ptr::copy_nonoverlapping(src, out.as_mut_ptr(), out.len()) };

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
