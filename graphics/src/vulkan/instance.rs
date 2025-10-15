
use std::{error::Error, ffi::{c_char, c_void, CStr, CString}, fmt::{Display, Formatter}, ptr};

use ash::{ext::debug_utils, vk, Entry, Instance as VkInstance};

use crate::{vk_debug, vk_error, vk_info, vk_warn};

#[derive(Debug)]
pub struct InstanceConfig<'a> {
    pub app_name: &'a str,
    pub api_major: u32,
    pub api_minor: u32,
    pub api_patch: u32,
    pub enable_validation: bool,
    pub extensions: Vec<&'a str>,
    pub layers: Vec<&'a str>,
}

pub struct Instance {
    pub entry: Entry,
    pub instance: VkInstance,
    debug_utils: Option<debug_utils::Instance>,
    debug_messenger: Option<vk::DebugUtilsMessengerEXT>,
}

#[derive(Debug)]
pub enum InstanceCreateError {
    Loader,
    Create(vk::Result),
    Debug(vk::Result),
}
impl Display for InstanceCreateError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            InstanceCreateError::Loader => write!(f, "Failed to load Vulkan loader (ash::Entry)"),
            InstanceCreateError::Create(r) => write!(f, "vkCreateInstance failed: {:?}", r),
            InstanceCreateError::Debug(r) => write!(f, "Debug messenger creation failed: {:?}", r),
        }
    }
}
impl Error for InstanceCreateError {}

impl Instance {
    pub fn new(cfg: &InstanceConfig) -> Result<Self, InstanceCreateError> {
        let entry = unsafe { Entry::load().map_err(|_| InstanceCreateError::Loader)? };

        let mut requested_exts = cfg.extensions.clone();
        let mut requested_layers = cfg.layers.clone();

        if cfg.enable_validation {
            requested_exts.push(debug_utils::NAME.to_str().unwrap());
            requested_layers.push("VK_LAYER_KHRONOS_validation");
        }

        let supported_exts = enumerate_instance_extensions(&entry)?;
        let supported_layers = enumerate_instance_layers(&entry)?;

        let (extensions, _ext_cstrings) = filter_and_intern(requested_exts, &supported_exts, "extension");
        let (layers, _layer_cstrings) = filter_and_intern(requested_layers, &supported_layers, "layer");

        // --- Application Info ---
        let app_name = CString::new(cfg.app_name).unwrap();
        let engine_name = CString::new("RenderGraph Graphics Library").unwrap();

        let mut app_info = vk::ApplicationInfo::default();
        app_info.p_application_name = app_name.as_ptr();
        app_info.application_version = vk::make_api_version(0, 0, 1, 0);
        app_info.p_engine_name = engine_name.as_ptr();
        app_info.engine_version = vk::make_api_version(0, 0, 1, 0);
        app_info.api_version = vk::make_api_version(0, cfg.api_major, cfg.api_minor, cfg.api_patch);

        // --- Validation features (best practices + sync validation) ---
        let enabled_feats = [
            vk::ValidationFeatureEnableEXT::BEST_PRACTICES,
            vk::ValidationFeatureEnableEXT::SYNCHRONIZATION_VALIDATION,
        ];

        let mut validation_features = vk::ValidationFeaturesEXT::default();
        validation_features.enabled_validation_feature_count = enabled_feats.len() as u32;
        validation_features.p_enabled_validation_features = enabled_feats.as_ptr();

        // --- Debug messenger create info (hooked via pNext during instance create) ---
        let mut debug_ci = debug_messenger_ci();
        let mut instance_pnext: *const c_void = ptr::null();
        if cfg.enable_validation {
            validation_features.p_next = (&mut debug_ci) as *mut _ as *const c_void;
            instance_pnext = (&mut validation_features) as *mut _ as *const c_void;
        }

        // InstanceCreateInfo
        let mut instance_ci = vk::InstanceCreateInfo::default();
        instance_ci.p_next = instance_pnext;
        instance_ci.p_application_info = &app_info;
        instance_ci.enabled_layer_count = layers.len() as u32;
        instance_ci.pp_enabled_layer_names = layers.as_ptr();
        instance_ci.enabled_extension_count = extensions.len() as u32;
        instance_ci.pp_enabled_extension_names = extensions.as_ptr();

        // Create instance
        let instance = unsafe { entry.create_instance(&instance_ci, None) }
            .map_err(InstanceCreateError::Create)?;

        // Debug messenger (if ext supported)
        let mut debug_utils_inst = None;
        let mut debug_messenger = None;

        let has_debug_ext = supported_exts
            .iter()
            .any(|s| s.as_c_str() == debug_utils::NAME);

        if cfg.enable_validation && has_debug_ext {
            let du = debug_utils::Instance::new(&entry, &instance);
            let messenger = unsafe { du.create_debug_utils_messenger(&debug_ci, None) }
                .map_err(InstanceCreateError::Debug)
                .ok();
            debug_utils_inst = Some(du);
            debug_messenger = messenger;
        }

        Ok(Self {
            entry,
            instance,
            debug_utils: debug_utils_inst,
            debug_messenger,
        })
    }
}


