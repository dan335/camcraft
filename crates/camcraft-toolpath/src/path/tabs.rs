//! Tabs: bridges of stock left standing between a layout's parts and the
//! stock round them, so a part cut free stays held ([decision 0120]).
//!
//! # A layout's, for every operation
//!
//! A layout asks for tabs ([`Tabs`]); every setup that holds it places them
//! on the outline of its parts, seen from above, in its own frame
//! ([`place_on_ring`]), and every operation of the setup leaves them: a
//! clearing plans its levels round each tab's solid ([`TabBar::mesh`]), as it
//! plans round a fixture, and any other operation's cutting moves are lifted
//! over them ([`lift_over`]), a `Toolpath -> Toolpath` transform applied after
//! its passes are ordered and before they are linked. Linking then plans
//! around the tabs as it plans around anything else left standing, because
//! it cuts the passes into the material as it links them.
//!
//! # What a tab is
//!
//! A bar of stock `width` wide, square to the outline at its foot, running
//! out from the part until it meets another part or leaves its block, so that
//! it always reaches stock that is still held; it starts half its width
//! inside the part, so that it meets a wall that leans away from it. It
//! stands on the lowest stock left where it is, up to its `height`. Rectangular, its sides
//! are upright, and a tool lifted over it steps straight up onto it and
//! straight down off it at the plunge feed; triangular, its long sides lean
//! at 45°, so the tool climbs onto it and ramps off.
//!
//! # Where they go
//!
//! Evenly round each outline, about `spacing` apart and at least two to an
//! outline, the first half a gap from where the outline starts. An outline
//! too short for one tab twice its width long gets none.
//!
//! [decision 0120]: ../../../../docs/decisions/0120-tabs-on-the-layout.md

use camcraft_geom::arc::Arc;
use camcraft_geom::mesh::{MeshError, TriMesh};
use camcraft_job::{TabShape, Tabs};
use glam::{DVec2, DVec3, dvec2, dvec3};

use crate::path::toolpath::{
    Move, MoveKind, MoveRole, PLUNGE_RATIO, Toolpath, ToolpathError, steep, turns_about_z,
};

/// How closely an arc that does not turn about Z is followed when lifted over
/// a tab, in millimetres.
const FOLLOW: f64 = 1.0e-3;

/// How close to its foot along its way out a part met again is taken for
/// the outline it starts on, in millimetres.
const OWN_WALL: f64 = 1.0e-3;

/// One tab, in a setup's frame: a bar of stock square to a part's outline.
///
/// Seen from above it is the rectangle from `back` behind its foot to
/// `length` past it along `out`, and `half_width` either side; it stands
/// from `bottom` to `top`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabBar {
    /// Where its middle meets the part's outline, seen from above.
    pub foot: DVec2,
    /// The way it runs out from the part: a unit vector.
    pub out: DVec2,
    /// How far into the part it starts, behind its foot.
    pub back: f64,
    /// How far out from the part it runs, past its foot.
    pub length: f64,
    /// Half its width, across `out`.
    pub half_width: f64,
    /// Where it stands from: the lowest stock where it is.
    pub bottom: f64,
    /// Where its top is.
    pub top: f64,
    /// Upright or leaning sides.
    pub shape: TabShape,
}

impl TabBar {
    /// How far `q` is from it, seen from above: nought within it.
    pub fn distance(&self, q: DVec2) -> f64 {
        let d = q - self.foot;
        let u = d.dot(self.out);
        let v = d.dot(self.out.perp());
        let du = (-self.back - u).max(u - self.length).max(0.0);
        let dv = (v.abs() - self.half_width).max(0.0);
        du.hypot(dv)
    }

    /// The height asked of it, from where it stands.
    pub fn height(&self) -> f64 {
        self.top - self.bottom
    }

    /// Where the stock it holds is read, seen from above: out from the part
    /// by its width, or half its length where it is shorter, where the cut
    /// that frees the part goes.
    pub fn middle(&self) -> DVec2 {
        self.foot + self.out * (2.0 * self.half_width).min(0.5 * self.length)
    }

