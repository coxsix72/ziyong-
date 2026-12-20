//! Foundational domain types shared by the Aether 3D application.

use serde::{Deserialize, Serialize};

/// Stable identifier for an object in a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ObjectId(u64);

impl ObjectId {
    /// Creates an identifier from a non-zero numeric value.
    pub const fn new(value: u64) -> Option<Self> {
        if value == 0 { None } else { Some(Self(value)) }
    }

    /// Returns the underlying numeric value.
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A three-dimensional translation in application world units.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Translation3 {
    /// X component.
    pub x: f64,
    /// Y component.
    pub y: f64,
    /// Z component.
    pub z: f64,
}

impl Translation3 {
    /// The origin.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_ids_reject_zero_and_preserve_value() {
        assert_eq!(ObjectId::new(0), None);
        assert_eq!(ObjectId::new(42).map(ObjectId::get), Some(42));
    }

    #[test]
    fn translation_origin_is_zero() {
        assert_eq!(Translation3::ZERO, Translation3 { x: 0.0, y: 0.0, z: 0.0 });
    }
}
