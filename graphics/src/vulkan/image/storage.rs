use std::ptr::NonNull;
use std::sync::{Arc, MutexGuard};

use crate::context::Context;
use crate::types::*;

use super::ImageMapError;

pub struct OwnedImageSource {
    pub(crate) allocation: vk_mem::Allocation,
    pub(crate) memory_description: ImageMemoryInfo,
    pub(crate) context: Arc<Context>,
}

impl OwnedImageSource {
    pub fn map(&mut self) -> Result<(), ImageMapError> {
        if !self.memory_description.is_mappable {
            return Err(ImageMapError::NotMappable);
        }

        if self.memory_description.is_mapped {
            return Err(ImageMapError::AlreadyMapped);
        }

        let ptr = {
            let raw_ptr = unsafe {
                self.context
                    .allocator
                    .vk
                    .map_memory(&mut self.allocation)
                    .map_err(ImageMapError::AllocationError)?
            };

            NonNull::new(raw_ptr.cast::<u8>())
        };

        self.memory_description.mapped_ptr = ptr;
        self.memory_description.is_mapped = true;

        Ok(())
    }

    pub fn unmap(&mut self) -> Result<(), ImageMapError> {
        if !self.memory_description.is_mappable {
            return Err(ImageMapError::NotMappable);
        }

        if !self.memory_description.is_mapped {
            return Err(ImageMapError::NotMapped);
        }

        unsafe {
            self.context.allocator.vk.unmap_memory(&mut self.allocation);
        }

        self.memory_description.mapped_ptr = None;
        self.memory_description.is_mapped = false;

        Ok(())
    }

    pub fn flush_mapped_range(
        &mut self,
        size: u64,
        offset: u64,
    ) -> Result<(), ImageMapError> {
        if !self.memory_description.is_mappable {
            return Err(ImageMapError::NotMappable);
        }

        if self.memory_description.is_coherent {
            return Ok(());
        }

        // validate range
        let alloc_size = self.memory_description.size;
        let end = offset.checked_add(size).ok_or(ImageMapError::InvalidDataSize(size, offset))?;
        if end > alloc_size {
            return Err(ImageMapError::InvalidDataSize(size, offset));
        }

        self.context
            .allocator
            .vk
            .flush_allocation(&self.allocation, offset, size)
            .map_err(ImageMapError::AllocationError)?;

        Ok(())
    }

    pub fn invalidate_mapped_range(
        &mut self,
        size: u64,
        offset: u64,
    ) -> Result<(), ImageMapError> {
        if !self.memory_description.is_mappable {
            return Err(ImageMapError::NotMappable);
        }

        if self.memory_description.is_coherent {
            return Ok(());
        }

        let alloc_size = self.memory_description.size;
        let end = offset.checked_add(size).ok_or(ImageMapError::InvalidDataSize(size, offset))?;
        if end > alloc_size {
            return Err(ImageMapError::InvalidDataSize(size, offset));
        }

        self.context
            .allocator
            .vk
            .invalidate_allocation(&self.allocation, offset, size)
            .map_err(ImageMapError::AllocationError)?;

        Ok(())
    }

    fn with_mapped_raw<R>(
        &mut self,
        f: impl FnOnce(NonNull<u8>, usize) -> R,
    ) -> Result<R, ImageMapError> {
        let (need_map, is_mappable) = {
            ( !self.memory_description.is_mapped, self.memory_description.is_mappable )
        };

        if !is_mappable {
            return Err(ImageMapError::NotMappable);
        }

        if need_map {
            self.map()?;
        }

        let (ptr, len) = {
            let ptr = self.memory_description.mapped_ptr
                .expect("mapped_ptr must be Some when is_mapped == true");
            let len = self.memory_description.size as usize;

            (ptr, len)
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
    ) -> Result<R, ImageMapError> {
        self.with_mapped_raw(|ptr, len| {
            let slice = unsafe { std::slice::from_raw_parts_mut(ptr.as_ptr(), len) };
            f(slice)
        })
    }

    pub fn with_mapped_typed<T, R>(
        &mut self,
        f: impl FnOnce(&mut [T]) -> R,
    ) -> Result<R, ImageMapError> {
        self.with_mapped_raw(|ptr_u8, byte_len| {
            use core::mem::{align_of, size_of};

            let align = align_of::<T>();
            let elem_size = size_of::<T>();

            if elem_size == 0 {
                // ZSTs don't make sense here.
                return Err(ImageMapError::ZeroSizedType);
            }

            if !(ptr_u8.as_ptr() as usize).is_multiple_of(align) {
                return Err(ImageMapError::InvalidAlignment(align));
            }

            if byte_len % elem_size != 0 {
                return Err(ImageMapError::InvalidElementCount(byte_len, elem_size));
            }

            let elem_count = byte_len / elem_size;

            let typed_slice: &mut [T] = unsafe {
                std::slice::from_raw_parts_mut(ptr_u8.as_ptr() as *mut T, elem_count)
            };

            Ok(f(typed_slice))
        })?
    }
}

pub struct SwapchainImageSource {
    pub image_index: u32,
}

pub enum ImageMemorySource {
    Owned(OwnedImageSource),
    Swapchain(SwapchainImageSource),
}

unsafe impl Send for ImageMemorySource {}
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
            _ => Err(ImageMemorySourceError::NotOwned),
        }
    }

    pub fn as_owned_mut(&mut self) -> Result<&mut OwnedImageSource, ImageMemorySourceError> {
        match self {
            ImageMemorySource::Owned(owned) => Ok(owned),
            _ => Err(ImageMemorySourceError::NotOwned),
        }
    }

    pub fn as_swapchain(&self) -> Result<&SwapchainImageSource, ImageMemorySourceError> {
        match self {
            ImageMemorySource::Swapchain(sc) => Ok(sc),
            _ => Err(ImageMemorySourceError::NotSwapchain),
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

