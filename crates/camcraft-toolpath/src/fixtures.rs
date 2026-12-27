//! A setup's fixtures, the clamps, screws, fences and vises on the table, as
//! every move is asked to keep clear of them ([decision 0080]).
//!
//! [`Fixtures`] is built once for a setup from where it placed them
//! ([`Prepared::fixtures`](camcraft_core::setup::Prepared::fixtures)), and is empty
//! where it has none. It is kept apart from the part: nothing the part is
//! asked, its shadow, its heights, the gouge check or where the tool leaves
//! it, reads it.
//!
//! # The rule
//!
//! Nothing of the tool may come within a fixture's clearance: not the cutter,
//! and not the rest of it, its shank, its holder or the spindle's nose, as
//! its assembly gives them ([`Assembly`](crate::cutter::assembly::Assembly)).
//! A fixture is met from above, as the part is: a box or a cylinder is a
//! column from its top down to the table, and a model is its mesh, so the
//! tool may pass between a vise's two jaws where the gap is wide enough.
//!
//! # One tool grown, asked exactly
//!
//! The tool is kept a clearance `c` from a fixture exactly where the tool
//! grown by `c` all round, by a ball, does not meet it. That grown tool is
//! held as convex pieces, each a tool the drop-cutter drops exactly, and
//! each asked along a move as the part asks the cutter whether it keeps out
//! of it ([`KeepOut`], CC112): exactly along a straight move, an arc as
//! chords. What is in anywhere is in where any piece is.
//!
//! - **A flat, ball or corner-radius cutter** grown by a ball is the same
//!   family again, wider by `c`, its corner `c` rounder, its tip `c` lower
//!   ([`EffectiveTool`]).
//! - **A V-bit** grown by a ball is no V-bit: its tip rounds, and so does the
//!   rim where its flank meets its shank. It is exactly three pieces, whose
//!   union it is: its tip grown, a corner-radius tool `c` round and `c` below
//!   it; its flank moved `c` out, a V-bit of the same angle whose flat tip
//!   is where the flank meets the rounded tip, `c·sin α` below it, `α` its
//!   half angle; and its rim grown, a corner-radius tool `c` round whose
//!   corner's middle is the rim. Each lies inside the V-bit grown, and
//!   between them they hold all of it.
//! - **The rest of the tool** is flat-ended cylinders, each a radius and a
//!   height above the tip its bottom is at
//!   ([`Body::cylinders`](crate::cutter::assembly::Body::cylinders)), a
//!   taper as steps no more than the slack wider than it. A cylinder is a
//!   flat end mill set that much higher, and grown by `c` it is a
//!   corner-radius tool, so the same exact answer serves it.
//!
//! Each piece, as the drop-cutter holds every tool, stands as a column of
//! its widest radius above itself: the tool is taken to be as wide as its
//! widest piece below any height, all the way up, which only ever keeps it
//! further off.
//!
//! [decision 0080]: ../../../../docs/decisions/0080-fixtures.md

mod placed;

pub use placed::PlacedFixture;

use std::sync::Arc;

use camcraft_geom::bvh::MeshBvh;
use camcraft_geom::mesh::TriMesh;
use camcraft_job::tool_shape::{Cone, Cutter, Flat, ToolError};
use glam::{DVec2, DVec3};

use crate::cutter::allowance::{Allowance, EffectiveTool, ball_grown_cone};
use crate::cutter::assembly::Body;
use crate::cutter::dropcutter::DropCutter;
use crate::cutter::keep_out::{KeepOut, Piece};
use crate::path::linker::Clearance;
use crate::path::toolpath::{FeedKind, Move};
use crate::reach::{PieceReach, ReachError};

/// A setup's fixtures, as moves are asked to keep clear of them: none where
/// it has none.
#[derive(Debug, Clone, Default)]
pub struct Fixtures {
    each: Vec<Fixture>,
}

/// One fixture: its name, its clearance and where it stands, indexed to be
/// dropped onto.
#[derive(Debug, Clone)]
pub struct Fixture {
    name: String,
    clearance: f64,
    mesh: TriMesh,
    bvh: Arc<MeshBvh>,
    top: f64,
}

impl Fixture {
    /// Its name, unique among the setup's fixtures.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How near the tool may come to it, in millimetres.
    pub fn clearance(&self) -> f64 {
        self.clearance
    }

