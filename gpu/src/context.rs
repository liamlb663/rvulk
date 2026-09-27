use std::ffi::CString;
use std::mem::ManuallyDrop;
use std::sync::Arc;

use ash::vk;

use crate::resource_store::ResourceStore;
use crate::core::device::debug_utils::DebugUtils;
use crate::prelude::QueueAllocationPolicy;
use crate::core::device::features::Features;
use crate::core::device::instance::{InstanceCreateError, Instance, InstanceCreateInfo};
use crate::core::device::{DeviceCreateError, Device, DeviceCreateInfo};
use crate::core::device::surface::{SurfaceCreateError, Surface};
use crate::core::device::allocator::{AllocatorCreateError, Allocator};

use crate::window::{WindowQueryError, Window};

use crate::util::logging::gfx_debug;

#[derive(Clone, Debug, Default)]
pub struct ContextCreateInfo {
    pub features: Features,
}

#[derive(Debug, thiserror::Error)]
pub enum ContextCreateError {
    #[error("Failed to query window: {0}")]
    WindowQueryError(WindowQueryError),
    #[error("Failed to create instance: {0}")]
    InstanceCreateError(InstanceCreateError),
    #[error("Failed to create surface: {0}")]
    SurfaceCreateError(SurfaceCreateError),
    #[error("Failed to create device: {0}")]
    DeviceCreateError(DeviceCreateError),
    #[error("Failed to create allocator: {0}")]
    AllocatorCreateError(AllocatorCreateError),
}

pub struct Context {
    pub instance: Arc<Instance>,
    pub surface: Option<Arc<Surface>>,
    pub device: Arc<Device>,
    pub allocator: Arc<Allocator>,
    pub resources: ManuallyDrop<ResourceStore>,
    pub debug_utils: Arc<DebugUtils>,
}

impl Context {
    pub fn new(window: Option<&Window>, cfg: &ContextCreateInfo) -> Result<Self, ContextCreateError> {
        #[cfg(feature = "deadlock-detection")]
        crate::util::spawn_deadlock_watchdog();

        let mut instance_exts: Vec<CString> = vec![];
        if let Some(w) = window {
            let mut window_exts = w.get_required_extensions().map_err(ContextCreateError::WindowQueryError)?;
            instance_exts.append(&mut window_exts);
        }
        instance_exts.append(&mut cfg.features.with_mandatory().instance_extensions());

        let instance = {
            let instance_cfg = InstanceCreateInfo {
                app_name: "Hell".to_string(),
                app_version: vk::make_api_version(0, 0, 1, 0),
                api_version: vk::make_api_version(0, 1, 3, 0),
                validation: true,
                requested_layers: vec![],
                requested_extensions: instance_exts,
            };

            Arc::new(Instance::new(&instance_cfg)
                .map_err(ContextCreateError::InstanceCreateError)?
            )
        };
        gfx_debug!("Created Instance!");

        let surface = {
            if let Some(w) = window {
                Some(Arc::new(
                    Surface::new(Arc::clone(&instance), w)
                        .map_err(ContextCreateError::SurfaceCreateError)?
                ))
            } else {
                None
            }
        };

        if surface.is_some() {
            gfx_debug!("Created Surface!");
        }

        let device = {
            let device_cfg = DeviceCreateInfo {
                api_version: vk::make_api_version(0, 1, 3, 0),
                features: cfg.features.with_mandatory(),
                requested_extensions: vec![],
                queue_policy: QueueAllocationPolicy::SingleQueue,
            };

            Arc::new(
                Device::new(
                    Arc::clone(&instance),
                    surface.as_deref(),
                    &device_cfg
                ).map_err(ContextCreateError::DeviceCreateError)?
            )
        };

        gfx_debug!("Created Device!");

        let allocator = {
            Arc::new(
                Allocator::new(
                    Arc::clone(&instance),
                    Arc::clone(&device),
                    cfg.features.with_mandatory(),
                ).map_err(ContextCreateError::AllocatorCreateError)?
            )
        };

        gfx_debug!("Created Allocator!");

        let resources = ManuallyDrop::new(ResourceStore::new());

        gfx_debug!("Created Resource Store!");

        let debug_utils = Arc::new(DebugUtils::new(&instance, &device));

        Ok(Self {
            instance,
            surface,
            device,
            allocator,
            resources,
            debug_utils
        })
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        // SAFETY: ManuallyDrop::drop() required that is may not be called more than once and that
        // the is no use-after-free. Since 'resources' is private and drop() is only called at
        // Context's end-of-life, it cannot be referenced after.
        //
        // We do this explicitly so that the resources can use the device and instance to drop the
        // resources
        unsafe { ManuallyDrop::drop(&mut self.resources); }

        gfx_debug!("Dropped Context!");
    }
}

