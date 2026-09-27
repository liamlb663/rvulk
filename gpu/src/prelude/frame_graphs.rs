use crate::prelude::*;

#[derive(Clone, Copy)]
pub struct ResourceId(pub(crate) usize);
#[derive(Clone, Copy)]
pub struct PassId(pub(crate) usize);

#[derive(Clone, Copy)]
pub enum ImageExtent {
    Absolute([u32; 2]),
    Relative([f32; 2]),
}

impl ImageExtent {
    #[must_use]
    pub fn resolve_extent(self, compile_extent: [u32; 2]) -> [u32; 3] {
        match self {
            ImageExtent::Absolute(x) => [x[0], x[1], 1],
            ImageExtent::Relative(x) => {
                let width = compile_extent[0] as f32 * x[0];
                let height = compile_extent[1] as f32 * x[1];

                [width.ceil() as u32, height.ceil() as u32, 1]
            }
        }
    }
}

#[derive(Clone, Copy)]
pub enum ResourceLifetime {
    Transient,
    Lifetime,
}

#[derive(Clone, Copy)]
pub struct ResourceAccess {
    pub resource: ResourceId,
    pub sync: SyncPoint,
    pub layout: ImageLayout,
}

pub enum PassKind { Raster, Compute, Transfer }

