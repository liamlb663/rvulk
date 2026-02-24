use std::{sync::Arc, thread::sleep, time::Duration};

use graphics::types::*;
use smallvec::smallvec;
use tracing_subscriber::{fmt, EnvFilter};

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
) -> (Option<graphics::window::Window>, Arc<graphics::context::Context>) {
    let window = graphics::window::Window::new(window_cfg).unwrap();

    let mut context_cfg = context_cfg.clone();
    context_cfg.features |= graphics::vulkan::features::Features::SWAPCHAIN;

    let ctx = Arc::new(graphics::context::Context::new(Some(&window), context_cfg).unwrap());

    (Some(window), ctx)
}

fn headless_init(
    context_cfg: &graphics::context::ContextCreateInfo,
) -> (Option<graphics::window::Window>, Arc<graphics::context::Context>) {
    let ctx = Arc::new(graphics::context::Context::new(None, context_cfg.clone()).unwrap());

    (None, ctx)
}

fn run(window: Option<graphics::window::Window>, ctx: Arc<graphics::context::Context>) -> anyhow::Result<()> {
    let width = 800u32;
    let height = 600u32;

    let mut swapchain = if window.is_some() {
        let sc_cfg = graphics::presenters::screen_presenter::ScreenPresenterCreateInfo {
            sharing_mode: SwapchainSharingMode::Concurrent,
            color_mode: SwapchainColorMode::Sdr8,
            desired_image_count: None,
            extent: [width, height],
            present_mode: SwapchainPresentMode::Mailbox,
            image_usage: ImageUsage::COLOR_TARGET | ImageUsage::COPY_DST,
        };

        Some(graphics::presenters::screen_presenter::ScreenPresenter::new(Arc::clone(&ctx), sc_cfg)?)
    } else {
        None
    };

    // Create render target image
    let rt_image_cfg = ImageDescription {
        name: Some("render target".into()),
        image_type: ImageType::new(ImageDimension::D2, 1),
        extent: [width, height, 1],
        mip_levels: 1,
        samples: SampleCount::X1,
        format: ImageFormat::R8G8B8A8Srgb,
        tiling: ImageTiling::Optimal,
        initial_layout: ImageLayout::Undefined,
        image_usage: ImageUsage::COLOR_TARGET | ImageUsage::COPY_SRC,
        memory_usage: MemoryUsage::GpuOnly,
        memory_flags: MemoryFlags::NONE,
    };

    let rt_image = graphics::vulkan::image::Image::new(&ctx, &rt_image_cfg)?;

    // Create render target image view
    let view_cfg = graphics::vulkan::image_view::ImageViewCreateInfo {
        name_override: None,
        image_type_override: None,
        base_mip: 0,
        mip_count: None,
        base_layer: 0,
        layer_count: None,
    };

    let rt_view = graphics::vulkan::image_view::ImageView::new(rt_image.clone(), &ctx, &view_cfg)?;

    // Build the render config
    let render_area = RenderArea::from_xywh(0, 0, width, height);

    let render_config = RenderConfig::empty(RenderParams::single_layer(render_area))
        .with_color(ColorAttachmentConfig::clear_store(
            ImageFormat::R8G8B8A8Srgb,
            SampleCount::X1,
            None,
        ));

    // Bind the image view as the color target
    // Cornflower blue: rgb(100, 149, 237)
    let color_binding = ColorTargetBinding::from_view(rt_view.clone(), ImageLayout::Attachment)
        .with_clear(ClearColor::ColorFloat([0.3922, 0.5843, 0.9294, 1.0]));

    let render_targets = RenderTargets::colors_only(render_config, smallvec![color_binding]);

    // Record command buffer
    let command_info = graphics::vulkan::commands::pool::CommandPoolCreateInfo {
        queue: ctx.device.queues.get_queue(QueueType::Graphics),
        transient: true,
    };

    let mut command_pool = graphics::vulkan::commands::pool::CommandPool::new(&ctx, command_info)?;
    command_pool.allocate_primary_buffers(1)?;

    let mut bufs = command_pool.buffers_mut();
    let buf = bufs.get(0);
    let mut recording = buf.begin()?;

    // Transition image: Undefined -> Attachment
    recording.pipeline_barrier(&ctx, &[
        ImageBarrier::new(rt_image.clone(), Aspect::Color)
            .with_layouts(ImageLayout::Undefined, ImageLayout::Attachment)
            .with_src(PipelineStages::TOP_OF_PIPE, AccessFlags::NONE)
            .with_dst(PipelineStages::COLOR_ATTACHMENT_OUTPUT, AccessFlags::COLOR_ATTACHMENT_WRITE),
    ])?;

    // Begin rendering - clears the image with cornflower blue
    {
        let _pass = recording.begin_rendering(&ctx, &render_targets)?;
    }
    // RenderPass dropped here -> cmd_end_rendering

    // Transition image: Attachment -> CopySrc (for blitting to swapchain)
    recording.pipeline_barrier(&ctx, &[
        ImageBarrier::new(rt_image.clone(), Aspect::Color)
            .with_layouts(ImageLayout::Attachment, ImageLayout::CopySrc)
            .with_src(PipelineStages::COLOR_ATTACHMENT_OUTPUT, AccessFlags::COLOR_ATTACHMENT_WRITE)
            .with_dst(PipelineStages::TRANSFER, AccessFlags::TRANSFER_READ),
    ])?;

    if let Some(ref mut swapchain) = swapchain {
        use graphics::types::Presenter;

        let image_available = graphics::vulkan::semaphore::BinarySemaphore::new(Arc::clone(&ctx), Some("Image Available"))?;
        let render_finished = graphics::vulkan::semaphore::BinarySemaphore::new(Arc::clone(&ctx), Some("Render Finished"))?;
        let render_fence = graphics::vulkan::fence::Fence::new(&ctx)?
            .with_name("Render Fence");

        render_fence.wait(u64::MAX)?;
        render_fence.reset()?;
        let acquired = swapchain.acquire_image(u64::MAX, graphics::presenters::screen_presenter::ScreenPresentAcquireSync::Binary(&image_available))?;

        // Transition swapchain image: Undefined -> CopyDst
        recording.pipeline_barrier(&ctx, &[
            ImageBarrier::new(acquired.image, Aspect::Color)
                .with_layouts(ImageLayout::Undefined, ImageLayout::CopyDst)
                .with_src(PipelineStages::TOP_OF_PIPE, AccessFlags::NONE)
                .with_dst(PipelineStages::TRANSFER, AccessFlags::TRANSFER_WRITE),
        ])?;

        // Blit RT image -> swapchain image
        let region = BlitRegion::color(
            [width, height],
            swapchain.desc.extent,
        );

        recording.blit_image(
            &ctx,
            &rt_image,
            ImageLayout::CopySrc,
            &acquired.image,
            ImageLayout::CopyDst,
            &[region],
            BlitFilter::Linear,
        )?;

        // Transition swapchain image: CopyDst -> Present
        recording.pipeline_barrier(&ctx, &[
            ImageBarrier::new(acquired.image, Aspect::Color)
                .with_layouts(ImageLayout::CopyDst, ImageLayout::Present)
                .with_src(PipelineStages::TRANSFER, AccessFlags::TRANSFER_WRITE)
                .with_dst(PipelineStages::BOTTOM_OF_PIPE, AccessFlags::NONE),
        ])?;

        let buf = recording.end()?;

        // Submit: wait on image_available, signal render_finished
        let queue = ctx.device.queues.graphics.as_ref().unwrap();
        let submit_info = graphics::vulkan::commands::submit::SubmitInfo {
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
        swapchain.present(acquired, &render_finished)?;

        render_fence.wait(u64::MAX)?;
        sleep(Duration::from_millis(500));

        println!("Rendered and presented {}x{} cornflower blue to swapchain", width, height);
    } else {
        // Headless: just finish and wait
        let buf = recording.end()?;

        let exec_over = graphics::vulkan::semaphore::TimelineSemaphore::new(0, &ctx, Some("Exec over semapore"))?;
        let signal = SignalSemaphore::Timeline(&exec_over, 1, PipelineStages::COLOR_ATTACHMENT_OUTPUT);

        let queue = ctx.device.queues.graphics.as_ref().unwrap();
        let submit_info = graphics::vulkan::commands::submit::SubmitInfo {
            wait_semaphores: &[],
            command_buffers: &[&buf],
            signal_semaphores: &[signal],
        };
        queue.submit(&ctx.device, &[submit_info], None)?;

        exec_over.wait(1, u64::MAX)?;

        println!("Rendered {}x{} cornflower blue (headless)", width, height);
    }

    drop(swapchain);

    // Cleanup
    ctx.resources.image_views.destroy(rt_view, 0)?;
    ctx.resources.images.destroy(rt_image, 0)?;
    ctx.resources.free_ready(1);

    Ok(())
}

fn main() -> anyhow::Result<()> {
    init_tracing();

    let window_cfg = graphics::window::WindowCreateInfo {
        size: (800, 600),
        title: "Cornflower Blue Clear".to_owned(),
    };

    let context_cfg = graphics::context::ContextCreateInfo {
        features: graphics::vulkan::features::Features::mandatory()
    };

    {
        println!("Windowed Mode:");
        let (window, ctx) = windowed_init(&window_cfg, &context_cfg);
        run(window, ctx)?;
    }

    {
        println!("\nHeadless Mode:");
        let (window, ctx) = headless_init(&context_cfg);
        run(window, ctx)?;
    }

    Ok(())
}
