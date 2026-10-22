use std::ffi::CStr;

use ash::vk;

use crate::prelude::{
    AccelerationStructureLimits, AdapterProperties, ApiVersion, DescriptorIndexingLimits,
    DeviceLimits, DeviceProperties, DeviceType, DriverProperties, InstanceProperties, MemoryHeap,
    MemoryProperties, QueueFamilyProperties, RayTracingPipelineProperties, SampleCounts, ShaderStages,
    SubgroupOperations, SubgroupProperties, Vendor,
};

use super::{features::Features, instance::Instance, selection::get_queue_capabilities, surface::Surface};

pub(super) fn query(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    surface:  Option<&Surface>,
    features: Features,
) -> (DeviceProperties, vk::PhysicalDeviceProperties) {
    let mut v11 = vk::PhysicalDeviceVulkan11Properties::default();
    let mut v12 = vk::PhysicalDeviceVulkan12Properties::default();
    let mut v13 = vk::PhysicalDeviceVulkan13Properties::default();
    let mut accel = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
    let mut rt    = vk::PhysicalDeviceRayTracingPipelinePropertiesKHR::default();

    let has_accel = features.contains(Features::ACCELERATION_STRUCTURE);
    let has_rt    = features.contains(Features::RAY_TRACING_PIPELINE);

    let core = {
        let mut props2 = vk::PhysicalDeviceProperties2::default()
            .push_next(&mut v11)
            .push_next(&mut v12)
            .push_next(&mut v13);
        if has_accel { props2 = props2.push_next(&mut accel); }
        if has_rt    { props2 = props2.push_next(&mut rt); }

        // SAFETY: `physical` was created from `instance`, which is still alive
        // The device supports Vulkan 1.3, so the 1.1-1.3 structs are valid
        unsafe { instance.vk.get_physical_device_properties2(physical, &mut props2) };
        props2.properties
    };

    // SAFETY: `physical` was created from `instance`, which is alive
    let memory = unsafe { instance.vk.get_physical_device_memory_properties(physical) };
    // SAFETY: see above
    let families = unsafe { instance.vk.get_physical_device_queue_family_properties(physical) };

    let properties = DeviceProperties {
        instance:            instance_properties(instance),
        adapter:             adapter_properties(&core),
        driver:              driver_properties(&core, &v12),
        limits:              device_limits(&core.limits, &v11, &v12, &v13),
        memory:              memory_properties(&memory),
        queue_families:      (0u32..).zip(&families)
            .map(|(index, family)| queue_family_properties(physical, surface, index, family))
            .collect(),
        subgroup:            subgroup_properties(&v11, &v13),
        descriptor_indexing: descriptor_indexing_limits(&v12),
        acceleration_structure: has_accel.then(|| acceleration_structure_limits(&accel)),
        ray_tracing_pipeline:   has_rt.then(|| ray_tracing_pipeline_properties(&rt)),
    };

    (properties, core)
}

fn instance_properties(instance: &Instance) -> InstanceProperties {
    // SAFETY: `instance.entry` holds a loaded loader. `None` means a 1.0 loader.
    let version = unsafe { instance.entry.try_enumerate_instance_version() }
        .ok()
        .flatten()
        .unwrap_or(vk::API_VERSION_1_0);

    InstanceProperties {
        api_version: api_version(version),
        validation:  instance.debug_utils.is_some(),
    }
}

fn adapter_properties(p: &vk::PhysicalDeviceProperties) -> AdapterProperties {
    AdapterProperties {
        name:        c_str_string(p.device_name_as_c_str()),
        device_type: p.device_type.into(),
        vendor:      Vendor::from_id(p.vendor_id),
        vendor_id:   p.vendor_id,
        device_id:   p.device_id,
        api_version: api_version(p.api_version),
    }
}

fn driver_properties(p: &vk::PhysicalDeviceProperties, v12: &vk::PhysicalDeviceVulkan12Properties) -> DriverProperties {
    DriverProperties {
        name:    c_str_string(v12.driver_name_as_c_str()),
        info:    c_str_string(v12.driver_info_as_c_str()),
        version: driver_version(p.vendor_id, p.driver_version),
    }
}

