//! How the edge meets the wood's grain where it makes a surface, and the
//! walls cut against it, where tear-out happens ([decision 0061], [decision
//! 0097]).
//!
//! The edge at the surface a tool leaves moves at the spindle's speed round
//! the tool's axis, level, along the surface's level line: the way the
//! spindle turns and which side of the axis the surface is say which way,
//! whichever way the tool travels ([`edge_way`]). Where the fibres ahead of
//! the edge run out of the part, they lie down behind it: with the grain.
//! Where they run into the part, the edge catches under them: against it
//! ([`lean`]). On an upright wall that is a matter of the wall's line, seen
//! from above, against the grain's: with a clockwise spindle, a wall turned
//! clockwise from the grain is cut against it; with a counter-clockwise one,
//! a wall turned the other way. On a slope the same holds, weaker as the
//! surface flattens, the fibres then lying in it. Cut conventional, the edge
//! leaves the surface lifting the fibres, where torn grain is found; cut
//! climbing, it comes to it pressing them in ([`Travel`]).
//!
//! A flag, not a prediction: a board's grain wanders, and nothing here says
//! a surface will tear.
//!
//! [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md
//! [decision 0097]: ../../../../docs/decisions/0097-cut-by-the-grain.md

use std::f64::consts::FRAC_1_SQRT_2;

use camcraft_geom::heightmap::HeightMap;
use camcraft_job::SpindleDirection;
use camcraft_job::tool_shape::{Cutter, ToolProfile};
use camcraft_sim::stock::Stock;
use glam::{DVec2, DVec3};
use rayon::prelude::*;

use super::engagement::{Engagement, IN_MATERIAL, nearest_cell};
use super::sense::{SIDES, Side};
use crate::path::toolpath::{FeedKind, Move, Toolpath};

/// The bounds, in degrees, of where a surface is cut with or against the
/// grain: the fibres must run out of the surface, or into it, at
/// [`AGAINST`]`.0` or more, and the edge must move within [`AGAINST`]`.1` of
/// them. On an upright wall both are the angle between the wall's line and
/// the grain, seen from above, so a wall is noted turned 20° to 80° from the
/// grain the way that cuts against it. Under the least, oak routed against
/// the grain kept a good surface (at 10° and 20°), and fibres so near the
/// surface are cut by the grain's own wander as much as by its line; past
/// the most, the edge cuts nearly square across the fibres, end grain, where
/// which way they run against it is the grain's wander's to say. Both are
/// judgements on the studies the decisions name, not measured limits.
pub const AGAINST: (f64, f64) = (20.0, 80.0);

/// How far the travel must go along the level, of each unit it goes, for a
/// wall's line to be read from it: a move steeper is a plunge, and the wall
/// it leaves is a hole's, read as the helix round it goes. The same for a
/// surface's normal: one leaning less from upright is level ground.
const LEVEL: f64 = 1.0e-6;

/// How far along the edge's way, or against it, the travel must go, of each
/// unit it goes along the level, to be cut conventional or climbing: `sin
/// 30°`. Within 30° of square to the edge's way, as a pass straight up or
/// down a slope goes, the edge neither starts nor ends its chip at the
/// surface it makes, and the travel is across.
const ACROSS: f64 = 0.5;

/// How the fibres meet the edge where it makes a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub enum Band {
    /// Neither: level ground, fibres within [`AGAINST`]`.0` of lying in the
    /// surface, or end grain, cut more than [`AGAINST`]`.1` from them; or no
    /// grain is known there.
    #[default]
    Neutral,
    /// With the grain: the fibres ahead of the edge run out of the part, and
    /// lie down behind it.
    With,
    /// Against it: the fibres ahead of the edge run into the part, and the
    /// edge catches under them.
    Against,
}

/// How the edge meets the grain at a surface ([`lean`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lean {
    /// With it, against it, or neither.
    pub band: Band,
    /// How strongly, from 0 to 1, as the surface it leaves is rough
    /// ([`strength`]): by the angle the fibres meet the surface at, in the
    /// plane the edge cuts in, as an oak study found the roughness, and by
    /// how much of them crosses the edge's path rather than lying along its
    /// edge. Nothing on level ground, on a wall along the grain or square to
    /// it; one on an upright wall at 60° to it. Given in every band.
    pub strength: f64,
}

/// Which way the edge moves at a surface whose normal is `normal`, from the
/// part into the air, with a spindle turning `spindle`: level, along the
/// surface's level line, `Z × n` made a unit for a clockwise spindle,
/// counter-clockwise round an outside wall and clockwise round an inside
/// one, and the other way for a counter-clockwise spindle. Whichever way the
/// tool travels: the edge moves at the spindle's speed, the tool at its feed.
/// Nothing on level ground.
pub fn edge_way(normal: DVec3, spindle: SpindleDirection) -> Option<DVec2> {
    let out = normal.truncate();
    if out.length() <= LEVEL * normal.length() {
        return None;
    }
    let way = out.normalize().perp();
    Some(match spindle {
        SpindleDirection::Clockwise => way,
        SpindleDirection::CounterClockwise => -way,
    })
}

