//! Whether a tool moved along a line keeps out of the part: one question,
//! asked by whatever lays moves on the part as it lays them, and by the check
//! that refuses a program that cuts into the part (CC112).
//!
//! # The question
//!
//! Is the tool, shrunk all round by the slack (`K ⊖ s`), clear of the part
//! everywhere along the move? Clear means no point of the part is inside it.
//! Where it is not, the move goes more than the slack into the part. A tool
//! that cannot be shrunk so, past nothing, is taken the slack lower instead,
//! which holds the shrunk one inside it.
//!
//! # Along a straight move
//!
//! The answer is exact, to rounding, with no spacing and nothing left
//! undecided. For one triangle `T`, the places a convex tool's tip can be
//! while the tool meets `T` are `T ⊕ (−K)`, the sum of two convex sets, and
//! so convex. Where the tool comes to rest dropped onto `T` alone is that
//! set's upper boundary, so **the drop onto one triangle is a concave
//! function of where the tool is seen from above**, on the convex region
//! where the tool is over `T` at all. Along a straight move the tool's place
//! seen from above and its tip's height are both linear in how far along it
//! is, `t`, so for each triangle
//!
//! ```text
//! g(t) = drop onto T at the move's place at t − the tip's height at t
//! ```
//!
//! is concave on an interval of `t`, and minus infinity outside it. The move
//! is clear exactly when no triangle's `g` is ever above nothing, and it
//! goes in, at worst, by the greatest `g` of any.
//!
//! A concave function's greatest is bounded from what is known of it: on
//! either side of two points it is no higher than the line through them
//! carried on. So each triangle is asked, and it is decided by a bound
//! that holds, not by a sample:
//!
//! 1. Only the triangles the tool could reach anywhere along the move, from
//!    the part's index: within the tool's widest radius of the move seen
//!    from above, and with a highest point no lower than the tip goes less
//!    what holds the tool off it, since a drop never rests the tip above
//!    the highest point it touches.
//! 2. `g` at the move's ends and middle. Where all three are finite, on each
//!    half `g` is at most the line through the other two carried on, so it
//!    is nowhere above `g(m) + max(0, g(m) − g(a), g(m) − g(b))`: where that
//!    is not above nothing, the triangle is clear.
//! 3. Otherwise the triangle is searched: the stretch where `g` is finite
//!    is narrowed from where it is not, and the stretch with the highest
//!    bound is halved, until the bound is not above nothing (clear) or a
//!    point of `g` is above it (in; for the check, on until its greatest is
//!    within a ten-thousandth of a micron). It ends at rounding.
//!
//! This holds for a tool grown by stock to leave and one shrunk by the
//! slack alike, as both are convex. **The condition is a convex tool**: a
//! tool with an undercut, wider above than below somewhere, is not, and
//! camcraft has none ([`camcraft_job::tool_shape::Cutter`]: a bullnose, of which
//! a flat and a ball mill are two, and a cone).
//!
//! # Known without a drop
//!
//! What lays moves on the part knows more, and asks first what that shows
//! alone, with no triangle looked at. Two points of a straight move `L`
//! apart seen from above and `Δz` apart in height: every point between is
//! within `h = L / 2` across and `Δz / 2` up or down of one of them. The
//! tool placed between, shrunk by `s`, lies inside the tools placed at the
//! two, each grown back by its covering error
//!
//! ```text
//! e = max(r − √(r² − h²), ρ(√(f² + h²))) + |Δz| / 2
//! ```
//!
//! `r` its widest radius, `f` its flat end's, nothing where it has none, and
//! `ρ(d)` how far its profile has risen `d` from its axis. At its side, a
//! circle of the tool between lies within `r − √(r² − h²)` of the two at the
//! ends beside. Its flat end reaches `f` from the axis square to the move,
//! `√(f² + h²)` from the axes of the two, and is within the rise of the
//! profile there of them, as every circle up the profile is: a cone's flat
//! tip, narrow beside its side, leaves the more between. The height adds.
//! Grown back by `e`, `K ⊖ s` is inside `K ⊖ (s − e)`.
//!
//! Where the tool as held, not shrunk, is `p` below where it would rest
//! (nothing where it is on the part or above it), it raised by `p` is clear,
//! and `K ⊖ p`, which lies inside it so raised, is clear where it is. So a
//! stretch is clear when `e <= s − max(p)` of its two ends. A maker knows
//! `p` at its points: nothing where it dropped the tool or found it beside a
//! wall, and at a chord's middle how far the drop there stands above the
//! chord. Its spans are shown clear so wherever they are short enough, and
//! asked as above where they are not.
//!
//! # Along an arc
//!
//! `g` is not concave along an arc. An arc is walked as chords, each point
//! of the arc within `δ` of the point of its chord the same share along,
//! and the chords asked with the tool shrunk by `s − δ` rather than `s`:
//! the tool shrunk by `s` moved `δ` lies inside the tool shrunk by `s − δ`,
//! so a chord shown clear so shows its stretch of the arc clear. `δ` is a
//! quarter of the slack first, and where that does not show the arc clear,
//! a thirty-second, then a 256th; what is in then is in by no less than
//! that share of the slack short of it.

