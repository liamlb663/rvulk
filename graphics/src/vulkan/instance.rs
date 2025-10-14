use std::{ffi::{CStr, CString}, sync::Arc};

use ash::{vk, Entry};
use glfw::Glfw;

pub struct VkInstance {
    entry: Arc<Entry>,
    instance: ash::Instance,
    // If you plan to use debug utils, keep this ext loader around.
    #[allow(dead_code)]
    debug_utils_loader: Option<ash::extensions::ext::DebugUtils>,
    #[allow(dead_code)]
    debug_messenger: Option<vk::DebugUtilsMessengerEXT>,
}

impl VkInstance {
    /// Minimal instance creation:
    /// - pulls required extensions from GLFW (works even before creating a window)
    /// - optionally enables validation layers + debug utils (feature = "validation")
    pub fn new(app_name: &str, enable_validation: bool) -> anyhow::Result<Self> {
        // Load the Vulkan loader
        let entry = unsafe { Entry::linked() };
        let entry = Arc::new(entry);

        // ---- APP INFO ----
        let app_name_c = CString::new(app_name)?;
        let engine_name_c = CString::new("vulkan_ctx")?;
        let app_info = vk::ApplicationInfo::builder()
            .application_name(&app_name_c)
            .application_version(vk::make_api_version(0, 0, 1, 0))
            .engine_name(&engine_name_c)
            .engine_version(vk::make_api_version(0, 0, 1, 0))
            .api_version(vk::API_VERSION_1_3);

        // ---- INSTANCE EXTENSIONS (from GLFW) ----
        // You can get these without a window as long as the "vulkan" feature is enabled in glfw.
        let mut glfw = Glfw::init(glfw::FAIL_ON_ERRORS).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let required = glfw
            .get_required_instance_extensions()
            .ok_or_else(|| anyhow::anyhow!("GLFW did not return required Vulkan instance extensions"))?;

        // Convert to CStrings
        let mut ext_cstrings: Vec<CString> = required.iter().map(|s| CString::new(*s).unwrap()).collect();

        // Optional: add EXT_debug_utils when validation requested
        let mut enable_debug = false;
        #[cfg(feature = "validation")]
        {
            if enable_validation {
                ext_cstrings.push(CString::new(ash::extensions::ext::DebugUtils::name().to_bytes())?);
                enable_debug = true;
            }
        }

        let ext_ptrs: Vec<*const i8> = ext_cstrings.iter().map(|s| s.as_ptr()).collect();

        // ---- VALIDATION LAYERS ----
        let mut layer_cstrings: Vec<CString> = Vec::new();
        #[cfg(feature = "validation")]
        if enable_validation {
            layer_cstrings.push(CString::new("VK_LAYER_KHRONOS_validation")?);
        }
        let layer_ptrs: Vec<*const i8> = layer_cstrings.iter().map(|s| s.as_ptr()).collect();

        // ---- INSTANCE CREATE ----
        let create_info = vk::InstanceCreateInfo::builder()
            .application_info(&app_info)
            .enabled_extension_names(&ext_ptrs)
            .enabled_layer_names(&layer_ptrs);

        let instance = unsafe { entry.create_instance(&create_info, None)? };

        // ---- DEBUG UTILS (optional) ----
        let (debug_utils_loader, debug_messenger) = if enable_debug {
            let loader = ash::extensions::ext::DebugUtils::new(&entry, &instance);

            let messenger_ci = vk::DebugUtilsMessengerCreateInfoEXT::builder()
                .message_severity(
                    vk::DebugUtilsMessageSeverityFlagsEXT::WARNING |
                    vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                )
                .message_type(
                    vk::DebugUtilsMessageTypeFlagsEXT::GENERAL |
                    vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION |
                    vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE
                )
                .pfn_user_callback(Some(vulkan_debug_callback));

            let messenger = unsafe { loader.create_debug_utils_messenger(&messenger_ci, None)? };
            (Some(loader), Some(messenger))
        } else {
            (None, None)
        };

        Ok(Self {
            entry,
            instance,
            debug_utils_loader,
            debug_messenger,
        })
    }

    pub fn raw(&self) -> &ash::Instance {
        &self.instance
    }

    pub fn entry(&self) -> &Entry {
        &self.entry
    }
}

impl Drop for VkInstance {
    fn drop(&mut self) {
        unsafe {
            if let (Some(loader), Some(messenger)) = (&self.debug_utils_loader, self.debug_messenger) {
                loader.destroy_debug_utils_messenger(messenger, None);
            }
            self.instance.destroy_instance(None);
            // Entry doesn’t need explicit destruction.
        }
    }
}

#[cfg(feature = "validation")]
unsafe extern "system" fn vulkan_debug_callback(
    message_severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _message_types: vk::DebugUtilsMessageTypeFlagsEXT,
    p_callback_data: *const vk::DebugUtilsMessengerCallbackDataEXT,
    _p_user_data: *mut std::ffi::c_void,
) -> vk::Bool32 {
    let message = if !p_callback_data.is_null() && !(*p_callback_data).p_message.is_null() {
        CStr::from_ptr((*p_callback_data).p_message).to_string_lossy().to_string()
    } else {
        String::from("Unknown validation message")
    };

    // keep it simple; hook up `log` if you want fancier routing
    if message_severity >= vk::DebugUtilsMessageSeverityFlagsEXT::ERROR {
        eprintln!("[Vulkan][ERROR] {message}");
    } else {
        eprintln!("[Vulkan] {message}");
    }

    vk::FALSE
}

