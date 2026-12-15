//! How hard each move works the tool: the chip each tooth takes, at the
//! speed the machine really reaches there ([decision 0054]).
//!
//! Two halves, kept apart:
//!
//! - **What the tool meets** comes from the simulated material. As a run
//!   cuts an operation's path into it, a [`Recorder`] reads, before each
//!   move cuts, which elements of the tool's surface are in material and
//!   moving into it ([`engagement`](self::engagement)). That is kept with the
//!   operation's result ([`Engagement`]), and changes nothing the run makes.
//! - **The chip** comes from geometry: `fz · (f · n)` at each element that
//!   cuts, `fz` the chip load at the speed the machine reaches, from its
//!   motion where the job gives one ([`crate::path::motion`]), and `f · n`
//!   how squarely the element meets the material ([`Chips`]). It is worked
//!   out when asked, so a change to the machine needs no new run.
//!
//! The chips are measured against the window a bit of its diameter wants
//! in the stock's kind of material ([`Window`]); where the stock gives a
//! grain, how each stretch of a path meets it where it makes a surface, on
//! slopes as on walls, is read ([`GrainReading`], decision 0097), and the
//! walls cut against it are found ([`TearOut`]); in a metal, the
//! power and torque each move asks of the spindle and how far it bends the
//! tool are worked out from the metal's cutting force ([`power`]), wood
//! having no figure a power could be read from (decision 0083). Where a
//! tool does not cut at its centre, which of its
//! moves go straight down into material is read as it cuts ([`plunges`]).
//! Nothing here changes a path or a feed: it gives risk flags, not
//! predictions. What the tool met also says whether the
//! path makes sense, measure by measure ([`sense`]); and an adaptive
//! clearing path is measured against what it is for ([`score`], with the
//! stock it leaves on the part square to its surface, [`skin`]).
//!
//! [decision 0054]: ../../../../docs/decisions/0054-the-chip-a-tooth-takes.md

mod chips;
mod engagement;
mod grain;
pub mod metal;
pub mod plunges;
pub mod power;
pub mod score;
pub mod sense;
pub mod skin;
mod window;

pub use chips::{
    ByState, Chips, MoveChip, Place, STATES, Slots, THICKNESS_STEP, Unknown, side_lead, slots,
};
pub use engagement::{CutOn, Engagement, Met, Reading, Recorder, Walls, chip_known, deeper_than};
#[cfg(test)]
pub(crate) use grain::Samples;
pub use grain::{
    AGAINST, Band, GrainFigures, GrainReading, Grains, Lean, Meeting, Stretch, SurfaceTravel,
    TearOut, Travel, edge_way, lean,
};
pub use window::{SLOT_DEPTH, State, THINNEST, Window, slot_depth, taken};

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation
)]
mod tests;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss
)]
mod tests_score;
