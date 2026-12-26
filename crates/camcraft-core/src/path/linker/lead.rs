//! Leads off the part along its normal: how a finish over the part leaves a
//! pass, and comes onto one, away from the surface it cuts rather than up
//! along it (decision 0065).
//!
//! The vertical lead turns in the pass's upright plane, from its direction to
//! straight up. Off a floor that is away from the part; off a wall it is along
//! it, and the tool rises the wall's height with its side on the finished
//! surface. A lead off the part turns instead from the pass's direction to the
//! normal of the surface the tool's tip rides there, pointing away from the
//! part: straight up off a floor, as the vertical lead, sideways off a wall,
//! between the two on a slope.

use std::f64::consts::{FRAC_PI_2, PI};

use camcraft_geom::arc::Arc;
use glam::DVec3;

use super::{Clearance, Linker, Material, Surface};
use crate::path::toolpath::FeedKind;

/// What a lead off the part came to ([`Linker::lead_off_the_part`]).
pub(super) enum OffThePart {
    /// The part's normal there is upright, to the tolerance, or there is
    /// none to be had: the vertical lead is taken, as it always was.
    Upright,
    /// The lead off the part: where it starts or ends away from the pass, and
    /// its arc, from the pass out or onto it.
    Lead(DVec3, Arc),
    /// The lead off the part has no room: it would reach the part, or its
    /// far end is in the material. The vertical lead is taken instead, where
    /// it fits.
    NoRoom,
}

impl OffThePart {
    /// The lead off the part, where it is taken.
    pub(super) fn lead(self) -> Option<(DVec3, Arc)> {
        match self {
            OffThePart::Lead(far, arc) => Some((far, arc)),
            OffThePart::Upright | OffThePart::NoRoom => None,
        }
    }
}

impl<C: Clearance, M: Material, S: Surface, F: FeedKind> Linker<'_, C, M, S, F> {
    /// The lead of `radius` off the part at `p`, for a pass running along
    /// `t` there: out of the pass where it ends at `p`, or, `onto` it, into
    /// the pass where it starts at `p`. `upright` is where the vertical lead
    /// there would end, or start, where it has one.
    ///
    /// It is taken only where it keeps clear of the part, as the vertical
    /// lead is asked, stays above the floor, where there is one, keeps out
    /// of it as the check of the program asks, and
    /// its far end, where the tool goes up from or comes down to, is out of
    /// the material as it stands ([`Linker::in_material`]). Between, it is a
    /// quarter turn of the lead radius from the pass's own direction, as the
    /// vertical lead is.
    pub(super) fn lead_off_the_part(
        &mut self,
        p: DVec3,
        t: DVec3,
        radius: f64,
        upright: Option<DVec3>,
        onto: bool,
    ) -> OffThePart {
        let Some(normal) = self.normal_at(p, t, radius) else {
            return OffThePart::Upright;
        };
        let lead = if onto {
            lead_onto_along(p, t, normal, radius)
        } else {
            lead_off_along(p, t, normal, radius)
        };
        let Some((far, arc)) = lead else {
            return OffThePart::Upright;
        };
        // The same lead as the vertical one, to the tolerance.
        if upright.is_some_and(|u| u.distance(far) <= self.p.tolerance) {
            return OffThePart::Upright;
        }
        let (from, to) = if onto { (far, p) } else { (p, far) };
        let chords = arc.chords(from, to, self.p.tolerance);
        let fits = self.clear_of_part(from, &chords)
            && self.above_floor(from, to, &arc)
            && self.keeps_out(from, &[(to, Some(arc))])
            && !self.in_material(far);
        if fits {
            self.report.leads_off_the_part += 1;
            OffThePart::Lead(far, arc)
        } else {
            self.report.leads_without_room += 1;
            OffThePart::NoRoom
        }
    }

    /// The unit normal of the surface the tool's tip rides at `p`, pointing
    /// away from the part, for a pass running along `t` there: square to the
    /// pass, as the pass runs along the surface, and leaning as the part
    /// stands `reach` to either side of it, square to the pass seen from
    /// above. `None` where the pass runs straight up or down, with no side
    /// seen from above, or where the part falls away straight down on both
    /// sides, as off a knife edge.
    ///
    /// Each side says a plane through the pass: the one through the line
    /// from where the tool is to where its tip rests on the part that side,
    /// or straight down where nothing is under it there. Where the surface
    /// is smooth across the pass, both are its tangent plane. Where it is
    /// not, as at a wall's foot or with the tool's side against a wall it
    /// does not rest on, each lies against what is on its side, and the two
    /// normals together point away from both: their sum, between them.
    pub(super) fn normal_at(&self, p: DVec3, t: DVec3, reach: f64) -> Option<DVec3> {
        let t = t.try_normalize()?;
        let side = t.truncate().try_normalize()?.perp().extend(0.0);
        // Up, square to the pass: the normal of a surface level across it.
        let up = (DVec3::Z - t * t.z).try_normalize()?;
        let mut sum = DVec3::ZERO;
        for e in [side, -side] {
            let rise = self
                .surface
                .at(p.truncate() + e.truncate() * reach)
                .map_or(-FRAC_PI_2, |z| (z - p.z).atan2(reach));
            let (sin, cos) = rise.sin_cos();
            let across = e * cos + DVec3::Z * sin;
            // Square to the pass and to the way across, on the side away
            // from the part: up where the way across is level, away from a
            // wall rising straight up, towards a fall straight down.
            let n = t.cross(across).try_normalize()?;
            let away = up * cos - e * sin;
            sum += if n.dot(away) < 0.0 { -n } else { n };
        }
        sum.try_normalize()
    }

    /// Whether the tool with its tip at `p` stands in the material as it
    /// stands, more than the tolerance into its own shape: where a lead
    /// starts, onto a pass, or ends, off one, as a vertical lead onto a
    /// finishing pass is asked of where it starts, but measured against the
    /// tool's shape rather than its flat disc, so a tool beside a wall is not
    /// in the wall.
    fn in_material(&self, p: DVec3) -> bool {
        let xy = p.truncate();
        self.material
            .cuts_deeper(xy, xy, self.p.tool_radius, p.z, self.p.tolerance)
    }
}