mod exact;

use glam::{DVec2, DVec3};

use crate::cutter::allowance::{Allowance, EffectiveTool};
use crate::cutter::contact::{APART, Contact, Holder, Kind, side_contact};
use crate::cutter::dropcutter::{DropCutter, DropTest};
use crate::cutter::placed::{Cleared, Placed};
use crate::cutter::surfaces::{Seat, by_an_edge};
use crate::path::toolpath::{FeedKind, Move, MoveKind};
use camcraft_job::tool_shape::{ToolError, ToolProfile};
use exact::{Faces, Found};

/// The shares of the slack an arc's chords may stray from it, finest last
/// (the module's docs, "Along an arc").
const ARC_SHARES: [f64; 3] = [4.0, 32.0, 256.0];

/// What a move did: how far past the slack it went in at worst, and where,
/// and how many single-triangle tests told.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Verdict {
    /// How far the tool, shrunk by the slack, came to rest above its tip at
    /// worst, and where: `None` where it nowhere did.
    pub deepest: Option<(f64, DVec3)>,
    /// Single-triangle tests made.
    pub tests: u64,
}

impl Verdict {
    /// Whether the move is shown clear.
    pub fn clear(&self) -> bool {
        self.deepest.is_none()
    }
}

/// One convex piece of a tool made of several, as it meets a mesh
/// ([`KeepOut::of_pieces`]): a cutter's grown tip, its flank or its rim, or
/// a cylinder of its shank or holder.
#[derive(Debug, Clone)]
pub struct Piece<'s> {
    /// The mesh it meets.
    pub cutter: DropCutter<'s>,
    /// Its shape, as a tool of its own.
    pub tool: EffectiveTool,
    /// How far its own tip is above the whole tool's, in millimetres: its
    /// drop taken this much lower is where the whole tool's tip would be.
    pub above: f64,
}

/// A seat asked whether moves keep out of the part ([`KeepOut::new`]).
#[derive(Debug)]
pub struct KeepOut<'s> {
    /// The tool shrunk by the slack, as it meets each group of faces.
    full: Vec<Faces<'s>>,
    /// For arcs: each share of the slack its chords may stray, and the tool
    /// shrunk by the slack less that.
    arcs: Vec<(f64, Vec<Faces<'s>>)>,
    slack: f64,
}

impl<'s> KeepOut<'s> {
    /// `seat`'s tool, as it meets each group of faces, asked to `slack`:
    /// resting on anything of the part, machined or avoided.
    pub fn new(seat: &Seat<'s>, slack: f64) -> Self {
        Self::of(seat, slack, false)
    }

