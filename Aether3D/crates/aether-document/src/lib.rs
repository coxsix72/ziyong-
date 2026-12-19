//! Document, scene graph, and command history foundation.

use aether_core::{ObjectId, Translation3};
use std::collections::BTreeMap;

/// Persistent object category in a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    /// Generic mesh object.
    Mesh,
    /// Parametric solid or feature placeholder.
    Solid,
    /// Camera object.
    Camera,
    /// Light object.
    Light,
}

/// A scene object's editable transform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    /// World-space translation.
    pub translation: Translation3,
    /// Euler rotation in radians.
    pub rotation: Translation3,
    /// Per-axis scale.
    pub scale: Translation3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            translation: Translation3::ZERO,
            rotation: Translation3::ZERO,
            scale: Translation3 { x: 1.0, y: 1.0, z: 1.0 },
        }
    }
}

/// One object in the document scene.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneObject {
    /// Stable document identifier.
    pub id: ObjectId,
    /// User-visible object name.
    pub name: String,
    /// Object category.
    pub kind: ObjectKind,
    /// Object transform.
    pub transform: Transform,
    /// Visibility flag.
    pub visible: bool,
}

/// Errors produced by document operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentError {
    /// An object with this identifier already exists.
    DuplicateId(ObjectId),
    /// No object exists with this identifier.
    MissingObject(ObjectId),
    /// Object names cannot be empty.
    EmptyName,
    /// The next generated identifier would overflow.
    IdExhausted,
}

/// A scene document with deterministic object ordering.
#[derive(Debug, Clone, Default)]
pub struct SceneDocument {
    objects: BTreeMap<ObjectId, SceneObject>,
    next_id: u64,
}

impl SceneDocument {
    /// Creates an empty document.
    pub fn new() -> Self {
        Self { objects: BTreeMap::new(), next_id: 1 }
    }

    /// Returns the number of scene objects.
    pub fn len(&self) -> usize { self.objects.len() }

    /// Returns true when the scene has no objects.
    pub fn is_empty(&self) -> bool { self.objects.is_empty() }

    /// Iterates objects in stable identifier order.
    pub fn objects(&self) -> impl Iterator<Item = &SceneObject> {
        self.objects.values()
    }

    /// Gets an object by stable identifier.
    pub fn get(&self, id: ObjectId) -> Option<&SceneObject> {
        self.objects.get(&id)
    }

    /// Inserts an object, rejecting duplicate identifiers and empty names.
    pub fn insert(&mut self, object: SceneObject) -> Result<(), DocumentError> {
        if object.name.trim().is_empty() { return Err(DocumentError::EmptyName); }
        if self.objects.contains_key(&object.id) {
            return Err(DocumentError::DuplicateId(object.id));
        }
        self.next_id = self.next_id.max(object.id.get().saturating_add(1));
        self.objects.insert(object.id, object);
        Ok(())
    }

    /// Removes and returns an object.
    pub fn remove(&mut self, id: ObjectId) -> Result<SceneObject, DocumentError> {
        self.objects.remove(&id).ok_or(DocumentError::MissingObject(id))
    }

    /// Allocates the next stable object identifier.
    pub fn allocate_id(&mut self) -> Result<ObjectId, DocumentError> {
        let id = ObjectId::new(self.next_id).ok_or(DocumentError::IdExhausted)?;
        self.next_id = self.next_id.checked_add(1).ok_or(DocumentError::IdExhausted)?;
        Ok(id)
    }
}

/// Reversible scene operation.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Add a complete object.
    AddObject(SceneObject),
    /// Remove an existing object.
    DeleteObject(SceneObject),
    /// Change an object's name.
    Rename { id: ObjectId, before: String, after: String },
    /// Change an object's transform.
    SetTransform { id: ObjectId, before: Transform, after: Transform },
}

impl Command {
    /// Applies the command to a document.
    pub fn apply(&self, document: &mut SceneDocument) -> Result<(), DocumentError> {
        match self {
            Self::AddObject(object) => document.insert(object.clone()),
            Self::DeleteObject(object) => {
                let removed = document.remove(object.id)?;
                if removed != *object {
                    document.insert(removed)?;
                    return Err(DocumentError::MissingObject(object.id));
                }
                Ok(())
            }
            Self::Rename { id, after, .. } => {
                if after.trim().is_empty() { return Err(DocumentError::EmptyName); }
                let object = document.objects.get_mut(id).ok_or(DocumentError::MissingObject(*id))?;
                object.name.clone_from(after);
                Ok(())
            }
            Self::SetTransform { id, after, .. } => {
                let object = document.objects.get_mut(id).ok_or(DocumentError::MissingObject(*id))?;
                object.transform = *after;
                Ok(())
            }
        }
    }

