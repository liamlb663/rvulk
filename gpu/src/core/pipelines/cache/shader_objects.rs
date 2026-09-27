use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use parking_lot::{RwLock, RwLockUpgradableReadGuard};

use crate::core::pipelines::shaders::ir::ShaderIr;
use crate::prelude::*;

use super::{Cursor, write_len};

pub struct ShaderObjectCache {
    shaders: RwLock<HashMap<u64, Vec<u8>>>,
}

impl ShaderObjectCache {
    pub(super) fn new(shaders: HashMap<u64, Vec<u8>>) -> Self {
        Self { shaders: RwLock::new(shaders) }
    }

    pub(super) fn binary(&self, ir: &ShaderIr) -> Option<Vec<u8>> {
        self.shaders.read().get(&shader_key(ir)).cloned()
    }

    pub(super) fn store(&self, ir: &ShaderIr, bytes: Vec<u8>) {
        let key = shader_key(ir);
        let shaders = self.shaders.upgradable_read();
        if !shaders.contains_key(&key) {
            RwLockUpgradableReadGuard::upgrade(shaders).insert(key, bytes);
        }
    }

    pub(super) fn write(&self, out: &mut Vec<u8>) -> std::io::Result<()> {
        let shaders = self.shaders.read();
        write_len(out, shaders.len())?;
        for (key, bytes) in shaders.iter() {
            out.extend_from_slice(&key.to_le_bytes());
            write_len(out, bytes.len())?;
            out.extend_from_slice(bytes);
        }
        Ok(())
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

