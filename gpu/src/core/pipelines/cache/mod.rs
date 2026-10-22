mod shader_objects;
mod vanilla;

pub use shader_objects::ShaderObjectCache;
pub use vanilla::VanillaCache;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use ash::vk;

use crate::context::Context;
use crate::core::pipelines::shaders::ir::ShaderIr;

#[derive(Debug, thiserror::Error)]
pub enum PipelineCacheError {
    #[error("Failed to create pipeline cache: {0}")]
    Create(vk::Result),
}

const MAGIC:   u32 = u32::from_le_bytes(*b"RVBC");
const VERSION: u32 = 1;

type CachePayload = (Vec<u8>, HashMap<u64, Vec<u8>>);

pub struct PipelineCache {
    vanilla: VanillaCache,
    shader_objects: ShaderObjectCache,
    fingerprint: DeviceFingerprint,
}

impl PipelineCache {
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
            vanilla: VanillaCache::new(Arc::clone(&context.device), pipeline_blob)?,
            shader_objects: ShaderObjectCache::new(shaders),
        })
    }

    pub(crate) fn vk_pipeline_cache(&self) -> vk::PipelineCache {
        self.vanilla.vk()
    }

    pub(crate) fn shader_binary(&self, ir: &ShaderIr) -> Option<Vec<u8>> {
        self.shader_objects.binary(ir)
    }

    pub(crate) fn store_shader_binary(&self, ir: &ShaderIr, bytes: Vec<u8>) {
        self.shader_objects.store(ir, bytes);
    }

    pub fn save(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        std::fs::write(path, self.serialize()?)
    }

    fn serialize(&self) -> std::io::Result<Vec<u8>> {
        let pipeline_blob = self.vanilla.data();

        let mut out = Vec::new();
        out.extend_from_slice(&MAGIC.to_le_bytes());
        out.extend_from_slice(&VERSION.to_le_bytes());
        self.fingerprint.write(&mut out);

        write_len(&mut out, pipeline_blob.len())?;
        out.extend_from_slice(&pipeline_blob);

        self.shader_objects.write(&mut out)?;
        Ok(out)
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

        let shaders = ShaderObjectCache::read(&mut cur)?;

        Some((pipeline_blob, shaders))
    }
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
        let props = context.device.vk_properties;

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

/// Writes a length prefix as a little-endian `u32`, failing if `len` doesn't fit.
fn write_len(out: &mut Vec<u8>, len: usize) -> std::io::Result<()> {
    let len = u32::try_from(len).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    out.extend_from_slice(&len.to_le_bytes());
    Ok(())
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

