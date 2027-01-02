//! 2D strategies: a profile round a boundary, and a pocket cleared inside one,
//! each cut in flat levels down to a floor.
//!
//! # From the model, seen from above
//!
//! The boundary is the operation's: picked faces and edges, or the models'
//! silhouette. The tool's centre follows it
//! offset by the tool's radius and the stock to leave, and every ring here is an
//! offset of it, so every point of a path comes from the model's geometry.
//! Nothing here reads the stock. Nor the part below the boundary: a part that
//! reaches past its boundary lower down is cut
//! into, and the verifier says so.
//!
//! # Areas and their floors
//!
//! Where the tool's centre goes falls into areas, each an outer ring and the holes
//! inside it. Each is cut down to its own floor, the lowest picked point in it, so
//! pockets picked at different depths are each cut to theirs. Floors of a pocket
//! that touch, as a stepped pocket's do, or an island's top and the floor round
//! it, are one area as far as the highest of them, and the lower ones areas of
//! their own from there down ([`floor_areas`]). With nothing
//! picked, or a bottom asked for, every
//! area goes to the same one; unless the bottom asked for is measured from the
//! selection, when each is measured from the picks in it. A top measured from the
//! selection is each area's own the same way.
//!
//! # Order
//!
//! A profile cuts each ring all the way down before the next, and never a ring
//! before everything inside it: a part's holes are cut while it is still held,
//! and the outline that frees it last. A pocket is cleared area by area, level by
//! level, from the middle out: the tool goes in where there is room, and the last
//! ring of each level is a light cut along the wall. Between them, the nearest
//! next, and each ring is started where it comes nearest to where the tool is.
//!
//! # Direction
//!
//! Climb by default. With a clockwise spindle a climb cut has the material kept on
//! the tool's right; a spindle turning the other way, or conventional cutting,
//! puts it on the left.

use camcraft_geom::contour::{Contour, Region, RegionError};
use camcraft_geom::ring::{Ring, Span};
use camcraft_job::{Own, Picks, ProfileSide, Resolved};
use camcraft_toolpath::path::rate::{Rate, RatedPath};
use camcraft_toolpath::path::toolpath::{Arc, Facts, Hand, Lay, MoveRole};
use camcraft_toolpath::path::walls::{Wall, WallCount, WallGrain};
use camcraft_toolpath::reach::overlapping;
use glam::{DVec2, DVec3, dvec3};

use crate::levels::even_levels;
use crate::nesting::{distance, nearest, take_nearest};
use crate::{StrategyError, at_least_zero, check};

/// One connected piece of where the tool's centre goes, and the levels it is cut
/// between.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    /// An outer ring and the holes inside it.
    pub region: Region,
    /// Its rings as the cut follows them, one for each of the region's: lines and
    /// the model's own arcs where they are the same shape, else the region's.
    pub rings: Vec<Ring>,
    /// Where it is cut down from.
    pub top: f64,
    /// The lowest level it is cut at.
    pub bottom: f64,
    /// Which of the areas it is the lower part of, and so is cut after, if
    /// any.
    pub under: Option<usize>,
}

impl Area {
    /// What of it lies outside `kept`, where the tool's centre may not go, in
    /// its pieces, each cut between the same levels, every ring still one of
    /// its own followed exactly as before, the rest drawn to `arc`: what a
    /// pocket clears round the setup's fixtures. Itself where `kept` takes
    /// none of it.
    pub fn outside(&self, kept: &Region, arc: f64) -> Result<Vec<Area>, StrategyError> {
        if !meets(&self.region, kept)? {
            return Ok(vec![self.clone()]);
        }
        let close = beside_ring(arc);
        Ok(self
            .region
            .difference(kept)?
            .pieces()
            .into_iter()
            .map(|region| {
                let rings = exact_rings(&region, &self.rings, close);
                Area {
                    region,
                    rings,
                    top: self.top,
                    under: self.under,
                    bottom: self.bottom,
                }
            })
            .collect())
    }
}

/// Whether `kept` takes any of `region`.
fn meets(region: &Region, kept: &Region) -> Result<bool, StrategyError> {
    Ok(overlapping(region.bounds(), kept.bounds()) && !region.intersection(kept)?.is_empty())
}

/// A region's lower and upper corners.
type Bounds = (DVec2, DVec2);

/// Further than this outside a region's bounds, a point is outside the region
/// however the test rounds, in millimetres.
const OUTSIDE: f64 = 1.0e-6;

/// Each of `sources` moved `delta` to its right, where it can be.
fn moved(sources: &[Ring], delta: f64) -> Vec<Ring> {
    sources.iter().filter_map(|s| s.offset(delta)).collect()
}

/// The rings of `region`, each one of `moved` where that is the same shape
/// within `tolerance`, and otherwise the region's own. The clipping says what
/// the shape is; the sources moved say it exactly.
fn exact_rings(region: &Region, moved: &[Ring], tolerance: f64) -> Vec<Ring> {
    region
        .rings()
        .iter()
        .filter_map(|c| {
            let points = c.points();
            moved
                .iter()
                .find(|m| m.close_to(points, tolerance))
                .cloned()
                .or_else(|| Ring::from_points(points))
        })
        .collect()
}

/// How to cut the areas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanarParams {
    /// Deepest a level may be below the one above, in millimetres. The levels
    /// are spaced evenly, so none is thinner than
    /// the rest. `None` cuts the bottom alone.
    pub stepdown: Option<f64>,
    /// Distance between a pocket's rings, in millimetres.
    pub stepover: f64,
    /// Chordal tolerance of a pocket's inner rings, which err inward.
    pub arc: f64,
    /// The tool's radius, which a pocket's middle must be within to be cut.
    pub radius: f64,
    /// Whether the material kept is on the tool's right: climbing with a
    /// clockwise spindle.
    pub kept_on_right: bool,
    /// The arcs a profile enters and leaves each ring along, if any.
    pub leads: Option<LeadArc>,
    /// A profile ramped into, cut as one spiral down each ring;
    /// `None` cuts each level as a pass of its own.
    pub spiral: Option<Spiral>,
    /// A pocket's finishing passes along its walls, after each level is
    /// cleared; `None` clears to the walls.
    pub finishing: Option<WallFinish>,
    /// A profile's rings read against the stock's grain, where *Use grain
    /// direction* is on: each started on long grain, and the faces it
    /// leaves end grain from at its weak corners cut first at each level
    /// ([`camcraft_toolpath::path::walls`]). `None` reads nothing.
    pub walls: Option<WallGrain>,
}

/// A pocket's finishing passes along its walls: the
/// clearing stops their stepovers short of the walls, and at each level, once
/// it is cleared, they go round, the innermost first, the last at the walls.
/// A pocket's leads, if any, take the tool onto the first and off the last.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallFinish {
    /// How many.
    pub passes: u32,
    /// The distance between them, in millimetres.
    pub stepover: f64,
    /// Whether the last is cut twice.
    pub repeat: bool,
}

/// How a profile ramped into goes down each ring: along it, in the direction it
/// cuts, from level to level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spiral {
    /// How steeply it goes down, in radians from level.
    pub angle: f64,
    /// The most it goes down in once round the ring, in millimetres, if limited.
    pub most: Option<f64>,
    /// How far above the ring's top it comes onto the ring, in millimetres.
    pub above: f64,
}

/// A level arc a profile enters a ring along and leaves it along, in the waste
/// beside it: a horizontal lead-in and lead-out, the same both ways.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeadArc {
    /// Its radius, in millimetres.
    pub radius: f64,
    /// How far round it turns, in radians.
    pub sweep: f64,
    /// A straight run before it in and after it out, in millimetres.
    pub straight: f64,
}

impl LeadArc {
    /// It, if it is usable: a radius and a sweep, and a straight that may be
    /// nothing.
    pub(crate) fn check(&self) -> Result<(), StrategyError> {
        check("lead radius", self.radius)?;
        check("lead sweep", self.sweep)?;
        at_least_zero("lead straight", self.straight)
    }
}

/// What a profile or a pocket did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlanarReport {
    /// Areas cut.
    pub areas: u64,
    /// Areas left alone because their floor is not below their top.
    pub too_shallow: u64,
    /// Floors picked for a pocket that the tool is too wide for, and are left.
    pub narrow_floors: u64,
    /// Rings round each level, counted once however many levels they are cut at.
    pub rings: u64,
    /// The most levels any area was cut in.
    pub levels: u64,
    /// Passes emitted: every ring at every level.
    pub passes: u64,
    /// Rings a lead was asked for that had no room for one in the waste, even
    /// a quarter the size, and so are entered and left without.
    pub no_room_to_lead: u64,
    /// What reading a profile's rings against the grain came to.
    pub walls: WallCount,
}

