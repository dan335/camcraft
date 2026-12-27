//! The drop as it was before a triangle that cannot hold the tool was ruled
//! out by its box: every triangle under the tool, highest first. What the
//! tests hold the drop to, bit for bit.

use super::*;

impl DropCutter<'_> {
    /// The drop at `(x, y)`, and, given `holding`, the triangles that hold
    /// the tool there. Without it, the triangles are looked at only until no
    /// later one can be higher; with it, on while one could be as high.
    pub fn drop_as_it_was<T: DropTest>(
        &self,
        tool: &T,
        (x, y): (f64, f64),
        scratch: &mut Vec<u32>,
        mut holding: Option<&mut Vec<u32>>,
    ) -> Option<f64> {
        self.bvh
            .candidates_in_column(x, y, tool.max_radius(), scratch);

        thread_local! {
            /// The triangles looked at, each with its highest point: one list
            /// a thread, kept between drops.
            static HIGHEST: RefCell<Vec<(f64, u32)>> = const { RefCell::new(Vec::new()) };
        }
        let lift = tool.above_contact();
        let mut drop = |order: &mut Vec<(f64, u32)>| {
            order.clear();
            order.extend(scratch.iter().filter_map(|&i| {
                let tri = self.mesh.triangle(i as usize)?;
                Some((tri.iter().map(|v| v.z).fold(f64::MIN, f64::max), i))
            }));
            // Highest first: the tip is the tool's lowest point, so it never
            // rests above the highest point it touches, and once the best so far
            // is at or above a triangle's highest, it is above every one after.
            // The highest contact is the same in any order.
            order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            let mut best: Option<f64> = None;
            let mut touched: Vec<(f64, u32)> = Vec::new();
            for &(top, index) in order.iter() {
                let past = |b: f64| match holding {
                    Some(_) => top + lift < b - rounding(b),
                    None => top + lift <= b,
                };
                if best.is_some_and(past) {
                    break;
                }
                let Some(tri) = self.mesh.triangle(index as usize) else {
                    continue;
                };
                if let Some(z) = tool.drop_triangle(x, y, &tri) {
                    if holding.is_some() {
                        touched.push((z, index));
                    }
                    best = Some(match best {
                        Some(b) if b >= z => b,
                        _ => z,
                    });
                }
            }
            if let (Some(out), Some(b)) = (holding.as_deref_mut(), best) {
                out.clear();
                out.extend(
                    touched
                        .iter()
                        .filter(|(z, _)| *z >= b - rounding(b))
                        .map(|&(_, i)| i),
                );
            }
            best
        };
        HIGHEST.with(|h| match h.try_borrow_mut() {
            Ok(mut order) => drop(&mut order),
            Err(_) => drop(&mut Vec::new()),
        })
    }
}

/// A ball mill of radius `r` dropped onto `tri`, everything of it worked out at
/// each drop, as it was before [`BallOver`].
#[cfg(test)]
pub(crate) fn ball_as_it_was(r: f64, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<f64> {
    let c = dvec2(x, y);
    let mut centre: Option<f64> = None;

    // Vertex: |centre - v| = R.
    for v in tri {
        let d2 = (v.truncate() - c).length_squared();
        if d2 <= r * r {
            raise(&mut centre, v.z + (r * r - d2).sqrt());
        }
    }

    // Facet: the centre lies on the plane offset by R, and the contact point —
    // the centre projected back down the normal — must be inside the triangle.
    if let Some(n) = normal(tri) {
        let n = if n.z < 0.0 { -n } else { n }; // We always approach from above.
        let n = n.normalize();
        if n.z > 0.0 {
            let zc = (r + n.dot(tri[0]) - n.x * x - n.y * y) / n.z;
            let contact = dvec3(x, y, zc) - n * r;
            if point_in_triangle(contact, tri, n) {
                raise(&mut centre, zc);
            }
        }
    }

    // Edge: distance from the centre to the segment equals R.
    for (p0, p1) in edges(tri) {
        if let Some(zc) = ball_edge_contact(p0, p1, x, y, r) {
            raise(&mut centre, zc);
        }
    }

    centre.map(|zc| zc - r)
}

/// Height of a ball centre of radius `r` on the vertical line through `(x, y)` at
/// which it touches the segment `p0 -> p1`.
///
/// With `w = C - p0`, `e = p1 - p0` and `u = z_c - p0.z`, requiring the
/// point-to-line distance to equal `r` gives
///
/// ```text
/// u^2 (E - ez^2) - 2 A ez u + (E|a|^2 - A^2 - r^2 E) = 0
/// ```
///
/// where `a` is the horizontal part of `w`, `A = a . e` and `E = |e|^2`. A vertical
/// edge makes the leading coefficient vanish; such an edge can only be touched at its
/// endpoints, which the vertex test already covers.
#[cfg(test)]
fn ball_edge_contact(p0: DVec3, p1: DVec3, x: f64, y: f64, r: f64) -> Option<f64> {
    let e = p1 - p0;
    let ee = e.length_squared();
    let qa = ee - e.z * e.z; // horizontal length squared
    if qa < DEGENERATE || ee < DEGENERATE {
        return None;
    }

    let a = dvec3(x - p0.x, y - p0.y, 0.0);
    let aa = a.length_squared();
    let ae = a.dot(e);

    let qb = -2.0 * ae * e.z;
    let qc = ee * aa - ae * ae - r * r * ee;
    let disc = qb * qb - 4.0 * qa * qc;
    if disc < 0.0 {
        return None;
    }
    let root = disc.sqrt();

    // Prefer the higher contact, but fall back to the lower root if only that one
    // lands on the segment rather than past an end.
    let mut best: Option<f64> = None;
    for u in [(-qb + root) / (2.0 * qa), (-qb - root) / (2.0 * qa)] {
        let t = (ae + u * e.z) / ee;
        if (0.0..=1.0).contains(&t) {
            raise(&mut best, p0.z + u);
        }
    }
    best
}
