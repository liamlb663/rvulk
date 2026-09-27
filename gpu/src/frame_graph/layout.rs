
use std::sync::Arc;

use super::{Filter, MipmapMode, AddressMode, BorderColor, SamplerInfo, ImageExtent, ImageFormat, ImageUsage, ImageType, SampleCount, ShaderStages, DescriptorBinding, DescriptorType, DescriptorBindingFlags, Context, ImageHandle, ImageCreateError, ImageDescription, ImageTiling, ImageLayout, MemoryUsage, MemoryFlags, Image, BufferUsage, BufferHandle, BufferCreateError, BufferDescription, Buffer, PassKind, ResourceAccess, SyncPoint, ResourceId, Recording, PassResources, CommandError, PassNode, ResourceNode, ResourceLifetime, FrameGraph, ResourceAllocError, get_execution_order, CompiledResourceNode, CompiledResources, count_image_descriptors, GraphDescriptors, CompiledResourceData, build_pass_barriers};

#[derive(Clone, Copy)]
pub struct VirtualSamplerInfo {
    pub mag_filter:     Filter,
    pub min_filter:     Filter,
    pub mip_mode:       MipmapMode,
    pub address_u:      AddressMode,
    pub address_v:      AddressMode,
    pub address_w:      AddressMode,
    pub mip_lod_bias:   f32,
    pub max_anisotropy: Option<f32>,
    pub min_lod:        f32,
    pub max_lod:        f32,
    pub border_color:   BorderColor,
}

impl VirtualSamplerInfo {
    #[must_use]
    pub fn linear_clamp() -> Self {
        Self {
            mag_filter:     Filter::Linear,
            min_filter:     Filter::Linear,
            mip_mode:       MipmapMode::Linear,
            address_u:      AddressMode::ClampToEdge,
            address_v:      AddressMode::ClampToEdge,
            address_w:      AddressMode::ClampToEdge,
            mip_lod_bias:   0.0,
            max_anisotropy: None,
            min_lod:        0.0,
            max_lod:        ash::vk::LOD_CLAMP_NONE,
            border_color:   BorderColor::OpaqueBlack,
        }
    }

    #[must_use]
    pub fn nearest_clamp() -> Self {
        Self {
            mag_filter: Filter::Nearest,
            min_filter: Filter::Nearest,
            mip_mode:   MipmapMode::Nearest,
            ..Self::linear_clamp()
        }
    }

    pub(super) fn to_sampler_info(self, name: String) -> SamplerInfo {
        SamplerInfo {
            mag_filter:     self.mag_filter,
            min_filter:     self.min_filter,
            mip_mode:       self.mip_mode,
            address_u:      self.address_u,
            address_v:      self.address_v,
            address_w:      self.address_w,
            mip_lod_bias:   self.mip_lod_bias,
            max_anisotropy: self.max_anisotropy,
            min_lod:        self.min_lod,
            max_lod:        self.max_lod,
            border_color:   self.border_color,
            name:           Some(name),
        }
    }
}

#[derive(Clone, Copy)]
pub struct VirtualImageDesc {
    pub extent: ImageExtent,
    pub format: ImageFormat,
    pub usage: ImageUsage,
    pub image_type: ImageType,
    pub mip_levels: u32,
    pub samples: SampleCount,
    pub sampler: Option<VirtualSamplerInfo>,
}

#[must_use]
pub fn graph_image_stages() -> ShaderStages {
    ShaderStages::VERTEX | ShaderStages::FRAGMENT | ShaderStages::COMPUTE
}

#[must_use]
pub fn sampled_image_binding(binding: u32) -> DescriptorBinding {
    DescriptorBinding {
        binding,
        descriptor_type: DescriptorType::CombinedImageSampler,
        count:           1,
        stages:          graph_image_stages(),
        flags:           DescriptorBindingFlags::empty(),
    }
}

#[must_use]
pub fn storage_image_binding(binding: u32) -> DescriptorBinding {
    DescriptorBinding {
        binding,
        descriptor_type: DescriptorType::StorageImage,
        count:           1,
        stages:          graph_image_stages(),
        flags:           DescriptorBindingFlags::empty(),
    }
}

impl VirtualImageDesc {
    pub(super) fn allocate(&self, context: &Context, name: &str, compile_extent: [u32; 2]) -> Result<ImageHandle, ImageCreateError> {
        let desc = ImageDescription {
            name: Some(name.to_string()),
            image_type: self.image_type,
            extent: self.extent.resolve_extent(compile_extent),
            mip_levels: self.mip_levels,
            samples: self.samples,
            tiling: ImageTiling::Optimal,
            initial_layout: ImageLayout::Undefined,
            image_usage: self.usage,
            memory_usage: MemoryUsage::GpuOnly,
            memory_flags: MemoryFlags::NONE,
            format: self.format,
        };

        Image::new(context, &desc)
    }
}

