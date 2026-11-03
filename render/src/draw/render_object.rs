use smallvec::{SmallVec, smallvec};

use super::DrawCall;
use crate::ResourceManager;
use gpu::prelude::{DescriptorSetHandle, GraphicsPipelineHandle, PipelineLayoutHandle, ShaderStages};

pub struct PushConstantData {
    bytes:  SmallVec<[u8; 128]>,
    offset: u32,
    pub stages: ShaderStages,
}

impl PushConstantData {
    pub fn from_value<T: Sized>(value: &T, offset: u32, stages: ShaderStages) -> Self {
        let size = std::mem::size_of::<T>();
        let mut bytes = smallvec![0u8; size];
        // SAFETY: `value` is a live reference to `size` bytes, and `bytes` holds `size` bytes.
        unsafe {
            std::ptr::copy_nonoverlapping(
                std::ptr::from_ref::<T>(value).cast::<u8>(),
                bytes.as_mut_ptr(),
                size,
            );
        }
        Self { bytes, offset, stages }
    }

    #[must_use]
    pub fn from_bytes(data: &[u8], offset: u32, stages: ShaderStages) -> Self {
        Self { bytes: SmallVec::from_slice(data), offset, stages }
    }

    #[inline] #[must_use]
    pub fn offset(&self) -> u32 { self.offset }

    #[inline] #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

pub struct RenderObject {
    pub pipeline:        GraphicsPipelineHandle,
    pub layout:          PipelineLayoutHandle,
    pub descriptor_sets: SmallVec<[DescriptorSetHandle; 4]>,
    pub first_set:       u32,
    pub dynamic_offsets: SmallVec<[u32; 4]>,
    pub push_constants:  Option<PushConstantData>,
    pub draw:            DrawCall,
}

impl RenderObject {
    #[must_use]
    pub fn new(pipeline: GraphicsPipelineHandle, layout: PipelineLayoutHandle, draw: DrawCall) -> Self {
        Self {
            pipeline,
            layout,
            descriptor_sets: SmallVec::new(),
            first_set:       0,
            dynamic_offsets: SmallVec::new(),
            push_constants:  None,
            draw,
        }
    }

    #[must_use]
    pub fn with_descriptors(
        mut self,
        first_set: u32,
        sets: &[DescriptorSetHandle],
    ) -> Self {
        self.first_set = first_set;
        self.descriptor_sets.extend_from_slice(sets);
        self
    }

    #[must_use]
    pub fn with_push_constants<T: Sized>(
        mut self,
        data:   &T,
        offset: u32,
        stages: ShaderStages,
    ) -> Self {
        self.push_constants = Some(PushConstantData::from_value(data, offset, stages));
        self
    }

    #[must_use]
    pub fn with_push<T: Sized>(self, rm: &ResourceManager, data: &T) -> Self {
        self.with_push_constants(data, 0, rm.push_constant_stages())
    }

    #[must_use]
    pub fn with_dynamic_offsets(mut self, offsets: &[u32]) -> Self {
        self.dynamic_offsets.extend_from_slice(offsets);
        self
    }
}

