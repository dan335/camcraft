//! 3D spiral finishing: one continuous spiral over the surface of places the
//! tool's tip can be, with no link between its turns, its turns following
//! the surface's own edges where they are near them and changing shape
//! gradually between.
//!
//! # How the pieces fit, in the order they happen
//!
//! - **The ground** ([`ground`](crate::strategy::ground)), built once: the
//!   surface of places the tool's tip can be, walls and the flank beside the
//!   part faces of it, cut at the Bottom. Where the tool rolls over a sharp
//!   edge along a strip, and a band of the ground lies between two such
//!   strips, ring-shaped, it is a rim flat; the ground is cut again at the
//!   flats' two borders alone ([`Ground::split`]), so that it is a chain of
//!   bands one inside the next: from the outside in, the ground from the
//!   Bottom over the rolling strip to the flat's outer border, the flat, and
//!   the ground from its inner border over the inner strip, down the inside
//!   wall and over the floor. The strips are crossed, not edges.
//! - **The blend in each band** ([`camcraft_geom::spiral_blend`]). On a ring, the
//!   field nought on its inner border and one on its outer and harmonic
//!   between; on the disc at the chain's middle, nought on its border with a
//!   uniform source, one smooth peak. Their level lines follow both borders
//!   and change shape gradually between, and round the peak are ovals.
//!   Counted on the band's own triangles, a ring's has no highest or lowest
//!   point or saddle inside it, the disc's one highest: anything else is a
//!   false peak, and refused. What is inside the disc's last turn, where its
//!   turns are each one closed loop, is its one peak, however many highest
//!   points its vertices make of it there.
//! - **The turns** ([`camcraft_geom::spiral_blend::slope_turns`]): the count
//!   of turns as a function of each blend, rising by one where the blend's
//!   lines are a stepover apart at their widest, which is where its slope is
//!   least along them, found in one sweep over the band's triangles; a whole
//!   number of turns to a band, so the stepover is a maximum and where a
//!   band is narrow the turns close up. Each must be one closed loop.
//! - **One spiral** ([`camcraft_geom::spiral_blend::spiral`]). The levels relabelled
//!   count turns, joined across the chain at the borders the bands share;
//!   less the fraction of a revolution round the floor's peak, seen from
//!   above, the count's whole-number line is one curve that moves out one
//!   turn a revolution, with no hand-over between turns. The path is the
//!   last oval round the peak, the spiral, and once round along the edge of
//!   the area, the Bottom's cut.
//! - **The stepover a maximum of the spiral.** Between two turns the spiral
//!   is the line of a level between theirs, and where the step from one turn
//!   to the next changes quickly, as at the foot of a steep wall, it can be
//!   farther from itself a revolution before than any two turns are. Every
//!   point of it, smoothed, is measured against it a revolution before, and
//!   where it is farther than the stepover the count of turns is made
//!   steeper there, by as much as it is too wide, and the spiral drawn
//!   again, until it is within a hundredth of the stepover everywhere, in
//!   [`ROUNDS`] rounds at the most: the levels' own rule, measured on what
//!   is cut. Before that the count is made gentler where the spiral is
//!   nearer itself than the stepover all across a step between two turns
//!   and its band is saved a whole turn by it, [`EASINGS`] times at the
//!   most: the slope's count is a bound, a few hundredths over what the
//!   stepover asks.
//! - **Smoothed and laid.** The spiral, straight within each triangle of the
//!   surface and turning where it crosses an edge, is smoothed within a
//!   fiftieth of the stepover of where it lay, then laid on the part as
//!   Scallop's rings are ([`guided`]): each point a true tool position, a
//!   level move at its height round a wall, a drop on gentle ground, every
//!   move refined to the tolerance and kept out of the part by the exact
//!   check. Where the check refuses a move the spiral is broken there, and
//!   the linker joins the pieces.
//! - **A spiral for each separate ground.** Where the ground is in pieces
//!   not joined to one another, as two copies of a part on a sheet or two
//!   bosses above the Bottom, each piece is a chain of its own and is cut as
//!   its own spiral, exactly as it would be alone ([`chains`]): first the one
//!   whose centre is nearest the area's least corner, then each next the one
//!   that starts nearest where the last ended ([`in_order`]), the linker
//!   joining one to the next.
//!
//! # What it refuses
//!
//! A piece of ground that is not such a chain ([`Refusal`]): a floor with
//! more than one peak, a blend with a false peak or a saddle, a band that is
//! neither a ring nor a disc, a level that is not one closed loop, bands
//! joined to one another that do not make one chain. Each is said plainly,
//! and nothing is guessed; one piece refused refuses the whole operation, and
//! nothing is cut in part.

use std::collections::HashMap;

use camcraft_geom::contour::Region;
use camcraft_geom::isoline::IsoLine;
use camcraft_geom::spiral_blend::{self as gb, End, Kind, Shape, SpiralBand};
use camcraft_geom::trigrid::TriSurface;
use camcraft_toolpath::control::Watch;
use camcraft_toolpath::cutter::surfaces::Seat;
use camcraft_toolpath::path::rate::{Rate, RatedPath};
use camcraft_toolpath::path::toolpath::Move;
use glam::{DVec2, DVec3};
use rayon::prelude::*;

use crate::strategy::ground::{self, Ground};
use crate::strategy::lay::LayReport;
use crate::strategy::{GroundFaults, StrategyError, check};

mod path;

/// The most steps the solve of a blend takes: far past what a band of a
/// million vertices needs.
const MAX_ITERATIONS: u32 = 200_000;

