//! Sweeping a tool through the material: every move lowers the cells its
//! underside passes over.

use camcraft_geom::heightmap::{cell_index, narrow};
use camcraft_geom::mesh::distance_to_segment;
use camcraft_geom::steps::bounded_count;
use glam::{DVec2, DVec3, dvec2};
use rayon::prelude::*;

pub(super) use self::making::MOST_WAITING;
use self::making::Making;
use super::under::{Beneath, Solid};
use super::{
    CellRect, Collision, Guard, SimMove, SimReport, Stock, Swept, SweptTool, Unwatched, Watcher,
};

mod making;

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

/// The places a move that climbs or descends as it goes, from `from` to `to`, is
/// sampled at, no more than `step` apart; its start only where `first`.
fn along((from, to): (DVec3, DVec3), step: f64, first: bool) -> impl Iterator<Item = DVec3> {
    // Bounded, so a pathological coordinate cannot turn one move into an
    // unbounded loop.
    let steps = bounded_count(((to - from).length() / step).ceil());
    (u32::from(!first)..=steps).map(move |k| from + (to - from) * (f64::from(k) / f64::from(steps)))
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

/// What a sweep cuts with: the tool, what lies beneath the tops it cuts, and
/// the grid it cuts them on.
struct On<'t, T, B> {
    tool: &'t T,
    beneath: &'t B,
    origin: DVec2,
    pitch: f64,
    floor: f64,
}

/// A straight piece of a move ready to cut the stock, a row at a time.
struct Laid {
    /// The cells it could reach.
    rect: CellRect,
    /// About how many cells it works out over them all.
    work: u64,
    how: How,
}

/// How a piece cuts.
enum How {
    /// Level at `z` from `a` to `b`: every cell within the tool's reach of the
    /// line is lowered to the tool's underside at its distance from it, since a
    /// tool's profile only rises away from its axis.
    Level { a: DVec2, b: DVec2, z: f64 },
    /// The tool stamped at each of these tips in order, each with the cells it
    /// could reach.
    Stamps(Vec<(DVec3, CellRect)>),
}

impl Laid {
    /// How much there is to hold of it until its cuts are told: its rows and its
    /// stamps.
    fn rows(&self) -> usize {
        self.rect.height() as usize
            + match &self.how {
                How::Level { .. } => 0,
                How::Stamps(tips) => tips.len(),
            }
    }

    /// Lower row `iy`, `cells` being the whole of it. Returns what
    /// [`lower_row`] does.
    fn lower_row<T: SweptTool, B: Beneath>(
        &self,
        iy: u32,
        cells: &mut [f32],
        on: &On<'_, T, B>,
    ) -> Option<RowCut> {
        let under = |z: f64| Underside {
            tool: on.tool,
            z,
            floor: on.floor,
            beneath: on.beneath,
        };
        let (origin, pitch) = (on.origin, on.pitch);
        let r = on.tool.max_radius();
        match &self.how {
            How::Level { a, b, z } => {
                let (a, b) = (*a, *b);
                let y = origin.y + f64::from(iy) * pitch;
                let (lo, hi) = capsule_row(a, b, r, y)?;
                // A cell either side of the span, so rounding cannot drop the
                // rim; the distance test below decides.
                let first = ((lo - origin.x) / pitch).floor() - 1.0;
                let last = ((hi - origin.x) / pitch).ceil() + 1.0;
                let (x0, x1) = (f64::from(self.rect.x0), f64::from(self.rect.x1));
                if !first.is_finite() || !last.is_finite() || last < x0 || first > x1 {
                    return None;
                }
                // Clamped into the rectangle, so the narrowing is exact.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let (i0, i1) = (first.max(x0) as u32, last.min(x1) as u32);
                // A level move is one pass over each cell: nothing to leave out.
                let lowest = f64::NEG_INFINITY;
                let grid = (origin, pitch);
                lower_row(cells, iy, (i0, i1), grid, &under(*z), lowest, |p| {
                    distance_to_segment(p, a, b)
                })
            }
            How::Stamps(tips) => {
                // A hair over the radius squared: a cell this rejects, the
                // tool's own profile would have too.
                let reach2 = r * r * (1.0 + 1.0e-9);
                tips.iter()
                    .filter(|(_, f)| (f.y0..=f.y1).contains(&iy))
                    .fold(None, |cut, &(tip, f)| {
                        let under = under(tip.z);
                        let one = disc_row(cells, iy, (tip, f), reach2, (origin, pitch), &under);
                        either_cut(cut, one)
                    })
            }
        }
    }
}

