//! Indexed triangle-mesh data, topology validation and primitive construction.

use serde::{Deserialize, Serialize};

mod primitives;

pub use primitives::{PrimitiveError, cone, cuboid, cylinder, extrude_convex_polygon, sphere, torus};

use aether_geometry::{Aabb3, GeometryError, Vec3};
use std::collections::BTreeMap;

/// A triangle mesh stored as positions and indexed triangles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriangleMesh {
    vertices: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
}

/// Errors found while constructing or validating a mesh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeshError {
    /// The mesh has no vertices.
    EmptyVertices,
    /// The mesh has no triangles.
    EmptyTriangles,
    /// A vertex contains a non-finite coordinate.
    NonFiniteVertex(usize),
    /// A triangle references a vertex outside the vertex array.
    IndexOutOfBounds { triangle: usize, index: u32 },
    /// A triangle repeats one of its vertex indices.
    RepeatedIndex { triangle: usize },
    /// A triangle has zero or near-zero area.
    DegenerateTriangle { triangle: usize },
    /// The bounds could not be constructed.
    InvalidBounds(GeometryError),
}

/// Geometric measurements and closure diagnostics for a triangle mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshAnalysis {
    /// Sum of all triangle areas.
    pub surface_area: f64,
    /// Absolute enclosed volume.
    pub volume: f64,
    /// Signed volume.
    pub signed_volume: f64,
    /// Geometric centroid.
    pub centroid: Vec3,
    /// True when all edges are shared by exactly two triangles.
    pub watertight: bool,
    /// Boundary edge count.
    pub boundary_edges: usize,
    /// Non-manifold edge count.
    pub non_manifold_edges: usize,
    /// Two-triangle edges whose directed winding is inconsistent.
    pub orientation_conflicts: usize,
}

/// Summary of undirected edge usage in a triangle mesh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopologyReport {
    /// Number of unique undirected edges.
    pub unique_edges: usize,
    /// Edges used by exactly one triangle.
    pub boundary_edges: usize,
    /// Edges used by exactly two triangles.
    pub manifold_edges: usize,
    /// Edges used by more than two triangles.
    pub non_manifold_edges: usize,
    /// Edges shared by two faces with matching direction.
    pub orientation_conflicts: usize,
}

impl TriangleMesh {
    /// Constructs a mesh and validates every triangle.
    pub fn new(vertices: Vec<Vec3>, triangles: Vec<[u32; 3]>) -> Result<Self, MeshError> {
        if vertices.is_empty() { return Err(MeshError::EmptyVertices); }
        if triangles.is_empty() { return Err(MeshError::EmptyTriangles); }
        for (index, vertex) in vertices.iter().enumerate() {
            if !vertex.is_finite() { return Err(MeshError::NonFiniteVertex(index)); }
        }
        for (triangle_index, triangle) in triangles.iter().enumerate() {
            if triangle[0] == triangle[1] || triangle[1] == triangle[2] || triangle[2] == triangle[0] {
                return Err(MeshError::RepeatedIndex { triangle: triangle_index });
            }
            for index in triangle {
                if *index as usize >= vertices.len() {
                    return Err(MeshError::IndexOutOfBounds { triangle: triangle_index, index: *index });
                }
            }
            let a = vertices[triangle[0] as usize];
            let b = vertices[triangle[1] as usize];
            let c = vertices[triangle[2] as usize];
            let ab = subtract(b, a);
            let ac = subtract(c, a);
            if length(cross(ab, ac)) <= 1.0e-12 {
                return Err(MeshError::DegenerateTriangle { triangle: triangle_index });
            }
        }
        Ok(Self { vertices, triangles })
    }

    /// Returns the vertex positions.
    pub fn vertices(&self) -> &[Vec3] { &self.vertices }

    /// Returns the triangle index buffer.
    pub fn triangles(&self) -> &[[u32; 3]] { &self.triangles }

    /// Returns the axis-aligned bounds.
    pub fn bounds(&self) -> Result<Aabb3, MeshError> {
        let first = self.vertices[0];
        let mut min = first;
        let mut max = first;
        for vertex in &self.vertices[1..] {
            min.x = min.x.min(vertex.x);
            min.y = min.y.min(vertex.y);
            min.z = min.z.min(vertex.z);
            max.x = max.x.max(vertex.x);
            max.y = max.y.max(vertex.y);
            max.z = max.z.max(vertex.z);
        }
        Aabb3::new(min, max).map_err(MeshError::InvalidBounds)
    }

    /// Computes normalized face normals in triangle order.
    pub fn face_normals(&self) -> Vec<Vec3> {
        self.triangles.iter().map(|triangle| {
            let a = self.vertices[triangle[0] as usize];
            let b = self.vertices[triangle[1] as usize];
            let c = self.vertices[triangle[2] as usize];
            normalize(cross(subtract(b, a), subtract(c, a)))
        }).collect()
    }


