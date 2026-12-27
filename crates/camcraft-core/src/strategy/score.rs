//! What an adaptive clearing path is for, measured ([decision 0069]): the
//! scorecard it is judged by, worked out from what its tool met.
//!
//! Adaptive clearing removes the bulk as fast as the bit and the machine
//! safely can, leaving an even, known amount for the finish, by keeping the
//! load on the bit the same everywhere so the whole flute can be used. So it
//! is held to three things, each a yes or no with the figure behind it, and
//! measured by one objective, with figures that say where it stands:
//!
//! 1. **Never over the limit**: the largest cut the tool takes, as its
//!    cross-section square to the way it goes (what it took over how far it
//!    went, over eight cells of travel), against the target's (the load by the
//!    stepdown) and the limit's (decision 0007's twice the load, by the
//!    stepdown), entries and slots included; and the largest arc of the side
//!    in material on a move at a level, against the target and the limit, on
//!    a raster as fine as its load asks ([`raster_pitch`]).
//! 2. **Nothing reachable left, and the skin even**: what the tool could reach
//!    and left (CC248), and the stock left measured square to the part's
//!    surface ([`Skin`]).
//! 3. **No guard changed the path** (CC247).
//! 4. **Efficiency**: the material removed, over the target removal rate (the
//!    load, by the stepdown, by the cutting feed: what was asked), over the
//!    time taken.
//! 5. **Where the time goes**, by how hard the bit works and by kind of cut.
//! 6. **The chip** against the chip asked of a tooth at the feed set
//!    ([`AS_SET`]), against the chip a pass at the load takes there, its bite
//!    ([`Scorecard::bite_of`], decision 0070), and against the bit's window.
//!
//! The bands of 5 and 6 only describe; nothing here decides anything about a
//! path, a feed or a check.
//!
//! [decision 0069]: ../../../../docs/decisions/0069-what-adaptive-clearing-is-for.md

use std::f64::consts::{FRAC_PI_2, PI};

use camcraft_toolpath::load::skin::Skin;
use camcraft_toolpath::load::{Chips, Engagement, Met, deeper_than};
use camcraft_toolpath::path::motion::Planned;
use camcraft_toolpath::path::toolpath::{Move, MoveRole, Toolpath};
use glam::DVec3;

use crate::strategy::adaptive::AdaptiveReport;

/// How far, as a share of the target's own arc, the arc a raster reads may be
/// off ([`raster_pitch`]): a quarter of the least gap between the target and
/// the limit, which is twice the load's arc and so at least √2 times the
/// target's, as the load goes to nothing.
pub const ARC_SHARE: f64 = 0.1;

/// The cell a raster must be read at for the arc of the side in material at
/// the target, `arc` radians, of a tool `radius` across, to be known to within
/// [`ARC_SHARE`] of itself, in millimetres.
///
/// The reading finds the material's edge to a cell's width, and an edge
/// moved `δ` square to the way the tool goes moves the arc `φ` by
/// `δ / (R sin φ)`; it reads the side at a place round the axis each cell,
/// so the arc is counted to a place, `c / R`, at either end. So a cell `c`
/// reads the arc to `c / (R sin φ) + 2c / R`, and the cell is
/// `ARC_SHARE · φ · R sin φ / (1 + 2 sin φ)`: an eighth of the load at a
/// fortieth of the tool, where `φ ≈ √(2L/R)`, and coarser as the load grows;
/// past a quarter turn it is held at the quarter turn's.
pub fn raster_pitch(radius: f64, arc: f64) -> f64 {
    let arc = arc.clamp(0.0, PI);
    let sin = arc.min(FRAC_PI_2).sin();
    ARC_SHARE * arc * radius * sin / (1.0 + 2.0 * sin)
}

