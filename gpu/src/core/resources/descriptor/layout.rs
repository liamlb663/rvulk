use std::sync::Arc;

use ash::vk;

use crate::{context::Context, core::device::Device, prelude::*};

#[derive(Debug, thiserror::Error)]
pub enum DescriptorSetLayoutError {
    #[error("Descriptor set layout creation failed: {0}")]
    Create(vk::Result),
}

pub struct DescriptorSetLayout {
    pub(crate) vk: vk::DescriptorSetLayout,
    bindings: Vec<DescriptorBinding>,
    device: Arc<Device>,
    pub name: Option<String>,
}

impl DescriptorSetLayout {
    pub fn new(
        context:  &Context,
        bindings: impl IntoIterator<Item = DescriptorBinding>,
        name:     Option<String>,
    ) -> Result<DescriptorSetLayoutHandle, DescriptorSetLayoutError> {
        let descriptor_bindings: Vec<DescriptorBinding> = bindings.into_iter().collect();

        let bindings: Vec<vk::DescriptorSetLayoutBinding> = descriptor_bindings.iter().map(|b| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(b.binding)
                .descriptor_type(b.descriptor_type.into())
                .descriptor_count(b.count)
                .stage_flags(b.stages.into())
        }).collect();

        let binding_flags: Vec<vk::DescriptorBindingFlags> = descriptor_bindings.iter()
            .map(|b| b.flags.into())
            .collect();

        let has_update_after_bind = descriptor_bindings.iter()
            .any(|b| b.flags.contains(DescriptorBindingFlags::UPDATE_AFTER_BIND));

        let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default()
            .binding_flags(&binding_flags);

        let mut set_info = vk::DescriptorSetLayoutCreateInfo::default()
            .bindings(&bindings)
            .push_next(&mut flags_info);

        if has_update_after_bind {
            set_info = set_info.flags(vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL);
        }

        // SAFETY: `set_info` outlives the call.
        let vk_layout = unsafe {
            context.device.vk.create_descriptor_set_layout(&set_info, None)
                .map_err(DescriptorSetLayoutError::Create)?
        };

        let layout = Self {
            vk: vk_layout,
            bindings: descriptor_bindings,
            device: Arc::clone(&context.device),
            name,
        };

        if let Some(name) = &layout.name {
            context.debug_utils.name_descriptor_set_layout(&layout, name);
        }

        Ok(context.resources.descriptor_set_layouts.insert(layout))
    }

    #[inline] #[must_use]
    pub fn bindings(&self) -> &[DescriptorBinding] {
        &self.bindings
    }

    #[must_use]
    pub fn binding(&self, binding: u32) -> Option<&DescriptorBinding> {
        self.bindings.iter().find(|b| b.binding == binding)
    }

    /*
    #[must_use]
    pub fn dynamic_offset_count(&self) -> u32 {
        self.bindings.iter()
            .filter(|b| matches!(
                b.descriptor_type,
                DescriptorType::UniformBufferDynamic | DescriptorType::StorageBufferDynamic,
            ))
            .map(|b| b.count)
            .sum()
    }
    */

    /*
    #[must_use]
    pub fn pool_sizes(&self, set_count: u32) -> Vec<DescriptorPoolSize> {
        let mut sizes: Vec<DescriptorPoolSize> = Vec::new();
        for b in &self.bindings {
            let count = b.count * set_count;
            match sizes.iter_mut().find(|s| s.descriptor_type == b.descriptor_type) {
                Some(size) => size.count += count,
                None => sizes.push(DescriptorPoolSize { descriptor_type: b.descriptor_type, count }),
            }
        }
        sizes
    }
    */
}

impl Drop for DescriptorSetLayout {
    fn drop(&mut self) {
        // SAFETY: The arena only drops after handle holders
        unsafe { self.device.vk.destroy_descriptor_set_layout(self.vk, None) };
    }
}

