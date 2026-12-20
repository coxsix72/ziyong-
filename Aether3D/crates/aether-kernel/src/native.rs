use crate::{BooleanOp, KernelError};
use std::{ffi::{c_char,c_double,c_int,c_uint,c_void,CString}, path::Path, slice};
use aether_geometry::Vec3;
use aether_mesh::TriangleMesh;

#[repr(C)] struct AetherShape { _private: [u8; 0] }
unsafe extern "C" {
    fn aether_shape_make_box(x:c_double,y:c_double,z:c_double,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_make_cylinder(r:c_double,h:c_double,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_make_sphere(r:c_double,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_make_cone(r1:c_double,r2:c_double,h:c_double,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_make_torus(r:c_double,minor:c_double,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_make_bspline_surface(xyz:*const c_double,nu:c_uint,nv:c_uint,du:c_uint,dv:c_uint,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_translate(s:*const AetherShape,dx:c_double,dy:c_double,dz:c_double,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_boolean(a:*const AetherShape,b:*const AetherShape,op:c_int,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_fillet(s:*const AetherShape,r:c_double,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_volume(s:*const AetherShape,out:*mut c_double)->c_int;
    fn aether_shape_area(s:*const AetherShape,out:*mut c_double)->c_int;
    fn aether_shape_is_valid(s:*const AetherShape,out:*mut c_int)->c_int;
    fn aether_shape_export_step(s:*const AetherShape,path:*const c_char)->c_int;
    fn aether_shape_import_step(path:*const c_char,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_triangulate(s:*const AetherShape,xyz:*mut *mut c_double,vertex_count:*mut c_uint,triangles:*mut *mut c_uint,triangle_count:*mut c_uint)->c_int;
    fn aether_shape_free_buffer(buffer:*mut c_void);
    fn aether_shape_destroy(s:*mut AetherShape);
}
fn status(code:i32)->Result<(),KernelError>{match code{0=>Ok(()),1=>Err(KernelError::InvalidArgument),4=>Err(KernelError::InvalidTopology),3=>Err(KernelError::IoFailure),_=>Err(KernelError::KernelFailure)}}
fn path_cstring(path:&Path)->Result<CString,KernelError>{CString::new(path.to_string_lossy().as_bytes()).map_err(|_|KernelError::InvalidArgument)}
/// Owned RAII handle around an Open CASCADE TopoDS_Shape.
pub struct Shape { raw: std::ptr::NonNull<AetherShape> }
impl Shape {
    fn from_call(call:impl FnOnce(*mut *mut AetherShape)->i32)->Result<Self,KernelError>{
        let mut raw=std::ptr::null_mut(); status(call(&mut raw))?;
        let raw=std::ptr::NonNull::new(raw).ok_or(KernelError::KernelFailure)?; Ok(Self{raw})
    }
    fn ptr(&self)->*const AetherShape{self.raw.as_ptr()}
    pub fn make_box(x:f64,y:f64,z:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_make_box(x,y,z,o)})}
    pub fn make_cylinder(r:f64,h:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_make_cylinder(r,h,o)})}
    pub fn make_sphere(r:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_make_sphere(r,o)})}
    pub fn make_cone(r1:f64,r2:f64,h:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_make_cone(r1,r2,h,o)})}
    pub fn make_torus(r:f64,minor:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_make_torus(r,minor,o)})}
    /// Builds a B-spline surface from a row-major control net of finite XYZ triples.
    pub fn make_bspline_surface(points:&[[f64;3]],count_u:u32,count_v:u32,degree_u:u32,degree_v:u32)->Result<Self,KernelError>{
        if points.len()!=(count_u as usize).saturating_mul(count_v as usize)||points.iter().flatten().any(|v|!v.is_finite()){return Err(KernelError::InvalidArgument)}
        let flat:Vec<f64>=points.iter().flat_map(|p|p.iter().copied()).collect();
        Self::from_call(|o|unsafe{aether_shape_make_bspline_surface(flat.as_ptr(),count_u,count_v,degree_u,degree_v,o)})
    }
    pub fn translated(&self,dx:f64,dy:f64,dz:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_translate(self.ptr(),dx,dy,dz,o)})}\n    pub fn boolean(&self,other:&Shape,op:BooleanOp)->Result<Self,KernelError>{
        let code=match op{BooleanOp::Union=>0,BooleanOp::Difference=>1,BooleanOp::Intersection=>2};
        Self::from_call(|o|unsafe{aether_shape_boolean(self.ptr(),other.ptr(),code,o)})
    }
    pub fn fillet_all_edges(&self,radius:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_fillet(self.ptr(),radius,o)})}
    pub fn volume(&self)->Result<f64,KernelError>{let mut v=0.0;status(unsafe{aether_shape_volume(self.ptr(),&mut v)})?;Ok(v)}
    pub fn surface_area(&self)->Result<f64,KernelError>{let mut v=0.0;status(unsafe{aether_shape_area(self.ptr(),&mut v)})?;Ok(v)}
    pub fn is_valid(&self)->Result<bool,KernelError>{let mut v=0;status(unsafe{aether_shape_is_valid(self.ptr(),&mut v)})?;Ok(v!=0)}
    pub fn export_step(&self,path:impl AsRef<Path>)->Result<(),KernelError>{let p=path_cstring(path.as_ref())?;status(unsafe{aether_shape_export_step(self.ptr(),p.as_ptr())})}
    pub fn import_step(path:impl AsRef<Path>)->Result<Self,KernelError>{let p=path_cstring(path.as_ref())?;Self::from_call(|o|unsafe{aether_shape_import_step(p.as_ptr(),o)})}
}
impl Drop for Shape{fn drop(&mut self){unsafe{aether_shape_destroy(self.raw.as_ptr())}}}
unsafe impl Send for Shape {}