/// How the edge of a tool whose spindle turns `spindle` meets the grain
/// `grain`, a unit vector in the level, where it makes a surface whose unit
/// normal, from the part into the air, is `normal`.
///
/// With `s` the edge's way ([`edge_way`]), the sign of `(g · s)(g · n)` says
/// which way the fibres run ahead of the edge: out of the part, with the
/// grain, or into it, against. A surface sloping `φ` from level whose normal
/// points `θ` from the grain, seen from above, gives `−½ sin φ sin 2θ`.
/// Either way along the grain gives the same.
pub fn lean(grain: DVec2, normal: DVec3, spindle: SpindleDirection) -> Lean {
    let Some(way) = edge_way(normal, spindle) else {
        return Lean::default();
    };
    let along = grain.dot(way);
    let out = grain.dot(normal.truncate());
    let m = along * out;
    let size = |v: f64| v.abs().min(1.0);
    // How steeply the fibres run out of the surface, or into it, and how far
    // the edge's way is turned from them.
    let dive = size(out).asin().to_degrees();
    let turned = size(along).acos().to_degrees();
    let band = if m == 0.0 || dive < AGAINST.0 || turned > AGAINST.1 {
        Band::Neutral
    } else if m < 0.0 {
        Band::Against
    } else {
        Band::With
    };
    Lean {
        band,
        strength: strength(along, out),
    }
}

/// How rough a surface cut against the grain comes out, by the angle the
/// fibres meet it at in the plane the edge cuts in, in degrees: none under
/// 20°, half at 30°, the most at 60°, half again at 80° and none square to
/// it, straight between. The oak study behind decision 0061 found the
/// surface roughest from 30° to 80° and its grooves deepest at 60°; under
/// 20° the fibres lie too nearly in the surface to be told from it, as the
/// bands have it ([`AGAINST`]). A judgement on its figures, not a fit.
const ROUGH: [(f64, f64); 5] = [
    (20.0, 0.0),
    (30.0, 0.5),
    (60.0, 1.0),
    (80.0, 0.5),
    (90.0, 0.0),
];

/// How strongly the edge meets the fibres where `along` of the grain's unit
/// runs along the edge's way and `out` of it out of the surface, from 0 to
/// 1: [`ROUGH`] at the angle they meet the surface at in the plane the edge
/// cuts in, `atan(|out| / |along|)`, which on an upright wall is the wall's
/// turn from the grain; times how much of them lies in that plane,
/// `√(along² + out²)`, the rest lying along the edge, which shears it
/// rather than getting under it. On a slope that share grows as it
/// steepens: the fibres lie in a gentle slope, along the edge that cuts it.
pub fn strength(along: f64, out: f64) -> f64 {
    let across = along.hypot(out).min(1.0);
    if across <= 0.0 {
        return 0.0;
    }
    let angle = out.abs().atan2(along.abs()).to_degrees();
    let rough = ROUGH
        .windows(2)
        .find_map(|w| match w {
            [(a0, r0), (a1, r1)] if angle >= *a0 && angle <= *a1 => {
                Some(r0 + (r1 - r0) * (angle - a0) / (a1 - a0))
            }
            _ => None,
        })
        .unwrap_or(0.0);
    (rough * across).clamp(0.0, 1.0)
}

/// How the travel meets the surface the edge makes: whether the edge leaves
/// it, lifting its fibres, or comes to it, pressing them in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub enum Travel {
    /// The edge comes to the surface, pressing its fibres in: it moves
    /// against the way the tool goes.
    Climbing,
    /// Neither: the tool goes within 30° of square to the edge's way, or
    /// straight down.
    #[default]
    Across,
    /// The edge leaves the surface lifting its fibres: it moves the way the
    /// tool goes. Where torn grain is found.
    Conventional,
}

impl Travel {
    /// How the edge, moving along `edge` ([`edge_way`]), meets the surface
    /// where the tool goes along `way`, a unit vector in the level: across
    /// where it goes nowhere along the level.
    pub fn of(edge: DVec2, way: Option<DVec2>) -> Self {
        match way.map(|w| edge.dot(w)) {
            Some(d) if d > ACROSS => Travel::Conventional,
            Some(d) if d < -ACROSS => Travel::Climbing,
            _ => Travel::Across,
        }
    }

    /// How the travel `way` meets a surface whose normal, from the part into
    /// the air, is `normal`, its spindle turning `spindle` ([`edge_way`]):
    /// across on level ground, where the edge has no way along it.
    pub fn at(normal: DVec3, way: Option<DVec2>, spindle: SpindleDirection) -> Self {
        edge_way(normal, spindle).map_or(Travel::Across, |edge| Travel::of(edge, way))
    }
}

/// A stretch of a path, over consecutive moves, that cuts a wall against
/// the grain conventional.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    /// The move it starts in.
    pub at: usize,
    /// Where it starts.
    pub from: DVec3,
    /// Where it ends.
    pub to: DVec3,
    /// How long it is, in millimetres.
    pub length: f64,
}

/// Which way the grain runs in a setup's level, where a setup's places lay
/// it ([decision 0091]): one way over all of it where every place lays it
/// alike, as one place does; else block by block, each block of stock the
/// way its own place lays it.
///
/// [decision 0091]: ../../../../docs/decisions/0091-layouts.md
#[derive(Debug, Clone, PartialEq)]
pub enum Grains {
    /// The same everywhere: a unit vector along it, or nothing where the
    /// stock gives no grain or the places look at its sides.
    One(Option<DVec2>),
    /// Block by block: each block's footprint, its least and greatest
    /// corner seen from above, with the grain along it there.
    ByBlock(Vec<(DVec2, DVec2, Option<DVec2>)>),
}

impl Default for Grains {
    fn default() -> Self {
        Self::One(None)
    }
}

impl Grains {
    /// Whether there is no grain anywhere to read walls against.
    pub fn is_none(&self) -> bool {
        match self {
            Self::One(g) => g.is_none(),
            Self::ByBlock(blocks) => blocks.iter().all(|(.., g)| g.is_none()),
        }
    }

