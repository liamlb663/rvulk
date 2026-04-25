use std::sync::Arc;

use graphics::{
    context::Context,
    core::{
        commands::recording::Recording,
        device::features::Features,
        pipelines::{
            layout::{PipelineLayout, PipelineLayoutBuilder},
            shader_object::{ShaderObject, ShaderObjectSet},
            shaders::{compile::{Compiler, ShaderCompiler}, source::ShaderSource},
        },
        resources::buffer::Buffer,
    },
    prelude::*,
};
use runtime_macros::gfx_test;
use smallvec::smallvec;

use crate::gfx_test::{GfxTest, TestStatus};

const VERT_SRC: &str = r#"
#version 450
layout(location = 0) in vec2 position;
void main() {
    gl_Position = vec4(position, 0.0, 1.0);
}
"#;

const FRAG_SRC: &str = r#"
#version 450
layout(location = 0) out vec4 outColor;
void main() {
    outColor = vec4(1.0, 0.5, 0.0, 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    position: [f32; 2],
}

struct State {
    vert: ShaderObjectHandle,
    frag: ShaderObjectHandle,
    vertex_buffer: BufferHandle,
    layout: VertexLayout,
}

#[gfx_test]
#[derive(Default)]
pub struct ShaderObjectVertexInput {
    state: Option<State>,
}

impl GfxTest for ShaderObjectVertexInput {
    fn name(&self) -> &str { "ShaderObjectVertexInput" }

    fn required_features(&self) -> Features { Features::SHADER_OBJECT }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        let vertices = [
            Vertex { position: [ 0.0, -0.5] },
            Vertex { position: [ 0.5,  0.5] },
            Vertex { position: [-0.5,  0.5] },
        ];

        let vertex_buffer = Buffer::new(ctx, &BufferDescription {
            name: Some("ShaderObjectVertexInput vertices".to_string()),
            size: std::mem::size_of_val(&vertices) as u64,
            minimum_alignment: None,
            buffer_usage: BufferUsage::VERTEX_BUFFER,
            memory_usage: MemoryUsage::CpuToGpu,
            memory_flags: MemoryFlags::NONE,
        })?;

        ctx.resources.buffers.with(&vertex_buffer, |b| {
            b.memory_guard().write_slice::<Vertex>(0, &vertices)
        })??;

        let pipeline_layout = PipelineLayout::new(ctx, &PipelineLayoutBuilder::new().build())?;

        let compiler = ShaderCompiler::new();
        let vert_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl).code(VERT_SRC),
        )?;
        let frag_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Fragment, ShaderLanguage::Glsl).code(FRAG_SRC),
        )?;

        let vert = ShaderObject::new(ctx, &pipeline_layout, &vert_ir)?;
        let frag = ShaderObject::new(ctx, &pipeline_layout, &frag_ir)?;

        let layout = VertexLayout::builder()
            .binding(0, std::mem::size_of::<Vertex>() as u32, VertexInputRate::Vertex)
            .attribute(0, 0, VertexFormat::Vec2, 0)
            .build();

        ctx.resources.pipeline_layouts.destroy(pipeline_layout, 0)?;
        ctx.resources.shader_objects.destroy(vert, 0)?;
        ctx.resources.shader_objects.destroy(frag, 0)?;
        ctx.resources.buffers.destroy(vertex_buffer, 0)?;

        self.state = Some(State { vert, frag, vertex_buffer, layout });
        Ok(TestStatus::Pass)
    }

    fn render(
        &mut self,
        cmd_record: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> anyhow::Result<TestStatus> {
        let state = self.state.as_ref().unwrap();

        cmd_record.pipeline_barrier(&[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Undefined, ImageLayout::Attachment)
                .with_src(acquired_image.sync.acquire_syncpoint)
                .with_dst(SyncPoint::COLOR_ATTACHMENT_WRITE),
        ])?;

        let render_config = RenderConfig::empty(
            RenderParams::single_layer(RenderArea::from_extent(acquired_image.extent)),
        ).with_color(ColorAttachmentConfig::clear_store(ImageFormat::B8G8R8A8Unorm, SampleCount::X1, None));

        let color_binding = ColorTargetBinding::from_view(acquired_image.view, ImageLayout::Attachment)
            .with_clear(ClearColor::ColorFloat([0.1, 0.1, 0.1, 1.0]));

        let render_targets = RenderTargets::colors_only(render_config, smallvec![color_binding]);

        {
            let set = ShaderObjectSet::new(vec![state.frag, state.vert], None);
            let mut pass = cmd_record.begin_rendering(&render_targets)?;

            let dynamic_state = DynamicState {
                viewport: Some(Viewport::from_extent(acquired_image.extent[0], acquired_image.extent[1])),
                scissor: Some(RenderArea::from_extent(acquired_image.extent)),
                rasterizer_discard_enable: Some(false),
                cull_mode: Some(CullMode::None),
                front_face: Some(FrontFace::CounterClockwise),
                primitive_topology: Some(PrimitiveTopology::TriangleList),
                primitive_restart_enable: Some(false),
                depth_test_enable: Some(false),
                depth_write_enable: Some(false),
                depth_compare_op: Some(CompareOp::Less),
                depth_bias_enable: Some(false),
                stencil_test_enable: Some(false),
                polygon_mode: Some(PolygonMode::Fill),
                rasterization_samples: Some(SampleCount::X1),
                alpha_to_coverage_enable: Some(false),
                logic_op_enable: Some(false),
                color_blend_enables: Some(smallvec![false]),
                color_blend_equations: Some(smallvec![ColorBlendAttachment::disabled()]),
                color_write_masks: Some(smallvec![ColorComponents::all()]),
                ..Default::default()
            };

            pass.set_dynamic_state(&dynamic_state);
            pass.bind_shader_object_set(&set)?;
            pass.set_vertex_input(&state.layout);
            pass.bind_vertex_buffer(0, &state.vertex_buffer, 0)?;
            pass.draw(3, 1, 0, 0);
        }

        cmd_record.pipeline_barrier(&[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Attachment, acquired_image.sync.desired_layout)
                .with_src(SyncPoint::COLOR_ATTACHMENT_WRITE)
                .with_dst(acquired_image.sync.desired_syncpoint),
        ])?;

        Ok(TestStatus::Pass)
    }
}
