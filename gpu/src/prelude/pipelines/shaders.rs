use ash::vk;
use shaderc::{ShaderKind, SourceLanguage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShaderStage {
    Vertex,
    Fragment,
    Compute,
}

impl From<ShaderStage> for ShaderKind {
    fn from(stage: ShaderStage) -> Self {
        match stage {
            ShaderStage::Vertex   => ShaderKind::Vertex,
            ShaderStage::Fragment => ShaderKind::Fragment,
            ShaderStage::Compute  => ShaderKind::Compute,
        }
    }
}

impl From<ShaderStage> for vk::ShaderStageFlags {
    fn from(stage: ShaderStage) -> Self {
        match stage {
            ShaderStage::Vertex   => vk::ShaderStageFlags::VERTEX,
            ShaderStage::Fragment => vk::ShaderStageFlags::FRAGMENT,
            ShaderStage::Compute  => vk::ShaderStageFlags::COMPUTE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShaderLanguage {
    Glsl,
    Hlsl,
    Wgsl,
    Slang,
}

impl ShaderLanguage {
    #[must_use]
    pub fn from_path(path: &std::path::Path) -> Option<Self> {
        match path.extension()?.to_ascii_lowercase().to_str()? {
            "glsl" | "vert" | "frag" | "comp" => Some(Self::Glsl),
            "hlsl" => Some(Self::Hlsl),
            "wgsl" => Some(Self::Wgsl),
            "slang" => Some(Self::Slang),
            _ => None,
        }
    }
}

impl TryFrom<ShaderLanguage> for SourceLanguage {
    type Error = ();

    fn try_from(value: ShaderLanguage) -> Result<Self, Self::Error> {
        match value {
            ShaderLanguage::Glsl => Ok(SourceLanguage::GLSL),
            ShaderLanguage::Hlsl => Ok(SourceLanguage::HLSL),
            _ => Err(())
        }
    }
}

