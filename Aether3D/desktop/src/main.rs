slint::include_modules!();

use aether_core::ObjectId;
use aether_document::{Command, History, ObjectKind, SceneDocument, SceneObject, Transform};
use aether_core::Translation3;
use aether_geometry::Vec3;
use aether_mesh::{TriangleMesh, cone, cuboid, cylinder, extrude_convex_polygon, sphere, torus};
use aether_render::{MeshInstance, Viewport, pick, render};
use aether_project::ProjectFile;
use aether_io::{from_obj, from_stl_bytes, to_ascii_stl, to_obj};
#[cfg(feature = "occt")]
use aether_kernel::{BooleanOp, Shape};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

type MeshStore = Rc<RefCell<HashMap<ObjectId, TriangleMesh>>>;
#[cfg(feature = "occt")]
type ShapeStore = Rc<RefCell<HashMap<ObjectId, Shape>>>;

fn refresh_viewport(
    ui: &MainWindow,
    document: &Rc<RefCell<SceneDocument>>,
    meshes: &MeshStore,
    camera: &Rc<RefCell<Viewport>>,
) {
    let doc = document.borrow();
    let store = meshes.borrow();
    let instances: Vec<MeshInstance<'_>> = doc.objects().filter_map(|object| {
        if !object.visible { return None; }
        let mesh = store.get(&object.id)?;
        let t = object.transform;
        Some(MeshInstance {
            mesh,
            translation: Vec3::new(t.translation.x, t.translation.y, t.translation.z),
            rotation: Vec3::new(t.rotation.x, t.rotation.y, t.rotation.z),
            scale: Vec3::new(t.scale.x, t.scale.y, t.scale.z),
            color: [67, 151, 220],
        })
    }).collect();
    let view = *camera.borrow();
    let pixels = render(view, &instances);
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        &pixels, view.width, view.height,
    );
    ui.set_viewport_image(slint::Image::from_rgba8(buffer));
}

fn refresh_scene_list(ui: &MainWindow, document: &Rc<RefCell<SceneDocument>>) {
    let doc = document.borrow();
    let names: Vec<slint::SharedString> = doc.objects().map(|object| object.name.clone().into()).collect();
    ui.set_object_count(doc.len() as i32);
    ui.set_object_names(slint::ModelRc::new(slint::VecModel::from(names)));
}


fn world_space_mesh(object: &SceneObject, mesh: &TriangleMesh) -> Result<TriangleMesh, String> {
    let t = object.transform;
    let vertices = mesh.vertices().iter().map(|v| {
        let mut p=Vec3::new(v.x*t.scale.x,v.y*t.scale.y,v.z*t.scale.z);
        let (sx,cx)=t.rotation.x.sin_cos(); let (sy,cy)=t.rotation.y.sin_cos(); let (sz,cz)=t.rotation.z.sin_cos();
        p=Vec3::new(p.x,p.y*cx-p.z*sx,p.y*sx+p.z*cx);
        p=Vec3::new(p.x*cy+p.z*sy,p.y,-p.x*sy+p.z*cy);
        p=Vec3::new(p.x*cz-p.y*sz,p.x*sz+p.y*cz,p.z);
        Vec3::new(p.x+t.translation.x,p.y+t.translation.y,p.z+t.translation.z)
    }).collect();
    TriangleMesh::new(vertices,mesh.triangles().to_vec()).map_err(|e|format!("{e:?}"))
}

fn add_primitive(name: &str, mesh: TriangleMesh, document: &Rc<RefCell<SceneDocument>>, history: &Rc<RefCell<History>>, selected: &Rc<RefCell<Option<ObjectId>>>, meshes: &MeshStore) -> Result<(usize, String), String> {
    let mut doc = document.borrow_mut();
    let id = doc.allocate_id().map_err(|e| format!("{e:?}"))?;
    let object = SceneObject { id, name: format!("{name}_{:03}", id.get()), kind: ObjectKind::Solid, transform: Transform::default(), parent: None, visible: true, locked: false };
    let object_name = object.name.clone();
    history.borrow_mut().execute(&mut doc, Command::AddObject(object)).map_err(|e| format!("{e:?}"))?;
    meshes.borrow_mut().insert(id, mesh);
    *selected.borrow_mut() = Some(id);
    Ok((doc.len(), object_name))
}

#[cfg(feature = "occt")]
fn add_brep_shape(
    name: &str, shape: Shape, document: &Rc<RefCell<SceneDocument>>,
    history: &Rc<RefCell<History>>, selected: &Rc<RefCell<Option<ObjectId>>>,
    meshes: &MeshStore, shapes: &ShapeStore,
) -> Result<(usize, String), String> {
    let mesh = shape.to_triangle_mesh().map_err(|e| format!("B-rep tessellation: {e}"))?;
    let result = add_primitive(name, mesh, document, history, selected, meshes)?;
    let id = (*selected.borrow()).ok_or_else(|| "New exact solid was not selected".to_string())?;
    shapes.borrow_mut().insert(id, shape);
    Ok(result)
}

