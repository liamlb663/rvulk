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
        name:     Option<&str>,
    ) -> MaterialHandle {
        rm.assets.materials.insert(Self {
            ctx: Arc::clone(&rm.ctx),
            pipeline,
            layout,
            name: name.map(String::from),
        })
    }

    #[must_use]
    pub fn render_object(&self, draw: DrawCall) -> RenderObject {
        RenderObject::new(self.pipeline, self.layout, draw)
    }
}

impl Drop for Material {
    fn drop(&mut self) {
        let _ = self.ctx.resources.graphics_pipelines.destroy(self.pipeline);
        let _ = self.ctx.resources.pipeline_layouts.destroy(self.layout);
    }
}

