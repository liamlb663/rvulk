mod block;
mod bump;
mod heap;

pub use block::BlockSizing;
pub use bump::BumpAllocator;
pub use heap::HeapAllocator;

use gpu::{
    context::Context,
    core::resources::descriptor::{pool::DescriptorPoolError, set::DescriptorSetError},
    prelude::{ArenaError, DescriptorSetHandle, DescriptorSetLayoutHandle},
};

#[derive(Debug, thiserror::Error)]
pub enum DescriptorAllocError {
    #[error("Failed to create descriptor pool: {0}")]
    Pool(#[from] DescriptorPoolError),
    #[error("Failed to allocate descriptor set: {0}")]
    Set(#[from] DescriptorSetError),
    #[error("Set layout needs more descriptors than a fixed block holds")]
    ExceedsBlock,
    #[error("Handle was invalid: {0}")]
    Arena(#[from] ArenaError),
}

pub trait DescriptorAllocator: Send + Sync {
    /// Shared body behind `allocate` and `unnamed`; implementors provide this.
    fn allocate_with(
        &self,
        layout: DescriptorSetLayoutHandle,
        name:   Option<&str>,
    ) -> Result<DescriptorSetHandle, DescriptorAllocError>;

    fn allocate(
        &self,
        layout: DescriptorSetLayoutHandle,
        name:   &str,
    ) -> Result<DescriptorSetHandle, DescriptorAllocError> {
        self.allocate_with(layout, Some(name))
    }

    fn unnamed(&self, layout: DescriptorSetLayoutHandle) -> Result<DescriptorSetHandle, DescriptorAllocError> {
        self.allocate_with(layout, None)
    }

    fn allocate_many(
        &self,
        ctx:    &Context,
        layout: DescriptorSetLayoutHandle,
        count:  usize,
        name:   &str,
    ) -> Result<Vec<DescriptorSetHandle>, DescriptorAllocError> {
        allocate_many(self, ctx, layout, count, Some(name))
    }

    fn unnamed_many(
        &self,
        ctx:    &Context,
        layout: DescriptorSetLayoutHandle,
        count:  usize,
    ) -> Result<Vec<DescriptorSetHandle>, DescriptorAllocError> {
        allocate_many(self, ctx, layout, count, None)
    }
}

fn allocate_many<A: DescriptorAllocator + ?Sized>(
    allocator: &A,
    ctx:       &Context,
    layout:    DescriptorSetLayoutHandle,
    count:     usize,
    name:      Option<&str>,
) -> Result<Vec<DescriptorSetHandle>, DescriptorAllocError> {
    let mut sets = Vec::with_capacity(count);
    for i in 0..count {
        let set_name = name.map(|n| format!("{n}[{i}]"));
        match allocator.allocate_with(layout, set_name.as_deref()) {
            Ok(set) => sets.push(set),
            Err(e) => {
                for set in sets {
                    let _ = ctx.resources.descriptor_sets.release(set);
                }
                return Err(e);
            }
        }
    }
    Ok(sets)
}