/// How to lay out the spiral.
#[derive(Debug, Clone, PartialEq)]
pub struct Spiral3dParams {
    /// The most two neighbouring turns are apart along the surface, in
    /// millimetres.
    pub stepover: f64,
    /// Chordal tolerance along the spiral, in millimetres.
    pub tolerance: f64,
    /// Largest Z drop, in millimetres, that may be cut rather than linked.
    pub max_cut_step: f64,
    /// From the middle out; else from the outside in, the same path the
    /// other way.
    pub outward: bool,
    /// Whether it goes anticlockwise round, seen from above, as it is cut.
    pub anticlockwise: bool,
    /// The lowest the surface goes: the operation's Bottom, where it is cut.
    pub bottom: f64,
    /// The most grid nodes the ground may have; past it the grid is
    /// coarsened.
    pub max_nodes: u32,
    /// The most rounds a spiral's count of turns is made steeper in.
    pub rounds: u32,
    /// The most turns a band's count is fitted to.
    pub most_turns: usize,
    /// What it tells how far it has got, and asks whether to stop.
    pub watch: Watch,
}

impl Default for Spiral3dParams {
    fn default() -> Self {
        Self {
            stepover: 0.5,
            tolerance: 0.01,
            max_cut_step: 0.5,
            outward: true,
            anticlockwise: true,
            bottom: f64::NEG_INFINITY,
            max_nodes: 1 << 23,
            rounds: ROUNDS,
            most_turns: gb::MAX_TURNS,
            watch: Watch::default(),
        }
    }
}

/// What laying out the spirals found: one for each separate piece of ground,
/// in the order they are cut.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spiral3dReport {
    /// Passes cut: one a spiral, but where the check of a move broke one.
    pub passes: u64,
    /// Lattice nodes the tool was dropped at: what the node budget counts.
    pub nodes: u64,
    /// Vertices of the surface built over them.
    pub vertices: u64,
    /// Their spacing, in millimetres.
    pub pitch: f64,
    /// Whether the grid was coarsened to stay within its budget.
    pub coarsened: bool,
    /// The stepover asked for, in millimetres.
    pub stepover: f64,
    /// What went wrong building the surface and cutting the two grounds the
    /// bands are of from it.
    pub faults: GroundFaults,
    /// What laying the spirals on the part found.
    pub sweep: LayReport,
    /// Each spiral, in the order cut: one for each separate piece of ground.
    pub spirals: Vec<SpiralFound>,
}

impl Spiral3dReport {
    /// Each spiral, in the order cut, with what it is called where the
    /// operation has more than one: "spiral k of n"; none where it has one.
    pub fn named(&self) -> impl Iterator<Item = (Option<String>, &SpiralFound)> {
        let n = self.spirals.len();
        self.spirals
            .iter()
            .enumerate()
            .map(move |(k, s)| ((n > 1).then(|| format!("spiral {} of {n}", k + 1)), s))
    }
}

/// What laying out one spiral found: the spiral over one separate piece of
/// ground.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpiralFound {
    /// Passes cut: one, but where the check of a move broke the spiral.
    pub passes: u64,
    /// The bands of its chain, from the middle out.
    pub bands: u64,
    /// Rim flats among them.
    pub flats: u64,
    /// How many revolutions the spiral makes.
    pub revolutions: f64,
    /// How far the spiral as laid on the part is from itself a revolution
    /// before, the nearest and the farthest, in millimetres: the farthest no
    /// more than the stepover, to a hundredth of it, but where the count of
    /// turns could not be made steep enough in [`ROUNDS`] rounds, or where
    /// laying left the spiral as drawn, which no closer turn mends; infinite
    /// where a place has none of it within [`FAR`] stepovers.
    pub apart: (f64, f64),
    /// The farthest of those only where the spiral as laid lies on the
    /// spiral as drawn, and of the spiral as drawn: what the count of turns
    /// answers for.
    pub held: f64,
    /// How many times the count of turns was made steeper where the spiral
    /// was farther than the stepover from itself a revolution before, and
    /// it was drawn again: those kept, one that brought it no nearer thrown
    /// away.
    pub rounds: u32,
    /// Where the floor's peak is, the spiral's centre; none where the chain
    /// ends in a ring.
    pub peak: Option<DVec3>,
    /// Pieces of the count's whole-number lines that are not on the spiral,
    /// and are not cut: none where the surface is a chain.
    pub off_spiral: u64,
    /// A place on the first of them.
    pub off_spiral_at: Option<DVec3>,
    /// Places where the spiral, as laid on the part, goes back round its
    /// centre: each a run of moves along which the fraction of a revolution
    /// falls.
    pub backward: u64,
    /// The first of them, along the spiral from its middle.
    pub backward_at: Option<DVec3>,
    /// Moves that turn more than [`SHARP`] from the move before, but within
    /// two stepovers of the peak, where the turns are tight by nature.
    pub sharp: u64,
    /// The sharpest, in degrees, and where.
    pub sharpest: Option<(f64, DVec3)>,
    /// Bands whose flips to Delaunay stopped at their bound, the blend
    /// solved on a triangulation not every edge of which is Delaunay.
    pub flips_bounded: u64,
}

impl SpiralFound {
    /// Whether the spiral is farther from itself a revolution before than
    /// `stepover`, the one asked for, by more than a hundredth of it
    /// somewhere.
    pub fn too_wide(&self, stepover: f64) -> bool {
        self.apart.1 > (1.0 + WITHIN) * stepover
    }

