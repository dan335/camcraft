//! Where a cutter may not be, at a level, straight from the model.
//!
//! The tool tip may not stand at `(x, y, z)` if the cutter there would overlap the
//! surface. That is exactly the drop-cutter's `Zcl(x, y) > z`, so roughing, the
//! finishing strategies and the simulator all mean the same thing by it, and the
//! drop-cutter is the oracle the tests hold this to.
//!
//! # From shadows, never a grid
//!
//! Grids are only for stock. This region is built from the mesh itself: a cutter is
//! a solid of revolution with radius `r(h)` at height `h` above its tip, so it
//! overlaps a surface point `p` exactly when `p` is above the tip and within
//! `r(p.z - z)` of the axis. So the forbidden region is the union, over every
//! height `h`, of the shadow above `z + h` grown by `r(h)`.
//!
//! - A **flat** mill has one radius, and the region is exact: the shadow above `z`
//!   grown by `R`.
//! - A **ball** or **bullnose** (which is what stock-to-leave turns every cutter
//!   into) widens over its corner. The corner is cut into bands across which the
//!   radius grows by at most a band step, half the tolerance, and each band's
//!   shadow is grown by the radius at the **top** of the band. That can only
//!   overstate the region, never understate it, and by at most one band step
//!   ([`LevelReach::overstates`]).
//!   Vertical walls and flats come out exact, because there every band sees the
//!   same shadow and the full radius wins.
//!
//! Exact slicing of the offset surface would remove the band step altogether. It
//! would replace [`LevelReach::forbidden`] and nothing else.
//!
//! # The error budget
//!
//! On the side that could gouge, the only errors are the mesh's own chordal error
//! and rounding to Clipper's 0.1 µm ticks; every offset is padded so its arc
//! approximation errs outward. Everything else errs toward leaving material: the
//! band step and the arc padding. Two tiny allowances go the other way: a triangle
//! seen edge-on is taken as a line, which it misses by at most
//! [`EDGE_ON_WIDTH`](camcraft_geom::shadow::EDGE_ON_WIDTH), and a line within
//! [`ON_AREA`](camcraft_geom::shadow::ON_AREA) of the shadow counts as on it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use camcraft_geom::contour::{Region, RegionError};
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::shadow::{Shadow, Shadows};
use camcraft_job::must::is_positive;
use camcraft_job::tool_shape::{ToolError, ToolProfile};
use glam::DVec2;
use rayon::prelude::*;

use crate::cutter::allowance::EffectiveTool;
use crate::keep::{Keep, Kept, Key, Writer};

/// A band limit so that a pathological tool cannot allocate without bound.
const MAX_BANDS: usize = 4096;

/// Why a forbidden region could not be built.
#[derive(Debug, thiserror::Error)]
pub enum ReachError {
    /// The tolerance was not a positive finite number.
    #[error("tolerance must be positive, got {0}")]
    Tolerance(f64),
    /// The cutter undercuts, so its radius is not a function of height alone.
    #[error("an undercutting cutter cannot rough by levels")]
    Undercutting,
    /// The cutter's profile could not be divided into bands.
    #[error("cutter profile could not be divided into bands of {step} mm")]
    Profile {
        /// The band step asked for.
        step: f64,
    },
    /// A polygon operation failed.
    #[error(transparent)]
    Region(#[from] RegionError),
    /// The tool could not be grown as a group of the part's faces asks.
    #[error(transparent)]
    Tool(#[from] ToolError),
    /// Asked again after an asking failed part way: its shadows stand where
    /// no history of askings leaves them, so it answers nothing more.
    #[error("a level was asked of a reach whose last asking failed")]
    Spent,
    /// A level was left without its region: a fault of the reach, never of
    /// the part.
    #[error("a level was left without its region")]
    Unanswered,
}

/// One height band of the cutter: from `height` above the tip up to the next band,
/// grown by `radius`, the most the cutter reaches anywhere in it; or of the
/// rest of the tool above it, its shank or holder, grown loosely by `slack`
/// more at most ([`Shadow::grown_loosely`]): kept clear, not cut along.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Band {
    height: f64,
    radius: f64,
    slack: f64,
}

impl Band {
    /// `shadow` grown as this band is, to `arc` where it is exact.
    fn grow(&self, shadow: &Shadow, arc: f64) -> Result<Region, RegionError> {
        if self.slack > 0.0 {
            shadow.grown_loosely(self.radius, self.slack, self.slack.max(arc))
        } else {
            shadow.grown(self.radius, arc)
        }
    }
}

/// The rest of a tool above its cutter, its shank and what holds it, kept
/// off the part too: each of `cylinders` a radius and how far above the real
/// tool's tip its bottom is, as
/// [`Body::cylinders`](crate::cutter::assembly::Body::cylinders) gives them
/// ([decision 0021]), each kept clear by its radius and by no more than
/// twice `slack` further: growing a part's shadow by a holder's radius, far
/// more than its detail, is quick only loosely.
///
/// It is part of how a reach is made ([`LevelReach::grouped`]), never added
/// after: an answer's points depend on every asking before it, so a reach
/// is the same tool from its first asking to its last.
///
/// [decision 0021]: ../../../../docs/decisions/0021-shank-and-holder.md
#[derive(Debug, Clone, Copy)]
pub struct RestOfTool<'c> {
    /// Each cylinder's radius, and how far above the real tool's tip its
    /// bottom is.
    pub cylinders: &'c [(f64, f64)],
    /// How much further each may be kept clear than its radius, at most
    /// twice this; never less than the reach's tolerance.
    pub slack: f64,
}

