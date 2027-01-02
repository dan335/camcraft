//! How a pass is entered: straight down, down a vertical lead, down a helix
//! beside it, or ramped along the pass itself.

use std::f64::consts::{PI, TAU};

use camcraft_geom::arc::Arc;
use glam::{DVec2, DVec3, dvec3};

use super::{Clearance, EntryKind, Linker, Material, Ramp, Surface};
use crate::path::toolpath::{FeedKind, Hand, Move, MoveKind, MoveRole, starting_at, turns_about_z};

/// How a pass is entered, planned before the height it starts from is known.
pub(super) enum Way<F> {
    /// Straight down onto its start.
    Plunge,
    /// Straight down onto `top`, then along a vertical arc onto its start.
    Lead {
        /// Where the arc starts.
        top: DVec3,
        /// The arc.
        arc: Arc,
    },
    /// Down a helix in the waste onto `end`, then along `lead`, a vertical arc
    /// onto its start, if there is one; otherwise `end` is its start.
    Helix {
        /// Where the helix ends.
        end: DVec3,
        /// The level direction into the waste, square to the ring where it
        /// starts, which the helix is off to.
        aside: DVec2,
        /// Its radius, as the tool's centre goes.
        radius: f64,
        /// Whether it turns counter-clockwise seen from above.
        ccw: bool,
        /// The vertical arc after it.
        lead: Option<Arc>,
    },
    /// Down along the pass itself, from `start`, through `moves`, leaving out
    /// the pass's first `skip` moves, which it replaces.
    Ramp {
        /// Where it starts.
        start: DVec3,
        /// Its moves, the last ending where the pass is entered.
        moves: Vec<Move<F>>,
        /// How many of the pass's first moves it replaces.
        skip: usize,
    },
}

impl<F> Way<F> {
    /// How many of the pass's first moves it replaces, which are left out.
    pub(super) fn skip(&self) -> usize {
        match self {
            Way::Ramp { skip, .. } => *skip,
            _ => 0,
        }
    }

    /// Where it has come down to onto `to` before any vertical lead: `to`
    /// itself, the lead's top, or the helix's end.
    pub(super) fn bottom(&self, to: DVec3) -> DVec3 {
        match self {
            Way::Plunge | Way::Ramp { .. } => to,
            Way::Lead { top, .. } => *top,
            Way::Helix { end, .. } => *end,
        }
    }
}

/// The most times a ramp goes along an open pass, one way or back, before going
/// straight down is taken instead: a ramp is always gentler, so the limit is
/// only on how many moves the program takes for it, each a tiny way down.
const MAX_RAMP_LEGS: f64 = 1000.0;

/// The helixes tried, largest first, as shares of the helix radius asked for:
/// a quarter of it smaller each time, then the least asked for.
const HELIX_SIZES: [f64; 4] = [1.0, 0.75, 0.5, 0.25];

/// How many points round its circle a helix is looked at, to keep clear of
/// the part.
const HELIX_LOOKS: u32 = 32;

/// A helix, as the tool goes down it.
pub(super) struct Helix {
    /// Where it starts.
    pub(super) start: DVec3,
    /// Its turns, each at most one, the last a level one at the bottom, ending
    /// where it ends.
    pub(super) moves: Vec<(DVec3, Arc)>,
}

/// A lead along `arc` onto `to`, as the move it is, to be asked of.
pub(super) fn lead(to: DVec3, arc: Arc) -> Move<()> {
    Move {
        to,
        kind: MoveKind::Arc(arc),
        role: MoveRole::Lead,
        feed: Some(()),
    }
}

/// A piece of a path: where it starts, and the move from there.
#[derive(Debug, Clone, Copy)]
struct Seg<F> {
    from: DVec3,
    m: Move<F>,
}

impl<F: FeedKind> Seg<F> {
    /// How far it runs, seen from above.
    fn flat_length(&self) -> f64 {
        self.m.flat_length(self.from)
    }