    /// The grain at `p`, seen from above: the block's it lies in, or the
    /// nearest block's where it lies in none, as the tool's tip outside a
    /// block does.
    pub fn at(&self, p: DVec2) -> Option<DVec2> {
        match self {
            Self::One(g) => *g,
            Self::ByBlock(blocks) => blocks
                .iter()
                .map(|&(lo, hi, g)| (p.clamp(lo, hi).distance_squared(p), g))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .and_then(|(_, g)| g),
        }
    }
}

/// What a path's walls come to against the grain.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TearOut {
    /// How far it goes in material, in millimetres.
    pub in_material: f64,
    /// How far it cuts a wall against the grain conventional: what is noted.
    pub conventional: f64,
    /// How far it cuts a wall against the grain climbing.
    pub climbing: f64,
    /// The longest stretch cutting a wall against the grain conventional.
    pub longest: Option<Stretch>,
}

impl TearOut {
    /// The walls `path` cuts, as `met` read them, that still stand in
    /// `after`, the material when the operation is done, against the grain
    /// `grain` lays where each is cut, in the path's level, with its spindle
    /// turning `spindle`.
    ///
    /// A wall a later pass of the same operation cuts away, as a clearing
    /// pass's side does to the next pass's, is no wall the part keeps, and is
    /// not counted: it stands where, just outside the tool's rim on its side,
    /// the material when the operation is done is higher than the tool's tip.
    pub fn of(
        path: &Toolpath,
        met: &Engagement,
        grain: &Grains,
        spindle: SpindleDirection,
        after: &Stock,
    ) -> Self {
        // Which side of the tool cuts conventional: the right where the
        // spindle keeps the material there cutting conventional.
        let conventional_right = spindle.keeps_on_right(true);
        let left_after = Left::of(after, met.diameter);
        let stands = |tip: DVec3, toward: DVec2| left_after.stands(tip, toward);
        let mut out = TearOut::default();
        let mut open: Option<Stretch> = None;
        let close = |open: &mut Option<Stretch>, out: &mut TearOut| {
            if let Some(s) = open.take()
                && out.longest.is_none_or(|l| s.length > l.length)
            {
                out.longest = Some(s);
            }
        };
        for (i, (from, m)) in path.steps().enumerate() {
            let e = met.met(i);
            let Some(from) = from.filter(|_| e.engaged()) else {
                close(&mut open, &mut out);
                continue;
            };
            let n = f64::from(e.samples().max(1));
            let share = m.length(from) / n;
            for (j, lead) in (0u32..).zip(met.leads(i)) {
                if lead.is_none() {
                    close(&mut open, &mut out);
                    continue;
                }
                out.in_material += share;
                let t = (f64::from(j) + 0.5) / n;
                let level = m
                    .tangent_at(from, t)
                    .map(DVec3::truncate)
                    .filter(|d| d.length() > LEVEL)
                    .map(DVec2::normalize);
                // The grain where the tool is: one way, or its block's.
                let here = match grain {
                    Grains::One(g) => *g,
                    Grains::ByBlock(_) => grain.at(m.point_at(from, t).truncate()),
                };
                // A wall along the travel, on either side: both give the
                // same.
                let against = |d: DVec2, grain: DVec2| {
                    lean(grain, d.perp().extend(0.0), spindle).band == Band::Against
                };
                let Some(along) = level.filter(|d| here.is_some_and(|grain| against(*d, grain)))
                else {
                    close(&mut open, &mut out);
                    continue;
                };
                // The tool's left and right, and which of them a wall stands
                // on, left there and kept.
                let tip = m.point_at(from, t);
                let left = along.perp();
                let (conventional_side, climbing_side) = if conventional_right {
                    ((e.walls.right, -left), (e.walls.left, left))
                } else {
                    ((e.walls.left, left), (e.walls.right, -left))
                };
                let kept = |(wall, toward): (bool, DVec2)| wall && stands(tip, toward);
                if kept(climbing_side) {
                    out.climbing += share;
                }
                if !kept(conventional_side) {
                    close(&mut open, &mut out);
                    continue;
                }
                out.conventional += share;
                let to = m.point_at(from, (f64::from(j) + 1.0) / n);
                let s = open.get_or_insert(Stretch {
                    at: i,
                    from: m.point_at(from, f64::from(j) / n),
                    to,
                    length: 0.0,
                });
                s.to = to;
                s.length += share;
            }
        }
        close(&mut open, &mut out);
        out
    }

    /// The share of its length in material that cuts a wall against the
    /// grain conventional: nothing where it is never in material.
    pub fn share(&self) -> f64 {
        if self.in_material > 0.0 {
            self.conventional / self.in_material
        } else {
            0.0
        }
    }
}

/// The material an operation leaves, as the surfaces it makes are read from
/// it: the walls at the side of its tool, `diameter` across, and the ground
/// under it.
struct Left<'a> {
    field: &'a HeightMap,
    /// Where a wall is read, from the axis, in cells: half a cell's diagonal
    /// outside the rim, as the reading reads the side.
    reach: f64,
}

impl<'a> Left<'a> {
    fn of(after: &'a Stock, diameter: f64) -> Self {
        let field = after.top();
        Self {
            field,
            reach: (diameter / 2.0 + field.pitch() * FRAC_1_SQRT_2) / field.pitch(),
        }
    }

    /// Whether a wall on the tool's side `toward`, a unit vector, with its
    /// tip at `tip`, still stands when the operation is done.
    fn stands(&self, tip: DVec3, toward: DVec2) -> bool {
        let at = (tip.truncate() - self.field.origin()) / self.field.pitch() + toward * self.reach;
        nearest_cell(self.field, at).is_some_and(|(_, h)| h > tip.z + IN_MATERIAL)
    }

