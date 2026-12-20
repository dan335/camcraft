//! What holds a setup's models while it is cut, and what its fixtures stand
//! on ([decision 0123]), read in the stock before its first operation and
//! after each.
//!
//! # A model cut loose
//!
//! The stock is split into pieces, material joined to material through the
//! columns beside it ([`Stock::joined`]). A piece is held where it reaches
//! the edge of its block, as the block stands when the setup starts, beside
//! the part and not under it: that is the stock round the parts, held however
//! the stock is held. A piece a fixture stands over or against is held by it.
//! Every other piece is loose. A piece of the part that was held before an
//! operation and is loose after it was cut loose by that operation, and is
//! said, with the models in it. A piece loose when the setup starts was
//! freed before it and is held by whatever the user holds it with now; it is
//! not said. Crumbs smaller than [`LEAST_LOOSE`] are not counted, and nor is
//! waste with no part in it.
//!
//! # A fixture over stock cut away
//!
//! A fixture's foot is where it stands over the stock as bought, read a
//! cell in from its edge. It rests on the highest stock under it; a column
//! more than [`FOOT_DROP`] lower, or with nothing in it, is air under it,
//! and one whose top piece is thinner than half the stock's thickness as the
//! setup starts is a thin web. Each fixture is said the first time either is
//! found.
//!
//! [decision 0123]: ../../../../docs/decisions/0123-workholding-checks.md

use std::collections::{BTreeMap, BTreeSet};

use camcraft_sim::stock::{PartSurface, Pieces, Stock};
use glam::DVec2;
use rayon::prelude::*;

use super::RunError;
use crate::setup::Prepared;

/// The least a loose piece is counted from, seen from above, in square
/// millimetres: a square two millimetres a side. The grid leaves crumbs of
/// a cell or two at a fine wall, and a crumb is not a part.
pub const LEAST_LOOSE: f64 = 4.0;

/// How much lower than the highest stock under a fixture's foot a column
/// may be and still bear it, in millimetres: more than a clamp's foot gives
/// or the stock gives under it.
pub const FOOT_DROP: f64 = 1.0;

/// What held a setup's models while it was cut, and what its fixtures stood
/// on: only what is wrong.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Workholding {
    /// Each piece of the part an operation cut loose, in the order they were
    /// cut loose.
    pub loose: Vec<Loose>,
    /// Each fixture found standing over air or a thin web, the first time it
    /// was.
    pub feet: Vec<Foot>,
}

/// A piece of the part an operation cut loose.
#[derive(Debug, Clone, PartialEq)]
pub struct Loose {
    /// The operation it was loose after, by its place in the order the
    /// operations were cut, as in [`SetupResult::operations`](super::SetupResult::operations).
    pub after: usize,
    /// The models in it, each by name and which copy, in the setup's order.
    pub models: Vec<LooseModel>,
    /// A point on it, seen from above, at the top of the stock there, in the
    /// setup's frame.
    pub at: [f64; 3],
    /// How much of the stock's top it covers, seen from above, in square
    /// millimetres.
    pub area: f64,
}

/// A model in a loose piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooseModel {
    /// Its name.
    pub name: String,
    /// Which copy of it, from zero, as the setup's copies of it are numbered
    /// ([`crate::setup::Piece::copy`]).
    pub copy: usize,
    /// How many copies of it the setup holds.
    pub copies: usize,
}

/// A fixture standing over stock that does not bear it.
#[derive(Debug, Clone, PartialEq)]
pub struct Foot {
    /// Which fixture, by its place in the setup's order.
    pub fixture: usize,
    /// Its name.
    pub name: String,
    /// When it was found: `None` as the setup starts, else after which
    /// operation, by its place in the order the operations were cut.
    pub after: Option<usize>,
    /// How much of the stock as bought it stands over, read a cell in from
    /// its edge, in square millimetres.
    pub over: f64,
    /// Of that, how much has no stock under it, or none within
    /// [`FOOT_DROP`] of the highest under it, in square millimetres.
    pub air: f64,
    /// Of that, how much has stock under it thinner than half the stock's
    /// thickness, in square millimetres.
    pub web: f64,
    /// The thinnest of that stock, in millimetres, where there is any.
    pub thinnest: Option<f64>,
}

/// A fixture's foot: the columns it stands over the stock in, each with
/// half the thickness of its block as the setup starts.
#[derive(Debug)]
struct FootCells {
    fixture: usize,
    name: String,
    cells: Vec<(u32, u32, f64)>,
}

