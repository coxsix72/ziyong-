#![allow(unsafe_code)]
//! Exact boundary-representation kernel adapter.
//!
//! Enable the `occt` feature and install an Open CASCADE SDK to compile the native bridge.
//! The default build remains portable and reports that the exact kernel is unavailable.

use std::{ffi::{CString, c_char, c_double, c_int, c_void}, path::Path, ptr::NonNull};
use aether_geometry::Vec3;
use aether_mesh::{MeshError, TriangleMesh};

/// Exact-kernel operation failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrepError {
    /// The crate was compiled without the Open CASCADE feature.
    KernelNotEnabled,
    /// A parameter or path is invalid.
    InvalidArgument,
    /// Open CASCADE rejected or failed the modeling operation.
    KernelFailure,
    /// STEP file read or write failed.
    IoFailure,
    /// The requested path contains an interior NUL byte.
    InvalidPath,
    /// The exact shape could not be converted to a validated display mesh.
    InvalidMesh(MeshError),
}

impl std::fmt::Display for BrepError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for BrepError {}

/// Boolean operation between exact solids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BooleanOp { Union = 0, Difference = 1, Intersection = 2 }

#[cfg(feature = "occt")]
mod native {
    use super::*;
    #[link(name = "aether_occt_bridge")]
    unsafe extern "C" {
        pub fn aether_shape_make_box(x:c_double,y:c_double,z:c_double,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_make_sphere(r:c_double,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_make_cylinder(r:c_double,h:c_double,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_make_cone(r1:c_double,r2:c_double,h:c_double,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_make_torus(r1:c_double,r2:c_double,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_make_nurbs_surface(poles:*const c_double,nu:usize,nv:usize,du:c_int,dv:c_int,
            uk:*const c_double,um:*const c_int,nuk:usize,vk:*const c_double,vm:*const c_int,nvk:usize,
            weights:*const c_double,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_extrude(profile:*const c_void,dx:c_double,dy:c_double,dz:c_double,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_revolve_z(profile:*const c_void,angle:c_double,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_make_loft(sections:*const c_double,section_count:usize,points_per_section:usize,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_boolean(a:*const c_void,b:*const c_void,op:c_int,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_fillet_all_edges(s:*const c_void,r:c_double,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_chamfer_all_edges(s:*const c_void,d:c_double,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_tessellate(s:*const c_void,linear:c_double,angular:c_double,out_v:*mut *mut c_double,out_vn:*mut usize,out_t:*mut *mut u32,out_tn:*mut usize)->c_int;
        pub fn aether_free_vertices(buffer:*mut c_double);
        pub fn aether_free_triangles(buffer:*mut u32);
        pub fn aether_shape_volume(s:*const c_void,out:*mut c_double)->c_int;
        pub fn aether_shape_is_valid(s:*const c_void,out:*mut c_int)->c_int;
        pub fn aether_shape_export_step(s:*const c_void,path:*const c_char)->c_int;
        pub fn aether_shape_import_step(path:*const c_char,out:*mut *mut c_void)->c_int;
        pub fn aether_shape_destroy(s:*mut c_void);
    }
}

#[cfg(feature = "occt")]
fn status(code: i32) -> Result<(), BrepError> {
    match code { 0 => Ok(()), 1 => Err(BrepError::InvalidArgument), 2 => Err(BrepError::KernelFailure), _ => Err(BrepError::IoFailure) }
}

/// A handle to an exact OCCT B-rep shape.
///
/// Shapes own their native handle and destroy it exactly once when dropped.
#[cfg(feature = "occt")]
pub struct BrepShape { raw: NonNull<c_void> }

#[cfg(feature = "occt")]
impl BrepShape {
    fn from_call(call: impl FnOnce(*mut *mut c_void) -> i32) -> Result<Self, BrepError> {
        let mut raw=std::ptr::null_mut();
        status(call(&mut raw))?;
        NonNull::new(raw).map(|raw| Self { raw }).ok_or(BrepError::KernelFailure)
    }
    fn ptr(&self) -> *const c_void { self.raw.as_ptr() }

    /// Creates an exact box with positive X/Y/Z dimensions.
    pub fn make_box(x:f64,y:f64,z:f64)->Result<Self,BrepError>{
        Self::from_call(|out| unsafe{native::aether_shape_make_box(x,y,z,out)})
    }
    /// Creates an exact sphere.
    pub fn make_sphere(radius:f64)->Result<Self,BrepError>{
        Self::from_call(|out| unsafe{native::aether_shape_make_sphere(radius,out)})
    }
    /// Creates an exact cylinder along the positive Z axis.
    pub fn make_cylinder(radius:f64,height:f64)->Result<Self,BrepError>{
        Self::from_call(|out| unsafe{native::aether_shape_make_cylinder(radius,height,out)})
    }
    /// Creates an exact cone/frustum along the positive Z axis.
    pub fn make_cone(bottom_radius:f64,top_radius:f64,height:f64)->Result<Self,BrepError>{
        Self::from_call(|out| unsafe{native::aether_shape_make_cone(bottom_radius,top_radius,height,out)})
    }
    /// Creates an exact torus with major and minor radii.
    pub fn make_torus(major_radius:f64,minor_radius:f64)->Result<Self,BrepError>{
        Self::from_call(|out| unsafe{native::aether_shape_make_torus(major_radius,minor_radius,out)})
    }
    /// Creates a rational or non-rational tensor-product NURBS surface face.
    ///
    /// Control points are row-major U then V, with three coordinates per point.
    /// Knot vectors are compressed (unique knot values plus multiplicities).
    pub fn make_nurbs_surface(
        poles_xyz:&[f64],u_count:usize,v_count:usize,u_degree:i32,v_degree:i32,
        u_knots:&[f64],u_multiplicities:&[i32],v_knots:&[f64],v_multiplicities:&[i32],
        weights:Option<&[f64]>,
    )->Result<Self,BrepError>{
        if u_count.checked_mul(v_count).and_then(|n|n.checked_mul(3))!=Some(poles_xyz.len())
            || u_knots.len()!=u_multiplicities.len() || v_knots.len()!=v_multiplicities.len()
            || weights.is_some_and(|w|w.len()!=u_count*v_count) { return Err(BrepError::InvalidArgument); }
        let weights_ptr=weights.map_or(std::ptr::null(),|w|w.as_ptr());
        Self::from_call(|out|unsafe{native::aether_shape_make_nurbs_surface(
            poles_xyz.as_ptr(),u_count,v_count,u_degree,v_degree,u_knots.as_ptr(),u_multiplicities.as_ptr(),
            u_knots.len(),v_knots.as_ptr(),v_multiplicities.as_ptr(),v_knots.len(),weights_ptr,out)})
    }
    /// Extrudes a planar face or wire along an exact 3D vector.
    pub fn extrude(&self,vector:Vec3)->Result<Self,BrepError>{
        Self::from_call(|out|unsafe{native::aether_shape_extrude(self.ptr(),vector.x,vector.y,vector.z,out)})
    }
    /// Revolves a profile around the world Z axis by an angle in radians.
    pub fn revolve_z(&self,angle_radians:f64)->Result<Self,BrepError>{
        Self::from_call(|out|unsafe{native::aether_shape_revolve_z(self.ptr(),angle_radians,out)})
    }
    /// Creates a solid loft through closed polygon sections with equal point counts.
    pub fn loft(sections:&[Vec<Vec3>])->Result<Self,BrepError>{
        if sections.len()<2||sections[0].len()<3||sections.iter().any(|s|s.len()!=sections[0].len()||s.iter().any(|p|!p.is_finite())){return Err(BrepError::InvalidArgument)}
        let flattened:Vec<f64>=sections.iter().flat_map(|s|s.iter().flat_map(|p|[p.x,p.y,p.z])).collect();
        Self::from_call(|out|unsafe{native::aether_shape_make_loft(flattened.as_ptr(),sections.len(),sections[0].len(),out)})
    }
    /// Performs exact OCCT fuse, cut or common.
    pub fn boolean(&self,other:&Self,op:BooleanOp)->Result<Self,BrepError>{
        Self::from_call(|out|unsafe{native::aether_shape_boolean(self.ptr(),other.ptr(),op as i32,out)})
    }
    /// Applies a constant-radius fillet to every edge; fails atomically if OCCT cannot build it.
    pub fn fillet_all_edges(&self,radius:f64)->Result<Self,BrepError>{
        Self::from_call(|out|unsafe{native::aether_shape_fillet_all_edges(self.ptr(),radius,out)})
    }
    /// Applies a constant-distance chamfer to every edge.
    pub fn chamfer_all_edges(&self,distance:f64)->Result<Self,BrepError>{
        Self::from_call(|out|unsafe{native::aether_shape_chamfer_all_edges(self.ptr(),distance,out)})
    }
    /// Tessellates the exact B-rep for display while retaining the exact shape as the source of truth.
    /// Linear deflection is expressed in document units; angular deflection is in radians.
    pub fn tessellate(&self,linear_deflection:f64,angular_deflection:f64)->Result<TriangleMesh,BrepError>{
        let mut vertices_ptr=std::ptr::null_mut();
        let mut vertex_count=0usize;
        let mut triangles_ptr=std::ptr::null_mut();
        let mut triangle_count=0usize;
        status(unsafe{native::aether_shape_tessellate(self.ptr(),linear_deflection,angular_deflection,&mut vertices_ptr,&mut vertex_count,&mut triangles_ptr,&mut triangle_count)})?;
        if vertices_ptr.is_null()||triangles_ptr.is_null()||vertex_count==0||triangle_count==0{
            if !vertices_ptr.is_null(){unsafe{native::aether_free_vertices(vertices_ptr)}}
            if !triangles_ptr.is_null(){unsafe{native::aether_free_triangles(triangles_ptr)}}
            return Err(BrepError::KernelFailure);
        }
        let Some(vertex_values)=vertex_count.checked_mul(3) else {
            unsafe{native::aether_free_vertices(vertices_ptr);native::aether_free_triangles(triangles_ptr);}
            return Err(BrepError::KernelFailure);
        };
        let Some(triangle_values)=triangle_count.checked_mul(3) else {
            unsafe{native::aether_free_vertices(vertices_ptr);native::aether_free_triangles(triangles_ptr);}
            return Err(BrepError::KernelFailure);
        };
        let raw_vertices=unsafe{std::slice::from_raw_parts(vertices_ptr,vertex_values)};
        let raw_triangles=unsafe{std::slice::from_raw_parts(triangles_ptr,triangle_values)};
        let vertices:Vec<Vec3>=raw_vertices.chunks_exact(3).map(|p|Vec3::new(p[0],p[1],p[2])).collect();
        let triangles:Vec<[u32;3]>=raw_triangles.chunks_exact(3).map(|t|[t[0],t[1],t[2]]).collect();
        unsafe{native::aether_free_vertices(vertices_ptr);native::aether_free_triangles(triangles_ptr);}
        TriangleMesh::new(vertices,triangles).map_err(BrepError::InvalidMesh)
    }
    /// Returns the exact B-rep volume in cubic document units.
    pub fn volume(&self)->Result<f64,BrepError>{
        let mut value=0.0; status(unsafe{native::aether_shape_volume(self.ptr(),&mut value)})?; Ok(value)
    }
    /// Runs OCCT's B-rep topology/geometry validity analyzer.
    pub fn is_valid(&self)->Result<bool,BrepError>{
        let mut value=0; status(unsafe{native::aether_shape_is_valid(self.ptr(),&mut value)})?; Ok(value!=0)
    }
    /// Writes a STEP file.
    pub fn export_step(&self,path:impl AsRef<Path>)->Result<(),BrepError>{
        let path=CString::new(path.as_ref().to_string_lossy().as_bytes()).map_err(|_|BrepError::InvalidPath)?;
        status(unsafe{native::aether_shape_export_step(self.ptr(),path.as_ptr())})
    }
    /// Imports all transferable roots from a STEP file into one OCCT shape.
    pub fn import_step(path:impl AsRef<Path>)->Result<Self,BrepError>{
        let path=CString::new(path.as_ref().to_string_lossy().as_bytes()).map_err(|_|BrepError::InvalidPath)?;
        Self::from_call(|out|unsafe{native::aether_shape_import_step(path.as_ptr(),out)})
    }
}
#[cfg(feature = "occt")]
impl Drop for BrepShape { fn drop(&mut self){ unsafe{native::aether_shape_destroy(self.raw.as_ptr())} } }

/// Returns whether the current build contains the OCCT backend.
pub const fn has_exact_kernel()->bool { cfg!(feature="occt") }

/// Reports that exact B-rep operations are unavailable in a build without OCCT.
#[cfg(not(feature="occt"))]
pub fn exact_kernel_status()->Result<(),BrepError>{Err(BrepError::KernelNotEnabled)}
#[cfg(feature="occt")]
pub fn exact_kernel_status()->Result<(),BrepError>{Ok(())}

#[cfg(all(test,feature="occt"))]
mod tests {
 use super::*;
 #[test] fn exact_box_volume_and_validity(){
  let b=BrepShape::make_box(2.0,3.0,4.0).expect("OCCT box");
  assert!(b.is_valid().expect("validity"));
  assert!((b.volume().expect("volume")-24.0).abs()<1e-7);
 }

 #[test] fn exact_nurbs_patch_tessellates(){
  let mut poles=Vec::new();
  for u in 0..4 { for v in 0..4 {
   let x=u as f64*10.0;let y=v as f64*10.0;
   let z=2.0*(std::f64::consts::PI*u as f64/3.0).sin()*(std::f64::consts::PI*v as f64/3.0).sin();
   poles.extend([x,y,z]);
  }}
  let surface=BrepShape::make_nurbs_surface(&poles,4,4,3,3,&[0.0,1.0],&[4,4],&[0.0,1.0],&[4,4],None).expect("cubic NURBS face");
  assert!(surface.is_valid().expect("NURBS validity"));
  let mesh=surface.tessellate(0.1,0.35).expect("surface tessellation");
  assert!(!mesh.triangles().is_empty());
 }
 #[test] fn exact_fillet_and_chamfer_produce_valid_shapes(){
  let block=BrepShape::make_box(10.0,10.0,10.0).expect("block");
  let fillet=block.fillet_all_edges(0.5).expect("fillet");
  assert!(fillet.is_valid().expect("fillet validity"));
  let chamfer=block.chamfer_all_edges(0.5).expect("chamfer");
  assert!(chamfer.is_valid().expect("chamfer validity"));
 }
 #[test] fn step_round_trip_preserves_exact_volume(){
  let path=std::env::temp_dir().join(format!("aether-occt-{}.step",std::process::id()));
  let block=BrepShape::make_box(3.0,4.0,5.0).expect("box");
  block.export_step(&path).expect("STEP export");
  let loaded=BrepShape::import_step(&path).expect("STEP import");
  assert!(loaded.is_valid().expect("STEP validity"));
  assert!((loaded.volume().expect("STEP volume")-60.0).abs()<1.0e-6);
  let _=std::fs::remove_file(path);
 }
 #[test] fn exact_cone_and_torus_are_supported(){
  let cone=BrepShape::make_cone(5.0,1.0,8.0).expect("cone");
  let torus=BrepShape::make_torus(8.0,2.0).expect("torus");
  assert!(cone.is_valid().expect("cone validity"));
  assert!(torus.is_valid().expect("torus validity"));
  assert!(cone.volume().expect("cone volume")>0.0);
  assert!(torus.volume().expect("torus volume")>0.0);
 }

 #[test] fn exact_loft_builds_a_valid_solid(){
  let bottom=vec![Vec3::new(-5.0,-5.0,0.0),Vec3::new(5.0,-5.0,0.0),Vec3::new(5.0,5.0,0.0),Vec3::new(-5.0,5.0,0.0)];
  let top=vec![Vec3::new(-2.0,-2.0,10.0),Vec3::new(2.0,-2.0,10.0),Vec3::new(2.0,2.0,10.0),Vec3::new(-2.0,2.0,10.0)];
  let loft=BrepShape::loft(&[bottom,top]).expect("loft");
  assert!(loft.is_valid().expect("loft validity"));
  assert!(loft.volume().expect("loft volume")>0.0);
 }
 #[test] fn exact_nurbs_face_extrudes_to_solid(){
  let mut poles=Vec::new();
  for u in 0..4 { for v in 0..4 {poles.extend([u as f64*3.0,v as f64*3.0,0.0]);}}
  let face=BrepShape::make_nurbs_surface(&poles,4,4,3,3,&[0.0,1.0],&[4,4],&[0.0,1.0],&[4,4],None).expect("planar NURBS face");
  let solid=face.extrude(Vec3::new(0.0,0.0,5.0)).expect("prism");
  assert!(solid.is_valid().expect("prism validity"));
  assert!(solid.volume().expect("prism volume")>0.0);
 }
 #[test] fn exact_revolution_builds_a_solid(){
  let mut poles=Vec::new();
  for u in 0..4 { for v in 0..4 {poles.extend([5.0+u as f64*1.5,0.0,v as f64*2.0]);}}
  let profile=BrepShape::make_nurbs_surface(&poles,4,4,3,3,&[0.0,1.0],&[4,4],&[0.0,1.0],&[4,4],None).expect("revolve profile");
  let solid=profile.revolve_z(std::f64::consts::TAU).expect("revolution");
  assert!(solid.is_valid().expect("revolution validity"));
  assert!(solid.volume().expect("revolution volume")>0.0);
 }
 #[test] fn exact_boolean_subtraction(){
  let a=BrepShape::make_box(10.0,10.0,10.0).expect("base");
  let b=BrepShape::make_box(5.0,10.0,10.0).expect("tool");
  let cut=a.boolean(&b,BooleanOp::Difference).expect("exact cut");
  assert!(cut.is_valid().expect("validity"));
  assert!((cut.volume().expect("volume")-500.0).abs()<1e-6);
 }
}
