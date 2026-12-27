//! Where a move first meets the part as it was told before it was told with
//! fewer drops: every place of it a drop. What the tests hold it to, bit for
//! bit.

use super::*;

/// [`entry_with`] as it was: every triangle dropped onto at the move's start,
/// and every halving a drop.
pub(crate) fn entry_as_it_was(
    faces: &[Faces<'_>],
    (a, b): (DVec3, DVec3),
    hair: f64,
    scratch: &mut Vec<u32>,
) -> First {
    let mut found = Found::default();
    let mut first: Option<(f64, Vec<(usize, u32)>)> = None;
    let flat = (a.truncate(), b.truncate());
    let lowest = a.z.min(b.z);
    for (face, f) in faces.iter().enumerate() {
        let lift = f.tool.above_contact() - f.lower;
        let r = f.tool.max_radius();
        let reach = r + ROUNDING;
        f.cutter
            .candidates_along(flat, reach, lowest - lift - ROUNDING, scratch);
        for &i in scratch.iter() {
            let Some(tri) = f.cutter.triangle(i) else {
                continue;
            };
            let g = |t: f64| {
                let p = a.lerp(b, t);
                f.tool
                    .drop_triangle(p.x, p.y, &tri)
                    .map_or(f64::NEG_INFINITY, |z| z - f.lower - p.z)
            };
            // In at the start: inside the triangle's reach and below where it
            // would rest on it. Only touching it with its side there, at the
            // edge of its reach, it goes in, if anywhere, at once.
            let g0 = g(0.0);
            found.tests += 1;
            if g0 > hair {
                if nearest((flat.0, flat.0), &tri, reach).is_some_and(|(_, d)| d < r - ROUNDING) {
                    return First::StartsIn { face, triangle: i };
                }
                enter(&mut first, 0.0, (face, i));
                continue;
            }
            let hi = first.as_ref().map_or(1.0, |(t, _)| (t + TIE).min(1.0));
            if hi <= 0.0 {
                continue;
            }
            let end = a.lerp(b, hi);
            let low = a.z.min(end.z);
            let top = tri[0].z.max(tri[1].z).max(tri[2].z);
            if top + lift - low <= hair {
                continue;
            }
            let Some((near, apart)) = nearest((flat.0, end.truncate()), &tri, reach) else {
                continue;
            };
            let rim_of = |apart: f64, low: f64| top + lift - rise(&f.tool, apart, r) - low;
            if rim_of(apart, low) <= hair {
                continue;
            }
            let rim = |s0: f64, s1: f64| {
                let (p, q) = (a.lerp(b, s0 * hi), a.lerp(b, s1 * hi));
                nearest((p.truncate(), q.truncate()), &tri, reach)
                    .map_or(f64::NEG_INFINITY, |(_, apart)| rim_of(apart, p.z.min(q.z)))
            };
            let gs = |s: f64| g(s * hi);
            let Some((_, s1)) = greatest((&gs, &rim), (near, hair), true, &mut found) else {
                continue;
            };
            // Not in at the start, in at `s1`: in between, where it is in is
            // an interval reaching `s1`, so its near end is where a halving
            // closes on.
            let (mut lo, mut up) = (0.0, s1);
            for _ in 0..HALVES {
                let m = 0.5 * (lo + up);
                if m <= lo || m >= up {
                    break;
                }
                found.tests += 1;
                if gs(m) > hair {
                    up = m;
                } else {
                    lo = m;
                }
            }
            enter(&mut first, lo * hi, (face, i));
        }
    }
    match first {
        Some((t, by)) => First::At { t, by },
        None => First::Never,
    }
}

/// [`first_entry`] as it was.
pub(crate) fn first_as_it_was(faces: &[Faces<'_>], m: (DVec3, DVec3)) -> First {
    entry_as_it_was(faces, m, ABOVE, &mut Vec::new())
}