    /// How high it holds up the centre of a tool `radius` round at `q`,
    /// kept that far from its stock, where it holds it up at all: its top
    /// within `radius` of it, and down its flank at 45° past that where it is
    /// triangular. The tool is taken as flat whatever its shape, which a
    /// round end can only ride higher than.
    fn lifts(&self, q: DVec2, radius: f64) -> Option<f64> {
        let d = self.distance(q);
        match self.shape {
            TabShape::Rectangular => (d <= radius + 1e-9).then_some(self.top),
            TabShape::Triangular => Some(self.top - (d - radius).max(0.0)),
        }
    }

    /// Its least corner and its greatest, seen from above.
    fn bounds(&self) -> (DVec2, DVec2) {
        let corners = self.corners(self.half_width);
        let lo = corners
            .iter()
            .copied()
            .reduce(DVec2::min)
            .unwrap_or(self.foot);
        let hi = corners
            .iter()
            .copied()
            .reduce(DVec2::max)
            .unwrap_or(self.foot);
        (lo, hi)
    }

    /// Its four corners seen from above, `half` either side of its middle
    /// line: behind its foot on the right, then round anticlockwise.
    fn corners(&self, half: f64) -> [DVec2; 4] {
        let (a, b) = (
            self.foot - self.out * self.back,
            self.foot + self.out * self.length,
        );
        let side = self.out.perp() * half;
        [a - side, b - side, b + side, a + side]
    }

    /// Its solid's corners: the four at its bottom, then the four at its
    /// top, each round as [`Self::corners`] goes. Triangular, the bottom's
    /// are wider by its height either side, its long sides leaning at 45°.
    fn solid_corners(&self) -> ([DVec3; 4], [DVec3; 4]) {
        let foot_half = match self.shape {
            TabShape::Rectangular => self.half_width,
            TabShape::Triangular => self.half_width + self.height(),
        };
        let low = self
            .corners(foot_half)
            .map(|c| dvec3(c.x, c.y, self.bottom));
        let high = self
            .corners(self.half_width)
            .map(|c| dvec3(c.x, c.y, self.top));
        (low, high)
    }

    /// Its solid's twelve edges, for the view to draw: round its bottom,
    /// round its top, and up each corner.
    pub fn edges(&self) -> [(DVec3, DVec3); 12] {
        let ([a, b, c, d], [e, f, g, h]) = self.solid_corners();
        [
            (a, b),
            (b, c),
            (c, d),
            (d, a),
            (e, f),
            (f, g),
            (g, h),
            (h, e),
            (a, e),
            (b, f),
            (c, g),
            (d, h),
        ]
    }

    /// Its solid as a closed mesh, for a clearing to plan round: a box, or,
    /// triangular, a bar whose long sides lean out at 45° to the stock's
    /// bottom.
    pub fn mesh(&self) -> Result<TriMesh, MeshError> {
        let (low, high) = self.solid_corners();
        let vertices = low.into_iter().chain(high).collect();
        // Bottom, top, then the four sides, each wound outward.
        let triangles = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        TriMesh::new(vertices, triangles)
    }
}

/// The tabs `tabs` asks for on `ring`, a closed outline of a part seen from
/// above with the part on its left, standing from `bottom`; `None` where it
/// is too short for any. Each runs out, square to the outline at its foot,
/// as far as `reach` says for a bar from that foot that way.
///
/// Square is taken across its width: the way from the outline a width before
/// its foot to the outline a width after, or a quarter of the way round a
/// short outline, turned to the right. So a corner or a ragged edge leans it
/// no further than its neighbours do.
pub fn place_on_ring(
    ring: &[DVec2],
    tabs: &Tabs,
    bottom: f64,
    reach: impl Fn(DVec2, DVec2) -> f64,
) -> Option<Vec<TabBar>> {
    let closed: Vec<DVec2> = ring.iter().chain(ring.first()).copied().collect();
    let length: f64 = closed
        .iter()
        .zip(closed.iter().skip(1))
        .map(|(a, b)| a.distance(*b))
        .sum();
    // Each tab clear of the next, and of the outline's start.
    let fit = (length / (2.0 * tabs.width)).floor();
    let wanted = (length / tabs.spacing).ceil().max(2.0);
    let n = wanted.min(fit);
    if n < 1.0 || !length.is_finite() {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = n as u32;
    let at = |s: f64| along(&closed, s.rem_euclid(length));
    let across = tabs.width.min(length / 4.0);
    let bars = (0..count)
        .filter_map(|k| {
            let s = (f64::from(k) + 0.5) * length / n;
            let foot = at(s)?;
            let across = at(s + across)? - at(s - across)?;
            // The part is on the left: out is to the right.
            let out = dvec2(across.y, -across.x).try_normalize()?;
            Some(TabBar {
                foot,
                out,
                back: tabs.width / 2.0,
                length: reach(foot, out).max(0.0),
                half_width: tabs.width / 2.0,
                bottom,
                top: bottom + tabs.height,
                shape: tabs.shape,
            })
        })
        .collect();
    Some(bars)
}

/// How far a ray from `from` along `way` goes before it meets any of
/// `rings`' edges, past a micron from its start: `f64::INFINITY` where it
/// meets none.
pub fn ray_to_rings<'r>(
    from: DVec2,
    way: DVec2,
    rings: impl IntoIterator<Item = &'r [DVec2]>,
) -> f64 {
    let mut nearest = f64::INFINITY;
    for ring in rings {
        let next = ring.iter().cycle().skip(1);
        for (&a, &b) in ring.iter().zip(next) {
            let e = b - a;
            let denom = way.perp_dot(e);
            if denom.abs() < 1e-15 {
                continue;
            }
            let w = a - from;
            let t = w.perp_dot(e) / denom;
            let s = w.perp_dot(way) / denom;
            if t > OWN_WALL && (-1e-12..=1.0 + 1e-12).contains(&s) {
                nearest = nearest.min(t);
            }
        }
    }
    nearest
}