    /// As [`KeepOut::new`], resting only on the faces `seat` machines.
    pub fn machined(seat: &Seat<'s>, slack: f64) -> Self {
        Self::of(seat, slack, true)
    }

    fn of(seat: &Seat<'s>, slack: f64, machined_only: bool) -> Self {
        let shrunk = |by: f64| -> Vec<Faces<'s>> {
            let (faces, lower) = match Allowance::isotropic(-by)
                .ok()
                .and_then(|a| seat.shrunk(a).ok())
            {
                Some(s) => (s.faces(), 0.0),
                None => (seat.faces(), by),
            };
            faces
                .into_iter()
                .filter(|&(_, _, machined, _)| machined || !machined_only)
                .map(|(cutter, tool, ..)| Faces {
                    cutter,
                    tool,
                    lower,
                })
                .collect()
        };
        Self {
            full: shrunk(slack),
            arcs: ARC_SHARES
                .iter()
                .map(|share| (slack / share, shrunk(slack - slack / share)))
                .collect(),
            slack,
        }
    }

    /// A tool made of convex pieces, each over a mesh of its own, asked to
    /// keep out of them grown by `by` all round, or shrunk where `by` is less
    /// than nothing: `pieces(by)` gives them so grown. Along an arc its
    /// chords stray from it by a share of `slack`, and the pieces are grown
    /// that much more for them (the module's docs, "Along an arc"). What is
    /// in anywhere along a move is in where any piece is, and as deep as the
    /// deepest: each piece is asked as the one tool of [`KeepOut::new`] is,
    /// exactly along a straight move, so the whole is.
    pub fn of_pieces(
        pieces: impl Fn(f64) -> Result<Vec<Piece<'s>>, ToolError>,
        by: f64,
        slack: f64,
    ) -> Result<Self, ToolError> {
        let faces = |by: f64| -> Result<Vec<Faces<'s>>, ToolError> {
            Ok(pieces(by)?
                .into_iter()
                .map(|p| Faces {
                    cutter: p.cutter,
                    tool: p.tool,
                    lower: p.above,
                })
                .collect())
        };
        Ok(Self {
            full: faces(by)?,
            arcs: ARC_SHARES
                .iter()
                .map(|share| Ok((slack / share, faces(by + slack / share)?)))
                .collect::<Result<_, ToolError>>()?,
            slack,
        })
    }

    /// The slack it keeps the tool out to.
    pub fn slack(&self) -> f64 {
        self.slack
    }

    /// How far above `p` the tool's tip comes to rest dropped at `p`, at
    /// worst, where that is above it by more than rounding: how far the tool
    /// with its tip at `p` is in.
    pub fn in_at(&self, p: DVec3) -> Option<f64> {
        let over = self
            .full
            .iter()
            .filter_map(|f| Some(f.cutter.drop_at(&f.tool, p.x, p.y)? - f.lower - p.z))
            .reduce(f64::max)?;
        (over > exact::ROUNDING).then_some(over)
    }

    /// The highest the tool's tip comes to rest dropped anywhere along the
    /// straight line from `a` to `b` seen from above, to rounding: the
    /// lowest a move across along it, level, keeps out. `None` where it
    /// comes to rest on nothing along it. Asked as how far a level move along
    /// it below everything goes in, so exactly.
    pub fn highest_along(&self, a: DVec2, b: DVec2) -> Option<f64> {
        // Below where any piece could come to rest on anything: under its
        // lowest triangle by the piece's whole height at its rim, and by what
        // it is held off by and set above the tip.
        let below = self
            .full
            .iter()
            .filter_map(|f| {
                let low = f.cutter.mesh().bounds()?.min.z;
                let rim = f.tool.height_at(f.tool.max_radius()).unwrap_or(0.0);
                Some(low - rim - f.tool.above_contact().abs() - f.lower.abs())
            })
            .reduce(f64::min)?
            - 1.0;
        let found = exact::into(&self.full, (a.extend(below), b.extend(below)), false);
        found.deepest.map(|(over, _)| below + over)
    }

    /// The straight move from `a` to `b`.
    pub fn straight(&self, a: DVec3, b: DVec3) -> Verdict {
        verdict(&exact::into(&self.full, (a, b), false), |t| a.lerp(b, t))
    }

    /// Whether the straight move from `a` to `b` is shown clear.
    pub fn clear(&self, a: DVec3, b: DVec3) -> bool {
        exact::into(&self.full, (a, b), true).deepest.is_none()
    }

    /// Move `m`, from `from`: how far it goes in at worst, and where.
    pub fn along<F: FeedKind>(&self, from: DVec3, m: &Move<F>) -> Verdict {
        self.moved(from, m, false)
    }

    /// Whether move `m`, from `from`, is shown clear.
    pub fn keeps_out<F: FeedKind>(&self, from: DVec3, m: &Move<F>) -> bool {
        self.moved(from, m, true).clear()
    }

    /// Whether the straight move from `a` to `b` is shown clear, where the
    /// tool as held is on the part at `a` and at `b` and not in it, as where
    /// it was dropped, or found beside a wall; and, where it was dropped
    /// straight below the move's middle, came to rest at `middle` (see the
    /// module's docs, "Known without a drop").
    pub fn clear_between(&self, a: DVec3, b: DVec3, middle: Option<DVec3>) -> bool {
        let whole = (a.truncate().distance(b.truncate()), (b.z - a.z).abs());
        let known: &[(f64, f64)] = match middle {
            Some(r) => &[(0.0, 0.0), (0.5, r.z - a.lerp(b, 0.5).z), (1.0, 0.0)],
            None => &[(0.0, 0.0), (1.0, 0.0)],
        };
        let shown = known.windows(2).all(|w| match w {
            [(ta, pa), (tb, pb)] => self.error(tb - ta, whole) <= self.slack - pa.max(*pb).max(0.0),
            _ => true,
        });
        if shown {
            return true;
        }
        exact::into(&self.full, (a, b), true).deepest.is_none()
    }

    /// The straight move from `a` to `b`, where it is shown clear
    /// ([`clear_between`](Self::clear_between)): `middle` where the tool was
    /// dropped straight below the move's middle.
    pub fn cleared(&self, a: Placed, b: Placed, middle: Option<Placed>) -> Option<Cleared> {
        self.clear_between(a.at(), b.at(), middle.map(Placed::at))
            .then(|| Cleared::by_the_check(a, b))
    }

    /// Move `m` from `from`, to its worst or, given `first`, until it is
    /// found in at all.
    fn moved<F: FeedKind>(&self, from: DVec3, m: &Move<F>, first: bool) -> Verdict {
        let MoveKind::Arc(arc) = m.kind else {
            let found = exact::into(&self.full, (from, m.to), first);
            return verdict(&found, |t| from.lerp(m.to, t));
        };
        let mut tests = 0;
        let radius = arc.radius(from);
        let mut deepest = None;
        for (stray, faces) in &self.arcs {
            // Chords whose every point is within `stray` of the arc's point
            // the same share along: within √2 of their sagitta, under a
            // quarter turn each.
            let sagitta = stray / std::f64::consts::SQRT_2;
            let widest = if sagitta < radius {
                2.0 * (1.0 - sagitta / radius).acos()
            } else {
                std::f64::consts::FRAC_PI_2
            }
            .min(std::f64::consts::FRAC_PI_2);
            let n = (arc.sweep.abs() / widest).ceil().clamp(1.0, 1e6);
            let mut this = Found::default();
            let mut at = from;
            let mut k = 0.0;
            while k < n {
                let to = if k + 1.0 >= n {
                    m.to
                } else {
                    m.point_at(from, (k + 1.0) / n)
                };
                let piece = exact::into(faces, (at, to), first);
                this.and(&piece, |t| (k + t) / n);
                if first && this.deepest.is_some() {
                    break;
                }
                at = to;
                k += 1.0;
            }
            tests += this.tests;
            deepest = this.deepest;
            if deepest.is_none() {
                break;
            }
        }
        Verdict {
            deepest: deepest.map(|(over, t)| (over, m.point_at(from, t))),
            tests,
        }
    }

    /// The covering error between two points `share` of a move `whole`,
    /// `(flat, climb)`, apart, the most of any group's tool shrunk: the
    /// module's docs, "Known without a drop".
    fn error(&self, share: f64, (flat, climb): (f64, f64)) -> f64 {
        let h = 0.5 * share * flat;
        let one = |tool: &EffectiveTool| {
            let r = tool.max_radius();
            let side = if h < r {
                r - (r * r - h * h).sqrt()
            } else {
                f64::INFINITY
            };
            // A tool flat right across has no edge but its side.
            let flat = tool.radius_at(0.0);
            let tip = if flat < r {
                tool.height_at(flat.hypot(h)).unwrap_or(f64::INFINITY)
            } else {
                0.0
            };
            side.max(tip)
        };
        let worst = self
            .full
            .iter()
            .map(|f| one(&f.tool))
            .fold(f64::NEG_INFINITY, f64::max);
        if worst.is_finite() {
            worst + 0.5 * share * climb
        } else {
            f64::INFINITY
        }
    }
}

