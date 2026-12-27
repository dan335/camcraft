use camcraft_geom::synthetic;
use camcraft_toolpath::cutter::dropcutter::DropCutter;
use camcraft_toolpath::cutter::surfaces::PartSurfaces;
use camcraft_toolpath::testing::{ball, flat};
use glam::dvec2;

use super::*;

/// Seeded every millimetre, to 0.01 mm.
fn params() -> LayParams {
    LayParams {
        seed: 1.0,
        tolerance: 0.01,
        max_cut_step: 0.5,
    }
}

#[test]
fn a_long_line_sampled_in_stretches_is_the_line_sampled_whole() {
    let mesh = synthetic::uv_sphere(10.0, 40, 60);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(2.0)).unwrap();
    // A spiral of many short segments, out past the sphere's edge.
    let points: Vec<DVec2> = (0..3000)
        .map(|i| {
            let a = f64::from(i) * 0.02;
            dvec2(a.cos(), a.sin()) * (0.5 + a * 0.3)
        })
        .collect();
    let (mut whole, mut parts) = (LayReport::default(), LayReport::default());
    let one = sweep_polyline(&seat, &points, false, &params(), &mut whole);
    let many = sweep_open_polyline(&seat, &points, &params(), &mut parts);
    assert!(!one.is_empty());
    assert_eq!(one.len(), many.len());
    for (a, b) in one.iter().zip(&many) {
        assert_eq!(a.points.len(), b.points.len());
        for (p, q) in a.points.iter().zip(&b.points) {
            assert!(p.distance(*q) < 1e-9, "{p} {q}");
        }
    }
}

/// A floor at Z0 with ribs 0.2 mm wide and 1 mm high standing across X at
/// each of `at`.
fn floor_with_ribs(at: &[f64]) -> camcraft_geom::mesh::TriMesh {
    let floor = synthetic::plane(0.0, 20.0);
    let ribs: Vec<_> = at
        .iter()
        .map(|&x| {
            synthetic::cuboid(
                glam::dvec3(x - 0.1, -10.0, 0.0),
                glam::dvec3(x + 0.1, 10.0, 1.0),
            )
        })
        .collect();
    let mut all = vec![&floor];
    all.extend(ribs.iter());
    camcraft_geom::mesh::TriMesh::merged(&all).unwrap()
}

/// What a line laid over `mesh` with a flat 1 mm across, its first seed
/// 4 mm long, from (0, 0) to (4, 0), keeps: every span of it shown to keep
/// out of the part, and how many points it took.
fn laid_over(mesh: &camcraft_geom::mesh::TriMesh) -> usize {
    let part = PartSurfaces::whole(DropCutter::new(mesh));
    let seat = part.under(&flat(0.5)).unwrap();
    let tolerance = 0.01;
    let params = LayParams {
        seed: 4.0,
        tolerance,
        max_cut_step: 0.5,
    };
    let mut report = LayReport::default();
    let runs = sweep_polyline(
        &seat,
        &[dvec2(0.0, 0.0), dvec2(4.0, 0.0)],
        false,
        &params,
        &mut report,
    );
    let keep = KeepOut::new(&seat, tolerance);
    for w in runs.iter().flat_map(|r| r.points.windows(2)) {
        if let [a, b] = *w {
            assert!(keep.clear(a, b), "{a} to {b} goes into the part");
        }
    }
    assert_eq!(report.not_clear, 0, "{report:?}");
    runs.iter().map(|r| r.points.len()).sum()
}

/// A span whose middle lies on the chord can still go into the part: a rib
/// near one end of it, or one either side of its middle, which the middle
/// alone never sees. Each span is kept only where the tool along it keeps
/// out of the part, so the line is split there, and goes over them.
#[test]
fn a_span_is_kept_only_where_it_keeps_out_of_the_part() {
    // Nothing in the way: the seed alone.
    assert_eq!(laid_over(&synthetic::plane(0.0, 20.0)), 2);
    // A rib near one end, the middle's drop well clear of it.
    assert!(laid_over(&floor_with_ribs(&[3.3])) > 2);
    // One either side of the middle.
    assert!(laid_over(&floor_with_ribs(&[1.0, 3.0])) > 2);
}