    /// What it says of the spiral, cut at `stepover`, that is not the one
    /// even spiral asked for, each worded once for the run's warnings and
    /// the checks, its lengths and places in `u`.
    pub fn said(&self, stepover: f64, u: camcraft_job::say::Lengths) -> Vec<Said> {
        let place = |p: DVec3| u.xyz(p);
        let mut out = Vec::new();
        let mut say = |what, summary: String, detail: &str, at| {
            out.push(Said {
                what,
                summary,
                detail: detail.into(),
                at,
            });
        };
        if let Some((angle, at)) = self.sharpest.filter(|_| self.sharp > 0) {
            say(
                Saying::Sharp,
                format!(
                    "The 3D spiral turns sharply in {}, most by {angle:.0}° at {}.",
                    camcraft_job::say::many(self.sharp, "place", "places"),
                    place(at)
                ),
                "It does so where it crosses an edge of the model, and the machine slows down \
                 there.",
                Some(at),
            );
        }
        if self.too_wide(stepover) {
            say(
                Saying::TooWide,
                if self.apart.1.is_finite() {
                    format!(
                        "The 3D spiral's turns are up to {} apart, more than its {} stepover.",
                        u.len(self.apart.1, 3),
                        u.len(stepover, 3)
                    )
                } else {
                    format!(
                        "The 3D spiral's turns are more than {} apart in places, and its \
                         stepover is {}.",
                        u.len(FAR * stepover, 3),
                        u.len(stepover, 3)
                    )
                },
                &if self.held > (1.0 + WITHIN) * stepover && self.rounds == 0 {
                    "Its turns could not be brought closer together there.".into()
                } else if self.held > (1.0 + WITHIN) * stepover {
                    format!(
                        "Its turns were drawn closer {} and are still that far apart in places. \
                         A smaller stepover leaves less.",
                        camcraft_job::say::times(self.rounds)
                    )
                } else {
                    "This happens where the tool cannot follow the surface evenly, as at the \
                     bottom of a narrow slot. A smaller stepover does not change it."
                        .into()
                },
                None,
            );
        }
        let first = |at: Option<DVec3>| {
            at.map_or(String::new(), |p| format!(", the first at {}", place(p)))
        };
        if self.off_spiral > 0 {
            say(
                Saying::OffSpiral,
                format!(
                    "{} of the 3D spiral's turns could not be joined into it{}.",
                    camcraft_job::say::many(self.off_spiral, "piece", "pieces"),
                    first(self.off_spiral_at)
                ),
                "Those places are not finished.",
                self.off_spiral_at,
            );
        }
        if self.backward > 0 {
            say(
                Saying::Backward,
                format!(
                    "The 3D spiral goes back round its middle in {}{}.",
                    camcraft_job::say::many(self.backward, "place", "places"),
                    first(self.backward_at)
                ),
                "It is not one even spiral there.",
                self.backward_at,
            );
        }
        if self.passes > 1 {
            say(
                Saying::Pieces,
                format!("The 3D spiral is cut in {} pieces.", self.passes),
                "The check that keeps the tool out of the model broke it up, and the pieces are \
                 linked.",
                None,
            );
        }
        out
    }
}

/// Which of the things a 3D spiral says of itself one is
/// ([`SpiralFound::said`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saying {
    /// It turns sharply where it crosses an edge.
    Sharp,
    /// It is farther from itself a revolution before than the stepover.
    TooWide,
    /// Pieces of its turns are not on it.
    OffSpiral,
    /// It goes back round its middle.
    Backward,
    /// The check of its moves broke it into pieces.
    Pieces,
}

/// One thing a 3D spiral says of itself: which, what, why, and the place it
/// is said of, where it is of one.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    /// Which.
    pub what: Saying,
    /// What, in a line.
    pub summary: String,
    /// Why, or what it means.
    pub detail: String,
    /// Where, in the setup's coordinates.
    pub at: Option<DVec3>,
}

/// How many times at the most the count of turns is made steeper and the
/// spiral drawn again.
pub const ROUNDS: u32 = 8;

/// How many times at the most the count of turns is made gentler, where
/// that saves a band a whole turn, and the spiral drawn again, before it is
/// made steeper at all.
pub const EASINGS: u32 = 2;

/// How far past the stepover, as a share of it, the spiral may be measured
/// from itself a revolution before: what the turns are closed in on to, a
/// hundredth, which is what the measuring can tell.
const WITHIN: f64 = gb::WITHIN;

/// A move turning more than this from the one before, in degrees, is a sharp
/// turn, said: where the spiral crosses an edge of the part that is no flat
/// between two strips, it turns with it.
pub const SHARP: f64 = 30.0;

