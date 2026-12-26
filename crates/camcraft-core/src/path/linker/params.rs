//! What linking is asked to do, and what it reports.

use std::f64::consts::FRAC_PI_2;

use glam::DVec2;

use crate::is_positive;
use crate::must::{AT_LEAST_ZERO, POSITIVE};
use crate::path::toolpath::{FeedKind, ToolpathError};

/// When a link is made without lifting clear.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StayDown {
    /// Never: every link lifts clear.
    Never,
    /// A link up to `max` long, riding over the part: a half turn onto the next
    /// pass where they run opposite ways side by side, otherwise the straight
    /// line between the two cuts, lifted wherever the part rises above it, or
    /// beside the part where an end is off it; or into a lower cut, across at
    /// the height the tool came off the last and then down, as a ring under a
    /// ring down a steep wall is come to. For finishing, which runs on the
    /// part. With a `max` of 0, never across and down.
    OverPart {
        /// The longest link made this way, in millimetres.
        max: f64,
    },
    /// A link up to `max` long between two cuts at the same height, straight and
    /// level, where the part does not reach up into it; or into a lower cut,
    /// across at the height the tool came off the last and then down. For
    /// clearing at a level.
    Level {
        /// The longest link made this way, in millimetres.
        max: f64,
    },
}

/// How a pass that starts in material is entered, where [`LinkParams::ramp`]
/// gives a ramp angle and feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// Down along the pass itself, in the direction it cuts; a ring with leads
    /// is entered at its start, without its lead.
    Ramp,
    /// Down a helix beside where the pass starts, then along the vertical lead,
    /// if there is one; straight down where there is no room for one.
    Helix,
    /// Straight down at the plunge feed onto the vertical lead, or the pass.
    Plunge,
}

/// Ramping into material along the pass about to be cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ramp<F = f64> {
    /// How steeply the ramp descends, in radians from level.
    pub angle: f64,
    /// Feed rate along it, in mm/min once it is written.
    pub feed: F,
}

/// How to resolve a link, its feeds said as `F`: in mm/min, or as marks that
/// are written as numbers after ([`Fed`](crate::path::fed::Fed)).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkParams<F = f64> {
    /// Feed rate for coming up out of a cut, in mm/min.
    pub retract_feed: F,
    /// Feed rate for descending into material, in mm/min.
    pub plunge_feed: F,
    /// Tool radius, passed to the clearance source.
    pub tool_radius: f64,
    /// How far above the material the tool stops rapiding down and feeds, and up
    /// to which it feeds on the way out, in millimetres.
    pub safe_distance: f64,
    /// When a link stays down.
    pub stay_down: StayDown,
    /// The radius of the vertical arcs a pass is entered and left along, in
    /// millimetres; zero for none.
    pub lead_radius: f64,
    /// The radius of the vertical arc a pass is left along, where it is not
    /// [`LinkParams::lead_radius`], in millimetres; zero for none. A trace's
    /// lead-in and lead-out are each on or off.
    pub lead_out_radius: Option<f64>,
    /// Ramping into material, where a pass starts in it; `None` plunges.
    pub ramp: Option<Ramp<F>>,
    /// How a pass that starts in material is entered, with a ramp.
    pub entry: EntryKind,
    /// The radius of a helical entry, as the tool's centre goes, in millimetres.
    pub helix_radius: f64,
    /// The smallest a helical entry is made where there is no room for one of
    /// [`LinkParams::helix_radius`], in millimetres.
    pub helix_min_radius: f64,
    /// Whether a pass with no room for a helix is ramped into along itself,
    /// rather than plunged.
    pub ramp_where_no_helix: bool,
    /// Whether a helix turns counter-clockwise seen from above, which climbs
    /// with a clockwise spindle, into a pass not told which side its material
    /// is on. Into one that is, a helix turns counter-clockwise where that is
    /// its right, as the pass climbs ([`Facts::hand`](crate::path::toolpath::Facts::hand)).
    pub helix_ccw: bool,
    /// The most a helix, or a ramp round a closed pass, descends in one lap, in
    /// millimetres; `None` for no limit but the ramp angle.
    pub ramp_stepdown: Option<f64>,
    /// Whether the vertical lead may go down through material, from a plunge
    /// onto its top, as a 2D profile's does; otherwise it is left out wherever
    /// its top is in material, as a finishing pass's is.
    pub lead_in_material: bool,
    /// Whether a pass is left, and entered, along the normal of the part
    /// where it ends and starts, away from it, as a finish over the part's
    /// is: straight up off a floor, sideways off a wall, between the two on
    /// a slope; where that lead has no room, the vertical one. Otherwise
    /// always the vertical one, in the pass's upright plane, as a 2D
    /// operation's is (decision 0065).
    pub leads_off_the_part: bool,
    /// Deepest a descent at cutting feed may fall steeply, in millimetres: a
    /// stay-down link that would fall further lifts clear instead.
    pub max_cut_step: f64,
    /// Chordal tolerance for the arcs, in millimetres.
    pub tolerance: f64,
    /// The height the tool goes up to after the last cut, if any.
    pub end_z: Option<f64>,
    /// The height the tool arrives at, above the first pass, before it goes down
    /// to where it starts feeding, if any: the clearance height.
    pub start_z: Option<f64>,
    /// The lowest the tool's tip may go along a lead, if any: the Bottom a
    /// finish over the part is kept above (decision 0104). A lead that would
    /// dip below it, as one off a pass that ends going down onto its Bottom
    /// does, is left out, for the plain move.
    pub floor: Option<f64>,
}

