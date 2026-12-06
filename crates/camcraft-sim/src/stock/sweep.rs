//! Sweeping a tool through the material: every move lowers the cells its
//! underside passes over.

use camcraft_geom::heightmap::{cell_index, narrow};
use camcraft_geom::mesh::distance_to_segment;
use camcraft_geom::steps::bounded_count;
use glam::{DVec2, DVec3, dvec2};
use rayon::prelude::*;

use super::under::{Beneath, Solid};
use super::{
    CellRect, MoveClass, MoveCut, SimMove, SimReport, Stock, Swept, SweptTool, Unwatched, Watcher,
};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;

/// How far a move may climb and still be level, or wander and still be straight
/// up or down, in millimetres: both are then swept exactly.
const STRAIGHT: f64 = 1.0e-9;

/// How far an arc's chords may stray from it, as a fraction of a cell: an arc is
/// swept as its chords, which cut this much inside it at most.
const ARC_CHORD: f64 = 0.1;

/// Cells a sweep's footprint must span before its rows are cut in parallel.
const PARALLEL_CELLS: u64 = 100_000;

/// Where the row at `y` crosses the points within `r` of the segment `a`-`b`, as
/// `(lowest x, highest x)`. The region is convex, so its crossing is one span:
/// the widest of the span across either end's disc and across the band between.
fn capsule_row(a: DVec2, b: DVec2, r: f64, y: f64) -> Option<(f64, f64)> {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for end in [a, b] {
        let dy = y - end.y;
        if dy.abs() <= r {
            let w = (r * r - dy * dy).max(0.0).sqrt();
            lo = lo.min(end.x - w);
            hi = hi.max(end.x + w);
        }
    }
    let ab = b - a;
    let len = ab.length();
    if len > 0.0 {
        let u = ab / len;
        let n = dvec2(-u.y, u.x);
        // Along the row, x moves the point `coef` per unit across the band and
        // along the segment; each must stay in its range.
        let mut span = (f64::NEG_INFINITY, f64::INFINITY);
        for (coef, at, min, max) in [
            (n.x, (y - a.y) * n.y, -r, r),
            (u.x, (y - a.y) * u.y, 0.0, len),
        ] {
            if coef.abs() > 1.0e-12 {
                let (p, q) = ((min - at) / coef, (max - at) / coef);
                span = (span.0.max(p.min(q)), span.1.min(p.max(q)));
            } else if !(min..=max).contains(&at) {
                span = (f64::INFINITY, f64::NEG_INFINITY);
            }
        }
        if span.0 <= span.1 {
            lo = lo.min(a.x + span.0);
            hi = hi.max(a.x + span.1);
        }
    }
    (lo <= hi).then_some((lo, hi))
}

/// How a straight piece of a move is swept.
enum Shape {
    /// Level, swept exactly.
    Level,
    /// Straight up or down, stamped at its lower end.
    Upright,
    /// Climbing or descending as it goes, sampled.
    Sloping,
}

/// How the straight piece from `from` to `to` is swept.
fn shape(from: DVec3, to: DVec3) -> Shape {
    if (to.z - from.z).abs() <= STRAIGHT {
        Shape::Level
    } else if (to - from).truncate().length() <= STRAIGHT {
        Shape::Upright
    } else {
        Shape::Sloping
    }
}

/// A tool's underside as it cuts: the tool, the height of its tip, the floor
/// no cut goes below, and what lies beneath the tops it cuts.
struct Underside<'t, T, B> {
    tool: &'t T,
    z: f64,
    floor: f64,
    beneath: &'t B,
}

/// Units in the last place a tool's height under a cell, as it is worked
/// out, may come below its height nearer the axis, though the profile only
/// rises: each operation working it out rounds by half a unit of the numbers
/// it is made of, the tool's dimensions and the tip's height, and where one
/// piece of a profile gives way to the next (a bullnose's flat to its corner)
/// the two may disagree by a unit or two. Sixteen is past all of it.
const ROUNDING_UNITS: f64 = 16.0;

