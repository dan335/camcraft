//! The line down the middle of a region in one piece: as far from one side of
//! it as from the other, all the way along.
//!
//! A piece with one hole, a band round an island, has two sides, its outer
//! ring and the hole, and its middle is the closed line as far from the one as
//! the other, all the way round. A piece with no hole is split into two sides
//! at its two points furthest along its long axis, one each way (the axis of
//! its area's least second moment, exact from its outline), as a ring of a 3D
//! spiral's field is split for its spine (decision 0040), and its middle is
//! the trunk of its medial axis: it runs between them only as far as the
//! nearest points of the two sides stay apart, and ends where they come
//! together, at the middle of the end's curve, as far from the end as from
//! the sides; it never runs to the outline. (Split at its two points furthest
//! apart, an egg's broad end splits on its flank, and the line bends there.)
//! A nearly round piece has a middle nearly a point. With more holes there is
//! no one middle, and none is given.
//!
//! The line is the zero set of `f = d(p, A) − d(p, B)`, the distances to the two
//! sides, traced a step at a time: along the perpendicular of `f`'s gradient,
//! `(p − a)/|p − a| − (p − b)/|p − b|` for the nearest points `a` and `b` of the
//! sides, then back onto the line by bisection across it, along the gradient
//! where the step landed, between where `f` is no more than zero and where it
//! is no less. (The first point is found between the nearest points of the
//! sides to the piece's deepest point, where `f` is so at each.) Every point is
//! on the line to the bisection's precision; only between them is it chords.
//! The steps are counted, and a closed trace that runs past the bound, or
//! cannot go on, gives none; an open one ends where it cannot go on, or where
//! the sides' nearest points are seen from it less than [`ACROSS`] apart: on
//! the trunk they are across the piece from each other, and they close up
//! where the axis ends: at a round end all at once, at its centre, so the
//! line ends there within a step; at an end that is not round, as an oval's,
//! little by little, so it ends a little short of where the axis does. A
//! branch of the axis into a corner of the outline is left.

use glam::DVec2;

use super::{Contour, Indexed, Region};

/// Halvings of a bracket onto the line: a millimetre to well under a
/// nanometre.
const BISECTIONS: usize = 48;

/// How far apart the sides' nearest points are seen from a point of an open
/// middle line, at the least: on its trunk they are across the piece, 180°
/// apart; where it branches into a corner of the outline, a right angle's
/// branch, 90°; and they close up where the axis ends at a curve's middle, all
/// at once at a round end. Two thirds of the way from the one to the other
/// keeps the trunk and leaves the branches.
const ACROSS: f64 = 2.0 * std::f64::consts::FRAC_PI_3;

/// Doublings of a bracket across the line from a step's end.
const BRACKETS: usize = 12;

/// Halvings of a step that would not go on before the trace gives up there.
const SHORTER: usize = 4;

/// A region's middle line.
#[derive(Debug, Clone, PartialEq)]
pub struct Middle {
    /// Its points, in order; a closed one does not repeat its first.
    pub points: Vec<DVec2>,
    /// Whether it goes round, back to its first point.
    pub closed: bool,
}

/// The two sides, and the piece, indexed.
struct Sides {
    a: Indexed,
    b: Indexed,
    whole: Indexed,
}

impl Sides {
    /// `f` at `p`, and the nearest points of the two sides.
    fn at(&self, p: DVec2) -> Option<(f64, DVec2, DVec2)> {
        let a = self.a.nearest_point(p)?;
        let b = self.b.nearest_point(p)?;
        Some((p.distance(a) - p.distance(b), a, b))
    }

