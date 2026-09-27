use gpu::core::commands::{buffer::CommandError, render_pass::RenderPass};
use gpu::prelude::GraphicsPipelineHandle;

use assets::DrawCall;
use super::render_object::RenderObject;

pub struct RenderQueue {
    objects: Vec<RenderObject>,
}

impl RenderQueue {
    #[must_use]
    pub fn new() -> Self {
        Self { objects: Vec::new() }
    }

    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self { objects: Vec::with_capacity(capacity) }
    }

    #[inline]
    pub fn submit(&mut self, object: RenderObject) {
        self.objects.push(object);
    }

    pub fn flush(&mut self, rp: &mut RenderPass<'_, '_>) -> Result<(), CommandError> {
        let mut bound_pipeline: Option<GraphicsPipelineHandle> = None;

        for obj in self.objects.drain(..) {
            if bound_pipeline != Some(obj.material.pipeline) {
                rp.bind_graphics_pipeline(&obj.material.pipeline)?;
                bound_pipeline = Some(obj.material.pipeline);
            }

            if !obj.descriptor_sets.is_empty() {
                rp.bind_descriptor_sets(
                    &obj.material.layout,
                    obj.first_set,
                    &obj.descriptor_sets,
                    &obj.dynamic_offsets,
                )?;
            }

            if let Some(ref pc) = obj.push_constants {
                rp.push_constants_bytes(
                    &obj.material.layout,
                    pc.stages,
                    pc.offset(),
                    pc.as_bytes(),
                )?;
            }

            match obj.draw {
                DrawCall::Vertices {
                    vertex_buffer,
                    vertex_buf_offset,
                    vertex_count,
                    instance_count,
                    first_vertex,
                    first_instance,
                } => {
                    if let Some(vb) = vertex_buffer {
                        rp.bind_vertex_buffer(0, &vb, vertex_buf_offset)?;
                    }
                    rp.draw(vertex_count, instance_count, first_vertex, first_instance);
                }

                DrawCall::Indexed {
                    vertex_buffer,
                    vertex_buf_offset,
                    index_buffer,
                    index_buf_offset,
                    index_type,
                    index_count,
                    instance_count,
                    first_index,
                    vertex_draw_offset,
                    first_instance,
                } => {
                    if let Some(vb) = vertex_buffer {
                        rp.bind_vertex_buffer(0, &vb, vertex_buf_offset)?;
                    }
                    rp.bind_index_buffer(&index_buffer, index_buf_offset, index_type)?;
                    rp.draw_indexed(
                        index_count,
                        instance_count,
                        first_index,
                        vertex_draw_offset,
                        first_instance,
                    );
                }
            }
        }

        Ok(())
    }

    pub fn clear(&mut self) {
        self.objects.clear();
    }

    #[inline] #[must_use]
    pub fn len(&self) -> usize { self.objects.len() }

    #[inline] #[must_use]
    pub fn is_empty(&self) -> bool { self.objects.is_empty() }
}

impl Default for RenderQueue {
    fn default() -> Self { Self::new() }
}