/// Lower each row of `piece` in `data`, a field `nx` cells across, a cell being
/// `cell` square millimetres. Returns what they cut together.
///
/// Rows are independent, and each cell is worked out alone, so a piece with
/// much to work out (a long pass on a sheet, a large tool) is cut in parallel;
/// a small one is not worth handing out. Either way every cell comes out the
/// same, and what they cut is added up in the rows' order.
fn lower_rows<T: SweptTool, B: Beneath>(
    data: &mut [f32],
    (nx, cell): (usize, f64),
    piece: &Laid,
    on: &On<'_, T, B>,
) -> Piece {
    let rect = piece.rect;
    let rows = data
        .get_mut(rect.y0 as usize * nx..(rect.y1 as usize + 1) * nx)
        .unwrap_or_default();
    if piece.work >= PARALLEL_CELLS {
        let cuts: Vec<Option<RowCut>> = rows
            .par_chunks_mut(nx)
            .enumerate()
            .map(|(i, cells)| piece.lower_row(rect.y0 + u32::try_from(i).unwrap_or(0), cells, on))
            .collect();
        gathered(
            (rect.y0..).zip(cuts).filter_map(|(iy, c)| Some((iy, c?))),
            cell,
        )
    } else {
        gathered(
            rows.chunks_mut(nx)
                .zip(rect.y0..=rect.y1)
                .filter_map(|(cells, iy)| Some((iy, piece.lower_row(iy, cells, on)?))),
            cell,
        )
    }
}