/// Where the bands of a chip over the chip asked of a tooth part: under half,
/// half to nine tenths, about what was set (within a tenth of it), and over.
/// The chip a tooth takes at a sample is `fz · (f · n)` at the speed reached
/// (decision 0054), the chip asked `fz` at the feed set for the move (its
/// own, but the cutting feed for a cutting move fed faster from the cut,
/// decision 0070), so the share is the sample's `f · n` by the speed reached
/// over the feed set: no
/// flutes or spindle speed are needed for it. A flat cutter's side a quarter
/// of its width in takes 0.87 of the chip asked, by chip thinning, and a slot
/// all of it.
pub const AS_SET: [f64; 3] = [0.5, 0.9, 1.1];

/// Which of [`AS_SET`]'s bands a chip `ratio` of what it is held to falls
/// in, thinnest first.
fn band(ratio: f64) -> usize {
    AS_SET.iter().take_while(|&&b| ratio >= b).count()
}

/// What an adaptive operation asked of its cut: the yardstick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// The tool's diameter, in millimetres.
    pub diameter: f64,
    /// How wide a cut it asks, its load, in millimetres.
    pub load: f64,
    /// How deep a level, its stepdown, in millimetres.
    pub stepdown: f64,
    /// How deep its slabs are, their levels spaced evenly no more than a
    /// stepdown apart, in millimetres: what a side cut at a slab's full
    /// depth takes ([`Cut::Full`]).
    pub slab: f64,
    /// Its cutting feed, in mm/min.
    pub feed: f64,
    /// The arc of the side in material the load gives, in radians.
    pub arc: f64,
    /// The most it may take before a pass ends, in radians.
    pub limit: f64,
    /// The job's tolerance, in millimetres.
    pub tolerance: f64,
}

impl Target {
    /// The target removal rate, in cubic millimetres a minute: the load, by
    /// the stepdown, by the cutting feed.
    pub fn rate(&self) -> f64 {
        self.load * self.stepdown * self.feed
    }

    /// The target's cross-section, square to the way the tool goes, in
    /// square millimetres: the load by the stepdown.
    pub fn section(&self) -> f64 {
        self.load * self.stepdown
    }

    /// The limit's cross-section: as wide as the limit's arc cuts, by the
    /// stepdown.
    pub fn limit_section(&self) -> f64 {
        width(self.diameter / 2.0, self.limit) * self.stepdown
    }

    /// The cell its arc is to be read at ([`raster_pitch`]).
    pub fn raster(&self) -> f64 {
        raster_pitch(self.diameter / 2.0, self.arc)
    }
}

/// How wide a flat cutter's side cuts, `radius` across, where its leading
/// half is in material over `arc` radians from its flank: `R (1 − cos φ)`.
pub fn width(radius: f64, arc: f64) -> f64 {
    radius * (1.0 - arc.clamp(0.0, PI).cos())
}

/// How hard the bit is working, over a stretch: the material it removes a
/// minute against the target removal rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// Three quarters of the target or more.
    AtTarget,
    /// A quarter to three quarters.
    Partial,
    /// Under a quarter, in material.
    Light,
}

/// The bands [`Work`] parts at, as shares of the target removal rate.
pub const WORK: [f64; 2] = [0.25, 0.75];

/// Every [`Work`], hardest first.
pub const WORKS: [Work; 3] = [Work::AtTarget, Work::Partial, Work::Light];

impl Work {
    /// The band a removal rate `share` of the target falls in.
    pub fn of(share: f64) -> Self {
        if share >= WORK[1] {
            Work::AtTarget
        } else if share >= WORK[0] {
            Work::Partial
        } else {
            Work::Light
        }
    }

    /// What it is called.
    pub fn name(self) -> &'static str {
        match self {
            Work::AtTarget => "at the target",
            Work::Partial => "a quarter to three quarters",
            Work::Light => "under a quarter",
        }
    }
}

/// The kind of cut a move in material makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    /// Across the bit's whole width: a slot's laps, a helix.
    Slot,
    /// The side, at the slab's full depth.
    Full,
    /// The side, half the slab's depth to full.
    Half,
    /// The side, a quarter of the slab's depth to half.
    Quarter,
    /// The side, under a quarter of the slab's depth.
    Shallow,
    /// Down a ramp, a helix or straight, not across the whole width.
    Entry,
    /// Between passes, or a lead.
    Link,
}