    /// Reverts the command.
    pub fn revert(&self, document: &mut SceneDocument) -> Result<(), DocumentError> {
        match self {
            Self::AddObject(object) => {
                let removed = document.remove(object.id)?;
                if removed != *object {
                    document.insert(removed)?;
                    return Err(DocumentError::MissingObject(object.id));
                }
                Ok(())
            }
            Self::DeleteObject(object) => document.insert(object.clone()),
            Self::Rename { id, before, .. } => {
                let object = document.objects.get_mut(id).ok_or(DocumentError::MissingObject(*id))?;
                object.name.clone_from(before);
                Ok(())
            }
            Self::SetTransform { id, before, .. } => {
                let object = document.objects.get_mut(id).ok_or(DocumentError::MissingObject(*id))?;
                object.transform = *before;
                Ok(())
            }
        }
    }
}

/// Linear undo/redo history. A new command clears the redo branch.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Command>,
    redo: Vec<Command>,
}

impl History {
    /// Creates an empty history.
    pub fn new() -> Self { Self::default() }

    /// Executes and records a command only if it succeeds.
    pub fn execute(&mut self, document: &mut SceneDocument, command: Command) -> Result<(), DocumentError> {
        command.apply(document)?;
        self.undo.push(command);
        self.redo.clear();
        Ok(())
    }

    /// Reverts the most recent command.
    pub fn undo(&mut self, document: &mut SceneDocument) -> Result<bool, DocumentError> {
        let Some(command) = self.undo.last().cloned() else { return Ok(false); };
        command.revert(document)?;
        self.undo.pop();
        self.redo.push(command);
        Ok(true)
    }

    /// Reapplies the most recently undone command.
    pub fn redo(&mut self, document: &mut SceneDocument) -> Result<bool, DocumentError> {
        let Some(command) = self.redo.last().cloned() else { return Ok(false); };
        command.apply(document)?;
        self.redo.pop();
        self.undo.push(command);
        Ok(true)
    }

    /// Returns whether undo is available.
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }

    /// Returns whether redo is available.
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: u64, name: &str) -> SceneObject {
        SceneObject {
            id: ObjectId::new(id).expect("non-zero id"),
            name: name.into(),
            kind: ObjectKind::Mesh,
            transform: Transform::default(),
            visible: true,
        }
    }

    #[test]
    fn add_undo_redo_round_trip() {
        let mut doc = SceneDocument::new();
        let mut history = History::new();
        let object = sample(1, "Cube");
        history.execute(&mut doc, Command::AddObject(object.clone())).expect("add");
        assert_eq!(doc.len(), 1);
        assert!(history.undo(&mut doc).expect("undo"));
        assert!(doc.is_empty());
        assert!(history.redo(&mut doc).expect("redo"));
        assert_eq!(doc.get(object.id), Some(&object));
    }

    #[test]
    fn failed_command_does_not_enter_history() {
        let mut doc = SceneDocument::new();
        let mut history = History::new();
        let result = history.execute(&mut doc, Command::AddObject(sample(1, "  ")));
        assert_eq!(result, Err(DocumentError::EmptyName));
        assert!(!history.can_undo());
        assert!(doc.is_empty());
    }

    #[test]
    fn new_command_clears_redo_branch() {
        let mut doc = SceneDocument::new();
        let mut history = History::new();
        history.execute(&mut doc, Command::AddObject(sample(1, "A"))).expect("add A");
        history.undo(&mut doc).expect("undo A");
        history.execute(&mut doc, Command::AddObject(sample(2, "B"))).expect("add B");
        assert!(!history.can_redo());
    }

    #[test]
    fn rename_and_transform_are_reversible() {
        let mut doc = SceneDocument::new();
        let mut history = History::new();
        let object = sample(1, "Part");
        let id = object.id;
        history.execute(&mut doc, Command::AddObject(object)).expect("add");
        history.execute(&mut doc, Command::Rename {
            id, before: "Part".into(), after: "Housing".into(),
        }).expect("rename");
        assert_eq!(doc.get(id).expect("object").name, "Housing");
        history.undo(&mut doc).expect("undo rename");
        assert_eq!(doc.get(id).expect("object").name, "Part");
    }
}