    /// The normal, from the part into the air, of the ground `tool` leaves
    /// with its tip at `tip`, where it touches what is left: nothing where
    /// it touches none of it, a later pass having cut lower there, or stands
    /// off the material.
    ///
    /// Where the tool touches is where it comes nearest what is left, read
    /// under it every so many cells, then cell by cell round the nearest: a
    /// ball on a slope touches up the slope from its tip, where the
    /// surface's normal meets it. It touches the cells within a tenth of a
    /// cell of the nearest joined to it, a band across its way as wide as
    /// what it took there, found cell to cell from the nearest out, at most
    /// [`TOUCHED`] of them. The normal is that of the plane through them
    /// ([`plane_through`]); where they lie too nearly along a line for one,
    /// the tool's own normal over them, turned to point out of the part,
    /// where its surface is smooth, and at a crease, a flat end's rim, the
    /// slope of what is left there.
    fn ground(&self, tool: &Cutter, tip: DVec3) -> Option<DVec3> {
        self.touched(tool, tip).map(|(normal, _)| normal)
    }

    /// The normal of the ground `tool` leaves with its tip at `tip`
    /// ([`Left::ground`]), and the cells it touches there.
    fn touched(&self, tool: &Cutter, tip: DVec3) -> Option<(DVec3, Vec<Touch>)> {
        let field = self.field;
        let pitch = field.pitch();
        let axis = tip.truncate();
        let at = (axis - field.origin()) / pitch;
        // Out to the rim, in whole cells, and every so many of them first.
        #[allow(clippy::cast_possible_truncation)]
        let rim = (tool.max_radius() / pitch).ceil() as i64;
        let every = (rim / 6).max(1);
        #[allow(clippy::cast_possible_truncation)]
        let (cx, cy) = (at.x.round() as i64, at.y.round() as i64);
        // How far over what is left the tool's surface stands above cell
        // `(ix, iy)`, and the cell.
        let gap = |ix: i64, iy: i64| -> Option<(f64, Touch)> {
            let (x, y) = (u32::try_from(ix).ok()?, u32::try_from(iy).ok()?);
            let height = field.get(x, y)?;
            #[allow(clippy::cast_precision_loss)]
            let off = field.origin() + DVec2::new(ix as f64, iy as f64) * pitch - axis;
            let (rise, _) = tool.surface_at(off.length())?;
            Some((
                tip.z + rise - height,
                Touch {
                    off,
                    height,
                    ix,
                    iy,
                },
            ))
        };
        let step = usize::try_from(every).unwrap_or(1);
        let mut nearest: Option<(f64, i64, i64)> = None;
        for dy in (-rim..=rim).step_by(step) {
            for dx in (-rim..=rim).step_by(step) {
                let (ix, iy) = (cx + dx, cy + dy);
                if let Some((g, _)) = gap(ix, iy)
                    && nearest.is_none_or(|(least, ..)| g < least)
                {
                    nearest = Some((g, ix, iy));
                }
            }
        }
        let (_, bx, by) = nearest?;
        for dy in -every..=every {
            for dx in -every..=every {
                let (ix, iy) = (bx + dx, by + dy);
                if let Some((g, _)) = gap(ix, iy)
                    && nearest.is_none_or(|(least, ..)| g < least)
                {
                    nearest = Some((g, ix, iy));
                }
            }
        }
        let (least, bx, by) = nearest?;
        if least > KEPT * pitch {
            return None;
        }
        // The cells joined to the nearest that it touches, nearest first.
        let near = least + TOUCHING * pitch;
        // Each is looked at once: marked by a bit for its place in a square
        // round the nearest. A cell touched lies within the rim of the axis,
        // so within twice that of the nearest, and one looked at one past it.
        let half = 2 * rim + 2;
        let wide = 2 * half + 1;
        let mut seen = vec![0_u64; usize::try_from(wide * wide / 64 + 1).unwrap_or(0)];
        let mut unseen = |ix: i64, iy: i64| {
            let place = (iy - by + half) * wide + (ix - bx + half);
            let bit = 1_u64 << (place % 64);
            usize::try_from(place / 64)
                .ok()
                .and_then(|k| seen.get_mut(k))
                .is_some_and(|word| {
                    let new = *word & bit == 0;
                    *word |= bit;
                    new
                })
        };
        unseen(bx, by);
        let mut next = vec![(bx, by)];
        let mut at = 0;
        let mut touching = Vec::new();
        while let Some(&(ix, iy)) = next.get(at) {
            at += 1;
            let Some((g, cell)) = gap(ix, iy) else {
                continue;
            };
            if g > near {
                continue;
            }
            touching.push(cell);
            if touching.len() >= TOUCHED {
                break;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if unseen(ix + dx, iy + dy) {
                    next.push((ix + dx, iy + dy));
                }
            }
        }
        let normal = plane_through(&touching, pitch).or_else(|| {
            let sum: DVec3 = touching
                .iter()
                .filter_map(|t| tool_normal(tool, t.off, pitch).or_else(|| self.slope(t.ix, t.iy)))
                .sum();
            sum.try_normalize()
        })?;
        Some((normal, touching))
    }

