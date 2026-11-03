#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    Frame    = 0,
    Material = 1,
    Object   = 2,
}

impl Slot {
    pub const ALL: [Self; 3] = [Self::Frame, Self::Material, Self::Object];

    #[inline] #[must_use]
    pub const fn index(self) -> u32 {
        self as u32
    }
}

