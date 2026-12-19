//! Dependency-free mesh interchange exporters.

use aether_mesh::TriangleMesh;

/// Supported interchange export failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// A mesh contains more vertices or triangles than the format can index.
    IndexOverflow,
}

/// Exports a validated triangle mesh as Wavefront OBJ.
pub fn to_obj(mesh: &TriangleMesh) -> Result<String, ExportError> {
    if mesh.vertices().len() > u32::MAX as usize {
        return Err(ExportError::IndexOverflow);
    }
    let mut output = String::with_capacity(mesh.vertices().len() * 48 + mesh.triangles().len() * 24);
    output.push_str("# Aether 3D Studio - Wavefront OBJ\n");
    for vertex in mesh.vertices() {
        output.push_str(&format!("v {:.9} {:.9} {:.9}\n", vertex.x, vertex.y, vertex.z));
    }
    for normal in mesh.face_normals() {
        output.push_str(&format!("vn {:.9} {:.9} {:.9}\n", normal.x, normal.y, normal.z));
    }
    for (index, triangle) in mesh.triangles().iter().enumerate() {
        let normal = index + 1;
        output.push_str(&format!(
            "f {}//{} {}//{} {}//{}\n",
            triangle[0] + 1, normal,
            triangle[1] + 1, normal,
            triangle[2] + 1, normal,
        ));
    }
    Ok(output)
}

/// Exports a validated triangle mesh as ASCII STL.
pub fn to_ascii_stl(mesh: &TriangleMesh, solid_name: &str) -> String {
    let name: String = solid_name.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' { ch } else { '_' })
        .take(64)
        .collect();
    let safe_name = if name.is_empty() { "aether_mesh" } else { &name };
    let mut output = format!("solid {safe_name}\n");
    for (triangle, normal) in mesh.triangles().iter().zip(mesh.face_normals()) {
        output.push_str(&format!("  facet normal {:.9} {:.9} {:.9}\n    outer loop\n",
            normal.x, normal.y, normal.z));
        for index in triangle {
            let vertex = mesh.vertices()[*index as usize];
            output.push_str(&format!("      vertex {:.9} {:.9} {:.9}\n", vertex.x, vertex.y, vertex.z));
        }
        output.push_str("    endloop\n  endfacet\n");
    }
    output.push_str(&format!("endsolid {safe_name}\n"));
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_geometry::Vec3;
    use aether_mesh::TriangleMesh;

    fn triangle() -> TriangleMesh {
        TriangleMesh::new(
            vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)],
            vec![[0, 1, 2]],
        ).expect("valid triangle")
    }

    #[test]
    fn obj_uses_one_based_indices_and_face_normals() {
        let obj = to_obj(&triangle()).expect("OBJ export");
        assert!(obj.contains("v 1.000000000 0.000000000 0.000000000"));
        assert!(obj.contains("vn 0.000000000 0.000000000 1.000000000"));
        assert!(obj.contains("f 1//1 2//1 3//1"));
    }

    #[test]
    fn stl_sanitizes_solid_name_and_exports_facets() {
        let stl = to_ascii_stl(&triangle(), "part one");
        assert!(stl.starts_with("solid part_one\n"));
        assert_eq!(stl.matches("facet normal").count(), 1);
        assert!(stl.ends_with("endsolid part_one\n"));
    }
}
