use graphics::{
    core::{
        device::features::Features,
        pipelines::{
            layout::{PipelineLayout, PipelineLayoutBuilder},
            raster::{GraphicsPipeline, GraphicsPipelineBuilder},
            shaders::{binary::ShaderBinary, compile::{Compiler, ShaderCompiler}, source::ShaderSource},
        },
        resources::{
            buffer::Buffer,
            descriptor::{pool::DescriptorPool, set::DescriptorSet},
        },
    },
};
use runtime_macros::gfx_test;
use smallvec::smallvec;

use crate::gfx_test::*;

const VERT_SRC: &str = r#"
#version 450
void main() {
    vec2 positions[3] = vec2[](
        vec2(-1.0,  1.0),
        vec2( 1.0,  1.0),
        vec2( 0.0, -1.0)
    );
    gl_Position = vec4(positions[gl_VertexIndex], 0.0, 1.0);
}
"#;

const FRAG_SRC: &str = r#"
#version 450
layout(set = 0, binding = 0) uniform ColorData {
    vec4 color;
} ubo;
layout(location = 0) out vec4 outColor;
void main() {
    outColor = ubo.color;
}
"#;

struct State {
    pipeline: GraphicsPipelineHandle,
    layout: PipelineLayoutHandle,
    _pool: DescriptorPoolHandle,
    descriptor_set: DescriptorSetHandle,
    _uniform_buffer: BufferHandle,
}

#[gfx_test]
#[derive(Default)]
pub struct DescriptorTest {
    state: Option<State>,
}

impl GfxTest for DescriptorTest {
    fn name(&self) -> &str { "DescriptorTest" }

    fn required_features(&self) -> Features { Features::empty() }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        // Uniform buffer holding a solid red color
        let uniform_buffer = Buffer::new(ctx, &BufferDescription {
            name: Some("UBO Color".to_string()),
            size: std::mem::size_of::<[f32; 4]>() as u64,
            minimum_alignment: None,
            buffer_usage: BufferUsage::UNIFORM_BUFFER,
            memory_usage: MemoryUsage::CpuToGpu,
            memory_flags: MemoryFlags::NONE,
        })?;

        ctx.resources.buffers.with(&uniform_buffer, |b| {
            b.memory_guard().write_slice::<f32>(0, &[1.0, 0.0, 0.0, 1.0])
        })??;

        // Layout: set 0, binding 0 = uniform buffer (fragment stage)
        let layout = PipelineLayout::new(ctx, &PipelineLayoutBuilder::new()
            .set([DescriptorBinding {
                binding: 0,
                descriptor_type: DescriptorType::UniformBuffer,
                count: 1,
                stages: ShaderStages::FRAGMENT,
                flags: DescriptorBindingFlags::empty(),
            }])
            .build())?;

        // Pool with one uniform buffer slot
        let pool = DescriptorPool::new(ctx, &DescriptorPoolInfo {
            max_sets: 1,
            pool_sizes: vec![DescriptorPoolSize {
                descriptor_type: DescriptorType::UniformBuffer,
                count: 1,
            }],
            allow_individual_free: false,
            update_after_bind: false,
            name: Some("Descriptor Test Pool".to_string()),
        })?;

        let descriptor_set = DescriptorSet::new(ctx, &DescriptorSetInfo {
            pool,
            layout,
            set_index: 0,
            name: Some("Color UBO Set".to_string()),
        })?;

        ctx.resources.descriptor_sets.with(&descriptor_set, |s| {
            s.update(ctx, &[DescriptorWrite::UniformBuffer {
                binding: 0,
                array_element: 0,
                buffer: uniform_buffer,
                offset: 0,
                range: std::mem::size_of::<[f32; 4]>() as u64,
            }]);
        })?;

        // Compile shaders and build pipeline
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
            .rendering(PipelineRenderingInfo::new().with_color(ImageFormat::B8G8R8A8Unorm))
            .no_depth_stencil()
            .build();
        let pipeline = GraphicsPipeline::new(ctx, &pipeline_info, &[&vert, &frag], None)?;

        ctx.resources.buffers.destroy(uniform_buffer, 0)?;
        ctx.resources.pipeline_layouts.destroy(layout, 0)?;
        ctx.resources.descriptor_pools.destroy(pool, 0)?;
        ctx.resources.descriptor_sets.destroy(descriptor_set, 0)?;
        ctx.resources.graphics_pipelines.destroy(pipeline, 0)?;

        self.state = Some(State { pipeline, layout, _pool: pool, descriptor_set, _uniform_buffer: uniform_buffer });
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
                .with_src(PipelineStages::TOP_OF_PIPE, AccessFlags::NONE)
                .with_dst(PipelineStages::COLOR_ATTACHMENT_OUTPUT, AccessFlags::COLOR_ATTACHMENT_WRITE),
        ])?;

        let render_config = RenderConfig::empty(
            RenderParams::single_layer(RenderArea::from_extent(acquired_image.extent)),
        ).with_color(ColorAttachmentConfig::clear_store(ImageFormat::B8G8R8A8Unorm, SampleCount::X1, None));

        let color_binding = ColorTargetBinding::from_view(acquired_image.view, ImageLayout::Attachment)
            .with_clear(ClearColor::ColorFloat([0.0, 0.0, 0.0, 1.0]));

        let render_targets = RenderTargets::colors_only(render_config, smallvec![color_binding]);

        let dynamic_state = DynamicState {
            viewport: Some(Viewport::from_extent(acquired_image.extent[0], acquired_image.extent[1])),
            scissor: Some(RenderArea::from_extent(acquired_image.extent)),
            ..Default::default()
        };

        {
            let mut pass = cmd_record.begin_rendering(ctx, &render_targets)?;
            pass.bind_graphics_pipeline(ctx, &state.pipeline)?;
            pass.set_dynamic_state(ctx, &dynamic_state);
            pass.bind_descriptor_sets(ctx, &state.layout, 0, &[state.descriptor_set], &[])?;
            pass.draw(3, 1, 0, 0);
        }

        cmd_record.pipeline_barrier(ctx, &[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Attachment, acquired_image.desired_layout)
                .with_src(PipelineStages::COLOR_ATTACHMENT_OUTPUT, AccessFlags::COLOR_ATTACHMENT_WRITE)
                .with_dst(PipelineStages::TRANSFER, AccessFlags::TRANSFER_READ),
        ])?;

        Ok(TestStatus::Pass)
    }
}
