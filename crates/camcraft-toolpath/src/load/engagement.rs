//! What of the tool is in material along each move, read from the simulated
//! material as a run cuts it.
//!
//! # What is read
//!
//! Before each move cuts, the material it meets is read where the move will
//! be, at the simulator's own step, half a cell, at the middle of each step.
//! At each sample the tool's surface is two kinds of element:
//!
//! - **its profile**, the underside a flat, ball, bullnose or V-bit turns
//!   about its axis: one element at each cell of its footprint, at that
//!   cell's distance `d` from the axis, its outward normal turned from
//!   straight down by the profile's slope there (level for a flat cutter's
//!   end, upright at a ball's equator);
//! - **its side**, upright above the profile's rim: one element at each of
//!   as many places round the axis as a cell's width allows, its normal
//!   straight out.
//!
//! An element is **in material** where the material stands above it: a
//! profile element where its cell's material is higher than the profile
//! there, a side element where the material just outside the rim is higher
//! than the rim's foot. It **cuts** where it also moves into the material:
//! where `f · n > 0`, `f` the unit direction the tool travels in, in three
//! dimensions, and `n` its normal. Its chip is then `fz · (f · n)` for a
//! chip load `fz`, one rule for every shape of tool ([decision 0054]): for a
//! flat cutter's side it is the textbook `fz · sin φ`.
//!
//! # Why the material before the move is right
//!
//! The material read is as it stands before the move cuts any of it, not
//! before each sample. A tool is convex (everything here is), so a point of
//! its surface moving into the material was in none of the places the tool
//! held earlier along a straight move: what an element that cuts meets, the
//! move has not yet taken. An element that does not cut is never counted, so
//! what the move has taken behind the tool does not matter. Along an arc this
//! holds but for elements nearly square to the way it goes, whose chip is
//! nearly nothing.
//!
//! The side is read just outside the rim, at the nearest cell to a point half
//! a cell's diagonal beyond it, so that the cell it reads is one no place of
//! the tool on the move before reached: the material the side is about to
//! meet, not what the last move left at its edge.
//!
//! # Whether the tool goes on to cut what the side reads
//!
//! A cell read outside the rim is one the tool has not reached yet, and may
//! never reach: a wall it runs beside, or one it stops short of or turns
//! away from. So each cell ahead is asked whether the path after the
//! sample, the rest of its move and the moves after it, brings the tool over
//! it low enough to lower it, as the simulator decides that of a cell
//! ([`Stock::lowers`]); the path is followed until it leaves the circle
//! within which the tool can reach the cell, its radius and the cell's
//! distance from the tip together. A cell ahead the tool does not cut is not
//! in material it meets; one beside the band it sweeps is in the arc, as
//! the side at its flank is in material, but is no measure of how deep the
//! cut is ([`Recorder::side`]). A run links its paths over the material as
//! it cuts them, so what follows the moves known so far is not yet known:
//! a move whose samples wait on it is kept back until the next moves come,
//! and the end of the path settles the rest.
//!
//! # What it costs
//!
//! Every sample of every move that may cut is read, so the reading is kept
//! lean: a tip above the highest the material stood when the operation
//! began meets nothing; a flat cutter's level end is read only going down,
//! and then only until a cell in material is found; the profile is passed
//! over cell by cell against a table of how low it comes, before it is
//! worked out exactly; and where the profile is read, a move's samples,
//! each reading the material alone, are read side by side, in order, so the
//! same on any number of threads.
//!
//! # What is kept
//!
//! Each sample's largest `f · n` over the elements that cut, to a 255th, and
//! for each move the most of the side's leading half in material at once,
//! how far above the tip the material it cuts reached, whether it ever
//! stood across the whole width, and on which sides of the tool, square to
//! the way it goes, it left a wall ([`Walls`], what a grain's tear-out is
//! read from, [decision 0061]). Nothing about speed: the chip follows from these
//! and the speed the machine reaches ([`super::chips`]), so a change to how
//! the machine moves needs no new run.
//!
//! [decision 0054]: ../../../../docs/decisions/0054-the-chip-a-tooth-takes.md
//! [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md

use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2, TAU};

use camcraft_geom::heightmap::HeightMap;
use camcraft_geom::mesh::distance_to_segment;
use camcraft_geom::steps::bounded_count;
use camcraft_job::tool_shape::{Cutter, ToolProfile};
use camcraft_sim::stock::{MoveCut, Stock, SweptTool, Watcher};
use glam::{DVec2, DVec3};
use rayon::prelude::*;

use super::plunges::PlungeWatch;
use super::sense::Lift;
use crate::cutter::dropcutter::DropTest;
use crate::path::simadapt::sim_move;
use crate::path::toolpath::{FeedKind, Move, MoveKind, MoveRole};

/// How far material must stand above the tool's surface to be in it, in
/// millimetres. The material is kept in `f32`, which at a metre from zero
/// rounds by 0.06 µm: a micron is far past rounding, and far under any chip.
pub(super) const IN_MATERIAL: f64 = 1.0e-3;

/// Whether a depth the reading gives, `depth`, is deeper than `limit`, both
/// in millimetres: by more than the reading can tell, [`IN_MATERIAL`], the
/// material being kept in `f32`. A cut 3 mm deep read a few millionths over
/// is not past a line at 3 mm.
pub fn deeper_than(depth: f64, limit: f64) -> bool {
    depth > limit + IN_MATERIAL
}

/// How finely a chip is known, in millimetres, where a tooth's chip load is
/// `fz`: a sample's `f · n` is kept to a 255th ([`LEAD_SCALE`]), so its chip
/// to half of one of `fz`.
pub fn chip_known(fz: f64) -> f64 {
    fz / (2.0 * LEAD_SCALE)
}

/// Shorter than this, in millimetres, a move goes nowhere and meets nothing.
const NO_LENGTH: f64 = 1.0e-9;

/// The share of the half circle ahead the side must have in material for a
/// cut to be full width. A cut 99.4% of the diameter wide has 171° of it in
/// material (`acos(1 − 2·0.994)`); a slot has all 180°, less a place round
/// the axis either side where the cell read falls on the wall's edge.
const FULL_WIDTH: f64 = 0.95;

/// How many steps of squared distance the profile's lowest is tabled at
/// (a recorder's `under`): fine enough that few cells pass the table and fail
/// the profile, small enough to stay at hand.
const UNDER: usize = 1024;

/// How many cells of a row the profile is first held over together: as many
/// as are compared in a few instructions, and few enough that the profile
/// rises little across them.
const FEW: usize = 16;

/// How much lower than tabled the profile is taken over cells passed over
/// together, in millimetres: past any rounding of where they lie, so that
/// none is passed over that would be read on its own.
const LESS: f64 = 1.0e-9;

/// Samples a move must have before they are read in parallel, where each
/// reads the profile over the tool's footprint: each then costs several
/// microseconds (a 9.5 mm ball on 0.13 mm cells, about ten), and sharing
/// work out between threads a few. Reading only the side costs under one,
/// and is not shared out.
const PARALLEL_SAMPLES: u32 = 4;

/// The scale a sample's leading `f · n` is kept to: 255ths of one, to 0.4%,
/// well under the half cell the material's own edges are found to.
const LEAD_SCALE: f64 = 255.0;

/// What one move met.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Met {
    /// Its first sample among the operation's.
    first: u32,
    /// How many samples it was read at: none where it met no material.
    samples: u32,
    /// How far above the tip the material it met reached, at most, in
    /// millimetres.
    pub depth: f32,
    /// The most of the side's leading half in material at once, in radians:
    /// the side's arc of engagement, π across a slot. Nothing where the side
    /// met no material.
    pub arc: f32,
    /// Where the side was in material across the whole width ahead
    /// ([`FULL_WIDTH`]), how deep the material it cut stood everywhere
    /// across it, the least of the cells ahead it cut at a sample, at most
    /// over its samples, in millimetres: nothing where it never was. A slot's
    /// lap takes its own layer between walls taller than it, and a corner
    /// the next move drives into is not across the width.
    pub full_width_depth: f32,
    /// How much material the simulator took on the move, in cubic
    /// millimetres ([`MoveCut::removed`]): kept for every move that took any,
    /// read or not, as a rapid's or a link's is not.
    pub removed: f32,
    /// How many of its samples cut on the right of the way it goes, on the
    /// left, and on both or straight ahead ([`super::sense::SIDES`]), as
    /// `Sample::cuts_on` says: where its profile cuts, the side that cut
    /// lies on; where only its side does, the side's own. A sample that cut
    /// nothing going along, none.
    pub sides: [u32; 3],
    /// Which sides of the tool left a wall, at any of its samples.
    pub walls: Walls,
}

