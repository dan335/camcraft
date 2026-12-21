use super::polygon::{cut, smallest_corner};
use super::prism::{floor_level, level, prism};
use super::*;
use crate::surface::{Origin, SurfaceMesh};
use crate::timer::Timer;
use crate::trigrid::FromAbove;
use glam::{dvec2, dvec3};

/// A part given by its drop, `None` off it.
type Drop = fn(DVec2) -> Option<f64>;

/// What the tests resolve places to: a micron, as every level vertex is held
/// to be in a micron on.
const CLOSE: f64 = 1e-6;

/// A level move at `from`'s height to `to` over `f`: where its drop first
/// stands more than a hair above it, found by looking at two thousand places
/// and halving between the last clear and the first in.
fn level_move(f: Drop, from: DVec3, to: DVec3) -> Crossing {
    let z = from.z;
    let inside = |t: f64| f(from.lerp(to, t).truncate()).is_some_and(|h| h - z > 1e-10);
    if inside(0.0) {
        return Crossing::StartsIn;
    }
    let n = 2000;
    let mut lo = 0.0;
    for k in 1..=n {
        let t = f64::from(k) / f64::from(n);
        if inside(t) {
            let mut up = t;
            for _ in 0..80 {
                let m = 0.5 * (lo + up);
                if inside(m) {
                    up = m;
                } else {
                    lo = m;
                }
            }
            return Crossing::At { t: lo, class: 0 };
        }
        lo = t;
    }
    Crossing::Never
}

/// The lattice `n` by `n`, `pitch` apart from the origin, over `f`, all of it
/// the domain, every node of class nought, and the surface on it with levels
/// `spacing` apart, its Bottom a tenth under its lowest drop.
fn surface(f: Drop, n: u32, pitch: f64, spacing: f64) -> (ToolSurface, Vec<f64>, TriGrid) {
    let flat = TriGrid::new(DVec2::ZERO, pitch, n, n, vec![0.0; (n * n) as usize]).unwrap();
    let drops: Vec<f64> = (0..flat.nodes())
        .map(|m| f(flat.xy(m).unwrap()).unwrap_or(f64::NAN))
        .collect();
    #[allow(clippy::cast_possible_truncation)]
    let narrow = drops.iter().map(|&h| h as f32).collect();
    let grid = TriGrid::new(DVec2::ZERO, pitch, n, n, narrow).unwrap();
    let domain = vec![true; drops.len()];
    let classes = vec![0; drops.len()];
    let lowest = drops
        .iter()
        .copied()
        .filter(|h| h.is_finite())
        .fold(f64::INFINITY, f64::min);
    let lattice = Lattice {
        grid: &grid,
        drops: &drops,
        classes: &classes,
        domain: &domain,
        bottom: lowest - 0.1,
        close: CLOSE,
        triangles: None,
        plain: None,
        moves: None,
    };
    let s = ToolSurface::build(
        &lattice,
        spacing,
        |a, b| level_move(f, a, b),
        &Timer::default(),
    )
    .unwrap();
    (s, drops, grid)
}

/// Every level vertex is a place the tip can be: the drop there no higher,
/// and a micron further along its edge, higher; every node's vertex at its
/// drop.
fn every_vertex_true(s: &ToolSurface, f: Drop, grid: &TriGrid) -> u32 {
    let mut level = 0;
    for n in 0..s.nodes() {
        let p = s.point(n).unwrap();
        match s.vertex(n).unwrap() {
            Vertex::Node(m) => {
                assert_eq!(p.z, f(grid.xy(m).unwrap()).unwrap());
            }
            // A node blocked only by rounding, its drop at the level: a
            // level move towards it finds nothing, and the vertex is the
            // node's place.
            Vertex::Level {
                blocked,
                z,
                placed: Placed::Never,
                ..
            } => {
                let at = grid.xy(blocked).unwrap();
                assert!(p.truncate().distance(at) < 1e-12, "{p}");
                assert!((f(at).unwrap() - z).abs() < 1e-9, "{p}");
            }
            Vertex::Level {
                blocked, z, placed, ..
            } => {
                level += 1;
                assert_eq!(placed, Placed::Entered, "{p}");
                assert!(f(p.truncate()).is_none_or(|h| h <= z + 1e-9), "{p}");
                let way = (grid.xy(blocked).unwrap() - p.truncate()).normalize();
                let on = p.truncate() + way * 1e-6;
                assert!(f(on).is_some_and(|h| h > z), "{p}: not in a micron on");
            }
        }
    }
    level
}

