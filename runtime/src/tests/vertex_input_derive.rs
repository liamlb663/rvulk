use graphics::{
    core::{
        device::features::Features,
        pipelines::{
            layout::{PipelineLayout, PipelineLayoutBuilder},
            raster::{GraphicsPipeline, GraphicsPipelineBuilder},
            shaders::{binary::ShaderBinary, compile::{Compiler, ShaderCompiler}, source::ShaderSource},
        },
        resources::buffer::Buffer,
    },
};
use runtime_macros::gfx_test;
use smallvec::smallvec;

use crate::gfx_test::*;

const VERT_SRC: &str = r#"
#version 450
layout(location = 0) in vec2 position;
layout(location = 1) in vec4 color;
layout(location = 0) out vec4 fragColor;
void main() {
    gl_Position = vec4(position, 0.0, 1.0);
    fragColor = color;
}
"#;

const FRAG_SRC: &str = r#"
#version 450
layout(location = 0) in vec4 fragColor;
layout(location = 0) out vec4 outColor;
void main() {
    outColor = fragColor;
}
"#;

#[repr(C)]
#[derive(Clone, Copy, VertexInput)]
struct ColoredVertex {
    #[location(0)]
    position: [f32; 2],
    #[location(1)]
    color: [f32; 4],
}

struct State {
    pipeline: GraphicsPipelineHandle,
    _layout: PipelineLayoutHandle,
    vertex_buffer: BufferHandle,
}

#[gfx_test]
#[derive(Default)]
pub struct VertexInputDerive {
    state: Option<State>,
}

impl GfxTest for VertexInputDerive {
    fn name(&self) -> &str { "VertexInputDerive" }

    fn required_features(&self) -> Features { Features::empty() }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        let vertices = [
            ColoredVertex { position: [ 0.0, -0.5], color: [1.0, 0.0, 0.0, 1.0] },
            ColoredVertex { position: [ 0.5,  0.5], color: [0.0, 1.0, 0.0, 1.0] },
            ColoredVertex { position: [-0.5,  0.5], color: [0.0, 0.0, 1.0, 1.0] },
        ];

        let vertex_buffer = Buffer::new(ctx, &BufferDescription {
            name: Some("Colored Triangle Vertices".to_string()),
            size: std::mem::size_of_val(&vertices) as u64,
            minimum_alignment: None,
            buffer_usage: BufferUsage::VERTEX_BUFFER,
            memory_usage: MemoryUsage::CpuToGpu,
            memory_flags: MemoryFlags::NONE,
        })?;

        ctx.resources.buffers.with(&vertex_buffer, |b| {
            b.memory_guard().write_slice::<ColoredVertex>(0, &vertices)
        })??;

        let layout = PipelineLayout::new(ctx, &PipelineLayoutBuilder::new().build())?;

        let compiler = ShaderCompiler::new();
        let vert_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl).code(VERT_SRC),
        )?;
        let frag_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Fragment, ShaderLanguage::Glsl).code(FRAG_SRC),
        )?;
        let vert = ShaderBinary::from_ir(ctx, vert_ir)?;
        let frag = ShaderBinary::from_ir(ctx, frag_ir)?;

        let pipeline_info = GraphicsPipelineBuilder::new(layout)
            .vertex_input(ColoredVertex::vertex_layout())
            .rendering(PipelineRenderingInfo::new().with_color(ImageFormat::B8G8R8A8Unorm))
            .no_depth_stencil()
            .dynamic_state(DynamicStateConfig::SCISSOR | DynamicStateConfig::VIEWPORT | DynamicStateConfig::CULL_MODE)
            .build();
        let pipeline = GraphicsPipeline::new(ctx, &pipeline_info, &[&vert, &frag], None)?;

        ctx.resources.pipeline_layouts.destroy(layout, 0)?;
        ctx.resources.graphics_pipelines.destroy(pipeline, 0)?;
        ctx.resources.buffers.destroy(vertex_buffer, 0)?;

        self.state = Some(State { pipeline, _layout: layout, vertex_buffer });
        Ok(TestStatus::Pass)
    }

    fn render(
        &mut self,
        ctx: &Arc<Context>,
        cmd_record: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> anyhow::Result<TestStatus> {
        let state = self.state.as_ref().unwrap();

        cmd_record.pipeline_barrier(ctx, &[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Undefined, ImageLayout::Attachment)
                .with_src(SyncPoint::NONE)
                .with_dst(SyncPoint::COLOR_ATTACHMENT_WRITE),
        ])?;

        let render_config = RenderConfig::empty(
            RenderParams::single_layer(RenderArea::from_extent(acquired_image.extent)),
        ).with_color(ColorAttachmentConfig::clear_store(ImageFormat::B8G8R8A8Unorm, SampleCount::X1, None));

        let color_binding = ColorTargetBinding::from_view(acquired_image.view, ImageLayout::Attachment)
            .with_clear(ClearColor::ColorFloat([0.1, 0.1, 0.1, 1.0]));

        let render_targets = RenderTargets::colors_only(render_config, smallvec![color_binding]);

        let dynamic_state = DynamicState {
            viewport: Some(Viewport::from_extent(acquired_image.extent[0], acquired_image.extent[1])),
            scissor: Some(RenderArea::from_extent(acquired_image.extent)),
            cull_mode: Some(CullMode::None),
            ..Default::default()
        };

        {
            let mut pass = cmd_record.begin_rendering(ctx, &render_targets)?;
            pass.bind_graphics_pipeline(ctx, &state.pipeline)?;
            pass.set_dynamic_state(ctx, &dynamic_state);
            pass.bind_vertex_buffer(ctx, 0, &state.vertex_buffer, 0)?;
            pass.draw(3, 1, 0, 0);
        }

        cmd_record.pipeline_barrier(ctx, &[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Attachment, acquired_image.desired_layout)
                .with_src(SyncPoint::COLOR_ATTACHMENT_WRITE)
                .with_dst(SyncPoint::TRANSFER_READ),
        ])?;

        Ok(TestStatus::Pass)
    }
}

