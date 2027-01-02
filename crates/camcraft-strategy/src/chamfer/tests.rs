use super::*;
use camcraft_toolpath::path::toolpath::{MoveKind, MoveRole};
use glam::{dvec2, dvec3};

/// A square 10 mm across about the origin at height `z`, anticlockwise.
fn square(z: f64) -> Curve {
    let corners = [(5.0, -5.0), (5.0, 5.0), (-5.0, 5.0), (-5.0, -5.0)];
    Curve {
        start: dvec3(-5.0, -5.0, z),
        pieces: corners
            .iter()
            .map(|&(x, y)| Piece::Line { to: dvec3(x, y, z) })
            .collect(),
    }
}

/// A 6 mm 90° V-bit, chamfering 1 mm wide with its tip half a millimetre
/// below the chamfer.
fn params() -> ChamferParams<'static> {
    ChamferParams {
        tip: 0.0,
        radius: 3.0,
        rise: 1.0,
        width: 1.0,
        tip_offset: 0.5,
        overlap: 0.0,
        lead: 0.6,
        preserve_order: false,
        kept_on_right: true,
        tolerance: 0.01,
        lift: None,
        walls: None,
    }
}

/// How far `p` is outside the square, seen from above: negative inside.
fn outside(p: DVec2) -> f64 {
    let q = p.abs() - DVec2::splat(5.0);
    q.max(DVec2::ZERO).length() + q.x.max(q.y).min(0.0)
}

/// The square's top edge, the part inside it: the tool runs round it outside,
/// its axis half a millimetre out (the tip offset along a 45° flank), its tip
/// 1.5 mm down (the width's depth and the tip offset), the corners rolled
/// round as arcs, climbing: the part on its right, so clockwise.
#[test]
fn a_sharp_edge_is_chamfered_from_beside_it() {
    let edge = ChamferEdge {
        curve: square(0.0),
        part_on_left: true,
    };
    let (path, report) = chamfer(&[edge], &params()).unwrap();
    assert_eq!((report.edges, report.closed, report.passes), (1, 1, 1));
    assert!((report.depth - 1.5).abs() < 1e-12);
    let cuts: Vec<_> = path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut)
        .collect();
    let arcs = cuts
        .iter()
        .filter(|m| matches!(m.kind, MoveKind::Arc(_)))
        .count();
    assert_eq!(arcs, 4, "each corner rolled round");
    for m in &cuts {
        assert!((m.to.z + 1.5).abs() < 1e-9, "{}", m.to);
    }
    // All but the lead off it are half a millimetre out.
    for m in &cuts[..cuts.len() - 1] {
        assert!((outside(m.to.truncate()) - 0.5).abs() < 1e-6, "{}", m.to);
    }
    // Onto it and off it square to it, from the waste, a lead's length out.
    let first = path.moves().first().unwrap().to;
    let last = cuts.last().unwrap().to;
    assert!((outside(first.truncate()) - 1.1).abs() < 1e-6, "{first}");
    assert!((outside(last.truncate()) - 1.1).abs() < 1e-6, "{last}");
    // Clockwise, with the part on its right.
    let pts: Vec<DVec3> = cuts.iter().map(|m| m.to).collect();
    let area: f64 = pts
        .windows(2)
        .map(|w| w[0].truncate().perp_dot(w[1].truncate()))
        .sum();
    assert!(area < 0.0, "clockwise");
    // Conventional, the other way.
    let p = ChamferParams {
        kept_on_right: false,
        ..params()
    };
    let edge = ChamferEdge {
        curve: square(0.0),
        part_on_left: true,
    };
    let (other, _) = chamfer(&[edge], &p).unwrap();
    let pts: Vec<DVec3> = other
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut)
        .map(|m| m.to)
        .collect();
    let area: f64 = pts
        .windows(2)
        .map(|w| w[0].truncate().perp_dot(w[1].truncate()))
        .sum();
    assert!(area > 0.0, "anticlockwise");
}

/// A pocket's rim, the part outside the loop: the tool runs inside it.
#[test]
fn a_rim_is_chamfered_from_inside_the_pocket() {
    let edge = ChamferEdge {
        curve: square(0.0),
        part_on_left: false,
    };
    let (path, _) = chamfer(&[edge], &params()).unwrap();
    let cuts: Vec<_> = path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut)
        .collect();
    for m in &cuts[..cuts.len() - 1] {
        let d = -outside(m.to.truncate());
        assert!(d >= 0.5 - 1e-6, "{} is {d} inside", m.to);
    }
}

