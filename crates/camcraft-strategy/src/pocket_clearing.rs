//! Pocket clearing: clearing material in horizontal slices, by offsets.
//!
//! At a level `z` the tool may be wherever the cutter would not overlap the part:
//! the complement of [`LevelReach::forbidden_all`], which comes straight from the
//! model's triangles. What is left, within the operation's extent, is where the
//! tool can go.
//!
//! Two distinct regions, and conflating them is the classic roughing bug:
//!
//! - **Reachable**: where the tool *may* be.
//! - **Worth cutting**: stock still stands above `z`. Where there is anything *to*
//!   remove. Where something lies beneath the stock's tops, as in a setup that
//!   starts from what another left, only stock standing between `z` and the
//!   level above it, which that level leaves for this one ([decision 0079]).
//!
//! Cutting the first without the second produces air passes over finished floors.
//! Cutting the second without the first drives the cutter into the part.
//!
//! # Paths from the model, material from the stock
//!
//! Grids are only for stock. Every ring is an offset of the reachable region, so
//! every point of the path comes from the model's geometry. The stock is a
//! height field, and its outline is a staircase; it only decides *whether* a
//! stretch of a ring cuts anything, by clipping away the stretches that would cut
//! only air. It never shapes a ring.
//!
//! # From the middle out, the ring on the walls last
//!
//! Each piece of the reachable region is cleared by rings a stepover apart in
//! from its edges. What is further in than each stepover falls
//! into regions of its own as it narrows, and they nest: each is cut from its
//! middle out, the regions inside it before its own rings, and of those left the
//! nearest next. So the tool finishes one arm of a piece before moving to the
//! next, never goes back to a ring it has left, and the last ring of each region
//! runs along its walls, a light cut that leaves exactly the stock to leave. Its
//! rings stay closed wherever material allows, so it links along them without
//! lifting. The first ring of a region into full material is a slot, which a
//! ramp goes down into; holding the load constant everywhere is adaptive
//! clearing's ([`crate::adaptive`]).
//!
//! A piece with nothing kept beside it, a level above the part, is cleared the
//! other way, in from the sweep's edge, where the tool starts in air.
//!
//! # Direction
//!
//! Climb by default. With a clockwise spindle a climb cut has the material it is
//! cutting on the tool's right: outward, toward the edges, cutting from the
//! middle out, and inward cutting in from the edges. A spindle turning the other
//! way, or conventional cutting, puts it on the left.
//!
//! # Flat areas
//!
//! A flat face of the part between two levels would be left a terrace as deep
//! as a stepdown. With flat area detection a level is added on each one, cut
//! after the level below it over what that left.
//!
//! [decision 0079]: ../../../docs/decisions/0079-material-beneath-the-top.md

use camcraft_geom::contour::{Contour, Region, contour_above, polyline_length};
use camcraft_geom::heightmap::HeightMap;
use camcraft_job::tool_shape::{Cutter, ToolProfile};
use camcraft_sim::stock::Stock;
use camcraft_toolpath::control::{Watch, share};
use camcraft_toolpath::path::rate::RatedPath;
use camcraft_toolpath::path::toolpath::{Facts, Hand, Lay};
use camcraft_toolpath::reach::LevelReach;
use glam::DVec2;
use rayon::prelude::*;

use crate::emit::{Emit, Run};
use crate::levels::{MATERIAL_THICKNESS, SAME_LEVEL, slabs};
use crate::nesting::{Cuts, Nested, distance, take_nearest};
use crate::{StrategyError, check, check_levels};

/// Offsets bounded: a piece cannot need more rings than its extent divided by the
/// step, and each loop also stops as soon as the rings cover the piece.
const MAX_RINGS: u32 = 10_000;

