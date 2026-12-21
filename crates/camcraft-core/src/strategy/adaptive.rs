//! Adaptive clearing: roughing in Z levels with the cutter's load held constant.
//!
//! Z-level roughing ([`crate::strategy::pocket_clearing`]) offsets the reachable region inward by
//! the stepover, so the first ring into full material is a full slot, and every
//! inside corner buries the tool. Adaptive clearing (after Todd and Dunschen's
//! adaptive clearing, 2004, and Stori and Wright's constant-engagement paths,
//! 2000) steers the tool instead: step by step, it turns toward or away from the
//! material until the width of the cut it takes square to the way it goes, read
//! from the arcs of its edge in material where the step ends, is the
//! **optimal load** ([decision 0073]). So it can take the whole flute length
//! down at once, at a light radial load, and never slot.
//!
//! [decision 0073]: ../../../../docs/decisions/0073-steer-by-the-width-of-cut.md
//!
//! # A level at a time, in two regions
//!
//! At each level there are two regions, and every step is judged by both:
//!
//! - **Allowed**: where the tool's centre may be, the complement of
//!   [`LevelReach::forbidden`], from the model. A step that would leave it turns
//!   along its edge instead, which is how walls are left exactly the stock to
//!   leave.
//! - **Uncut**: the material still standing at the level: the stock's block, less
//!   everything the tool has swept at this level. Engagement is measured against
//!   it, exactly ([`camcraft_geom::engagement`]).
//!
//! # Paths from the model, material from exact regions
//!
//! Grids are only for stock. The path is steered by the uncut region, so that
//! region is exact polygons: the stock's box, less the exact sweep of the path
//! itself. Nothing here reads the simulated stock. With rest machining, the
//! operations before it are swept exactly too, level by level, each with the
//! tool it was cut with ([`rest`]); without, an operation run after another
//! cuts air where that one cleared.
//!
//! # Getting in, and moving on
//!
//! Where the tool can stand clear of material, beside the block or in what it
//! has cleared, a pass starts at the edge of the material, with the material on
//! its climbing side. Where it cannot, as in a closed pocket, it goes down a helix
//! in the widest place, and spirals out, unless it is not to machine cavities;
//! with slot clearing, it ramps down along a slot the whole length of the
//! area's middle line instead, round it where the area is a band round an
//! island, and the passes start from its sides. A
//! pass ends when it runs out of material, or would overload the tool; the next
//! starts at the nearest edge of what is left, reached without lifting where the
//! way is clear, straight or round what stands between through what is cleared,
//! as far round as the stay-down level allows, kept the clearance off the
//! material, and lifted off the level if asked.
//!
//! # Corners, and order
//!
//! A minimum cutting radius rounds the inside corners of where the tool may be,
//! so it never turns tighter there, and leaves the material in them. Levels are
//! cut by depth, each all round before the next down, or by area: each area
//! a level splits into cleared all the way down before the next.
//!
//! # Levels, and flat areas
//!
//! Levels are evenly spaced from the top, the fewest no more than a stepdown
//! apart, so no slab is a sliver. Each is cleared on its own: the
//! slab above it was untouched when it is cut. Each flat face and peak of the
//! part adds a level on it (raised by the stock to leave down), cut after the
//! level below it, so it only removes the terrace that level left over the face.
//! A fine stepdown adds levels up each slab, and shallow areas add them where
//! the terraces are wide, cutting only there; those that would cut
//! too little depth are left out.

use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use camcraft_geom::arc::Arc;
use camcraft_geom::contour::{Contour, Indexed, Region, contour_above, polyline_length};
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::steps::bounded_count;
use camcraft_geom::timer::{Clock, Meter, Timer};
use camcraft_sim::stock::Stock;
use glam::{DVec2, DVec3, dvec3};
use rayon::prelude::*;

use crate::control::{Watch, share};
use crate::cutter::tool::{Cutter, ToolProfile};
use crate::job::CutDirection;
use crate::path::toolpath::{Facts, Lay, MoveRole, PLUNGE_RATIO, Toolpath};
use crate::setup::{SAME_FLAT_TOLERANCES, merged_highest};
use crate::strategy::levels::{
    MATERIAL_THICKNESS, SAME_LEVEL, even_slabs, sort_levels, with_fine_levels, within_most_levels,
};
use crate::strategy::reach::LevelReach;
use crate::strategy::{StrategyError, check, check_levels};

mod bits;
mod clearing;
mod clock;
mod feed;
mod guards;
mod levels;
pub mod rest;
mod steer;
mod stock;
mod tiles;
mod way;

use bits::Bits;
use clearing::Clearing;
use feed::FromCut;
pub use feed::{Fed, Speeds, feed_from_cut, with_slack};
pub use guards::{Guard, Guards};
pub use levels::{Shallow, peak_heights};
use rest::Earlier;
use stock::LevelStock;

/// The most a pass turns in one step, toward or away from the material, in
/// radians.
const MAX_TURN: f64 = FRAC_PI_4;

/// How many times a step's heading is refined toward the load asked for.
const SEARCH_ITERATIONS: usize = 14;

/// A level gives up after this many passes: bounded by construction, so a
/// pathological region cannot run away.
const MAX_PASSES: usize = 50_000;

/// A level gives up after this many steps, in all its passes together.
const MAX_STEPS: usize = 20_000_000;

/// A level gives up after this many passes in a row that clear nothing.
const MAX_FUTILE: usize = 64;

/// How to clear the material.
#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveParams {
    /// Deepest each level may be, in millimetres.
    pub stepdown: f64,
    /// The radial width of cut the tool is held to, in millimetres.
    pub optimal_load: f64,
    /// The stock it is to leave on the part's sides, in millimetres: what a
    /// finish takes off them. A piece it leaves no thicker, nor thicker than
    /// the job's tolerance, is told apart from what it left.
    pub radial_stock: f64,
    /// Cutting feed, in mm/min.
    pub feed: f64,
    /// The feed from the cut (decision 0070): each cutting move whose chip,
    /// as the steering read it, is thinner than a pass at the load takes is
    /// fed faster, as far as brings it back to that and no further, and each
    /// move its books vouch is in air at the machine's fastest. Off, or with
    /// no `machine`, every move is at its feed as set.
    pub feed_from_cut: bool,
    /// How fast the machine it is generated for may be asked to go, where its job says
    /// how it moves: nothing is fed from the cut without it.
    pub machine: Option<Speeds>,
    /// The tolerance the passes are smoothed to after they are made, in
    /// millimetres, where they are ([`fit_arcs`](crate::path::fit::fit_arcs)):
    /// a fitted move strays up to it from the moves it stands for, which a
    /// move vouched in air allows for. None where they are not smoothed.
    pub smoothing: Option<f64>,
    /// Highest level to cut at. Usually the top of the stock.
    pub top: f64,
    /// Lowest level to cut at. Usually the bottom of the part.
    pub bottom: f64,
    /// Chordal tolerance, in millimetres.
    pub tolerance: f64,
    /// Whether climbing puts the material on the tool's right, as it does with
    /// a clockwise spindle.
    pub climb_right: bool,
    /// Which way the passes cut.
    pub direction: CutDirection,
    /// The radius of the helix a closed area is entered down, as the tool's
    /// centre goes, in millimetres; zero to plunge.
    pub helix_radius: f64,
    /// The smallest the helix is made where there is no room for
    /// `helix_radius`, in millimetres: half the least helix diameter.
    /// Where not even it fits, the area is ramped into along its middle.
    pub least_helix_radius: f64,
    /// The longest link made without lifting, in millimetres.
    pub stay_down: f64,
    /// How far round what stands between a link stays down, from none, 0,
    /// straight only, to 1, as far as `stay_down` allows. A way round may be
    /// longer than straight by this much of what `stay_down` leaves.
    pub stay_down_level: f64,
    /// How far the tool stays off the material along a link it stays down
    /// for, in millimetres, but where it leaves a pass and comes to the next.
    pub stay_down_clearance: f64,
    /// How far the tool rises off the level for a link it stays down for, in
    /// millimetres. No higher than the level above.
    pub lift_height: f64,
    /// Slot clearing: a closed area is gone down into along a slot the
    /// tool's width down its middle line, ramped down it a lap at a time.
    pub slot_clearing: bool,
    /// The most a slot along an area's middle goes down in one lap, or one
    /// way along, in millimetres: the whole tool is in the material.
    pub slot_stepdown: f64,
    /// How steeply a helix goes down, in radians from level.
    pub ramp_angle: f64,
    /// The feed down a helix, in mm/min.
    pub ramp_feed: f64,
    /// The feed straight down, in mm/min: the most a slot down an area's
    /// middle goes down a minute, the tool's end cutting; along it, the
    /// cutting feed (decision 0063).
    pub plunge_feed: f64,
    /// The most a helix goes down in one turn, in millimetres; `None` for no
    /// limit but the angle.
    pub ramp_stepdown: Option<f64>,
    /// How far above the material a helix starts, in millimetres.
    pub safe_distance: f64,
    /// Extra levels, each on a flat face of the part, raised by the stock to
    /// leave down: cut after the level below each, over what it left.
    pub flats: Vec<f64>,
    /// The fine stepdown, in millimetres: levels this far apart up from
    /// each level and flat, cut as flats are ([`with_fine_levels`]); none
    /// when `None`.
    pub fine_stepdown: Option<f64>,
    /// Flat levels, `flats`, less than this below the level above their own,
    /// in millimetres, are left out.
    pub min_flat_stepdown: f64,
    /// Fine and shallow levels less than this below the level above their
    /// own, in millimetres, are left out.
    /// Every level between two a stepdown apart cuts into material standing
    /// up to the upper one.
    pub min_axial_engagement: f64,
    /// Shallow areas machined: levels added between two where the
    /// terrace between them is too wide. None when `None`.
    pub shallow: Option<Shallow>,
    /// Whether to go down into material there is no way into from the side.
    /// Off, such areas are left.
    pub machine_cavities: bool,
    /// The tightest the tool's centre may turn in an inside corner, in
    /// millimetres; none when zero.
    pub min_cutting_radius: f64,
    /// Each area cleared all the way down before the next, rather than level
    /// by level.
    pub by_area: bool,
    /// The operations before it, for rest machining: what they swept is not
    /// material. None for the stock as it starts.
    pub before: Vec<Earlier>,
    /// With rest machining, material they left thinner than this, in
    /// millimetres, is let be.
    pub ignore_less_than: f64,
    /// The material the setup starts from, where it starts from what earlier
    /// setups left ([decision 0079]): each level clears the blocks only where
    /// this has material between the level and the level above it. None for
    /// a setup that starts from its fresh blocks.
    ///
    /// [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md
    pub carried: Option<std::sync::Arc<Stock>>,
    /// What it tells how far it has got, and asks whether to stop.
    pub watch: Watch,
}

impl Default for AdaptiveParams {
    fn default() -> Self {
        Self {
            stepdown: 6.0,
            optimal_load: 0.6,
            radial_stock: 0.0,
            feed: 1500.0,
            feed_from_cut: false,
            machine: None,
            top: 0.0,
            bottom: -10.0,
            tolerance: 0.01,
            climb_right: true,
            direction: CutDirection::Climb,
            helix_radius: 2.7,
            least_helix_radius: 0.675,
            stay_down: 30.0,
            stay_down_level: 1.0,
            stay_down_clearance: 0.0,
            lift_height: 0.0,
            slot_clearing: false,
            slot_stepdown: 2.0,
            ramp_angle: 2f64.to_radians(),
            ramp_feed: 900.0,
            plunge_feed: 300.0,
            ramp_stepdown: None,
            safe_distance: 2.0,
            flats: Vec::new(),
            fine_stepdown: None,
            min_flat_stepdown: 0.0,
            min_axial_engagement: 0.0,
            shallow: None,
            machine_cavities: true,
            min_cutting_radius: 0.0,
            by_area: false,
            before: Vec::new(),
            ignore_less_than: 0.0,
            smoothing: None,
            carried: None,
            watch: Watch::default(),
        }
    }
}

