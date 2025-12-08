use std::collections::HashMap;

use ash::vk;

use super::selection::{QueueFamilies, QueueFamilyInfo};
use super::{DeviceCreateInfo, DeviceCreateError, selection::DeviceCandidate};
use crate::vulkan::instance::Instance;

#[derive(Debug, Clone)]
pub struct Queue {
    pub(crate) queue: vk::Queue,
    pub(crate) family_info: QueueFamilyInfo,
}

#[derive(Debug, Clone)]
pub struct Queues {
    pub(crate) graphics: Option<Queue>,
    pub(crate) transfer: Option<Queue>,
    pub(crate) compute: Option<Queue>,
    pub(crate) present: Option<Queue>,
}

fn add_queue_family(queue_create_infos: &mut Vec<vk::DeviceQueueCreateInfo>, priorities: &mut Vec<Vec<f32>>, queue_family_info: &Option<QueueFamilyInfo>) {
    if let Some(queue_family) = queue_family_info {
        let already_present = queue_create_infos.iter().any(|create_info| create_info.queue_family_index == queue_family.index);
        if already_present {
            return;
        }

        let priorities_index = priorities.len();
        priorities.push(vec![1.0; queue_family.usage_count as usize]);

        let mut create_info = vk::DeviceQueueCreateInfo::default();

        create_info.queue_family_index = queue_family.index;
        create_info.queue_count = queue_family.usage_count;

        let priorities_ref = &priorities[priorities_index];
        create_info.p_queue_priorities = priorities_ref.as_ptr();

        queue_create_infos.push(create_info);
    }

}

fn build_queue_creation_infos(physical_device: &DeviceCandidate) -> (Vec<vk::DeviceQueueCreateInfo<'_>>, Vec<Vec<f32>>) {
    let queues = &physical_device.queues;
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

    Some(Queue { queue: queue, family_info: family_info.clone() })
}

fn get_queues(device: &ash::Device, families: &QueueFamilies) -> Queues {
    let mut family_indexes: HashMap<u32, u32> = HashMap::new();

    Queues {
        graphics: get_single_queue(device, &mut family_indexes, &families.graphics),
        transfer: get_single_queue(device, &mut family_indexes, &families.transfer),
        compute: get_single_queue(device, &mut family_indexes, &families.compute),
        present: get_single_queue(device, &mut family_indexes, &families.present),
    }
}

pub fn build_logical_device(instance: &Instance, physical_device: &DeviceCandidate, cfg: &DeviceCreateInfo) -> Result<(ash::Device, Queues), DeviceCreateError> {
    let enabled_extension_names: Vec<*const i8> = cfg.requested_extensions.iter().map(|s| s.as_ptr()).collect();

    let features = vk::PhysicalDeviceFeatures::default();

    let (queue_create_infos, _priorities) = build_queue_creation_infos(physical_device);

    let device_info = vk::DeviceCreateInfo::default()
        .queue_create_infos(&queue_create_infos)
        .enabled_extension_names(&enabled_extension_names)
        .enabled_features(&features);

    let logical_device = unsafe {
        instance.vk
            .create_device(physical_device.device, &device_info, None)
            .map_err(DeviceCreateError::CreateDevice)?
    };

    let queues = get_queues(&logical_device, &physical_device.queues);


    Ok((logical_device, queues))
}

