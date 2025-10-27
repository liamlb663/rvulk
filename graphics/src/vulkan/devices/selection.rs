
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

#[derive(Clone)]
pub struct Queues {
    pub graphics: Option<u32>,
    pub tranfer: Option<u32>,
    pub compute: Option<u32>,
}

#[derive(Clone)]
pub struct DeviceCandidate {
    pub device: vk::PhysicalDevice,
    pub device_name: CString,
    pub device_type: vk::PhysicalDeviceType,
    pub queues: Queues
}

fn filter_incompatible_devices(physical_devices: &Vec<vk::PhysicalDevice>, instance: &Instance) -> Result<Vec<DeviceCandidate>, DeviceCreateError> {
    let compatible: Vec<DeviceCandidate> = physical_devices.iter()
        .filter_map(|dev| {
            let props = unsafe { instance.vk.get_physical_device_properties(*dev) };
            let device_name = unsafe { CStr::from_ptr(props.device_name.as_ptr()) }.to_owned();
            let device_type = props.device_type;

            let families = unsafe { instance.vk.get_physical_device_queue_family_properties(*dev) };

            let has_graphics = families.iter().any(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS));

            if has_graphics {
                Some(DeviceCandidate {
                    device: dev.to_owned(),
                    device_name: device_name,
                    device_type: device_type,
                    queues: Queues { graphics: None, tranfer: None, compute: None }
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
