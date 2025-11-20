use ash::{Device, vk};

use crate::vulkan::devices::{DeviceCreateInfo, DeviceCreateError, selection::DeviceCandidate};
use crate::vulkan::instance::Instance;

pub fn build_logical_device(instance: &Instance, physical_device: &DeviceCandidate, cfg: &DeviceCreateInfo) -> Result<Device, DeviceCreateError> {
        let queue_priority = [1.0f32];
        let queue_info = vk::DeviceQueueCreateInfo::default()
            .queue_family_index(0)
            .queue_priorities(&queue_priority);

        let enabled_extension_names: Vec<*const i8> = cfg.requested_extensions.iter().map(|s| s.as_ptr()).collect();

        let features = vk::PhysicalDeviceFeatures::default();

        let device_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(std::slice::from_ref(&queue_info))
            .enabled_extension_names(&enabled_extension_names)
            .enabled_features(&features);

        let logical_device = unsafe {
            instance.vk
                .create_device(physical_device.device, &device_info, None)
                .map_err(DeviceCreateError::CreateDevice)?
        };

        Ok(logical_device)
}