/// What `found` says, its places along the move found by `at`.
fn verdict(found: &Found, at: impl Fn(f64) -> DVec3) -> Verdict {
    Verdict {
        deepest: found.deepest.map(|(over, t)| (over, at(t))),
        tests: found.tests,
    }
}

/// Where a tool moved straight first goes into the part
/// ([`Sweep::first_entry`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Touch {
    /// It touches nothing all along the move.
    Never,
    /// It starts already in the part, past rounding.
    StartsIn,
    /// It first goes into the part a share `t` of the way along, its tip at
    /// `tip`, as `by` says: resting on the part where the tip is where a drop
    /// there would rest it, or meeting it with its upright side where it comes
    /// against the part from the side, at its full radius.
    At {
        /// How far along the move, from 0 to 1.
        t: f64,
        /// Where the tip is then.
        tip: DVec3,
        /// What it touches, and how.
        by: Holder,
    },
}

impl Touch {
    /// Where the move placed the tool's tip: where it first goes into the
    /// part, clear there and a hair on in; none where it never does, or
    /// starts in it.
    pub fn placed(&self) -> Option<Placed> {
        match *self {
            Touch::At { tip, .. } => Some(Placed::by_a_question(tip)),
            Touch::Never | Touch::StartsIn => None,
        }
    }
}

