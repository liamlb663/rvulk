use std::ffi::{CStr, CString};
use std::usize;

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
    pub index: u32,
    pub queue_count: u32,
    pub usage_count: u32,
    pub queue_capability: QueueCapabilities,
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
                usage_count: 0,
                queue_capability: caps,
            }
        })
        .collect()
}


#[derive(Debug, Clone)]
pub struct QueueFamilies {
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
    pub queues: QueueFamilies,

    pub vram_bytes: u64,
    pub api_version: u32,
    pub max_image2d: u32,
}

fn get_graphics_queue_family(families: &mut Vec<QueueFamilyInfo>) -> Option<u32> {
    families.iter_mut()
        .find(|family| family.queue_capability.contains(QueueCapabilities::GRAPHICS) && family.queue_count > 0)
        .map(|family| {
            family.usage_count += 1;
            family.index
        })
}

fn use_existing_queue_family(
            cap: QueueCapabilities,
            families: &mut Vec<QueueFamilyInfo>,
            existing_queue_index: u32
        ) -> Option<u32> {
    let existing_queue = &mut families[existing_queue_index as usize];

    let compatible = existing_queue.queue_capability.contains(cap);
    let space_available = existing_queue.queue_count > existing_queue.usage_count;

    if compatible && space_available {
        existing_queue.usage_count += 1;
        Some(existing_queue.index)
    } else {
        None
    }
}

fn get_distinct_queue_family(cap: QueueCapabilities, families: &mut Vec<QueueFamilyInfo>) -> Option<u32> {
    families
        .iter_mut()
        .find(|f| {
            f.queue_capability.contains(cap) && f.usage_count == 0
        })
        .map(|f| {
            f.usage_count += 1;
            f.index
        })
}

fn get_queue(
            prefer_distinct: bool,
            cap: QueueCapabilities,
            families: &mut Vec<QueueFamilyInfo>,
            graphics_family_index: u32,
        ) -> Option<u32> {
    let mut queue: Option<u32> = None;

    if prefer_distinct {
        queue = get_distinct_queue_family(cap, families);
    }

    if queue.is_some() {
        return queue;
    } else {
        use_existing_queue_family(cap, families, graphics_family_index)
    }
}

fn queue_index_to_queue_info(families: &Vec<QueueFamilyInfo>, index: Option<u32>) -> Option<QueueFamilyInfo> {
    match index {
        None => None,
        Some(x) => {Some(families[x as usize].clone())}
    }
}

fn get_queues(families: &Vec<QueueFamilyInfo>) -> QueueFamilies {
    let prefer_distinct = true; // TODO: configure

    let mut families = families.clone();    // Work on mutable clone

    let graphics_family_index = match get_graphics_queue_family(&mut families) {
        Some(family) => family,
        None => return QueueFamilies { graphics: None, transfer: None, compute: None, present: None },
    };

    let transfer_queue_index = get_queue(prefer_distinct, QueueCapabilities::TRANSFER, &mut families, graphics_family_index);
    let compute_queue_index = get_queue(prefer_distinct, QueueCapabilities::COMPUTE, &mut families, graphics_family_index);
    let present_queue_index = get_queue(prefer_distinct, QueueCapabilities::PRESENT, &mut families, graphics_family_index);

    QueueFamilies {
        graphics: queue_index_to_queue_info(&families, Some(graphics_family_index)),
        transfer: queue_index_to_queue_info(&families, transfer_queue_index),
        compute: queue_index_to_queue_info(&families, compute_queue_index),
        present: queue_index_to_queue_info(&families, present_queue_index),
    }
}

fn device_local_vram(instance: &Instance, dev: vk::PhysicalDevice) -> u64 {
    let mem_props = unsafe { instance.vk.get_physical_device_memory_properties(dev) };
    (0..mem_props.memory_heap_count as usize)
        .filter(|&i| {
            (mem_props.memory_heaps[i].flags & vk::MemoryHeapFlags::DEVICE_LOCAL) == vk::MemoryHeapFlags::DEVICE_LOCAL
        })
        .map(|i| mem_props.memory_heaps[i].size)
        .sum()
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

            let vram_bytes = device_local_vram(instance, *dev);
            let api_version = props.api_version;
            let max_image2d = props.limits.max_image_dimension2_d;

            Some(DeviceCandidate {
                device: *dev,
                device_name: device_name,
                device_type: device_type,
                queues: queues,

                vram_bytes: vram_bytes,
                api_version: api_version,
                max_image2d: max_image2d,
            })
        }).collect();

    Ok(compatible)
}

fn rank_device(candidate: &DeviceCandidate) -> u64 {
    let mut score = 0;

    score += match candidate.device_type {
        vk::PhysicalDeviceType::DISCRETE_GPU => 1_000_000,
        vk::PhysicalDeviceType::INTEGRATED_GPU => 500_000,
        vk::PhysicalDeviceType::VIRTUAL_GPU => 400_000,
        vk::PhysicalDeviceType::CPU => 10_000,
        _ => 100_000,
    };

    score += candidate.vram_bytes / (1024 * 1024);
    if candidate.queues.transfer.is_some() { score += 10_000; }
    if candidate.queues.compute.is_some()  { score += 10_000; }

    score += (candidate.max_image2d as u64) * 10;

    // 5) API version as a small nudge (favor newer drivers)
    score += (vk::api_version_major(candidate.api_version) as u64) * 1_000
          +  (vk::api_version_minor(candidate.api_version) as u64) *   100
          +  (vk::api_version_patch(candidate.api_version) as u64) *    10;

    score
}

pub fn select_physical_device(
    physical_devices: &Vec<vk::PhysicalDevice>,
    instance: &Instance,
    surface: Option<&Surface>,
) -> Result<DeviceCandidate, DeviceCreateError> {
    let mut candidates = filter_incompatible_devices(physical_devices, instance, surface)?;    

    candidates.sort_by(|a, b| rank_device(b).cmp(&rank_device(a)));

    let best_physical_device = candidates.first().ok_or(DeviceCreateError::NoSuitableDevice)?;
    Ok(best_physical_device.clone())
}

#[cfg(test)]
mod tests;