/// Every [`Cut`], in the order a scorecard keeps them.
pub const CUTS: [Cut; 7] = [
    Cut::Slot,
    Cut::Full,
    Cut::Half,
    Cut::Quarter,
    Cut::Shallow,
    Cut::Entry,
    Cut::Link,
];

impl Cut {
    /// What move `m` cuts, its tool having met what `met` says, against
    /// `target`'s slab.
    pub fn of(m: &Move, met: &Met, target: &Target) -> Self {
        if met.full_width() {
            return Cut::Slot;
        }
        match m.role {
            MoveRole::Ramp | MoveRole::Plunge => Cut::Entry,
            MoveRole::Cut => {
                let depth = f64::from(met.depth);
                let full = target.slab - target.tolerance;
                if !deeper_than(full, depth) {
                    Cut::Full
                } else if depth >= target.slab / 2.0 {
                    Cut::Half
                } else if depth >= target.slab / 4.0 {
                    Cut::Quarter
                } else {
                    Cut::Shallow
                }
            }
            _ => Cut::Link,
        }
    }

    /// Its place in [`CUTS`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// What it is called.
    pub fn name(self) -> &'static str {
        match self {
            Cut::Slot => "full width",
            Cut::Full => "full depth",
            Cut::Half => "half to full depth",
            Cut::Quarter => "a quarter to half",
            Cut::Shallow => "under a quarter deep",
            Cut::Entry => "entries",
            Cut::Link => "links",
        }
    }
}

/// Time and material: how long, in seconds, and how much it removed, in cubic
/// millimetres.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spent {
    /// How long, in seconds.
    pub seconds: f64,
    /// What it removed, in cubic millimetres.
    pub removed: f64,
}

impl Spent {
    fn add(&mut self, seconds: f64, removed: f64) {
        self.seconds += seconds;
        self.removed += removed;
    }
}

/// The most of a measure, and where: its move, a point on it, and the value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Most {
    /// The move, by its place in the path.
    pub at: usize,
    /// Its middle.
    pub point: DVec3,
    /// The value.
    pub value: f64,
}

/// What the scorecard is worked out from, besides the path and what its tool
/// met as the run read it.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    /// What it asked of its cut.
    pub target: Target,
    /// What its adaptive clearing said of itself.
    pub report: &'a AdaptiveReport,
    /// What its tool met read again on a finer raster, and that raster's
    /// cell, in millimetres, where the run's was coarser than its target
    /// asks ([`Target::raster`]).
    pub fine: Option<(&'a Engagement, f64)>,
    /// The cell the run read what its tool met at, in millimetres.
    pub pitch: f64,
    /// How long each move takes at the feeds asked, in seconds.
    pub asked: &'a [f64],
    /// How long each takes on the machine it is generated for, where it has one.
    pub machine: Option<&'a [f64]>,
    /// Its path as the machine it is generated for makes it, where it has one.
    pub planned: Option<&'a Planned>,
    /// Its chips, where they were worked out.
    pub chips: Option<&'a Chips>,
    /// The stock it left on the part, measured square to the surface, where
    /// it was.
    pub skin: Option<Skin>,
}

