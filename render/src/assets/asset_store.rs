use gpu::prelude::*;

use super::{MaterialKey, MeshKey, material::Material, mesh::Mesh};

#[derive(Default)]
pub struct AssetStore {
    pub meshes: InstantArena<MeshKey, Mesh>,
    pub materials: InstantArena<MaterialKey, Material>,
}

impl AssetStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl Drop for AssetStore {
    fn drop(&mut self) {
        for mesh in self.meshes.collect_all() {
            tracing::warn!(target: "gfx", "Mesh: {:?} not properly destroyed!",
                mesh.name.as_deref().unwrap_or("[unnamed]"));

            drop(mesh);
        }

        for material in self.materials.collect_all() {
            tracing::warn!(target: "gfx", "Material: {:?} not properly destroyed!",
                material.name.as_deref().unwrap_or("[unnamed]"));

            drop(material);
        }
    }
}