/// What the rows of a piece cut together, `cuts` being each row that cut
/// anything, in order, and a cell `cell` square millimetres.
fn gathered(cuts: impl Iterator<Item = (u32, RowCut)>, cell: f64) -> Piece {
    let mut piece = Piece::default();
    let mut lowered = 0.0;
    for (iy, c) in cuts {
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
        self.sweep_looking(moves, tool, None::<&mut Guard<'_, T>>, watch, MOST_WAITING)
            .0
    }

    /// As [`Stock::sweep_watched`], `guard`'s body, where there is one, riding
    /// with the tool: every move where stock stood within its reach told. No more
    /// than `most` waits to cut together ([`MOST_WAITING`]).
    pub(super) fn sweep_looking<T: SweptTool, G: SweptTool>(
        &mut self,
        moves: &[SimMove],
        tool: &T,
        guard: Option<&mut Guard<'_, G>>,
        watch: &mut dyn Watcher,
        most: usize,
    ) -> (Swept, Vec<Collision>) {
        // What lies beneath is chosen once, here: with nothing beneath, every
        // cell is cut by the loop as it always was.
        match self.under.clone() {
            None => self.sweep_beneath(moves, (tool, &Solid), guard, watch, most),
            Some(under) => self.sweep_beneath(moves, (tool, &*under), guard, watch, most),
        }
    }

    /// As [`Stock::sweep_looking`], what lies beneath the tops being
    /// `beneath`.
    fn sweep_beneath<T: SweptTool, B: Beneath, G: SweptTool>(
        &mut self,
        moves: &[SimMove],
        (tool, beneath): (&T, &B),
        guard: Option<&mut Guard<'_, G>>,
        watch: &mut dyn Watcher,
        most: usize,
    ) -> (Swept, Vec<Collision>) {
        let mut met = Vec::new();
        let mut making = Making::new(self, (tool, beneath), guard, watch, most);
        let mut from: Option<DVec3> = None;
        for (i, m) in moves.iter().enumerate() {
            let Some(at) = from.replace(m.to) else {
                continue;
            };
            making.show(i);
            if let Some((depth, distance)) = making.met(at, m) {
                met.push(Collision {
                    at: i,
                    depth,
                    distance,
                });
            }
            making.add(i, at, m);
        }
        (making.finish(), met)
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

    /// What `tool` cuts this stock with, `beneath` lying under its tops.
    fn on<'t, T, B>(&self, tool: &'t T, beneath: &'t B) -> On<'t, T, B> {
        On {
            tool,
            beneath,
            origin: self.field.origin(),
            pitch: self.field.pitch(),
            floor: self.floor,
        }
    }

    /// One straight piece of a move, from `from` to `to`, laid on the grid ready
    /// to cut with a tool of radius `r`: `None` where it reaches no cell. A
    /// sloping one's start is stamped only where `first`: it was stamped as the
    /// end of the piece before, and stamping lowers to a minimum, so doing it
    /// again would change nothing.
    fn piece(&self, (from, to): (DVec3, DVec3), r: f64, first: bool) -> Option<Laid> {
        match shape(from, to) {
            // Level: exact, however long the move.
            Shape::Level => {
                let rect = CellRect::join(self.footprint(from, r), self.footprint(to, r))?;
                Some(Laid {
                    rect,
                    work: rect.cells(),
                    how: How::Level {
                        a: from.truncate(),
                        b: to.truncate(),
                        z: from.z.min(to.z),
                    },
                })
            }
            // Straight up or down: the tool is lowest at one end, and that end
            // cuts everything the rest of the move could.
            Shape::Upright => self.stamps([if from.z < to.z { from } else { to }], r),
            Shape::Sloping => {
                let step = (self.field.pitch() * 0.5).max(1.0e-6);
                self.stamps(along((from, to), step, first), r)
            }
        }
    }

    /// The tool, its radius `r`, stamped at each of `tips` in their order,
    /// laid on the grid: `None` where none reaches a cell.
    ///
    /// Each cell is lowered by the stamps in their order, so the stock and
    /// what is said of the cut are what stamping them one after another makes.
    /// The cells are taken a row at a time, every stamp over a row before the
    /// next row, rather than a stamp at a time: samples of a move half a cell
    /// apart overlap almost wholly, and a row stays at hand while the hundreds
    /// of them that cross it pass, where a sample at a time went over the whole
    /// disc again for each.
    ///
    /// The footprints' bounds are inclusive. An exclusive upper bound leaves the
    /// cell exactly at the cutter's rim unstamped, which under-removes stock
    /// -- and under-removal is the dangerous direction, because it can hide a
    /// gouge.
    fn stamps(&self, tips: impl IntoIterator<Item = DVec3>, r: f64) -> Option<Laid> {
        let tips: Vec<(DVec3, CellRect)> = tips
            .into_iter()
            .filter_map(|tip| Some((tip, self.footprint(tip, r)?)))
            .collect();
        Some(Laid {
            rect: tips.iter().map(|&(_, f)| f).reduce(CellRect::union)?,
            work: tips.iter().map(|(_, f)| f.cells()).sum(),
            how: How::Stamps(tips),
        })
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
}

/// Pieces cut on their own, for the tests.
#[cfg(test)]
impl Stock {
    /// Cut by `laid` alone.
    fn lower<T: SweptTool, B: Beneath>(
        &mut self,
        laid: Option<Laid>,
        tool: &T,
        beneath: &B,
    ) -> Piece {
        let on = self.on(tool, beneath);
        let nx = self.field.nx() as usize;
        laid.map_or_else(Piece::default, |laid| {
            lower_rows(self.field.data_mut(), (nx, on.pitch * on.pitch), &laid, &on)
        })
    }

    /// Cut by a sloping piece sampled `step` apart, its start only where `first`.
    pub(super) fn stamp_along<T: SweptTool, B: Beneath>(
        &mut self,
        ends: (DVec3, DVec3),
        tool: &T,
        beneath: &B,
        step: f64,
        first: bool,
    ) -> Piece {
        let laid = self.stamps(along(ends, step, first), tool.max_radius());
        self.lower(laid, tool, beneath)
    }

    /// Cut by a level piece.
    fn stamp_level<T: SweptTool, B: Beneath>(
        &mut self,
        from: DVec3,
        to: DVec3,
        tool: &T,
        beneath: &B,
    ) -> Piece {
        let laid = self.piece((from, to), tool.max_radius(), true);
        self.lower(laid, tool, beneath)
    }

    /// Cut by the tool standing at `tip`.
    pub(super) fn stamp<T: SweptTool, B: Beneath>(
        &mut self,
        tip: DVec3,
        tool: &T,
        beneath: &B,
    ) -> Piece {
        let laid = self.stamps([tip], tool.max_radius());
        self.lower(laid, tool, beneath)
    }
}
