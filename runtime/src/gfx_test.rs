pub use std::sync::Arc;

pub use graphics::{
    prelude::*,
    context::Context,
    core::commands::recording::Recording
};

pub enum TestStatus {
    Pass,
    Fail(anyhow::Error),
    Skip(&'static str),
}

impl TestStatus {
    pub fn from_error(e: anyhow::Result<TestStatus>) -> Self {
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

    fn render(
        &mut self,
        ctx: &Arc<Context>,
        cmd_record: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> anyhow::Result<TestStatus>;
}