/// How far a ray from `from` along `way` goes inside the box from `lo` to
/// `hi` before it leaves it: nought where it starts outside it.
pub fn ray_out_of_box(from: DVec2, way: DVec2, (lo, hi): (DVec2, DVec2)) -> f64 {
    if from.cmplt(lo).any() || from.cmpgt(hi).any() {
        return 0.0;
    }
    let exit = |p: f64, d: f64, lo: f64, hi: f64| {
        if d > 1e-15 {
            (hi - p) / d
        } else if d < -1e-15 {
            (lo - p) / d
        } else {
            f64::INFINITY
        }
    };
    exit(from.x, way.x, lo.x, hi.x).min(exit(from.y, way.y, lo.y, hi.y))
}

/// The point `s` millimetres along the closed polyline `closed`, whose first
/// point is repeated at its end.
fn along(closed: &[DVec2], s: f64) -> Option<DVec2> {
    let mut left = s;
    for (&a, &b) in closed.iter().zip(closed.iter().skip(1)) {
        let l = a.distance(b);
        if l >= left && l > 0.0 {
            return Some(a + (b - a) * (left / l));
        }
        left -= l;
    }
    closed.last().copied()
}

/// Tabs to lift a path over, and the tool that rides over them.
#[derive(Debug, Clone, Copy)]
pub struct LiftParams<'b> {
    /// The tabs.
    pub bars: &'b [TabBar],
    /// The radius of the tool, in millimetres.
    pub tool_radius: f64,
    /// Feed for stepping down off a rectangular tab, in mm/min.
    pub plunge_feed: f64,
}

/// `path` with every move that would cut into a tab lifted over it, and how
/// many of its cutting moves were: what an operation that does not plan
/// round them does ([`TabBar`]).
pub fn lift_over(path: &Toolpath, p: &LiftParams<'_>) -> Result<(Toolpath, u64), ToolpathError> {
    if p.bars.is_empty() {
        return Ok((path.clone(), 0));
    }
    let field = Field {
        bars: p.bars,
        radius: p.tool_radius,
    };
    let mut out = Toolpath::new();
    let mut lifted = 0;
    for (at, m) in path.steps() {
        match (m.role, at) {
            (MoveRole::Link, _) => {
                let to = raised(m.to, field.height_at(m.to.truncate(), m.to.z));
                out.push(Move { to, ..*m })?;
            }
            // A lead, a ramp or a plunge rides over them as the cut does.
            (role, Some(from)) if role.along_the_work() => {
                let before = out.moves().len();
                match m.kind {
                    MoveKind::Arc(a) if !turns_about_z(&a) => {
                        // Not turning about Z, it is followed by its chords.
                        let mut at = from;
                        for q in m.chords(from, FOLLOW) {
                            let piece = Move {
                                to: q,
                                kind: MoveKind::Linear,
                                ..*m
                            };
                            field.over(&mut out, at, &piece, p.plunge_feed)?;
                            at = q;
                        }
                    }
                    _ => field.over(&mut out, from, m, p.plunge_feed)?,
                }
                let made = out.moves().get(before..).unwrap_or_default();
                if made.len() != 1 || made.first().map(|n| n.to) != Some(m.to) {
                    lifted += 1;
                }
            }
            _ => out.push(*m)?,
        }
    }
    // Every pass is the one it was, lifted over the tabs: it closes where it
    // did, and is still cut at its level, the tabs being what is left
    // standing on it.
    out.tell_as(path)?;
    Ok((out, lifted))
}