/// The forbidden region of one cutter against one mesh, at any level; or of
/// one cutter grown differently against each of several, the faces of a part
/// in their groups ([`LevelReach::grouped`]): where any of them forbids it.
///
/// It may also carry where the tool may not be for what is not the part, the
/// setup's fixtures ([`LevelReach::with_fixtures`]), asked for on its own
/// ([`LevelReach::fixtures_all`]): a strategy keeps out of it as it keeps out
/// of the part, but nothing it reads of the part, its walls or its floors,
/// sees it.
#[derive(Debug)]
pub struct LevelReach<'m> {
    /// Each mesh, with the tool as it meets it.
    against: Vec<Against<'m>>,
    /// The largest radius any of them meets.
    max_radius: f64,
    /// How much wider than the real tool that is: the stock to leave
    /// beside, or zero.
    leave: f64,
    tolerance: f64,
    band_step: f64,
    arc_tolerance: f64,
    /// Where the tool may not be for the setup's fixtures: none where it
    /// has none.
    fixtures: Option<PieceReach<'m>>,
    /// Where its answers are kept, where they are ([`LevelReach::kept_in`]).
    kept: Option<Keeping>,
    /// Whether an asking failed part way: its shadows then match no history,
    /// and it answers nothing more ([`ReachError::Spent`]).
    spent: bool,
}

/// What a reach is asked: the region at one level, or at each of several.
/// The two give the same regions but not the same points round them, so one
/// is never handed back for the other.
#[derive(Debug, Clone)]
enum Ask {
    One(f64),
    All(Vec<f64>),
}

/// The region a reach answered a level asked alone with, as kept: one
/// region, by its type, so a keep can hand back nothing else for it.
#[derive(Debug)]
struct Level(Region);

/// The regions a reach answered several levels asked together with, as
/// kept: one for each, in their order.
#[derive(Debug)]
struct Levels(Vec<Region>);

/// About how many bytes `regions` hold.
fn bytes_of<'r>(regions: impl IntoIterator<Item = &'r Region>) -> usize {
    regions
        .into_iter()
        .map(|region| {
            size_of::<Region>()
                + region
                    .rings()
                    .iter()
                    .map(|ring| size_of_val(ring.points()) + size_of::<Vec<glam::DVec2>>())
                    .sum::<usize>()
        })
        .sum()
}

impl Kept for Level {
    fn bytes(&self) -> usize {
        bytes_of([&self.0])
    }
}

impl Kept for Levels {
    fn bytes(&self) -> usize {
        bytes_of(&self.0)
    }
}