    /// It run backwards.
    fn reversed(&self) -> Self {
        Seg {
            from: self.m.to,
            m: self.m.reversed(self.from),
        }
    }

    /// Its first fraction `f`.
    fn head(&self, f: f64) -> Self {
        let m = match self.m.kind {
            MoveKind::Linear => Move {
                to: self.from.lerp(self.m.to, f),
                ..self.m
            },
            MoveKind::Arc(a) => {
                let (head, mid, _) = a.split(self.from, self.m.to, f);
                Move {
                    to: mid,
                    kind: MoveKind::Arc(head),
                    ..self.m
                }
            }
        };
        Seg { from: self.from, m }
    }
}

/// The pieces of `moves`, the first starting at `from`.
fn segs<F: FeedKind>(from: DVec3, moves: &[Move<F>]) -> Vec<Seg<F>> {
    starting_at(from, moves)
        .map(|(from, m)| Seg { from, m: *m })
        .collect()
}

/// Walk `run` millimetres, seen from above, along `lap`, pieces in the order
/// walked, round it as often as it takes: the pieces passed, the last cut short
/// where the walk ends. `None` for a lap with no length.
fn walk<F: FeedKind>(lap: &[Seg<F>], run: f64) -> Option<Vec<Seg<F>>> {
    // Measured once, however many times round it goes.
    let lengths: Vec<f64> = lap.iter().map(Seg::flat_length).collect();
    let total: f64 = lengths.iter().sum();
    if total.is_nan() || total <= 1e-9 {
        return None;
    }
    let mut out = Vec::new();
    let mut left = run;
    // Bounded: each lap is at least the ramp's minimum length long.
    for (s, &length) in lap
        .iter()
        .zip(&lengths)
        .cycle()
        .take(lap.len().saturating_mul(10_000))
    {
        if length >= left {
            if left > 1e-12 && length > 1e-12 {
                out.push(s.head(left / length));
            }
            return Some(out);
        }
        left -= length;
        out.push(*s);
    }
    None
}

