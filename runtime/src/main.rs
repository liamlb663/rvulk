use graphics::context;
use tracing_subscriber::{fmt, EnvFilter};

fn main() -> anyhow::Result<()> {
    // Do this first.
    let filter = EnvFilter::try_from_default_env()

        .unwrap_or_else(|_| "warn,gfx=info,vulkan=trace".into());

    fmt()
        .with_env_filter(filter)
        .with_target(true)  // shows "gfx"/"vulkan"
        .compact()
        .init();

    context::Context::new()?;

    Ok(())
}
