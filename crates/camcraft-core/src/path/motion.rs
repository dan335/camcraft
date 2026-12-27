//! How fast a machine really goes along a path, and so how long it takes
//! ([decision 0053]).
//!
//! A path asks for a feed on every move. A machine cannot change speed at
//! once: it speeds up and slows down at its axes' accelerations, takes a
//! corner no faster than its junction deviation lets it, and goes round an
//! arc no faster than its acceleration can hold the tool on it. On a pass of
//! many short moves that turn a little each, as clearing and finishing passes
//! are made of, it may never reach the feed asked for at all.
//!
//! # The model
//!
//! The planner a motion controller runs, as GRBL's does:
//!
//! - **Each move is a trapezoid of speed**: from the speed it starts at, up at
//!   its acceleration to the most it may go, along at that, and down to the
//!   speed it ends at; or, too short to reach it, up and straight back down.
//! - **The most a move may go** is its feed, held to what each axis can do:
//!   along a direction, the axis that reaches its top speed first sets it, and
//!   its acceleration is shared out the same way. A rapid goes at the most
//!   the axes allow along it. Round an arc, the speed whose pull towards the
//!   centre, v²/r, is what the arc's plane can accelerate, is the most.
//! - **A corner** between two moves is taken at what the junction deviation
//!   allows (GRBL's rule: the speed at which a circle `junction_deviation`
//!   from the corner, tangent to both moves, could be taken at the
//!   acceleration of the slower of them): straight on is no limit, straight
//!   back is a stop.
//! - **One pass back** from the end, where it stops, finds the fastest each
//!   move can start and still slow in time for what follows; **one pass
//!   forward** from the start, from rest, finds how fast it can really have
//!   got going. The speeds between moves are the lesser of the two.
//!
//! A path is planned from where it starts, the end of its first move, at
//! rest, to its end, at rest: what brings the tool to its start after a tool
//! change is not timed, nor the change. Nothing here changes the path. A
//! pause no move holds, as a drilling's at each hole's bottom, is added to
//! its times by whoever knows of it ([`Planned::paused`]).
//!
//! # Not modelled
//!
//! Jerk; a controller's look-ahead depth and the rate it reads blocks at,
//! which can starve it on dense paths of tiny moves; and how a controller
//! straightens arcs into chords. Decision 0053 says why.
//!
//! [decision 0053]: ../../../../docs/decisions/0053-how-a-machine-moves.md

use camcraft_job::Motion;
use glam::DVec3;

use super::toolpath::{Move, MoveKind, MoveRole, Toolpath};

/// Shorter than this, in millimetres, a move goes nowhere: it takes no time,
/// and the tool goes on in the direction it was going.
const NO_LENGTH: f64 = 1.0e-9;

/// Below this, a share of a direction along an axis is none.
const NONE_ALONG: f64 = 1.0e-12;

/// How far past the most an axis allows a feed may be and still be taken as
/// asked: rounding, not a feed too fast.
const ROUNDING: f64 = 1.0e-9;

/// How near one, at least, the cosine of a corner's angle is for the corner
/// to be taken as none, straight on, or as straight back: within 0.08° of
/// it, `acos(0.999 999)`.
const STRAIGHT: f64 = 0.999_999;

/// An acceleration in mm/s² times this is in mm/min², as speeds here are in
/// mm/min: sixty seconds a minute, squared.
const PER_MINUTE_SQUARED: f64 = 3600.0;

/// One move, as the machine makes it. Speeds in mm/min, as feeds are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reached {
    /// Why the move exists.
    pub role: MoveRole,
    /// How long it is, in millimetres.
    pub length: f64,
    /// The speed it asks for: its feed, or for a rapid the most the axes go
    /// along it.
    pub asked: f64,
    /// The most it may go: what it asks for, held to what the axes go along
    /// it and, round an arc, to what the acceleration can hold it on.
    pub most: f64,
    /// Whether its feed is faster than the axes go along it, and is taken at
    /// their top speed instead.
    pub clamped: bool,
    /// The speed it starts at.
    pub entry: f64,
    /// The speed it ends at.
    pub exit: f64,
    /// How quickly it speeds up and slows down along its length, in mm/s².
    pub acceleration: f64,
    /// How long it takes, in seconds.
    pub seconds: f64,
}

