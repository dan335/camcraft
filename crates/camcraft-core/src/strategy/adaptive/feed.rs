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
//! [`side_lead`]: crate::load::side_lead
//! [`Engaged::lead`]: camcraft_geom::engagement::Engaged::lead

use glam::DVec3;

/// How fast the machine it is generated for may be asked to go, as its job
/// says: each
/// axis's top speed, X, Y and Z, in mm/min, and the fastest feed a program
/// may ask for outside rapids, the machine's own where it gives one, else
/// the slower of its X and Y top speeds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Speeds {
    /// Each axis's top speed, in mm/min.
    pub top: [f64; 3],
    /// The fastest feed asked for, in mm/min.
    pub limit: f64,
}

impl Speeds {
    /// The fastest a move along `d` may be fed: the limit, and no axis's share
    /// of it over that axis's top speed. The limit where `d` is nothing.
    pub fn along(&self, d: DVec3) -> f64 {
        let Some(d) = d.try_normalize() else {
            return self.limit;
        };
        d.to_array()
            .iter()
            .zip(self.top)
            .filter(|(c, _)| c.abs() > 1e-12)
            .map(|(c, top)| top / c.abs())
            .fold(self.limit, f64::min)
    }
}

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

/// The feed for a side-cutting move whose largest chip is `lead` of the chip
/// load, where a pass at the load takes `load` of it and the feed set is
/// `set`: raised by `load / lead` where `lead` is less, and as set where it is
/// as much or more, or nothing (air).
pub fn feed_from_cut(set: f64, load: f64, lead: f64) -> f64 {
    if lead > 0.0 && lead < load {
        set * load / lead
    } else {
        set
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
    crate::load::side_lead((1.0 - (width / radius).min(1.0)).acos())
}

/// The feed from the cut as a path is written: the feed set, the share of the
/// chip load a pass at the load takes, how fast the machine may be asked to
/// go, and the tool's radius and how much wider the material may stand than
/// the steering reads it: what has been swept is drawn erring outward by its
/// arc tolerance, so what is left may be that much wider than the steering's
/// material.
#[derive(Debug, Clone, Copy)]
pub(super) struct FromCut {
    pub(super) set: f64,
    pub(super) load: f64,
    pub(super) speeds: Speeds,
    pub(super) radius: f64,
    pub(super) slack: f64,
}

impl FromCut {
    /// The feed of a cutting move from `a` to `b` whose largest chip, as the
    /// steering read it, is `lead` of the chip load, or that it did not read
    /// where `None`: counted in `fed`. Raised as far as the cut it read, made
    /// wider by the slack, asks ([`with_slack`]), held to the machine's
    /// fastest along it, and never under the feed set. A move it read nothing
    /// ahead on is at the feed set.
    pub(super) fn feed(&self, lead: Option<f64>, (a, b): (DVec3, DVec3), fed: &mut Fed) -> f64 {
        let Some(lead) = lead else {
            fed.unread += 1;
            return self.set;
        };
        if lead <= 0.0 {
            fed.air_unvouched += 1;
            return self.set;
        }
        let raised = feed_from_cut(
            self.set,
            self.load,
            with_slack(lead, self.radius, self.slack),
        );
        if raised <= self.set {
            fed.at_load += 1;
            return self.set;
        }
        let top = self.speeds.along(b - a);
        let held = if raised > top {
            fed.capped += 1;
            top
        } else {
            raised
        };
        // A machine no faster than the feed set holds it there.
        if held <= self.set {
            return self.set;
        }
        fed.raised += 1;
        fed.raised_length += a.distance(b);
        fed.most = fed.most.max(held / self.set);
        held
    }

    /// The feed of a move from `a` to `b` the steering's books vouch is in
    /// air: the machine's fastest along it, never under the feed set; counted
    /// in `fed`.
    pub(super) fn air(&self, a: DVec3, b: DVec3, fed: &mut Fed) -> f64 {
        let top = self.speeds.along(b - a);
        if top <= self.set || a.distance(b) <= 1e-9 {
            return self.set;
        }
        fed.air += 1;
        fed.air_length += a.distance(b);
        top
    }
}
