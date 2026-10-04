use std::collections::VecDeque;

use super::{
    VirtualImageDesc,
    ImageHandle,
    ImageViewHandle,
    DescriptorSetHandle,
    SamplerHandle,
    DescriptorPoolHandle,
    PipelineLayoutHandle,
    ResourceAllocError,
    DescriptorPoolSize,
    DescriptorType,
    DescriptorPoolInfo,
    sampled_image_binding,
    storage_image_binding,
    ImageUsage,
    DescriptorSetInfo,
    ResourceNode,
    VirtualResourceDesc,
    DescriptorWrite,
    ImageLayout,
    VirtualBufferDesc,
    BufferHandle,
    ResourceLifetime,
    ResourceId,
    PassId,
    FrameGraphLayout,
    ResourceAccess,
    ImageBarrier,
    PassNode,
    SyncPoint,
    CommandError
};

use crate::context::Context;
use crate::core::pipelines::layout::{PipelineLayout, PipelineLayoutBuilder};
use crate::core::resources::{
    descriptor::{pool::DescriptorPool, set::DescriptorSet},
    sampler::Sampler,
};

#[derive(Clone, Copy)]
pub struct GraphImage {
    pub desc: VirtualImageDesc,
    pub image: ImageHandle,
    pub view: ImageViewHandle,
    pub extent: [u32; 2],
    pub sampled: Option<SampledImageDescriptor>,
    pub storage_set: Option<DescriptorSetHandle>,
}

impl GraphImage {
    #[must_use]
    pub fn sampled_set(&self) -> Option<DescriptorSetHandle> {
        self.sampled.map(|s| s.set)
    }
}

#[derive(Clone, Copy)]
pub struct SampledImageDescriptor {
    pub set: DescriptorSetHandle,
    pub(super) sampler: SamplerHandle,
}

pub(super) struct GraphDescriptors {
    pools: Option<GraphDescriptorPools>,
}

struct GraphDescriptorPools {
    pool:           DescriptorPoolHandle,
    sampled_layout: PipelineLayoutHandle,
    storage_layout: PipelineLayoutHandle,
}

impl GraphDescriptors {
    pub(super) fn new(
        ctx:       &Context,
        n_sampled: u32,
        n_storage: u32,
    ) -> Result<Self, ResourceAllocError> {
        if n_sampled + n_storage == 0 {
            return Ok(Self { pools: None });
        }

        let mut pool_sizes = Vec::new();
        if n_sampled > 0 {
            pool_sizes.push(DescriptorPoolSize {
                descriptor_type: DescriptorType::CombinedImageSampler,
                count:           n_sampled,
            });
        }
        if n_storage > 0 {
            pool_sizes.push(DescriptorPoolSize {
                descriptor_type: DescriptorType::StorageImage,
                count:           n_storage,
            });
        }

        let pool = DescriptorPool::new(ctx, &DescriptorPoolInfo {
            max_sets:              n_sampled + n_storage,
            pool_sizes,
            allow_individual_free: false,
            update_after_bind:     false,
            name:                  Some("frame_graph_descriptor_pool".into()),
        }).map_err(|error| ResourceAllocError::DescriptorPool { error })?;

        let sampled_layout = PipelineLayout::new(
            ctx,
            &PipelineLayoutBuilder::new()
                .set([sampled_image_binding(0)])
                .build_with_name("frame_graph_sampled_layout"),
        ).map_err(|error| ResourceAllocError::DescriptorLayout { error })?;

        let storage_layout = PipelineLayout::new(
            ctx,
            &PipelineLayoutBuilder::new()
                .set([storage_image_binding(0)])
                .build_with_name("frame_graph_storage_layout"),
        ).map_err(|error| ResourceAllocError::DescriptorLayout { error })?;

        Ok(Self { pools: Some(GraphDescriptorPools { pool, sampled_layout, storage_layout }) })
    }

    pub(super) fn allocate_image(
        &self,
        ctx:  &Context,
        name: &str,
        img:  &mut GraphImage,
    ) -> Result<(), ResourceAllocError> {
        let Some(pools) = &self.pools else { return Ok(()) };
        pools.allocate_image(ctx, name, img)
    }

    pub(super) fn destroy(&self, ctx: &Context) {
        if let Some(pools) = &self.pools {
            let _ = ctx.resources.pipeline_layouts.destroy(pools.sampled_layout);
            let _ = ctx.resources.pipeline_layouts.destroy(pools.storage_layout);
            let _ = ctx.resources.descriptor_pools.destroy(pools.pool);
        }
    }
}