fn device_limits(
    l:   &vk::PhysicalDeviceLimits,
    v11: &vk::PhysicalDeviceVulkan11Properties,
    v12: &vk::PhysicalDeviceVulkan12Properties,
    v13: &vk::PhysicalDeviceVulkan13Properties,
) -> DeviceLimits {
    DeviceLimits {
        max_image_dimension_1d:   l.max_image_dimension1_d,
        max_image_dimension_2d:   l.max_image_dimension2_d,
        max_image_dimension_3d:   l.max_image_dimension3_d,
        max_image_dimension_cube: l.max_image_dimension_cube,
        max_image_array_layers:   l.max_image_array_layers,
        max_sampler_anisotropy:   l.max_sampler_anisotropy,
        max_sampler_lod_bias:     l.max_sampler_lod_bias,

        max_framebuffer_width:    l.max_framebuffer_width,
        max_framebuffer_height:   l.max_framebuffer_height,
        max_framebuffer_layers:   l.max_framebuffer_layers,
        max_color_attachments:    l.max_color_attachments,
        color_sample_counts:      l.framebuffer_color_sample_counts.into(),
        depth_sample_counts:      l.framebuffer_depth_sample_counts.into(),
        stencil_sample_counts:    l.framebuffer_stencil_sample_counts.into(),
        max_multiview_view_count: v11.max_multiview_view_count,

        max_buffer_size:                     v13.max_buffer_size,
        max_uniform_buffer_range:            l.max_uniform_buffer_range,
        max_storage_buffer_range:            l.max_storage_buffer_range,
        max_texel_buffer_elements:           l.max_texel_buffer_elements,
        max_inline_uniform_block_size:       v13.max_inline_uniform_block_size,
        min_uniform_buffer_offset_alignment: l.min_uniform_buffer_offset_alignment,
        min_storage_buffer_offset_alignment: l.min_storage_buffer_offset_alignment,
        min_texel_buffer_offset_alignment:   l.min_texel_buffer_offset_alignment,
        max_push_constants_size:             l.max_push_constants_size,
        max_memory_allocation_size:          v11.max_memory_allocation_size,
        max_memory_allocation_count:         l.max_memory_allocation_count,
        max_sampler_allocation_count:        l.max_sampler_allocation_count,

        max_bound_descriptor_sets:                  l.max_bound_descriptor_sets,
        max_per_set_descriptors:                    v11.max_per_set_descriptors,
        max_per_stage_resources:                    l.max_per_stage_resources,
        max_per_stage_descriptor_samplers:          l.max_per_stage_descriptor_samplers,
        max_per_stage_descriptor_uniform_buffers:   l.max_per_stage_descriptor_uniform_buffers,
        max_per_stage_descriptor_storage_buffers:   l.max_per_stage_descriptor_storage_buffers,
        max_per_stage_descriptor_sampled_images:    l.max_per_stage_descriptor_sampled_images,
        max_per_stage_descriptor_storage_images:    l.max_per_stage_descriptor_storage_images,
        max_descriptor_set_samplers:                l.max_descriptor_set_samplers,
        max_descriptor_set_uniform_buffers:         l.max_descriptor_set_uniform_buffers,
        max_descriptor_set_uniform_buffers_dynamic: l.max_descriptor_set_uniform_buffers_dynamic,
        max_descriptor_set_storage_buffers:         l.max_descriptor_set_storage_buffers,
        max_descriptor_set_storage_buffers_dynamic: l.max_descriptor_set_storage_buffers_dynamic,
        max_descriptor_set_sampled_images:          l.max_descriptor_set_sampled_images,
        max_descriptor_set_storage_images:          l.max_descriptor_set_storage_images,

        max_vertex_input_attributes:       l.max_vertex_input_attributes,
        max_vertex_input_bindings:         l.max_vertex_input_bindings,
        max_vertex_input_attribute_offset: l.max_vertex_input_attribute_offset,
        max_vertex_input_binding_stride:   l.max_vertex_input_binding_stride,
        max_vertex_output_components:      l.max_vertex_output_components,
        max_fragment_input_components:     l.max_fragment_input_components,
        max_clip_distances:                l.max_clip_distances,
        max_cull_distances:                l.max_cull_distances,

        max_viewports:                l.max_viewports,
        max_viewport_dimensions:      l.max_viewport_dimensions,
        viewport_bounds_range:        l.viewport_bounds_range,
        point_size_range:             l.point_size_range,
        line_width_range:             l.line_width_range,
        max_draw_indirect_count:      l.max_draw_indirect_count,
        max_draw_indexed_index_value: l.max_draw_indexed_index_value,

        max_compute_workgroup_count:       l.max_compute_work_group_count,
        max_compute_workgroup_size:        l.max_compute_work_group_size,
        max_compute_workgroup_invocations: l.max_compute_work_group_invocations,
        max_compute_shared_memory_size:    l.max_compute_shared_memory_size,

        timestamp_period:                        l.timestamp_period,
        timestamp_compute_and_graphics:          l.timestamp_compute_and_graphics == vk::TRUE,
        max_timeline_semaphore_value_difference: v12.max_timeline_semaphore_value_difference,
    }
}

