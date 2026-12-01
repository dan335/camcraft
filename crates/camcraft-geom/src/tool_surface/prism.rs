//! A prism of the lattice between two levels: which of its corners are
//! blocked, and the polygon of the surface in it.

use glam::{DVec2, DVec3};

use super::{Built, Faces, Key};
use crate::trigrid::TriGrid;

/// A node's state in a prism: blocked all through, crossed, or clear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    B,
    X,
    C,
}

/// The prism's edges, corners 0 to 2 at its bottom and 3 to 5 above them.
const FACES: [&[usize]; 5] = [
    &[0, 1, 2],
    &[3, 4, 5],
    &[0, 1, 4, 3],
    &[1, 2, 5, 4],
    &[2, 0, 3, 5],
];

/// The faces of the prism over the lattice triangle of nodes `c`, from `zb`
/// to `zt`, that crossing `k` lies in: a node's vertex in the two upright
/// faces either side of its upright edge; a level vertex in the upright face
/// over its lattice edge, and in the bottom or the top where it is at that
/// level.
pub(super) fn faces_of(k: Key, c: [u32; 3], (zb, zt): (f64, f64)) -> Faces {
    let upright = (0..3).fold(0, |m, i| {
        let (p, q) = (c.get(i).copied(), c.get((i + 1) % 3).copied());
        let on = match k {
            Key::Node(n) => p == Some(n) || q == Some(n),
            Key::Level(a, b, _) => (p, q) == (Some(a), Some(b)) || (p, q) == (Some(b), Some(a)),
        };
        if on { m | 1 << i } else { m }
    });
    let level = match k {
        Key::Level(_, _, bits) if bits == zb.to_bits() => 1 << 3,
        Key::Level(_, _, bits) if bits == zt.to_bits() => 1 << 4,
        _ => 0,
    };
    upright | level
}

/// The level `k` spacings above `base`.
pub(super) fn level(k: i64, (base, spacing): (f64, f64)) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let k = k as f64;
    base + k * spacing
}

/// The level below which `z` lies, or at which: the `k` with
/// `level(k) <= z < level(k + 1)`.
pub(super) fn floor_level(z: f64, levels: (f64, f64)) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let mut k = ((z - levels.0) / levels.1).floor() as i64;
    while level(k + 1, levels) <= z {
        k += 1;
    }
    while level(k, levels) > z {
        k -= 1;
    }
    k
}

/// The polygon of the prism of the lattice triangle of nodes `c`, their
/// drops `h`, from `zb` to `zt`, as crossings in order, facing from its
/// blocked corners to its clear ones; `None` where it holds no surface.
pub(super) fn prism(
    c: [u32; 3],
    h: [Option<f64>; 3],
    (zb, zt): (f64, f64),
    grid: &TriGrid,
    built: &mut Built,
) -> Option<Vec<Key>> {
    let state = h.map(|d| match d {
        Some(d) if zt < d => State::B,
        Some(d) if zb < d => State::X,
        _ => State::C,
    });
    let case = case_of(state)?;
    // Corner `i` blocked: at the bottom, B or X; at the top, B.
    let blocked = |i: usize| match (i, state.get(i % 3)) {
        (0..=2, Some(s)) => *s != State::C,
        (_, Some(s)) => *s == State::B,
        _ => false,
    };
    let node = |i: usize| c.get(i % 3).copied().unwrap_or(u32::MAX);
    let corner = |i: usize| {
        let p = grid.xy(node(i)).unwrap_or(DVec2::NAN);
        p.extend(if i < 3 { zb } else { zt })
    };
    let key = |a: usize, b: usize| {
        if a % 3 == b % 3 {
            Key::Node(node(a))
        } else {
            let (p, q) = (node(a), node(b));
            let z = if a < 3 { zb } else { zt };
            Key::Level(p.min(q), p.max(q), z.to_bits())
        }
    };
    let Some((edges, links)) = crossed(blocked) else {
        built.odd += 1;
        return None;
    };
    let Some(mut order) = walked(edges.len(), &links) else {
        built.odd += 1;
        return None;
    };
    if backwards((&order, &edges), blocked, corner) {
        order.reverse();
    }
    built.prisms += 1;
    if let Some(s) = built.cases.get_mut(case) {
        *s += 1;
    }
    Some(with_feet((&order, &edges), h, node, key))
}

/// Which of the module's eight cases holding surface a prism's corners'
/// states are, in the order of its table; `None` where it holds none.
fn case_of(state: [State; 3]) -> Option<usize> {
    let count = |s: State| state.iter().filter(|&&x| x == s).count();
    match (count(State::B), count(State::X), count(State::C)) {
        (2, 1, 0) => Some(0),
        (2, 0, 1) => Some(1),
        (1, 2, 0) => Some(2),
        (1, 1, 1) => Some(3),
        (1, 0, 2) => Some(4),
        (0, 3, 0) => Some(5),
        (0, 2, 1) => Some(6),
        (0, 1, 2) => Some(7),
        _ => None,
    }
}

