use super::*;
use camcraft_geom::mesh::TriMesh;
use camcraft_toolpath::cutter::dropcutter::DropCutter;
use camcraft_toolpath::cutter::surfaces::PartSurfaces;
use camcraft_toolpath::path::toolpath::MoveRole;
use camcraft_toolpath::testing::{ball, disc};
use glam::{DVec3, dvec2, dvec3};

/// A stepover of 0.8 at a tolerance of 0.05, down to a Bottom below
/// everything, the grain along X, the split 22.5°.
fn params() -> GrainFinishParams {
    GrainFinishParams {
        stepover: 0.8,
        tolerance: 0.05,
        bottom: -10.0,
        ..Default::default()
    }
}

/// The surface `height` of the place over the square `half` either way of
/// the origin, `n` cells a side, as triangles.
fn field(height: impl Fn(f64, f64) -> f64, half: f64, n: u32) -> TriMesh {
    let at = |i: u32| -half + 2.0 * half * f64::from(i) / f64::from(n);
    let mut v = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            let (x, y) = (at(i), at(j));
            v.push(dvec3(x, y, height(x, y)));
        }
    }
    let id = |i: u32, j: u32| j * (n + 1) + i;
    let mut t = Vec::new();
    for j in 0..n {
        for i in 0..n {
            t.push([id(i, j), id(i + 1, j), id(i + 1, j + 1)]);
            t.push([id(i, j), id(i + 1, j + 1), id(i, j + 1)]);
        }
    }
    TriMesh::new(v, t).unwrap()
}

