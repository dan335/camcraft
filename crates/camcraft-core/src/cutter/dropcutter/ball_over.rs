//! A ball held over one triangle: what of the triangle a drop needs, worked
//! out once, for whatever drops the same ball onto it over and over.

use std::cell::Cell;

use glam::{DVec2, DVec3, dvec2, dvec3};

use super::{DEGENERATE, IN_TRI_EPS, component, edges, normal, raise};

/// What a ball can touch of a triangle: its corners, its face, its edges.
const PLACES: u8 = 7;

/// A ball over a triangle. A ball mill's drop is made here and nowhere else, so
/// dropping it once and dropping it a hundred times give the same bits.
#[derive(Debug, Clone, Copy)]
pub struct BallOver {
    /// The ball's radius.
    r: f64,
    /// How far above the ball's lowest point the tool's tip is taken.
    offset: f64,
    corners: [DVec3; 3],
    face: Option<Face>,
    sides: [Option<Side>; 3],
}

/// The triangle's face, turned up.
#[derive(Debug, Clone, Copy)]
struct Face {
    /// Its normal, one long.
    n: DVec3,
    /// How far along the normal the ball's centre is when it touches the plane.
    along: f64,
    /// From the ball's centre back to where it touches.
    back: DVec3,
    /// The two axes it is seen along to tell what is inside it: the plane it
    /// covers the most of.
    axes: (u8, u8),
    /// Its corners there, and from each to the next.
    seen: [(DVec2, DVec2); 3],
    /// Twice its area there.
    area: f64,
}

/// An edge that is not upright.
#[derive(Debug, Clone, Copy)]
struct Side {
    from: DVec3,
    /// From its start to its end.
    e: DVec3,
    /// The square of its length, and of its length seen from above.
    ee: f64,
    qa: f64,
}

impl Face {
    fn new(r: f64, tri: &[DVec3; 3]) -> Option<Self> {
        let n = normal(tri)?;
        // We always approach from above.
        let n = if n.z < 0.0 { -n } else { n };
        let n = n.normalize();
        if n.z.is_nan() || n.z <= 0.0 {
            return None;
        }
        // The plane it projects largest on keeps `area` well away from
        // nought for a steep face.
        let (nx, ny, nz) = (n.x.abs(), n.y.abs(), n.z.abs());
        let axes = if nx >= ny && nx >= nz {
            (1u8, 2u8)
        } else if ny >= nz {
            (2u8, 0u8)
        } else {
            (0u8, 1u8)
        };
        let [a, b, c] = tri.map(|v| dvec2(component(v, axes.0), component(v, axes.1)));
        let area = (b - a).perp_dot(c - a);
        if area.abs() < DEGENERATE {
            return None;
        }
        Some(Self {
            n,
            along: r + n.dot(tri[0]),
            back: n * r,
            axes,
            seen: [(a, b - a), (b, c - b), (c, a - c)],
            area,
        })
    }

    /// The centre's height where the ball touches the face, if it does: it lies
    /// on the plane offset by the radius, and where it touches, the centre taken
    /// back down the normal, must be inside the triangle.
    fn centre(&self, x: f64, y: f64) -> Option<f64> {
        let zc = (self.along - self.n.x * x - self.n.y * y) / self.n.z;
        let p = dvec3(x, y, zc) - self.back;
        let q = dvec2(component(p, self.axes.0), component(p, self.axes.1));
        self.seen
            .iter()
            .all(|&(from, side)| side.perp_dot(q - from) / self.area >= -IN_TRI_EPS)
            .then_some(zc)
    }
}

impl Side {
    fn new((p0, p1): (DVec3, DVec3)) -> Option<Self> {
        let e = p1 - p0;
        let ee = e.length_squared();
        let qa = ee - e.z * e.z;
        (qa >= DEGENERATE && ee >= DEGENERATE).then_some(Self {
            from: p0,
            e,
            ee,
            qa,
        })
    }

