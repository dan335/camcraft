//! The feed from the cut ([decision 0070]): a side-cutting move narrower
//! than the load fed faster, as far as brings the chip a tooth takes back to
//! the one a pass at the load takes at the feed set, and never further.
//!
//! A pass at the load `L` takes `g(L)` of the chip load at its largest, chip
//! thinning's `g(a) = 2 √(a/D · (1 − a/D))` under half the diameter `D` and
//! one past it ([`side_lead`]). A cut `ae` narrower takes `g(ae)`, less, so
//! its feed is the set feed by `g(L) / g(ae)`. What the cut takes is what the
//! steering found ahead of the tool at the move's two ends and half way
//! ([`Engaged::lead`]), not a width worked back from its arc: an arc round
//! straight ahead takes the whole chip however short it is. Depth does not
//! thin the chip, so a shallow cut is not fed faster; nothing but a cut's
//! moves is changed, and none is slowed.
//!
//! Its removal rate is never over the load's: `ae · g(L) / g(ae)` grows
//! with `ae`, as `ae / g(ae)` does, to `L` at the load.
//!
//! A move the steering's books vouch is in air, the tool's whole circle,
//! grown by what the books may be out, meeting no material along it, goes at
//! the machine's fastest feed ([`Speeds`]). It is all done only where the
//! machine it is generated for says how it moves: nothing is raised past a speed the job
//! does not give.
//!
//! [decision 0070]: ../../../../../docs/decisions/0070-feed-from-the-cut.md
//! [`Speeds`]: camcraft_toolpath::path::rate::Speeds
//! [`side_lead`]: camcraft_toolpath::load::side_lead
//! [`Engaged::lead`]: camcraft_geom::engagement::Engaged::lead

use camcraft_toolpath::path::rate::{FeedNumbers, Found, RatedPath, mm_per_min};
use camcraft_toolpath::path::toolpath::Toolpath;
use glam::DVec2;

use super::AdaptiveReport;

/// What the feed from the cut made of a path's moves, counted.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fed {
    /// Cutting moves fed faster than the feed set, the chip they take
    /// thinner than a pass at the load takes.
    pub raised: u64,
    /// How far they go, in millimetres.
    pub raised_length: f64,
    /// Thin cuts held to the machine's fastest feed along them.
    pub capped: u64,
    /// Cutting moves at the feed set, as the chip they take is as a pass at
    /// the load takes, or more.
    pub at_load: u64,
    /// Moves fed at the machine's fastest along them, as the steering's books
    /// vouch they are in air: stretches of the ways a pass is stayed down to
    /// by.
    pub air: u64,
    /// How far they go, in millimetres.
    pub air_length: f64,
    /// Cutting moves at the feed set where the steering found nothing ahead
    /// of the tool: a pass's moves are not vouched in air.
    pub air_unvouched: u64,
    /// Cutting moves at the feed set, as the steering did not read what they
    /// cut: a pass's first move, a step off the material before or after a
    /// pass, and the ways along material narrower than the tool.
    pub unread: u64,
    /// The most a cutting move's feed was raised for its chip, as a share of
    /// the feed set.
    pub most: f64,
}

impl std::ops::AddAssign for Fed {
    fn add_assign(&mut self, other: Self) {
        let Self {
            raised,
            raised_length,
            capped,
            at_load,
            air,
            air_length,
            air_unvouched,
            unread,
            most,
        } = other;
        self.raised += raised;
        self.raised_length += raised_length;
        self.capped += capped;
        self.at_load += at_load;
        self.air += air;
        self.air_length += air_length;
        self.air_unvouched += air_unvouched;
        self.unread += unread;
        self.most = self.most.max(most);
    }
}

/// The largest share of the chip load a side cut takes where the steering
/// read `lead` and the material may stand up to `slack` wider than it read, on
/// a tool `radius` across: the width `lead` is on a side cut, `R (1 − √(1 −
/// lead²))`, and `slack` more, as a side cut's lead again.
pub fn with_slack(lead: f64, radius: f64, slack: f64) -> f64 {
    if !(lead > 0.0 && lead < 1.0) || slack <= 0.0 || radius <= 0.0 {
        return lead;
    }
    let width = radius * (1.0 - (1.0 - lead * lead).sqrt()) + slack;
    camcraft_toolpath::load::side_lead((1.0 - (width / radius).min(1.0)).acos())
}

/// The feed from the cut as a path is made: the share of the chip load a pass
/// at the load takes, and the tool's radius and how much wider the material
/// may stand than the steering reads it: what has been swept is drawn erring
/// outward by its arc tolerance, so what is left may be that much wider than
/// the steering's material.
#[derive(Debug, Clone, Copy)]
pub(super) struct FromCut {
    pub(super) load: f64,
    pub(super) radius: f64,
    pub(super) slack: f64,
}

impl FromCut {
    /// What is found about a cutting move from `from` whose largest chip, as
    /// the steering read it, is `lead` of the chip load, or that it did not
    /// read where `None`: the cut it read, made wider by the slack
    /// ([`with_slack`]).
    pub(super) fn found(&self, lead: Option<f64>, from: DVec2) -> Found {
        match lead {
            None => Found::Unread,
            Some(lead) if lead <= 0.0 => Found::NothingAhead,
            Some(lead) => Found::Chip {
                load: self.load,
                lead: with_slack(lead, self.radius, self.slack),
                from,
            },
        }
    }
}

impl AdaptiveReport {
    /// Told what the feeds made of the moves of `laid`, the clearing's own
    /// paths, once they are written from `numbers` as `written`: those fed
    /// slower, those raised or held, and those fed as air, from and to.
    pub(crate) fn tell_feeds(
        &mut self,
        laid: &RatedPath,
        written: &Toolpath,
        numbers: &FeedNumbers,
    ) {
        let set = numbers.cut;
        let mut fed = Fed::default();
        let starts = written.steps().map(|(from, _)| from);
        for ((start, m), w) in starts.zip(laid.moves()).zip(written.moves()) {
            let (Some(rate), Some(feed)) = (m.feed, w.feed) else {
                continue;
            };
            let start = start.unwrap_or(m.to);
            match rate.found {
                None | Some(Found::Down) => {}
                Some(Found::Unread) => fed.unread += 1,
                Some(Found::NothingAhead) => fed.air_unvouched += 1,
                Some(Found::Wide { .. }) => {
                    self.slowed.add(feed / set, start.distance(m.to), m.to);
                }
                Some(Found::Air { from }) => {
                    if feed > set {
                        let from = from.extend(m.to.z);
                        fed.air += 1;
                        fed.air_length += from.distance(m.to);
                        self.air_moves.push([from, m.to]);
                    }
                }
                Some(Found::Chip { from, .. }) => {
                    let from = from.extend(m.to.z);
                    // What the cut asks, on a machine of any speed.
                    let asked = mm_per_min(rate, (from, m.to), &numbers.unheld());
                    if asked <= set {
                        fed.at_load += 1;
                        continue;
                    }
                    if numbers.fastest((from, m.to)).is_some_and(|top| asked > top) {
                        fed.capped += 1;
                    }
                    // A machine no faster than the feed set holds it there.
                    if feed > set {
                        fed.raised += 1;
                        fed.raised_length += from.distance(m.to);
                        fed.most = fed.most.max(feed / set);
                    }
                }
            }
        }
        if let Some(told) = &mut self.fed {
            *told = fed;
        }
    }
}
