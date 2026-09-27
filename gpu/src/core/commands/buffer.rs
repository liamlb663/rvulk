use std::sync::Arc;
use ash::vk;

use super::recording::Recording;
use crate::{context::Context, core::device::Device};

#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error("Vulkan error: {0}")]
    VulkanError(vk::Result),

    #[error("Incorrect amount of bindings provided configs={configs}, binds={binds}")]
    ColorCountMismatch { configs: usize, binds: usize },
    #[error("Color attachment image view handle was provided but not found (index {index})")]
    InvalidColorView { index: usize },
    #[error("Resolve is configured for color attachment {index}, but no resolve binding was provided")]
    MissingColorResolve { index: usize },
    #[error("Color resolve image view handle was provided but not found (index {index})")]
    InvalidColorResolve { index: usize },
    #[error("Depth/stencil image view handle was provided but not found")]
    InvalidDepthStencilView,
    #[error("Depth/stencil resolve is configured, but no resolve binding was provided")]
    MissingDepthStencilResolve,
    #[error("Depth/stencil resolve image view handle was provided but not found")]
    InvalidDepthStencilResolve,

    #[error("Invalid image handle")]
    InvalidImage,
    #[error("Invalid buffer handle")]
    InvalidBuffer,
    #[error("Invalid pipeline handle")]
    InvalidPipeline,
    #[error("Invalid shader object handle")]
    InvalidShaderObject,
    #[error("Invalid pipeline layout handle")]
    InvalidLayout,
    #[error("Invalid descriptor set handle")]
    InvalidDescriptorSet,

    #[error("Frame graph resource {id} does not exist")]
    InvalidGraphResource { id: usize },
    #[error("Frame graph resource {id} is not an image")]
    NotAnImage { id: usize },
    #[error("Frame graph resource {id} is not a buffer")]
    NotABuffer { id: usize },
    #[error("Frame graph output accessed outside of FrameGraph::execute")]
    NoFrameOutput,
}

pub struct CommandBuffer<'a> {
    device: &'a Arc<Device>,
    pub(crate) vk: vk::CommandBuffer,
}

impl<'a> CommandBuffer<'a> {
    pub(crate) fn new(device: &'a Arc<Device>, vk: vk::CommandBuffer) -> Self {
        Self { device, vk }
    }

    pub fn begin(self, context: &'a Context) -> Result<Recording<'a>, CommandError> {
        let info = vk::CommandBufferBeginInfo::default();
        // SAFETY: `self.vk` was allocated from a pool that was reset or freshly allocated, so
        // it is in the initial state.
        unsafe {
            self.device.vk.begin_command_buffer(self.vk, &info)
                .map_err(CommandError::VulkanError)?;
        }
        Ok(Recording::new(context, self.vk))
    }
}