/// Why a 3D spiral cannot cut the surface it is given: it is no chain of
/// ring-shaped bands one inside the next ending in one with one peak, or in
/// a ring.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Refusal {
    /// The floor's blend has more than one peak: two deep places or more.
    #[error(
        "the floor has {count} peaks, at {}: one spiral goes round one; cut each with a \
         boundary of its own",
        places(at)
    )]
    Peaks {
        /// How many.
        count: usize,
        /// Where, the first few.
        at: Vec<DVec3>,
    },
    /// A blend has highest or lowest points or saddles where it should have
    /// none.
    #[error(
        "the blend over band {band} has {peaks} false peak(s) and {saddles} saddle(s), at {}: \
         its turns would not each be one closed loop",
        places(at)
    )]
    FalsePeaks {
        /// Which band, from the middle out, from one.
        band: usize,
        /// Highest and lowest points it should not have.
        peaks: usize,
        /// Saddles, and vertices whose neighbours are not ordered round them.
        saddles: usize,
        /// Where, the first few.
        at: Vec<DVec3>,
    },
    /// A band is neither a ring nor a disc.
    #[error(
        "a band of the surface near {} has {borders} border(s) and Euler number {euler}: a 3D \
         spiral cuts ring-shaped bands and one disc",
        places(std::slice::from_ref(at))
    )]
    Band {
        /// How many borders it has.
        borders: usize,
        /// Its Euler number.
        euler: i64,
        /// A place on it.
        at: DVec3,
    },
    /// A band could not be blended.
    #[error("a band of the surface cannot be blended: {0}")]
    Unblended(String),
    /// The bands of one piece of ground do not make one chain from the
    /// middle out.
    #[error(
        "the {bands} band(s) of the surface near {}, {discs} of them disc(s), joined to one \
         another, do not make one chain, each inside the next: {why}",
        places(std::slice::from_ref(at))
    )]
    Chain {
        /// How many bands the piece has.
        bands: usize,
        /// How many of them discs.
        discs: usize,
        /// What breaks the chain.
        why: &'static str,
        /// A place on the piece.
        at: DVec3,
    },
    /// A blend's solve did not settle within its bound.
    #[error("the blend over band {band} did not settle in {iterations} steps")]
    Unsettled {
        /// Which band, from the middle out, from one.
        band: usize,
        /// The steps it took.
        iterations: u32,
    },
    /// A turn is not one closed loop.
    #[error(
        "turn {turn} of band {band} is {lines} line(s), not one closed loop, near {}",
        places(std::slice::from_ref(at))
    )]
    Level {
        /// Which band, from the middle out, from one.
        band: usize,
        /// Which of its turns, from its inner border, from nought.
        turn: usize,
        /// How many lines it is.
        lines: usize,
        /// A place on it.
        at: DVec3,
    },
    /// A band has no border to start its turns from, or to end them at.
    #[error(
        "band {band} of the surface has no border {border} to follow, near {}",
        places(std::slice::from_ref(at))
    )]
    Border {
        /// Which band, from the middle out, from one.
        band: usize,
        /// Which of its borders, from nought.
        border: usize,
        /// A place on the band.
        at: DVec3,
    },
    /// No turn beyond one could be found within the stepover.
    #[error("the turns of band {band} stop at turn {turn}, short of its far border")]
    Stuck {
        /// Which band, from the middle out, from one.
        band: usize,
        /// The last turn found.
        turn: usize,
    },
    /// The count of turns, fitted to the spiral as drawn, would pass the
    /// most turns a band holds.
    #[error(
        "the turns of band {band}, fitted to the spiral as drawn, would be more than a band can hold"
    )]
    TooManyTurns {
        /// Which band, from the middle out, from one.
        band: usize,
    },
    /// The count's lines have no end to follow.
    #[error("the count of turns makes no spiral: none of its lines has an end")]
    NoSpiral,
}

/// `n` as a count in a report.
fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// `at` as a list of places, to a hundredth.
fn places(at: &[DVec3]) -> String {
    at.iter()
        .map(|p| format!("({:.2}, {:.2}, {:.2})", p.x, p.y, p.z))
        .collect::<Vec<_>>()
        .join(", ")
}

/// How many places a refusal names at most.
const NAMED: usize = 4;

/// The 3D spiral over `area`, where the tool's centre may go: one for each
/// separate piece of ground ([`chains`]), in the order [`in_order`] gives.
///
/// Each spiral is one [`MoveRole::Cut`] pass after a [`MoveRole::Link`] onto
/// its first point, for the linker to resolve, or more where the check of a
/// move broke it, in the order they are cut.
///
/// [`MoveRole::Cut`]: camcraft_toolpath::path::toolpath::MoveRole::Cut
/// [`MoveRole::Link`]: camcraft_toolpath::path::toolpath::MoveRole::Link
pub fn spiral_3d_finish(
    seat: &Seat<'_>,
    area: &Region,
    params: &Spiral3dParams,
) -> Result<(RatedPath, Spiral3dReport), StrategyError> {
    check("stepover", params.stepover)?;
    check("tolerance", params.tolerance)?;
    check("max_cut_step", params.max_cut_step)?;
    let mut report = Spiral3dReport {
        stepover: params.stepover,
        ..Default::default()
    };
    let Some(bounds) = area.bounds() else {
        return Ok((RatedPath::new(), report));
    };
    let watch = params.watch.part(0.0, 0.3);
    let asked = ground::Asked {
        stepover: params.stepover,
        tolerance: params.tolerance,
        bottom: params.bottom,
        max_nodes: params.max_nodes,
        watch: &watch,
        // Its outermost turn follows the ground's edge, so the edge is the
        // boundary's own line where the boundary crosses the part.
        to_boundary: true,
        coarse: Some(FLAT_SHARE * params.stepover),
    };
    // Its stages timed on its watch's timer (decision 0126).
    let timer = params.watch.timer();
    let sampled = Ground::sampled(seat, area, bounds, &asked)?;
    let s = sampled.sampling;
    (
        report.nodes,
        report.vertices,
        report.pitch,
        report.coarsened,
    ) = (s.nodes, s.vertices, s.pitch, s.coarsened);
    params.watch.check()?;
    let flats = timer.time("flats", || sampled.flats());
    params.watch.check()?;
    let (flat, rest) = sampled.split(seat, area, &asked, &flats)?;
    report.faults = GroundFaults {
        halvings_bounded: flat.faults().halvings_bounded + rest.faults().halvings_bounded,
        ..flat.faults()
    };
    params.watch.report(0.35);
    let grounds = [&flat, &rest];
    let mut chains = timer.time("chains", || chains(&grounds))?;
    params.watch.check()?;
    // Round a spiral's middle its band is cut as fine as the turns there
    // need, down to the lattice's own triangles.
    let fineness = asked.coarse.map(|error| gb::Fineness {
        error,
        least: (1.0 + 1e-9) * std::f64::consts::SQRT_2 * s.pitch,
    });
    let share = |k: usize| f64::from(u32::try_from(k).unwrap_or(u32::MAX));
    let n = share(chains.len());
    let mut cut: Vec<Spiral> = Vec::with_capacity(chains.len());
    for (i, chain) in chains.iter_mut().enumerate() {
        let mut found = SpiralFound {
            bands: count(chain.len()),
            flats: count(chain.iter().filter(|l| l.ground == 0).count()),
            ..Default::default()
        };
        params.watch.check()?;
        let mut solved = solved(&grounds, chain, (params.stepover, &params.watch), fineness)?;
        let chain = &*chain;
        params.watch.check()?;
        params.watch.report(0.35 + (0.65 * share(i) + 0.35) / n);
        let (path, centre) = path::cut(
            seat,
            &grounds,
            (chain, &mut solved),
            params,
            (&mut found, &mut report.sweep),
        )?;
        found.flips_bounded = count(solved.iter().filter(|s| s.flips_bounded).count());
        cut.push(Spiral {
            path,
            found,
            centre,
        });
    }
    let mut path = RatedPath::new();
    for i in in_order(&cut, bounds.0) {
        let Some(spiral) = cut.get(i) else { continue };
        path.append_path(&spiral.path)?;
        report.passes += spiral.found.passes;
        report.spirals.push(spiral.found.clone());
    }
    params.watch.report(1.0);
    Ok((path, report))
}

