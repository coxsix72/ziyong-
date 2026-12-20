slint::include_modules!();
use aether_geometry::Vec3;
use aether_mesh::{TriangleMesh,cuboid,sphere,cylinder};
use aether_render::{MeshInstance,Viewport,render};
use std::{cell::RefCell,rc::Rc};

type MeshList=Rc<RefCell<Vec<TriangleMesh>>>;
type Camera=Rc<RefCell<Viewport>>;
fn refresh(ui:&AndroidWindow,meshes:&MeshList,camera:&Camera){
 let store=meshes.borrow();let instances:Vec<MeshInstance<'_>>=store.iter().map(|mesh|MeshInstance{
  mesh,translation:Vec3::new(0.0,0.0,0.0),rotation:Vec3::new(0.0,0.0,0.0),
  scale:Vec3::new(1.0,1.0,1.0),color:[68,158,226],
 }).collect();
 let view=*camera.borrow();let pixels=render(view,&instances);
 let buffer=slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&pixels,view.width,view.height);
 ui.set_viewport_image(slint::Image::from_rgba8(buffer));ui.set_object_count(store.len() as i32);
}
fn create_window()->Result<AndroidWindow,slint::PlatformError>{
 let ui=AndroidWindow::new()?;let meshes:MeshList=Rc::new(RefCell::new(Vec::new()));
 let camera:Camera=Rc::new(RefCell::new(Viewport::default()));
 let drag=Rc::new(RefCell::new(None::<(f32,f32)>));refresh(&ui,&meshes,&camera);
 {
  let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();
  ui.on_add_cube(move||{list.borrow_mut().push(cuboid(2.0,2.0,2.0).expect("unit cube"));if let Some(w)=weak.upgrade(){w.set_status_text("Exact dimensions · mesh cube added".into());refresh(&w,&list,&view);}});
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
  ui.on_delete_last(move||{let removed=list.borrow_mut().pop().is_some();if let Some(w)=weak.upgrade(){w.set_status_text(if removed{"Last object deleted".into()}else{"Scene is empty".into()});refresh(&w,&list,&view);}});
 }
 {
  let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();
  ui.on_undo_command(move||{if let Some(w)=weak.upgrade(){w.set_status_text("Undo history will be persisted in the project module".into());refresh(&w,&list,&view);}});
 }
 {
  let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();
  ui.on_redo_command(move||{if let Some(w)=weak.upgrade(){w.set_status_text("Redo history will be persisted in the project module".into());refresh(&w,&list,&view);}});
 }
 for (left,weak,list,view) in [(true,ui.as_weak(),meshes.clone(),camera.clone()),(false,ui.as_weak(),meshes.clone(),camera.clone())]{
  if left{ui.on_orbit_left(move||{view.borrow_mut().yaw-=0.16;if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}});}
  else{ui.on_orbit_right(move||{view.borrow_mut().yaw+=0.16;if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}});}
 }
 for (inward,weak,list,view) in [(true,ui.as_weak(),meshes.clone(),camera.clone()),(false,ui.as_weak(),meshes.clone(),camera.clone())]{
  if inward{ui.on_zoom_in(move||{view.borrow_mut().scale=(view.borrow().scale*0.82).clamp(0.5,100.0);if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}});}
  else{ui.on_zoom_out(move||{view.borrow_mut().scale=(view.borrow().scale*1.22).clamp(0.5,100.0);if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}});}
 }
 {
  let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();
  ui.on_reset_view(move||{*view.borrow_mut()=Viewport::default();if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}});
 }
 {
  let d=drag.clone();ui.on_begin_orbit(move|x,y|{*d.borrow_mut()=Some((x,y));});
 }
 {
  let d=drag.clone();let weak=ui.as_weak();let list=meshes.clone();let view=camera.clone();
  ui.on_drag_orbit(move|x,y|{let mut origin=d.borrow_mut();if let Some((ox,oy))=*origin{let dx=x-ox;let dy=y-oy;{let mut v=view.borrow_mut();v.yaw-=f64::from(dx)*0.008;v.pitch=(v.pitch+f64::from(dy)*0.008).clamp(-1.45,1.45);}*origin=Some((x,y));if let Some(w)=weak.upgrade(){refresh(&w,&list,&view);}}});
 }
 {let d=drag.clone();ui.on_end_orbit(move||{*d.borrow_mut()=None;});}
 Ok(ui)
}
#[cfg(target_os="android")]
#[unsafe(no_mangle)]
fn android_main(app:slint::android::AndroidApp){
 slint::android::init(app).expect("initialize Slint Android backend");
 let ui=create_window().expect("create Aether 3D window");ui.run().expect("run Aether 3D");
}
#[cfg(not(target_os="android"))]
pub fn main()->Result<(),slint::PlatformError>{create_window()?.run()}