impl Reached {
    /// The speed a fraction `t` of the way along it, by distance, in mm/min:
    /// the least of the most it may go, how fast it can have got going since
    /// it started, and how fast it may go and still slow to its exit by its
    /// end.
    pub fn speed_at(&self, t: f64) -> f64 {
        if self.length <= 0.0 {
            return self.entry;
        }
        let s = t.clamp(0.0, 1.0) * self.length;
        let a = self.acceleration * PER_MINUTE_SQUARED;
        let up = (self.entry * self.entry + 2.0 * a * s).sqrt();
        let down = (self.exit * self.exit + 2.0 * a * (self.length - s)).sqrt();
        up.min(down).min(self.most)
    }

    /// The fastest it goes anywhere along it, in mm/min: the most it may go,
    /// or, where it is too short to get that fast, where speeding up from its
    /// entry meets slowing to its exit.
    pub fn fastest(&self) -> f64 {
        if self.length <= 0.0 {
            return self.entry;
        }
        let a = self.acceleration * PER_MINUTE_SQUARED;
        let peak =
            (0.5 * (self.entry * self.entry + self.exit * self.exit) + a * self.length).sqrt();
        peak.min(self.most)
    }

    /// How far along it, in millimetres, it goes slower than `speed`, in
    /// mm/min: where it is still getting going, where it is slowing again,
    /// or all of it where it never gets that fast.
    pub fn slower_than(&self, speed: f64) -> f64 {
        if self.length <= 0.0 {
            return 0.0;
        }
        if self.most < speed {
            return self.length;
        }
        let a2 = 2.0 * self.acceleration * PER_MINUTE_SQUARED;
        let getting_going = ((speed * speed - self.entry * self.entry) / a2).max(0.0);
        let slowing = ((speed * speed - self.exit * self.exit) / a2).max(0.0);
        (getting_going + slowing).min(self.length)
    }

    /// How long it would take at the speed it asks for, in seconds.
    pub fn asked_seconds(&self) -> f64 {
        if self.length <= 0.0 {
            0.0
        } else {
            self.length / self.asked * 60.0
        }
    }

    /// A move that goes nowhere, at `speed`.
    fn standing(role: MoveRole, speed: f64) -> Self {
        Self {
            role,
            length: 0.0,
            asked: speed,
            most: speed,
            clamped: false,
            entry: speed,
            exit: speed,
            acceleration: 0.0,
            seconds: 0.0,
        }
    }
}

/// What a path's cutting moves come to on a machine.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cutting {
    /// How far they go, in millimetres.
    pub length: f64,
    /// How far of it they go at less than half the feed asked for.
    pub under_half: f64,
    /// How long they take on the machine, in seconds.
    pub seconds: f64,
    /// How long they would take at the feeds asked for, in seconds.
    pub asked_seconds: f64,
}

/// A path as a machine makes it: a [`Reached`] for each of its moves, in
/// order, the first where it starts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Planned {
    moves: Vec<Reached>,
    /// Seconds the machine stands still along it, as a drilling's pause at
    /// each hole's bottom, which no move holds.
    paused: f64,
}

impl Planned {
    /// Each move, as the path has them.
    pub fn moves(&self) -> &[Reached] {
        &self.moves
    }

    /// How long the path takes on the machine, in seconds: its moves and
    /// its pauses.
    pub fn seconds(&self) -> f64 {
        self.moves.iter().map(|m| m.seconds).sum::<f64>() + self.paused
    }

    /// How long it would take at the feeds asked for, with every move at
    /// its feed from end to end and every rapid at the most the axes go along
    /// it, and its pauses, in seconds: what a time from length over feed
    /// says.
    pub fn asked_seconds(&self) -> f64 {
        self.moves.iter().map(Reached::asked_seconds).sum::<f64>() + self.paused
    }

    /// It with the machine standing still `seconds` more along it, as a
    /// drilling pauses at each hole's bottom: in both its times, in no move.
    #[must_use]
    pub fn paused(mut self, seconds: f64) -> Self {
        self.paused += seconds.max(0.0);
        self
    }

    /// The speed a fraction `t` of the way along move `i`, by distance, in
    /// mm/min; `None` past the last move.
    pub fn speed_at(&self, i: usize, t: f64) -> Option<f64> {
        self.moves.get(i).map(|m| m.speed_at(t))
    }

