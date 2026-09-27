use std::ptr::NonNull;
use std::sync::Arc;
use parking_lot::{MappedMutexGuard, Mutex, MutexGuard};

use ash::vk;
use vk_mem::Alloc;

use crate::context::Context;
use crate::prelude::*;
use crate::util::logging::{gfx_trace, gfx_warn};

mod storage;
use storage::{ImageMemorySource, ImageMemorySourceError, OwnedImageSource, SwapchainImageSource};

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

impl ImageType {
    pub fn validate(&self, extent: [u32; 3]) -> Result<(), ImageDescriptionError> {
        if self.size == 0 { return Err(ImageDescriptionError::InvalidArrayLayers(self.size)) }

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

pub struct Image {
    pub image_description: ImageDescription,
    pub(crate) vk: vk::Image,
    memory: Arc<Mutex<ImageMemorySource>>,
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

        let queue_indices = &context.device.resource_queue_indices;
        let sharing_mode = if queue_indices.len() > 1 {
            vk::SharingMode::CONCURRENT
        } else {
            vk::SharingMode::EXCLUSIVE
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
            .sharing_mode(sharing_mode)
            .queue_family_indices(queue_indices);

        let alloc_create_info = cfg.memory_usage.allocation_info(cfg.memory_flags);

        // SAFETY: `image_info` and everything it points to outlive the call.
        let (image, allocation): (vk::Image, vk_mem::Allocation) = unsafe {
            context.allocator.vk.create_image(&image_info, &alloc_create_info)
                .map_err(ImageCreateError::AllocationError)?
        };

        let alloc_info = context.allocator.vk.get_allocation_info(&allocation);

        // SAFETY: `context.device.physical` was enumerated from `context.instance`, which is
        // alive.
        let mem_props = unsafe {
            context.instance.vk.get_physical_device_memory_properties(context.device.physical)
        };

        let property_flags = mem_props.memory_types[alloc_info.memory_type as usize].property_flags;
        let is_mappable = property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE);
        let is_coherent = property_flags.contains(vk::MemoryPropertyFlags::HOST_COHERENT);

        let mapped_ptr = NonNull::new(alloc_info.mapped_data.cast());
        let persistent = mapped_ptr.is_some();

        let memory_description = MemoryInfo {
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
                persistent,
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

    pub(crate) fn from_swapchain(context: &Context, vk: vk::Image, index: usize, cfg: &ImageDescription) -> ImageHandle {
        let memory = Arc::new(Mutex::new(ImageMemorySource::Swapchain(
            SwapchainImageSource { image_index: index }
        )));

        let image = Self {
            vk,
            image_description: cfg.to_owned(),
            memory
        };

        context.resources.images.insert(image)
    }

    pub fn memory_guard(&self) -> MutexGuard<'_, ImageMemorySource> {
        self.memory.lock()
    }

    // Mapped guards: the whole lock stays held, but the caller only sees the variant it asked for.
    pub fn owned_memory(&self) -> Result<MappedMutexGuard<'_, OwnedImageSource>, ImageMemorySourceError> {
        MutexGuard::try_map(self.memory.lock(), |m| m.as_owned_mut().ok())
            .map_err(|_| ImageMemorySourceError::NotOwned)
    }

    pub fn swapchain_memory(&self) -> Result<MappedMutexGuard<'_, SwapchainImageSource>, ImageMemorySourceError> {
        MutexGuard::try_map(self.memory.lock(), |m| match m {
            ImageMemorySource::Swapchain(sc) => Some(sc),
            ImageMemorySource::Owned(_) => None,
        })
        .map_err(|_| ImageMemorySourceError::NotSwapchain)
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        let name = self.image_description.name.clone().unwrap_or("N/A".to_string());
        gfx_trace!("Dropped Image: {name}");

        match &mut *self.memory_guard() {
            ImageMemorySource::Owned(owned) => {
                if owned.memory_description.is_mapped
                    && !owned.persistent
                    && let Err(e) = owned.unmap() {
                    gfx_warn!("Failed to unmap image {name}: {e}");
                }

                // SAFETY: the image and allocation were created together by this allocator. The
                // arena only drops us once the GPU timeline has passed the last frame that used
                // them.
                unsafe {
                    owned.allocator.vk.destroy_image(self.vk, &mut owned.allocation);
                }
            },
            ImageMemorySource::Swapchain(_swapchain) => {},
        }
    }
}