/// What lowering a row of cells did: how deep it cut, how far it lowered its
/// cells in all, in millimetres summed over them, and the first and last
/// columns it lowered.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RowCut {
    deepest: f64,
    lowered: f64,
    lo: u32,
    hi: u32,
}

/// Lower the cells `i0..=i1` of row `iy`, `cells` being the whole row, to the
/// underside of a tool whose axis is `distance` from each cell's position, on a
/// grid from `origin` at `pitch`. Returns what it cut, or `None` when it
/// lowered no cell.
///
/// `lowest` is as low as the tool comes anywhere on the row: a cell standing
/// at or under it is left as it is without the tool's height there being
/// worked out, as the tool could not come under it.
///
/// Every sweep lowers cells this way, so a level move and a stamp at a point
/// agree cell for cell. A cell is left where what lies beneath says a cut to
/// its depth leaves the column's top ([`Beneath::cut`]), and what it cut is
/// the material, not any void it cut down through.
fn lower_row<T: SweptTool, B: Beneath>(
    cells: &mut [f32],
    iy: u32,
    (i0, i1): (u32, u32),
    (origin, pitch): (DVec2, f64),
    under: &Underside<'_, T, B>,
    lowest: f64,
    distance: impl Fn(DVec2) -> f64,
) -> Option<RowCut> {
    let mut cut: Option<RowCut> = None;
    for ix in i0..=i1 {
        let Some(slot) = cells.get_mut(ix as usize) else {
            continue;
        };
        let cur = f64::from(*slot);
        if !cur.is_finite() || cur <= lowest {
            continue;
        }
        let p = origin + dvec2(f64::from(ix) * pitch, f64::from(iy) * pitch);
        let Some(h) = under.tool.height_at(distance(p)) else {
            continue;
        };
        let depth = (under.z + h).max(under.floor);
        if depth < cur {
            // Lowered by what the cell now holds, so a move's cells together
            // come to what the material's volume falls by.
            let (top, deepest, lowered) = under.beneath.cut(ix, iy, cur, depth, under.floor);
            *slot = top;
            let c = cut.get_or_insert(RowCut {
                deepest: 0.0,
                lowered: 0.0,
                lo: ix,
                hi: ix,
            });
            c.deepest = c.deepest.max(deepest);
            c.lowered += lowered;
            c.hi = ix;
        }
    }
    cut
}

/// What two cuts of one row did together: the deeper of the two, both
/// lowerings, from the first column either lowered to the last.
fn either_cut(a: Option<RowCut>, b: Option<RowCut>) -> Option<RowCut> {
    match (a, b) {
        (Some(a), Some(b)) => Some(RowCut {
            deepest: a.deepest.max(b.deepest),
            lowered: a.lowered + b.lowered,
            lo: a.lo.min(b.lo),
            hi: a.hi.max(b.hi),
        }),
        (a, b) => a.or(b),
    }
}

/// What a piece of a sweep cut: how deep, how much it took, in cubic
/// millimetres, and which cells it lowered.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Piece {
    pub(super) deepest: f64,
    pub(super) removed: f64,
    pub(super) touched: Option<CellRect>,
}

