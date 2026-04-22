use std::path::PathBuf;
use std::sync::Arc;

use graphics::prelude::*;
use graphics::presenters::golden_image_tester::CompareStrategy;
use graphics::{
    context,
    presenters,
    core::{
        commands,
        device::features::Features,
        sync::{
            fence::Fence,
            semaphore::BinarySemaphore
        },
    },
};

use crate::gfx_test::{GfxTest, TestStatus};

pub fn run_save_golden(test: &mut dyn GfxTest) -> anyhow::Result<bool> {
    let name = test.name().to_owned();

    let mut context_cfg = context::ContextCreateInfo::default();
    context_cfg.features = context_cfg.features.union(test.required_features());
    let ctx = Arc::new(context::Context::new(None, context_cfg)?);

    let present_cfg = presenters::file_presenter::FilePresenterCreateInfo {
        extent: super::TEST_SIZE,
        color_mode: PresenterColorMode::Sdr8,
        image_usage: ImageUsage::COLOR_TARGET | ImageUsage::COPY_DST | ImageUsage::COPY_SRC,
        image_count: 3,
    };

    let file_presenter = {
        let mut fp = presenters::file_presenter::FilePresenter::new(Arc::clone(&ctx), &present_cfg)?;
        fp.set_output_dir(golden_dir(&name))?;
        fp
    };

    let setup_status = test.setup_exec(&ctx);
    let setup_passed = matches!(setup_status, TestStatus::Pass);
    if !setup_passed {
        println!("[{name}] setup: {} | render: {} | golden: unsaved", pass_str(setup_passed), pass_str(false));
        return Ok(setup_passed);
    }

    let (render_status, _) = run_test(None, file_presenter, ctx, test, |_| ())?;
    let render_passed = matches!(render_status, TestStatus::Pass);

    println!("[{name}] setup: {} | render: {} | golden: saved", pass_str(setup_passed), pass_str(render_passed));
    Ok(render_passed)
}

pub fn run_windowed(test: &mut dyn GfxTest, size: [u32; 2]) -> anyhow::Result<bool> {
    let name = test.name().to_owned();

    let mut window = graphics::window::Window::new(&graphics::window::WindowCreateInfo {
        size,
        title: name.clone(),
    })?;

    let mut context_cfg = context::ContextCreateInfo::default();
    context_cfg.features = context_cfg.features.union(test.required_features());
    context_cfg.features = context_cfg.features.union(Features::SWAPCHAIN);
    let ctx = Arc::new(context::Context::new(Some(&window), context_cfg)?);

    let screen_presenter = presenters::screen_presenter::ScreenPresenter::new(
        Arc::clone(&ctx),
        presenters::screen_presenter::ScreenPresenterCreateInfo {
            sharing_mode: PresenterSharingMode::Concurrent,
            color_mode: PresenterColorMode::Sdr8,
            desired_image_count: None,
            extent: size,
            present_mode: SwapchainPresentMode::Mailbox,
            image_usage: ImageUsage::COLOR_TARGET | ImageUsage::COPY_DST,
        },
    )?;

    let setup_status = test.setup_exec(&ctx);
    let setup_passed = matches!(setup_status, TestStatus::Pass);
    if !setup_passed {
        println!("[{name}] setup: {} | render: {}", pass_str(setup_passed), pass_str(false));
        return Ok(setup_passed);
    }

    let (render_status, _) = run_test(None, screen_presenter, ctx, test, |_| ())?;
    let render_passed = matches!(render_status, TestStatus::Pass);

    while !window.get_should_close() {
        window.poll_events();
    }

    println!("[{name}] setup: {} | render: {}", pass_str(setup_passed), pass_str(render_passed));
    Ok(render_passed)
}

