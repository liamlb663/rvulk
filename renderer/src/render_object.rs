use smallvec::SmallVec;

use graphics::prelude::{
    BufferHandle, DescriptorSetHandle, GraphicsPipelineHandle, IndexType,
    PipelineLayoutHandle, ShaderStages,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Material {
    pub pipeline: GraphicsPipelineHandle,
    pub layout:   PipelineLayoutHandle,
}

impl Material {
    pub fn new(pipeline: GraphicsPipelineHandle, layout: PipelineLayoutHandle) -> Self {
        Self { pipeline, layout }
    }
}

pub struct PushConstantData {
    bytes:  [u8; 128],
    size:   u32,
    offset: u32,
    pub stages: ShaderStages,
}

impl PushConstantData {
    pub fn from_value<T: Sized>(value: &T, offset: u32, stages: ShaderStages) -> Self {
        let size = std::mem::size_of::<T>() as u32;
        assert!(
            (offset + size) as usize <= 128,
            "push constants exceed 128 bytes (offset={offset}, size={size})"
        );
        let mut bytes = [0u8; 128];
        unsafe {
            std::ptr::copy_nonoverlapping(
                (value as *const T).cast::<u8>(),
                bytes.as_mut_ptr().add(offset as usize),
                size as usize,
            );
        }
        Self { bytes, size, offset, stages }
    }

    pub fn from_bytes(data: &[u8], offset: u32, stages: ShaderStages) -> Self {
        let size = data.len() as u32;
        assert!(
            (offset + size) as usize <= 128,
            "push constants exceed 128 bytes (offset={offset}, size={size})"
        );
        let mut bytes = [0u8; 128];
        bytes[offset as usize..][..size as usize].copy_from_slice(data);
        Self { bytes, size, offset, stages }
    }

    #[inline] pub fn offset(&self) -> u32 { self.offset }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[self.offset as usize..][..self.size as usize]
    }
}

#[derive(Clone, Copy)]
pub enum DrawCall {
    Vertices {
        vertex_buffer:     Option<BufferHandle>,
        vertex_buf_offset: u64,
        vertex_count:      u32,
        instance_count:    u32,
        first_vertex:      u32,
        first_instance:    u32,
    },
    Indexed {
        vertex_buffer:      Option<BufferHandle>,
        vertex_buf_offset:  u64,
        index_buffer:       BufferHandle,
        index_buf_offset:   u64,
        index_type:         IndexType,
        index_count:        u32,
        instance_count:     u32,
        first_index:        u32,
        vertex_draw_offset: i32,
        first_instance:     u32,
    },
}

impl DrawCall {
    pub fn vertices(
        vertex_buffer: Option<BufferHandle>,
        vertex_count:  u32,
    ) -> Self {
        Self::Vertices {
            vertex_buffer,
            vertex_buf_offset: 0,
            vertex_count,
            instance_count: 1,
            first_vertex:   0,
            first_instance: 0,
        }
    }

    pub fn indexed(
        vertex_buffer: Option<BufferHandle>,
        index_buffer:  BufferHandle,
        index_type:    IndexType,
        index_count:   u32,
    ) -> Self {
        Self::Indexed {
            vertex_buffer,
            vertex_buf_offset:  0,
            index_buffer,
            index_buf_offset:   0,
            index_type,
            index_count,
            instance_count:     1,
            first_index:        0,
            vertex_draw_offset: 0,
            first_instance:     0,
        }
    }
}

pub struct RenderObject {
    pub material:        Material,
    pub descriptor_sets: SmallVec<[DescriptorSetHandle; 4]>,
    pub first_set:       u32,
    pub dynamic_offsets: SmallVec<[u32; 4]>,
    pub push_constants:  Option<PushConstantData>,
    pub draw:            DrawCall,
}

impl RenderObject {
    pub fn new(material: Material, draw: DrawCall) -> Self {
        Self {
            material,
            descriptor_sets: SmallVec::new(),
            first_set:       0,
            dynamic_offsets: SmallVec::new(),
            push_constants:  None,
            draw,
        }
    }

    pub fn with_descriptors(
        mut self,
        first_set: u32,
        sets: &[DescriptorSetHandle],
    ) -> Self {
        self.first_set = first_set;
        self.descriptor_sets.extend_from_slice(sets);
        self
    }

    pub fn with_push_constants<T: Sized>(
        mut self,
        data:   &T,
        offset: u32,
        stages: ShaderStages,
    ) -> Self {
        self.push_constants = Some(PushConstantData::from_value(data, offset, stages));
        self
    }

    pub fn with_dynamic_offsets(mut self, offsets: &[u32]) -> Self {
        self.dynamic_offsets.extend_from_slice(offsets);
        self
    }
}