    /// Whether the cells `touching` a tool, from [`Left::touched`], lie on
    /// both sides of its axis across its way `along`, more than half a cell
    /// each side: the strip of ground it leaves between the cusps lies
    /// across its axis, nearly level, where the ball touches within half a
    /// stepover of it, and the edge makes it going one way on one side and
    /// the other on the other.
    fn astride(&self, touching: &[Touch], along: DVec2) -> bool {
        let across = along.perp();
        let half = self.field.pitch() / 2.0;
        let (least, most) = touching
            .iter()
            .map(|t| t.off.dot(across))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, m), d| {
                (l.min(d), m.max(d))
            });
        least < -half && most > half
    }

    /// The normal of what is left at cell `(ix, iy)`, from the cells either
    /// side of it, leaving out one that steps more than three cells' width
    /// from it, the foot or the top of a wall.
    fn slope(&self, ix: i64, iy: i64) -> Option<DVec3> {
        let field = self.field;
        let pitch = field.pitch();
        let get = |x: i64, y: i64| field.get(u32::try_from(x).ok()?, u32::try_from(y).ok()?);
        let here = get(ix, iy)?;
        let steep = 3.0 * pitch;
        let near = |h: Option<f64>| h.filter(|h| (h - here).abs() <= steep);
        let rise = |a: Option<f64>, b: Option<f64>| match (near(a), near(b)) {
            (Some(a), Some(b)) => (b - a) / (2.0 * pitch),
            (Some(a), None) => (here - a) / pitch,
            (None, Some(b)) => (b - here) / pitch,
            (None, None) => 0.0,
        };
        let gx = rise(get(ix - 1, iy), get(ix + 1, iy));
        let gy = rise(get(ix, iy - 1), get(ix, iy + 1));
        DVec3::new(-gx, -gy, 1.0).try_normalize()
    }
}

/// The normal, from the part into the air, of the plane that fits best the
/// cells `touching` a tool with its tip at `tip`, each how far the tool
/// stands over it, where it is from the axis and which cell it is, `pitch`
/// apart: nothing where they lie too nearly along a line to fit a plane,
/// spread less than about two cells across it, as a flat end's rim touches a
/// slope, or a ball a steep one, in a band across it narrower than that.
///
/// The cells a tool touches where it leaves the surface are a band across
/// its way, as wide as what it took there: between the cusps a finish's
/// passes leave, or, a pass alone, the whole groove it cuts. The plane
/// through the band is the surface's own, as the chord between a groove's
/// edges is level with the surface it is cut in; the tool's own normals
/// over the band lean the band's way round its middle.
fn plane_through(touching: &[Touch], pitch: f64) -> Option<DVec3> {
    if touching.len() < 3 {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = touching.len() as f64;
    let mean_p = touching.iter().map(|t| t.off).sum::<DVec2>() / n;
    let mean_h = touching.iter().map(|t| t.height).sum::<f64>() / n;
    let (mut sxx, mut sxy, mut syy, mut sxh, mut syh) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for t in touching {
        let d = t.off - mean_p;
        let h = t.height - mean_h;
        sxx += d.x * d.x;
        sxy += d.x * d.y;
        syy += d.y * d.y;
        sxh += d.x * h;
        syh += d.y * h;
    }
    // The least spread of the cells about their middle, squared: the less
    // root of the spread's matrix.
    let (half, det) = ((sxx + syy) / 2.0, sxx * syy - sxy * sxy);
    let least = half - (half * half - det).max(0.0).sqrt();
    if least / n < SPREAD * pitch * pitch || det <= 0.0 {
        return None;
    }
    // Least squares: `h = a x + b y + c`.
    let a = (syy * sxh - sxy * syh) / det;
    let b = (sxx * syh - sxy * sxh) / det;
    DVec3::new(-a, -b, 1.0).try_normalize()
}

/// A cell the tool touches where it comes nearest what is left ([`Left::ground`]).
#[derive(Debug, Clone, Copy)]
struct Touch {
    /// Where it is from the tool's axis, in millimetres.
    off: DVec2,
    /// How high what is left stands there.
    height: f64,
    /// Which cell it is.
    ix: i64,
    iy: i64,
}

/// The most cells a tool touches that are read for the surface's normal:
/// a ball's band across a pass a stepover wide and a few cells along it
/// many times over; a flat end on level ground, which touches under all of
/// it, read near where it is found first.
const TOUCHED: usize = 512;

/// How spread, squared, in cells squared, the cells a tool touches must be
/// across the narrower way for a plane to be fitted through them: a half,
/// as a band two cells wide is not, `¼`, and one three wide is, `⅔`.
const SPREAD: f64 = 0.5;

/// The normal of the ground `tool` leaves in `after` with its tip at `tip`
/// ([`Left::ground`]).
#[cfg(test)]
pub(super) fn ground(after: &Stock, tool: &Cutter, tip: DVec3) -> Option<DVec3> {
    Left::of(after, 2.0 * tool.max_radius()).ground(tool, tip)
}

/// How far, in cells, the tool's surface may stand over what is left where
/// it comes nearest it and still be what left it: half a cell, past where a
/// sample, half a step of the simulator's from where it cut, stands off it.
const KEPT: f64 = 0.5;

/// How far over the nearest, in cells, the tool's surface may stand over a
/// cell for the cell to be where it touches: a tenth of a cell, as a ball
/// touches a band across its way, nearly level.
const TOUCHING: f64 = 0.1;

/// The normal of the surface `tool` makes where it touches it `off` from its
/// axis, from the part into the air: its own outward normal there, turned
/// round; nothing at a crease, where its surface's normal turns at once: a
/// flat end's rim, or a flat tip's edge, within a cell and a half, `pitch`
/// each, of it.
fn tool_normal(tool: &Cutter, off: DVec2, pitch: f64) -> Option<DVec3> {
    let d = off.length();
    let (_, n) = tool.surface_at(d)?;
    if n.x <= 0.0 {
        // On a level face, or a ball's bottom: a crease where, a cell and a
        // half further out, the tool has ended or leans by more than 30°,
        // where a ball or a corner's round leans by a little.
        let crease = tool
            .surface_at(d + 1.5 * pitch)
            .is_none_or(|(_, beyond)| beyond.x > 0.5);
        return (!crease).then_some(DVec3::Z);
    }
    let out = off.try_normalize()?;
    Some(-(out * n.x).extend(n.y))
}

/// How one stretch of a path, a sample of the reading, meets the grain
/// ([`GrainReading`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Meeting {
    /// With the grain, against it, or neither.
    pub band: Band,
    /// How the travel meets the surface the edge makes there.
    pub travel: Travel,
    /// How strongly, in 255ths ([`Lean::strength`]).
    strength: u8,
}

