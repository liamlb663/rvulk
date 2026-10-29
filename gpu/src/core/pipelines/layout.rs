use std::sync::Arc;

use ash::vk;

use crate::{
    context::Context,
    core::{
        device::Device,
    },
    prelude::*,
};

#[derive(Debug, thiserror::Error)]
pub enum PipelineLayoutError {
    #[error("Descriptor set layout handle is invalid: {0}")]
    InvalidSetLayout(ArenaError),
    #[error("Error creating pipeline layout: {0}")]
    Layout(vk::Result),
}

pub struct PipelineLayout {
    pub(crate) vk: vk::PipelineLayout,
    pub(crate) set_layouts: Vec<vk::DescriptorSetLayout>,
    pub(crate) set_layout_handles: Vec<DescriptorSetLayoutHandle>,
    pub(crate) push_constant_ranges: Vec<vk::PushConstantRange>,
    push_constants: Vec<PushConstantRange>,
    device: Arc<Device>,
    pub name: Option<String>,
}

impl PipelineLayout {
    pub fn new(context: &Context, info: &PipelineLayoutInfo) -> Result<PipelineLayoutHandle, PipelineLayoutError> {
        let mut handles: Vec<DescriptorSetLayoutHandle> = Vec::with_capacity(info.set_layouts.len());

        let release = |handles: &[DescriptorSetLayoutHandle]| {
            for &h in handles {
                let _ = context.resources.descriptor_set_layouts.destroy(h);
            }
        };

        for set_layout in &info.set_layouts {
            match context.resources.descriptor_set_layouts.retain(set_layout) {
                Ok(h) => handles.push(h),
                Err(e) => {
                    release(&handles);
                    return Err(PipelineLayoutError::InvalidSetLayout(e));
                }
            }
        }

        let set_layouts: Vec<vk::DescriptorSetLayout> = match handles.iter()
            .map(|h| context.resources.descriptor_set_layouts.with(h, |l| l.vk))
            .collect::<Result<_, _>>()
        {
            Ok(v) => v,
            Err(e) => {
                release(&handles);
                return Err(PipelineLayoutError::InvalidSetLayout(e));
            }
        };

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
        let layout = match unsafe { context.device.vk.create_pipeline_layout(&layout_info, None) } {
            Ok(layout) => layout,
            Err(e) => {
                release(&handles);
                return Err(PipelineLayoutError::Layout(e));
            }
        };

        let pipeline_layout = Self {
            vk: layout,
            set_layouts,
            set_layout_handles: handles,
            push_constant_ranges,
            push_constants: info.push_constants.clone(),
            device: Arc::clone(&context.device),
            name: info.name.clone(),
        };

        if let Some(name) = &info.name {
            context.debug_utils.name_pipeline_layout(&pipeline_layout, name);
        }

        Ok(context.resources.pipeline_layouts.insert(pipeline_layout))
    }

    /// The set layout at `index`. Not retained: call `retain` on it to keep it past this layout.
    #[must_use]
    pub fn set_layout(&self, index: u32) -> Option<DescriptorSetLayoutHandle> {
        self.set_layout_handles.get(index as usize).copied()
    }

    #[inline] #[must_use]
    pub fn set_layouts(&self) -> &[DescriptorSetLayoutHandle] {
        &self.set_layout_handles
    }

    #[inline] #[must_use]
    pub fn push_constants(&self) -> &[PushConstantRange] {
        &self.push_constants
    }
}

impl Drop for PipelineLayout {
    fn drop(&mut self) {
        // SAFETY: the device is kept alive by our Arc<>, and the arena commands us when to drop.
        unsafe { self.device.vk.destroy_pipeline_layout(self.vk, None) };
    }
}

#[derive(Default)]
pub struct PipelineLayoutBuilder {
    set_layouts: Vec<DescriptorSetLayoutHandle>,
    push_constants: Vec<PushConstantRange>,
    name: Option<String>,
}

impl PipelineLayoutBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn set_layout(mut self, layout: DescriptorSetLayoutHandle) -> Self {
        self.set_layouts.push(layout);
        self
    }

    #[must_use]
    pub fn set_layouts(mut self, layouts: impl IntoIterator<Item = DescriptorSetLayoutHandle>) -> Self {
        self.set_layouts.extend(layouts);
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
    pub fn push_constant_ranges(mut self, ranges: impl IntoIterator<Item = PushConstantRange>) -> Self {
        self.push_constants.extend(ranges);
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

