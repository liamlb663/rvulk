use std::ffi::{CStr, CString};

use ash::{ext::debug_utils, vk, Entry, Instance as VkInstance};

use crate::util::debug_messenger::debug_callback;

//mod config;
//mod ffi;
//mod debug;

pub struct Features {

}

pub struct InstanceCreateInfo {
    pub app_name: String,
    pub app_version: u32,
    pub api_version: u32,

    pub headless: bool,
    pub validation: bool,

    pub features: Features,
}

#[derive(Debug, thiserror::Error)]
pub enum InstanceCreateError {
    #[error("Failed to load Vulkan loader")]
    Loader,
    #[error("Failed to create instance: {0}")]
    Create(vk::Result),
    #[error("Failed to create debug messenger: {0}")]
    Debug(vk::Result),
    #[error("Failed to find validation layer")]
    MissingValidationLayer,
}

pub struct Instance {
    pub entry: Entry,
    pub instance: VkInstance,
    debug_utils: Option<debug_utils::Instance>,
    debug_messenger: Option<vk::DebugUtilsMessengerEXT>,
}

impl Instance {
    pub fn new(cfg: &InstanceCreateInfo) -> Result<Self, InstanceCreateError> {
        let entry = Self::load_entry()?;
        let instance = Self::create_instance(&entry, cfg)?;

        let (debug_utils, debug_messenger) = if cfg.validation {
            let (du, dm) = Self::setup_debug_utils(&entry, &instance)?;
            (Some(du), Some(dm))
        } else {
            (None, None)
        };

        Ok(Self { entry: entry, instance: instance, debug_utils: debug_utils, debug_messenger: debug_messenger })
    }

    fn load_entry() -> Result<Entry, InstanceCreateError> {
        // Safety: ash requires unsafe to load the dynamic library
        let entry = unsafe { Entry::load().map_err(|_| InstanceCreateError::Loader)? };
        Ok(entry)
    }

    fn create_instance(entry: &Entry, cfg: &InstanceCreateInfo) -> Result<VkInstance, InstanceCreateError> {
        // Application info
        let app_name = CString::new(cfg.app_name.clone()).unwrap_or_else(|_| CString::new("app").unwrap());
        let app_info = vk::ApplicationInfo::default()
            .application_name(&app_name)
            .application_version(cfg.app_version)
            .engine_name(CStr::from_bytes_with_nul(b"no-engine\0").unwrap())
            .engine_version(0)
            .api_version(cfg.api_version);

        // Layers & extensions
        let (layer_names, ext_names) = Self::collect_layers_and_extensions(entry, cfg)?;

        let layer_raw: Vec<*const i8> = layer_names.iter().map(|s| s.as_ptr()).collect();
        let ext_raw: Vec<*const i8> = ext_names.iter().map(|s| s.as_ptr()).collect();

        let create_info = vk::InstanceCreateInfo::default()
            .application_info(&app_info)
            .enabled_layer_names(&layer_raw)
            .enabled_extension_names(&ext_raw);

        // Safety: Creating instance from a valid Entry with collected names
        let instance = unsafe {
            entry.create_instance(&create_info, None).map_err(InstanceCreateError::Create)?
        };

        Ok(instance)
    }


    fn setup_debug_utils(entry: &Entry, instance: &VkInstance) -> Result<(debug_utils::Instance, vk::DebugUtilsMessengerEXT), InstanceCreateError> {
        let debug_utils = debug_utils::Instance::new(entry, instance);

        let create_info = vk::DebugUtilsMessengerCreateInfoEXT::default()
            .message_severity(
                  vk::DebugUtilsMessageSeverityFlagsEXT::WARNING
                | vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                // | vk::DebugUtilsMessageSeverityFlagsEXT::INFO
                // | vk::DebugUtilsMessageSeverityFlagsEXT::VERBOSE
            )
            .message_type(
                  vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE

            )
            .pfn_user_callback(Some(debug_callback));

        // Safety: Creating and owning a debug messenger for this instance
        let debug_messenger = unsafe {
            debug_utils.create_debug_utils_messenger(&create_info, None)
                .map_err(InstanceCreateError::Debug)?
        };

        Ok((debug_utils, debug_messenger))
    }

    fn collect_layers_and_extensions(entry: &Entry, cfg: &InstanceCreateInfo) -> Result<(Vec<CString>, Vec<CString>), InstanceCreateError> {
        // Desired validation layers (standard one)
        const VALIDATION_LAYER: &CStr = unsafe {
            CStr::from_bytes_with_nul_unchecked(b"VK_LAYER_KHRONOS_validation\0")
        };

        // Query available layers (to gate enabling)
        let available_layers = unsafe { entry.enumerate_instance_layer_properties() }
            .map_err(InstanceCreateError::Create)?;
        let available_layer_names: Vec<CString> = available_layers.iter()
            .map(|lp| unsafe { CStr::from_ptr(lp.layer_name.as_ptr()) }.to_owned())
            .collect();

        let mut layers = Vec::new();
        if cfg.validation {
            let has_validation = available_layer_names.iter().any(|n| n.as_c_str() == VALIDATION_LAYER);

            if !has_validation {
                return Err(InstanceCreateError::MissingValidationLayer);
            }
            layers.push(VALIDATION_LAYER.to_owned());
        }

        // Required extensions
        let mut exts: Vec<CString> = Vec::new();

        // VK_EXT_debug_utils when validation is on
        if cfg.validation {
            exts.push(CString::new(debug_utils::NAME.to_bytes()).unwrap());
        }

        // Headless: no surface extensions here. If you need windowing, add KHR_surface + platform ext externally.
        Ok((layers, exts))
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