/// What an adaptive operation's path comes to, by what it is for.
#[derive(Debug, Clone, PartialEq)]
pub struct Scorecard {
    /// What it asked of its cut.
    pub target: Target,
    /// The cell what its tool met was read at for the first requirement, in
    /// millimetres: the run's, or a finer raster's.
    pub raster: f64,
    /// The largest cross-section the tool cut, square to the way it goes, in
    /// square millimetres: what it took over how far it went in material,
    /// over a bite of [`BITE_CELLS`] cells of travel at least; on the finer
    /// raster where there is one.
    pub section: Option<Most>,
    /// How many bites cut more than the limit's cross-section, by more than
    /// the raster tells.
    pub over_limit: usize,
    /// Each of them: the first and last move of its bite, and its
    /// cross-section over the limit's.
    pub over: Vec<(usize, usize, f64)>,
    /// The largest arc of the side in material on a move cutting at a level,
    /// in radians.
    pub arc: Option<Most>,
    /// Where it was read on a finer raster, the arc the run's own reading
    /// gave that move, in radians.
    pub run_arc: Option<f64>,
    /// What the tool could reach and left, in square millimetres summed over
    /// the levels and in cubic millimetres.
    pub left: (f64, f64),
    /// The stock left on the part, square to its surface, where measured.
    pub skin: Option<Skin>,
    /// Each guard, cap or fallback that changed the path, and how often.
    pub guards: Vec<(&'static str, u64)>,
    /// What it removed, as the run's reading found it, in cubic millimetres.
    pub removed: f64,
    /// How long it takes at the feeds asked, in seconds.
    pub seconds: f64,
    /// How long on the machine it is generated for, where it has one.
    pub machine: Option<f64>,
    /// Its time and material by how hard the bit works, as [`WORKS`], over a
    /// stretch of a tool's diameter of travel at least; on the machine where
    /// there is one.
    pub work: [Spent; WORKS.len()],
    /// Its time fed through air.
    pub air: f64,
    /// Of that, down its entries.
    pub air_entries: f64,
    /// Its time at the rapid rate.
    pub rapid: f64,
    /// Its time and material in material by kind of cut, as [`CUTS`].
    pub cuts: [Spent; CUTS.len()],
    /// The most material removed a minute over a stretch, against the target
    /// removal rate.
    pub hardest: Option<Most>,
    /// Its time in material with the chip, over the chip asked of a tooth, in
    /// each of [`AS_SET`]'s bands, thinnest first, in seconds: on the machine
    /// where there is one.
    pub chip: [f64; AS_SET.len() + 1],
    /// Its time in material with the chip, over the chip a pass at the load
    /// takes at the feed set, its bite ([`Scorecard::bite_of`]), in each of
    /// [`AS_SET`]'s bands, in seconds: read on the finer raster where there
    /// is one, on the machine where there is one.
    pub bite: [f64; AS_SET.len() + 1],
    /// Of that, the time of the cutting moves fed faster than the feed set,
    /// fed from the cut (decision 0070), by the same bands.
    pub raised: [f64; AS_SET.len() + 1],
    /// Its time in material with the chip below, inside and above its bit's
    /// window, where the stock says what it is made of.
    pub window: Option<[f64; 3]>,
}

/// The share of move `i` in material, by its samples; a move that took
/// material and was not read, all of it.
fn inside(met: &Engagement, i: usize) -> f64 {
    let m = met.met(i);
    if !m.engaged() {
        return if m.removed > 0.0 { 1.0 } else { 0.0 };
    }
    let cutting = met.leads(i).filter(Option::is_some).count();
    #[allow(clippy::cast_precision_loss)]
    let share = cutting as f64 / f64::from(m.samples().max(1));
    share.min(1.0)
}

/// How many cells of the raster a bite is gathered over before its
/// cross-section is judged: the simulator's volume of a move is its cells'
/// columns, known to a cell's width of the band it cuts, so over eight cells
/// of travel it is known to an eighth. One closed sooner, where the tool
/// leaves the stock, is judged by what the raster proves of it
/// ([`Scorecard::bitten`]).
pub const BITE_CELLS: f64 = 8.0;

/// A stretch of moves of one kind in material, gathered until it has gone a
/// tool's diameter: what a band of how hard the bit works is judged over, so
/// that a move shorter than the simulator's cell is not judged on its own.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    kind: Cut,
    first: usize,
    last: usize,
    length: f64,
    seconds: f64,
    removed: f64,
}

