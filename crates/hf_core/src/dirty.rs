use bitflags::bitflags;

bitflags! {
    /// Granular invalidation flags driving incremental rebuilds.
    ///
    /// * `TEXTURE` rebuilds only `hf_texture`.
    /// * `RIG | MESH` rebuilds the skeleton and procedural/hybrid geometry.
    /// * `ANIMATION` only updates playback state in `hf_app`.
    /// * `ALL` is used for preset loads, project loads and undo/redo.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct DirtyFlags: u32 {
        const NONE         = 0;
        const RIG          = 1 << 0;
        const MESH         = 1 << 1;
        const TEXTURE      = 1 << 2;
        const ANIMATION    = 1 << 3;
        const ALL          = Self::RIG.bits() | Self::MESH.bits() | Self::TEXTURE.bits() | Self::ANIMATION.bits();
    }
}

impl DirtyFlags {
    /// Common combined flag for anatomy and wardrobe changes.
    pub const RIG_AND_MESH: Self = Self::RIG.union(Self::MESH);

    /// Returns `true` when at least one subsystem must rebuild.
    pub const fn needs_rebuild(self) -> bool {
        !self.is_empty()
    }
}
