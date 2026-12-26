//! Where each feed of a linked path comes from, and the one place it is made
//! a number again ([decision 0131]).
//!
//! What linking an operation's passes over the stock and cutting them into
//! it comes to is the same whatever its feeds are, so it is worked out and
//! kept without them. The path it is given is marked first
//! ([`Toolpath::marked`]): each move that has a feed says which move of that
//! path it is, not how fast it goes. The linker copies a mark where it keeps
//! a move, or makes one that goes on at the feed of one, and marks its own
//! moves with which of the operation's feeds they go at. The numbers are
//! written after ([`Toolpath::written`]), each run its own.
//!
//! The compiler holds the two apart: nothing that links or cuts a
//! `Toolpath<Fed>` can read a feed as a number.
//!
//! [decision 0131]: ../../../../docs/decisions/0131-a-cut-kept-by-where-the-tool-goes.md

use super::linker::{LinkParams, Ramp};
use super::toolpath::{FeedKind, Toolpath, ToolpathError};

/// Where the feed of a linked path's move comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fed {
    /// The feed of this move of the path that was linked, by its place.
    Given(u32),
    /// The linker's retract feed ([`LinkParams::retract_feed`]).
    Retract,
    /// The linker's plunge feed ([`LinkParams::plunge_feed`]).
    Plunge,
    /// The linker's ramp feed ([`Ramp::feed`]).
    Ramp,
}

impl FeedKind for Fed {
    fn refused(self) -> Option<f64> {
        None
    }
}

impl Toolpath {
    /// The same path, each move's feed said as its place in it.
    pub(crate) fn marked(&self) -> Result<Toolpath<Fed>, ToolpathError> {
        // A path of four thousand million moves is more than memory holds;
        // one past it is marked as the last, which no path has, so is refused
        // when it is written.
        self.fed_as(|i, _, _| Fed::Given(u32::try_from(i).unwrap_or(u32::MAX)))
    }
}

impl Toolpath<Fed> {
    /// This path, linked from `given` marked, with its feeds in mm/min: those
    /// `given`'s moves have now, and the linker's own as `links` has them. A
    /// mark of a feed neither has is refused, as no feed.
    pub(crate) fn written(
        &self,
        given: &Toolpath,
        links: &LinkParams,
    ) -> Result<Toolpath, ToolpathError> {
        let given = given.moves();
        self.fed_as(|_, fed, _| {
            match fed {
                Fed::Given(i) => given.get(i as usize).and_then(|m| m.feed),
                Fed::Retract => Some(links.retract_feed),
                Fed::Plunge => Some(links.plunge_feed),
                Fed::Ramp => links.ramp.map(|r| r.feed),
            }
            .unwrap_or(f64::NAN)
        })
    }
}

impl LinkParams {
    /// The same, its feeds said as marks. Every field is named, so a feed
    /// added is marked here.
    pub(crate) fn marked(&self) -> LinkParams<Fed> {
        let Self {
            retract_feed: _,
            plunge_feed: _,
            tool_radius,
            safe_distance,
            stay_down,
            lead_radius,
            lead_out_radius,
            ramp,
            entry,
            helix_radius,
            helix_min_radius,
            ramp_where_no_helix,
            helix_ccw,
            ramp_stepdown,
            lead_in_material,
            leads_off_the_part,
            max_cut_step,
            tolerance,
            end_z,
            start_z,
            floor,
        } = *self;
        LinkParams {
            retract_feed: Fed::Retract,
            plunge_feed: Fed::Plunge,
            tool_radius,
            safe_distance,
            stay_down,
            lead_radius,
            lead_out_radius,
            ramp: ramp.map(|Ramp { angle, feed: _ }| Ramp {
                angle,
                feed: Fed::Ramp,
            }),
            entry,
            helix_radius,
            helix_min_radius,
            ramp_where_no_helix,
            helix_ccw,
            ramp_stepdown,
            lead_in_material,
            leads_off_the_part,
            max_cut_step,
            tolerance,
            end_z,
            start_z,
            floor,
        }
    }
}