fn enumerate_instance_extensions(entry: &Entry) -> Result<Vec<CString>, InstanceCreateError> {
    let props = unsafe { entry.enumerate_instance_extension_properties(None) }
        .map_err(InstanceCreateError::Create)?;
    Ok(props
        .into_iter()
        .map(|p| {
            // Guaranteed NUL-terminated; trim trailing nuls and convert to CString
            let raw = unsafe { CStr::from_ptr(p.extension_name.as_ptr()) };
            CString::new(raw.to_bytes()).unwrap()

        })
        .collect())

}


fn enumerate_instance_layers(entry: &Entry) -> Result<Vec<CString>, InstanceCreateError> {
    let props = unsafe { entry.enumerate_instance_layer_properties() }
        .map_err(InstanceCreateError::Create)?;
    Ok(props
        .into_iter()

        .map(|p| {
            let raw = unsafe { CStr::from_ptr(p.layer_name.as_ptr()) };

            CString::new(raw.to_bytes()).unwrap()
        })
        .collect())
}

fn filter_and_intern(
    requested: Vec<&str>,
    supported: &[CString],
    what: &str,
) -> (Vec<*const c_char>, Vec<CString>) {
    let mut kept_cstrings: Vec<CString> = Vec::new();
    let mut kept_ptrs: Vec<*const c_char> = Vec::new();

    for r in requested {
        if let Some(_) = supported.iter().find(|s| s.as_c_str().to_str().ok() == Some(r)) {
            let cs = CString::new(r).unwrap();
            kept_ptrs.push(cs.as_ptr());
            kept_cstrings.push(cs);
        } else {
            eprintln!("Requested {} '{}' not supported. Skipping.", what, r);
        }
    }
    (kept_ptrs, kept_cstrings)
}

unsafe extern "system" fn debug_callback(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    types: vk::DebugUtilsMessageTypeFlagsEXT,
    cb_data: *const vk::DebugUtilsMessengerCallbackDataEXT,
    _user_data: *mut std::ffi::c_void,
) -> vk::Bool32 {
    if cb_data.is_null() {
        // No data — still emit something so it shows up in logs.
        vk_warn!("validation: <null>");
        return vk::FALSE;
    }

    let data = &*cb_data;

    // Message text (lossy to avoid panics on invalid UTF-8)
    let message = if data.p_message.is_null() {
        std::borrow::Cow::Borrowed("<null>")
    } else {
        CStr::from_ptr(data.p_message).to_string_lossy()
    };

    // Optional name/number
    let message_id_name = if data.p_message_id_name.is_null() {
        std::borrow::Cow::Borrowed("<none>")
    } else {
        CStr::from_ptr(data.p_message_id_name).to_string_lossy()
    };
    let message_id_number = data.message_id_number;

    let hidden_messages = [0x822806fa];
    if hidden_messages.contains(&(message_id_number as u32)) {
        return vk::FALSE;
    }

    // Route by severity -> vk_* macro (target = "vulkan")
    if severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR) {
        vk_error!(
            message_id = %message_id_number,
            id_name = %message_id_name,
            ?types,
            "{}", message
        );
    } else if severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::WARNING) {
        vk_warn!(
            message_id = %message_id_number,
            id_name = %message_id_name,
            ?types,
            "{}", message
        );
    } else if severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::INFO) {
        vk_info!(
            message_id = %message_id_number,
            id_name = %message_id_name,
            ?types,
            "{}", message
        );
    } else {
        // VERBOSE or anything else
        vk_debug!(
            message_id = %message_id_number,
            id_name = %message_id_name,
            ?types,
            "{}", message
        );
    }

    vk::FALSE
}

fn debug_messenger_ci() -> vk::DebugUtilsMessengerCreateInfoEXT<'static> {
    let mut ci = vk::DebugUtilsMessengerCreateInfoEXT::default();
    ci.message_severity = vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
            | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING
            //| vk::DebugUtilsMessageSeverityFlagsEXT::INFO
            //| vk::DebugUtilsMessageSeverityFlagsEXT::VERBOSE
    ;
    ci.message_type =
        vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
            | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
            | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE;

    ci.pfn_user_callback = Some(debug_callback);
    ci
}

