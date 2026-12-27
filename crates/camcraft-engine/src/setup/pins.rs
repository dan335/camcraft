//! Where the dowel pins a block turned over is located on go
//! ([decision 0125]).
//!
//! The block turns end over end about a line through the middle of its
//! block, along the X or the Y of the setup it is turned from
//! ([`TurnAbout`]): turned about it, the block covers the same ground, and a
//! point on the line comes down where it was. So two holes on the line,
//! bored through the block into the spoilboard before it is turned, are over
//! the same two holes after, and two pins through both put the block back
//! where it was, turned.
//!
//! The holes go on that line, inside the block by [`PIN_WALL`] beyond their
//! radius, and clear of every model of the layout by their radius, the
//! reach of the widest tool either setup cuts with ([`Job::pin_reach`]) and
//! [`PIN_CLEARANCE`]: so a pass round a model, in either setup, comes no
//! nearer a pin than the margin. Of the places left, the two furthest apart,
//! one nearest each end of the block, so a pin's play turns the block as
//! little as it can. Where fewer than two places are left, or they are less
//! than [`LEAST_APART`] holes' widths apart, there is no room, and what is
//! free is said ([`NoRoom`]).
//!
//! A model turned about the line is as far from a point of it as before, so
//! the holes are where they are whichever setup reads them: the setup
//! located on them reads them where the setup that bores them has them
//! ([`crate::setup::prepare_standing`]), its work zero's X and Y set so that
//! they are the same two points of the machine.
//!
//! [decision 0125]: ../../../../docs/decisions/0125-locating-a-block-turned-over.md

use camcraft_geom::mesh::Aabb;
use camcraft_job::{Job, TurnAbout, turn_about};
use glam::{DVec2, DVec3};

use super::{Bodies, Placed};

/// How far a pin hole is kept from a model beyond its own radius and the
/// reach of the setups' widest tool, in millimetres: room for the tool's
/// runout and a model's surface found to the tolerance, so a pass round the
/// model never touches a pin.
pub const PIN_CLEARANCE: f64 = 2.0;

/// The least stock left between a pin hole and the end of the block, in
/// millimetres: enough that pushing the block onto its pins does not break
/// the end out.
pub const PIN_WALL: f64 = 3.0;

/// How far apart, in holes' widths, two pin holes are at the least: nearer,
/// the play of a pin in its hole turns the block more than a pin locates it.
pub const LEAST_APART: f64 = 4.0;

/// The pins a setup is located on, or bores the holes for, in its frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Pinning {
    /// The setup that bores the holes, by name.
    pub bored_in: String,
    /// The setup located on them, by name.
    pub located: String,
    /// Which way the line the block turns about runs: along this setup's X
    /// or its Y, in both setups.
    pub about: TurnAbout,
    /// Where the line is across it: its Y for a line along X, its X for one
    /// along Y.
    pub at: f64,
    /// Where the line enters and leaves the block, along it.
    pub span: [f64; 2],
    /// The pins' diameter.
    pub pin: f64,
    /// The holes' diameter: the pins' and the fit.
    pub hole: f64,
    /// The top of the stock where the holes are, as the setup starts: where
    /// boring them starts.
    pub top: f64,
    /// The bottom of the block, on the spoilboard.
    pub stock_bottom: f64,
    /// The bottom of the holes: the block's bottom less how far they go into
    /// the spoilboard.
    pub bottom: f64,
    /// How far each hole is kept from every model, centre to model.
    pub clear: f64,
    /// The two holes' centres, along the line from its low end: or why
    /// there is no room for them.
    pub holes: Result<[DVec2; 2], NoRoom>,
}

impl Pinning {
    /// Each end of the line across the block, seen from above.
    pub fn line(&self) -> [DVec2; 2] {
        self.span.map(|t| self.point(t))
    }

    /// The point `t` along the line.
    pub fn point(&self, t: f64) -> DVec2 {
        match self.about {
            TurnAbout::X => DVec2::new(t, self.at),
            TurnAbout::Y => DVec2::new(self.at, t),
        }
    }

    /// The holes' centres, where there is room for them.
    pub fn centres(&self) -> Option<[DVec2; 2]> {
        self.holes.as_ref().ok().copied()
    }

    /// How deep each hole is, from the top of the stock to its bottom.
    pub fn depth(&self) -> f64 {
        self.top - self.bottom
    }
}

/// No room on the line for two pin holes.
#[derive(Debug, Clone, PartialEq)]
pub struct NoRoom {
    /// The stretches of the line a hole's centre could go, along it, each
    /// from its low end: none, or one too short for both.
    pub free: Vec<[f64; 2]>,
    /// How far apart the two holes must be at the least.
    pub apart: f64,
}