/// `p` lifted to `height`, if that is higher.
fn raised(p: DVec3, height: Option<f64>) -> DVec3 {
    match height {
        Some(h) if h > p.z => dvec3(p.x, p.y, h),
        _ => p,
    }
}

/// The tabs a tool of `radius` rides over.
struct Field<'b> {
    bars: &'b [TabBar],
    radius: f64,
}

impl Field<'_> {
    /// How high the tabs whose tops are above `z` hold the tool up at `q`,
    /// where any does.
    fn height_at(&self, q: DVec2, z: f64) -> Option<f64> {
        let near: Vec<&TabBar> = self.bars.iter().filter(|b| b.top > z).collect();
        self.height_among(&near, q)
    }

    /// How high `near` hold the tool up at `q`, where any does.
    fn height_among(&self, near: &[&TabBar], q: DVec2) -> Option<f64> {
        near.iter()
            .filter_map(|b| b.lifts(q, self.radius))
            .reduce(f64::max)
    }

    /// How far from a tab, seen from above, it lifts the tool when the tool
    /// is as low as `lowest`: its flank runs out further when triangular.
    fn foot(&self, bar: &TabBar, lowest: f64) -> f64 {
        match bar.shape {
            TabShape::Rectangular => self.radius,
            TabShape::Triangular => self.radius + (bar.top - lowest).max(0.0),
        }
    }

    /// Move `m`, from `from`, lifted over any tab it crosses below its top.
    /// Where it steps down off a rectangular tab, that step is a plunge. An
    /// arc, which turns about Z, is cut into arcs between the tabs' edges.
    fn over(
        &self,
        out: &mut Toolpath,
        from: DVec3,
        m: &Move,
        plunge_feed: f64,
    ) -> Result<(), ToolpathError> {
        let lowest = from.z.min(m.to.z);
        // The tabs whose tops are above it somewhere, and near enough it, seen
        // from above, to reach it: the rest are passed by.
        let (lo, hi) = match m.kind {
            MoveKind::Linear => {
                let (a, b) = (from.truncate(), m.to.truncate());
                (a.min(b), a.max(b))
            }
            MoveKind::Arc(a) if turns_about_z(&a) => {
                let (c, r) = (a.centre.truncate(), DVec2::splat(a.radius(from)));
                (c - r, c + r)
            }
            MoveKind::Arc(_) => (DVec2::splat(f64::NEG_INFINITY), DVec2::splat(f64::INFINITY)),
        };
        let near: Vec<&TabBar> = self
            .bars
            .iter()
            .filter(|b| b.top > lowest)
            .filter(|b| {
                let reach = DVec2::splat(self.foot(b, lowest) + 1e-6);
                let (blo, bhi) = b.bounds();
                (blo - reach).cmple(hi).all() && (bhi + reach).cmpge(lo).all()
            })
            .collect();
        if near.is_empty() {
            return out.push(*m);
        }
        let lift = |q: DVec2| self.height_among(&near, q);
        let span = m.length(from);
        let point = |t: f64| m.point_at(from, t);
        // Where along the move a tab's foot, the edge of its top, or the
        // nearest point to it is: the only places the height over it bends,
        // but down a triangular tab's flank, which is sampled.
        let mut ts: Vec<f64> = Vec::new();
        for bar in &near {
            let distance = |t: f64| bar.distance(point(t).truncate());
            let foot = self.foot(bar, lowest);
            let feet = crossings(&distance, foot, span, self.radius.min(bar.half_width));
            let within = |t: f64| distance(t) < foot;
            let t0 = if within(0.0) {
                Some(0.0)
            } else {
                feet.first().copied()
            };
            let t1 = if within(1.0) {
                Some(1.0)
            } else {
                feet.last().copied()
            };
            let (Some(t0), Some(t1)) = (t0, t1) else {
                continue;
            };
            ts.extend(&feet);
            ts.extend(crossings(
                &distance,
                self.radius,
                span,
                self.radius.min(bar.half_width),
            ));
            ts.push(nearest(&distance, t0, t1));
            if bar.shape == TabShape::Triangular {
                for k in 1..8 {
                    ts.push(t0 + (t1 - t0) * f64::from(k) / 8.0);
                }
            }
        }
        ts.retain(|t| *t > 1e-9 && *t < 1.0 - 1e-9);
        if ts.is_empty()
            && lift(from.truncate()).is_none_or(|h| h <= from.z)
            && lift(m.to.truncate()).is_none_or(|h| h <= m.to.z)
        {
            return out.push(*m);
        }
        ts.sort_by(f64::total_cmp);
        ts.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
        ts.push(1.0);

        let mut at = from;
        let mut done = 0.0;
        for t in ts {
            let base = point(t);
            // Either side of the breakpoint: a rectangular tab's edge is a step.
            let nudge = if span > 1e-9 { 1e-7 / span } else { 0.0 };
            let before = raised(base, lift(point((t - nudge).max(0.0)).truncate()));
            let after = raised(base, lift(point((t + nudge).min(1.0)).truncate()));
            // A slope either side is no step: the point is where it is.
            let step = t < 1.0 && (after.z - before.z).abs() > 1e-4;
            let before = if step {
                before
            } else {
                raised(base, lift(base.truncate()))
            };
            let before = dvec3(base.x, base.y, before.z);
            let after = if step {
                dvec3(base.x, base.y, after.z)
            } else {
                before
            };
            for q in [before, after] {
                if (q - at).length() < 1e-9 {
                    continue;
                }
                let drop = at.z - q.z;
                let flat = (q.truncate() - at.truncate()).length();
                // Along the move's own shape between breakpoints; straight up or
                // down at a step.
                let kind = match m.kind {
                    MoveKind::Arc(a) if flat > 1e-9 => MoveKind::Arc(Arc {
                        sweep: a.sweep * (t - done),
                        ..a
                    }),
                    _ => MoveKind::Linear,
                };
                if steep(drop, flat, PLUNGE_RATIO) && kind == MoveKind::Linear {
                    out.feed_to(q, MoveRole::Plunge, plunge_feed)?;
                } else {
                    out.push(Move { to: q, kind, ..*m })?;
                }
                at = q;
            }
            done = t;
        }
        Ok(())
    }
}

