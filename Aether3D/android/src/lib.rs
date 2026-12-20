slint::include_modules!();
use aether_geometry::Vec3;
use aether_mesh::{TriangleMesh,cuboid,sphere,cylinder};
use aether_render::{MeshInstance,Viewport,render};
use aether_parametric::{Sketch,Point2,SketchConstraint};
use std::{cell::RefCell,rc::Rc};
#[cfg(feature="occt")]
use aether_kernel::{BooleanOp,Shape};
type MeshList=Rc<RefCell<Vec<TriangleMesh>>>;
type Camera=Rc<RefCell<Viewport>>;
#[cfg(feature="occt")]
type ExactShapes=Rc<RefCell<Vec<Shape>>>;
fn refresh(ui:&AndroidWindow,meshes:&MeshList,camera:&Camera){
 let store=meshes.borrow();
 let instances:Vec<MeshInstance<'_>>=store.iter().map(|mesh|MeshInstance{mesh,translation:Vec3::new(0.0,0.0,0.0),rotation:Vec3::new(0.0,0.0,0.0),scale:Vec3::new(1.0,1.0,1.0),color:[68,158,226]}).collect();
 let view=*camera.borrow();let pixels=render(view,&instances);
 let buffer=slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&pixels,view.width,view.height);
 ui.set_viewport_image(slint::Image::from_rgba8(buffer));ui.set_object_count(store.len() as i32);
}
#[cfg(feature="occt")]
fn add_exact(shape:Shape,meshes:&MeshList,shapes:&ExactShapes)->Result<(),String>{
 let mesh=shape.to_triangle_mesh().map_err(|e|format!("B-rep tessellation: {e}"))?;
 meshes.borrow_mut().push(mesh);shapes.borrow_mut().push(shape);Ok(())
}
fn create_window()->Result<AndroidWindow,slint::PlatformError>{
 let ui=AndroidWindow::new()?;let meshes:MeshList=Rc::new(RefCell::new(Vec::new()));let camera:Camera=Rc::new(RefCell::new(Viewport::default()));
 #[cfg(feature="occt")]
 let exact_shapes:ExactShapes=Rc::new(RefCell::new(Vec::new()));
 let drag=Rc::new(RefCell::new(None::<(f32,f32)>));refresh(&ui,&meshes,&camera);
 {
  let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();
  ui.on_add_cube(move||{list.borrow_mut().push(cuboid(2.0,2.0,2.0).expect("unit cube"));if let Some(w)=weak.upgrade(){w.set_status_text("Mesh cube added".into());refresh(&w,&list,&view);}});
 }
 {
  let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();
  ui.on_add_sphere(move||{list.borrow_mut().push(sphere(1.0,32,16).expect("sphere"));if let Some(w)=weak.upgrade(){w.set_status_text("UV sphere added".into());refresh(&w,&list,&view);}});
 }
 {
  let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();
  ui.on_add_cylinder(move||{list.borrow_mut().push(cylinder(1.0,2.0,32).expect("cylinder"));if let Some(w)=weak.upgrade(){w.set_status_text("Cylinder added".into());refresh(&w,&list,&view);}});
 }
 {
  let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();
  ui.on_delete_last(move||{let removed=list.borrow_mut().pop().is_some();if let Some(w)=weak.upgrade(){w.set_status_text(if removed{"Last mesh object deleted".into()}else{"Scene is empty".into()});refresh(&w,&list,&view);}});
 }
 {
  let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();
  ui.on_undo_command(move||{if let Some(w)=weak.upgrade(){w.set_status_text("Undo stack is available in the document engine".into());refresh(&w,&list,&view);}});
 }
 {
  let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();
  ui.on_redo_command(move||{if let Some(w)=weak.upgrade(){w.set_status_text("Redo stack is available in the document engine".into());refresh(&w,&list,&view);}});
 }
 #[cfg(feature="occt")]
 {
  let weak=ui.as_weak();let list=meshes.clone();let shapes=exact_shapes.clone();let view=camera.clone();
  ui.on_add_exact_box(move||{let result=Shape::make_box(20.0,20.0,20.0).map_err(|e|format!("{e}")).and_then(|s|add_exact(s,&list,&shapes));if let Some(w)=weak.upgrade(){match result{Ok(())=>w.set_status_text("Open CASCADE exact B-rep box created".into()),Err(e)=>w.set_status_text(format!("B-rep box failed: {e}").into())}refresh(&w,&list,&view);}});
 }
 #[cfg(not(feature="occt"))]
 {let weak=ui.as_weak();ui.on_add_exact_box(move||if let Some(w)=weak.upgrade(){w.set_status_text("Build with OCCT feature to create exact B-rep solids".into());});}
 #[cfg(feature="occt")]
 {
  let weak=ui.as_weak();let list=meshes.clone();let shapes=exact_shapes.clone();let view=camera.clone();
  ui.on_add_exact_sphere(move||{let result=Shape::make_sphere(10.0).map_err(|e|format!("{e}")).and_then(|s|s.translated(10.0,10.0,10.0).map_err(|e|format!("{e}"))).and_then(|s|add_exact(s,&list,&shapes));if let Some(w)=weak.upgrade(){match result{Ok(())=>w.set_status_text("Exact B-rep sphere created and positioned".into()),Err(e)=>w.set_status_text(format!("B-rep sphere failed: {e}").into())}refresh(&w,&list,&view);}});
 }
 #[cfg(not(feature="occt"))]
 {let weak=ui.as_weak();ui.on_add_exact_sphere(move||if let Some(w)=weak.upgrade(){w.set_status_text("Build with OCCT feature to create exact B-rep solids".into());});}
 #[cfg(feature="occt")]
 {
  let weak=ui.as_weak();let list=meshes.clone();let shapes=exact_shapes.clone();let view=camera.clone();
  ui.on_boolean_cut(move||{let result=(||{let store=shapes.borrow();if store.len()<2{return Err("Create two exact solids before cutting".to_string());}store[store.len()-2].boolean(&store[store.len()-1],BooleanOp::Difference).map_err(|e|format!("OCCT boolean cut: {e}"))})().and_then(|shape|add_exact(shape,&list,&shapes));if let Some(w)=weak.upgrade(){match result{Ok(())=>w.set_status_text("Exact B-rep difference completed".into()),Err(e)=>w.set_status_text(format!("Boolean failed: {e}").into())}refresh(&w,&list,&view);}});
 }
 #[cfg(not(feature="occt"))]
 {let weak=ui.as_weak();ui.on_boolean_cut(move||if let Some(w)=weak.upgrade(){w.set_status_text("OCCT exact boolean kernel is not enabled in this build".into());});}
 #[cfg(feature="occt")]
 {
  let weak=ui.as_weak();let list=meshes.clone();let shapes=exact_shapes.clone();let view=camera.clone();
  ui.on_fillet_last(move||{let result=(||{let store=shapes.borrow();let last=store.last().ok_or_else(||"Create an exact B-rep solid first".to_string())?;last.fillet_all_edges(1.0).map_err(|e|format!("OCCT fillet: {e}"))})().and_then(|shape|add_exact(shape,&list,&shapes));if let Some(w)=weak.upgrade(){match result{Ok(())=>w.set_status_text("Exact edge fillet completed".into()),Err(e)=>w.set_status_text(format!("Fillet failed: {e}").into())}refresh(&w,&list,&view);}});
 }
 #[cfg(not(feature="occt"))]
 {let weak=ui.as_weak();ui.on_fillet_last(move||if let Some(w)=weak.upgrade(){w.set_status_text("Enable OCCT to apply exact fillets".into());});}
 #[cfg(feature="occt")]
 {
  let weak=ui.as_weak();let shapes=exact_shapes.clone();
  ui.on_export_step(move||{let result=(||{let store=shapes.borrow();let shape=store.last().ok_or_else(||"Create an exact solid first".to_string())?;let path=std::env::temp_dir().join("Aether3D.step");shape.export_step(&path).map_err(|e|format!("{e}"))?;Ok::<String,String>(path.display().to_string())})();if let Some(w)=weak.upgrade(){match result{Ok(path)=>w.set_status_text(format!("STEP exported to app temp storage: {path}").into()),Err(e)=>w.set_status_text(format!("STEP export failed: {e}").into())}}});
 }
 #[cfg(not(feature="occt"))]
 {let weak=ui.as_weak();ui.on_export_step(move||if let Some(w)=weak.upgrade(){w.set_status_text("Enable OCCT to export STEP solids".into());});}
 {
  let weak=ui.as_weak();ui.on_solve_sketch(move||{let result=(||{let mut sketch=Sketch::new();let a=sketch.add_point(Point2::new(0.0,0.0)).map_err(|e|format!("{e:?}"))?;let b=sketch.add_point(Point2::new(12.0,4.0)).map_err(|e|format!("{e:?}"))?;sketch.add_constraint(SketchConstraint::Fixed(a,Point2::new(0.0,0.0))).map_err(|e|format!("{e:?}"))?;sketch.add_constraint(SketchConstraint::Distance(a,b,10.0)).map_err(|e|format!("{e:?}"))?;sketch.add_constraint(SketchConstraint::Horizontal(a,b)).map_err(|e|format!("{e:?}"))?;let report=sketch.solve(100,1.0e-7).map_err(|e|format!("{e:?}"))?;Ok::<String,String>(format!("Sketch solved · residual {:.2e} · DOF {}",report.residual,report.degrees_of_freedom))})();if let Some(w)=weak.upgrade(){match result{Ok(s)=>w.set_status_text(s.into()),Err(e)=>w.set_status_text(format!("Sketch solve failed: {e}").into())}}});
 }

 #[cfg(feature="occt")]
 for kind in 0u8..3 {
  let weak=ui.as_weak();let list=meshes.clone();let shapes=exact_shapes.clone();let view=camera.clone();
  let callback=move||{
   let result=(||{
    let store=shapes.borrow();let last=store.last().ok_or_else(||"Create an exact B-rep solid first".to_string())?;
    let output=match kind{0=>last.chamfer_all_edges(0.5),1=>last.extruded(0.0,0.0,5.0),_=>last.revolved([0.0,0.0,0.0],[0.0,0.0,1.0],std::f64::consts::TAU)}.map_err(|e|format!("OCCT feature: {e}"))?;
    drop(store);add_exact(output,&list,&shapes)
   })();
   if let Some(w)=weak.upgrade(){match result{Ok(())=>w.set_status_text("Exact B-rep feature created".into()),Err(e)=>w.set_status_text(format!("B-rep feature failed: {e}").into())}refresh(&w,&list,&view);}
  };
  match kind{0=>ui.on_chamfer_last(callback),1=>ui.on_extrude_last(callback),_=>ui.on_revolve_last(callback)}
 }
 #[cfg(not(feature="occt"))]
 {
  let weak=ui.as_weak();ui.on_chamfer_last(move||if let Some(w)=weak.upgrade(){w.set_status_text("Enable OCCT for exact chamfer".into());});
  let weak=ui.as_weak();ui.on_extrude_last(move||if let Some(w)=weak.upgrade(){w.set_status_text("Enable OCCT for exact extrusion".into());});
  let weak=ui.as_weak();ui.on_revolve_last(move||if let Some(w)=weak.upgrade(){w.set_status_text("Enable OCCT for exact revolution".into());});
 }
 #[cfg(feature="occt")]
 {
  let weak=ui.as_weak();let list=meshes.clone();let shapes=exact_shapes.clone();let view=camera.clone();
  ui.on_make_nurbs_patch(move||{
   let result=(||{
    let mut points=Vec::new();for u in 0..4{for v in 0..4{points.push([u as f64*10.0-15.0,v as f64*10.0-15.0,if u==1||u==2{8.0}else{0.0}]);}}
    let weights=vec![1.0,1.0,1.0,1.0,1.0,0.8,0.8,1.0,1.0,0.8,0.8,1.0,1.0,1.0,1.0,1.0];
    Shape::make_nurbs_surface(&points,&weights,4,4,3,3).map_err(|e|format!("NURBS: {e}")).and_then(|shape|add_exact(shape,&list,&shapes))
   })();
   if let Some(w)=weak.upgrade(){match result{Ok(())=>w.set_status_text("Rational NURBS patch created".into()),Err(e)=>w.set_status_text(format!("NURBS failed: {e}").into())}refresh(&w,&list,&view);}
  });
 }
 #[cfg(not(feature="occt"))]
 {let weak=ui.as_weak();ui.on_make_nurbs_patch(move||if let Some(w)=weak.upgrade(){w.set_status_text("Enable OCCT for NURBS surfaces".into());});}
 for (left,weak,list,view) in [(true,ui.as_weak(),meshes.clone(),camera.clone()),(false,ui.as_weak(),meshes.clone(),camera.clone())]{if left{ui.on_orbit_left(move||{view.borrow_mut().yaw-=0.16;if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}});}else{ui.on_orbit_right(move||{view.borrow_mut().yaw+=0.16;if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}});}}
 for (inward,weak,list,view) in [(true,ui.as_weak(),meshes.clone(),camera.clone()),(false,ui.as_weak(),meshes.clone(),camera.clone())]{if inward{ui.on_zoom_in(move||{{let mut v=view.borrow_mut();v.scale=(v.scale*0.82).clamp(0.5,100.0);}if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}});}else{ui.on_zoom_out(move||{{let mut v=view.borrow_mut();v.scale=(v.scale*1.22).clamp(0.5,100.0);}if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}});}}
 {let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();ui.on_reset_view(move||{*view.borrow_mut()=Viewport::default();if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}});}
 {let d=drag.clone();ui.on_begin_orbit(move|x,y|{*d.borrow_mut()=Some((x,y));});}
 {let d=drag.clone();let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();ui.on_drag_orbit(move|x,y|{let mut origin=d.borrow_mut();if let Some((ox,oy))=*origin{let dx=x-ox;let dy=y-oy;{let mut v=view.borrow_mut();v.yaw-=f64::from(dx)*0.008;v.pitch=(v.pitch+f64::from(dy)*0.008).clamp(-1.45,1.45);}*origin=Some((x,y));if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}}});}
 {let d=drag.clone();ui.on_end_orbit(move||{*d.borrow_mut()=None;});}
 Ok(ui)
}
#[cfg(target_os="android")]
#[unsafe(no_mangle)]
fn android_main(app:slint::android::AndroidApp){slint::android::init(app).expect("initialize Slint Android backend");let ui=create_window().expect("create Aether 3D window");ui.run().expect("run Aether 3D");}
#[cfg(not(target_os="android"))]
pub fn main()->Result<(),slint::PlatformError>{create_window()?.run()}