/// Which sides of the tool, square to the way it goes, were in material:
/// where it leaves a wall on its left, its right, or both, as in a slot. The
/// side is read at as many places round the axis as a cell allows; the place
/// read nearest square to the way the tool goes on each side says whether
/// that side leaves a wall.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Walls {
    /// A wall on the tool's left, seen from above, going the way it goes.
    pub left: bool,
    /// A wall on its right.
    pub right: bool,
}

impl std::ops::BitOrAssign for Walls {
    fn bitor_assign(&mut self, other: Self) {
        self.left |= other.left;
        self.right |= other.right;
    }
}

impl Met {
    /// Whether it met material anywhere along it.
    pub fn engaged(&self) -> bool {
        self.samples > 0
    }

    /// How many samples it was read at, evenly along it, each at the middle
    /// of its share: none where it met no material.
    pub fn samples(&self) -> u32 {
        self.samples
    }

    /// Whether the cut was ever full width.
    pub fn full_width(&self) -> bool {
        self.full_width_depth > 0.0
    }
}

/// What an operation's tool met along its path: a [`Met`] for each of its
/// moves, by its place in the path.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Engagement {
    moves: Vec<Met>,
    /// Each sample's leading `f · n`, in [`LEAD_SCALE`]ths; at least one
    /// where anything was in material.
    leads: Vec<u8>,
    /// Each sample's side, beside its lead: [`CutOn::pack`]ed, or
    /// [`CutOn::NONE`] where it cut on none going along.
    cut_on: Vec<u8>,
    /// The tool's diameter, in millimetres.
    pub diameter: f64,
    /// How many flutes the tool has, where the job says.
    pub flutes: Option<u32>,
    /// How many moves that met material were not kept, once the
    /// operation's samples passed what a `u32` counts.
    unread: usize,
    /// Each lift out of the material and back down, in order.
    lifts: Vec<Lift>,
    /// How high the tool's underside stands over its tip at each of
    /// [`UNDER`] rings of equal area out to its rim, from the axis: what its
    /// own body's volume is worked out from ([`Engagement::own_volume`]).
    underside: Vec<f32>,
}

impl Engagement {
    /// About how many bytes it holds, itself and all it owns.
    pub fn bytes(&self) -> usize {
        size_of::<Self>()
            + self.moves.len() * size_of::<Met>()
            + self.leads.len()
            + self.cut_on.len()
            + self.lifts.len() * size_of::<Lift>()
            + self.underside.len() * size_of::<f32>()
    }

    /// How many moves that met material were not kept, the operation's
    /// samples having passed what a `u32` counts: none on any but a vast
    /// operation.
    pub fn unread(&self) -> usize {
        self.unread
    }

    /// Each lift out of the material and back down, in order.
    pub fn lifts(&self) -> &[Lift] {
        &self.lifts
    }

    /// The volume of the tool's own body from its tip up to `depth`, in
    /// cubic millimetres: what it takes sunk straight down that far into
    /// solid material.
    pub fn own_volume(&self, depth: f64) -> f64 {
        if depth <= 0.0 || self.underside.is_empty() {
            return 0.0;
        }
        let r = self.diameter / 2.0;
        #[allow(clippy::cast_precision_loss)]
        let ring = std::f64::consts::PI * r * r / self.underside.len() as f64;
        self.underside
            .iter()
            .map(|&h| (depth - f64::from(h)).max(0.0) * ring)
            .sum()
    }

    /// How much of the tool's end, seen from below, stands within `depth` of
    /// its tip, in square millimetres: what of it is in the cut going
    /// straight down with material `depth` above the tip. A flat end's all
    /// of it at any depth; a point's or a ball's only as wide as the material
    /// reaches up it, a 90° point 3.25 mm in a circle 6.5 mm across.
    pub fn end_in_cut(&self, depth: f64) -> f64 {
        let r = self.diameter / 2.0;
        let whole = std::f64::consts::PI * r * r;
        if self.underside.is_empty() {
            return whole;
        }
        let under = self
            .underside
            .iter()
            .filter(|&&h| f64::from(h) < depth)
            .count();
        #[allow(clippy::cast_precision_loss)]
        let share = under as f64 / self.underside.len() as f64;
        whole * share
    }

    /// What move `i` of the path met: nothing past the last that met any.
    pub fn met(&self, i: usize) -> Met {
        self.moves.get(i).copied().unwrap_or_default()
    }

    /// How many moves it holds: the path's, or fewer where its last met
    /// nothing.
    pub fn len(&self) -> usize {
        self.moves.len()
    }

    /// Whether no move met anything.
    pub fn is_empty(&self) -> bool {
        self.moves.iter().all(|m| !m.engaged())
    }

    /// Move `i`'s samples, in order along it: each its largest `f · n` over
    /// the elements that cut, from 0 to 1, or `None` where nothing was in
    /// material.
    pub fn leads(&self, i: usize) -> impl Iterator<Item = Option<f64>> + '_ {
        let m = self.met(i);
        let (first, n) = (m.first as usize, m.samples as usize);
        self.leads
            .get(first..first + n)
            .unwrap_or_default()
            .iter()
            .map(|&q| (q > 0).then(|| f64::from(q) / LEAD_SCALE))
    }

    /// Which side sample `j` of move `i` cut on going along, and what of the
    /// tool decided it ([`Sample::cuts_on`]): nothing where it cut on none,
    /// or the move has no such sample.
    pub fn cut_on(&self, i: usize, j: usize) -> Option<CutOn> {
        let m = self.met(i);
        if j >= m.samples as usize {
            return None;
        }
        self.cut_on
            .get(m.first as usize + j)
            .copied()
            .and_then(CutOn::unpack)
    }

    /// Forget every sample from `first` on.
    fn forget_from(&mut self, first: usize) {
        self.leads.truncate(first);
        self.cut_on.truncate(first);
    }
}

/// Which side of the way it goes a sample cut on, and what of the tool
/// decided it ([`Sample::cuts_on`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CutOn {
    /// The side, by its place in [`super::sense::SIDES`].
    pub side: u8,
    /// Whether the tool's shaped end decided it: a ball's, a bullnose's, a
    /// V-bit's or a taper's profile cutting going along, which cuts the
    /// surface it leaves where what it takes lies off from it. Else only
    /// the upright side cut, as a flat cutter's going along, and its arc
    /// decided: the side that cuts is the side that makes the wall.
    pub by_end: bool,
}

impl CutOn {
    /// Kept for a sample that cut on no side going along.
    const NONE: u8 = 3;
    /// The bit kept where the end decided.
    const BY_END: u8 = 4;

    /// As kept, in a byte.
    fn pack(on: Option<Self>) -> u8 {
        on.map_or(Self::NONE, |c| {
            c.side | if c.by_end { Self::BY_END } else { 0 }
        })
    }

    /// As [`CutOn::pack`] kept it.
    fn unpack(b: u8) -> Option<Self> {
        let side = b & !Self::BY_END;
        (side < Self::NONE).then_some(Self {
            side,
            by_end: b & Self::BY_END != 0,
        })
    }
}

/// What one sample of a move met: the largest `f · n` over the elements that
/// cut, how far above the tip the material reached, at most and everywhere
/// across the side's cut, and the side's arc in material ahead.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Sample {
    pub(crate) lead: f64,
    pub(crate) depth: f64,
    pub(crate) arc: f64,
    /// How deep the material the side cuts ahead stands everywhere across
    /// it: the least of the cells ahead it goes on to cut. The depth of a
    /// full-width cut ([`Met::full_width_depth`]).
    pub(crate) across: f64,
    /// Which side of the way it goes the side's material is, by its place
    /// in [`super::sense::SIDES`], where the side met any.
    pub(crate) side: u8,
    /// Which sides of the tool, square to the way it goes, leave a wall.
    pub(crate) walls: Walls,
    /// What the profile cut, going along the level: how much, each element
    /// that cuts weighed by what it sweeps away ([`Recorder::profile`]), and
    /// of it, how far to the left of the axis it lies, from -1 (all of it at
    /// the rim on the right) to 1 (on the left), summed with the same
    /// weights. Nothing where the profile cut nothing, or the tool went
    /// straight up or down.
    pub(crate) profile: (f64, f64),
}

