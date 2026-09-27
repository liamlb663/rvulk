use std::sync::Arc;

use ash::vk;

use crate::{context::Context, core::device::Device, prelude::*};

#[derive(Debug, thiserror::Error)]
pub enum PipelineLayoutError {
    #[error("Error creating descriptor set layout: {0}")]
    SetLayout(vk::Result),
    #[error("Error creating pipeline layout: {0}")]
    Layout(vk::Result),
}

pub struct PipelineLayout {
    pub(crate) vk: vk::PipelineLayout,
    pub(crate) set_layouts: Vec<vk::DescriptorSetLayout>,
    pub(crate) push_constant_ranges: Vec<vk::PushConstantRange>,
    device: Arc<Device>,
    pub name: Option<String>,
}

impl PipelineLayout {
    pub fn new(context: &Context, info: &PipelineLayoutInfo) -> Result<PipelineLayoutHandle, PipelineLayoutError> {
        let mut set_layouts = Vec::with_capacity(info.set_layouts.len());

        for set in &info.set_layouts {
            let bindings: Vec<vk::DescriptorSetLayoutBinding> = set.bindings.iter().map(|b| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(b.binding)
                    .descriptor_type(b.descriptor_type.into())
                    .descriptor_count(b.count)
                    .stage_flags(b.stages.into())
            }).collect();

            let binding_flags: Vec<vk::DescriptorBindingFlags> = set.bindings.iter()
                .map(|b| b.flags.into())
                .collect();

            let has_update_after_bind = set.bindings.iter()
                .any(|b| b.flags.contains(DescriptorBindingFlags::UPDATE_AFTER_BIND));

            let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default()
                .binding_flags(&binding_flags);

            let mut set_info = vk::DescriptorSetLayoutCreateInfo::default()
                .bindings(&bindings)
                .push_next(&mut flags_info);

            if has_update_after_bind {
                set_info = set_info.flags(vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL);
            }

            // SAFETY: `set_info` and everything it points to outlive the call.
            let set_layout = unsafe {
                context.device.vk.create_descriptor_set_layout(&set_info, None)
                    .map_err(PipelineLayoutError::SetLayout)?
            };

            set_layouts.push(set_layout);
        }

        let push_constant_ranges: Vec<vk::PushConstantRange> = info.push_constants.iter().map(|r| {
            vk::PushConstantRange::default()
                .stage_flags(r.stages.into())
                .offset(r.offset)
                .size(r.size)
        }).collect();

        let layout_info = vk::PipelineLayoutCreateInfo::default()
            .set_layouts(&set_layouts)
            .push_constant_ranges(&push_constant_ranges);

        // SAFETY: `layout_info` and everything it points to outlive the call.
        let layout = unsafe {
            context.device.vk.create_pipeline_layout(&layout_info, None)
                .map_err(PipelineLayoutError::Layout)?
        };

        let pipeline_layout = Self {
            vk: layout,
            set_layouts,
            push_constant_ranges,
            device: Arc::clone(&context.device),
            name: info.name.clone(),
        };

        if let Some(name) = &info.name {
            context.debug_utils.name_pipeline_layout(&pipeline_layout, name);
        }

        Ok(context.resources.pipeline_layouts.insert(pipeline_layout))
    }
}

impl Drop for PipelineLayout {
    fn drop(&mut self) {
        // SAFETY: the layout and its set layouts were created from `self.device`,
        // which we keep alive. The arena only drops us once the GPU timeline has
        // passed the frame that last used them.
        unsafe { self.device.vk.destroy_pipeline_layout(self.vk, None) };
        for &set_layout in &self.set_layouts {
            // SAFETY: as above; each set layout is owned by this pipeline layout.
            unsafe { self.device.vk.destroy_descriptor_set_layout(set_layout, None) };
        }
    }
}

#[derive(Debug, Default)]
pub struct PipelineLayoutBuilder {
    set_layouts: Vec<DescriptorSetLayoutInfo>,
    push_constants: Vec<PushConstantRange>,
    name: Option<String>,
}

impl PipelineLayoutBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn set(mut self, bindings: impl IntoIterator<Item = DescriptorBinding>) -> Self {
        self.set_layouts.push(DescriptorSetLayoutInfo {
            bindings: bindings.into_iter().collect(),
        });
        self
    }

    #[must_use]
    pub fn set_at(mut self, index: usize, bindings: impl IntoIterator<Item = DescriptorBinding>) -> Self {
        while self.set_layouts.len() <= index {
            self.set_layouts.push(DescriptorSetLayoutInfo { bindings: vec![] });
        }
        self.set_layouts[index] = DescriptorSetLayoutInfo {
            bindings: bindings.into_iter().collect(),
        };
        self
    }

    #[must_use]
    pub fn push_constant<T: Sized>(mut self, stages: ShaderStages) -> Self {
        let offset = self.push_constants.last().map_or(0, |r| r.offset + r.size);
        self.push_constants.push(PushConstantRange {
            stages,
            offset,
            size: std::mem::size_of::<T>() as u32,
        });
        self
    }

    #[must_use]
    pub fn push_constant_range(mut self, stages: ShaderStages, offset: u32, size: u32) -> Self {
        self.push_constants.push(PushConstantRange { stages, offset, size });
        self
    }

    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    #[must_use]
    pub fn build(self) -> PipelineLayoutInfo {
        PipelineLayoutInfo {
            set_layouts: self.set_layouts,
            push_constants: self.push_constants,
            name: self.name,
        }
    }

    pub fn build_with_name(self, name: impl Into<String>) -> PipelineLayoutInfo {
        PipelineLayoutInfo {
            set_layouts: self.set_layouts,
            push_constants: self.push_constants,
            name: Some(name.into()),
        }
    }
}

