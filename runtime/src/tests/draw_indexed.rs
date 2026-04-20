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

const COLS: usize = 100;
const ROWS: usize = 50;
const VERTEX_COUNT: usize = (COLS + 1) * (ROWS + 1);
const INDEX_COUNT: u32 = (COLS * ROWS * 6) as u32;

const VERT_SRC: &str = r#"
#version 450
layout(set = 0, binding = 0) readonly buffer VertexBuffer {
    vec2 positions[];
};
void main() {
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
    pipeline: GraphicsPipelineHandle,
    layout: PipelineLayoutHandle,
    _pool: DescriptorPoolHandle,
    descriptor_set: DescriptorSetHandle,
    _vertex_ssbo: BufferHandle,
    index_buffer: BufferHandle,
}

#[gfx_test]
#[derive(Default)]
pub struct DrawIndexed {
    state: Option<State>,
}

impl GfxTest for DrawIndexed {
    fn name(&self) -> &str { "DrawIndexed" }

    fn required_features(&self) -> Features { Features::empty() }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        let mut positions: Vec<f32> = Vec::with_capacity(VERTEX_COUNT * 2);
        // Fun little generation to prove vertices are used not just a big plane
        for r in 0..=ROWS {
            for c in 0..=COLS {
                positions.push(-0.9 + c as f32 * (1.8 / COLS as f32));
                positions.push((-0.9 + r as f32 * (1.8 / ROWS as f32)) * (0.75 + 0.25*(c as f32).sin()));
            }
        }

        let vertex_ssbo = Buffer::new(ctx, &BufferDescription {
            name: Some("Vertices".to_string()),
            size: (positions.len() * std::mem::size_of::<f32>()) as u64,
            minimum_alignment: None,
            buffer_usage: BufferUsage::STORAGE_BUFFER,
            memory_usage: MemoryUsage::CpuToGpu,
            memory_flags: MemoryFlags::NONE,
        })?;

        ctx.resources.buffers.with(&vertex_ssbo, |b| {
            b.memory_guard().write_slice::<f32>(0, &positions)
        })??;

        let mut indices: Vec<u32> = Vec::with_capacity(INDEX_COUNT as usize);
        for qr in 0..ROWS {
            for qc in 0..COLS {
                let v00 = (qr * (COLS + 1) + qc) as u32;
                let v10 = v00 + 1;
                let v01 = v00 + (COLS + 1) as u32;
                let v11 = v01 + 1;
                indices.push(v00); indices.push(v10); indices.push(v01);
                indices.push(v10); indices.push(v11); indices.push(v01);
            }
        }

        let index_buffer = Buffer::new(ctx, &BufferDescription {
            name: Some("Indices".to_string()),
            size: (indices.len() * std::mem::size_of::<u32>()) as u64,
            minimum_alignment: None,
            buffer_usage: BufferUsage::INDEX_BUFFER,
            memory_usage: MemoryUsage::CpuToGpu,
            memory_flags: MemoryFlags::NONE,
        })?;

        ctx.resources.buffers.with(&index_buffer, |b| {
            b.memory_guard().write_slice::<u32>(0, &indices)
        })??;

        let layout = PipelineLayout::new(ctx, &PipelineLayoutBuilder::new()
            .set([DescriptorBinding {
                binding: 0,
                descriptor_type: DescriptorType::StorageBuffer,
                count: 1,
                stages: ShaderStages::VERTEX,
                flags: DescriptorBindingFlags::empty(),
            }])
            .build())?;

        let pool = DescriptorPool::new(ctx, &DescriptorPoolInfo {
            max_sets: 1,
            pool_sizes: vec![DescriptorPoolSize {
                descriptor_type: DescriptorType::StorageBuffer,
                count: 1,
            }],
            allow_individual_free: false,
            update_after_bind: false,
            name: Some("Pool".to_string()),
        })?;

        let descriptor_set = DescriptorSet::new(ctx, &DescriptorSetInfo {
            pool,
            layout,
            set_index: 0,
            name: Some("Vertex SSBO Set".to_string()),
        })?;

        ctx.resources.descriptor_sets.with(&descriptor_set, |s| {
            s.update(ctx, &[DescriptorWrite::StorageBuffer {
                binding: 0,
                array_element: 0,
                buffer: vertex_ssbo,
                offset: 0,
                range: (positions.len() * std::mem::size_of::<f32>()) as u64,
            }]);
        })?;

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
            .dynamic_state(
                DynamicStateConfig::CULL_MODE | DynamicStateConfig::SCISSOR | DynamicStateConfig::VIEWPORT
            )
            .build();
        let pipeline = GraphicsPipeline::new(ctx, &pipeline_info, &[&vert, &frag], None)?;

        ctx.resources.buffers.destroy(vertex_ssbo, 0)?;
        ctx.resources.buffers.destroy(index_buffer, 0)?;
        ctx.resources.pipeline_layouts.destroy(layout, 0)?;
        ctx.resources.descriptor_pools.destroy(pool, 0)?;
        ctx.resources.descriptor_sets.destroy(descriptor_set, 0)?;
        ctx.resources.graphics_pipelines.destroy(pipeline, 0)?;

        self.state = Some(State { pipeline, layout, _pool: pool, descriptor_set, _vertex_ssbo: vertex_ssbo, index_buffer });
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
            cull_mode: Some(CullMode::None),
            ..Default::default()
        };

        {
            let mut pass = cmd_record.begin_rendering(ctx, &render_targets)?;
            pass.bind_graphics_pipeline(ctx, &state.pipeline)?;
            pass.set_dynamic_state(ctx, &dynamic_state);
            pass.bind_descriptor_sets(ctx, &state.layout, 0, &[state.descriptor_set], &[])?;
            pass.bind_index_buffer(ctx, &state.index_buffer, 0, IndexType::U32)?;
            pass.draw_indexed(INDEX_COUNT, 1, 0, 0, 0);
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