/// How far to one side of the axis, as a share of the radius, the profile's
/// cut must lie on the whole for the sample to cut on that side, rather than
/// ahead: a ball stepping over on level ground cuts the crescent beside the
/// last pass, on the side still to finish, well past it; one riding a
/// groove its own width, straight ahead.
const PROFILE_SIDE: f64 = 0.2;

/// The least the profile is taken to lie from upright where it weighs what
/// it sweeps away ([`Sample::profile`]): its surface over a cell grows as
/// it stands up toward a ball's equator, and is held to ten times the cell
/// there.
const MOST_UPRIGHT: f64 = 0.1;

impl Sample {
    /// Which side of the way it goes the tool cuts on, by its place in
    /// [`super::sense::SIDES`]: where its profile cuts (a ball's, a
    /// bullnose's, a V-bit's: where it cuts the surface it leaves), the side
    /// most of that lies on, or ahead where it lies about the axis; where
    /// only its side cuts (a flat cutter's going along, or a ball's flutes
    /// above its equator over a level its profile is clear of), the side's
    /// own ([`Tally::done`]). `None` where neither cuts going along.
    pub(crate) fn cuts_on(&self) -> Option<u8> {
        let (weight, left) = self.profile;
        if weight > 0.0 {
            let mean = left / weight;
            return Some(if mean <= -PROFILE_SIDE {
                0
            } else if mean >= PROFILE_SIDE {
                1
            } else {
                2
            });
        }
        (self.arc > 0.0).then_some(self.side)
    }

    /// [`Sample::cuts_on`], with whether the tool's shaped end decided it:
    /// never a level end's, which cuts only going down, all of it alike, and
    /// leaves level floor, `level` saying whether the tool's end is so.
    pub(crate) fn cut_on(&self, level: bool) -> Option<CutOn> {
        self.cuts_on().map(|side| CutOn {
            side,
            by_end: !level && self.profile.0 > 0.0,
        })
    }
}

/// Whether the tool, going on along its path from a sample, cuts a cell the
/// side read there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// It comes over the cell low enough to lower it.
    Cut,
    /// It goes out of reach of the cell first, or the path ends.
    Not,
    /// The moves known so far do not say: what follows them does.
    Unknown,
}

/// An element of the side in material: the cell it read, at its centre and
/// as high as it stood, and how deep it stood above the tip; its `f · n`; how squarely it meets the way the tool
/// goes along the level; whether its cell lies beside the band the tool
/// sweeps going on; and whether the tool cuts it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Element {
    cell: DVec2,
    height: f64,
    /// How deep the material stands above the tip in its cell ([`Depth`]).
    depth: f64,
    lead: f64,
    square: f64,
    /// How far to the left of the way the tool goes along the level its
    /// place round the rim lies, from -1 (right) to 1 (left).
    across: f64,
    beside: bool,
    verdict: Verdict,
    /// How far along the path the tool was followed asking, where the moves
    /// then known did not say.
    gone: f64,
}

/// What the side read at a sample: settled, or each of its elements in
/// material, where some wait on moves not yet known.
enum Side {
    Settled(Option<Sample>),
    Open(Vec<Element>),
}

/// What a sample's side elements in material add up to, as they are found.
#[derive(Debug, Clone, Copy, Default)]
struct Tally {
    found: Sample,
    /// The least depth of the cells ahead it cuts, where there are any.
    least: Option<f64>,
    squarest: f64,
    any: bool,
    /// Whether material was found at the rim's right flank, square to the
    /// way it goes, and at its left.
    right: bool,
    left: bool,
}

impl Tally {
    /// Add `e`, standing for `each` of the side's round: how deep from a cell the tool cuts, in the arc and with
    /// its chip beside the band or cut ([`Recorder::side`]).
    fn add(&mut self, e: &Element, each: f64) {
        if e.verdict == Verdict::Cut {
            let d = e.depth;
            self.found.depth = self.found.depth.max(d);
            self.least = Some(self.least.map_or(d, |l| l.min(d)));
        }
        if e.beside || e.verdict == Verdict::Cut {
            self.any = true;
            self.squarest = self.squarest.max(e.square);
            self.found.lead = self.found.lead.max(e.lead);
            self.found.arc += each;
            // The places nearest the flanks lie within one place of them.
            let flank = each.cos() - 1.0e-9;
            self.left |= e.across >= flank;
            self.right |= e.across <= -flank;
        }
    }

    /// What they come to: nothing where none is in the arc, or where none
    /// meets material squarely enough ahead to be told from the edge of
    /// what the tool has passed (`least_square`).
    fn done(self, least_square: f64) -> Option<Sample> {
        let side = match (self.right, self.left) {
            (true, false) => 0,
            (false, true) => 1,
            _ => 2,
        };
        let walls = Walls {
            left: self.left,
            right: self.right,
        };
        (self.any && self.squarest >= least_square).then_some(Sample {
            side,
            walls,
            across: self.least.unwrap_or(0.0),
            ..self.found
        })
    }
}

/// How deep the material stands above a tool's tip, read where the material
/// is: in column `(ix, iy)`, whose top is `top`, above the tip's height `z`.
/// Chosen once a sample, so a stock with nothing beneath reads as it always
/// has, the top less the tip ([decision 0079]).
///
/// [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md
trait Depth: Copy {
    fn depth(self, ix: u32, iy: u32, top: f64, z: f64) -> f64;
}

/// Nothing beneath the tops: the material stands from the top all the way
/// down past the tip.
#[derive(Clone, Copy)]
struct Top;

impl Depth for Top {
    fn depth(self, _: u32, _: u32, top: f64, z: f64) -> f64 {
        top - z
    }
}

/// Something beneath the tops, a stock carried from an earlier setup: only
/// the material above the tip, not a void or what is under a raised bottom.
#[derive(Clone, Copy)]
struct Beneath<'a>(&'a Stock);

impl Depth for Beneath<'_> {
    fn depth(self, ix: u32, iy: u32, _: f64, z: f64) -> f64 {
        self.0.above(ix, iy, z).unwrap_or(0.0)
    }
}

/// Of a sample, what its side met and what its profile met, together.
fn join(side: Option<Sample>, profile: Option<Sample>) -> Option<Sample> {
    match (side, profile) {
        (Some(s), Some(p)) => Some(Sample {
            lead: s.lead.max(p.lead),
            depth: s.depth.max(p.depth),
            arc: s.arc,
            across: s.across,
            side: s.side,
            walls: s.walls,
            profile: p.profile,
        }),
        (s, p) => s.or(p),
    }
}

/// What one sample read: settled, or the side's elements waiting on moves
/// not yet known, with the tip and what the profile met.
#[derive(Debug, Clone, PartialEq)]
enum Read {
    Settled(Option<Sample>),
    Open {
        tip: DVec3,
        profile: Option<Sample>,
        side: Vec<Element>,
    },
}

/// A move read, kept back until what follows the path known so far settles
/// its samples: as move `at` of the path, and what the sweep then said it
/// cut, once it has.
#[derive(Debug, Clone, PartialEq)]
struct Queued {
    at: usize,
    samples: Vec<Read>,
    cut: Option<MoveCut>,
}

/// Straight pieces of a path, as the sweep cuts it ([`Stock::pieces`]), in order.
type Pieces<'a> = &'a [(DVec3, DVec3)];

/// What says of a cell the side reads whether the tool goes on to cut it
/// ([`verdict`]), and whether the tool goes on straight and level past
/// every cell it reads, cutting each one ahead of it.
type Decide<'a> = (&'a dyn Fn(DVec2, f64) -> (Verdict, f64), bool);

/// The tool the reading asks the simulator about: the same cutter the sweep
/// cuts with, as an [`EffectiveTool`](crate::cutter::allowance::EffectiveTool)
/// sweeps its base.
struct Swept<'a>(&'a Cutter);

impl SweptTool for Swept<'_> {
    fn max_radius(&self) -> f64 {
        self.0.max_radius()
    }
    fn height_at(&self, d: f64) -> Option<f64> {
        self.0.height_at(d)
    }
}

/// The path on from a sample with its tip at `tip`, as the sweep cuts it:
/// the rest of the piece it is on, where it is on one, then `rest`, in
/// order; `gone` along it already, where it goes on from a walk the moves
/// then known did not settle.
#[derive(Clone, Copy)]
struct Onward<'a> {
    tip: DVec3,
    first: Option<(DVec3, DVec3)>,
    rest: [Pieces<'a>; 2],
    gone: f64,
}

