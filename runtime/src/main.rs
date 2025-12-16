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

fn main() -> anyhow::Result<()> {
    init_tracing();

    let window_cfg = graphics::window::WindowCreateInfo {
        size: (600,600),
        title: "Hello, World!".to_owned(),
    };

    let context_cfg = graphics::context::ContextCreateInfo {
        features: Features::empty()
    };

    println!("Windowed Mode");
    {
        let window = graphics::window::Window::new(&window_cfg)?;
        let _ctx = Arc::new(graphics::context::Context::new(Some(&window), context_cfg.clone())?);
    }

    println!("\n\nHeadless Mode");
    {
        let _ctx = Arc::new(graphics::context::Context::new(None, context_cfg.clone())?);
    }

    Ok(())
}