/// How many stepovers from a place the spiral a revolution before is looked
/// for within.
const FAR: f64 = 2.0;

/// The share of the stepover the surface is flat to across a square of the
/// lattice kept whole.
const FLAT_SHARE: f64 = 0.05;

/// One spiral as cut: its path, what was found of it, and the centre it goes
/// round, seen from above.
struct Spiral {
    path: RatedPath,
    found: SpiralFound,
    centre: DVec2,
}

impl Spiral {
    /// Where it starts and where it ends, seen from above: its centre where
    /// it cut nothing.
    fn ends(&self) -> (DVec2, DVec2) {
        let moves = self.path.moves();
        let at = |m: Option<&Move<Rate>>| m.map_or(self.centre, |m| m.to.truncate());
        (at(moves.first()), at(moves.last()))
    }
}

/// The order `spirals` are cut in, fixed by where they are alone: first the
/// one whose centre is nearest `corner`, the area's least, then each next
/// the one whose start is nearest where the last one ended, all seen from
/// above; of two as near, the first found.
fn in_order(spirals: &[Spiral], corner: DVec2) -> Vec<usize> {
    let mut left: Vec<usize> = (0..spirals.len()).collect();
    let mut order = Vec::with_capacity(left.len());
    let mut from: Option<DVec2> = None;
    while !left.is_empty() {
        let gap = |i: usize| {
            spirals.get(i).map_or(f64::INFINITY, |s| match from {
                None => s.centre.distance(corner),
                Some(end) => s.ends().0.distance(end),
            })
        };
        // The first of the nearest: `left` is in the order found.
        let Some((k, _)) = left
            .iter()
            .map(|&i| gap(i))
            .enumerate()
            .reduce(|a, b| if b.1 < a.1 { b } else { a })
        else {
            break;
        };
        let i = left.remove(k);
        from = spirals.get(i).map(|s| s.ends().1);
        order.push(i);
    }
    order
}

/// A band of the chain: which ground it is of (0 the flats', 1 the rest),
/// the band, and its inner border, where its blend is nought.
struct Link {
    ground: usize,
    band: SpiralBand,
    zero: usize,
    /// What was cut finer of its ground's mesh round its blend's peak, the
    /// band then a band of the mesh so cut ([`gb::finer_round_peak`]).
    finer: Option<gb::Finer>,
}

impl Link {
    /// The triangle of its ground's mesh that triangle `t` of its band lies
    /// in: itself, but where the band was cut finer.
    fn on_ground(&self, t: u32) -> u32 {
        self.finer.as_ref().map_or(t, |f| f.within(t))
    }

    /// Whether its band is the disc at the chain's middle.
    fn is_disc(&self) -> bool {
        self.band.shape() == Shape::Disc
    }

    /// Its outer border, which the next band is joined at; the disc's one.
    fn far(&self) -> usize {
        if self.is_disc() {
            self.zero
        } else {
            1 - self.zero
        }
    }

    /// Its border `k` as a line, the `band_no`th band from the middle: a
    /// ring has two and the disc one, as [`chains`] keeps them.
    fn border_line(&self, k: usize, band_no: usize) -> Result<IsoLine, Refusal> {
        self.band.border_line(k).ok_or(Refusal::Border {
            band: band_no,
            border: k,
            at: self.band.places.first().copied().unwrap_or_default(),
        })
    }
}

/// A place by its bits, which two bands' borders share exactly.
type Key = (u64, u64, u64);

fn key(p: DVec3) -> Key {
    (p.x.to_bits(), p.y.to_bits(), p.z.to_bits())
}

