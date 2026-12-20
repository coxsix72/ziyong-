//! Standard, validated triangle-mesh primitives.

use crate::{MeshError, TriangleMesh};
use aether_geometry::Vec3;

/// Invalid dimensions supplied to a primitive constructor.
#[derive(Debug, Clone, PartialEq)]
pub enum PrimitiveError {
    /// A dimension is NaN, infinite, zero or negative.
    InvalidDimension,
    /// The resulting mesh failed its normal mesh validation.
    InvalidMesh(MeshError),
    /// The supplied sketch is not a valid convex planar polygon.
    InvalidProfile,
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


/// Creates a closed cylinder centered at the origin, aligned to the Z axis.
pub fn cylinder(radius: f64, height: f64, segments: u32) -> Result<TriangleMesh, PrimitiveError> {
    if !radius.is_finite() || !height.is_finite() || radius <= 0.0 || height <= 0.0 || segments < 3 || segments > 4096 {
        return Err(PrimitiveError::InvalidDimension);
    }
    let mut vertices = Vec::with_capacity((segments as usize) * 2 + 2);
    let half = height * 0.5;
    for z in [-half, half] {
        for i in 0..segments {
            let angle = std::f64::consts::TAU * i as f64 / segments as f64;
            vertices.push(Vec3::new(radius * angle.cos(), radius * angle.sin(), z));
        }
    }
    let bottom = vertices.len() as u32;
    vertices.push(Vec3::new(0.0, 0.0, -half));
    let top = vertices.len() as u32;
    vertices.push(Vec3::new(0.0, 0.0, half));
    let mut triangles = Vec::with_capacity(segments as usize * 4);
    for i in 0..segments {
        let j = (i + 1) % segments;
        let a = i; let b = j; let c = segments + j; let d = segments + i;
        triangles.extend([[a,b,c],[a,c,d],[bottom,j,i],[top,segments+i,segments+j]]);
    }
    TriangleMesh::new(vertices, triangles).map_err(PrimitiveError::InvalidMesh)
}

/// Creates a closed cone centered at the origin with its axis on Z.
pub fn cone(radius: f64, height: f64, segments: u32) -> Result<TriangleMesh, PrimitiveError> {
    if !radius.is_finite() || !height.is_finite() || radius <= 0.0 || height <= 0.0 || segments < 3 || segments > 4096 {
        return Err(PrimitiveError::InvalidDimension);
    }
    let half = height * 0.5;
    let mut vertices = Vec::with_capacity(segments as usize + 2);
    for i in 0..segments {
        let angle = std::f64::consts::TAU * i as f64 / segments as f64;
        vertices.push(Vec3::new(radius * angle.cos(), radius * angle.sin(), -half));
    }
    let tip = vertices.len() as u32; vertices.push(Vec3::new(0.0,0.0,half));
    let center = vertices.len() as u32; vertices.push(Vec3::new(0.0,0.0,-half));
    let mut triangles=Vec::with_capacity(segments as usize*2);
    for i in 0..segments { let j=(i+1)%segments; triangles.push([i,j,tip]); triangles.push([center,j,i]); }
    TriangleMesh::new(vertices,triangles).map_err(PrimitiveError::InvalidMesh)
}



/// Extrudes a convex polygon in the XY plane into a closed prism mesh.
pub fn extrude_convex_polygon(profile: &[Vec3], distance: f64) -> Result<TriangleMesh, PrimitiveError> {
    if !distance.is_finite() || distance.abs() <= 1.0e-12 || profile.len() < 3 {
        return Err(PrimitiveError::InvalidDimension);
    }
    if profile.iter().any(|p| !p.is_finite()) { return Err(PrimitiveError::InvalidProfile); }
    let z=profile[0].z;
    if profile.iter().any(|p| (p.z-z).abs()>1.0e-9) { return Err(PrimitiveError::InvalidProfile); }
    let n=profile.len();
    let mut area=0.0;
    for i in 0..n { let a=profile[i]; let b=profile[(i+1)%n]; area+=a.x*b.y-b.x*a.y; }
    if area.abs()<1.0e-12 { return Err(PrimitiveError::InvalidProfile); }
    let ccw=area>0.0;
    for i in 0..n {
        let a=profile[i]; let b=profile[(i+1)%n]; let c=profile[(i+2)%n];
        let turn=(b.x-a.x)*(c.y-b.y)-(b.y-a.y)*(c.x-b.x);
        if (ccw && turn < -1.0e-10) || (!ccw && turn > 1.0e-10) { return Err(PrimitiveError::InvalidProfile); }
    }
    let mut vertices=profile.to_vec();
    vertices.extend(profile.iter().map(|p|Vec3::new(p.x,p.y,p.z+distance)));
    let forward=ccw==(distance>0.0);
    let mut triangles=Vec::with_capacity((n-2)*2+n*2);
    for i in 1..(n-1) {
        let a=0u32; let b=i as u32; let c=(i+1) as u32;
        if forward { triangles.extend([[a+n as u32,b+n as u32,c+n as u32],[c,b,a]]); }
        else { triangles.extend([[c+n as u32,b+n as u32,a+n as u32],[a,b,c]]); }
    }
    for i in 0..n {
        let j=(i+1)%n; let a=i as u32; let b=j as u32; let c=b+n as u32; let d=a+n as u32;
        if forward { triangles.extend([[a,b,c],[a,c,d]]); }
        else { triangles.extend([[b,a,d],[b,d,c]]); }
    }
    TriangleMesh::new(vertices,triangles).map_err(PrimitiveError::InvalidMesh)
}

/// Creates a closed torus centered at the origin with its symmetry axis on Z.
pub fn torus(major_radius: f64, minor_radius: f64, major_segments: u32, minor_segments: u32) -> Result<TriangleMesh, PrimitiveError> {
    if !major_radius.is_finite() || !minor_radius.is_finite() || major_radius <= 0.0 || minor_radius <= 0.0 || minor_radius >= major_radius || major_segments < 3 || minor_segments < 3 || major_segments > 2048 || minor_segments > 2048 {
        return Err(PrimitiveError::InvalidDimension);
    }
    let mut vertices = Vec::with_capacity(major_segments as usize * minor_segments as usize);
    for i in 0..major_segments {
        let theta = std::f64::consts::TAU * i as f64 / major_segments as f64;
        let (st, ct) = theta.sin_cos();
        for j in 0..minor_segments {
            let phi = std::f64::consts::TAU * j as f64 / minor_segments as f64;
            let (sp, cp) = phi.sin_cos();
            let radial = major_radius + minor_radius * cp;
            vertices.push(Vec3::new(radial * ct, radial * st, minor_radius * sp));
        }
    }
    let mut triangles = Vec::with_capacity(major_segments as usize * minor_segments as usize * 2);
    for i in 0..major_segments {
        let ni = (i + 1) % major_segments;
        for j in 0..minor_segments {
            let nj = (j + 1) % minor_segments;
            let a = i * minor_segments + j;
            let b = ni * minor_segments + j;
            let c = ni * minor_segments + nj;
            let d = i * minor_segments + nj;
            triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    TriangleMesh::new(vertices, triangles).map_err(PrimitiveError::InvalidMesh)
}

/// Creates a closed UV sphere centered at the origin.
pub fn sphere(radius: f64, segments: u32, rings: u32) -> Result<TriangleMesh, PrimitiveError> {
    if !radius.is_finite() || radius <= 0.0 || segments < 3 || rings < 2 || segments > 1024 || rings > 1024 {
        return Err(PrimitiveError::InvalidDimension);
    }
    let mut vertices=Vec::with_capacity((segments as usize)*(rings as usize-1)+2);
    vertices.push(Vec3::new(0.0,0.0,radius));
    for ring in 1..rings {
        let phi=std::f64::consts::PI*ring as f64/rings as f64;
        for i in 0..segments {
            let theta=std::f64::consts::TAU*i as f64/segments as f64;
            vertices.push(Vec3::new(radius*phi.sin()*theta.cos(),radius*phi.sin()*theta.sin(),radius*phi.cos()));
        }
    }
    let bottom=vertices.len() as u32; vertices.push(Vec3::new(0.0,0.0,-radius));
    let mut triangles=Vec::new();
    for i in 0..segments { let j=(i+1)%segments; triangles.push([0,1+i,1+j]); }
    for ring in 0..(rings-2) { let base=1+ring*segments; let next=base+segments;
        for i in 0..segments { let j=(i+1)%segments; triangles.extend([[base+i,next+i,next+j],[base+i,next+j,base+j]]); }
    }
    let last=1+(rings-2)*segments;
    for i in 0..segments { let j=(i+1)%segments; triangles.push([last+i,bottom,last+j]); }
    TriangleMesh::new(vertices,triangles).map_err(PrimitiveError::InvalidMesh)
}

#[cfg(test)]
mod primitive_tests {
    use super::*;
    #[test] fn convex_profile_extrusion_is_closed_and_has_exact_volume() {
        let profile=[Vec3::new(0.0,0.0,0.0),Vec3::new(2.0,0.0,0.0),Vec3::new(2.0,2.0,0.0),Vec3::new(0.0,2.0,0.0)];
        let mesh=extrude_convex_polygon(&profile,3.0).expect("extrusion");
        let analysis=mesh.analyze();
        assert!(analysis.watertight);
        assert!((analysis.volume-12.0).abs()<1.0e-9);
    }
    #[test] fn torus_is_closed_manifold() { let mesh=torus(2.0,0.5,32,16).expect("torus"); let t=mesh.topology_report(); assert_eq!(t.boundary_edges,0); assert_eq!(t.non_manifold_edges,0); }
    #[test] fn standard_solids_are_closed_manifolds() {
        for mesh in [cylinder(1.0,2.0,24).expect("cylinder"), cone(1.0,2.0,24).expect("cone"), sphere(1.0,24,12).expect("sphere")] {
            let topology=mesh.topology_report();
            assert_eq!(topology.boundary_edges,0);
            assert_eq!(topology.non_manifold_edges,0);
        }
    }
    #[test] fn invalid_primitive_parameters_are_rejected() {
        assert_eq!(cylinder(1.0,1.0,2),Err(PrimitiveError::InvalidDimension));
        assert_eq!(sphere(f64::NAN,16,8),Err(PrimitiveError::InvalidDimension));
    }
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