impl AdaptiveParams {
    /// Whether level `z` is one of the flat levels.
    fn is_flat(&self, z: f64) -> bool {
        self.flats.iter().any(|f| (f - z).abs() < SAME_LEVEL)
    }

    /// Whether the ramp angle is one a helix or a ramp can go down at: more
    /// than level and less than straight down.
    fn ramps(&self) -> bool {
        self.ramp_angle > 0.0 && self.ramp_angle < FRAC_PI_2
    }

    /// What both ways in check of these, as each makes them: the load, the
    /// feed and the tolerance, then `levels`, from the top to the bottom,
    /// where given, then the helix's radius.
    fn check_common(&self, levels: Option<(f64, f64)>) -> Result<(), StrategyError> {
        check("optimal load", self.optimal_load)?;
        check("feed", self.feed)?;
        check("tolerance", self.tolerance)?;
        if let Some((top, bottom)) = levels {
            check_levels(top, bottom)?;
        }
        if !(self.helix_radius.is_finite() && self.helix_radius >= 0.0) {
            return Err(StrategyError::BadParameter {
                name: "helix radius",
                value: self.helix_radius,
            });
        }
        Ok(())
    }
}

/// The entry of `entries`, each a level's height and what is at it, at level
/// `z`: levels nearer than [`SAME_LEVEL`] are one level.
fn at_level<T>(entries: &[(f64, T)], z: f64) -> Option<&T> {
    entries
        .iter()
        .find(|(at, _)| (at - z).abs() < SAME_LEVEL)
        .map(|(_, t)| t)
}

/// Why a level left material the tool could reach (decision 0066).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftWhy {
    /// What was left is narrower than the tool, and no way along it took
    /// any of it.
    NoWayAlong,
    /// What was left has no way in from the side and no room to go down
    /// into it.
    NoRoom,
    /// What was left has no way in from the side, and it was not to machine
    /// cavities.
    Cavities,
    /// A bound on the level's work was reached: its passes, its steps, or
    /// passes in a row that cut nothing.
    Bound,
    /// The level ended with it left, for none of the reasons above.
    Ended,
}

impl LeftWhy {
    /// Why, in words.
    pub fn says(self) -> &'static str {
        match self {
            LeftWhy::NoWayAlong => "it is narrower than the tool, and no pass along it took any",
            LeftWhy::NoRoom => "there is no room to go down into it",
            LeftWhy::Cavities => "there is no way in from the side, and closed hollows are not cut",
            LeftWhy::Bound => "the level reached its limit on work",
            LeftWhy::Ended => "the level ended with it left",
        }
    }
}

/// What one level left that the tool could reach: worth a pass by the job's
/// tolerance, as the level judges what is (decision 0066).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leftover {
    /// The level, in millimetres.
    pub z: f64,
    /// How much, in square millimetres.
    pub area: f64,
    /// How much, near enough, in cubic millimetres: the area times how far
    /// the level is below the next level up, or the top.
    pub volume: f64,
    /// How wide it is at its widest, in millimetres.
    pub width: f64,
    /// A point in it, where it is widest.
    pub at: DVec2,
    /// Why it was left.
    pub why: LeftWhy,
    /// Left for no room to go down into it, the room the tool's centre has
    /// over it: its area in square millimetres, how wide it is at its
    /// widest and how long its middle line runs, in millimetres. Nought
    /// otherwise.
    pub room: (f64, f64, f64),
    /// The pieces it left no thicker than the stock it is to leave on the
    /// part's sides, which a finish takes, told apart and not in `area`:
    /// how many, and how much in square millimetres.
    pub within: (u64, f64),
}

/// What adaptive clearing did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AdaptiveReport {
    /// Levels that produced cutting, flat ones included.
    pub levels: u64,
    /// Of them, levels on flat faces.
    pub flat_levels: u64,
    /// Of them, levels of the fine stepdown.
    pub fine_levels: u64,
    /// Of them, levels added in shallow areas.
    pub shallow_levels: u64,
    /// Passes emitted.
    pub passes: u64,
    /// Links between passes made without lifting.
    pub stayed_down: u64,
    /// Closed areas entered down a helix, or a plunge.
    pub entries: u64,
    /// Of them, entered down a helix.
    pub helixes: u64,
    /// Of them, too narrow for a helix, ramped into along their middle.
    pub ramps: u64,
    /// Of them, first cut a slot along their middle.
    pub slots: u64,
    /// Areas with no room to go down into, left uncut.
    pub no_room: u64,
    /// Levels where closed areas were left, as it was not to machine
    /// cavities.
    pub cavities: u64,
    /// Material left in them, in square millimetres, summed over the levels.
    pub cavity_mm2: f64,
    /// Material the tool could reach but did not clear, in square millimetres,
    /// summed over the levels.
    pub left_mm2: f64,
    /// That material's volume, near enough, in cubic millimetres: what each
    /// level left times how far it is below the next level up, or the top.
    pub left_mm3: f64,
    /// Passes that ended because the next step would overload the tool.
    pub overloads: u64,
    /// How often each guard, cap and fallback changed the path, and the most
    /// the steering took on (decision 0066).
    pub guards: Guards,
    /// What each level left that the tool could reach, levels in the order
    /// they were worked.
    pub leftovers: Vec<Leftover>,
    /// How near the two nearest of its levels are, the top among them, in
    /// millimetres: none for a run of no levels.
    pub closest_levels: Option<f64>,
    /// How deep each slab is, its levels spaced evenly from the top down no
    /// more than a stepdown apart, in millimetres: the depth a side cut on a
    /// slab's own level takes at most (decision 0069). None for a run of no
    /// levels.
    pub slab: Option<f64>,
    /// What the feed from the cut made of its moves, where it was asked for
    /// and the machine it is generated for says how it moves (decision 0070).
    pub fed: Option<Fed>,
    /// The moves it fed as air, each from where it starts to where it ends.
    pub air_moves: Vec<[DVec3; 2]>,
    /// The cutting moves it fed slower, as each took more than the load
    /// along itself.
    pub slowed: Slowed,
}

/// The cutting moves fed slower than the feed set, as each took more than
/// the load along itself: so many moves, so long, and the slowest of them,
/// its feed as a share of the feed set and where it ends.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Slowed {
    /// How many moves.
    pub moves: u64,
    /// How far they go, in millimetres.
    pub length: f64,
    /// The slowest, as a share of the feed set, and where it ends.
    pub least: Option<(f64, DVec3)>,
}

impl Slowed {
    /// A move to `to`, `length` long, fed at `share` of the feed set.
    fn add(&mut self, share: f64, length: f64, to: DVec3) {
        self.moves += 1;
        self.length += length;
        if self.least.is_none_or(|(least, _)| share < least) {
            self.least = Some((share, to));
        }
    }
}

impl std::ops::AddAssign for Slowed {
    fn add_assign(&mut self, other: Self) {
        self.moves += other.moves;
        self.length += other.length;
        if let Some((share, at)) = other.least
            && self.least.is_none_or(|(least, _)| share < least)
        {
            self.least = Some((share, at));
        }
    }
}

/// The feed of a cutting move `width` wide along itself, where a pass at
/// `load` is fed at `set`: `set · load / width` where it is wider than the
/// load, so it removes no more a minute than the pass at the load, and
/// nothing (as set) where it is not. No floor: a full slot is fed at the
/// load over the tool's width of the feed set.
fn slower(set: f64, load: f64, width: f64) -> Option<f64> {
    (width > load * (1.0 + SAME_WIDTH) && load > 0.0).then(|| set * load / width)
}

/// How far over the load, as a share of it, a width counts as the load
/// still: a width counted in cells a whole number of which make the load
/// comes out a rounding over it, and a move so read is not fed slower, nor
/// counted as one that is.
const SAME_WIDTH: f64 = 1e-9;

impl std::ops::AddAssign for AdaptiveReport {
    /// Another run's report added in: every field, so one added to the
    /// report and not here does not compile.
    fn add_assign(&mut self, other: Self) {
        let Self {
            levels,
            flat_levels,
            fine_levels,
            shallow_levels,
            passes,
            stayed_down,
            entries,
            helixes,
            ramps,
            slots,
            no_room,
            cavities,
            cavity_mm2,
            left_mm2,
            left_mm3,
            overloads,
            guards,
            leftovers,
            closest_levels,
            slab,
            fed,
            air_moves,
            slowed,
        } = other;
        self.levels += levels;
        self.flat_levels += flat_levels;
        self.fine_levels += fine_levels;
        self.shallow_levels += shallow_levels;
        self.passes += passes;
        self.stayed_down += stayed_down;
        self.entries += entries;
        self.helixes += helixes;
        self.ramps += ramps;
        self.slots += slots;
        self.no_room += no_room;
        self.cavities += cavities;
        self.cavity_mm2 += cavity_mm2;
        self.left_mm2 += left_mm2;
        self.left_mm3 += left_mm3;
        self.overloads += overloads;
        self.guards += guards;
        self.leftovers.extend(leftovers);
        self.closest_levels = match (self.closest_levels, closest_levels) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        self.slab = match (self.slab, slab) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        self.air_moves.extend(air_moves);
        self.slowed += slowed;
        self.fed = match (self.fed, fed) {
            (Some(mut a), Some(b)) => {
                a += b;
                Some(a)
            }
            (a, b) => a.or(b),
        };
    }
}

/// The heights of the part's flat faces that face up: where flat area
/// detection adds a level. Found from the triangles alone, each that faces
/// within half a degree of up a flat at its middle's height; where the model
/// says what its faces are, [`flat_heights_said`](crate::setup::flat_heights_said).
pub fn flat_heights(mesh: &TriMesh, tolerance: f64) -> Vec<f64> {
    crate::setup::flat_heights_said(mesh, |_| crate::setup::Flatness::Planar, tolerance, true)
}

