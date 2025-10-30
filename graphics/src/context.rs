use std::ffi::CString;
use std::sync::Arc;

use ash::vk;

use crate::vulkan::features::*;
use crate::vulkan::instance::*;
use crate::vulkan::devices::*;
use crate::vulkan::surface::*;

use crate::window::*;

use crate::util::logging::*;

pub struct ContextCreateInfo {
    pub features: Features,
}

pub struct Context {
    pub instance: Arc<Instance>,
    pub surface: Option<Arc<Surface>>,
    pub device: Arc<Device>,
}

impl Context {
    pub fn new(window: Option<&Window>, cfg: ContextCreateInfo) -> anyhow::Result<Self> {


        let mut instance_exts: Vec<CString> = vec![];
        if let Some(w) = window {
            let mut window_exts = w.get_required_extensions()?;
            instance_exts.append(&mut window_exts);
        }

        let instance = {
            let cfg = InstanceCreateInfo {
                app_name: "Hell".to_string(),
                app_version: vk::make_api_version(0, 0, 1, 0),
                api_version: vk::make_api_version(0, 1, 3, 0),
                validation: true,
                requested_layers: vec![],
                requested_extensions: instance_exts,
            };

            Arc::new(Instance::new(&cfg).unwrap())  // TODO: remove unwrap
        };
        gfx_debug!("Created Instance!");

        let surface = {
            if let Some(w) = window {
                Some(Arc::new(Surface::new(instance.clone(), w)?))
            } else {
                None
            }
        };

        if let Some(_) = surface {
            gfx_debug!("Created Surface!");
        }

        let device = {
            let cfg = DeviceCreateInfo {
                app_name: "Hell".to_string(),
                app_version: vk::make_api_version(0, 0, 1, 0),
                api_version: vk::make_api_version(0, 1, 3, 0),
                validation: true,
                requested_layers: vec![],
                requested_extensions: vec![],
            };

            Arc::new(
                Device::new(
                    instance.clone(),
                    surface.as_ref().cloned(),
                    &cfg
                ).unwrap()
            )  // TODO: remove unwrap
        };

        gfx_debug!("Created Device!");

        Ok(Self { instance, device, surface })
    }
}

