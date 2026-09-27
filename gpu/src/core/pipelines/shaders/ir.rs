use std::sync::Arc;
use crate::prelude::*;

#[derive(Debug, Clone)]
pub struct ShaderIr {
    pub stage: ShaderStage,
    pub entry: String,

    pub spirv: Arc<[u32]>,
    pub debug_name: Option<String>,
}

impl ShaderIr {
    pub fn new_spirv(stage: ShaderStage, entry: impl Into<String>, spirv: Arc<[u32]>) -> Self {
        Self {
            stage,
            entry: entry.into(),
            spirv,
            debug_name: None,
        }
    }

    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.debug_name = Some(name.into());
        self
    }
}

