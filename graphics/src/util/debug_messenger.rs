use std::ffi::CStr;

use ash::vk;

use crate::util::logging::*;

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

