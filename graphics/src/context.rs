use std::sync::Arc;

use glfw::ffi::VkInstance;

pub struct Context {
    // Core Vulkan objects we actually have
    pub instance: Arc<VkInstance>,

    // Stubs for your future sub-abstractions. Fill these in later.
    // For now, they’re Options so the type compiles without implementation.
    pub device: Option<Arc<()>>,          // TODO: replace with your Device type
    pub allocator: Option<Arc<()>>,       // TODO: replace with your Allocator type (e.g., gpu-alloc/vma)
    pub queue_manager: Option<Arc<()>>,   // TODO: replace with your QueueManager type
}

impl Context {
    /// Create a new Context with just an Instance.
    /// Add params as you grow (e.g., required extensions/layers, headless toggle, etc).
    pub fn new(app_name: &str, enable_validation: bool) -> anyhow::Result<Self> {
        let instance = Arc::new(VkInstance::new(app_name, enable_validation)?);

        Ok(Self {
            instance,
            device: None,
            allocator: None,
            queue_manager: None,
        })
    }

    /// Example convenience getter for raw ash instance handle.
    pub fn raw_instance(&self) -> &ash::Instance {
        self.instance.raw()
    }

    /// In the future: kick off device selection/creation here and wire sub-abstractions.
    pub fn init_device_layer(&mut self) -> anyhow::Result<()> {
        // TODO: pick physical device, create logical device, discover queues
        // self.device = Some(Arc::new(Device::create(...)?));
        // self.queue_manager = Some(Arc::new(QueueManager::from_device(...)));
        Ok(())
    }

    /// In the future: create allocator (VMA/gpu-alloc) with device + instance.
    pub fn init_allocator(&mut self) -> anyhow::Result<()> {
        // TODO: self.allocator = Some(Arc::new(Allocator::new(...)?));
        Ok(())
    }
}