/// Lower row `iy` of the cells `rect` holds, `cells` being the whole row, to
/// the underside of the tool stamped at `tip`, whose reach squared is
/// `reach2`, on a grid from `origin` at `pitch`: only the columns its circle
/// spans on the row, and one more each side for rounding, as the profile
/// decides. Returns what [`lower_row`] does.
fn disc_row<T: SweptTool, B: Beneath>(
    cells: &mut [f32],
    iy: u32,
    (tip, rect): (DVec3, CellRect),
    reach2: f64,
    (origin, pitch): (DVec2, f64),
    under: &Underside<'_, T, B>,
) -> Option<RowCut> {
    let py = origin.y + f64::from(iy) * pitch;
    let dy = py - tip.y;
    let across = reach2 - dy * dy;
    if across < 0.0 {
        return None;
    }
    let w = across.sqrt();
    let first = (((tip.x - w - origin.x) / pitch).floor() - 1.0).max(f64::from(rect.x0));
    let last = (((tip.x + w - origin.x) / pitch).ceil() + 1.0).min(f64::from(rect.x1));
    if first.is_nan() || last.is_nan() || first > last {
        return None;
    }
    // Within the footprint, so the narrowing is exact.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (first, last) = (first as u32, last as u32);
    // Every cell of the row is at least `dy` from the axis, and a tool's
    // profile only rises away from its axis, as a level move's sweep takes
    // it to, so the tool comes no lower on the row than its height there,
    // but for rounding.
    let rounding = ROUNDING_UNITS * f64::EPSILON * (under.z.abs() + under.tool.max_radius());
    let lowest = under
        .tool
        .height_at(dy.abs())
        .map_or(f64::NEG_INFINITY, |h| {
            (under.z + h).max(under.floor) - rounding
        });
    let axis = tip.truncate();
    lower_row(
        cells,
        iy,
        (first, last),
        (origin, pitch),
        under,
        lowest,
        |p| (p - axis).length(),
    )
}

/// Lower each row of `rect` in `data`, a field `nx` cells across, with `row`,
/// given the row's index and its cells, which says what it cut ([`RowCut`]).
/// Returns what they cut together, a cell being `cell` square millimetres.
/// `work` is about how many cells `row` works out over them all.
///
/// Rows are independent, and each cell is worked out alone, so a sweep with
/// much to work out (a long pass on a sheet, a large tool) is cut in parallel;
/// a small one is not worth handing out. Either way every cell comes out the
/// same, and what they cut is added up in the rows' order.
fn lower_rows(
    data: &mut [f32],
    (nx, cell): (usize, f64),
    rect: CellRect,
    work: u64,
    row: impl Fn(u32, &mut [f32]) -> Option<RowCut> + Sync,
) -> Piece {
    let rows = data
        .get_mut(rect.y0 as usize * nx..(rect.y1 as usize + 1) * nx)
        .unwrap_or_default();
    let cuts: Vec<Option<RowCut>> = if work >= PARALLEL_CELLS {
        rows.par_chunks_mut(nx)
            .enumerate()
            .map(|(i, cells)| row(rect.y0 + u32::try_from(i).unwrap_or(0), cells))
            .collect()
    } else {
        rows.chunks_mut(nx)
            .zip(rect.y0..=rect.y1)
            .map(|(cells, iy)| row(iy, cells))
            .collect()
    };
    let mut piece = Piece::default();
    let mut lowered = 0.0;
    for (iy, cut) in (rect.y0..).zip(cuts) {
        if let Some(c) = cut {
            piece.deepest = piece.deepest.max(c.deepest);
            lowered += c.lowered;
            let r = CellRect {
                x0: c.lo,
                y0: iy,
                x1: c.hi,
                y1: iy,
            };
            piece.touched = CellRect::join(piece.touched, Some(r));
        }
    }
    piece.removed = lowered * cell;
    piece
}

impl Stock {
    /// Sweep a path through the block, removing material.
    ///
    /// Level moves, and moves straight up or down, are swept exactly. A move that
    /// climbs or descends as it goes is sampled at no more than half a cell, so
    /// consecutive stamps overlap heavily; its residual error is bounded by how
    /// much `z + h(d)` can change over half a cell, which is well under a cell for
    /// any real cutter.
    pub fn apply<T: SweptTool>(&mut self, moves: &[SimMove], tool: &T) -> SimReport {
        self.apply_watched(moves, tool, &mut Unwatched)
    }

    /// As [`Stock::apply`], telling `watch` each move as
    /// [`Stock::sweep_watched`] does.
    pub fn apply_watched<T: SweptTool>(
        &mut self,
        moves: &[SimMove],
        tool: &T,
        watch: &mut dyn Watcher,
    ) -> SimReport {
        let volume = self.volume();
        let swept = self.sweep_watched(moves, tool, watch);
        SimReport {
            removed_mm3: (volume - self.volume()).max(0.0),
            rapid_contacts: swept.rapid_contacts,
            deepest_rapid_contact_mm: swept.deepest_rapid_contact_mm,
        }
    }