/// How to clear the material.
#[derive(Debug, Clone, PartialEq)]
pub struct ClearingParams {
    /// Depth of each slice, in millimetres.
    pub stepdown: f64,
    /// Distance between neighbouring offsets, in millimetres.
    pub stepover: f64,
    /// Highest level to cut at. Usually the top of the stock.
    pub top: f64,
    /// Lowest level to cut at. Usually the bottom of the part.
    pub bottom: f64,
    /// Passes shorter than this are dropped rather than emitted.
    ///
    /// A pass a few tool diameters long costs a retract, a traverse and a plunge to
    /// remove a sliver of material. Below some length that is not worth the entry.
    pub min_ring_length: f64,
    /// Whether the material being cut is on the tool's right: climbing with a
    /// clockwise spindle.
    pub kept_on_right: bool,
    /// Extra levels, each on a flat face of the part, raised by the stock to
    /// leave down: cut after the level below each, over what it left.
    pub flats: Vec<f64>,
    /// The stock's blocks, seen from above, least and greatest corner: the
    /// outermost columns of the grid it is held on may stand up to a cell past
    /// their sides. With none given, the stock is taken to reach as far as
    /// those columns do.
    pub blocks: Vec<(DVec2, DVec2)>,
    /// What it tells how far it has got, and asks whether to stop.
    pub watch: Watch,
}

impl Default for ClearingParams {
    fn default() -> Self {
        Self {
            stepdown: 2.0,
            stepover: 4.0,
            top: 0.0,
            bottom: -10.0,
            min_ring_length: 2.0,
            kept_on_right: true,
            flats: Vec::new(),
            blocks: Vec::new(),
            watch: Watch::default(),
        }
    }
}

/// What pocket clearing did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClearingReport {
    /// Z levels that produced cutting, flat ones included.
    pub levels: u64,
    /// Of them, levels on flat faces.
    pub flat_levels: u64,
    /// Levels skipped because nothing there could be reached or was worth cutting.
    pub empty_levels: u64,
    /// Passes emitted: whole rings, and the stretches of rings that meet material.
    pub rings: u64,
    /// Passes dropped for being shorter than `min_ring_length`.
    pub rings_too_short: u64,
}