/// The crossing edges, each between a corner `blocked` and one not, and the
/// faces linking them two by two; `None` where a face holds other than two
/// or none.
#[allow(clippy::type_complexity)]
fn crossed(blocked: impl Fn(usize) -> bool) -> Option<(Vec<(usize, usize)>, Vec<[usize; 2]>)> {
    let mut edges: Vec<(usize, usize)> = Vec::new();
    let mut links: Vec<[usize; 2]> = Vec::new();
    for face in FACES {
        let mut here = Vec::new();
        for (j, &a) in face.iter().enumerate() {
            let b = face.get((j + 1) % face.len()).copied().unwrap_or(a);
            if blocked(a) != blocked(b) {
                let e = (a.min(b), a.max(b));
                let i = edges.iter().position(|&x| x == e).unwrap_or_else(|| {
                    edges.push(e);
                    edges.len() - 1
                });
                here.push(i);
            }
        }
        match here.as_slice() {
            [] => {}
            [p, q] => links.push([*p, *q]),
            _ => return None,
        }
    }
    Some((edges, links))
}

/// The `count` crossing edges walked round, one to the next across the
/// faces `links` joins them by; `None` where they make no one polygon.
fn walked(count: usize, links: &[[usize; 2]]) -> Option<Vec<usize>> {
    let mut order = vec![0usize];
    let mut from = usize::MAX;
    while order.len() < count {
        let at = order.last().copied().unwrap_or(0);
        let next = links
            .iter()
            .enumerate()
            .find(|(f, l)| *f != from && l.contains(&at))
            .map(|(f, l)| (f, if l[0] == at { l[1] } else { l[0] }));
        match next {
            Some((f, n)) if !order.contains(&n) => {
                order.push(n);
                from = f;
            }
            _ => return None,
        }
    }
    Some(order)
}

/// Whether the polygon of crossing `edges` in `order` faces the wrong way,
/// from the clear corners to those `blocked`, judged on the prism's own
/// corners, each at `corner`.
fn backwards(
    (order, edges): (&[usize], &[(usize, usize)]),
    blocked: impl Fn(usize) -> bool,
    corner: impl Fn(usize) -> DVec3,
) -> bool {
    let mid = |i: usize| {
        let (a, b) = edges.get(i).copied().unwrap_or((0, 0));
        0.5 * (corner(a) + corner(b))
    };
    let mut normal = DVec3::ZERO;
    for (j, &i) in order.iter().enumerate() {
        let (p, q) = (
            mid(i),
            mid(order.get((j + 1) % order.len()).copied().unwrap_or(i)),
        );
        normal += p.cross(q);
    }
    let (mut clear, mut solid, mut nc, mut ns) = (DVec3::ZERO, DVec3::ZERO, 0.0, 0.0);
    for i in 0..6 {
        if blocked(i) {
            solid += corner(i);
            ns += 1.0;
        } else {
            clear += corner(i);
            nc += 1.0;
        }
    }
    normal.dot(clear / nc - solid / ns) < 0.0
}

/// The polygon of crossing `edges` in `order` as crossings, `key` each
/// edge's by its corners and `node` each corner's lattice node, their drops
/// `h`; with a foot between two where the side from a node's drop runs up
/// an upright face.
///
/// Where a node's drop is in the prism and the side from it runs up the
/// upright face over a lattice edge to a higher node, the tool at that
/// node's own height goes along the edge to the foot of what stands there:
/// a crossing too, so the side follows the floor to the foot and then the
/// wall, not a chord across the corner between them. The face is the same
/// from either prism of the edge, so both have it.
fn with_feet(
    (order, edges): (&[usize], &[(usize, usize)]),
    h: [Option<f64>; 3],
    node: impl Fn(usize) -> u32,
    key: impl Fn(usize, usize) -> Key,
) -> Vec<Key> {
    let lattice_ends = |i: usize| {
        let (a, b) = edges.get(i).copied().unwrap_or((0, 0));
        (a % 3, b % 3)
    };
    let foot = |i: usize, j: usize| -> Option<Key> {
        let ((a, b), (p, q)) = (lattice_ends(i), lattice_ends(j));
        let (lo, hi) = (a.min(b).min(p).min(q), a.max(b).max(p).max(q));
        if lo == hi || [a, b, p, q].iter().any(|&n| n != lo && n != hi) {
            return None;
        }
        [(a, b), (p, q)]
            .into_iter()
            .filter(|&(x, y)| x == y)
            .find_map(|(k, _)| {
                let m = if k == lo { hi } else { lo };
                let (Some(dk), Some(dm)) = (h.get(k).copied()?, h.get(m).copied()?) else {
                    return None;
                };
                (dm > dk).then(|| {
                    let (u, v) = (node(k), node(m));
                    Key::Level(u.min(v), u.max(v), dk.to_bits())
                })
            })
    };
    let mut keys = Vec::with_capacity(order.len() + 3);
    for (j, &i) in order.iter().enumerate() {
        if let Some(&(a, b)) = edges.get(i) {
            keys.push(key(a, b));
        }
        let next = order.get((j + 1) % order.len()).copied().unwrap_or(i);
        keys.extend(foot(i, next));
    }
    keys
}