/// Clear material in Z levels, holding the tool's engagement constant.
///
/// `reach` gives where the tool may not be, from the model. `area` is where its
/// centre may go: past the stock's sides, so passes can start outside it, and
/// within the operation's boundary. `stocks` are the blocks of material, each
/// its footprint's corners and its top. `cutter` is the real tool, whose width
/// at each height says how much of a terrace a level below cleared.
pub fn adaptive_rough(
    reach: &mut LevelReach<'_>,
    area: &Region,
    stocks: &[(DVec2, DVec2, f64)],
    cutter: &Cutter,
    params: &AdaptiveParams,
) -> Result<(Toolpath, AdaptiveReport), StrategyError> {
    check("stepdown", params.stepdown)?;
    params.check_common(Some((params.top, params.bottom)))?;
    let radius = reach.cutter_radius();
    check("tool radius", radius)?;
    let level = LevelParams::new(params, radius);

    // Flat levels within a tenth of the tolerance of one another are one, the
    // highest, as one face's or several faces' are (`flat_heights_said`), and
    // a peak's, found from the mesh's corners, a hair from a face the model
    // says exactly: the lower would keep off the face where its triangles lie
    // that hair above it, and leave the higher a sliver of the stock over it.
    let flats = merged_highest(
        params.flats.clone(),
        params.tolerance * SAME_FLAT_TOLERANCES,
    );
    // Levels from the top down, evenly no more than a stepdown apart, each flat
    // level in the slab of the one just below it, cut after it from the
    // bottom up: those too near the level above to be worth one left out.
    // As many as reach the bottom, or refused: never cut short of it.
    within_most_levels(
        "levels",
        ((params.top - params.bottom) / params.stepdown).ceil(),
    )?;
    let mut slabs = even_slabs(params.top, params.bottom, params.stepdown, &flats);
    levels::without_thin(&mut slabs, params.top, params.min_flat_stepdown, |_| true);
    let mut slabs = match params.fine_stepdown {
        Some(fine) => with_fine_levels(slabs, params.top, fine)?,
        None => slabs,
    };
    let levels_of = |slabs: &[(f64, Vec<f64>)]| -> Vec<f64> {
        let mut all: Vec<f64> = slabs
            .iter()
            .flat_map(|(z, flats)| std::iter::once(*z).chain(flats.iter().copied()))
            .collect();
        all.sort_by(|a, b| b.total_cmp(a));
        all
    };

    // Timed as the stages `reach` and `allowed` (decision 0126).
    let timer = params.watch.timer();
    let reaching = timer.start("reach");
    // Where the tool may not be at every level, all at once: each height
    // asked once, from the top, and the levels put together in parallel.
    let zs = levels_of(&slabs);
    let mut forbidden: Vec<(f64, Region)> =
        zs.iter().copied().zip(reach.forbidden_all(&zs)?).collect();
    // Levels added where the terraces are wide, each to cut only there.
    let arc = level.arc;
    let mut zones: Vec<(f64, Region)> = Vec::new();
    if let Some(shallow) = params.shallow {
        let added = levels::shallow_levels(
            &slabs,
            params.top,
            shallow,
            reach,
            &forbidden,
            Start::of(stocks, params),
            arc,
        )?;
        for a in added {
            if let Some(slab) = slabs.iter_mut().find(|(z, _)| *z < a.z) {
                slab.1.push(a.z);
            }
            forbidden.push((a.z, a.forbidden));
            zones.push((a.z, a.zone));
        }
        for (_, fills) in &mut slabs {
            sort_levels(fills, false);
        }
    }
    // Levels between that would cut too little depth left out.
    levels::without_thin(&mut slabs, params.top, params.min_axial_engagement, |f| {
        !params.is_flat(f)
    });
    let all = levels_of(&slabs);
    forbidden.retain(|(z, _)| all.iter().any(|a| (a - z).abs() < SAME_LEVEL));
    // Where the setup's fixtures keep it out too, at the same levels: an
    // island the passes go round as they go round the part, which nothing
    // above, the levels, the flats, the terraces, sees.
    let fixtures = {
        let zs: Vec<f64> = forbidden.iter().map(|(z, _)| *z).collect();
        reach.fixtures_all(&zs)?
    };
    reaching.end();
    let allowing = timer.start("allowed");

    // What that leaves of the area, each level's own, in parallel: a shallow
    // level's only where its terraces are wide, and as far again as the
    // tool's radius to come at them from. Inside corners rounded to the
    // minimum cutting radius: an opening, kept within where the tool may be,
    // so it never turns tighter, and nothing narrower than the tool and twice
    // the radius is cut.
    let blend = params.min_cutting_radius;
    let allowed: Vec<(f64, Region)> = forbidden
        .into_par_iter()
        .enumerate()
        .map(|(i, (z, forbidden))| {
            let mut room = area.difference(&forbidden)?;
            if let Some(kept) = fixtures.as_ref().and_then(|f| f.get(i)) {
                room = kept.outside(&room)?;
            }
            if let Some(zone) = at_level(&zones, z) {
                room = room.intersection(&zone.offset(radius + params.tolerance, arc))?;
            }
            Ok((z, blended(&room, blend, arc)?))
        })
        .collect::<Result<_, StrategyError>>()?;
    allowing.end();
    clear_levels(
        Levels {
            slabs: &slabs,
            all: &all,
            allowed: &allowed,
            zones: &zones,
        },
        stocks,
        cutter,
        &level,
        params,
    )
}

/// Clear `levels`, each a height and where the tool's centre may be there,
/// the highest first, holding the tool's engagement constant: adaptive
/// clearing of levels found some other way than by slicing the part, as a 2D
/// pocket's are. Each level is a slab of its own, cleared from the one above
/// it, or `params.top` for the first, with no flat, fine or shallow levels
/// between, and is cut whole: its inside corners rounded to the minimum
/// cutting radius as [`adaptive_rough`]'s are. `stocks` and `cutter` are as
/// [`adaptive_rough`] has them; the stepdown in `params` is not read.
pub fn adaptive_clear(
    levels: &[(f64, Region)],
    stocks: &[(DVec2, DVec2, f64)],
    cutter: &Cutter,
    params: &AdaptiveParams,
) -> Result<(Toolpath, AdaptiveReport), StrategyError> {
    params.check_common(None)?;
    let radius = cutter.max_radius();
    check("tool radius", radius)?;
    let mut above = params.top;
    for (z, _) in levels {
        check_levels(above, *z)?;
        above = *z;
    }
    let level = LevelParams::new(params, radius);
    let arc = level.arc;
    let slabs: Vec<(f64, Vec<f64>)> = levels.iter().map(|(z, _)| (*z, Vec::new())).collect();
    let all: Vec<f64> = levels.iter().map(|(z, _)| *z).collect();
    let allowed: Vec<(f64, Region)> = levels
        .par_iter()
        .map(|(z, room)| Ok((*z, blended(room, params.min_cutting_radius, arc)?)))
        .collect::<Result<_, StrategyError>>()?;
    clear_levels(
        Levels {
            slabs: &slabs,
            all: &all,
            allowed: &allowed,
            zones: &[],
        },
        stocks,
        cutter,
        &level,
        params,
    )
}

/// The levels a run of adaptive clearing clears, found: each slab's level
/// and the levels it has between, every level highest first, where the
/// tool's centre may be at each, and the zones shallow levels keep to.
struct Levels<'a> {
    slabs: &'a [(f64, Vec<f64>)],
    all: &'a [f64],
    allowed: &'a [(f64, Region)],
    zones: &'a [(f64, Region)],
}

impl Levels<'_> {
    /// Where the tool's centre may be at level `z`.
    fn allowed_at(&self, z: f64) -> Option<&Region> {
        at_level(self.allowed, z)
    }

    /// The zone level `z` keeps to, where it is a shallow level.
    fn zone_at(&self, z: f64) -> Option<&Region> {
        at_level(self.zones, z)
    }
}

/// Clear `levels` of `stocks`, the material, with `cutter`, each held to
/// `level`, as `params` asks: each slab in parallel, then every pass in the
/// order it is cut, joined.
fn clear_levels(
    levels: Levels<'_>,
    stocks: &[(DVec2, DVec2, f64)],
    cutter: &Cutter,
    level: &LevelParams,
    params: &AdaptiveParams,
) -> Result<(Toolpath, AdaptiveReport), StrategyError> {
    let worked = worked_slabs(&levels, stocks, cutter, level, params)?;
    let timer = params.watch.timer();
    let mut report = tallied(&worked, &levels, params);
    report.closest_levels = closest(params.top, levels.all);
    // Its slabs' depth, as the levels were spaced: the first below the top.
    report.slab = super::planar::levels(params.top, params.bottom, Some(params.stepdown))
        .first()
        .map(|z| params.top - z);
    report.guards.target = level.target;
    report.guards.limit = level.limit;
    let order = timer.time("order", || cut_order(&worked, &levels, params));
    let path = timer.time("write", || {
        written(&worked, &order, levels.slabs, level, params, &mut report)
    })?;
    Ok((path, report))
}

