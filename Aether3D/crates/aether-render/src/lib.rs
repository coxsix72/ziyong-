//! Deterministic CPU 3D viewport renderer. Produces RGBA frames for native UI presentation.
use aether_geometry::Vec3;
use aether_mesh::TriangleMesh;

/// Camera and raster output settings.
#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    /// Output width in pixels.
    pub width: u32,
    /// Output height in pixels.
    pub height: u32,
    /// Camera azimuth in radians.
    pub yaw: f64,
    /// Camera elevation in radians.
    pub pitch: f64,
    /// Camera distance from the target.
    pub distance: f64,
    /// World-space point at the center of the viewport.
    pub target: Vec3,
    /// Camera view scale in world units.
    pub scale: f64,
}
impl Default for Viewport {
    fn default() -> Self { Self { width: 960, height: 640, yaw: 0.72, pitch: 0.48, distance: 8.0, target: Vec3::new(0.0,0.0,0.0), scale: 4.8 } }
}

/// A mesh instance with translation, Euler rotation and non-zero scale.
#[derive(Debug, Clone, Copy)]
pub struct MeshInstance<'a> {
    /// Mesh geometry.
    pub mesh: &'a TriangleMesh,
    /// World translation.
    pub translation: Vec3,
    /// Euler rotation in radians.
    pub rotation: Vec3,
    /// Per-axis scale.
    pub scale: Vec3,
    /// RGB base color.
    pub color: [u8; 3],
}