/// Whether the tool, `radius` across at most, cuts the cell at `cell`,
/// standing at `height`, read by the side at a sample, going on along
/// `onward`: as the simulator decides it ([`Stock::lowers`]); and how far it
/// went along the path asking, for a walk not settled.
///
/// The tool can reach the cell only from within its radius of it, so from
/// within its radius and the cell's distance from the tip of the tip: once
/// the path has left that circle, it is going elsewhere, and does not cut the
/// cell. Nor once it has gone as far as round that circle inside it, as a
/// small helix does: what it cuts then it cuts on a later turn, not as it
/// goes on from the sample.
///
/// Along a level piece no higher than the sample's tip the simulator's
/// answer is the cell's distance from the piece against the radius alone:
/// the side reads a cell only where its material stands above the profile's
/// rim, the highest the profile comes, by more than [`IN_MATERIAL`]. So it is
/// worked out so there, without the profile, as the reading asks it of most
/// cells of every sample.
fn verdict(
    stock: &Stock,
    (tool, radius): (&Swept<'_>, f64),
    onward: &Onward<'_>,
    (cell, height): (DVec2, f64),
) -> (Verdict, f64) {
    let tip = onward.tip;
    let reach = radius + cell.distance(tip.truncate());
    let round = TAU * reach;
    let [after, more] = onward.rest;
    let pieces = onward.first.iter().chain(after).chain(more).copied();
    let mut gone = onward.gone;
    for (a, b) in pieces {
        let cuts = if (a.z - b.z).abs() <= STRAIGHT && a.z.min(b.z) <= tip.z + STRAIGHT {
            distance_to_segment(cell, a.truncate(), b.truncate()) <= radius
        } else {
            stock.lowers((a, b), tool, cell, height)
        };
        if cuts {
            return (Verdict::Cut, gone);
        }
        gone += a.distance(b);
        if b.truncate().distance(tip.truncate()) > reach || gone > round {
            return (Verdict::Not, gone);
        }
    }
    (Verdict::Unknown, gone)
}

/// How far a piece may climb and still be level, in millimetres: the
/// simulator's own.
const STRAIGHT: f64 = 1.0e-9;

/// Reads what a tool meets, move by move, as the material is cut.
#[derive(Debug, Clone)]
pub struct Recorder {
    tool: Cutter,
    radius: f64,
    /// How high above the tip the side starts: the profile's height at its
    /// rim.
    foot: f64,
    /// Whether the profile is level everywhere inside its rim, as a flat
    /// cutter's end is: its elements then cut only going down.
    level: bool,
    /// The side's elements, as unit directions out from the axis.
    round: Vec<DVec2>,
    /// Where the material each of them meets is read, from the axis, in
    /// cells.
    round_cells: Vec<DVec2>,
    /// The angle each of them stands for, in radians.
    each: f64,
    /// How squarely, at least, the side must meet material ahead, as the
    /// cosine of the angle from the way the tool goes along the level, for
    /// it to be told from the edge of what it has passed: the cosine at
    /// which a cut as wide as the side's reading strays enters, `√(2w − w²)`,
    /// `w` that width over the radius. The side reads half a cell's
    /// diagonal outside the rim, at a cell up to half a cell off: a tool
    /// running along a wall it has already cut reads the wall's cells as
    /// material at its flank up to that far in, and a cut no wider is not
    /// one the grid can tell from none.
    ///
    /// Whether a cell ahead is material the tool meets is the path's to say
    /// ([`Recorder::side`]); one beside it is in the arc either way, as the
    /// side at its flank is in material along a wall it has cut as along a
    /// strip it takes, and this is what tells the two apart.
    least_square: f64,
    /// The farthest a cell the side reads is from the axis, at most: half a
    /// cell's diagonal past the rim to where it is read, and as far again to
    /// the nearest cell's centre. A tool going on straight and level further
    /// than this cuts every cell ahead of it the side reads.
    far: f64,
    /// How far apart a move's samples are, in millimetres.
    step: f64,
    /// The highest the material stood when the recorder was made: cutting
    /// only lowers it, so a tip at or above this meets nothing.
    top: f64,
    /// The profile's height at evenly spaced squared distances from the
    /// axis, [`UNDER`] of them across the radius squared: since it only
    /// rises outward, each is as low as it comes before the next, so a cell
    /// whose material is no higher is passed over without working out the
    /// profile over it exactly.
    under: Vec<f64>,
    /// The moves read whose samples wait on moves not yet known, the last
    /// read before the path known so far ends, and any read after them, in
    /// order: kept as the moves that follow settle them
    /// ([`Recorder::follow`]).
    queued: Vec<Queued>,
    /// A lift under way: the move it left from, where, and the highest it
    /// has gone since.
    leaving: Option<(usize, DVec3, f64)>,
    record: Engagement,
}

impl Recorder {
    /// A recorder for `tool`, `flutes` where the job says, reading what it
    /// meets in `stock` as it is cut from here on; `None` for a tool or grid
    /// with no size.
    pub fn new(tool: &Cutter, flutes: Option<u32>, stock: &Stock) -> Option<Self> {
        let pitch = stock.top().pitch();
        let radius = tool.max_radius();
        if !(radius.is_finite() && radius > 0.0 && pitch.is_finite() && pitch > 0.0) {
            return None;
        }
        let foot = tool.height_at(radius)?;
        // Every cutter here is convex: its profile steepens outward, so it is
        // level inside its rim if it is level just inside it.
        let level = tool.slopes(radius).0 <= 0.0;
        let reach = radius + pitch / SQRT_2 * (1.0 + 1.0e-6);
        let places = bounded_count((TAU * reach / pitch).ceil()).max(8);
        let each = TAU / f64::from(places);
        let round: Vec<DVec2> = (0..places)
            .map(|i| DVec2::from_angle((f64::from(i) + 0.5) * each))
            .collect();
        let round_cells = round.iter().map(|u| *u * (reach / pitch)).collect();
        let w = (pitch * (FRAC_1_SQRT_2 + 0.5) / radius).min(1.0);
        let least_square = (2.0 * w - w * w).sqrt();
        let under: Vec<f64> = (0..=UNDER)
            .map(|k| {
                #[allow(clippy::cast_precision_loss)]
                let share = k as f64 / UNDER as f64;
                tool.height_at(radius * share.sqrt())
                    .unwrap_or(f64::INFINITY)
            })
            .collect();
        let top = stock
            .top()
            .data()
            .iter()
            .copied()
            .filter(|h| h.is_finite())
            .fold(f64::NEG_INFINITY, |m, h| m.max(f64::from(h)));
        Some(Self {
            tool: *tool,
            radius,
            foot,
            level,
            round,
            round_cells,
            each,
            least_square,
            far: radius + SQRT_2 * pitch * (1.0 + 1.0e-6),
            step: pitch * 0.5,
            top,
            record: Engagement {
                diameter: 2.0 * radius,
                flutes,
                underside: under
                    .windows(2)
                    .map(|w| match w {
                        // A height on the tool, far inside `f32`.
                        #[allow(clippy::cast_possible_truncation)]
                        [a, b] => ((a + b) / 2.0) as f32,
                        _ => 0.0,
                    })
                    .collect(),
                ..Engagement::default()
            },
            under,
            queued: Vec::new(),
            leaving: None,
        })
    }

    /// A recorder as [`Recorder::new`] makes one, where the run reads what
    /// the tool meets (`chips`); else none.
    pub fn if_read(chips: bool, tool: &Cutter, flutes: Option<u32>, stock: &Stock) -> Option<Self> {
        if chips {
            Self::new(tool, flutes, stock)
        } else {
            None
        }
    }

    /// Watch for lifts, at move `i` of `moves`, the first of them move
    /// `first` of the path, `stock` as it stands before move `i` is cut: one
    /// starts where a retract or a rapid follows a move at a feed, and comes
    /// down where the tool comes back to the material: at the start of the
    /// first move after it that is not a plunge or a ramp, or partway down
    /// the first plunge or ramp that meets material, at the sample before the
    /// first in material, as the reading reads it ([`Recorder::meets_at`]). A
    /// plunge or ramp through air is part of the lift; one that meets
    /// material is cutting from where it meets it, whatever its role. Asked
    /// there, before that move cuts anything, once for each lift: whether
    /// going straight across, level at the higher of where it left and where
    /// it comes back to the material, would lower anything in the stock as
    /// it stands ([`Stock::lowers_any`]); and how far above that line it
    /// went. The moves down before it cut nothing, so the stock stands as it
    /// did when the tool left.
    pub fn watch_lifts<F: FeedKind>(
        &mut self,
        stock: &Stock,
        moves: &[Move<F>],
        first: usize,
        i: usize,
    ) {
        let lifting =
            |role: MoveRole| matches!(role, MoveRole::Retract | MoveRole::Rapid | MoveRole::Link);
        let down = |m: &Move<F>| matches!(m.role, MoveRole::Plunge | MoveRole::Ramp);
        // A stretch's first move is where it starts, and is not watched.
        let (Some(m), Some(before)) = (moves.get(i), i.checked_sub(1).and_then(|k| moves.get(k)))
        else {
            return;
        };
        let (before_role, start) = (before.role, before.to);
        if lifting(m.role) {
            if self.leaving.is_none()
                && !lifting(before_role)
                && let Some(from) = (first + i).checked_sub(1)
            {
                self.leaving = Some((from, start, start.z));
            }
            if let Some((_, _, peak)) = self.leaving.as_mut() {
                *peak = peak.max(m.to.z);
            }
            return;
        }
        let Some((from, left, peak)) = self.leaving else {
            return;
        };
        // Where along this move it comes back to the material: a plunge or a
        // ramp through air goes on down, and the lift with it.
        let along = if down(m) {
            match self.meets_at(stock.top(), start, m) {
                Some(along) => along,
                None => return,
            }
        } else {
            0.0
        };
        self.leaving = None;
        let land = m.point_at(start, along);
        let line = left.z.max(land.z);
        // Below the stock's floor is what holds it, the bed or a board under
        // it, which the stock does not hold: not across there.
        let clear = line >= stock.floor() + IN_MATERIAL && {
            let (a, b) = (left.truncate().extend(line), land.truncate().extend(line));
            !stock.lowers_any((a, b), &Swept(&self.tool))
        };
        self.record.lifts.push(Lift {
            from,
            to: first + i,
            along,
            clear,
            rise: (peak - line).max(0.0),
        });
    }

    /// How far along move `m`, from `start`, the tool comes back to the
    /// material in `field`, as the reading reads it: the sample before the
    /// first whose tool meets material, taking every cell its side meets as
    /// cut, at the reading's own step; `None` where it meets none along it.
    fn meets_at<F: FeedKind>(&self, field: &HeightMap, start: DVec3, m: &Move<F>) -> Option<f64> {
        let length = m.length(start);
        if !(length.is_finite() && length > NO_LENGTH) {
            return None;
        }
        let n = bounded_count((length / self.step).ceil());
        let every: &dyn Fn(DVec2, f64) -> (Verdict, f64) = &|_, _| (Verdict::Cut, 0.0);
        (0..n).find_map(|j| {
            let t = (f64::from(j) + 0.5) / f64::from(n);
            let dir = m.tangent_at(start, t)?;
            let met = match self.sample_with(field, Top, m.point_at(start, t), dir, (every, false))
            {
                Read::Settled(found) => found.is_some(),
                Read::Open { .. } => true,
            };
            // The sample before, in air: where it is known to come down to
            // at least.
            met.then(|| ((f64::from(j) - 0.5) / f64::from(n)).max(0.0))
        })
    }

    /// Read what move `m`, from `from`, will meet in `stock` as it stands, as
    /// move `at` of the path, the sweep cutting it as `own`, its straight
    /// pieces ([`Stock::pieces`]), and the moves after it, as far as they are
    /// known, as `onward`. Rapids and unplanned links are not read: the
    /// simulator says whether they touch material. A move some of whose
    /// samples wait on moves not yet known is kept back until they come
    /// ([`Recorder::follow`]), and so is every move read after it, in order.
    pub fn read<F: FeedKind>(
        &mut self,
        stock: &Stock,
        (at, from, m): (usize, DVec3, &Move<F>),
        (own, onward): (Pieces<'_>, Pieces<'_>),
    ) {
        if matches!(m.role, MoveRole::Rapid | MoveRole::Link) {
            return;
        }
        let length = m.length(from);
        if !(length.is_finite() && length > NO_LENGTH) {
            return;
        }
        let n = bounded_count((length / self.step).ceil());
        let field = stock.top();
        // What is beneath, asked once: with nothing, the depth is the top's.
        let beneath = stock.under().map(|_| Beneath(stock));
        let tool = Swept(&self.tool);
        let at_sample = |j: u32| {
            let t = (f64::from(j) + 0.5) / f64::from(n);
            let tip = m.point_at(from, t);
            // The path on from the sample: the rest of the piece it is on,
            // the move's pieces after it, then the moves after the move.
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let k = ((t * own.len() as f64) as usize).min(own.len().saturating_sub(1));
            let first = own.get(k).map(|&(_, b)| (tip, b));
            let path = Onward {
                tip,
                first,
                rest: [own.get(k + 1..).unwrap_or_default(), onward],
                gone: 0.0,
            };
            let decide = |cell: DVec2, height: f64| {
                verdict(stock, (&tool, self.radius), &path, (cell, height))
            };
            // Going on straight and level further than any cell the side
            // reads, the tool cuts every one ahead of it as it goes.
            let straight = m.kind == MoveKind::Linear
                && first.is_some_and(|(a, b)| {
                    (a.z - b.z).abs() <= STRAIGHT && (b - a).truncate().length() >= self.far
                });
            let decide: Decide<'_> = (&decide, straight);
            match (m.tangent_at(from, t), beneath) {
                (Some(dir), None) => self.sample_with(field, Top, tip, dir, decide),
                (Some(dir), Some(b)) => self.sample_with(field, b, tip, dir, decide),
                (None, _) => Read::Settled(None),
            }
        };
        // Each sample reads the material alone, so they are read side by
        // side, in order, where reading them costs enough to share out: where
        // the profile is read, as a level end's is only going down.
        let profiled = !self.level || m.tangent_at(from, 0.5).is_some_and(|d| d.z < 0.0);
        let samples: Vec<Read> = if profiled && n >= PARALLEL_SAMPLES {
            (0..n).into_par_iter().map(at_sample).collect()
        } else {
            (0..n).map(at_sample).collect()
        };
        let open = samples.iter().any(|s| matches!(s, Read::Open { .. }));
        if open || !self.queued.is_empty() {
            self.queued.push(Queued {
                at,
                samples,
                cut: None,
            });
            return;
        }
        let settled = samples.into_iter().map(|s| match s {
            Read::Settled(found) => found,
            Read::Open { .. } => None,
        });
        self.record(at, settled);
    }

    /// Keep what move `at`'s samples, `samples`, each read, settled: in
    /// order after what was kept before.
    // Each figure is kept narrower than it is worked out: a factor from 0 to
    // 1 in 255ths, depths and angles in `f32`, as the material is.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn record(&mut self, at: usize, samples: impl ExactSizeIterator<Item = Option<Sample>>) {
        let Ok(n) = u32::try_from(samples.len()) else {
            self.record.unread += 1;
            return;
        };
        let first = self.record.leads.len();
        let mut met = Met::default();
        let mut any = false;
        for found in samples {
            let Some(s) = found else {
                self.record.leads.push(0);
                self.record.cut_on.push(CutOn::NONE);
                continue;
            };
            any = true;
            // At least one: a sample in material keeps saying so.
            let q = (s.lead * LEAD_SCALE).round().clamp(1.0, LEAD_SCALE) as u8;
            self.record.leads.push(q);
            met.depth = met.depth.max(s.depth as f32);
            met.arc = met.arc.max(s.arc as f32);
            let on = s.cut_on(self.level);
            self.record.cut_on.push(CutOn::pack(on));
            if let Some(n) = on.and_then(|c| met.sides.get_mut(usize::from(c.side))) {
                *n += 1;
            }
            met.walls |= s.walls;
            if s.arc >= FULL_WIDTH * PI {
                met.full_width_depth = met.full_width_depth.max(s.across as f32);
            }
        }
        if !any {
            self.record.forget_from(first);
            return;
        }
        // A move's first sample is kept as a `u32`: past that, the move is
        // not kept, and counted.
        let Ok(first) = u32::try_from(first) else {
            self.record.forget_from(first);
            self.record.unread += 1;
            return;
        };
        met.first = first;
        met.samples = n;
        if self.record.moves.len() <= at {
            self.record.moves.resize(at + 1, Met::default());
        }
        if let Some(slot) = self.record.moves.get_mut(at) {
            *slot = met;
        }
    }

    /// Move `at` of the path has cut, as `cut` says. Where it cut no deeper
    /// than [`IN_MATERIAL`], the simulator found nothing for the move to cut,
    /// and what was read of it goes: the side is read just outside the rim,
    /// so a move that comes to rest beside material it never reaches, as a
    /// link down beside a wall does, reads the wall, and the simulator says
    /// whether the tool met it. What it took is kept wherever it took any. A
    /// move kept back is told when it is settled.
    ///
    /// A watcher is told `before` and then `cut` for each move in turn
    /// ([`Watcher`]), so the move cut is the last read, and its samples are
    /// the last kept.
    // The volume is kept in `f32`, as the material is.
    #[allow(clippy::cast_possible_truncation)]
    pub fn cut(&mut self, at: usize, cut: MoveCut) {
        if let Some(q) = self.queued.iter_mut().find(|q| q.at == at) {
            q.cut = Some(cut);
            return;
        }
        if cut.deepest <= IN_MATERIAL
            && let Some(m) = self.record.moves.get_mut(at).filter(|m| m.engaged())
        {
            let (first, n) = (m.first as usize, m.samples as usize);
            debug_assert_eq!(
                first + n,
                self.record.leads.len(),
                "move {at} is cut after another was read"
            );
            *m = Met::default();
            self.record.forget_from(first);
        }
        if cut.removed > 0.0 {
            if self.record.moves.len() <= at {
                self.record.moves.resize(at + 1, Met::default());
            }
            if let Some(m) = self.record.moves.get_mut(at) {
                m.removed = cut.removed as f32;
            }
        }
    }

    /// The path goes on along `pieces`, the straight pieces the sweep cuts
    /// the moves after the last read as ([`Stock::pieces`]): settle what the
    /// moves kept back wait on, as far as these say, and keep, in order,
    /// those whose samples they settle.
    pub fn follow(&mut self, stock: &Stock, pieces: &[(DVec3, DVec3)]) {
        if self.queued.is_empty() {
            return;
        }
        let tool = Swept(&self.tool);
        let radius = self.radius;
        for q in &mut self.queued {
            for s in &mut q.samples {
                let Read::Open { tip, side, .. } = s else {
                    continue;
                };
                for e in side.iter_mut().filter(|e| e.verdict == Verdict::Unknown) {
                    let path = Onward {
                        tip: *tip,
                        first: None,
                        rest: [pieces, &[]],
                        gone: e.gone,
                    };
                    (e.verdict, e.gone) =
                        verdict(stock, (&tool, radius), &path, (e.cell, e.height));
                }
            }
        }
        self.settle(false);
    }

    /// Keep, in order, each move kept back whose samples are all settled,
    /// up to the first that is not; or, where the path has `ended`, every
    /// one, what the tool was waiting on not cut, as nothing more cuts.
    fn settle(&mut self, ended: bool) {
        let queued = std::mem::take(&mut self.queued);
        let mut left = queued.into_iter();
        for mut q in left.by_ref() {
            let waits = |s: &Read| matches!(s, Read::Open { side, .. } if side.iter().any(|e| e.verdict == Verdict::Unknown));
            if !ended && q.samples.iter().any(waits) {
                self.queued.push(q);
                break;
            }
            let samples = std::mem::take(&mut q.samples);
            let settled = samples.into_iter().map(|s| match s {
                Read::Settled(found) => found,
                Read::Open { profile, side, .. } => join(self.side_of(&side), profile),
            });
            let settled: Vec<Option<Sample>> = settled.collect();
            self.record(q.at, settled.into_iter());
            if let Some(cut) = q.cut {
                self.cut(q.at, cut);
            }
        }
        self.queued.extend(left);
    }

    /// What was read, every move so far. What still waits on moves after the
    /// last is settled: the path ends, and the tool cuts nothing more.
    pub fn finish(mut self) -> Engagement {
        self.settle(true);
        self.record
    }

    /// What the tool meets with its tip at `tip`, travelling along `dir`, a
    /// unit vector, in `stock`: `None` where no element cuts. Every cell the
    /// side reads in material is taken as cut.
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn sample(&self, stock: &Stock, tip: DVec3, dir: DVec3) -> Option<Sample> {
        let every: Decide<'_> = (&|_, _| (Verdict::Cut, 0.0), false);
        let read = match stock.under() {
            None => self.sample_with(stock.top(), Top, tip, dir, every),
            Some(_) => self.sample_with(stock.top(), Beneath(stock), tip, dir, every),
        };
        match read {
            Read::Settled(found) => found,
            Read::Open { .. } => None,
        }
    }

    /// What the tool meets with its tip at `tip`, travelling along `dir`, a
    /// unit vector, in `field`, how deep the material stands as `depth`
    /// reads it, `decide` saying of each cell the side reads in material
    /// whether the tool goes on to cut it ([`Recorder::side`]).
    fn sample_with<D: Depth>(
        &self,
        field: &HeightMap,
        depth: D,
        tip: DVec3,
        dir: DVec3,
        decide: Decide<'_>,
    ) -> Read {
        // The tip is the tool's lowest point.
        if tip.z + IN_MATERIAL >= self.top {
            return Read::Settled(None);
        }
        // A level profile cuts only going down, and then with all of it alike.
        let profile = match (self.level, dir.z < 0.0) {
            (true, false) => None,
            (true, true) => end(field, depth, tip, self.radius, -dir.z),
            (false, _) => self.profile(field, depth, tip, dir),
        };
        match self.side(field, depth, tip, dir, decide) {
            Side::Settled(side) => Read::Settled(join(side, profile)),
            Side::Open(side) => Read::Open { tip, profile, side },
        }
    }

    /// What the side meets: the material just outside its rim at each place
    /// round the axis that moves into it, as `decide` says the tool goes on
    /// to cut it; or, where it cannot yet say of some, each element in
    /// material, to settle later.
    ///
    /// The cell an element reads lies half a cell's diagonal outside the rim.
    /// One beside the band the tool sweeps going on as it goes, further from
    /// its line than its radius, is material its side runs along at its
    /// flank: a strip it takes ends there, and so does a wall it runs beside,
    /// and either way the side is in material there. One within the band is
    /// ahead of the tool, and is material it meets only where it goes on to
    /// cut it: a wall it stops short of, or turns away from, it never meets.
    /// So an element in material is in the arc, and takes a chip, beside the
    /// band, or where the tool cuts its cell; and how deep the material
    /// stood is taken only from cells ahead that it cuts. A cell beside the
    /// band is no measure of how deep this cut is, even where the path cuts
    /// it later: the passes that widen a slot take its walls after the slot
    /// is cut, and the slot's laps take only their own layer between them.
    fn side<D: Depth>(
        &self,
        field: &HeightMap,
        depth: D,
        tip: DVec3,
        dir: DVec3,
        (decide, straight): Decide<'_>,
    ) -> Side {
        let ahead = dir.truncate();
        let axis = (tip.truncate() - field.origin()) / field.pitch();
        let foot = tip.z + self.foot + IN_MATERIAL;
        let level = ahead.normalize_or_zero();
        // Each element in material, as it is found; a cell ahead asked
        // whether the tool goes on to cut it, one beside never: a wall at
        // its flank is no depth of its cut, whatever cuts it later.
        let elements = || {
            self.round
                .iter()
                .zip(&self.round_cells)
                .filter_map(move |(&out, &cells)| {
                    let lead = ahead.dot(out);
                    if lead <= 0.0 {
                        return None;
                    }
                    let (ix, iy) = nearest_index(field, axis + cells)?;
                    let (cell, height) = cell_at(field, ix, iy).filter(|&(_, h)| h > foot)?;
                    let beside = level.perp_dot(cell - tip.truncate()).abs() > self.radius;
                    let (verdict, gone) = if beside {
                        (Verdict::Not, 0.0)
                    } else if straight {
                        (Verdict::Cut, 0.0)
                    } else {
                        decide(cell, height)
                    };
                    Some(Element {
                        cell,
                        height,
                        depth: depth.depth(ix, iy, height, tip.z),
                        lead,
                        square: level.dot(out),
                        across: level.perp_dot(out),
                        beside,
                        verdict,
                        gone,
                    })
                })
        };
        let mut tally = Tally::default();
        for e in elements() {
            if e.verdict == Verdict::Unknown {
                // Rare: only within the tool's reach of where the path known
                // so far ends. Read again, kept whole.
                return Side::Open(elements().collect());
            }
            tally.add(&e, self.each);
        }
        Side::Settled(tally.done(self.least_square))
    }

    /// What the side's elements in material at a sample, `elements`, each
    /// settled, come to, as [`Recorder::side`] adds them.
    fn side_of(&self, elements: &[Element]) -> Option<Sample> {
        let mut tally = Tally::default();
        for e in elements {
            tally.add(e, self.each);
        }
        tally.done(self.least_square)
    }

    /// What the profile meets: each cell of the footprint whose material
    /// stands above the profile there, where the profile moves into it.
    fn profile<D: Depth>(
        &self,
        field: &HeightMap,
        depth: D,
        tip: DVec3,
        dir: DVec3,
    ) -> Option<Sample> {
        let (r, pitch, origin) = (self.radius, field.pitch(), field.origin());
        let data = field.data();
        let ahead = dir.truncate();
        let level = ahead.normalize_or_zero();
        // Going level or up, only what is ahead of the axis can move into
        // the material: the profile's normal leans out from the axis.
        let ahead_only = dir.z >= 0.0;
        #[allow(clippy::cast_precision_loss)]
        let per_square = UNDER as f64 / (r * r);
        let mut found: Option<Sample> = None;
        for Row {
            dy,
            across,
            start,
            iy,
        } in rows_under(field, tip, r)
        {
            if across < 0.0 {
                continue;
            }
            let w = across.sqrt();
            let (mut lo, mut hi) = (tip.x - w, tip.x + w);
            if ahead_only {
                // Where (x − tip.x)·ahead.x + dy·ahead.y > 0.
                if ahead.x.abs() > 1.0e-12 {
                    let x0 = tip.x - dy * ahead.y / ahead.x;
                    if ahead.x > 0.0 {
                        lo = lo.max(x0);
                    } else {
                        hi = hi.min(x0);
                    }
                } else if dy * ahead.y <= 0.0 {
                    continue;
                }
            }
            // The profile only rises away from the axis, so nothing on the
            // row is lower than it is straight across from the axis.
            let Some(lowest) = self.tool.height_at(dy.abs()) else {
                continue;
            };
            let lowest = tip.z + lowest + IN_MATERIAL;
            let cells = cells_across(lo, hi, origin.x, pitch, field.nx());
            let row = data
                .get(start + *cells.start() as usize..=start + *cells.end() as usize)
                .unwrap_or_default();
            let x_of = |ix: u32| origin.x + f64::from(ix) * pitch - tip.x;
            // The cells a few at a time: where the highest of them stands no
            // higher than the profile comes over the nearest to the axis, it
            // is clear of them all, as it is of nearly all of them wherever a
            // tool goes over what it has cut.
            let few = (*cells.start()..)
                .step_by(FEW)
                .zip(row.chunks(FEW))
                .filter(|&(first, few)| {
                    let a = x_of(first);
                    #[allow(clippy::cast_precision_loss)]
                    let b = a + (few.len() - 1) as f64 * pitch;
                    let near = a.max(-b).max(0.0);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let k = ((near * near + dy * dy) * per_square) as usize;
                    let highest = few
                        .iter()
                        .fold(f32::NEG_INFINITY, |m, &h| if h > m { h } else { m });
                    self.under
                        .get(k)
                        .is_some_and(|&u| f64::from(highest) > tip.z + u + IN_MATERIAL - LESS)
                })
                .flat_map(|(first, few)| (first..).zip(few));
            for (ix, &h) in few {
                let h = f64::from(h);
                if h.is_nan() || h <= lowest {
                    continue;
                }
                let off = DVec2::new(x_of(ix), dy);
                // As low as the profile comes over the cell, cheaply first.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let k = (off.length_squared() * per_square) as usize;
                if self
                    .under
                    .get(k)
                    .is_none_or(|&u| h <= tip.z + u + IN_MATERIAL)
                {
                    continue;
                }
                let d = off.length();
                let Some((under, normal)) = self.tool.surface_at(d) else {
                    continue;
                };
                if h <= tip.z + under + IN_MATERIAL {
                    continue;
                }
                // `f · n`, the normal `normal.x` out from the axis and
                // `normal.y` up.
                let out = if d > 0.0 { off / d } else { DVec2::ZERO };
                let lead = normal.x * ahead.dot(out) + normal.y * dir.z;
                if lead <= 0.0 {
                    continue;
                }
                let s = found.get_or_insert_default();
                s.lead = s.lead.max(lead);
                s.depth = s.depth.max(depth.depth(ix, iy, h, tip.z));
                // What it sweeps away going along: the profile's surface over
                // the cell, its footprint over how level it lies there, times
                // how squarely it moves into the material.
                if level != DVec2::ZERO {
                    let swept = lead / normal.y.max(MOST_UPRIGHT);
                    s.profile.0 += swept;
                    s.profile.1 += swept * level.perp_dot(off) / r;
                }
            }
        }
        found
    }

    /// What [`Recorder::profile`] reads, each cell looked at on its own: what
    /// passing over many at once is held to.
    #[cfg(test)]
    fn profile_cell_by_cell<D: Depth>(
        &self,
        field: &HeightMap,
        depth: D,
        tip: DVec3,
        dir: DVec3,
    ) -> Option<Sample> {
        let (r, pitch, origin) = (self.radius, field.pitch(), field.origin());
        let data = field.data();
        let ahead = dir.truncate();
        let level = ahead.normalize_or_zero();
        // Going level or up, only what is ahead of the axis can move into
        // the material: the profile's normal leans out from the axis.
        let ahead_only = dir.z >= 0.0;
        #[allow(clippy::cast_precision_loss)]
        let per_square = UNDER as f64 / (r * r);
        let mut found: Option<Sample> = None;
        for Row {
            dy,
            across,
            start,
            iy,
        } in rows_under(field, tip, r)
        {
            if across < 0.0 {
                continue;
            }
            let w = across.sqrt();
            let (mut lo, mut hi) = (tip.x - w, tip.x + w);
            if ahead_only {
                // Where (x − tip.x)·ahead.x + dy·ahead.y > 0.
                if ahead.x.abs() > 1.0e-12 {
                    let x0 = tip.x - dy * ahead.y / ahead.x;
                    if ahead.x > 0.0 {
                        lo = lo.max(x0);
                    } else {
                        hi = hi.min(x0);
                    }
                } else if dy * ahead.y <= 0.0 {
                    continue;
                }
            }
            // The profile only rises away from the axis, so nothing on the
            // row is lower than it is straight across from the axis.
            let Some(lowest) = self.tool.height_at(dy.abs()) else {
                continue;
            };
            let lowest = tip.z + lowest + IN_MATERIAL;
            for ix in cells_across(lo, hi, origin.x, pitch, field.nx()) {
                let Some(&h) = data.get(start + ix as usize) else {
                    continue;
                };
                let h = f64::from(h);
                if h.is_nan() || h <= lowest {
                    continue;
                }
                let off = DVec2::new(origin.x + f64::from(ix) * pitch - tip.x, dy);
                // As low as the profile comes over the cell, cheaply first.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let k = (off.length_squared() * per_square) as usize;
                if self
                    .under
                    .get(k)
                    .is_none_or(|&u| h <= tip.z + u + IN_MATERIAL)
                {
                    continue;
                }
                let d = off.length();
                let Some((under, normal)) = self.tool.surface_at(d) else {
                    continue;
                };
                if h <= tip.z + under + IN_MATERIAL {
                    continue;
                }
                // `f · n`, the normal `normal.x` out from the axis and
                // `normal.y` up.
                let out = if d > 0.0 { off / d } else { DVec2::ZERO };
                let lead = normal.x * ahead.dot(out) + normal.y * dir.z;
                if lead <= 0.0 {
                    continue;
                }
                let s = found.get_or_insert_default();
                s.lead = s.lead.max(lead);
                s.depth = s.depth.max(depth.depth(ix, iy, h, tip.z));
                // What it sweeps away going along: the profile's surface over
                // the cell, its footprint over how level it lies there, times
                // how squarely it moves into the material.
                if level != DVec2::ZERO {
                    let swept = lead / normal.y.max(MOST_UPRIGHT);
                    s.profile.0 += swept;
                    s.profile.1 += swept * level.perp_dot(off) / r;
                }
            }
        }
        found
    }

    /// The profile's reading at a sample with its tip at `tip`, going along
    /// `dir`, a unit vector, in `stock`: as it is read, and cell by cell.
    #[cfg(test)]
    pub(crate) fn both_profiles(
        &self,
        stock: &Stock,
        tip: DVec3,
        dir: DVec3,
    ) -> [Option<Sample>; 2] {
        [
            self.profile(stock.top(), Top, tip, dir),
            self.profile_cell_by_cell(stock.top(), Top, tip, dir),
        ]
    }
}

