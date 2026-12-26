//! Links made without lifting clear: round onto the next pass, straight over
//! the part, straight beside it, straight at a level, and across and down onto
//! a lower level. Which a strategy may use is [`Ways::of`]'s to say; each way
//! is tried where it applies, checked as it is made, and refused, for the next
//! way or a lift, where it does not fit.

use std::f64::consts::{FRAC_PI_2, PI};

use glam::{DVec2, DVec3, dvec3};

use super::entry::Way;
use super::{Clearance, LinkError, Linker, Material, StayDown, Surface};
use crate::path::toolpath::{
    ARC_END, Arc, FeedKind, Move, MoveKind, MoveRole, PLUNGE_RATIO, steep,
};

/// A piece of a link: where it goes to, along an arc or straight.
type Piece = (DVec3, Option<Arc>);

/// A piece of a link as the move it is, to be asked of.
fn transition(&(to, arc): &Piece) -> Move<()> {
    Move {
        to,
        kind: arc.map_or(MoveKind::Linear, MoveKind::Arc),
        role: MoveRole::Transition,
        feed: Some(()),
    }
}

/// The ways a link may be made without lifting clear, each with the longest
/// it may be, as [`StayDown`] allows them: the one place that says which ways
/// a strategy may use.
#[derive(Debug, Clone, Copy, Default)]
struct Ways {
    /// Over the part, as a finish runs on it: round onto the next pass, or
    /// straight between the cuts, over the part or beside it.
    over_part: Option<f64>,
    /// Straight and level between two cuts at one height.
    level: Option<f64>,
    /// Off the last cut, across and down onto the next
    /// ([`Linker::across_and_down`]).
    across_and_down: Option<f64>,
}

impl Ways {
    /// The ways `stay_down` allows.
    fn of(stay_down: StayDown) -> Self {
        match stay_down {
            StayDown::Never => Self::default(),
            // Across and down too, as a ring under a ring down a wall too steep
            // to feed down is come to; not for a finish that never stays down,
            // whose next pass may start right under the last.
            StayDown::OverPart { max } => Self {
                over_part: Some(max),
                across_and_down: (max > 0.0).then_some(max),
                ..Self::default()
            },
            StayDown::Level { max } => Self {
                level: Some(max),
                across_and_down: Some(max),
                ..Self::default()
            },
        }
    }
}

/// The most the cosine between the way a pass ends and the way the next sets
/// off may be for them to run opposite ways, side by side, and be turned
/// between: about 8° off.
const OPPOSITE: f64 = -0.99;

/// How many times a link over the part is split at most to keep it out of
/// the part.
const SPLITS: u32 = 12;

/// How many points along each piece of a turn it is looked at, close enough
/// that the tool's own width covers what lies between.
const TURN_LOOKS: u32 = 32;

/// How far a link at feed may brush what stands beside its way, as a share of
/// the tool's radius: half its radius in at most, and no more.
const BRUSH: f64 = 0.5;

