use std::sync::Arc;

use gpu::{
    context::Context,
    prelude::{GraphicsPipelineHandle, PipelineLayoutHandle},
};

use crate::{MaterialHandle, ResourceManager};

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
}

impl Drop for Material {
    fn drop(&mut self) {
        let _ = self.ctx.resources.graphics_pipelines.destroy(self.pipeline);
        let _ = self.ctx.resources.pipeline_layouts.destroy(self.layout);
    }
}

