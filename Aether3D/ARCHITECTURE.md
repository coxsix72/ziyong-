# Aether 3D Studio — Architecture Decision Record

## Product architecture

The application is a native cross-platform engineering product. It is not a web page wrapped in a mobile shell.

| Concern | Primary technology | Reason |
|---|---|---|
| Domain, orchestration, document model | Rust | Memory safety, predictable concurrency, shared desktop/mobile core |
| Exact CAD geometry | C++ Open CASCADE Technology (OCCT) | Mature B-rep, NURBS, topology, booleans and engineering exchange |
| Viewport and GPU rendering | Rust + wgpu | Modern explicit GPU abstraction across desktop and mobile |
| Application UI | Slint with Rust | Native compiled UI, Rust integration and mobile/desktop targets |
| Platform integration | Swift/Objective-C++ and Kotlin/JNI only where needed | Native lifecycle, file pickers, permissions, packaging |
| Mesh processing | Rust first; specialized native libraries behind adapters | Keep common operations portable and testable |

## Layering and dependency direction

1. UI sends typed intents to the application layer; it never edits geometry buffers directly.
2. Application services issue document commands and transactions.
3. The document owns stable IDs, hierarchy, units, metadata and undo/redo.
4. Geometry interfaces isolate exact B-rep operations from polygon mesh operations.
5. OCCT is behind a narrow C ABI. Rust owns lifecycle and translates status codes into typed errors.
6. The renderer consumes immutable scene snapshots and emits picking results as IDs.
7. Import/export adapters operate on validated document transactions; failed imports never partially mutate an open document.

## Engineering contracts

- CAD coordinates use a declared document unit and a right-handed world coordinate system.
- Exact geometry uses kernel tolerances; tolerances are never silently mixed with display precision.
- Meshes and B-rep solids are distinct domain types. A tessellated preview is not represented as an exact solid.
- Long operations run off the UI thread, report progress and support cancellation where the underlying kernel permits it.
- Undo/redo is transactional. Failed commands do not enter history.
- Project persistence uses schema versions, atomic replacement and recovery checkpoints.
- Renderer resources are disposable caches; the document remains authoritative.
- Platform code stays at the application boundary.

## Product capability tracks

- Modeling: sketch constraints, parametric feature graph, extrusion, revolution, sweep, loft, fillet, chamfer, patterns, mirror and boolean operations.
- Mesh: vertex/edge/face editing, normals, subdivision, remeshing and sculpting.
- Assembly: component instances, constraints, hierarchy, exploded views and BOM.
- Drawings: orthographic views, sections, dimensions, annotations and sheet layouts.
- Visualization: PBR materials, HDR environment, lights, cameras and animation timeline.
- Engineering: measurement, mass properties, interference checks and extensible simulation adapters.
- Data: native project, STEP/IGES, STL, OBJ, PLY and glTF/GLB adapters.

A capability is not marked complete until its command path, error handling, persistence behavior and automated tests exist.

## Build strategy

- Rust workspace is built and tested with stable Rust.
- The OCCT bridge is a separate CMake target and requires a compatible OCCT SDK.
- CI must build Rust crates, build the bridge on supported runners, run unit/integration tests, and perform platform packaging checks.
- iOS signing and Android release signing require platform credentials; unsigned development builds can be validated separately.

## Current implementation status

The repository currently contains the initial Rust domain, geometry, document/history and triangle-mesh foundations, plus the OCCT bridge contract below. The bridge source is a starting integration layer and has not been compiled against an installed OCCT SDK in this environment. Rendering, full UI, complete feature modeling, exchange formats and mobile packaging remain in active development.