impl<C: Clearance, M: Material, S: Surface, F: FeedKind> Linker<'_, C, M, S, F> {
    /// How `pass`, starting at `to`, is entered: down a helix or a ramp, where
    /// it is ramped into and one fits; otherwise straight down onto its
    /// vertical lead, where it has one that fits, or onto it. A helix climbs
    /// as the pass does, as `hand`, the side the pass was told its material
    /// is on, says, or where it was not told, as its operation does
    /// ([`LinkParams::helix_ccw`](super::LinkParams::helix_ccw)).
    pub(super) fn entry(&mut self, to: DVec3, pass: &[Move<F>], hand: Option<Hand>) -> Way<F> {
        let lead = self.lead_into(to, pass);
        let plain = || match lead {
            Some((top, arc)) => Way::Lead { top, arc },
            None => Way::Plunge,
        };
        let Some(ramp) = self.p.ramp else {
            return plain();
        };
        match self.p.entry {
            EntryKind::Plunge => plain(),
            EntryKind::Helix => {
                let ccw = hand.map_or(self.p.helix_ccw, |h| h == Hand::Right);
                self.helix_into(to, pass, lead, ramp, ccw)
                    .unwrap_or_else(plain)
            }
            EntryKind::Ramp => self.ramp_into(to, pass, ramp).unwrap_or_else(plain),
        }
    }

    /// Where `way` starts going down onto `to`: `to` itself for a plunge, the
    /// lead's top, where a ramp starts, or where its helix starts, from no
    /// higher than `from_z`, if given; where the helix would end, if there is
    /// none.
    pub(super) fn start_of(&self, way: &Way<F>, to: DVec3, from_z: Option<f64>) -> DVec3 {
        match way {
            Way::Plunge => to,
            Way::Lead { top, .. } => *top,
            Way::Helix {
                end,
                aside,
                radius,
                ccw,
                ..
            } => self
                .helix(*end, *aside, *radius, *ccw, from_z)
                .map_or(*end, |h| h.start),
            Way::Ramp { start, .. } => *start,
        }
    }

    /// The lead onto `pass` at `to`: down onto it along the part's normal,
    /// where the operation comes onto it so and that lead has room; otherwise
    /// the vertical lead, where it has one and it may be used: clear of the
    /// part, above the floor, and, unless it may go down through material,
    /// not in any. Where
    /// it starts, and the arc.
    fn lead_into(&mut self, to: DVec3, pass: &[Move<F>]) -> Option<(DVec3, Arc)> {
        let t = pass.first().and_then(|m| m.tangent_at(to, 0.0))?;
        let radius = self.p.lead_radius;
        let upright = lead_in(to, t, radius);
        if self.p.leads_off_the_part
            && let Some(lead) = self
                .lead_off_the_part(to, t, radius, upright.map(|(top, _)| top), true)
                .lead()
        {
            return Some(lead);
        }
        let (top, arc) = upright?;
        let clear = self.clear_of_part(top, &arc.chords(top, to, self.p.tolerance))
            && self.above_floor(top, to, &arc)
            && self.clearance.keeps_off(top, &[lead(to, arc)]);
        let dry = self.p.lead_in_material || self.top_at(top.truncate()).is_none_or(|m| m <= top.z);
        (clear && dry).then_some((top, arc))
    }

    /// Down a helix beside where `pass` starts, at `to`, then along `lead`,
    /// its vertical lead, if it has one: the largest helix clear of the part,
    /// no smaller than the least, if going straight down meets material at all:
    /// beside it the helix would only go round in air. Where there is no room
    /// for one, along the pass, where a pass with no room is ramped into.
    /// `None` for neither.
    fn helix_into(
        &self,
        to: DVec3,
        pass: &[Move<F>],
        lead: Option<(DVec3, Arc)>,
        ramp: Ramp<F>,
        ccw: bool,
    ) -> Option<Way<F>> {
        let end = lead.map_or(to, |(top, _)| top);
        // Straight down through air beside the material, not round in it.
        if !self.starts_in_material(end) && !self.starts_in_material(to) {
            return None;
        }
        // The ring where it starts: its first cut, after any lead. The waste is
        // on the side the helix turns towards, as the cut climbs, so a helix
        // off that side, touching the ring's line where it ends, runs on the
        // way the ring does.
        let along = starting_at(to, pass)
            .find(|(_, m)| m.role == MoveRole::Cut)
            .and_then(|(from, m)| m.tangent_at(from, 0.0))
            .or_else(|| pass.first().and_then(|m| m.tangent_at(to, 0.0)))
            .map(|t| t.truncate())
            .and_then(DVec2::try_normalize)?;
        let aside = if ccw { along.perp() } else { -along.perp() };
        let least = self.p.helix_min_radius.min(self.p.helix_radius);
        let fits = HELIX_SIZES
            .into_iter()
            .map(|k| self.p.helix_radius * k)
            .filter(|&r| r >= least - 1e-9)
            .chain(std::iter::once(least))
            .find(|&r| r > 1e-6 && self.helix_clear(end, aside, r));
        match fits {
            Some(radius) if self.helix(end, aside, radius, ccw, None).is_some() => {
                Some(Way::Helix {
                    end,
                    aside,
                    radius,
                    ccw,
                    lead: lead.map(|(_, arc)| arc),
                })
            }
            _ if self.p.ramp_where_no_helix => self.ramp_into(to, pass, ramp),
            _ => None,
        }
    }

    /// Down along `pass`, from `to`, at the ramp: `None` where it does not
    /// start in material or is too short to ramp along.
    fn ramp_into(&self, to: DVec3, pass: &[Move<F>], ramp: Ramp<F>) -> Option<Way<F>> {
        // A ring with leads is ramped into along the ring itself, from
        // its start, and entered there without its lead.
        let lead_in = pass.iter().take_while(|m| m.role == MoveRole::Lead).count();
        let lead_out = pass
            .iter()
            .rev()
            .take_while(|m| m.role == MoveRole::Lead)
            .count();
        let (onto, ring, skip) = match pass.get(lead_in..pass.len().saturating_sub(lead_out)) {
            Some(ring) if lead_in > 0 && !ring.is_empty() => {
                let onto = pass.get(lead_in - 1).map_or(to, |m| m.to);
                (onto, segs(onto, ring), lead_in)
            }
            _ => (to, segs(to, pass), 0),
        };
        if !self.starts_in_material(onto) {
            return None;
        }
        self.ramp_down(onto, &ring, ramp)
            .filter(|(start, moves)| self.clearance.keeps_off(*start, moves))
            .map(|(start, moves)| Way::Ramp { start, moves, skip })
    }

    /// Whether a pass starting at `to` starts in material, so is ramped into:
    /// some stands above it under the tool. Not where the tool only touches
    /// the stock's side, as at the end of a pass that runs out past it: it goes
    /// down in air there, and a helix would go round in it.
    fn starts_in_material(&self, to: DVec3) -> bool {
        let p = to.truncate();
        self.top_at(p).is_some_and(|t| t > to.z + 1e-6)
            && !self.material.beside_the_stock(p, self.p.tool_radius)
    }

    /// Whether a helix of `radius` off to `aside` of `end` keeps clear of the
    /// part down to `end`, grazing it at most, and of anything else the
    /// clearance knows of, a setup's fixtures, which are met from above too,
    /// so that its lowest turn keeping clear is all of it keeping clear.
    fn helix_clear(&self, end: DVec3, aside: DVec2, radius: f64) -> bool {
        let centre = end.truncate() + aside * radius;
        let looks = (0..HELIX_LOOKS).all(|k| {
            let turned = f64::from(k) * TAU / f64::from(HELIX_LOOKS);
            let p = centre + DVec2::from_angle(turned) * radius;
            self.surface.grazing_at(p).is_none_or(|z| z <= end.z + 1e-9)
        });
        // And the whole circle at its lowest kept out of the part, as the
        // check of the program asks it: two half turns about its axis.
        let start = (centre + DVec2::X * radius).extend(end.z);
        let half = |to: DVec3| Move::<()> {
            to,
            kind: MoveKind::Arc(Arc {
                centre: centre.extend(end.z),
                axis: DVec3::Z,
                sweep: PI,
            }),
            role: MoveRole::Ramp,
            feed: Some(()),
        };
        let across = (centre - DVec2::X * radius).extend(end.z);
        looks
            && self.surface.keeps_out(start, &half(across)) != Some(false)
            && self.surface.keeps_out(across, &half(start)) != Some(false)
            && self
                .clearance
                .keeps_off(start, &[half(across), half(start)])
    }

    /// The helix of `radius` down onto `end`, behind it as the pass sets off
    /// `aside`, from the safe distance above the material it goes down through,
    /// or from `from_z` if that is lower: at the ramp angle, and no steeper than
    /// the ramp's most in one turn, counter-clockwise seen from above where
    /// `ccw`. `None` where there is no material above `end` to go down through.
    pub(super) fn helix(
        &self,
        end: DVec3,
        aside: DVec2,
        radius: f64,
        ccw: bool,
        from_z: Option<f64>,
    ) -> Option<Helix> {
        let ramp = self.p.ramp?;
        let centre = end.truncate() + aside * radius;
        let material = self
            .material
            .highest(centre, centre, radius + self.p.tool_radius)?;
        if material <= end.z + 1e-6 {
            return None;
        }
        let top = material + self.p.safe_distance;
        let h0 = from_z.map_or(top, |z| z.min(top));
        if h0 <= end.z + 1e-9 {
            return None;
        }
        let lap = TAU * radius;
        let angle = self
            .p
            .ramp_stepdown
            .map_or(ramp.angle, |d| ramp.angle.min((d / lap).atan()));
        let turn = if ccw { 1.0 } else { -1.0 };
        let total = (h0 - end.z) / (radius * angle.tan());
        let back = end.truncate() - centre;
        let start = (centre + DVec2::from_angle(-turn * total).rotate(back)).extend(h0);
        let n = (total / TAU - 1e-9).ceil().max(1.0);
        let n = camcraft_geom::steps::bounded_count(n);
        let piece = turn * total / f64::from(n);
        let mut moves = (1..=n)
            .map(|k| {
                let f = f64::from(k) / f64::from(n);
                let p = if k == n {
                    end
                } else {
                    let xy = centre
                        + DVec2::from_angle(turn * total * f).rotate(start.truncate() - centre);
                    xy.extend(h0 + (end.z - h0) * f)
                };
                let arc = Arc {
                    centre: centre.extend(end.z),
                    axis: DVec3::Z,
                    sweep: piece,
                };
                (p, arc)
            })
            .collect::<Vec<_>>();
        // Then once round level at the bottom: a helix
        // leaves its circle cut deeper on one side than the other, by up to a
        // turn's descent, and the next depth's way in would cut that at feed.
        moves.push((
            end,
            Arc {
                centre: centre.extend(end.z),
                axis: DVec3::Z,
                sweep: turn * TAU,
            },
        ));
        Some(Helix { start, moves })
    }

    /// A ramp down onto `to` along `pass`, the pieces of a pass from `to`: in the
    /// direction it cuts, round it if it closes, back and forth along it if not.
    /// The pass stays within what may be cut at its height, and so at every
    /// height above, so the ramp cannot reach the part. It is the pass's own
    /// shape, arcs as helices, no steeper round a closed pass than the ramp's
    /// most in one lap. Where it starts, and its moves.
    ///
    /// `None` where the pass is too short to ramp along. A closed one is gone
    /// round, a helix, so one under a quarter of the tool's width round is too
    /// small. An open one is gone back and forth
    /// along, each way a little lower, which is gentler however short it is,
    /// going down no faster than the ramp's feed down its slope, where a plunge
    /// goes straight in at the plunge feed: too short only where it is next to
    /// nothing, or the ramp would go along it more than [`MAX_RAMP_LEGS`] times.
    fn ramp_down(
        &self,
        to: DVec3,
        pass: &[Seg<F>],
        ramp: Ramp<F>,
    ) -> Option<(DVec3, Vec<Move<F>>)> {
        let length: f64 = pass.iter().map(Seg::flat_length).sum();
        let end = pass.last()?.m.to;
        let closed = end.truncate().distance(to.truncate()) < 1e-6;
        let least = if closed {
            PI * 0.5 * self.p.tool_radius
        } else {
            2.0 * self.p.tolerance
        };
        if length.is_nan() || length < least {
            return None;
        }
        // Start above the highest material anywhere along the pass, so the ramp
        // never begins inside it: the material the tool would cut, a tolerance
        // in from its edge, as an arc's chords stray that far inside it and the
        // tool on them reaches past the slot the arc cut.
        let mut top = to.z;
        let reach = (self.p.tool_radius - self.p.tolerance).max(0.0);
        for s in pass {
            let mut a = s.from.truncate();
            for p in s.m.chords(s.from, self.p.tolerance) {
                if let Some(h) = self.material.highest(a, p.truncate(), reach) {
                    top = top.max(h);
                }
                a = p.truncate();
            }
        }
        let high = top + self.p.safe_distance;
        let angle = match self.p.ramp_stepdown {
            Some(d) if closed => ramp.angle.min((d / length).atan()),
            _ => ramp.angle,
        };
        let run = (high - to.z) / angle.tan();
        if !closed && run > MAX_RAMP_LEGS * length {
            return None;
        }
        // Walk away from the start: back round a closed pass, out along an open
        // one and back.
        let lap: Vec<Seg<F>> = if closed {
            pass.iter().rev().map(Seg::reversed).collect()
        } else {
            pass.iter()
                .copied()
                .chain(pass.iter().rev().map(Seg::reversed))
                .collect()
        };
        let walked = walk(&lap, run)?;
        // Then down it, towards the start: never below the pass itself, so it
        // rides over anything the pass rises over, such as a tab.
        let pieces: Vec<Seg<F>> = walked.iter().rev().map(Seg::reversed).collect();
        let first = pieces.first()?;
        let start = dvec3(first.from.x, first.from.y, high.max(first.from.z));
        let mut left = run;
        let mut at = start;
        let mut moves = Vec::with_capacity(pieces.len());
        let count = pieces.len();
        for (i, s) in pieces.iter().enumerate() {
            left -= s.flat_length();
            let z = (to.z + left.max(0.0) * angle.tan()).max(s.m.to.z);
            let p = if i + 1 == count {
                to
            } else {
                dvec3(s.m.to.x, s.m.to.y, z)
            };
            // Straight down only where it covers no ground: an arc all the way
            // about ends over where it starts, and is a lap of the ramp.
            let straight_down = p.z < at.z && s.flat_length() < 1e-9;
            let (role, feed) = if straight_down {
                (MoveRole::Plunge, self.p.plunge_feed)
            } else {
                (MoveRole::Ramp, ramp.feed)
            };
            match s.m.kind {
                MoveKind::Arc(a) if turns_about_z(&a) && !straight_down => {
                    moves.push(Move {
                        to: p,
                        kind: MoveKind::Arc(a),
                        role,
                        feed: Some(feed),
                    });
                }
                _ => moves.push(Move {
                    to: p,
                    kind: MoveKind::Linear,
                    role,
                    feed: Some(feed),
                }),
            }
            at = p;
        }
        Some((start, moves))
    }
}