    /// Sweep a path through the block exactly as [`Stock::apply`] does, without
    /// measuring the volume removed, and say which cells it lowered.
    ///
    /// For whatever sweeps a few moves at a time, as playback does and as a run
    /// does while it links each operation over the material: two passes over the
    /// whole grid for the volume would cost more than the sweep.
    pub fn sweep<T: SweptTool>(&mut self, moves: &[SimMove], tool: &T) -> Swept {
        self.sweep_watched(moves, tool, &mut Unwatched)
    }

    /// As [`Stock::sweep`], telling `watch` each move after the first, by its
    /// place among `moves`: the material as it stands before the move cuts,
    /// and how deep the move cut. The material is cut exactly as by
    /// [`Stock::sweep`]; `watch` only looks.
    pub fn sweep_watched<T: SweptTool>(
        &mut self,
        moves: &[SimMove],
        tool: &T,
        watch: &mut dyn Watcher,
    ) -> Swept {
        // What lies beneath is chosen once, here: with nothing beneath, every
        // cell is cut by the loop as it always was.
        match self.under.clone() {
            None => self.sweep_beneath(moves, tool, watch, &Solid),
            Some(under) => self.sweep_beneath(moves, tool, watch, &*under),
        }
    }

    /// As [`Stock::sweep_watched`], what lies beneath the tops being
    /// `beneath`.
    fn sweep_beneath<T: SweptTool, B: Beneath>(
        &mut self,
        moves: &[SimMove],
        tool: &T,
        watch: &mut dyn Watcher,
        beneath: &B,
    ) -> Swept {
        let mut report = Swept::default();
        let pitch = self.field.pitch();
        let step = (pitch * 0.5).max(1.0e-6);

        let mut at: Option<DVec3> = None;
        let mut first = true;
        for (i, m) in moves.iter().enumerate() {
            let from = match at {
                Some(p) => p,
                None => {
                    at = Some(m.to);
                    continue;
                }
            };
            watch.before(self, i);
            // An arc is swept as chords within a tenth of a cell of it; a
            // straight move is its one chord.
            let chords;
            let ends: &[DVec3] = match m.arc {
                None => std::slice::from_ref(&m.to),
                Some(arc) => {
                    chords = self.chords(arc, from, m.to);
                    &chords
                }
            };
            let mut cut = MoveCut::default();
            let mut a = from;
            for &b in ends {
                let piece = self.stamp_segment((a, b), tool, beneath, step, first);
                cut.deepest = cut.deepest.max(piece.deepest);
                cut.removed += piece.removed;
                report.touched = CellRect::join(report.touched, piece.touched);
                first = false;
                a = b;
            }
            watch.cut(i, cut);
            let worst = cut.deepest;
            if m.class == MoveClass::Rapid && worst > pitch * 0.01 {
                report.rapid_contacts += 1;
                report.deepest_rapid_contact_mm = report.deepest_rapid_contact_mm.max(worst);
            }
            at = Some(m.to);
        }
        report
    }

    /// The ends of the chords an arc from `from` to `to` is swept as, within
    /// a tenth of a cell of it.
    fn chords(&self, arc: camcraft_geom::arc::Arc, from: DVec3, to: DVec3) -> Vec<DVec3> {
        arc.chords(from, to, self.field.pitch() * ARC_CHORD)
    }

    /// The straight pieces move `m`, from `from`, is swept as: an arc's
    /// chords, a straight move its one piece. For what asks, piece by piece,
    /// whether a sweep lowers a cell ([`Stock::lowers`]).
    pub fn pieces(&self, from: DVec3, m: &SimMove) -> Vec<(DVec3, DVec3)> {
        let ends = match m.arc {
            None => vec![m.to],
            Some(arc) => self.chords(arc, from, m.to),
        };
        let mut a = from;
        ends.into_iter()
            .map(|b| (std::mem::replace(&mut a, b), b))
            .collect()
    }

