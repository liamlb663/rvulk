use ash::vk;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VertexInputRate {
    Vertex,
    Instance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VertexFormat {
    Float,
    Vec2,
    Vec3,
    Vec4,
    Uint,
    UVec2,
    UVec3,
    UVec4,
    Int,
    IVec2,
    IVec3,
    IVec4,
}

impl From<VertexFormat> for vk::Format {
    fn from(f: VertexFormat) -> Self {
        match f {
            VertexFormat::Float => vk::Format::R32_SFLOAT,
            VertexFormat::Vec2  => vk::Format::R32G32_SFLOAT,
            VertexFormat::Vec3  => vk::Format::R32G32B32_SFLOAT,
            VertexFormat::Vec4  => vk::Format::R32G32B32A32_SFLOAT,
            VertexFormat::Uint  => vk::Format::R32_UINT,
            VertexFormat::UVec2 => vk::Format::R32G32_UINT,
            VertexFormat::UVec3 => vk::Format::R32G32B32_UINT,
            VertexFormat::UVec4 => vk::Format::R32G32B32A32_UINT,
            VertexFormat::Int   => vk::Format::R32_SINT,
            VertexFormat::IVec2 => vk::Format::R32G32_SINT,
            VertexFormat::IVec3 => vk::Format::R32G32B32_SINT,
            VertexFormat::IVec4 => vk::Format::R32G32B32A32_SINT,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VertexBindingDescription {
    pub binding: u32,
    pub stride: u32,
    pub input_rate: VertexInputRate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VertexAttributeDescription {
    pub location: u32,
    pub binding: u32,
    pub format: VertexFormat,
    pub offset: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct VertexLayout {
    pub bindings: Vec<VertexBindingDescription>,
    pub attributes: Vec<VertexAttributeDescription>,
}

pub struct VertexLayoutBuilder {
    bindings: Vec<VertexBindingDescription>,
    attributes: Vec<VertexAttributeDescription>,
}

impl VertexLayout {
    #[must_use]
    pub fn builder() -> VertexLayoutBuilder {
        VertexLayoutBuilder { bindings: Vec::new(), attributes: Vec::new() }
    }

    #[must_use]
    pub fn extend(mut self, other: VertexLayout) -> Self {
        self.bindings.extend(other.bindings);
        self.attributes.extend(other.attributes);
        self
    }

    pub(crate) fn to_vk_bindings_2ext(&self) -> Vec<vk::VertexInputBindingDescription2EXT<'_>> {
        self.bindings.iter().map(|b| {
            vk::VertexInputBindingDescription2EXT::default()
                .binding(b.binding)
                .stride(b.stride)
                .input_rate(match b.input_rate {
                    VertexInputRate::Vertex   => vk::VertexInputRate::VERTEX,
                    VertexInputRate::Instance => vk::VertexInputRate::INSTANCE,
                })
                .divisor(1)
        }).collect()
    }

    pub(crate) fn to_vk_attributes_2ext(&self) -> Vec<vk::VertexInputAttributeDescription2EXT<'_>> {
        self.attributes.iter().map(|a| {
            vk::VertexInputAttributeDescription2EXT::default()
                .location(a.location)
                .binding(a.binding)
                .format(a.format.into())
                .offset(a.offset)
        }).collect()
    }

    pub(crate) fn to_vk_bindings(&self) -> Vec<vk::VertexInputBindingDescription> {
        self.bindings.iter().map(|b| {
            vk::VertexInputBindingDescription::default()
                .binding(b.binding)
                .stride(b.stride)
                .input_rate(match b.input_rate {
                    VertexInputRate::Vertex   => vk::VertexInputRate::VERTEX,
                    VertexInputRate::Instance => vk::VertexInputRate::INSTANCE,
                })
        }).collect()
    }

    pub(crate) fn to_vk_attributes(&self) -> Vec<vk::VertexInputAttributeDescription> {
        self.attributes.iter().map(|a| {
            vk::VertexInputAttributeDescription::default()
                .location(a.location)
                .binding(a.binding)
                .format(a.format.into())
                .offset(a.offset)
        }).collect()
    }
}

impl VertexLayoutBuilder {
    #[must_use]
    pub fn binding(mut self, binding: u32, stride: u32, input_rate: VertexInputRate) -> Self {
        self.bindings.push(VertexBindingDescription { binding, stride, input_rate });
        self
    }

    #[must_use]
    pub fn attribute(mut self, location: u32, binding: u32, format: VertexFormat, offset: u32) -> Self {
        self.attributes.push(VertexAttributeDescription { location, binding, format, offset });
        self
    }

    #[must_use]
    pub fn build(self) -> VertexLayout {
        VertexLayout { bindings: self.bindings, attributes: self.attributes }
    }
}

pub trait HasVertexLayout {
    fn vertex_layout() -> VertexLayout;
}

