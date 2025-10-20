use std::sync::Arc;

use ash::vk;

use crate::vulkan::instance::{
    Features, Instance, InstanceCreateInfo
};
use crate::util::logging::*;

pub struct Context {
    pub instance: Arc<Instance>,
}

impl Context {
    pub fn new() -> anyhow::Result<Self> {
        let instance_cfg = InstanceCreateInfo {
            app_name: "Hell".to_string(),
            app_version: vk::make_api_version(0, 0, 1, 0),
            api_version: vk::make_api_version(0, 1, 3, 0),
            headless: false,
            validation: true,
            features: Features {
            }
        };

        let instance = Arc::new(Instance::new(&instance_cfg)?);

        gfx_info!("Created Instance: {}!", instance_cfg.app_name);

        Ok(Self {
            instance,
        })
    }
}