impl GraphDescriptorPools {
    fn allocate_image(
        &self,
        ctx:  &Context,
        name: &str,
        img:  &mut GraphImage,
    ) -> Result<(), ResourceAllocError> {
        let usage = img.desc.usage;

        if usage.contains(ImageUsage::SAMPLED)
            && let Some(vsi) = img.desc.sampler {
                let sampler = Sampler::new(ctx, &vsi.to_sampler_info(format!("{name}_sampler")))
                    .map_err(|error| ResourceAllocError::Sampler { name: name.to_string(), error })?;
                let set = DescriptorSet::new(ctx, &DescriptorSetInfo {
                    pool:      self.pool,
                    layout:    self.sampled_layout,
                    set_index: 0,
                    name:      Some(format!("{name}_sampled_set")),
                }).map_err(|error| ResourceAllocError::DescriptorSet { name: name.to_string(), error })?;
                img.sampled = Some(SampledImageDescriptor { set, sampler });
            }

        if usage.contains(ImageUsage::STORAGE) {
            let set = DescriptorSet::new(ctx, &DescriptorSetInfo {
                pool:      self.pool,
                layout:    self.storage_layout,
                set_index: 0,
                name:      Some(format!("{name}_storage_set")),
            }).map_err(|error| ResourceAllocError::DescriptorSet { name: name.to_string(), error })?;
            img.storage_set = Some(set);
        }

        write_image_descriptors(ctx, name, img)
    }
}

pub(super) fn count_image_descriptors(resources: &[ResourceNode]) -> (u32, u32) {
    let mut n_sampled = 0;
    let mut n_storage = 0;
    for node in resources {
        if let VirtualResourceDesc::Image(img) = &node.desc {
            if img.usage.contains(ImageUsage::SAMPLED) && img.sampler.is_some() {
                n_sampled += 1;
            }
            if img.usage.contains(ImageUsage::STORAGE) {
                n_storage += 1;
            }
        }
    }
    (n_sampled, n_storage)
}

pub(super) fn write_image_descriptors(
    ctx:  &Context,
    name: &str,
    img:  &GraphImage,
) -> Result<(), ResourceAllocError> {
    if let Some(sampled) = img.sampled {
        ctx.resources.descriptor_sets.with(&sampled.set, |ds| {
            ds.update(ctx, &[DescriptorWrite::CombinedImageSampler {
                binding:       0,
                array_element: 0,
                sampler:       sampled.sampler,
                view:          img.view,
                layout:        ImageLayout::ReadOnly,
            }]);
        }).map_err(|error| ResourceAllocError::DescriptorWrite { name: name.to_string(), error })?;
    }

    if let Some(set) = img.storage_set {
        ctx.resources.descriptor_sets.with(&set, |ds| {
            ds.update(ctx, &[DescriptorWrite::StorageImage {
                binding:       0,
                array_element: 0,
                view:          img.view,
                layout:        ImageLayout::General,
            }]);
        }).map_err(|error| ResourceAllocError::DescriptorWrite { name: name.to_string(), error })?;
    }

    Ok(())
}

#[derive(Clone, Copy)]
pub enum CompiledResourceData {
    Image(GraphImage),
    Buffer { desc: VirtualBufferDesc, handle: BufferHandle },
}

pub struct CompiledResourceNode {
    pub name: String,
    pub lifetime: ResourceLifetime,
    pub data: CompiledResourceData,
}

pub struct CompiledResources {
    pub nodes: Vec<CompiledResourceNode>,
}

#[derive(Clone, Copy)]
pub struct OutputInfo {
    pub image: ImageHandle,
    pub view: ImageViewHandle,
    pub extent: [u32; 2],
}

pub struct PassResources {
    pub(super) compiled: CompiledResources,
    output: Option<OutputInfo>,
}

impl PassResources {
    #[must_use]
    pub fn new(compiled_resources: CompiledResources) -> Self {
        Self {
            compiled: compiled_resources,
            output: None,
        }
    }

    fn node_data(&self, id: ResourceId) -> Result<&CompiledResourceData, CommandError> {
        self.compiled.nodes.get(id.0)
            .map(|node| &node.data)
            .ok_or(CommandError::InvalidGraphResource { id: id.0 })
    }

    pub fn get_image(&self, id: ResourceId) -> Result<GraphImage, CommandError> {
        match *self.node_data(id)? {
            CompiledResourceData::Image(img) => Ok(img),
            CompiledResourceData::Buffer { .. } => Err(CommandError::NotAnImage { id: id.0 }),
        }
    }

    pub fn get_buffer(&self, id: ResourceId) -> Result<BufferHandle, CommandError> {
        match *self.node_data(id)? {
            CompiledResourceData::Buffer { handle, .. } => Ok(handle),
            CompiledResourceData::Image(_) => Err(CommandError::NotABuffer { id: id.0 }),
        }
    }

    pub fn output(&self) -> Result<OutputInfo, CommandError> {
        self.output.ok_or(CommandError::NoFrameOutput)
    }

    pub(super) fn set_output(&mut self, image: ImageHandle, view: ImageViewHandle, extent: [u32; 2]) {
        self.output = Some(OutputInfo { image, view, extent });
    }
}

#[derive(Default, Clone)]
struct PassDependancyInfo {
    dependants: Vec<PassId>,
    dependencies: Vec<PassId>,
}