/// How far the centre of the tool of an operation that resolves to `r` stays
/// outside its boundary, inward when negative: its radius, `cutter_radius`,
/// and the stock to leave beside, on the
/// side a profile cuts, and inside for a pocket, 2D adaptive's too. Zero for
/// anything else. The
/// geometry's additional offset is a 3D machining boundary's, and moves nothing
/// here: the stock to leave moves a 2D cut.
///
/// The stock to leave moves the tool and not the boundary, so a floor is still
/// found among the picks on the boundary itself.
pub fn centre_offset(r: &Resolved, cutter_radius: f64) -> f64 {
    let radius = cutter_radius + r.passes.stock_to_leave.radial;
    match r.own {
        Own::Profile { side, .. } => match side {
            ProfileSide::Outside => radius,
            ProfileSide::Inside => -radius,
            ProfileSide::On => 0.0,
        },
        Own::Pocket { .. } | Own::Adaptive2d { .. } => -radius,
        _ => 0.0,
    }
}

/// The areas where the tool's centre goes, with their levels.
///
/// `shape` is the boundary; `offset` how far the tool's centre stays from it,
/// outward when positive. Each of the boundary's pieces has its top and bottom
/// from `levels`, given the `picked` points in it ([`picked_pieces`]); an area is
/// cut from the highest top of the pieces it came from down to their lowest
/// bottom. Rings err by at most `arc`, away from the boundary when growing and
/// inside it when shrinking.
///
/// A run of the boundary's points on one of the model's `circles` (a centre and
/// a radius each, seen from above) is that circle's arc, and every ring whose
/// exact offset is the same shape as the clipping's follows it exactly.
pub fn areas(
    shape: &Region,
    circles: &[(DVec2, f64)],
    offset: f64,
    arc: f64,
    picked: &[DVec3],
    levels: &dyn Fn(Option<Picks>) -> (f64, f64),
) -> Result<Vec<Area>, StrategyError> {
    let pieces = picked_pieces(shape, arc, picked);
    areas_of(shape, pieces, circles, offset, arc, levels)
}

/// The level floors picked for a pocket, and the part, past which a pocket has
/// no floor, each seen from above.
#[derive(Debug, Clone, Copy)]
pub struct Floors<'a> {
    /// Each floor, and how high it is.
    pub faces: &'a [(Region, f64)],
    /// The part.
    pub part: &'a Region,
}

impl Floors<'_> {
    /// What of `piece` of a pocket's boundary each floor is, by its index:
    /// those that are some of it, not those that only touch it.
    fn over(&self, piece: &Region) -> Result<Vec<(usize, Region)>, StrategyError> {
        let bounds = piece.bounds();
        let mut own = Vec::new();
        for (i, (face, _)) in self.faces.iter().enumerate() {
            if overlapping(bounds, face.bounds()) {
                let here = face.intersection(piece)?;
                if here.area() > 1e-9 {
                    own.push((i, here));
                }
            }
        }
        Ok(own)
    }

    /// The highest of the floors `piece` of a pocket is made of, `own`, and
    /// what of it lies lower; `None` where it is at one height, where `bottom`
    /// puts them all at one, and where the floors are not all there is of it,
    /// so that how deep the rest goes is not known.
    fn stepped(
        &self,
        piece: &Region,
        own: &[(usize, Region)],
        arc: f64,
        bottom: impl Fn(f64) -> f64,
    ) -> Result<Option<(f64, Vec<Region>)>, StrategyError> {
        let own: Vec<(&Region, f64)> = own
            .iter()
            .filter_map(|(i, r)| Some((r, self.faces.get(*i)?.1)))
            .collect();
        let highest = own.iter().map(|f| f.1).fold(f64::MIN, f64::max);
        let lower: Vec<Region> = own
            .iter()
            .filter(|(_, z)| bottom(highest) - bottom(*z) > 2.0 * arc)
            .map(|(r, _)| (*r).clone())
            .collect();
        if lower.is_empty() {
            return Ok(None);
        }
        let floors: Vec<Region> = own.iter().map(|(r, _)| (*r).clone()).collect();
        let bare = piece
            .intersection(self.part)?
            .difference(&Region::union_all(&floors)?)?;
        let whole = bare.offset(-2.0 * arc, arc).area() <= 1e-9;
        Ok(whole.then_some((highest, lower)))
    }
}

/// What a pocket's boundary is once its open sides are opened.
pub type Opening<'a> = dyn Fn(&Region) -> Result<Region, RegionError> + 'a;

