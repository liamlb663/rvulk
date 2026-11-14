use std::sync::Arc;

use parking_lot::Mutex;

use gpu::{
    context::Context,
    core::resources::descriptor::set::{DescriptorSet, DescriptorSetError},
    prelude::*,
};

use super::{DescriptorAllocError, DescriptorAllocator, block::{BlockSizer, BlockSizing, set_fits_in_pool, set_needs}};

pub struct HeapAllocator {
    ctx:   Arc<Context>,
    state: Mutex<State>,
}

struct State {
    blocks:  Vec<Block>,
    sizer:   BlockSizer,
    created: usize,
}

struct Block {
    pool:    DescriptorPoolHandle,
    sizes:   Vec<DescriptorPoolSize>,
    full_at: Option<u32>,
}

impl HeapAllocator {
    #[must_use]
    pub fn new(ctx: &Arc<Context>, sizing: BlockSizing) -> Self {
        Self {
            ctx:   Arc::clone(ctx),
            state: Mutex::new(State { blocks: Vec::new(), sizer: BlockSizer::new(sizing), created: 0 }),
        }
    }

    pub fn trim(&self) {
        self.trim_locked(&mut self.state.lock());
    }

    fn trim_locked(&self, state: &mut State) {
        let pools = &self.ctx.resources.descriptor_pools;
        let mut spare = false;
        state.blocks.retain(|block| {
            if !pools.is_unique(&block.pool).unwrap_or(false) {
                return true;
            }
            if !spare {
                spare = true;
                return true;
            }
            let _ = pools.release(block.pool);
            false
        });
    }
}

impl DescriptorAllocator for HeapAllocator {
    fn allocate_with(
        &self,
        layout: DescriptorSetLayoutHandle,
        name:   Option<&str>,
    ) -> Result<DescriptorSetHandle, DescriptorAllocError> {
        let name = name.map(String::from);
        let ctx   = &self.ctx;
        let pools = &ctx.resources.descriptor_pools;
        let needs = set_needs(ctx, layout)?;
        let mut guard = self.state.lock();
        let state = &mut *guard;
        self.trim_locked(state);

        for block in state.blocks.iter_mut().rev() {
            if !set_fits_in_pool(&block.sizes, &needs) {
                continue;
            }

            if let Some(full_at) = block.full_at
                && pools.ref_count(&block.pool)? >= full_at {
                    continue;
                }
            match DescriptorSet::new(ctx, block.pool, layout, name.clone()) {
                Err(DescriptorSetError::PoolExhausted) => {
                    block.full_at = Some(pools.ref_count(&block.pool)?);
                }
                result => {
                    block.full_at = None;
                    let set = result?;
                    state.sizer.record(&needs);
                    return Ok(set);
                }
            }
        }

        let (pool, sizes) = state.sizer.create_block(ctx, &needs, true, format!("heap_pool[{}]", state.created))?;
        state.created += 1;
        state.blocks.push(Block { pool, sizes, full_at: None });
        let set = DescriptorSet::new(ctx, pool, layout, name)?;
        state.sizer.record(&needs);
        Ok(set)
    }
}

impl Drop for HeapAllocator {
    fn drop(&mut self) {
        for block in self.state.get_mut().blocks.drain(..) {
            let _ = self.ctx.resources.descriptor_pools.release(block.pool);
        }
    }
}

