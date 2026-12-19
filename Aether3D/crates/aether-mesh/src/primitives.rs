//! Standard, validated triangle-mesh primitives.

use crate::{MeshError, TriangleMesh};
use aether_geometry::Vec3;

/// Invalid dimensions supplied to a primitive constructor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PrimitiveError {
    /// A dimension is NaN, infinite, zero or negative.
    InvalidDimension,
    /// The resulting mesh failed its normal mesh validation.
    InvalidMesh(MeshError),
}

/// Creates a centered, closed cuboid with outward-facing triangle winding.
pub fn cuboid(width: f64, height: f64, depth: f64) -> Result<TriangleMesh, PrimitiveError> {
    if !width.is_finite() || !height.is_finite() || !depth.is_finite()
        || width <= 0.0 || height <= 0.0 || depth <= 0.0
    {
        return Err(PrimitiveError::InvalidDimension);
    }
    let x = width * 0.5;
    let y = height * 0.5;
    let z = depth * 0.5;
    let vertices = vec![
        Vec3::new(-x, -y, -z), Vec3::new(x, -y, -z),
        Vec3::new(x, y, -z), Vec3::new(-x, y, -z),
        Vec3::new(-x, -y, z), Vec3::new(x, -y, z),
        Vec3::new(x, y, z), Vec3::new(-x, y, z),
    ];
    let triangles = vec![
        [0, 2, 1], [0, 3, 2],
        [4, 5, 6], [4, 6, 7],
        [0, 1, 5], [0, 5, 4],
        [3, 7, 6], [3, 6, 2],
        [0, 4, 7], [0, 7, 3],
        [1, 2, 6], [1, 6, 5],
    ];
    TriangleMesh::new(vertices, triangles).map_err(PrimitiveError::InvalidMesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuboid_is_closed_manifold_and_has_expected_bounds() {
        let mesh = cuboid(2.0, 4.0, 6.0).expect("valid cuboid");
        assert_eq!(mesh.vertices().len(), 8);
        assert_eq!(mesh.triangles().len(), 12);
        let bounds = mesh.bounds().expect("bounds");
        assert_eq!(bounds.min, Vec3::new(-1.0, -2.0, -3.0));
        assert_eq!(bounds.max, Vec3::new(1.0, 2.0, 3.0));
        let topology = mesh.topology_report();
        assert_eq!(topology.boundary_edges, 0);
        assert_eq!(topology.manifold_edges, 18);
        assert_eq!(topology.non_manifold_edges, 0);
    }

    #[test]
    fn cuboid_rejects_invalid_dimensions() {
        assert_eq!(cuboid(1.0, 0.0, 1.0), Err(PrimitiveError::InvalidDimension));
        assert_eq!(cuboid(f64::NAN, 1.0, 1.0), Err(PrimitiveError::InvalidDimension));
        assert_eq!(cuboid(-1.0, 1.0, 1.0), Err(PrimitiveError::InvalidDimension));
    }
}
