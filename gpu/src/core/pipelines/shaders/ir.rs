use std::sync::Arc;
use crate::prelude::*;

#[derive(Debug, Clone)]
pub struct ShaderIr {
    pub stage: ShaderStage,
    pub entry: String,

    pub spirv: Arc<[u32]>,
}

impl ShaderIr {
    pub fn new_spirv(stage: ShaderStage, entry: impl Into<String>, spirv: Arc<[u32]>) -> Self {
        Self {
            stage,
            entry: entry.into(),
            spirv,
        }
    }
}