/// What the chamfer means to leave, its bevel: the flank's line across from
/// the edge on the part's side, the width in at the edge's height and the
/// width down at the edge; nothing on the other side or past the flank's
/// reach.
#[test]
fn the_bevel_is_the_chamfer_asked_and_only_on_the_part() {
    let edge = ChamferEdge {
        curve: square(10.0),
        part_on_left: true,
    };
    let b = bevel(&edge, &params().bevel_asked());
    assert!((b.reach - 2.5).abs() < 1e-12);
    for (d, z) in [(0.0, 9.0), (0.25, 9.25), (1.0, 10.0), (2.0, 11.0)] {
        let h = b.height_at(dvec2(5.0 - d, 1.0)).unwrap();
        assert!((h - z).abs() < 1e-9, "{d}: {h}");
    }
    assert_eq!(b.height_at(dvec2(5.2, 1.0)), None, "outside the part");
    assert_eq!(b.height_at(dvec2(2.4, 1.0)), None, "past the reach");
    // Run the other way round, the part on its right, it is the same chamfer.
    let reversed = ChamferEdge {
        curve: square(10.0).reversed(),
        part_on_left: false,
    };
    let r = bevel(&reversed, &params().bevel_asked());
    for p in [dvec2(4.5, 1.0), dvec2(3.0, -4.6), dvec2(5.2, 1.0)] {
        assert_eq!(r.height_at(p).is_some(), b.height_at(p).is_some(), "{p}");
    }
    // An open edge along +X with the part on its left, above it.
    let open = Bevel {
        points: vec![dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0)],
        closed: false,
        part_on_left: true,
        width: 1.0,
        rise: 1.0,
        reach: 2.0,
    };
    assert!((open.height_at(dvec2(5.0, 0.5)).unwrap() + 0.5).abs() < 1e-9);
    assert_eq!(open.height_at(dvec2(5.0, -0.5)), None);
}

/// Refused: a chamfer wider than the flank reaches, nothing to chamfer, and an
/// edge too tight to keep beside.
#[test]
fn what_cannot_be_chamfered_is_refused() {
    let edge = ChamferEdge {
        curve: square(0.0),
        part_on_left: false,
    };
    let wide = ChamferParams {
        width: 2.6,
        ..params()
    };
    let err = chamfer(std::slice::from_ref(&edge), &wide).unwrap_err();
    assert!(matches!(err, ChamferError::TooWide { .. }), "{err}");
    assert!(err.to_string().contains("wider tool"), "{err}");
    assert_eq!(
        chamfer(&[], &params()).unwrap_err(),
        ChamferError::NothingPicked
    );
    // A circle 0.4 mm round, the part outside it: the tool's axis would have
    // to be 0.5 mm inside it.
    let hole = ChamferEdge {
        curve: Curve {
            start: dvec3(0.4, 0.0, 0.0),
            pieces: vec![Piece::Arc {
                to: dvec3(0.4, 0.0, 0.0),
                centre: DVec2::ZERO,
                sweep: std::f64::consts::TAU,
            }],
        },
        part_on_left: false,
    };
    let err = chamfer(&[hole], &params()).unwrap_err();
    assert!(matches!(err, ChamferError::TooTight { .. }), "{err}");
}

/// Where the clearance says the tool must be higher, it is lifted, and says
/// how many stretches; elsewhere it stays on the chamfer.
#[test]
fn the_clearance_lifts_the_tool_where_it_must() {
    let lift = |p: DVec2| (p.x > 3.0).then_some(-1.0);
    let p = ChamferParams {
        lift: Some(&lift),
        ..params()
    };
    let edge = ChamferEdge {
        curve: square(0.0),
        part_on_left: true,
    };
    let (path, report) = chamfer(&[edge], &p).unwrap();
    assert_eq!(report.lifted, 1);
    let mut low = 0;
    for m in path.moves().iter().filter(|m| m.role == MoveRole::Cut) {
        if m.to.x > 3.0 + 1e-9 {
            assert!(m.to.z >= -1.0 - 1e-9, "{}", m.to);
        } else {
            low += 1;
            assert!((m.to.z + 1.5).abs() < 1e-9, "{}", m.to);
        }
    }
    assert!(low > 0);
    // Nowhere higher than the chamfer: as it was.
    let never = |_: DVec2| Some(-5.0);
    let p = ChamferParams {
        lift: Some(&never),
        ..params()
    };
    let edge = ChamferEdge {
        curve: square(0.0),
        part_on_left: true,
    };
    let (kept, report) = chamfer(std::slice::from_ref(&edge), &p).unwrap();
    let (plain, _) = chamfer(&[edge], &params()).unwrap();
    assert_eq!(report.lifted, 0);
    assert_eq!(kept.moves(), plain.moves());
}