impl<C: Clearance, M: Material, S: Surface, F: FeedKind> Linker<'_, C, M, S, F> {
    /// Make the link from `from` to `to`, where `pass` starts, without lifting
    /// clear, the first way that applies and fits, if any: over the part,
    /// round onto the next pass, otherwise straight over the part, or straight
    /// beside it where an end is off it; at a level, straight and level. No
    /// way is taken for a link longer than the ways allow. Returns the way it
    /// made, or `None` where it made none.
    pub(super) fn stay_down(
        &mut self,
        from: DVec3,
        to: DVec3,
        pass: &[Move<F>],
        feed: F,
    ) -> Result<Option<crate::path::toolpath::Linked>, LinkError> {
        use crate::path::toolpath::Linked;
        let ways = Ways::of(self.p.stay_down);
        let span = from.truncate().distance(to.truncate());
        let too_far = |max: f64| span > max;
        let way = if let Some(max) = ways.over_part
            && !too_far(max)
        {
            if self.off_part(from) || self.off_part(to) {
                self.beside_part(from, to, pass)
                    .map(|w| (Linked::BesidePart, w))
            } else {
                self.turn_round(from, to, pass)
                    .map(|w| (Linked::Turn, w))
                    .or_else(|| {
                        self.over_part(from, to, pass)
                            .map(|w| (Linked::OverPart, w))
                    })
            }
        } else if let Some(max) = ways.level
            && !too_far(max)
        {
            self.level(from, to, pass).map(|w| (Linked::Level, w))
        } else {
            None
        };
        let Some((kind, way)) = way else {
            return Ok(None);
        };
        for (p, arc) in way {
            match arc {
                Some(arc) => self.out.arc_to(p, arc, MoveRole::Transition, feed)?,
                None => self.out.feed_to(p, MoveRole::Transition, feed)?,
            }
        }
        Ok(Some(kind))
    }

    /// The turn from the end of the last pass, at `from`, round onto the next
    /// at `to`, where they run opposite ways side by side, as zigzag passes
    /// do: the default transition, a smooth turn in arcs tangent to both, as
    /// [`half_turn`] makes it.
    ///
    /// `None` where the passes do not run so ([`half_turn`]), or where the
    /// part rises into the turn, the tool would rest in it on a face it is
    /// kept clear of, the turn would cut more than a cut step into the
    /// material, or it may not be fed along ([`Linker::may_feed`]). The
    /// straight line over the part is made instead.
    fn turn_round(&self, from: DVec3, to: DVec3, pass: &[Move<F>]) -> Option<Vec<Piece>> {
        let out = self.heading()?.truncate().try_normalize()?;
        let into = pass
            .first()?
            .tangent_at(to, 0.0)?
            .truncate()
            .try_normalize()?;
        let pieces = half_turn(from, to, out, into, self.p.tolerance, self.p.tool_radius)?;
        let way = looked_along(from, &pieces);
        // Clear of the part; and of the material, brushing what stands beside
        // it as a level link may: at the next pass's start, what it meets is
        // that pass's own cut.
        let b = to.truncate();
        let clear = way.iter().all(|p| {
            let xy = p.truncate();
            !self.surface.rests_avoided(*p)
                && self
                    .surface
                    .at(xy)
                    .is_none_or(|z| z <= p.z + self.p.tolerance)
                && (xy.distance(b) < 1e-6
                    || self
                        .material
                        .highest(xy, xy, BRUSH * self.p.tool_radius)
                        .is_none_or(|top| top <= p.z + self.p.max_cut_step))
        });
        (clear && self.may_feed(from, &way, pass) && self.keeps_out(from, &pieces))
            .then_some(pieces)
    }

    /// The straight line from `from` to `to`, both on the part, lifted onto
    /// the part wherever the part is above it, so it cannot gouge.
    ///
    /// `None` where the tool would rest on it on a face it is kept clear of,
    /// rubbing what the passes were cut out over, or it may not be fed along
    /// ([`Linker::may_feed`]).
    fn over_part(&self, from: DVec3, to: DVec3, pass: &[Move<F>]) -> Option<Vec<Piece>> {
        let mut way = self.lifted_onto_part(from, to);
        way.push(to);
        if way.iter().any(|&p| self.surface.rests_avoided(p)) {
            return None;
        }
        if !self.may_feed(from, &way, pass) {
            return None;
        }
        // Chosen: kept out of the part, a stretch not shown so split where the
        // tool rests below its middle, as a pass is, and refused only where
        // that cannot show it so.
        let mut kept = Vec::with_capacity(way.len());
        let mut at = from;
        for &p in &way {
            if !self.kept_over(at, p, 0, &mut kept) {
                return None;
            }
            at = p;
        }
        // Split, the way is fed along afresh.
        (kept.len() == way.len() || self.may_feed(from, &kept, pass))
            .then(|| kept.into_iter().map(|p| (p, None)).collect())
    }

    /// The straight from `a` to `b` over the part, onto `out`, split at its
    /// middle, lifted onto the part there where the part is above it, while it
    /// is not shown to keep out of the part ([`Surface::keeps_out`]), at most
    /// [`SPLITS`] times: whether it was shown so.
    fn kept_over(&self, a: DVec3, b: DVec3, depth: u32, out: &mut Vec<DVec3>) -> bool {
        let piece = Move {
            to: b,
            kind: MoveKind::Linear,
            role: MoveRole::Transition,
            feed: Some(()),
        };
        if self.surface.keeps_out(a, &piece) != Some(false) {
            out.push(b);
            return true;
        }
        if depth >= SPLITS || a.truncate().distance(b.truncate()) <= 0.5 * self.p.tolerance {
            return false;
        }
        let mid = a.lerp(b, 0.5);
        let z = self
            .surface
            .at(mid.truncate())
            .map_or(mid.z, |z| z.max(mid.z));
        let m = mid.truncate().extend(z);
        self.kept_over(a, m, depth + 1, out) && self.kept_over(m, b, depth + 1, out)
    }

    /// Whether the way chosen, `pieces` from `from`, keeps out of the part to
    /// the tolerance, each piece asked as the check of the program asks it: the
    /// looks choose among the ways, and this is asked of the one chosen. Where
    /// the surface cannot tell, a stand-in for the part, the looks decide.
    /// And the tool along it keeps clear of anything else the clearance knows
    /// of, a setup's fixtures ([`Clearance::keeps_off`]).
    pub(super) fn keeps_out(&self, from: DVec3, pieces: &[Piece]) -> bool {
        self.kept_out(from, pieces) != Some(false)
            && self
                .clearance
                .keeps_off(from, &pieces.iter().map(transition).collect::<Vec<_>>())
    }

    /// Whether `pieces` from `from` are shown to keep out of the part, as
    /// [`Linker::keeps_out`] asks it: `None` where the surface cannot tell of
    /// some piece and shows none to go in.
    fn kept_out(&self, from: DVec3, pieces: &[Piece]) -> Option<bool> {
        let mut at = from;
        let mut told = Some(true);
        for &(p, arc) in pieces {
            let piece = transition(&(p, arc));
            match self.surface.keeps_out(at, &piece) {
                Some(false) => return Some(false),
                Some(true) => {}
                None => told = None,
            }
            at = p;
        }
        told
    }

    /// The straight line from `from` to `to` where either is off the part.
    ///
    /// A pass beside a wall, below where the tool would come to rest from
    /// above, is not on the part, nor is one with nothing under the tool, as a
    /// ring round a wall's foot beyond the part: the part sampled between two
    /// such points says nothing of the way between them, which may be through
    /// the wall. That way is straight, and safe where the tool along it keeps
    /// out of the part, as the check of the program asks it of every move
    /// ([`Surface::keeps_out`]): so it may rise from beside a wall onto the
    /// part, above what stands between. It may graze the wall it runs beside.
    /// Where the surface cannot tell, a stand-in for the part, it is safe
    /// where the tool all along it, at the lower of its two ends' heights,
    /// would come to rest no higher, as a link at a level is: the tool is
    /// clear at any height above where it would rest.
    ///
    /// `None` where the tool along it would go into the part, it would rub a
    /// face it is kept clear of, or it may not be fed along
    /// ([`Linker::may_feed`]).
    fn beside_part(&self, from: DVec3, to: DVec3, pass: &[Move<F>]) -> Option<Vec<Piece>> {
        let way = vec![(to, None)];
        let kept = self
            .kept_out(from, &way)
            .unwrap_or_else(|| !self.part_above(from.truncate(), to.truncate(), from.z.min(to.z)));
        (kept && !self.surface.rubs_avoided(from, to) && self.may_feed(from, &[to], pass))
            .then_some(way)
    }

    /// The straight level line from `from` to `to`, at the same height, as
    /// clearing at a level goes from one cut to the next.
    ///
    /// `None` between cuts at different heights, or where the part reaches up
    /// into the way, it would plough through material the cuts leave standing
    /// ([`Linker::ploughs`]), the tool would rub a face it is kept clear of,
    /// beside or over it, as the rings were cut out along it, or it may not be
    /// fed along ([`Linker::may_feed`]).
    fn level(&self, from: DVec3, to: DVec3, pass: &[Move<F>]) -> Option<Vec<Piece>> {
        let (a, b) = (from.truncate(), to.truncate());
        if (from.z - to.z).abs() > 1e-6
            || self.part_above(a, b, to.z)
            || self.ploughs(a, b, to.z)
            || self.surface.rubs_avoided(from, to)
        {
            return None;
        }
        self.straight(from, to, pass)
    }

    /// From `off`, where the tool came off the last cut, which ended at `cut`,
    /// across without lifting and down `way` onto `to`, as down to a ring's
    /// next depth: across level, then down `way` as it would be come down
    /// after a lift, straight down onto its vertical lead or the pass, where
    /// the ways allow it ([`Ways::of`]). So a finish comes to a ring that
    /// starts nearly under the last, down a wall steeper than a plunge, where
    /// the straight line over the part would fall at the cutting feed further
    /// than a cut step.
    ///
    /// Over the part, across at the highest of where the cut ended, where the
    /// tool came off it, and where `way` goes down to before any lead
    /// (decision 0065): straight up off the last first where that is higher,
    /// as a lift would go. So no end of the link is gone below, and which is
    /// the higher never decides whether the tool stays down: a lead off the
    /// part along its normal may end lower than its cut, and a lead onto one
    /// start higher than the last ended. It never arrives across onto the
    /// pass itself, only above it or onto a lead's top: a way at the pass's
    /// own height is the ways over the part's, which keep off faces avoided.
    /// At a level, only down to a lower one, across at the height the tool
    /// came off, as before; up to a higher level it lifts clear.
    ///
    /// Not where `way` is a ramp; nor where it starts further off than the
    /// ways allow; nor where the part reaches above the height across along
    /// the way, the tool would rub a face it is kept clear of, it would cut
    /// more across than a descent at cutting feed may, it may not be fed
    /// across ([`Linker::may_feed`]), or it does not keep out of the part.
    /// Onto a pass to be hopped onto (`hop`, [`Facts::hop_onto`]), it cuts
    /// nothing across: the stock it would skim is still to be cut the other
    /// way.
    ///
    /// [`Facts::hop_onto`]: crate::path::toolpath::Facts::hop_onto
    pub(super) fn across_and_down(
        &mut self,
        (cut, off): (DVec3, DVec3),
        way: &Way<F>,
        to: DVec3,
        (pass, hop): (&[Move<F>], bool),
        feed: F,
    ) -> Result<bool, LinkError> {
        let Some(max) = Ways::of(self.p.stay_down).across_and_down else {
            return Ok(false);
        };
        if let Way::Ramp { .. } = way {
            return Ok(false);
        }
        // How low the way down goes before any lead: the top of a vertical
        // lead, the end of a helix, the pass.
        let bottom = way.bottom(to).z;
        let level = match self.p.stay_down {
            // Over the part: no lower than where the cut ended, where the
            // tool came off it, or where the way in starts; but never
            // arriving across onto the pass itself, which is the ways over
            // the part's to come to, kept off the faces avoided.
            StayDown::OverPart { .. } => {
                let level = off.z.max(cut.z).max(bottom);
                let onto_lead = matches!(way, Way::Lead { .. });
                if level <= bottom + 1e-6 && !onto_lead {
                    return Ok(false);
                }
                level
            }
            // At a level, only down to a lower one, at the height the tool
            // came off, as a profile goes to its ring's next depth; up to a
            // higher one it lifts clear.
            StayDown::Level { .. } | StayDown::Never => {
                if off.z <= bottom + 1e-6 {
                    return Ok(false);
                }
                off.z
            }
        };
        // Where the way down starts, seen from above.
        let xy = self.start_of(way, to, Some(level)).truncate();
        if off.truncate().distance(xy) > max {
            return Ok(false);
        }
        let up = off.truncate().extend(level);
        let across = xy.extend(level);
        let cuts = self.material.cuts_deeper(
            off.truncate(),
            xy,
            self.p.tool_radius,
            level,
            if hop { 0.0 } else { self.p.max_cut_step },
        );
        let (way_across, pieces): (Vec<DVec3>, Vec<Piece>) = if level > off.z {
            (vec![up, across], vec![(up, None), (across, None)])
        } else {
            (vec![across], vec![(across, None)])
        };
        if self.part_above(off.truncate(), xy, level)
            || cuts
            || self.surface.rubs_avoided(up, across)
            || !self.may_feed(off, &way_across, pass)
            || !self.keeps_out(off, &pieces)
        {
            return Ok(false);
        }
        self.vertical(off, up)?;
        self.out.feed_to(across, MoveRole::Transition, feed)?;
        self.descend(way, to, feed)?;
        Ok(true)
    }

    /// The straight line from `from` to `to`, where it may be fed along.
    fn straight(&self, from: DVec3, to: DVec3, pass: &[Move<F>]) -> Option<Vec<Piece>> {
        let way = vec![(to, None)];
        (self.may_feed(from, &[to], pass) && self.keeps_out(from, &way)).then_some(way)
    }

    /// Whether `p` is off the part: below where the tool would come to rest
    /// there from above, or over nothing.
    fn off_part(&self, p: DVec3) -> bool {
        self.surface
            .at(p.truncate())
            .is_none_or(|z| z > p.z + self.p.tolerance)
    }

    /// Whether the part reaches above `z` anywhere along the straight line
    /// from `a` to `b`, for a tool that may graze it.
    fn part_above(&self, a: DVec2, b: DVec2, z: f64) -> bool {
        self.surface
            .grazing_along(a, b)
            .iter()
            .any(|p| p.z > z + 1e-6)
    }

    /// Where the tool rests on the part along the straight line from `from` to
    /// `to`, between them, each point no lower than the line: in order along
    /// it.
    fn lifted_onto_part(&self, from: DVec3, to: DVec3) -> Vec<DVec3> {
        let (a, b) = (from.truncate(), to.truncate());
        let span = a.distance(b);
        if span <= 1e-9 {
            return Vec::new();
        }
        let mut lifted: Vec<(f64, DVec3)> = self
            .surface
            .along(a, b)
            .into_iter()
            .filter_map(|p| {
                let t = (p.truncate() - a).dot(b - a) / (span * span);
                (t > 1e-9 && t < 1.0 - 1e-9).then(|| {
                    let chord = from.z + (to.z - from.z) * t;
                    (t, dvec3(p.x, p.y, p.z.max(chord)))
                })
            })
            .collect();
        lifted.sort_by(|x, y| x.0.total_cmp(&y.0));
        lifted.into_iter().map(|(_, p)| p).collect()
    }

    /// Whether a link at level `z` from `a` to `b` would plough through material
    /// the cuts either end of it leave standing: a link stays down
    /// only where it does not violate the work. Its first and last tool's radius
    /// are the cuts' own, coming off one and into the next as they engage; between,
    /// the tool may brush what stands beside its way ([`BRUSH`]), and no more.
    fn ploughs(&self, a: DVec2, b: DVec2, z: f64) -> bool {
        let r = self.p.tool_radius;
        let span = a.distance(b);
        if span <= 2.0 * r {
            return false;
        }
        let d = (b - a) / span;
        self.material
            .highest(a + d * r, b - d * r, BRUSH * r)
            .is_some_and(|top| top > z + self.p.tolerance)
    }

    /// Whether the tool may feed from `from` through `way` onto `pass` without
    /// lifting: falling steeply no further than a descent at cutting feed may,
    /// with the fall the last cut was making as it ended ([`falls_steeply`]),
    /// and with the rest of the tool clear of the material
    /// ([`Clearance::keeps_clear`]).
    fn may_feed(&self, from: DVec3, way: &[DVec3], pass: &[Move<F>]) -> bool {
        let fallen = trailing_fall(self.out.moves());
        !falls_steeply(fallen, from, way, pass, self.p.max_cut_step)
            && self.clearance.keeps_clear(from, way)
    }
}