/// Closed: every edge two triangles', but on the domain's edge or the cut;
/// no triangle without area.
fn closed(s: &ToolSurface) -> Check {
    let c = s.check();
    if c.open > 0 {
        let mut edges = HashMap::new();
        for (t, k) in s.triangles() {
            for (a, b) in [(k[0], k[1]), (k[1], k[2]), (k[2], k[0])] {
                edges
                    .entry((a.min(b), a.max(b)))
                    .or_insert_with(Vec::new)
                    .push(t);
            }
        }
        for ((a, b), ts) in &edges {
            if ts.len() == 1 && !(s.on_domain_edge(*a) && s.on_domain_edge(*b)) {
                eprintln!(
                    "open {:?} {:?} / {:?} {:?} in {:?}",
                    s.vertex(*a),
                    s.point(*a),
                    s.vertex(*b),
                    s.point(*b),
                    s.triangle(ts[0]),
                );
            }
        }
    }
    assert_eq!((c.open, c.over_two, c.no_area), (0, 0, 0), "{c:?}");
    assert_eq!(s.built().odd, 0, "{:?}", s.built());
    c
}

/// A slope is the drops' own triangles cut at each level they cross, every
/// vertex on the plane.
#[test]
fn a_slope() {
    let f: Drop = |p| Some(0.3 + 0.7 * p.x + 0.2 * p.y);
    let (s, _, grid) = surface(f, 12, 0.5, 0.25);
    let c = closed(&s);
    assert!(c.at_domain > 0 && c.at_cut == 0, "{c:?}");
    assert!(every_vertex_true(&s, f, &grid) > 0);
    for n in 0..s.nodes() {
        let p = s.point(n).unwrap();
        assert!((p.z - f(p.truncate()).unwrap()).abs() < 1e-9, "{p}");
    }
}

/// A slope whose left half is given as plain triangles: each of those is one
/// triangle from drop to drop, but beside the half cut at the levels, where
/// it has that half's level vertices on the side they share; the mesh is
/// closed, every vertex is on the plane, and it has far fewer vertices than
/// the same slope cut at the levels all over.
#[test]
fn plain_triangles_are_left_whole_and_meet_those_cut_at_the_levels() {
    let f: Drop = |p| Some(0.3 + 0.7 * p.x + 0.2 * p.y);
    let (n, pitch, spacing) = (12u32, 0.5, 0.125);
    let (all_cut, drops, grid) = surface(f, n, pitch, spacing);
    let triangles: Vec<(u32, [u32; 3])> = (0..grid.triangle_slots())
        .filter_map(|t| grid.slot(t).map(|c| (t, c)))
        .collect();
    let plain: Vec<bool> = triangles
        .iter()
        .map(|(_, c)| c.iter().all(|&m| m % n <= 6))
        .collect();
    let domain = vec![true; drops.len()];
    let classes = vec![0; drops.len()];
    let lattice = Lattice {
        grid: &grid,
        drops: &drops,
        classes: &classes,
        domain: &domain,
        bottom: 0.2,
        close: CLOSE,
        triangles: Some(&triangles),
        plain: Some(&plain),
        moves: None,
    };
    let s = ToolSurface::build(
        &lattice,
        spacing,
        |a, b| level_move(f, a, b),
        &Timer::default(),
    )
    .unwrap();
    closed(&s);
    for v in 0..s.nodes() {
        let p = s.point(v).unwrap();
        assert!((p.z - f(p.truncate()).unwrap()).abs() < 1e-9, "{p}");
    }
    // Left of the last plain column but one, nothing but the nodes' own
    // vertices; the plain triangles there one triangle each.
    let inner = f64::from(5u32) * pitch;
    for v in 0..s.nodes() {
        let p = s.point(v).unwrap();
        if p.x < inner - 1e-9 {
            assert!(matches!(s.vertex(v), Some(Vertex::Node(_))), "{p}");
        }
    }
    let whole = s
        .triangles()
        .filter(|(_, k)| k.iter().all(|&v| s.point(v).unwrap().x <= inner + 1e-9))
        .count();
    assert_eq!(whole, 2 * 5 * (n as usize - 1));
    assert!(
        s.nodes() < all_cut.nodes(),
        "{} of {}",
        s.nodes(),
        all_cut.nodes()
    );
}

/// A step: the wall between two lattice nodes is upright in the mesh, every
/// vertex on it where the wall is.
#[test]
fn a_step_with_an_upright_wall() {
    let f: Drop = |p| Some(if p.x < 2.2 { 4.0 } else { 0.5 });
    let (s, _, grid) = surface(f, 10, 0.5, 0.3);
    closed(&s);
    every_vertex_true(&s, f, &grid);
    let mut on_wall = 0;
    for n in 0..s.nodes() {
        if let Vertex::Level { .. } = s.vertex(n).unwrap() {
            assert!((s.point(n).unwrap().x - 2.2).abs() < 1e-9);
            on_wall += 1;
        }
    }
    // Thirteen levels up the wall, at each lattice edge across it.
    assert!(on_wall > 13 * 10, "{on_wall}");
    // Faces stand upright on the wall.
    let upright = s
        .triangles()
        .filter(|&(t, _)| s.slope(t).is_some_and(|a| a > 1.57))
        .count();
    assert!(upright > 13 * 9, "{upright}");
}

