use std::sync::Arc;

use graphics::types::*;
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
    let ctx = Arc::new(graphics::context::Context::new(Some(&window), context_cfg.clone()).unwrap());

    (Some(window), ctx)
}

fn headless_init(
    context_cfg: &graphics::context::ContextCreateInfo,
) -> (Option<graphics::window::Window>, Arc<graphics::context::Context>) {
    let ctx = Arc::new(graphics::context::Context::new(None, context_cfg.clone()).unwrap());

    (None, ctx)
}

fn run(_window: Option<graphics::window::Window>, ctx: Arc<graphics::context::Context>) -> anyhow::Result<()> {
    let mut cfg = ImageDescription {
        name: Some("test image".into()),
        image_type: ImageType::new(ImageDimension::D2, 1),
        extent: [2,2,1],
        mip_levels: 1,
        samples: SampleCount::X1,
        format: ImageFormat::R8G8B8A8Srgb,
        tiling: ImageTiling::Linear,
        initial_layout: ImageLayout::Undefined,
        image_usage: ImageUsage::COPY_SRC | ImageUsage::SAMPLED,
        memory_usage: MemoryUsage::CpuOnly,
        memory_flags: MemoryFlags::NONE,
    };

    let image1 = graphics::vulkan::image::Image::new(&ctx, &cfg)?;

    ctx.resources.images.with_mut(&image1, |img| {
        let mut mem_lock = img.memory_guard();

        mem_lock
            .as_owned_mut().unwrap()
            .map().unwrap();

        mem_lock.as_owned_mut().unwrap().with_mapped_bytes(|_f| {
            255
        }).unwrap();
    })?;

    ctx.resources.images.destroy(image1.clone(), 1)?;
    assert!(ctx.resources.images.contains(&image1) == true);

    ctx.resources.free_ready(0);
    assert!(ctx.resources.images.contains(&image1) == true);

    ctx.resources.free_ready(1);
    assert!(ctx.resources.images.contains(&image1) == false);

    cfg.name = Some("Test Too".into()); // Will leak and drop a warning
    let image2 = graphics::vulkan::image::Image::new(&ctx, &cfg)?;
    assert!(ctx.resources.images.contains(&image1) == false);
    assert!(ctx.resources.images.contains(&image2) == true);

    let view_cfg = graphics::vulkan::image_view::ImageViewCreateInfo {
        name_override: None,
        image_type_override: None,
        base_mip: 0,
        mip_count: None,
        base_layer: 0,
        layer_count: None,
    };

    let image2_view = graphics::vulkan::image_view::ImageView::new(image2.clone(), &ctx, &view_cfg)?;
    ctx.resources.images.destroy(image2, 0)?;
    ctx.resources.free_ready(1);

    ctx.resources.image_views.destroy(image2_view, 0)?;
    ctx.resources.free_ready(1);

    // Command Pool / Buffer
    let command_info = graphics::vulkan::commands::pool::CommandPoolCreateInfo {
        queue: ctx.device.queues.graphics.as_ref().unwrap(),
        transient: true,
    };
    let mut command_pool = graphics::vulkan::commands::pool::CommandPool::new(Arc::clone(&ctx), command_info)?;
    command_pool.allocate_primary_buffers(5)?;
    let mut bufs = command_pool.buffers_mut();
    let mut buf = bufs.get(0);
    buf.begin()?;
    buf.end()?;



    Ok(())
}

fn main() -> anyhow::Result<()> {
    init_tracing();

    let window_cfg = graphics::window::WindowCreateInfo {
        size: (600,600),
        title: "Hello, World!".to_owned(),
    };

    let context_cfg = graphics::context::ContextCreateInfo {
        features: graphics::vulkan::features::Features::mandatory()
    };

    {
        println!("Windowed Mode");
        let (window, ctx) = windowed_init(&window_cfg, &context_cfg);
        run(window, ctx)?;
    }

    {
        println!("\nHeadless Mode");
        let (window, ctx) = headless_init(&context_cfg);
        run(window, ctx)?;
    }

    Ok(())
}