/// How far below where a drop would rest it the tip may be at a touch and
/// the tool still rest on the part there, in millimetres; further below, it
/// has come against the part from the side.
const RESTING: f64 = 1e-6;

/// A seat asked where its tool, moved straight, first goes into the part: the
/// tool as held, with nothing shrunk (the module's docs).
#[derive(Debug)]
pub struct Sweep<'s> {
    faces: Vec<Faces<'s>>,
    /// Whether each of `faces` is of a group machined, and which group, by
    /// its place among the seat's: a tool grown as pieces meets a group once
    /// for each.
    machined: Vec<bool>,
    groups: Vec<usize>,
}

impl<'s> Sweep<'s> {
    /// `seat`'s tool as it meets each group of the part's faces.
    pub fn new(seat: &Seat<'s>) -> Self {
        let mut sweep = Self {
            faces: Vec::new(),
            machined: Vec::new(),
            groups: Vec::new(),
        };
        for (cutter, tool, machined, group) in seat.faces() {
            sweep.faces.push(Faces {
                cutter,
                tool,
                lower: 0.0,
            });
            sweep.machined.push(machined);
            sweep.groups.push(group);
        }
        sweep
    }

    /// The group `face`, one of its faces, is of.
    fn group(&self, face: usize) -> usize {
        self.groups.get(face).copied().unwrap_or(face)
    }

