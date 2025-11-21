use ash::{Device, vk};

use super::selection::QueueFamilyInfo;
use super::{DeviceCreateInfo, DeviceCreateError, selection::DeviceCandidate};
use crate::vulkan::instance::Instance;

/*
#[derive(Debug, Clone)]
pub struct Queue {
    family_info: QueueFamilyInfo,
}

#[derive(Debug, Clone)]
pub struct Queues {
    pub graphics: Option<Queue>,
    pub transfer: Option<Queue>,
    pub compute: Option<Queue>,
    pub present: Option<Queue>,
}
*/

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

fn build_queue_creation_infos(physical_device: &DeviceCandidate) -> (Vec<vk::DeviceQueueCreateInfo>, Vec<Vec<f32>>) {
    let queues = &physical_device.queues;
    let mut queue_create_infos = Vec::new();
    let mut priorities = Vec::new();

    add_queue_family(&mut queue_create_infos, &mut priorities, &queues.graphics);
    add_queue_family(&mut queue_create_infos, &mut priorities, &queues.transfer);
    add_queue_family(&mut queue_create_infos, &mut priorities, &queues.compute);
    add_queue_family(&mut queue_create_infos, &mut priorities, &queues.present);

    (queue_create_infos, priorities)
}

pub fn build_logical_device(instance: &Instance, physical_device: &DeviceCandidate, cfg: &DeviceCreateInfo) -> Result<Device, DeviceCreateError> {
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

    Ok(logical_device)
}