/// The vertical plane a vertical lead turns in, for a pass running along `t`
/// at `p`: the level direction `u` it runs in, the axis the lead turns about,
/// and the lead's centre, `radius` above the pass square to its slope.
fn lead_plane(p: DVec3, t: DVec3, radius: f64) -> Option<(DVec3, DVec3, DVec3)> {
    let flat = t.truncate();
    if flat.length() < 1e-9 || radius.is_nan() || radius <= 0.0 {
        return None;
    }
    let u = flat.normalize().extend(0.0);
    let theta = t.z.atan2(flat.length());
    let normal = -theta.sin() * u + theta.cos() * DVec3::Z;
    Some((u, DVec3::Z.cross(u), p + radius * normal))
}

/// The vertical lead into a pass starting at `to` along `t`: an arc
/// of `radius` in the pass's vertical plane, from straight down to the pass's own
/// slope. Where it starts, and the arc from there to `to`.
pub(super) fn lead_in(to: DVec3, t: DVec3, radius: f64) -> Option<(DVec3, Arc)> {
    let (u, axis, centre) = lead_plane(to, t, radius)?;
    let top = centre - radius * u;
    let arc = Arc::about(centre, axis, top, to, false, radius * 1e-9)?;
    Some((top, arc))
}

/// The vertical lead out of a pass ending at `from` along `t`: the lead in,
/// mirrored. Where it ends, and the arc from `from` to there.
pub(super) fn lead_out(from: DVec3, t: DVec3, radius: f64) -> Option<(DVec3, Arc)> {
    let (u, axis, centre) = lead_plane(from, t, radius)?;
    let end = centre + radius * u;
    let arc = Arc::about(centre, axis, from, end, false, radius * 1e-9)?;
    Some((end, arc))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests;
