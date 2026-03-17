use std::{sync::Arc, thread::sleep, time::Duration};

use graphics::prelude::*;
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

fn test_shader_compiler() {
    use graphics::core::pipelines::shaders::compile::{Compiler, GlslCompiler, ShaderCompiler};
    use graphics::core::pipelines::shaders::source::ShaderSource;
    use graphics::prelude::{ShaderStage, ShaderLanguage};

    let glsl_vert = r#"
        #version 450
        void main() { gl_Position = vec4(0.0, 0.0, 0.0, 1.0); }
    "#;

    // Test GlslCompiler directly
    let compiler = GlslCompiler::new();
    let source = ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl)
        .code(glsl_vert);
    compiler.compile(&source).expect("GlslCompiler: GLSL vertex compile failed");

    // Test ShaderCompiler routing
    let compiler = ShaderCompiler::new();
    compiler.compile(&source).expect("ShaderCompiler: GLSL vertex compile failed");
}

fn run(
    size: [u32; 2],
    _window: Option<graphics::window::Window>,
    mut presenter: Box<dyn graphics::prelude::Presenter>,
    ctx: Arc<graphics::context::Context>,
) -> anyhow::Result<()> {
    test_shader_compiler();

    // Create render target image
    let rt_image_cfg = ImageDescription {
        name: Some("render target".into()),
        image_type: ImageType::new(ImageDimension::D2, 1),
        extent: [size[0], size[1], 1],
        mip_levels: 1,
        samples: SampleCount::X1,
        format: ImageFormat::R8G8B8A8Srgb,
        tiling: ImageTiling::Optimal,
        initial_layout: ImageLayout::Undefined,
        image_usage: ImageUsage::COLOR_TARGET | ImageUsage::COPY_SRC,
        memory_usage: MemoryUsage::GpuOnly,
        memory_flags: MemoryFlags::NONE,
    };

    let rt_image = graphics::core::resources::image::Image::new(&ctx, &rt_image_cfg)?;

    // Create render target image view
    let view_cfg = graphics::core::resources::image_view::ImageViewCreateInfo {
        name_override: None,
        image_type_override: None,
        base_mip: 0,
        mip_count: None,
        base_layer: 0,
        layer_count: None,
    };

    let rt_view = graphics::core::resources::image_view::ImageView::new(rt_image, &ctx, &view_cfg)?;

    // Build the render config
    let render_area = RenderArea::from_xywh(0, 0, size[0], size[1]);

    let render_config = RenderConfig::empty(RenderParams::single_layer(render_area))
        .with_color(ColorAttachmentConfig::clear_store(
            ImageFormat::R8G8B8A8Srgb,
            SampleCount::X1,
            None,
        ));

    // Bind the image view as the color target
    // Cornflower blue: rgb(100, 149, 237)
    let color_binding = ColorTargetBinding::from_view(rt_view, ImageLayout::Attachment)
        .with_clear(ClearColor::ColorFloat([0.3922, 0.5843, 0.9294, 1.0]));

    let render_targets = RenderTargets::colors_only(render_config, smallvec![color_binding]);

    // Record command buffer
    let command_info = graphics::core::commands::pool::CommandPoolCreateInfo {
        queue: ctx.device.queues.get_queue(QueueType::Graphics),
        transient: true,
    };

    let mut command_pool = graphics::core::commands::pool::CommandPool::new(&ctx, command_info)?;
    command_pool.allocate_primary_buffers(1)?;

    let mut bufs = command_pool.buffers_mut();
    let buf = bufs.get(0);
    let mut recording = buf.begin()?;

    // Transition image: Undefined -> Attachment
    recording.pipeline_barrier(&ctx, &[
        ImageBarrier::new(rt_image, Aspect::Color)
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
        ImageBarrier::new(rt_image, Aspect::Color)
            .with_layouts(ImageLayout::Attachment, ImageLayout::CopySrc)
            .with_src(PipelineStages::COLOR_ATTACHMENT_OUTPUT, AccessFlags::COLOR_ATTACHMENT_WRITE)
            .with_dst(PipelineStages::TRANSFER, AccessFlags::TRANSFER_READ),
    ])?;

    let image_available = graphics::core::sync::semaphore::BinarySemaphore::new(Arc::clone(&ctx), Some("Image Available"))?;
    let render_finished = graphics::core::sync::semaphore::BinarySemaphore::new(Arc::clone(&ctx), Some("Render Finished"))?;
    let render_fence = graphics::core::sync::fence::Fence::new(&ctx)?
        .with_name("Render Fence");

    render_fence.wait(u64::MAX)?;
    render_fence.reset()?;

    let sync = AcquireSync::Binary(&image_available);
    let acquired = presenter.acquire_image(u64::MAX, &sync)?;

    // Transition swapchain image: Undefined -> CopyDst
    recording.pipeline_barrier(&ctx, &[
        ImageBarrier::new(acquired.image, Aspect::Color)
            .with_layouts(ImageLayout::Undefined, ImageLayout::CopyDst)
            .with_src(PipelineStages::TOP_OF_PIPE, AccessFlags::NONE)
            .with_dst(PipelineStages::TRANSFER, AccessFlags::TRANSFER_WRITE),
    ])?;

    // Blit RT image -> swapchain image
    let region = BlitRegion::color(
        size,
        size,
    );

    recording.blit_image(
        &ctx,
        BlitImageInfo {
            src: &rt_image,
            src_layout: ImageLayout::CopySrc,
            dst: &acquired.image,
            dst_layout: ImageLayout::CopyDst,
            regions: &[region],
            filter: BlitFilter::Linear,
        }
    )?;

    // Transition swapchain image: CopyDst -> Present
    recording.pipeline_barrier(&ctx, &[
        ImageBarrier::new(acquired.image, Aspect::Color)
            .with_layouts(ImageLayout::CopyDst, presenter.desired_layout())
            .with_src(PipelineStages::TRANSFER, AccessFlags::TRANSFER_WRITE)
            .with_dst(PipelineStages::BOTTOM_OF_PIPE, AccessFlags::NONE),
    ])?;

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
    ctx.resources.image_views.destroy(rt_view, 0)?;
    ctx.resources.images.destroy(rt_image, 0)?;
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