/// What is read of each keyframe of a setup's stock as it is cut, and what
/// has been found.
#[derive(Debug)]
pub(super) struct Holding<'a> {
    prepared: &'a Prepared,
    nx: u32,
    ny: u32,
    pitch: f64,
    /// The grid's first cell.
    origin: DVec2,
    /// The table: nothing under it counts.
    bottom: f64,
    /// Material no thicker than this joins nothing and holds nothing.
    thin: f64,
    /// Each column, row by row: whether the part is over it.
    part: Vec<bool>,
    /// Whether it is at the edge of a block as it stands when the setup
    /// starts, the part not over it.
    edge: Vec<bool>,
    /// Whether a fixture stands over it or beside it.
    fixed: Vec<bool>,
    feet: Vec<FootCells>,
    /// Whether it held a loose piece at the keyframe last read.
    loose: Vec<bool>,
    found: Workholding,
}

impl<'a> Holding<'a> {
    /// What is read of the setup laid out as `prepared`, its part as the
    /// simulator sees it `part`, from `stock` as it starts, the job's
    /// tolerance `tolerance`: its loose pieces and its fixtures' feet as it
    /// starts read already.
    pub(super) fn new(
        prepared: &'a Prepared,
        part: &PartSurface,
        stock: &Stock,
        tolerance: f64,
    ) -> Result<Self, RunError> {
        let field = stock.top();
        let (nx, ny, pitch, origin) = (field.nx(), field.ny(), field.pitch(), field.origin());
        let cells = nx as usize * ny as usize;
        let bottom = prepared.block_bounds().min.z;
        let thin = tolerance.max(0.0);
        let at = |ix: u32, iy: u32| origin + DVec2::new(f64::from(ix), f64::from(iy)) * pitch;
        let index = |ix: u32, iy: u32| iy as usize * nx as usize + ix as usize;
        let mut part_over = vec![false; cells];
        let mut edge = vec![false; cells];
        for iy in 0..ny {
            for ix in 0..nx {
                let c = index(ix, iy);
                let over = part.top_at(ix, iy).is_some();
                if let Some(slot) = part_over.get_mut(c) {
                    *slot = over;
                }
                if over {
                    continue;
                }
                let p = at(ix, iy);
                let near = prepared.standing.iter().flatten().any(|b| {
                    let (lo, hi) = (b.min.truncate(), b.max.truncate());
                    let half = 0.5 * pitch;
                    let inside = p.cmpge(lo - half).all() && p.cmple(hi + half).all();
                    let reach = 1.5 * pitch;
                    inside
                        && (p.x < lo.x + reach
                            || p.x > hi.x - reach
                            || p.y < lo.y + reach
                            || p.y > hi.y - reach)
                });
                if let Some(slot) = edge.get_mut(c) {
                    *slot = near;
                }
            }
        }
        // Each fixture's footprint, where it stands above the table.
        let far = origin + DVec2::new(f64::from(nx - 1), f64::from(ny - 1)) * pitch;
        let mut fixed = vec![false; cells];
        let mut feet = Vec::new();
        for (k, f) in prepared.fixtures.iter().enumerate() {
            let top = PartSurface::from_mesh(&f.mesh, origin, far, pitch)?;
            let stands = |ix: u32, iy: u32| {
                ix < nx && iy < ny && top.top_at(ix, iy).is_some_and(|z| z > bottom + thin)
            };
            let mut foot = Vec::new();
            for iy in 0..ny {
                for ix in 0..nx {
                    if !stands(ix, iy) {
                        continue;
                    }
                    // Beside it holds as well as under it.
                    for jy in iy.saturating_sub(1)..=(iy + 1).min(ny - 1) {
                        for jx in ix.saturating_sub(1)..=(ix + 1).min(nx - 1) {
                            if let Some(slot) = fixed.get_mut(index(jx, jy)) {
                                *slot = true;
                            }
                        }
                    }
                    // Its foot, a cell in from its edge, over a block.
                    let inner = ix > 0
                        && iy > 0
                        && stands(ix - 1, iy)
                        && stands(ix + 1, iy)
                        && stands(ix, iy - 1)
                        && stands(ix, iy + 1);
                    if !inner {
                        continue;
                    }
                    let p = at(ix, iy);
                    let half = 0.5 * pitch;
                    let block = prepared
                        .stocks
                        .iter()
                        .zip(&prepared.standing)
                        .find(|(b, _)| {
                            p.cmpge(b.min.truncate() + half).all()
                                && p.cmple(b.max.truncate() - half).all()
                        });
                    if let Some((bought, standing)) = block {
                        let b = standing.unwrap_or(*bought);
                        foot.push((ix, iy, 0.5 * (b.max.z - b.min.z)));
                    }
                }
            }
            feet.push(FootCells {
                fixture: k,
                name: f.name.clone(),
                cells: foot,
            });
        }
        let mut holding = Self {
            prepared,
            nx,
            ny,
            pitch,
            origin,
            bottom,
            thin,
            part: part_over,
            edge,
            fixed,
            feet,
            loose: vec![false; cells],
            found: Workholding::default(),
        };
        holding.read(None, stock);
        Ok(holding)
    }

