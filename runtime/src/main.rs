use std::{sync::Arc, thread::sleep, time::Duration};

use graphics::prelude::*;
use tracing_subscriber::{fmt, EnvFilter};

use graphics::core::pipelines::cache::PipelineCache;
use graphics::core::pipelines::shaders::compile::{Compiler, GlslCompiler, ShaderCompiler};
use graphics::core::pipelines::shaders::source::ShaderSource;
use graphics::core::pipelines::shaders::binary::ShaderBinary;
use graphics::core::pipelines::layout::{PipelineLayout, PipelineLayoutBuilder};
use graphics::core::pipelines::raster::{GraphicsPipeline, GraphicsPipelineBuilder};
use graphics::core::pipelines::shader_object::{ShaderObject, ShaderObjectSet};

use crate::gfx_test::GfxTest;

mod gfx_test;
mod tests;

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "warn,gfx=trace,vulkan=trace".into());

    fmt()
        .with_env_filter(filter)
        .with_target(true)
        .compact()
        .init();
}

fn windowed_init(
    window_cfg: &graphics::window::WindowCreateInfo,
    context_cfg: &graphics::context::ContextCreateInfo,
) -> (Option<graphics::window::Window>, Box<dyn graphics::prelude::Presenter>, Arc<graphics::context::Context>) {
    let window = graphics::window::Window::new(window_cfg).unwrap();

    let mut context_cfg = context_cfg.clone();
    context_cfg.features |= graphics::core::device::features::Features::SWAPCHAIN;

    let ctx = Arc::new(graphics::context::Context::new(Some(&window), context_cfg).unwrap());

    let cfg = graphics::presenters::screen_presenter::ScreenPresenterCreateInfo {
        sharing_mode: PresenterSharingMode::Concurrent,
        color_mode: PresenterColorMode::Sdr8,
        desired_image_count: None,
        extent: window_cfg.size,
        present_mode: SwapchainPresentMode::Mailbox,
        image_usage: ImageUsage::COLOR_TARGET | ImageUsage::COPY_DST,
    };

    let swapchain = Box::new(
        graphics::presenters::screen_presenter::ScreenPresenter::new(Arc::clone(&ctx), cfg).unwrap()
    );

    (Some(window), swapchain, ctx)
}

fn headless_init(
    size: [u32; 2],
    context_cfg: &graphics::context::ContextCreateInfo,
) -> (Option<graphics::window::Window>, Box<dyn graphics::prelude::Presenter>, Arc<graphics::context::Context>) {
    let ctx = Arc::new(graphics::context::Context::new(None, context_cfg.clone()).unwrap());

    let cfg = graphics::presenters::file_presenter::FilePresenterCreateInfo {
        extent: size,
        color_mode: PresenterColorMode::Sdr8,
        image_usage: ImageUsage::COLOR_TARGET | ImageUsage::COPY_DST | ImageUsage::COPY_SRC,
        image_count: 3,
    };

    let file_presenter = Box::new(
        graphics::presenters::file_presenter::FilePresenter::new(Arc::clone(&ctx), &cfg).unwrap()
    );

    (None, file_presenter, ctx)
}

fn run(
    size: [u32; 2],
    _window: Option<graphics::window::Window>,
    mut presenter: Box<dyn graphics::prelude::Presenter>,
    ctx: Arc<graphics::context::Context>,
) -> anyhow::Result<()> {
    // Command buffer
    let command_info = graphics::core::commands::pool::CommandPoolCreateInfo {
        queue: ctx.device.queues.get_queue(QueueType::Graphics),
        transient: true,
    };

    let mut command_pool = graphics::core::commands::pool::CommandPool::new(&ctx, command_info)?;
    command_pool.allocate_primary_buffers(1)?;

    let mut bufs = command_pool.buffers_mut();
    let buf = bufs.get(0);
    let mut recording = buf.begin()?;

    // Sync Structs
    let image_available = graphics::core::sync::semaphore::BinarySemaphore::new(Arc::clone(&ctx), Some("Image Available"))?;
    let render_finished = graphics::core::sync::semaphore::BinarySemaphore::new(Arc::clone(&ctx), Some("Render Finished"))?;
    let render_fence = graphics::core::sync::fence::Fence::new(&ctx)?
        .with_name("Render Fence");

    render_fence.wait(u64::MAX)?;
    render_fence.reset()?;

    let sync = AcquireSync::Binary(&image_available);
    let acquired = presenter.acquire_image(u64::MAX, &sync)?;

    let mut test = tests::cornflower_blue::CornflowerBlue {};

    test.render(&ctx, &mut recording, &acquired)?;

    let buf = recording.end()?;

    // Submit: wait on image_available, signal render_finished
    let queue = ctx.device.queues.graphics.as_ref().unwrap();
    let submit_info = graphics::core::commands::submit::SubmitInfo {
        wait_semaphores: &[
            WaitSemaphore::Binary(&image_available, PipelineStages::TRANSFER),
        ],
        command_buffers: &[&buf],
        signal_semaphores: &[
            SignalSemaphore::Binary(&render_finished, PipelineStages::TRANSFER),
        ],
    };
    queue.submit(&ctx.device, &[submit_info], Some(&render_fence))?;

    // Present: waits on render_finished
    presenter.present(acquired, &render_finished)?;

    render_fence.wait(u64::MAX)?;
    sleep(Duration::from_millis(500));
    ctx.device.wait_idle();

    println!("Rendered and presented {}x{} cornflower blue to swapchain", size[0], size[1]);

    drop(presenter);

    // Cleanup
    ctx.resources.free_ready(1);

    Ok(())
}

fn main() -> anyhow::Result<()> {
    init_tracing();

    let size = [800, 600];

    let window_cfg = graphics::window::WindowCreateInfo {
        size,
        title: "Cornflower Blue Clear".to_owned(),
    };

    let context_cfg = graphics::context::ContextCreateInfo {
        features: graphics::core::device::features::Features::mandatory()
            | graphics::core::device::features::Features::SHADER_OBJECT
    };

    {
        println!("Windowed Mode:");
        let (window, presenter, ctx) = windowed_init(&window_cfg, &context_cfg);
        run(size, window, presenter, ctx)?;
    }

    {
        println!("\nHeadless Mode:");
        let (window, presenter, ctx) = headless_init(size, &context_cfg);
        run(size, window, presenter, ctx)?;
    }

    Ok(())
}
