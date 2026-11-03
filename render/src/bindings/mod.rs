mod group;
mod layout;
mod slot;
mod uniform;

pub use group::{BindGroup, BindGroupWriter};
pub use layout::BindGroupLayout;
pub use slot::Slot;
pub use uniform::UniformBuffer;

use gpu::{
    core::resources::{
        buffer::BufferCreateError,
        descriptor::layout::DescriptorSetLayoutError,
    },
    prelude::{ArenaError, DescriptorType, MapError},
};

use crate::ResourceError;

#[derive(Debug, thiserror::Error)]
pub enum BindingError {
    #[error("Failed to create descriptor set layout: {0}")]
    SetLayout(#[from] DescriptorSetLayoutError),
    #[error("Failed to create uniform buffer: {0}")]
    Buffer(#[from] BufferCreateError),
    #[error("Failed to upload uniform buffer: {0}")]
    Upload(#[from] ResourceError),
    #[error("Handle was invalid: {0}")]
    Arena(#[from] ArenaError),
    #[error("Failed to write uniform buffer: {0}")]
    Map(#[from] MapError),
    #[error("Layout has no binding {0}")]
    NoSuchBinding(u32),
    #[error("Binding {binding} is a {expected:?}, but a {found:?} was written")]
    WrongType { binding: u32, expected: DescriptorType, found: DescriptorType },
    #[error("Binding {0} was written twice")]
    DuplicateBinding(u32),
    #[error("Binding {0} was never written")]
    MissingBinding(u32),
    #[error("Binding {0}: a static bind group can't point at a per-frame uniform buffer")]
    PerFrameBufferInStaticGroup(u32),
    #[error("Descriptor set was allocated from a different layout than the bind group's")]
    WrongSetLayout,
    #[error("A per-frame bind group needs one set per frame in flight ({expected}), got {found}")]
    WrongSetCount { expected: usize, found: usize },
    #[error("Static uniform buffers are written once, at creation")]
    StaticUniformWrite,
}

