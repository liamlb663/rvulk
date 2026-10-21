use smallvec::SmallVec;

use assets::{DrawCall, Material};
use gpu::prelude::{DescriptorSetHandle, GraphicsPipelineHandle, PipelineLayoutHandle, ShaderStages};

pub struct PushConstantData {
    bytes:  [u8; 128],
    size:   usize,
    offset: u32,
    pub stages: ShaderStages,
}

impl PushConstantData {
    /// Packs `value` into the push-constant staging buffer at `offset`.
    ///
    /// # Panics
    ///
    /// Panics if `offset + size_of::<T>()` exceeds the 128-byte push-constant
    /// range guaranteed by the Vulkan spec.
    pub fn from_value<T: Sized>(value: &T, offset: u32, stages: ShaderStages) -> Self {
        let size = std::mem::size_of::<T>();
        assert!(
            offset as usize + size <= 128,
            "push constants exceed 128 bytes (offset={offset}, size={size})"
        );
        let mut bytes = [0u8; 128];
        // SAFETY: `value` is a live reference to `size` bytes, and the assert above
        // keeps `offset..offset + size` inside `bytes`.
        unsafe {
            std::ptr::copy_nonoverlapping(
                std::ptr::from_ref::<T>(value).cast::<u8>(),
                bytes[offset as usize..].as_mut_ptr(),
                size,
            );
        }
        Self { bytes, size, offset, stages }
    }

    /// Copies `data` into the push-constant staging buffer at `offset`.
    ///
    /// # Panics
    ///
    /// Panics if `offset + data.len()` exceeds the 128-byte push-constant
    /// range guaranteed by the Vulkan spec.
    #[must_use]
    pub fn from_bytes(data: &[u8], offset: u32, stages: ShaderStages) -> Self {
        let size = data.len();
        assert!(
            offset as usize + size <= 128,
            "push constants exceed 128 bytes (offset={offset}, size={size})"
        );
        let mut bytes = [0u8; 128];
        bytes[offset as usize..][..size].copy_from_slice(data);
        Self { bytes, size, offset, stages }
    }

    #[inline] #[must_use]
    pub fn offset(&self) -> u32 { self.offset }

    #[inline] #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[self.offset as usize..][..self.size]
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
    pub fn new(material: &Material, draw: DrawCall) -> Self {
        Self {
            pipeline:        material.pipeline,
            layout:          material.layout,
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
    pub fn with_dynamic_offsets(mut self, offsets: &[u32]) -> Self {
        self.dynamic_offsets.extend_from_slice(offsets);
        self
    }
}

