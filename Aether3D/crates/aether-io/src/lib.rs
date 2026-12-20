//! Mesh interchange importers and exporters.
use aether_mesh::TriangleMesh;

/// Errors returned while parsing a Wavefront OBJ mesh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    /// A vertex or face line is malformed.
    InvalidLine(usize),
    /// A face index is zero or outside the available vertex range.
    InvalidIndex(usize),
    /// The input contains no usable triangle geometry.
    NoGeometry,
    /// Parsed geometry failed triangle-mesh validation.
    InvalidGeometry(String),
}

/// Imports polygonal geometry from Wavefront OBJ text.
/// Supports vertex positions, slash-separated face tokens, negative indices and fan triangulation.
pub fn from_obj(input: &str) -> Result<TriangleMesh, ImportError> {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for (line_index, raw) in input.lines().enumerate() {
        let line_number = line_index + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() { continue; }
        let mut parts = line.split_whitespace();
        match parts.next().unwrap_or("") {
            "v" => {
                let values: Result<Vec<f64>, _> = parts.take(3).map(str::parse::<f64>).collect();
                let values = values.map_err(|_| ImportError::InvalidLine(line_number))?;
                if values.len() != 3 || values.iter().any(|v| !v.is_finite()) {
                    return Err(ImportError::InvalidLine(line_number));
                }
                vertices.push(aether_geometry::Vec3::new(values[0], values[1], values[2]));
            }
            "f" => {
                let mut face = Vec::new();
                for token in parts {
                    let raw_index = token.split('/').next().unwrap_or("");
                    let parsed = raw_index.parse::<isize>().map_err(|_| ImportError::InvalidLine(line_number))?;
                    if parsed == 0 { return Err(ImportError::InvalidIndex(line_number)); }
                    let index = if parsed > 0 { parsed - 1 } else { vertices.len() as isize + parsed };
                    if index < 0 || index as usize >= vertices.len() {
                        return Err(ImportError::InvalidIndex(line_number));
                    }
                    face.push(index as u32);
                }
                if face.len() < 3 { return Err(ImportError::InvalidLine(line_number)); }
                for i in 1..face.len()-1 { triangles.push([face[0], face[i], face[i+1]]); }
            }
            _ => {}
        }
    }
    if vertices.is_empty() || triangles.is_empty() { return Err(ImportError::NoGeometry); }
    TriangleMesh::new(vertices, triangles).map_err(|error| ImportError::InvalidGeometry(format!("{error:?}")))
}


/// Imports ASCII STL facets, welding identical vertex positions into shared mesh vertices.
pub fn from_ascii_stl(input: &str) -> Result<TriangleMesh, ImportError> {
    use std::collections::HashMap;
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut facet = Vec::with_capacity(3);
    let mut indices: HashMap<(u64,u64,u64),u32> = HashMap::new();
    for (line_index, raw) in input.lines().enumerate() {
        let mut parts=raw.split_whitespace();
        if parts.next()!=Some("vertex") { continue; }
        let values: Result<Vec<f64>,_> = parts.take(3).map(str::parse::<f64>).collect();
        let values=values.map_err(|_|ImportError::InvalidLine(line_index+1))?;
        if values.len()!=3 || values.iter().any(|v|!v.is_finite()) { return Err(ImportError::InvalidLine(line_index+1)); }
        let point=aether_geometry::Vec3::new(values[0],values[1],values[2]);
        let key=((if point.x==0.0{0.0}else{point.x}).to_bits(),(if point.y==0.0{0.0}else{point.y}).to_bits(),(if point.z==0.0{0.0}else{point.z}).to_bits());
        let index=*indices.entry(key).or_insert_with(||{let id=vertices.len() as u32;vertices.push(point);id});
        facet.push(index);
        if facet.len()==3 { triangles.push([facet[0],facet[1],facet[2]]); facet.clear(); }
    }
    if !facet.is_empty() { return Err(ImportError::InvalidLine(input.lines().count())); }
    if vertices.is_empty() || triangles.is_empty() { return Err(ImportError::NoGeometry); }
    TriangleMesh::new(vertices,triangles).map_err(|error|ImportError::InvalidGeometry(format!("{error:?}")))
}