/// Where along a move `span` long, as fractions of it, `distance` crosses
/// `level`, in order: found among samples no further apart than a fifth of
/// `size`, the least width that can lie between two crossings, and each
/// narrowed to a ten-millionth of a millimetre.
fn crossings(distance: &dyn Fn(f64) -> f64, level: f64, span: f64, size: f64) -> Vec<f64> {
    let step = (0.2 * size).max(1e-3);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = ((span / step).ceil() as usize).clamp(8, 1 << 16);
    #[allow(clippy::cast_precision_loss)]
    let t_at = |i: usize| i as f64 / n as f64;
    let mut out = Vec::new();
    let mut prev = (0.0, distance(0.0) - level);
    for i in 1..=n {
        let t = t_at(i);
        let g = distance(t) - level;
        if (prev.1 < 0.0) != (g < 0.0) {
            let (mut a, mut b) = (prev.0, t);
            let below = prev.1 < 0.0;
            while (b - a) * span > 1e-7 {
                let mid = 0.5 * (a + b);
                if (distance(mid) - level < 0.0) == below {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            out.push(0.5 * (a + b));
        }
        prev = (t, g);
    }
    out
}

/// Where between `t0` and `t1` `distance` is least, as a fraction of the
/// move: found by narrowing on the golden section, the distance along a
/// straight move being convex.
fn nearest(distance: &dyn Fn(f64) -> f64, t0: f64, t1: f64) -> f64 {
    let g = 0.5 * (5.0_f64.sqrt() - 1.0);
    let (mut a, mut b) = (t0, t1);
    for _ in 0..80 {
        let c = b - g * (b - a);
        let d = a + g * (b - a);
        if distance(c) < distance(d) {
            b = d;
        } else {
            a = c;
        }
    }
    0.5 * (a + b)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
