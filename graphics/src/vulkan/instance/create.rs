
use ash::{Entry, vk};
use std::ffi::{CStr, CString};

use super::{InstanceCreateInfo, InstanceCreateError, debug};

pub fn load_entry() -> Result<Entry, InstanceCreateError> {
    unsafe { Entry::load().map_err(|_| InstanceCreateError::Loader) }
}

pub fn create_instance(entry: &Entry, cfg: &InstanceCreateInfo) -> Result<ash::Instance, InstanceCreateError> {
    let app_name = CString::new(cfg.app_name.clone())
        .map_err(|_| InstanceCreateError::InvalidAppName)?;
    let app_info = vk::ApplicationInfo::default()
        .application_name(&app_name)
        .application_version(cfg.app_version)
        .engine_name(CStr::from_bytes_with_nul(b"rvulk\0").unwrap())
        .engine_version(0)
        .api_version(cfg.api_version);

    let (layer_names, ext_names) = debug::collect_layers_and_extensions(entry, cfg)?;

    let layer_raw: Vec<*const i8> = layer_names.iter().map(|s| s.as_ptr()).collect();
    let ext_raw: Vec<*const i8> = ext_names.iter().map(|s| s.as_ptr()).collect();

    let create_info = vk::InstanceCreateInfo::default()
        .application_info(&app_info)
        .enabled_layer_names(&layer_raw)

        .enabled_extension_names(&ext_raw);

    unsafe { entry.create_instance(&create_info, None).map_err(InstanceCreateError::Create) }

}

