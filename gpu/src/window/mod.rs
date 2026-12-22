use std::ffi::{CStr, CString, NulError};
use ash::vk;
use raw_window_handle::HasDisplayHandle;

pub mod input;
use input::InputState;

pub struct WindowCreateInfo {
    pub title: String,
    pub size: [u32; 2],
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
    #[error("Failed to get window handles: {0}")]
    WindowHandleError(raw_window_handle::HandleError),
    #[error("Failed to get required extensions: {0}")]
    ExtensionError(vk::Result),
}

pub struct Window {
    pub(crate) glfw: glfw::Glfw,
    pub(crate) pwindow: glfw::PWindow,
    pub(crate) events: glfw::GlfwReceiver<(f64, glfw::WindowEvent)>,

    logical_size: [u32; 2],
    framebuffer_size: [u32; 2],
    input_state: InputState,
    char_buffer: Vec<char>,
}

impl Window {
    pub fn new(cfg: &WindowCreateInfo) -> Result<Self, WindowCreateError> {
        let mut glfw = glfw::init(glfw::fail_on_errors).map_err(WindowCreateError::GlfwInitFail)?;
        glfw.window_hint(glfw::WindowHint::ClientApi(glfw::ClientApiHint::NoApi));
        glfw.window_hint(glfw::WindowHint::Resizable(true));

        let (mut window, events) = glfw
            .create_window(cfg.size[0], cfg.size[1], &cfg.title, glfw::WindowMode::Windowed)
            .ok_or(WindowCreateError::GlfwCreateError)?;

        window.set_key_polling(true);
        window.set_size_polling(true);
        window.set_framebuffer_size_polling(true);
        window.set_char_polling(true);
        window.set_cursor_pos_polling(true);
        window.set_mouse_button_polling(true);
        window.set_scroll_polling(true);

        let (w, h) = window.get_size();
        let logical_size = size_from_glfw(w, h);
        let (fb_w, fb_h) = window.get_framebuffer_size();
        let framebuffer_size = size_from_glfw(fb_w, fb_h);

        let input_state = InputState::new(window.get_cursor_pos());

        Ok(Self {
            glfw,
            pwindow: window,
            events,
            logical_size,
            framebuffer_size,
            input_state,
            char_buffer: Vec::new(),
        })
    }

    #[inline]
    fn required_extensions_cstrs(&self) -> Result<&[*const i8], WindowQueryError> {
        let display = self.pwindow
            .display_handle()
            .map_err(WindowQueryError::WindowHandleError)?
            .as_raw();

        ash_window::enumerate_required_extensions(display)
            .map_err(WindowQueryError::ExtensionError)
    }

    pub(crate) fn get_required_extensions(&self) -> Result<Vec<CString>, WindowQueryError> {
        let exts = self.required_extensions_cstrs()?;

        // SAFETY: `ash_window` returns pointers to static, NUL-terminated extension names.
        let v = unsafe {
            exts
                .iter()
                .map(|&p| CStr::from_ptr(p).to_owned())
                .collect()
        };

        Ok(v)
    }

    pub fn poll_events(&mut self) {
        self.input_state.begin_frame();
        self.char_buffer.clear();
        self.glfw.poll_events();
        for (_, event) in glfw::flush_messages(&self.events) {
            match event {
                glfw::WindowEvent::Size(w, h) => {
                    self.logical_size = size_from_glfw(w, h);
                }
                glfw::WindowEvent::FramebufferSize(w, h) => {
                    self.framebuffer_size = size_from_glfw(w, h);
                }
                glfw::WindowEvent::Key(key, _scancode, action, _mods) => {
                    self.input_state.handle_key(key.into(), action.into());
                }
                glfw::WindowEvent::MouseButton(btn, action, _mods) => {
                    self.input_state.handle_mouse_button(btn.into(), action.into());
                }
                glfw::WindowEvent::CursorPos(x, y) => {
                    self.input_state.handle_cursor_move(x, y);
                }
                glfw::WindowEvent::Scroll(x, y) => {
                    self.input_state.handle_scroll(x, y);
                }
                glfw::WindowEvent::Char(c) => {
                    self.char_buffer.push(c);
                }
                _ => {}
            }
        }
    }

    #[must_use]
    pub fn chars_typed(&self) -> &[char] { &self.char_buffer }

    pub fn set_cursor_captured(&mut self, captured: bool) {
        let mode = if captured { glfw::CursorMode::Disabled } else { glfw::CursorMode::Normal };
        self.pwindow.set_cursor_mode(mode);
    }

    #[must_use]
    pub fn should_close(&self) -> bool { self.pwindow.should_close() }
    pub fn close(&mut self) { self.pwindow.set_should_close(true) }

    #[must_use]
    pub fn get_logical_size(&self) -> [u32; 2] { self.logical_size }
    #[must_use]
    pub fn get_framebuffer_size(&self) -> [u32; 2] { self.framebuffer_size }
    #[must_use]
    pub fn input(&self) -> &InputState { &self.input_state }
}

impl Drop for Window {
    fn drop(&mut self) {
    }
}

/// GLFW reports sizes as `i32`; a negative size isn't meaningful, so clamp it to 0.
fn size_from_glfw(w: i32, h: i32) -> [u32; 2] {
    [u32::try_from(w).unwrap_or(0), u32::try_from(h).unwrap_or(0)]
}