pub fn run_headless_compare(test: &mut dyn GfxTest) -> anyhow::Result<bool> {
    let name = test.name().to_owned();

    let mut context_cfg = context::ContextCreateInfo::default();
    context_cfg.features = context_cfg.features.union(test.required_features());
    let ctx = Arc::new(context::Context::new(None, context_cfg)?);

    let buffer_cfg = presenters::buffer_presenter::BufferPresenterCreateInfo {
        extent: super::TEST_SIZE,
        color_mode: PresenterColorMode::Sdr8,
        image_usage: ImageUsage::COLOR_TARGET | ImageUsage::COPY_DST | ImageUsage::COPY_SRC,
        image_count: 3,
    };

    let mut tester = presenters::golden_image_tester::GoldenImageTester::new(
        Arc::clone(&ctx),
        &buffer_cfg
    )?;
    tester.set_reference_dir(golden_dir(&name));
    tester.set_strategy(CompareStrategy::Psnr { min_db: 40.0 });

    let setup_status = test.setup_exec(&ctx);
    let setup_passed = matches!(setup_status, TestStatus::Pass);
    if !setup_passed {
        println!("[{name}] setup: {} | render: {} | golden: {}",
            pass_str(setup_passed),
            pass_str(false),
            pass_str(false),
        );
        return Ok(setup_passed);
    }

    let (render_status, golden_passed) = run_test(None, tester, ctx, test, |t| t.all_passed())?;
    let render_passed = matches!(render_status, TestStatus::Pass);

    println!(
        "[{name}] setup: {} | render: {} | golden: {}",
        pass_str(setup_passed),
        pass_str(render_passed),
        pass_str(golden_passed),
    );
    Ok(render_passed && golden_passed)
}

fn run_test<P, R>(
    _window: Option<graphics::window::Window>,
    mut presenter: P,
    ctx: Arc<context::Context>,
    test: &mut dyn GfxTest,
    on_present: impl FnOnce(&P) -> R,
) -> anyhow::Result<(TestStatus, R)>
where
    P: Presenter,
{
    let command_info = commands::pool::CommandPoolCreateInfo {
        queue: ctx.device.queues.get_queue(QueueType::Graphics),
        transient: true,
    };
    let mut command_pool = commands::pool::CommandPool::new(&ctx, command_info)?;
    command_pool.allocate_primary_buffers(1)?;

    let mut bufs = command_pool.buffers_mut();
    let buf = bufs.get(0);
    let mut recording = buf.begin(&ctx)?;

    let image_available = BinarySemaphore::new(
        Arc::clone(&ctx),
        Some("Image Available"),
    )?;
    let render_finished = BinarySemaphore::new(
        Arc::clone(&ctx),
        Some("Render Finished"),
    )?;
    let render_fence = Fence::new(&ctx)?.with_name("Render Fence");

    render_fence.wait(u64::MAX)?;
    render_fence.reset()?;

    let acquired = presenter.acquire_image(u64::MAX, &AcquireSync::Binary(&image_available))?;
    let test_result = test.render_exec(&mut recording, &acquired);
    let buf = recording.end()?;

    let queue = ctx.device.queues.graphics.as_ref().unwrap();
    queue.submit(
        &ctx.device,
        &[commands::submit::SubmitInfo {
            wait_semaphores: &[WaitSemaphore::Binary(&image_available, PipelineStages::COLOR_ATTACHMENT_OUTPUT)],
            command_buffers: &[&buf],
            signal_semaphores: &[SignalSemaphore::Binary(
                &render_finished,
                PipelineStages::COLOR_ATTACHMENT_OUTPUT,
            )],
        }],
        Some(&render_fence),
    )?;

    presenter.present(acquired, &render_finished)?;
    render_fence.wait(u64::MAX)?;
    ctx.device.wait_idle();

    let extra = on_present(&presenter);
    drop(presenter);

    // Free correctly marked resources
    ctx.resources.free_ready(0);

    // Free incorrectly marked resources
    unsafe { ctx.resources.force_drop_all() };

    Ok((test_result, extra))
}

fn golden_dir(test_name: &str) -> PathBuf {
    PathBuf::from("./golden").join(sanitize_name(test_name))
}

fn sanitize_name(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect()
}

fn pass_str(passed: bool) -> &'static str {
    if passed { "\x1b[32mpass\x1b[0m" } else { "\x1b[31mFAIL\x1b[0m" }
}

