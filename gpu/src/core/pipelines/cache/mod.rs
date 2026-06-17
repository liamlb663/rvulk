use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::{Arc, Mutex};

use ash::vk;

use crate::context::Context;
use crate::core::device::Device;
use crate::core::pipelines::shaders::ir::ShaderIr;
use crate::prelude::*;

#[derive(Debug, thiserror::Error)]
pub enum PipelineCacheError {
    #[error("Failed to create pipeline cache: {0}")]
    Create(vk::Result),
}

pub struct PipelineCache {
    pub(crate) vk: vk::PipelineCache,
    device: Arc<Device>,
}

impl PipelineCache {
    pub fn new(device: Arc<Device>, initial_data: Option<&[u8]>) -> Result<Self, PipelineCacheError> {
        let create_info = vk::PipelineCacheCreateInfo::default()
            .initial_data(initial_data.unwrap_or(&[]));

        let cache = unsafe {
            device.vk.create_pipeline_cache(&create_info, None)
                .map_err(PipelineCacheError::Create)?
        };

        Ok(Self { vk: cache, device })
    }

    pub fn data(&self) -> Vec<u8> {
        unsafe {
            self.device.vk.get_pipeline_cache_data(self.vk).unwrap_or_default()
        }
    }

    pub fn merge(&self, sources: &[&PipelineCache]) -> Result<(), vk::Result> {
        let handles: Vec<vk::PipelineCache> = sources.iter().map(|c| c.vk).collect();
        unsafe { self.device.vk.merge_pipeline_caches(self.vk, &handles) }
    }
}

impl Drop for PipelineCache {
    fn drop(&mut self) {
        unsafe { self.device.vk.destroy_pipeline_cache(self.vk, None); }
    }
}

const MAGIC:   u32 = u32::from_le_bytes(*b"RVBC");
const VERSION: u32 = 1;

type CachePayload = (Vec<u8>, HashMap<u64, Vec<u8>>);

pub struct BinaryCache {
    pub(crate) pipeline: PipelineCache,
    shaders: Mutex<HashMap<u64, Vec<u8>>>,
    fingerprint: DeviceFingerprint,
}

impl BinaryCache {
    pub fn new(context: &Context) -> Result<Self, PipelineCacheError> {
        Self::build(context, DeviceFingerprint::of(context), None, HashMap::new())
    }

    pub fn load(context: &Context, path: impl AsRef<Path>) -> Result<Self, PipelineCacheError> {
        let fingerprint = DeviceFingerprint::of(context);
        let loaded = std::fs::read(path).ok()
            .and_then(|bytes| Self::parse(&bytes, fingerprint));

        match loaded {
            Some((pipeline_blob, shaders)) => Self::build(context, fingerprint, Some(&pipeline_blob), shaders),
            None => Self::build(context, fingerprint, None, HashMap::new()),
        }
    }

    fn build(
        context:       &Context,
        fingerprint:   DeviceFingerprint,
        pipeline_blob: Option<&[u8]>,
        shaders:       HashMap<u64, Vec<u8>>,
    ) -> Result<Self, PipelineCacheError> {
        Ok(Self {
            fingerprint,
            pipeline: PipelineCache::new(Arc::clone(&context.device), pipeline_blob)?,
            shaders: Mutex::new(shaders),
        })
    }

    pub(crate) fn shader_binary(&self, ir: &ShaderIr) -> Option<Vec<u8>> {
        self.shaders.lock().unwrap().get(&shader_key(ir)).cloned()
    }

    pub(crate) fn store_shader_binary(&self, ir: &ShaderIr, bytes: Vec<u8>) {
        self.shaders.lock().unwrap().insert(shader_key(ir), bytes);
    }

    pub fn save(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        std::fs::write(path, self.serialize())
    }

    fn serialize(&self) -> Vec<u8> {
        let pipeline_blob = self.pipeline.data();
        let shaders       = self.shaders.lock().unwrap();

        let mut out = Vec::new();
        out.extend_from_slice(&MAGIC.to_le_bytes());
        out.extend_from_slice(&VERSION.to_le_bytes());
        self.fingerprint.write(&mut out);

        out.extend_from_slice(&(pipeline_blob.len() as u32).to_le_bytes());
        out.extend_from_slice(&pipeline_blob);

        out.extend_from_slice(&(shaders.len() as u32).to_le_bytes());
        for (key, bytes) in shaders.iter() {
            out.extend_from_slice(&key.to_le_bytes());
            out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(bytes);
        }
        out
    }

    fn parse(bytes: &[u8], expected: DeviceFingerprint) -> Option<CachePayload> {
        let mut cur = Cursor::new(bytes);

        if cur.u32()? != MAGIC || cur.u32()? != VERSION {
            return None;
        }
        if DeviceFingerprint::read(&mut cur)? != expected {
            return None;
        }

        let pipeline_len  = cur.u32()? as usize;
        let pipeline_blob = cur.take(pipeline_len)?.to_vec();

        let count = cur.u32()? as usize;
        let mut shaders = HashMap::with_capacity(count);
        for _ in 0..count {
            let key = cur.u64()?;
            let len = cur.u32()? as usize;
            shaders.insert(key, cur.take(len)?.to_vec());
        }

        Some((pipeline_blob, shaders))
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

#[derive(Clone, Copy, PartialEq, Eq)]
struct DeviceFingerprint {
    pipeline_cache_uuid: [u8; 16],
    driver_version:      u32,
    vendor_id:           u32,
    device_id:           u32,
}

impl DeviceFingerprint {
    fn of(context: &Context) -> Self {
        let props = context.device.properties;

        Self {
            pipeline_cache_uuid: props.pipeline_cache_uuid,
            driver_version:      props.driver_version,
            vendor_id:           props.vendor_id,
            device_id:           props.device_id,
        }
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.pipeline_cache_uuid);
        out.extend_from_slice(&self.driver_version.to_le_bytes());
        out.extend_from_slice(&self.vendor_id.to_le_bytes());
        out.extend_from_slice(&self.device_id.to_le_bytes());
    }

    fn read(cur: &mut Cursor<'_>) -> Option<Self> {
        Some(Self {
            pipeline_cache_uuid: cur.take(16)?.try_into().ok()?,
            driver_version:      cur.u32()?,
            vendor_id:           cur.u32()?,
            device_id:           cur.u32()?,
        })
    }
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos:   usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let slice = self.bytes.get(self.pos..self.pos + n)?;
        self.pos += n;
        Some(slice)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
}