/// Clear material in Z levels.
///
/// `reach` gives where the tool may not be, from the model. `sweep` is where the
/// tool's centre may go at all: the stock's footprint and the tool past it, with
/// only air beyond its edge. `limit`, if any, is the machining boundary the
/// centre is kept to within it. `stock` is the material as it currently stands —
/// so running this after another operation automatically rest-machines, because
/// the stock field already records what that operation removed; and, where
/// something lies beneath its tops, what an earlier setup took from under them
/// or beside them, so a level clears only what stands between it and the level
/// above it, or anywhere above it for the first. `cutter` is the
/// real tool, whose width at each height says how much the level below a flat
/// one cleared.
///
/// The path contains [`MoveRole::Cut`](camcraft_toolpath::path::toolpath::MoveRole::Cut) passes
/// separated by [`MoveRole::Link`](camcraft_toolpath::path::toolpath::MoveRole::Link)
/// moves, exactly as a finishing pass does, in the order they are to be cut. The
/// linker resolves them.
pub fn pocket_clearing(
    reach: &mut LevelReach<'_>,
    sweep: &Region,
    limit: Option<&Region>,
    stock: &Stock,
    cutter: &Cutter,
    params: &ClearingParams,
) -> Result<(RatedPath, ClearingReport), StrategyError> {
    let tops = stock.top();
    check("stepdown", params.stepdown)?;
    check("stepover", params.stepover)?;
    check_levels(params.top, params.bottom)?;
    let area = match limit {
        Some(l) => sweep.intersection(l)?,
        None => sweep.clone(),
    };

    // Material counts for a ring wherever the cutter would touch it: within the
    // real tool's radius, plus a cell's diagonal because the outline is only
    // known to the grid.
    let slop = tops.pitch() * std::f64::consts::SQRT_2;
    let touch = reach.cutter_radius() + slop;
    // The stock to leave beside: what an operation before this one that left it
    // left standing on the walls, which no ring here may cut.
    let leave = reach.max_radius() - reach.cutter_radius();
    // Rings off the walls are drawn to half the chordal tolerance: their arcs err
    // away from the walls, so never toward the part, and a finer arc on a
    // clearing ring buys nothing but points. The ring on the walls is their
    // boundary itself, drawn as finely as the forbidden region was.
    let tolerance = reach.tolerance();
    let arc = tolerance * 0.5;

    let levels = levels(params)?;
    // What a level clears up to, where something lies beneath the tops: the
    // level above it a stepdown away, which cuts down to itself; above the
    // first, everything.
    let steps: Vec<f64> = levels
        .iter()
        .filter(|(_, below)| below.is_none())
        .map(|&(z, _)| z)
        .collect();
    let upper = |z: f64| {
        steps
            .iter()
            .copied()
            .filter(|s| *s > z + SAME_LEVEL)
            .fold(f64::INFINITY, f64::min)
    };

    // Where the tool may not be at every level, from the top: the shadows are
    // cheapest asked for in descending order. What is left of the area, and what
    // is kept on the part, each level's own, in parallel.
    // Timed as the stages `reach`, `levels` and `write` (decision 0126).
    let timer = params.watch.timer();
    let reaching = timer.start("reach");
    let mut all: Vec<f64> = levels.iter().map(|&(z, _)| z).collect();
    all.sort_by(|a, b| b.total_cmp(a));
    let forbidden: Vec<(f64, Region)> = all
        .iter()
        .copied()
        .zip(reach.forbidden_all(&all)?)
        .collect();
    // Where the setup's fixtures keep it out too: an island its rings go
    // round as they go round the part, but none of the part, nothing kept on
    // it.
    let fixtures = reach.fixtures_all(&all)?;
    let radius = reach.cutter_radius();
    let regions: Vec<(f64, Region, Option<Region>)> = forbidden
        .into_par_iter()
        .enumerate()
        .map(|(i, (z, forbidden))| {
            let mut reachable = area.difference(&forbidden)?;
            if let Some(kept) = fixtures.as_ref().and_then(|f| f.get(i)) {
                reachable = kept.outside(&reachable)?;
            }
            // The part and the stock left on it, and the tolerance a wall is
            // left to: where the tool's centre may not go, less the real
            // tool's reach.
            let kept = (leave > 0.0).then(|| forbidden.offset(-(radius - tolerance), arc));
            Ok((z, reachable, kept))
        })
        .collect::<Result<_, StrategyError>>()?;
    reaching.end();
    let regions_at = |z: f64| {
        regions
            .iter()
            .find(|(at, ..)| (at - z).abs() < SAME_LEVEL)
            .map(|(_, reachable, kept)| (reachable, kept.as_ref()))
    };

    // Each level's rings depend on nothing but its own regions, so the levels are
    // worked in parallel and emitted in order: the result is the same on any number
    // of cores.
    let share = share(1, levels.len());
    let levelling = timer.start("levels");
    let worked: Vec<Result<Option<Level>, StrategyError>> = levels
        .par_iter()
        .map(|&(z, below)| {
            levelling.busy(|| {
                params.watch.check()?;
                params.watch.add(share);
                let Some((reachable, kept)) = regions_at(z) else {
                    return Ok(None);
                };
                // Where there is material to remove: stock still standing above this
                // level. Standing *on* it is nothing to cut; a cut to `z` leaves the
                // stock at `z`, give or take the grid's f32 storage. What is kept on
                // the part is not. Where something lies beneath the tops, the
                // columns with some of it between this level and the one above.
                let lowest = z + MATERIAL_THICKNESS;
                let within;
                let field = match stock.under() {
                    None => tops,
                    Some(_) => {
                        within = stock.tops_within(lowest, upper(z));
                        &within
                    }
                };
                let mut material = contour_above(field, lowest);
                // A flat level is cut after the level below it, over what that left:
                // the tool there went everywhere it could, as wide as it is this far
                // above its tip.
                if let Some(b) = below
                    && let Some((cleared, _)) = regions_at(b)
                {
                    let wide = cutter.radius_at(z - b);
                    if wide > 0.0 {
                        material = material.difference(&cleared.offset(wide, arc))?;
                    }
                }
                // Less what is kept. The outline is the grid's, traced between its
                // points, so beside what is kept it leaves slivers no point stands
                // in: a piece is material only where one of the grid's points
                // stands in it, as the simulator, which cuts by those points, has
                // it. So more left on a wall than this operation leaves, by an
                // operation that left more, is cut at every level it stands at;
                // were it cut only at the level below, where there is more beside
                // it, the shank would rub it there.
                let material = match kept {
                    Some(kept) => standing(&material.difference(kept)?, field, lowest),
                    None => material,
                }
                .grow_covering(touch);
                if reachable.is_empty() || material.is_empty() {
                    return Ok(None);
                }
                let Some((lo, hi)) = columns_box(field, lowest) else {
                    return Ok(None);
                };
                // Farther from them than this the tool touches none, or only
                // the outermost, which stand up to a cell past the stock's
                // sides.
                let touching = DVec2::splat((radius - tops.pitch()).max(0.0));
                let cell = DVec2::splat(tops.pitch());
                let cuts = blocks_within(&params.blocks, (lo - cell, hi + cell))
                    .into_iter()
                    .map(|(lo, hi)| Region::rectangle(lo, hi).offset(radius - tolerance, arc))
                    .collect::<Vec<Region>>();
                let air = Air {
                    touches: Region::rectangle(lo - touching, hi + touching),
                    cuts: Region::union_all(&cuts)?,
                    past: slop,
                };
                clear_level(
                    sweep,
                    reachable,
                    (&material, &air),
                    z,
                    (radius, arc),
                    params,
                )
                .map(Some)
            })
        })
        .collect();
    levelling.end();

    let _writing = timer.start("write");
    let mut report = ClearingReport::default();
    let mut cut = Cut { emit: Emit::new() };
    for (level, &(z, below)) in worked.into_iter().zip(&levels) {
        let Some(level) = level? else {
            report.empty_levels += 1;
            continue;
        };
        report.rings_too_short += level.too_short;
        if level.pieces.is_empty() {
            report.empty_levels += 1;
            continue;
        }
        report.levels += 1;
        report.flat_levels += u64::from(below.is_some());
        // Every ring at the level, the material it cuts on the side its
        // rings are wound to have it ([`passes`]).
        cut.emit.told = at_level(z, params.kept_on_right);
        cut.pieces(level.pieces)?;
    }
    report.rings = cut.emit.passes;
    Ok((cut.emit.path, report))
}

