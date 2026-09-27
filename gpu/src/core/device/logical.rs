use std::collections::HashMap;

use ash::vk;

use super::{DeviceCreateInfo, DeviceCreateError};
use super::features::{Features, DeviceFeatures};
use super::instance::Instance;

use super::{QueueFamilyInfo, QueueFamilyInfos, Queue, Queues, DeviceCandidate};

fn add_queue_family(queue_create_infos: &mut Vec<vk::DeviceQueueCreateInfo>, priorities: &mut Vec<Vec<f32>>, queue_family_info: Option<&QueueFamilyInfo>) {
    let Some(queue_family) = queue_family_info else { return };

    if queue_create_infos.iter()
            .any(|ci| ci.queue_family_index == queue_family.index) {
        return;
    }

    // The inner Vec's heap buffer doesn't move when it's pushed into `priorities`,
    // so the pointer stays valid for as long as `priorities` is alive.
    let family_priorities = vec![1.0; queue_family.usage_count as usize];
    let priorities_ptr = family_priorities.as_ptr();
    priorities.push(family_priorities);

    let create_info = vk::DeviceQueueCreateInfo {
        queue_family_index: queue_family.index,
        queue_count: queue_family.usage_count,
        p_queue_priorities: priorities_ptr,
        ..Default::default()
    };

    queue_create_infos.push(create_info);
}

fn build_queue_creation_infos(physical_device: &DeviceCandidate) -> (Vec<vk::DeviceQueueCreateInfo<'_>>, Vec<Vec<f32>>) {
    let queues = &physical_device.queue_families;
    let mut queue_create_infos = Vec::new();
    let mut priorities = Vec::new();

    add_queue_family(&mut queue_create_infos, &mut priorities, queues.graphics.as_ref());
    add_queue_family(&mut queue_create_infos, &mut priorities, queues.transfer.as_ref());
    add_queue_family(&mut queue_create_infos, &mut priorities, queues.compute.as_ref());
    add_queue_family(&mut queue_create_infos, &mut priorities, queues.present.as_ref());

    (queue_create_infos, priorities)
}

fn get_single_queue(device: &ash::Device, indexes: &mut HashMap<u32, u32>, family_info: &QueueFamilyInfo) -> Queue {

    let next_index = indexes.entry(family_info.index).or_insert(0);
    let queue_index = *next_index;

    assert!(queue_index <= family_info.queue_count, "Queue Index too large!");

    // SAFETY: `family_info.index` was passed to `create_device`, and the assert above bounds
    // `queue_index`.
    let queue = unsafe {
        device.get_device_queue(family_info.index, queue_index)
    };

    if queue_index < family_info.queue_count {
        *next_index += 1;
    }

    Queue { vk: queue, family_info: family_info.clone() }
}

fn get_queues(device: &ash::Device, graphics: &QueueFamilyInfo, families: &QueueFamilyInfos) -> Queues {
    let mut family_indexes: HashMap<u32, u32> = HashMap::new();
    let graphics = get_single_queue(device, &mut family_indexes, graphics);
    let mut get = |family: Option<&QueueFamilyInfo>| {
        family.map(|f| get_single_queue(device, &mut family_indexes, f))
    };

    Queues {
        graphics,
        transfer: get(families.transfer.as_ref()),
        compute: get(families.compute.as_ref()),
        present: get(families.present.as_ref()),
    }
}

pub fn build_logical_device(instance: &Instance, physical_device: &DeviceCandidate, features: Features, cfg: &DeviceCreateInfo) -> Result<(ash::Device, Queues), DeviceCreateError> {
    // Checked before creating the device so a missing family can't leak it.
    let graphics_family = physical_device.queue_families.graphics.as_ref()
        .ok_or(DeviceCreateError::QueueFamilyNotFound(vk::QueueFlags::GRAPHICS))?;

    // Merge feature-required extensions with user-requested extensions
    let mut device_features = DeviceFeatures::new(features);
    let resolved_flags = device_features.flags();
    let feature_extensions = resolved_flags.device_extensions();

    let all_extensions: Vec<_> = cfg.requested_extensions.iter()
        .chain(feature_extensions.iter())
        .collect();
    let enabled_extension_names: Vec<*const i8> = all_extensions.iter().map(|s| s.as_ptr()).collect();

    let (queue_create_infos, _priorities) = build_queue_creation_infos(physical_device);

    // Build pNext feature chain
    let mut device_info = vk::DeviceCreateInfo::default()
        .queue_create_infos(&queue_create_infos)
        .enabled_extension_names(&enabled_extension_names)
        .enabled_features(&device_features.core)
        .push_next(&mut device_features.vulkan12)
        .push_next(&mut device_features.vulkan13);

    // chain ray tracing features if needed
    if resolved_flags.contains(Features::ACCELERATION_STRUCTURE) {
        device_info = device_info.push_next(&mut device_features.acceleration_structure);
    }
    if resolved_flags.contains(Features::RAY_TRACING_PIPELINE) {
        device_info = device_info.push_next(&mut device_features.ray_tracing_pipeline);
    }
    if resolved_flags.contains(Features::RAY_QUERY) {
        device_info = device_info.push_next(&mut device_features.ray_query);
    }
    if resolved_flags.contains(Features::PIPELINE_LIBRARY) {
        device_info = device_info.push_next(&mut device_features.pipeline_library);
    }
    if resolved_flags.contains(Features::SHADER_OBJECT) {
        device_info = device_info
            .push_next(&mut device_features.shader_object)
            .push_next(&mut device_features.extended_dynamic_state3);
    }

    // SAFETY: `device_info` and everything it points to outlive the call. That includes the
    // queue priorities and the feature pNext chain.
    let logical_device = unsafe {
        instance.vk
            .create_device(physical_device.device, &device_info, None)
            .map_err(DeviceCreateError::CreateDevice)?
    };

    let queues = get_queues(&logical_device, graphics_family, &physical_device.queue_families);

    Ok((logical_device, queues))
}

