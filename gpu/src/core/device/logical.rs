use std::collections::HashMap;

use ash::vk;

use super::{DeviceCreateInfo, DeviceCreateError};
use super::features::{Features, DeviceFeatures};
use super::instance::Instance;

use super::{QueueFamilyInfo, QueueFamilyInfos, Queue, Queues, DeviceCandidate};

fn add_queue_family(queue_create_infos: &mut Vec<vk::DeviceQueueCreateInfo>, priorities: &mut Vec<Vec<f32>>, queue_family_info: &Option<QueueFamilyInfo>) {
    let queue_family = match queue_family_info {
        Some(queue_family) => queue_family,
        None => return,
    };

    if queue_create_infos.iter()
            .any(|ci| ci.queue_family_index == queue_family.index) {
        return;
    }

    priorities.push(vec![1.0; queue_family.usage_count as usize]);
    let priorities_ref = priorities
        .last()
        .expect("Just pushed priorities, this cannot be None");

    let create_info = vk::DeviceQueueCreateInfo {
        queue_family_index: queue_family.index,
        queue_count: queue_family.usage_count,
        p_queue_priorities: priorities_ref.as_ptr(),
        ..Default::default()
    };

    queue_create_infos.push(create_info);
}

fn build_queue_creation_infos(physical_device: &DeviceCandidate) -> (Vec<vk::DeviceQueueCreateInfo<'_>>, Vec<Vec<f32>>) {
    let queues = &physical_device.queue_families;
    let mut queue_create_infos = Vec::new();
    let mut priorities = Vec::new();

    add_queue_family(&mut queue_create_infos, &mut priorities, &queues.graphics);
    add_queue_family(&mut queue_create_infos, &mut priorities, &queues.transfer);
    add_queue_family(&mut queue_create_infos, &mut priorities, &queues.compute);
    add_queue_family(&mut queue_create_infos, &mut priorities, &queues.present);

    (queue_create_infos, priorities)
}

fn get_single_queue(device: &ash::Device, indexes: &mut HashMap<u32, u32>, family_info: &Option<QueueFamilyInfo>) -> Option<Queue> {
    let family_info = family_info.as_ref()?;

    let queue_index = *indexes.entry(family_info.index).or_insert(0);

    assert!(queue_index <= family_info.queue_count, "Queue Index too large!");

    let queue = unsafe {
        device.get_device_queue(family_info.index, queue_index)
    };

    if queue_index < family_info.queue_count {
        *indexes.get_mut(&family_info.index).unwrap() += 1;
    }

    Some(Queue { vk: queue, family_info: family_info.clone() })
}

fn get_queues(device: &ash::Device, families: &QueueFamilyInfos) -> Queues {
    let mut family_indexes: HashMap<u32, u32> = HashMap::new();

    Queues {
        graphics: get_single_queue(device, &mut family_indexes, &families.graphics),
        transfer: get_single_queue(device, &mut family_indexes, &families.transfer),
        compute: get_single_queue(device, &mut family_indexes, &families.compute),
        present: get_single_queue(device, &mut family_indexes, &families.present),
    }
}

pub fn build_logical_device(instance: &Instance, physical_device: &DeviceCandidate, features: Features, cfg: &DeviceCreateInfo) -> Result<(ash::Device, Queues), DeviceCreateError> {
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

    let logical_device = unsafe {
        instance.vk
            .create_device(physical_device.device, &device_info, None)
            .map_err(DeviceCreateError::CreateDevice)?
    };

    let queues = get_queues(&logical_device, &physical_device.queue_families);

    Ok((logical_device, queues))
}