/// Where the clearance holds the tool up at the start of a pass, it comes down
/// no lower than that there: the move to the start is lifted with the rest.
#[test]
fn the_start_of_a_pass_is_lifted_too() {
    // The lead starts 1.1 mm left of the square's lower left corner.
    let lift = |p: DVec2| (p.x < -6.0).then_some(-1.0);
    let p = ChamferParams {
        lift: Some(&lift),
        ..params()
    };
    let edge = ChamferEdge {
        curve: square(0.0),
        part_on_left: true,
    };
    let (path, _) = chamfer(&[edge], &p).unwrap();
    let start = path.moves()[0];
    assert!(start.to.x < -6.0, "{}", start.to);
    for m in path.moves() {
        let least = lift(m.to.truncate()).unwrap_or(f64::MIN);
        assert!(m.to.z >= least, "{:?} at {}", m.role, m.to);
    }
}

/// An edge that runs up to a wall is chamfered as far as the tool has room
/// beside the wall, and left out from there: the tool neither climbs the wall
/// nor is fed down it.
#[test]
fn an_edge_is_chamfered_up_to_a_wall() {
    // A wall 20 high from x = 4 on, the tool 3 wide each side.
    let lift = |p: DVec2| (p.x > 1.0).then_some(17.0 - (p.x - 1.0).min(3.0));
    let p = ChamferParams {
        lift: Some(&lift),
        ..params()
    };
    let edge = ChamferEdge {
        curve: square(0.0),
        part_on_left: true,
    };
    let (path, report) = chamfer(&[edge], &p).unwrap();
    assert_eq!((report.lifted, report.left_out), (0, 1));
    let cuts: Vec<DVec3> = path.moves().iter().map(|m| m.to).collect();
    assert!(cuts.iter().all(|q| (q.z + 1.5).abs() < 1e-9), "{cuts:?}");
    let far = cuts.iter().map(|q| q.x).fold(f64::MIN, f64::max);
    assert!((1.0 - 2.0 * p.tolerance..=1.0).contains(&far), "{far}");
}

/// A closed edge's pass goes on past its start by the finishing overlap; the
/// edges are cut nearest next unless their order is kept.
#[test]
fn overlap_and_order() {
    let edge = ChamferEdge {
        curve: square(0.0),
        part_on_left: true,
    };
    let length = |p: &ChamferParams<'_>| {
        let (path, _) = chamfer(std::slice::from_ref(&edge), p).unwrap();
        let mut at = path.moves()[0].to;
        let mut run = 0.0;
        for m in path.moves().iter().skip(1) {
            run += m.length(at);
            at = m.to;
        }
        run
    };
    let more = ChamferParams {
        overlap: 2.0,
        ..params()
    };
    assert!((length(&more) - length(&params()) - 2.0).abs() < 1e-6);

    let far = ChamferEdge {
        curve: square(0.0).raised(0.0),
        part_on_left: true,
    };
    let mut moved = far.clone();
    moved.curve = Curve {
        start: far.curve.start + dvec3(30.0, 0.0, 0.0),
        pieces: far
            .curve
            .pieces
            .iter()
            .map(|p| Piece::Line {
                to: p.to() + dvec3(30.0, 0.0, 0.0),
            })
            .collect(),
    };
    let near = ChamferEdge {
        curve: Curve {
            start: far.curve.start + dvec3(15.0, 0.0, 0.0),
            pieces: far
                .curve
                .pieces
                .iter()
                .map(|p| Piece::Line {
                    to: p.to() + dvec3(15.0, 0.0, 0.0),
                })
                .collect(),
        },
        part_on_left: true,
    };
    let edges = [far, moved, near];
    // Each pass's middle, seen along X, in the order cut: its cuts run
    // unbroken between links.
    let order = |p: &ChamferParams<'_>| {
        let (path, _) = chamfer(&edges, p).unwrap();
        let mut passes: Vec<Vec<f64>> = Vec::new();
        let mut cutting = false;
        for m in path.moves() {
            let cut = m.role == MoveRole::Cut;
            if cut && !cutting {
                passes.push(Vec::new());
            }
            if cut && let Some(pass) = passes.last_mut() {
                pass.push(m.to.x);
            }
            cutting = cut;
        }
        passes
            .iter()
            .map(|xs| {
                let n = f64::from(u32::try_from(xs.len()).unwrap());
                (xs.iter().sum::<f64>() / n / 5.0).round() * 5.0
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(order(&params()), [0.0, 15.0, 30.0]);
    let kept = ChamferParams {
        preserve_order: true,
        ..params()
    };
    assert_eq!(order(&kept), [0.0, 30.0, 15.0]);
}
