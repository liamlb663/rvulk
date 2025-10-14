use std::sync::Arc;

use crate::{gfx_info, vulkan::instance::{Instance, InstanceConfig}};

pub struct Context {
    pub instance: Arc<Instance>,
}

impl Context {
    pub fn new() -> anyhow::Result<Self> {
        let instance_cfg = InstanceConfig {
            app_name: "Hell",
            api_major: 1,
            api_minor: 3,
            api_patch: 0,
            enable_validation: true,
            extensions: vec![],
            layers: vec![],
        };

        let instance = Arc::new(Instance::new(&instance_cfg)?);

        gfx_info!("Created Instance: {}!", instance_cfg.app_name);
        println!("FUUCK");

        Ok(Self {
            instance,
        })
    }
}

