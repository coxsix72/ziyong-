slint::include_modules!();
use aether_geometry::Vec3;
use aether_mesh::{TriangleMesh,cuboid,sphere,cylinder,cone,torus};
use aether_render::{MeshInstance,Viewport,render};
use std::{cell::RefCell,rc::Rc};

#[derive(Clone)]
struct SceneItem { name:String, mesh:TriangleMesh }
type Scene=Rc<RefCell<Vec<SceneItem>>>;

fn redraw(ui:&MobileWindow,scene:&Scene,camera:&Rc<RefCell<Viewport>>,selected:&Rc<RefCell<Option<usize>>>){
 let objects=scene.borrow();
 let instances:Vec<MeshInstance<'_>>=objects.iter().enumerate().map(|(i,item)|MeshInstance{
  mesh:&item.mesh,translation:Vec3::new(0.0,0.0,0.0),rotation:Vec3::new(0.0,0.0,0.0),
  scale:Vec3::new(1.0,1.0,1.0),color:if Some(i)==*selected.borrow(){[65,180,255]}else{[76,145,210]},
 }).collect();
 let view=*camera.borrow();let pixels=render(view,&instances);
 let buffer=slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&pixels,view.width,view.height);
 ui.set_viewport_image(slint::Image::from_rgba8(buffer));
 ui.set_object_count(objects.len() as i32);
 ui.set_selected_name(selected.borrow().and_then(|i|objects.get(i).map(|x|x.name.clone())).unwrap_or_else(||"No selection".into()).into());
}

fn launch()->Result<(),slint::PlatformError>{
 let ui=MobileWindow::new()?;
 let scene:Scene=Rc::new(RefCell::new(Vec::new()));
 let selected=Rc::new(RefCell::new(None));
 let camera=Rc::new(RefCell::new(Viewport{width:800,height:560,..Viewport::default()}));
 redraw(&ui,&scene,&camera,&selected);
 macro_rules! add_shape {($callback:ident,$label:literal,$make:expr)=>{
  {let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
   ui.$callback(move||{let mesh=$make;match mesh{Ok(mesh)=>{
    let mut objects=s.borrow_mut();let index=objects.len();objects.push(SceneItem{name:format!("{}_{:03}",$label,index+1),mesh});
    *sel.borrow_mut()=Some(index);drop(objects);
    if let Some(ui)=weak.upgrade(){ui.set_status_text(concat!($label," created").into());redraw(&ui,&s,&c,&sel);}
   },Err(e)=>if let Some(ui)=weak.upgrade(){ui.set_status_text(format!("Modeling failed: {e:?}").into());}});}
  }
 }};
 }
 add_shape!(on_add_cube,"Cube",cuboid(2.0,2.0,2.0));
 add_shape!(on_add_sphere,"Sphere",sphere(1.0,32,20));
 add_shape!(on_add_cylinder,"Cylinder",cylinder(1.0,2.0,48));
 add_shape!(on_add_cone,"Cone",cone(1.0,2.0,48));
 add_shape!(on_add_torus,"Torus",torus(1.3,0.35,48,24));
 {
  let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
  ui.on_delete_selected(move||{if let Some(i)=*sel.borrow(){let mut items=s.borrow_mut();if i<items.len(){items.remove(i);}*sel.borrow_mut()=if items.is_empty(){None}else{Some(items.len()-1)};}if let Some(ui)=weak.upgrade(){ui.set_status_text("Selected object deleted".into());redraw(&ui,&s,&c,&sel);}});
 }
 {
  let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
  ui.on_zoom_in(move||{let mut v=c.borrow_mut();v.scale=(v.scale*0.82).clamp(0.5,80.0);drop(v);if let Some(ui)=weak.upgrade(){redraw(&ui,&s,&c,&sel);}});
 }
 {
  let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
  ui.on_zoom_out(move||{let mut v=c.borrow_mut();v.scale=(v.scale*1.22).clamp(0.5,80.0);drop(v);if let Some(ui)=weak.upgrade(){redraw(&ui,&s,&c,&sel);}});
 } {
  let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
  ui.on_orbit(move|dx,dy|{let mut v=c.borrow_mut();v.yaw+=f64::from(dx)*0.008;v.pitch=(v.pitch+f64::from(dy)*0.008).clamp(-1.35,1.35);drop(v);if let Some(ui)=weak.upgrade(){redraw(&ui,&s,&c,&sel);}});
 }
 {
  let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
  ui.on_undo_command(move||{if let Some(i)=*sel.borrow(){let mut objects=s.borrow_mut();if i<objects.len(){objects.remove(i);}*sel.borrow_mut()=objects.len().checked_sub(1);if let Some(ui)=weak.upgrade(){ui.set_status_text("Last primitive removed".into());redraw(&ui,&s,&c,&sel);}}});
 }
 {
  let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
  ui.on_redo_command(move||{if let Some(ui)=weak.upgrade(){ui.set_status_text("Redo history is empty in this mobile preview".into());redraw(&ui,&s,&c,&sel);}});
 }
 ui.run()
}

#[cfg(target_os="android")]
#[unsafe(no_mangle)]
pub fn android_main(app:slint::android::AndroidApp){slint::android::init(app).expect("initialize Slint Android backend");launch().expect("run Aether 3D Android UI");}

#[cfg(not(target_os="android"))]
#[no_mangle]
pub extern "C" fn aether_mobile_entry(){}
