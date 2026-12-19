//! Aether 3D command-line mesh sample and interchange exporter.

use aether_geometry::Vec3;
use aether_io::{to_ascii_stl, to_obj};
use aether_mesh::TriangleMesh;
use std::env;
use std::fs;
use std::path::PathBuf;

fn cube_mesh() -> Result<TriangleMesh, String> {
    let vertices = vec![
        Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, -1.0, -1.0),
        Vec3::new(1.0, 1.0, -1.0), Vec3::new(-1.0, 1.0, -1.0),
        Vec3::new(-1.0, -1.0, 1.0), Vec3::new(1.0, -1.0, 1.0),
        Vec3::new(1.0, 1.0, 1.0), Vec3::new(-1.0, 1.0, 1.0),
    ];
    let triangles = vec![
        [0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7],
        [0, 1, 5], [0, 5, 4], [3, 7, 6], [3, 6, 2],
        [0, 4, 7], [0, 7, 3], [1, 2, 6], [1, 6, 5],
    ];
    TriangleMesh::new(vertices, triangles).map_err(|error| format!("cube mesh validation failed: {error:?}"))
}

fn run() -> Result<(), String> {
    let mut output = PathBuf::from("aether-sample.obj");
    let mut format = String::from("obj");
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--output" | "-o" => output = PathBuf::from(args.next().ok_or("--output requires a file path")?),
            "--format" | "-f" => format = args.next().ok_or("--format requires obj or stl")?,
            "--help" | "-h" => {
                println!("Aether 3D Studio\n\nUsage: aether-app [--format obj|stl] [--output FILE]\n\nExports a validated 2x2x2 sample cube.");
                return Ok(());
            }
            unknown => return Err(format!("unknown argument: {unknown} (use --help)")),
        }
    }

    let mesh = cube_mesh()?;
    let bounds = mesh.bounds().map_err(|error| format!("bounds error: {error:?}"))?;
    let report = mesh.topology_report();
    let contents = match format.as_str() {
        "obj" => to_obj(&mesh).map_err(|error| format!("OBJ export error: {error:?}"))?,
        "stl" => to_ascii_stl(&mesh, "Aether_Sample_Cube"),
        other => return Err(format!("unsupported format '{other}'; choose obj or stl")),
    };
    fs::write(&output, contents).map_err(|error| format!("cannot write {}: {error}", output.display()))?;
    println!("Aether 3D Studio — sample export complete");
    println!("File: {}", output.display());
    println!("Format: {format}");
    println!("Vertices: {} | Triangles: {}", mesh.vertices().len(), mesh.triangles().len());
    println!("Bounds: [{:.2}, {:.2}, {:.2}] → [{:.2}, {:.2}, {:.2}]",
        bounds.min.x, bounds.min.y, bounds.min.z, bounds.max.x, bounds.max.y, bounds.max.z);
    println!("Topology: {} boundary edges, {} manifold edges, {} non-manifold edges",
        report.boundary_edges, report.manifold_edges, report.non_manifold_edges);
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(2);
    }
}