/// The pieces of `region` that a point of `stock` stands in, at or above
/// `level`.
fn standing(region: &Region, stock: &HeightMap, level: f64) -> Region {
    let (origin, pitch) = (stock.origin(), stock.pitch());
    let index = |v: f64, n: u32| -> u32 {
        // Clamped into the grid, so the conversion is exact.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = v.clamp(0.0, f64::from(n)) as u32;
        i
    };
    let rings = region
        .pieces()
        .into_iter()
        .filter(|piece| {
            let Some((lo, hi)) = piece.bounds() else {
                return false;
            };
            let y0 = index(((lo.y - origin.y) / pitch).floor(), stock.ny());
            let y1 = index(((hi.y - origin.y) / pitch).ceil() + 1.0, stock.ny());
            // Row by row, only the columns between the piece's edges: a thin ring
            // round the whole part has a box as large as the part, and next to
            // none of its columns are the ring's.
            (y0..y1).any(|iy| {
                stock.position(0, iy).is_some_and(|row| {
                    piece.spans(DVec2::X, row.y).into_iter().any(|(u0, u1)| {
                        let x0 = index(((u0 - origin.x) / pitch).floor(), stock.nx());
                        let x1 = index(((u1 - origin.x) / pitch).ceil() + 1.0, stock.nx());
                        (x0..x1).any(|ix| {
                            stock.get(ix, iy).is_some_and(|h| h >= level)
                                && stock
                                    .position(ix, iy)
                                    .is_some_and(|p| u0 <= p.x && p.x < u1)
                        })
                    })
                })
            })
        })
        .flat_map(|piece| piece.rings().to_vec())
        .collect();
    Region::new(rings)
}

