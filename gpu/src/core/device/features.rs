use std::collections::HashSet;
use std::ffi::{CStr, CString};

use ash::vk;
use bitflags::bitflags;

use super::instance::Instance;

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Features: u64 {
        const DYNAMIC_RENDERING     = 1 << 0;
        const SYNCHRONIZATION_2     = 1 << 1;
        const MAINTENANCE_4         = 1 << 2;
        const TIMELINE_SEMAPHORES   = 1 << 3;
        const SWAPCHAIN             = 1 << 4;
        const PIPELINE_LIBRARY      = 1 << 5;
        const SHADER_OBJECT         = 1 << 6;
        const BUFFER_DEVICE_ADDRESS = 1 << 7;
        const SAMPLER_ANISOTROPY    = 1 << 8;

        const ACCELERATION_STRUCTURE = 1 << 61;
        const RAY_TRACING_PIPELINE = 1 << 62;
        const RAY_QUERY = 1 << 63;
    }
}

impl Features {
    #[must_use]
    pub fn mandatory() -> Self {
        Self::DYNAMIC_RENDERING | Self::SYNCHRONIZATION_2 | Self::TIMELINE_SEMAPHORES
    }

    #[must_use]
    pub fn with_mandatory(self) -> Self {
        let mut features = self | Self::mandatory();

        if features.intersects(Self::RAY_TRACING_PIPELINE | Self::RAY_QUERY) {
            features |= Self::ACCELERATION_STRUCTURE;
        }
        if features.contains(Self::ACCELERATION_STRUCTURE) {
            features |= Self::BUFFER_DEVICE_ADDRESS;
        }

        features
    }

    #[must_use]
    pub fn instance_extensions(&self) -> Vec<CString> {
        Vec::new()
    }

    #[must_use]
    pub fn min_api_version(&self) -> u32 {
        if self.intersects(Self::DYNAMIC_RENDERING | Self::SYNCHRONIZATION_2 | Self::MAINTENANCE_4) {
            vk::make_api_version(0, 1, 3, 0)
        } else if self.contains(Self::TIMELINE_SEMAPHORES) {
            vk::make_api_version(0, 1, 2, 0)
        } else {
            vk::make_api_version(0, 1, 0, 0)
        }
    }

    #[must_use]
    pub fn device_extensions(&self) -> Vec<CString> {
        let mut extensions = Vec::new();

        if self.contains(Self::SWAPCHAIN) {
            extensions.push(ash::khr::swapchain::NAME.into());
        }

        if self.contains(Self::ACCELERATION_STRUCTURE) {
            extensions.push(ash::khr::deferred_host_operations::NAME.into());
            extensions.push(ash::khr::acceleration_structure::NAME.into());
        }

        if self.contains(Self::RAY_TRACING_PIPELINE) {
            extensions.push(ash::khr::ray_tracing_pipeline::NAME.into());
        }

        if self.contains(Self::RAY_QUERY) {
            extensions.push(ash::khr::ray_query::NAME.into());
        }

        if self.contains(Self::SHADER_OBJECT) {
            extensions.push(ash::ext::shader_object::NAME.into());
            extensions.push(ash::ext::extended_dynamic_state3::NAME.into());
        }

        if self.contains(Self::PIPELINE_LIBRARY) {
            extensions.push(vk::KHR_PIPELINE_LIBRARY_NAME.into());
            extensions.push(vk::EXT_GRAPHICS_PIPELINE_LIBRARY_NAME.into());
        }

        extensions
    }

    #[must_use]
    pub fn supported_by(&self, instance: &Instance, dev: vk::PhysicalDevice) -> bool {
        let required = self.with_mandatory();

        // Check required extensions are present before querying features backed by them
        let required_extensions = required.device_extensions();
        if !required_extensions.is_empty() {
            // SAFETY: `dev` was enumerated from `instance`, which is alive.
            let available = unsafe {
                instance.vk.enumerate_device_extension_properties(dev).unwrap_or_default()
            };
            let available_names: HashSet<&CStr> = available
                .iter()
                // SAFETY: Vulkan guarantees `extension_name` is a NUL-terminated string inside
                // the fixed-size array.
                .map(|ext| unsafe { CStr::from_ptr(ext.extension_name.as_ptr()) })
                .collect();
            if !required_extensions.iter().all(|req| available_names.contains(req.as_c_str())) {
                return false;
            }
        }

        // Query device features via pNext chain
        let mut vulkan12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut vulkan13 = vk::PhysicalDeviceVulkan13Features::default();
        let mut acceleration_structure = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default();
        let mut ray_tracing_pipeline = vk::PhysicalDeviceRayTracingPipelineFeaturesKHR::default();
        let mut ray_query = vk::PhysicalDeviceRayQueryFeaturesKHR::default();
        let mut pipeline_library = vk::PhysicalDeviceGraphicsPipelineLibraryFeaturesEXT::default();
        let mut shader_object = vk::PhysicalDeviceShaderObjectFeaturesEXT::default();
        let mut extended_dynamic_state3 = vk::PhysicalDeviceExtendedDynamicState3FeaturesEXT::default();

        let mut features2 = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut vulkan12)
            .push_next(&mut vulkan13);