fn memory_properties(m: &vk::PhysicalDeviceMemoryProperties) -> MemoryProperties {
    let heaps: Vec<MemoryHeap> = m.memory_heaps_as_slice().iter()
        .map(|h| MemoryHeap {
            size:         h.size,
            device_local: h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL),
        })
        .collect();

    let mappable = vk::MemoryPropertyFlags::DEVICE_LOCAL | vk::MemoryPropertyFlags::HOST_VISIBLE;
    let mut mappable_heaps: Vec<u32> = m.memory_types_as_slice().iter()
        .filter(|t| t.property_flags.contains(mappable))
        .map(|t| t.heap_index)
        .collect();
    mappable_heaps.sort_unstable();
    mappable_heaps.dedup();

    MemoryProperties {
        device_local_bytes: heaps.iter().filter(|h| h.device_local).map(|h| h.size).sum(),
        host_visible_device_local_bytes: mappable_heaps.iter()
            .filter_map(|&i| heaps.get(i as usize))
            .map(|h| h.size)
            .sum(),
        heaps,
    }
}

fn queue_family_properties(
    physical: vk::PhysicalDevice,
    surface:  Option<&Surface>,
    index:    u32,
    family:   &vk::QueueFamilyProperties,
) -> QueueFamilyProperties {
    let g = family.min_image_transfer_granularity;
    QueueFamilyProperties {
        capabilities:         get_queue_capabilities(physical, surface, index, family),
        queue_count:          family.queue_count,
        timestamp_valid_bits: family.timestamp_valid_bits,
        min_image_transfer_granularity: [g.width, g.height, g.depth],
    }
}

fn subgroup_properties(
    v11: &vk::PhysicalDeviceVulkan11Properties,
    v13: &vk::PhysicalDeviceVulkan13Properties,
) -> SubgroupProperties {
    SubgroupProperties {
        size:             v11.subgroup_size,
        min_size:         v13.min_subgroup_size,
        max_size:         v13.max_subgroup_size,
        supported_stages: v11.subgroup_supported_stages.into(),
        operations:       v11.subgroup_supported_operations.into(),
        quad_operations_in_all_stages: v11.subgroup_quad_operations_in_all_stages == vk::TRUE,
    }
}

fn descriptor_indexing_limits(v12: &vk::PhysicalDeviceVulkan12Properties) -> DescriptorIndexingLimits {
    DescriptorIndexingLimits {
        max_descriptors_in_all_pools:               v12.max_update_after_bind_descriptors_in_all_pools,
        max_per_stage_resources:                    v12.max_per_stage_update_after_bind_resources,
        max_per_stage_descriptor_samplers:          v12.max_per_stage_descriptor_update_after_bind_samplers,
        max_per_stage_descriptor_uniform_buffers:   v12.max_per_stage_descriptor_update_after_bind_uniform_buffers,
        max_per_stage_descriptor_storage_buffers:   v12.max_per_stage_descriptor_update_after_bind_storage_buffers,
        max_per_stage_descriptor_sampled_images:    v12.max_per_stage_descriptor_update_after_bind_sampled_images,
        max_per_stage_descriptor_storage_images:    v12.max_per_stage_descriptor_update_after_bind_storage_images,
        max_descriptor_set_samplers:                v12.max_descriptor_set_update_after_bind_samplers,
        max_descriptor_set_uniform_buffers:         v12.max_descriptor_set_update_after_bind_uniform_buffers,
        max_descriptor_set_uniform_buffers_dynamic: v12.max_descriptor_set_update_after_bind_uniform_buffers_dynamic,
        max_descriptor_set_storage_buffers:         v12.max_descriptor_set_update_after_bind_storage_buffers,
        max_descriptor_set_storage_buffers_dynamic: v12.max_descriptor_set_update_after_bind_storage_buffers_dynamic,
        max_descriptor_set_sampled_images:          v12.max_descriptor_set_update_after_bind_sampled_images,
        max_descriptor_set_storage_images:          v12.max_descriptor_set_update_after_bind_storage_images,
    }
}

