use gpu::prelude::{BufferHandle, IndexType};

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
    #[must_use]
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

    #[must_use]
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