/// The bands of `grounds` as chains, one for each separate piece of ground,
/// in the order the pieces' first bands are found. Two bands are joined
/// where a border of the one is, point for point, a border of the other, as
/// the flats' and the rest's are ([`Ground::split`]); a piece is the bands
/// joined to one another. Each piece's bands are one chain, each inside the
/// next, from the middle out: the disc first where there is one, its border
/// its inner one; where there is none, the ring whose free border is the
/// smaller seen from above, from it. A piece that is no such chain refuses
/// the whole: nothing is cut in part.
fn chains(grounds: &[&Ground]) -> Result<Vec<Vec<Link>>, Refusal> {
    let mut bands: Vec<(usize, SpiralBand)> = Vec::new();
    for (g, ground) in grounds.iter().enumerate() {
        for band in ground.bands() {
            let band = band
                .clone()
                .map_err(|e| Refusal::Unblended(e.to_string()))?;
            if band.shape() == Shape::Other {
                return Err(Refusal::Band {
                    borders: band.borders.len(),
                    euler: band.euler,
                    at: band.places.first().copied().unwrap_or_default(),
                });
            }
            bands.push((g, band));
        }
    }
    chained(bands)
}

/// `bands`, each a ring or a disc and the ground it is of, as [`chains`]
/// has them.
fn chained(bands: Vec<(usize, SpiralBand)>) -> Result<Vec<Vec<Link>>, Refusal> {
    // Which band and border each border vertex's place is on.
    let mut on: HashMap<Key, Vec<(usize, usize)>> = HashMap::new();
    for (i, (_, b)) in bands.iter().enumerate() {
        for (k, ring) in b.borders.iter().enumerate() {
            for &v in ring {
                on.entry(key(b.place(v))).or_default().push((i, k));
            }
        }
    }
    let joined = |i: usize, k: usize| -> Option<(usize, usize)> {
        let (_, b) = bands.get(i)?;
        let ring = b.borders.get(k)?;
        let first = ring.first().map(|&v| key(b.place(v)))?;
        on.get(&first)?.iter().copied().find(|&(j, l)| {
            j != i
                && ring.iter().all(|&v| {
                    on.get(&key(b.place(v)))
                        .is_some_and(|at| at.contains(&(j, l)))
                })
        })
    };
    // The pieces: each band's lowest-numbered band joined to it, through
    // others or not.
    let mut piece: Vec<usize> = (0..bands.len()).collect();
    let root = |piece: &[usize], mut i: usize| {
        while let Some(&up) = piece.get(i).filter(|&&up| up != i) {
            i = up;
        }
        i
    };
    for (i, (_, b)) in bands.iter().enumerate() {
        for k in 0..b.borders.len() {
            if let Some((j, _)) = joined(i, k) {
                let (a, c) = (root(&piece, i), root(&piece, j));
                if let Some(up) = piece.get_mut(a.max(c)) {
                    *up = a.min(c);
                }
            }
        }
    }
    let mut pieces: Vec<Vec<usize>> = Vec::new();
    let mut of: HashMap<usize, usize> = HashMap::new();
    for i in 0..bands.len() {
        let r = root(&piece, i);
        let p = *of.entry(r).or_insert_with(|| {
            pieces.push(Vec::new());
            pieces.len() - 1
        });
        if let Some(members) = pieces.get_mut(p) {
            members.push(i);
        }
    }
    let orders = pieces
        .iter()
        .map(|members| chain_of(&bands, members, &joined))
        .collect::<Result<Vec<_>, _>>()?;
    let mut taken: Vec<Option<(usize, SpiralBand)>> = bands.into_iter().map(Some).collect();
    Ok(orders
        .into_iter()
        .map(|order| {
            order
                .into_iter()
                .filter_map(|(i, zero)| {
                    let (ground, band) = taken.get_mut(i)?.take()?;
                    Some(Link {
                        ground,
                        band,
                        zero,
                        finer: None,
                    })
                })
                .collect()
        })
        .collect())
}

/// The bands `members` of `bands`, one piece of ground, joined as `joined`
/// finds, as one chain from the middle out: each band and its inner border.
fn chain_of(
    bands: &[(usize, SpiralBand)],
    members: &[usize],
    joined: &impl Fn(usize, usize) -> Option<(usize, usize)>,
) -> Result<Vec<(usize, usize)>, Refusal> {
    let count = members.len();
    let is_disc = |i: usize| bands.get(i).is_some_and(|(_, b)| b.shape() == Shape::Disc);
    let discs = members.iter().filter(|&&i| is_disc(i)).count();
    let refuse = |why| Refusal::Chain {
        bands: count,
        discs,
        why,
        at: members
            .first()
            .and_then(|&i| bands.get(i))
            .and_then(|(_, b)| b.places.first().copied())
            .unwrap_or_default(),
    };
    if discs > 1 {
        return Err(refuse("there is more than one disc"));
    }
    let start = match members.iter().copied().find(|&i| is_disc(i)) {
        Some(d) => (d, 0),
        None => {
            // A free border of a ring: the chain's inner end is the smaller.
            let free: Vec<(usize, usize, f64)> = members
                .iter()
                .flat_map(|&i| (0..2).map(move |k| (i, k)))
                .filter(|&(i, k)| joined(i, k).is_none())
                .map(|(i, k)| (i, k, border_area(bands, i, k)))
                .collect();
            if free.len() != 2 {
                return Err(refuse("its rings do not have two free borders"));
            }
            free.iter()
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .map(|&(i, k, _)| (i, k))
                .ok_or_else(|| refuse("its rings do not have two free borders"))?
        }
    };
    let mut order: Vec<(usize, usize)> = vec![start];
    while let Some(&(at, zero)) = order.last() {
        let far = if is_disc(at) { zero } else { 1 - zero };
        match joined(at, far) {
            Some((next, _)) if order.iter().any(|&(o, _)| o == next) => {
                return Err(refuse("a band is joined round to one inside it"));
            }
            Some((next, k)) => {
                if is_disc(next) {
                    return Err(refuse("the disc is not at the middle"));
                }
                order.push((next, k));
            }
            None => break,
        }
    }
    if order.len() != count {
        return Err(refuse("some bands are not on the chain"));
    }
    Ok(order)
}