impl Meeting {
    /// In `band`, the travel `travel`, as strongly as `strength`, from 0 to
    /// 1 ([`Lean::strength`]).
    pub fn new(band: Band, travel: Travel, strength: f64) -> Self {
        // A share of one, in 255ths.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let strength = (strength.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self {
            band,
            travel,
            strength,
        }
    }

    fn of(lean: Lean, travel: Travel) -> Self {
        Self::new(lean.band, travel, lean.strength)
    }

    /// How strongly, from 0 to 1 ([`Lean::strength`]).
    pub fn strength(&self) -> f64 {
        f64::from(self.strength) / 255.0
    }

    /// The one to say of two met at once: against before with before
    /// neither, conventional before across before climbing, then the
    /// stronger.
    fn worse(self, other: Self) -> Self {
        if (other.band, other.travel, other.strength) > (self.band, self.travel, self.strength) {
            other
        } else {
            self
        }
    }
}

/// What a path's length in material comes to against the grain, in
/// millimetres.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GrainFigures {
    /// How far it goes in material.
    pub in_material: f64,
    /// Of that, how far it makes a surface with the grain.
    pub with: f64,
    /// How far neither: level ground, fibres nearly in the surface, end
    /// grain, or no surface the operation keeps.
    pub neutral: f64,
    /// How far it makes a surface against the grain.
    pub against: f64,
    /// Of `against`, how far cut conventional, the edge leaving the surface
    /// lifting its fibres.
    pub conventional: f64,
    /// Of `against`, how far cut climbing.
    pub climbing: f64,
    /// Of `against`, how far the tool goes across the edge's way, or down.
    pub across: f64,
}

/// How each move of a path meets the grain, sample by sample along it:
/// nothing where the tool meets no surface it keeps.
pub(crate) type Samples = Vec<Vec<Option<Meeting>>>;

/// How each stretch of a path in material meets the grain, where it makes
/// a surface the operation keeps ([decision 0097]): the walls at its side,
/// as [`TearOut`] reads them, and the ground under it, a slope a ball
/// finishes as much as a floor. Read at the samples the run read what its
/// tool met at, and where the material it leaves says what it made.
///
/// *Use grain direction* reads it to ease a finish's feeds
/// ([`crate::path::grain::ease`]) and, read both ways
/// ([`GrainReading::both_ways`]), to turn a finish that cuts both ways
/// ([`crate::path::grain::ways`]).
///
/// [decision 0097]: ../../../../docs/decisions/0097-cut-by-the-grain.md
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GrainReading {
    /// Each move's samples, by its place in the path: where its first is in
    /// `samples`, and how many.
    moves: Vec<(usize, usize)>,
    /// Each sample, in order: nothing where nothing was in material.
    samples: Vec<Option<Meeting>>,
    /// What it comes to.
    pub figures: GrainFigures,
}

impl GrainReading {
    /// About how many bytes it owns, beside its own size.
    pub(crate) fn bytes(&self) -> usize {
        self.moves.len() * size_of::<(usize, usize)>()
            + self.samples.len() * size_of::<Option<Meeting>>()
    }

    /// `path`, as `met` read what its tool, `tool`, met, against the grain
    /// `grain` lays where each sample is, its spindle turning `spindle`; the
    /// surfaces it makes read from `after`, the material when the operation
    /// is done.
    pub fn of<F: FeedKind>(
        path: &Toolpath<F>,
        met: &Engagement,
        grain: &Grains,
        spindle: SpindleDirection,
        after: &Stock,
        tool: &Cutter,
    ) -> Self {
        let left = Left::of(after, met.diameter);
        let each = sampled(path, met, |i, _, tip, way| {
            let Some(g) = grain.at(tip.truncate()) else {
                return Meeting::default();
            };
            meeting(&left, tool, met.met(i).walls, (tip, way), (g, spindle))
        });
        Self::of_samples(path, each)
    }

    /// `path` read as [`GrainReading::of`] reads it, and read again as each
    /// of its moves would meet the grain cut backwards, at the same samples
    /// on the same surfaces, the tool going the other way along each: the
    /// band is the surface's and the spindle's, so only the travel turns
    /// ([decision 0107]). The two, as cut and backwards.
    ///
    /// [decision 0107]: ../../../../docs/decisions/0107-a-finish-cut-both-ways-climbs-against-the-grain.md
    pub fn both_ways<F: FeedKind>(
        path: &Toolpath<F>,
        met: &Engagement,
        grain: &Grains,
        spindle: SpindleDirection,
        after: &Stock,
        tool: &Cutter,
    ) -> (Self, Self) {
        let left = Left::of(after, met.diameter);
        let each = sampled(path, met, |i, _, tip, way| {
            let Some(g) = grain.at(tip.truncate()) else {
                return (Meeting::default(), Meeting::default());
            };
            meetings(&left, tool, met.met(i).walls, (tip, way), (g, spindle))
        });
        let (ahead, back): (Samples, Samples) = each
            .into_iter()
            .map(|samples| {
                samples
                    .into_iter()
                    .map(|s| (s.map(|(a, _)| a), s.map(|(_, b)| b)))
                    .unzip()
            })
            .unzip();
        (Self::of_samples(path, ahead), Self::of_samples(path, back))
    }