/// What a level end, a flat cutter's, meets with its tip at `tip`, going
/// down with `down` of each unit it goes: every element of it alike, square
/// to the way down by `down`, it cuts wherever any of the material over its
/// footprint stands above it. The first cell found so says it, with how
/// deep the material stands there; how deep it stands round the tool is the
/// side's to say.
fn end<D: Depth>(
    field: &HeightMap,
    depth: D,
    tip: DVec3,
    radius: f64,
    down: f64,
) -> Option<Sample> {
    let (pitch, origin) = (field.pitch(), field.origin());
    let above = tip.z + IN_MATERIAL;
    for Row {
        across, start, iy, ..
    } in rows_under(field, tip, radius)
    {
        let w = across.max(0.0).sqrt();
        let cols = cells_across(tip.x - w, tip.x + w, origin.x, pitch, field.nx());
        let cells = field
            .data()
            .get(start + *cols.start() as usize..=start + *cols.end() as usize)
            .unwrap_or_default();
        // A cell with nothing set (NaN) compares false: no material.
        if let Some((k, &h)) = (0_u32..).zip(cells).find(|&(_, &h)| f64::from(h) > above) {
            return Some(Sample {
                lead: down,
                depth: depth.depth(cols.start() + k, iy, f64::from(h), tip.z),
                arc: 0.0,
                across: 0.0,
                side: 2,
                walls: Walls::default(),
                profile: (0.0, 0.0),
            });
        }
    }
    None
}