/// How much border `k` of band `i` of `bands` bounds, seen from above.
fn border_area(bands: &[(usize, SpiralBand)], i: usize, k: usize) -> f64 {
    let Some((_, b)) = bands.get(i) else {
        return 0.0;
    };
    let ring: Vec<DVec2> = b
        .borders
        .get(k)
        .into_iter()
        .flatten()
        .map(|&v| b.place(v).truncate())
        .collect();
    let n = ring.len();
    let twice: f64 = (0..n)
        .filter_map(|j| Some(ring.get(j)?.perp_dot(*ring.get((j + 1) % n)?)))
        .sum();
    0.5 * twice.abs()
}

/// A band's blend and its turns.
struct Solved {
    /// The blend at each of the band's vertices.
    values: Vec<f64>,
    /// Its turns from its inner border.
    turns: gb::Turns,
    /// Whether its flips to Delaunay stopped at their bound.
    flips_bounded: bool,
}

/// Each band of `chain` blended, its blend counted and its turns found at
/// `stepover`, each band on its own thread: nothing between them is shared,
/// so the same on any number. A disc is cut finer round its blend's peak
/// first, as `fineness` asks, where it is given. `watch` is asked whether
/// to stop before each band's blend, its finer cut and its turns, and the
/// stage `solve` is timed on its timer, each band a piece of it, its
/// blends (`blend`, with its `delaunay` and `system`), its finer cuts
/// (`finer`, with the same two), the count of its peaks (`peaks`) and its
/// turns (`turns`) metered within it.
fn solved(
    grounds: &[&Ground],
    chain: &mut [Link],
    (stepover, watch): (f64, &Watch),
    fineness: Option<gb::Fineness>,
) -> Result<Vec<Solved>, StrategyError> {
    let timer = watch.timer();
    let span = timer.start("solve");
    let (blends, finer_cuts, peaks, turning) = (
        timer.meter("solve/blend"),
        timer.meter("solve/finer"),
        timer.meter("solve/peaks"),
        timer.meter("solve/turns"),
    );
    let (in_blend, in_finer) = (timer.within("solve/blend"), timer.within("solve/finer"));
    chain
        .par_iter_mut()
        .enumerate()
        .map(|(i, link)| {
            span.busy(|| {
                let band_no = i + 1;
                let disc = link.is_disc();
                let kind = if disc {
                    Kind::Source { zero: link.zero }
                } else {
                    Kind::Between {
                        zero: link.zero,
                        one: link.far(),
                    }
                };
                watch.check()?;
                let mut blend = blends
                    .time(|| gb::blend(&link.band, kind, MAX_ITERATIONS, &in_blend))
                    .map_err(|e| Refusal::Unblended(e.to_string()))?;
                watch.check()?;
                let unsettled = |iterations: u32| Refusal::Unsettled {
                    band: band_no,
                    iterations,
                };
                if !blend.converged {
                    return Err(unsettled(blend.iterations).into());
                }
                if let (true, Some(fineness)) = (disc, fineness) {
                    let mesh = &ground_of(grounds, link, band_no)?.mesh;
                    link.finer = finer_cuts
                        .time(|| {
                            gb::finer_round_peak(
                                mesh,
                                &mut link.band,
                                &mut blend.values,
                                (fineness, MAX_ITERATIONS),
                                &in_finer,
                            )
                        })
                        .map_err(|e| Refusal::Unblended(e.to_string()))?;
                    if link.finer.as_ref().is_some_and(|finer| !finer.settled) {
                        return Err(unsettled(MAX_ITERATIONS).into());
                    }
                }
                watch.check()?;
                let link = &*link;
                let band = &link.band;
                let on_border = band.on_border();
                let shape = (&band.faces[..], &band.places[..], &on_border[..]);
                let counted =
                    peaks.time(|| shaped_as_asked(shape, (disc, None), &blend.values, band_no));
                let turns = turning.time(|| match counted {
                    Ok(()) => turned(grounds, (link, band_no), &blend.values, stepover),
                    // On the floor, counted again with its last turn, where its
                    // turns are each one loop.
                    Err(refusal) if disc => {
                        let turns = drawn(grounds, (link, band_no), &blend.values, stepover)?;
                        let last = turns.levels.last().copied();
                        if turns.stuck || one_loop_each(&turns, band_no).is_err() {
                            return Err(refusal.into());
                        }
                        shaped_as_asked(shape, (disc, last), &blend.values, band_no)
                            .map_err(|_| refusal)?;
                        Ok(turns)
                    }
                    Err(refusal) => Err(refusal.into()),
                })?;
                Ok(Solved {
                    values: blend.values,
                    turns,
                    flips_bounded: blend.flipped.bounded,
                })
            })
        })
        .collect()
}