    /// Computes surface area, signed volume, centroid and closure diagnostics.
    pub fn analyze(&self) -> MeshAnalysis {
        let mut area = 0.0;
        let mut volume = 0.0;
        let mut weighted = Vec3::new(0.0, 0.0, 0.0);
        for tri in &self.triangles {
            let a = self.vertices[tri[0] as usize];
            let b = self.vertices[tri[1] as usize];
            let c = self.vertices[tri[2] as usize];
            area += 0.5 * length(cross(subtract(b,a), subtract(c,a)));
            let v = (a.x*(b.y*c.z-b.z*c.y)+a.y*(b.z*c.x-b.x*c.z)+a.z*(b.x*c.y-b.y*c.x))/6.0;
            volume += v;
            weighted.x += (a.x+b.x+c.x)*v*0.25;
            weighted.y += (a.y+b.y+c.y)*v*0.25;
            weighted.z += (a.z+b.z+c.z)*v*0.25;
        }
        let topology = self.topology_report();
        let centroid = if volume.abs() > 1.0e-12 {
            Vec3::new(weighted.x/volume, weighted.y/volume, weighted.z/volume)
        } else {
            let mut sum = Vec3::new(0.0,0.0,0.0);
            for v in &self.vertices { sum.x+=v.x; sum.y+=v.y; sum.z+=v.z; }
            let n=self.vertices.len() as f64;
            Vec3::new(sum.x/n,sum.y/n,sum.z/n)
        };
        MeshAnalysis {
            surface_area: area, volume: volume.abs(), signed_volume: volume, centroid,
            watertight: topology.boundary_edges == 0 && topology.non_manifold_edges == 0 && topology.orientation_conflicts == 0,
            boundary_edges: topology.boundary_edges,
            non_manifold_edges: topology.non_manifold_edges,
            orientation_conflicts: topology.orientation_conflicts,
        }
    }

    /// Counts boundary, manifold and non-manifold edges.
    pub fn topology_report(&self) -> TopologyReport {
        let mut edges: BTreeMap<(u32, u32), (usize, i32)> = BTreeMap::new();
        for triangle in &self.triangles {
            for (a, b) in [(triangle[0], triangle[1]), (triangle[1], triangle[2]), (triangle[2], triangle[0])] {
                let (key, direction) = if a < b { ((a, b), 1) } else { ((b, a), -1) };
                let entry=edges.entry(key).or_insert((0,0)); entry.0+=1; entry.1+=direction;
            }
        }
        let mut report = TopologyReport {
            unique_edges: edges.len(),
            boundary_edges: 0,
            manifold_edges: 0,
            non_manifold_edges: 0,
            orientation_conflicts: 0,
        };
        for (uses, direction_balance) in edges.values() {
            match *uses {
                1 => report.boundary_edges += 1,
                2 => { report.manifold_edges += 1; if *direction_balance != 0 { report.orientation_conflicts += 1; } },
                _ => report.non_manifold_edges += 1,
            }
        }
        report
    }
}

fn subtract(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

fn length(value: Vec3) -> f64 {
    (value.x * value.x + value.y * value.y + value.z * value.z).sqrt()
}

fn normalize(value: Vec3) -> Vec3 {
    let magnitude = length(value);
    Vec3::new(value.x / magnitude, value.y / magnitude, value.z / magnitude)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> TriangleMesh {
        TriangleMesh::new(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 1.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            ],
            vec![[0, 1, 2], [0, 2, 3]],
        ).expect("valid square")
    }

    #[test]
    fn square_reports_boundary_and_shared_edges() {
        let report = square().topology_report();
        assert_eq!(report.unique_edges, 5);
        assert_eq!(report.boundary_edges, 4);
        assert_eq!(report.manifold_edges, 1);
        assert_eq!(report.non_manifold_edges, 0);
    }

    #[test]
    fn face_normals_are_normalized() {
        let normals = square().face_normals();
        assert_eq!(normals, vec![Vec3::new(0.0, 0.0, 1.0); 2]);
    }

    #[test]
    fn invalid_indices_are_rejected() {
        let result = TriangleMesh::new(
            vec![Vec3::new(0.0, 0.0, 0.0)],
            vec![[0, 1, 0]],
        );
        assert_eq!(result, Err(MeshError::RepeatedIndex { triangle: 0 }));
    }

    #[test]
    fn cube_analysis_matches_exact_area_volume_and_centroid() {
        let mesh = cuboid(2.0, 2.0, 2.0).expect("cube");
        let a = mesh.analyze();
        assert!((a.surface_area - 24.0).abs() < 1.0e-9);
        assert!((a.volume - 8.0).abs() < 1.0e-9);
        assert!(a.watertight);
        assert!(a.centroid.distance(Vec3::new(0.0,0.0,0.0)) < 1.0e-9);
    }

    #[test]
    fn topology_detects_inconsistent_face_winding() {
        let mesh=TriangleMesh::new(
            vec![Vec3::new(0.0,0.0,0.0),Vec3::new(1.0,0.0,0.0),Vec3::new(0.0,1.0,0.0),Vec3::new(0.0,0.0,1.0)],
            vec![[0,2,1],[0,3,1],[0,3,2],[1,2,3]],
        ).expect("valid tetrahedron");
        let topology=mesh.topology_report();
        assert_eq!(topology.boundary_edges,0);
        assert!(topology.orientation_conflicts>0);
        assert!(!mesh.analyze().watertight);
    }

    #[test]
    fn bounds_cover_all_vertices() {
        let bounds = square().bounds().expect("bounds");
        assert_eq!(bounds.min, Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(bounds.max, Vec3::new(1.0, 1.0, 0.0));
    }
}
