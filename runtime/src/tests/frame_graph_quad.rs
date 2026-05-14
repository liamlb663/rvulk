use graphics::core::device::features::Features;
use graphics::core::pipelines::{
    layout::{PipelineLayout, PipelineLayoutBuilder},
    raster::{GraphicsPipeline, GraphicsPipelineBuilder},
    shaders::{binary::ShaderBinary, compile::{Compiler, ShaderCompiler}, source::ShaderSource},
};
use graphics::frame_graph::{FrameGraph, FrameGraphLayout, VirtualImageDesc, VirtualResourceDesc};
use runtime_macros::gfx_test;
use smallvec::smallvec;

use crate::gfx_test::*;

const VERT_SRC: &str = r#"
#version 450
void main() {
    vec2 positions[3] = vec2[](
        vec2( 0.0, -0.5),
        vec2(-0.5,  0.5),
        vec2( 0.5,  0.5)
    );
    gl_Position = vec4(positions[gl_VertexIndex], 0.0, 1.0);
}
"#;

const FRAG_SRC: &str = r#"
#version 450
layout(location = 0) out vec4 outColor;
void main() {
    outColor = vec4(1.0, 1.0, 1.0, 1.0);
}
"#;

struct State {
    frame_graph: FrameGraph,
    _pipeline: GraphicsPipelineHandle,
    _layout: PipelineLayoutHandle,
}

#[gfx_test]
#[derive(Default)]
pub struct FrameGraphQuadTest {
    state: Option<State>,
}

impl GfxTest for FrameGraphQuadTest {
    fn name(&self) -> &str { "FrameGraphQuad" }

