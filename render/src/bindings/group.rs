use std::sync::Arc;

use smallvec::SmallVec;

use gpu::{context::Context, core::resources::descriptor::set::DescriptorSet, prelude::*};

use super::{BindGroupLayout, BindingError, Slot};
use crate::{ResourceManager, buffers::TypedBuffer, frame::PerFrame};

pub struct BindGroup {
    ctx:    Arc<Context>,
    slot:   Slot,
    layout: DescriptorSetLayoutHandle,
    sets:   SmallVec<[DescriptorSetHandle; 3]>,
    held:   Vec<Held>,
}

impl BindGroup {
    pub fn new(
        rm:     &ResourceManager,
        layout: &BindGroupLayout,
        set:    DescriptorSetHandle,
        write:  impl FnOnce(&mut BindGroupWriter<'_>),
    ) -> Result<Self, BindingError> {
        let mut group = Self::adopt(rm, layout, [set])?;
        group.write_set(layout, 0, false, write)?;
        Ok(group)
    }

    pub fn per_frame(
        rm:     &ResourceManager,
        layout: &BindGroupLayout,
        sets:   impl IntoIterator<Item = DescriptorSetHandle>,
        write:  impl Fn(&mut BindGroupWriter<'_>),
    ) -> Result<Self, BindingError> {
        let mut group = Self::adopt(rm, layout, sets)?;
        let expected = rm.frames_in_flight() as usize;
        if group.sets.len() != expected {
            return Err(BindingError::WrongSetCount { expected, found: group.sets.len() });
        }
        for frame in 0..expected {
            group.write_set(layout, frame, true, &write)?;
        }
        Ok(group)
    }

    #[inline] #[must_use]
    pub fn slot(&self) -> Slot { self.slot }

    #[inline] #[must_use]
    pub fn layout(&self) -> DescriptorSetLayoutHandle { self.layout }

    #[inline] #[must_use]
    pub fn is_per_frame(&self) -> bool { self.sets.len() > 1 }

    #[inline] #[must_use]
    pub fn set(&self, frame_index: usize) -> DescriptorSetHandle {
        self.sets[frame_index % self.sets.len()]
    }

    fn adopt(
        rm:     &ResourceManager,
        layout: &BindGroupLayout,
        sets:   impl IntoIterator<Item = DescriptorSetHandle>,
    ) -> Result<Self, BindingError> {
        let resources = &rm.ctx.resources;
        let sets: SmallVec<[DescriptorSetHandle; 3]> = sets.into_iter().collect();

        let handle = match resources.descriptor_set_layouts.share(&layout.handle()) {
            Ok(handle) => handle,
            Err(e) => {
                for set in sets {
                    let _ = resources.descriptor_sets.release(set);
                }
                return Err(e.into());
            }
        };

        let group = Self {
            ctx:    Arc::clone(&rm.ctx),
            slot:   layout.slot(),
            layout: handle,
            sets,
            held:   Vec::new(),
        };

        for set in &group.sets {
            if resources.descriptor_sets.with(set, DescriptorSet::layout)? != handle {
                return Err(BindingError::WrongSetLayout);
            }
        }
        Ok(group)
    }

    fn write_set(
        &mut self,
        layout:    &BindGroupLayout,
        frame:     usize,
        per_frame: bool,
        write:     impl FnOnce(&mut BindGroupWriter<'_>),
    ) -> Result<(), BindingError> {
        let bindings = layout.bindings()?;

        let mut writer = BindGroupWriter {
            bindings: &bindings,
            frame,
            per_frame,
            writes: Vec::new(),
            held:   Vec::new(),
            error:  None,
        };
        write(&mut writer);

        let finished = writer.finish()?;

        for held in finished.held {
            self.held.push(held.share(&self.ctx)?);
        }

        let set = self.sets[frame];
        self.ctx.resources.descriptor_sets.with(&set, |ds| ds.update(&self.ctx, &finished.writes))?;

        Ok(())
    }
}

impl Drop for BindGroup {
    fn drop(&mut self) {
        let resources = &self.ctx.resources;

        for &set in &self.sets {
            let _ = resources.descriptor_sets.release(set);
        }

        for held in self.held.drain(..) {
            held.release(&self.ctx);
        }

        let _ = resources.descriptor_set_layouts.release(self.layout);
    }
}

pub struct BindGroupWriter<'a> {
    bindings:  &'a [DescriptorBinding],
    frame:     usize,
    per_frame: bool,
    writes:    Vec<DescriptorWrite>,
    held:      Vec<Held>,
    error:     Option<BindingError>,
}

impl BindGroupWriter<'_> {
    #[inline] #[must_use]
    pub fn frame(&self) -> usize { self.frame }

    pub fn per_frame_buffer(&mut self, binding: u32, buffers: &PerFrame<BufferHandle>, offset: u64, range: u64) -> &mut Self {
        if !self.per_frame && buffers.len() > 1 {
            return self.fail(BindingError::PerFrameBufferInStaticGroup(binding));
        }
        self.buffer(binding, *buffers.get(self.frame), offset, range)
    }

    pub fn per_frame_typed<T: Copy>(&mut self, binding: u32, buffers: &PerFrame<TypedBuffer<T>>) -> &mut Self {
        if !self.per_frame && buffers.len() > 1 {
            return self.fail(BindingError::PerFrameBufferInStaticGroup(binding));
        }
        self.buffer(binding, buffers.get(self.frame).handle(), 0, TypedBuffer::<T>::RANGE)
    }

    pub fn buffer(&mut self, binding: u32, buffer: BufferHandle, offset: u64, range: u64) -> &mut Self {
        let (ty, write) = match self.expected(binding) {
            Some(DescriptorType::StorageBuffer) => (
                DescriptorType::StorageBuffer,
                DescriptorWrite::StorageBuffer { binding, array_element: 0, buffer, offset, range },
            ),
            _ => (
                DescriptorType::UniformBuffer,
                DescriptorWrite::UniformBuffer { binding, array_element: 0, buffer, offset, range },
            ),
        };
        self.push(binding, ty, Held::Buffer(buffer), write)
    }

    pub fn image(&mut self, binding: u32, view: ImageViewHandle, sampler: SamplerHandle) -> &mut Self {
        self.push(binding, DescriptorType::CombinedImageSampler, Held::View(view), DescriptorWrite::CombinedImageSampler {
            binding,
            array_element: 0,
            sampler,
            view,
            layout: ImageLayout::ReadOnly,
        });
        if self.error.is_none() {
            self.held.push(Held::Sampler(sampler));
        }
        self
    }

    pub fn sampled_image(&mut self, binding: u32, view: ImageViewHandle) -> &mut Self {
        self.push(binding, DescriptorType::SampledImage, Held::View(view), DescriptorWrite::SampledImage {
            binding,
            array_element: 0,
            view,
            layout: ImageLayout::ReadOnly,
        })
    }

    pub fn storage_image(&mut self, binding: u32, view: ImageViewHandle) -> &mut Self {
        self.push(binding, DescriptorType::StorageImage, Held::View(view), DescriptorWrite::StorageImage {
            binding,
            array_element: 0,
            view,
            layout: ImageLayout::General,
        })
    }

    pub fn sampler(&mut self, binding: u32, sampler: SamplerHandle) -> &mut Self {
        self.push(binding, DescriptorType::Sampler, Held::Sampler(sampler), DescriptorWrite::Sampler {
            binding,
            array_element: 0,
            sampler,
        })
    }

    fn expected(&self, binding: u32) -> Option<DescriptorType> {
        self.bindings.iter().find(|b| b.binding == binding).map(|b| b.descriptor_type)
    }

    fn push(&mut self, binding: u32, found: DescriptorType, held: Held, write: DescriptorWrite) -> &mut Self {
        if self.error.is_some() {
            return self;
        }
        match self.expected(binding) {
            None => return self.fail(BindingError::NoSuchBinding(binding)),
            Some(expected) if expected != found => {
                return self.fail(BindingError::WrongType { binding, expected, found });
            }
            Some(_) => {}
        }
        if self.writes.iter().any(|w| write_binding(w) == binding) {
            return self.fail(BindingError::DuplicateBinding(binding));
        }
        self.held.push(held);
        self.writes.push(write);
        self
    }

    fn fail(&mut self, error: BindingError) -> &mut Self {
        self.error.get_or_insert(error);
        self
    }

    fn finish(self) -> Result<Writes, BindingError> {
        if let Some(error) = self.error {
            return Err(error);
        }
        let unwritten = self.bindings.iter().find(|b| {
            !b.flags.contains(DescriptorBindingFlags::PARTIALLY_BOUND)
                && !self.writes.iter().any(|w| write_binding(w) == b.binding)
        });
        if let Some(b) = unwritten {
            return Err(BindingError::MissingBinding(b.binding));
        }
        Ok(Writes { writes: self.writes, held: self.held })
    }
}

struct Writes {
    writes: Vec<DescriptorWrite>,
    held:   Vec<Held>,
}

fn write_binding(write: &DescriptorWrite) -> u32 {
    match *write {
        DescriptorWrite::UniformBuffer { binding, .. }
        | DescriptorWrite::StorageBuffer { binding, .. }
        | DescriptorWrite::UniformBufferDynamic { binding, .. }
        | DescriptorWrite::StorageBufferDynamic { binding, .. }
        | DescriptorWrite::SampledImage { binding, .. }
        | DescriptorWrite::StorageImage { binding, .. }
        | DescriptorWrite::Sampler { binding, .. }
        | DescriptorWrite::CombinedImageSampler { binding, .. } => binding,
    }
}

#[derive(Clone, Copy)]
enum Held {
    Buffer(BufferHandle),
    View(ImageViewHandle),
    Sampler(SamplerHandle),
}

impl Held {
    fn share(self, ctx: &Context) -> Result<Self, ArenaError> {
        let resources = &ctx.resources;
        Ok(match self {
            Self::Buffer(h)  => Self::Buffer(resources.buffers.share(&h)?),
            Self::View(h)    => Self::View(resources.image_views.share(&h)?),
            Self::Sampler(h) => Self::Sampler(resources.samplers.share(&h)?),
        })
    }

    fn release(self, ctx: &Context) {
        let resources = &ctx.resources;
        let _ = match self {
            Self::Buffer(h)  => resources.buffers.release(h),
            Self::View(h)    => resources.image_views.release(h),
            Self::Sampler(h) => resources.samplers.release(h),
        };
    }
}

