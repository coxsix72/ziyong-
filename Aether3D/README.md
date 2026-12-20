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
- `crates/aether-mesh`: validated indexed triangle meshes, cuboid, UV sphere, cylinder, cone and torus primitives, convex sketch extrusion, face normals, bounds, surface-area/volume/centroid analysis and edge-topology diagnostics.
- `crates/aether-render`: perspective depth-buffered triangle rasterizer, shaded mesh instances, ground grid, camera orbit, zoom and fit-all framing.
- `crates/aether-project`: versioned JSON project persistence with structural validation and mesh round-trip tests.
- `crates/aether-parametric`: parametric feature graph and dependency validation.
- `crates/aether-io`: Wavefront OBJ and binary/ASCII STL import, plus OBJ/ASCII STL export.
- `crates/aether-app`: command-line sample exporter; accepts format, output path and cuboid dimensions.
- `desktop/`: native Slint desktop shell with a live shaded 3D viewport, cube/sphere/cylinder/cone/torus creation, sketch extrusion, selectable scene tree, delete, duplicate, undo/redo, camera presets, pointer-drag orbit, ray-based viewport selection, zoom, fit-all framing, mesh analysis, undoable object transforms, world-space OBJ/STL export, OBJ/STL import, and validated native project save/open.
- `native/occt`: C++ Open CASCADE bridge prototype for exact-solid primitives, boolean operations, volume query and STEP export.

## Build and run the sample exporter

From this directory:

```sh
cargo run -p aether-app -- --help
cargo run -p aether-app -- --format obj --output cube.obj --size 20 30 40
cargo run -p aether-app -- --format stl --output cube.stl
```

## Desktop shell

The separate `desktop/` crate contains the Slint native UI. Its central viewport is no longer a placeholder: it displays depth-tested shaded triangle meshes produced by the `aether-render` CPU rasterizer. Cube, sphere, cylinder and cone creation, delete, undo/redo, camera orbit/zoom/presets, and undoable translation/rotation are wired to the scene document. The current renderer is a functional CPU rasterizer, not yet the planned wgpu GPU backend.

## Planned architecture

- `aether-render`: GPU abstraction and real-time viewport, targeted at wgpu; the current implementation is a tested CPU rasterizer.
- Native OCCT FFI: exact B-rep operations and STEP import/export integration.
- Adaptive UI: desktop panels and touch-first mobile layouts.
- `aether-simulation`: physics and engineering simulation adapters.

## Automated validation

GitHub Actions workflow: `.github/workflows/aether3d.yml`. It runs formatting, workspace compilation, tests and Clippy on Linux, Windows and macOS, plus Rust library target checks for Android ARM64 and iOS ARM64. The `Aether3D-source` artifact is a source bundle. The `desktop-binaries` matrix additionally builds optimized native desktop binaries for Linux, Windows and macOS when the UI validation job passes.

## Current verified scope

The workspace includes a runnable command-line sample exporter, validated cuboid/sphere/cylinder/cone/torus meshes, convex polygon extrusion, mesh surface-area/volume/centroid analysis, OBJ/STL import and OBJ/STL export, versioned native project save/open, a parametric feature graph, and a native Slint desktop shell with a live shaded CPU-rendered 3D viewport and document-backed primitive/transform commands. The OCCT C++ bridge is still not connected to Rust; exact B-rep booleans, STEP/IGES import/export, GPU rendering, advanced picking and selection feedback, exact sketch/feature history evaluation, and Android/iOS installable packages remain unimplemented. Desktop binaries are produced by the CI packaging job after successful builds. CI results must be checked for each commit before describing that commit as passing.
