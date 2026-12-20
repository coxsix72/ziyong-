slint::include_modules!();

use aether_geometry::Vec3;
use aether_mesh::{TriangleMesh,cuboid,sphere,cylinder,cone,torus};
use aether_render::{MeshInstance,Viewport,render};
#[cfg(feature = "occt")]
use aether_brep::{BrepShape,BooleanOp};
use std::{cell::RefCell,rc::Rc};

#[derive(Clone)]
struct SceneItem { name:String, mesh:TriangleMesh }
type Scene=Rc<RefCell<Vec<SceneItem>>>;
type Selection=Rc<RefCell<Option<usize>>>;
type Camera=Rc<RefCell<Viewport>>;
#[cfg(feature = "occt")]
type ExactShapes=Rc<RefCell<Vec<BrepShape>>>;

fn redraw(ui:&MobileWindow,scene:&Scene,camera:&Camera,selected:&Selection){
    let objects=scene.borrow();
    let selected_index=*selected.borrow();
    let instances:Vec<MeshInstance<'_>>=objects.iter().enumerate().map(|(i,item)|MeshInstance{
        mesh:&item.mesh,
        translation:Vec3::new(0.0,0.0,0.0),
        rotation:Vec3::new(0.0,0.0,0.0),
        scale:Vec3::new(1.0,1.0,1.0),
        color:if Some(i)==selected_index{[65,180,255]}else{[76,145,210]},
    }).collect();
    let view=*camera.borrow();
    let pixels=render(view,&instances);
    let buffer=slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&pixels,view.width,view.height);
    ui.set_viewport_image(slint::Image::from_rgba8(buffer));
    ui.set_object_count(objects.len() as i32);
    ui.set_selected_name(selected_index.and_then(|i|objects.get(i).map(|x|x.name.clone())).unwrap_or_else(||"No selection".into()).into());
}

fn add_mesh(ui:&MobileWindow,scene:&Scene,camera:&Camera,selected:&Selection,label:&str,mesh:Result<TriangleMesh,impl std::fmt::Debug>){
    match mesh{
        Ok(mesh)=>{
            let mut objects=scene.borrow_mut();
            let index=objects.len();
            objects.push(SceneItem{name:format!("{label}_{:03}",index+1),mesh});
            *selected.borrow_mut()=Some(index);
            drop(objects);
            ui.set_status_text(format!("{label} created").into());
            redraw(ui,scene,camera,selected);
        }
        Err(error)=>ui.set_status_text(format!("Modeling failed: {error:?}").into()),
    }
}

