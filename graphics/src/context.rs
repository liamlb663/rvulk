use std::sync::Arc;

use crate::vulkan::instance::{
    Instance,
    InstanceConfig
};
use crate::util::logging::*;

pub struct Context {
    pub instance: Arc<Instance>,
}

impl Context {
    pub fn new() -> anyhow::Result<Self> {
        let instance_cfg = InstanceConfig {
            app_name: "Hell",
            vulkan_major: 1,
            vulkan_minor: 3,
            vulkan_patch: 0,
            enable_validation: true,
            extensions: vec![],
            layers: vec![],
        };

        let instance = Arc::new(Instance::new(&instance_cfg)?);

        gfx_info!("Created Instance: {}!", instance_cfg.app_name);

        Ok(Self {
            instance,
        })
    }
}