/// Imports either binary or ASCII STL data and welds identical vertex positions.
pub fn from_stl_bytes(bytes: &[u8]) -> Result<TriangleMesh, ImportError> {
    if bytes.len() >= 84 {
        let count=u32::from_le_bytes([bytes[80],bytes[81],bytes[82],bytes[83]]) as usize;
        let expected=84usize.checked_add(count.checked_mul(50).ok_or(ImportError::NoGeometry)?).ok_or(ImportError::NoGeometry)?;
        if count>0 && expected<=bytes.len() {
            use std::collections::HashMap;
            let mut vertices=Vec::new();
            let mut triangles=Vec::with_capacity(count);
            let mut lookup:HashMap<(u64,u64,u64),u32>=HashMap::new();
            for face in 0..count {
                let start=84+face*50;
                let mut triangle=[0u32;3];
                for corner in 0..3 {
                    let offset=start+12+corner*12;
                    let read=|i:usize|f32::from_le_bytes([bytes[i],bytes[i+1],bytes[i+2],bytes[i+3]]) as f64;
                    let p=aether_geometry::Vec3::new(read(offset),read(offset+4),read(offset+8));
                    if !p.is_finite(){return Err(ImportError::InvalidLine(face+1));}
                    let key=((if p.x==0.0{0.0}else{p.x}).to_bits(),(if p.y==0.0{0.0}else{p.y}).to_bits(),(if p.z==0.0{0.0}else{p.z}).to_bits());
                    triangle[corner]=*lookup.entry(key).or_insert_with(||{let id=vertices.len() as u32;vertices.push(p);id});
                }
                triangles.push(triangle);
            }
            return TriangleMesh::new(vertices,triangles).map_err(|e|ImportError::InvalidGeometry(format!("{e:?}")));
        }
    }
    let text=std::str::from_utf8(bytes).map_err(|_|ImportError::NoGeometry)?;
    from_ascii_stl(text)
}

/// Supported interchange export failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// A mesh contains more vertices or triangles than the format can index.
    IndexOverflow,
}

/// Exports a validated triangle mesh as Wavefront OBJ.
pub fn to_obj(mesh: &TriangleMesh) -> Result<String, ExportError> {
    if mesh.vertices().len() > u32::MAX as usize { return Err(ExportError::IndexOverflow); }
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
        output.push_str(&format!("f {}//{} {}//{} {}//{}\n",
            triangle[0] + 1, normal, triangle[1] + 1, normal, triangle[2] + 1, normal));
    }
    Ok(output)
}

/// Exports a validated triangle mesh as ASCII STL.
pub fn to_ascii_stl(mesh: &TriangleMesh, solid_name: &str) -> String {
    let name: String = solid_name.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' { ch } else { '_' })
        .take(64).collect();
    let safe_name = if name.is_empty() { "aether_mesh" } else { &name };
    let mut output = format!("solid {safe_name}\n");
    for (triangle, normal) in mesh.triangles().iter().zip(mesh.face_normals()) {
        output.push_str(&format!("  facet normal {:.9} {:.9} {:.9}\n    outer loop\n", normal.x, normal.y, normal.z));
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
            vec![Vec3::new(0.0,0.0,0.0),Vec3::new(1.0,0.0,0.0),Vec3::new(0.0,1.0,0.0)],
            vec![[0,1,2]],
        ).expect("valid triangle")
    }



    #[test]
    fn binary_stl_import_reads_little_endian_facets() {
        let mut bytes=vec![0u8;134];
        bytes[80..84].copy_from_slice(&1u32.to_le_bytes());
        let points=[[0.0f32,0.0,0.0],[1.0,0.0,0.0],[0.0,1.0,0.0]];
        for (i,p) in points.iter().enumerate() {
            let offset=96+i*12;
            for (axis,value) in p.iter().enumerate() { bytes[offset+axis*4..offset+axis*4+4].copy_from_slice(&value.to_le_bytes()); }
        }
        let mesh=from_stl_bytes(&bytes).expect("binary STL");
        assert_eq!(mesh.vertices().len(),3);
        assert_eq!(mesh.triangles().len(),1);
    }

    #[test]
    fn ascii_stl_round_trip_welds_shared_vertices() {
        let source=aether_mesh::cuboid(2.0,3.0,4.0).expect("cube");
        let stl=to_ascii_stl(&source,"round_trip");
        let loaded=from_ascii_stl(&stl).expect("STL import");
        assert_eq!(loaded.vertices().len(),8);
        assert_eq!(loaded.triangles().len(),12);
        assert!(loaded.analyze().watertight);
        assert!((loaded.analyze().volume-24.0).abs()<1.0e-8);
    }

    #[test]
    fn obj_uses_one_based_indices_and_face_normals() {
        let obj=to_obj(&triangle()).expect("OBJ export");
        assert!(obj.contains("v 1.000000000 0.000000000 0.000000000"));
        assert!(obj.contains("vn 0.000000000 0.000000000 1.000000000"));
        assert!(obj.contains("f 1//1 2//1 3//1"));
    }

    #[test]
    fn stl_sanitizes_solid_name_and_exports_facets() {
        let stl=to_ascii_stl(&triangle(),"part one");
        assert!(stl.starts_with("solid part_one\n"));
        assert_eq!(stl.matches("facet normal").count(),1);
        assert!(stl.ends_with("endsolid part_one\n"));
    }

    #[test]
    fn obj_import_triangulates_polygon_and_supports_negative_indices() {
        let input="v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf -4 -3 -2 -1\n";
        let mesh=from_obj(input).expect("valid OBJ");
        assert_eq!(mesh.vertices().len(),4);
        assert_eq!(mesh.triangles().len(),2);
    }

    #[test]
    fn obj_import_rejects_out_of_range_face_indices() {
        let input="v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 9\n";
        assert_eq!(from_obj(input),Err(ImportError::InvalidIndex(4)));
    }
}
