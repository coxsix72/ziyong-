//! Safe, dependency-free geometric primitives for the first kernel milestone.

use serde::{Deserialize, Serialize};

/// A point or vector in three-dimensional Euclidean space.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vec3 {
    /// X coordinate.
    pub x: f64,
    /// Y coordinate.
    pub y: f64,
    /// Z coordinate.
    pub z: f64,
}

impl Vec3 {
    /// Creates a vector.
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Returns true when all components are finite.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    /// Euclidean distance to another point.
    pub fn distance(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

/// Axis-aligned bounding box.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Aabb3 {
    /// Minimum corner.
    pub min: Vec3,
    /// Maximum corner.
    pub max: Vec3,
}

/// Errors returned while constructing geometric bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeometryError {
    /// A coordinate contains NaN or infinity.
    NonFiniteCoordinate,
    /// At least one minimum coordinate exceeds its maximum.
    InvertedBounds,
}

impl Aabb3 {
    /// Constructs validated bounds.
    pub fn new(min: Vec3, max: Vec3) -> Result<Self, GeometryError> {
        if !min.is_finite() || !max.is_finite() {
            return Err(GeometryError::NonFiniteCoordinate);
        }
        if min.x > max.x || min.y > max.y || min.z > max.z {
            return Err(GeometryError::InvertedBounds);
        }
        Ok(Self { min, max })
    }

    /// Returns the box dimensions.
    pub fn dimensions(self) -> Vec3 {
        Vec3::new(
            self.max.x - self.min.x,
            self.max.y - self.min.y,
            self.max.z - self.min.z,
        )
    }

    /// Returns the box center.
    pub fn center(self) -> Vec3 {
        Vec3::new(
            (self.min.x + self.max.x) * 0.5,
            (self.min.y + self.max.y) * 0.5,
            (self.min.z + self.max.z) * 0.5,
        )
    }

    /// Returns whether a point lies inside or on the bounds.
    pub fn contains(self, point: Vec3) -> bool {
        point.is_finite()
            && point.x >= self.min.x && point.x <= self.max.x
            && point.y >= self.min.y && point.y <= self.max.y
            && point.z >= self.min.z && point.z <= self.max.z
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_validate_and_measure() {
        let bounds = Aabb3::new(
            Vec3::new(-1.0, 0.0, 2.0),
            Vec3::new(3.0, 4.0, 8.0),
        ).expect("valid bounds");
        assert_eq!(bounds.dimensions(), Vec3::new(4.0, 4.0, 6.0));
        assert_eq!(bounds.center(), Vec3::new(1.0, 2.0, 5.0));
    }

    #[test]
    fn bounds_reject_non_finite_and_inverted_values() {
        assert_eq!(
            Aabb3::new(Vec3::new(f64::NAN, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)),
            Err(GeometryError::NonFiniteCoordinate),
        );
        assert_eq!(
            Aabb3::new(Vec3::new(2.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)),
            Err(GeometryError::InvertedBounds),
        );
    }

    #[test]
    fn containment_includes_boundary() {
        let bounds = Aabb3::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0))
            .expect("valid bounds");
        assert!(bounds.contains(Vec3::new(1.0, 0.5, 0.0)));
        assert!(!bounds.contains(Vec3::new(1.1, 0.5, 0.0)));
    }
}