    /// Where it stands, in the setup's frame.
    pub fn mesh(&self) -> &TriMesh {
        &self.mesh
    }

    /// Its highest point.
    pub fn top(&self) -> f64 {
        self.top
    }
}

impl Fixtures {
    /// The fixtures `placed`, in their order, each indexed once: every one,
    /// so each keeps its place in the setup's order (the setup refuses one
    /// with nothing to it).
    pub fn of(placed: &[PlacedFixture]) -> Self {
        let each = placed
            .iter()
            .map(|f| Fixture {
                name: f.name.clone(),
                clearance: f.clearance,
                bvh: Arc::new(MeshBvh::new(&f.mesh)),
                top: f.mesh.bounds().map_or(f64::NEG_INFINITY, |b| b.max.z),
                mesh: f.mesh.clone(),
            })
            .collect();
        Self { each }
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.each.is_empty()
    }

    /// How many there are.
    pub fn len(&self) -> usize {
        self.each.len()
    }

    /// Each, in the setup's order.
    pub fn iter(&self) -> impl Iterator<Item = &Fixture> {
        self.each.iter()
    }

    /// Fixture `i`, by its place in the setup's order.
    pub fn get(&self, i: usize) -> Option<&Fixture> {
        self.each.get(i)
    }

    /// The lowest the tool's tip may go across anywhere at, whatever it is:
    /// every fixture's top and its clearance above it. `None` where there are
    /// none. Where nothing knows where the machine is, before a program's
    /// first move or after its last, it goes across no lower.
    pub fn above_all(&self) -> Option<f64> {
        self.each
            .iter()
            .map(|f| f.top + f.clearance)
            .reduce(f64::max)
    }

    /// The tool, `cutter` with `body` above it, held over every fixture,
    /// grown by its clearance less `short`: the check grows it by the
    /// clearance less its slack (CC117), what plans moves by all of it. Its
    /// tapers are taken in steps of `slack`, and along an arc its chords
    /// stray by a share of it ([`KeepOut::of_pieces`]); `slack` must be more
    /// than nothing.
    pub fn held(
        &self,
        cutter: &Cutter,
        body: &Body,
        short: f64,
        slack: f64,
    ) -> Result<Held<'_>, ToolError> {
        let cylinders = body.cylinders(slack);
        let each = self
            .each
            .iter()
            .map(|f| {
                KeepOut::of_pieces(
                    |by| pieces_over(f, cutter, &cylinders, by),
                    f.clearance - short,
                    slack,
                )
            })
            .collect::<Result<_, ToolError>>()?;
        Ok(Held {
            fixtures: self,
            each,
        })
    }

    /// Where at a level the tool, `cutter` with `body` above it, may not be
    /// for any fixture, grown by all of its clearance: the same pieces
    /// [`Fixtures::held`] asks, its tapers in steps of `tolerance`, cut into
    /// bands as the part's region at a level is ([`PieceReach`]), to
    /// `tolerance`. A path planned to its edge keeps every clearance, and the
    /// check of it (CC117) passes. `None` where there are no fixtures.
    pub fn reach(
        &self,
        cutter: &Cutter,
        body: &Body,
        tolerance: f64,
    ) -> Result<Option<PieceReach<'_>>, ReachError> {
        self.reach_with(cutter, body, tolerance, &[])
    }

    /// [`Fixtures::reach`], and where at a level `cutter` alone may not be
    /// for any of `kept`, solids of stock it must leave standing, a setup's
    /// tabs ([decision 0120]): each after the fixtures, by its place among
    /// them, met by the cutter as it is. `None` where there are neither.
    ///
    /// [decision 0120]: ../../../docs/decisions/0120-tabs-on-the-layout.md
    pub fn reach_with<'f>(
        &'f self,
        cutter: &Cutter,
        body: &Body,
        tolerance: f64,
        kept: &'f [TriMesh],
    ) -> Result<Option<PieceReach<'f>>, ReachError> {
        if self.each.is_empty() && kept.is_empty() {
            return Ok(None);
        }
        let cylinders = body.cylinders(tolerance);
        let mut meshes = self
            .each
            .iter()
            .map(|f| Ok((&f.mesh, grown_pieces(cutter, &cylinders, f.clearance)?)))
            .collect::<Result<Vec<_>, ToolError>>()?;
        for mesh in kept {
            meshes.push((mesh, grown_pieces(cutter, &[], 0.0)?));
        }
        PieceReach::new(meshes, tolerance).map(Some)
    }
}