/// The box round every column of `stock` at or above `level`; `None` where
/// there is none.
fn columns_box(stock: &HeightMap, level: f64) -> Option<(DVec2, DVec2)> {
    (0..stock.ny())
        .flat_map(|iy| (0..stock.nx()).map(move |ix| (ix, iy)))
        .filter(|&(ix, iy)| stock.get(ix, iy).is_some_and(|h| h >= level))
        .filter_map(|(ix, iy)| stock.position(ix, iy))
        .fold(None, |found: Option<(DVec2, DVec2)>, p| {
            Some(found.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p))))
        })
}

/// What of each of `blocks` is within the box from `lo` to `hi`: the box
/// itself where there are no blocks.
fn blocks_within(blocks: &[(DVec2, DVec2)], (lo, hi): (DVec2, DVec2)) -> Vec<(DVec2, DVec2)> {
    if blocks.is_empty() {
        return vec![(lo, hi)];
    }
    blocks
        .iter()
        .map(|(a, b)| (a.max(lo), b.min(hi)))
        .filter(|(a, b)| a.cmplt(*b).all())
        .collect()
}

/// The levels, in the order they are cut, each with the level below it if it is
/// a flat one: from the top down a stepdown apart, and each flat level after the
/// one just below it, from the bottom up.
fn levels(params: &ClearingParams) -> Result<Vec<(f64, Option<f64>)>, StrategyError> {
    Ok(
        slabs(params.top, params.bottom, params.stepdown, &params.flats)?
            .into_iter()
            .flat_map(|(z, flats)| {
                std::iter::once((z, None)).chain(flats.into_iter().map(move |f| (f, Some(z))))
            })
            .collect(),
    )
}

/// One level's passes, a tree of them for each piece; and what was dropped on
/// the way.
///
/// A piece's rings nest: the piece is the root, and what is further in than each
/// stepover falls into regions of its own as it narrows, each holding the
/// stretches of its boundary that cut.
struct Level {
    pieces: Vec<Nested<Run>>,
    too_short: u64,
}

/// Where round the stock a level's rings cut only air.
struct Air {
    /// The box the tool is in where it touches any of the stock.
    touches: Region,
    /// Where the tool is in the stock's blocks by more than the tolerance, as
    /// far as any of them stands at the level.
    cuts: Region,
    /// How far into the air a ring along the part goes on, so that it starts
    /// and ends there and not at the stock's side.
    past: f64,
}

/// Each piece of `reachable` cleared by rings a stepover apart in from its
/// edges, at level `z`, keeping only what meets `material`.
///
/// Cleared from the middle out, a piece is not gone round the sweep's edge
/// too, in the `air`: the ring inside that one clears to the stock's side, and
/// it would cut nothing, last. Cleared in from there, that ring is the way in.
fn clear_level(
    sweep: &Region,
    reachable: &Region,
    (material, air): (&Region, &Air),
    z: f64,
    (radius, arc): (f64, f64),
    params: &ClearingParams,
) -> Result<Level, StrategyError> {
    let mut level = Level {
        pieces: Vec::new(),
        too_short: 0,
    };
    for piece in reachable.pieces() {
        // Past the corners of a part as large as its stock the tool has room
        // to go, and nothing to cut.
        if piece.intersection(&air.cuts)?.is_empty() {
            continue;
        }
        // With anything kept beside it, from the middle out; with nothing, in
        // from the sweep's edge, where there is only air.
        let children_first = has_walls(&piece, sweep, params.stepover.max(1.0))?;
        let within;
        let material = if children_first {
            let beside = sweep.difference(&piece)?.offset(air.past, arc);
            within = material.intersection(&air.touches.union(&beside)?)?;
            &within
        } else {
            material
        };
        // What a ring may cut: material, in the piece. Grown a little, so the ring
        // on the walls, which is the piece's own boundary, is inside it.
        let clip = piece.offset(arc, arc).intersection(material)?;
        if clip.is_empty() {
            continue;
        }
        // In material all over, no ring needs clipping.
        let clip = (!piece.difference(material)?.is_empty()).then_some(&clip);
        let rings = Concentric {
            stepover: params.stepover,
            radius,
            arc,
            min_length: params.min_ring_length,
            kept_on_right: params.kept_on_right,
            children_first,
        };
        let tree = rings.clear(&piece, clip, z, None, &mut level.too_short)?;
        if tree.anchor(0).is_some() {
            level.pieces.push(tree);
        }
    }
    Ok(level)
}