    /// What its cuts ([`MoveRole::Cut`]) come to.
    pub fn cutting(&self) -> Cutting {
        let mut c = Cutting::default();
        for m in self.moves.iter().filter(|m| m.role == MoveRole::Cut) {
            c.length += m.length;
            c.under_half += m.slower_than(m.asked / 2.0);
            c.seconds += m.seconds;
            c.asked_seconds += m.asked_seconds();
        }
        c
    }

    /// How many of its moves ask for a feed faster than the axes go along
    /// them, and the first that does.
    pub fn clamped(&self) -> (usize, Option<usize>) {
        let first = self.moves.iter().position(|m| m.clamped);
        (self.moves.iter().filter(|m| m.clamped).count(), first)
    }
}

/// `path` as a machine that moves as `motion` says makes it.
pub fn plan(path: &Toolpath, motion: &Motion) -> Planned {
    plan_moves(path.moves(), motion)
}

/// [`plan`] for `moves`, the first where they start.
pub fn plan_moves(moves: &[Move], motion: &Motion) -> Planned {
    let mm_s = motion.top_speed.map(|v| v / 60.0);
    let mut out: Vec<Reached> = Vec::with_capacity(moves.len());
    // Forward, each move's shape and the most its start may go: the corner
    // from the last move that went anywhere, in mm/s while planning. The
    // direction that move ended in, its acceleration and the most it went.
    let mut last: Option<(DVec3, f64, f64)> = None;
    let mut from: Option<DVec3> = None;
    for m in moves {
        let Some(start) = from.replace(m.to) else {
            out.push(Reached::standing(m.role, 0.0));
            continue;
        };
        let Some(shape) = Shape::of(start, m, &mm_s, &motion.acceleration) else {
            out.push(Reached::standing(m.role, 0.0));
            continue;
        };
        let corner = last.map_or(0.0, |(heading, accel, most)| {
            corner_speed(
                heading,
                shape.starts,
                accel.min(shape.acceleration),
                motion.junction_deviation,
            )
            .min(most)
            .min(shape.most)
        });
        last = Some((shape.ends, shape.acceleration, shape.most));
        out.push(Reached {
            role: m.role,
            length: shape.length,
            asked: shape.asked,
            most: shape.most,
            clamped: shape.clamped,
            // For now, the most it may start at; the passes settle it.
            entry: corner,
            exit: 0.0,
            acceleration: shape.acceleration,
            seconds: 0.0,
        });
    }
    // Back from the end, at rest: the fastest each may start and still slow
    // in time, and, as its exit for now, the most the next may start at.
    let mut next = 0.0;
    for r in out.iter_mut().rev().filter(|r| r.length > 0.0) {
        r.exit = next;
        r.entry = r.entry.min(reach(next, r.acceleration, r.length));
        next = r.entry;
    }
    // Forward from the start, at rest: how fast each can have got going.
    let mut speed = 0.0;
    for r in &mut out {
        if r.length > 0.0 {
            r.entry = speed;
            r.exit = r.exit.min(reach(speed, r.acceleration, r.length));
            r.seconds = trapezoid(r.length, r.entry, r.exit, r.most, r.acceleration);
            speed = r.exit;
        } else {
            r.entry = speed;
            r.exit = speed;
        }
    }
    // In mm/min from here, as feeds are.
    for r in &mut out {
        r.asked *= 60.0;
        r.most *= 60.0;
        r.entry *= 60.0;
        r.exit *= 60.0;
    }
    Planned {
        moves: out,
        paused: 0.0,
    }
}

/// A move's shape, as the planner needs it: speeds in mm/s.
struct Shape {
    length: f64,
    asked: f64,
    most: f64,
    clamped: bool,
    acceleration: f64,
    /// The direction it starts in, and the one it ends in.
    starts: DVec3,
    ends: DVec3,
}