fn build_dependancy_information(layout: &FrameGraphLayout) -> Vec<PassDependancyInfo> {
    let mut resource_writers: Vec<Vec<PassId>> = vec![vec![]; layout.resources.len()];
    let mut resource_readers: Vec<Vec<PassId>> = vec![vec![]; layout.resources.len()];

    for (i, pass) in layout.passes.iter().enumerate() {
        for write in &pass.writes {
            resource_writers[write.resource.0].push(PassId(i));
        }
        for read in &pass.reads {
            resource_readers[read.resource.0].push(PassId(i));
        }
    }

    let num_passes = layout.passes.len();
    let mut dep_info: Vec<PassDependancyInfo> = vec![PassDependancyInfo::default(); num_passes];

    for resource in 0..layout.resources.len() {
        for writer in &resource_writers[resource] {
            for reader in &resource_readers[resource] {
                if writer.0 == reader.0 { continue; }
                dep_info[writer.0].dependants.push(*reader);
                dep_info[reader.0].dependencies.push(*writer);
            }
        }
    }

    dep_info
}

fn gather_live_passes(layout: &FrameGraphLayout, dep_info: &[PassDependancyInfo]) -> Result<Vec<bool>, ResourceAllocError> {
    let num_passes = layout.passes.len();
    let mut live = vec![false; num_passes];

    let output_pass = layout.passes.iter()
        .position(|pass| pass.output_access.is_some())
        .ok_or(ResourceAllocError::NoOutputPass)?;

    let mut queue = VecDeque::new();
    queue.push_back(PassId(output_pass));

    while let Some(id) = queue.pop_front() {
        if live[id.0] { continue; }
        live[id.0] = true;
        for &dep in &dep_info[id.0].dependencies {
            if !live[dep.0] {
                queue.push_back(dep);
            }
        }
    }

    Ok(live)
}

fn topo_sort(dep_info: &[PassDependancyInfo]) -> Vec<PassId> {
    let num_passes = dep_info.len();
    let mut remaining_deps: Vec<usize> = dep_info.iter().map(|d| d.dependencies.len()).collect();

    let mut queue: VecDeque<PassId> = (0..num_passes)
        .filter(|&i| remaining_deps[i] == 0)
        .map(PassId)
        .collect();

    let mut order = Vec::with_capacity(num_passes);

    while let Some(id) = queue.pop_front() {
        order.push(id);
        for &dependant in &dep_info[id.0].dependants {
            remaining_deps[dependant.0] -= 1;
            if remaining_deps[dependant.0] == 0 {
                queue.push_back(dependant);
            }
        }
    }

    order
}

pub fn get_execution_order(layout: &FrameGraphLayout) -> Result<Vec<PassId>, ResourceAllocError> {
    let dep_info = build_dependancy_information(layout);
    let live = gather_live_passes(layout, &dep_info)?;
    let order = topo_sort(&dep_info);

    let living_ordered: Vec<PassId> = order.into_iter()
        .filter(|pass| live[pass.0])
        .collect();

    Ok(living_ordered)
}

#[must_use]
pub fn get_image_barrier(image: ImageHandle, desc: &VirtualImageDesc, src: &ResourceAccess, dst: &ResourceAccess) -> ImageBarrier {
    ImageBarrier {
        image,
        aspect: desc.format.aspect(),
        old_layout: src.layout,
        new_layout: dst.layout,
        src_stage: src.sync.stage,
        src_access: src.sync.access,
        dst_stage: dst.sync.stage,
        dst_access: dst.sync.access,
        base_mip: 0,
        mip_count: desc.mip_levels,
        base_layer: 0,
        layer_count: desc.image_type.size,
    }
}

#[must_use]
pub fn build_pass_barriers(
    passes: &[PassNode],
    order: &[PassId],
    compiled: &CompiledResources,
) -> Vec<Vec<ImageBarrier>> {
    let mut previous_frame: Vec<Option<ResourceAccess>> = vec![None; compiled.nodes.len()];
    for &pass_id in order {
        let pass = &passes[pass_id.0];
        for access in pass.reads.iter().chain(pass.writes.iter()) {
            previous_frame[access.resource.0] = Some(*access);
        }
    }

    let mut current_state: Vec<Option<ResourceAccess>> = vec![None; compiled.nodes.len()];
    let mut all_barriers = Vec::with_capacity(order.len());

    for &pass_id in order {
        let pass = &passes[pass_id.0];
        let mut barriers = Vec::new();

        for access in pass.reads.iter().chain(pass.writes.iter()) {
            let idx = access.resource.0;
            let node = &compiled.nodes[idx];

            let CompiledResourceData::Image(img) = &node.data else { continue };

            let needs_barrier = match &current_state[idx] {
                None => true,
                Some(prev) => prev.layout != access.layout || prev.sync != access.sync,
            };

            if needs_barrier {
                let src = current_state[idx].unwrap_or(ResourceAccess {
                    resource: access.resource,
                    sync: previous_frame[idx].map_or(SyncPoint::NONE, |last| last.sync),
                    layout: ImageLayout::Undefined,
                });
                barriers.push(get_image_barrier(img.image, &img.desc, &src, access));
            }

            current_state[idx] = Some(*access);
        }

        all_barriers.push(barriers);
    }

    all_barriers
}


