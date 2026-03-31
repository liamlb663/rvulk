use clap::Parser;
use tracing_subscriber::{fmt, EnvFilter};

mod gfx_test;
mod registry;
mod runner;
mod tests;

pub const TEST_SIZE: [u32; 2] = [800, 600];

#[derive(Parser)]
#[command(about = "rvulk graphics test runner")]
struct Args {
    /// Test names to run. Runs all tests if none specified.
    /// A single test enables trace-level logging.
    tests: Vec<String>,

    /// Show a window. Only applies when exactly one test is run and --set-golden is not set.
    #[arg(long)]
    display: bool,

    /// Window size as WxH. Only applies with --display. Defaults to 800x600.
    #[arg(long, value_parser = parse_size, default_value = "800x600")]
    size: [u32; 2],

    /// Save new golden images for the tests that ran instead of comparing.
    #[arg(long)]
    set_golden: bool,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    let single_test = args.tests.len() == 1;
    let to_run = registry::resolve_tests(args.tests);
    if to_run.is_empty() {
        eprintln!("No tests to run.");
        return Ok(());
    }
    init_tracing(if single_test { "trace" } else { "warn" });

    let mut any_failed = false;

    for mut test in to_run {
        let passed = if args.set_golden {
            runner::run_save_golden(&mut *test)?
        } else if single_test && args.display {
            runner::run_windowed(&mut *test, args.size)?
        } else {
            runner::run_headless_compare(&mut *test)?
        };
        any_failed |= !passed;
    }

    if any_failed {
        std::process::exit(1);
    }

    Ok(())
}

fn parse_size(size: &str) -> Result<[u32; 2], String> {
    let (width_string, height_string) = size
        .split_once('x')
        .ok_or_else(|| format!("expected WxH (e.g. 1280x720), got '{size}'"))?;

    let width = width_string.parse::<u32>()
        .map_err(|_| format!("invalid width '{width_string}'"))?;
    let height = height_string.parse::<u32>()
        .map_err(|_| format!("invalid height '{height_string}'"))?;

    Ok([width, height])
}

fn init_tracing(level: &str) {
    let default = format!("{level},gfx={level},vulkan={level}");
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(&default));

    fmt()
        .with_env_filter(filter)
        .with_target(true)
        .compact()
        .init();
}