/// Rings a stepover apart in from a region's edges, each the way it cuts: how a
/// pocket clearing level and a flat are cleared.
pub(crate) struct Concentric {
    /// Distance between rings, in millimetres.
    pub(crate) stepover: f64,
    /// The tool's radius, in millimetres.
    pub(crate) radius: f64,
    /// Arc tolerance for the offsets.
    pub(crate) arc: f64,
    /// Stretches shorter than this are not worth the entry.
    pub(crate) min_length: f64,
    /// Whether the material cut is on the tool's right.
    pub(crate) kept_on_right: bool,
    /// Whether they are cut from the middle out, each region's rings after the
    /// ones further in; otherwise in from the edges.
    pub(crate) children_first: bool,
}

/// Whether a ring along a piece's edges, its region on its left, takes what
/// lies beyond it.
pub(crate) type TakesBeyond<'a> = &'a dyn Fn(&[DVec2]) -> bool;

impl Concentric {
    /// `piece`'s rings at level `z`, as the regions they bound nest, settled to
    /// be cut; only what meets `clip`, if given. Stretches too short are counted
    /// in `too_short`.
    ///
    /// Cut in from the edges, each ring takes what is inside it, still to cut.
    /// A finish's ring along the edges is cut first, in a floor still whole
    /// either side of it, so what it takes on one side alone is the walls
    /// beyond it: where `beyond` is given and says so of a ring along the
    /// edges, that ring takes what lies beyond it instead.
    pub(crate) fn clear(
        &self,
        piece: &Region,
        clip: Option<&Region>,
        z: f64,
        beyond: Option<TakesBeyond<'_>>,
        too_short: &mut u64,
    ) -> Result<Nested<Run>, StrategyError> {
        let mut tree = Nested::new();
        // The regions a stepover nearer the edges than the ones being found.
        let mut last: Vec<Found> = Vec::new();
        let inward = !self.children_first;
        for k in 0..MAX_RINGS {
            // What is further than `k` stepovers in from the piece's edges.
            let left = piece.offset(-f64::from(k) * self.stepover, self.arc);
            for found in &mut last {
                let rings = self.halfway(found, &left, clip, z, too_short)?;
                if !rings.is_empty() {
                    let half = tree.push(self.order(rings));
                    tree.nest(found.node, half);
                    found.node = half;
                }
            }
            if left.is_empty() {
                break;
            }
            let mut next = Vec::new();
            for region in left.pieces() {
                let parent = parent_of(&region, &last);
                let least = match parent {
                    Some(p) if p.cut && self.stands(&region) => 0.0,
                    _ => self.min_length,
                };
                let rings = match beyond.filter(|_| k == 0 && inward) {
                    // A finish's rings along the edges, each its own way.
                    Some(takes) => {
                        let mut rings = Vec::new();
                        for ring in region.rings() {
                            rings.extend(passes(
                                std::slice::from_ref(ring),
                                clip,
                                z,
                                least,
                                self.kept_on_right,
                                !takes(ring.points()),
                                too_short,
                            )?);
                        }
                        rings
                    }
                    None => passes(
                        region.rings(),
                        clip,
                        z,
                        least,
                        self.kept_on_right,
                        inward,
                        too_short,
                    )?,
                };
                let cut = !rings.is_empty();
                let node = tree.push(self.order(rings));
                if let Some(parent) = parent {
                    tree.nest(parent.node, node);
                }
                let Some(bounds) = region.bounds() else {
                    continue;
                };
                next.push(Found {
                    node,
                    region,
                    bounds,
                    cut,
                });
            }
            last = next;
        }
        tree.settle(|r| r.points.first().map(|p| p.truncate()));
        Ok(tree)
    }

