use ash::{Entry, vk};
use std::{collections::HashSet, ffi::{CStr, CString}};
use crate::util::logging::{vk_warn, vk_debug, vk_error, vk_info};

use super::{InstanceCreateError, InstanceCreateInfo};
use ash::ext::debug_utils;

pub fn setup_debug_utils(entry: &Entry, instance: &ash::Instance) -> Result<(debug_utils::Instance, vk::DebugUtilsMessengerEXT), InstanceCreateError> {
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

    let debug_messenger = unsafe {
        debug_utils.create_debug_utils_messenger(&create_info, None)
            .map_err(InstanceCreateError::Debug)?
    };

    Ok((debug_utils, debug_messenger))
}

pub fn collect_layers_and_extensions(entry: &Entry, cfg: &InstanceCreateInfo) -> Result<(Vec<CString>, Vec<CString>), InstanceCreateError> {
    // Enumerate available layers & extensions
    let available_layers = unsafe { entry.enumerate_instance_layer_properties() }
        .map_err(InstanceCreateError::Create)?;
    let available_layer_names: HashSet<Vec<u8>> = available_layers
        .iter()
        .map(|lp| unsafe { CStr::from_ptr(lp.layer_name.as_ptr()) }
        .to_bytes()
        .to_vec())
        .collect();

    let available_exts = unsafe { entry.enumerate_instance_extension_properties(None) }
        .map_err(InstanceCreateError::Create)?;
    let available_ext_names: HashSet<Vec<u8>> = available_exts
        .iter()
        .map(|ep| unsafe { CStr::from_ptr(ep.extension_name.as_ptr()) }
        .to_bytes()
        .to_vec())
        .collect();

    // Start with caller’s requested lists
    let mut layers: Vec<CString> = cfg.requested_layers.clone();
    let mut exts: Vec<CString> = cfg.requested_extensions.clone();

    // If validation: ensure the validation layer is present and add debug utils extension
    const VALIDATION_LAYER: &CStr = c"VK_LAYER_KHRONOS_validation";
    const EXT_VALIDATION_FEATURES: &CStr = c"VK_EXT_validation_features";

    if cfg.validation {
        let has_validation_available = available_layer_names.contains(VALIDATION_LAYER.to_bytes());
        if !has_validation_available {
            return Err(InstanceCreateError::MissingLayer(VALIDATION_LAYER.to_owned()));
        }

        // Make sure it’s in the requested list (dedup later)
        if layers.iter().all(|l| l.as_c_str() != VALIDATION_LAYER) {
            layers.push(VALIDATION_LAYER.to_owned());
        }

        // Add VK_EXT_debug_utils
        let du = debug_utils::NAME; // &'static CStr
        if exts.iter().all(|e| e.as_c_str() != du) {
            exts.push(du.to_owned()); // CStr -> CString
        }

        // Add validation features
        let have_val_features = available_ext_names.contains(EXT_VALIDATION_FEATURES.to_bytes());
        if have_val_features && exts.iter().all(|e| e.as_c_str() != EXT_VALIDATION_FEATURES) {
            exts.push(EXT_VALIDATION_FEATURES.to_owned());
        }
    }

    // Dedup (preserve order)
    fn dedup_cstrings_keep_order(mut v: Vec<CString>) -> Vec<CString> {
        let mut seen: HashSet<Vec<u8>> = HashSet::new();
        v.retain(|s| seen.insert(s.as_bytes().to_vec()));
        v
    }
    layers = dedup_cstrings_keep_order(layers);
    exts = dedup_cstrings_keep_order(exts);

    // Validate that all requested names are actually available
    let missing_layer = layers
        .iter()
        .find(|l| !available_layer_names.contains(l.as_bytes()));
    if let Some(m) = missing_layer {
        return Err(InstanceCreateError::MissingLayer(m.clone()));
    }

    let missing_ext = exts.iter().find(|e| !available_ext_names.contains(e.as_bytes()));
    if let Some(m) = missing_ext {
        return Err(InstanceCreateError::MissingExtension(m.clone()));
    }

    Ok((layers, exts))
}

pub(crate) unsafe extern "system" fn debug_callback(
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

    let data = unsafe { &*cb_data };

    // Message text (lossy to avoid panics on invalid UTF-8)
    let message = if data.p_message.is_null() {
        std::borrow::Cow::Borrowed("<null>")
    } else {
        unsafe { CStr::from_ptr(data.p_message).to_string_lossy() }
    };

    // Optional name/number
    let message_id_name = if data.p_message_id_name.is_null() {
        std::borrow::Cow::Borrowed("<none>")
    } else {
        unsafe { CStr::from_ptr(data.p_message_id_name).to_string_lossy() }
    };
    let message_id_number = data.message_id_number;

    // Suppress bad messages to debug level
    let hidden_messages: &[(u32, &str)] = &[
    (0x822806fa, "TODO: why is this suppressed?"),
    (0xb3f87f7d, "Best-practices false positive: VkPipelineRenderingCreateInfoKHR \
                  warning fires on pipeline library pieces even when it's present"),
    (948173112,  "Best-practices false positive: VkPipelineRenderingCreateInfoKHR \
                  warning fires on pipeline library pieces even when it's present"),
    ];

    if let Some((_, reason)) = hidden_messages
        .iter()
        .find(|(id, _)| *id == message_id_number as u32)
    {
        vk_debug!("Suppressed validation message {:#010x}: {}", message_id_number as u32, reason);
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