        let sampler_anisotropy = features2.features.sampler_anisotropy == vk::TRUE;

        if required.contains(Self::ACCELERATION_STRUCTURE) {
            features2 = features2.push_next(&mut acceleration_structure);
        }
        if required.contains(Self::RAY_TRACING_PIPELINE) {
            features2 = features2.push_next(&mut ray_tracing_pipeline);
        }
        if required.contains(Self::RAY_QUERY) {
            features2 = features2.push_next(&mut ray_query);
        }
        if required.contains(Self::PIPELINE_LIBRARY) {
            features2 = features2.push_next(&mut pipeline_library);
        }
        if required.contains(Self::SHADER_OBJECT) {
            features2 = features2
                .push_next(&mut shader_object)
                .push_next(&mut extended_dynamic_state3);
        }

        // SAFETY: `dev` was enumerated from `instance`, which is alive. `features2` and its
        // pNext chain outlive the call.
        unsafe { instance.vk.get_physical_device_features2(dev, &mut features2); }

        if required.contains(Self::TIMELINE_SEMAPHORES) && vulkan12.timeline_semaphore != vk::TRUE { return false; }
        if required.contains(Self::BUFFER_DEVICE_ADDRESS) && vulkan12.buffer_device_address != vk::TRUE { return false; }

        if required.contains(Self::DYNAMIC_RENDERING) && vulkan13.dynamic_rendering != vk::TRUE { return false; }
        if required.contains(Self::SYNCHRONIZATION_2) && vulkan13.synchronization2 != vk::TRUE { return false; }
        if required.contains(Self::MAINTENANCE_4) && vulkan13.maintenance4 != vk::TRUE { return false; }

        if required.contains(Self::ACCELERATION_STRUCTURE) && acceleration_structure.acceleration_structure != vk::TRUE { return false; }
        if required.contains(Self::RAY_TRACING_PIPELINE) && ray_tracing_pipeline.ray_tracing_pipeline != vk::TRUE { return false; }
        if required.contains(Self::RAY_QUERY) && ray_query.ray_query != vk::TRUE { return false; }
        if required.contains(Self::PIPELINE_LIBRARY) && pipeline_library.graphics_pipeline_library != vk::TRUE { return false; }

        if required.contains(Self::SHADER_OBJECT) {
            if shader_object.shader_object != vk::TRUE { return false; }
            if extended_dynamic_state3.extended_dynamic_state3_polygon_mode != vk::TRUE { return false; }
            if extended_dynamic_state3.extended_dynamic_state3_rasterization_samples != vk::TRUE { return false; }
            if extended_dynamic_state3.extended_dynamic_state3_sample_mask != vk::TRUE { return false; }
            if extended_dynamic_state3.extended_dynamic_state3_alpha_to_coverage_enable != vk::TRUE { return false; }
            if extended_dynamic_state3.extended_dynamic_state3_logic_op_enable != vk::TRUE { return false; }
            if extended_dynamic_state3.extended_dynamic_state3_color_blend_enable != vk::TRUE { return false; }
            if extended_dynamic_state3.extended_dynamic_state3_color_blend_equation != vk::TRUE { return false; }
            if extended_dynamic_state3.extended_dynamic_state3_color_write_mask != vk::TRUE { return false; }
        }

        if required.contains(Self::SAMPLER_ANISOTROPY) && !sampler_anisotropy { return false; }

        true
    }
}

impl Default for Features {
    fn default() -> Self { Self::mandatory() }
}

pub struct DeviceFeatures {
    pub(crate) vulkan12: vk::PhysicalDeviceVulkan12Features<'static>,
    pub(crate) vulkan13: vk::PhysicalDeviceVulkan13Features<'static>,
    pub(crate) acceleration_structure: vk::PhysicalDeviceAccelerationStructureFeaturesKHR<'static>,
    pub(crate) ray_tracing_pipeline: vk::PhysicalDeviceRayTracingPipelineFeaturesKHR<'static>,
    pub(crate) ray_query: vk::PhysicalDeviceRayQueryFeaturesKHR<'static>,
    pub(crate) pipeline_library: vk::PhysicalDeviceGraphicsPipelineLibraryFeaturesEXT<'static>,
    pub(crate) shader_object: vk::PhysicalDeviceShaderObjectFeaturesEXT<'static>,
    pub(crate) extended_dynamic_state3: vk::PhysicalDeviceExtendedDynamicState3FeaturesEXT<'static>,
    pub(crate) core: vk::PhysicalDeviceFeatures,
    flags: Features,
}

