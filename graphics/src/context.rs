use std::sync::Arc;

use ash::vk;

use crate::vulkan::instance::*;
use crate::vulkan::devices::*;
use crate::util::logging::*;

pub struct Context {
    pub device: Arc<Device>,
    pub instance: Arc<Instance>,
}

impl Context {
    pub fn new() -> anyhow::Result<Self> {
        let instance = {
            let cfg = InstanceCreateInfo {
                app_name: "Hell".to_string(),
                app_version: vk::make_api_version(0, 0, 1, 0),
                api_version: vk::make_api_version(0, 1, 3, 0),
                validation: true,
                requested_layers: vec![],
                requested_extensions: vec![],
            };

            Arc::new(Instance::new(&cfg)?)
        };
        gfx_debug!("Created Instance!");

        let device = {
            let cfg = DeviceCreateInfo {
                app_name: "Hell".to_string(),
                app_version: vk::make_api_version(0, 0, 1, 0),
                api_version: vk::make_api_version(0, 1, 3, 0),
                validation: true,
                requested_layers: vec![],
                requested_extensions: vec![],
            };

            Arc::new(Device::new(instance.clone(), &cfg)?)
        };

        gfx_debug!("Created Device!");

        Ok(Self { instance, device })
    }
}