/// [`areas`] of a pocket, `floors` its picked ones: where floors at different
/// heights touch, the piece of the boundary they make is cut as far as the
/// highest of them, and what lies lower is the boundary of areas of its own,
/// each [`under`](Area::under) the one it goes on down from. A floor that only
/// touches a piece, as at a corner, has no say in how deep the piece goes.
/// `open` is what a boundary is once its open sides are opened.
pub fn floor_areas(
    (shape, open): (&Region, &Opening<'_>),
    circles: &[(DVec2, f64)],
    offset: f64,
    arc: f64,
    picked: &[DVec3],
    floors: Floors<'_>,
    levels: &dyn Fn(Option<Picks>) -> (f64, f64),
) -> Result<Vec<Area>, StrategyError> {
    let mut found: Vec<Area> = Vec::new();
    let mut shape = open(shape)?;
    let mut above = 0..0;
    let mut first = true;
    let grown: Vec<(Region, f64)> = floors
        .faces
        .iter()
        .map(|(face, z)| (face.offset(arc.max(1e-3), arc), *z))
        .collect();
    // Bounded: each time round, the highest floor of every stepped piece is
    // done with.
    loop {
        let mut lower = Vec::new();
        let mut pieces = Vec::new();
        for piece in shape.pieces() {
            let own = floors.over(&piece)?;
            // On a floor that only touches the piece.
            let strays = |p: DVec3| {
                grown.iter().enumerate().any(|(i, (face, z))| {
                    (p.z - z).abs() <= 2e-6
                        && own.iter().all(|(k, _)| *k != i)
                        && face.contains(p.truncate())
                })
            };
            let near = picks_near(&piece, arc, picked);
            let theirs = Picks::of(near.iter().filter(|p| !strays(**p)).map(|p| p.z));
            // What lies under an area is cut from where that ends, so its top
            // is as high as any pick beside it.
            let picks = theirs.map(|p| Picks {
                lowest: p.lowest,
                highest: if first {
                    p.highest
                } else {
                    near.iter().map(|q| q.z).fold(p.highest, f64::max)
                },
            });
            let to = |z: f64| {
                picks.map(|p| Picks {
                    lowest: z,
                    highest: p.highest,
                })
            };
            let stepped = floors.stepped(&piece, &own, arc, |z| levels(to(z)).1)?;
            let picks = match stepped {
                Some((highest, rest)) => {
                    lower.extend(rest);
                    to(highest)
                }
                None => picks,
            };
            pieces.push((piece, picks));
        }
        let from = found.len();
        for mut area in areas_of(&shape, pieces, circles, offset, arc, levels)? {
            for i in above.clone() {
                let Some(over) = found.get(i) else { continue };
                if meets(&area.region, &over.region)? {
                    area.top = area.top.min(over.bottom);
                    area.under = Some(i);
                    break;
                }
            }
            found.push(area);
        }
        if lower.is_empty() {
            return Ok(found);
        }
        above = from..found.len();
        first = false;
        shape = open(&Region::union_all(&lower)?)?;
    }
}

/// The areas of boundary `shape`, whose `pieces` each have the picks in them,
/// as [`areas`] finds them.
fn areas_of(
    shape: &Region,
    pieces: Vec<(Region, Option<Picks>)>,
    circles: &[(DVec2, f64)],
    offset: f64,
    arc: f64,
    levels: &dyn Fn(Option<Picks>) -> (f64, f64),
) -> Result<Vec<Area>, StrategyError> {
    // The boundary exactly: its points on the model's circles within a micron,
    // a tessellation's chords no further from them than the tolerance.
    let sources: Vec<Ring> = shape
        .rings()
        .iter()
        .filter_map(|c| Ring::snapped(c.points(), circles, 1e-3, 2.0 * arc))
        .collect();
    // The clipping's rings are out by up to the tolerance, and their chords in by
    // up to it again.
    let close = 2.0 * arc + 1e-3;
    let shapes: Vec<(Region, Option<Bounds>, (f64, f64))> = pieces
        .into_iter()
        .map(|(s, picks)| {
            let bounds = s.bounds();
            (s, bounds, levels(picks))
        })
        .collect();
    let centres = shape.offset(offset, arc);
    // Every piece's rings are the sources the same distance out.
    let moved = moved(&sources, offset);
    let mut out = Vec::new();
    for region in centres.pieces() {
        // A piece grown from the boundary covers the boundary's pieces it took in;
        // one shrunk lies in the one it came from. Either way, the ones it
        // overlaps.
        let bounds = region.bounds();
        let mut span: Option<(f64, f64)> = None;
        for (s, b, (top, bottom)) in &shapes {
            if !overlapping(bounds, *b) {
                continue;
            }
            if region.intersection(s)?.area() > 1e-9 {
                span = Some(span.map_or((*top, *bottom), |(t, b)| (t.max(*top), b.min(*bottom))));
            }
        }
        let (top, bottom) = span.unwrap_or_else(|| levels(None));
        let rings = exact_rings(&region, &moved, close);
        out.push(Area {
            region,
            rings,
            top,
            bottom,
            under: None,
        });
    }
    Ok(out)
}

/// The boundary's own pieces, each an outer ring with the holes inside it, and
/// how high the `picked` points in each go, if any are in it. A picked edge lies
/// on its piece's boundary, so each is grown by `arc`, or a micron at least, to
/// take in what lies on it.
pub fn picked_pieces(shape: &Region, arc: f64, picked: &[DVec3]) -> Vec<(Region, Option<Picks>)> {
    shape
        .pieces()
        .into_iter()
        .map(|s| {
            let picks = Picks::of(picks_near(&s, arc, picked).iter().map(|p| p.z));
            (s, picks)
        })
        .collect()
}

/// The `picked` points in `piece` of a boundary, or on its edge.
fn picks_near(piece: &Region, arc: f64, picked: &[DVec3]) -> Vec<DVec3> {
    let near = piece.offset(arc.max(1e-3), arc);
    picked
        .iter()
        .filter(|p| near.contains(p.truncate()))
        .copied()
        .collect()
}

/// Whether the tool, `radius` across from its axis, fits into `floor`, picked
/// for a pocket cut in `areas`, whose own bottom is `bottom`: whether its
/// centre stands over the floor at that depth, or it cuts most of the floor
/// from beside it. Corners it leaves, as round a tool as it is, are no reason
/// to say it does not fit; a floor narrower than it is.
pub fn fits_floor(
    floor: &Region,
    bottom: f64,
    areas: &[Area],
    radius: f64,
    arc: f64,
) -> Result<bool, StrategyError> {
    let mut cut = Vec::new();
    for area in areas {
        if area.bottom > bottom + 2.0 * arc {
            continue;
        }
        let reach = area.region.bounds().map(|(lo, hi)| {
            let room = DVec2::splat(radius + arc);
            (lo - room, hi + room)
        });
        if !overlapping(reach, floor.bounds()) {
            continue;
        }
        if area.region.intersection(floor)?.area() > 1e-9 {
            return Ok(true);
        }
        cut.push(area.region.offset(radius, arc).intersection(floor)?);
    }
    Ok(Region::union_all(&cut)?.area() >= 0.5 * floor.area())
}

/// A profile round each area's rings, `side` of the boundary they came from,
/// each ring all the way down before the next.
pub fn profile(
    areas: &[Area],
    side: ProfileSide,
    params: &PlanarParams,
) -> Result<(RatedPath, PlanarReport), StrategyError> {
    check_params(params, areas)?;
    let mut report = PlanarReport::default();
    // Outside, what is kept is the side the region is on: the left of a ring as
    // the region winds it. Inside or on it, the right.
    let kept_left = side == ProfileSide::Outside;
    let reverse = kept_left == params.kept_on_right;
    // On the outline, the part is on neither side to read the grain by.
    let walls = params
        .walls
        .filter(|_| side != ProfileSide::On)
        .map(|w| (w, kept_left != reverse));
    let mut rings: Vec<(Ring, Vec<f64>, usize)> = Vec::new();
    // Each ring's passes off its wall, where it has finishing passes.
    let mut finishing: Vec<Option<OffWall>> = Vec::new();
    let finish = params.finishing.filter(|_| side != ProfileSide::On);
    for (i, area) in areas.iter().enumerate() {
        let levels = even_levels(area.top, area.bottom, params.stepdown)?;
        if levels.is_empty() {
            report.too_shallow += 1;
            continue;
        }
        report.areas += 1;
        report.levels = report.levels.max(levels.len() as u64);
        let mut off = match finish {
            Some(f) => off_walls(area, side, &f, params, reverse)
                .into_iter()
                .map(Some)
                .collect(),
            None => vec![None; area.rings.len()],
        };
        finishing.append(&mut off);
        for ring in &area.rings {
            rings.push((wound(ring, reverse), levels.clone(), i));
        }
    }

    // Where a lead may go: the waste beside the rings, outside every area for a
    // profile outside its boundary, inside its own area for one inside. A
    // groove on the boundary has waste on neither side it can be sure of, so
    // has no leads. A point well outside an area's bounds is not in it.
    let bounds: Vec<Option<Bounds>> = areas.iter().map(|a| a.region.bounds()).collect();
    let within = |area: usize, p: DVec2| {
        bounds.get(area).copied().flatten().is_some_and(|(lo, hi)| {
            p.cmpge(lo - DVec2::splat(OUTSIDE)).all() && p.cmple(hi + DVec2::splat(OUTSIDE)).all()
        }) && areas.get(area).is_some_and(|a| a.region.contains(p))
    };
    let waste = |area: usize, p: DVec2| match side {
        ProfileSide::Outside => (0..areas.len()).all(|a| !within(a, p)),
        ProfileSide::Inside => within(area, p),
        ProfileSide::On => false,
    };

    let mut path = RatedPath::new();
    let mut at: Option<DVec2> = None;
    let points: Vec<Vec<DVec2>> = rings.iter().map(|(r, ..)| r.points(params.arc)).collect();
    let loops: Vec<&[DVec2]> = points.iter().map(Vec::as_slice).collect();
    let hand = profile_hand(side, params);
    for i in inside_first(&loops) {
        let Some((ring, levels, area)) = rings.get(i) else {
            continue;
        };
        if let (Some(Some(off)), Some(f)) = (finishing.get(i), finish) {
            let asked = params.leads;
            let fit = lead_fit(asked, params, |p| waste(*area, p));
            let ring = Finished {
                off,
                levels,
                area: *area,
                hand,
                repeat: f.repeat,
                asked: asked.is_some(),
                walls,
            };
            let waste = |p: DVec2| waste(*area, p);
            at = ring.cut(areas, params, (&fit, &waste), at, &mut report, &mut path)?;
            continue;
        }
        let ring = started(ring, at, walls.as_ref(), params.radius);
        report.rings += 1;
        // The waste is on the side away from what is kept: the left, when what
        // is kept is on the right. A lead joins a ring where it runs smoothly
        // on: where the ring starts at a corner, or has no room for a lead there,
        // it starts instead halfway along its longest span.
        let asked = params.leads.filter(|_| side != ProfileSide::On);
        let fit = lead_fit(asked, params, |p| waste(*area, p));
        let (ring, leads) = fitted_leads(ring, asked.is_some(), &fit, &mut report);
        // Ramped down round and round, it cuts nothing first.
        let (first, read) = match walls.as_ref().filter(|_| params.spiral.is_none()) {
            Some(w) => first_cuts(&ring, w, params, |p| waste(*area, p)),
            None => (Vec::new(), WallCount::default()),
        };
        // Ramped down round and round from above the top: at no one level.
        let spiralled = Facts {
            lay: Some(Lay::Other),
            hand,
            target: u32::try_from(*area).ok(),
            ..Facts::none()
        };
        if let (Some(spiral), Some(area)) = (params.spiral, areas.get(*area)) {
            let end = emit_spiral(
                &ring,
                area.top,
                levels,
                Rate::CUT,
                &spiral,
                leads.as_ref(),
                &fit,
                spiralled,
                &mut path,
            )?;
            report.passes += levels.len() as u64;
            at = Some(end);
            continue;
        }
        for &z in levels {
            report.walls += read;
            report.passes +=
                cut_first(&first, z, Rate::CUT, ring_facts(z, hand, *area), &mut path)?;
            emit(
                &ring,
                z,
                Rate::CUT,
                leads.as_ref(),
                ring_facts(z, hand, *area),
                &mut path,
            )?;
            report.passes += 1;
        }
        // The next ring starts nearest where this one's lead left the tool.
        at = leads
            .as_ref()
            .and_then(RingLeads::end)
            .or(Some(ring.start()));
    }
    Ok((path, report))
}

/// A profile ring's passes off its wall, where it has finishing passes
/// ([`WallFinish`]): what is cut first, all their stepovers out into the
/// waste, then each finishing pass, the outermost first, with its feed, the
/// last at the wall. Each may be several rings, or none, where moving the
/// rings out into the waste joins or loses some.
#[derive(Debug, Clone, Default)]
struct OffWall {
    rough: Vec<Ring>,
    finish: Vec<(Vec<Ring>, Rate)>,
}

/// The passes off the wall of each of `area`'s rings, a profile `side` of its
/// outline with finishing passes `f`, each ring wound by `reverse`: the
/// area's region moved out into the waste by each stepover, as a pocket's is
/// moved in, so passes beside two walls never come nearer either than they
/// are moved; each ring of it given to the wall ring it lies nearest.
fn off_walls(
    area: &Area,
    side: ProfileSide,
    f: &WallFinish,
    params: &PlanarParams,
    reverse: bool,
) -> Vec<OffWall> {
    // Outside the outline the waste is outward of the region; inside it,
    // inward.
    let out = if side == ProfileSide::Outside {
        1.0
    } else {
        -1.0
    };
    let close = beside_ring(params.arc);
    let mut walls = vec![OffWall::default(); area.rings.len()];
    for k in (0..=f.passes).rev() {
        let by_wall: Vec<Vec<Ring>> = if k == 0 {
            area.rings.iter().map(|r| vec![wound(r, reverse)]).collect()
        } else {
            let d = out * f64::from(k) * f.stepover;
            let region = area.region.offset(d, params.arc);
            let mut by_wall = vec![Vec::new(); area.rings.len()];
            for ring in exact_rings(&region, &moved(&area.rings, d), close) {
                let start = ring.start();
                let nearest = area
                    .rings
                    .iter()
                    .map(|w| w.distance_to(start))
                    .enumerate()
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(j, _)| j);
                if let Some(rings) = nearest.and_then(|j| by_wall.get_mut(j)) {
                    rings.push(wound(&ring, reverse));
                }
            }
            by_wall
        };
        for (wall, rings) in walls.iter_mut().zip(by_wall) {
            if k == f.passes {
                wall.rough = rings;
            } else if !rings.is_empty() {
                let feed = if k == 0 { Rate::FINISHING } else { Rate::CUT };
                wall.finish.push((rings, feed));
            }
        }
    }
    walls
}