/// The turns of `link`'s band, the `band_no`th from the middle, its blend
/// `values`, at `stepover`. Each must be one closed loop.
fn turned(
    grounds: &[&Ground],
    (link, band_no): (&Link, usize),
    values: &[f64],
    stepover: f64,
) -> Result<gb::Turns, StrategyError> {
    let turns = drawn(grounds, (link, band_no), values, stepover)?;
    if turns.stuck {
        return Err(Refusal::Stuck {
            band: band_no,
            turn: turns.levels.len().saturating_sub(1),
        }
        .into());
    }
    one_loop_each(&turns, band_no)?;
    Ok(turns)
}

/// The turns of [`turned`], not yet asked whether they reach their end or
/// are each one loop.
fn drawn(
    grounds: &[&Ground],
    (link, band_no): (&Link, usize),
    values: &[f64],
    stepover: f64,
) -> Result<gb::Turns, StrategyError> {
    let mesh = &ground_of(grounds, link, band_no)?.mesh;
    match &link.finer {
        Some(finer) => drawn_on(
            &gb::Over { base: mesh, finer },
            (link, band_no),
            values,
            stepover,
        ),
        None => drawn_on(mesh, (link, band_no), values, stepover),
    }
}

/// The ground `link`, the `band_no`th band from the middle, is of.
fn ground_of<'g>(
    grounds: &[&'g Ground],
    link: &Link,
    band_no: usize,
) -> Result<&'g Ground, StrategyError> {
    grounds.get(link.ground).copied().ok_or_else(|| {
        StrategyError::Fault(format!(
            "band {band_no} is of ground {}, and there are {}",
            link.ground,
            grounds.len()
        ))
    })
}

/// [`drawn`] on `mesh`, the surface `link`'s band is a band of.
fn drawn_on(
    mesh: &(impl TriSurface + Sync),
    (link, band_no): (&Link, usize),
    values: &[f64],
    stepover: f64,
) -> Result<gb::Turns, StrategyError> {
    let band = &link.band;
    let end = if link.is_disc() {
        End::Peak
    } else {
        End::Border(link.border_line(link.far(), band_no)?)
    };
    let spread = band.spread(mesh, values);
    Ok(gb::slope_turns(
        mesh,
        &spread,
        band,
        link.border_line(link.zero, band_no)?,
        &end,
        stepover,
    ))
}

/// Whether `values`, a blend over a band, the `band_no`th from the middle,
/// its `faces`, its vertices' `places` and whether each is `on_border`, is
/// as its shape asks, counted on its own triangles: a ring's with no
/// highest or lowest point and no saddle inside it, a `disc`'s with one
/// highest and nothing else.
///
/// On a disc whose turns are each one closed loop, `inside` is the level of
/// the last: the floor above it is the inside of that loop, the one place
/// the spiral closes in on, and what is critical there is not counted but
/// as its one highest point. Near a smooth peak the field hardly changes from
/// vertex to vertex, by less than the error the triangles there make in it,
/// so they can make two highest points and a saddle of one peak a fraction
/// of a stepover across; that is no second peak, for no turn goes round
/// either alone.
fn shaped_as_asked(
    (faces, places, on_border): (&[[u32; 3]], &[DVec3], &[bool]),
    (disc, inside): (bool, Option<f64>),
    values: &[f64],
    band_no: usize,
) -> Result<(), Refusal> {
    let at = |v: &u32| places.get(*v as usize).copied().unwrap_or_default();
    let mut c = gb::critical(faces, values, on_border);
    if let Some(last) = inside {
        // Inside the last turn, one closed loop round its top: what is there
        // is the one peak, whatever its vertices make of it.
        let value = |v: u32| values.get(v as usize).copied().unwrap_or(f64::NAN);
        let top = gb::highest(values).filter(|&t| value(t) > last && c.maxima.contains(&t));
        c.maxima.retain(|&v| value(v) <= last);
        c.maxima.splice(0..0, top);
        c.minima.retain(|&v| value(v) <= last);
        c.saddles.retain(|&(v, _)| value(v) <= last);
    }
    if disc && c.maxima.len() > 1 {
        return Err(Refusal::Peaks {
            count: c.maxima.len(),
            at: c.maxima.iter().take(NAMED).map(at).collect(),
        });
    }
    let peaks = (c.minima.len() + c.maxima.len()).saturating_sub(usize::from(disc));
    let saddles = c.saddles.len() + c.irregular.len();
    if peaks + saddles == 0 && (!disc || c.maxima.len() == 1) {
        return Ok(());
    }
    Err(Refusal::FalsePeaks {
        band: band_no,
        peaks,
        saddles,
        at: c
            .maxima
            .iter()
            .skip(usize::from(disc))
            .chain(&c.minima)
            .chain(c.saddles.iter().map(|(v, _)| v))
            .chain(&c.irregular)
            .take(NAMED)
            .map(at)
            .collect(),
    })
}

/// Whether each of `turns`, of the `band_no`th band from the middle, is one
/// closed loop.
fn one_loop_each(turns: &gb::Turns, band_no: usize) -> Result<(), Refusal> {
    match turns
        .lines
        .iter()
        .enumerate()
        .find(|(_, l)| l.len() != 1 || l.iter().any(|l| !l.closed))
    {
        None => Ok(()),
        Some((turn, lines)) => Err(Refusal::Level {
            band: band_no,
            turn,
            lines: lines.len(),
            at: lines
                .iter()
                .flat_map(|l| l.points.first())
                .map(|m| m.at)
                .next()
                .unwrap_or_default(),
        }),
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]
mod tests;