    fn required_features(&self) -> Features { Features::empty() }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        let compiler = ShaderCompiler::new();
        let vert_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl).code(VERT_SRC),
        )?;
        let frag_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Fragment, ShaderLanguage::Glsl).code(FRAG_SRC),
        )?;
        let vert = ShaderBinary::from_ir(ctx, vert_ir)?;
        let frag = ShaderBinary::from_ir(ctx, frag_ir)?;

        let layout = PipelineLayout::new(ctx, &PipelineLayoutBuilder::new().build())?;

        let pipeline_info = GraphicsPipelineBuilder::new(layout)
            .rendering(PipelineRenderingInfo::new().with_color(ImageFormat::R8G8B8A8Srgb))
            .no_depth_stencil()
            .dynamic_state(DynamicStateConfig::CULL_MODE | DynamicStateConfig::SCISSOR | DynamicStateConfig::VIEWPORT)
            .build();
        let pipeline = GraphicsPipeline::new(ctx, &pipeline_info, &[&vert, &frag], None)?;

        ctx.resources.pipeline_layouts.destroy(layout, 0)?;
        ctx.resources.graphics_pipelines.destroy(pipeline, 0)?;

        let mut fg = FrameGraphLayout::new();

        let buffer_a = fg.add_resource(
            "BufferA",
            VirtualResourceDesc::Image(VirtualImageDesc {
                extent: ImageExtent::Relative([1.0; 2]),
                format: ImageFormat::R8G8B8A8Srgb,
                usage: ImageUsage::COPY_SRC | ImageUsage::COLOR_TARGET,
                image_type: ImageType::new(ImageDimension::D2, 1),
                mip_levels: 1,
                samples: SampleCount::X1,
            }),
            ResourceLifetime::Transient,
        );

        let buffer_b = fg.add_resource(
            "BufferB",
            VirtualResourceDesc::Image(VirtualImageDesc {
                extent: ImageExtent::Relative([1.0; 2]),
                format: ImageFormat::R8G8B8A8Srgb,
                usage: ImageUsage::COPY_SRC | ImageUsage::COLOR_TARGET,
                image_type: ImageType::new(ImageDimension::D2, 1),
                mip_levels: 1,
                samples: SampleCount::X1,
            }),
            ResourceLifetime::Transient,
        );

        // Pass 1: clear buffer_a to cornflower blue
        fg.add_pass(
            "ClearBlue",
            PassKind::Raster,
            move |builder| {
                builder.add_write(buffer_a, SyncPoint::COLOR_ATTACHMENT_WRITE, ImageLayout::Attachment);
            },
            move |cmd, res| {
                let img = res.get_image(buffer_a);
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
            },
        );

        // Pass 2: draw white triangle on buffer_a, preserving the blue from pass 1
        fg.add_pass(
            "DrawTriangle",
            PassKind::Raster,
            move |builder| {
                // Read establishes dependency on pass 1; same sync means no auto-barrier —
                // we insert one manually inside the execute closure.
                builder.add_read(buffer_a, SyncPoint::COLOR_ATTACHMENT_WRITE, ImageLayout::Attachment);
                builder.add_write(buffer_a, SyncPoint::COLOR_ATTACHMENT_WRITE, ImageLayout::Attachment);
            },
            move |cmd, res| {
                let img = res.get_image(buffer_a);

                // Ensure pass 1's write is visible before LoadOp::Preserve reads it.
                cmd.pipeline_barrier(&[
                    ImageBarrier::new(img.image, Aspect::Color)
                        .with_layouts(ImageLayout::Attachment, ImageLayout::Attachment)
                        .with_src(SyncPoint::COLOR_ATTACHMENT_WRITE)
                        .with_dst(SyncPoint::new(
                            PipelineStages::COLOR_ATTACHMENT_OUTPUT,
                            AccessFlags::COLOR_ATTACHMENT_READ | AccessFlags::COLOR_ATTACHMENT_WRITE,
                        )),
                ])?;

                let render_config = RenderConfig::empty(
                    RenderParams::single_layer(RenderArea::from_extent(img.extent))
                ).with_color(ColorAttachmentConfig::preserve_store(
                    ImageFormat::R8G8B8A8Srgb,
                    SampleCount::X1,
                    None,
                ));
                let color_binding = ColorTargetBinding::from_view(img.view, ImageLayout::Attachment);
                let render_targets = RenderTargets::colors_only(render_config, smallvec![color_binding]);

                {
                    let mut pass = cmd.begin_rendering(&render_targets)?;
                    pass.bind_graphics_pipeline(&pipeline)?;
                    pass.set_dynamic_state(&DynamicState {
                        viewport: Some(Viewport::from_extent(img.extent[0], img.extent[1])),
                        scissor: Some(RenderArea::from_extent(img.extent)),
                        cull_mode: Some(CullMode::None),
                        ..Default::default()
                    });
                    pass.draw(3, 1, 0, 0);
                }
                Ok(())
            },
        );

        // Pass 3: clear buffer_b to solid red (the whole buffer becomes the rectangle source)
        fg.add_pass(
            "ClearRed",
            PassKind::Raster,
            move |builder| {
                builder.add_write(buffer_b, SyncPoint::COLOR_ATTACHMENT_WRITE, ImageLayout::Attachment);
            },
            move |cmd, res| {
                let img = res.get_image(buffer_b);
                let render_config = RenderConfig::empty(
                    RenderParams::single_layer(RenderArea::from_extent(img.extent))
                ).with_color(ColorAttachmentConfig::clear_store(
                    ImageFormat::R8G8B8A8Srgb,
                    SampleCount::X1,
                    None,
                ));
                let color_binding = ColorTargetBinding::from_view(img.view, ImageLayout::Attachment)
                    .with_clear(ClearColor::ColorFloat([1.0, 0.0, 0.0, 1.0]));
                let render_targets = RenderTargets::colors_only(render_config, smallvec![color_binding]);
                cmd.begin_rendering(&render_targets)?;
                Ok(())
            },
        );

        // Pass 4: blit buffer_a to output, then blit only the bottom-center rectangle from buffer_b
        fg.add_pass(
            "Composite",
            PassKind::Transfer,
            move |builder| {
                builder.add_read(buffer_a, SyncPoint::TRANSFER_READ, ImageLayout::CopySrc);
                builder.add_read(buffer_b, SyncPoint::TRANSFER_READ, ImageLayout::CopySrc);
                builder.write_to_output(SyncPoint::TRANSFER_WRITE, ImageLayout::CopyDst);
            },
            move |cmd, res| {
                let src_a = res.get_image(buffer_a);
                let src_b = res.get_image(buffer_b);
                let dst = res.output();

                cmd.blit_image(BlitImageInfo {
                    src: &src_a.image,
                    src_layout: ImageLayout::CopySrc,
                    dst: &dst.image,
                    dst_layout: ImageLayout::CopyDst,
                    regions: &[BlitRegion::color(src_a.extent, dst.extent)],
                    filter: BlitFilter::Linear,
                })?;

                // Serialize the two blits: second write must not race the first.
                cmd.pipeline_barrier(&[ImageBarrier {
                    image: dst.image,
                    aspect: Aspect::Color,
                    old_layout: ImageLayout::CopyDst,
                    new_layout: ImageLayout::CopyDst,
                    src_stage: PipelineStages::TRANSFER,
                    src_access: AccessFlags::TRANSFER_WRITE,
                    dst_stage: PipelineStages::TRANSFER,
                    dst_access: AccessFlags::TRANSFER_WRITE,
                    base_mip: 0,
                    mip_count: 1,
                    base_layer: 0,
                    layer_count: 1,
                }])?;

                // Blit the bottom-center quarter of buffer_b onto the same region of the output.
                // Because buffer_b is solid red, only the rectangle region gets overwritten.
                let x0 = (dst.extent[0] / 4) as i32;
                let x1 = (dst.extent[0] * 3 / 4) as i32;
                let y0 = (dst.extent[1] * 3 / 4) as i32;
                let y1 = dst.extent[1] as i32;
                cmd.blit_image(BlitImageInfo {
                    src: &src_b.image,
                    src_layout: ImageLayout::CopySrc,
                    dst: &dst.image,
                    dst_layout: ImageLayout::CopyDst,
                    regions: &[BlitRegion {
                        src_aspect: Aspect::Color,
                        src_mip: 0,
                        src_base_layer: 0,
                        src_layer_count: 1,
                        src_offsets: [[x0, y0, 0], [x1, y1, 1]],
                        dst_aspect: Aspect::Color,
                        dst_mip: 0,
                        dst_base_layer: 0,
                        dst_layer_count: 1,
                        dst_offsets: [[x0, y0, 0], [x1, y1, 1]],
                    }],
                    filter: BlitFilter::Nearest,
                })?;
                Ok(())
            },
        );

        let frame_graph = fg.compile(Arc::clone(ctx), [1920, 1080])?;

        self.state = Some(State { frame_graph, _pipeline: pipeline, _layout: layout });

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