/// A profile ring with finishing passes, as it is cut: at each level its
/// rough rings, then its finishing passes, the outermost first, the last at
/// the wall at the finishing feed and twice where `repeat`; ramped into, its
/// rough rings each in one spiral down, then the finishing passes at each
/// level. Each ring is started, and its leads fitted, once, as a profile's
/// ring is, and cut so at every level.
struct Finished<'a> {
    off: &'a OffWall,
    levels: &'a [f64],
    area: usize,
    hand: Option<Hand>,
    repeat: bool,
    /// Whether leads were asked for.
    asked: bool,
    /// How its rings read the grain, and whether the part is on their left.
    walls: Option<(WallGrain, bool)>,
}

/// One ring of a profile's passes off its wall, started and its leads
/// fitted, with its feed and whether it is cut twice, and the faces of it
/// cut first.
struct OffPass {
    ring: Ring,
    leads: Option<RingLeads>,
    feed: Rate,
    twice: bool,
    first: Vec<Vec<DVec2>>,
    /// What reading it against the grain came to, at one level.
    read: WallCount,
}

impl Finished<'_> {
    /// Its passes cut into `path` from where the tool is, `at`: where the
    /// tool is after.
    fn cut(
        &self,
        areas: &[Area],
        params: &PlanarParams,
        (fit, waste): (
            &impl Fn(&Ring) -> Option<RingLeads>,
            &impl Fn(DVec2) -> bool,
        ),
        at: Option<DVec2>,
        report: &mut PlanarReport,
        path: &mut RatedPath,
    ) -> Result<Option<DVec2>, StrategyError> {
        // Each ring started nearest where the one before it left the tool,
        // or on long grain where it reads the grain.
        let mut from = at;
        let walls = self.walls.as_ref();
        // Only the passes at the walls cut faces first: the rough rings are
        // off them, and may be ramped down round and round.
        let mut pass =
            |ring: &Ring, feed: Rate, (twice, at_wall): (bool, bool), report: &mut PlanarReport| {
                let ring = started(ring, from, walls, params.radius);
                let (ring, leads) = fitted_leads(ring, self.asked, fit, report);
                from = leads
                    .as_ref()
                    .and_then(RingLeads::end)
                    .or(Some(ring.start()));
                report.rings += 1;
                let (first, read) = match walls.filter(|_| at_wall) {
                    Some(w) => first_cuts(&ring, w, params, waste),
                    None => (Vec::new(), WallCount::default()),
                };
                OffPass {
                    ring,
                    leads,
                    feed,
                    twice,
                    first,
                    read,
                }
            };
        let rough: Vec<OffPass> = self
            .off
            .rough
            .iter()
            .map(|r| pass(r, Rate::CUT, (false, false), report))
            .collect();
        let count = self.off.finish.len();
        let mut finish: Vec<OffPass> = Vec::new();
        for (k, (rings, feed)) in self.off.finish.iter().enumerate() {
            let last = k + 1 == count;
            let twice = self.repeat && last;
            finish.extend(rings.iter().map(|r| pass(r, *feed, (twice, last), report)));
        }
        let mut at = at;
        match (params.spiral, areas.get(self.area)) {
            (Some(spiral), Some(area)) => {
                let spiralled = Facts {
                    lay: Some(Lay::Other),
                    hand: self.hand,
                    target: u32::try_from(self.area).ok(),
                    ..Facts::none()
                };
                for p in &rough {
                    let end = emit_spiral(
                        &p.ring,
                        area.top,
                        self.levels,
                        p.feed,
                        &spiral,
                        p.leads.as_ref(),
                        fit,
                        spiralled,
                        path,
                    )?;
                    report.passes += self.levels.len() as u64;
                    at = Some(end);
                }
                for &z in self.levels {
                    at = self.round(&finish, z, report, path)?.or(at);
                }
            }
            _ => {
                for &z in self.levels {
                    at = self.round(&rough, z, report, path)?.or(at);
                    at = self.round(&finish, z, report, path)?.or(at);
                }
            }
        }
        Ok(at)
    }

    /// `passes` cut at level `z`, each once round, on and off along its
    /// leads; one cut `twice` goes round again between, on before the first
    /// time and off after the second. Where the last leaves the tool.
    fn round(
        &self,
        passes: &[OffPass],
        z: f64,
        report: &mut PlanarReport,
        path: &mut RatedPath,
    ) -> Result<Option<DVec2>, StrategyError> {
        let mut at = None;
        for p in passes {
            report.walls += p.read;
            report.passes += cut_first(
                &p.first,
                z,
                p.feed,
                ring_facts(z, self.hand, self.area),
                path,
            )?;
            let times = if p.twice { 2 } else { 1 };
            for time in 0..times {
                let leads = p.leads.as_ref().map(|l| RingLeads {
                    start: if time == 0 { l.start } else { p.ring.start() },
                    lead_in: if time == 0 {
                        l.lead_in.clone()
                    } else {
                        Vec::new()
                    },
                    lead_out: if time + 1 == times {
                        l.lead_out.clone()
                    } else {
                        Vec::new()
                    },
                });
                let facts = ring_facts(z, self.hand, self.area);
                emit(&p.ring, z, p.feed, leads.as_ref(), facts, path)?;
                report.passes += 1;
            }
            at = p
                .leads
                .as_ref()
                .and_then(RingLeads::end)
                .or(Some(p.ring.start()));
        }
        Ok(at)
    }
}

/// Points along a lead's `span` from `from`, its end last, close enough
/// together to say whether it stays in the waste.
fn samples(span: &Span, from: DVec2) -> Vec<DVec2> {
    match *span {
        Span::Line { to } => (1..=4).map(|k| from.lerp(to, f64::from(k) / 4.0)).collect(),
        Span::Arc { to, centre, sweep } => {
            let steps = arc_steps(sweep);
            let r0 = from - centre;
            let mut out: Vec<DVec2> = (1..steps)
                .map(|k| {
                    let a = sweep * f64::from(k) / f64::from(steps);
                    centre + DVec2::from_angle(a).rotate(r0)
                })
                .collect();
            out.push(to);
            out
        }
    }
}