    /// The tool, its tip moved straight from `a` to `b`, level or not: where
    /// it first goes into the part, the part first rising above it, and
    /// against what; or that it never does; or that it starts already in it.
    /// What the tool stands on is left out: it is in where a triangle's own
    /// drop stands more than a hair above the tip (`exact::ABOVE`, 1e-10 mm,
    /// past the rounding of a level face's drop). The share given is the last
    /// place found not in, so the tool there is clear, to rounding, and a
    /// hair further on is in; where the drop leaps, at the edge of the tool's
    /// reach, it touches there with its side. Exact to rounding: on each
    /// triangle where the tool is in is an interval of the move, and the
    /// entry is the least of their near ends.
    pub fn first_entry(&self, a: DVec3, b: DVec3) -> Touch {
        self.told(a, b, exact::first_entry(&self.faces, (a, b)))
    }

    /// As [`first_entry`](Self::first_entry), and, where it goes in, what
    /// holds the tool there, as a drop's rest says it
    /// ([`Seat::rest_in`](crate::cutter::surfaces::Seat::rest_in)): whether
    /// a triangle gone into there is of a group machined, a machined one
    /// winning a tie, and whether that group's triangles gone into there
    /// hold it by a sharp convex edge alone.
    pub fn first_entry_held(&self, a: DVec3, b: DVec3) -> (Touch, Option<(bool, bool)>) {
        self.held(a, b, exact::first_entry(&self.faces, (a, b)))
    }

    /// As [`first_entry_held`](Self::first_entry_held), every place along the
    /// move a drop: what the tests hold it to.
    pub fn first_entry_held_as_it_was(&self, a: DVec3, b: DVec3) -> (Touch, Option<(bool, bool)>) {
        let first = exact::as_it_was::first_as_it_was(&self.faces, (a, b));
        self.held(a, b, first)
    }

    /// `first`, what the move from `a` to `b` meets, told, and what holds the
    /// tool there.
    fn held(&self, a: DVec3, b: DVec3, first: exact::First) -> (Touch, Option<(bool, bool)>) {
        let held = match &first {
            exact::First::At { by, .. } => {
                let machined = |face: usize| self.machined.get(face).copied();
                let group = by
                    .iter()
                    .map(|&(face, _)| face)
                    .find(|&face| machined(face) == Some(true))
                    .or_else(|| by.first().map(|&(face, _)| face));
                group.and_then(|g| {
                    // Its triangles gone into there, by any piece of the tool.
                    let holding: Vec<u32> = by
                        .iter()
                        .filter(|&&(face, _)| self.group(face) == self.group(g))
                        .map(|&(_, t)| t)
                        .collect();
                    let rolling = self
                        .faces
                        .get(g)
                        .is_some_and(|f| by_an_edge(f.cutter.mesh(), &holding));
                    Some((machined(g)?, rolling))
                })
            }
            _ => None,
        };
        (self.told(a, b, first), held)
    }