/// The half turn from `from`, where a pass heading `out` ends, round onto
/// `to`, where the next sets off `into`, seen from above: as wide as the
/// passes are apart, out past their ends the way the last was heading,
/// tangent to both; where one pass ends short of the other, straight on along
/// it first, or after, so the turn is at the further end. Level as seen from
/// above, it goes from one pass's height to the other's as it goes. Its
/// pieces.
///
/// `None` where the passes do not run opposite ways ([`OPPOSITE`]); where
/// they are in line, no further apart than the `tolerance`, as a spoke that
/// stops short of the middle and the next one out from it are; or where they
/// are further apart than the tool, of `tool_radius`, is wide, as a turn that
/// size would swing far off the work.
fn half_turn(
    from: DVec3,
    to: DVec3,
    out: DVec2,
    into: DVec2,
    tolerance: f64,
    tool_radius: f64,
) -> Option<Vec<Piece>> {
    if out.dot(into) > OPPOSITE {
        return None;
    }
    let (a, b) = (from.truncate(), to.truncate());
    // How far the next pass starts along the way the last was heading,
    // and the turn's width: the gap square to the passes.
    let along = (b - a).dot(out);
    let width = (b - a - out * along).length();
    // In line, one behind the other, they are not side by side: a turn
    // of less radius than the tolerance is the straight line, and one of
    // less than an arc may have is no arc.
    let least = 2.0 * tolerance.max(ARC_END);
    if width <= least || width > 2.0 * tool_radius {
        return None;
    }
    // The straight on, before the turn or after it, and the turn's ends.
    let (turn_from, turn_to) = if along >= 0.0 {
        (a + out * along, b)
    } else {
        (a, b + out * -along)
    };
    let straight = along.abs();
    let length = straight + FRAC_PI_2 * width;
    let z_at = |run: f64| from.z + (to.z - from.z) * (run / length);
    let (p, q) = if along >= 0.0 {
        (turn_from.extend(z_at(straight)), to)
    } else {
        (from, turn_to.extend(z_at(length - straight)))
    };
    let centre = (turn_from + turn_to) / 2.0;
    // Counter-clockwise starts off along Z × the radius: the way the pass
    // was heading, or it turns the other way.
    let ccw = (turn_from - centre).perp().dot(out) > 0.0;
    let arc = Arc {
        centre: centre.extend(p.z),
        axis: DVec3::Z,
        sweep: if ccw { PI } else { -PI },
    };
    let mut pieces = Vec::new();
    if along >= 0.0 && straight > 1e-9 {
        pieces.push((p, None));
    }
    pieces.push((q, Some(arc)));
    if along < 0.0 && straight > 1e-9 {
        pieces.push((to, None));
    }
    Some(pieces)
}