/// Each slab of `levels` cleared of `stocks` with `cutter`, as
/// [`clear_levels`] has them: its own level, then its flat and fine levels,
/// in parallel, and those that start from the side worked again in turn
/// from where the slab above ended.
fn worked_slabs(
    levels: &Levels<'_>,
    stocks: &[(DVec2, DVec2, f64)],
    cutter: &Cutter,
    level: &LevelParams,
    params: &AdaptiveParams,
) -> Result<Vec<Vec<LevelCut>>, StrategyError> {
    let Levels { slabs, all, .. } = *levels;
    // The material at each level: the blocks, where the setup's start was
    // carried only where it stands between the level and the slab level
    // above it, less, with rest machining, what the operations before swept
    // there.
    let start = Start::of(stocks, params);
    let above = |z: f64| {
        slabs
            .iter()
            .map(|(s, _)| *s)
            .filter(|s| *s > z + SAME_LEVEL)
            .fold(f64::INFINITY, f64::min)
    };
    let carried = |z: f64| start.at(z, above(z), level.arc);
    let timer = params.watch.timer();
    let rested = if params.before.is_empty() {
        Vec::new()
    } else {
        let _rest = timer.start("rest");
        rest::material_at(
            stocks,
            all,
            &params.before,
            (params.ignore_less_than, params.tolerance),
            start.carried.map(|_| &carried as &rest::Carried<'_>),
            &params.watch,
        )?
    };
    let standing = |z: f64| -> Result<Region, StrategyError> {
        match at_level(&rested, z) {
            Some(r) => Ok(r.clone()),
            None => start.at(z, above(z), level.arc),
        }
    };

    // Each level an equal share of the work, told as it is done.
    let share = share(1, all.len());
    // A slab: its own level, then each flat and fine level over what the levels of the
    // slab below it left, each rising from where they ended where it can.
    // The material at each slab's levels stands to the slab above's level,
    // or the top: where a ramp down into it starts.
    let top_of = |z: f64| {
        slabs
            .iter()
            .map(|(s, _)| *s)
            .filter(|s| *s > z + SAME_LEVEL)
            .fold(params.top, f64::min)
    };
    let work = |(z, flats): &(f64, Vec<f64>)| {
        let mut cuts = Vec::with_capacity(1 + flats.len());
        let Some(region) = levels.allowed_at(*z) else {
            return Ok(cuts);
        };
        let pieces = params.by_area.then(|| areas(region));
        // What stands is known exactly but after operations before it.
        let known = rested.is_empty();
        let here = standing(*z)?;
        cuts.push(Clearing::cut_level(
            (*z, top_of(*z)),
            region,
            {
                let stock = level_stock(&here, region, level)?;
                (
                    Bits::of(&here, level.pitch),
                    (known && level.feed_from_cut).then(|| stock.clone()),
                    stock,
                )
            },
            level,
            None,
            Approach {
                areas: pieces.clone(),
                ..Approach::default()
            },
        )?);
        show_level(&params.watch, cuts.last());
        params.watch.add(share);
        for &f in flats {
            let Some(region) = levels.allowed_at(f) else {
                continue;
            };
            let approach = Approach {
                arrivals: arrivals(&cuts, pieces.as_deref()),
                areas: pieces.clone(),
                level: cuts.len(),
            };
            let cut = clear_flat(
                (f, top_of(*z)),
                region,
                (&standing(f)?, known),
                &cuts,
                (cutter, level),
                approach,
            )?;
            show_level(&params.watch, Some(&cut));
            params.watch.add(share);
            cuts.push(cut);
        }
        Ok::<_, StrategyError>(cuts)
    };
    // Slabs depend on nothing but their own regions, so they are worked in
    // parallel and emitted in order: the result is the same on any number of
    // cores. Where the tool is when it comes to a slab is where the one above
    // ended, which is not known while they are worked side by side: a slab's
    // first pass starts by a rule of its own shape alone, nearest the lower
    // corner of where the tool may be, and no slab is worked twice
    // (decision 0127).
    // Timed as the stage `slabs`, each slab a piece of it (decision 0126).
    let slabbing = timer.start("slabs");
    let worked: Vec<Result<Vec<LevelCut>, StrategyError>> = slabs
        .par_iter()
        .map(|slab| slabbing.busy(|| work(slab)))
        .collect();
    slabbing.end();
    let worked: Vec<Vec<LevelCut>> = worked.into_iter().collect::<Result<_, _>>()?;
    Ok(worked)
}

/// What the slabs `worked` of `levels` did, but the passes and links, which
/// are counted as the path is written: the levels that cut, which kind each
/// is, its entries, and what it left.
fn tallied(
    worked: &[Vec<LevelCut>],
    levels: &Levels<'_>,
    params: &AdaptiveParams,
) -> AdaptiveReport {
    let mut report = AdaptiveReport::default();
    // How far a level is below the next level up, or the top: how deep what
    // it left stands before that level is cut, near enough.
    let below_next = |z: f64| {
        levels
            .all
            .iter()
            .copied()
            .filter(|a| *a > z + SAME_LEVEL)
            .fold(params.top, f64::min)
            - z
    };
    for (k, cut) in worked.iter().flat_map(|slab| slab.iter().enumerate()) {
        report.guards += cut.guards;
        report.leftovers.extend(cut.leftover.map(|l| Leftover {
            volume: l.area * below_next(l.z).max(0.0),
            ..l
        }));
        if cut.cavities {
            report.cavities += 1;
            report.cavity_mm2 += cut.left;
        } else {
            report.left_mm2 += cut.left;
            report.left_mm3 += cut.left * below_next(cut.z).max(0.0);
        }
        report.no_room += cut.no_room;
        let ramps = cut
            .passes
            .iter()
            .filter(|p| matches!(p.arrive, Arrive::Ramp { .. }))
            .count() as u64;
        report.entries += cut.helixes.len() as u64 + ramps;
        report.ramps += ramps;
        report.slots += cut.slots;
        report.overloads += cut.overloads;
        if cut.passes.is_empty() {
            continue;
        }
        report.levels += 1;
        // A slab's first level is its own; the rest are on flats.
        if k > 0 {
            if params.is_flat(cut.z) {
                report.flat_levels += 1;
            } else if levels.zone_at(cut.z).is_some() {
                report.shallow_levels += 1;
            } else {
                report.fine_levels += 1;
            }
        }
    }
    report
}

/// How near the two nearest of `levels` and `top` are: none where there are
/// no levels.
fn closest(top: f64, levels: &[f64]) -> Option<f64> {
    let mut all: Vec<f64> = std::iter::once(top).chain(levels.iter().copied()).collect();
    all.sort_by(|a, b| b.total_cmp(a));
    all.windows(2)
        .filter_map(|w| match w {
            [a, b] => Some(a - b),
            _ => None,
        })
        .reduce(f64::min)
}

/// The order the passes of a run are cut in ([`cut_order`]), and, cut by
/// area, the areas of each slab, which a link staying down keeps to.
struct Order {
    places: Vec<Place>,
    slab_areas: Vec<Vec<Indexed>>,
}

/// Every pass of the slabs `worked` of `levels`, by its slab, its level in
/// the slab and its place there, in the order they are cut: by depth, or by
/// area where `params` asks.
fn cut_order(worked: &[Vec<LevelCut>], levels: &Levels<'_>, params: &AdaptiveParams) -> Order {
    let mut places: Vec<Place> = worked
        .iter()
        .enumerate()
        .flat_map(|(s, slab)| {
            slab.iter().enumerate().flat_map(move |(k, cut)| {
                (0..cut.passes.len()).map(move |i| Place {
                    slab: s,
                    level: k,
                    pass: i,
                })
            })
        })
        .collect();
    // By area, a level's passes in one area are cut before its passes in the
    // next, so a way up to one of them that its level found across what its
    // passes in another had cleared is not taken.
    let mut slab_areas: Vec<Vec<Indexed>> = Vec::new();
    if params.by_area {
        let bases: Vec<Option<&Region>> = levels
            .slabs
            .iter()
            .map(|(z, _)| levels.allowed_at(*z))
            .collect();
        places = by_area(&places, worked, &bases);
        slab_areas = bases
            .iter()
            .map(|r| r.map(areas).unwrap_or_default())
            .collect();
    }
    Order { places, slab_areas }
}

/// The path of the slabs `worked`, `slabs` their levels, each pass in
/// `order` arrived at and cut, each held to `level` as `params` asks: what
/// stays down and what goes down a helix counted in `report`, and the passes.
fn written(
    worked: &[Vec<LevelCut>],
    order: &Order,
    slabs: &[(f64, Vec<f64>)],
    level: &LevelParams,
    params: &AdaptiveParams,
    report: &mut AdaptiveReport,
) -> Result<Toolpath, StrategyError> {
    // The material stands up to the level above, or the top.
    let above: Vec<f64> = std::iter::once(params.top)
        .chain(slabs.iter().map(|(z, _)| *z))
        .collect();
    let ccw = level.side == Side::Right;
    let lifted_to = Arrive::Link;
    let mut path = Toolpath::new();
    let mut last: Option<Place> = None;
    // The feed from the cut, where it is asked for: the chip a pass at the
    // load takes, as a share of the chip load, is the one to come back to.
    let from_cut = params
        .machine
        .filter(|_| params.feed_from_cut)
        .map(|speeds| FromCut {
            set: params.feed,
            load: crate::load::side_lead(level.target),
            speeds,
            radius: level.radius,
            slack: level.swept_arc,
        });
    let mut fed = Fed::default();
    // The moves fed as air, from and to: what the run's reading is to find
    // in air.
    let mut airs: Vec<[DVec3; 2]> = Vec::new();
    for &place in &order.places {
        let Some(cut) = worked.get(place.slab).and_then(|s| s.get(place.level)) else {
            continue;
        };
        let Some(Pass {
            arrive,
            points,
            leads,
            widths,
            arrive_air,
            ..
        }) = cut.passes.get(place.pass)
        else {
            continue;
        };
        let Some(first) = points.first() else {
            continue;
        };
        let first = dvec3(first.x, first.y, cut.z);
        // Staying down only from the pass it was found after; from any other,
        // it is lifted to.
        let arrive = match arrive {
            Arrive::Stay { .. } | Arrive::Rise { .. }
                if !follows(
                    last,
                    place,
                    arrive,
                    order.slab_areas.get(place.slab),
                    first.truncate(),
                ) =>
            {
                report.guards.hit(Guard::StayDemoted, 1, Some(first));
                &lifted_to
            }
            _ => arrive,
        };
        let top = above.get(place.slab).copied().unwrap_or(params.top);
        // Each pass at its level.
        let facts = Facts {
            lay: Some(Lay::AtLevel(cut.z)),
            ..Facts::none()
        };
        // The stretches of a way staying down that its books vouch are in
        // air, at the machine's fastest; else at the feed.
        let staying = matches!(arrive, Arrive::Stay { .. } | Arrive::Rise { .. });
        let air_legs: &[AirStretch] = match from_cut {
            Some(_) if staying => arrive_air.as_slice(),
            _ => &[],
        };
        {
            let mut leg = |a: DVec3, b: DVec3| match &from_cut {
                Some(rule) => {
                    let f = rule.air(a, b, &mut fed);
                    if f > params.feed {
                        airs.push([a, b]);
                    }
                    f
                }
                None => params.feed,
            };
            arrive_at(
                &mut path,
                report,
                arrive,
                (first, facts),
                top,
                (params, level.radius, ccw),
                (air_legs, &mut leg),
            )?;
        }
        for (k, w) in points.windows(2).enumerate() {
            let &[a, b] = w else { continue };
            let (a, b) = (dvec3(a.x, a.y, cut.z), dvec3(b.x, b.y, cut.z));
            // A move that takes more than the load along itself is fed as
            // much slower, so it removes no more a minute than a pass at the
            // load; otherwise as set, or from the cut where that is asked.
            let width = widths.get(k + 1).copied().flatten();
            let feed = match width.and_then(|w| slower(params.feed, level.load, w)) {
                Some(slow) => {
                    report.slowed.add(slow / params.feed, a.distance(b), b);
                    slow
                }
                None => match &from_cut {
                    Some(rule) => {
                        let lead = leads.get(k + 1).copied().flatten();
                        rule.feed(lead, (a, b), &mut fed)
                    }
                    None => params.feed,
                },
            };
            path.feed_to(b, MoveRole::Cut, feed)?;
        }
        report.passes += 1;
        last = Some(place);
    }
    report.fed = from_cut.map(|_| fed);
    report.air_moves = airs;
    Ok(path)
}

/// Whether `last`, the pass cut before the one at `place`, starting at
/// `first`, is the one it was found after as `arrive` comes to it, so the
/// tool may stay down from it: the one before it in its level, or the one of
/// a level below it rises from, by a way that keeps to one of `areas`, where
/// it is cut by area.
fn follows(
    last: Option<Place>,
    place: Place,
    arrive: &Arrive,
    areas: Option<&Vec<Indexed>>,
    first: DVec2,
) -> bool {
    last.is_some_and(|l| match arrive {
        Arrive::Rise {
            after: (level, pass),
            at,
            via,
        } => {
            l.slab == place.slab
                && l.level == *level
                && l.pass == *pass
                && within_area(areas, *at, via, first)
        }
        _ => l.slab == place.slab && l.level == place.level && l.pass + 1 == place.pass,
    })
}

/// From where `path` ends to `first`, where a pass starts, as `arrive` says:
/// up at the feed and across at the level, through what is cleared, staying
/// down; down its helix, turning counter-clockwise where `ccw`, or back and
/// forth along its ramp, from the safe distance over `top`, the material the
/// level stands under; otherwise a link, for the linker. What stays down and
/// what goes down a helix is counted in `report`. A pass linked to is what
/// `facts` says; one stayed down to is cut on in the pass before it, which
/// keeps only what is true of both. The tool is `radius` in radius: what an
/// entry cuts across is worked out from it ([`entry_most`]).
/// Of each leg across of a way staying down at the level, the stretch `air`
/// gives, where it gives one, is a move of its own fed as `leg` says, from
/// where it starts to where it ends; not where the way is lifted, nor where
/// it rises from somewhere other than where it was found from (decision
/// 0070).
fn arrive_at(
    path: &mut Toolpath,
    report: &mut AdaptiveReport,
    arrive: &Arrive,
    (first, facts): (DVec3, Facts),
    top: f64,
    (params, radius, ccw): (&AdaptiveParams, f64, bool),
    (air, leg): (&[AirStretch], &mut dyn FnMut(DVec3, DVec3) -> f64),
) -> Result<(), StrategyError> {
    // The level's depth of cut: from the material it stands under to it.
    let depth = (top - first.z).max(0.0);
    if matches!(arrive, Arrive::Stay { .. } | Arrive::Rise { .. })
        && let Some(before) = path.pass_list().last().map(|p| p.facts)
    {
        path.tell(Facts {
            lay: before.lay.filter(|l| Some(*l) == facts.lay),
            starts_clear: before.starts_clear,
            ..Facts::none()
        });
    }
    match arrive {
        Arrive::Stay { via } | Arrive::Rise { via, .. } => {
            report.stayed_down += 1;
            // Up at the level's feed beside where the last pass ended, where
            // it ended below.
            let end = path.end().unwrap_or(first);
            if end.z < first.z - 1e-9 {
                path.feed_to(
                    end.truncate().extend(first.z),
                    MoveRole::Transition,
                    params.feed,
                )?;
            }
            // Lifted no higher than the material the level stands under.
            let lift = params.lift_height.min(top - first.z).max(0.0);
            // From where the way was found from, where the tool stood off the
            // material after it.
            let found_from = match arrive {
                Arrive::Rise { at, .. } if at.distance(end.truncate()) > 1e-9 => Some(*at),
                _ => None,
            };
            let way: Vec<DVec2> = std::iter::once(end.truncate())
                .chain(found_from)
                .chain(via.iter().copied())
                .chain(std::iter::once(first.truncate()))
                .collect();
            let (points, lowered) = lifted(&way, first.z, lift);
            report
                .guards
                .hit(Guard::LiftLowered, u64::from(lowered), Some(first));
            // Leg by leg as the way was vouched: from where it was found
            // from, and at the level.
            let level = points.len() + 1 == way.len()
                && points.iter().all(|p| (p.z - first.z).abs() < 1e-12);
            let vouched = found_from.is_none() && level;
            for (k, p) in points.into_iter().enumerate() {
                let stretch = air.get(k).copied().flatten().filter(|_| vouched);
                if let Some([q0, q1]) = stretch {
                    let (q0, q1) = (q0.extend(p.z), q1.extend(p.z));
                    if path.end().is_some_and(|e| e.distance(q0) > 1e-9) {
                        path.feed_to(q0, MoveRole::Transition, params.feed)?;
                    }
                    let f = leg(q0, q1);
                    path.feed_to(q1, MoveRole::Transition, f)?;
                    if p.distance(q1) > 1e-9 {
                        path.feed_to(p, MoveRole::Transition, params.feed)?;
                    }
                } else {
                    path.feed_to(p, MoveRole::Transition, params.feed)?;
                }
            }
        }
        Arrive::Link => path.link_to(first, params.feed, facts)?,
        Arrive::Enter { centre } => {
            // A turn round a helix `r` from its axis cuts the bore's ring
            // between `r - R` and `r + R`, the whole disc where `r` is less
            // than the tool's radius, a turn `2 pi r` long: across, that
            // ring's area over the turn's length.
            let r = first.truncate().distance(*centre);
            let across =
                ((r + radius).powi(2) - (r - radius).max(0.0).powi(2)) / (2.0 * r.max(1e-9));
            let most = entry_most(params, depth, across, params.ramp_stepdown);
            match helix(
                *centre,
                first,
                top + params.safe_distance,
                params,
                most,
                ccw,
            ) {
                Some((start, turns)) => {
                    report.helixes += 1;
                    path.link_to(start, params.feed, facts)?;
                    for (to, arc) in turns {
                        path.arc_to(to, arc, MoveRole::Ramp, params.ramp_feed)?;
                    }
                }
                // No helix: the linker goes straight down.
                // Counted where a helix was asked for: one with no radius
                // is the plunge asked.
                None => {
                    if first.truncate().distance(*centre) > 1e-6 {
                        report.guards.hit(Guard::HelixPlunged, 1, Some(first));
                    }
                    path.link_to(first, params.feed, facts)?;
                }
            }
        }
        Arrive::Ramp { way, slot } => {
            // A slot, the whole tool in the material, goes down no more than
            // its own depth a lap; any ramp back and forth, or round, cuts
            // the tool's width across where it meets fresh material, as a
            // slot does.
            let most = entry_most(
                params,
                depth,
                2.0 * radius,
                if *slot {
                    Some(params.slot_stepdown)
                } else {
                    params.ramp_stepdown
                },
            );
            let mut ramp =
                ramped(way, first.z, (top, params.safe_distance), params, most).into_iter();
            if let Some(start) = ramp.next() {
                if *slot && let Some(from) = path.end() {
                    report.guards.slot_crossing += from.truncate().distance(start.truncate());
                }
                path.link_to(start, params.feed, facts)?;
            }
            for p in ramp {
                let feed = match path.end() {
                    Some(from) if *slot => slot_feed(from, p, params),
                    _ => params.ramp_feed,
                };
                path.feed_to(p, MoveRole::Ramp, feed)?;
            }
        }
    }
    Ok(())
}

/// The way along `way`, from its first point, at level `z`, lifted `lift` off
/// it between: up and down again each as steeply as a link may be without
/// being taken for a plunge ([`PLUNGE_RATIO`]), half that, and lower where
/// the way is too short to rise so far and come down; and whether it was
/// made lower so.
fn lifted(way: &[DVec2], z: f64, lift: f64) -> (Vec<DVec3>, bool) {
    let length: f64 = way
        .windows(2)
        .map(|w| match w {
            [a, b] => a.distance(*b),
            _ => 0.0,
        })
        .sum();
    let ramp_per_mm = 2.0 / PLUNGE_RATIO;
    let asked = lift;
    let lift = lift.min(length / (2.0 * ramp_per_mm)).max(0.0);
    let lowered = asked > MATERIAL_THICKNESS && lift < asked;
    let Some(&last) = way.last() else {
        return (Vec::new(), lowered);
    };
    if lift <= MATERIAL_THICKNESS {
        return (way.iter().skip(1).map(|p| p.extend(z)).collect(), lowered);
    }
    let ramp = lift * ramp_per_mm;
    // Where it is up: past the rise, and short of the fall.
    let (up, down) = (ramp, length - ramp);
    let mut out = Vec::new();
    let mut gone = 0.0;
    for w in way.windows(2) {
        let [a, b] = w else {
            continue;
        };
        let leg = a.distance(*b);
        for at in [up, down]
            .into_iter()
            .take(if down - up > 1e-9 { 2 } else { 1 })
        {
            if at > gone + 1e-9 && at < gone + leg - 1e-9 {
                out.push(a.lerp(*b, (at - gone) / leg).extend(z + lift));
            }
        }
        gone += leg;
        if *b != last {
            let h = if gone <= up || gone >= down {
                z + lift * (gone.min(length - gone) / ramp).min(1.0)
            } else {
                z + lift
            };
            out.push(b.extend(h));
        }
    }
    out.push(last.extend(z));
    (out, lowered)
}

/// Where the tool may be, `allowed`, with its inside corners rounded to
/// `radius` as its centre goes: an opening, kept within it, so the tool never
/// turns tighter there and leaves the material in them; and nothing narrower
/// than twice `radius` is left of it. As it is for none.
fn blended(allowed: &Region, radius: f64, arc: f64) -> Result<Region, StrategyError> {
    if radius <= 0.0 {
        return Ok(allowed.clone());
    }
    Ok(allowed
        .offset(-radius, arc)
        .offset(radius, arc)
        .intersection(allowed)?)
}

/// Where a pass is among a run's: its slab, its level in the slab (the slab's
/// own first, then its flat and fine levels) and its place among the level's
/// passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    slab: usize,
    level: usize,
    pass: usize,
}

