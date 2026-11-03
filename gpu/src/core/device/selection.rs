use std::cmp::Reverse;
use std::ffi::CStr;

use ash::vk;

use crate::prelude::QueueAllocationPolicy;

use super::{QueueFamilyInfos, DeviceCreateError, QueueCapabilities, QueueFamilyInfo, DeviceCandidate};
use super::features::Features;
use super::instance::Instance;
use super::surface::Surface;

pub fn get_physical_devices(instance: &Instance) -> Result<Vec<vk::PhysicalDevice>, DeviceCreateError> {
    // SAFETY: `instance.vk` is a live instance.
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

pub(super) fn get_queue_capabilities(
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
        // SAFETY: `phys` came from this instance, `family_index` is below its queue family
        // count, and `surf` is alive.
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

fn queue_families_to_internal_type(
    phys: vk::PhysicalDevice,
    surface: Option<&Surface>,
    families: &[vk::QueueFamilyProperties]
) -> Vec<QueueFamilyInfo> {
    (0u32..)
        .zip(families)
        .map(|(id, family)| {
            let caps = get_queue_capabilities(phys, surface, id, family);
            QueueFamilyInfo {
                index: id,
                queue_count: family.queue_count,
                usage_count: 0,
                queue_capability: caps,
            }
        })
        .collect()
}

fn get_graphics_queue_family(families: &mut[QueueFamilyInfo]) -> Option<u32> {
    families.iter_mut()
        .find(|family| family.queue_capability.contains(QueueCapabilities::GRAPHICS) && family.queue_count > 0)
        .map(|family| {
            family.usage_count += 1;
            family.index
        })
}

fn use_existing_queue_family(
            cap: QueueCapabilities,
            families: &mut[QueueFamilyInfo],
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

fn get_distinct_queue_family(cap: QueueCapabilities, families: &mut[QueueFamilyInfo]) -> Option<u32> {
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
            families: &mut[QueueFamilyInfo],
            graphics_family_index: u32,
        ) -> Option<u32> {
    let mut queue: Option<u32> = None;

    if prefer_distinct {
        queue = get_distinct_queue_family(cap, families);
    }

    if queue.is_some() {
        queue
    } else {
        use_existing_queue_family(cap, families, graphics_family_index)
    }
}

fn queue_index_to_queue_info(families: &[QueueFamilyInfo], index: Option<u32>) -> Option<QueueFamilyInfo> {
    index.map(|x| families[x as usize].clone())
}

fn get_queues(
    families: &[QueueFamilyInfo],
    queue_policy: QueueAllocationPolicy,
) -> QueueFamilyInfos {
    let mut families = families.to_owned();

    let Some(graphics_family_index) = get_graphics_queue_family(&mut families) else {
        return QueueFamilyInfos { graphics: None, transfer: None, compute: None, present: None };
    };

    if queue_policy == QueueAllocationPolicy::SingleQueue {
        return QueueFamilyInfos {
            graphics: queue_index_to_queue_info(&families, Some(graphics_family_index)),
            transfer: None,
            compute: None,
            present: None,
        };
    }

    let prefer_distinct = queue_policy == QueueAllocationPolicy::PreferDistinct;

    let transfer_queue_index = get_queue(prefer_distinct, QueueCapabilities::TRANSFER, &mut families, graphics_family_index);
    let compute_queue_index = get_queue(prefer_distinct, QueueCapabilities::COMPUTE, &mut families, graphics_family_index);
    let present_queue_index = get_queue(prefer_distinct, QueueCapabilities::PRESENT, &mut families, graphics_family_index);

    QueueFamilyInfos {
        graphics: queue_index_to_queue_info(&families, Some(graphics_family_index)),
        transfer: queue_index_to_queue_info(&families, transfer_queue_index),
        compute: queue_index_to_queue_info(&families, compute_queue_index),
        present: queue_index_to_queue_info(&families, present_queue_index),
    }
}

fn device_local_vram(instance: &Instance, dev: vk::PhysicalDevice) -> u64 {
    // SAFETY: `dev` was enumerated from `instance`, which is alive.
    let mem_props = unsafe { instance.vk.get_physical_device_memory_properties(dev) };
    (0..mem_props.memory_heap_count as usize)
        .filter(|&i| {
            (mem_props.memory_heaps[i].flags & vk::MemoryHeapFlags::DEVICE_LOCAL) == vk::MemoryHeapFlags::DEVICE_LOCAL
        })
        .map(|i| mem_props.memory_heaps[i].size)
        .sum()
}

fn filter_incompatible_devices(
    physical_devices: &[vk::PhysicalDevice],
    instance: &Instance,
    surface: Option<&Surface>,
    queue_policy: QueueAllocationPolicy,
    features: Features,
) -> Vec<DeviceCandidate> {
    physical_devices.iter()
        .filter_map(|dev| {
            // SAFETY: `dev` was enumerated from `instance`, which is alive.
            let props = unsafe { instance.vk.get_physical_device_properties(*dev) };
            // SAFETY: Vulkan guarantees `device_name` is a NUL-terminated string inside the
            // fixed-size array.
            let device_name = unsafe { CStr::from_ptr(props.device_name.as_ptr()) }.to_owned();
            let device_type = props.device_type;

            if props.api_version < features.with_mandatory().min_api_version() {
                return None;
            }

            if !features.supported_by(instance, *dev) {
                return None;
            }

            let families = {
                // SAFETY: `dev` was enumerated from `instance`, which is alive.
                let vk_families = unsafe { instance.vk.get_physical_device_queue_family_properties(*dev) };
                queue_families_to_internal_type(*dev, surface, &vk_families)
            };

            let queue_families = get_queues(&families, queue_policy);

            let graphics = queue_families.graphics.as_ref()?;

            if let Some(surface) = surface {
                if queue_families.present.is_none()
                && !graphics.queue_capability.contains(QueueCapabilities::PRESENT) {
                    return None;
                }

                // SAFETY: `dev` was enumerated from `instance`, which is alive. `surface` was
                // created from the same instance.
                let formats = unsafe {
                    surface.loader
                        .get_physical_device_surface_formats(*dev, surface.vk)
                        .unwrap_or(vec![])
                };

                // SAFETY: `dev` was enumerated from `instance`, which is alive. `surface` was
                // created from the same instance.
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
                device_name,
                device_type,
                queue_families,

                vram_bytes,
                api_version,
                max_image2d,
            })
        })
        .collect()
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
    if candidate.queue_families.transfer.is_some() { score += 10_000; }
    if candidate.queue_families.compute.is_some()  { score += 10_000; }

    score += u64::from(candidate.max_image2d) * 10;

    // 5) API version as a small nudge (favor newer drivers)
    score += u64::from(vk::api_version_major(candidate.api_version)) * 1_000
          +  u64::from(vk::api_version_minor(candidate.api_version)) *   100
          +  u64::from(vk::api_version_patch(candidate.api_version)) *    10;

    score
}

pub fn select_physical_device(
    physical_devices: &[vk::PhysicalDevice],
    instance: &Instance,
    surface: Option<&Surface>,
    queue_policy: QueueAllocationPolicy,
    features: Features,
) -> Result<DeviceCandidate, DeviceCreateError> {
    let mut candidates = filter_incompatible_devices(physical_devices, instance, surface, queue_policy, features);

    candidates.sort_by_key(|d| Reverse(rank_device(d)));

    let best_physical_device = candidates.first().ok_or(DeviceCreateError::NoSuitableDevice)?;
    Ok(best_physical_device.clone())
}

