use std::collections::VecDeque;

use super::*;

#[derive(Clone, Copy)]
pub enum CompiledResourceData {
    Image { desc: VirtualImageDesc, handle: ImageHandle },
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

pub struct PassResources {
    compiled: CompiledResources,
    output_image: Option<ImageHandle>,
}

impl PassResources {
    pub fn new(compiled_resources: CompiledResources) -> Self {
        Self {
            compiled: compiled_resources,
            output_image: None,
        }
    }

    pub fn get_image(&self, id: ResourceId) -> ImageHandle {
        match self.compiled.nodes[id.0].data {
            CompiledResourceData::Image { handle, .. } => handle,
            CompiledResourceData::Buffer { .. } => panic!("resource {} is a buffer, not an image", id.0),
        }
    }

    pub fn get_buffer(&self, id: ResourceId) -> BufferHandle {
        match self.compiled.nodes[id.0].data {
            CompiledResourceData::Buffer { handle, .. } => handle,
            CompiledResourceData::Image { .. } => panic!("resource {} is an image, not a buffer", id.0),
        }
    }

    pub fn output_image(&self) -> ImageHandle {
        self.output_image.expect("output_image accessed outside of FrameGraph::execute")
    }

    pub(super) fn set_output_image(&mut self, image: ImageHandle) {
        self.output_image = Some(image);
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
            resource_writers[write.resource.0].push(PassId(i))
        }
        for read in &pass.reads {
            resource_readers[read.resource.0].push(PassId(i))
        }
    }

    let num_passes = layout.passes.len();
    let mut dep_info: Vec<PassDependancyInfo> = vec![PassDependancyInfo::default(); num_passes];

    for resource in 0..layout.resources.len() {
        for writer in &resource_writers[resource] {
            for reader in &resource_readers[resource] {
                dep_info[writer.0].dependants.push(*reader);
                dep_info[reader.0].dependencies.push(*writer);
            }
        }
    }

    dep_info
}

fn gather_live_passes(layout: &FrameGraphLayout, dep_info: &[PassDependancyInfo]) -> Vec<bool> {
    let num_passes = layout.passes.len();
    let mut live = vec![false; num_passes];

    let output_pass = layout.passes.iter()
        .position(|pass| pass.write_to_output)
        .expect("Frame graph has no output pass");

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

    live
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

pub fn get_execution_order(layout: &FrameGraphLayout) -> Vec<PassId> {
    let dep_info = build_dependancy_information(layout);
    let live = gather_live_passes(layout, &dep_info);
    let order = topo_sort(&dep_info);

    let living_ordered: Vec<PassId> = order.into_iter()
        .filter(|pass| live[pass.0])
        .collect();

    living_ordered
}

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

pub fn build_pass_barriers(
    passes: &[PassNode],
    order: &[PassId],
    compiled: &CompiledResources,
) -> Vec<Vec<ImageBarrier>> {
    let mut current_state: Vec<Option<ResourceAccess>> = vec![None; compiled.nodes.len()];
    let mut all_barriers = Vec::with_capacity(order.len());

    for &pass_id in order {
        let pass = &passes[pass_id.0];
        let mut barriers = Vec::new();

        for access in pass.reads.iter().chain(pass.writes.iter()) {
            let idx = access.resource.0;
            let node = &compiled.nodes[idx];

            let CompiledResourceData::Image { desc, handle } = &node.data else { continue };

            let needs_barrier = match &current_state[idx] {
                None => true,
                Some(prev) => prev.layout != access.layout || prev.sync != access.sync,
            };

            if needs_barrier {
                let src = current_state[idx].unwrap_or(ResourceAccess {
                    resource: access.resource,
                    sync: SyncPoint::NONE,
                    layout: ImageLayout::Undefined,
                });
                barriers.push(get_image_barrier(*handle, desc, &src, access));
            }

            current_state[idx] = Some(*access);
        }

        all_barriers.push(barriers);
    }

    all_barriers
}