/// Where a reach's answers are kept, and by what.
///
/// A region's points depend on what the reach was asked before: the shadows
/// it grows are built on from one height asked to the next ([`Shadows`]).
/// So an answer is kept by everything it is made from: the part, the tool as
/// its bands against each of the part's meshes, and every asking so far, in
/// order. Two operations that meet the same part with the same tool and ask
/// for the same levels are handed the same regions, worked out once.
#[derive(Debug)]
struct Keeping {
    keep: Arc<Keep>,
    /// The key of the part.
    part: Key,
    /// The key of everything asked so far, the last asking's own: none
    /// before the first.
    last: Option<Key>,
    /// What was asked and handed back as kept, since the last worked out:
    /// worked out, and let go, before the next that is not kept, so the
    /// shadows stand where they would had each been worked out.
    behind: Vec<Ask>,
}

/// The forbidden region of a tool made of convex pieces, each set at a height
/// of its own above the tool's tip, against each of several meshes, each
/// with pieces of its own: the setup's fixtures, each met by the tool grown
/// by its clearance ([`Fixtures::reach`](crate::fixtures::Fixtures::reach)).
///
/// It is the part's construction ([`LevelReach`]), band by band, each piece
/// cut into bands of its own and every band standing as a column of its
/// radius above itself, as the drop-cutter holds every piece: so where a
/// tool's centre may not be at a level is where the pieces dropped at that
/// place would come to rest above its tip, which is what the check of the
/// fixtures (CC117) asks. It overstates that by its bands and its arcs, never
/// understates it ([`PieceReach::overstates`]).
#[derive(Debug)]
pub struct PieceReach<'m> {
    against: Vec<Against<'m>>,
    band_step: f64,
    arc_tolerance: f64,
    /// Which meshes took something out of where a strategy would have gone,
    /// by their place, where it is asked to keep count
    /// ([`PieceReach::logging_to`]).
    met: Option<Arc<[AtomicBool]>>,
}

/// Where the tool may not be at one level for the setup's fixtures: all of
/// them together, and each, by its place in the setup's order
/// ([`PieceReach::at_levels`]). Taken out of a strategy's room
/// ([`FixturesAt::outside`]), it marks each fixture whose own region took
/// something out of it, where its reach keeps count.
#[derive(Debug, Clone)]
pub struct FixturesAt {
    all: Region,
    each: Vec<(usize, Region)>,
    met: Option<Arc<[AtomicBool]>>,
}

impl FixturesAt {
    /// Where the tool may not be for any of them.
    pub fn region(&self) -> &Region {
        &self.all
    }

    /// What of `room` lies outside every fixture's region ([`outside`]),
    /// marking each fixture whose own region takes something of it.
    pub fn outside(&self, room: &Region) -> Result<Region, RegionError> {
        self.mark(room)?;
        outside(room, &self.all)
    }

    /// Marks each fixture whose own region takes something of `room`, where
    /// its reach keeps count: what a strategy that takes the region out of
    /// its room another way asks.
    pub fn mark(&self, room: &Region) -> Result<(), RegionError> {
        let Some(met) = &self.met else {
            return Ok(());
        };
        for (i, region) in &self.each {
            let Some(flag) = met.get(*i) else {
                continue;
            };
            if !flag.load(Ordering::Relaxed) && takes_from(room, region)? {
                flag.store(true, Ordering::Relaxed);
            }
        }
        Ok(())
    }
}

/// Whether `kept` takes anything of `room` worth a mark: more than a square
/// micron where they overlap.
fn takes_from(room: &Region, kept: &Region) -> Result<bool, RegionError> {
    Ok(overlapping(room.bounds(), kept.bounds()) && room.intersection(kept)?.area() > 1.0e-6)
}

