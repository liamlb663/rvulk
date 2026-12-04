use std::sync::Arc;

use gpu::{context::Context, prelude::*};

use super::MeshHandle;
use crate::{ResourceError, ResourceManager, draw::DrawCall};

#[derive(Debug, thiserror::Error)]
pub enum MeshCreateError {
    #[error("Mesh must have at least one vertex")]
    EmptyVertices,
    #[error("Mesh must have at least one index")]
    EmptyIndices,
    #[error("Mesh has {0} indices, more than a u32 index count can hold")]
    TooManyIndices(usize),
    #[error("Failed to build mesh buffers: {0}")]
    Resource(#[from] ResourceError),
}

pub struct Mesh {
    ctx:           Arc<Context>,
    pub vertex_buffer: BufferHandle,
    pub index_buffer:  BufferHandle,
    pub index_count:   u32,
    pub name:          Option<String>,
}

impl Mesh {
    pub fn new<V: Copy + 'static>(
        rm:           &ResourceManager,
        vertices:     &[V],
        indices:      &[u32],
        memory_usage: MemoryUsage,
        name:         &str,
    ) -> Result<MeshHandle, MeshCreateError> {
        create(rm, vertices, indices, memory_usage, Some(name))
    }

    pub fn unnamed<V: Copy + 'static>(
        rm:           &ResourceManager,
        vertices:     &[V],
        indices:      &[u32],
        memory_usage: MemoryUsage,
    ) -> Result<MeshHandle, MeshCreateError> {
        create(rm, vertices, indices, memory_usage, None)
    }

    #[must_use]
    pub fn draw_call(&self) -> DrawCall {
        DrawCall::indexed(
            Some(self.vertex_buffer),
            self.index_buffer,
            IndexType::U32,
            IndexRange::new(0, self.index_count),
        )
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        let _ = self.ctx.resources.buffers.release(self.vertex_buffer);
        let _ = self.ctx.resources.buffers.release(self.index_buffer);
    }
}

fn create<V: Copy + 'static>(
    rm:           &ResourceManager,
    vertices:     &[V],
    indices:      &[u32],
    memory_usage: MemoryUsage,
    name:         Option<&str>,
) -> Result<MeshHandle, MeshCreateError> {
    if vertices.is_empty() {
        return Err(MeshCreateError::EmptyVertices);
    }
    if indices.is_empty() {
        return Err(MeshCreateError::EmptyIndices);
    }
    let index_count = u32::try_from(indices.len())
        .map_err(|_| MeshCreateError::TooManyIndices(indices.len()))?;

    let vertex_buffer = rm.create_buffer(
        vertices,
        BufferUsage::VERTEX_BUFFER,
        memory_usage,
        name.map(|n| format!("{n}_vertices")).as_deref(),
    )?;

    let index_buffer = match rm.create_buffer(
        indices,
        BufferUsage::INDEX_BUFFER,
        memory_usage,
        name.map(|n| format!("{n}_indices")).as_deref(),
    ) {
        Ok(buffer) => buffer,
        Err(e) => {
            let _ = rm.ctx.resources.buffers.release(vertex_buffer);
            return Err(e.into());
        }
    };

    Ok(rm.assets.meshes.insert(Mesh {
        ctx: Arc::clone(&rm.ctx),
        vertex_buffer,
        index_buffer,
        index_count,
        name: name.map(String::from),
    }))
}
