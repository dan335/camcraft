//! Arranging parts on a sheet: where each copy of each part stands, so that
//! all of them that can fit do, none nearer another than the spacing nor the
//! sheet's edge than its border.
//!
//! # A stand
//!
//! A copy is its part as it stands, turned about Z and moved: a [`Stand`].
//! Re-arranging changes stands only, never the part, so a part is worked out
//! once however many copies of it there are.
//!
//! # Packing on a grid
//!
//! [`pack`] lays the parts one at a time on a grid of square cells over the
//! sheet. Each part's outline is grown by half the spacing and by half a
//! cell's diagonal more, and covers every cell whose centre lies inside that:
//! every point within half the spacing of the part is in a cell whose centre
//! is within half a diagonal of it, so the cells cover the part grown by half
//! the spacing. Two parts whose cells are apart are therefore at least the
//! spacing apart, and a part whose cells are all on a grid inset by the
//! border less half the spacing is at least the border inside the sheet.
//! Cells inside a part's hole are free, so a smaller part can stand in it.
//!
//! Each part goes where it uses the least of the sheet's length, then nearest
//! the start along it and across it, then at the earliest turn it may take.
//! Its turns are searched at once; that total order picks among what they
//! find, so the packing is the same on any number of threads. Several orders
//! of the parts are laid, and the best packing kept.
//!
//! The grid errs to the safe side only: parts can stand a little further
//! apart than asked, never nearer. Every packing is then checked exactly, with
//! the outlines themselves ([`verify`]), before it is given back; one that
//! fails is an error, never a packing.
//!
//! # A job's sheets
//!
//! [`arrange`] lays each arranged stock of a job with its parts' bodies as
//! loaded, and gives the one record of where each model on a sheet stands
//! ([`Arrangement`]). The bodies are never placed again for it.

mod grid;
mod pack;
mod sheets;
mod verify;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests;

pub use pack::pack;
pub use sheets::{Arrangement, CopyLaid, Laid, LaidSheet, Outlines, PartLaid, arrange};
pub use verify::verify;

use camcraft_geom::contour::{Region, RegionError, TICK};
use camcraft_geom::turn::Turn;
use camcraft_job::must;
use camcraft_job::stand::{Corner, Direction, Stand};
use camcraft_toolpath::control::Stopped;
use glam::DVec2;

/// How far the clipper's rounding to its tick can move a grown outline's
/// edge from where it would be exactly: half a tick's diagonal for each point
/// it is given, and half for each it makes.
const TICK_ERROR: f64 = std::f64::consts::SQRT_2 * TICK;

/// A sheet and how parts are arranged on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// Its front-left corner, seen from above.
    pub corner: DVec2,
    /// Its size along X and Y.
    pub size: DVec2,
    /// The least distance between two parts.
    pub spacing: f64,
    /// The least distance between a part and the sheet's edge.
    pub border: f64,
    /// The corner packing starts from.
    pub from: Corner,
    /// The axis the sheet is used up along.
    pub along: Direction,
}

/// A part to arrange: which outline it has, and the turns it may take.
///
/// Copies of a part are simply parts naming the same outline; each may take
/// any of its turns, and the earlier turns are preferred where two would do
/// equally well.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Its outline, by its place among the shapes.
    pub shape: usize,
    /// The turns it may take: at least one.
    pub turns: Vec<Turn>,
}

/// What became of one part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// It stands there.
    Placed(Stand),
    /// It does not fit on the sheet, inside its border, at any turn it may
    /// take, even alone.
    TooLarge,
    /// It would fit alone, but there is no room left for it among the others.
    NoRoom,
}

