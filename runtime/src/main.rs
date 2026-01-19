use std::sync::Arc;

use graphics::vulkan::features::Features;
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
    graphics::resource_store::ResourceStore::new(Arc::clone(&ctx));

    Ok(())
}

fn main() -> anyhow::Result<()> {
    init_tracing();

    let window_cfg = graphics::window::WindowCreateInfo {
        size: (600,600),
        title: "Hello, World!".to_owned(),
    };

    let context_cfg = graphics::context::ContextCreateInfo {
        features: Features::empty()
    };

    {
        println!("Windowed Mode");
        let (window, ctx) = windowed_init(&window_cfg, &context_cfg);
        run(window, ctx)?;
    }

    {
        println!("\n\nHeadless Mode");
        let (window, ctx) = headless_init(&context_cfg);
        run(window, ctx)?;
    }

    Ok(())
}