/// A round pocket: the wall all round it, closed.
#[test]
fn a_pocket() {
    let f: Drop = |p| {
        Some(if p.distance(dvec2(3.0, 3.0)) < 1.9 {
            0.2
        } else {
            2.0
        })
    };
    let (s, _, grid) = surface(f, 13, 0.5, 0.25);
    closed(&s);
    every_vertex_true(&s, f, &grid);
}

/// A dome the tool leaves: the surface goes down beside it to the Bottom, a
/// tenth under its lowest drop, that cut a ring the mesh ends at.
#[test]
fn a_dome_leaving_the_part() {
    let f: Drop = |p| {
        let r2 = p.distance_squared(dvec2(3.0, 3.0));
        (r2 < 2.3 * 2.3).then(|| 1.0 + (9.0 - r2).sqrt())
    };
    let (s, drops, grid) = surface(f, 13, 0.5, 0.25);
    let c = closed(&s);
    assert!(c.at_cut > 0 && c.at_domain == 0, "{c:?}");
    every_vertex_true(&s, f, &grid);
    // The cut is level, at the Bottom.
    let lowest = drops
        .iter()
        .copied()
        .filter(|h| h.is_finite())
        .fold(f64::INFINITY, f64::min);
    let starts: Vec<DVec3> = (0..s.nodes())
        .filter(|&n| s.starts(n))
        .map(|n| s.point(n).unwrap())
        .collect();
    assert!(starts.len() > 20);
    assert!(starts.iter().all(|p| (p.z - (lowest - 0.1)).abs() < 1e-12));
    // And it is a ring: each of its vertices on two of its edges.
    let mut degree = vec![0; s.nodes() as usize];
    let mut edges = HashMap::new();
    for (_, c) in s.triangles() {
        for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
            *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    for (&(a, b), &k) in &edges {
        if k == 1 {
            degree[a as usize] += 1;
            degree[b as usize] += 1;
        }
    }
    assert!((0..s.nodes()).all(|n| degree[n as usize] == if s.starts(n) { 2 } else { 0 }));
}

/// Each of the eight cases, one prism of each: its crossings, how many on
/// upright edges, on the bottom and on the top, as the module's table says,
/// facing from the blocked corners to the clear ones.
#[test]
fn each_case() {
    let grid = TriGrid::new(DVec2::ZERO, 1.0, 2, 2, vec![0.0; 4]).unwrap();
    let c = grid.slot(0).unwrap();
    let (zb, zt) = (1.0, 2.0);
    let (b, x, cl) = (Some(3.0), Some(1.5), Some(0.5));
    let cases: [([Option<f64>; 3], [usize; 3]); 8] = [
        ([b, b, x], [1, 0, 2]),
        ([b, b, cl], [0, 2, 2]),
        ([b, x, x], [2, 0, 2]),
        ([b, x, cl], [1, 2, 2]),
        ([b, None, None], [0, 2, 2]),
        ([x, x, x], [3, 0, 0]),
        ([x, None, x], [2, 2, 0]),
        ([cl, x, cl], [1, 2, 0]),
    ];
    for (k, (h, [up, bottom, top])) in cases.into_iter().enumerate() {
        let mut built = Built::default();
        let poly = prism(c, h, (zb, zt), &grid, &mut built).unwrap();
        assert_eq!(built.cases[k], 1, "case {k}: {built:?}");
        let count = |z: f64| {
            poly.iter()
                .filter(|q| matches!(q, Key::Level(_, _, bits) if *bits == z.to_bits()))
                .count()
        };
        let nodes = poly.iter().filter(|q| matches!(q, Key::Node(_))).count();
        assert_eq!([nodes, count(zb), count(zt)], [up, bottom, top], "case {k}");
        // Placed at the middle of each edge, it faces up and out.
        let at = |q: &Key| match *q {
            Key::Node(n) => grid.xy(n).unwrap().extend(1.5),
            Key::Level(p, r, bits) => {
                (0.5 * (grid.xy(p).unwrap() + grid.xy(r).unwrap())).extend(f64::from_bits(bits))
            }
        };
        let pts: Vec<DVec3> = poly.iter().map(at).collect();
        let mut normal = DVec3::ZERO;
        for i in 0..pts.len() {
            normal += pts[i].cross(pts[(i + 1) % pts.len()]);
        }
        assert!(
            normal.z > 0.0 || normal.truncate().length() > 0.0,
            "case {k}"
        );
    }
    // Nothing in a prism blocked all through, or clear all through.
    let mut built = Built::default();
    assert!(prism(c, [b, b, b], (zb, zt), &grid, &mut built).is_none());
    assert!(prism(c, [cl, None, cl], (zb, zt), &grid, &mut built).is_none());
}

/// A part with every case in it, each prism's triangles making one closed
/// mesh with the rest.
#[test]
fn every_case_in_one_mesh() {
    let f: Drop = |p| {
        let r = p.distance(dvec2(3.0, 3.0));
        if r > 2.6 {
            None
        } else if r < 1.0 {
            Some(1.31 + 0.02 * p.x)
        } else {
            Some(2.5 - 0.6 * r + 0.1 * p.y)
        }
    };
    let (s, _, grid) = surface(f, 13, 0.5, 0.2);
    closed(&s);
    every_vertex_true(&s, f, &grid);
    let cases = s.built().cases;
    assert!(cases.iter().all(|&k| k > 0), "{cases:?}");
}

/// A floor with a block standing on it and a slope rising from it: a foot is
/// a vertex of its own only where it is a different place from its node, at
/// the foot of the block's walls; on the slope, and where it rises from the
/// floor along a lattice line, the level move at a node's own drop goes in
/// at once and its foot is the node.
#[test]
fn feet_only_under_a_wall() {
    let f: Drop = |p| {
        Some(if p.x > 3.7 && p.y < 2.7 {
            2.0
        } else if p.y > 3.5 {
            0.5 + 0.4 * (p.y - 3.5)
        } else {
            0.5
        })
    };
    let (s, drops, grid) = surface(f, 13, 0.5, 0.25);
    closed(&s);
    every_vertex_true(&s, f, &grid);
    let built = s.built();
    let mut own = 0;
    for n in 0..s.nodes() {
        if let Vertex::Level { clear, z, .. } = s.vertex(n).unwrap()
            && drops[clear as usize] == z
        {
            own += 1;
            let p = s.point(n).unwrap();
            let at_wall = ((p.x - 3.7).abs() < 1e-9 && p.y < 2.7 + 1e-9)
                || ((p.y - 2.7).abs() < 1e-9 && p.x > 3.7 - 1e-9);
            assert!(at_wall && p.z == 0.5, "{p}");
        }
    }
    assert!(own > 0, "{built:?}");
    assert_eq!(built.feet, own + built.feet_at_node, "{built:?}");
    assert!(built.feet_at_node > 0, "{built:?}");
}

/// A node whose drop is a hair under a level, in a pit whose sides stand up
/// at once: each level move from it at that level goes in nearer the node's
/// vertex than places are resolved to, and is that vertex, so no other
/// vertex is within that of the node's, where they made a fan of slivers
/// round it, one place to a tenth of a micron.
#[test]
fn a_level_a_hair_over_a_node_is_the_node() {
    // Levels a quarter apart from a tenth under nought; the pit's floor a
    // twentieth of a micron under the level at 0.9.
    let f: Drop = |p| {
        let pit = dvec2(2.0, 2.0);
        Some(if p.x < 0.25 && p.y < 0.25 {
            0.0
        } else if p.distance(pit) < 2e-8 {
            0.9 - 5e-8
        } else {
            3.0
        })
    };
    let (s, _, grid) = surface(f, 9, 0.5, 0.25);
    closed(&s);
    let built = s.built();
    assert!(built.at_node >= 6, "{built:?}");
    // The pit's node, and nothing else within that of it.
    let pit = (0..s.nodes())
        .find(|&n| matches!(s.vertex(n), Some(Vertex::Node(m)) if grid.xy(m) == Some(dvec2(2.0, 2.0))))
        .unwrap();
    let at = s.point(pit).unwrap();
    for n in (0..s.nodes()).filter(|&n| n != pit) {
        let p = s.point(n).unwrap();
        assert!(
            p.distance(at) > CLOSE,
            "{:?} at {p}, by the pit's {at}",
            s.vertex(n)
        );
    }
}

/// Built twice, the same mesh, vertex for vertex.
#[test]
fn the_same_mesh_every_time() {
    let f: Drop = |p| {
        Some(if p.x + 0.3 * p.y < 2.0 {
            3.0
        } else {
            0.1 * p.y
        })
    };
    let (a, _, _) = surface(f, 9, 0.5, 0.3);
    let (b, _, _) = surface(f, 9, 0.5, 0.3);
    assert_eq!(a.points, b.points);
    assert_eq!(a.corners, b.corners);
}

/// Whether `t` joins `v` to a vertex other than `ring`'s neighbours of it.
fn joined_across(ring: &[u32], t: &[[u32; 3]], v: u32) -> bool {
    let i = ring.iter().position(|&n| n == v).unwrap();
    let k = ring.len();
    let near = [ring[(i + k - 1) % k], v, ring[(i + 1) % k]];
    t.iter()
        .any(|c| c.contains(&v) && c.iter().any(|n| !near.contains(n)))
}

/// The smallest corner of any of `t`, its vertices at `p`.
fn worst(t: &[[u32; 3]], p: &[DVec3]) -> f64 {
    t.iter()
        .map(|c| smallest_corner(c.map(|n| p[n as usize])))
        .fold(f64::INFINITY, f64::min)
}

/// A polygon with a vertex almost on the line between its two neighbours
/// along a level, the corner there 179 degrees, four and five cornered, is
/// cut so that vertex is joined across it, not left between two slivers;
/// and the cut is the one whose smallest corner is largest.
#[test]
fn a_vertex_almost_on_a_line_is_joined_across() {
    let none = |_| 0;
    // Four corners: 1 a hair off the level line from 0 to 2, rising away.
    let p = [
        dvec3(0.0, 0.0, 1.0),
        dvec3(0.5, 0.004, 1.0),
        dvec3(1.0, 0.0, 1.0),
        dvec3(0.5, 0.3, 1.4),
    ];
    let ring = [0, 1, 2, 3];
    let t = cut(&ring, none, |_| false, |n| p[n as usize]);
    assert_eq!(t.len(), 2);
    assert!(joined_across(&ring, &t, 1), "{t:?}");
    assert!(worst(&t, &p) > 10f64.to_radians(), "{t:?}");
    // Five corners: 1 again, and a wall rising from the level beyond it.
    let p = [
        dvec3(0.0, 0.0, 2.0),
        dvec3(0.4, 0.003, 2.0),
        dvec3(0.9, 0.0, 2.0),
        dvec3(0.9, 0.0, 2.25),
        dvec3(0.2, 0.35, 2.25),
    ];
    let ring = [0, 1, 2, 3, 4];
    let t = cut(&ring, none, |_| false, |n| p[n as usize]);
    assert_eq!(t.len(), 3);
    assert!(joined_across(&ring, &t, 1), "{t:?}");
    // Every cut of five, tried: none has a larger smallest corner.
    let cuts: [[[u32; 3]; 3]; 5] = [
        [[0, 1, 2], [0, 2, 3], [0, 3, 4]],
        [[1, 2, 3], [1, 3, 4], [1, 4, 0]],
        [[2, 3, 4], [2, 4, 0], [2, 0, 1]],
        [[3, 4, 0], [3, 0, 1], [3, 1, 2]],
        [[4, 0, 1], [4, 1, 2], [4, 2, 3]],
    ];
    let best = cuts.iter().map(|c| worst(c, &p)).fold(0.0, f64::max);
    assert_eq!(worst(&t, &p), best);
}

/// A triangle whose three vertices lie in one face of the prism is never
/// taken where another cut has none, however well shaped: a foot's corner,
/// along the floor to it and up the wall from it, is not cut off in the
/// upright face. In a mesh with feet, no triangle has its three vertices in
/// one upright face over a lattice edge.
#[test]
fn a_foot_is_never_cut_off_in_its_upright_face() {
    // 0 a node on the floor, 1 the foot of the wall, 2 up the wall over the
    // same lattice edge: the corner at 1 is square, the other cuts thin.
    let p = [
        dvec3(0.0, 0.0, 1.0),
        dvec3(0.5, 0.0, 1.0),
        dvec3(0.5, 0.0, 1.5),
        dvec3(0.45, 0.6, 1.5),
        dvec3(-0.05, 0.6, 1.0),
    ];
    let wall = 1;
    let faces = |n: u32| match n {
        0..=2 => wall,
        _ => 1 << 2,
    };
    let ring = [0, 1, 2, 3, 4];
    let t = cut(&ring, faces, |_| false, |n| p[n as usize]);
    assert!(
        !t.iter().any(|c| [0, 1, 2].iter().all(|n| c.contains(n))),
        "{t:?}"
    );
    // Without the faces, it would be the best shaped.
    let free = cut(&ring, |_| 0, |_| false, |n| p[n as usize]);
    assert!(
        free.iter().any(|c| [0, 1, 2].iter().all(|n| c.contains(n))),
        "{free:?}"
    );

    let f: Drop = |p| {
        Some(if p.x > 3.7 && p.y < 2.7 {
            2.0
        } else if p.y > 3.5 {
            0.5 + 0.4 * (p.y - 3.5)
        } else {
            0.5
        })
    };
    let (s, drops, _) = surface(f, 13, 0.5, 0.25);
    closed(&s);
    let foot = |n: u32| matches!(s.vertex(n), Some(Vertex::Level { clear, z, .. }) if drops[clear as usize] == z);
    let ends = |n: u32| match s.vertex(n).unwrap() {
        Vertex::Node(m) => (m, m),
        Vertex::Level { clear, blocked, .. } => (clear.min(blocked), clear.max(blocked)),
    };
    let mut feet = 0;
    for (_, c) in s.triangles() {
        let e = c.map(ends);
        feet += usize::from(c.iter().any(|&n| foot(n)));
        // One lattice edge holding all three: each end one of its two ends.
        let lattice: Vec<u32> = e.iter().flat_map(|&(a, b)| [a, b]).collect();
        let mut distinct = lattice.clone();
        distinct.sort_unstable();
        distinct.dedup();
        let one_edge = distinct.len() <= 2
            && e.iter()
                .all(|&(a, b)| distinct.contains(&a) && distinct.contains(&b));
        assert!(!one_edge, "{c:?} {e:?}");
    }
    assert!(feet > 0);
}

/// A cell at a wall's foot, its lowest prism one blocked corner, the wall's
/// node, and two crossed, floor nodes F and G: round it F, the foot C on the
/// lattice edge to the wall's node, Wa up the wall over that edge, W up the
/// wall over the other, the foot C' on it, and G. The crease runs from C to
/// C': it is an edge, and no triangle has corners on both the floor, F and G,
/// and the wall, Wa and W, as one from F to W would be a way through the
/// corner shorter than the surface. Without the feet, the best-shaped cut
/// joins F to W.
#[test]
fn a_crease_between_two_feet_is_kept() {
    let p = [
        dvec3(2.3333, 0.0, 0.0),
        dvec3(2.2124, 0.0, 0.0),
        dvec3(2.2042, 0.0, 0.1567),
        dvec3(2.2042, 0.0375, 0.1567),
        dvec3(2.2124, 0.0457, 0.0),
        dvec3(2.3333, 0.1667, 0.0),
    ];
    // Upright faces over the wall's node to F (bit 0), F to G (1) and G to
    // the wall's node (2); the top (bit 4).
    let faces = |n: u32| -> Faces {
        match n {
            0 => 0b11,
            1 => 0b1,
            2 => 0b1 | 1 << 4,
            3 => 0b100 | 1 << 4,
            4 => 0b100,
            _ => 0b110,
        }
    };
    let feet = |n: u32| n == 1 || n == 4;
    let ring = [0, 1, 2, 3, 4, 5];
    let t = cut(&ring, faces, feet, |n| p[n as usize]);
    assert_eq!(t.len(), 4);
    assert!(t.iter().any(|c| c.contains(&1) && c.contains(&4)), "{t:?}");
    for c in &t {
        let floor = c.iter().any(|n| [0, 5].contains(n));
        let wall = c.iter().any(|n| [2, 3].contains(n));
        assert!(!(floor && wall), "{c:?} of {t:?}");
    }
    let free = cut(&ring, faces, |_| false, |n| p[n as usize]);
    assert!(
        free.iter().any(|c| c.contains(&0) && c.contains(&3)),
        "{free:?}"
    );
}

/// Ways of cutting that are equally well shaped are decided by the vertices'
/// numbers, not by where the polygon's list starts; and the same surface and
/// ground built twice are the same, triangle for triangle.
#[test]
fn the_same_cut_every_time() {
    let p = [
        dvec3(0.0, 0.0, 0.0),
        dvec3(1.0, 0.0, 0.0),
        dvec3(1.0, 1.0, 0.0),
        dvec3(0.0, 1.0, 0.0),
    ];
    let mut ring = vec![2, 3, 0, 1];
    let first = cut(&ring, |_| 0, |_| false, |n| p[n as usize]);
    for _ in 0..4 {
        ring.rotate_left(1);
        assert_eq!(cut(&ring, |_| 0, |_| false, |n| p[n as usize]), first);
    }
    let f: Drop = |p| {
        let r = p.distance(dvec2(3.0, 3.0));
        if r > 2.6 {
            None
        } else if r < 1.0 {
            Some(1.31 + 0.02 * p.x)
        } else {
            Some(2.5 - 0.6 * r + 0.1 * p.y)
        }
    };
    let (a, _, _) = surface(f, 13, 0.5, 0.2);
    let (b, _, _) = surface(f, 13, 0.5, 0.2);
    assert_eq!(a.points, b.points);
    assert_eq!(a.corners, b.corners);
    let ga = a
        .ground_and_flank(&a.class, |c| c == 0, 9, |_| None, &Timer::default())
        .0;
    let gb = b
        .ground_and_flank(&b.class, |c| c == 0, 9, |_| None, &Timer::default())
        .0;
    assert_eq!(
        ga.triangles().collect::<Vec<_>>(),
        gb.triangles().collect::<Vec<_>>()
    );
}

#[test]
fn a_level_is_found_below_or_at_a_place() {
    for base in [0.0, -1.3, 0.7] {
        for z in [-3.7, -0.25, 0.0, 0.25, 1.0, 2.6, 1e3] {
            let k = floor_level(z, (base, 0.25));
            assert!(
                level(k, (base, 0.25)) <= z && z < level(k + 1, (base, 0.25)),
                "{z}"
            );
        }
    }
    let _ = dvec3(0.0, 0.0, 0.0);
}

/// A node's class by its place, and a level vertex's by its own.
type Classes = (fn(DVec2) -> u32, fn(DVec3) -> u32);

/// The surface over `f` as [`surface`] makes it, but each node of the class
/// `node` says at its place and each level vertex of the class `entry` says
/// at its own.
fn classed(f: Drop, (node, entry): Classes, (n, pitch, spacing): (u32, f64, f64)) -> ToolSurface {
    let grid = TriGrid::new(DVec2::ZERO, pitch, n, n, vec![0.0; (n * n) as usize]).unwrap();
    let drops: Vec<f64> = (0..grid.nodes())
        .map(|m| f(grid.xy(m).unwrap()).unwrap_or(f64::NAN))
        .collect();
    let classes: Vec<u32> = (0..grid.nodes())
        .map(|m| node(grid.xy(m).unwrap()))
        .collect();
    let domain = vec![true; drops.len()];
    let lowest = drops
        .iter()
        .copied()
        .filter(|h| h.is_finite())
        .fold(f64::INFINITY, f64::min);
    let lattice = Lattice {
        grid: &grid,
        drops: &drops,
        classes: &classes,
        domain: &domain,
        bottom: lowest - 0.1,
        close: CLOSE,
        triangles: None,
        plain: None,
        moves: None,
    };
    ToolSurface::build(
        &lattice,
        spacing,
        |a, b| match level_move(f, a, b) {
            Crossing::At { t, .. } => Crossing::At {
                t,
                class: entry(a.lerp(b, t)),
            },
            other => other,
        },
        &Timer::default(),
    )
    .unwrap()
}

/// Where the class changes along `change`, by halving on what each
/// measurement finds: the last place found of the ground end's class.
fn change_at(f: Drop, (node, entry): Classes, change: &Change) -> Option<DVec3> {
    let probe = |s: f64| match change.along.at(s) {
        Probe::Drop(p) => f(p).map(|z| (p.extend(z), node(p))),
        Probe::Level(a, b) => match level_move(f, a, b) {
            Crossing::At { t, .. } => Some((a.lerp(b, t), entry(a.lerp(b, t)))),
            _ => None,
        },
    };
    let (mut lo, mut hi, mut found) = (0.0, 1.0, None);
    for _ in 0..64 {
        let m = 0.5 * (lo + hi);
        match probe(m) {
            Some((q, c)) if c == change.ground.2 => {
                (lo, found) = (m, Some(q));
            }
            _ => hi = m,
        }
    }
    found
}

/// Its sides of one triangle, each once.
fn open_sides(m: &SurfaceMesh) -> Vec<(u32, u32)> {
    let mut sides = HashMap::new();
    for (_, c) in m.triangles() {
        for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
            *sides.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    sides
        .into_iter()
        .filter(|&(_, k)| k == 1)
        .map(|(s, _)| s)
        .collect()
}

/// A slope whose class changes at a line across it: the ground ends on that
/// line, one piece, its edge one open chain of crossings along the line.
#[test]
fn a_slope_ends_where_its_class_changes() {
    let f: Drop = |p| Some(0.3 + 0.7 * p.x + 0.2 * p.y);
    let classes: Classes = (|p| u32::from(p.x < 2.1), |p| u32::from(p.x < 2.1));
    let s = classed(f, classes, (12, 0.5, 0.25));
    let g = s
        .ground_and_flank(
            &s.class,
            |c| c == 0,
            9,
            |ch| change_at(f, classes, ch),
            &Timer::default(),
        )
        .0;
    assert_eq!(g.bands(), 1);
    for (_, c) in g.triangles() {
        for n in c {
            let p = g.point(n).unwrap();
            assert!(p.x > 2.1 - 1e-9, "{p}");
            assert!((p.z - f(p.truncate()).unwrap()).abs() < 1e-9, "{p}");
            if g.origin(n) == Some(Origin::Border) {
                assert!((p.x - 2.1).abs() < 1e-9, "{p}");
                assert_eq!(g.class(n), Some(1));
            }
        }
    }
    let chains = g.edges(0);
    assert_eq!(chains.len(), 1, "{chains:?}");
    assert!(!chains[0].closed);
    // The chain runs along the line from one side of the lattice to the
    // other.
    let ys: Vec<f64> = chains[0]
        .cuts
        .iter()
        .map(|&n| g.point(n).unwrap().y)
        .collect();
    assert!(ys.iter().copied().fold(f64::INFINITY, f64::min) < 1e-9);
    assert!(ys.iter().copied().fold(0.0, f64::max) > 5.5 - 1e-9);
    // Its sides of one triangle along the line are the chain's.
    let along = open_sides(&g)
        .into_iter()
        .filter(|&(a, b)| {
            g.origin(a) == Some(Origin::Border) && g.origin(b) == Some(Origin::Border)
        })
        .count();
    assert_eq!(along, chains[0].cuts.len() - 1);
}

/// A pocket whose floor is not ground and whose wall is: the ground ends at
/// the wall's foot, a closed ring at the floor's height, and seen from above
/// the floor has nothing over it, the top the top.
#[test]
fn a_pocket_ends_at_its_walls_foot() {
    let f: Drop = |p| {
        Some(if p.distance(dvec2(3.0, 3.0)) < 1.9 {
            0.2
        } else {
            2.0
        })
    };
    let classes: Classes = (|p| u32::from(p.distance(dvec2(3.0, 3.0)) < 1.9), |_| 0);
    let s = classed(f, classes, (13, 0.5, 0.25));
    let g = s
        .ground_and_flank(
            &s.class,
            |c| c == 0,
            9,
            |ch| change_at(f, classes, ch),
            &Timer::default(),
        )
        .0;
    assert_eq!(g.bands(), 1);
    let chains = g.edges(0);
    assert_eq!(chains.len(), 1, "{chains:?}");
    assert!(chains[0].closed);
    assert!(chains[0].cuts.len() > 20);
    for &n in &chains[0].cuts {
        let p = g.point(n).unwrap();
        assert!((p.z - 0.2).abs() < 1e-9, "{p}");
        assert!(
            (p.truncate().distance(dvec2(3.0, 3.0)) - 1.9).abs() < 1e-9,
            "{p}"
        );
        assert_eq!(g.class(n), Some(1));
    }
    // Every side of one triangle is the ring's or on the lattice's edge.
    let border = |n: u32| g.origin(n) == Some(Origin::Border);
    let rim = |n: u32| {
        let p = g.point(n).unwrap();
        p.x < 1e-9 || p.y < 1e-9 || p.x > 6.0 - 1e-9 || p.y > 6.0 - 1e-9
    };
    for (a, b) in open_sides(&g) {
        assert!((border(a) && border(b)) || (rim(a) && rim(b)), "{a} {b}");
    }
    let grid = TriGrid::new(DVec2::ZERO, 0.5, 13, 13, vec![0.0; 169]).unwrap();
    let above = g.overhead(&grid);
    assert_eq!(above.height_at(dvec2(3.1, 2.9)), None);
    assert_eq!(above.height_at(dvec2(0.6, 0.4)), Some(2.0));
}

/// A dome the tool leaves, all of it ground: the ground's edge is the cut at
/// the Bottom, one closed ring, each node of it what lies past it, off the
/// part.
#[test]
fn a_dome_ends_at_the_bottom() {
    let f: Drop = |p| {
        let r2 = p.distance_squared(dvec2(3.0, 3.0));
        (r2 < 2.3 * 2.3).then(|| 1.0 + (9.0 - r2).sqrt())
    };
    let (s, _, _) = surface(f, 13, 0.5, 0.25);
    let g = s
        .ground_and_flank(&s.class, |c| c == 0, 9, |_| None, &Timer::default())
        .0;
    assert_eq!(g.bands(), 1);
    let chains = g.edges(0);
    assert_eq!(chains.len(), 1);
    assert!(chains[0].closed);
    let starts = (0..s.nodes()).filter(|&n| s.starts(n)).count();
    assert_eq!(chains[0].cuts.len(), starts);
    assert!(
        chains[0]
            .cuts
            .iter()
            .all(|&n| s.starts(n) && g.class(n) == Some(9))
    );
    // Every vertex of the surface is the ground's, by the same number.
    assert_eq!(g.nodes(), s.nodes());
    assert_eq!(g.triangles().count(), s.triangles().count());
}

/// A lattice given fewer classes than its grid has nodes is refused, saying
/// how many of each it was given, not built with the missing ones read as
/// class nought.
#[test]
fn a_lattice_short_of_classes_is_refused() {
    let grid = TriGrid::new(DVec2::ZERO, 1.0, 3, 3, vec![0.0; 9]).unwrap();
    let drops = vec![0.0; 9];
    let domain = vec![true; 9];
    let classes = vec![0; 8];
    let lattice = Lattice {
        grid: &grid,
        drops: &drops,
        classes: &classes,
        domain: &domain,
        bottom: -1.0,
        close: CLOSE,
        triangles: None,
        plain: None,
        moves: None,
    };
    let refused =
        ToolSurface::build(&lattice, 1.0, |_, _| Crossing::Never, &Timer::default()).unwrap_err();
    assert_eq!(
        refused,
        Mismatch {
            nodes: 9,
            drops: 9,
            classes: 8,
            domain: 9
        }
    );
}