    /// The centre's height where a ball of radius `r` on the vertical line
    /// through `(x, y)` touches the edge.
    ///
    /// With `w = C - p0`, `e = p1 - p0` and `u = z_c - p0.z`, requiring the
    /// point-to-line distance to equal `r` gives
    ///
    /// ```text
    /// u^2 (E - ez^2) - 2 A ez u + (E|a|^2 - A^2 - r^2 E) = 0
    /// ```
    ///
    /// where `a` is the horizontal part of `w`, `A = a . e` and `E = |e|^2`. A
    /// vertical edge makes the leading coefficient vanish; such an edge can only
    /// be touched at its endpoints, which the corners already cover.
    fn centre(&self, x: f64, y: f64, r: f64) -> Option<f64> {
        let Self { from, e, ee, qa } = *self;
        let a = dvec3(x - from.x, y - from.y, 0.0);
        let aa = a.length_squared();
        let ae = a.dot(e);

        let qb = -2.0 * ae * e.z;
        let qc = ee * aa - ae * ae - r * r * ee;
        let disc = qb * qb - 4.0 * qa * qc;
        if disc < 0.0 {
            return None;
        }
        let root = disc.sqrt();

        // Prefer the higher contact, but fall back to the lower root if only
        // that one lands on the segment rather than past an end.
        let mut best: Option<f64> = None;
        for u in [(-qb + root) / (2.0 * qa), (-qb - root) / (2.0 * qa)] {
            let t = (ae + u * e.z) / ee;
            if (0.0..=1.0).contains(&t) {
                raise(&mut best, from.z + u);
            }
        }
        best
    }
}

impl BallOver {
    /// A ball of radius `r` over `tri`.
    pub(super) fn new(r: f64, tri: &[DVec3; 3]) -> Self {
        Self {
            r,
            offset: 0.0,
            corners: *tri,
            face: Face::new(r, tri),
            sides: edges(tri).map(Side::new),
        }
    }

    /// The same, the tool's tip taken `offset` higher.
    pub(crate) fn raised(self, offset: f64) -> Self {
        Self { offset, ..self }
    }

    /// The centre's height where the ball over `(x, y)` touches the `k`th of
    /// what it can touch, if it does.
    fn centre(&self, k: u8, x: f64, y: f64) -> Option<f64> {
        match k {
            0..=2 => {
                let v = self.corners.get(usize::from(k))?;
                let d2 = (v.truncate() - dvec2(x, y)).length_squared();
                (d2 <= self.r * self.r).then(|| v.z + (self.r * self.r - d2).sqrt())
            }
            3 => self.face.as_ref()?.centre(x, y),
            _ => self
                .sides
                .get(usize::from(k - 4))?
                .as_ref()?
                .centre(x, y, self.r),
        }
    }

    /// The tip's height with the ball's centre at `zc`.
    fn tip(&self, zc: f64) -> f64 {
        zc - self.r + self.offset
    }

    /// The tip's height where the ball dropped at `(x, y)` rests on the triangle:
    /// the highest its centre is where it touches any of it, less the radius.
    pub(crate) fn drop(&self, x: f64, y: f64) -> Option<f64> {
        let mut best: Option<f64> = None;
        for k in 0..PLACES {
            if let Some(zc) = self.centre(k, x, y) {
                raise(&mut best, zc);
            }
        }
        best.map(|zc| self.tip(zc))
    }

    /// Whether [`BallOver::drop`] at `(x, y)` gives a height `past` says yes to,
    /// `past` saying so of every height above one it says so of. That is so where
    /// it says yes to any one thing touched, as the drop is the highest of them;
    /// so what `last` names, the one that said yes last, is asked first, and the
    /// rest only where it says no.
    pub(crate) fn over(
        &self,
        (x, y): (f64, f64),
        past: impl Fn(f64) -> bool,
        last: &Cell<u8>,
    ) -> bool {
        let yes = |k: u8| {
            self.centre(k, x, y)
                .is_some_and(|zc| zc.is_finite() && past(self.tip(zc)))
        };
        let first = last.get();
        if yes(first) {
            return true;
        }
        match (0..PLACES).find(|&k| k != first && yes(k)) {
            Some(k) => {
                last.set(k);
                true
            }
            None => false,
        }
    }
}
