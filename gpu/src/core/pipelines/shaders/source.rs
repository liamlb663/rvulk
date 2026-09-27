use std::{collections::BTreeMap, path::PathBuf};

use crate::prelude::*;

#[derive(Debug, Clone)]
pub struct ShaderSource {
    pub stage: ShaderStage,
    pub language: ShaderLanguage,

    pub path: Option<PathBuf>,

    pub entry: String,
    pub code: String,

    pub defines: BTreeMap<String, Option<String>>,
    pub(super) include_dirs: Vec<PathBuf>,
}

impl ShaderSource {
    #[must_use]
    pub fn new(stage: ShaderStage, language: ShaderLanguage) -> Self {
        Self {
            stage,
            language,
            path: None,
            entry: "main".into(),
            code: String::new(),
            defines: BTreeMap::new(),
            include_dirs: vec![],
        }
    }

    #[must_use]
    pub fn entry(mut self, entry: impl Into<String>) -> Self {
        self.entry = entry.into();
        self
    }

    #[must_use]
    pub fn path(mut self, path: impl Into<PathBuf>) -> Self {
        self.path = Some(path.into());
        self
    }

    #[must_use]
    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = code.into();
        self
    }

    #[must_use]
    pub fn define(mut self, k: impl Into<String>, v: Option<impl Into<String>>) -> Self {
        self.defines.insert(k.into(), v.map(std::convert::Into::into));
        self
    }

    #[must_use]
    pub fn include_dir(mut self, p: impl Into<PathBuf>) -> Self {
        self.include_dirs.push(p.into());
        self
    }
}

