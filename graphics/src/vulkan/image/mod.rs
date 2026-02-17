use std::ptr::NonNull;
use std::sync::{Arc, Mutex};

use ash::vk;
use vk_mem::Alloc;

use crate::context::Context;
use crate::types::*;
use crate::util::logging::gfx_trace;

mod storage;
use storage::*;

#[derive(Debug, thiserror::Error)]
pub enum ImageDescriptionError {
    #[error("Image Extent invalid")]
    InvalidExtent([u32; 3]),
    #[error("Cubemap Extent not square")]
    CubeNotSquare([u32; 3]),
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
    #[error("Image memory is already mapped")]
    AlreadyMapped,
    #[error("Image memory isn't mapped")]
    NotMapped,
    #[error("Image memory isn't owned by the engine (swapchain image)")]
    NotOwned,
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
    pub image_description: ImageDescription,
    pub(crate) vk: vk::Image,
    memory: Arc<Mutex<ImageMemorySource>>,
}

impl ImageType {
    pub fn validate(&self, extent: [u32; 3]) -> Result<(), ImageDescriptionError> {
        if self.size <= 0 { return Err(ImageDescriptionError::InvalidArrayLayers(self.size)) }

        match self.dimension {
            ImageDimension::D1 => {
                if extent[1] != 1 || extent[2] != 1 {
                    return Err(ImageDescriptionError::InvalidExtent(extent));

                }
            }
            ImageDimension::D2 => {
                if extent[2] != 1 {
                    return Err(ImageDescriptionError::InvalidExtent(extent));
                }
            }
            ImageDimension::D3 => {
                if self.size != 1 {
                    return Err(ImageDescriptionError::InvalidArrayLayers(self.size));
                }
            }
            ImageDimension::Cube => {
                if extent[0] != extent[1] {
                    return Err(ImageDescriptionError::CubeNotSquare(extent));

                }
            }
        }

        Ok(())
    }
}

impl Image {
    pub fn new(context: &Context, cfg: &ImageDescription) -> Result<ImageHandle, ImageCreateError> {
        if cfg.extent.contains(&0) {
            return Err(
                ImageCreateError::ImageDescriptionError(ImageDescriptionError::InvalidExtent(cfg.extent))
            )
        }
        if cfg.mip_levels == 0 {
            return Err(
                ImageCreateError::ImageDescriptionError(ImageDescriptionError::ZeroMipLevels(cfg.mip_levels))
            );
        }

        cfg.image_type.validate(cfg.extent).map_err(ImageCreateError::ImageDescriptionError)?;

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
            .array_layers(cfg.image_type.num_layers())
            .samples(cfg.samples.into())
            .tiling(cfg.tiling.into())
            .usage(cfg.image_usage.into())
            .flags(cfg.image_type.vk_create_flags())
            .initial_layout(cfg.initial_layout.into())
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

        let mapped_ptr = NonNull::new(alloc_info.mapped_data.cast());

        let memory_description = ImageMemoryInfo {
            size:      alloc_info.size,
            offset:    alloc_info.offset,
            is_mapped: mapped_ptr.is_some(),
            mapped_ptr,
            is_mappable,
            is_coherent,
        };

        let memory = Arc::new(Mutex::new(ImageMemorySource::Owned(
            OwnedImageSource {
                allocation,
                memory_description,
                allocator: Arc::clone(&context.allocator),
            }
        )));

        let image = Self {
            vk: image,
            image_description: cfg.to_owned(),
            memory,
        };

        if let Some(name) = &cfg.name {
            context.debug_utils.name_image(&image, name.as_str());
        }

        Ok(context.resources.images.insert(image))
    }

    pub(crate) fn from_swapchain(context: &Context, vk: vk::Image, index: usize, cfg: &ImageDescription) -> Result<ImageHandle, ImageCreateError> {
        let memory = Arc::new(Mutex::new(ImageMemorySource::Swapchain(
            SwapchainImageSource { image_index: index }
        )));

        let image = Self {
            vk,
            image_description: cfg.to_owned(),
            memory
        };

        Ok(context.resources.images.insert(image))
    }

    pub fn memory_guard(&self) -> ImageMemorySourceGuard<'_> {
        let lock = self.memory.lock().expect("Mutex to lock!");
        ImageMemorySourceGuard::from_lock(lock)
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        let name = self.image_description.name.clone().unwrap_or("N/A".to_string());
        gfx_trace!("Dropped Image: {name}");

        let mut memory_guard = self.memory_guard();

        match &mut **memory_guard.inner_mut() {
            ImageMemorySource::Owned(owned) => {
                if owned.memory_description.is_mapped {
                    owned.unmap().expect("Mapped memory source to unmap!");
                }

                unsafe {
                    owned.allocator.vk.destroy_image(self.vk, &mut owned.allocation);
                }
            },
            ImageMemorySource::Swapchain(_swapchain) => {},
        }
    }
}

