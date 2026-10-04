use std::marker::PhantomData;
use std::sync::Arc;

use gpu::{context::Context, prelude::*};

use crate::{DrawCall, ResourceError, ResourceManager};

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

pub struct Mesh<V> {
    ctx:           Arc<Context>,
    vertex_buffer: BufferHandle,
    index_buffer:  BufferHandle,
    index_count:   u32,
    _marker:       PhantomData<V>,
}

impl<V: Copy + 'static> Mesh<V> {
    pub fn new(
        rm:           &ResourceManager,
        vertices:     &[V],
        indices:      &[u32],
        memory_usage: MemoryUsage,
        name:         Option<&str>,
    ) -> Result<Self, MeshCreateError> {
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

        let index_buffer = rm.create_buffer(
            indices,
            BufferUsage::INDEX_BUFFER,
            memory_usage,
            name.map(|n| format!("{n}_indices")).as_deref(),
        )?;

        Ok(Self {
            ctx: Arc::clone(rm.ctx()),
            vertex_buffer,
            index_buffer,
            index_count,
            _marker: PhantomData,
        })
    }

    #[must_use]
    pub fn draw_call(&self) -> DrawCall {
        DrawCall::indexed(
            Some(self.vertex_buffer),
            self.index_buffer,
            IndexType::U32,
            self.index_count,
        )
    }

    #[inline] #[must_use]
    pub fn vertex_buffer(&self) -> BufferHandle { self.vertex_buffer }
    #[inline] #[must_use]
    pub fn index_buffer(&self)  -> BufferHandle { self.index_buffer }
    #[inline] #[must_use]
    pub fn index_count(&self)   -> u32          { self.index_count }
}

impl<V> Drop for Mesh<V> {
    fn drop(&mut self) {
        let _ = self.ctx.resources.buffers.destroy(self.vertex_buffer);
        let _ = self.ctx.resources.buffers.destroy(self.index_buffer);
    }
}

