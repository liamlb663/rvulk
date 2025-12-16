use std::sync::Arc;

use ash::vk;
use vk_mem::Alloc;

use crate::context::Context;
use crate::types::*;

#[derive(Debug, thiserror::Error)]
pub enum ImageDescriptionError {
    #[error("Image Extent must be non-zero")]
    ExtentContainsZero,
    #[error("Mip Levels must be non-zero: {0}")]
    ZeroMipLevels(u32),
    #[error("Array Layers must be non-zero: {0}")]
    ZeroArrayLayers(u32),
    #[error("Array Layers invalid for it's image_type: {0}")]
    InvalidArrayLayers(u32),
}

#[derive(Debug, thiserror::Error)]
pub enum ImageCreateError {
    #[error("Error with Image Description: {0}")]
    ImageDescriptionError(ImageDescriptionError),
    #[error("Error with Image Allocation: {0}")]
    AllocationError(vk::Result),
}

#[derive(Debug, thiserror::Error)]
pub enum ImageMapError {
    #[error("Image memory is not mappable (HOST_VISIBLE not set)")]
    NotMappable,
    #[error("Allocator failed to map memory: {0}")]
    AllocationError(#[from] vk::Result),
    #[error("Incorrect Size and/or Offset given: ({0},{1})")]
    InvalidDataSize(u64,u64),
    #[error("Mapped pointer is not properly aligned for typed access: required alignment {0}")]
    InvalidAlignment(usize),
    #[error("Zero-sized types are not supported for typed mapped access")]
    ZeroSizedType,
    #[error("Buffer size {0} is not a multiple of element size {1}")]
    InvalidElementCount(usize, usize),
}

pub struct Image {
    pub(crate) vk: vk::Image,
    pub(crate) allocation: vk_mem::Allocation,
    context: Arc<Context>,
    pub image_description: ImageDescription,
    pub memory_description: ImageMemoryInfo,
}

impl Image {
    pub fn new(context: Arc<Context>, cfg: &ImageDescription) -> Result<Self, ImageCreateError> {
        if cfg.extent.iter().any(|e| *e == 0) {
            return Err(
                ImageCreateError::ImageDescriptionError(ImageDescriptionError::ExtentContainsZero)
            )
        }
        if cfg.mip_levels == 0 {
            return Err(
                ImageCreateError::ImageDescriptionError(ImageDescriptionError::ZeroMipLevels(cfg.mip_levels))
            );
        }
        if cfg.array_layers == 0 {
            return Err(
                ImageCreateError::ImageDescriptionError(ImageDescriptionError::ZeroArrayLayers(cfg.array_layers))
            );
        }

        if cfg.array_layers < cfg.image_type.min_array_layers() {
            return Err(
                ImageCreateError::ImageDescriptionError(ImageDescriptionError::InvalidArrayLayers(cfg.array_layers))
            );
        }

        let vk_extent = vk::Extent3D {
            width: cfg.extent[0],
            height: cfg.extent[1],
            depth: cfg.extent[2],
        };

        let image_info = vk::ImageCreateInfo::default()
            .image_type(cfg.image_type.vk_image_type())
            .format(cfg.format.into())
            .extent(vk_extent)
            .mip_levels(cfg.mip_levels)
            .array_layers(cfg.array_layers)
            .samples(cfg.samples.into())
            .tiling(cfg.tiling.into())
            .usage(cfg.image_usage.into())
            .flags(cfg.image_type.vk_create_flags())
            .initial_layout(cfg.initial_state.into())
            .sharing_mode(ash::vk::SharingMode::EXCLUSIVE);

        let alloc_create_info = cfg.memory_usage.allocation_info(cfg.memory_flags);

        let (image, allocation): (vk::Image, vk_mem::Allocation) = unsafe {
            context.allocator.vk.create_image(&image_info, &alloc_create_info)
                .map_err(ImageCreateError::AllocationError)?
        };

        let alloc_info = context.allocator.vk.get_allocation_info(&allocation);

        let mem_props = unsafe {
            context.instance.vk.get_physical_device_memory_properties(context.device.physical)
        };

        let property_flags = mem_props.memory_types[alloc_info.memory_type as usize].property_flags;
        let is_mappable = property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE);
        let is_coherent = property_flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT);

        let mapped_ptr = if alloc_info.mapped_data.is_null() {
            None
        } else {
            Some(alloc_info.mapped_data as *mut u8)
        };

        let memory_description = ImageMemoryInfo {
            size:          alloc_info.size,
            offset:        alloc_info.offset,
            is_mapped: mapped_ptr.is_some(),
            mapped_ptr: mapped_ptr,
            is_mappable,
            is_coherent,
        };

        Ok(Self {
            vk: image,
            allocation,
            context: context,
            image_description: cfg.to_owned(),
            memory_description,
        })
    }

    pub fn map(&mut self) -> Result<(), ImageMapError> {
        if !self.memory_description.is_mappable {
            return Err(ImageMapError::NotMappable);
        }

        let ptr = unsafe {
            self.context
                .allocator
                .vk
                .map_memory(&mut self.allocation)
                .map_err(ImageMapError::AllocationError)?
        };

        self.memory_description.mapped_ptr = Some(ptr);
        self.memory_description.is_mapped = true;

        Ok(())
    }

    pub fn unmap(&mut self) {
        unsafe {
            self.context.allocator.vk.unmap_memory(&mut self.allocation);
        }

        self.memory_description.mapped_ptr = None;
        self.memory_description.is_mapped = false;
    }

    /// Go right ahead dummy
    pub unsafe fn mapped_ptr(&mut self) -> Option<*mut u8> {
        return self.memory_description.mapped_ptr
    }

    pub fn flush_mapped_range(
        &self,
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
        &self,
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
        f: impl FnOnce(*mut u8, usize) -> R,
    ) -> Result<R, ImageMapError> {
        if !self.memory_description.is_mappable {
            return Err(ImageMapError::NotMappable);
        }

        let already_mapped = self.memory_description.is_mapped;
        if !already_mapped {
            self.map()?;
        }

        let ptr = self.memory_description
            .mapped_ptr
            .expect("mapped_ptr must be Some when is_mapped == true");

        let len = self.memory_description.size as usize;

        let result = f(ptr, len);

        if !already_mapped {
            self.unmap();
        }

        Ok(result)
    }

    pub fn with_mapped_bytes<R>(
        &mut self,
        f: impl FnOnce(&mut [u8]) -> R,
    ) -> Result<R, ImageMapError> {
        self.with_mapped_raw(|ptr, len| {
            let slice = unsafe { std::slice::from_raw_parts_mut(ptr, len) };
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

            if (ptr_u8 as usize) % align != 0 {
                return Err(ImageMapError::InvalidAlignment(align));
            }

            if byte_len % elem_size != 0 {
                return Err(ImageMapError::InvalidElementCount(byte_len, elem_size));
            }

            let elem_count = byte_len / elem_size;

            let typed_slice: &mut [T] = unsafe {
                std::slice::from_raw_parts_mut(ptr_u8 as *mut T, elem_count)
            };

            Ok(f(typed_slice))
        })?
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            self.context.allocator.vk.destroy_image(self.vk, &mut self.allocation);
        }
    }
}

