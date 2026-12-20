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
    fn aether_shape_make_bspline_surface(xyz:*const c_double,weights:*const c_double,nu:c_uint,nv:c_uint,du:c_uint,dv:c_uint,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_translate(s:*const AetherShape,dx:c_double,dy:c_double,dz:c_double,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_boolean(a:*const AetherShape,b:*const AetherShape,op:c_int,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_fillet(s:*const AetherShape,r:c_double,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_chamfer(s:*const AetherShape,d:c_double,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_extrude(s:*const AetherShape,dx:c_double,dy:c_double,dz:c_double,out:*mut *mut AetherShape)->c_int;
    fn aether_shape_revolve(s:*const AetherShape,ox:c_double,oy:c_double,oz:c_double,ax:c_double,ay:c_double,az:c_double,angle:c_double,out:*mut *mut AetherShape)->c_int;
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
        Self::from_call(|o|unsafe{aether_shape_make_bspline_surface(flat.as_ptr(),std::ptr::null(),count_u,count_v,degree_u,degree_v,o)})
    }
    pub fn make_nurbs_surface(points:&[[f64;3]],weights:&[f64],count_u:u32,count_v:u32,degree_u:u32,degree_v:u32)->Result<Self,KernelError>{
        if points.len()!=(count_u as usize).saturating_mul(count_v as usize)||weights.len()!=points.len()||points.iter().flatten().any(|v|!v.is_finite())||weights.iter().any(|w|!w.is_finite()||*w<=0.0){return Err(KernelError::InvalidArgument)}
        let flat:Vec<f64>=points.iter().flat_map(|p|p.iter().copied()).collect();
        Self::from_call(|o|unsafe{aether_shape_make_bspline_surface(flat.as_ptr(),weights.as_ptr(),count_u,count_v,degree_u,degree_v,o)})
    }
    pub fn translated(&self,dx:f64,dy:f64,dz:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_translate(self.ptr(),dx,dy,dz,o)})}
    pub fn boolean(&self,other:&Shape,op:BooleanOp)->Result<Self,KernelError>{
        let code=match op{BooleanOp::Union=>0,BooleanOp::Difference=>1,BooleanOp::Intersection=>2};
        Self::from_call(|o|unsafe{aether_shape_boolean(self.ptr(),other.ptr(),code,o)})
    }
    pub fn fillet_all_edges(&self,radius:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_fillet(self.ptr(),radius,o)})}
    pub fn chamfer_all_edges(&self,distance:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_chamfer(self.ptr(),distance,o)})}
    pub fn extruded(&self,dx:f64,dy:f64,dz:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_extrude(self.ptr(),dx,dy,dz,o)})}
    pub fn revolved(&self,origin:[f64;3],axis:[f64;3],angle_radians:f64)->Result<Self,KernelError>{Self::from_call(|o|unsafe{aether_shape_revolve(self.ptr(),origin[0],origin[1],origin[2],axis[0],axis[1],axis[2],angle_radians,o)})}

    /// Tessellates the exact topological shape into a welded triangle mesh for the viewport.
    pub fn to_triangle_mesh(&self)->Result<TriangleMesh,KernelError>{
        let(mut xyz,mut vertex_count,mut triangles,mut triangle_count)=
            (std::ptr::null_mut(),0u32,std::ptr::null_mut(),0u32);
        status(unsafe{
            aether_shape_triangulate(
                self.ptr(),&mut xyz,&mut vertex_count,&mut triangles,&mut triangle_count
            )
        })?;
        if xyz.is_null()||triangles.is_null()||vertex_count==0||triangle_count==0{
            if !xyz.is_null(){unsafe{aether_shape_free_buffer(xyz.cast());}}
            if !triangles.is_null(){unsafe{aether_shape_free_buffer(triangles.cast());}}
            return Err(KernelError::KernelFailure);
        }
        let vertices=unsafe{slice::from_raw_parts(xyz,(vertex_count as usize)*3)}
            .chunks_exact(3).map(|p|Vec3::new(p[0],p[1],p[2])).collect();
        let faces=unsafe{slice::from_raw_parts(triangles,(triangle_count as usize)*3)}
            .chunks_exact(3).map(|t|[t[0],t[1],t[2]]).collect();
        unsafe{
            aether_shape_free_buffer(xyz.cast());
            aether_shape_free_buffer(triangles.cast());
        }
        TriangleMesh::new(vertices,faces).map_err(|_|KernelError::KernelFailure)
    }
    pub fn volume(&self)->Result<f64,KernelError>{let mut v=0.0;status(unsafe{aether_shape_volume(self.ptr(),&mut v)})?;Ok(v)}
    pub fn surface_area(&self)->Result<f64,KernelError>{let mut v=0.0;status(unsafe{aether_shape_area(self.ptr(),&mut v)})?;Ok(v)}
    pub fn is_valid(&self)->Result<bool,KernelError>{let mut v=0;status(unsafe{aether_shape_is_valid(self.ptr(),&mut v)})?;Ok(v!=0)}
    pub fn export_step(&self,path:impl AsRef<Path>)->Result<(),KernelError>{let p=path_cstring(path.as_ref())?;status(unsafe{aether_shape_export_step(self.ptr(),p.as_ptr())})}
    pub fn import_step(path:impl AsRef<Path>)->Result<Self,KernelError>{let p=path_cstring(path.as_ref())?;Self::from_call(|o|unsafe{aether_shape_import_step(p.as_ptr(),o)})}
}
impl Drop for Shape{fn drop(&mut self){unsafe{aether_shape_destroy(self.raw.as_ptr())}}}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_box_has_expected_volume_and_valid_topology() {
        let shape=Shape::make_box(10.0,20.0,30.0).expect("exact box");
        assert!(shape.is_valid().expect("validity query"));
        assert!((shape.volume().expect("volume")-6000.0).abs()<1.0e-6);
        let mesh=shape.to_triangle_mesh().expect("tessellated viewport mesh");
        assert!(!mesh.vertices().is_empty());
        assert!(mesh.analyze().watertight);
    }
    #[test]
    fn exact_boolean_cut_produces_valid_solid() {
        let base=Shape::make_box(10.0,10.0,10.0).expect("base");
        let tool=Shape::make_sphere(2.0).expect("sphere").translated(5.0,5.0,5.0).expect("translate");
        let cut=base.boolean(&tool,BooleanOp::Difference).expect("exact cut");
        assert!(cut.is_valid().expect("validity"));
        assert!(cut.volume().expect("volume")<1000.0);
        assert!(cut.volume().expect("volume")>900.0);
    }
    #[test]
    fn exact_fillet_changes_box_volume() {
        let box_shape=Shape::make_box(20.0,20.0,20.0).expect("box");
        let fillet=box_shape.fillet_all_edges(1.0).expect("fillet");
        assert!(fillet.is_valid().expect("validity"));
        assert!(fillet.volume().expect("volume")<8000.0);
    }
    #[test]
    fn step_round_trip_preserves_volume() {
        let shape=Shape::make_cylinder(3.0,12.0).expect("cylinder");
        let path=std::env::temp_dir().join(format!("aether-kernel-{}.step",std::process::id()));
        shape.export_step(&path).expect("STEP export");
        let imported=Shape::import_step(&path).expect("STEP import");
        let _=std::fs::remove_file(path);
        assert!(imported.is_valid().expect("imported validity"));
        assert!((shape.volume().expect("source volume")-imported.volume().expect("imported volume")).abs()<1.0e-5);
    }
}