/// How many points along a pass say which area it is in.
const BY_AREA_SAMPLES: usize = 32;

/// How near its deepest, in millimetres, the point found well inside an
/// area to say which area above it is in need be: any point well inside it
/// will do. Set by trial.
const WELL_INSIDE: f64 = 0.01;

/// `order`, by depth, put in order by area: each area a slab's own level
/// splits into, its piece of where the tool may be (`bases`), cleared all the
/// way down before the next, the areas it splits into after it in turn. A
/// pass is in the area most of it is in. A level's passes keep their order,
/// and a slab's flat and fine levels follow its own in each area, bottom up,
/// as they must: each cuts what that one left.
fn by_area(order: &[Place], worked: &[Vec<LevelCut>], bases: &[Option<&Region>]) -> Vec<Place> {
    let regions: Vec<Vec<Region>> = bases
        .iter()
        .map(|r| r.map(Region::pieces).unwrap_or_default())
        .collect();
    let pieces: Vec<Vec<Indexed>> = regions
        .iter()
        .map(|ps| ps.iter().map(Indexed::of).collect())
        .collect();
    let piece_of = |s: usize, p: DVec2| -> usize { pieces.get(s).map_or(0, |ps| piece_at(ps, p)) };
    let pass_piece =
        |s: usize, points: &[DVec2]| -> usize { pieces.get(s).map_or(0, |ps| area_of(ps, points)) };
    // The piece of each slab above that each piece is in, by a point well
    // inside it: an area's below it are within it, as where the tool may be
    // only shrinks going down.
    let parents: Vec<Vec<usize>> = regions
        .iter()
        .enumerate()
        .map(|(s, ps)| {
            ps.iter()
                .map(
                    |piece| match (s.checked_sub(1), piece.deepest_point(WELL_INSIDE)) {
                        (Some(up), Some((p, _))) => piece_of(up, p),
                        _ => 0,
                    },
                )
                .collect()
        })
        .collect();
    // Each pass's area, as the pieces of every slab down to its own that it
    // is in.
    let path_of = |place: &Place| -> Vec<usize> {
        let points = worked
            .get(place.slab)
            .and_then(|s| s.get(place.level))
            .and_then(|c| c.passes.get(place.pass))
            .map_or(&[][..], |p| p.points.as_slice());
        let mut path = vec![0; place.slab + 1];
        let mut k = pass_piece(place.slab, points);
        for s in (0..=place.slab).rev() {
            if let Some(at) = path.get_mut(s) {
                *at = k;
            }
            k = parents
                .get(s)
                .and_then(|ps| ps.get(k))
                .copied()
                .unwrap_or(0);
        }
        path
    };
    // Areas side by side are cut in the order they are first come to.
    let mut first_seen: HashMap<(usize, usize), usize> = HashMap::new();
    let mut keyed: Vec<(Vec<usize>, usize, Place)> = Vec::with_capacity(order.len());
    for (n, place) in order.iter().enumerate() {
        let pieces = path_of(place);
        for (s, &k) in pieces.iter().enumerate() {
            first_seen.entry((s, k)).or_insert(n);
        }
        keyed.push((pieces, n, *place));
    }
    let mut ranked: Vec<(Vec<usize>, usize, Place)> = keyed
        .into_iter()
        .map(|(pieces, n, place)| {
            let ranks = pieces
                .iter()
                .enumerate()
                .map(|(s, &k)| first_seen.get(&(s, k)).copied().unwrap_or(n))
                .collect();
            (ranks, n, place)
        })
        .collect();
    // An area before the areas below it, which are before the next beside it;
    // within one, by depth as before.
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    ranked.into_iter().map(|(_, _, place)| place).collect()
}

/// The stock at a level before anything at it is cut: what of `standing` the
/// tool can reach from where it may be, `allowed`. What it cannot reach, it
/// never touches, so none of that is stock here: the reach is drawn within
/// the tool's true reach, by no more than two of a region's ticks. Drawn
/// past it, as a region grown errs, it would leave a film along every wall
/// that no cut can take and every question would still find.
fn level_stock(
    standing: &Region,
    allowed: &Region,
    p: &LevelParams,
) -> Result<LevelStock, StrategyError> {
    use camcraft_geom::contour::TICK;
    let reach = allowed.offset(p.radius - 2.0 * TICK, TICK);
    Ok(LevelStock::of(&standing.intersection(&reach)?, p.pitch))
}

/// Clear flat level `f` of a slab over what the levels of the slab `below` it
/// left of `standing`, the material at it: the real tool, `cutter`, as wide at
/// each as it is that far above its tip. It starts nearest where the last of
/// them ended, where the tool is, rather than at a corner of the level, and is
/// come to as `approach` allows.
fn clear_flat(
    (f, top): (f64, f64),
    allowed: &Region,
    (standing, known): (&Region, bool),
    below: &[LevelCut],
    (cutter, p): (&Cutter, &LevelParams),
    approach: Approach,
) -> Result<LevelCut, StrategyError> {
    let mut stock = Bits::of(standing, p.pitch);
    let mut exact = level_stock(standing, allowed, p)?;
    // Fed from the cut, the stock as it may stand too, where what stands as
    // it starts is known: less only what the levels below are sure to cut
    // (decision 0070).
    let mut may = (p.feed_from_cut && known).then(|| exact.clone());
    let sweep = |bits: &mut Bits, line: &[DVec2], wide: f64| {
        for leg in line.windows(2) {
            if let &[a, b] = leg {
                bits.clear_swept(a, b, wide);
            }
        }
    };
    let sweep_exact = |stock: &mut LevelStock, line: &[DVec2], wide: f64| {
        if let &[only] = line {
            stock.sweep(only, only, wide);
        }
        for leg in line.windows(2) {
            if let &[a, b] = leg {
                stock.sweep(a, b, wide);
            }
        }
    };
    for cut in below {
        // The real tool's width that far above its tip.
        let wide = cutter.radius_at(f - cut.z);
        if wide <= 0.0 {
            continue;
        }
        cut.swept(|line| {
            sweep(&mut stock, line, wide);
            sweep_exact(&mut exact, line, wide);
            Ok(())
        })?;
        // Only what is sure to be cut: each pass and the ramp down to it, not
        // the ways it stays down by, which a pass cut out of the order it was
        // found in is lifted to instead.
        if let Some(may) = &mut may {
            for pass in &cut.passes {
                if let Arrive::Ramp { way, .. } = &pass.arrive {
                    sweep_exact(may, way, wide);
                }
                sweep_exact(may, &pass.points, wide);
            }
        }
        for &(c, r) in &cut.helixes {
            // What its last turn, level at its depth, swept, the tool as wide
            // as it is here.
            exact.sweep_round(c, r, wide, p.arc);
            if let Some(may) = &mut may {
                may.sweep_round(c, r, wide, p.arc);
            }
            if let Some(d) = round_swept(c, r, wide, p.arc)? {
                stock.clear_region(&d);
            }
        }
    }
    // Where the tool is when it comes to it: where the level below ended.
    Clearing::cut_level(
        (f, top),
        allowed,
        (stock, may, exact),
        p,
        last_end(below),
        approach,
    )
}

