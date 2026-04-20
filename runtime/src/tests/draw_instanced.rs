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

const GRID_SIZE: usize = 6;
const INSTANCE_COUNT: u32 = (GRID_SIZE * GRID_SIZE) as u32;
const INDEX_COUNT: u32 = 3;

const VERT_SRC: &str = r#"
#version 450
layout(set = 0, binding = 0) readonly buffer VertexBuffer {
    vec2 positions[];
};
layout(set = 0, binding = 1) readonly buffer InstanceBuffer {
    vec2 offsets[];
};
void main() {
    gl_Position = vec4(positions[gl_VertexIndex] + offsets[gl_InstanceIndex], 0.0, 1.0);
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
    _instance_ssbo: BufferHandle,
    index_buffer: BufferHandle,
}

#[gfx_test]
#[derive(Default)]
pub struct DrawInstanced {
    state: Option<State>,
}

impl GfxTest for DrawInstanced {
    fn name(&self) -> &str { "DrawInstanced" }

    fn required_features(&self) -> Features { Features::empty() }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        let vertex_data: Vec<f32> = vec![
             0.00,  0.10,
            -0.08, -0.05,
             0.08, -0.05,
        ];

        let vertex_ssbo = Buffer::new(ctx, &BufferDescription {
            name: Some("InstancedVertices".to_string()),
            size: (vertex_data.len() * std::mem::size_of::<f32>()) as u64,
            minimum_alignment: None,
            buffer_usage: BufferUsage::STORAGE_BUFFER,
            memory_usage: MemoryUsage::CpuToGpu,
            memory_flags: MemoryFlags::NONE,
        })?;

        ctx.resources.buffers.with(&vertex_ssbo, |b| {
            b.memory_guard().write_slice::<f32>(0, &vertex_data)
        })??;

        let mut instance_offsets: Vec<f32> = Vec::with_capacity(INSTANCE_COUNT as usize * 2);
        for row in 0..GRID_SIZE {
            for col in 0..GRID_SIZE {
                let x = -0.75 + col as f32 * (1.5 / (GRID_SIZE - 1) as f32);
                let y = -0.75 + row as f32 * (1.5 / (GRID_SIZE - 1) as f32);
                instance_offsets.push(x);
                instance_offsets.push(y);
            }
        }

        let instance_ssbo = Buffer::new(ctx, &BufferDescription {
            name: Some("InstanceOffsets".to_string()),
            size: (instance_offsets.len() * std::mem::size_of::<f32>()) as u64,
            minimum_alignment: None,
            buffer_usage: BufferUsage::STORAGE_BUFFER,
            memory_usage: MemoryUsage::CpuToGpu,
            memory_flags: MemoryFlags::NONE,
        })?;

        ctx.resources.buffers.with(&instance_ssbo, |b| {
            b.memory_guard().write_slice::<f32>(0, &instance_offsets)
        })??;

        let indices: Vec<u32> = vec![0, 1, 2];

        let index_buffer = Buffer::new(ctx, &BufferDescription {
            name: Some("InstancedIndices".to_string()),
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
            .set([
                DescriptorBinding {
                    binding: 0,
                    descriptor_type: DescriptorType::StorageBuffer,
                    count: 1,
                    stages: ShaderStages::VERTEX,
                    flags: DescriptorBindingFlags::empty(),
                },
                DescriptorBinding {
                    binding: 1,
                    descriptor_type: DescriptorType::StorageBuffer,
                    count: 1,
                    stages: ShaderStages::VERTEX,
                    flags: DescriptorBindingFlags::empty(),
                },
            ])
            .build())?;

        let pool = DescriptorPool::new(ctx, &DescriptorPoolInfo {
            max_sets: 1,
            pool_sizes: vec![DescriptorPoolSize {
                descriptor_type: DescriptorType::StorageBuffer,
                count: 2,
            }],
            allow_individual_free: false,
            update_after_bind: false,
            name: Some("Pool".to_string()),
        })?;

        let descriptor_set = DescriptorSet::new(ctx, &DescriptorSetInfo {
            pool,
            layout,
            set_index: 0,
            name: Some("Instanced Set".to_string()),
        })?;

        ctx.resources.descriptor_sets.with(&descriptor_set, |s| {
            s.update(ctx, &[
                DescriptorWrite::StorageBuffer {
                    binding: 0,
                    array_element: 0,
                    buffer: vertex_ssbo,
                    offset: 0,
                    range: (vertex_data.len() * std::mem::size_of::<f32>()) as u64,
                },
                DescriptorWrite::StorageBuffer {
                    binding: 1,
                    array_element: 0,
                    buffer: instance_ssbo,
                    offset: 0,
                    range: (instance_offsets.len() * std::mem::size_of::<f32>()) as u64,
                },
            ]);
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
        ctx.resources.buffers.destroy(instance_ssbo, 0)?;
        ctx.resources.buffers.destroy(index_buffer, 0)?;
        ctx.resources.pipeline_layouts.destroy(layout, 0)?;
        ctx.resources.descriptor_pools.destroy(pool, 0)?;
        ctx.resources.descriptor_sets.destroy(descriptor_set, 0)?;
        ctx.resources.graphics_pipelines.destroy(pipeline, 0)?;

        self.state = Some(State { pipeline, layout, _pool: pool, descriptor_set, _vertex_ssbo: vertex_ssbo, _instance_ssbo: instance_ssbo, index_buffer });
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
            pass.draw_indexed(INDEX_COUNT, INSTANCE_COUNT, 0, 0, 0);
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

