//! Aether 3D command-line mesh sample and interchange exporter.

use aether_io::{to_ascii_stl, to_obj};
use aether_mesh::cuboid;
use std::env;
use std::fs;
use std::path::PathBuf;

fn cube_mesh() -> Result<aether_mesh::TriangleMesh, String> {\n    cuboid(2.0, 2.0, 2.0).map_err(|error| format!("cube primitive failed: {error:?}"))\n}\n