/// Where the last pass of `cuts`, levels in the order they are cut, ended.
fn last_end(cuts: &[LevelCut]) -> Option<DVec2> {
    cuts.iter()
        .rev()
        .find_map(|cut| cut.passes.last().and_then(|p| p.points.last().copied()))
}

/// The pieces of `region`, where the tool may be at a slab's own level, each
/// indexed for asking how far inside it a point is: the areas the slab's
/// passes are in.
fn areas(region: &Region) -> Vec<Indexed> {
    region.pieces().iter().map(Indexed::of).collect()
}

/// Which of `pieces` the pass along `points` is in: where most of it is, by
/// points spread along it, each in the piece it is deepest in, or nearest the
/// edge of, outside them all; the first where as many are in two. A flat or
/// fine level of a slab cuts the terraces round its pieces, outside them,
/// and the nearest is the piece the terrace is round, where the box round a
/// piece, as round a channel about an island, can hold other pieces whole.
fn area_of(pieces: &[Indexed], points: &[DVec2]) -> usize {
    if pieces.len() < 2 {
        return 0;
    }
    let mut votes = vec![0usize; pieces.len()];
    let every = (points.len() / BY_AREA_SAMPLES).max(1);
    for p in points.iter().step_by(every) {
        if let Some(v) = votes.get_mut(piece_at(pieces, *p)) {
            *v += 1;
        }
    }
    votes
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(&a.0)))
        .map_or(0, |(k, _)| k)
}

/// Which of `pieces` `p` is deepest in, or nearest the edge of.
fn piece_at(pieces: &[Indexed], p: DVec2) -> usize {
    pieces
        .iter()
        .enumerate()
        .map(|(k, r)| (k, r.depth_at(p)))
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
        .map_or(0, |(k, _)| k)
}

/// Whether the way from `at` by `via` to `to` keeps to the one area of
/// `areas`, where there are any to keep to.
fn within_area(areas: Option<&Vec<Indexed>>, at: DVec2, via: &[DVec2], to: DVec2) -> bool {
    let Some(areas) = areas.filter(|a| a.len() > 1) else {
        return true;
    };
    let home = piece_at(areas, at);
    via.iter()
        .chain(std::iter::once(&to))
        .all(|p| piece_at(areas, *p) == home)
}

/// Where the passes of a slab's levels so far, `cuts`, leave the tool for the
/// next level up to come from: by area, the end of the last pass in each of
/// `areas`, as each area's levels are cut in turn; otherwise the end of the
/// last pass of all.
fn arrivals(cuts: &[LevelCut], areas: Option<&[Indexed]>) -> Vec<Arrival> {
    let passes = cuts.iter().enumerate().flat_map(|(k, cut)| {
        cut.passes
            .iter()
            .enumerate()
            .filter_map(move |(i, p)| Some((k, i, &p.points, *p.points.last()?)))
    });
    let mut last: Vec<Option<Arrival>> = vec![None; areas.map_or(1, |a| a.len().max(1))];
    for (k, i, pts, at) in passes {
        let area = areas.map_or(0, |a| area_of(a, pts));
        if let Some(slot) = last.get_mut(area) {
            *slot = Some(Arrival { at, after: (k, i) });
        }
    }
    last.into_iter().flatten().collect()
}

/// A helix down onto `end` about `centre`, from `top`, as adaptive clearing
/// goes down into material: no steeper than the ramp angle, nor than the ramp's
/// most in one turn, counter-clockwise when `ccw`, then once round level at the
/// bottom. Where it starts, and its turns. `None` for a helix
/// with no radius, or nowhere to go down.
fn helix(
    centre: DVec2,
    end: DVec3,
    top: f64,
    p: &AdaptiveParams,
    most: Option<f64>,
    ccw: bool,
) -> Option<(DVec3, Vec<(DVec3, Arc)>)> {
    let radius = end.truncate().distance(centre);
    if radius <= 1e-6 || top <= end.z + 1e-9 || !p.ramps() {
        return None;
    }
    let lap = TAU * radius;
    let angle = most.map_or(p.ramp_angle, |d| p.ramp_angle.min((d / lap).atan()));
    let turn = if ccw { 1.0 } else { -1.0 };
    let total = (top - end.z) / (radius * angle.tan());
    let back = end.truncate() - centre;
    let start = (centre + DVec2::from_angle(-turn * total).rotate(back)).extend(top);
    let n = bounded_count((total / TAU - 1e-9).ceil().max(1.0));
    let axis = centre.extend(end.z);
    let mut turns: Vec<(DVec3, Arc)> = (1..=n)
        .map(|k| {
            let f = f64::from(k) / f64::from(n);
            let p = if k == n {
                end
            } else {
                (centre + DVec2::from_angle(turn * total * f).rotate(start.truncate() - centre))
                    .extend(top + (end.z - top) * f)
            };
            (
                p,
                Arc {
                    centre: axis,
                    axis: DVec3::Z,
                    sweep: turn * total / f64::from(n),
                },
            )
        })
        .collect();
    turns.push((
        end,
        Arc {
            centre: axis,
            axis: DVec3::Z,
            sweep: turn * TAU,
        },
    ));
    Some((start, turns))
}

/// The most an entry goes down a lap, a turn of a helix or a lap of a ramp or
/// a slot, where it cuts `across` wide square to the way it goes into a level
/// `depth` deep: no more cross-section than a full pass of the level takes,
/// the load by the depth (decision 0072), and no more than `most`, the most
/// it went down a lap before, where there is one.
fn entry_most(p: &AdaptiveParams, depth: f64, across: f64, most: Option<f64>) -> Option<f64> {
    if !(across > 0.0 && depth > 0.0) {
        return most;
    }
    let pass = p.optimal_load * depth / across;
    Some(most.map_or(pass, |m| m.min(pass)))
}

/// A ramp down onto the first point of `way` at level `z`, back and forth
/// along `way`, as adaptive clearing goes down into material with no room for
/// a helix: from `safe` above `top`, the material the level stands under,
/// down to it through the air as steeply as the ramp angle allows; then into
/// the material no steeper than the ramp angle, nor than `most` in a lap,
/// there and back along a way that does not close, the ramp's most, as in
/// one turn of a helix, or a slot's own; then
/// once along it at the level, as a helix ends with a turn level, so all of it
/// is cut to the level. The most a way along goes down is for the material:
/// kept through the air above it, a slot whose ways are long goes a lap at its
/// shallow slope before it touches anything (decision 0063). Where it starts,
/// above, then where it goes; ending at the first point of `way`, where the
/// pass starts. A way that ends where it starts, a slot round the middle of a
/// band, is gone round instead, each lap as one way along. Straight down onto
/// it where there is nothing to ramp along.
fn ramped(
    way: &[DVec2],
    z: f64,
    (top, safe): (f64, f64),
    p: &AdaptiveParams,
    most: Option<f64>,
) -> Vec<DVec3> {
    let Some(&first) = way.first() else {
        return Vec::new();
    };
    let length = polyline_length(way);
    let start = top + safe;
    if length <= 1e-9 || start <= z + 1e-9 || !p.ramps() {
        return vec![first.extend(z)];
    }
    // A lap is how far the tool goes before it is back over the same place:
    // round a way that closes, once along it; along one that does not, there
    // and back, as the way out and the way back pass over each point of it
    // one after the other, and at each end the one turns into the other. The
    // most a lap goes down is the deepest the tool meets fresh material
    // across its width anywhere along the way: by one way along, a way that
    // does not close met twice that at its ends (decision 0052).
    let round = closes(way);
    let RampWays { n, into, air } = ramp_ways(length, round, z, (top, safe), p.ramp_angle, most);
    // Into the material evenly to the end of the `n`th way along.
    let in_material = (f64::from(n) * length - air).max(1e-9);
    let height = |s: f64| {
        if s <= air {
            start - s * p.ramp_angle.tan()
        } else {
            into - (into - z) * ((s - air) / in_material).min(1.0)
        }
    };
    // `n` ways along going down and one at the level, ending at the first
    // point: starting from it when that is an even number of ways. A way
    // that closes, a slot round an area's middle, is gone round, `n` laps
    // down and one at the level, each from the first point back to it.
    let back: Vec<DVec2> = way.iter().rev().copied().collect();
    let starts_at_first = starts_at_first(round, n);
    let mut out = vec![
        if starts_at_first {
            first
        } else {
            back.first().copied().unwrap_or(first)
        }
        .extend(start),
    ];
    for t in 0..=n {
        let along = if round || (t % 2 == 0) == starts_at_first {
            way
        } else {
            &back
        };
        let before = f64::from(t) * length;
        let mut gone = 0.0;
        for w in along.windows(2) {
            let [a, b] = w else { continue };
            let leg = a.distance(*b);
            // Where it meets the material, a corner of its own.
            let knee = air - before - gone;
            if t < n && knee > 1e-9 && knee < leg - 1e-9 {
                out.push(a.lerp(*b, knee / leg).extend(into));
            }
            gone += leg;
            let h = if t < n { height(before + gone) } else { z };
            out.push(b.extend(h.max(z)));
        }
    }
    out
}

/// How a ramp along a way `length` long goes down to level `z` from `safe`
/// above `top`, the material the level stands under, at `ramp_angle`, no
/// more than `most` a lap ([`ramped`]): how many ways along it goes down,
/// where the material begins and how far along it goes through the air
/// above it.
struct RampWays {
    n: u32,
    into: f64,
    air: f64,
}

/// [`RampWays`] for a way `length` long, `round` where it closes.
fn ramp_ways(
    length: f64,
    round: bool,
    z: f64,
    (top, safe): (f64, f64),
    ramp_angle: f64,
    most: Option<f64>,
) -> RampWays {
    let start = top + safe;
    let lap = if round { length } else { 2.0 * length };
    let angle = most.map_or(ramp_angle, |d| ramp_angle.min((d / lap).atan()));
    // Where the material begins, how far along the air above it is gone
    // through, and how far along the material at most its angle.
    let into = top.clamp(z, start);
    let air = (start - into) / ramp_angle.tan();
    let through = (into - z) / angle.tan();
    let n = bounded_count(((air + through) / length.max(1e-9) - 1e-9).ceil().max(1.0));
    RampWays { n, into, air }
}

/// Whether a ramp `n` ways down a way, `round` where it closes, starts from
/// the way's first point: round, always; along one that does not close,
/// where it goes down an odd number of ways and once more at the level,
/// ending at its first point.
fn starts_at_first(round: bool, n: u32) -> bool {
    round || (n + 1).is_multiple_of(2)
}

/// The feed along a move of a slot down an area's middle, from `a` to `b`:
/// the cutting feed, as the tool's side cuts it, a full-width cut no deeper a
/// lap than the slot's stepdown, but no faster than takes it down at the
/// plunge feed, as its end cuts as it goes down. A slot's ramp is shallow, a
/// lap of it a long way round for its depth: fed at the ramp or plunge feed
/// along all of it, it went down a few millimetres a minute, and its lap at
/// the level, going down not at all, went at a plunge (decision 0063).
fn slot_feed(a: DVec3, b: DVec3, p: &AdaptiveParams) -> f64 {
    let run = a.distance(b);
    let down = (a.z - b.z).max(0.0);
    if down <= 1e-12 || run <= 1e-12 {
        return p.feed;
    }
    p.feed.min(p.plunge_feed * run / down)
}

