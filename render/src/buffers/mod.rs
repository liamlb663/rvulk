mod dynamic_buffer;
mod typed;

pub use dynamic_buffer::DynamicBuffer;
pub use typed::TypedBuffer;

use gpu::{
    core::resources::buffer::BufferCreateError,
    prelude::{ArenaError, MapError},
};

#[derive(Debug, thiserror::Error)]
pub enum BufferError {
    #[error("Failed to create buffer: {0}")]
    Create(#[from] BufferCreateError),
    #[error("Buffer handle was invalid: {0}")]
    Arena(#[from] ArenaError),
    #[error("Failed to write buffer: {0}")]
    Map(#[from] MapError),
}

