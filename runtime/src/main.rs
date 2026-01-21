use std::sync::Arc;

use graphics::types::*;
use tracing_subscriber::{fmt, EnvFilter};

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "warn,gfx=debug,vulkan=trace".into());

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
    let store = graphics::resource_store::ResourceStore::new();

    let cfg = ImageDescription {
        name: Some("test image".into()),
        image_type: ImageType::D2,
        extent: [2,2,1],
        mip_levels: 1,
        array_layers: 1,
        samples: SampleCount::X1,
        format: ImageFormat::R8G8B8A8Srgb,
        tiling: ImageTiling::Linear,
        initial_state: ImageState::Undefined,
        image_usage: ImageUsage::COPY_SRC,
        memory_usage: MemoryUsage::CpuOnly,
        memory_flags: MemoryFlags::NONE,
    };

    let image = graphics::vulkan::image::Image::new(Arc::clone(&ctx), &cfg)?;
    let image_handle = store.images.insert(image);

    store.images.with_mut(&image_handle, |img| {
        let mut mem_lock = img.memory_guard();

        mem_lock
            .as_owned_mut().unwrap()
            .map().unwrap();

        mem_lock.as_owned_mut().unwrap().with_mapped_bytes(|_f| {
            255
        }).unwrap();
    })?;

    store.images.destroy(image_handle.clone(), 1)?;

    assert!(store.images.contains(&image_handle) == true);

    store.free_ready(0);
    assert!(store.images.contains(&image_handle) == true);

    store.free_ready(1);
    assert!(store.images.contains(&image_handle) == false);

    let image = graphics::vulkan::image::Image::new(Arc::clone(&ctx), &cfg)?;
    let image_handle2 = store.images.insert(image);
    assert!(store.images.contains(&image_handle) == false);
    assert!(store.images.contains(&image_handle2) == true);

    Ok(())
}

fn main() -> anyhow::Result<()> {
    init_tracing();

    let window_cfg = graphics::window::WindowCreateInfo {
        size: (600,600),
        title: "Hello, World!".to_owned(),
    };

    let context_cfg = graphics::context::ContextCreateInfo {
        features: graphics::vulkan::features::Features::empty()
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
