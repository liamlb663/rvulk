use graphics::core::device::features::Features;
use runtime_macros::gfx_test;
use smallvec::smallvec;

use crate::gfx_test::*;

#[gfx_test]
#[derive(Default)]
pub struct CornflowerBlue {}

impl GfxTest for CornflowerBlue {
    fn name(&self) -> &str { "CornflowerBlue" }

    fn required_features(&self) -> Features {
        Features::empty()
    }

    fn setup(&mut self, _ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        Ok(TestStatus::Pass)
    }

    fn render(
        &mut self,
        ctx: &Arc<Context>,
        cmd_record: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> anyhow::Result<TestStatus> {
        // Transition image: Undefined -> Attachment
        cmd_record.pipeline_barrier(ctx, &[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Undefined, ImageLayout::Attachment)
                .with_src(PipelineStages::TOP_OF_PIPE, AccessFlags::NONE)
                .with_dst(PipelineStages::COLOR_ATTACHMENT_OUTPUT, AccessFlags::COLOR_ATTACHMENT_WRITE),
        ])?;

        let render_config = RenderConfig::empty(RenderParams::single_layer(RenderArea::from_extent(acquired_image.extent)))
            .with_color(ColorAttachmentConfig::clear_store(
                ImageFormat::R8G8B8A8Srgb,
                SampleCount::X1,
                None,
        ));

        let color_binding = ColorTargetBinding::from_view(acquired_image.view, ImageLayout::Attachment)
            .with_clear(ClearColor::ColorFloat([0.3922, 0.5843, 0.9294, 1.0]));

        let render_targets = RenderTargets::colors_only(render_config, smallvec![color_binding]);

        {
            let mut _pass = cmd_record.begin_rendering(ctx, &render_targets)?;
        }

        // Transition image: Undefined -> Attachment
        cmd_record.pipeline_barrier(ctx, &[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Attachment, acquired_image.desired_layout)
                .with_src(PipelineStages::COLOR_ATTACHMENT_OUTPUT, AccessFlags::COLOR_ATTACHMENT_WRITE)
                .with_dst(PipelineStages::TRANSFER, AccessFlags::TRANSFER_READ),
        ])?;

        Ok(TestStatus::Pass)
    }
}

