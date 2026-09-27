use std::ptr::NonNull;
use std::sync::Arc;
use parking_lot::MutexGuard;

use crate::prelude::*;
use crate::core::device::allocator::Allocator;

pub struct OwnedImageSource {
    pub(crate) allocation: vk_mem::Allocation,
    pub(crate) memory_description: MemoryInfo,
    pub(crate) persistent: bool,
    pub(crate) allocator: Arc<Allocator>,
}

impl OwnedImageSource {
    pub fn map(&mut self) -> Result<(), MapError> {
        if !self.memory_description.is_mappable {
            return Err(MapError::NotMappable);
        }

        if self.memory_description.is_mapped {
            return Err(MapError::AlreadyMapped);
        }

        let ptr = {
            // SAFETY: `self.allocation` belongs to `self.allocator`, and `is_mapped` was
            // checked above so we don't map twice.
            let raw_ptr = unsafe {
                self.allocator
                    .vk
                    .map_memory(&mut self.allocation)
                    .map_err(MapError::AllocationError)?
            };

            NonNull::new(raw_ptr.cast::<u8>())
        };

        self.memory_description.mapped_ptr = ptr;
        self.memory_description.is_mapped = true;

        Ok(())
    }

    pub fn unmap(&mut self) -> Result<(), MapError> {
        if !self.memory_description.is_mappable {
            return Err(MapError::NotMappable);
        }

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

        self.memory_description.mapped_ptr = None;
        self.memory_description.is_mapped = false;

        Ok(())
    }

    pub fn flush_mapped_range(
        &mut self,
        size: u64,
        offset: u64,
    ) -> Result<(), MapError> {
        if !self.memory_description.is_mappable {
            return Err(MapError::NotMappable);
        }

        if self.memory_description.is_coherent {
            return Ok(());
        }

        // validate range
        let alloc_size = self.memory_description.size;
        let end = offset.checked_add(size).ok_or(MapError::InvalidDataSize(size, offset))?;
        if end > alloc_size {
            return Err(MapError::InvalidDataSize(size, offset));
        }

        self.allocator
            .vk
            .flush_allocation(&self.allocation, offset, size)
            .map_err(MapError::AllocationError)?;

        Ok(())
    }

    pub fn invalidate_mapped_range(
        &mut self,
        size: u64,
        offset: u64,
    ) -> Result<(), MapError> {
        if !self.memory_description.is_mappable {
            return Err(MapError::NotMappable);
        }

        if self.memory_description.is_coherent {
            return Ok(());
        }

        let alloc_size = self.memory_description.size;
        let end = offset.checked_add(size).ok_or(MapError::InvalidDataSize(size, offset))?;
        if end > alloc_size {
            return Err(MapError::InvalidDataSize(size, offset));
        }

        self.allocator
            .vk
            .invalidate_allocation(&self.allocation, offset, size)
            .map_err(MapError::AllocationError)?;

        Ok(())
    }

    fn with_mapped_raw<R>(
        &mut self,
        f: impl FnOnce(NonNull<u8>, usize) -> R,
    ) -> Result<R, MapError> {
        let (need_map, is_mappable) = {
            ( !self.memory_description.is_mapped, self.memory_description.is_mappable )
        };

        if !is_mappable {
            return Err(MapError::NotMappable);
        }

        let size = self.memory_description.size;
        let len = usize::try_from(size).map_err(|_| MapError::InvalidDataSize(0, size))?;

        if need_map {
            self.map()?;
        }

        let Some(ptr) = self.memory_description.mapped_ptr else {
            return Err(MapError::NotMapped);
        };

        let result = f(ptr, len);

        if need_map {
            self.unmap()?;
        }

        Ok(result)
    }

    pub fn with_mapped_bytes<R>(
        &mut self,
        f: impl FnOnce(&mut [u8]) -> R,
    ) -> Result<R, MapError> {
        self.with_mapped_raw(|ptr, len| {
            // SAFETY: `with_mapped_raw` passes the mapped base pointer and its full length.
            // `&mut self` makes this the only live view.
            let slice = unsafe { std::slice::from_raw_parts_mut(ptr.as_ptr(), len) };
            f(slice)
        })
    }