    /// The reading of `path` whose moves met the grain as `each` says, move
    /// by move, sample by sample.
    pub(crate) fn of_samples<F: FeedKind>(path: &Toolpath<F>, each: Samples) -> Self {
        let mut out = Self::default();
        for ((from, m), samples) in path.steps().zip(each) {
            let share = match (from, samples.len()) {
                (Some(from), n) if n > 0 => {
                    #[allow(clippy::cast_precision_loss)]
                    let n = n as f64;
                    m.length(from) / n
                }
                _ => 0.0,
            };
            let f = &mut out.figures;
            for s in samples.iter().flatten() {
                f.in_material += share;
                match s.band {
                    Band::With => f.with += share,
                    Band::Neutral => f.neutral += share,
                    Band::Against => {
                        f.against += share;
                        match s.travel {
                            Travel::Conventional => f.conventional += share,
                            Travel::Climbing => f.climbing += share,
                            Travel::Across => f.across += share,
                        }
                    }
                }
            }
            out.moves.push((out.samples.len(), samples.len()));
            out.samples.extend(samples);
        }
        out
    }

    /// Move `i`'s samples, in order along it, each an equal share of it:
    /// nothing where it met no material, and a sample in none `None`.
    pub fn samples(&self, i: usize) -> &[Option<Meeting>] {
        self.moves
            .get(i)
            .and_then(|&(first, n)| self.samples.get(first..first + n))
            .unwrap_or_default()
    }

    /// How move `i` meets the grain, most of it: the band most of its
    /// samples in material are in, against before with before neither where
    /// as many are, and the travel most of those go; nothing where it met
    /// no material.
    pub fn of_move(&self, i: usize) -> Option<Meeting> {
        let mut count = [[0usize; 3]; 3];
        let mut strongest = [0u8; 3];
        for s in self.samples(i).iter().flatten() {
            let b = s.band as usize;
            if let Some(c) = count.get_mut(b).and_then(|c| c.get_mut(s.travel as usize)) {
                *c += 1;
            }
            if let Some(most) = strongest.get_mut(b) {
                *most = (*most).max(s.strength);
            }
        }
        let total = |b: usize| count.get(b).map_or(0, |c| c.iter().sum::<usize>());
        let band = [Band::Against, Band::With, Band::Neutral]
            .into_iter()
            .max_by_key(|b| (total(*b as usize), *b))?;
        let b = band as usize;
        if total(b) == 0 {
            return None;
        }
        let travel = [Travel::Conventional, Travel::Across, Travel::Climbing]
            .into_iter()
            .max_by_key(|t| (count.get(b).and_then(|c| c.get(*t as usize)).copied(), *t))?;
        Some(Meeting {
            band,
            travel,
            strength: strongest.get(b).copied().unwrap_or(0),
        })
    }
}

/// How a path's travel meets the surfaces it makes ([`Travel`]), move by
/// move, read at the samples the run read what its tool met at, where the
/// material it leaves says what it made: the walls at its side, else the
/// ground under it, as the grain's reading reads them, needing no grain. A
/// finish is asked to climb or cut conventional at the surface it makes,
/// and the checks hold it to that here (CC244, decision 0058).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurfaceTravel {
    /// Each move's samples that make a surface, by how they meet it, in
    /// [`Travel`]'s order: climbing, across or on both sides, conventional.
    moves: Vec<[u32; 3]>,
}

impl SurfaceTravel {
    /// `path`, as `met` read what its tool, `tool`, met, its spindle turning
    /// `spindle`; the surfaces it makes read from `after`, the material when
    /// the operation is done. A sample that leaves a wall on each side, as
    /// in a slot, meets the two each its own way, so on both sides; so does
    /// one whose ground, the strip between the cusps it touches, lies
    /// across its axis, nearly level, whatever way the plane through it
    /// leans.
    ///
    /// Read so only where the tool's shaped end decided the sample's side
    /// ([`CutOn::by_end`](super::engagement::CutOn::by_end)): where only its
    /// upright side cut, as a flat cutter's going along, the side it cut on
    /// is the side the wall it makes stands, and that wall is read; a flat
    /// end makes level floor, which has no side. Read from the material it
    /// leaves, a flat cutter's floor pass read level floor where its side
    /// was cutting the wall beside it, and only its stretches against a
    /// wall where it found one standing.
    pub fn of(
        path: &Toolpath,
        met: &Engagement,
        spindle: SpindleDirection,
        after: &Stock,
        tool: &Cutter,
    ) -> Self {
        let left = Left::of(after, met.diameter);
        let each = sampled(path, met, |i, j, tip, way| {
            let cut = met.cut_on(i, j)?;
            if !cut.by_end {
                // The wall its side makes, by its normal into the air.
                let wall = |along: DVec2| match SIDES.get(usize::from(cut.side)) {
                    Some(Side::Right) => Some(along.perp().extend(0.0)),
                    Some(Side::Left) => Some((-along.perp()).extend(0.0)),
                    _ => None,
                };
                return Some(
                    way.and_then(wall)
                        .map_or(Travel::Across, |normal| Travel::at(normal, way, spindle)),
                );
            }
            let walls = standing(&left, met.met(i).walls, (tip, way));
            if walls == [None, None] {
                let (normal, touching) = left.touched(tool, tip)?;
                return Some(match way {
                    Some(along) if left.astride(&touching, along) => Travel::Across,
                    _ => Travel::at(normal, way, spindle),
                });
            }
            let mut travels = walls
                .into_iter()
                .flatten()
                .map(|normal| Travel::at(normal, way, spindle));
            let first = travels.next()?;
            Some(match travels.next() {
                Some(other) if other != first => Travel::Across,
                _ => first,
            })
        });
        let moves = each
            .into_iter()
            .map(|samples| {
                let mut count = [0u32; 3];
                for travel in samples.into_iter().flatten().flatten() {
                    if let Some(c) = count.get_mut(travel as usize) {
                        *c += 1;
                    }
                }
                count
            })
            .collect();
        Self { moves }
    }