/// A tool held over a setup's fixtures, each grown by its clearance
/// ([`Fixtures::held`]): asked how far a point or a move is inside one, and
/// how high a move across must be to keep clear of them all.
#[derive(Debug)]
pub struct Held<'f> {
    fixtures: &'f Fixtures,
    each: Vec<KeepOut<'f>>,
}

/// Where the tool is inside a fixture's clearance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inside {
    /// Which fixture, by its place in the setup's order.
    pub fixture: usize,
    /// How far the tool would have to rise to be out of it, in millimetres:
    /// how far its tip is below where the tool grown comes to rest.
    pub depth: f64,
    /// Where the tool's tip is, there.
    pub at: DVec3,
}

impl Held<'_> {
    /// The fixtures it is held over.
    pub fn fixtures(&self) -> &Fixtures {
        self.fixtures
    }

    /// How far the tool with its tip at `p` is inside a fixture's clearance,
    /// and which: the deepest of them; `None` where it is in none.
    pub fn inside_at(&self, p: DVec3) -> Option<Inside> {
        self.deepest(|k| k.in_at(p).map(|depth| (depth, p)))
    }

    /// How far the tool moved along `m`, from `from`, goes inside a
    /// fixture's clearance at worst, which, and where: exactly along a
    /// straight move, and along an arc to a share of the slack
    /// ([`KeepOut::along`]); `None` where it goes in none.
    pub fn along<F: FeedKind>(&self, from: DVec3, m: &Move<F>) -> Option<Inside> {
        self.deepest(|k| k.along(from, m).deepest)
    }

    /// Whether the tool moved along `m`, from `from`, is shown to go inside
    /// no fixture's clearance.
    pub fn keeps_out<F: FeedKind>(&self, from: DVec3, m: &Move<F>) -> bool {
        self.each.iter().all(|k| k.keeps_out(from, m))
    }

    /// Whether the tool moved straight from `a` to `b` is shown to go inside
    /// no fixture's clearance.
    pub fn clear(&self, a: DVec3, b: DVec3) -> bool {
        self.each.iter().all(|k| k.clear(a, b))
    }

    /// The lowest the tool's tip may go across, level, from `a` to `b` seen
    /// from above, and keep out of every fixture's clearance: exactly where
    /// the tool grown comes to rest highest dropped along the way. `None`
    /// where none is in its way at any height.
    pub fn across(&self, a: DVec2, b: DVec2) -> Option<f64> {
        self.each
            .iter()
            .filter_map(|k| k.highest_along(a, b))
            .reduce(f64::max)
    }

    /// The deepest any fixture's answer is, and which.
    fn deepest(&self, of: impl Fn(&KeepOut<'_>) -> Option<(f64, DVec3)>) -> Option<Inside> {
        self.each
            .iter()
            .enumerate()
            .filter_map(|(fixture, k)| {
                let (depth, at) = of(k)?;
                Some(Inside { fixture, depth, at })
            })
            .reduce(|a, b| if b.depth > a.depth { b } else { a })
    }
}

/// How high a link crosses and where it may stay down, as `inner` says, and
/// also keeping the tool out of every fixture's clearance, where `held`
/// holds it over the setup's fixtures: a crossing rises over any fixture in
/// its way, a link that would stay down within a clearance is lifted, and a
/// lead, a helix or a ramp that would come within one is not made. Where
/// there is nothing to hold, it is `inner` and nothing else.
///
/// A crossing over a fixture taller than the operation's clearance height
/// goes above it: nothing knows yet how high the machine can lift.
pub struct ClearOfFixtures<'a, C> {
    /// How high the tool must cross for everything but the fixtures.
    pub inner: &'a C,
    /// The tool held over the fixtures, grown by all of each clearance;
    /// none where the setup has none.
    pub held: Option<&'a Held<'a>>,
}