/// The cell nearest `at`, in cells from the field's origin, where there is
/// one and it is set: its centre, and its material.
pub(super) fn nearest_cell(field: &HeightMap, at: DVec2) -> Option<(DVec2, f64)> {
    let (ix, iy) = nearest_index(field, at)?;
    cell_at(field, ix, iy)
}

/// Cell `(ix, iy)` of `field`, where it is set: its centre, and its
/// material.
fn cell_at(field: &HeightMap, ix: u32, iy: u32) -> Option<(DVec2, f64)> {
    let centre = field.origin() + DVec2::new(f64::from(ix), f64::from(iy)) * field.pitch();
    Some((centre, field.get(ix, iy)?))
}

/// The cell nearest `at`, in cells from the field's origin, where there is
/// one.
fn nearest_index(field: &HeightMap, at: DVec2) -> Option<(u32, u32)> {
    // Half a cell on and cut to a whole number: rounded to the nearest, as
    // the cut of a number at or above nothing is its floor. Read for every
    // place round the side of every sample, so not `round`, which on the
    // baseline target is a call where this is one instruction.
    let (fx, fy) = (at.x + 0.5, at.y + 0.5);
    if !(fx >= 0.0 && fy >= 0.0 && fx < f64::from(field.nx()) && fy < f64::from(field.ny())) {
        return None;
    }
    // Inside the grid, so the narrowing is exact.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = (fx as u32, fy as u32);
    Some(at)
}

