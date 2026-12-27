//! The strategies, each a pure function from the part and stock to a
//! [`Toolpath`](camcraft_toolpath::path::toolpath::Toolpath), listed apart from
//! what they share; and here, the error one fails with and the tests their
//! parameters must pass.
//!
//! Position in the dependency DAG: depends on `camcraft-toolpath`,
//! `camcraft-job`, `camcraft-sim` and `camcraft-geom`. It cannot see the run
//! that calls it, nor a G-code concept.

// The strategies: finishing.
pub mod flat;
pub mod grain_finish;
pub mod morph;
pub mod morph_curves;
pub mod parallel;
pub mod patterns;
pub mod pencil;
pub mod project;
pub mod ramp;
pub mod scallop;
pub mod spiral_3d;
pub mod waterline;

// Clearing.
pub mod adaptive;
pub mod face;
pub mod planar;
pub mod pocket_clearing;

// Holes; a plain one is drilled by `camcraft_toolpath::path::drilling`.
pub mod round;
pub mod thread;

// What a clearing is judged by.
pub mod score;

// Along what is picked.
pub mod chamfer;
pub mod engrave;
pub mod slot;
pub mod trace;

// What they share: picked curves, writing passes, the fields and ground a
// finish over the part measures, laying a line on the part, the levels they
// cut at, nested regions, a pattern dropped onto the part, slopes, and the
// surface the tool's tip rides.
pub mod curve;
pub(crate) mod emit;
mod field;
pub(crate) mod ground;
pub mod lay;
pub mod levels;
pub mod nesting;
pub mod projected;
pub mod slope;
mod sparse;
pub(crate) mod tool_surface;

use camcraft_geom::contour::Region;
use camcraft_job::must::is_positive;
use camcraft_toolpath::path::drilling::DrillError;
use camcraft_toolpath::path::toolpath::ToolpathError;
use glam::DVec2;
pub use ground::GroundFaults;

/// A strategy that could not produce a path.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum StrategyError {
    /// A parameter was outside its usable range.
    #[error("{name} must be finite and greater than zero, got {value}")]
    BadParameter {
        /// Which parameter.
        name: &'static str,
        /// What it was.
        value: f64,
    },
    /// The region was empty or inverted.
    #[error("region is empty or inverted: {min:?} to {max:?}")]
    EmptyRegion {
        /// Lower corner.
        min: DVec2,
        /// Upper corner.
        max: DVec2,
    },
    /// A move could not be added.
    #[error(transparent)]
    Toolpath(#[from] ToolpathError),
    /// The area is too large for the field a strategy works out over it: its grid
    /// would have to be so coarse it no longer places the passes.
    #[error(
        "the area is too large to finish at this stepover: its grid would need a pitch of \
         {pitch:.3} mm; keep it to a boundary, or take a larger stepover"
    )]
    FieldTooLarge {
        /// The pitch the grid would need.
        pitch: f64,
    },
    /// A polygon operation failed.
    ///
    /// Propagated rather than swallowed: an empty region reads as "nothing to cut",
    /// which is indistinguishable from a correct answer.
    #[error("region operation failed: {0}")]
    Region(String),
    /// Its run was stopped while it worked ([`camcraft_toolpath::control`]).
    #[error(transparent)]
    Stopped(#[from] camcraft_toolpath::control::Stopped),
    /// The surface is not one a 3D spiral can cut ([`spiral_3d`]).
    #[error(transparent)]
    Spiral3d(#[from] spiral_3d::Refusal),
    /// A facing's padding leaves nothing of the stock to face across one of
    /// its axes ([`face::faced_area`]).
    #[error(transparent)]
    NothingToFace(#[from] Box<face::NothingToFace>),
    /// A facing held on two sides nearer than its tool is wide
    /// ([`face::Held`]).
    #[error(transparent)]
    HeldTooNarrow(#[from] Box<face::HeldTooNarrow>),
    /// Something its own work holds to be impossible happened: a fault in
    /// camcraft, said rather than guessed past.
    #[error("a fault in camcraft's own work, which should not happen: {0}")]
    Fault(String),
    /// More of something than the work is bounded to would be needed: said,
    /// rather than cut short (decision 0066).
    #[error(
        "{what}: {count:.0} would be needed, more than the {most} the work is bounded to; \
         a larger step, a smaller area or a coarser tolerance would need fewer"
    )]
    TooMany {
        /// What there would be too many of.
        what: &'static str,
        /// How many would be needed.
        count: f64,
        /// The most there may be.
        most: usize,
    },
}

impl From<camcraft_geom::tool_surface::Mismatch> for StrategyError {
    fn from(e: camcraft_geom::tool_surface::Mismatch) -> Self {
        StrategyError::Fault(e.to_string())
    }
}

impl From<camcraft_geom::contour::RegionError> for StrategyError {
    fn from(e: camcraft_geom::contour::RegionError) -> Self {
        StrategyError::Region(e.to_string())
    }
}

impl From<DrillError> for StrategyError {
    fn from(e: DrillError) -> Self {
        match e {
            DrillError::BadParameter { name, value } => StrategyError::BadParameter { name, value },
            DrillError::Toolpath(e) => StrategyError::Toolpath(e),
        }
    }
}

impl From<camcraft_toolpath::reach::ReachError> for StrategyError {
    fn from(e: camcraft_toolpath::reach::ReachError) -> Self {
        StrategyError::Region(e.to_string())
    }
}

/// `area` with its edge counted in it: grown by `tolerance`, which an area is
/// drawn to, its arcs as chords that far inside them. A pass that runs along
/// the edge, as a ring round a wall at the boundary does, or a first pass on
/// the edge itself, is then in all along, not cut into bits wherever the
/// edge's chords fall either side of it.
pub(crate) fn with_edge(area: &Region, tolerance: f64) -> Region {
    area.offset(tolerance, 0.1 * tolerance)
}

/// `value`, for the parameter called `name`, if it is usable: finite and greater
/// than zero.
pub(crate) fn check(name: &'static str, value: f64) -> Result<(), StrategyError> {
    is_positive(value)
        .then_some(())
        .ok_or(StrategyError::BadParameter { name, value })
}

/// `value` if it is usable as a length that may be nothing: finite and not
/// negative.
pub(crate) fn at_least_zero(name: &'static str, value: f64) -> Result<(), StrategyError> {
    (value.is_finite() && value >= 0.0)
        .then_some(())
        .ok_or(StrategyError::BadParameter { name, value })
}

/// The levels a strategy cuts between, if usable: both finite, `top` above
/// `bottom`.
pub(crate) fn check_levels(top: f64, bottom: f64) -> Result<(), StrategyError> {
    if top <= bottom || !top.is_finite() || !bottom.is_finite() {
        return Err(StrategyError::BadParameter {
            name: "top",
            value: top,
        });
    }
    Ok(())
}

/// What is left of `region` offset in as far as leaves anything of it, between
/// `inner` and `outer`, and how far in that is: found by halving, until the two
/// are closer than `within`. `None` if every offset tried leaves nothing.
pub(crate) fn innermost(
    region: &Region,
    (mut inner, mut outer): (f64, f64),
    arc: f64,
    within: f64,
) -> Option<(Region, f64)> {
    let mut best = None;
    for _ in 0..24 {
        let mid = (inner + outer) * 0.5;
        let shrunk = region.offset(-mid, arc);
        if shrunk.is_empty() {
            outer = mid;
        } else {
            inner = mid;
            best = Some((shrunk, mid));
        }
        if outer - inner < within {
            break;
        }
    }
    best
}
