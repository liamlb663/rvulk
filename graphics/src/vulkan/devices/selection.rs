
use ash::vk::{QueueFamilyProperties, QueueFamilyQueryResultStatusPropertiesKHR};
use bitflags::bitflags;

use super::*;

pub fn get_physical_devices(instance: &Instance) -> Result<Vec<vk::PhysicalDevice>, DeviceCreateError> {
    let physical_devices = unsafe { 
        instance.vk
            .enumerate_physical_devices()
            .map_err(DeviceCreateError::EnumeratePhysical)?
    };

    if physical_devices.is_empty() {
        return Err(DeviceCreateError::NoPhysicalDevices);
    }

    Ok(physical_devices)
}


bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct QueueCapabilities: u32 {
        const NONE              = 0;
        const GRAPHICS          = 1 << 0;
        const PRESENT           = 1 << 1;
        const COMPUTE           = 1 << 2;
        const TRANSFER          = 1 << 3;
        const SPARSE_BINDING    = 1 << 4;

    }
}

fn get_queue_capabilities(family: &QueueFamilyProperties) -> QueueCapabilities {
    let mut output = QueueCapabilities::NONE;
    if family.queue_flags.contains(vk::QueueFlags::GRAPHICS) { output |= QueueCapabilities::GRAPHICS; }
    if family.queue_flags.contains(vk::QueueFlags::COMPUTE) { output |= QueueCapabilities::COMPUTE; }
    if family.queue_flags.contains(vk::QueueFlags::TRANSFER) { output |= QueueCapabilities::TRANSFER; }
    if family.queue_flags.contains(vk::QueueFlags::SPARSE_BINDING) { output |= QueueCapabilities::SPARSE_BINDING; }
    output
}

#[derive(Clone)]
pub struct QueueFamilyInfo {
    index: u32,
    queue_count: u32,
    queue_capability: QueueCapabilities,
}

fn queue_families_to_internal_type(families: &Vec<QueueFamilyProperties>) -> Vec<QueueFamilyInfo> {
    families
        .iter()
        .enumerate()
        .map(|(id, family)| {
            QueueFamilyInfo {
                index: id as u32,
                queue_count: family.queue_count,
                queue_capability: get_queue_capabilities(family),
            }
        })
        .collect()
}


#[derive(Clone)]
pub struct Queues {
    pub graphics: Option<QueueFamilyInfo>,
    pub transfer: Option<QueueFamilyInfo>,
    pub compute: Option<QueueFamilyInfo>,
}

#[derive(Clone)]
pub struct DeviceCandidate {
    pub device: vk::PhysicalDevice,
    pub device_name: CString,
    pub device_type: vk::PhysicalDeviceType,
    pub queues: Queues
}

fn get_graphics_queue_family(families: &Vec<QueueFamilyInfo>) -> Option<QueueFamilyInfo> {
    let graphics_queue = families.iter()
        .find(|family| {
            family.queue_capability.contains(QueueCapabilities::GRAPHICS)
            && family.queue_capability.contains(QueueCapabilities::COMPUTE)
            && family.queue_capability.contains(QueueCapabilities::TRANSFER)
            && family.queue_capability.contains(QueueCapabilities::SPARSE_BINDING)
        })
        .cloned();

    graphics_queue
}

fn use_sibling_queue_family(
            cap: QueueCapabilities,
            existing_queue: &QueueFamilyInfo,
            queue_utilization: &mut u32
        ) -> Option<QueueFamilyInfo> {
    let compatible = existing_queue.queue_capability.contains(cap);
    let space_available = existing_queue.queue_count > *queue_utilization;
    if  compatible && space_available {
        *queue_utilization += 1;
        Some(existing_queue.clone())
    } else {
        None
    }
}

fn get_distinct_queue_family(cap: QueueCapabilities, avoid_indecies: &mut Vec<u32>, families: &Vec<QueueFamilyInfo>) -> Option<QueueFamilyInfo> {
    let output = families
        .iter()
        .find(|f| {
            f.queue_capability.contains(cap) && !avoid_indecies.contains(&f.index)
        })
        .cloned();

    if let Some(family) = &output {
        avoid_indecies.push(family.index);
    }

    output
}

fn get_queue(
            prefer_distinct: bool,
            cap: QueueCapabilities,
            utilized_familes: &mut Vec<u32>,
            families: &Vec<QueueFamilyInfo>,
            graphics_family: &QueueFamilyInfo,
            graphics_used_slots: &mut u32
        ) -> Option<QueueFamilyInfo> {
    let mut queue: Option<QueueFamilyInfo> = None;
    if prefer_distinct {
        queue = get_distinct_queue_family(cap, utilized_familes, families);
    }
    if queue.is_some() {
        return queue;
    }

    use_sibling_queue_family(cap, graphics_family, graphics_used_slots)
}

fn get_queues(families: &Vec<QueueFamilyInfo>) -> Queues {
    let prefer_distinct = true;

    let graphics_family = match get_graphics_queue_family(families) {
        Some(family) => family,
        None => return Queues { graphics: None, transfer: None, compute: None },
    };
    let mut graphics_used_slots = 1u32;
    let mut utilized_familes = vec![graphics_family.index];

    let transfer_queue = get_queue(prefer_distinct, QueueCapabilities::TRANSFER, &mut utilized_familes, families, &graphics_family, &mut graphics_used_slots);
    let compute_queue = get_queue(prefer_distinct, QueueCapabilities::COMPUTE, &mut utilized_familes, families, &graphics_family, &mut graphics_used_slots);

    Queues {
        graphics: Some(graphics_family),
        transfer: transfer_queue,
        compute: compute_queue
    }
}

fn filter_incompatible_devices(physical_devices: &Vec<vk::PhysicalDevice>, instance: &Instance) -> Result<Vec<DeviceCandidate>, DeviceCreateError> {
    let compatible: Vec<DeviceCandidate> = physical_devices.iter()
        .filter_map(|dev| {
            let props = unsafe { instance.vk.get_physical_device_properties(*dev) };
            let device_name = unsafe { CStr::from_ptr(props.device_name.as_ptr()) }.to_owned();
            let device_type = props.device_type;

            let families = {
                let vk_families = unsafe { instance.vk.get_physical_device_queue_family_properties(*dev) };
                queue_families_to_internal_type(&vk_families)
            };

            let queues = get_queues(&families);

            if queues.graphics.is_some() {
                Some(DeviceCandidate {
                    device: *dev,
                    device_name: device_name,
                    device_type: device_type,
                    queues: queues,
                })
            } else {
                None
            }
        }).collect();

    Ok(compatible)
}

pub fn select_physical_device(physical_devices: &Vec<vk::PhysicalDevice>, instance: &Instance) -> Result<DeviceCandidate, DeviceCreateError> {
    let candidates = filter_incompatible_devices(physical_devices, instance)?;
    let physical_device = candidates.first().ok_or_else(|| DeviceCreateError::NoSuitableDevice)?;
    Ok(physical_device.clone())
}
