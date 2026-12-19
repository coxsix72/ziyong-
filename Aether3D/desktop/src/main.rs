slint::include_modules!();

use aether_core::ObjectId;
use aether_document::{Command, History, ObjectKind, SceneDocument, SceneObject, Transform};
use std::{cell::RefCell, rc::Rc};

fn main() -> Result<(), slint::PlatformError> {
    let window = MainWindow::new()?;
    let document = Rc::new(RefCell::new(SceneDocument::new()));
    let history = Rc::new(RefCell::new(History::new()));
    let selected: Rc<RefCell<Option<ObjectId>>> = Rc::new(RefCell::new(None));

    {
        let ui = window.as_weak();
        let doc = Rc::clone(&document);
        let undo = Rc::clone(&history);
        let selected_id = Rc::clone(&selected);
        window.on_add_cube(move || {
            let result = (|| {
                let mut doc = doc.borrow_mut();
                let id = doc.allocate_id().map_err(|e| format!("{e:?}"))?;
                let object = SceneObject {
                    id,
                    name: format!("Cube_{:03}", id.get()),
                    kind: ObjectKind::Solid,
                    transform: Transform::default(),
                    parent: None,
                    visible: true,
                    locked: false,
                };
                let name = object.name.clone();
                undo.borrow_mut().execute(&mut doc, Command::AddObject(object))
                    .map_err(|e| format!("{e:?}"))?;
                *selected_id.borrow_mut() = Some(id);
                Ok::<(usize, String), String>((doc.len(), name))
            })();
            if let Some(ui) = ui.upgrade() {
                match result {
                    Ok((count, name)) => {
                        ui.set_object_count(count as i32);
                        ui.set_selected_object(name.into());
                        ui.set_status_text("Cube added to scene document".into());
                        ui.set_history_text("Add object · committed".into());
                    }
                    Err(error) => ui.set_status_text(format!("Add failed: {error}").into()),
                }
            }
        });
    }

    {
        let ui = window.as_weak();
        let doc = Rc::clone(&document);
        let undo = Rc::clone(&history);
        let selected_id = Rc::clone(&selected);
        window.on_delete_selected(move || {
            let id = *selected_id.borrow();
            let Some(id) = id else {
                if let Some(ui) = ui.upgrade() { ui.set_status_text("Nothing selected to delete".into()); }
                return;
            };
            let result = (|| {
                let mut doc = doc.borrow_mut();
                let object = doc.get(id).cloned().ok_or_else(|| "selected object no longer exists".to_string())?;
                undo.borrow_mut().execute(&mut doc, Command::DeleteObject(object))
                    .map_err(|e| format!("{e:?}"))?;
                Ok::<usize, String>(doc.len())
            })();
            if let Some(ui) = ui.upgrade() {
                match result {
                    Ok(count) => {
                        *selected_id.borrow_mut() = None;
                        ui.set_object_count(count as i32);
                        ui.set_selected_object("No object selected".into());
                        ui.set_status_text("Selected object deleted".into());
                        ui.set_history_text("Delete object · committed".into());
                    }
                    Err(error) => ui.set_status_text(format!("Delete failed: {error}").into()),
                }
            }
        });
    }

    {
        let ui = window.as_weak();
        let doc = Rc::clone(&document);
        let history = Rc::clone(&history);
        let selected_id = Rc::clone(&selected);
        window.on_undo_command(move || {
            let result = {
                let mut doc = doc.borrow_mut();
                history.borrow_mut().undo(&mut doc).map(|changed| (changed, doc.len()))
            };
            if let Some(ui) = ui.upgrade() {
                match result {
                    Ok((true, count)) => {
                        *selected_id.borrow_mut() = None;
                        ui.set_object_count(count as i32);
                        ui.set_selected_object("No object selected".into());
                        ui.set_status_text("Undo completed".into());
                        ui.set_history_text("Undo · last command reverted".into());
                    }
                    Ok((false, _)) => ui.set_status_text("Undo stack is empty".into()),
                    Err(error) => ui.set_status_text(format!("Undo failed: {error:?}").into()),
                }
            }
        });
    }

    {
        let ui = window.as_weak();
        let doc = Rc::clone(&document);
        let history = Rc::clone(&history);
        let selected_id = Rc::clone(&selected);
        window.on_redo_command(move || {
            let result = {
                let mut doc = doc.borrow_mut();
                history.borrow_mut().redo(&mut doc).map(|changed| (changed, doc.len()))
            };
            if let Some(ui) = ui.upgrade() {
                match result {
                    Ok((true, count)) => {
                        *selected_id.borrow_mut() = None;
                        ui.set_object_count(count as i32);
                        ui.set_selected_object("No object selected".into());
                        ui.set_status_text("Redo completed".into());
                        ui.set_history_text("Redo · command reapplied".into());
                    }
                    Ok((false, _)) => ui.set_status_text("Redo stack is empty".into()),
                    Err(error) => ui.set_status_text(format!("Redo failed: {error:?}").into()),
                }
            }
        });
    }

    window.run()
}
