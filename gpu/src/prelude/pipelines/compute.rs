use crate::prelude::PipelineLayoutHandle;

#[derive(Clone, PartialEq)]
pub struct ComputePipelineInfo {
    pub layout: PipelineLayoutHandle,
    pub name: Option<String>,
}

pub struct ComputePipelineBuilder {
    layout: PipelineLayoutHandle,
}

impl ComputePipelineBuilder {
    #[must_use]
    pub fn new(layout: PipelineLayoutHandle) -> Self {
        Self { layout }
    }

    #[must_use]
    pub fn build(self, name: &str) -> ComputePipelineInfo {
        finish(self, Some(name))
    }

    #[must_use]
    pub fn unnamed(self) -> ComputePipelineInfo {
        finish(self, None)
    }
}

fn finish(ComputePipelineBuilder { layout }: ComputePipelineBuilder, name: Option<&str>) -> ComputePipelineInfo {
    ComputePipelineInfo {
        layout,
        name:   name.map(String::from),
    }
}