    pub fn with_mapped_typed<T, R>(
        &mut self,
        f: impl FnOnce(&mut [T]) -> R,
    ) -> Result<R, MapError> {
        self.with_mapped_raw(|ptr_u8, byte_len| {
            use core::mem::{align_of, size_of};

            let align = align_of::<T>();
            let elem_size = size_of::<T>();

            if elem_size == 0 {
                // ZSTs don't make sense here.
                return Err(MapError::ZeroSizedType);
            }

            if !(ptr_u8.as_ptr() as usize).is_multiple_of(align) {
                return Err(MapError::InvalidAlignment(align));
            }

            if byte_len % elem_size != 0 {
                return Err(MapError::InvalidElementCount(byte_len, elem_size));
            }

            let elem_count = byte_len / elem_size;

            // SAFETY: the pointer is non-null, aligned for `T` (checked above), and covers
            // `elem_count * size_of::<T>()` mapped bytes. Callers must only use `T` types that
            // are valid for any bit pattern.
            let typed_slice: &mut [T] = unsafe {
                std::slice::from_raw_parts_mut(ptr_u8.as_ptr().cast::<T>(), elem_count)
            };

            Ok(f(typed_slice))
        })?
    }
}

pub struct SwapchainImageSource {
    pub image_index: usize,
}

pub enum ImageMemorySource {
    Owned(OwnedImageSource),
    Swapchain(SwapchainImageSource),
}

// SAFETY: the owned variant's raw `mapped_ptr` is the only non-Send field. It points into this
// allocation, VMA is internally synchronised, and `Image` hands out access through a `Mutex`.
unsafe impl Send for ImageMemorySource {}
// SAFETY: shared access never touches the mapping. Every read or write of the mapped memory
// goes through `&mut self`.
unsafe impl Sync for ImageMemorySource {}

#[derive(Debug)]
pub enum ImageMemorySourceError {
    NotOwned,
    NotSwapchain,
}

impl ImageMemorySource {
    pub fn as_owned(&self) -> Result<&OwnedImageSource, ImageMemorySourceError> {
        match self {
            ImageMemorySource::Owned(owned) => Ok(owned),
            ImageMemorySource::Swapchain(_) => Err(ImageMemorySourceError::NotOwned),
        }
    }

    pub fn as_owned_mut(&mut self) -> Result<&mut OwnedImageSource, ImageMemorySourceError> {
        match self {
            ImageMemorySource::Owned(owned) => Ok(owned),
            ImageMemorySource::Swapchain(_) => Err(ImageMemorySourceError::NotOwned),
        }
    }

    pub fn as_swapchain(&self) -> Result<&SwapchainImageSource, ImageMemorySourceError> {
        match self {
            ImageMemorySource::Swapchain(sc) => Ok(sc),
            ImageMemorySource::Owned(_) => Err(ImageMemorySourceError::NotSwapchain),
        }
    }
}

pub struct ImageMemorySourceGuard<'a> {
    inner: MutexGuard<'a, ImageMemorySource>,
}

impl<'a> ImageMemorySourceGuard<'a> {
    pub fn from_lock(lock: MutexGuard<'a, ImageMemorySource>) -> Self {
        Self { inner: lock }
    }

    pub fn as_owned(&self) -> Result<&OwnedImageSource, ImageMemorySourceError> {
        self.inner.as_owned()
    }

    pub fn as_owned_mut(&mut self) -> Result<&mut OwnedImageSource, ImageMemorySourceError> {
        self.inner.as_owned_mut()
    }

    pub fn as_swapchain(&self) -> Result<&SwapchainImageSource, ImageMemorySourceError> {
        self.inner.as_swapchain()
    }

    pub(crate) fn _inner(&self) -> &MutexGuard<'_, ImageMemorySource> {
        &self.inner
    }

    pub(crate) fn inner_mut(&mut self) -> &mut MutexGuard<'a, ImageMemorySource> {
        &mut self.inner
    }
}
