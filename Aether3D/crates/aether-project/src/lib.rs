//! Versioned, validated native Aether 3D project persistence.
use aether_core::ObjectId;
use aether_document::SceneDocument;
use aether_mesh::TriangleMesh;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Current native project schema version.
pub const PROJECT_SCHEMA_VERSION: u32 = 1;

/// A complete editable project document and its mesh payloads.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectFile {
    schema_version: u32,
    document: SceneDocument,
    meshes: Vec<MeshEntry>,
}

/// One mesh associated with a scene object.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshEntry {
    /// Owning scene object identifier.
    pub object_id: ObjectId,
    /// Validated triangle mesh data.
    pub mesh: TriangleMesh,
}

/// Errors returned by project encoding and decoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectError {
    /// JSON serialization or parsing failed.
    Json(String),
    /// The file uses an unsupported schema version.
    UnsupportedVersion(u32),
    /// A scene object failed structural validation.
    InvalidObject(ObjectId),
    /// A mesh identifier occurs more than once.
    DuplicateMesh(ObjectId),
    /// A mesh refers to an object that does not exist.
    OrphanMesh(ObjectId),
    /// Stored mesh geometry failed validation.
    InvalidMesh(ObjectId),
}

impl ProjectFile {
    /// Builds a project from a scene document and its mesh table.
    pub fn new(document: SceneDocument, meshes: BTreeMap<ObjectId, TriangleMesh>) -> Result<Self, ProjectError> {
        let file = Self { schema_version: PROJECT_SCHEMA_VERSION, document,
            meshes: meshes.into_iter().map(|(object_id, mesh)| MeshEntry { object_id, mesh }).collect() };
        file.validate()?;
        Ok(file)
    }

    /// Returns the scene document.
    pub fn document(&self) -> &SceneDocument { &self.document }

    /// Iterates mesh records.
    pub fn meshes(&self) -> impl Iterator<Item = &MeshEntry> { self.meshes.iter() }

    /// Encodes a validated project as pretty-printed UTF-8 JSON.
    pub fn encode(&self) -> Result<Vec<u8>, ProjectError> {
        self.validate()?;
        serde_json::to_vec_pretty(self).map_err(|error| ProjectError::Json(error.to_string()))
    }

    /// Decodes and validates a project from UTF-8 JSON bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, ProjectError> {
        let file: Self = serde_json::from_slice(bytes).map_err(|error| ProjectError::Json(error.to_string()))?;
        file.validate()?;
        Ok(file)
    }

    /// Reconstructs the mesh lookup table after validation.
    pub fn into_parts(self) -> (SceneDocument, BTreeMap<ObjectId, TriangleMesh>) {
        let meshes = self.meshes.into_iter().map(|entry| (entry.object_id, entry.mesh)).collect();
        (self.document, meshes)
    }

    fn validate(&self) -> Result<(), ProjectError> {
        if self.schema_version != PROJECT_SCHEMA_VERSION {
            return Err(ProjectError::UnsupportedVersion(self.schema_version));
        }
        for object in self.document.objects() {
            if object.name.trim().is_empty() || object.transform.validate().is_err() {
                return Err(ProjectError::InvalidObject(object.id));
            }
            if let Some(parent) = object.parent {
                if self.document.get(parent).is_none() { return Err(ProjectError::InvalidObject(object.id)); }
            }
        }
        let mut seen = BTreeMap::new();
        for entry in &self.meshes {
            if self.document.get(entry.object_id).is_none() { return Err(ProjectError::OrphanMesh(entry.object_id)); }
            if seen.insert(entry.object_id, ()).is_some() { return Err(ProjectError::DuplicateMesh(entry.object_id)); }
            if TriangleMesh::new(entry.mesh.vertices().to_vec(), entry.mesh.triangles().to_vec()).is_err() {
                return Err(ProjectError::InvalidMesh(entry.object_id));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_document::{ObjectKind, SceneObject, Transform};
    use aether_geometry::Vec3;
    use aether_mesh::cuboid;

    #[test]
    fn project_round_trip_preserves_scene_and_mesh() {
        let mut document = SceneDocument::new();
        let id = document.allocate_id().expect("id");
        document.insert(SceneObject { id, name: "Cube".into(), kind: ObjectKind::Solid,
            transform: Transform::default(), parent: None, visible: true, locked: false }).expect("insert");
        let file = ProjectFile::new(document, BTreeMap::from([(id, cuboid(2.0,3.0,4.0).expect("cube"))])).expect("project");
        let decoded = ProjectFile::decode(&file.encode().expect("encode")).expect("decode");
        let (doc, meshes) = decoded.into_parts();
        assert_eq!(doc.len(), 1);
        assert_eq!(meshes[&id].bounds().expect("bounds").dimensions(), Vec3::new(2.0,3.0,4.0));
    }

    #[test]
    fn project_rejects_malformed_json() {
        assert!(matches!(ProjectFile::decode(b"{bad"), Err(ProjectError::Json(_))));
    }
}
