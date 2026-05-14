use graphics::{
    prelude::*,
    core::device::features::Features,
    frame_graph::{
        FrameGraph, FrameGraphLayout, VirtualImageDesc, VirtualResourceDesc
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

        let intermediate = fg.add_resource(
            "Intermediate",
            VirtualResourceDesc::Image(VirtualImageDesc {
                extent: ImageExtent::Relative([1.0; 2]),
                format: ImageFormat::R8G8B8A8Srgb,
                usage: ImageUsage::COPY_SRC | ImageUsage::COLOR_TARGET,
                image_type: ImageType::new(ImageDimension::D2, 1),
                mip_levels: 1,
                samples: SampleCount::X1,
            }),
            ResourceLifetime::Transient
        );

        fg.add_pass(
            "Clear Pass",
            PassKind::Raster,
            move |builder| {
                builder.add_write(intermediate, SyncPoint::COLOR_ATTACHMENT_WRITE, ImageLayout::Attachment);
            },
            move |cmd, res| {
                let img = res.get_image(intermediate);
                let render_config = RenderConfig::empty(
                    RenderParams::single_layer(RenderArea::from_extent(img.extent))
                ).with_color(ColorAttachmentConfig::clear_store(
                    ImageFormat::R8G8B8A8Srgb,
                    SampleCount::X1,
                    None,
                ));

                let color_binding = ColorTargetBinding::from_view(img.view, ImageLayout::Attachment)
                   .with_clear(ClearColor::ColorFloat([0.3922, 0.5843, 0.9294, 1.0]));

                let render_targets = RenderTargets::colors_only(render_config, smallvec![color_binding]);
                cmd.begin_rendering(&render_targets)?;
                Ok(())
            }
        );

        fg.add_pass(
            "Blit Pass",
            PassKind::Transfer,
            move |builder| {
                builder.add_read(intermediate, SyncPoint::TRANSFER_READ, ImageLayout::CopySrc);
                builder.write_to_output(SyncPoint::TRANSFER_WRITE, ImageLayout::CopyDst);
            },
            move |cmd, res| {
                let src = res.get_image(intermediate);
                let dst = res.output();
                cmd.blit_image(BlitImageInfo {
                    src: &src.image,
                    src_layout: ImageLayout::CopySrc,
                    dst: &dst.image,
                    dst_layout: ImageLayout::CopyDst,
                    regions: &[BlitRegion::color(src.extent, dst.extent)],
                    filter: BlitFilter::Linear,
                })?;
                Ok(())
            }
        );

        let frame_graph = fg.compile(Arc::clone(ctx), [1920, 1080])?;

        self.state = Some(State { frame_graph });

        Ok(TestStatus::Pass)
    }

    fn render(
        &mut self,
        cmd_record: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> anyhow::Result<TestStatus> {
        let state = self.state.as_mut().unwrap();
        state.frame_graph.execute(cmd_record, acquired_image)?;
        self.state = None;
        Ok(TestStatus::Pass)
    }
}

