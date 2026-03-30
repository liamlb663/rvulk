pub use std::sync::Arc;

pub use graphics::{
    prelude::*,
    context::Context,
    core::commands::recording::Recording
};

#[derive(Debug)]
pub enum TestStatus {
    Pass,
    Fail(anyhow::Error),
    Skip(&'static str),
}

impl TestStatus {
    fn from_error(e: anyhow::Result<TestStatus>) -> Self {
        match e {
            Ok(status) => status,
            Err(e) => Self::Fail(e),
        }
    }
}

pub struct TestResult {
    pub name: String,
    pub status: TestStatus,
}

pub trait GfxTest {
    fn name(&self) -> &str;

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus>;
    fn setup_exec(&mut self, ctx: &Arc<Context>) -> TestStatus { TestStatus::from_error(self.setup(ctx)) }

    fn render(
        &mut self,
        ctx: &Arc<Context>,
        cmd_record: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> anyhow::Result<TestStatus>;

    fn render_exec(
        &mut self,
        ctx: &Arc<Context>,
        cmd_record: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> TestStatus {
        TestStatus::from_error(self.render(ctx, cmd_record, acquired_image))
    }
}