/// How a profile comes onto a ring and goes off it, seen from above: from
/// `start`, along `lead_in` to the ring's start, and from there along
/// `lead_out`.
#[derive(Debug, Clone, PartialEq)]
struct RingLeads {
    start: DVec2,
    lead_in: Vec<Span>,
    lead_out: Vec<Span>,
}

impl RingLeads {
    /// Where the lead-out ends.
    fn end(&self) -> Option<DVec2> {
        self.lead_out.last().map(Span::to)
    }
}

/// How near a ring a point may be and still be beside it: the regions are
/// the clipping's, out by up to the arc tolerance `arc` round the exact rings.
fn beside_ring(arc: f64) -> f64 {
    2.0 * arc + 1e-3
}

/// Leads of the shape `asked` for, if any, onto and off a ring, in what
/// `waste` says is waste or beside the ring on the waste's side: on the other,
/// the tool would cut the wall, however near the ring.
fn lead_fit<'a>(
    asked: Option<LeadArc>,
    params: &'a PlanarParams,
    waste: impl Fn(DVec2) -> bool + 'a,
) -> impl Fn(&Ring) -> Option<RingLeads> + 'a {
    let beside = beside_ring(params.arc);
    let left = params.kept_on_right;
    move |r: &Ring| {
        asked.and_then(|l| {
            leads_for(r, l, left, |p| {
                let off = r.left_by(p) * if left { 1.0 } else { -1.0 };
                waste(p) || (-1e-6..=beside).contains(&off)
            })
        })
    }
}

/// `ring`, and the leads onto and off it that `fit` finds, where they are
/// `asked` for. A lead joins a ring where it runs smoothly on: where the ring
/// starts at a corner, or has no room for a lead there, it starts instead
/// halfway along its longest span. A ring asked for leads that has no room
/// for them is counted in `report`.
fn fitted_leads(
    mut ring: Ring,
    asked: bool,
    fit: &impl Fn(&Ring) -> Option<RingLeads>,
    report: &mut PlanarReport,
) -> (Ring, Option<RingLeads>) {
    if !asked {
        return (ring, None);
    }
    if ring.starts_at_corner() {
        ring = ring.longest_middle();
    }
    let mut leads = fit(&ring);
    if leads.is_none() {
        let middle = ring.longest_middle();
        leads = fit(&middle);
        if leads.is_some() {
            ring = middle;
        }
    }
    if leads.is_none() {
        report.no_room_to_lead += 1;
    }
    (ring, leads)
}

/// The lead onto the start of closed `ring` and off its end: a
/// straight, then a level arc of `lead` tangent to the ring, on its left when
/// `left`, else its right; and off it the same, mirrored. The largest of the
/// arc's radius, its half and its quarter whose lead stays in the waste, as
/// `waste` says; `None` where none does.
fn leads_for(
    ring: &Ring,
    lead: LeadArc,
    left: bool,
    waste: impl Fn(DVec2) -> bool,
) -> Option<RingLeads> {
    let start = ring.start();
    // The way the ring leaves its start, and the way it comes back to it.
    let into = ring.start_tangent().try_normalize()?;
    let back = ring.end_tangent().try_normalize()?;
    let aside = |t: DVec2| if left { t.perp() } else { -t.perp() };
    // Turning towards the waste on the left is turning counter-clockwise.
    let turn = if left { lead.sweep } else { -lead.sweep };
    [1.0, 0.5, 0.25].into_iter().find_map(|k| {
        let r = lead.radius * k;
        let straight = lead.straight * k;
        // In: round an arc from the waste onto the start, heading along `into`.
        // Angle `a` back from the start is at centre − n·r·cos a − t·r·sin a.
        let n = aside(into);
        let far = start + n * r * (1.0 - lead.sweep.cos()) - into * r * lead.sweep.sin();
        let heading = (into * lead.sweep.cos() - n * lead.sweep.sin()).normalize_or_zero();
        let arc_in = Span::Arc {
            to: start,
            centre: start + n * r,
            sweep: turn,
        };
        let (lead_start, lead_in) = if straight > 0.0 {
            (
                far - heading * straight,
                vec![Span::Line { to: far }, arc_in],
            )
        } else {
            (far, vec![arc_in])
        };
        // Out: on along `back`, round an arc away into the waste.
        let n = aside(back);
        let far = start + n * r * (1.0 - lead.sweep.cos()) + back * r * lead.sweep.sin();
        let heading = (back * lead.sweep.cos() + n * lead.sweep.sin()).normalize_or_zero();
        let mut lead_out = vec![Span::Arc {
            to: far,
            centre: start + n * r,
            sweep: turn,
        }];
        if straight > 0.0 {
            lead_out.push(Span::Line {
                to: far + heading * straight,
            });
        }
        let mut along = vec![lead_start];
        let mut at = lead_start;
        for span in lead_in.iter().chain(&lead_out) {
            along.extend(samples(span, at));
            at = span.to();
        }
        // The ring's start itself is on the ring, not beside it.
        let clear = along
            .iter()
            .filter(|p| p.distance(start) > 1e-9)
            .all(|p| waste(*p));
        clear.then_some(RingLeads {
            start: lead_start,
            lead_in,
            lead_out,
        })
    })
}

/// How many chords an arc turning `sweep` radians is drawn in: one every five
/// degrees or so, at least two.
fn arc_steps(sweep: f64) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (sweep.abs() / 5f64.to_radians()).ceil().clamp(2.0, 72.0) as u32;
    n
}

/// Each area cleared from its middle out to its walls, level by level down to its
/// floor, area after area.
///
/// `kept`, where it has an area's index, is where the setup's fixtures keep the
/// tool's centre out of that area at its floor. The clearing goes round it, up
/// to its edge; the finishing passes are the area's own along its walls, those
/// it breaks cut as the stretches of them outside it, so none is laid along a
/// fixture. An area it takes none of is cut as though it were not there.
pub fn pocket(
    areas: &[Area],
    kept: &[Region],
    params: &PlanarParams,
) -> Result<(RatedPath, PlanarReport), StrategyError> {
    check_params(params, areas)?;
    let mut report = PlanarReport::default();
    // The material kept, the wall, is outward of every ring: on the right of a
    // ring as the region winds it.
    let reverse = !params.kept_on_right;
    // Each area's rings, from its middle out, with its levels.
    let mut cleared: Vec<PocketArea> = Vec::new();
    for (index, area) in areas.iter().enumerate() {
        let levels = even_levels(area.top, area.bottom, params.stepdown)?;
        if levels.is_empty() {
            report.too_shallow += 1;
            continue;
        }
        // What the fixtures take of it, if anything, and where the tool may be
        // beside its walls: outside that.
        let kept = match kept.get(index) {
            Some(k) if meets(&area.region, k)? => Some(k),
            _ => None,
        };
        // What the clearing leaves the finishing passes: their stepovers.
        let close = beside_ring(params.arc);
        let room = kept
            .map(|k| area.region.offset(close, params.arc).difference(k))
            .transpose()?;
        let inset = |d: f64| {
            let region = area.region.offset(-d, params.arc);
            let rings = exact_rings(&region, &moved(&area.rings, -d), close);
            (region, rings)
        };
        let finish: Vec<(Vec<WallPass>, Rate)> = match params.finishing {
            None => Vec::new(),
            Some(f) => {
                let mut finish = Vec::new();
                for j in (0..f.passes).rev() {
                    let (_, rings) = inset(f64::from(j) * f.stepover);
                    let feed = if j == 0 { Rate::FINISHING } else { Rate::CUT };
                    let rings: Vec<Ring> = rings.iter().map(|r| wound(r, reverse)).collect();
                    let passes = wall_passes(rings, room.as_ref(), params.arc)?;
                    if !passes.is_empty() {
                        finish.push((passes, feed));
                    }
                }
                finish
            }
        };
        let rough = match params.finishing {
            Some(f) => {
                let (region, rings) = inset(f64::from(f.passes) * f.stepover);
                Area {
                    region,
                    rings,
                    ..area.clone()
                }
            }
            None => area.clone(),
        };
        let rings: Vec<RingSet> = match kept {
            Some(k) => rough
                .outside(k, params.arc)?
                .iter()
                .map(|piece| middle_out(piece, params, reverse))
                .collect::<Result<Vec<_>, _>>()?
                .concat(),
            None => middle_out(&rough, params, reverse)?,
        };
        if rings.is_empty() && finish.is_empty() {
            continue;
        }
        report.areas += 1;
        report.levels = report.levels.max(levels.len() as u64);
        report.rings += rings.iter().map(|r| r.len() as u64).sum::<u64>();
        let sets: Vec<Vec<(Ring, Vec<DVec2>)>> = rings
            .into_iter()
            .map(|set| {
                set.into_iter()
                    .map(|r| {
                        let points = r.points(params.arc);
                        (r, points)
                    })
                    .collect()
            })
            .collect();
        let middle = sets
            .first()
            .map(|set| set.iter().flat_map(|(_, p)| p.iter().copied()).collect())
            .or_else(|| {
                finish
                    .first()
                    .map(|(passes, _)| passes.iter().flat_map(|p| p.points(params.arc)).collect())
            })
            .unwrap_or_default();
        report.rings += finish.iter().map(|(r, _)| r.len() as u64).sum::<u64>();
        cleared.push(PocketArea {
            sets,
            middle,
            levels,
            finish,
            index,
            kept: kept.cloned(),
        });
    }

    let mut path = RatedPath::new();
    let mut at: Option<DVec2> = None;
    let mut left: Vec<usize> = (0..cleared.len()).collect();
    // The nearest area next, by where its middle is first cut, of those not
    // under one still to be cut.
    let index = |i: usize| cleared.get(i).map(|a| a.index);
    loop {
        let waits: Vec<bool> = (0..cleared.len())
            .map(|i| {
                let over = index(i).and_then(|k| areas.get(k)).and_then(|a| a.under);
                over.is_some() && left.iter().any(|&j| index(j) == over)
            })
            .collect();
        let Some(i) = take_nearest(&mut left, |&i| {
            if waits.get(i).copied().unwrap_or(false) {
                return f64::INFINITY;
            }
            ring_distance(cleared.get(i).map(|a| a.middle.as_slice()), at)
        }) else {
            break;
        };
        let Some(area) = cleared.get(i) else {
            continue;
        };
        for &z in &area.levels {
            for set in &area.sets {
                let mut todo: Vec<usize> = (0..set.len()).collect();
                while let Some(k) = take_nearest(&mut todo, |&j| {
                    ring_distance(set.get(j).map(|(_, p)| p.as_slice()), at)
                }) {
                    let Some((ring, _)) = set.get(k) else {
                        continue;
                    };
                    let ring = at.map_or_else(|| ring.clone(), |p| ring.starting_near(p));
                    let facts = ring_facts(z, Some(pocket_hand(params)), area.index);
                    emit(&ring, z, Rate::CUT, None, facts, &mut path)?;
                    report.passes += 1;
                    at = Some(ring.start());
                }
            }
            at = finish_walls(area, areas, z, params, at, &mut report, &mut path)?;
        }
    }
    Ok((path, report))
}