impl DeviceFeatures {
    #[must_use]
    pub fn new(features: Features) -> Self {
        let features = features.with_mandatory();

        let vulkan12 = vk::PhysicalDeviceVulkan12Features::default()
            .timeline_semaphore(features.contains(Features::TIMELINE_SEMAPHORES))
            .buffer_device_address(features.contains(Features::BUFFER_DEVICE_ADDRESS));

        let vulkan13 = vk::PhysicalDeviceVulkan13Features::default()
            .dynamic_rendering(features.contains(Features::DYNAMIC_RENDERING))
            .synchronization2(features.contains(Features::SYNCHRONIZATION_2))
            .maintenance4(features.contains(Features::MAINTENANCE_4));

        let acceleration_structure = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default()
            .acceleration_structure(features.contains(Features::ACCELERATION_STRUCTURE));

        let ray_tracing_pipeline = vk::PhysicalDeviceRayTracingPipelineFeaturesKHR::default()
            .ray_tracing_pipeline(features.contains(Features::RAY_TRACING_PIPELINE));

        let ray_query = vk::PhysicalDeviceRayQueryFeaturesKHR::default()
            .ray_query(features.contains(Features::RAY_QUERY));

        let pipeline_library = vk::PhysicalDeviceGraphicsPipelineLibraryFeaturesEXT::default()
            .graphics_pipeline_library(features.contains(Features::PIPELINE_LIBRARY));

        let shader_object = vk::PhysicalDeviceShaderObjectFeaturesEXT::default()
            .shader_object(features.contains(Features::SHADER_OBJECT));

        let needs_ext3 = features.contains(Features::SHADER_OBJECT);
        let extended_dynamic_state3 = vk::PhysicalDeviceExtendedDynamicState3FeaturesEXT::default()
            .extended_dynamic_state3_polygon_mode(needs_ext3)
            .extended_dynamic_state3_rasterization_samples(needs_ext3)
            .extended_dynamic_state3_sample_mask(needs_ext3)
            .extended_dynamic_state3_alpha_to_coverage_enable(needs_ext3)
            .extended_dynamic_state3_logic_op_enable(needs_ext3)
            .extended_dynamic_state3_color_blend_enable(needs_ext3)
            .extended_dynamic_state3_color_blend_equation(needs_ext3)
            .extended_dynamic_state3_color_write_mask(needs_ext3);

        let core = vk::PhysicalDeviceFeatures::default()
            .sampler_anisotropy(features.contains(Features::SAMPLER_ANISOTROPY));

        Self {
            vulkan12,
            vulkan13,
            acceleration_structure,
            ray_tracing_pipeline,
            ray_query,
            pipeline_library,
            shader_object,
            extended_dynamic_state3,
            core,
            flags: features,
        }
    }

    #[must_use]
    pub fn flags(&self) -> Features {
        self.flags
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mandatory_includes_required_features() {
        let mut mandatory = Features::mandatory();
        assert!(mandatory.contains(Features::DYNAMIC_RENDERING));
        assert!(mandatory.contains(Features::SYNCHRONIZATION_2));
        assert!(mandatory.contains(Features::TIMELINE_SEMAPHORES));
        mandatory.remove(Features::DYNAMIC_RENDERING | Features::SYNCHRONIZATION_2 | Features::TIMELINE_SEMAPHORES);
        assert!(mandatory.is_empty());
    }

    #[test]
    fn with_mandatory_adds_required() {
        let user = Features::empty();
        let combined = user.with_mandatory();
        assert!(combined.contains(Features::DYNAMIC_RENDERING));
        assert!(combined.contains(Features::SYNCHRONIZATION_2));
        assert!(combined.contains(Features::TIMELINE_SEMAPHORES));
    }

    #[test]
    fn ray_tracing_implies_acceleration_structure() {
        let rt = Features::RAY_TRACING_PIPELINE.with_mandatory();
        assert!(rt.contains(Features::ACCELERATION_STRUCTURE));

        let rq = Features::RAY_QUERY.with_mandatory();
        assert!(rq.contains(Features::ACCELERATION_STRUCTURE));
    }

    #[test]
    fn device_features_enables_vulkan13() {
        let features = DeviceFeatures::new(Features::mandatory());
        assert_eq!(features.vulkan13.dynamic_rendering, vk::TRUE);
        assert_eq!(features.vulkan13.synchronization2, vk::TRUE);
    }

    #[test]
    fn device_features_ray_tracing() {
        let features = DeviceFeatures::new(Features::RAY_TRACING_PIPELINE | Features::RAY_QUERY);
        assert_eq!(features.vulkan12.buffer_device_address, vk::TRUE);
        assert_eq!(features.acceleration_structure.acceleration_structure, vk::TRUE);
        assert_eq!(features.ray_tracing_pipeline.ray_tracing_pipeline, vk::TRUE);
        assert_eq!(features.ray_query.ray_query, vk::TRUE);
    }

    #[test]
    fn device_extensions_for_ray_tracing() {
        let features = Features::RAY_TRACING_PIPELINE.with_mandatory();
        let exts = features.device_extensions();

        let ext_names: Vec<_> = exts.iter().map(|c| c.to_str().unwrap()).collect();
        assert!(ext_names.contains(&"VK_KHR_deferred_host_operations"));
        assert!(ext_names.contains(&"VK_KHR_acceleration_structure"));
        assert!(ext_names.contains(&"VK_KHR_ray_tracing_pipeline"));
    }
}