impl Scorecard {
    /// What `path` comes to, its tool having met what `met` says as the run
    /// read it, with what `inputs` gives.
    pub fn of(path: &Toolpath, met: &Engagement, inputs: &Inputs<'_>) -> Self {
        let target = inputs.target;
        let moves = path.moves();
        let timed = inputs.machine.unwrap_or(inputs.asked);
        let time = |i: usize| timed.get(i).copied().unwrap_or(0.0);
        let (read, raster) = inputs.fine.unwrap_or((met, inputs.pitch));
        let g = &inputs.report.guards;
        let mut out = Self {
            target,
            raster,
            section: None,
            over_limit: 0,
            over: Vec::new(),
            arc: None,
            run_arc: None,
            left: (inputs.report.left_mm2, inputs.report.left_mm3),
            skin: inputs.skin,
            guards: g
                .counts()
                .filter(|(guard, n)| guard.tells() && *n > 0)
                .map(|(guard, n)| (guard.name(), n))
                .collect(),
            removed: 0.0,
            seconds: inputs.asked.iter().sum(),
            machine: inputs.machine.map(|s| s.iter().sum()),
            work: [Spent::default(); WORKS.len()],
            air: 0.0,
            air_entries: 0.0,
            rapid: 0.0,
            cuts: [Spent::default(); CUTS.len()],
            hardest: None,
            chip: [0.0; AS_SET.len() + 1],
            bite: [0.0; AS_SET.len() + 1],
            raised: [0.0; AS_SET.len() + 1],
            window: inputs
                .chips
                .filter(|c| !c.assumed)
                .map(|c| [c.seconds.below, c.seconds.inside, c.seconds.above]),
        };
        // Over the limit by more than the raster tells: a cell's width of
        // the band it cuts, by the stepdown.
        let limit = target.limit_section() + raster * target.stepdown;
        let mut stretch: Option<Stretch> = None;
        let mut bite: Option<Stretch> = None;
        for (i, (from, m)) in path.steps().enumerate() {
            let Some(from) = from else { continue };
            let t = time(i);
            let e = met.met(i);
            out.removed += f64::from(e.removed);
            if m.feed.is_none() {
                out.rapid += t;
                out.flush(&mut stretch, moves, target.rate());
                out.bitten(&mut bite, moves, limit);
                continue;
            }
            // The first requirement, on the finer raster where there is one.
            out.chips_of(i, from, m, met, inputs.planned);
            out.bites_of(i, from, m, read, inputs.planned);
            out.most_arc(i, from, m, read.met(i));
            let r = read.met(i);
            if r.engaged() || r.removed > 0.0 {
                let b = bite.get_or_insert(Stretch {
                    kind: Cut::Link,
                    first: i,
                    last: i,
                    length: 0.0,
                    seconds: 0.0,
                    removed: 0.0,
                });
                b.last = i;
                b.length += inside(read, i) * m.length(from);
                b.removed += f64::from(r.removed);
                if b.length >= BITE_CELLS * raster {
                    out.bitten(&mut bite, moves, limit);
                }
            } else {
                out.bitten(&mut bite, moves, limit);
            }
            let s = inside(met, i);
            out.air += (1.0 - s) * t;
            if matches!(m.role, MoveRole::Ramp | MoveRole::Plunge) {
                out.air_entries += (1.0 - s) * t;
            }
            if s <= 0.0 {
                out.flush(&mut stretch, moves, target.rate());
                continue;
            }
            let kind = Cut::of(m, &e, &target);
            let (seconds, removed) = (s * t, f64::from(e.removed));
            if let Some(c) = out.cuts.get_mut(kind.index()) {
                c.add(seconds, removed);
            }
            if stretch.is_some_and(|st| st.kind != kind) {
                out.flush(&mut stretch, moves, target.rate());
            }
            let st = stretch.get_or_insert(Stretch {
                kind,
                first: i,
                last: i,
                length: 0.0,
                seconds: 0.0,
                removed: 0.0,
            });
            st.last = i;
            st.length += s * m.length(from);
            st.seconds += seconds;
            st.removed += removed;
            if st.length >= target.diameter {
                out.flush(&mut stretch, moves, target.rate());
            }
        }
        out.flush(&mut stretch, moves, target.rate());
        out.bitten(&mut bite, moves, limit);
        out.run_arc = inputs
            .fine
            .and(out.arc)
            .map(|a| f64::from(met.met(a.at).arc));
        out
    }

