use crate::prelude::PipelineLayoutHandle;

#[derive(Clone, PartialEq)]
pub struct ComputePipelineInfo {
    pub layout: PipelineLayoutHandle,
    pub name: Option<String>,
}

pub struct ComputePipelineBuilder {
    layout: PipelineLayoutHandle,
    name: Option<String>,
}

impl ComputePipelineBuilder {
    #[must_use]
    pub fn new(layout: PipelineLayoutHandle) -> Self {
        Self { layout, name: None }
    }

    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    #[must_use]
    pub fn build(self) -> ComputePipelineInfo {
        ComputePipelineInfo {
            layout: self.layout,
            name: self.name,
        }
    }

    pub fn build_with_name(self, name: impl Into<String>) -> ComputePipelineInfo {
        ComputePipelineInfo {
            layout: self.layout,
            name: Some(name.into()),
        }
    }
}

