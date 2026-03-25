use std::{sync::Arc, thread::sleep, time::Duration};

use graphics::prelude::*;
use smallvec::smallvec;
use tracing_subscriber::{fmt, EnvFilter};

use graphics::core::pipelines::cache::PipelineCache;
use graphics::core::pipelines::shaders::compile::{Compiler, GlslCompiler, ShaderCompiler};
use graphics::core::pipelines::shaders::source::ShaderSource;
use graphics::core::pipelines::shaders::binary::ShaderBinary;
use graphics::core::pipelines::layout::{PipelineLayout, PipelineLayoutBuilder};
use graphics::core::pipelines::raster::{GraphicsPipeline, GraphicsPipelineBuilder};
use graphics::core::pipelines::shader_object::{ShaderObject, ShaderObjectSet};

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

const VERT_SRC: &str = r#"
    #version 450
    void main() {
        // CCW winding in Vulkan NDC (Y-down): top-center, bottom-left, bottom-right
        vec2 positions[3] = vec2[](vec2(0.0, -0.5), vec2(-0.5, 0.5), vec2(0.5, 0.5));
        gl_Position = vec4(positions[gl_VertexIndex], 0.0, 1.0);
    }
"#;

const FRAG_SRC: &str = r#"
    #version 450
    layout(location = 0) out vec4 color;
    void main() { color = vec4(1.0, 0.5, 0.2, 1.0); }
"#;

fn test_pipeline_cache(ctx: &graphics::context::Context) {
    // Compile shaders
    let compiler = GlslCompiler::new();
    let vert = ShaderBinary::from_ir(ctx,
        compiler.compile(&ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl).code(VERT_SRC))
            .expect("Vertex shader compile failed")
    ).expect("Vertex shader module failed");
    let frag = ShaderBinary::from_ir(ctx,
        compiler.compile(&ShaderSource::new(ShaderStage::Fragment, ShaderLanguage::Glsl).code(FRAG_SRC))
            .expect("Fragment shader compile failed")
    ).expect("Fragment shader module failed");

    // Empty layout — no descriptors or push constants for this test
    let layout_info = PipelineLayoutBuilder::new().build();
    let layout = PipelineLayout::new(ctx, &layout_info)
        .expect("Pipeline layout failed");

    let pipeline_info = GraphicsPipelineBuilder::new(layout)
        .rendering(PipelineRenderingInfo::new().with_color(ImageFormat::R8G8B8A8Srgb))
        .build_with_name("test pipeline");

    // --- Create pipeline with an empty cache ---
    let cache = PipelineCache::new(Arc::clone(&ctx.device), None)
        .expect("Failed to create pipeline cache");

    let before = cache.data().len();
    let pipeline = GraphicsPipeline::new(ctx, &pipeline_info, &[&vert, &frag], Some(&cache))
        .expect("Graphics pipeline failed");
    println!("Cache: {} -> {} bytes after compilation", before, cache.data().len());

    // --- Serialize and reload (simulates saving to disk between runs) ---
    let saved = cache.data();
    let reloaded_cache = PipelineCache::new(Arc::clone(&ctx.device), Some(&saved))
        .expect("Failed to reload pipeline cache");
    println!("Reloaded cache: {} bytes", reloaded_cache.data().len());

    // --- Per-thread merge pattern ---
    let thread_cache = PipelineCache::new(Arc::clone(&ctx.device), None)
        .expect("Failed to create thread cache");
    // (thread_cache would be passed to worker threads to compile pipelines independently)
    cache.merge(&[&thread_cache]).expect("Cache merge failed");
    println!("After merge: {} bytes", cache.data().len());

    // Cleanup
    ctx.resources.graphics_pipelines.destroy(pipeline, 0).unwrap();
    ctx.resources.pipeline_layouts.destroy(layout, 0).unwrap();
    ctx.resources.free_ready(1);
}

fn test_shader_objects(ctx: &graphics::context::Context) {
    let compiler = GlslCompiler::new();
    let vert_ir = compiler.compile(&ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl).code(VERT_SRC))
        .expect("Vertex shader compile failed");
    let frag_ir = compiler.compile(&ShaderSource::new(ShaderStage::Fragment, ShaderLanguage::Glsl).code(FRAG_SRC))
        .expect("Fragment shader compile failed");

    let layout_info = PipelineLayoutBuilder::new().build();
    let layout = PipelineLayout::new(ctx, &layout_info)
        .expect("Pipeline layout failed");

    // Create individual single-stage shader objects
    let vert = ShaderObject::named(ctx, &layout, &vert_ir, "triangle vert")
        .expect("Vertex shader object failed");
    let frag = ShaderObject::named(ctx, &layout, &frag_ir, "triangle frag")
        .expect("Fragment shader object failed");

    // Package them into a set for convenient binding
    let _set = ShaderObjectSet::new(vec![vert.clone(), frag.clone()], Some("triangle set".into()));

    println!("Shader objects created and packaged successfully");

    ctx.resources.shader_objects.destroy(vert, 0).unwrap();
    ctx.resources.shader_objects.destroy(frag, 0).unwrap();
    ctx.resources.pipeline_layouts.destroy(layout, 0).unwrap();
    ctx.resources.free_ready(1);
}

fn run(
    size: [u32; 2],
    _window: Option<graphics::window::Window>,
    mut presenter: Box<dyn graphics::prelude::Presenter>,
    ctx: Arc<graphics::context::Context>,
) -> anyhow::Result<()> {
    test_shader_compiler();
    test_pipeline_cache(&ctx);
    test_shader_objects(&ctx);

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

    // Create triangle pipeline
    let compiler = GlslCompiler::new();
    let vert = ShaderBinary::from_ir(&ctx,
        compiler.compile(&ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl).code(VERT_SRC))
            .expect("Vertex shader compile failed")
    ).expect("Vertex shader module failed");
    let frag = ShaderBinary::from_ir(&ctx,
        compiler.compile(&ShaderSource::new(ShaderStage::Fragment, ShaderLanguage::Glsl).code(FRAG_SRC))
            .expect("Fragment shader compile failed")
    ).expect("Fragment shader module failed");

    let layout_info = PipelineLayoutBuilder::new()
        .build();
    let layout = PipelineLayout::new(&ctx, &layout_info)
        .expect("Pipeline layout failed");

    let pipeline_info = GraphicsPipelineBuilder::new(layout)
        .rendering(PipelineRenderingInfo::new().with_color(ImageFormat::R8G8B8A8Srgb))
        .build_with_name("triangle pipeline");

    let pipeline = GraphicsPipeline::new(&ctx, &pipeline_info, &[&vert, &frag], None)
        .expect("Graphics pipeline failed");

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

    // Begin rendering, clear with cornflower blue and draw triangle
    {
        let mut pass = recording.begin_rendering(&ctx, &render_targets)?;
        pass.bind_graphics_pipeline(&ctx, &pipeline)?;
        pass.set_viewport(Viewport::from_extent(size[0], size[1]));
        pass.set_scissor(render_area);
        pass.draw(3, 1, 0, 0);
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
    ctx.resources.graphics_pipelines.destroy(pipeline, 0)?;
    ctx.resources.pipeline_layouts.destroy(layout, 0)?;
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
