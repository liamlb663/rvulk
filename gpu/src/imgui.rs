use std::sync::{Arc, Mutex};

use gpu_allocator::{AllocationSizes, AllocatorDebugSettings};
use gpu_allocator::vulkan::{Allocator as GpuAllocator, AllocatorCreateDesc};
use imgui_rs_vulkan_renderer::{DynamicRendering, Options, Renderer, RendererError};
use smallvec::smallvec;

use crate::context::Context;
use crate::core::commands::pool::{CommandPool, CommandPoolCreateInfo};
use crate::core::commands::recording::Recording;
use crate::core::device::QueueType;
use crate::prelude::*;
use crate::window::Window;

const IMGUI_BLOCK_SIZE: u64 = 4 * 1024 * 1024;

pub struct Imgui {
    ctx:          imgui::Context,
    renderer:     Renderer,
    color_format: ImageFormat,
    gpu_ctx:      Arc<Context>,
}

impl Drop for Imgui {
    fn drop(&mut self) {
        self.gpu_ctx.device.wait_idle();
    }
}

impl Imgui {
    pub fn new(ctx: &Arc<Context>, color_format: ImageFormat, frames_in_flight: u32) -> Result<Self, RendererError> {
        let mut imgui_ctx = imgui::Context::create();
        imgui_ctx.set_ini_filename(None);
        imgui_ctx.set_log_filename(None);

        let queue    = ctx.device.queues.get_queue(QueueType::Graphics);
        let vk_queue = queue.vk;

        let upload_pool = CommandPool::new(ctx, CommandPoolCreateInfo { queue, transient: true })
            .map_err(|e| RendererError::Init(format!("imgui upload pool: {e}")))?;

        let allocator = GpuAllocator::new(&AllocatorCreateDesc {
            instance:              ctx.instance.vk.clone(),
            device:                ctx.device.vk.clone(),
            physical_device:       ctx.device.physical,
            debug_settings:        AllocatorDebugSettings::default(),
            buffer_device_address: false,
            allocation_sizes:      AllocationSizes::new(IMGUI_BLOCK_SIZE, IMGUI_BLOCK_SIZE),
        })
        .map_err(|e| RendererError::Init(format!("imgui allocator: {e}")))?;

        let renderer = Renderer::with_gpu_allocator(
            Arc::new(Mutex::new(allocator)),
            ctx.device.vk.clone(),
            vk_queue,
            upload_pool.vk,
            DynamicRendering { color_attachment_format: color_format.into(), depth_attachment_format: None },
            &mut imgui_ctx,
            Some(Options { in_flight_frames: frames_in_flight as usize, ..Default::default() }),
        )?;

        Ok(Self { ctx: imgui_ctx, renderer, color_format, gpu_ctx: Arc::clone(ctx) })
    }

    pub fn start(&mut self, window: &Window, delta_time: f32) -> &mut imgui::Ui {
        let io = self.ctx.io_mut();
        let [w, h] = window.get_framebuffer_size();
        io.display_size = [w as f32, h as f32];
        io.delta_time   = delta_time.max(f32::EPSILON);

        let input = window.input();
        let [cx, cy] = input.cursor_pos();
        io.mouse_pos  = [cx as f32, cy as f32];
        io.mouse_down = [
            input.mouse_held(MouseButton::Button1),
            input.mouse_held(MouseButton::Button2),
            input.mouse_held(MouseButton::Button3),
            input.mouse_held(MouseButton::Button4),
            input.mouse_held(MouseButton::Button5),
        ];
        let [sx, sy] = input.scroll_delta();
        io.mouse_wheel   = sy as f32;
        io.mouse_wheel_h = sx as f32;

        io.add_key_event(imgui::Key::ModCtrl,  input.any_key_held(&[Key::LeftCtrl, Key::RightCtrl]));
        io.add_key_event(imgui::Key::ModShift, input.any_key_held(&[Key::LeftShift, Key::RightShift]));
        io.add_key_event(imgui::Key::ModAlt,   input.any_key_held(&[Key::LeftAlt, Key::RightAlt]));
        io.add_key_event(imgui::Key::ModSuper, input.any_key_held(&[Key::LeftSuper, Key::RightSuper]));

        for key in input.keys_pressed() {
            if let Ok(key) = key.try_into() {
                io.add_key_event(key, true);
            }
        }
        for key in input.keys_released().filter(|&k| !input.key_held(k)) {
            if let Ok(key) = key.try_into() {
                io.add_key_event(key, false);
            }
        }

        for &c in window.chars_typed() {
            io.add_input_character(c);
        }

        self.ctx.new_frame()
    }

    #[must_use]
    pub fn ui_owns_keyboard(&self) -> bool { self.ctx.io().want_capture_keyboard }

    #[must_use]
    pub fn text_box_focused(&self) -> bool { self.ctx.io().want_text_input }

    pub fn discard_frame(&mut self) {
        let _ = self.ctx.render();
    }

    pub fn render(
        &mut self,
        rec:    &mut Recording,
        image:  ImageHandle,
        view:   ImageViewHandle,
        extent: [u32; 2],
    ) -> Result<(), RendererError> {
        let draw_data = self.ctx.render();
        let map_err   = |e| RendererError::Init(format!("{e}"));

        rec.pipeline_barrier(&[ImageBarrier {
            image,
            aspect:      Aspect::Color,
            old_layout:  ImageLayout::Present,
            new_layout:  ImageLayout::Attachment,
            src_stage:   PipelineStages::COLOR_ATTACHMENT_OUTPUT,
            src_access:  AccessFlags::NONE,
            dst_stage:   PipelineStages::COLOR_ATTACHMENT_OUTPUT,
            dst_access:  AccessFlags::COLOR_ATTACHMENT_READ | AccessFlags::COLOR_ATTACHMENT_WRITE,
            base_mip: 0, mip_count: 1, base_layer: 0, layer_count: 1,
        }]).map_err(map_err)?;

        {
            let render_area    = RenderArea::from_extent(extent);
            let render_config  = RenderConfig::empty(RenderParams::single_layer(render_area))
                .with_color(ColorAttachmentConfig::default(self.color_format, LoadOp::Preserve));
            let render_targets = RenderTargets::colors_only(
                render_config,
                smallvec![ColorTargetBinding::from_view(view, ImageLayout::Attachment)],
            );

            let raw_cmd = rec.vk;
            let _rp = rec.begin_rendering(&render_targets).map_err(map_err)?;
            self.renderer.cmd_draw(raw_cmd, draw_data)?;
        }

        rec.pipeline_barrier(&[ImageBarrier {
            image,
            aspect:      Aspect::Color,
            old_layout:  ImageLayout::Attachment,
            new_layout:  ImageLayout::Present,
            src_stage:   PipelineStages::COLOR_ATTACHMENT_OUTPUT,
            src_access:  AccessFlags::COLOR_ATTACHMENT_WRITE,
            dst_stage:   PipelineStages::COLOR_ATTACHMENT_OUTPUT,
            dst_access:  AccessFlags::NONE,
            base_mip: 0, mip_count: 1, base_layer: 0, layer_count: 1,
        }]).map_err(map_err)?;

        Ok(())
    }
}
