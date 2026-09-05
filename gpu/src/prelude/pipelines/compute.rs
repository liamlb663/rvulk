use crate::prelude::PipelineLayoutHandle;

#[derive(Clone, PartialEq)]
pub struct ComputePipelineInfo {
    pub layout: PipelineLayoutHandle,
    pub name: Option<String>,
}

#[derive(Default)]
pub struct ComputePipelineBuilder {
    layout: Option<PipelineLayoutHandle>,
    name: Option<String>,
}

impl ComputePipelineBuilder {
    #[must_use]
    pub fn new(layout: PipelineLayoutHandle) -> Self {
        Self { layout: Some(layout), name: None }
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    #[must_use]
    pub fn build(self) -> ComputePipelineInfo {
        ComputePipelineInfo {
            layout: self.layout.expect("ComputePipelineBuilder requires a layout"),
            name: self.name,
        }
    }

    pub fn build_with_name(self, name: impl Into<String>) -> ComputePipelineInfo {
        ComputePipelineInfo {
            layout: self.layout.expect("ComputePipelineBuilder requires a layout"),
            name: Some(name.into()),
        }
    }
}

