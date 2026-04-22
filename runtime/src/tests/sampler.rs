use graphics::core::{
    device::features::Features,
    pipelines::{
        compute::ComputePipeline,
        layout::{PipelineLayout, PipelineLayoutBuilder},
        raster::{GraphicsPipeline, GraphicsPipelineBuilder},
        shaders::{binary::ShaderBinary, compile::{Compiler, ShaderCompiler}, source::ShaderSource},
    },
    resources::{
        image::Image,
        image_view::{ImageView, ImageViewCreateInfo},
        sampler::Sampler,
        descriptor::{pool::DescriptorPool, set::DescriptorSet},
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
layout(set = 0, binding = 0) uniform sampler2D tex;
layout(location = 0) out vec4 outColor;
void main() {
    outColor = texture(tex, vec2(0.5, 0.5));
}
"#;

// Writes a solid green pixel into a 1x1 storage image
const COMP_SRC: &str = r#"
#version 450
layout(set = 0, binding = 0, rgba8) uniform writeonly image2D outImage;
layout(local_size_x = 1, local_size_y = 1) in;
void main() {
    imageStore(outImage, ivec2(0, 0), vec4(0.0, 1.0, 0.0, 1.0));
}
"#;

struct State {
    compute_pipeline: ComputePipelineHandle,
    compute_layout:   PipelineLayoutHandle,
    compute_set:      DescriptorSetHandle,
    _compute_pool:    DescriptorPoolHandle,

    pipeline:         GraphicsPipelineHandle,
    gfx_layout:       PipelineLayoutHandle,
    gfx_set:          DescriptorSetHandle,
    _gfx_pool:        DescriptorPoolHandle,

    texture:          ImageHandle,
    _texture_view:    ImageViewHandle,
    _sampler:         SamplerHandle,
}

#[gfx_test]
#[derive(Default)]
pub struct SamplerTest {
    state: Option<State>,
}

impl GfxTest for SamplerTest {
    fn name(&self) -> &str { "Sampler" }

    fn required_features(&self) -> Features { Features::empty() }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        let compiler = ShaderCompiler::new();

        let texture = Image::new(ctx, &ImageDescription {
            name: Some("Sampler Test Texture".into()),
            image_type: ImageType::new(ImageDimension::D2, 1),
            extent: [1, 1, 1],
            mip_levels: 1,
            samples: SampleCount::X1,
            format: ImageFormat::R8G8B8A8Unorm,
            tiling: ImageTiling::Optimal,
            initial_layout: ImageLayout::Undefined,
            image_usage: ImageUsage::STORAGE | ImageUsage::SAMPLED,
            memory_usage: MemoryUsage::GpuOnly,
            memory_flags: MemoryFlags::NONE,
        })?;

        let texture_view = ImageView::new(texture, ctx, &ImageViewCreateInfo {
            name_override: Some("Sampler Texture View".into()),
            image_type_override: None,
            base_mip: 0,
            mip_count: None,
            base_layer: 0,
            layer_count: None,
        })?;

        let sampler = Sampler::new(ctx, &SamplerInfo::linear_repeat().name("Sampler sampler"))?;

        // Compute layout: storage image write
        let compute_layout = PipelineLayout::new(ctx, &PipelineLayoutBuilder::new()
            .set([DescriptorBinding {
                binding: 0,
                descriptor_type: DescriptorType::StorageImage,
                count: 1,
                stages: ShaderStages::COMPUTE,
                flags: DescriptorBindingFlags::empty(),
            }])
            .build())?;

        let compute_pool = DescriptorPool::new(ctx, &DescriptorPoolInfo {
            max_sets: 1,
            pool_sizes: vec![DescriptorPoolSize { descriptor_type: DescriptorType::StorageImage, count: 1 }],
            allow_individual_free: false,
            update_after_bind: false,
            name: Some("Sampler Compute Pool".into()),
        })?;

        let compute_set = DescriptorSet::new(ctx, &DescriptorSetInfo {
            pool: compute_pool,
            layout: compute_layout,
            set_index: 0,
            name: Some("Sampler Compute Set".into()),
        })?;

        ctx.resources.descriptor_sets.with(&compute_set, |s| {
            s.update(ctx, &[DescriptorWrite::StorageImage {
                binding: 0,
                array_element: 0,
                view: texture_view,
                layout: ImageLayout::General,
            }]);
        })?;

        let comp_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Compute, ShaderLanguage::Glsl).code(COMP_SRC),
        )?;
        let comp = ShaderBinary::from_ir(ctx, comp_ir)?;
        let pipeline_info = ComputePipelineBuilder::new(compute_layout)
            .build_with_name("Sampler Test Compute Pipeline");
        let compute_pipeline = ComputePipeline::new(ctx, &pipeline_info, &comp, None)?;

        let gfx_layout = PipelineLayout::new(ctx, &PipelineLayoutBuilder::new()
            .set([DescriptorBinding {
                binding: 0,
                descriptor_type: DescriptorType::CombinedImageSampler,
                count: 1,
                stages: ShaderStages::FRAGMENT,
                flags: DescriptorBindingFlags::empty(),
            }])
            .build())?;

        let gfx_pool = DescriptorPool::new(ctx, &DescriptorPoolInfo {
            max_sets: 1,
            pool_sizes: vec![DescriptorPoolSize { descriptor_type: DescriptorType::CombinedImageSampler, count: 1 }],
            allow_individual_free: false,
            update_after_bind: false,
            name: Some("Sampler Gfx Pool".into()),
        })?;

        let gfx_set = DescriptorSet::new(ctx, &DescriptorSetInfo {
            pool: gfx_pool,
            layout: gfx_layout,
            set_index: 0,
            name: Some("Sampler Gfx Set".into()),
        })?;

        ctx.resources.descriptor_sets.with(&gfx_set, |s| {
            s.update(ctx, &[DescriptorWrite::CombinedImageSampler {
                binding: 0,
                array_element: 0,
                sampler,
                view: texture_view,
                layout: ImageLayout::ReadOnly,
            }]);
        })?;

        let vert_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Vertex, ShaderLanguage::Glsl).code(VERT_SRC),
        )?;
        let frag_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Fragment, ShaderLanguage::Glsl).code(FRAG_SRC),
        )?;
        let vert = ShaderBinary::from_ir(ctx, vert_ir)?;
        let frag = ShaderBinary::from_ir(ctx, frag_ir)?;

        let gfx_pipeline_info = GraphicsPipelineBuilder::new(gfx_layout)
            .rendering(PipelineRenderingInfo::new().with_color(ImageFormat::B8G8R8A8Unorm))
            .no_depth_stencil()
            .build();
        let pipeline = GraphicsPipeline::new(ctx, &gfx_pipeline_info, &[&vert, &frag], None)?;

        ctx.resources.graphics_pipelines.destroy(pipeline, 0)?;
        ctx.resources.compute_pipelines.destroy(compute_pipeline, 0)?;
        ctx.resources.pipeline_layouts.destroy(gfx_layout, 0)?;
        ctx.resources.pipeline_layouts.destroy(compute_layout, 0)?;
        ctx.resources.descriptor_sets.destroy(gfx_set, 0)?;
        ctx.resources.descriptor_sets.destroy(compute_set, 0)?;
        ctx.resources.descriptor_pools.destroy(gfx_pool, 0)?;
        ctx.resources.descriptor_pools.destroy(compute_pool, 0)?;
        ctx.resources.image_views.destroy(texture_view, 0)?;
        ctx.resources.images.destroy(texture, 0)?;
        ctx.resources.samplers.destroy(sampler, 0)?;

        self.state = Some(State {
            compute_pipeline,
            compute_layout,
            compute_set,
            _compute_pool: compute_pool,
            pipeline,
            gfx_layout,
            gfx_set,
            _gfx_pool: gfx_pool,
            texture,
            _texture_view: texture_view,
            _sampler: sampler,
        });
        Ok(TestStatus::Pass)
    }

    fn render(
        &mut self,
        cmd: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> anyhow::Result<TestStatus> {
        let state = self.state.as_ref().unwrap();

        cmd.pipeline_barrier(&[
            ImageBarrier::new(state.texture, Aspect::Color)
                .with_layouts(ImageLayout::Undefined, ImageLayout::General)
                .with_src(SyncPoint::NONE)
                .with_dst(SyncPoint::new(PipelineStages::COMPUTE_SHADER, AccessFlags::SHADER_WRITE)),
        ])?;

        {
            let mut pass = cmd.begin_compute()?;
            pass.bind_pipeline(&state.compute_pipeline)?;
            pass.bind_descriptor_sets(&state.compute_layout, 0, &[state.compute_set], &[])?;
            pass.dispatch(1, 1, 1);
        }

        cmd.pipeline_barrier(&[
            ImageBarrier::new(state.texture, Aspect::Color)
                .with_layouts(ImageLayout::General, ImageLayout::ReadOnly)
                .with_src(SyncPoint::new(PipelineStages::COMPUTE_SHADER, AccessFlags::SHADER_WRITE))
                .with_dst(SyncPoint::SHADER_READ),
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Undefined, ImageLayout::Attachment)
                .with_src(acquired_image.sync.acquire_syncpoint)
                .with_dst(SyncPoint::COLOR_ATTACHMENT_WRITE),
        ])?;

        let render_config = RenderConfig::empty(
            RenderParams::single_layer(RenderArea::from_extent(acquired_image.extent)),
        ).with_color(ColorAttachmentConfig::clear_store(ImageFormat::B8G8R8A8Unorm, SampleCount::X1, None));

        let color_binding = ColorTargetBinding::from_view(acquired_image.view, ImageLayout::Attachment)
            .with_clear(ClearColor::ColorFloat([0.0, 0.0, 0.0, 1.0]));

        let render_targets = RenderTargets::colors_only(render_config, smallvec![color_binding]);

        let dynamic_state = DynamicState {
            viewport: Some(Viewport::from_extent(acquired_image.extent[0], acquired_image.extent[1])),
            scissor:  Some(RenderArea::from_extent(acquired_image.extent)),
            ..Default::default()
        };

        {
            let mut pass = cmd.begin_rendering(&render_targets)?;
            pass.bind_graphics_pipeline(&state.pipeline)?;
            pass.set_dynamic_state(&dynamic_state);
            pass.bind_descriptor_sets(&state.gfx_layout, 0, &[state.gfx_set], &[])?;
            pass.draw(3, 1, 0, 0);
        }

        cmd.pipeline_barrier(&[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Attachment, acquired_image.sync.desired_layout)
                .with_src(SyncPoint::COLOR_ATTACHMENT_WRITE)
                .with_dst(acquired_image.sync.desired_syncpoint),
        ])?;

        Ok(TestStatus::Pass)
    }
}