/// The lead out of a pass ending at `from` along `t`, leaving along `d`, a
/// unit vector: an arc of `radius` in the plane of the two, from the pass's
/// own direction to `d`, its centre `radius` from `from` square to the pass,
/// towards `d`. Where it ends, and the arc from `from`. With `d` straight
/// up, the vertical lead out ([`super::entry::lead_out`]).
///
/// `None` where `d` is the pass's own direction, or straight back along it,
/// as no arc in one plane turns from one to the other, or for a radius that
/// is not more than nothing.
pub(super) fn lead_off_along(from: DVec3, t: DVec3, d: DVec3, radius: f64) -> Option<(DVec3, Arc)> {
    let t = t.try_normalize()?;
    let towards = (d - t * d.dot(t)).try_normalize()?;
    let turn = d.dot(t).clamp(-1.0, 1.0).acos();
    if radius.is_nan() || radius <= 0.0 || turn <= 1e-9 || turn >= PI - 1e-9 {
        return None;
    }
    let centre = from + towards * radius;
    let (sin, cos) = turn.sin_cos();
    let end = centre + (t * sin - towards * cos) * radius;
    let arc = Arc {
        centre,
        axis: t.cross(towards),
        sweep: turn,
    };
    Some((end, arc))
}

/// The lead into a pass starting at `to` along `t`, come in along `d`
/// reversed: the lead out of the pass run backwards, [`lead_off_along`]
/// with the pass turned round, run backwards. Where it starts, and the arc
/// from there to `to`.
pub(super) fn lead_onto_along(to: DVec3, t: DVec3, d: DVec3, radius: f64) -> Option<(DVec3, Arc)> {
    let (top, out) = lead_off_along(to, -t, d, radius)?;
    Some((top, out.reversed()))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests;
