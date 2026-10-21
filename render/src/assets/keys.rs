use gpu::prelude::Handle;
use slotmap::new_key_type;

// Mesh Handle
use super::mesh::Mesh;
new_key_type! { pub struct MeshKey; }
pub type MeshHandle = Handle<MeshKey, Mesh>;


// Material Handle
use super::material::Material;
new_key_type! { pub struct MaterialKey; }
pub type MaterialHandle = Handle<MaterialKey, Material>;