    /// Whether sweeping the straight piece from `from` to `to` with `tool`
    /// lowers the cell centred at `cell` where it stands at `height`, as the
    /// cell holds it: decided as the sweep decides it, the tool's underside
    /// at the cell's distance from its axis, no lower than the floor, under
    /// the cell's height, at the places the sweep stamps it (along a level
    /// piece, everywhere; up or down, at its lower end; climbing or
    /// descending, at its samples). It lowers nothing.
    pub fn lowers<T: SweptTool>(
        &self,
        (from, to): (DVec3, DVec3),
        tool: &T,
        cell: DVec2,
        height: f64,
    ) -> bool {
        let floor = self.floor;
        // As the cell would hold it: what the sweep writes only to the
        // same `f32` leaves the cell as it was.
        let under = |z: f64, d: f64| {
            tool.height_at(d)
                .is_some_and(|h| f64::from(narrow((z + h).max(floor))) < height)
        };
        match shape(from, to) {
            Shape::Level => under(
                from.z.min(to.z),
                distance_to_segment(cell, from.truncate(), to.truncate()),
            ),
            Shape::Upright => {
                let low = if from.z < to.z { from } else { to };
                under(low.z, (cell - low.truncate()).length())
            }
            Shape::Sloping => {
                let r = tool.max_radius();
                let step = (self.field.pitch() * 0.5).max(1.0e-6);
                let steps = bounded_count(((to - from).length() / step).ceil());
                // Only the samples whose axis comes within the tool's reach
                // of the cell, and one more each side for rounding: where the
                // line across, `from + s·(to − from)`, is within `r` of it.
                let (a, d) = (from.truncate() - cell, (to - from).truncate());
                let (qa, qb, qc) = (d.dot(d), 2.0 * a.dot(d), a.dot(a) - r * r);
                let disc = qb * qb - 4.0 * qa * qc;
                if qa <= 0.0 || disc < 0.0 {
                    return false;
                }
                let root = disc.sqrt();
                let n = f64::from(steps);
                let lo = (((-qb - root) / (2.0 * qa)) * n).floor() - 1.0;
                let hi = (((-qb + root) / (2.0 * qa)) * n).ceil() + 1.0;
                let (lo, hi) = (lo.max(0.0), hi.min(n));
                if lo > hi {
                    return false;
                }
                // Within `0..=steps`, so the narrowing is exact.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let (lo, hi) = (lo as u32, hi as u32);
                (lo..=hi).any(|k| {
                    let tip = from + (to - from) * (f64::from(k) / n);
                    under(tip.z, (cell - tip.truncate()).length())
                })
            }
        }
    }

    /// Sweep one straight piece of a move, from `from` to `to`.
    fn stamp_segment<T: SweptTool, B: Beneath>(
        &mut self,
        (from, to): (DVec3, DVec3),
        tool: &T,
        beneath: &B,
        step: f64,
        first: bool,
    ) -> Piece {
        match shape(from, to) {
            // Level: exact, however long the move.
            Shape::Level => self.stamp_level(from, to, tool, beneath),
            // Straight up or down: the tool is lowest at one end, and that end
            // cuts everything the rest of the move could.
            Shape::Upright => self.stamp(if from.z < to.z { from } else { to }, tool, beneath),
            Shape::Sloping => self.stamp_along((from, to), tool, beneath, step, first),
        }
    }

