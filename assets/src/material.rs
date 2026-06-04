use gpu::prelude::{GraphicsPipelineHandle, PipelineLayoutHandle};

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