#[derive(Clone, Copy)]
pub struct VirtualBufferDesc {
    pub size: u64,
    pub usage: BufferUsage,
}

impl VirtualBufferDesc {
    pub(super) fn allocate(&self, context: &Context, name: &str) -> Result<BufferHandle, BufferCreateError> {
        let desc = BufferDescription {
            name: Some(name.to_string()),
            size: self.size,
            minimum_alignment: None,
            buffer_usage: self.usage,
            memory_usage: MemoryUsage::GpuOnly,
            memory_flags: MemoryFlags::NONE,
        };

        Buffer::new(context, &desc)
    }
}

pub enum VirtualResourceDesc {
    Image(VirtualImageDesc),
    Buffer(VirtualBufferDesc),
}

pub struct PassBuilder {
    pub name: String,
    pub kind: PassKind,
    pub reads: Vec<ResourceAccess>,
    pub writes: Vec<ResourceAccess>,
    pub output_access: Option<(SyncPoint, ImageLayout)>,
}

impl PassBuilder {
    fn new(name: impl Into<String>, kind: PassKind) -> Self {
        Self { name: name.into(), kind, reads: vec![], writes: vec![], output_access: None }
    }

    pub fn add_read(&mut self, id: ResourceId, sync: SyncPoint, layout: ImageLayout) {
        self.reads.push(ResourceAccess { resource: id, sync, layout });
    }

    pub fn add_write(&mut self, id: ResourceId, sync: SyncPoint, layout: ImageLayout) {
        self.writes.push(ResourceAccess { resource: id, sync, layout });
    }

    pub fn write_to_output(&mut self, sync: SyncPoint, layout: ImageLayout) {
        self.output_access = Some((sync, layout));
    }

    fn build<E>(self, execute: E) -> PassNode
    where E: Fn(&mut Recording, &PassResources) -> Result<(), CommandError> + Send + Sync + 'static
    {
        PassNode {
            name: self.name,
            kind: self.kind,
            reads: self.reads,
            writes: self.writes,
            output_access: self.output_access,
            execute: Box::new(execute),
        }
    }
}

pub struct FrameGraphLayout {
    pub passes: Vec<PassNode>,
    pub resources: Vec<ResourceNode>,
}

impl Default for FrameGraphLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameGraphLayout {
    #[must_use]
    pub fn new() -> Self { Self { passes: vec![], resources: vec![] } }

    pub fn add_resource(
        &mut self,
        name: impl Into<String>,
        desc: VirtualResourceDesc,
        lifetime: ResourceLifetime,
    ) -> ResourceId {
        let node = ResourceNode {
            name: name.into(),
            desc,
            lifetime
        };

        self.resources.push(node);
        ResourceId(self.resources.len() - 1)
    }

    pub fn add_pass<S, E>(
        &mut self,
        name: impl Into<String>,
        kind: PassKind,
        setup: S,
        execute: E
    )
    where
        S: Fn(&mut PassBuilder),
        E: Fn(&mut Recording, &PassResources) -> Result<(), CommandError> + Send + Sync + 'static,
    {
        let mut builder = PassBuilder::new(name, kind);
        setup(&mut builder);
        let pass_node = builder.build::<E>(execute);
        self.passes.push(pass_node);
    }

    pub fn compile(self, context: Arc<Context>, compile_extent: [u32; 2]) -> Result<FrameGraph, ResourceAllocError> {
        let order = get_execution_order(&self)?;

        let nodes: Result<Vec<CompiledResourceNode>, ResourceAllocError> = self.resources.iter()
            .map(|node| node.compile(&context, compile_extent))
            .collect();

        let mut compiled_resources = CompiledResources { nodes: nodes? };

        let (n_sampled, n_storage) = count_image_descriptors(&self.resources);
        let descriptors = GraphDescriptors::new(&context, n_sampled, n_storage)?;
        for node in &mut compiled_resources.nodes {
            let name = node.name.clone();
            if let CompiledResourceData::Image(ref mut img) = node.data {
                descriptors.allocate_image(&context, &name, img)?;
            }
        }

        let pass_barriers = build_pass_barriers(&self.passes, &order, &compiled_resources);
        let resources = PassResources::new(compiled_resources);

        Ok(FrameGraph {
            context,
            passes: self.passes,
            execute_order: order,
            resources,
            pass_barriers,
            descriptors,
        })
    }
}

