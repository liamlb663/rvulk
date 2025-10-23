use std::ffi::CString;
use ash::{ext::debug_utils, vk, Entry};

mod create;
mod debug;

pub struct InstanceCreateInfo {
    pub app_name: String,
    pub app_version: u32,
    pub api_version: u32,
    pub validation: bool,

    pub requested_layers: Vec<CString>,
    pub requested_extensions: Vec<CString>,
}

#[derive(Debug, thiserror::Error)]
pub enum InstanceCreateError {
    #[error("Failed to load Vulkan loader")]
    Loader,
    #[error("Failed to create instance: {0}")]
    Create(vk::Result),
    #[error("Failed to create debug messenger: {0}")]
    Debug(vk::Result),

    #[error("Requested layer not present: {0:?}")]
    MissingLayer(CString),
    #[error("Requested extension not present: {0:?}")]
    MissingExtension(CString),
    #[error("Application name contains interior NUL bytes")]
    InvalidAppName,
}

pub struct Instance {
    pub(crate) entry: Entry,
    pub(crate) vk: ash::Instance,
    pub(crate) debug_utils: Option<debug_utils::Instance>,
    pub(crate) debug_messenger: Option<vk::DebugUtilsMessengerEXT>,
}

impl Instance {
    pub fn new(cfg: &InstanceCreateInfo) -> Result<Self, InstanceCreateError> {
        let entry = create::load_entry()?;
        let instance = create::create_instance(&entry, cfg)?;

        let (debug_utils, debug_messenger) = if cfg.validation {
            let (du, dm) = debug::setup_debug_utils(&entry, &instance)?;
            (Some(du), Some(dm))
        } else {
            (None, None)
        };

        Ok(Self { entry: entry, vk: instance, debug_utils: debug_utils, debug_messenger: debug_messenger })
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        if let (Some(du), Some(m)) = (&self.debug_utils, self.debug_messenger) {
            unsafe { du.destroy_debug_utils_messenger(m, None) };
        }
        unsafe { self.vk.destroy_instance(None) };
    }
}