/// Where a link from `from` along `pieces` is looked at: [`TURN_LOOKS`]
/// points along each piece, its start left out.
fn looked_along(from: DVec3, pieces: &[Piece]) -> Vec<DVec3> {
    let mut way = Vec::new();
    let mut at = from;
    for &(end, arc) in pieces {
        way.extend((1..=TURN_LOOKS).map(|k| {
            let t = f64::from(k) / f64::from(TURN_LOOKS);
            arc.map_or_else(|| at.lerp(end, t), |c| c.point_at(at, end, t))
        }));
        at = end;
    }
    way
}

/// How far `moves` have been falling steeply at the cutting feed at their end:
/// a cut coming down a wall, which a link going on down would add to.
fn trailing_fall<F: FeedKind>(moves: &[Move<F>]) -> f64 {
    moves
        .windows(2)
        .rev()
        .map_while(|w| match w {
            [a, m] if m.falls_steeply(a.to, PLUNGE_RATIO) => Some(a.to.z - m.to.z),
            _ => None,
        })
        .sum()
}

/// Whether a way from `from` through `way` into `pass` falls further than `max`
/// in one continuous descent steeper than [`PLUNGE_RATIO`], counting the `fallen`
/// it carries on from: the plunge at cutting feed the gate refuses. The gate
/// judges the whole program, so a descent the way joins, before or after it, is
/// as much the way's as its own.
fn falls_steeply<F: FeedKind>(
    fallen: f64,
    from: DVec3,
    way: &[DVec3],
    pass: &[Move<F>],
    max: f64,
) -> bool {
    let mut depth = fallen;
    let mut at = from;
    for &p in way {
        let drop = at.z - p.z;
        let flat = p.truncate().distance(at.truncate());
        depth = if steep(drop, flat, PLUNGE_RATIO) {
            depth + drop
        } else {
            0.0
        };
        if depth > max {
            return true;
        }
        at = p;
    }
    // And on into the pass, while it keeps falling.
    for m in pass {
        if depth <= 0.0 || !m.falls_steeply(at, PLUNGE_RATIO) {
            break;
        }
        depth += at.z - m.to.z;
        if depth > max {
            return true;
        }
        at = m.to;
    }
    false
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests;