    /// The point of the line between `a`, where `f` is no more than zero, and
    /// `b`, where it is no less, by bisection.
    fn onto(&self, a: DVec2, b: DVec2) -> Option<DVec2> {
        let (mut lo, mut hi) = (a, b);
        for _ in 0..BISECTIONS {
            let mid = (lo + hi) * 0.5;
            let (f, ..) = self.at(mid)?;
            if f <= 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some((lo + hi) * 0.5)
    }

    /// The point of the line nearest where `q` is, as near as the sides tell:
    /// between their nearest points to it.
    fn corrected(&self, q: DVec2) -> Option<DVec2> {
        let (_, a, b) = self.at(q)?;
        self.onto(a, b)
    }

    /// The point of the line across it from `q`, along `f`'s gradient there:
    /// bracketed a `width` the way `f` goes to zero, doubled until `f`
    /// changes sign, then bisected. `None` where it does not within so many
    /// doublings.
    fn across(&self, q: DVec2, width: f64) -> Option<DVec2> {
        let (f, a, b) = self.at(q)?;
        let n = ((q - a).try_normalize()? - (q - b).try_normalize()?).try_normalize()?;
        let mut w = width;
        for _ in 0..BRACKETS {
            let far = if f > 0.0 { q - n * w } else { q + n * w };
            let (g, ..) = self.at(far)?;
            if (g <= 0.0) != (f <= 0.0) {
                return if f <= 0.0 {
                    self.onto(q, far)
                } else {
                    self.onto(far, q)
                };
            }
            w *= 2.0;
        }
        None
    }

    /// Whether the sides' nearest points to `p` are seen from it at least
    /// [`ACROSS`] apart: across the piece from each other, as on its trunk.
    fn apart(&self, p: DVec2) -> Option<bool> {
        let (_, a, b) = self.at(p)?;
        let (u, v) = ((a - p).try_normalize()?, (b - p).try_normalize()?);
        Some(u.dot(v) <= ACROSS.cos())
    }

    /// Along the line at `p`, turned to go on the way `before` went, or
    /// `None` where the sides' directions agree and it has no way.
    fn along(&self, p: DVec2, before: Option<DVec2>) -> Option<DVec2> {
        let (_, a, b) = self.at(p)?;
        let grad = (p - a).try_normalize()? - (p - b).try_normalize()?;
        let t = grad.perp().try_normalize()?;
        Some(match before {
            Some(d) if t.dot(d) < 0.0 => -t,
            _ => t,
        })
    }
}

impl Region {
    /// Its middle line, its points about `step` apart, where it is in one
    /// piece with no more than one hole: see the [module](self). `None` where
    /// it has none, or the line cannot be traced in the steps its sides'
    /// lengths allow.
    pub fn middle_line(&self, step: f64) -> Option<Middle> {
        if !(step.is_finite() && step > 0.0) {
            return None;
        }
        let rings = self.rings();
        let whole = Indexed::of(self);
        let perimeter: f64 = rings
            .iter()
            .flat_map(Contour::edges)
            .map(|(a, b)| a.distance(b))
            .sum();
        // Each side's length, and twice over for the steps' halving.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let most = ((4.0 * perimeter / step).ceil().min(4.0e6) as usize).max(64);
        let (start, _) = self.deepest_point(step * 0.01)?;
        match rings {
            [one, two] => {
                // Outers wind counter-clockwise.
                let (outer, hole) = if one.signed_area() > 0.0 {
                    (one, two)
                } else {
                    (two, one)
                };
                let sides = Sides {
                    a: Indexed::of_edges(outer.edges().collect()),
                    b: Indexed::of_edges(hole.edges().collect()),
                    whole,
                };
                let p0 = sides.corrected(start)?;
                let line = trace(&sides, p0, None, step, most, true)?;
                Some(Middle {
                    points: line,
                    closed: true,
                })
            }
            [outer] => {
                let (i, j) = ends_along_axis(outer.points())?;
                let pts = outer.points();
                let n = pts.len();
                let chain = |from: usize, to: usize| -> Vec<(DVec2, DVec2)> {
                    let mut edges = Vec::new();
                    let mut k = from;
                    for _ in 0..n {
                        if k == to {
                            break;
                        }
                        let next = (k + 1) % n;
                        if let (Some(&p), Some(&q)) = (pts.get(k), pts.get(next)) {
                            edges.push((p, q));
                        }
                        k = next;
                    }
                    edges
                };
                let sides = Sides {
                    a: Indexed::of_edges(chain(i, j)),
                    b: Indexed::of_edges(chain(j, i)),
                    whole,
                };
                // From the deepest point, unless it is where the trunk ends,
                // as at the middle of an egg's broad end: then from the
                // middle of its area. Apart at neither, it is nearly round,
                // and its middle nearly a point.
                let p0 = [Some(start), centroid(outer.points())]
                    .into_iter()
                    .flatten()
                    .filter_map(|q| sides.corrected(q))
                    .find(|&q| sides.whole.contains(q) && sides.apart(q) == Some(true))?;
                let t0 = sides.along(p0, None)?;
                let ahead = trace(&sides, p0, Some(t0), step, most, false)?;
                let behind = trace(&sides, p0, Some(-t0), step, most, false)?;
                let mut points: Vec<DVec2> = behind.into_iter().rev().collect();
                points.extend(ahead.into_iter().skip(1));
                (points.len() >= 2).then_some(Middle {
                    points,
                    closed: false,
                })
            }
            _ => None,
        }
    }
}

/// The line traced from `p0` on it, first heading along `t0` (or either way),
/// in steps of `step`: round to `p0` again where `closed`, giving `None` if it
/// does not come back; otherwise until it would leave the piece or come within
/// a step of its edge, as it does at an end. No more than `most` steps.
fn trace(
    sides: &Sides,
    p0: DVec2,
    t0: Option<DVec2>,
    step: f64,
    most: usize,
    closed: bool,
) -> Option<Vec<DVec2>> {
    let mut line = vec![p0];
    let mut p = p0;
    let mut t = sides.along(p0, t0)?;
    let mut gone = 0.0;
    for _ in 0..most {
        let mut next = None;
        let mut h = step;
        for _ in 0..=SHORTER {
            let q = sides.across(p + t * h, 0.25 * h);
            if let Some(q) = q {
                let d = q - p;
                let ok = d.dot(t) > 0.25 * h && d.length() < 3.0 * h;
                if ok && sides.whole.contains(q) {
                    next = Some(q);
                    break;
                }
            }
            h *= 0.5;
        }
        let Some(q) = next else {
            // An open line ends where it cannot go on; a closed one must not.
            return (!closed).then_some(line);
        };
        gone += q.distance(p);
        if closed && gone > 4.0 * step && q.distance(p0) < step {
            return Some(line);
        }
        // Past where the medial axis ends, the sides' nearest points close up.
        if !closed && !sides.apart(q)? {
            return Some(line);
        }
        if !closed && sides.whole.depth_at(q) < step {
            line.push(q);
            return Some(line);
        }
        t = sides.along(q, Some(t))?;
        p = q;
        line.push(q);
    }
    None
}

/// The middle of the area within the closed ring `points`.
fn centroid(points: &[DVec2]) -> Option<DVec2> {
    moments(points).map(|(c, ..)| c)
}

/// The indices of the points of the closed ring `points` furthest along its
/// long axis, one each way, in order: the axis of the least second moment of
/// its area about its centroid.
fn ends_along_axis(points: &[DVec2]) -> Option<(usize, usize)> {
    let (_, axis) = moments(points)?;
    let along = |k: &(usize, &DVec2)| k.1.dot(axis);
    let i = points
        .iter()
        .enumerate()
        .min_by(|x, y| along(x).total_cmp(&along(y)))?
        .0;
    let j = points
        .iter()
        .enumerate()
        .max_by(|x, y| along(x).total_cmp(&along(y)))?
        .0;
    (i != j).then_some((i.min(j), i.max(j)))
}

/// The centroid of the area within the closed ring `points`, and its long
/// axis, from the outline by Green's theorem.
fn moments(points: &[DVec2]) -> Option<(DVec2, DVec2)> {
    let o = *points.first()?;
    let (mut a, mut sx, mut sy, mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (p, q) in super::closed_edges(points) {
        let (p, q) = (p - o, q - o);
        let c = p.perp_dot(q);
        a += c / 2.0;
        sx += c * (p.x + q.x) / 6.0;
        sy += c * (p.y + q.y) / 6.0;
        sxx += c * (p.x * p.x + p.x * q.x + q.x * q.x) / 12.0;
        syy += c * (p.y * p.y + p.y * q.y + q.y * q.y) / 12.0;
        sxy += c * (p.x * q.y + 2.0 * p.x * p.y + 2.0 * q.x * q.y + q.x * p.y) / 24.0;
    }
    if a.abs() <= 0.0 || !a.is_finite() {
        return None;
    }
    let (cx, cy) = (sx / a, sy / a);
    let (cxx, cyy, cxy) = (sxx / a - cx * cx, syy / a - cy * cy, sxy / a - cx * cy);
    let axis = DVec2::from_angle(0.5 * (2.0 * cxy).atan2(cxx - cyy));
    Some((o + DVec2::new(cx, cy), axis))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A square band round a square island: the middle goes all the way
    /// round, halfway across the band everywhere along its sides.
    #[test]
    fn a_band_has_a_closed_middle_halfway_across() {
        let outer = Region::rectangle(DVec2::new(-20.0, -20.0), DVec2::new(20.0, 20.0));
        let hole = Region::rectangle(DVec2::new(-10.0, -10.0), DVec2::new(10.0, 10.0));
        let band = outer.difference(&hole).unwrap();
        let m = band.middle_line(0.5).unwrap();
        assert!(m.closed);
        // Along the sides 5 deep; round the corners deeper, as far from the
        // island's corner as from the outer sides: on the diagonal at c,
        // 20 - c = √2 (c - 10).
        let c = (20.0 + 10.0 * std::f64::consts::SQRT_2) / (1.0 + std::f64::consts::SQRT_2);
        for p in &m.points {
            let d = band.depth_at(*p);
            assert!(d > 5.0 - 1e-6 && d < 20.0 - c + 1e-3, "{p}: {d}");
            let a = p.abs().max_element();
            assert!(a > 10.0 && a < 20.0, "{p}");
            if p.x.abs() < 9.0 || p.y.abs() < 9.0 {
                assert!((a - 15.0).abs() < 1e-6, "{p}");
            }
        }
        let length = crate::contour::polyline_length(&m.points);
        assert!(length > 4.0 * 25.0 && length < 4.0 * 31.0, "{length}");
    }

    /// An oval, a long box with round ends, its two ends of different sizes,
    /// as an egg's: the middle runs along its axis, never bending to a flank,
    /// from one end's centre to the other's.
    #[test]
    fn an_egg_has_a_straight_middle_between_its_ends_centres() {
        // Round ends of radius 6 about (0, 0) and 10 about (40, 0), joined by
        // their common tangents.
        let (r1, r2, d) = (6.0_f64, 10.0_f64, 40.0_f64);
        let s = (r2 - r1) / d; // sine of the tangents' slope
        let mut pts = Vec::new();
        let n = 720;
        for k in 0..n {
            let t = std::f64::consts::TAU * f64::from(k) / f64::from(n);
            let dir = DVec2::from_angle(t);
            // Which circle's arc this direction is on: the big one's where
            // the direction points past the tangent, forward.
            let p = if dir.x >= -s {
                DVec2::new(d, 0.0) + dir * r2
            } else {
                dir * r1
            };
            pts.push(p);
        }
        let egg = Region::new(vec![Contour::new(pts).unwrap()]);
        let m = egg.middle_line(0.25).unwrap();
        assert!(!m.closed);
        for p in &m.points {
            assert!(p.y.abs() < 1e-3, "{p}");
        }
        let (lo, hi) = m
            .points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p.x), hi.max(p.x))
            });
        // Each end within a step of its circle's centre.
        assert!(lo.abs() < 0.3 && (hi - d).abs() < 0.3, "{lo} {hi}");
    }

    /// A circle: its middle is a point, and there is none.
    #[test]
    fn a_disc_has_no_middle_line() {
        let pts: Vec<DVec2> = (0..360)
            .map(|k| DVec2::from_angle(f64::from(k).to_radians()) * 10.0)
            .collect();
        let disc = Region::new(vec![Contour::new(pts).unwrap()]);
        assert!(disc.middle_line(0.25).is_none());
    }

    /// A long rectangle: the middle runs down it from end to end, halfway
    /// across.
    #[test]
    fn a_strip_has_a_middle_down_it() {
        let strip = Region::rectangle(DVec2::new(0.0, 0.0), DVec2::new(60.0, 10.0));
        let m = strip.middle_line(0.5).unwrap();
        assert!(!m.closed);
        let length = crate::contour::polyline_length(&m.points);
        assert!(length > 40.0, "{length}");
        let middle: Vec<_> = m
            .points
            .iter()
            .filter(|p| p.x > 6.0 && p.x < 54.0)
            .collect();
        assert!(!middle.is_empty());
        for p in middle {
            assert!((p.y - 5.0).abs() < 1e-6, "{p}");
        }
    }

    /// Two holes: no one middle.
    #[test]
    fn two_holes_have_no_middle() {
        let outer = Region::rectangle(DVec2::new(0.0, 0.0), DVec2::new(60.0, 20.0));
        let one = Region::rectangle(DVec2::new(5.0, 5.0), DVec2::new(15.0, 15.0));
        let two = Region::rectangle(DVec2::new(40.0, 5.0), DVec2::new(50.0, 15.0));
        let r = outer.difference(&one).unwrap().difference(&two).unwrap();
        assert!(r.middle_line(0.5).is_none());
    }
}