    /// What `first` found along the move from `a` to `b`, with how the tool
    /// touches there.
    fn told(&self, a: DVec3, b: DVec3, first: exact::First) -> Touch {
        match first {
            exact::First::Never => Touch::Never,
            exact::First::StartsIn { .. } => Touch::StartsIn,
            exact::First::At { t, by } => {
                let tip = a.lerp(b, t);
                // Each triangle touched there, and how.
                let touched: Vec<Holder> = by
                    .into_iter()
                    .filter_map(|(face, triangle)| {
                        let f = self.faces.get(face)?;
                        let tri = f.cutter.triangle(triangle)?;
                        let rests = f
                            .tool
                            .drop_triangle(tip.x, tip.y, &tri)
                            .is_some_and(|z| z - tip.z <= RESTING);
                        let contact =
                            match rests.then(|| f.tool.contact_triangle(tip.x, tip.y, &tri)) {
                                Some(Some(c)) => Contact { z: tip.z, ..c },
                                _ => side_contact(&f.tool, tip.truncate(), tip.z, &tri),
                            };
                        Some(Holder {
                            group: self.group(face),
                            machined: self.machined.get(face).copied().unwrap_or(true),
                            triangle,
                            contact,
                        })
                    })
                    .collect();
                // Where the tool rests on one, that; else where its side meets
                // the lowest, a line of contact running up as far as any of
                // them carries it at the same place.
                let rests = touched
                    .iter()
                    .find(|h| h.contact.kind == Kind::Rests)
                    .copied();
                let side = || {
                    let low = touched
                        .iter()
                        .min_by(|p, q| p.contact.at.z.total_cmp(&q.contact.at.z))
                        .copied()?;
                    let up_to = touched
                        .iter()
                        .filter(|h| {
                            h.contact.at.truncate().distance(low.contact.at.truncate()) <= APART
                        })
                        .filter_map(|h| match h.contact.kind {
                            Kind::Side { up_to } => Some(up_to),
                            Kind::Rests => None,
                        })
                        .fold(low.contact.at.z, f64::max);
                    Some(Holder {
                        contact: Contact {
                            kind: Kind::Side { up_to },
                            ..low.contact
                        },
                        ..low
                    })
                };
                match rests.or_else(side) {
                    Some(by) => Touch::At { t, tip, by },
                    None => Touch::Never,
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use camcraft_geom::mesh::TriMesh;
    use camcraft_geom::synthetic::cuboid;
    use camcraft_job::tool_shape::{Bullnose, Cone, Cutter};
    use glam::dvec3;

    use super::*;
    use crate::cutter::surfaces::PartSurfaces;

    /// What is known without a drop is so: over the edge of a step, a chord
    /// shown clear by its ends and its middle, each dropped, is clear by every
    /// triangle asked, whatever the tool's shape. A cone with a flat tip was
    /// shown clear with its tip's rim past the tolerance in the edge.
    #[test]
    fn a_chord_shown_clear_over_an_edge_is_clear() {
        let step = TriMesh::merged(&[
            &cuboid(dvec3(-10.0, -10.0, -6.0), dvec3(0.0, 10.0, 0.0)),
            &cuboid(dvec3(0.0, -10.0, -6.0), dvec3(10.0, 10.0, -5.0)),
        ])
        .unwrap();
        let part = PartSurfaces::whole(DropCutter::new(&step));
        let cone = |tip: f64, half: f64| Cone::new(6.0, tip, half).unwrap().into();
        let bull = |corner: f64| Bullnose::new(3.0, corner).unwrap().into();
        let tools: [Cutter; 7] = [
            cone(1.0, 0.5),
            cone(0.1, 0.5),
            cone(2.0, 1.0),
            cone(0.0, 0.8),
            bull(0.0),
            bull(1.0),
            bull(3.0),
        ];
        let mut shown = 0;
        for tool in tools {
            let seat_tool = EffectiveTool::of(&tool, Allowance::none()).unwrap();
            let seat = part.under(&seat_tool).unwrap();
            let keep = KeepOut::new(&seat, 0.01);
            let mut scratch = Vec::new();
            let mut at = |x: f64| dvec3(x, 0.1, seat.drop_at_in(x, 0.1, &mut scratch).unwrap());
            for from in (0..700).map(|i| f64::from(i) * 0.005) {
                for long in [0.02, 0.05, 0.1, 0.3] {
                    let (a, b) = (at(from), at(from + long));
                    if keep.clear_between(a, b, Some(at(from + 0.5 * long))) {
                        shown += 1;
                        let into = exact::into(&keep.full, (a, b), true).deepest;
                        assert_eq!(into, None, "{tool:?} from {a} to {b}");
                    }
                }
            }
        }
        assert!(shown > 10_000, "{shown}");
    }
}
