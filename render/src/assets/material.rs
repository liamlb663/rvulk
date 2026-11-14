use std::sync::Arc;

use gpu::{
    context::Context,
    prelude::{GraphicsPipelineHandle, PipelineLayoutHandle},
};

use super::MaterialHandle;
use crate::{ResourceManager, draw::{DrawCall, RenderObject}};

pub struct Material {
    ctx: Arc<Context>,
    pub pipeline: GraphicsPipelineHandle,
    pub layout: PipelineLayoutHandle,
    pub name: Option<String>,
}

impl Material {
    pub fn new(
        rm:       &ResourceManager,
        pipeline: GraphicsPipelineHandle,
        layout:   PipelineLayoutHandle,
        name:     &str,
    ) -> MaterialHandle {
        create(rm, pipeline, layout, Some(name))
    }

    pub fn unnamed(
        rm:       &ResourceManager,
        pipeline: GraphicsPipelineHandle,
        layout:   PipelineLayoutHandle,
    ) -> MaterialHandle {
        create(rm, pipeline, layout, None)
    }

    #[must_use]
    pub fn render_object(&self, draw: DrawCall) -> RenderObject {
        RenderObject::new(self.pipeline, self.layout, draw)
    }
}

impl Drop for Material {
    fn drop(&mut self) {
        let _ = self.ctx.resources.graphics_pipelines.release(self.pipeline);
        let _ = self.ctx.resources.pipeline_layouts.release(self.layout);
    }
}


fn create(
    rm:       &ResourceManager,
    pipeline: GraphicsPipelineHandle,
    layout:   PipelineLayoutHandle,
    name:     Option<&str>,
) -> MaterialHandle {
    rm.assets.materials.insert(Material {
        ctx: Arc::clone(&rm.ctx),
        pipeline,
        layout,
        name: name.map(String::from),
    })
}

