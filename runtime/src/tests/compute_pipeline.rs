use graphics::{
    core::{
        device::features::Features,
        pipelines::{
            compute::ComputePipeline,
            layout::{PipelineLayout, PipelineLayoutBuilder},
            shaders::{binary::ShaderBinary, compile::{Compiler, ShaderCompiler}, source::ShaderSource},
        },
        resources::{
            descriptor::{pool::DescriptorPool, set::DescriptorSet},
            image::Image,
            image_view::{ImageView, ImageViewCreateInfo},
        },
    },
};
use runtime_macros::gfx_test;

use crate::gfx_test::*;

const COMP_SRC: &str = r#"
#version 450
layout(local_size_x = 16, local_size_y = 16, local_size_z = 1) in;

layout(set = 0, binding = 0, rgba8) uniform writeonly image2D outImage;

void main() {
    ivec2 coord = ivec2(gl_GlobalInvocationID.xy);
    ivec2 size = imageSize(outImage);
    if (coord.x >= size.x || coord.y >= size.y) return;

    float u = float(coord.x) / float(size.x);
    float v = float(coord.y) / float(size.y);
    imageStore(outImage, coord, vec4(u, v, 0.5, 1.0));
}
"#;

const IMG_SIZE: u32 = 512;

struct State {
    pipeline: ComputePipelineHandle,
    layout: PipelineLayoutHandle,
    storage_image: ImageHandle,
    _storage_view: ImageViewHandle,
    _pool: DescriptorPoolHandle,
    descriptor_set: DescriptorSetHandle,
}

#[gfx_test]
#[derive(Default)]
pub struct ComputePipelineTest {
    state: Option<State>,
}

impl GfxTest for ComputePipelineTest {
    fn name(&self) -> &str { "ComputePipeline" }

    fn required_features(&self) -> Features { Features::empty() }

    fn setup(&mut self, ctx: &Arc<Context>) -> anyhow::Result<TestStatus> {
        let storage_image = Image::new(ctx, &ImageDescription {
            name: Some("Compute Output".to_string()),
            image_type: ImageType::new(ImageDimension::D2, 1),
            extent: [IMG_SIZE, IMG_SIZE, 1],
            mip_levels: 1,
            samples: SampleCount::X1,
            format: ImageFormat::R8G8B8A8Unorm,
            tiling: ImageTiling::Optimal,
            initial_layout: ImageLayout::Undefined,
            image_usage: ImageUsage::STORAGE | ImageUsage::COPY_SRC,
            memory_usage: MemoryUsage::GpuOnly,
            memory_flags: MemoryFlags::NONE,
        })?;

        let storage_view = ImageView::new(storage_image, ctx, &ImageViewCreateInfo {
            name_override: Some("Compute Output View".to_string()),
            image_type_override: None,
            base_mip: 0,
            mip_count: None,
            base_layer: 0,
            layer_count: None,
        })?;

        let layout = PipelineLayout::new(ctx, &PipelineLayoutBuilder::new()
            .set([DescriptorBinding {
                binding: 0,
                descriptor_type: DescriptorType::StorageImage,
                count: 1,
                stages: ShaderStages::COMPUTE,
                flags: DescriptorBindingFlags::empty(),
            }])
            .build())?;

        let pool = DescriptorPool::new(ctx, &DescriptorPoolInfo {
            max_sets: 1,
            pool_sizes: vec![DescriptorPoolSize {
                descriptor_type: DescriptorType::StorageImage,
                count: 1,
            }],
            allow_individual_free: false,
            update_after_bind: false,
            name: Some("Compute Pool".to_string()),
        })?;

        let descriptor_set = DescriptorSet::new(ctx, &DescriptorSetInfo {
            pool,
            layout,
            set_index: 0,
            name: Some("Compute Descriptor Set".to_string()),
        })?;

        ctx.resources.descriptor_sets.with(&descriptor_set, |s| {
            s.update(ctx, &[DescriptorWrite::StorageImage {
                binding: 0,
                array_element: 0,
                view: storage_view,
                layout: ImageLayout::General,
            }]);
        })?;

        let compiler = ShaderCompiler::new();
        let comp_ir = compiler.compile(
            &ShaderSource::new(ShaderStage::Compute, ShaderLanguage::Glsl).code(COMP_SRC),
        )?;
        let comp = ShaderBinary::from_ir(ctx, comp_ir)?;

        let pipeline_info = ComputePipelineBuilder::new(layout)
            .build_with_name("Compute Pipeline pipeline");
        let pipeline = ComputePipeline::new(ctx, &pipeline_info, &comp, None)?;

        ctx.resources.pipeline_layouts.destroy(layout, 0)?;
        ctx.resources.descriptor_pools.destroy(pool, 0)?;
        ctx.resources.descriptor_sets.destroy(descriptor_set, 0)?;
        ctx.resources.compute_pipelines.destroy(pipeline, 0)?;
        ctx.resources.images.destroy(storage_image, 0)?;
        ctx.resources.image_views.destroy(storage_view, 0)?;

        self.state = Some(State { pipeline, layout, storage_image, _storage_view: storage_view, _pool: pool, descriptor_set });
        Ok(TestStatus::Pass)
    }

    fn render(
        &mut self,
        cmd: &mut Recording,
        acquired_image: &AcquiredImage,
    ) -> anyhow::Result<TestStatus> {
        let state = self.state.as_ref().unwrap();

        cmd.pipeline_barrier(&[
            ImageBarrier::new(state.storage_image, Aspect::Color)
                .with_layouts(ImageLayout::Undefined, ImageLayout::General)
                .with_src(SyncPoint::NONE)
                .with_dst(SyncPoint::new(PipelineStages::COMPUTE_SHADER, AccessFlags::SHADER_WRITE)),
        ])?;

        {
            let mut pass = cmd.begin_compute()?;
            pass.bind_pipeline(&state.pipeline)?;
            pass.bind_descriptor_sets(&state.layout, 0, &[state.descriptor_set], &[])?;
            pass.dispatch(IMG_SIZE / 16, IMG_SIZE / 16, 1);
        }
        cmd.pipeline_barrier(&[
            ImageBarrier::new(state.storage_image, Aspect::Color)
                .with_layouts(ImageLayout::General, ImageLayout::CopySrc)
                .with_src(SyncPoint::new(PipelineStages::COMPUTE_SHADER, AccessFlags::SHADER_WRITE))
                .with_dst(SyncPoint::TRANSFER_READ),
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::Undefined, ImageLayout::CopyDst)
                .with_src(acquired_image.sync.acquire_syncpoint)
                .with_dst(SyncPoint::TRANSFER_WRITE),
        ])?;

        cmd.blit_image(BlitImageInfo {
            src: &state.storage_image,
            src_layout: ImageLayout::CopySrc,
            dst: &acquired_image.image,
            dst_layout: ImageLayout::CopyDst,
            regions: &[BlitRegion::color([IMG_SIZE, IMG_SIZE], acquired_image.extent)],
            filter: BlitFilter::Linear,
        })?;

        cmd.pipeline_barrier(&[
            ImageBarrier::new(acquired_image.image, Aspect::Color)
                .with_layouts(ImageLayout::CopyDst, acquired_image.sync.desired_layout)
                .with_src(SyncPoint::TRANSFER_WRITE)
                .with_dst(acquired_image.sync.desired_syncpoint),
        ])?;

        Ok(TestStatus::Pass)
    }
}

