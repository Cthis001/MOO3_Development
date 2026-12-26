//! Galaxy-space positions, in fixed point so every machine agrees on them.

use crate::fixed::Fixed;

/// A position or offset in galaxy space, measured in parsecs.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct Vec2 {
    pub x: Fixed,
    pub y: Fixed,
}

impl Vec2 {
    pub const fn new(x: Fixed, y: Fixed) -> Self {
        Self { x, y }
    }

    pub const fn from_ints(x: i64, y: i64) -> Self {
        Self::new(Fixed::from_int(x), Fixed::from_int(y))
    }

    /// Square of the distance; exact, so prefer it for comparisons.
    pub fn distance_squared(self, other: Vec2) -> Fixed {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        dx * dx + dy * dy
    }

    /// Distance, rounded down to the nearest 1/65536 parsec.
    pub fn distance(self, other: Vec2) -> Fixed {
        self.distance_squared(other).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_is_euclidean() {
        let d = Vec2::from_ints(0, 0).distance(Vec2::from_ints(3, 4));
        assert_eq!(d, Fixed::from_int(5));
    }
}