    /// Move `i`, `m` from `from`, its tool having met what `e` says: its
    /// arc against the most so far, where it cuts at a level.
    fn most_arc(&mut self, i: usize, from: DVec3, m: &Move, e: Met) {
        let level = (m.to.z - from.z).abs() < 1e-9;
        let arc = f64::from(e.arc);
        if e.engaged() && level && m.role == MoveRole::Cut && self.arc.is_none_or(|a| arc > a.value)
        {
            self.arc = Some(Most {
                at: i,
                point: m.point_at(from, 0.5),
                value: arc,
            });
        }
    }

    /// The bite gathered so far, if any: its cross-section, what it took over
    /// how far it went, against the most so far and against the limit's,
    /// `limit`.
    ///
    /// The cells a move is counted to take lie within half a cell's diagonal
    /// of what it does take, so a bite can be counted a diagonal longer than
    /// it went. Over [`BITE_CELLS`] that is little; one closed sooner is
    /// taken to have gone that much further, so its cross-section is what it
    /// is known to be at least.
    fn bitten(&mut self, bite: &mut Option<Stretch>, moves: &[Move], limit: f64) {
        let Some(b) = bite.take() else { return };
        if b.length <= 0.0 {
            return;
        }
        let beyond = if b.length < BITE_CELLS * self.raster {
            self.raster * std::f64::consts::SQRT_2
        } else {
            0.0
        };
        let section = b.removed / (b.length + beyond);
        if section > limit {
            self.over_limit += 1;
            self.over.push((b.first, b.last, section / limit));
        }
        if self.section.is_none_or(|s| section > s.value) {
            let at = (b.first + b.last) / 2;
            self.section = Some(Most {
                at,
                point: moves.get(at).map_or(DVec3::ZERO, |m| m.to),
                value: section,
            });
        }
    }

    /// The feed set for move `m`: its own, but for a cutting move fed faster
    /// than the cutting feed, fed from the cut, which was set the cutting
    /// feed. Nothing for a rapid.
    fn set_feed(&self, m: &Move) -> Option<f64> {
        let feed = m.feed.filter(|f| f.is_finite() && *f > 0.0)?;
        Some(if m.role == MoveRole::Cut {
            feed.min(self.target.feed)
        } else {
            feed
        })
    }

    /// Whether move `m` was fed faster than the feed set: fed from the cut.
    fn fed_faster(&self, m: &Move) -> bool {
        m.role == MoveRole::Cut
            && m.feed
                .is_some_and(|f| f > self.target.feed * (1.0 + 1.0e-9))
    }

    /// Each sample of move `i`, `m` from `from`, its tool having met what
    /// `met` says, to `each`: the chip there over the chip load its feed set
    /// asks of a tooth, the sample's `f · n` by the speed reached as `planned`
    /// has it where a machine says (else the feed it was given) over the feed
    /// set, and how long the sample takes, in seconds.
    fn samples(
        &self,
        (i, from, m): (usize, DVec3, &Move),
        met: &Engagement,
        planned: Option<&Planned>,
        mut each: impl FnMut(f64, f64),
    ) {
        let (Some(set), Some(feed)) = (self.set_feed(m), m.feed) else {
            return;
        };
        let n = f64::from(met.met(i).samples().max(1));
        let share = m.length(from) / n;
        for (j, lead) in (0u32..).zip(met.leads(i)) {
            let Some(lead) = lead else { continue };
            let t = (f64::from(j) + 0.5) / n;
            let speed = planned.and_then(|p| p.speed_at(i, t)).unwrap_or(feed);
            if !(speed.is_finite() && speed > 0.0) {
                continue;
            }
            each(lead * speed / set, share / speed * 60.0);
        }
    }

    /// Move `i`'s chips, `m` from `from`, its tool having met what `met` says,
    /// over the chip the feed set for it asks of a tooth ([`AS_SET`]).
    fn chips_of(
        &mut self,
        i: usize,
        from: DVec3,
        m: &Move,
        met: &Engagement,
        planned: Option<&Planned>,
    ) {
        let mut chip = self.chip;
        self.samples((i, from, m), met, planned, |ratio, seconds| {
            if let Some(s) = chip.get_mut(band(ratio)) {
                *s += seconds;
            }
        });
        self.chip = chip;
    }

