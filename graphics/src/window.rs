use std::ffi::{CString, NulError};

pub struct WindowCreateInfo {
    pub title: String,
    pub size: (u32, u32),
}

#[derive(Debug, thiserror::Error)]
pub enum WindowCreateError {
    #[error("Failed to init glfw: {0}")]
    GlfwInitFail(glfw::InitError),
    #[error("Failed to create glfw window")]
    GlfwCreateError,
}

#[derive(Debug, thiserror::Error)]
pub enum WindowQueryError {
    #[error("Vulkan not supported on this system (GLFW returned no required instance extensions)")]
    VulkanNotSupported,
    #[error("Bad extension name (interior NUL): {0}")]
    BadExtensionName(NulError),
}

pub struct Window {
    pub(crate) glfw: glfw::Glfw,
    pub(crate) pwindow: glfw::PWindow,
    pub(crate) events: glfw::GlfwReceiver<(f64, glfw::WindowEvent)>,

    logical_size: (u32, u32),
    framebuffer_size: (i32, i32),
}

impl Window {
    pub fn new(cfg: &WindowCreateInfo) -> Result<Self, WindowCreateError> {
        let mut glfw = glfw::init(glfw::fail_on_errors).map_err(|e| WindowCreateError::GlfwInitFail(e))?;
        glfw.window_hint(glfw::WindowHint::ClientApi(glfw::ClientApiHint::NoApi));
        glfw.window_hint(glfw::WindowHint::Resizable(true));

        let (mut window, events) = glfw
            .create_window(cfg.size.0, cfg.size.1, &cfg.title, glfw::WindowMode::Windowed)
            .ok_or(WindowCreateError::GlfwCreateError)?;

        window.set_key_polling(true);
        window.set_framebuffer_size_polling(true);

        let framebuffer_size = window.get_framebuffer_size();

        Ok(Self {
            glfw: glfw,
            pwindow: window,
            events: events,
            logical_size: cfg.size,
            framebuffer_size: framebuffer_size,
        })
    }

    pub(crate) fn _get_required_extensions(&self) -> Result<Vec<CString>, WindowQueryError> {
        let exts = self.glfw
            .get_required_instance_extensions()
            .ok_or(WindowQueryError::VulkanNotSupported)?;

        exts
            .into_iter()
            .map(|s| CString::new(s))
            .collect::<Result<Vec<_>, NulError>>()
            .map_err(|e| WindowQueryError::BadExtensionName(e))
    }

    pub fn poll_events(&mut self) {
        self.glfw.poll_events();
        for (_, event) in glfw::flush_messages(&self.events) {
            match event {
                glfw::WindowEvent::Size(w, h) => {
                    self.logical_size = (w as u32, h as u32);
                }
                glfw::WindowEvent::FramebufferSize(w, h) => {
                    self.framebuffer_size = (w, h);
                }
                _ => {}
            }
        }
    }

    pub fn get_should_close(&self) -> bool { self.pwindow.should_close() }
    pub fn set_should_close(&mut self, new_state: bool) { self.pwindow.set_should_close(new_state) }

    pub(crate) fn _get_logical_size(&self) -> (u32, u32) { self.logical_size }
    pub(crate) fn _get_framebuffer_size(&self) -> (i32, i32) { self.framebuffer_size }
}

impl Drop for Window {
    fn drop(&mut self) {
    }
}