fn main() -> Result<(), slint::PlatformError> {
    let window = MainWindow::new()?;
    let document = Rc::new(RefCell::new(SceneDocument::new()));
    let history = Rc::new(RefCell::new(History::new()));
    let selected: Rc<RefCell<Option<ObjectId>>> = Rc::new(RefCell::new(None));
    let meshes: MeshStore = Rc::new(RefCell::new(HashMap::new()));
    #[cfg(feature = "occt")]
    let exact_shapes: ShapeStore = Rc::new(RefCell::new(HashMap::new()));
    let camera = Rc::new(RefCell::new(Viewport::default()));
    let drag_origin: Rc<RefCell<Option<(f32, f32)>>> = Rc::new(RefCell::new(None));
    refresh_scene_list(&window, &document);
    refresh_viewport(&window, &document, &meshes, &camera);

    {
        let ui = window.as_weak();
        let doc = Rc::clone(&document);
        let undo = Rc::clone(&history);
        let selected_id = Rc::clone(&selected);
        let mesh_store = Rc::clone(&meshes);
        let view = Rc::clone(&camera);
        window.on_add_cube(move || {
            let result = (|| {
                let mut doc = doc.borrow_mut();
                let id = doc.allocate_id().map_err(|e| format!("{e:?}"))?;
                let object = SceneObject {
                    id, name: format!("Cube_{:03}", id.get()), kind: ObjectKind::Solid,
                    transform: Transform::default(), parent: None, visible: true, locked: false,
                };
                let name = object.name.clone();
                undo.borrow_mut().execute(&mut doc, Command::AddObject(object))
                    .map_err(|e| format!("{e:?}"))?;
                mesh_store.borrow_mut().insert(id, cuboid(2.0, 2.0, 2.0).map_err(|e| format!("{e:?}"))?);
                *selected_id.borrow_mut() = Some(id);
                Ok::<(usize, String), String>((doc.len(), name))
            })();
            if let Some(ui) = ui.upgrade() {
                match result {
                    Ok((count, name)) => {
                        ui.set_object_count(count as i32);
                        ui.set_selected_object(name.into());
                        ui.set_status_text("Live 3D solid created".into());
                        ui.set_history_text("Add cube · mesh committed".into());
                        refresh_scene_list(&ui, &doc);
                        refresh_viewport(&ui, &doc, &mesh_store, &view);
                    }
                    Err(error) => ui.set_status_text(format!("Add failed: {error}").into()),
                }
            }
        });
    }

    {
        let ui = window.as_weak(); let doc = Rc::clone(&document);
        let undo = Rc::clone(&history); let selected_id = Rc::clone(&selected);
        let mesh_store = Rc::clone(&meshes); let view = Rc::clone(&camera);
        window.on_delete_selected(move || {
            let id = *selected_id.borrow();
            let Some(id) = id else {
                if let Some(ui) = ui.upgrade() { ui.set_status_text("Nothing selected to delete".into()); }
                return;
            };
            let result = (|| {
                let mut doc = doc.borrow_mut();
                let object = doc.get(id).cloned().ok_or_else(|| "selected object no longer exists".to_string())?;
                undo.borrow_mut().execute(&mut doc, Command::DeleteObject(object)).map_err(|e| format!("{e:?}"))?;
                Ok::<usize, String>(doc.len())
            })();
            if let Some(ui) = ui.upgrade() {
                match result {
                    Ok(count) => {
                        *selected_id.borrow_mut() = None;
                        ui.set_object_count(count as i32);
                        ui.set_selected_object("No object selected".into());
                        ui.set_status_text("Selected solid deleted".into());
                        ui.set_history_text("Delete object · committed".into());
                        refresh_scene_list(&ui, &doc);
                        refresh_viewport(&ui, &doc, &mesh_store, &view);
                    }
                    Err(error) => ui.set_status_text(format!("Delete failed: {error}").into()),
                }
            }
        });
    }

    {
        let ui = window.as_weak(); let doc = Rc::clone(&document);
        let history = Rc::clone(&history); let selected_id = Rc::clone(&selected);
        let mesh_store = Rc::clone(&meshes); let view = Rc::clone(&camera);
        window.on_undo_command(move || {
            let result = { let mut doc = doc.borrow_mut(); history.borrow_mut().undo(&mut doc).map(|changed| (changed, doc.len())) };
            if let Some(ui) = ui.upgrade() {
                match result {
                    Ok((true, count)) => {
                        *selected_id.borrow_mut() = None; ui.set_object_count(count as i32);
                        ui.set_selected_object("No object selected".into()); ui.set_status_text("Undo completed".into());
                        ui.set_history_text("Undo · last command reverted".into());
                        refresh_scene_list(&ui, &doc);
                        refresh_viewport(&ui, &doc, &mesh_store, &view);
                    }
                    Ok((false, _)) => ui.set_status_text("Undo stack is empty".into()),
                    Err(error) => ui.set_status_text(format!("Undo failed: {error:?}").into()),
                }
            }
        });
    }

    {
        let ui = window.as_weak(); let doc = Rc::clone(&document);
        let history = Rc::clone(&history); let selected_id = Rc::clone(&selected);
        let mesh_store = Rc::clone(&meshes); let view = Rc::clone(&camera);
        window.on_redo_command(move || {
            let result = { let mut doc = doc.borrow_mut(); history.borrow_mut().redo(&mut doc).map(|changed| (changed, doc.len())) };
            if let Some(ui) = ui.upgrade() {
                match result {
                    Ok((true, count)) => {
                        *selected_id.borrow_mut() = None; ui.set_object_count(count as i32);
                        ui.set_selected_object("No object selected".into()); ui.set_status_text("Redo completed".into());
                        ui.set_history_text("Redo · command reapplied".into());
                        refresh_scene_list(&ui, &doc);
                        refresh_viewport(&ui, &doc, &mesh_store, &view);
                    }
                    Ok((false, _)) => ui.set_status_text("Redo stack is empty".into()),
                    Err(error) => ui.set_status_text(format!("Redo failed: {error:?}").into()),
                }
            }
        });
    }

    for (callback, delta) in [
        (0u8, -0.18f64), (1u8, 0.18f64),
    ] {
        let ui = window.as_weak(); let doc = Rc::clone(&document);
        let store = Rc::clone(&meshes); let view = Rc::clone(&camera);
        if callback == 0 {
            window.on_orbit_left(move || {
                view.borrow_mut().yaw -= delta;
                if let Some(ui) = ui.upgrade() { refresh_viewport(&ui, &doc, &store, &view); }
            });
        } else {
            window.on_orbit_right(move || {
                view.borrow_mut().yaw += delta;
                if let Some(ui) = ui.upgrade() { refresh_viewport(&ui, &doc, &store, &view); }
            });
        }
    }

    for (callback, factor) in [(0u8, 0.82f64), (1u8, 1.22f64)] {
        let ui = window.as_weak(); let doc = Rc::clone(&document);
        let store = Rc::clone(&meshes); let view = Rc::clone(&camera);
        if callback == 0 {
            window.on_zoom_in(move || {
                { let mut camera = view.borrow_mut(); camera.scale = (camera.scale * factor).clamp(0.5, 100.0); }
                if let Some(ui) = ui.upgrade() { refresh_viewport(&ui, &doc, &store, &view); }
            });
        } else {
            window.on_zoom_out(move || {
                { let mut camera = view.borrow_mut(); camera.scale = (camera.scale * factor).clamp(0.5, 100.0); }
                if let Some(ui) = ui.upgrade() { refresh_viewport(&ui, &doc, &store, &view); }
            });
        }
    }

    {
        let ui = window.as_weak(); let doc = Rc::clone(&document);
        let store = Rc::clone(&meshes); let view = Rc::clone(&camera);
        window.on_view_front(move || {
            { let mut v=view.borrow_mut(); v.yaw=0.0; v.pitch=0.0; }
            if let Some(ui)=ui.upgrade(){refresh_viewport(&ui,&doc,&store,&view);}
        });
    }
    {
        let ui = window.as_weak(); let doc = Rc::clone(&document);
        let store = Rc::clone(&meshes); let view = Rc::clone(&camera);
        window.on_view_top(move || {
            { let mut v=view.borrow_mut(); v.yaw=0.0; v.pitch=std::f64::consts::FRAC_PI_2-0.01; }
            if let Some(ui)=ui.upgrade(){refresh_viewport(&ui,&doc,&store,&view);}
        });
    }


    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_add_sphere(move || {
            let result=add_primitive("Sphere",sphere(1.0,32,16).expect("valid sphere"),&doc,&hist,&sel,&store);
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("UV sphere mesh created".into());ui.set_history_text("Add sphere · mesh committed".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("Sphere failed: {e}").into())}}
        });
    }
    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_add_cylinder(move || {
            let result=add_primitive("Cylinder",cylinder(1.0,2.0,32).expect("valid cylinder"),&doc,&hist,&sel,&store);
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("Cylinder solid created".into());ui.set_history_text("Add cylinder · mesh committed".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("Cylinder failed: {e}").into())}}
        });
    }
    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_add_cone(move || {
            let result=add_primitive("Cone",cone(1.0,2.0,32).expect("valid cone"),&doc,&hist,&sel,&store);
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("Cone solid created".into());ui.set_history_text("Add cone · mesh committed".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("Cone failed: {e}").into())}}
        });
    }
    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_move_selected(move |dx,dy,dz| {
            let result=(||{let id=(*sel.borrow()).ok_or_else(||"Select an object first".to_string())?;
                let mut doc=doc.borrow_mut();let object=doc.get(id).cloned().ok_or_else(||"Object not found".to_string())?;
                let mut after=object.transform;after.translation=Translation3{x:after.translation.x+f64::from(dx),y:after.translation.y+f64::from(dy),z:after.translation.z+f64::from(dz)};
                hist.borrow_mut().execute(&mut doc,Command::SetTransform{id,before:object.transform,after}).map_err(|e|format!("{e:?}"))?;Ok::<(),String>(())})();
            if let Some(ui)=ui.upgrade(){match result{Ok(())=>{ui.set_status_text("Object translated".into());ui.set_history_text("Move · transform committed".into());refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(e.into())}}
        });
    }
    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_rotate_selected(move |axis| {
            let result=(||{let id=(*sel.borrow()).ok_or_else(||"Select an object first".to_string())?;
                let mut doc=doc.borrow_mut();let object=doc.get(id).cloned().ok_or_else(||"Object not found".to_string())?;
                let mut after=object.transform;let angle=std::f64::consts::FRAC_PI_4;
                match axis{0=>after.rotation.x+=angle,1=>after.rotation.y+=angle,_=>after.rotation.z+=angle}
                hist.borrow_mut().execute(&mut doc,Command::SetTransform{id,before:object.transform,after}).map_err(|e|format!("{e:?}"))?;Ok::<(),String>(())})();
            if let Some(ui)=ui.upgrade(){match result{Ok(())=>{ui.set_status_text("Object rotated 45°".into());ui.set_history_text("Rotate · transform committed".into());refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(e.into())}}
        });
    }


    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let selected_id=Rc::clone(&selected);
        window.on_select_object(move |index| {
            let result={let doc=doc.borrow();doc.objects().nth(index as usize).map(|object|(object.id,object.name.clone()))};
            if let Some(ui)=ui.upgrade(){if let Some((id,name))=result{*selected_id.borrow_mut()=Some(id);ui.set_selected_object(name.into());ui.set_status_text("Scene object selected".into());}else{ui.set_status_text("Scene selection is no longer available".into());}}
        });
    }


    {
        let origin=Rc::clone(&drag_origin);
        window.on_begin_orbit(move |x,y| { *origin.borrow_mut()=Some((x,y)); });
    }
    {
        let ui=window.as_weak(); let origin=Rc::clone(&drag_origin);
        let doc=Rc::clone(&document); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_drag_orbit(move |x,y| {
            let delta={let mut previous=origin.borrow_mut();if let Some((px,py))=*previous{*previous=Some((x,y));Some((x-px,y-py))}else{None}};
            if let Some((dx,dy))=delta {
                {let mut v=view.borrow_mut();v.yaw+=f64::from(dx)*0.012;v.pitch=(v.pitch+f64::from(dy)*0.012).clamp(-1.45,1.45);}
                if let Some(ui)=ui.upgrade(){refresh_viewport(&ui,&doc,&store,&view);}
            }
        });
    }
    {
        let origin=Rc::clone(&drag_origin);
        window.on_end_orbit(move || { *origin.borrow_mut()=None; });
    }


    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let store=Rc::clone(&meshes);
        window.on_save_project(move |path| {
            let result=(||{
                let document=doc.borrow().clone();
                let mesh_map=store.borrow().iter().filter(|(id,_)|document.get(**id).is_some()).map(|(id,mesh)|(*id,mesh.clone())).collect();
                let project=ProjectFile::new(document,mesh_map).map_err(|e|format!("{e:?}"))?;
                let bytes=project.encode().map_err(|e|format!("{e:?}"))?;
                std::fs::write(path.as_str(),bytes).map_err(|e|e.to_string())?;
                Ok::<(),String>(())
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok(())=>ui.set_status_text(format!("Project saved: {path}").into()),Err(e)=>ui.set_status_text(format!("Save failed: {e}").into())}}
        });
    }
    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let store=Rc::clone(&meshes);
        let history=Rc::clone(&history); let selected_id=Rc::clone(&selected);
        let view=Rc::clone(&camera);
        window.on_open_project(move |path| {
            let result=(||{
                let bytes=std::fs::read(path.as_str()).map_err(|e|e.to_string())?;
                let project=ProjectFile::decode(&bytes).map_err(|e|format!("{e:?}"))?;
                Ok::<_,String>(project.into_parts())
            })();
            if let Some(ui)=ui.upgrade(){match result{
                Ok((new_document,new_meshes))=>{
                    *doc.borrow_mut()=new_document;
                    *store.borrow_mut()=new_meshes.into_iter().collect();
                    *history.borrow_mut()=History::new();
                    *selected_id.borrow_mut()=None;
                    ui.set_selected_object("No object selected".into());
                    refresh_scene_list(&ui,&doc);
                    refresh_viewport(&ui,&doc,&store,&view);
                    ui.set_status_text(format!("Project opened: {path}").into());
                }
                Err(e)=>ui.set_status_text(format!("Open failed: {e}").into())
            }}
        });
    }


    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let hist=Rc::clone(&history);
        let selected_id=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_duplicate_selected(move || {
            let result=(||{
                let source_id=(*selected_id.borrow()).ok_or_else(||"Select an object first".to_string())?;
                let mut doc=doc.borrow_mut();
                let source=doc.get(source_id).cloned().ok_or_else(||"Selected object no longer exists".to_string())?;
                let mesh=store.borrow().get(&source_id).cloned().ok_or_else(||"Selected object has no editable mesh".to_string())?;
                let id=doc.allocate_id().map_err(|e|format!("{e:?}"))?;
                let mut copy=source.clone(); copy.id=id; copy.name=format!("{}_copy_{:03}",source.name,id.get());
                hist.borrow_mut().execute(&mut doc,Command::AddObject(copy.clone())).map_err(|e|format!("{e:?}"))?;
                store.borrow_mut().insert(id,mesh);
                *selected_id.borrow_mut()=Some(id);
                Ok::<(usize,String),String>((doc.len(),copy.name))
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("Object duplicated".into());ui.set_history_text("Duplicate · mesh copied".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("Duplicate failed: {e}").into())}}
        });
    }
    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let hist=Rc::clone(&history);
        let selected_id=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_scale_selected(move |factor| {
            let result=(||{
                if !factor.is_finite() || factor<=0.0 {return Err("Scale factor must be positive".to_string());}
                let id=(*selected_id.borrow()).ok_or_else(||"Select an object first".to_string())?;
                let mut doc=doc.borrow_mut();let object=doc.get(id).cloned().ok_or_else(||"Object not found".to_string())?;
                let mut after=object.transform;after.scale.x*=f64::from(factor);after.scale.y*=f64::from(factor);after.scale.z*=f64::from(factor);
                hist.borrow_mut().execute(&mut doc,Command::SetTransform{id,before:object.transform,after}).map_err(|e|format!("{e:?}"))?;
                Ok::<(),String>(())
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok(())=>{ui.set_status_text("Uniform scale applied".into());ui.set_history_text("Scale · transform committed".into());refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(e.into())}}
        });
    }


    {
        let ui=window.as_weak(); let store=Rc::clone(&meshes); let selected_id=Rc::clone(&selected); let doc=Rc::clone(&document);
        window.on_export_obj(move |path| {
            let result=(||{
                let id=(*selected_id.borrow()).ok_or_else(||"Select an object first".to_string())?;
                let store=store.borrow();let mesh=store.get(&id).ok_or_else(||"Selected object has no mesh".to_string())?;
                let object=doc.borrow();let object=object.get(id).ok_or_else(||"Selected object no longer exists".to_string())?;
                let world=world_space_mesh(object,mesh)?;
                let data=to_obj(&world).map_err(|e|format!("{e:?}"))?;
                std::fs::write(path.as_str(),data).map_err(|e|e.to_string())?;
                Ok::<(),String>(())
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok(())=>ui.set_status_text(format!("OBJ exported: {path}").into()),Err(e)=>ui.set_status_text(format!("OBJ export failed: {e}").into())}}
        });
    }
    {
        let ui=window.as_weak(); let store=Rc::clone(&meshes); let selected_id=Rc::clone(&selected); let doc=Rc::clone(&document);
        window.on_export_stl(move |path| {
            let result=(||{
                let id=(*selected_id.borrow()).ok_or_else(||"Select an object first".to_string())?;
                let store=store.borrow();let mesh=store.get(&id).ok_or_else(||"Selected object has no mesh".to_string())?;
                let object=doc.borrow();let object=object.get(id).ok_or_else(||"Selected object no longer exists".to_string())?;
                let world=world_space_mesh(object,mesh)?;
                let data=to_ascii_stl(&world,"AetherSolid");
                std::fs::write(path.as_str(),data).map_err(|e|e.to_string())?;
                Ok::<(),String>(())
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok(())=>ui.set_status_text(format!("STL exported: {path}").into()),Err(e)=>ui.set_status_text(format!("STL export failed: {e}").into())}}
        });
    }


    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let hist=Rc::clone(&history);
        let selected_id=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_import_obj(move |path| {
            let result=(||{
                let text=std::fs::read_to_string(path.as_str()).map_err(|e|e.to_string())?;
                let mesh=from_obj(&text).map_err(|e|format!("{e:?}"))?;
                add_primitive("Imported",mesh,&doc,&hist,&selected_id,&store)
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("OBJ imported: {path}").into());ui.set_history_text("Import OBJ · mesh committed".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("OBJ import failed: {e}").into())}}
        });
    }


    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_add_torus(move || {
            let result=add_primitive("Torus",torus(2.0,0.5,48,24).expect("valid torus"),&doc,&hist,&sel,&store);
            if let Some(ui)=ui.upgrade(){match result{
                Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("Torus solid created · 48 × 24 segments".into());ui.set_history_text("Add torus · mesh committed".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},
                Err(e)=>ui.set_status_text(format!("Torus failed: {e}").into())
            }}
        });
    }
    {
        let ui=window.as_weak(); let store=Rc::clone(&meshes); let sel=Rc::clone(&selected);
        window.on_analyze_selected(move || {
            let result=(||{
                let id=(*sel.borrow()).ok_or_else(||"Select an object first".to_string())?;
                let meshes=store.borrow();
                let mesh=meshes.get(&id).ok_or_else(||"Selected object has no mesh".to_string())?;
                Ok::<_,String>(mesh.analyze())
            })();
            if let Some(ui)=ui.upgrade(){match result{
                Ok(a)=>ui.set_status_text(format!("Area {:.3} mm² · Volume {:.3} mm³ · Watertight: {} · Boundary edges: {}",a.surface_area,a.volume,a.watertight,a.boundary_edges).into()),
                Err(e)=>ui.set_status_text(format!("Analysis failed: {e}").into())
            }}
        });
    }


    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_extrude_profile(move || {
            let profile=[Vec3::new(-1.0,-1.0,0.0),Vec3::new(1.0,-1.0,0.0),Vec3::new(1.0,1.0,0.0),Vec3::new(-1.0,1.0,0.0)];
            let result=extrude_convex_polygon(&profile,3.0).map_err(|e|format!("{e:?}"))
                .and_then(|mesh|add_primitive("Extrusion",mesh,&doc,&hist,&sel,&store));
            if let Some(ui)=ui.upgrade(){match result{
                Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("Sketch profile extruded · 3.0 mm".into());ui.set_history_text("Extrude sketch · solid committed".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},
                Err(e)=>ui.set_status_text(format!("Extrusion failed: {e}").into())
            }}
        });
    }


    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_fit_all(move || {
            let result=(||{
                let document=doc.borrow(); let meshes=store.borrow();
                let mut min=Vec3::new(f64::INFINITY,f64::INFINITY,f64::INFINITY);
                let mut max=Vec3::new(f64::NEG_INFINITY,f64::NEG_INFINITY,f64::NEG_INFINITY);
                let mut found=false;
                for object in document.objects() {
                    if !object.visible { continue; }
                    if let Some(mesh)=meshes.get(&object.id) {
                        let world=world_space_mesh(object,mesh)?;
                        for p in world.vertices() {
                            min.x=min.x.min(p.x); min.y=min.y.min(p.y); min.z=min.z.min(p.z);
                            max.x=max.x.max(p.x); max.y=max.y.max(p.y); max.z=max.z.max(p.z);
                            found=true;
                        }
                    }
                }
                if !found { return Err("Scene is empty".to_string()); }
                let extent=(max.x-min.x).max(max.y-min.y).max(max.z-min.z).max(1.0);
                Ok::<_,String>((Vec3::new((min.x+max.x)*0.5,(min.y+max.y)*0.5,(min.z+max.z)*0.5),extent))
            })();
            if let Some(ui)=ui.upgrade(){match result{
                Ok((target,extent))=>{
                    {let mut v=view.borrow_mut();v.target=target;v.scale=extent*1.4;v.distance=extent*3.0;}
                    ui.set_status_text("Camera framed to all visible objects".into());
                    refresh_viewport(&ui,&doc,&store,&view);
                },
                Err(e)=>ui.set_status_text(format!("Fit all failed: {e}").into())
            }}
        });
    }


    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_import_stl(move |path| {
            let result=(||{
                let bytes=std::fs::read(path.as_str()).map_err(|e|e.to_string())?;
                let mesh=from_stl_bytes(&bytes).map_err(|e|format!("{e:?}"))?;
                add_primitive("STL_Import",mesh,&doc,&hist,&sel,&store)
            })();
            if let Some(ui)=ui.upgrade(){match result{
                Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("ASCII STL imported: {path}").into());ui.set_history_text("Import STL · mesh committed".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},
                Err(e)=>ui.set_status_text(format!("STL import failed: {e}").into())
            }}
        });
    }


    {
        let ui=window.as_weak(); let doc=Rc::clone(&document); let store=Rc::clone(&meshes);
        let selected_id=Rc::clone(&selected); let view=Rc::clone(&camera);
        window.on_select_at(move |x,y| {
            let doc=doc.borrow(); let store=store.borrow();
            let instances:Vec<MeshInstance<'_>>=doc.objects().filter_map(|object|{
                if !object.visible {return None;}
                let mesh=store.get(&object.id)?;
                let t=object.transform;
                Some(MeshInstance{mesh,translation:Vec3::new(t.translation.x,t.translation.y,t.translation.z),rotation:Vec3::new(t.rotation.x,t.rotation.y,t.rotation.z),scale:Vec3::new(t.scale.x,t.scale.y,t.scale.z),color:[67,151,220]})
            }).collect();
            let ids:Vec<ObjectId>=doc.objects().filter(|object|object.visible && store.contains_key(&object.id)).map(|object|object.id).collect();
            let hit=pick(*view.borrow(),&instances,f64::from(x),f64::from(y));
            if let Some(ui)=ui.upgrade(){
                if let Some(index)=hit {
                    if let Some(id)=ids.get(index).copied(){
                        *selected_id.borrow_mut()=Some(id);
                        if let Some(object)=doc.get(id){ui.set_selected_object(object.name.clone().into());ui.set_status_text(format!("Selected: {}",object.name).into());}
                    }
                } else {
                    ui.set_status_text("No solid under pointer".into());
                }
            }
        });
    }


    #[cfg(feature = "occt")]
    for kind in 0u8..3 {
        let ui=window.as_weak();let doc=Rc::clone(&document);let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected);let mesh=Rc::clone(&meshes);let shapes=Rc::clone(&exact_shapes);let view=Rc::clone(&camera);
        let callback=move||{
            let result=(||{
                let id=(*sel.borrow()).ok_or_else(||"Select an exact B-rep solid first".to_string())?;
                let store=shapes.borrow();let shape=store.get(&id).ok_or_else(||"Selected item is not an exact B-rep".to_string())?;
                let output=match kind{0=>shape.chamfer_all_edges(0.5),1=>shape.extruded(0.0,0.0,5.0),_=>shape.revolved([0.0,0.0,0.0],[0.0,0.0,1.0],std::f64::consts::TAU)}.map_err(|e|format!("OCCT feature: {e}"))?;
                drop(store);
                let name=match kind{0=>"BRep_Chamfer",1=>"BRep_Extrude",_=>"BRep_Revolve"};
                add_brep_shape(name,output,&doc,&hist,&sel,&mesh,&shapes)
            })();
            if let Some(ui)=ui.upgrade(){match result{
                Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("Exact B-rep feature completed".into());ui.set_history_text("Solid feature · OCCT kernel".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&mesh,&view);},
                Err(e)=>ui.set_status_text(format!("B-rep feature failed: {e}").into())
            }}
        };
        match kind{0=>window.on_chamfer_selected(callback),1=>window.on_extrude_selected(callback),_=>window.on_revolve_selected(callback)}
    }
    #[cfg(not(feature = "occt"))]
    {
        let ui=window.as_weak();window.on_chamfer_selected(move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Enable OCCT for exact chamfer".into());});
        let ui=window.as_weak();window.on_extrude_selected(move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Enable OCCT for exact B-rep extrusion".into());});
        let ui=window.as_weak();window.on_revolve_selected(move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Enable OCCT for exact B-rep revolution".into());});
    }
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let doc=Rc::clone(&document);let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected);let mesh=Rc::clone(&meshes);let shapes=Rc::clone(&exact_shapes);let view=Rc::clone(&camera);
        window.on_make_nurbs_patch(move||{
            let result=(||{
                let mut points=Vec::new();
                for u in 0..4 { for v in 0..4 { points.push([u as f64*10.0-15.0,v as f64*10.0-15.0,if u==1||u==2{8.0}else{0.0}]); }}
                let weights=vec![1.0,1.0,1.0,1.0,1.0,0.8,0.8,1.0,1.0,0.8,0.8,1.0,1.0,1.0,1.0,1.0];
                Shape::make_nurbs_surface(&points,&weights,4,4,3,3).map_err(|e|format!("NURBS surface: {e}"))
                    .and_then(|shape|add_brep_shape("NURBS_Surface",shape,&doc,&hist,&sel,&mesh,&shapes))
            })();
            if let Some(ui)=ui.upgrade(){match result{
                Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("Rational NURBS surface patch created".into());ui.set_history_text("NURBS surface · OCCT geometry".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&mesh,&view);},
                Err(e)=>ui.set_status_text(format!("NURBS creation failed: {e}").into())
            }}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_make_nurbs_patch({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Enable OCCT for exact NURBS surface modeling".into());}});


    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let doc=Rc::clone(&document);let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected);let mesh=Rc::clone(&meshes);let shapes=Rc::clone(&exact_shapes);let view=Rc::clone(&camera);
        window.on_add_exact_box(move||{
            let result=Shape::make_box(20.0,20.0,20.0).map_err(|e|format!("{e}"))
                .and_then(|shape|add_brep_shape("BRep_Box",shape,&doc,&hist,&sel,&mesh,&shapes));
            if let Some(ui)=ui.upgrade(){match result{
                Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("Open CASCADE exact B-rep box created".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&mesh,&view);},
                Err(e)=>ui.set_status_text(format!("Exact box failed: {e}").into())
            }}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_add_exact_box({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Build with --features occt to create exact B-rep solids".into());}});
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let doc=Rc::clone(&document);let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected);let mesh=Rc::clone(&meshes);let shapes=Rc::clone(&exact_shapes);let view=Rc::clone(&camera);
        window.on_add_exact_sphere(move||{
            let result=Shape::make_sphere(10.0).map_err(|e|format!("{e}"))
                .and_then(|shape|shape.translated(10.0,10.0,10.0).map_err(|e|format!("{e}")))
                .and_then(|shape|add_brep_shape("BRep_Sphere",shape,&doc,&hist,&sel,&mesh,&shapes));
            if let Some(ui)=ui.upgrade(){match result{
                Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("Exact B-rep sphere created".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&mesh,&view);},
                Err(e)=>ui.set_status_text(format!("Exact sphere failed: {e}").into())
            }}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_add_exact_sphere({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Build with --features occt to create exact B-rep solids".into());}});

    #[cfg(feature = "occt")]
    for (operation,kind) in [(BooleanOp::Union,0u8),(BooleanOp::Difference,1u8),(BooleanOp::Intersection,2u8)] {
        let ui=window.as_weak();let doc=Rc::clone(&document);let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected);let mesh=Rc::clone(&meshes);let shapes=Rc::clone(&exact_shapes);let view=Rc::clone(&camera);
        let callback=move||{
            let result=(||{
                let selected_id=(*sel.borrow()).ok_or_else(||"Select an exact solid first".to_string())?;
                let doc_ref=doc.borrow();let shape_ref=shapes.borrow();
                let other_id=doc_ref.objects().map(|o|o.id).filter(|id|*id!=selected_id&&shape_ref.contains_key(id)).last()
                    .ok_or_else(||"Add a second exact B-rep solid first".to_string())?;
                let left=shape_ref.get(&selected_id).ok_or_else(||"Selected object is not an exact B-rep".to_string())?;
                let right=shape_ref.get(&other_id).ok_or_else(||"Second B-rep object is unavailable".to_string())?;
                let output=left.boolean(right,operation).map_err(|e|format!("OCCT boolean: {e}"))?;
                drop(shape_ref);drop(doc_ref);
                let name=match kind{0=>"BRep_Fuse",1=>"BRep_Cut",_=>"BRep_Common"};
                add_brep_shape(name,output,&doc,&hist,&sel,&mesh,&shapes)
            })();
            if let Some(ui)=ui.upgrade(){match result{
                Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("Exact B-rep boolean completed and topology validated".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&mesh,&view);},
                Err(e)=>ui.set_status_text(format!("B-rep boolean failed: {e}").into())
            }}
        };
        match kind{0=>window.on_boolean_union(callback),1=>window.on_boolean_cut(callback),_=>window.on_boolean_common(callback)}
    }
    #[cfg(not(feature = "occt"))]
    {
        let ui=window.as_weak();window.on_boolean_union(move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Enable OCCT for exact boolean operations".into());});
        let ui=window.as_weak();window.on_boolean_cut(move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Enable OCCT for exact boolean operations".into());});
        let ui=window.as_weak();window.on_boolean_common(move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Enable OCCT for exact boolean operations".into());});
    }
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let doc=Rc::clone(&document);let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected);let mesh=Rc::clone(&meshes);let shapes=Rc::clone(&exact_shapes);let view=Rc::clone(&camera);
        window.on_fillet_selected(move||{
            let result=(||{
                let id=(*sel.borrow()).ok_or_else(||"Select an exact B-rep first".to_string())?;
                let store=shapes.borrow();let shape=store.get(&id).ok_or_else(||"Selected object is not an exact B-rep".to_string())?;
                let output=shape.fillet_all_edges(1.0).map_err(|e|format!("OCCT fillet: {e}"))?;
                drop(store);add_brep_shape("BRep_Fillet",output,&doc,&hist,&sel,&mesh,&shapes)
            })();
            if let Some(ui)=ui.upgrade(){match result{
                Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text("Exact edge fillet completed".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&mesh,&view);},
                Err(e)=>ui.set_status_text(format!("Fillet failed: {e}").into())
            }}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_fillet_selected({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Enable OCCT for exact edge fillets".into());}});
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let doc=Rc::clone(&document);let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected);let mesh=Rc::clone(&meshes);let shapes=Rc::clone(&exact_shapes);let view=Rc::clone(&camera);
        window.on_import_step(move|path|{
            let result=Shape::import_step(path.as_str()).map_err(|e|format!("STEP import: {e}"))
                .and_then(|shape|add_brep_shape("STEP_Import",shape,&doc,&hist,&sel,&mesh,&shapes));
            if let Some(ui)=ui.upgrade(){match result{
                Ok((count,name))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("STEP exact solid imported: {path}").into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&mesh,&view);},
                Err(e)=>ui.set_status_text(format!("STEP import failed: {e}").into())
            }}
        });
        let ui=window.as_weak();let sel=Rc::clone(&selected);let shapes=Rc::clone(&exact_shapes);
        window.on_export_step(move|path|{
            let result=(||{let id=(*sel.borrow()).ok_or_else(||"Select an exact B-rep first".to_string())?;let store=shapes.borrow();let shape=store.get(&id).ok_or_else(||"Selected object has no exact B-rep".to_string())?;shape.export_step(path.as_str()).map_err(|e|format!("{e}"))})();
            if let Some(ui)=ui.upgrade(){match result{Ok(())=>ui.set_status_text(format!("Exact STEP exported: {path}").into()),Err(e)=>ui.set_status_text(format!("STEP export failed: {e}").into())}}
        });
    }
    #[cfg(not(feature = "occt"))]
    {
        let ui=window.as_weak();window.on_import_step(move|_|if let Some(ui)=ui.upgrade(){ui.set_status_text("Enable OCCT to import STEP solids".into());});
        let ui=window.as_weak();window.on_export_step(move|_|if let Some(ui)=ui.upgrade(){ui.set_status_text("Enable OCCT to export STEP solids".into());});
    }

    window.run()
}
