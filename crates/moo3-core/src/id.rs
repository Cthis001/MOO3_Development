//! Strongly typed identifiers.
//!
//! Entities refer to each other by id rather than by pointer or reference.
//! That keeps ownership simple and makes save/load and networking easier.

use std::fmt;

macro_rules! define_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
        pub struct $name(pub u32);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}#{}", stringify!($name), self.0)
            }
        }
    };
}

define_id!(
    /// Identifies a star system.
    StarId
);
define_id!(
    /// Identifies an empire (player or AI).
    EmpireId
);
define_id!(
    /// Identifies a ship.
    ShipId
);
define_id!(
    /// Identifies a task force.
    TaskForceId
);