impl<'m> PieceReach<'m> {
    /// Prepare for each of `meshes` with the pieces it meets, each a tool and
    /// how far its own tip is above the whole tool's
    /// ([`Piece::above`](crate::cutter::keep_out::Piece::above)), to
    /// `tolerance`, as [`LevelReach::grouped`] takes it.
    pub fn new(
        meshes: impl IntoIterator<Item = (&'m TriMesh, Vec<(EffectiveTool, f64)>)>,
        tolerance: f64,
    ) -> Result<Self, ReachError> {
        if !is_positive(tolerance) {
            return Err(ReachError::Tolerance(tolerance));
        }
        let band_step = tolerance * 0.5;
        let arc_tolerance = tolerance * 0.1;
        let mut against = Vec::new();
        for (mesh, pieces) in meshes {
            let mut all = Vec::new();
            for (tool, above) in pieces {
                if !tool.is_monotonic() {
                    return Err(ReachError::Undercutting);
                }
                // Its bands from where its own shape's tip is: `above` the
                // whole tool's tip, less how far its real tip is above that.
                let from = above - tool.tip_offset();
                all.extend(bands(&tool, band_step)?.into_iter().map(|b| Band {
                    height: b.height + from,
                    ..b
                }));
            }
            all.sort_by(|a, b| a.height.total_cmp(&b.height));
            against.push(Against {
                shadows: Shadows::new(mesh),
                bands: all,
                lift: 0.0,
            });
        }
        Ok(Self {
            against,
            band_step,
            arc_tolerance,
            met: None,
        })
    }

    /// Kept count of in `met`, a flag for each mesh, by its place: each is
    /// set where that mesh's region took something out of a strategy's room
    /// ([`FixturesAt::outside`]).
    pub fn logging_to(mut self, met: Arc<[AtomicBool]>) -> Self {
        self.met = Some(met);
        self
    }

    /// Where the tool's tip may not be at level `z`.
    pub fn forbidden(&mut self, z: f64) -> Result<Region, ReachError> {
        forbidden_of(&mut self.against, z, self.arc_tolerance)
    }

    /// Where the tool's tip may not be at each of `levels`, in their order.
    pub fn forbidden_all(&mut self, levels: &[f64]) -> Result<Vec<Region>, ReachError> {
        forbidden_all_of(&mut self.against, levels, self.arc_tolerance)
    }

    /// Where the tool's tip may not be at each of `levels`, in their order,
    /// for all the meshes together, the region [`forbidden_all`] gives, and
    /// for each.
    ///
    /// [`forbidden_all`]: Self::forbidden_all
    pub fn at_levels(&mut self, levels: &[f64]) -> Result<Vec<FixturesAt>, ReachError> {
        let arc = self.arc_tolerance;
        let each = self
            .against
            .iter_mut()
            .map(|a| a.forbidden_all(levels, arc))
            .collect::<Result<Vec<Vec<Region>>, ReachError>>()?;
        let met = self.met.clone();
        // Each level's, the meshes' in their order, so the unions are the
        // same on any number of cores.
        (0..levels.len())
            .into_par_iter()
            .map(|i| {
                let at: Vec<(usize, Region)> = each
                    .iter()
                    .enumerate()
                    .filter_map(|(k, r)| Some((k, r.get(i)?.clone())))
                    .collect();
                let all = match at.as_slice() {
                    [(_, one)] => one.clone(),
                    many => {
                        Region::union_all(&many.iter().map(|(_, r)| r.clone()).collect::<Vec<_>>())?
                    }
                };
                Ok(FixturesAt {
                    all,
                    each: at,
                    met: met.clone(),
                })
            })
            .collect()
    }

    /// The most the region may overstate the true one by: its bands, and the
    /// arcs it is drawn to, either side.
    pub fn overstates(&self) -> f64 {
        self.band_step + 2.0 * self.arc_tolerance
    }
}

/// One mesh, and the tool's bands as they meet it.
#[derive(Debug)]
struct Against<'m> {
    shadows: Shadows<'m>,
    /// Bands from the tip up.
    bands: Vec<Band>,
    /// How far the controlled point sits above the profile's own tip.
    lift: f64,
}

impl<'m> LevelReach<'m> {
    /// Prepare for `tool`, as the drop-cutter contacts with it, against `mesh`.
    ///
    /// The tool is the effective one, dilated by its stock to leave, and levels are
    /// the real tool tip's, as they are everywhere else.
    pub fn new(
        mesh: &'m TriMesh,
        tool: &EffectiveTool,
        tolerance: f64,
    ) -> Result<Self, ReachError> {
        Self::grouped([(mesh, *tool)], tolerance, None)
    }

