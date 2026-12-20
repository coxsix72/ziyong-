//! Document, scene graph, and command history foundation.

use serde::{Deserialize, Serialize};

use aether_core::{ObjectId, Translation3};
use std::collections::BTreeMap;

/// Persistent object category in a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectKind {
    /// Generic polygon mesh.
    Mesh,
    /// Parametric solid.
    Solid,
    /// Camera object.
    Camera,
    /// Light object.
    Light,
    /// Construction helper such as a datum plane or axis.
    Helper,
}

/// Editable object transform in local coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    /// Local translation.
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

impl Transform {
    /// Checks all transform components for finite values and non-zero scale.
    pub fn validate(self) -> Result<(), DocumentError> {
        let values = [
            self.translation.x, self.translation.y, self.translation.z,
            self.rotation.x, self.rotation.y, self.rotation.z,
            self.scale.x, self.scale.y, self.scale.z,
        ];
        if values.iter().any(|value| !value.is_finite()) {
            return Err(DocumentError::NonFiniteTransform);
        }
        if self.scale.x == 0.0 || self.scale.y == 0.0 || self.scale.z == 0.0 {
            return Err(DocumentError::ZeroScale);
        }
        Ok(())
    }
}

/// One object in the scene graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneObject {
    /// Stable document identifier.
    pub id: ObjectId,
    /// User-visible object name.
    pub name: String,
    /// Object category.
    pub kind: ObjectKind,
    /// Local transform.
    pub transform: Transform,
    /// Parent object, or none for a root object.
    pub parent: Option<ObjectId>,
    /// Visibility flag.
    pub visible: bool,
    /// Prevents accidental selection/editing in the UI.
    pub locked: bool,
}

/// Errors produced by document operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentError {
    /// An object with this identifier already exists.
    DuplicateId(ObjectId),
    /// No object exists with this identifier.
    MissingObject(ObjectId),
    /// A referenced parent does not exist.
    MissingParent(ObjectId),
    /// Reparenting would introduce a hierarchy cycle.
    HierarchyCycle,
    /// Object names cannot be empty.
    EmptyName,
    /// Transform contains NaN or infinity.
    NonFiniteTransform,
    /// A transform scale component cannot be zero.
    ZeroScale,
    /// The next generated identifier is exhausted.
    IdExhausted,
    /// An object with children cannot be removed.
    HasChildren(ObjectId),
}

/// A scene document with deterministic object ordering and stable identifiers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneDocument {
    objects: BTreeMap<ObjectId, SceneObject>,
    next_id: u64,
}

impl Default for SceneDocument {
    fn default() -> Self { Self::new() }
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
    pub fn objects(&self) -> impl Iterator<Item = &SceneObject> { self.objects.values() }

    /// Iterates root-level objects in stable identifier order.
    pub fn roots(&self) -> impl Iterator<Item = &SceneObject> {
        self.objects.values().filter(|object| object.parent.is_none())
    }

    /// Gets an object by stable identifier.
    pub fn get(&self, id: ObjectId) -> Option<&SceneObject> { self.objects.get(&id) }

    /// Allocates the next stable object identifier.
    pub fn allocate_id(&mut self) -> Result<ObjectId, DocumentError> {
        let id = ObjectId::new(self.next_id).ok_or(DocumentError::IdExhausted)?;
        self.next_id = self.next_id.checked_add(1).ok_or(DocumentError::IdExhausted)?;
        Ok(id)
    }

    /// Inserts an object after validating its identity, name, transform and parent.
    pub fn insert(&mut self, object: SceneObject) -> Result<(), DocumentError> {
        if object.name.trim().is_empty() { return Err(DocumentError::EmptyName); }
        object.transform.validate()?;
        if self.objects.contains_key(&object.id) {
            return Err(DocumentError::DuplicateId(object.id));
        }
        if let Some(parent) = object.parent {
            if !self.objects.contains_key(&parent) {
                return Err(DocumentError::MissingParent(parent));
            }
        }
        self.next_id = self.next_id.max(object.id.get().saturating_add(1));
        self.objects.insert(object.id, object);
        Ok(())
    }