/// A row of cells under the tool: how far its centres are from the tip
/// across, `dy`; `r² − dy²` there, the square of half the footprint's width
/// along it, negative only by rounding past the rim; where it starts in the
/// field's data; and which row it is.
struct Row {
    dy: f64,
    across: f64,
    start: usize,
    iy: u32,
}

/// The rows of `field` whose centres lie within `radius` of `tip` across,
/// in order.
fn rows_under(field: &HeightMap, tip: DVec3, radius: f64) -> impl Iterator<Item = Row> {
    let (pitch, origin) = (field.pitch(), field.origin());
    let nx = field.nx() as usize;
    cells_across(tip.y - radius, tip.y + radius, origin.y, pitch, field.ny()).map(move |iy| {
        let dy = origin.y + f64::from(iy) * pitch - tip.y;
        Row {
            dy,
            across: radius * radius - dy * dy,
            start: iy as usize * nx,
            iy,
        }
    })
}

/// The cells whose centres lie from `lo` to `hi` along an axis of `n` cells
/// starting at `origin`, `pitch` apart.
fn cells_across(
    lo: f64,
    hi: f64,
    origin: f64,
    pitch: f64,
    n: u32,
) -> std::ops::RangeInclusive<u32> {
    let first = ((lo - origin) / pitch).ceil().max(0.0);
    let last = ((hi - origin) / pitch).floor().min(f64::from(n) - 1.0);
    if !(first.is_finite() && last.is_finite()) || first > last {
        #[allow(clippy::reversed_empty_ranges)]
        return 1..=0;
    }
    // Clamped into the grid, so the narrowing is exact.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let range = first as u32..=last as u32;
    range
}