/// The pins setup `located` of `job` is located on, as setup `bored`, which
/// bores their holes, has them: in its frame, its places `places` and its
/// one block `block` as bought there, its models from `bodies`, the stock's
/// top as it starts `top`. `None` where `located` is not located on pins
/// from `bored`, or is not `bored`'s one place turned end over end about X
/// or Y.
pub(super) fn pinning(
    job: &Job,
    (bored, located): (usize, usize),
    places: &[Placed],
    (block, top): (Aabb, f64),
    bodies: &Bodies<'_>,
) -> Option<Pinning> {
    let pins = job.pins_of(located)?;
    if job.pinned_from(located) != Some(bored) {
        return None;
    }
    let (earlier, later) = (job.setups.get(bored)?, job.setups.get(located)?);
    let ([a], [b]) = (earlier.places.as_slice(), later.places.as_slice()) else {
        return None;
    };
    let about = turn_about(a.orientation, b.orientation)?;
    let (along, across) = (about.along(), about.across());
    let pick = |v: DVec3, k: usize| if k == 0 { v.x } else { v.y };
    let at = 0.5 * (pick(block.min, across) + pick(block.max, across));
    let span = [pick(block.min, along), pick(block.max, along)];
    let hole = pins.hole();
    let radius = 0.5 * hole;
    let clear = radius + job.pin_reach(bored, located) + PIN_CLEARANCE;
    // Where a hole's centre may go along the line: inside the block, and not
    // within `clear` of any model of the layout.
    let inside = [span[0] + radius + PIN_WALL, span[1] - radius - PIN_WALL];
    let mut kept_out: Vec<[f64; 2]> = Vec::new();
    let place = places.first()?;
    let mut seen: Vec<&str> = Vec::new();
    for model in &place.parts {
        if seen.contains(&model.as_str()) {
            continue;
        }
        seen.push(model);
        for seat in bodies.seats(places, model).unwrap_or_default() {
            let mesh = seat.body.mesh();
            for i in 0..mesh.len() {
                let Some(tri) = mesh.triangle(i) else {
                    continue;
                };
                let flat = tri.map(|p| {
                    let q = seat.to_setup(p);
                    DVec2::new(pick(q, along), pick(q, across))
                });
                if let Some(out) = near_line(flat, at, clear) {
                    kept_out.push(out);
                }
            }
        }
    }
    let free = free_of(inside, kept_out);
    let apart = LEAST_APART * hole;
    let holes = match (free.first(), free.last()) {
        (Some(first), Some(last)) if last[1] - first[0] >= apart => {
            let point = |t: f64| match about {
                TurnAbout::X => DVec2::new(t, at),
                TurnAbout::Y => DVec2::new(at, t),
            };
            Ok([point(first[0]), point(last[1])])
        }
        _ => Err(NoRoom { free, apart }),
    };
    Some(Pinning {
        bored_in: earlier.name.clone(),
        located: later.name.clone(),
        about,
        at,
        span,
        pin: pins.pin,
        hole,
        top,
        stock_bottom: block.min.z,
        bottom: block.min.z - pins.into_spoilboard,
        clear,
        holes,
    })
}

/// Where along the line at `at` across a point comes within `clear` of
/// triangle `tri`, seen from above (each point along the line, then across
/// it): the open stretch, or `None` where it comes nowhere that near. The
/// triangle grown by `clear` is convex, the round ends of its three edges
/// grown and the triangle between, so it meets the line in one stretch,
/// from the least to the greatest of where its parts meet it; a line
/// through the triangle crosses two of its edges, so the edges' alone give
/// it.
fn near_line(tri: [DVec2; 3], at: f64, clear: f64) -> Option<[f64; 2]> {
    let lo = tri.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let hi = tri.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    if lo - clear >= at || hi + clear <= at {
        return None;
    }
    let mut out: Option<[f64; 2]> = None;
    let mut take = |s: [f64; 2]| {
        out = Some(match out {
            None => s,
            Some(o) => [o[0].min(s[0]), o[1].max(s[1])],
        });
    };
    for k in 0..3 {
        let (Some(&p), Some(&q)) = (tri.get(k), tri.get((k + 1) % 3)) else {
            continue;
        };
        // Its ends' circles.
        for c in [p, q] {
            let dy = c.y - at;
            let h = clear * clear - dy * dy;
            if h > 0.0 {
                let w = h.sqrt();
                take([c.x - w, c.x + w]);
            }
        }
        // The band along it, `clear` either side.
        let d = q - p;
        let len = d.length();
        if len <= 0.0 {
            continue;
        }
        let n = DVec2::new(-d.y, d.x) * (clear / len);
        if let Some(s) = convex_meets([p + n, q + n, q - n, p - n], at) {
            take(s);
        }
    }
    out
}