impl Shape {
    /// Move `m` from `from`, on axes that go `top` (mm/s) and accelerate at
    /// `accel` (mm/s²); `None` for one that goes nowhere.
    fn of(from: DVec3, m: &Move, top: &[f64; 3], accel: &[f64; 3]) -> Option<Self> {
        let length = m.length(from);
        if !length.is_finite() || length <= NO_LENGTH {
            return None;
        }
        let (axes_top, acceleration, hold, starts, ends) = match m.kind {
            MoveKind::Linear => {
                let dir = (m.to - from) / length;
                (along(top, dir), along(accel, dir), f64::INFINITY, dir, dir)
            }
            MoveKind::Arc(arc) => {
                // Its direction turns through its plane, so each axis is held
                // to the most it moves at anywhere on the circle, and its
                // helix's rise along the axis besides.
                let radius = arc.radius(from);
                let round = (radius * arc.sweep.abs() / length).min(1.0);
                let rise = (1.0 - round * round).max(0.0).sqrt();
                let n = arc.axis.to_array();
                let held = |limit: &[f64; 3]| {
                    n.iter()
                        .zip(limit)
                        .filter_map(|(ni, l)| {
                            let ni = ni.abs();
                            let s = round * (1.0 - ni * ni).max(0.0).sqrt() + rise * ni;
                            (s > NONE_ALONG).then(|| l / s)
                        })
                        .fold(f64::INFINITY, f64::min)
                };
                // The pull to the centre is in the plane: as fast as the
                // plane's slower axis accelerates, round it at v²/r.
                let plane = n
                    .iter()
                    .zip(accel)
                    .filter_map(|(ni, a)| {
                        let s = (1.0 - ni * ni).max(0.0).sqrt();
                        (s > NONE_ALONG).then(|| a / s)
                    })
                    .fold(f64::INFINITY, f64::min);
                let hold = if round > NONE_ALONG {
                    (plane * radius).sqrt() / round
                } else {
                    f64::INFINITY
                };
                (
                    held(top),
                    held(accel),
                    hold,
                    arc.tangent_at(from, m.to, 0.0),
                    arc.tangent_at(from, m.to, 1.0),
                )
            }
        };
        let asked = m.feed.map_or(axes_top, |f| f / 60.0);
        Some(Self {
            length,
            asked,
            most: asked.min(axes_top).min(hold),
            clamped: asked > axes_top * (1.0 + ROUNDING),
            acceleration,
            starts,
            ends,
        })
    }
}

/// The most along `dir`, a unit vector, that keeps every axis within its
/// `limit`: the axis that reaches its own first sets it.
fn along(limit: &[f64; 3], dir: DVec3) -> f64 {
    limit
        .iter()
        .zip(dir.to_array())
        .filter(|(_, d)| d.abs() > NONE_ALONG)
        .map(|(l, d)| l / d.abs())
        .fold(f64::INFINITY, f64::min)
}

/// The fastest a move of `length` at `accel` can end at, starting at `v`; or
/// start at, ending at `v`.
fn reach(v: f64, accel: f64, length: f64) -> f64 {
    (v * v + 2.0 * accel * length).sqrt()
}

/// How fast a corner from direction `from` into `to`, unit vectors, is taken
/// at acceleration `accel` and junction deviation `deviation`: GRBL's rule.
/// Straight on is no limit; straight back is a stop.
fn corner_speed(from: DVec3, to: DVec3, accel: f64, deviation: f64) -> f64 {
    // The cosine of the angle between the way in, reversed, and the way out.
    let cos = -from.dot(to);
    if cos < -STRAIGHT {
        return f64::INFINITY;
    }
    if cos > STRAIGHT {
        return 0.0;
    }
    let half_sin = (0.5 * (1.0 - cos)).sqrt();
    (accel * deviation * half_sin / (1.0 - half_sin)).sqrt()
}

/// Seconds to go `length` from `v0` to `v1`, no faster than `most`, speeding
/// up and slowing down at `accel`.
fn trapezoid(length: f64, v0: f64, v1: f64, most: f64, accel: f64) -> f64 {
    let up = (most * most - v0 * v0) / (2.0 * accel);
    let down = (most * most - v1 * v1) / (2.0 * accel);
    if up + down <= length {
        (most - v0) / accel + (most - v1) / accel + (length - up - down) / most
    } else {
        // Never at the most: up to a peak and straight down.
        let peak = ((2.0 * accel * length + v0 * v0 + v1 * v1) / 2.0)
            .sqrt()
            .max(v0)
            .max(v1);
        (peak - v0) / accel + (peak - v1) / accel
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]
mod tests;
