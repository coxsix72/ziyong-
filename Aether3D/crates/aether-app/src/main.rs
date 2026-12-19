//! Aether 3D command-line mesh sample and interchange exporter.

use aether_io::{to_ascii_stl, to_obj};
use aether_mesh::cuboid;
use std::{env, fs, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    match run(env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Aether 3D: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: impl IntoIterator<Item = String>) -> Result<(), String> {
    let mut output: Option<PathBuf> = None;
    let mut format: Option<String> = None;
    let mut dimensions = [2.0_f64; 3];
    let mut args = args.into_iter();

    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--output" | "-o" => {
                output = Some(PathBuf::from(args.next().ok_or("--output requires a file path")?));
            }
            "--format" | "-f" => {
                format = Some(args.next().ok_or("--format requires obj or stl")?.to_ascii_lowercase());
            }
            "--size" => {
                for dimension in &mut dimensions {
                    let value = args.next().ok_or("--size requires width height depth")?;
                    *dimension = value.parse().map_err(|_| format!("invalid dimension: {value}"))?;
                }
            }
            "--help" | "-h" => {
                println!("Aether 3D mesh sample\n\nUsage: aether-app [--format obj|stl] [--output FILE] [--size W H D]\n\nDefaults: centered 2×2×2 cube, OBJ output to ./aether-cube.obj");
                return Ok(());
            }
            unknown => return Err(format!("unknown argument: {unknown} (use --help)")),
        }
    }

    let mesh = cuboid(dimensions[0], dimensions[1], dimensions[2])
        .map_err(|error| format!("cannot create cuboid: {error:?}"))?;
    let format = format.or_else(|| output.as_ref().and_then(|path| path.extension())
        .and_then(|extension| extension.to_str()).map(str::to_ascii_lowercase))
        .unwrap_or_else(|| "obj".to_string());
    let data = match format.as_str() {
        "obj" => to_obj(&mesh).map_err(|error| format!("OBJ export failed: {error:?}"))?,
        "stl" => to_ascii_stl(&mesh, "Aether_Cuboid"),
        _ => return Err(format!("unsupported format '{format}'; choose obj or stl")),
    };
    let path = output.unwrap_or_else(|| PathBuf::from(if format == "stl" { "aether-cube.stl" } else { "aether-cube.obj" }));
    fs::write(&path, data).map_err(|error| format!("cannot write {}: {error}", path.display()))?;

    let bounds = mesh.bounds().map_err(|error| format!("bounds failed: {error:?}"))?;
    let topology = mesh.topology_report();
    println!("Exported: {}", path.display());
    println!("Vertices: {}  Triangles: {}", mesh.vertices().len(), mesh.triangles().len());
    println!("Bounds: min=({:.3}, {:.3}, {:.3}) max=({:.3}, {:.3}, {:.3})",
        bounds.min.x, bounds.min.y, bounds.min.z, bounds.max.x, bounds.max.y, bounds.max.z);
    println!("Topology: {} boundary, {} manifold, {} non-manifold edges",
        topology.boundary_edges, topology.manifold_edges, topology.non_manifold_edges);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_exports_obj_with_default_settings() {
        let mesh = cuboid(2.0, 2.0, 2.0).expect("valid cube");
        let obj = to_obj(&mesh).expect("valid OBJ");
        assert_eq!(mesh.vertices().len(), 8);
        assert_eq!(mesh.triangles().len(), 12);
        assert!(obj.contains("f 1//"));
        let topology = mesh.topology_report();
        assert_eq!(topology.boundary_edges, 0);
        assert_eq!(topology.non_manifold_edges, 0);
    }

    #[test]
    fn rejects_invalid_dimensions_before_export() {
        assert!(cuboid(1.0, f64::INFINITY, 1.0).is_err());
    }
}