    /// Sweep a move that climbs or descends as it goes, sampled at no more than
    /// `step` along it.
    ///
    /// Each sample is the tool stamped as [`Stock::stamp`] stamps it, and each
    /// cell is lowered by the samples in their order along the move, so the
    /// material and what is said of the cut are what stamping them one after
    /// another makes. The cells are taken a row at a time, every sample over a
    /// row before the next row, rather than a sample at a time: samples half a
    /// cell apart overlap almost wholly, and a row stays at hand while the
    /// hundreds of them that cross it pass, where a sample at a time went over
    /// the whole disc again for each.
    pub(super) fn stamp_along<T: SweptTool, B: Beneath>(
        &mut self,
        (from, to): (DVec3, DVec3),
        tool: &T,
        beneath: &B,
        step: f64,
        first: bool,
    ) -> Piece {
        let r = tool.max_radius();
        if !r.is_finite() || r <= 0.0 {
            return Piece::default();
        }
        let span = (to - from).length();
        // Bounded, so a pathological coordinate cannot turn one move into an
        // unbounded loop.
        let steps = bounded_count((span / step).ceil());
        // The start was stamped as the end of the move before, unless this is the
        // first move swept; stamping lowers to a minimum, so doing it again would
        // change nothing, and leaving it out changes nothing either. Each sample
        // with the cells it could reach; one at no point reaches none.
        let samples: Vec<(DVec3, CellRect)> = (u32::from(!first)..=steps)
            .filter_map(|k| {
                let t = f64::from(k) / f64::from(steps);
                let tip = from + (to - from) * t;
                Some((tip, self.footprint(tip, r)?))
            })
            .collect();
        let Some(rect) = samples.iter().map(|&(_, f)| f).reduce(CellRect::union) else {
            return Piece::default();
        };
        let work = samples
            .iter()
            .map(|(_, f)| u64::from(f.width()) * u64::from(f.height()))
            .sum();
        let grid = (self.field.origin(), self.field.pitch());
        let nx = self.field.nx() as usize;
        let floor = self.floor;
        // As `stamp` reaches.
        let reach2 = r * r * (1.0 + 1.0e-9);
        // One row: every sample whose footprint holds it, in order.
        let row = |iy: u32, cells: &mut [f32]| -> Option<RowCut> {
            samples
                .iter()
                .filter(|(_, f)| (f.y0..=f.y1).contains(&iy))
                .fold(None, |cut, &(tip, f)| {
                    let under = Underside {
                        tool,
                        z: tip.z,
                        floor,
                        beneath,
                    };
                    either_cut(cut, disc_row(cells, iy, (tip, f), reach2, grid, &under))
                })
        };
        let cell = grid.1 * grid.1;
        lower_rows(self.field.data_mut(), (nx, cell), rect, work, row)
    }

    /// Sweep a level move exactly: every cell within the tool's reach of the
    /// move's line is lowered to the tool's underside at its distance from the
    /// line, since a tool's profile only rises away from its axis.
    fn stamp_level<T: SweptTool, B: Beneath>(
        &mut self,
        from: DVec3,
        to: DVec3,
        tool: &T,
        beneath: &B,
    ) -> Piece {
        let r = tool.max_radius();
        let Some(rect) = CellRect::join(self.footprint(from, r), self.footprint(to, r)) else {
            return Piece::default();
        };
        let (a, b) = (from.truncate(), to.truncate());
        let under = Underside {
            tool,
            z: from.z.min(to.z),
            floor: self.floor,
            beneath,
        };
        let pitch = self.field.pitch();
        let origin = self.field.origin();
        let nx = self.field.nx() as usize;
        // One row: what it cut.
        let row = |iy: u32, cells: &mut [f32]| -> Option<RowCut> {
            let y = origin.y + f64::from(iy) * pitch;
            let (lo, hi) = capsule_row(a, b, r, y)?;
            // A cell either side of the span, so rounding cannot drop the rim; the
            // distance test below decides.
            let first = ((lo - origin.x) / pitch).floor() - 1.0;
            let last = ((hi - origin.x) / pitch).ceil() + 1.0;
            let (x0, x1) = (f64::from(rect.x0), f64::from(rect.x1));
            if !first.is_finite() || !last.is_finite() || last < x0 || first > x1 {
                return None;
            }
            // Clamped into the rectangle, so the narrowing is exact.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (i0, i1) = (first.max(x0) as u32, last.min(x1) as u32);
            // A level move is one pass over each cell: nothing to leave out.
            let lowest = f64::NEG_INFINITY;
            lower_row(cells, iy, (i0, i1), (origin, pitch), &under, lowest, |p| {
                distance_to_segment(p, a, b)
            })
        };
        let work = u64::from(rect.width()) * u64::from(rect.height());
        lower_rows(self.field.data_mut(), (nx, pitch * pitch), rect, work, row)
    }

