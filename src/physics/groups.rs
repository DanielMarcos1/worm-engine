//! Symmetric contact filtering by bit masks.

/// Membership and acceptance masks for physical contact. A contact is enabled
/// only if each collider accepts at least one of the other's membership bits.
/// All bit patterns are valid, including zero; defaults allow every pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CollisionGroups {
    pub membership: u32,
    pub filter: u32,
}

impl CollisionGroups {
    pub const ALL: Self = Self::new(u32::MAX, u32::MAX);
    pub const NONE: Self = Self::new(0, 0);

    pub const fn new(membership: u32, filter: u32) -> Self {
        Self { membership, filter }
    }

    pub const fn interacts_with(self, other: Self) -> bool {
        self.membership & other.filter != 0 && other.membership & self.filter != 0
    }
}

impl Default for CollisionGroups {
    fn default() -> Self {
        Self::ALL
    }
}
