use std::ffi::{CStr, CString};

use ash::vk;
use bitflags::bitflags;

use crate::vulkan::{devices::DeviceCreateError, instance::Instance};
use crate::vulkan::surface::Surface;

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

fn get_queue_capabilities(
    phys: vk::PhysicalDevice,
    surface: Option<&Surface>,
    family_index: u32,
    family: &vk::QueueFamilyProperties,
) -> QueueCapabilities {
    let mut output = QueueCapabilities::NONE;
    if family.queue_flags.contains(vk::QueueFlags::GRAPHICS) { output |= QueueCapabilities::GRAPHICS; }
    if family.queue_flags.contains(vk::QueueFlags::COMPUTE) { output |= QueueCapabilities::COMPUTE; }
    if family.queue_flags.contains(vk::QueueFlags::TRANSFER) { output |= QueueCapabilities::TRANSFER; }
    if family.queue_flags.contains(vk::QueueFlags::SPARSE_BINDING) { output |= QueueCapabilities::SPARSE_BINDING; }

    if let Some(surf) = surface {
        let supports_present = unsafe {
            surf.loader
                .get_physical_device_surface_support(phys, family_index, surf.vk)
                .unwrap_or(false)
        };
        if supports_present && family.queue_count > 0 {
            output |= QueueCapabilities::PRESENT;
        }
    }

    output
}

#[derive(Debug, Clone)]
pub struct QueueFamilyInfo {
    index: u32,
    queue_count: u32,
    queue_capability: QueueCapabilities,
}

fn queue_families_to_internal_type(
    phys: vk::PhysicalDevice,
    surface: Option<&Surface>,
    families: &Vec<vk::QueueFamilyProperties>
) -> Vec<QueueFamilyInfo> {
    families
        .iter()
        .enumerate()
        .map(|(id, family)| {
            let caps = get_queue_capabilities(phys, surface, id as u32, family);
            QueueFamilyInfo {
                index: id as u32,
                queue_count: family.queue_count,
                queue_capability: caps,
            }
        })
        .collect()
}


#[derive(Debug, Clone)]
pub struct Queues {
    pub graphics: Option<QueueFamilyInfo>,
    pub transfer: Option<QueueFamilyInfo>,
    pub compute: Option<QueueFamilyInfo>,
    pub present: Option<QueueFamilyInfo>,
}

#[derive(Debug, Clone)]
pub struct DeviceCandidate {
    pub device: vk::PhysicalDevice,
    pub device_name: CString,
    pub device_type: vk::PhysicalDeviceType,
    pub queues: Queues
}

fn get_graphics_queue_family(families: &Vec<QueueFamilyInfo>) -> Option<QueueFamilyInfo> {
    families.iter()
        .find(|family| family.queue_capability.contains(QueueCapabilities::GRAPHICS))
        .cloned()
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

fn get_distinct_queue_family(cap: QueueCapabilities, avoid_indices: &mut Vec<u32>, families: &Vec<QueueFamilyInfo>) -> Option<QueueFamilyInfo> {
    let output = families
        .iter()
        .find(|f| {
            f.queue_capability.contains(cap) && !avoid_indices.contains(&f.index)
        })
        .cloned();

    if let Some(family) = &output {
        avoid_indices.push(family.index);
    }

    output
}

fn get_queue(
            prefer_distinct: bool,
            cap: QueueCapabilities,
            utilized_families: &mut Vec<u32>,
            families: &Vec<QueueFamilyInfo>,
            graphics_family: &QueueFamilyInfo,
            graphics_used_slots: &mut u32
        ) -> Option<QueueFamilyInfo> {
    let mut queue: Option<QueueFamilyInfo> = None;
    if prefer_distinct {
        queue = get_distinct_queue_family(cap, utilized_families, families);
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
        None => return Queues { graphics: None, transfer: None, compute: None, present: None },
    };
    let mut graphics_used_slots = 1u32;
    let mut utilized_families = vec![graphics_family.index];

    let transfer_queue = get_queue(prefer_distinct, QueueCapabilities::TRANSFER, &mut utilized_families, families, &graphics_family, &mut graphics_used_slots);
    let compute_queue = get_queue(prefer_distinct, QueueCapabilities::COMPUTE, &mut utilized_families, families, &graphics_family, &mut graphics_used_slots);
    let present_queue = get_queue(prefer_distinct, QueueCapabilities::PRESENT, &mut utilized_families, families, &graphics_family, &mut graphics_used_slots);

    Queues {
        graphics: Some(graphics_family),
        transfer: transfer_queue,
        compute: compute_queue,
        present: present_queue,
    }
}

fn filter_incompatible_devices(
    physical_devices: &Vec<vk::PhysicalDevice>,
    instance: &Instance,
    surface: Option<&Surface>,
) -> Result<Vec<DeviceCandidate>, DeviceCreateError> {
    let compatible: Vec<DeviceCandidate> = physical_devices.iter()
        .filter_map(|dev| {
            let props = unsafe { instance.vk.get_physical_device_properties(*dev) };
            let device_name = unsafe { CStr::from_ptr(props.device_name.as_ptr()) }.to_owned();
            let device_type = props.device_type;

            let families = {
                let vk_families = unsafe { instance.vk.get_physical_device_queue_family_properties(*dev) };
                queue_families_to_internal_type(*dev, surface, &vk_families)
            };

            let queues = get_queues(&families);

            if queues.graphics.is_none() {
                return None;
            }

            if let Some(surface) = surface {
                if queues.present.is_none()
                && !queues.graphics
                    .as_ref()
                    .unwrap()
                    .queue_capability.contains(QueueCapabilities::PRESENT) {
                    return None;
                }

                let formats = unsafe {
                    surface.loader
                        .get_physical_device_surface_formats(*dev, surface.vk)
                        .unwrap_or(vec![])
                };

                let modes = unsafe {
                    surface.loader
                        .get_physical_device_surface_present_modes(*dev, surface.vk)
                        .unwrap_or(vec![])
                };

                if formats.is_empty() || modes.is_empty() {
                    return None;
                }
            }

            Some(DeviceCandidate {
                device: *dev,
                device_name: device_name,
                device_type: device_type,
                queues: queues,
            })
        }).collect();

    Ok(compatible)
}

pub fn select_physical_device(
    physical_devices: &Vec<vk::PhysicalDevice>,
    instance: &Instance,
    surface: Option<&Surface>,
) -> Result<DeviceCandidate, DeviceCreateError> {
    let candidates = filter_incompatible_devices(physical_devices, instance, surface)?;
    let physical_device = candidates.first().ok_or_else(|| DeviceCreateError::NoSuitableDevice)?;
    Ok(physical_device.clone())
}

#[cfg(test)]
mod tests;