impl<F: FeedKind> LinkParams<F> {
    /// Lift clear for every link and plunge straight in: nothing but the feeds and
    /// the tool, the rest at its plainest.
    pub fn plain(retract_feed: F, plunge_feed: F, tool_radius: f64) -> Self {
        Self {
            retract_feed,
            plunge_feed,
            tool_radius,
            safe_distance: 2.0,
            stay_down: StayDown::Never,
            lead_radius: 0.0,
            lead_out_radius: None,
            ramp: None,
            entry: EntryKind::Ramp,
            helix_radius: 0.0,
            helix_min_radius: 0.0,
            ramp_where_no_helix: false,
            helix_ccw: true,
            ramp_stepdown: None,
            lead_in_material: false,
            leads_off_the_part: false,
            max_cut_step: 0.5,
            tolerance: 0.01,
            end_z: None,
            start_z: None,
            floor: None,
        }
    }

    /// The radius of the vertical arc a pass is left along, in millimetres;
    /// zero for none.
    pub(super) fn lead_out(&self) -> f64 {
        self.lead_out_radius.unwrap_or(self.lead_radius)
    }

    /// Refused where a parameter is outside its usable range, the first that
    /// is.
    pub(crate) fn validate(&self) -> Result<(), LinkError> {
        feedable("retract_feed", self.retract_feed)?;
        feedable("plunge_feed", self.plunge_feed)?;
        positive("tool_radius", self.tool_radius)?;
        positive("tolerance", self.tolerance)?;
        positive("max_cut_step", self.max_cut_step)?;
        for (name, value) in [
            ("safe_distance", self.safe_distance),
            ("lead_radius", self.lead_radius),
            ("lead_out_radius", self.lead_out()),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(LinkError::BadParameter {
                    name,
                    must: AT_LEAST_ZERO,
                    value,
                });
            }
        }
        if let Some(r) = self.ramp {
            feedable("ramp feed", r.feed)?;
            if !(r.angle > 0.0 && r.angle < FRAC_PI_2) {
                return Err(LinkError::BadParameter {
                    name: "ramp angle",
                    must: "greater than zero and less than a right angle, in radians",
                    value: r.angle,
                });
            }
        }
        Ok(())
    }
}

/// `value`, for the parameter called `name`, if it is usable: finite and
/// greater than zero.
fn positive(name: &'static str, value: f64) -> Result<(), LinkError> {
    is_positive(value)
        .then_some(())
        .ok_or(LinkError::BadParameter {
            name,
            must: POSITIVE,
            value,
        })
}

/// `feed`, for the parameter called `name`, if a move can be fed at it.
fn feedable<F: FeedKind>(name: &'static str, feed: F) -> Result<(), LinkError> {
    feed.refused().map_or(Ok(()), |value| {
        Err(LinkError::BadParameter {
            name,
            must: POSITIVE,
            value,
        })
    })
}

/// Linking could not proceed.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum LinkError {
    /// A parameter was outside its usable range.
    #[error("{name} must be {must}, got {value}")]
    BadParameter {
        /// Which parameter.
        name: &'static str,
        /// What it must be.
        must: &'static str,
        /// What it was.
        value: f64,
    },
    /// The clearance source returned a height that is not usable.
    #[error("clearance height is not finite at {at:?}")]
    BadClearance {
        /// Where it was asked about.
        at: DVec2,
    },
    /// A move could not be added.
    #[error(transparent)]
    Toolpath(#[from] ToolpathError),
    /// Its run was stopped while it linked ([`crate::control`]).
    #[error(transparent)]
    Stopped(#[from] crate::control::Stopped),
}

/// What linking did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LinkReport {
    /// How many links were resolved.
    pub links_resolved: u64,
    /// How many of them stayed down.
    pub stayed_down: u64,
    /// How many passes were ramped into.
    pub ramps: u64,
    /// How many passes were entered down a helix.
    pub helixes: u64,
    /// How many plunges start at or below the surface they descend into.
    ///
    /// Any clearance no higher than where a plunge ends makes one: a plane
    /// below the work as much as a field.
    pub suspicious_plunges: u64,
    /// How many leads, in and out, went along the part's normal where it is
    /// not upright ([`LinkParams::leads_off_the_part`]).
    pub leads_off_the_part: u64,
    /// How many leads along the part's normal had no room, clear of the part
    /// and cutting nothing of the material, and were the vertical lead
    /// instead, or none where that had no room either.
    pub leads_without_room: u64,
}
