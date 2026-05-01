use graphics::{
    prelude::*,
    core::device::features::Features,
    frame_graph::{
        FrameGraph, FrameGraphLayout, ImageExtent, PassKind, ResourceLifetime, VirtualImageDesc, VirtualResourceDesc
    }
};
use runtime_macros::gfx_test;
use smallvec::smallvec;

use crate::gfx_test::*;

struct State {
    frame_graph: FrameGraph,
}

#[gfx_test]
#[derive(Default)]
pub struct FrameGraphTest {
    state: Option<State>,
}

impl GfxTest for FrameGraphTest {
    fn name(&self) -> &str { "FrameGraph" }

    fn required_features(&self) -> Features {
        Features::empty()
    }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        let mut fg = FrameGraphLayout::new();

        let example_buffer = fg.add_resource(
            "Example Buffer",
            VirtualResourceDesc::Image(VirtualImageDesc {
                extent: ImageExtent::Relative([1.0; 2]),
                format: ImageFormat::R8Unorm,
                usage:
                    ImageUsage::TRANSIENT |
                    ImageUsage::SAMPLED |
                    ImageUsage::INPUT_ATTACHMENT,
                image_type: ImageType::new(ImageDimension::D2, 1),
                mip_levels: 1,
                samples: SampleCount::X1,
            }),
            ResourceLifetime::Transient
        );

        fg.add_pass(
            "First Pass",
            PassKind::Raster,
            move |builder| {
                builder.add_write(example_buffer, SyncPoint::COLOR_ATTACHMENT_WRITE, ImageLayout::Attachment);
            },
            ||{}
        );

        fg.add_pass(
            "Last Pass",
            PassKind::Raster,
            move |builder| {
                builder.add_read(example_buffer, SyncPoint::SHADER_READ, ImageLayout::ReadOnly);
                builder.write_to_output();
            },
            ||{}
        );

        let frame_graph = fg.compile(ctx);

        self.state = Some(State {
            frame_graph,
        });

        Ok(TestStatus::Pass)
    }

    fn render(
        &mut self,
        cmd_record: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> anyhow::Result<TestStatus> {
        cmd_record.pipeline_barrier(&[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Undefined, ImageLayout::Attachment)
                .with_src(acquired_image.sync.acquire_syncpoint)
                .with_dst(SyncPoint::COLOR_ATTACHMENT_WRITE),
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
            let mut _pass = cmd_record.begin_rendering(&render_targets)?;
        }

        cmd_record.pipeline_barrier(&[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Attachment, acquired_image.sync.desired_layout)
                .with_src(SyncPoint::COLOR_ATTACHMENT_WRITE)
                .with_dst(acquired_image.sync.desired_syncpoint),
        ])?;

        Ok(TestStatus::Skip("Unfinished"))
    }
}

