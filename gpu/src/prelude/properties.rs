use bitflags::bitflags;

use crate::prelude::{QueueCapabilities, ShaderStages};

#[derive(Debug, Clone)]
pub struct DeviceProperties {
    pub instance:            InstanceProperties,
    pub adapter:             AdapterProperties,
    pub driver:              DriverProperties,
    pub limits:              DeviceLimits,
    pub memory:              MemoryProperties,
    pub queue_families:      Vec<QueueFamilyProperties>,
    pub subgroup:            SubgroupProperties,
    pub descriptor_indexing: DescriptorIndexingLimits,
    pub acceleration_structure: Option<AccelerationStructureLimits>,
    pub ray_tracing_pipeline:   Option<RayTracingPipelineProperties>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ApiVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl std::fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstanceProperties {
    pub api_version: ApiVersion,
    pub validation:  bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceType {
    Discrete,
    Integrated,
    Virtual,
    Cpu,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Vendor {
    Amd,
    Nvidia,
    Intel,
    Arm,
    Qualcomm,
    Apple,
    ImgTec,
    Microsoft,
    Mesa,
    Other(u32),
}

impl Vendor {
    #[must_use]
    pub fn from_id(id: u32) -> Self {
        match id {
            0x1002  => Self::Amd,
            0x10DE  => Self::Nvidia,
            0x8086  => Self::Intel,
            0x13B5  => Self::Arm,
            0x5143  => Self::Qualcomm,
            0x106B  => Self::Apple,
            0x1010  => Self::ImgTec,
            0x1414  => Self::Microsoft,
            0x10005 => Self::Mesa,
            other   => Self::Other(other),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterProperties {
    pub name:        String,
    pub device_type: DeviceType,
    pub vendor:      Vendor,
    pub vendor_id:   u32,
    pub device_id:   u32,
    pub api_version: ApiVersion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverProperties {
    pub name:    String,
    pub info:    String,
    pub version: String,
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct SampleCounts: u32 {
        const X1  = 1 << 0;
        const X2  = 1 << 1;
        const X4  = 1 << 2;
        const X8  = 1 << 3;
        const X16 = 1 << 4;
        const X32 = 1 << 5;
        const X64 = 1 << 6;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeviceLimits {
    // Images and samplers
    pub max_image_dimension_1d:   u32,
    pub max_image_dimension_2d:   u32,
    pub max_image_dimension_3d:   u32,
    pub max_image_dimension_cube: u32,
    pub max_image_array_layers:   u32,
    pub max_sampler_anisotropy:   f32,
    pub max_sampler_lod_bias:     f32,

    // Render targets
    pub max_framebuffer_width:   u32,
    pub max_framebuffer_height:  u32,
    pub max_framebuffer_layers:  u32,
    pub max_color_attachments:   u32,
    pub color_sample_counts:     SampleCounts,
    pub depth_sample_counts:     SampleCounts,
    pub stencil_sample_counts:   SampleCounts,
    pub max_multiview_view_count: u32,

    // Buffers and memory
    pub max_buffer_size:                     u64,
    pub max_uniform_buffer_range:            u32,
    pub max_storage_buffer_range:            u32,
    pub max_texel_buffer_elements:           u32,
    pub max_inline_uniform_block_size:       u32,
    pub min_uniform_buffer_offset_alignment: u64,
    pub min_storage_buffer_offset_alignment: u64,
    pub min_texel_buffer_offset_alignment:   u64,
    pub max_push_constants_size:             u32,
    pub max_memory_allocation_size:          u64,
    pub max_memory_allocation_count:         u32,
    pub max_sampler_allocation_count:        u32,

    // Descriptors
    pub max_bound_descriptor_sets:                u32,
    pub max_per_set_descriptors:                  u32,
    pub max_per_stage_resources:                  u32,
    pub max_per_stage_descriptor_samplers:        u32,
    pub max_per_stage_descriptor_uniform_buffers: u32,
    pub max_per_stage_descriptor_storage_buffers: u32,
    pub max_per_stage_descriptor_sampled_images:  u32,
    pub max_per_stage_descriptor_storage_images:  u32,
    pub max_descriptor_set_samplers:                 u32,
    pub max_descriptor_set_uniform_buffers:          u32,
    pub max_descriptor_set_uniform_buffers_dynamic:  u32,
    pub max_descriptor_set_storage_buffers:          u32,
    pub max_descriptor_set_storage_buffers_dynamic:  u32,
    pub max_descriptor_set_sampled_images:           u32,
    pub max_descriptor_set_storage_images:           u32,

    // Vertex and fragment stages
    pub max_vertex_input_attributes:       u32,
    pub max_vertex_input_bindings:         u32,
    pub max_vertex_input_attribute_offset: u32,
    pub max_vertex_input_binding_stride:   u32,
    pub max_vertex_output_components:      u32,
    pub max_fragment_input_components:     u32,
    pub max_clip_distances:                u32,
    pub max_cull_distances:                u32,

    // Rasterisation and drawing
    pub max_viewports:              u32,
    pub max_viewport_dimensions:    [u32; 2],
    pub viewport_bounds_range:      [f32; 2],
    pub point_size_range:           [f32; 2],
    pub line_width_range:           [f32; 2],
    pub max_draw_indirect_count:    u32,
    pub max_draw_indexed_index_value: u32,

    // Compute
    pub max_compute_workgroup_count:       [u32; 3],
    pub max_compute_workgroup_size:        [u32; 3],
    pub max_compute_workgroup_invocations: u32,
    pub max_compute_shared_memory_size:    u32,

    // Timing and sync
    /// Nanoseconds per GPU timestamp tick.
    pub timestamp_period:                     f32,
    pub timestamp_compute_and_graphics:       bool,
    pub max_timeline_semaphore_value_difference: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryProperties {
    pub heaps:              Vec<MemoryHeap>,
    pub device_local_bytes: u64,
    pub host_visible_device_local_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryHeap {
    pub size:         u64,
    pub device_local: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueFamilyProperties {
    pub capabilities:         QueueCapabilities,
    pub queue_count:          u32,
    pub timestamp_valid_bits: u32,
    pub min_image_transfer_granularity: [u32; 3],
}

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct SubgroupOperations: u32 {
        const BASIC            = 1 << 0;
        const VOTE             = 1 << 1;
        const ARITHMETIC       = 1 << 2;
        const BALLOT           = 1 << 3;
        const SHUFFLE          = 1 << 4;
        const SHUFFLE_RELATIVE = 1 << 5;
        const CLUSTERED        = 1 << 6;
        const QUAD             = 1 << 7;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubgroupProperties {
    pub size:             u32,
    pub min_size:         u32,
    pub max_size:         u32,
    pub supported_stages: ShaderStages,
    pub operations:       SubgroupOperations,
    pub quad_operations_in_all_stages: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DescriptorIndexingLimits {
    pub max_descriptors_in_all_pools:             u32,
    pub max_per_stage_resources:                  u32,
    pub max_per_stage_descriptor_samplers:        u32,
    pub max_per_stage_descriptor_uniform_buffers: u32,
    pub max_per_stage_descriptor_storage_buffers: u32,
    pub max_per_stage_descriptor_sampled_images:  u32,
    pub max_per_stage_descriptor_storage_images:  u32,
    pub max_descriptor_set_samplers:                u32,
    pub max_descriptor_set_uniform_buffers:         u32,
    pub max_descriptor_set_uniform_buffers_dynamic: u32,
    pub max_descriptor_set_storage_buffers:         u32,
    pub max_descriptor_set_storage_buffers_dynamic: u32,
    pub max_descriptor_set_sampled_images:          u32,
    pub max_descriptor_set_storage_images:          u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccelerationStructureLimits {
    pub max_geometry_count:  u64,
    pub max_instance_count:  u64,
    pub max_primitive_count: u64,
    pub max_per_stage_descriptor_acceleration_structures: u32,
    pub max_descriptor_set_acceleration_structures:       u32,
    pub min_scratch_offset_alignment: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RayTracingPipelineProperties {
    pub shader_group_handle_size:      u32,
    pub shader_group_handle_alignment: u32,
    pub shader_group_base_alignment:   u32,
    pub max_shader_group_stride:       u32,
    pub max_ray_recursion_depth:       u32,
    pub max_ray_dispatch_invocation_count: u32,
    pub max_ray_hit_attribute_size:    u32,
}

