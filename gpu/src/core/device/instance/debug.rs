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

    // SAFETY: `create_info` and everything it points to outlive the call. `debug_callback`
    // matches `PFN_vkDebugUtilsMessengerCallbackEXT`.
    let debug_messenger = unsafe {
        debug_utils.create_debug_utils_messenger(&create_info, None)
            .map_err(InstanceCreateError::Debug)?
    };

    Ok((debug_utils, debug_messenger))
}

const VALIDATION_LAYER: &CStr = c"VK_LAYER_KHRONOS_validation";
const EXT_VALIDATION_FEATURES: &CStr = c"VK_EXT_validation_features";

fn dedup_cstrings_keep_order(mut v: Vec<CString>) -> Vec<CString> {
    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    v.retain(|s| seen.insert(s.as_bytes().to_vec()));
    v
}

pub fn collect_layers_and_extensions(entry: &Entry, cfg: &InstanceCreateInfo) -> Result<(Vec<CString>, Vec<CString>), InstanceCreateError> {
    // Enumerate available layers & extensions
    // SAFETY: `entry` holds a loaded Vulkan loader.
    let available_layers = unsafe { entry.enumerate_instance_layer_properties() }
        .map_err(InstanceCreateError::Create)?;
    let available_layer_names: HashSet<Vec<u8>> = available_layers
        .iter()
        // SAFETY: Vulkan guarantees `layer_name` is a NUL-terminated string inside the fixed-
        // size array.
        .map(|lp| unsafe { CStr::from_ptr(lp.layer_name.as_ptr()) }
        .to_bytes()
        .to_vec())
        .collect();

    // SAFETY: `entry` holds a loaded Vulkan loader.
    let available_exts = unsafe { entry.enumerate_instance_extension_properties(None) }
        .map_err(InstanceCreateError::Create)?;
    let available_ext_names: HashSet<Vec<u8>> = available_exts
        .iter()
        // SAFETY: Vulkan guarantees `extension_name` is a NUL-terminated string inside the
        // fixed-size array.
        .map(|ep| unsafe { CStr::from_ptr(ep.extension_name.as_ptr()) }
        .to_bytes()
        .to_vec())
        .collect();

    // Start with caller’s requested lists
    let mut layers: Vec<CString> = cfg.requested_layers.clone();
    let mut exts: Vec<CString> = cfg.requested_extensions.clone();

    // If validation: ensure the validation layer is present and add debug utils extension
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

    // SAFETY: checked non-null above. Vulkan keeps the callback data valid for the duration of
    // the callback.
    let data = unsafe { &*cb_data };

    // Message text (lossy to avoid panics on invalid UTF-8)
    let message = if data.p_message.is_null() {
        std::borrow::Cow::Borrowed("<null>")
    } else {
        // SAFETY: checked non-null above. Vulkan passes a NUL-terminated string valid for the
        // callback.
        unsafe { CStr::from_ptr(data.p_message).to_string_lossy() }
    };

    // Optional name/number
    let message_id_name = if data.p_message_id_name.is_null() {
        std::borrow::Cow::Borrowed("<none>")
    } else {
        // SAFETY: checked non-null above. Vulkan passes a NUL-terminated string valid for the
        // callback.
        unsafe { CStr::from_ptr(data.p_message_id_name).to_string_lossy() }
    };
    let message_id_number = data.message_id_number;

    // Suppress bad messages to debug level
    let hidden_messages: &[(u32, &str)] = &[
    (0x675d_c32e, "Best-practices false positive: VK_EXT_debug_utils is flagged as a \
                  debugging extension, but we only enable it alongside validation"),
    (0xb3f8_7f7d, "Best-practices false positive: VkPipelineRenderingCreateInfoKHR \
                  warning fires on pipeline library pieces even when it's present"),
    (0x3883_f938, "Best-practices false positive: VkPipelineRenderingCreateInfoKHR \
                  warning fires on pipeline library pieces even when it's present"),
    (0x690e_fa69, "Best-practices expected: VK_SUBOPTIMAL_KHR from vkQueuePresentKHR during \
                  resize; the presenter already recreates the swapchain on the next frame"),
    (0x1248_c6a4, "Best-practices noise: the shared layout's push-constant range is larger \
                  than what each draw pushes; shaders only read the bytes that were set"),
    ];

    // Validation layers report the message ID as an `i32`; the hex IDs above are its bits.
    let message_id = message_id_number.cast_unsigned();
    if let Some((_, reason)) = hidden_messages.iter().find(|(id, _)| *id == message_id) {
        vk_debug!("Suppressed validation message {:#010x}: {}", message_id, reason);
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