    /// `stock` as operation `op` of the setup left it, read.
    pub(super) fn after(&mut self, op: usize, stock: &Stock) {
        self.read(Some(op), stock);
    }

    /// What was found.
    pub(super) fn done(self) -> Workholding {
        self.found
    }

    /// `stock`, after operation `after` or as the setup starts, read: what
    /// it cut loose, and its fixtures' feet.
    fn read(&mut self, after: Option<usize>, stock: &Stock) {
        let pieces = stock.joined(self.bottom, self.thin);
        let loose = self.loose_pieces(&pieces);
        if let Some(op) = after {
            self.say_loose(op, &pieces, loose);
        }
        self.read_feet(after, stock);
    }

    /// Which of `pieces` are loose, and the columns they are in marked as
    /// loose: each loose piece that was not loose before and is to be said,
    /// with a column of the part in it and the top of the stock there, and
    /// its area.
    fn loose_pieces(&mut self, pieces: &Pieces) -> Vec<(usize, (u32, u32, f64), f64)> {
        /// What is seen of a piece: whether any of its columns holds it,
        /// how many columns it is in, and its first column over the part,
        /// row by row, with the top of its stock there.
        #[derive(Clone, Copy, Default)]
        struct Seen {
            held: bool,
            columns: u64,
            on_part: Option<(usize, f64)>,
        }
        let both = |mut a: Vec<Seen>, b: Vec<Seen>| {
            for (x, y) in a.iter_mut().zip(b) {
                x.held |= y.held;
                x.columns += y.columns;
                x.on_part = match (x.on_part, y.on_part) {
                    (Some(p), Some(q)) => Some(if q.0 < p.0 { q } else { p }),
                    (p, q) => p.or(q),
                };
            }
            a
        };
        let (nx, count) = (self.nx as usize, pieces.count());
        let (edge, fixed, part) = (&self.edge, &self.fixed, &self.part);
        // Rows at once, in as many runs as there are threads or so, each
        // run's pieces added up on its own and the runs then together: the
        // same whatever the runs, as each is an or, a sum or a least.
        let runs = (self.ny as usize / (rayon::current_num_threads() * 2)).max(1);
        let seen = (0..self.ny as usize)
            .into_par_iter()
            .with_min_len(runs)
            .fold(
                || vec![Seen::default(); count],
                |mut acc, iy| {
                    for c in iy * nx..(iy + 1) * nx {
                        let held = edge.get(c).copied().unwrap_or(false)
                            || fixed.get(c).copied().unwrap_or(false);
                        let over = part.get(c).copied().unwrap_or(false);
                        let (of, spans) = pieces.column(c);
                        for (&p, &(_, top)) in of.iter().zip(spans) {
                            let Some(s) = acc.get_mut(p as usize) else {
                                continue;
                            };
                            s.held |= held;
                            s.columns += 1;
                            if over && s.on_part.is_none() {
                                s.on_part = Some((c, f64::from(top)));
                            }
                        }
                    }
                    acc
                },
            )
            .reduce(|| vec![Seen::default(); count], both);
        let at = |c: usize| {
            #[allow(clippy::cast_possible_truncation)]
            ((c % nx) as u32, (c / nx) as u32)
        };
        let cell = self.pitch * self.pitch;
        let said: Vec<(usize, (u32, u32, f64), f64)> = seen
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.held)
            .filter_map(|(p, s)| {
                let (c, top) = s.on_part?;
                #[allow(clippy::cast_precision_loss)]
                let area = s.columns as f64 * cell;
                let before = self.loose.get(c).copied().unwrap_or(false);
                let (ix, iy) = at(c);
                (area >= LEAST_LOOSE && !before).then_some((p, (ix, iy, top), area))
            })
            .collect();
        self.loose
            .par_chunks_mut(nx.max(1))
            .enumerate()
            .for_each(|(iy, row)| {
                for (ix, slot) in row.iter_mut().enumerate() {
                    let (of, _) = pieces.column(iy * nx + ix);
                    *slot = of
                        .iter()
                        .any(|&p| seen.get(p as usize).is_some_and(|s| !s.held));
                }
            });
        said
    }

    /// Each of `loose`, of `pieces`, said as cut loose by operation `op`,
    /// with the models in it: each whose part's triangles stand over it.
    fn say_loose(&mut self, op: usize, pieces: &Pieces, loose: Vec<(usize, (u32, u32, f64), f64)>) {
        if loose.is_empty() {
            return;
        }
        let wanted: BTreeSet<usize> = loose.iter().map(|l| l.0).collect();
        let mut models: BTreeMap<usize, BTreeSet<u32>> = BTreeMap::new();
        let prepared = self.prepared;
        let origin = self.origin;
        for t in 0..prepared.part.len() {
            let Some([a, b, c]) = prepared.part.triangle(t) else {
                continue;
            };
            let mid = (a + b + c).truncate() / 3.0;
            let Some((ix, iy)) = self.column(origin, mid) else {
                continue;
            };
            let Some(face) = u32::try_from(t)
                .ok()
                .and_then(|t| prepared.faces().face_of(t))
            else {
                continue;
            };
            for (p, _) in pieces.at(ix, iy) {
                if wanted.contains(&p) {
                    models.entry(p).or_default().insert(face.piece);
                }
            }
        }
        let copies = |name: &str| prepared.pieces.iter().filter(|p| p.model == name).count();
        for (p, (ix, iy, top), area) in loose {
            let named = models
                .get(&p)
                .into_iter()
                .flatten()
                .filter_map(|&k| prepared.pieces.get(k as usize))
                .map(|piece| LooseModel {
                    name: piece.model.clone(),
                    copy: piece.copy,
                    copies: copies(&piece.model),
                })
                .collect();
            let xy = origin + DVec2::new(f64::from(ix), f64::from(iy)) * self.pitch;
            self.found.loose.push(Loose {
                after: op,
                models: named,
                at: [xy.x, xy.y, top],
                area,
            });
        }
    }

    /// The column `p` is in, seen from above: `None` off the grid.
    fn column(&self, origin: DVec2, p: DVec2) -> Option<(u32, u32)> {
        let cell = |v: f64, o: f64, n: u32| {
            let i = ((v - o) / self.pitch).round();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            (i >= 0.0 && i < f64::from(n)).then_some(i as u32)
        };
        cell(p.x, origin.x, self.nx).zip(cell(p.y, origin.y, self.ny))
    }

    /// Each fixture's foot not said yet read in `stock`, after operation
    /// `after` or as the setup starts, and said where some of it does not
    /// bear on stock.
    fn read_feet(&mut self, after: Option<usize>, stock: &Stock) {
        let cell = self.pitch * self.pitch;
        for foot in &self.feet {
            if foot.cells.is_empty() || self.found.feet.iter().any(|f| f.fixture == foot.fixture) {
                continue;
            }
            // The top piece of each column under it.
            let tops: Vec<(Option<(f64, f64)>, f64)> = foot
                .cells
                .iter()
                .map(|&(ix, iy, half)| {
                    let top = stock
                        .intervals(ix, iy)
                        .map(|(a, b)| (a.max(self.bottom), b))
                        .filter(|(a, b)| b - a > self.thin)
                        .last();
                    (top, half)
                })
                .collect();
            let bears = tops
                .iter()
                .filter_map(|(t, _)| t.map(|(_, b)| b))
                .fold(f64::NEG_INFINITY, f64::max);
            let (mut air, mut web, mut thinnest) = (0_u64, 0_u64, None::<f64>);
            for (top, half) in &tops {
                match top {
                    Some((_, b)) if *b < bears - FOOT_DROP => air += 1,
                    None => air += 1,
                    Some((a, b)) if b - a < *half => {
                        web += 1;
                        thinnest = Some(thinnest.map_or(b - a, |t| t.min(b - a)));
                    }
                    Some(_) => {}
                }
            }
            if air + web == 0 {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let area = |n: u64| n as f64 * cell;
            self.found.feet.push(Foot {
                fixture: foot.fixture,
                name: foot.name.clone(),
                after,
                over: area(foot.cells.len() as u64),
                air: area(air),
                web: area(web),
                thinnest,
            });
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
