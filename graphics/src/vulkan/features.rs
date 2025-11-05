use bitflags::bitflags;

bitflags! {
    /// Capabilities your engine *can* do (not necessarily enabled by the app).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Features: u64 {
        // ---- Rendering / image features ----
        const ANISOTROPY            = 1 << 0;
        const SAMPLE_RATE_SHADING   = 1 << 1;
        const VARIABLE_RATE_SHADING = 1 << 2;
        const RAY_TRACING           = 1 << 3;
        const BINDLESS_DESCRIPTORS  = 1 << 4;
        const TIMESTAMP_QUERIES     = 1 << 5;
        const DYNAMIC_RENDERING     = 1 << 6;
        const SUBGROUP_OPS          = 1 << 7;

        // ---- Format / image ops ----
        const TEXEL_LOAD_STORE      = 1 << 16;
        const BC_TEXTURES           = 1 << 17;
        const ASTC_TEXTURES         = 1 << 18;

        // ---- Quality-of-life / extensions ----
        const DESCRIPTOR_INDEXING   = 1 << 24;
        const MAINTENANCE4          = 1 << 25;

        // reserve some bits for future expansion
    }
}