fn acceleration_structure_limits(a: &vk::PhysicalDeviceAccelerationStructurePropertiesKHR) -> AccelerationStructureLimits {
    AccelerationStructureLimits {
        max_geometry_count:  a.max_geometry_count,
        max_instance_count:  a.max_instance_count,
        max_primitive_count: a.max_primitive_count,
        max_per_stage_descriptor_acceleration_structures: a.max_per_stage_descriptor_acceleration_structures,
        max_descriptor_set_acceleration_structures:       a.max_descriptor_set_acceleration_structures,
        min_scratch_offset_alignment: a.min_acceleration_structure_scratch_offset_alignment,
    }
}

fn ray_tracing_pipeline_properties(r: &vk::PhysicalDeviceRayTracingPipelinePropertiesKHR) -> RayTracingPipelineProperties {
    RayTracingPipelineProperties {
        shader_group_handle_size:          r.shader_group_handle_size,
        shader_group_handle_alignment:     r.shader_group_handle_alignment,
        shader_group_base_alignment:       r.shader_group_base_alignment,
        max_shader_group_stride:           r.max_shader_group_stride,
        max_ray_recursion_depth:           r.max_ray_recursion_depth,
        max_ray_dispatch_invocation_count: r.max_ray_dispatch_invocation_count,
        max_ray_hit_attribute_size:        r.max_ray_hit_attribute_size,
    }
}

fn api_version(v: u32) -> ApiVersion {
    ApiVersion {
        major: vk::api_version_major(v),
        minor: vk::api_version_minor(v),
        patch: vk::api_version_patch(v),
    }
}

/// Driver version encoding depends on vendor
fn driver_version(vendor_id: u32, v: u32) -> String {
    match Vendor::from_id(vendor_id) {
        Vendor::Nvidia => format!("{}.{}.{}.{}", v >> 22, (v >> 14) & 0xff, (v >> 6) & 0xff, v & 0x3f),
        Vendor::Intel if cfg!(windows) => format!("{}.{}", v >> 14, v & 0x3fff),
        _ => api_version(v).to_string(),
    }
}

fn c_str_string(s: Result<&CStr, std::ffi::FromBytesUntilNulError>) -> String {
    s.map_or_else(|_| String::new(), |s| s.to_string_lossy().into_owned())
}

impl From<vk::PhysicalDeviceType> for DeviceType {
    fn from(ty: vk::PhysicalDeviceType) -> Self {
        match ty {
            vk::PhysicalDeviceType::DISCRETE_GPU   => Self::Discrete,
            vk::PhysicalDeviceType::INTEGRATED_GPU => Self::Integrated,
            vk::PhysicalDeviceType::VIRTUAL_GPU    => Self::Virtual,
            vk::PhysicalDeviceType::CPU            => Self::Cpu,
            _                                      => Self::Other,
        }
    }
}

impl From<vk::SampleCountFlags> for SampleCounts {
    fn from(f: vk::SampleCountFlags) -> Self {
        // Vulkan's bits line up with ours (nice coincidence eh)
        Self::from_bits_truncate(f.as_raw())
    }
}

impl From<vk::ShaderStageFlags> for ShaderStages {
    fn from(f: vk::ShaderStageFlags) -> Self {
        let mut out = Self::empty();
        if f.contains(vk::ShaderStageFlags::VERTEX)   { out |= Self::VERTEX; }
        if f.contains(vk::ShaderStageFlags::FRAGMENT) { out |= Self::FRAGMENT; }
        if f.contains(vk::ShaderStageFlags::COMPUTE)  { out |= Self::COMPUTE; }
        out
    }
}

impl From<vk::SubgroupFeatureFlags> for SubgroupOperations {
    fn from(f: vk::SubgroupFeatureFlags) -> Self {
        // Vulkan's bits line up with ours
        Self::from_bits_truncate(f.as_raw())
    }
}

