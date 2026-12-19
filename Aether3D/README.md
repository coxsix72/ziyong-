# Aether 3D Studio

A cross-platform professional 3D/CAD application foundation using Rust, C++/Open CASCADE, wgpu and Slint.

## Product targets

- Desktop: Windows, macOS, Linux
- Mobile: Android and iOS
- Interaction: mouse/keyboard, touch, stylus, adaptive portrait and landscape layouts
- Core: deterministic scene documents, geometry and mesh kernels, renderer abstraction, import/export pipeline, undo/redo, crash-safe persistence

## Workspace crates

- `crates/aether-core`: stable object identifiers and shared domain primitives.
- `crates/aether-geometry`: finite 3D vectors and validated axis-aligned bounds.
- `crates/aether-document`: scene objects, hierarchy validation, transform validation, reversible commands and undo/redo.
- `crates/aether-mesh`: indexed triangle meshes, index/degeneracy validation, face normals, bounds and edge-topology diagnostics.
- `crates/aether-io`: Wavefront OBJ and ASCII STL mesh exporters, with export-format tests.
- `crates/aether-app`: runnable command-line sample application that validates and exports a 2×2×2 cube to OBJ or STL and reports mesh bounds/topology.
- `desktop/`: native Slint desktop application shell connected to the scene document and command history; Add Cube, Delete, Undo and Redo controls execute real document commands.\n- `native/occt`: C++ Open CASCADE bridge contract and initial exact-solid primitives, boolean operations, volume query and STEP export.\n- `ARCHITECTURE.md`: product layering, technology choices, engineering contracts and verification strategy.

## Planned architecture

- `aether-render`: GPU abstraction and real-time viewport, targeted at wgpu.
- `aether-ui`: native Rust workspace, adaptive panels and command-driven interaction.
- `aether-cad`: parametric feature graph and boundary-representation kernel integration.
- `aether-io`: native project persistence and industry interchange formats.
- `aether-simulation`: physics and engineering simulation adapters.

## Engineering rules

1. No UI control is implemented until it has a working command path and tests.
2. Geometry operations must define tolerances, degeneracy and error behavior.
3. File formats must be round-trip tested where the format permits it.
4. Platform-specific code stays behind narrow interfaces.
5. The original repository root application and `main` branch remain untouched.

## Automated build pipeline\n\nGitHub Actions workflow: `.github/workflows/aether3d.yml`. It runs formatting, workspace compilation, tests and Clippy on Linux, Windows and macOS, plus Rust library target checks for Android ARM64 and iOS ARM64. The uploaded `Aether3D-source` artifact is a source bundle, not an installable app.\n\n## Current status

The Rust workspace now includes a runnable command-line sample exporter, validated cuboid primitives, and tested OBJ/STL interchange functions. A separate native Slint desktop shell is now included under `desktop/`; its scene controls are connected to the Rust document and undo/redo engine. The central viewport is currently a UI placeholder, not a GPU renderer. The latest GitHub Actions run completed successfully across Windows, macOS and Linux; Android ARM64 and iOS ARM64 Rust target checks also passed. This remains an engineering milestone, not a finished interactive 3D application: native viewport, parametric UI, OCCT integration and installable platform packages are still in development.
