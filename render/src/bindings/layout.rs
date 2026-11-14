use std::sync::Arc;

use gpu::{
    context::Context,
    core::resources::descriptor::layout::DescriptorSetLayout,
    prelude::*,
};

use super::{BindingError, Slot};
use crate::ResourceManager;

pub struct BindGroupLayout {
    ctx:    Arc<Context>,
    handle: DescriptorSetLayoutHandle,
    slot:   Slot,
}

impl BindGroupLayout {
    pub fn new(
        rm:       &ResourceManager,
        slot:     Slot,
        bindings: impl IntoIterator<Item = DescriptorBinding>,
        name:     &str,
    ) -> Result<Self, BindingError> {
        create(rm, slot, bindings, Some(name))
    }

    pub fn unnamed(
        rm:       &ResourceManager,
        slot:     Slot,
        bindings: impl IntoIterator<Item = DescriptorBinding>,
    ) -> Result<Self, BindingError> {
        create(rm, slot, bindings, None)
    }

    pub fn share(&self) -> Result<Self, ArenaError> {
        let handle = self.ctx.resources.descriptor_set_layouts.share(&self.handle)?;
        Ok(Self { ctx: Arc::clone(&self.ctx), handle, slot: self.slot })
    }

    #[inline] #[must_use]
    pub fn slot(&self) -> Slot { self.slot }

    #[inline] #[must_use]
    pub fn handle(&self) -> DescriptorSetLayoutHandle { self.handle }

    pub fn bindings(&self) -> Result<Vec<DescriptorBinding>, ArenaError> {
        self.ctx.resources.descriptor_set_layouts.with(&self.handle, |l| l.bindings().to_vec())
    }
}

impl Drop for BindGroupLayout {
    fn drop(&mut self) {
        let _ = self.ctx.resources.descriptor_set_layouts.release(self.handle);
    }
}


fn create(
    rm:       &ResourceManager,
    slot:     Slot,
    bindings: impl IntoIterator<Item = DescriptorBinding>,
    name:     Option<&str>,
) -> Result<BindGroupLayout, BindingError> {
    let handle = DescriptorSetLayout::new(&rm.ctx, bindings, name.map(String::from))?;
    Ok(BindGroupLayout { ctx: Arc::clone(&rm.ctx), handle, slot })
}