/// Whether `way` closes, ending where it starts to within a billionth of a
/// millimetre, as a slot round the middle of a band does and a way round a
/// ring of material can.
fn closes(way: &[DVec2]) -> bool {
    way.len() > 2
        && way
            .first()
            .zip(way.last())
            .is_some_and(|(a, b)| a.distance(*b) < 1e-9)
}

/// The material a clearing starts from: its blocks, and, where its setup
/// starts from what earlier setups left, that material as it was carried
/// ([`AdaptiveParams::carried`]).
#[derive(Clone, Copy)]
struct Start<'a> {
    blocks: &'a [(DVec2, DVec2, f64)],
    carried: Option<&'a Stock>,
}

impl<'a> Start<'a> {
    /// The blocks `blocks`, and what `params` says was carried.
    fn of(blocks: &'a [(DVec2, DVec2, f64)], params: &'a AdaptiveParams) -> Self {
        Self {
            blocks,
            carried: params.carried.as_deref(),
        }
    }

    /// The material a level at `z` clears, cutting from the level above it,
    /// `above`, or from wherever it stands where that is infinite: every
    /// block whose top stands above `z`; and, where the start was carried,
    /// only where some of it stands between the two. That is traced on the
    /// carried grid between its columns and grown by a cell, so it is never
    /// less than the material is, and drawn to `arc`.
    fn at(&self, z: f64, above: f64, arc: f64) -> Result<Region, StrategyError> {
        let blocks = material(self.blocks, z)?;
        let Some(stock) = self.carried else {
            return Ok(blocks);
        };
        let lowest = z + MATERIAL_THICKNESS;
        let stands = contour_above(&stock.tops_within(lowest, above), lowest)
            .offset(stock.top().pitch(), arc);
        Ok(blocks.intersection(&stands)?)
    }
}

/// The material at level `z`: every block whose top stands above it.
fn material(stocks: &[(DVec2, DVec2, f64)], z: f64) -> Result<Region, StrategyError> {
    let rings: Vec<Contour> = stocks
        .iter()
        .filter(|(_, _, top)| *top > z + MATERIAL_THICKNESS)
        .filter_map(|&(lo, hi, _)| Region::rectangle(lo, hi).rings().first().cloned())
        .collect();
    Ok(Region::union_of(&rings)?)
}

/// A disc as a polygon whose corners lie on its circle: within it, so a disc
/// taken as cleared never claims more than was.
fn disc(centre: DVec2, radius: f64, tolerance: f64) -> Option<Contour> {
    if !(radius > 0.0 && radius.is_finite()) {
        return None;
    }
    // Chords that fall short of the circle by at most the tolerance.
    let half = (1.0 - tolerance.min(radius) / radius)
        .clamp(-1.0, 1.0)
        .acos();
    let n = (PI / half.max(1e-3)).ceil().clamp(8.0, 4096.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = n as u32;
    Contour::new(
        (0..n)
            .map(|k| centre + DVec2::from_angle(TAU * f64::from(k) / f64::from(n)) * radius)
            .collect(),
    )
}

/// Within what a tool `wide` in radius sweeps going once round the circle `r`
/// in radius about `centre`, as a region: the disc of `r + wide`, drawn with
/// its corners on its circle, less, where `r` is more than `wide`, the core
/// the ring stands round, drawn round a circle `tolerance` larger so its
/// chords stand outside the core. `None` where it sweeps nothing.
fn round_swept(
    centre: DVec2,
    r: f64,
    wide: f64,
    tolerance: f64,
) -> Result<Option<Region>, StrategyError> {
    let Some(outer) = disc(centre, r + wide, tolerance) else {
        return Ok(None);
    };
    let outer = Region::union_of(&[outer])?;
    match disc(centre, r - wide + tolerance, tolerance).filter(|_| r > wide) {
        Some(core) => Ok(Some(outer.difference(&Region::union_of(&[core])?)?)),
        None => Ok(Some(outer)),
    }
}

/// Show `cut`'s passes, at its level, to `watch` ([`Watch::show`]).
fn show_level(watch: &Watch, cut: Option<&LevelCut>) {
    let Some(cut) = cut.filter(|_| watch.showing()) else {
        return;
    };
    watch.show(
        cut.passes
            .iter()
            .map(|pass| pass.points.iter().map(|p| dvec3(p.x, p.y, cut.z)).collect()),
    );
}

// What a level's clearing is held to, as shares of what it is worked out
// from ([`LevelParams::new`]). Where no reason is given, the value was set by
// trial when adaptive clearing was written, and none is recorded.

/// Close enough to the target engagement: this share of it, but no less
/// than [`WITHIN_LEAST`] radians.
const WITHIN_SHARE: f64 = 0.03;
/// The least that is close enough to the target engagement, in radians.
const WITHIN_LEAST: f64 = 2e-3;
/// The most a pass may take on before it ends, in loads: the engagement of
/// twice the load's width (decision 0007). Twice the load is never less
/// than a share of the target, sqrt(2) at least as the load goes to nothing;
/// and past a load of the tool's radius it is more than the tool is across,
/// so the limit is a full slot, pi, which no step goes over (decision 0066: a
/// floor of 1.25 times the target, once here, only ever raised the limit
/// past pi, where it changed nothing).
const LIMIT_LOADS: f64 = 2.0;
/// Less engagement than this share of the target is cutting air, but no less
/// than [`AIR_LEAST`] radians.
const AIR_SHARE: f64 = 0.02;
/// The least engagement that is not cutting air, in radians.
const AIR_LEAST: f64 = 1e-3;
/// The longest step, in tool radii, but no shorter than the tolerance.
const LONGEST_RADII: f64 = 0.2;
/// The shortest step, in tool radii, but no shorter than
/// [`SHORTEST_TOLERANCES`] of the tolerance, nor longer than the longest.
const SHORTEST_RADII: f64 = 0.02;
/// The least the shortest step is, in tolerances.
const SHORTEST_TOLERANCES: f64 = 0.2;
/// Material narrower than twice this, in tolerances, is not worth a pass
/// ([`LevelParams::sliver`] says why half).
const SLIVER_TOLERANCES: f64 = 0.5;
/// The arc tolerance of regions from the model, in tolerances.
const ARC_TOLERANCES: f64 = 0.1;
/// The arc tolerance of what the tool has swept, in tolerances: coarser, as
/// [`LevelParams::swept_arc`] says.
const SWEPT_ARC_TOLERANCES: f64 = 0.5;
/// The arc tolerance for finding where passes start, in tolerances, but no
/// finer than [`COARSE_RADII`] of the tool.
const COARSE_TOLERANCES: f64 = 0.5;
/// The finest the arc tolerance for finding where passes start is, in tool
/// radii.
const COARSE_RADII: f64 = 0.005;

/// What a level's clearing is held to, worked out once.
#[derive(Debug, Clone)]
struct LevelParams {
    /// The real tool's radius: what it cuts.
    radius: f64,
    /// The radial width of cut asked for: the optimal load.
    load: f64,
    /// The stock to leave on the part's sides: a piece left no thicker is
    /// the finish's.
    radial_stock: f64,
    /// The engagement angle it gives.
    target: f64,
    /// Close enough to it.
    within: f64,
    /// The most a pass may take on before it ends.
    limit: f64,
    /// Less than this is cutting air.
    air: f64,
    /// Longest and shortest step.
    longest: f64,
    shortest: f64,
    /// Material narrower than twice this is not worth a pass: half the
    /// tolerance, so a wall is never left more than the tolerance past its
    /// stock to leave, at any level. Left thicker, a level below, where
    /// there is material in front of it, runs the wall exactly and the shank
    /// above the flutes rubs what the level above left.
    sliver: f64,
    /// That, of the stock asked exactly: half the tolerance.
    thin: f64,
    /// Arc tolerance for the regions derived from the model.
    arc: f64,
    /// Arc tolerance for what the tool has swept: coarser, as the material is
    /// only ever measured against it, and a finer one makes every region after
    /// it slower to work with.
    swept_arc: f64,
    /// How far smoothing may move a pass or a way after it is made: the
    /// smoothing tolerance, nought where nothing is smoothed.
    smoothing: f64,
    /// Arc tolerance for finding where passes start, which only needs to be
    /// near: the steering is exact.
    coarse: f64,
    /// Which side of the tool the material is on, cutting the main way.
    side: Side,
    both_ways: bool,
    helix_radius: f64,
    least_helix_radius: f64,
    stay_down: f64,
    /// How high a lifted link crosses, near enough: the safe distance over
    /// the top the material stands to as the operation finds it.
    lift_to: f64,
    /// How much of what the stay-down distance leaves past going straight a
    /// way round may take.
    stay_down_level: f64,
    /// How far a link keeps off the material between the passes it joins.
    stay_down_clearance: f64,
    /// Whether a closed area is gone down into along a slot down its middle.
    slot_clearing: bool,
    /// What a slot's ramp is counted by, as [`ramped`] goes down it: the
    /// ramp angle, the safe distance it starts above the material, the most
    /// a slot goes down a lap, and whether the angle ramps at all.
    ramp_angle: f64,
    safe_distance: f64,
    slot_stepdown: f64,
    ramps: bool,
    /// Whether to go down into what has no way in from the side.
    machine_cavities: bool,
    /// Whether its cutting moves are fed from the cut, so what each takes
    /// is read as it is made (decision 0070).
    feed_from_cut: bool,
    /// The job's tolerance, in millimetres: what the room the tool may be in
    /// is known to.
    tolerance: f64,
    /// Asked whether to stop before each pass.
    watch: Watch,
    /// What each level's kinds of work took is added to.
    meters: Meters,
    /// The side of a cell of the stock's bits, in millimetres.
    pitch: f64,
    /// How far a region traced from the bits may be from them.
    trace: f64,
    /// Moves shorter than this are read together for the width they take
    /// along themselves.
    joined: f64,
}

/// How many cells of the stock's bits the tool's radius is across, where the
/// load does not ask for finer: `CAMCRAFT_TRIAL_CELLS` says otherwise, for
/// the trial's measurements.
const RADIUS_CELLS: f64 = 48.0;
/// The fewest cells the load is across.
const LOAD_CELLS: f64 = 8.0;
/// The most cells the tool's radius is across, however light the load.
const MOST_RADIUS_CELLS: f64 = 256.0;
/// How far a point of the path may move as a post writes it, in millimetres:
/// the shipped posts write 3 decimals in millimetres and 4 in inches, and the
/// coarser, a ten-thousandth of an inch, 0.00254 mm, rounds each axis by up to
/// half of that, 0.00127 mm, a point by up to that times the square root of
/// two, 0.0018 mm. A post made to write fewer decimals rounds further.
pub(super) const POSTED: f64 = 0.0018;
/// Stock narrower than twice this many cells is not worth a pass: a row of
/// single cells, which a cut can leave along its edge, is not stock to cut.
const SLIVER_CELLS: f64 = 0.6;
/// Moves are read together for the width they take along themselves up to
/// this many cells' length.
const JOINED_CELLS: f64 = 4.0;

/// What a level's kinds of work took, timed on its own thread as it is
/// cleared, each a [`Clock`] (decision 0126): laying the stock it starts
/// from, the steering (every heading tried for a step, and its halvings) and
/// within it each heading tried, the widths of cut read along moves, each
/// move swept out of the stock, the next start found along the lines the
/// tool has stood clear on, the situation everywhere, the routes staying
/// down, the entries, the passes whole and what is left told as the level
/// ends. A kind timed within another, the steering within a pass, is in
/// both.
#[derive(Debug, Clone, Copy, Default)]
struct Clocks {
    setup: Clock,
    steer: Clock,
    tries: Clock,
    width: Clock,
    sweep: Clock,
    starts: Clock,
    everywhere: Clock,
    routes: Clock,
    entries: Clock,
    passes: Clock,
    ending: Clock,
}

/// The run's meters for [`Clocks`], within the stage `clearing`.
#[derive(Debug, Clone, Default)]
struct Meters {
    setup: Meter,
    steer: Meter,
    tries: Meter,
    width: Meter,
    sweep: Meter,
    starts: Meter,
    everywhere: Meter,
    routes: Meter,
    entries: Meter,
    passes: Meter,
    ending: Meter,
}

impl Meters {
    fn of(timer: &Timer) -> Self {
        let t = timer.within("clearing");
        Self {
            setup: t.meter("setup"),
            steer: t.meter("steer"),
            tries: t.meter("steer/tries"),
            width: t.meter("width_along"),
            sweep: t.meter("sweep"),
            starts: t.meter("starts"),
            everywhere: t.meter("situation_everywhere"),
            routes: t.meter("routes"),
            entries: t.meter("entries"),
            passes: t.meter("passes"),
            ending: t.meter("ending"),
        }
    }

    /// What one level's `clocks` timed, added.
    fn add(&self, c: Clocks) {
        self.setup.add(c.setup);
        self.steer.add(c.steer);
        self.tries.add(c.tries);
        self.width.add(c.width);
        self.sweep.add(c.sweep);
        self.starts.add(c.starts);
        self.everywhere.add(c.everywhere);
        self.routes.add(c.routes);
        self.entries.add(c.entries);
        self.passes.add(c.passes);
        self.ending.add(c.ending);
    }
}

impl LevelParams {
    /// The width of cut a side cut takes where its arc in material is `arc`:
    /// `R (1 − cos arc)`, a full slot past half a turn. What the steering's
    /// arcs carry over to as it steers by the width of cut (decision 0073).
    fn wide(&self, arc: f64) -> f64 {
        self.radius * (1.0 - arc.clamp(0.0, PI).cos())
    }

    /// The target as a width, and the band about it close enough: the
    /// target's arc, less and more what is close enough to it, carried over.
    fn band(&self) -> (f64, f64, f64) {
        (
            self.wide(self.target),
            self.wide(self.target - self.within),
            self.wide(self.target + self.within),
        )
    }

    /// A width under this is cutting air: the air's arc carried over.
    fn air_width(&self) -> f64 {
        self.wide(self.air)
    }

    fn new(p: &AdaptiveParams, radius: f64) -> Self {
        let angle = |width: f64| (1.0 - (width / radius).min(2.0)).clamp(-1.0, 1.0).acos();
        let target = angle(p.optimal_load);
        let right = match p.direction {
            CutDirection::Climb | CutDirection::BothWays => p.climb_right,
            CutDirection::Conventional => !p.climb_right,
        };
        let side = if right { Side::Right } else { Side::Left };
        let cells = std::env::var("CAMCRAFT_TRIAL_CELLS")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|c| *c >= 4.0)
            .unwrap_or(RADIUS_CELLS);
        let pitch = (radius / cells)
            .min(p.optimal_load.min(2.0 * radius) / LOAD_CELLS)
            .max(radius / MOST_RADIUS_CELLS);
        Self {
            pitch,
            trace: 0.5 * pitch,
            joined: (p.tolerance * SWEPT_ARC_TOLERANCES).max(JOINED_CELLS * pitch),
            radius,
            load: p.optimal_load.min(2.0 * radius),
            radial_stock: p.radial_stock,
            target,
            within: (target * WITHIN_SHARE).max(WITHIN_LEAST),
            limit: angle(LIMIT_LOADS * p.optimal_load),
            air: (target * AIR_SHARE).max(AIR_LEAST),
            longest: (radius * LONGEST_RADII).max(p.tolerance),
            shortest: (radius * SHORTEST_RADII)
                .max(p.tolerance * SHORTEST_TOLERANCES)
                .min(radius * LONGEST_RADII),
            sliver: (p.tolerance * SLIVER_TOLERANCES).max(SLIVER_CELLS * pitch),
            thin: p.tolerance * SLIVER_TOLERANCES,
            arc: p.tolerance * ARC_TOLERANCES,
            swept_arc: p.tolerance * SWEPT_ARC_TOLERANCES,
            smoothing: p.smoothing.unwrap_or(0.0).max(0.0),
            coarse: (p.tolerance * COARSE_TOLERANCES).max(radius * COARSE_RADII),
            side,
            both_ways: p.direction == CutDirection::BothWays,
            helix_radius: p.helix_radius,
            least_helix_radius: p.least_helix_radius,
            stay_down: p.stay_down,
            lift_to: p.top + p.safe_distance,
            stay_down_level: p.stay_down_level.clamp(0.0, 1.0),
            stay_down_clearance: p.stay_down_clearance.max(0.0),
            slot_clearing: p.slot_clearing,
            ramp_angle: p.ramp_angle,
            safe_distance: p.safe_distance,
            slot_stepdown: p.slot_stepdown,
            ramps: p.ramps(),
            machine_cavities: p.machine_cavities,
            feed_from_cut: p.feed_from_cut && p.machine.is_some(),
            tolerance: p.tolerance,
            watch: p.watch.clone(),
            meters: Meters::of(p.watch.timer()),
        }
    }
}