/// A pocket area's finishing passes at level `z`, from where the tool is at:
/// each pass's rings nearest first, the innermost pass first, the last at the
/// walls at the finishing feed, and twice if asked. Leads onto the first pass
/// and off the last, where they fit in what is cleared. Where the tool is
/// after.
fn finish_walls(
    area: &PocketArea,
    areas: &[Area],
    z: f64,
    params: &PlanarParams,
    mut at: Option<DVec2>,
    report: &mut PlanarReport,
    path: &mut RatedPath,
) -> Result<Option<DVec2>, StrategyError> {
    let Some(f) = params.finishing else {
        return Ok(at);
    };
    let Some(own) = areas.get(area.index) else {
        return Ok(at);
    };
    let count = area.finish.len();
    for (k, (passes, feed)) in area.finish.iter().enumerate() {
        let (first, last) = (k == 0, k + 1 == count);
        let mut todo: Vec<usize> = (0..passes.len()).collect();
        let points: Vec<Vec<DVec2>> = passes.iter().map(|p| p.points(params.arc)).collect();
        while let Some(j) = take_nearest(&mut todo, |&j| match passes.get(j) {
            Some(WallPass::Stretch(s)) => distance(s.first().copied(), at),
            _ => ring_distance(points.get(j).map(Vec::as_slice), at),
        }) {
            let ring = match passes.get(j) {
                Some(WallPass::Ring(ring)) => ring,
                Some(WallPass::Stretch(stretch)) => {
                    // A wall a fixture breaks: along it, from where it comes
                    // out from the fixture's clearance to where it goes back.
                    let times = if last && f.repeat { 2 } else { 1 };
                    for _ in 0..times {
                        let facts = Facts {
                            closed: Some(false),
                            ..ring_facts(z, Some(pocket_hand(params)), area.index)
                        };
                        emit_stretch(stretch, z, *feed, facts, path)?;
                        report.passes += 1;
                    }
                    at = stretch.last().copied().or(at);
                    continue;
                }
                None => continue,
            };
            let ring = at.map_or_else(|| ring.clone(), |p| ring.starting_near(p));
            // On along a lead to the first pass and off along one from the
            // last, in the area cleared, as the profile's, and never where a
            // fixture keeps the tool out.
            let asked = params.leads.filter(|_| first || last);
            let fit = lead_fit(asked, params, |p| {
                own.region.contains(p) && area.kept.as_ref().is_none_or(|k| !k.contains(p))
            });
            let (ring, leads) = fitted_leads(ring, asked.is_some(), &fit, report);
            let leads = leads.map(|l| RingLeads {
                start: if first { l.start } else { ring.start() },
                lead_in: if first { l.lead_in } else { Vec::new() },
                lead_out: if last { l.lead_out } else { Vec::new() },
            });
            let times = if last && f.repeat { 2 } else { 1 };
            for time in 0..times {
                // A repeat comes back round without leading on again.
                let leads = leads.as_ref().map(|l| RingLeads {
                    start: if time == 0 { l.start } else { ring.start() },
                    lead_in: if time == 0 {
                        l.lead_in.clone()
                    } else {
                        Vec::new()
                    },
                    lead_out: if time + 1 == times {
                        l.lead_out.clone()
                    } else {
                        Vec::new()
                    },
                });
                let facts = ring_facts(z, Some(pocket_hand(params)), area.index);
                emit(&ring, z, *feed, leads.as_ref(), facts, path)?;
                report.passes += 1;
            }
            at = leads
                .as_ref()
                .and_then(RingLeads::end)
                .or(Some(ring.start()));
        }
    }
    Ok(at)
}

/// A pocket's area to clear: its rings from the middle out, each with its
/// points drawn once; the middle ones' points all together, as one; and its
/// levels.
struct PocketArea {
    sets: Vec<Vec<(Ring, Vec<DVec2>)>>,
    middle: Vec<DVec2>,
    levels: Vec<f64>,
    /// Its finishing passes, the innermost first, each with its feed.
    finish: Vec<(Vec<WallPass>, Rate)>,
    /// Which of the areas it is.
    index: usize,
    /// Where the setup's fixtures keep the tool's centre out of it, if they
    /// take any of it.
    kept: Option<Region>,
}

/// A finishing pass along a pocket's wall: the whole ring, or, where a
/// setup's fixture keeps the tool from some of it, a stretch of it outside
/// that, open, running the way the ring runs.
#[derive(Debug, Clone)]
enum WallPass {
    Ring(Ring),
    Stretch(Vec<DVec2>),
}

impl WallPass {
    /// Its points, a ring's drawn to `arc`.
    fn points(&self, arc: f64) -> Vec<DVec2> {
        match self {
            Self::Ring(r) => r.points(arc),
            Self::Stretch(s) => s.clone(),
        }
    }
}

/// `rings`, a pocket's walls, as finishing passes: each whole where `room`,
/// where the tool may be beside them, has all of it or there is no `room`,
/// else the stretches of it in `room`.
fn wall_passes(
    rings: Vec<Ring>,
    room: Option<&Region>,
    arc: f64,
) -> Result<Vec<WallPass>, StrategyError> {
    let Some(room) = room else {
        return Ok(rings.into_iter().map(WallPass::Ring).collect());
    };
    let mut out = Vec::new();
    for ring in rings {
        let lines = [(ring.points(arc), true)];
        let stretches = room.clip_lines(&lines)?;
        if let [(_, true)] = stretches.as_slice() {
            out.push(WallPass::Ring(ring));
            continue;
        }
        out.extend(
            stretches
                .into_iter()
                .filter(|(s, _)| s.len() >= 2)
                .map(|(s, _)| WallPass::Stretch(s)),
        );
    }
    Ok(out)
}

