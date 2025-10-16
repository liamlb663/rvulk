use ash::{ext::debug_utils, vk, Entry, Instance as VkInstance};

//mod config;
//mod ffi;
//mod debug;

pub struct Features {
    pub 

}

pub struct InstanceCreateInfo {
    pub app_name: String,
    pub app_version: u32,
    pub api_version: u32,

    pub headless: bool,
    pub validation: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum InstanceCreateError {
    #[error("Failed to load Vulkan loader")]
    Loader,
    #[error("Failed to create instance: {0}")]
    Create(vk::Result),
    #[error("Failed to create debug messenger: {0}")]
    Debug(vk::Result),
}

pub struct Instance {
    pub entry: Entry,
    pub instance: VkInstance,
    debug_utils: Option<debug_utils::Instance>,
    debug_messenger: Option<vk::DebugUtilsMessengerEXT>,
}

impl Instance {
    pub fn new(cfg: &InstanceCreateError) -> Result<Self, InstanceCreateError> {
        let entry = unsafe { Entry::load().map_err(|_| InstanceCreateError::Loader)? };



        // Build ApplicationInfo + InstanceCreateInfo (pointers live in `resolved`)
        let (app_info, mut instance_ci, mut debug_ci) =
            ffi::mk_instance_infos(cfg, &resolved);

        // Chain pNexts (kept ergonomic & safe-ish in dedicated helper)
        debug::chain_pnext(cfg.enable_validation, &mut instance_ci, &mut debug_ci);

        // Create instance
        let instance = unsafe { entry.create_instance(&instance_ci, None) }
            .map_err(InstanceCreateError::Create)?;

        // Debug utils (optional)
        let (debug_utils, debug_messenger) =
            debug::maybe_create_debug(&entry, &instance, &resolved, &mut debug_ci)?;

        Ok(Self { entry, instance, debug_utils, debug_messenger })

    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // Best-effort, no panics:
        if let (Some(du), Some(m)) = (&self.debug_utils, self.debug_messenger) {
            unsafe { du.destroy_debug_utils_messenger(m, None) };
        }
        unsafe { self.instance.destroy_instance(None) };
    }
}

