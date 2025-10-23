use graphics::context;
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

    let ctx = context::Context::new()?;



    drop(ctx);

    Ok(())
}