/// An open stretch of a wall cut at height `z`, a pass that `facts` says what
/// it is: a link to its start, then along it.
fn emit_stretch(
    stretch: &[DVec2],
    z: f64,
    feed: Rate,
    facts: Facts,
    path: &mut RatedPath,
) -> Result<(), StrategyError> {
    let Some((start, rest)) = stretch.split_first() else {
        return Ok(());
    };
    path.link_to(dvec3(start.x, start.y, z), feed, facts)?;
    for p in rest {
        path.feed_to(dvec3(p.x, p.y, z), MoveRole::Cut, feed)?;
    }
    Ok(())
}

fn check_params(params: &PlanarParams, areas: &[Area]) -> Result<(), StrategyError> {
    if let Some(d) = params.stepdown {
        check("stepdown", d)?;
    }
    check("stepover", params.stepover)?;
    check("arc tolerance", params.arc)?;
    check("tool radius", params.radius)?;
    if let Some(s) = &params.spiral {
        // Steeper than level and short of straight down, or the laps down a
        // ring are endless or none.
        if !(s.angle > 0.0 && s.angle < std::f64::consts::FRAC_PI_2) {
            return Err(StrategyError::BadParameter {
                name: "ramp angle",
                value: s.angle,
            });
        }
        if let Some(most) = s.most {
            check("ramp stepdown", most)?;
        }
        at_least_zero("ramp above", s.above)?;
    }
    if let Some(l) = &params.leads {
        l.check()?;
    }
    if let Some(f) = &params.finishing {
        check("finishing stepover", f.stepover)?;
    }
    if let Some(a) = areas.iter().find(|a| !a.top.is_finite()) {
        return Err(StrategyError::BadParameter {
            name: "top",
            value: a.top,
        });
    }
    Ok(())
}

/// The rings the same distance in from a pocket's walls.
type RingSet = Vec<Ring>;

/// A pocket's rings, grouped by how far in they are and from the middle out: each
/// an offset of the area inward by a whole number of stepovers, and where the
/// tool round one of them and the next further in would leave some standing
/// between them, a ring round that ([`left_between`]). Each follows the area's
/// own rings exactly where it is the same shape.
fn middle_out(
    area: &Area,
    params: &PlanarParams,
    reverse: bool,
) -> Result<Vec<RingSet>, StrategyError> {
    let close = beside_ring(params.arc);
    let wind = |region: &Region, along: &[Ring]| -> RingSet {
        exact_rings(region, along, close)
            .iter()
            .map(|c| wound(c, reverse))
            .collect()
    };
    let inset = |k: u32| {
        let delta = -f64::from(k) * params.stepover;
        (area.region.offset(delta, params.arc), delta)
    };
    let mut sets: Vec<RingSet> = Vec::new();
    let mut at = inset(0);
    // Bounded: an area cannot take more rings than its extent over the step, and
    // the loop stops as soon as an offset leaves nothing.
    for k in 1..10_000u32 {
        let (region, delta) = at;
        if region.is_empty() {
            break;
        }
        let next = inset(k);
        sets.push(wind(&region, &moved(&area.rings, delta)));
        let left = left_between(&region, &next.0, params)?;
        if !left.is_empty() {
            sets.push(wind(&left, &[]));
        }
        at = next;
    }
    sets.reverse();
    Ok(sets)
}

/// What the tool going round the edges of `outer` and then round those of
/// `inner`, what is a stepover further in, leaves standing between them: with
/// a stepover more than its radius, the middle of a place too narrow for a
/// ring further in. Nowhere further across than the tool, as it is less than
/// a stepover from the edges of `outer`, so the tool round it clears it.
fn left_between(
    outer: &Region,
    inner: &Region,
    params: &PlanarParams,
) -> Result<Region, StrategyError> {
    let middle = outer.offset(-params.radius, params.arc);
    if middle.is_empty() {
        return Ok(middle);
    }
    // But for what the arcs they are drawn with may be out by.
    Ok(middle
        .difference(&inner.offset(params.radius, params.arc))?
        .offset(-params.arc, params.arc))
}

/// A ring as its region winds it, or the other way round.
fn wound(ring: &Ring, reverse: bool) -> Ring {
    if reverse {
        ring.reversed()
    } else {
        ring.clone()
    }
}

/// The order to cut closed `rings` in: never one before every ring inside it, and
/// of those that may go next, the nearest to where the last one started and
/// ended. Ties go to the earlier ring.
fn inside_first(rings: &[&[DVec2]]) -> Vec<usize> {
    let filled: Vec<Option<(Region, Option<Bounds>)>> = rings
        .iter()
        .map(|r| {
            let region = Region::new(vec![Contour::new(r.to_vec())?]);
            let bounds = region.bounds();
            Some((region, bounds))
        })
        .collect();
    // For each ring, the rings inside it.
    let inside: Vec<Vec<usize>> = filled
        .iter()
        .enumerate()
        .map(|(i, outer)| {
            let Some((outer, bounds)) = outer else {
                return Vec::new();
            };
            rings
                .iter()
                .enumerate()
                .filter(|&(j, r)| {
                    j != i
                        && filled.get(j).and_then(Option::as_ref).is_some_and(|inner| {
                            overlapping(*bounds, inner.1)
                                && r.first().is_some_and(|&p| outer.contains(p))
                        })
                })
                .map(|(j, _)| j)
                .collect()
        })
        .collect();
    let mut done = vec![false; rings.len()];
    let mut order = Vec::with_capacity(rings.len());
    let mut at: Option<DVec2> = None;
    while order.len() < rings.len() {
        let ready: Vec<usize> = (0..rings.len())
            .filter(|&i| {
                !done.get(i).copied().unwrap_or(true)
                    && inside
                        .get(i)
                        .is_some_and(|js| js.iter().all(|&j| done.get(j).copied().unwrap_or(true)))
            })
            .collect();
        // Rings cannot each lie inside the other, but should rounding say they
        // do, the rest go in order rather than never.
        let ready = if ready.is_empty() {
            (0..rings.len())
                .filter(|&i| !done.get(i).copied().unwrap_or(true))
                .take(1)
                .collect()
        } else {
            ready
        };
        let i = ready
            .get(nearest(&ready, |&i| {
                ring_distance(rings.get(i).copied(), at)
            }))
            .copied()
            .unwrap_or(0);
        if let Some(d) = done.get_mut(i) {
            *d = true;
        }
        order.push(i);
        at = rings.get(i).and_then(|r| nearest_point(r, at?)).or(at);
    }
    order
}

/// How far the tool at `at` is from where closed `ring` comes nearest it: from
/// nowhere every ring is as near, and a ring with no points is as far as can be.
fn ring_distance(ring: Option<&[DVec2]>, at: Option<DVec2>) -> f64 {
    distance(ring.zip(at).and_then(|(r, a)| nearest_point(r, a)), at)
}