    /// The chip a pass at the load takes at the feed set, over the chip load
    /// it asks of a tooth: its side's largest `f · n` at the target's arc
    /// ([`side_lead`](camcraft_toolpath::load::side_lead)). What the feed from the cut brings a
    /// thinner chip back to, and no further (decision 0070).
    pub fn bite_of(target: &Target) -> f64 {
        camcraft_toolpath::load::side_lead(target.arc)
    }

    /// Move `i`'s chips, `m` from `from`, its tool having met what `read`
    /// says, over the bite: the chip a pass at the load takes at the feed set
    /// ([`Scorecard::bite_of`]); in [`Scorecard::raised`] too where it was fed
    /// faster than set.
    fn bites_of(
        &mut self,
        i: usize,
        from: DVec3,
        m: &Move,
        read: &Engagement,
        planned: Option<&Planned>,
    ) {
        let bite = Self::bite_of(&self.target);
        if bite <= 0.0 {
            return;
        }
        let faster = self.fed_faster(m);
        let (mut all, mut raised) = (self.bite, self.raised);
        self.samples((i, from, m), read, planned, |ratio, seconds| {
            let k = band(ratio / bite);
            if let Some(s) = all.get_mut(k) {
                *s += seconds;
            }
            if faster && let Some(s) = raised.get_mut(k) {
                *s += seconds;
            }
        });
        (self.bite, self.raised) = (all, raised);
    }

    /// The stretch gathered so far, if any, judged and added in.
    fn flush(&mut self, stretch: &mut Option<Stretch>, moves: &[Move], rate: f64) {
        let Some(st) = stretch.take() else { return };
        if st.seconds <= 0.0 || rate <= 0.0 {
            return;
        }
        let share = st.removed / (st.seconds / 60.0) / rate;
        let band = Work::of(share);
        if let Some(w) = WORKS
            .iter()
            .position(|&b| b == band)
            .and_then(|k| self.work.get_mut(k))
        {
            w.add(st.seconds, st.removed);
        }
        if self.hardest.is_none_or(|h| share > h.value) {
            let at = (st.first + st.last) / 2;
            self.hardest = Some(Most {
                at,
                point: moves.get(at).map_or(DVec3::ZERO, |m| m.to),
                value: share,
            });
        }
    }

    /// The material removed, over the target removal rate, over the time
    /// taken: at the feeds asked, or, `on_machine`, on the machine it is
    /// generated for.
    /// Nothing where it took no time or the target is nothing.
    pub fn efficiency(&self, on_machine: bool) -> Option<f64> {
        let seconds = if on_machine {
            self.machine?
        } else {
            self.seconds
        };
        let rate = self.target.rate();
        (seconds > 0.0 && rate > 0.0).then(|| self.removed / (rate * seconds / 60.0))
    }

    /// The time the bands are of: on the machine where there is one, else at
    /// the feeds asked.
    pub fn time(&self) -> f64 {
        self.machine.unwrap_or(self.seconds)
    }

    /// Its largest cross-section over the target's.
    pub fn section_share(&self) -> f64 {
        let t = self.target.section();
        match self.section {
            Some(s) if t > 0.0 => s.value / t,
            _ => 0.0,
        }
    }

    /// Whether the raster it was read at is as fine as its load asks
    /// ([`Target::raster`]): where it is not, the first requirement is not
    /// known.
    pub fn limit_known(&self) -> bool {
        self.raster <= self.target.raster() * (1.0 + 1.0e-6)
    }

    /// Whether no move cut more than the limit's cross-section, by more than
    /// the raster tells.
    pub fn within_limit(&self) -> bool {
        self.over_limit == 0
    }

    /// Whether it left nothing the tool could reach.
    pub fn complete(&self) -> bool {
        self.left.1 <= 0.0 && self.left.0 <= 0.0
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss
)]
mod tests;
