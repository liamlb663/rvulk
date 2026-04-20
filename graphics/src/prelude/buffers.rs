use ash::vk;
use bitflags::bitflags;

use crate::prelude::*;

bitflags! {
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct BufferUsage: u32 {
        const NONE           = 0;
        const COPY_SRC       = 1 << 0;
        const COPY_DST       = 1 << 1;
        const UNIFORM_TEXEL  = 1 << 2;
        const STORAGE_TEXEL  = 1 << 3;
        const UNIFORM_BUFFER = 1 << 4;
        const STORAGE_BUFFER = 1 << 5;
        const INDEX_BUFFER   = 1 << 6;
        const VERTEX_BUFFER  = 1 << 7;
    }
}

impl From<BufferUsage> for vk::BufferUsageFlags {
    fn from(u: BufferUsage) -> Self {
        let mut out = vk::BufferUsageFlags::empty();
        if u.contains(BufferUsage::COPY_SRC)        { out |= vk::BufferUsageFlags::TRANSFER_SRC; }
        if u.contains(BufferUsage::COPY_DST)        { out |= vk::BufferUsageFlags::TRANSFER_DST; }
        if u.contains(BufferUsage::UNIFORM_TEXEL)   { out |= vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER; }
        if u.contains(BufferUsage::STORAGE_TEXEL)   { out |= vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER; }
        if u.contains(BufferUsage::UNIFORM_BUFFER)  { out |= vk::BufferUsageFlags::UNIFORM_BUFFER; }
        if u.contains(BufferUsage::STORAGE_BUFFER)  { out |= vk::BufferUsageFlags::STORAGE_BUFFER; }
        if u.contains(BufferUsage::INDEX_BUFFER)    { out |= vk::BufferUsageFlags::INDEX_BUFFER; }
        if u.contains(BufferUsage::VERTEX_BUFFER)   { out |= vk::BufferUsageFlags::VERTEX_BUFFER; }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexType {
    U16,
    U32,
}

impl From<IndexType> for vk::IndexType {
    fn from(t: IndexType) -> Self {
        match t {
            IndexType::U16 => vk::IndexType::UINT16,
            IndexType::U32 => vk::IndexType::UINT32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferDescription {
    pub name: Option<String>,
    pub size: u64,
    pub minimum_alignment: Option<u64>,

    pub buffer_usage: BufferUsage,
    pub memory_usage: MemoryUsage,
    pub memory_flags: MemoryFlags,
}