/// The point of closed ring `ring` nearest `at`.
fn nearest_point(ring: &[DVec2], at: DVec2) -> Option<DVec2> {
    let mut best: Option<(DVec2, f64)> = None;
    for (a, b) in camcraft_geom::contour::closed_edges(ring) {
        let ab = b - a;
        let t = if ab.length_squared() > 0.0 {
            ((at - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let p = a + ab * t;
        let d = p.distance_squared(at);
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((p, d));
        }
    }
    best.map(|(p, _)| p)
}

/// A ring ramped into, cut as one pass: onto the ring along
/// the lead-in, `above` its `top`; down along it, in the direction it cuts, to
/// the first level; once round there, from where the ramp reached it; straight
/// on down to the next, and so on; and off along a lead from where the last lap
/// ends, `fit` there. Never up, nor off and on again, between. Where it ends.
#[allow(clippy::too_many_arguments)]
fn emit_spiral(
    ring: &Ring,
    top: f64,
    levels: &[f64],
    feed: Rate,
    spiral: &Spiral,
    leads: Option<&RingLeads>,
    fit: &impl Fn(&Ring) -> Option<RingLeads>,
    facts: Facts,
    path: &mut RatedPath,
) -> Result<DVec2, StrategyError> {
    let z0 = top + spiral.above;
    let at = |p: DVec2, z: f64| dvec3(p.x, p.y, z);
    let lap = ring.length();
    let angle = spiral
        .most
        .filter(|_| lap > 1e-9)
        .map_or(spiral.angle, |d| spiral.angle.min((d / lap).atan()));
    let slope = angle.tan();
    // The first full lap starts halfway along the ring's longest
    // side, the first ramp ends there, and the lead-in is back along the ring
    // where that ramp starts. Where there is no room for the lead there, the
    // ring starts where it was going to.
    let middle = ring.longest_middle().start();
    let first = levels.first().map_or(0.0, |z| (z0 - z) / slope);
    let (_, back) = ring.reversed().starting_near(middle).along(first);
    let from_back = ring.starting_near(back);
    let (onto, leads) = match (fit(&from_back), leads) {
        (Some(l), _) => (from_back, Some(l)),
        (None, None) => (from_back, None),
        (None, Some(l)) => (ring.clone(), Some(l.clone())),
    };
    path.link_to(
        at(leads.as_ref().map_or(onto.start(), |l| l.start), z0),
        feed,
        facts,
    )?;
    if let Some(l) = &leads {
        lead(&l.lead_in, z0, feed, path)?;
    }
    // Each lap is the ring as it is, broken only where that lap starts.
    let whole = ring;
    let mut ring = onto;
    let mut z_from = z0;
    for &z in levels {
        // Down along the ring from where it is, as far as the slope takes it.
        let run = (z_from - z) / slope;
        let (spans, reached) = ring.along(run);
        let spans = joined(ring.start(), spans);
        let mut from = ring.start();
        let mut gone = 0.0;
        let count = spans.len();
        for (i, span) in spans.iter().enumerate() {
            gone += span.length(from);
            let h = if i + 1 == count {
                z
            } else {
                (z_from - gone * slope).max(z)
            };
            cut(span, h, MoveRole::Ramp, Rate::RAMP, path)?;
            from = span.to();
        }
        // Then once round at the level, from where the ramp reached it: the
        // ring started there, broken only there.
        ring = whole.starting_near(reached);
        for span in ring.spans() {
            cut(span, z, MoveRole::Cut, feed, path)?;
        }
        z_from = z;
    }
    // Off along a lead from where the last lap ends.
    let off = fit(&ring);
    if let Some(l) = &off {
        lead(&l.lead_out, z_from, feed, path)?;
    }
    Ok(off
        .as_ref()
        .and_then(RingLeads::end)
        .unwrap_or(ring.start()))
}

/// `spans`, the first from `from`, with each run of pieces of one line, or of
/// one arc turning one way, made one: a ring broken where it started, gone
/// round past there, is whole again.
fn joined(from: DVec2, spans: Vec<Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::with_capacity(spans.len());
    let mut starts: Vec<DVec2> = Vec::with_capacity(spans.len());
    let mut at = from;
    for span in spans {
        let merged = match (out.last_mut(), starts.last(), span) {
            (Some(Span::Line { to: end }), Some(&start), Span::Line { to }) => {
                let (a, b) = (
                    (*end - start).normalize_or_zero(),
                    (to - *end).normalize_or_zero(),
                );
                let straight = a.perp_dot(b).abs() < 1e-9 && a.dot(b) > 0.0;
                if straight {
                    *end = to;
                }
                straight
            }
            (
                Some(Span::Arc {
                    to: end,
                    centre: c1,
                    sweep: s1,
                }),
                _,
                Span::Arc {
                    to,
                    centre: c2,
                    sweep: s2,
                },
            ) if c1.distance(c2) < 1e-9
                && s1.signum() == s2.signum()
                && (*s1 + s2).abs() <= std::f64::consts::TAU =>
            {
                *end = to;
                *s1 += s2;
                true
            }
            _ => false,
        };
        if !merged {
            starts.push(at);
            out.push(span);
        }
        at = span.to();
    }
    out
}

/// A span of a ring to height `z` at its end, from where the path is: level, or
/// round a helix where it goes down.
fn cut(
    span: &Span,
    z: f64,
    role: MoveRole,
    feed: Rate,
    path: &mut RatedPath,
) -> Result<(), StrategyError> {
    match *span {
        Span::Line { to } => path.feed_to(dvec3(to.x, to.y, z), role, feed)?,
        Span::Arc { to, centre, sweep } => {
            let arc = Arc {
                centre: dvec3(centre.x, centre.y, z),
                axis: DVec3::Z,
                sweep,
            };
            path.arc_to(dvec3(to.x, to.y, z), arc, role, feed)?;
        }
    }
    Ok(())
}

/// A lead's spans at height `z`, from where the path is.
fn lead(spans: &[Span], z: f64, feed: Rate, path: &mut RatedPath) -> Result<(), StrategyError> {
    for span in spans {
        cut(span, z, MoveRole::Lead, feed, path)?;
    }
    Ok(())
}

/// `ring`, started on long grain where it reads the grain, `walls` and
/// whether the part is on its left, for a tool of `radius`; else nearest
/// `at`, where the tool is.
fn started(ring: &Ring, at: Option<DVec2>, walls: Option<&(WallGrain, bool)>, radius: f64) -> Ring {
    let grained = walls.and_then(|(w, part_left)| {
        let points = ring.points(radius / 64.0);
        Wall::read(&points, *part_left, radius, w)?
            .started()
            .first()
            .copied()
    });
    match grained.or(at) {
        Some(p) => ring.starting_near(p),
        None => ring.clone(),
    }
}

/// The faces of `ring` to cut before it goes round, read against the grain
/// as `walls` says, with whether the part is on its left
/// ([`Wall::first_cuts`]): each from past its corner where the tool's
/// centre stays in the waste on the way, as `waste` says, or beside the ring
/// where it leaves it; and what reading it came to, at one level.
fn first_cuts(
    ring: &Ring,
    (w, part_left): &(WallGrain, bool),
    params: &PlanarParams,
    waste: impl Fn(DVec2) -> bool,
) -> (Vec<Vec<DVec2>>, WallCount) {
    let points = ring.points(params.arc);
    let beside = beside_ring(params.arc);
    let clear = |p: DVec2| waste(p) || ring.distance_to(p) <= beside;
    let mut count = WallCount::default();
    let first = match Wall::read(&points, *part_left, params.radius, w) {
        Some(wall) => wall.first_cuts(clear, &mut count),
        None => Vec::new(),
    };
    (first, count)
}

/// `lines`, faces of a ring cut before it, at height `z` at `feed`, each a
/// pass of its own, open, otherwise what `facts` says: how many.
fn cut_first(
    lines: &[Vec<DVec2>],
    z: f64,
    feed: Rate,
    facts: Facts,
    path: &mut RatedPath,
) -> Result<u64, StrategyError> {
    let facts = Facts {
        closed: Some(false),
        ..facts
    };
    for line in lines {
        let mut points = line.iter().map(|p| p.extend(z));
        let Some(first) = points.next() else {
            continue;
        };
        path.link_to(first, feed, facts)?;
        for p in points {
            path.feed_to(p, MoveRole::Cut, feed)?;
        }
    }
    Ok(lines.len() as u64)
}

/// What a ring of area `area` cut at height `z` is: closed, its cut back round
/// to where it started, leads aside; at that level; in that area; and with
/// what it keeps on the side `hand` says, where it says.
fn ring_facts(z: f64, hand: Option<Hand>, area: usize) -> Facts {
    Facts {
        closed: Some(true),
        lay: Some(Lay::AtLevel(z)),
        hand,
        target: u32::try_from(area).ok(),
        ..Facts::none()
    }
}

/// Which side a profile's rings have what they keep, the part's wall: its
/// right where `kept_on_right`, as the rings are wound for it, else its left;
/// on the outline, both sides, and so neither.
fn profile_hand(side: ProfileSide, params: &PlanarParams) -> Option<Hand> {
    (side != ProfileSide::On).then_some(if params.kept_on_right {
        Hand::Right
    } else {
        Hand::Left
    })
}

/// Which side a pocket's rings have what they cut toward, the wall outward
/// of them: its right where `kept_on_right`, as they are wound for it.
fn pocket_hand(params: &PlanarParams) -> Hand {
    if params.kept_on_right {
        Hand::Right
    } else {
        Hand::Left
    }
}

/// A closed ring cut at height `z`, a pass that `facts` says what it is: a
/// link to its start, then round and back to it; with leads, a link to where
/// the lead starts, along it onto the ring, round, and off along the lead out.
fn emit(
    ring: &Ring,
    z: f64,
    feed: Rate,
    leads: Option<&RingLeads>,
    facts: Facts,
    path: &mut RatedPath,
) -> Result<(), StrategyError> {
    // The strategy does not plan how to arrive; the linker does. With a lead, it
    // arrives where the lead starts, and goes along it onto the ring.
    let arrive = leads.map_or(ring.start(), |l| l.start);
    path.link_to(dvec3(arrive.x, arrive.y, z), feed, facts)?;
    if let Some(l) = leads {
        lead(&l.lead_in, z, feed, path)?;
    }
    for span in ring.spans() {
        cut(span, z, MoveRole::Cut, feed, path)?;
    }
    if let Some(l) = leads {
        lead(&l.lead_out, z, feed, path)?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