    /// A region's `rings`, before the regions inside it or after them.
    fn order(&self, rings: Vec<Run>) -> (Vec<Run>, Vec<Run>) {
        if self.children_first {
            (Vec::new(), rings)
        } else {
            (rings, Vec::new())
        }
    }

    /// Whether the ring round `region`, a stepover inside another, is too
    /// short to be worth an entry, yet without it the tool going round the
    /// other would leave a post standing in the middle of it.
    fn stands(&self, region: &Region) -> bool {
        let short = region.rings().iter().all(|ring| {
            let p = ring.points();
            let closing = p.last().zip(p.first()).map_or(0.0, |(a, b)| a.distance(*b));
            polyline_length(p) + closing < self.min_length
        });
        short
            && !region
                .offset(self.stepover - self.radius, self.arc)
                .is_empty()
    }

    /// What is cut halfway between the ring along `region`'s edges and the
    /// next, along the edges of what is `further` in, where the tool on the
    /// two would leave some standing between them: with a stepover more than
    /// its radius, the middle of a region too narrow for the next ring, or
    /// of a narrow end of one. The ring half a stepover in, only its
    /// stretches by what would be left: as far as it from the edges as from
    /// the next ring, no stepover up to the tool's width leaves any there.
    /// However short, where the ring along the edges is cut: what it takes
    /// stands as tall as the level is deep.
    fn halfway(
        &self,
        Found { region, cut, .. }: &Found,
        further: &Region,
        clip: Option<&Region>,
        z: f64,
        too_short: &mut u64,
    ) -> Result<Vec<Run>, StrategyError> {
        if self.stepover <= self.radius {
            return Ok(Vec::new());
        }
        // Left by the tool round the region's edges, then by it round the
        // edges of what is further in, which the rings in there clear; but
        // for what the arcs they are drawn with may be out by.
        let middle = region.offset(-self.radius, self.arc);
        let left = middle
            .difference(&further.offset(self.radius, self.arc))?
            .offset(-self.arc, self.arc);
        if left.is_empty() {
            return Ok(Vec::new());
        }
        let half = 0.5 * self.stepover;
        let beside = left.offset(half + 2.0 * self.arc, self.arc);
        let beside = match clip {
            Some(clip) => beside.intersection(clip)?,
            None => beside,
        };
        passes(
            region.offset(-half, self.arc).rings(),
            Some(&beside),
            z,
            if *cut { 0.0 } else { self.min_length },
            self.kept_on_right,
            !self.children_first,
            too_short,
        )
    }
}

/// A region further in than some number of stepovers, as it is found.
struct Found {
    /// Its node in the tree: of its rings, or of those halfway to the next.
    node: usize,
    region: Region,
    /// Its lower and upper corners.
    bounds: (DVec2, DVec2),
    /// Whether any ring along its edges is cut.
    cut: bool,
}

/// Which of `last`, the regions a stepover nearer the edges, `region` is in. It
/// is in one of them whole, a stepover in from its edges, as it is what is left
/// of that one: so whichever holds any point of it.
fn parent_of<'a>(region: &Region, last: &'a [Found]) -> Option<&'a Found> {
    let (lo, hi) = region.bounds()?;
    let slack = DVec2::splat(1e-6);
    let mut around = last
        .iter()
        .filter(|f| (f.bounds.0 - slack).cmple(lo).all() && (f.bounds.1 + slack).cmpge(hi).all());
    let first = around.next()?;
    let Some(second) = around.next() else {
        return Some(first);
    };
    let p = *region.rings().first()?.points().first()?;
    std::iter::once(first)
        .chain(std::iter::once(second))
        .chain(around)
        .find(|f| f.region.contains(p))
}