/// A [`Recorder`], where there is one, watching a sweep of `moves`, the
/// first of them move `first` of the path: it reads each move before it
/// cuts, and lets go of what it read of one that cut nothing. Without a
/// recorder it watches nothing, as [`Unwatched`](camcraft_sim::stock::Unwatched)
/// does.
pub struct Reading<'r, 'm, F = f64> {
    recorder: Option<&'r mut Recorder>,
    /// What reads which moves go straight down into material, where the
    /// operation's tool does not cut at its centre ([`PlungeWatch`]).
    plunges: Option<&'r mut PlungeWatch>,
    moves: &'m [Move<F>],
    first: usize,
    /// The straight pieces the sweep cuts `moves` as, after the first, in
    /// order ([`Stock::pieces`]); found once, as the sweep starts.
    pieces: Vec<(DVec3, DVec3)>,
    /// Where each move's pieces start among them, and where the last ends.
    starts: Vec<usize>,
}

impl<'r, 'm, F: FeedKind> Reading<'r, 'm, F> {
    /// `recorder`, where there is one, watching a sweep of `moves`, the first
    /// of them move `first` of the path.
    pub fn new(recorder: Option<&'r mut Recorder>, moves: &'m [Move<F>], first: usize) -> Self {
        Self {
            recorder,
            plunges: None,
            moves,
            first,
            pieces: Vec::new(),
            starts: Vec::new(),
        }
    }

    /// The same, reading too which moves go straight down into material,
    /// where there is a watch for it.
    #[must_use]
    pub fn with_plunges(self, plunges: Option<&'r mut PlungeWatch>) -> Self {
        Self { plunges, ..self }
    }

    /// The pieces of `moves`, in `stock`'s grid, found once: and what waits
    /// on them settled, as they are what follows the moves read before.
    fn start(&mut self, stock: &Stock) {
        if !self.starts.is_empty() {
            return;
        }
        self.starts.push(0);
        for pair in self.moves.windows(2) {
            let [from, m] = pair else { continue };
            self.pieces.extend(stock.pieces(from.to, &sim_move(m)));
            self.starts.push(self.pieces.len());
        }
        self.starts.push(self.pieces.len());
        if let Some(recorder) = self.recorder.as_deref_mut() {
            recorder.follow(stock, &self.pieces);
        }
    }
}

impl<F: FeedKind> Watcher for Reading<'_, '_, F> {
    fn looks(&self, i: usize) -> bool {
        self.recorder.is_some()
            || self
                .plunges
                .as_deref()
                .is_some_and(|p| p.looks(self.moves, i))
    }

    fn before(&mut self, stock: &Stock, i: usize) {
        if let Some(plunges) = self.plunges.as_deref_mut() {
            plunges.read(stock, self.moves, self.first, i);
        }
        if self.recorder.is_none() {
            return;
        }
        self.start(stock);
        // Move `i`'s pieces, and those after it: `starts[i - 1]` is where
        // move `i`'s begin, the first move having none.
        let own_at = i.checked_sub(1).and_then(|k| self.starts.get(k)).copied();
        let next_at = self.starts.get(i).copied();
        let (Some(own_at), Some(next_at)) = (own_at, next_at) else {
            return;
        };
        let own = self.pieces.get(own_at..next_at).unwrap_or_default();
        let onward = self.pieces.get(next_at..).unwrap_or_default();
        if let Some(recorder) = self.recorder.as_deref_mut() {
            recorder.watch_lifts(stock, self.moves, self.first, i);
        }
        let from = i.checked_sub(1).and_then(|k| self.moves.get(k));
        if let (Some(recorder), Some(from), Some(m)) =
            (self.recorder.as_deref_mut(), from, self.moves.get(i))
        {
            recorder.read(stock, (self.first + i, from.to, m), (own, onward));
        }
    }

    fn cut(&mut self, i: usize, cut: MoveCut) {
        if let Some(recorder) = self.recorder.as_deref_mut() {
            recorder.cut(self.first + i, cut);
        }
    }
}
