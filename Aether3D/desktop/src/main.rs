slint::include_modules!();

use aether_core::ObjectId;
use aether_document::{Command, History, ObjectKind, SceneDocument, SceneObject, Transform};
use aether_core::Translation3;
use aether_geometry::Vec3;
use aether_mesh::{TriangleMesh, cone, cuboid, cylinder, extrude_convex_polygon, sphere, torus};
use aether_render::{MeshInstance, Viewport, pick, render};
use aether_project::ProjectFile;
use aether_parametric::{solve_sketch, Point2, SketchConstraint};
use aether_io::{from_obj, from_stl_bytes, to_ascii_stl, to_obj};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

type MeshStore = Rc<RefCell<HashMap<ObjectId, TriangleMesh>>>;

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

fn main() -> Result<(), slint::PlatformError> {
    let window = MainWindow::new()?;
    let document = Rc::new(RefCell::new(SceneDocument::new()));
    let history = Rc::new(RefCell::new(History::new()));
    let selected: Rc<RefCell<Option<ObjectId>>> = Rc::new(RefCell::new(None));
    let meshes: MeshStore = Rc::new(RefCell::new(HashMap::new()));
    let camera = Rc::new(RefCell::new(Viewport::default()));
    #[cfg(feature = "occt")]
    let exact_shapes: Rc<RefCell<Vec<aether_brep::BrepShape>>> = Rc::new(RefCell::new(Vec::new()));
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
    {
        let ui=window.as_weak(); let shapes=Rc::clone(&exact_shapes);
        let doc=Rc::clone(&document); let hist=Rc::clone(&history); let sel=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_create_exact_box(move||{
            let result=(||{
                let shape=aether_brep::BrepShape::make_box(20.0,20.0,20.0).map_err(|e|e.to_string())?;
                let mesh=shape.tessellate(0.15,0.45).map_err(|e|e.to_string())?;
                let volume=shape.volume().map_err(|e|e.to_string())?;
                let valid=shape.is_valid().map_err(|e|e.to_string())?;
                let (count,name)=add_primitive("BRep_Box",mesh,&doc,&hist,&sel,&store)?;
                shapes.borrow_mut().push(shape);
                Ok::<(usize,String,f64,bool),String>((count,name,volume,valid))
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name,v,valid))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("OCCT exact box · {v:.3} mm³ · valid {valid}").into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("OCCT box failed: {e}").into())}}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_create_exact_box({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Build with --features occt and install Open CASCADE to enable exact solids".into());}});
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak(); let shapes=Rc::clone(&exact_shapes);
        let doc=Rc::clone(&document); let hist=Rc::clone(&history); let sel=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_create_exact_sphere(move||{
            let result=(||{
                let shape=aether_brep::BrepShape::make_sphere(10.0).map_err(|e|e.to_string())?;
                let mesh=shape.tessellate(0.15,0.45).map_err(|e|e.to_string())?;
                let volume=shape.volume().map_err(|e|e.to_string())?;
                let (count,name)=add_primitive("BRep_Sphere",mesh,&doc,&hist,&sel,&store)?;
                shapes.borrow_mut().push(shape);
                Ok::<(usize,String,f64),String>((count,name,volume))
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name,v))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("OCCT exact sphere · {v:.3} mm³").into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("OCCT sphere failed: {e}").into())}}
        });
    }
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let shapes=Rc::clone(&exact_shapes);
        let doc=Rc::clone(&document);let hist=Rc::clone(&history);let sel=Rc::clone(&selected);let store=Rc::clone(&meshes);let view=Rc::clone(&camera);
        window.on_create_exact_nurbs(move||{
            let result=(||{
                let mut poles=Vec::with_capacity(48);
                for u in 0..4{for v in 0..4{
                    let x=u as f64*10.0;let y=v as f64*10.0;
                    let z=3.5*(std::f64::consts::PI*u as f64/3.0).sin()*(std::f64::consts::PI*v as f64/3.0).sin();
                    poles.extend([x,y,z]);
                }}
                let shape=aether_brep::BrepShape::make_nurbs_surface(&poles,4,4,3,3,&[0.0,1.0],&[4,4],&[0.0,1.0],&[4,4],None).map_err(|e|e.to_string())?;
                let mesh=shape.tessellate(0.15,0.45).map_err(|e|e.to_string())?;
                let valid=shape.is_valid().map_err(|e|e.to_string())?;
                let (count,name)=add_primitive("NURBS_Surface",mesh,&doc,&hist,&sel,&store)?;
                shapes.borrow_mut().push(shape);
                Ok::<(usize,String,bool),String>((count,name,valid))
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name,valid))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("Exact cubic NURBS surface · valid {valid}").into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("NURBS surface failed: {e}").into())}}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_create_exact_nurbs({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("NURBS surfaces require the OCCT-enabled desktop build".into());}});
    #[cfg(not(feature = "occt"))]
    window.on_create_exact_sphere({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Exact sphere requires the OCCT-enabled desktop build".into());}});
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let shapes=Rc::clone(&exact_shapes);
        let doc=Rc::clone(&document);let hist=Rc::clone(&history);let sel=Rc::clone(&selected);let store=Rc::clone(&meshes);let view=Rc::clone(&camera);
        window.on_extrude_exact_profile(move||{
            let result=(||{let shape={let list=shapes.borrow();list.last().ok_or_else(||"Create an exact profile first".to_string())?.extrude(Vec3::new(0.0,0.0,10.0)).map_err(|e|e.to_string())?};let mesh=shape.tessellate(0.12,0.4).map_err(|e|e.to_string())?;let volume=shape.volume().map_err(|e|e.to_string())?;let(count,name)=add_primitive("BRep_Extrude",mesh,&doc,&hist,&sel,&store)?;shapes.borrow_mut().push(shape);Ok::<(usize,String,f64),String>((count,name,volume))})();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name,v))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("Exact prism extrusion · volume {v:.3} mm³").into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("Extrusion failed: {e}").into())}}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_extrude_exact_profile({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Exact extrusion requires the OCCT-enabled build".into());}});
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let shapes=Rc::clone(&exact_shapes);
        let doc=Rc::clone(&document);let hist=Rc::clone(&history);let sel=Rc::clone(&selected);let store=Rc::clone(&meshes);let view=Rc::clone(&camera);
        window.on_revolve_exact_profile(move||{
            let result=(||{let shape={let list=shapes.borrow();list.last().ok_or_else(||"Create an exact profile first".to_string())?.revolve_z(std::f64::consts::TAU).map_err(|e|e.to_string())?};let mesh=shape.tessellate(0.12,0.4).map_err(|e|e.to_string())?;let volume=shape.volume().map_err(|e|e.to_string())?;let(count,name)=add_primitive("BRep_Revolve",mesh,&doc,&hist,&sel,&store)?;shapes.borrow_mut().push(shape);Ok::<(usize,String,f64),String>((count,name,volume))})();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name,v))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("Exact revolution · volume {v:.3} mm³").into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("Revolution failed: {e}").into())}}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_revolve_exact_profile({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Exact revolution requires the OCCT-enabled build".into());}});
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let shapes=Rc::clone(&exact_shapes);
        let doc=Rc::clone(&document);let hist=Rc::clone(&history);let sel=Rc::clone(&selected);let store=Rc::clone(&meshes);let view=Rc::clone(&camera);
        window.on_create_exact_loft(move||{
            let result=(||{let bottom=vec![Vec3::new(-8.0,-8.0,0.0),Vec3::new(8.0,-8.0,0.0),Vec3::new(8.0,8.0,0.0),Vec3::new(-8.0,8.0,0.0)];let top=vec![Vec3::new(-3.0,-3.0,14.0),Vec3::new(3.0,-3.0,14.0),Vec3::new(3.0,3.0,14.0),Vec3::new(-3.0,3.0,14.0)];let shape=aether_brep::BrepShape::loft(&[bottom,top]).map_err(|e|e.to_string())?;let mesh=shape.tessellate(0.12,0.4).map_err(|e|e.to_string())?;let volume=shape.volume().map_err(|e|e.to_string())?;let(count,name)=add_primitive("BRep_Loft",mesh,&doc,&hist,&sel,&store)?;shapes.borrow_mut().push(shape);Ok::<(usize,String,f64),String>((count,name,volume))})();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name,v))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("Exact solid loft · volume {v:.3} mm³").into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("Loft failed: {e}").into())}}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_create_exact_loft({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Exact loft requires the OCCT-enabled build".into());}});
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let shapes=Rc::clone(&exact_shapes);
        let doc=Rc::clone(&document);let hist=Rc::clone(&history);let sel=Rc::clone(&selected);let store=Rc::clone(&meshes);let view=Rc::clone(&camera);
        window.on_fillet_selected(move||{
            let result=(||{
                let fillet={let list=shapes.borrow();list.last().ok_or_else(||"Create an exact solid first".to_string())?.fillet_all_edges(1.0).map_err(|e|e.to_string())?};
                let mesh=fillet.tessellate(0.12,0.4).map_err(|e|e.to_string())?;
                let volume=fillet.volume().map_err(|e|e.to_string())?;
                let (count,name)=add_primitive("BRep_Fillet",mesh,&doc,&hist,&sel,&store)?;
                shapes.borrow_mut().push(fillet);
                Ok::<(usize,String,f64),String>((count,name,volume))
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name,v))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("Exact all-edge fillet · volume {v:.3} mm³").into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("Fillet failed: {e}").into())}}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_fillet_selected({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Exact fillet requires the OCCT-enabled desktop build".into());}});
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let shapes=Rc::clone(&exact_shapes);
        let doc=Rc::clone(&document);let hist=Rc::clone(&history);let sel=Rc::clone(&selected);let store=Rc::clone(&meshes);let view=Rc::clone(&camera);
        window.on_chamfer_selected(move||{
            let result=(||{
                let chamfer={let list=shapes.borrow();list.last().ok_or_else(||"Create an exact solid first".to_string())?.chamfer_all_edges(1.0).map_err(|e|e.to_string())?};
                let mesh=chamfer.tessellate(0.12,0.4).map_err(|e|e.to_string())?;
                let volume=chamfer.volume().map_err(|e|e.to_string())?;
                let (count,name)=add_primitive("BRep_Chamfer",mesh,&doc,&hist,&sel,&store)?;
                shapes.borrow_mut().push(chamfer);
                Ok::<(usize,String,f64),String>((count,name,volume))
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name,v))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("Exact all-edge chamfer · volume {v:.3} mm³").into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("Chamfer failed: {e}").into())}}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_chamfer_selected({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Exact chamfer requires the OCCT-enabled desktop build".into());}});
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak(); let shapes=Rc::clone(&exact_shapes);
        let doc=Rc::clone(&document); let hist=Rc::clone(&history); let sel=Rc::clone(&selected); let store=Rc::clone(&meshes); let view=Rc::clone(&camera);
        window.on_exact_boolean_cut(move||{
            let result=(||{
                let (left,right)={let mut list=shapes.borrow_mut();if list.len()<2{return Err("Create at least two exact solids first".to_string())}let right=list.pop().ok_or_else(||"Missing tool solid".to_string())?;let left=list.pop().ok_or_else(||"Missing base solid".to_string())?;(left,right)};
                let cut=left.boolean(&right,aether_brep::BooleanOp::Difference).map_err(|e|e.to_string())?;
                let volume=cut.volume().map_err(|e|e.to_string())?;
                let valid=cut.is_valid().map_err(|e|e.to_string())?;
                let mesh=cut.tessellate(0.15,0.45).map_err(|e|e.to_string())?;
                let (count,name)=add_primitive("BRep_Cut",mesh,&doc,&hist,&sel,&store)?;
                shapes.borrow_mut().push(cut);
                Ok::<(usize,String,f64,bool),String>((count,name,volume,valid))
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name,v,valid))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("Exact Boolean Difference · {v:.3} mm³ · valid {valid}").into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("Boolean cut failed: {e}").into())}}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_exact_boolean_cut({let ui=window.as_weak();move||if let Some(ui)=ui.upgrade(){ui.set_status_text("Exact Boolean is unavailable until the OCCT-enabled build is installed".into());}});
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak(); let shapes=Rc::clone(&exact_shapes);
        window.on_export_exact_step(move|path|{
            let result=(||{let list=shapes.borrow();let shape=list.last().ok_or_else(||"No exact solid to export".to_string())?;shape.export_step(path.as_str()).map_err(|e|e.to_string())})();
            if let Some(ui)=ui.upgrade(){match result{Ok(())=>ui.set_status_text(format!("STEP exported: {path}").into()),Err(e)=>ui.set_status_text(format!("STEP export failed: {e}").into())}}
        });
    }
    #[cfg(feature = "occt")]
    {
        let ui=window.as_weak();let shapes=Rc::clone(&exact_shapes);
        let doc=Rc::clone(&document);let hist=Rc::clone(&history);let sel=Rc::clone(&selected);let store=Rc::clone(&meshes);let view=Rc::clone(&camera);
        window.on_import_exact_step(move|path|{
            let result=(||{
                let shape=aether_brep::BrepShape::import_step(path.as_str()).map_err(|e|e.to_string())?;
                let mesh=shape.tessellate(0.15,0.45).map_err(|e|e.to_string())?;
                let volume=shape.volume().map_err(|e|e.to_string())?;
                let (count,name)=add_primitive("STEP_Import",mesh,&doc,&hist,&sel,&store)?;
                shapes.borrow_mut().push(shape);
                Ok::<(usize,String,f64),String>((count,name,volume))
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name,v))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("STEP exact solid imported · {v:.3} mm³").into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("STEP import failed: {e}").into())}}
        });
    }
    #[cfg(not(feature = "occt"))]
    window.on_import_exact_step({let ui=window.as_weak();move|_|if let Some(ui)=ui.upgrade(){ui.set_status_text("STEP import requires the OCCT-enabled desktop build".into());}});
    #[cfg(not(feature = "occt"))]
    window.on_export_exact_step({let ui=window.as_weak();move|_|if let Some(ui)=ui.upgrade(){ui.set_status_text("STEP export requires the OCCT-enabled desktop build".into());}});

    {
        let ui=window.as_weak();let doc=Rc::clone(&document);let hist=Rc::clone(&history);
        let sel=Rc::clone(&selected);let store=Rc::clone(&meshes);let view=Rc::clone(&camera);
        window.on_solve_parametric_sketch(move|width,height|{
            let result=(||{
                if !width.is_finite()||!height.is_finite()||width<=0.0||height<=0.0{return Err("Sketch dimensions must be positive finite values".to_string())}
                let width=f64::from(width);let height=f64::from(height);
                let mut points=[
                    Point2::new(0.3,0.2),Point2::new(width+0.2,-0.1),
                    Point2::new(width-0.1,height+0.2),Point2::new(-0.2,height-0.1),
                ];
                let constraints=[
                    SketchConstraint::Fixed{point:0,position:Point2::new(0.0,0.0)},
                    SketchConstraint::Horizontal{a:0,b:1},
                    SketchConstraint::Vertical{a:1,b:2},
                    SketchConstraint::Horizontal{a:2,b:3},
                    SketchConstraint::Vertical{a:3,b:0},
                    SketchConstraint::Distance{a:0,b:1,value:width},
                    SketchConstraint::Distance{a:1,b:2,value:height},
                ];
                let report=solve_sketch(&mut points,&constraints,180,1.0e-7).map_err(|e|format!("Constraint solver: {e:?}"))?;
                if !report.converged{return Err(format!("Sketch solver did not converge; residual {:.6}",report.residual))}
                let profile:Vec<Vec3>=points.iter().map(|p|Vec3::new(p.x,p.y,0.0)).collect();
                let mesh=extrude_convex_polygon(&profile,10.0).map_err(|e|format!("Extrusion: {e:?}"))?;
                let (count,name)=add_primitive("Parametric_Extrude",mesh,&doc,&hist,&sel,&store)?;
                Ok::<(usize,String,f64),String>((count,name,report.residual))
            })();
            if let Some(ui)=ui.upgrade(){match result{Ok((count,name,residual))=>{ui.set_object_count(count as i32);ui.set_selected_object(name.into());ui.set_status_text(format!("Parametric sketch solved · residual {residual:.2e} · extruded 10 mm").into());ui.set_history_text("Solve constraints → extrude feature committed".into());refresh_scene_list(&ui,&doc);refresh_viewport(&ui,&doc,&store,&view);},Err(e)=>ui.set_status_text(format!("Parametric solve failed: {e}").into())}}
        });
    }

    window.run()
}
