use gpu::{context::Context, core::resources::descriptor::pool::DescriptorPool, prelude::*};

use super::DescriptorAllocError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockSizing {
    Adaptive { min_sets: u32, max_sets: u32 },
    Fixed { max_sets: u32, pool_sizes: Vec<DescriptorPoolSize> },
}

impl Default for BlockSizing {
    fn default() -> Self {
        Self::Adaptive { min_sets: 32, max_sets: 4096 }
    }
}

const DESCRIPTOR_TYPES: [DescriptorType; 8] = [
    DescriptorType::Sampler,
    DescriptorType::CombinedImageSampler,
    DescriptorType::SampledImage,
    DescriptorType::StorageImage,
    DescriptorType::UniformBuffer,
    DescriptorType::StorageBuffer,
    DescriptorType::UniformBufferDynamic,
    DescriptorType::StorageBufferDynamic,
];

pub(super) type SetNeeds = [u32; DESCRIPTOR_TYPES.len()];

pub(super) fn set_needs(ctx: &Context, layout: DescriptorSetLayoutHandle) -> Result<SetNeeds, ArenaError> {
    ctx.resources.descriptor_set_layouts.with(&layout, |l| {
        let mut needs = [0; DESCRIPTOR_TYPES.len()];
        for size in l.pool_sizes(1) {
            needs[size.descriptor_type as usize] += size.count;
        }
        needs
    })
}

pub(super) struct BlockSizer {
    sizing:    BlockSizing,
    next_sets: u32,
    sets:      u64,
    totals:    [u64; DESCRIPTOR_TYPES.len()],
}

impl BlockSizer {
    pub(super) fn new(sizing: BlockSizing) -> Self {
        let next_sets = match &sizing {
            BlockSizing::Adaptive { min_sets, max_sets } => (*min_sets).clamp(1, (*max_sets).max(1)),
            BlockSizing::Fixed { max_sets, .. }          => *max_sets,
        };
        Self { sizing, next_sets, sets: 0, totals: [0; DESCRIPTOR_TYPES.len()] }
    }

    pub(super) fn record(&mut self, needs: &SetNeeds) {
        self.sets += 1;
        for (total, &need) in self.totals.iter_mut().zip(needs) {
            *total += u64::from(need);
        }
    }

    pub(super) fn create_block(
        &mut self,
        ctx:                   &Context,
        needs:                 &SetNeeds,
        allow_individual_free: bool,
        name:                  String,
    ) -> Result<(DescriptorPoolHandle, Vec<DescriptorPoolSize>), DescriptorAllocError> {
        let (sets, pool_sizes) = match &self.sizing {
            BlockSizing::Adaptive { .. } => {
                let sets = self.take_block_sets();
                (sets, self.pool_sizes(sets, needs))
            }
            BlockSizing::Fixed { max_sets, pool_sizes } => {
                if *max_sets == 0 || !set_fits_in_pool(pool_sizes, needs) {
                    return Err(DescriptorAllocError::ExceedsBlock);
                }
                (*max_sets, pool_sizes.clone())
            }
        };

        let pool = DescriptorPool::new(ctx, &DescriptorPoolInfo {
            max_sets:              sets,
            pool_sizes:            pool_sizes.clone(),
            allow_individual_free,
            update_after_bind:     false,
            name:                  Some(name),
        })?;
        Ok((pool, pool_sizes))
    }

    fn take_block_sets(&mut self) -> u32 {
        let sets = self.next_sets;
        if let BlockSizing::Adaptive { max_sets, .. } = self.sizing {
            self.next_sets = sets.saturating_mul(2).min(max_sets).max(sets);
        }
        sets
    }

    fn pool_sizes(&self, sets: u32, needs: &SetNeeds) -> Vec<DescriptorPoolSize> {
        let seen = self.sets + 1;
        DESCRIPTOR_TYPES.iter().zip(self.totals.iter().zip(needs))
            .filter_map(|(&descriptor_type, (&total, &need))| {
                let average = (total + u64::from(need)) * u64::from(sets);
                let count   = u32::try_from(average.div_ceil(seen)).unwrap_or(u32::MAX).max(need);
                (count > 0).then_some(DescriptorPoolSize { descriptor_type, count })
            })
            .collect()
    }
}

pub(super) fn set_fits_in_pool(pool_sizes: &[DescriptorPoolSize], needs: &SetNeeds) -> bool {
    DESCRIPTOR_TYPES.iter().zip(needs).all(|(&descriptor_type, &need)| {
        let have: u32 = pool_sizes.iter()
            .filter(|s| s.descriptor_type == descriptor_type)
            .map(|s| s.count)
            .sum();
        have >= need
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn needs(pairs: &[(DescriptorType, u32)]) -> SetNeeds {
        let mut needs = [0; DESCRIPTOR_TYPES.len()];
        for &(ty, count) in pairs {
            needs[ty as usize] = count;
        }
        needs
    }

    fn count(sizes: &[DescriptorPoolSize], ty: DescriptorType) -> u32 {
        sizes.iter().find(|s| s.descriptor_type == ty).map_or(0, |s| s.count)
    }

    #[test]
    fn type_order_matches_declaration() {
        for (i, &ty) in DESCRIPTOR_TYPES.iter().enumerate() {
            assert_eq!(ty as usize, i);
        }
    }

    #[test]
    fn first_block_is_shaped_by_the_asking_set() {
        let block_sizer = BlockSizer::new(BlockSizing::default());
        let pool_sizes = block_sizer.pool_sizes(32, &needs(&[(DescriptorType::UniformBuffer, 1)]));
        assert_eq!(pool_sizes.len(), 1);
        assert_eq!(count(&pool_sizes, DescriptorType::UniformBuffer), 32);
    }

    #[test]
    fn mix_follows_the_average_and_always_fits_the_asking_set() {
        let mut block_sizer = BlockSizer::new(BlockSizing::default());
        let ubo = needs(&[(DescriptorType::UniformBuffer, 1)]);
        for _ in 0..3 {
            block_sizer.record(&ubo);
        }
        let big = needs(&[(DescriptorType::CombinedImageSampler, 40)]);
        let pool_sizes = block_sizer.pool_sizes(32, &big);
        assert_eq!(count(&pool_sizes, DescriptorType::UniformBuffer), 24);
        assert_eq!(count(&pool_sizes, DescriptorType::CombinedImageSampler), 320);
        assert_eq!(count(&pool_sizes, DescriptorType::StorageImage), 0);
    }

    #[test]
    fn set_count_doubles_up_to_the_cap() {
        let mut pool_sizer = BlockSizer::new(BlockSizing::Adaptive { min_sets: 8, max_sets: 50 });

        assert_eq!(pool_sizer.take_block_sets(), 8);
        assert_eq!(pool_sizer.take_block_sets(), 16);
        assert_eq!(pool_sizer.take_block_sets(), 32);
        assert_eq!(pool_sizer.take_block_sets(), 50);
        assert_eq!(pool_sizer.take_block_sets(), 50);
    }

    #[test]
    fn fixed_blocks_must_fit_the_asking_set() {
        let pool_sizes = [DescriptorPoolSize { descriptor_type: DescriptorType::UniformBuffer, count: 4 }];
        assert!(set_fits_in_pool(&pool_sizes, &needs(&[(DescriptorType::UniformBuffer, 4)])));
        assert!(!set_fits_in_pool(&pool_sizes, &needs(&[(DescriptorType::UniformBuffer, 5)])));
        assert!(!set_fits_in_pool(&pool_sizes, &needs(&[(DescriptorType::CombinedImageSampler, 1)])));
    }
}