/// `a` to `b`, smoothly: nought below `a`, one above `b`.
fn step(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A round dish: a level floor 8 across the middle, a wall up 6 to 11 out,
/// and a level rim beyond.
fn dish() -> TriMesh {
    field(|x, y| 6.0 * step(8.0, 11.0, x.hypot(y)), 24.0, 192)
}

/// The grain finish of `mesh` with a 2 mm ball over `area`.
fn finished(
    mesh: &TriMesh,
    area: &Region,
    p: &GrainFinishParams,
) -> (RatedPath, GrainFinishReport) {
    let part = PartSurfaces::whole(DropCutter::new(mesh));
    let seat = part.under(&ball(1.0)).unwrap();
    grain_finish(&seat, area, p).unwrap()
}

/// The cut moves of `path`, each from where it starts.
fn cuts(path: &RatedPath) -> Vec<(DVec3, DVec3)> {
    let mut at = path.moves()[0].to;
    let mut out = Vec::new();
    for m in path.moves() {
        if m.role == MoveRole::Cut {
            out.push((at, m.to));
        }
        at = m.to;
    }
    out
}

/// In a round dish the floor and the rim are cut by lines along the grain,
/// a stepover times the split's cosine apart seen from above, and the wall
/// between by one ring's spiral after them; on one thread and on eight the
/// same.
#[test]
fn a_dish_is_lines_then_one_ring() {
    let mesh = dish();
    let p = params();
    let (path, report) =
        camcraft_toolpath::threads::same_on_one_and_eight(|| finished(&mesh, &disc(16.0), &p));
    assert_eq!(report.refused, None);
    assert_eq!(report.rings.len(), 1, "{report:?}");
    assert!(report.lines.passes > 0);
    // On the floor, level moves run along X; their rows are the spacing apart.
    let floor: Vec<(DVec3, DVec3)> = cuts(&path)
        .into_iter()
        .filter(|(a, b)| a.truncate().length() < 6.0 && b.truncate().length() < 6.0)
        .filter(|(a, b)| a.distance(*b) > 0.2)
        .collect();
    assert!(!floor.is_empty());
    assert!(
        floor.iter().all(|(a, b)| (a.y - b.y).abs() < 1e-9),
        "not along X"
    );
    let mut rows: Vec<f64> = floor.iter().map(|(a, _)| a.y).collect();
    rows.sort_by(f64::total_cmp);
    rows.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let spacing = p.stepover * p.split.cos();
    for w in rows.windows(2) {
        assert!(
            (w[1] - w[0] - spacing).abs() < 1e-6,
            "{} apart",
            w[1] - w[0]
        );
    }
    // The lines come first: the last cut is the ring's.
    let last = path.moves().last().unwrap().to;
    assert!(last.truncate().length() > 8.0, "{last}");
}

/// A cone standing 3 high and 3 out from a level plate, its top too small to
/// cut lines across: steep all over, going round nothing, it is the lines',
/// and there is no ring.
#[test]
fn a_knoll_is_the_lines() {
    let mesh = field(|x, y| (3.0 - x.hypot(y)).max(0.0), 24.0, 192);
    let (path, report) = finished(&mesh, &disc(12.0), &params());
    assert_eq!(report.refused, None);
    assert_eq!(report.knolls, 1, "{report:?}");
    assert!(report.rings.is_empty());
    // Lines run over it.
    assert!(
        cuts(&path)
            .iter()
            .any(|(a, b)| a.z > 1.0 && b.z > 1.0 && a.truncate().length() < 3.0),
        "nothing cut over the knoll"
    );
}

/// A bank across the area from one edge to the other is steep ground that is
/// no ring: refused, saying where, and nothing is cut.
#[test]
fn a_bank_across_is_refused() {
    let mesh = field(|x, _| 4.0 * step(-2.0, 2.0, x), 24.0, 192);
    let area = Region::rectangle(dvec2(-10.0, -10.0), dvec2(10.0, 10.0));
    let (path, report) = finished(&mesh, &area, &params());
    assert!(path.moves().is_empty());
    let Some(refused) = report.refused else {
        panic!("{report:?}");
    };
    let Refused::NotRing {
        within: (lo, hi),
        edges,
        split,
        ..
    } = refused
    else {
        panic!("{refused:?}");
    };
    assert_eq!(edges, 1);
    assert!((split - 22.5).abs() < 1e-9);
    assert!(lo.x > -3.0 && hi.x < 3.0, "{lo} to {hi}");
    assert!(
        refused.to_string().contains("another split angle"),
        "{refused}"
    );
}

/// Over a bowl whose slope rises evenly with the distance from its middle,
/// the split's edge is a circle: a level line of the slope, round to a small
/// share of the grid's pitch, with no step of the grid's in it.
#[test]
fn the_split_is_a_level_line_of_the_slope() {
    // A slope of 0.05 a millimetre out: 22.5° on the part at 8.28 out, the
    // ball's centre in from there by its radius times the slope's sine.
    let mesh = field(|x, y| 0.025 * (x * x + y * y), 24.0, 384);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(1.0)).unwrap();
    let p = params();
    let gentle = slope::gentler_than(
        &seat,
        &disc(14.0),
        p.stepover,
        p.split,
        p.max_nodes,
        &Watch::default(),
    )
    .unwrap();
    let edge = gentle
        .rings()
        .iter()
        .find(|r| r.points().iter().all(|q| q.length() < 12.0))
        .unwrap();
    let r: Vec<f64> = edge.points().iter().map(|q| q.length()).collect();
    let (lo, hi) = r
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
    let pitch = crate::strategy::field::pitch(p.stepover, 1.0);
    assert!(hi - lo < 0.1 * pitch, "{lo} to {hi}, pitch {pitch}");
    let expected = p.split.tan() / 0.05 - p.split.sin();
    assert!(
        (0.5 * (lo + hi) - expected).abs() < 0.05,
        "{lo} to {hi}, not {expected}"
    );
}

/// A dish with a sharp inside corner, its wall rising at 72° from a level
/// floor and rounding over to a level rim:
/// the split's edge runs on the floor beside the corner, where the ring's
/// ground is cut along it. Its turn along the edge is one even turn: no
/// sharp turn and nowhere going back round its middle, where the ground's
/// border used to run out along a lattice edge and back.
#[test]
fn a_ring_along_a_sharp_corner_turns_evenly() {
    let wall =
        |r: f64| 6.0 * (std::f64::consts::FRAC_PI_2 * ((r - 10.0) / 3.0).clamp(0.0, 1.0)).sin();
    let mesh = field(|x, y| wall(x.hypot(y)), 24.0, 192);
    let (_, report) = finished(&mesh, &disc(16.0), &params());
    assert_eq!(report.refused, None);
    assert!(!report.rings.is_empty(), "{report:?}");
    for ring in &report.rings {
        assert!(!ring.spirals.is_empty(), "{ring:?}");
        for s in &ring.spirals {
            assert_eq!((s.sharp, s.backward), (0, 0), "{ring:?}");
        }
    }
}
