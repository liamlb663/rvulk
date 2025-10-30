use std::{thread::sleep, time::Duration};

use graphics::vulkan::features::Features;
use tracing_subscriber::{fmt, EnvFilter};

fn main() -> anyhow::Result<()> {
    // Do this first.
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "warn,gfx=debug,vulkan=trace".into());

    fmt()
        .with_env_filter(filter)
        .with_target(true)
        .compact()
        .init();


    let window_cfg = graphics::window::WindowCreateInfo {
        size: (600,600),
        title: "Hello, World!".to_owned(),
    };

    let context_cfg = graphics::context::ContextCreateInfo {
        features: Features::empty()
    };

    let window = graphics::window::Window::new(&window_cfg)?;
    let ctx = graphics::context::Context::new(Some(&window), context_cfg)?;

    //sleep(Duration::from_secs(2));

    drop(ctx);

    Ok(())
}
