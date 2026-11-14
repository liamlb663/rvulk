use std::sync::Arc;

use parking_lot::Mutex;

use gpu::{
    context::Context,
    core::resources::descriptor::{
        pool::DescriptorPool,
        set::{DescriptorSet, DescriptorSetError},
    },
    prelude::*,
};

use super::{DescriptorAllocError, DescriptorAllocator, block::{BlockSizer, BlockSizing, set_needs}};

pub struct BumpAllocator {
    ctx:    Arc<Context>,
    name:   String,
    blocks: Mutex<Blocks>,
}

struct Blocks {
    current: Option<DescriptorPoolHandle>,
    retired: Vec<DescriptorPoolHandle>,
    sizer:   BlockSizer,
    created: usize,
}

impl BumpAllocator {
    #[must_use]
    pub fn new(ctx: &Arc<Context>, sizing: BlockSizing, name: &str) -> Self {
        Self {
            ctx:    Arc::clone(ctx),
            name:   name.to_owned(),
            blocks: Mutex::new(Blocks { current: None, retired: Vec::new(), sizer: BlockSizer::new(sizing), created: 0 }),
        }
    }

    pub fn reset(&self) {
        let mut blocks = self.blocks.lock();
        if let Some(pool) = blocks.current.take() {
            blocks.retired.push(pool);
        }
    }

    fn recycle(&self, blocks: &mut Blocks) -> Result<Option<DescriptorPoolHandle>, DescriptorAllocError> {
        let pools = &self.ctx.resources.descriptor_pools;
        for i in 0..blocks.retired.len() {
            if pools.is_unique(&blocks.retired[i])? {
                let pool = blocks.retired.swap_remove(i);
                pools.with(&pool, DescriptorPool::reset)?;
                return Ok(Some(pool));
            }
        }
        Ok(None)
    }
}

impl DescriptorAllocator for BumpAllocator {
    fn allocate_with(
        &self,
        layout: DescriptorSetLayoutHandle,
        name:   Option<&str>,
    ) -> Result<DescriptorSetHandle, DescriptorAllocError> {
        let name = name.map(String::from);
        let ctx = &self.ctx;
        let needs = set_needs(ctx, layout)?;
        let mut blocks = self.blocks.lock();

        for _ in 0..2 {
            let pool = match blocks.current {
                Some(pool) => pool,
                None => match self.recycle(&mut blocks)? {
                    Some(pool) => *blocks.current.insert(pool),
                    None       => break,
                },
            };
            match DescriptorSet::new(ctx, pool, layout, name.clone()) {
                Err(DescriptorSetError::PoolExhausted) => {
                    blocks.retired.push(pool);
                    blocks.current = None;
                }
                result => {
                    let set = result?;
                    blocks.sizer.record(&needs);
                    return Ok(set);
                }
            }
        }

        let block_name = format!("{}[{}]", self.name, blocks.created);
        let (pool, _) = blocks.sizer.create_block(ctx, &needs, false, block_name)?;
        blocks.created += 1;
        blocks.current = Some(pool);
        let set = DescriptorSet::new(ctx, pool, layout, name)?;
        blocks.sizer.record(&needs);
        Ok(set)
    }
}

impl Drop for BumpAllocator {
    fn drop(&mut self) {
        let blocks = self.blocks.get_mut();
        let pools = &self.ctx.resources.descriptor_pools;
        for pool in blocks.current.take().into_iter().chain(blocks.retired.drain(..)) {
            let _ = pools.release(pool);
        }
    }
}