    /// Changes an object's parent while preventing cycles.
    pub fn set_parent(&mut self, id: ObjectId, parent: Option<ObjectId>) -> Result<(), DocumentError> {
        if !self.objects.contains_key(&id) { return Err(DocumentError::MissingObject(id)); }
        if let Some(parent_id) = parent {
            if !self.objects.contains_key(&parent_id) {
                return Err(DocumentError::MissingParent(parent_id));
            }
            if parent_id == id || self.is_descendant(parent_id, id) {
                return Err(DocumentError::HierarchyCycle);
            }
        }
        self.objects.get_mut(&id).ok_or(DocumentError::MissingObject(id))?.parent = parent;
        Ok(())
    }

    /// Returns true when candidate is a descendant of ancestor.
    fn is_descendant(&self, candidate: ObjectId, ancestor: ObjectId) -> bool {
        let mut cursor = self.objects.get(&candidate).and_then(|object| object.parent);
        while let Some(id) = cursor {
            if id == ancestor { return true; }
            cursor = self.objects.get(&id).and_then(|object| object.parent);
        }
        false
    }

    /// Removes a leaf object and returns it.
    pub fn remove(&mut self, id: ObjectId) -> Result<SceneObject, DocumentError> {
        if !self.objects.contains_key(&id) { return Err(DocumentError::MissingObject(id)); }
        if self.objects.values().any(|object| object.parent == Some(id)) {
            return Err(DocumentError::HasChildren(id));
        }
        self.objects.remove(&id).ok_or(DocumentError::MissingObject(id))
    }

    /// Updates an object's transform after validation.
    pub fn set_transform(&mut self, id: ObjectId, transform: Transform) -> Result<(), DocumentError> {
        transform.validate()?;
        let object = self.objects.get_mut(&id).ok_or(DocumentError::MissingObject(id))?;
        object.transform = transform;
        Ok(())
    }
}

/// Reversible scene operation.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Add a complete object.
    AddObject(SceneObject),
    /// Remove an existing leaf object.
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
            Self::SetTransform { id, after, .. } => document.set_transform(*id, *after),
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
            Self::SetTransform { id, before, .. } => document.set_transform(*id, *before),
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

    fn sample(id: u64, name: &str, parent: Option<ObjectId>) -> SceneObject {
        SceneObject {
            id: ObjectId::new(id).expect("non-zero id"),
            name: name.into(),
            kind: ObjectKind::Mesh,
            transform: Transform::default(),
            parent,
            visible: true,
            locked: false,
        }
    }

    #[test]
    fn default_document_allocates_ids_from_one() {
        let mut document = SceneDocument::default();
        assert_eq!(document.allocate_id().expect("first id").get(), 1);
    }

    #[test]
    fn add_undo_redo_round_trip() {
        let mut doc = SceneDocument::new();
        let mut history = History::new();
        let object = sample(1, "Cube", None);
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
        let result = history.execute(&mut doc, Command::AddObject(sample(1, "  ", None)));
        assert_eq!(result, Err(DocumentError::EmptyName));
        assert!(!history.can_undo());
        assert!(doc.is_empty());
    }

    #[test]
    fn new_command_clears_redo_branch() {
        let mut doc = SceneDocument::new();
        let mut history = History::new();
        history.execute(&mut doc, Command::AddObject(sample(1, "A", None))).expect("add A");
        history.undo(&mut doc).expect("undo A");
        history.execute(&mut doc, Command::AddObject(sample(2, "B", None))).expect("add B");
        assert!(!history.can_redo());
    }

    #[test]
    fn hierarchy_rejects_cycles_and_parent_deletion() {
        let mut doc = SceneDocument::new();
        let root = sample(1, "Assembly", None);
        let child = sample(2, "Part", Some(root.id));
        doc.insert(root.clone()).expect("insert root");
        doc.insert(child.clone()).expect("insert child");
        assert_eq!(doc.remove(root.id), Err(DocumentError::HasChildren(root.id)));
        assert_eq!(doc.set_parent(root.id, Some(child.id)), Err(DocumentError::HierarchyCycle));
        assert_eq!(doc.roots().count(), 1);
    }

    #[test]
    fn transforms_reject_non_finite_and_zero_scale() {
        let mut doc = SceneDocument::new();
        let object = sample(1, "Part", None);
        let id = object.id;
        doc.insert(object).expect("insert");
        let mut invalid = Transform::default();
        invalid.scale.x = 0.0;
        assert_eq!(doc.set_transform(id, invalid), Err(DocumentError::ZeroScale));
    }
}