    /// Whether sweeping `tool` along the level piece from `from` to `to`, at
    /// the lower of their heights, would lower any cell of the stock as it
    /// stands: each cell within its reach asked as [`Stock::lowers`] asks
    /// one along a level piece. It lowers nothing.
    pub fn lowers_any<T: SweptTool>(&self, (from, to): (DVec3, DVec3), tool: &T) -> bool {
        let r = tool.max_radius();
        let z = from.z.min(to.z);
        let (Some(a), Some(b)) = (self.footprint(from, r), self.footprint(to, r)) else {
            return false;
        };
        let rect = a.union(b);
        let floor = self.floor;
        let (a2, b2) = (from.truncate(), to.truncate());
        let nx = self.field.nx() as usize;
        let data = self.field.data();
        for iy in rect.y0..=rect.y1 {
            for ix in rect.x0..=rect.x1 {
                let Some(&h) = data.get(iy as usize * nx + ix as usize) else {
                    continue;
                };
                // A cell with nothing set (NaN) compares false: no material.
                let Some(cell) = self.field.position(ix, iy) else {
                    continue;
                };
                let d = distance_to_segment(cell, a2, b2);
                if tool
                    .height_at(d)
                    .is_some_and(|t| f64::from(narrow((z + t).max(floor))) < f64::from(h))
                {
                    return true;
                }
            }
        }
        false
    }

    /// The cells a tool of `radius` at `tip` could reach, clamped to the grid,
    /// inclusive: the rim's own cell is in it.
    pub fn footprint(&self, tip: DVec3, radius: f64) -> Option<CellRect> {
        if !tip.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return None;
        }
        let pitch = self.field.pitch();
        let origin = self.field.origin();
        let (nx, ny) = (self.field.nx(), self.field.ny());
        Some(CellRect {
            x0: cell_index(((tip.x - radius - origin.x) / pitch).floor(), nx),
            x1: cell_index(((tip.x + radius - origin.x) / pitch).ceil(), nx),
            y0: cell_index(((tip.y - radius - origin.y) / pitch).floor(), ny),
            y1: cell_index(((tip.y + radius - origin.y) / pitch).ceil(), ny),
        })
    }

    /// Lower the field to the underside of a tool at `tip`, returning what it
    /// cut.
    pub(super) fn stamp<T: SweptTool, B: Beneath>(
        &mut self,
        tip: DVec3,
        tool: &T,
        beneath: &B,
    ) -> Piece {
        let r = tool.max_radius();
        if !tip.is_finite() || !r.is_finite() || r <= 0.0 {
            return Piece::default();
        }
        // The footprint's bounds are inclusive. An exclusive upper bound leaves
        // the cell exactly at the cutter's rim unstamped, which under-removes
        // material -- and under-removal is the dangerous direction, because it can
        // hide a gouge.
        let Some(rect) = self.footprint(tip, r) else {
            return Piece::default();
        };

        let under = Underside {
            tool,
            z: tip.z,
            floor: self.floor,
            beneath,
        };
        let grid = (self.field.origin(), self.field.pitch());
        let nx = self.field.nx() as usize;
        // A hair over the radius squared: a cell this rejects, the tool's own
        // profile would have too.
        let reach2 = r * r * (1.0 + 1.0e-9);
        let work = u64::from(rect.width()) * u64::from(rect.height());
        let cell = grid.1 * grid.1;
        lower_rows(
            self.field.data_mut(),
            (nx, cell),
            rect,
            work,
            |iy, cells| disc_row(cells, iy, (tip, rect), reach2, grid, &under),
        )
    }
}