fn launch()->Result<(),slint::PlatformError>{
    let ui=MobileWindow::new()?;
    let scene:Scene=Rc::new(RefCell::new(Vec::new()));
    let selected:Selection=Rc::new(RefCell::new(None));
    let camera:Camera=Rc::new(RefCell::new(Viewport{width:800,height:560,..Viewport::default()}));
    #[cfg(feature = "occt")]
    let exact_shapes:ExactShapes=Rc::new(RefCell::new(Vec::new()));
    redraw(&ui,&scene,&camera,&selected);

    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
        ui.on_add_cube(move||if let Some(ui)=weak.upgrade(){add_mesh(&ui,&s,&c,&sel,"Cube",cuboid(2.0,2.0,2.0));});
    }
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
        ui.on_add_sphere(move||if let Some(ui)=weak.upgrade(){add_mesh(&ui,&s,&c,&sel,"Sphere",sphere(1.0,32,20));});
    }
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
        ui.on_add_cylinder(move||if let Some(ui)=weak.upgrade(){add_mesh(&ui,&s,&c,&sel,"Cylinder",cylinder(1.0,2.0,48));});
    }
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
        ui.on_add_cone(move||if let Some(ui)=weak.upgrade(){add_mesh(&ui,&s,&c,&sel,"Cone",cone(1.0,2.0,48));});
    }
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
        ui.on_add_torus(move||if let Some(ui)=weak.upgrade(){add_mesh(&ui,&s,&c,&sel,"Torus",torus(1.3,0.35,48,24));});
    }
    #[cfg(feature = "occt")]
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();let exact=exact_shapes.clone();
        ui.on_add_exact_box(move||{
            let result=(||{let shape=BrepShape::make_box(20.0,20.0,20.0)?;let mesh=shape.tessellate(0.15,0.45)?;let volume=shape.volume()?;exact.borrow_mut().push(shape);Ok::<(TriangleMesh,f64),aether_brep::BrepError>((mesh,volume))})();
            if let Some(ui)=weak.upgrade(){match result{Ok((mesh,volume))=>{add_mesh(&ui,&s,&c,&sel,"Exact_Box",Ok::<TriangleMesh,aether_mesh::PrimitiveError>(mesh));ui.set_status_text(format!("OCCT exact box · volume {volume:.2} mm³").into());},Err(e)=>ui.set_status_text(format!("Exact box failed: {e}").into())}}
        });
    }
    #[cfg(feature = "occt")]
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();let exact=exact_shapes.clone();
        ui.on_add_exact_sphere(move||{
            let result=(||{let shape=BrepShape::make_sphere(10.0)?;let mesh=shape.tessellate(0.15,0.45)?;let volume=shape.volume()?;exact.borrow_mut().push(shape);Ok::<(TriangleMesh,f64),aether_brep::BrepError>((mesh,volume))})();
            if let Some(ui)=weak.upgrade(){match result{Ok((mesh,volume))=>{add_mesh(&ui,&s,&c,&sel,"Exact_Sphere",Ok::<TriangleMesh,aether_mesh::PrimitiveError>(mesh));ui.set_status_text(format!("OCCT exact sphere · volume {volume:.2} mm³").into());},Err(e)=>ui.set_status_text(format!("Exact sphere failed: {e}").into())}}
        });
    }
    #[cfg(feature = "occt")]
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();let exact=exact_shapes.clone();
        ui.on_exact_boolean_cut(move||{
            let result=(||{let list=exact.borrow();if list.len()<2{return Err(aether_brep::BrepError::InvalidArgument)}let count=list.len();let cut=list[count-2].boolean(&list[count-1],BooleanOp::Difference)?;drop(list);let mesh=cut.tessellate(0.15,0.45)?;let volume=cut.volume()?;let valid=cut.is_valid()?;let mut list=exact.borrow_mut();list.truncate(count-2);list.push(cut);Ok::<(TriangleMesh,f64,bool),aether_brep::BrepError>((mesh,volume,valid))})();
            if let Some(ui)=weak.upgrade(){match result{Ok((mesh,volume,valid))=>{add_mesh(&ui,&s,&c,&sel,"Exact_Cut",Ok::<TriangleMesh,aether_mesh::PrimitiveError>(mesh));ui.set_status_text(format!("OCCT exact Boolean Cut · {volume:.2} mm³ · valid {valid}").into());},Err(e)=>ui.set_status_text(format!("Exact Boolean Cut failed: {e} · create two exact solids first").into())}}
        });
    }
    #[cfg(not(feature = "occt"))]
    {
        let weak=ui.as_weak();
        ui.on_add_exact_box(move||if let Some(ui)=weak.upgrade(){ui.set_status_text("Build Android with the occt feature to enable exact B-rep solids".into());});
    }
    #[cfg(not(feature = "occt"))]
    {
        let weak=ui.as_weak();
        ui.on_add_exact_sphere(move||if let Some(ui)=weak.upgrade(){ui.set_status_text("Build Android with the occt feature to enable exact B-rep solids".into());});
    }
    #[cfg(not(feature = "occt"))]
    {
        let weak=ui.as_weak();
        ui.on_exact_boolean_cut(move||if let Some(ui)=weak.upgrade(){ui.set_status_text("Exact Boolean requires the OCCT Android build".into());});
    }
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
        ui.on_delete_selected(move||{
            let index=*sel.borrow();
            if let Some(i)=index{let mut items=s.borrow_mut();if i<items.len(){items.remove(i);}*sel.borrow_mut()=items.len().checked_sub(1);}
            if let Some(ui)=weak.upgrade(){ui.set_status_text("Selected object deleted".into());redraw(&ui,&s,&c,&sel);}
        });
    }
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
        ui.on_zoom_in(move||{let mut v=c.borrow_mut();v.scale=(v.scale*0.82).clamp(0.5,80.0);drop(v);if let Some(ui)=weak.upgrade(){redraw(&ui,&s,&c,&sel);}});
    }
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
        ui.on_zoom_out(move||{let mut v=c.borrow_mut();v.scale=(v.scale*1.22).clamp(0.5,80.0);drop(v);if let Some(ui)=weak.upgrade(){redraw(&ui,&s,&c,&sel);}});
    }
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
        ui.on_orbit(move|dx,dy|{let mut v=c.borrow_mut();v.yaw+=f64::from(dx)*0.008;v.pitch=(v.pitch+f64::from(dy)*0.008).clamp(-1.35,1.35);drop(v);if let Some(ui)=weak.upgrade(){redraw(&ui,&s,&c,&sel);}});
    }
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
        ui.on_undo_command(move||{
            let index=*sel.borrow();
            if let Some(i)=index{let mut objects=s.borrow_mut();if i<objects.len(){objects.remove(i);}*sel.borrow_mut()=objects.len().checked_sub(1);}
            if let Some(ui)=weak.upgrade(){ui.set_status_text("Last primitive removed".into());redraw(&ui,&s,&c,&sel);}
        });
    }
    {
        let weak=ui.as_weak();let s=scene.clone();let c=camera.clone();let sel=selected.clone();
        ui.on_redo_command(move||{if let Some(ui)=weak.upgrade(){ui.set_status_text("Redo history is empty".into());redraw(&ui,&s,&c,&sel);}});
    }
    ui.run()
}

#[cfg(target_os="android")]
#[unsafe(no_mangle)]
pub fn android_main(app:slint::android::AndroidApp){
    slint::android::init(app).expect("initialize Slint Android backend");
    launch().expect("run Aether 3D Android UI");
}

#[cfg(not(target_os="android"))]
#[unsafe(no_mangle)]
pub extern "C" fn aether_mobile_entry(){}