/// Why parts could not be arranged.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ArrangeError {
    /// A size of the sheet is not one there can be.
    #[error("the sheet's {what} must be {must}")]
    Sheet {
        /// Which.
        what: &'static str,
        /// What it must be.
        must: &'static str,
    },
    /// The border takes the whole sheet.
    #[error("the border leaves no room on the sheet")]
    NoRoom,
    /// A part names an outline there is not.
    #[error("part {part} has shape {shape}, and there are {shapes}")]
    NoSuchShape {
        /// The part, by its place.
        part: usize,
        /// The shape it names.
        shape: usize,
        /// How many there are.
        shapes: usize,
    },
    /// A part may take no turn at all.
    #[error("part {part} may take no turn")]
    NoTurns {
        /// The part, by its place.
        part: usize,
    },
    /// An outline encloses nothing.
    #[error("shape {shape} has no area")]
    EmptyShape {
        /// The shape, by its place.
        shape: usize,
    },
    /// A part asks for no copy, or for more than a sheet lays.
    #[error(
        "'{model}' asks for {copies} copies, and a model is from 1 to {} copies",
        camcraft_job::MOST_COPIES
    )]
    Copies {
        /// The model.
        model: String,
        /// How many it asks for.
        copies: u32,
    },
    /// A part's own turns, its grain, are by a step that is not one.
    #[error("the step between the turns of '{0}' must be from 1 to 180 degrees")]
    Grain(String),
    /// A model covers nothing seen from above, so it has no outline to lay.
    #[error("model '{0}' covers nothing seen from above")]
    NoOutline(String),
    /// A polygon operation failed.
    #[error("region operation failed: {0}")]
    Region(String),
    /// The packing failed its exact check. The grid errs to the safe side, so
    /// this is a fault in the packing, never a packing to use.
    #[error("the packing failed its check: {0}")]
    Unverified(Violation),
    /// It was stopped while it worked ([`camcraft_toolpath::control`]).
    #[error(transparent)]
    Stopped(#[from] Stopped),
}

impl From<RegionError> for ArrangeError {
    fn from(e: RegionError) -> Self {
        Self::Region(e.to_string())
    }
}

/// How a packing breaks the sheet's rules, as [`verify`] finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Violation {
    /// Not one outcome for each part.
    #[error("{outcomes} outcomes for {parts} parts")]
    Outcomes {
        /// How many parts.
        parts: usize,
        /// How many outcomes.
        outcomes: usize,
    },
    /// A part stands at a turn it may not take.
    #[error("part {part} stands at a turn it may not take")]
    Turn {
        /// The part, by its place.
        part: usize,
    },
    /// A part is nearer the sheet's edge than the border, or off it.
    #[error("part {part} is nearer the sheet's edge than the border")]
    Border {
        /// The part, by its place.
        part: usize,
    },
    /// Two parts are nearer each other than the spacing.
    #[error("parts {a} and {b} are nearer each other than the spacing")]
    Spacing {
        /// The first, by its place.
        a: usize,
        /// The second, by its place.
        b: usize,
    },
}

/// Whether the sheet, the shapes and the parts are ones there can be.
fn check(sheet: &Sheet, shapes: &[Region], parts: &[Part]) -> Result<(), ArrangeError> {
    let positive = |what, v: f64| {
        camcraft_job::must::is_positive(v)
            .then_some(())
            .ok_or(ArrangeError::Sheet {
                what,
                must: must::POSITIVE,
            })
    };
    let at_least_zero = |what, v: f64| {
        (v.is_finite() && v >= 0.0)
            .then_some(())
            .ok_or(ArrangeError::Sheet {
                what,
                must: must::AT_LEAST_ZERO,
            })
    };
    positive("length", sheet.size.x)?;
    positive("width", sheet.size.y)?;
    at_least_zero("spacing", sheet.spacing)?;
    at_least_zero("border", sheet.border)?;
    if !sheet.corner.is_finite() {
        return Err(ArrangeError::Sheet {
            what: "corner",
            must: must::FINITE,
        });
    }
    if 2.0 * sheet.border >= sheet.size.min_element() {
        return Err(ArrangeError::NoRoom);
    }
    for (part, p) in parts.iter().enumerate() {
        let Some(shape) = shapes.get(p.shape) else {
            return Err(ArrangeError::NoSuchShape {
                part,
                shape: p.shape,
                shapes: shapes.len(),
            });
        };
        if p.turns.is_empty() {
            return Err(ArrangeError::NoTurns { part });
        }
        if shape.area() <= 0.0 {
            return Err(ArrangeError::EmptyShape { shape: p.shape });
        }
    }
    Ok(())
}
