use shaderc::{CompileOptions, Compiler as ShadercCompiler, OptimizationLevel, ShaderKind};
use shaderc::Error as ShadercError;

use std::{path::{Path, PathBuf}, sync::{Arc, Mutex, PoisonError}};
use once_cell::sync::OnceCell;

use crate::prelude::*;
use super::{ir::ShaderIr, source::ShaderSource};

#[derive(Debug, thiserror::Error)]
pub enum CompileError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Compilation failed: {0}")]
    Compile(ShadercError),
    #[error("Unknown file extension: {0}")]
    UnknownExtension(PathBuf),
    #[error("Unsupported language: {0:?}")]
    UnsupportedLanguage(ShaderLanguage),
}

/// Shared interface for all shader compiler backends.
pub trait Compiler: Send + Sync {
    fn compile(&self, source: &ShaderSource) -> Result<ShaderIr, CompileError>;
}

fn shaderc_kind(stage: ShaderStage) -> ShaderKind {
    match stage {
        ShaderStage::Vertex   => ShaderKind::Vertex,
        ShaderStage::Fragment => ShaderKind::Fragment,
        ShaderStage::Compute  => ShaderKind::Compute,
    }
}

fn do_compile(
    compiler: &Mutex<ShadercCompiler>,
    source: &ShaderSource,
) -> Result<ShaderIr, CompileError> {
    let compiler = compiler.lock().unwrap_or_else(PoisonError::into_inner);
    let mut opts = CompileOptions::new().map_err(CompileError::Compile)?;

    opts.set_source_language(
        source.language
            .try_into()
            .map_err(|()| CompileError::UnsupportedLanguage(source.language))?
    );

    for (k, v) in &source.defines {
        opts.add_macro_definition(k, v.as_deref());
    }

    let include_dirs = source.include_dirs.clone();
    opts.set_include_callback(move |requested, _ty, requesting, _depth| {
        for dir in &include_dirs {
            let path = dir.join(requested);
            if let Ok(content) = std::fs::read_to_string(&path) {
                return Ok(shaderc::ResolvedInclude {
                    resolved_name: path.to_string_lossy().into_owned(),
                    content,
                });
            }
        }
        if let Some(parent) = Path::new(requesting).parent() {
            let path = parent.join(requested);
            if let Ok(content) = std::fs::read_to_string(&path) {
                return Ok(shaderc::ResolvedInclude {
                    resolved_name: path.to_string_lossy().into_owned(),
                    content,
                });
            }
        }
        Err(format!("Include not found: {requested} (from {requesting})"))
    });

    opts.set_generate_debug_info();
    opts.set_optimization_level(OptimizationLevel::Performance);
    opts.set_target_env(shaderc::TargetEnv::Vulkan, shaderc::EnvVersion::Vulkan1_3 as u32);

    let virtual_path = source.path.as_deref()
        .unwrap_or(Path::new("<inline>"));

    let artifact = compiler
        .compile_into_spirv(
            &source.code,
            shaderc_kind(source.stage),
            &virtual_path.to_string_lossy(),
            &source.entry,
            Some(&opts),
        )
        .map_err(CompileError::Compile)?;

    let spirv = Arc::<[u32]>::from(artifact.as_binary().to_vec());
    Ok(ShaderIr::new_spirv(source.stage, &source.entry, spirv))
}

fn init_shaderc() -> Result<Mutex<ShadercCompiler>, CompileError> {
    ShadercCompiler::new()
        .map(Mutex::new)
        .map_err(CompileError::Compile)
}

// Per lang compilers

pub struct GlslCompiler {
    inner: OnceCell<Mutex<ShadercCompiler>>,
}

impl Default for GlslCompiler {
    fn default() -> Self {
        Self::new()
    }
}

impl GlslCompiler {
    #[must_use]
    pub fn new() -> Self {
        Self { inner: OnceCell::new() }
    }

    fn get(&self) -> Result<&Mutex<ShadercCompiler>, CompileError> {
        self.inner.get_or_try_init(init_shaderc)
    }
}

impl Compiler for GlslCompiler {
    fn compile(&self, source: &ShaderSource) -> Result<ShaderIr, CompileError> {
        match source.language {
            ShaderLanguage::Glsl => do_compile(self.get()?, source),
            lang => Err(CompileError::UnsupportedLanguage(lang)),
        }
    }
}

pub struct HlslCompiler {
    inner: OnceCell<Mutex<ShadercCompiler>>,
}

impl Default for HlslCompiler {
    fn default() -> Self {
        Self::new()
    }
}

impl HlslCompiler {
    #[must_use]
    pub fn new() -> Self {
        Self { inner: OnceCell::new() }
    }

    fn get(&self) -> Result<&Mutex<ShadercCompiler>, CompileError> {
        self.inner.get_or_try_init(init_shaderc)
    }
}

impl Compiler for HlslCompiler {
    fn compile(&self, source: &ShaderSource) -> Result<ShaderIr, CompileError> {
        match source.language {
            ShaderLanguage::Hlsl => do_compile(self.get()?, source),
            lang => Err(CompileError::UnsupportedLanguage(lang)),
        }
    }
}

// Aggregate compiler

pub struct ShaderCompiler {
    glsl: GlslCompiler,
    hlsl: HlslCompiler,
}

impl Default for ShaderCompiler {
    fn default() -> Self {
        Self::new()
    }
}

impl ShaderCompiler {
    #[must_use]
    pub fn new() -> Self {
        Self {
            glsl: GlslCompiler::new(),
            hlsl: HlslCompiler::new(),
        }
    }
}

impl Compiler for ShaderCompiler {
    fn compile(&self, source: &ShaderSource) -> Result<ShaderIr, CompileError> {
        match source.language {
            ShaderLanguage::Glsl => self.glsl.compile(source),
            ShaderLanguage::Hlsl => self.hlsl.compile(source),
            lang => Err(CompileError::UnsupportedLanguage(lang)),
        }
    }
}

impl ShaderCompiler {
    pub fn load_source(&self, path: &Path, stage: ShaderStage) -> Result<ShaderSource, CompileError> {
        let code = std::fs::read_to_string(path).map_err(CompileError::Io)?;
        let language = ShaderLanguage::from_path(path)
            .ok_or_else(|| CompileError::UnknownExtension(path.to_owned()))?;
        Ok(ShaderSource::new(stage, language).path(path).code(code))
    }

    pub fn load_and_compile(&self, path: &Path, stage: ShaderStage) -> Result<ShaderIr, CompileError> {
        self.compile(&self.load_source(path, stage)?)
    }
}