    /// How many of move `i`'s samples make a surface climbing, across or on
    /// both sides, and conventional: none of a move it does not have.
    pub fn of_move(&self, i: usize) -> [u32; 3] {
        self.moves.get(i).copied().unwrap_or_default()
    }
}

/// Each move of `path`, as `met` read what its tool met, sample by sample,
/// `read` of the move's place, the sample's among its, where its tip is and
/// which way it goes along the level, where it goes any way along it:
/// nothing for a sample in no material, and no samples for a move that met
/// none.
fn sampled<T: Send, F: FeedKind>(
    path: &Toolpath<F>,
    met: &Engagement,
    read: impl Fn(usize, usize, DVec3, Option<DVec2>) -> T + Sync,
) -> Vec<Vec<Option<T>>> {
    let steps: Vec<(usize, Option<DVec3>, &Move<F>)> = path
        .steps()
        .enumerate()
        .map(|(i, (from, m))| (i, from, m))
        .collect();
    steps
        .par_iter()
        .map(|&(i, from, m)| {
            let e = met.met(i);
            let Some(from) = from.filter(|_| e.engaged()) else {
                return Vec::new();
            };
            let n = f64::from(e.samples().max(1));
            (0u32..)
                .zip(met.leads(i))
                .map(|(j, lead)| {
                    lead?;
                    let t = (f64::from(j) + 0.5) / n;
                    let tip = m.point_at(from, t);
                    let way = m
                        .tangent_at(from, t)
                        .map(DVec3::truncate)
                        .filter(|d| d.length() > LEVEL)
                        .map(DVec2::normalize);
                    Some(read(i, j as usize, tip, way))
                })
                .collect()
        })
        .collect()
}

/// The surfaces a sample with its tip at `tip`, going `way` along the level
/// where it goes any way along it, makes, each by its normal from the part
/// into the air: each wall it leaves at its side, as `walls` says and `left`
/// keeps, its left first; else the ground under it, where it touches what
/// is left.
fn surfaces(
    left: &Left<'_>,
    tool: &Cutter,
    walls: super::engagement::Walls,
    (tip, way): (DVec3, Option<DVec2>),
) -> [Option<DVec3>; 2] {
    let found = standing(left, walls, (tip, way));
    if found == [None, None] {
        [left.ground(tool, tip), None]
    } else {
        found
    }
}

/// The walls a sample with its tip at `tip`, going `way` along the level
/// where it goes any way along it, leaves at its side, as `walls` says and
/// `left` keeps, each by its normal from the part into the air, its left
/// first.
fn standing(
    left: &Left<'_>,
    walls: super::engagement::Walls,
    (tip, way): (DVec3, Option<DVec2>),
) -> [Option<DVec3>; 2] {
    let mut found = [None, None];
    if let Some(along) = way {
        let toward_left = along.perp();
        let sides = [(walls.left, toward_left), (walls.right, -toward_left)];
        for (slot, (wall, toward)) in found.iter_mut().zip(sides) {
            if wall && left.stands(tip, toward) {
                *slot = Some((-toward).extend(0.0));
            }
        }
    }
    found
}

/// How a sample with its tip at `tip`, going `way` along the level where it
/// goes any way along it, meets the grain `g` with its spindle turning
/// `spindle`, at the surfaces it makes ([`surfaces`]): the worse of two
/// walls.
fn meeting(
    left: &Left<'_>,
    tool: &Cutter,
    walls: super::engagement::Walls,
    (tip, way): (DVec3, Option<DVec2>),
    (g, spindle): (DVec2, SpindleDirection),
) -> Meeting {
    let at =
        |normal: DVec3| Meeting::of(lean(g, normal, spindle), Travel::at(normal, way, spindle));
    surfaces(left, tool, walls, (tip, way))
        .into_iter()
        .flatten()
        .map(at)
        .reduce(Meeting::worse)
        .unwrap_or_default()
}

/// How a sample meets the grain as [`meeting`] reads it, and as it would
/// cut backwards: the same surfaces, found going `way`, each met with the
/// tool going the other way along it.
fn meetings(
    left: &Left<'_>,
    tool: &Cutter,
    walls: super::engagement::Walls,
    (tip, way): (DVec3, Option<DVec2>),
    (g, spindle): (DVec2, SpindleDirection),
) -> (Meeting, Meeting) {
    let back = way.map(|w| -w);
    let at = |normal: DVec3, way: Option<DVec2>| {
        Meeting::of(lean(g, normal, spindle), Travel::at(normal, way, spindle))
    };
    let found = surfaces(left, tool, walls, (tip, way));
    let read = |way: Option<DVec2>| {
        found
            .into_iter()
            .flatten()
            .map(|n| at(n, way))
            .reduce(Meeting::worse)
            .unwrap_or_default()
    };
    (read(way), read(back))
}
