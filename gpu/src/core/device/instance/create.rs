
use ash::{Entry, vk};
use std::ffi::CString;

use super::{InstanceCreateInfo, InstanceCreateError, debug};

pub fn load_entry() -> Result<Entry, InstanceCreateError> {
    // SAFETY: loading the system Vulkan loader runs its initialisation code. We trust the
    // installed loader.
    unsafe { Entry::load().map_err(|_| InstanceCreateError::Loader) }
}

pub fn create_instance(entry: &Entry, cfg: &InstanceCreateInfo) -> Result<ash::Instance, InstanceCreateError> {
    let app_name = CString::new(cfg.app_name.clone())
        .map_err(|_| InstanceCreateError::InvalidAppName)?;
    let app_info = vk::ApplicationInfo::default()
        .application_name(&app_name)
        .application_version(cfg.app_version)
        .engine_name(c"rvulk")
        .engine_version(0)
        .api_version(cfg.api_version);

    let (layer_names, ext_names) = debug::collect_layers_and_extensions(entry, cfg)?;

    let layer_raw: Vec<*const i8> = layer_names.iter().map(|s| s.as_ptr()).collect();
    let ext_raw: Vec<*const i8> = ext_names.iter().map(|s| s.as_ptr()).collect();

    let mut create_info = vk::InstanceCreateInfo::default()
        .application_info(&app_info)
        .enabled_layer_names(&layer_raw)
        .enabled_extension_names(&ext_raw);

    let validation_enables = [
        vk::ValidationFeatureEnableEXT::BEST_PRACTICES,
        vk::ValidationFeatureEnableEXT::SYNCHRONIZATION_VALIDATION,
    ];
    let mut validation_features = vk::ValidationFeaturesEXT::default()
        .enabled_validation_features(&validation_enables);

    if cfg.validation {
        create_info = create_info.push_next(&mut validation_features);
    }

    // SAFETY: `create_info` and everything it points to outlive the call.
    unsafe { entry.create_instance(&create_info, None).map_err(InstanceCreateError::Create) }
}