/// What every ring [`Concentric`] lays at level `z` is: at that level, and
/// with the material it cuts on its right where `kept_on_right`, as its rings
/// are wound ([`passes`]), else on its left.
pub(crate) fn at_level(z: f64, kept_on_right: bool) -> Facts {
    Facts {
        lay: Some(Lay::AtLevel(z)),
        hand: Some(if kept_on_right {
            Hand::Right
        } else {
            Hand::Left
        }),
        ..Facts::none()
    }
}

/// Cutting levels' rings into the path, in order, from where the tool is.
pub(crate) struct Cut {
    pub(crate) emit: Emit,
}

impl Cut {
    /// Each of `pieces`' rings, the nearest piece next, by where it is first cut.
    pub(crate) fn pieces(&mut self, mut pieces: Vec<Nested<Run>>) -> Result<(), StrategyError> {
        while let Some(mut piece) =
            take_nearest(&mut pieces, |tree| distance(tree.anchor(0), self.emit.at))
        {
            piece.cut(0, self)?;
        }
        Ok(())
    }
}

impl Cuts<Run> for Cut {
    type Error = StrategyError;

    fn at(&self) -> Option<DVec2> {
        self.emit.at
    }

    /// Rings the same distance from the walls, the nearest next, each started
    /// where it comes nearest.
    fn cut(&mut self, runs: Vec<Run>) -> Result<(), StrategyError> {
        self.emit.nearest_first(runs, false)
    }
}

/// Whether anything is kept beside a piece, within `margin` of it: the part, or
/// what the machining boundary keeps the tool out of. Past the sweep's edge is
/// only air, so no wall. The piece lies within the sweep, so anything of the
/// sweep near it and not in it is a wall.
fn has_walls(piece: &Region, sweep: &Region, margin: f64) -> Result<bool, StrategyError> {
    let Some((lo, hi)) = piece.bounds() else {
        return Ok(false);
    };
    let near = Region::rectangle(lo - DVec2::splat(margin), hi + DVec2::splat(margin))
        .intersection(sweep)?;
    Ok(near.area() - piece.area() > 1e-6)
}

/// The stretches of `rings` that cut `clip`, long enough to be worth the entry,
/// each at level `z` the way it cuts: a whole ring stays closed. `inward` says
/// the material they cut is inside the region they bound, as it is cleared in
/// from the sweep's edge; otherwise it is outside, toward the edges, as it is
/// cleared from the middle out.
fn passes(
    rings: &[Contour],
    clip: Option<&Region>,
    z: f64,
    min_length: f64,
    kept_on_right: bool,
    inward: bool,
    too_short: &mut u64,
) -> Result<Vec<Run>, StrategyError> {
    let mut out = Vec::new();
    for (mut points, closed) in cutting_stretches(rings, clip)? {
        if polyline_length(&points) < min_length {
            *too_short += 1;
            continue;
        }
        // A ring has its region on its left: the material it cuts is on its left
        // cleared inward, and on its right cleared outward.
        if kept_on_right == inward {
            points.reverse();
        }
        out.push(Run {
            points: points.into_iter().map(|p| p.extend(z)).collect(),
            closed,
            first: Vec::new(),
        });
    }
    Ok(out)
}

/// The parts of `rings` that meet material: a ring wholly in material stays
/// whole, closed, and the rest is cut into the open stretches in it. With no
/// material to clip to, every ring is in it.
fn cutting_stretches(
    rings: &[Contour],
    material: Option<&Region>,
) -> Result<Vec<(Vec<DVec2>, bool)>, StrategyError> {
    let lines: Vec<(Vec<DVec2>, bool)> =
        rings.iter().map(|r| (r.points().to_vec(), true)).collect();
    Ok(match material {
        Some(material) => material.clip_lines(&lines)?,
        None => lines,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]
mod tests;
