use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

use crate::core::pipelines::shaders::ir::ShaderIr;
use crate::prelude::*;

use super::Cursor;

pub struct ShaderObjectCache {
    shaders: Mutex<HashMap<u64, Vec<u8>>>,
}

impl ShaderObjectCache {
    pub(super) fn new(shaders: HashMap<u64, Vec<u8>>) -> Self {
        Self { shaders: Mutex::new(shaders) }
    }

    pub(super) fn binary(&self, ir: &ShaderIr) -> Option<Vec<u8>> {
        self.shaders.lock().unwrap().get(&shader_key(ir)).cloned()
    }

    pub(super) fn store(&self, ir: &ShaderIr, bytes: Vec<u8>) {
        self.shaders.lock().unwrap().insert(shader_key(ir), bytes);
    }

    pub(super) fn write(&self, out: &mut Vec<u8>) {
        let shaders = self.shaders.lock().unwrap();
        out.extend_from_slice(&(shaders.len() as u32).to_le_bytes());
        for (key, bytes) in shaders.iter() {
            out.extend_from_slice(&key.to_le_bytes());
            out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(bytes);
        }
    }

    pub(super) fn read(cur: &mut Cursor<'_>) -> Option<HashMap<u64, Vec<u8>>> {
        let count = cur.u32()? as usize;
        let mut shaders = HashMap::with_capacity(count);
        for _ in 0..count {
            let key = cur.u64()?;
            let len = cur.u32()? as usize;
            shaders.insert(key, cur.take(len)?.to_vec());
        }
        Some(shaders)
    }
}

fn shader_key(ir: &ShaderIr) -> u64 {
    let mut h = DefaultHasher::new();
    ir.spirv.hash(&mut h);
    ir.entry.hash(&mut h);
    ir.stage.hash(&mut h);
    let stage = match ir.stage {
        ShaderStage::Vertex   => 0u8,
        ShaderStage::Fragment => 1,
        ShaderStage::Compute  => 2,
    };
    stage.hash(&mut h);
    h.finish()
}

