# Aether 3D Studio

A cross-platform 3D/CAD application foundation using Rust, C++/Open CASCADE, wgpu and Slint.

## Product targets

- Desktop: Windows, macOS, Linux
- Mobile: Android and iOS
- Interaction: mouse/keyboard, touch, stylus, adaptive portrait and landscape layouts
- Core: deterministic scene documents, geometry and mesh kernels, renderer abstraction, import/export pipeline, undo/redo, crash-safe persistence

## Workspace crates

- `crates/aether-core`: stable object identifiers and shared domain primitives.
- `crates/aether-geometry`: finite 3D vectors and validated axis-aligned bounds.
- `crates/aether-document`: scene objects, hierarchy validation, transform validation, reversible commands and undo/redo.
- `crates/aether-mesh`: indexed triangle meshes, primitive cuboids, validation, face normals, bounds and edge-topology diagnostics.
- `crates/aether-parametric`: parametric feature graph and dependency validation.
- `crates/aether-io`: Wavefront OBJ and ASCII STL mesh exporters.
- `crates/aether-app`: command-line sample exporter; accepts format, output path and cuboid dimensions.
- `desktop/`: separate native Slint desktop shell connected to the scene document and command history.
- `native/occt`: C++ Open CASCADE bridge prototype for exact-solid primitives, boolean operations, volume query and STEP export.

## Build and run the sample exporter

From this directory:

```sh
cargo run -p aether-app -- --help
cargo run -p aether-app -- --format obj --output cube.obj --size 20 30 40
cargo run -p aether-app -- --format stl --output cube.stl
```

## Desktop shell

The separate `desktop/` crate contains the Slint native UI shell. Its Add Cube, Delete, Undo and Redo controls are connected to the Rust document/history layer. It is intentionally a separate Cargo workspace because it has platform UI dependencies. Its central viewport is currently a placeholder; it is not yet a GPU renderer.

## Planned architecture

- `aether-render`: GPU abstraction and real-time viewport, targeted at wgpu.
- Native OCCT FFI: exact B-rep operations and STEP import/export integration.
- Adaptive UI: desktop panels and touch-first mobile layouts.
- `aether-simulation`: physics and engineering simulation adapters.

## Automated validation

GitHub Actions workflow: `.github/workflows/aether3d.yml`. It runs formatting, workspace compilation, tests and Clippy on Linux, Windows and macOS, plus Rust library target checks for Android ARM64 and iOS ARM64. The `Aether3D-source` artifact is a source bundle, not an installable application.

## Current verified scope

The workspace includes a runnable command-line sample exporter, validated cuboid primitives, OBJ/STL interchange functions, a parametric feature graph, and a native Slint desktop shell with document-backed scene commands. The central viewport is still a placeholder, OCCT is not yet connected to Rust, and installable APK/IPA/desktop packages have not yet been produced. CI results must be checked for each commit before describing that commit as passing.