/// How a pass is arrived at.
#[derive(Debug, Clone, PartialEq)]
enum Arrive {
    /// However the linker sees fit: lifting clear, and going down, by a helix
    /// where it starts in material.
    Link,
    /// Across at the level, through what is cleared: straight, or by `via`,
    /// the corners it goes round on the way.
    Stay {
        /// Where it turns between where it was and where the pass starts.
        via: Vec<DVec2>,
    },
    /// Up from where a pass of a level below in the slab ended, `after`, by
    /// its level and its place among that level's passes, to this level, and
    /// across at it through what is cleared, from `at`, where it ended, by
    /// `via`. Above where a level has cut, everything is cut, up to the slab's
    /// top: the column the tool rises in is clear.
    Rise {
        /// The level and the pass it comes up from.
        after: (usize, usize),
        /// Where that pass ended.
        at: DVec2,
        /// Where it turns on the way across.
        via: Vec<DVec2>,
    },
    /// Down into material with no way in from the side: a helix about
    /// `centre`, as the tool's centre goes, ending where the pass starts;
    /// straight down for one with no radius.
    Enter {
        /// The helix's axis.
        centre: DVec2,
    },
    /// Down into material with no way in from the side and no room for a
    /// helix, or with slot clearing: back and forth along `way`, or round it
    /// where it closes, then once along it at the level, ending where the
    /// pass starts, its first point.
    Ramp {
        /// What it ramps along.
        way: Vec<DVec2>,
        /// Whether it is a slot along the area's middle, the whole tool in
        /// the material, which goes down no more than the slot's stepdown a
        /// lap.
        slot: bool,
    },
}

/// The stretch of a leg of a way across that the steering's books vouch is
/// in air, from where it starts to where it ends, where there is one
/// (decision 0070).
type AirStretch = Option<[DVec2; 2]>;

/// One pass of a level: how it is arrived at, the points the tool's centre
/// goes through, which side of it its material is on, and, point by point,
/// what the steering read of the move to it, where it is fed from the cut:
/// the largest share of the chip load a tooth takes along it, at its two ends
/// and half way ([`Engaged::lead`]), and whether its books vouch it is in air;
/// nothing for the first point, where the steering did not read the move,
/// and where it is not fed from the cut.
///
/// [`Engaged::lead`]: camcraft_geom::engagement::Engaged::lead
#[derive(Debug, Clone, PartialEq)]
struct Pass {
    arrive: Arrive,
    points: Vec<DVec2>,
    side: Side,
    leads: Vec<Option<f64>>,
    /// Point by point, the width of the cut the move to it takes along
    /// itself, where it was read: the area it newly takes out of the level's
    /// record over its length, the cells it clears counted. Nothing for the
    /// first point, nor for a move it was not read on.
    widths: Vec<Option<f64>>,
    /// Leg by leg of the way it stays down to it by, the stretch the
    /// steering's books vouch is in air ([`Clearing::vouched`]), where it is
    /// fed from the cut: empty otherwise.
    arrive_air: Vec<AirStretch>,
}

impl Pass {
    /// A pass along `points` the steering did not read.
    fn unread(arrive: Arrive, points: Vec<DVec2>, side: Side) -> Self {
        let widths = vec![None; points.len()];
        Self::read(arrive, points, side, widths)
    }

    /// A pass along `points` whose moves' widths along themselves are
    /// `widths`, point by point, and whose chip the steering did not read.
    fn read(arrive: Arrive, points: Vec<DVec2>, side: Side, widths: Vec<Option<f64>>) -> Self {
        let leads = vec![None; points.len()];
        Self {
            arrive,
            points,
            side,
            leads,
            widths,
            arrive_air: Vec::new(),
        }
    }
}

/// Where a pass of a level below in the slab ended, which a pass of a level
/// above may rise from: the point, and the level and pass, as
/// [`Arrive::Rise`] has them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Arrival {
    at: DVec2,
    after: (usize, usize),
}

/// How the tool may come to a level: where passes of the levels below in
/// its slab ended, that it may rise from, and, cut by area, the areas of the
/// slab, each of which it comes to where its own last pass below ended.
#[derive(Debug, Clone, Default)]
struct Approach {
    arrivals: Vec<Arrival>,
    areas: Option<Vec<Indexed>>,
    /// Which of its slab's levels the level is, the slab's own the 0th.
    level: usize,
}

/// One level's passes.
#[derive(Debug, Clone)]
struct LevelCut {
    z: f64,
    passes: Vec<Pass>,
    /// Where it went down into closed areas, and the radius of each helix.
    helixes: Vec<(DVec2, f64)>,
    left: f64,
    no_room: u64,
    /// Whether closed areas were left, as it was not to machine cavities.
    cavities: bool,
    overloads: u64,
    /// Closed areas first cut a slot along their middle.
    slots: u64,
    /// How often each guard, cap and fallback changed its passes.
    guards: Guards,
    /// What it left that the tool could reach, and why.
    leftover: Option<Leftover>,
}

impl LevelCut {
    /// Each line the tool's centre ran along at this level, in order, to `each`:
    /// its passes, the links between them made at the level, and its ramps
    /// down, each as it ends, along it at the level.
    fn swept(
        &self,
        mut each: impl FnMut(&[DVec2]) -> Result<(), StrategyError>,
    ) -> Result<(), StrategyError> {
        let mut at: Option<DVec2> = None;
        for Pass { arrive, points, .. } in &self.passes {
            if let Arrive::Ramp { way, .. } = arrive {
                each(way)?;
            }
            let from = match arrive {
                Arrive::Stay { .. } => at,
                Arrive::Rise { at, .. } => Some(*at),
                _ => None,
            };
            if let (Arrive::Stay { via } | Arrive::Rise { via, .. }, Some(a), Some(&b)) =
                (arrive, from, points.first())
            {
                let way: Vec<DVec2> = std::iter::once(a)
                    .chain(via.iter().copied())
                    .chain(std::iter::once(b))
                    .collect();
                each(&way)?;
            }
            each(points)?;
            at = points.last().copied();
        }
        Ok(())
    }
}

/// Which side of the tool the material is kept on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Right,
    Left,
}

impl Side {
    /// Which way turning toward the material rotates, counter-clockwise positive.
    fn toward(self) -> f64 {
        match self {
            Side::Right => -1.0,
            Side::Left => 1.0,
        }
    }

    /// The other side.
    fn opposite(self) -> Self {
        match self {
            Side::Right => Side::Left,
            Side::Left => Side::Right,
        }
    }

    /// Square to `d`, away from the material: a quarter turn the other way
    /// from it.
    fn away(self, d: DVec2) -> DVec2 {
        match self {
            Side::Right => d.perp(),
            Side::Left => -d.perp(),
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
mod tests;