/// Renders a scene into an RGBA8 framebuffer with depth-tested triangle shading and a ground grid.
pub fn render(view: Viewport, instances: &[MeshInstance<'_>]) -> Vec<u8> {
    let w = view.width.max(1) as usize;
    let h = view.height.max(1) as usize;
    let mut pixels = vec![0u8; w * h * 4];
    let mut depth = vec![f64::INFINITY; w * h];
    for y in 0..h { for x in 0..w {
        let i=(y*w+x)*4;
        let glow = if (x as i32 - w as i32/2).abs() < 1 || (y as i32-h as i32/2).abs()<1 { 5 } else { 0 };
        pixels[i]=(8+glow) as u8; pixels[i+1]=(17+glow) as u8; pixels[i+2]=(29+glow) as u8; pixels[i+3]=255;
    }}
    draw_grid(&mut pixels, &mut depth, w, h, view);
    let (sy,cy)=view.yaw.sin_cos(); let (sp,cp)=view.pitch.sin_cos();
    let project = |p: Vec3| -> Option<(f64,f64,f64)> {
        let px=p.x-view.target.x; let py=p.y-view.target.y; let pz=p.z-view.target.z;
        let x=px*cy-py*sy; let y=px*sy+py*cy;
        let z=y*sp+pz*cp; let camera_depth=view.distance-(y*cp-pz*sp);
        if camera_depth <= 0.05 { return None; }
        let focal=(h as f64/view.scale).min(w as f64/view.scale)*view.distance;
        let factor=focal/camera_depth;
        Some((w as f64*0.5+x*factor,h as f64*0.52-z*factor,camera_depth))
    };
    for instance in instances {
        let transformed: Vec<Vec3> = instance.mesh.vertices().iter().map(|v| {
            let mut p=Vec3::new(v.x*instance.scale.x,v.y*instance.scale.y,v.z*instance.scale.z);
            let (sx,cx)=instance.rotation.x.sin_cos(); let (sy,cy)=instance.rotation.y.sin_cos(); let (sz,cz)=instance.rotation.z.sin_cos();
            p=Vec3::new(p.x,p.y*cx-p.z*sx,p.y*sx+p.z*cx);
            p=Vec3::new(p.x*cy+p.z*sy,p.y,-p.x*sy+p.z*cy);
            p=Vec3::new(p.x*cz-p.y*sz,p.x*sz+p.y*cz,p.z);
            Vec3::new(p.x+instance.translation.x,p.y+instance.translation.y,p.z+instance.translation.z)
        }).collect();
        for tri in instance.mesh.triangles() {
            let a=transformed[tri[0] as usize]; let b=transformed[tri[1] as usize]; let c=transformed[tri[2] as usize];
            let (Some(pa),Some(pb),Some(pc))=(project(a),project(b),project(c)) else {continue};
            let ab=Vec3::new(b.x-a.x,b.y-a.y,b.z-a.z); let ac=Vec3::new(c.x-a.x,c.y-a.y,c.z-a.z);
            let n=Vec3::new(ab.y*ac.z-ab.z*ac.y,ab.z*ac.x-ab.x*ac.z,ab.x*ac.y-ab.y*ac.x);
            let len=(n.x*n.x+n.y*n.y+n.z*n.z).sqrt().max(1e-12);
            let light=((n.x*0.35+n.y*(-0.45)+n.z*0.82)/len).abs()*0.62+0.32;
            raster_triangle(&mut pixels,&mut depth,w,h,pa,pb,pc,instance.color,light);
        }
    }
    pixels
}

/// Returns the nearest scene instance hit by a perspective viewport ray.
pub fn pick(view: Viewport, instances: &[MeshInstance<'_>], screen_x: f64, screen_y: f64) -> Option<usize> {
    if !screen_x.is_finite() || !screen_y.is_finite() { return None; }
    let (sy,cy)=view.yaw.sin_cos();
    let (sp,cp)=view.pitch.sin_cos();
    let basis_x=Vec3::new(cy,-sy,0.0);
    let basis_vertical=Vec3::new(sy*sp,cy*sp,cp);
    let basis_depth=Vec3::new(sy*cp,cy*cp,-sp);
    let focal=(view.height as f64/view.scale).min(view.width as f64/view.scale)*view.distance;
    let rx=(screen_x-view.width as f64*0.5)/focal;
    let ry=(view.height as f64*0.52-screen_y)/focal;
    let origin=Vec3::new(view.target.x+basis_depth.x*view.distance,view.target.y+basis_depth.y*view.distance,view.target.z+basis_depth.z*view.distance);
    let direction=Vec3::new(basis_x.x*rx+basis_vertical.x*ry-basis_depth.x,basis_x.y*rx+basis_vertical.y*ry-basis_depth.y,basis_x.z*rx+basis_vertical.z*ry-basis_depth.z);
    let mut closest=f64::INFINITY;
    let mut selected=None;
    for (instance_index,instance) in instances.iter().enumerate() {
        let transformed:Vec<Vec3>=instance.mesh.vertices().iter().map(|v|{
            let mut p=Vec3::new(v.x*instance.scale.x,v.y*instance.scale.y,v.z*instance.scale.z);
            let (sx,cx)=instance.rotation.x.sin_cos();let (sy,cy)=instance.rotation.y.sin_cos();let (sz,cz)=instance.rotation.z.sin_cos();
            p=Vec3::new(p.x,p.y*cx-p.z*sx,p.y*sx+p.z*cx);
            p=Vec3::new(p.x*cy+p.z*sy,p.y,-p.x*sy+p.z*cy);
            p=Vec3::new(p.x*cz-p.y*sz,p.x*sz+p.y*cz,p.z);
            Vec3::new(p.x+instance.translation.x,p.y+instance.translation.y,p.z+instance.translation.z)
        }).collect();
        for tri in instance.mesh.triangles() {
            let a=transformed[tri[0] as usize];let b=transformed[tri[1] as usize];let c=transformed[tri[2] as usize];
            let e1=Vec3::new(b.x-a.x,b.y-a.y,b.z-a.z);
            let e2=Vec3::new(c.x-a.x,c.y-a.y,c.z-a.z);
            let h=Vec3::new(direction.y*e2.z-direction.z*e2.y,direction.z*e2.x-direction.x*e2.z,direction.x*e2.y-direction.y*e2.x);
            let det=e1.x*h.x+e1.y*h.y+e1.z*h.z;
            if det.abs()<1.0e-10 {continue;}
            let inv=1.0/det;
            let delta=Vec3::new(origin.x-a.x,origin.y-a.y,origin.z-a.z);
            let u=(delta.x*h.x+delta.y*h.y+delta.z*h.z)*inv;
            if !(0.0..=1.0).contains(&u) {continue;}
            let q=Vec3::new(delta.y*e1.z-delta.z*e1.y,delta.z*e1.x-delta.x*e1.z,delta.x*e1.y-delta.y*e1.x);
            let v=(direction.x*q.x+direction.y*q.y+direction.z*q.z)*inv;
            if v<0.0 || u+v>1.0 {continue;}
            let distance=(e2.x*q.x+e2.y*q.y+e2.z*q.z)*inv;
            if distance>1.0e-8 && distance<closest {closest=distance;selected=Some(instance_index);}
        }
    }
    selected
}

fn draw_grid(p:&mut [u8],d:&mut [f64],w:usize,h:usize,v:Viewport) {
    let (sy,cy)=v.yaw.sin_cos(); let (sp,cp)=v.pitch.sin_cos();
    let focal=(h as f64/v.scale).min(w as f64/v.scale)*v.distance;
    for i in -20..=20 { for step in 0..=400 {
        let t=step as f64/10.0-20.0;
        for (x,y) in [(i as f64,t),(t,i as f64)] {
            let px=x; let py=y;
            let rx=px*cy-py*sy; let ry=px*sy+py*cy; let rz=-v.target.z;
            let camera_depth=v.distance-(ry*cp-rz*sp);
            if camera_depth<=0.05 { continue; }
            let factor=focal/camera_depth;
            let sx=(w as f64*0.5+rx*factor).round() as i32;
            let syy=(h as f64*0.52-(ry*sp+rz*cp)*factor).round() as i32;
            if sx>=0 && syy>=0 && (sx as usize)<w && (syy as usize)<h {
                let idx=syy as usize*w+sx as usize;
                if d[idx].is_infinite() { let o=idx*4; let axis=if i==0 {100} else if i%5==0 {49} else {27};
                    p[o]=axis/2; p[o+1]=axis; p[o+2]=axis+12; }
            }
        }
    }}
}
fn raster_triangle(p:&mut [u8],zbuf:&mut [f64],w:usize,h:usize,a:(f64,f64,f64),b:(f64,f64,f64),c:(f64,f64,f64),color:[u8;3],light:f64) {
    let edge=|p:(f64,f64,f64),q:(f64,f64,f64),x:f64,y:f64| (x-p.0)*(q.1-p.1)-(y-p.1)*(q.0-p.0);
    let area=edge(a,b,c.0,c.1); if area.abs()<1e-8{return;}
    let minx=a.0.min(b.0).min(c.0).floor().max(0.0) as usize; let maxx=a.0.max(b.0).max(c.0).ceil().min(w as f64-1.0) as usize;
    let miny=a.1.min(b.1).min(c.1).floor().max(0.0) as usize; let maxy=a.1.max(b.1).max(c.1).ceil().min(h as f64-1.0) as usize;
    for y in miny..=maxy { for x in minx..=maxx {
        let px=x as f64+0.5; let py=y as f64+0.5;
        let u=edge(b,c,px,py)/area; let v=edge(c,a,px,py)/area; let t=1.0-u-v;
        if u>=-1e-8 && v>=-1e-8 && t>=-1e-8 {
            let inv_z=u/a.2+v/b.2+t/c.2; let z=1.0/inv_z; let idx=y*w+x;
            if z<zbuf[idx] { zbuf[idx]=z; let o=idx*4;
                for k in 0..3 { p[o+k]=(color[k] as f64*light).clamp(0.0,255.0) as u8; } p[o+3]=255;
            }
        }
    }}
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_mesh::cuboid;

    #[test]
    fn viewport_ray_picks_centered_cube() {
        let mesh=cuboid(2.0,2.0,2.0).expect("cube");
        let view=Viewport{width:320,height:240,..Viewport::default()};
        let instance=MeshInstance{mesh:&mesh,translation:Vec3::new(0.0,0.0,0.0),rotation:Vec3::new(0.0,0.0,0.0),scale:Vec3::new(1.0,1.0,1.0),color:[80,160,220]};
        assert_eq!(pick(view,&[instance],160.0,124.8),Some(0));
    }
\n    #[test] fn renders_visible_depth_buffered_cube() {
        let mesh=cuboid(2.0,2.0,2.0).expect("cube");
        let view=Viewport{width:320,height:240,..Viewport::default()};
        let frame=render(view,&[MeshInstance{mesh:&mesh,translation:Vec3::new(0.0,0.0,0.0),rotation:Vec3::new(0.0,0.0,0.0),scale:Vec3::new(1.0,1.0,1.0),color:[65,160,230]}]);
        assert_eq!(frame.len(),320*240*4);
        assert!(frame.chunks_exact(4).any(|px|px[0]>40 && px[1]>80 && px[2]>100));
    }
}