/// Where the line at `at` across meets convex polygon `corners`, along it:
/// from the least to the greatest of where its edges cross the line.
fn convex_meets(corners: [DVec2; 4], at: f64) -> Option<[f64; 2]> {
    let mut out: Option<[f64; 2]> = None;
    for k in 0..4 {
        let (Some(&p), Some(&q)) = (corners.get(k), corners.get((k + 1) % 4)) else {
            continue;
        };
        let (a, b) = (p.y - at, q.y - at);
        if (a > 0.0 && b > 0.0) || (a < 0.0 && b < 0.0) {
            continue;
        }
        // Both on the line, the edge lies along it; else they are on either
        // side of it, or one is on it, and the edge crosses it once.
        let crossing = [p.x + (q.x - p.x) * a / (a - b)];
        let xs: &[f64] = if a == 0.0 && b == 0.0 {
            &[p.x, q.x]
        } else {
            &crossing
        };
        for &x in xs {
            out = Some(match out {
                None => [x, x],
                Some(o) => [o[0].min(x), o[1].max(x)],
            });
        }
    }
    out
}

/// What of stretch `inside` is left with each of `out` taken out of it, in
/// order along it: each stretch closed, as a hole's centre at the very edge
/// of what is kept out of is just clear.
fn free_of(inside: [f64; 2], mut out: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    if inside[0] > inside[1] {
        return Vec::new();
    }
    out.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut free = Vec::new();
    let mut from = inside[0];
    for [lo, hi] in out {
        if hi <= from {
            continue;
        }
        if lo >= inside[1] {
            break;
        }
        if lo >= from {
            free.push([from, lo]);
        }
        from = from.max(hi);
    }
    if from <= inside[1] {
        free.push([from, inside[1]]);
    }
    free
}

/// The work zero's X and Y, on the bed, of a setup located on pins in holes
/// the setup it starts from bores: where that setup's place has its frame
/// `earlier`, its block as bought `block` in its layout's coordinates, and
/// the block turned over to stand `turned`, at `position` on the bed. The
/// coordinate along the line is the earlier setup's; the one across it is
/// the earlier one turned about the middle of the block, so a point of the
/// block on the line is at the same X and Y in both setups. `None` where
/// the block is not turned end over end about X or Y.
pub(super) fn pinned_zero(
    earlier: &super::Frame,
    block: &Aabb,
    turned: super::Orientation,
    position: DVec3,
) -> Option<[f64; 2]> {
    let about = turn_about(earlier.orientation, turned)?;
    let b = super::turn(earlier.orientation, block);
    let mid = 0.5 * (b.min + b.max);
    let o = earlier.origin;
    let (x, y) = match about {
        TurnAbout::X => (o.x, o.y - 2.0 * mid.y),
        TurnAbout::Y => (o.x - 2.0 * mid.x, o.y),
    };
    Some([x + position.x, y + position.y])
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use glam::dvec2;

    #[test]
    fn a_triangle_keeps_out_what_comes_within_its_clearance() {
        // A square's worth of triangle across the line at y = 0, from x = 10
        // to 20: kept out from 8 to 22 with a clearance of 2.
        let tri = [dvec2(10.0, -5.0), dvec2(20.0, -5.0), dvec2(15.0, 5.0)];
        let [lo, hi] = near_line(tri, 0.0, 2.0).unwrap();
        assert!(lo < 12.5 - 2.0 && lo > 12.5 - 2.0 - 2.3, "{lo}");
        assert!(hi > 17.5 + 2.0 && hi < 17.5 + 2.0 + 2.3, "{hi}");
        // Its corner 1.5 below the line: kept out round the corner alone.
        let below = [dvec2(0.0, -10.0), dvec2(10.0, -10.0), dvec2(5.0, -1.5)];
        let [lo, hi] = near_line(below, 0.0, 2.0).unwrap();
        let w = (4.0f64 - 2.25).sqrt();
        assert!(lo <= 5.0 - w + 1e-9 && hi >= 5.0 + w - 1e-9, "{lo} {hi}");
        assert!(hi - lo < 2.0 * 2.0 + 1e-9, "{lo} {hi}");
        // Further than the clearance: nothing.
        let far = [dvec2(0.0, 3.0), dvec2(10.0, 3.0), dvec2(5.0, 9.0)];
        assert_eq!(near_line(far, 0.0, 2.0), None);
    }

    #[test]
    fn what_is_free_is_what_is_inside_less_what_is_kept_out() {
        assert_eq!(
            free_of(
                [0.0, 100.0],
                vec![[30.0, 60.0], [10.0, 40.0], [90.0, 120.0]]
            ),
            vec![[0.0, 10.0], [60.0, 90.0]]
        );
        assert_eq!(
            free_of([0.0, 100.0], vec![[-5.0, 105.0]]),
            Vec::<[f64; 2]>::new()
        );
        assert_eq!(free_of([0.0, 10.0], Vec::new()), vec![[0.0, 10.0]]);
        assert_eq!(free_of([5.0, 4.0], Vec::new()), Vec::<[f64; 2]>::new());
    }
}
