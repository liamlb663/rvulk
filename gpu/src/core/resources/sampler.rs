use std::sync::Arc;

use ash::vk;

use crate::{context::Context, prelude::*, util::logging::gfx_trace, core::device::Device};

#[derive(Debug, thiserror::Error)]
pub enum SamplerError {
    #[error("Sampler creation failed: {0}")]
    CreationError(vk::Result),
}

pub struct Sampler {
    pub vk: vk::Sampler,
    device: Arc<Device>,
    pub name: Option<String>,
}

impl Sampler {
    pub fn new(context: &Context, info: &SamplerInfo) -> Result<SamplerHandle, SamplerError> {
        let (anisotropy_enable, max_anisotropy) = match info.max_anisotropy {
            Some(v) => (true, v),
            None    => (false, 1.0),
        };

        let create_info = vk::SamplerCreateInfo::default()
            .mag_filter(info.mag_filter.into())
            .min_filter(info.min_filter.into())
            .mipmap_mode(info.mip_mode.into())
            .address_mode_u(info.address_u.into())
            .address_mode_v(info.address_v.into())
            .address_mode_w(info.address_w.into())
            .mip_lod_bias(info.mip_lod_bias)
            .anisotropy_enable(anisotropy_enable)
            .max_anisotropy(max_anisotropy)
            .compare_enable(false)
            .min_lod(info.min_lod)
            .max_lod(info.max_lod)
            .border_color(info.border_color.into())
            .unnormalized_coordinates(false);

        // SAFETY: `create_info` and everything it points to outlive the call.
        let vk_sampler = unsafe {
            context.device.vk.create_sampler(&create_info, None)
        }.map_err(SamplerError::CreationError)?;

        let sampler = Self {
            vk: vk_sampler,
            device: Arc::clone(&context.device),
            name: info.name.clone(),
        };

        if let Some(name) = &info.name {
            context.debug_utils.name_sampler(&sampler, name);
        }

        Ok(context.resources.samplers.insert(sampler))
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        let name = self.name.clone().unwrap_or("N/A".to_string());
        gfx_trace!("Dropped Sampler: {name}");

        // SAFETY: `self.vk` was created from `self.device`, which we keep alive. The arena only
        // drops us once the GPU timeline has passed the last frame that used it.
        unsafe { self.device.vk.destroy_sampler(self.vk, None) }
    }
}
