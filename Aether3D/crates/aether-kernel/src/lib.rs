//! Exact solid modeling adapter. Enable the `occt` feature and install Open CASCADE to use B-rep operations.\n#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(feature = "occt")]
mod native;

use std::fmt;

/// Supported exact B-rep boolean operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOp { Union, Difference, Intersection }

/// Errors returned by the geometry kernel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KernelError {
    InvalidArgument,
    KernelFailure,
    InvalidTopology,
    IoFailure,
    NativeKernelNotEnabled,
}
impl fmt::Display for KernelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{self:?}") }
}
impl std::error::Error for KernelError {}

/// Kernel capability descriptor, useful for UI feature gating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KernelCapabilities {
    pub exact_brep: bool,
    pub booleans: bool,
    pub bspline_surfaces: bool,
    pub fillets: bool,
    pub step_import_export: bool,
}
/// Returns capabilities compiled into this build.
pub const fn capabilities() -> KernelCapabilities {
    KernelCapabilities {
        exact_brep: cfg!(feature = "occt"),
        booleans: cfg!(feature = "occt"),
        bspline_surfaces: cfg!(feature = "occt"),
        fillets: cfg!(feature = "occt"),
        step_import_export: cfg!(feature = "occt"),
    }
}

/// An owned exact Open CASCADE topological shape.
#[cfg(feature = "occt")]
pub use native::Shape;

#[cfg(feature = "occt")]
pub fn make_box(x: f64, y: f64, z: f64) -> Result<Shape, KernelError> { Shape::make_box(x,y,z) }
#[cfg(feature = "occt")]
pub fn make_cylinder(radius: f64, height: f64) -> Result<Shape, KernelError> { Shape::make_cylinder(radius,height) }
#[cfg(feature = "occt")]
pub fn make_sphere(radius: f64) -> Result<Shape, KernelError> { Shape::make_sphere(radius) }
#[cfg(feature = "occt")]
pub fn make_cone(radius1: f64, radius2: f64, height: f64) -> Result<Shape, KernelError> { Shape::make_cone(radius1,radius2,height) }
#[cfg(feature = "occt")]
pub fn make_torus(major_radius: f64, minor_radius: f64) -> Result<Shape, KernelError> { Shape::make_torus(major_radius,minor_radius) }