impl<C: Clearance> Clearance for ClearOfFixtures<'_, C> {
    fn safe_z(&self, from: DVec2, to: DVec2, tool_radius: f64) -> f64 {
        let z = self.inner.safe_z(from, to, tool_radius);
        self.held
            .and_then(|h| h.across(from, to))
            .map_or(z, |over| z.max(over))
    }

    fn keeps_clear(&self, from: DVec3, way: &[DVec3]) -> bool {
        self.inner.keeps_clear(from, way)
            && self.held.is_none_or(|h| {
                let mut at = from;
                way.iter().all(|&p| {
                    let clear = h.clear(at, p);
                    at = p;
                    clear
                })
            })
    }

    fn keeps_off<F: FeedKind>(&self, from: DVec3, moves: &[Move<F>]) -> bool {
        self.inner.keeps_off(from, moves)
            && self.held.is_none_or(|h| {
                let mut at = from;
                moves.iter().all(|m| {
                    let clear = h.keeps_out(at, m);
                    at = m.to;
                    clear
                })
            })
    }

    fn apart(&self, from: DVec2, to: DVec2) -> bool {
        self.inner.apart(from, to)
    }
}

/// The tool, `cutter` with the flat-ended `cylinders` above it, each a
/// radius and how high its bottom is, grown by `by`, as pieces over `f`.
fn pieces_over<'f>(
    f: &'f Fixture,
    cutter: &Cutter,
    cylinders: &[(f64, f64)],
    by: f64,
) -> Result<Vec<Piece<'f>>, ToolError> {
    Ok(grown_pieces(cutter, cylinders, by)?
        .into_iter()
        .map(|(tool, above)| Piece {
            cutter: DropCutter::sharing(&f.mesh, Arc::clone(&f.bvh)),
            tool,
            above,
        })
        .collect())
}

/// The tool, `cutter` with the flat-ended `cylinders` above it, grown by
/// `by`, as convex pieces, each a tool and how far its tip is above the
/// cutter's: what the check drops onto a fixture ([`pieces_over`]) and what
/// the region at a level is cut into bands from ([`Fixtures::reach`]), so the
/// two hold the same tool.
fn grown_pieces(
    cutter: &Cutter,
    cylinders: &[(f64, f64)],
    by: f64,
) -> Result<Vec<(EffectiveTool, f64)>, ToolError> {
    let mut out = grown(cutter, by)?;
    for &(radius, bottom) in cylinders {
        out.push(grown_cylinder(radius, bottom, by)?);
    }
    Ok(out)
}

/// `cutter` grown by a ball of `by` all round, or shrunk where `by` is less
/// than nothing, as convex pieces, each a tool and how far its tip is above
/// the cutter's (the module's docs). A cutter that cannot be shrunk so, past
/// nothing, is taken that much lower instead, which holds the shrunk one
/// inside it, as the part's check takes it ([`KeepOut::new`]).
fn grown(cutter: &Cutter, by: f64) -> Result<Vec<(EffectiveTool, f64)>, ToolError> {
    match cutter {
        Cutter::Cone(cone) if by > 0.0 => cone_grown(cone, by),
        _ => match Allowance::isotropic(by)
            .ok()
            .and_then(|a| EffectiveTool::of(cutter, a).ok())
        {
            Some(tool) => Ok(vec![(tool, 0.0)]),
            None => Ok(vec![(EffectiveTool::of(cutter, Allowance::none())?, -by)]),
        },
    }
}

/// A V-bit `cone` grown by a ball of `by`, more than nothing: its rounded
/// tip, its flank moved out and its rounded rim (the module's docs), as the
/// cutter's own stock to leave grows one ([`ball_grown_cone`]).
fn cone_grown(cone: &Cone, by: f64) -> Result<Vec<(EffectiveTool, f64)>, ToolError> {
    ball_grown_cone(cone, by)?
        .into_iter()
        .map(|(shape, above)| Ok((EffectiveTool::of(&shape, Allowance::none())?, above)))
        .collect()
}

/// A flat-ended cylinder of `radius`, its bottom `bottom` above the tip,
/// grown by a ball of `by`, or shrunk: a corner-radius tool set that high.
fn grown_cylinder(radius: f64, bottom: f64, by: f64) -> Result<(EffectiveTool, f64), ToolError> {
    let flat = Flat::new(radius)?;
    match Allowance::isotropic(by)
        .ok()
        .and_then(|a| EffectiveTool::new(&flat, a).ok())
    {
        Some(tool) => Ok((tool, bottom)),
        None => Ok((EffectiveTool::new(&flat, Allowance::none())?, bottom - by)),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
