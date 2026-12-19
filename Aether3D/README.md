# Aether 3D Studio

A cross-platform professional 3D/CAD application foundation, developed in Rust.

## Product targets

- Desktop: Windows, macOS, Linux
- Mobile: Android and iOS
- Interaction: mouse/keyboard, touch, stylus, adaptive portrait and landscape layouts
- Core: deterministic document model, geometry kernel, renderer abstraction, import/export pipeline, undo/redo, crash-safe persistence

## Architecture

The project is intentionally isolated under `Aether3D/`; the existing application at the repository root is not modified.

- `crates/aether-core`: application-domain primitives and stable identifiers.
- `crates/aether-geometry`: foundational geometric types and validated bounds.
- Planned next crates: document/history, renderer (wgpu), interaction/UI shell, CAD/B-rep kernel adapter, file formats, simulation.

## Engineering rules

1. No UI control is considered implemented until it has a working command path and tests.
2. Geometry operations must define tolerance, degeneracy, and error behavior.
3. File formats must be round-trip tested where the format permits it.
4. Platform-specific code stays behind narrow interfaces.
5. Keep the existing `main` branch and root application untouched until a reviewed integration is explicitly prepared.

## Current milestone

**Milestone 0 — workspace foundation.** This is a scaffold, not a finished 3D application. Rendering, modeling operations, UI, and platform packaging are not yet implemented.