    /// Prepare for a tool against each of `meshes`, with the tool as it meets
    /// each: one cutter, grown for each by stock to leave of its own. At a
    /// level the tool may not be wherever it would overlap any of them; nor,
    /// where `rest` gives the rest of the tool, where any of that would meet
    /// any of them above it ([`RestOfTool`]).
    pub fn grouped(
        meshes: impl IntoIterator<Item = (&'m TriMesh, EffectiveTool)>,
        tolerance: f64,
        rest: Option<RestOfTool<'_>>,
    ) -> Result<Self, ReachError> {
        if !is_positive(tolerance) {
            return Err(ReachError::Tolerance(tolerance));
        }
        // Half the tolerance for the bands, a tenth for the arcs: both only ever
        // leave material, and together they stay well inside what was asked.
        let band_step = tolerance * 0.5;
        let arc_tolerance = tolerance * 0.1;
        let mut against = Vec::new();
        let (mut max_radius, mut cutter_radius) = (0.0, 0.0);
        for (mesh, tool) in meshes {
            if !tool.is_monotonic() {
                return Err(ReachError::Undercutting);
            }
            if against.is_empty() || tool.max_radius() > max_radius {
                (max_radius, cutter_radius) = (tool.max_radius(), tool.cutter_radius());
            }
            let lift = tool.tip_offset();
            let mut bands = bands(&tool, band_step)?;
            if let Some(rest) = rest {
                let slack = rest.slack.max(tolerance);
                bands.extend(
                    rest.cylinders
                        .iter()
                        .filter(|(r, h)| is_positive(*r) && h.is_finite())
                        .map(|&(radius, height)| Band {
                            height: height + lift,
                            radius,
                            slack,
                        }),
                );
                bands.sort_by(|a, b| a.height.total_cmp(&b.height));
            }
            against.push(Against {
                shadows: Shadows::new(mesh),
                bands,
                lift,
            });
        }
        Ok(Self {
            against,
            max_radius,
            leave: max_radius - cutter_radius,
            tolerance,
            band_step,
            arc_tolerance,
            fixtures: None,
            kept: None,
            spent: false,
        })
    }

    /// With its answers kept in `keep`, by `part`, the key of what the part
    /// it was made against is made from, the tool as it meets it and what it
    /// was asked before ([`Keeping`]): each the very region it would work
    /// out. Only a reach made against all that `part` says may be given one.
    pub fn kept_in(mut self, keep: Arc<Keep>, part: Key) -> Self {
        self.kept = Some(Keeping {
            keep,
            part,
            last: None,
            behind: Vec::new(),
        });
        self
    }

    /// Kept out of the setup's fixtures too, as `fixtures` holds them; none
    /// where it is none. Nothing [`forbidden`](Self::forbidden) gives changes:
    /// a strategy asks for them on their own
    /// ([`fixtures_all`](Self::fixtures_all)) and keeps out of both.
    pub fn with_fixtures(mut self, fixtures: Option<PieceReach<'m>>) -> Self {
        self.fixtures = fixtures;
        self
    }

    /// Where the tool tip may not be at each of `levels`, in their order, for
    /// the setup's fixtures: `None` where it keeps out of none.
    pub fn fixtures_all(&mut self, levels: &[f64]) -> Result<Option<Vec<FixturesAt>>, ReachError> {
        self.fixtures
            .as_mut()
            .map(|f| f.at_levels(levels))
            .transpose()
    }

    /// Where the tool tip may not be at level `z`.
    ///
    /// Asking for levels from the top down is cheapest; see [`Shadows`].
    pub fn forbidden(&mut self, z: f64) -> Result<Region, ReachError> {
        let level = self.asked(Ask::One(z), |against, arc| {
            forbidden_of(against, z, arc).map(Level)
        })?;
        Ok(level.0.clone())
    }

    /// Where the tool tip may not be at each of `levels`, in their order: each
    /// the same region [`forbidden`](Self::forbidden) gives, if not always the
    /// same points round it.
    pub fn forbidden_all(&mut self, levels: &[f64]) -> Result<Vec<Region>, ReachError> {
        let all = self.asked(Ask::All(levels.to_vec()), |against, arc| {
            forbidden_all_of(against, levels, arc).map(Levels)
        })?;
        Ok(all.0.clone())
    }

    /// The answer to `ask`, which `make` works out: worked out, or, where
    /// its answers are kept, the one kept for the same part, tool and
    /// askings so far. One that fails leaves the reach spent: it answers
    /// nothing more, kept or not ([`ReachError::Spent`]).
    fn asked<T: Kept>(
        &mut self,
        ask: Ask,
        make: impl FnOnce(&mut [Against<'_>], f64) -> Result<T, ReachError>,
    ) -> Result<Arc<T>, ReachError> {
        if self.spent {
            return Err(ReachError::Spent);
        }
        // Spent until it is answered: a fault part way leaves the shadows
        // where no history of askings leaves them.
        self.spent = true;
        let arc = self.arc_tolerance;
        let answered = match self.kept.as_mut() {
            None => make(&mut self.against, arc).map(Arc::new),
            Some(kept) => {
                let key = kept.key_after(&self.against, arc, &ask);
                let against = &mut self.against;
                let behind = &mut kept.behind;
                let mut made = false;
                let answered = kept.keep.get_or_make("level", key, || {
                    made = true;
                    // Brought to where the shadows would stand had every
                    // asking before been worked out here.
                    for before in behind.drain(..) {
                        answer(against, &before, arc)?;
                    }
                    make(against, arc)
                });
                if answered.is_ok() {
                    if !made {
                        kept.behind.push(ask);
                    }
                    kept.last = Some(key);
                }
                answered
            }
        }?;
        self.spent = false;
        Ok(answered)
    }

    /// The cutter's largest radius.
    pub fn max_radius(&self) -> f64 {
        self.max_radius
    }

    /// The real tool's largest radius, without the stock to leave: how far
    /// round its centre it cuts.
    pub fn cutter_radius(&self) -> f64 {
        self.max_radius - self.leave
    }

    /// The chordal tolerance this was built to.
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    /// The most the region may overstate the true one by: its bands, and the
    /// arcs it is drawn to, either side.
    pub fn overstates(&self) -> f64 {
        self.band_step + 2.0 * self.arc_tolerance
    }

    /// The arc tolerance every offset is drawn to, and padded by.
    pub fn arc_tolerance(&self) -> f64 {
        self.arc_tolerance
    }
}

impl Keeping {
    /// The key of the answer to `ask`, after everything asked so far, of a
    /// reach of the tool as `against` has it, its regions drawn to `arc`.
    fn key_after(&self, against: &[Against<'_>], arc: f64, ask: &Ask) -> Key {
        let mut w = Writer::new("camcraft level");
        match &self.last {
            Some(last) => {
                w.flag(true).key(last);
            }
            // The first asking: the part, and the tool as it meets each of
            // its meshes, band by band.
            None => {
                w.flag(false)
                    .key(&self.part)
                    .number(arc)
                    .count(against.len());
                for a in against {
                    w.number(a.lift).count(a.bands.len());
                    for band in &a.bands {
                        w.number(band.height).number(band.radius).number(band.slack);
                    }
                }
            }
        }
        match ask {
            Ask::One(z) => w.flag(false).number(*z),
            Ask::All(levels) => {
                w.flag(true).count(levels.len());
                for z in levels {
                    w.number(*z);
                }
                &mut w
            }
        };
        w.done()
    }
}

/// The answer to `ask` against `against`, its regions drawn to `arc`: what
/// an asking handed back as kept is worked out with, to bring the shadows to
/// where it would have left them.
fn answer(against: &mut [Against<'_>], ask: &Ask, arc: f64) -> Result<Vec<Region>, ReachError> {
    match ask {
        Ask::One(z) => Ok(vec![forbidden_of(against, *z, arc)?]),
        Ask::All(levels) => forbidden_all_of(against, levels, arc),
    }
}

/// What of `room` lies outside `kept`, where a fixture keeps the tool out:
/// `room` itself, as it was, where `kept` is nowhere near it, so a fixture
/// away from an area changes nothing of how it is cut.
pub fn outside(room: &Region, kept: &Region) -> Result<Region, RegionError> {
    if overlapping(room.bounds(), kept.bounds()) {
        room.difference(kept)
    } else {
        Ok(room.clone())
    }
}

/// Where the tool tip may not be at level `z`, against any of `against`, its
/// regions drawn to `arc`.
fn forbidden_of(against: &mut [Against<'_>], z: f64, arc: f64) -> Result<Region, ReachError> {
    match against {
        [one] => one.forbidden(z, arc),
        many => {
            let each = many
                .iter_mut()
                .map(|a| a.forbidden(z, arc))
                .collect::<Result<Vec<Region>, ReachError>>()?;
            Ok(Region::union_all(&each)?)
        }
    }
}

/// Where the tool tip may not be at each of `levels`, in their order, against
/// any of `against`, its regions drawn to `arc`.
fn forbidden_all_of(
    against: &mut [Against<'_>],
    levels: &[f64],
    arc: f64,
) -> Result<Vec<Region>, ReachError> {
    match against {
        [one] => one.forbidden_all(levels, arc),
        many => {
            let each = many
                .iter_mut()
                .map(|a| a.forbidden_all(levels, arc))
                .collect::<Result<Vec<Vec<Region>>, ReachError>>()?;
            // Each level's, the meshes' in their order, so the unions are
            // the same on any number of cores.
            (0..levels.len())
                .into_par_iter()
                .map(|i| {
                    let at: Vec<Region> = each.iter().filter_map(|r| r.get(i).cloned()).collect();
                    Ok(Region::union_all(&at)?)
                })
                .collect()
        }
    }
}

impl Against<'_> {
    /// Where the tool tip may not be at level `z`, against this mesh, its
    /// regions drawn to `arc`.
    fn forbidden(&mut self, z: f64, arc: f64) -> Result<Region, ReachError> {
        let tip = z - self.lift;
        // Highest band first, so the shadows are asked for in descending order.
        let mut shadows = Vec::with_capacity(self.bands.len());
        for band in self.bands.iter().rev() {
            let shadow = self.shadows.above(tip + band.height)?;
            if !shadow.is_empty() {
                shadows.push((shadow, *band));
            }
        }
        // Growing each band is independent, so it is done in parallel; the order is
        // kept, so the union is the same on any number of cores.
        let grown = shadows
            .par_iter()
            .map(|(shadow, band)| band.grow(shadow, arc))
            .collect::<Result<Vec<Region>, RegionError>>()?;
        Ok(Region::union_all(&grown)?)
    }

    /// Where the tool tip may not be at each of `levels`, in their order,
    /// against this mesh, its regions drawn to `arc`: each the same region
    /// [`forbidden`](Self::forbidden) gives, if not always the same points
    /// round it.
    ///
    /// A level asks for the shadows above each of its bands, which reach up the
    /// tool's corner. Asked level by level, the next level down starts above
    /// where the last one ended whenever the corner is taller than the step
    /// between them, and the shadows start again from the top. Here every
    /// height of every level is asked once, highest first, so the shadows are
    /// built once all the way down; a level's region is put together as soon as
    /// its lowest band is in.
    fn forbidden_all(&mut self, levels: &[f64], arc: f64) -> Result<Vec<Region>, ReachError> {
        // Every band of every level: the height asked, whose it is, and its
        // radius; highest first, and, as `forbidden` has them, each level's
        // bands from the top of the tool down.
        let mut asks: Vec<(f64, usize, Band)> = levels
            .iter()
            .enumerate()
            .flat_map(|(i, &z)| {
                let tip = z - self.lift;
                self.bands
                    .iter()
                    .rev()
                    .map(move |band| (tip + band.height, i, *band))
            })
            .collect();
        asks.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut left: Vec<usize> = vec![self.bands.len(); levels.len()];
        let mut grown: Vec<Vec<Region>> = vec![Vec::new(); levels.len()];
        let mut out: Vec<Option<Region>> = vec![None; levels.len()];
        // Grown in parallel a batch at a time, each level's in its order, so the
        // unions are the same on any number of cores.
        let mut batch: Vec<(usize, Arc<Shadow>, Band)> = Vec::new();
        let mut last: Option<(f64, Arc<Shadow>)> = None;
        // Each level's shadow for the band above, and what it was grown by: a
        // band whose shadow is the same, grown no more, is inside what that
        // one was, and adds nothing. Where the part is walls and flats, most
        // bands are. A cutter widens up its corner, so a band below is
        // never wider; a shank or holder above it may be narrower than what
        // is below it, and is looked at whatever.
        let mut above: Vec<Option<(Arc<Shadow>, f64)>> = vec![None; levels.len()];
        let flush = |batch: &mut Vec<(usize, Arc<Shadow>, Band)>,
                     grown: &mut Vec<Vec<Region>>,
                     arc: f64|
         -> Result<(), ReachError> {
            let regions = batch
                .par_iter()
                .map(|(_, shadow, band)| band.grow(shadow, arc))
                .collect::<Result<Vec<Region>, RegionError>>()?;
            for ((i, ..), region) in batch.drain(..).zip(regions) {
                if let Some(list) = grown.get_mut(i) {
                    list.push(region);
                }
            }
            Ok(())
        };
        // Levels complete, each unioned on its own, a batch at a time in parallel.
        let mut ready: Vec<(usize, Vec<Region>)> = Vec::new();
        let union = |ready: &mut Vec<(usize, Vec<Region>)>,
                     out: &mut Vec<Option<Region>>|
         -> Result<(), ReachError> {
            let regions = ready
                .par_iter()
                .map(|(_, mine)| Region::union_all(mine))
                .collect::<Result<Vec<Region>, RegionError>>()?;
            for ((i, _), region) in ready.drain(..).zip(regions) {
                if let Some(slot) = out.get_mut(i) {
                    *slot = Some(region);
                }
            }
            Ok(())
        };
        for (t, i, band) in asks {
            let radius = band.radius;
            let shadow = match &last {
                // The very same height, another level's: asked once.
                Some((at, shadow)) if at.to_bits() == t.to_bits() => Arc::clone(shadow),
                _ => {
                    let shadow = Arc::new(self.shadows.above(t)?);
                    last = Some((t, Arc::clone(&shadow)));
                    shadow
                }
            };
            let covered = above
                .get(i)
                .and_then(Option::as_ref)
                .is_some_and(|(a, r)| *a == shadow && radius <= *r);
            if !shadow.is_empty() && !covered {
                if let Some(slot) = above.get_mut(i) {
                    *slot = Some((Arc::clone(&shadow), radius));
                }
                batch.push((i, shadow, band));
            }
            let Some(count) = left.get_mut(i) else {
                continue;
            };
            *count -= 1;
            if *count == 0 {
                // The level is complete: its bands grown, then unioned.
                flush(&mut batch, &mut grown, arc)?;
                let mine = grown.get_mut(i).map(std::mem::take).unwrap_or_default();
                ready.push((i, mine));
                if ready.len() >= rayon::current_num_threads() {
                    union(&mut ready, &mut out)?;
                }
            } else if batch.len() >= 64 {
                flush(&mut batch, &mut grown, arc)?;
            }
        }
        union(&mut ready, &mut out)?;
        out.into_iter()
            .map(|region| region.ok_or(ReachError::Unanswered))
            .collect()
    }
}

/// Divide a profile into bands across which the radius grows by at most `step`.
///
/// Band `k` runs from `h_k` to `h_{k+1}`, where `h_k` is the height at which the
/// radius first reaches `r(0) + k * step`. Within it the radius is below
/// `r(0) + (k + 1) * step`, which is what the band is grown by, and at least
/// `r(0) + k * step`, so the band overstates it by at most `step`.
fn bands(profile: &(impl ToolProfile + ?Sized), step: f64) -> Result<Vec<Band>, ReachError> {
    let full = profile.max_radius();
    let mut out = Vec::new();
    let mut height = 0.0;
    let mut reach = profile.radius_at(0.0) + step;
    // No more than so many bands, and refused past that.
    for _ in 0..MAX_BANDS {
        if reach >= full {
            out.push(Band {
                height,
                radius: full,
                slack: 0.0,
            });
            return Ok(out);
        }
        out.push(Band {
            height,
            radius: reach,
            slack: 0.0,
        });
        height = profile
            .height_at(reach)
            .filter(|h| h.is_finite() && *h >= height)
            .ok_or(ReachError::Profile { step })?;
        reach += step;
    }
    Err(ReachError::Profile { step })
}

/// Whether `a` and `b` overlap, or touch, where both are some: the bounds,
/// least and most corner, of two regions ([`Region::bounds`]), a quick test
/// before an exact one.
pub(crate) fn overlapping(a: Option<(DVec2, DVec2)>, b: Option<(DVec2, DVec2)>) -> bool {
    match (a, b) {
        (Some((alo, ahi)), Some((blo, bhi))) => {
            alo.x <= bhi.x && blo.x <= ahi.x && alo.y <= bhi.y && blo.y <= ahi.y
        }
        _ => false,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]
mod tests;
