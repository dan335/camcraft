use super::*;
use crate::cutter::dropcutter::DropCutter;
use crate::cutter::surfaces::PartSurfaces;
use crate::path::toolpath::MoveRole;
use crate::testing::{ball, disc};
use camcraft_geom::isoline::{Lies, Mark};
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use glam::dvec3;

/// A stepover of 0.8 at a tolerance of 0.05, down to a Bottom of 1.
fn params() -> Spiral3dParams {
    Spiral3dParams {
        stepover: 0.8,
        tolerance: 0.05,
        bottom: 1.0,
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

/// Five high inside `shape`, on a plate below the Bottom.
fn raised(shape: impl Fn(f64, f64) -> bool) -> TriMesh {
    field(move |x, y| if shape(x, y) { 5.0 } else { 0.0 }, 24.0, 192)
}

/// The spiral over `mesh` with a 2 mm ball, within `r` of the origin.
fn spiral_over(mesh: &TriMesh, r: f64) -> Result<(RatedPath, Spiral3dReport), StrategyError> {
    let part = PartSurfaces::whole(DropCutter::new(mesh));
    let seat = part.under(&ball(1.0)).unwrap();
    spiral_3d_finish(&seat, &disc(r), &params())
}

/// On a dome, cut at the Bottom into one disc, the spiral is one pass from
/// its peak out to once round along the Bottom, with no link in it; the same
/// on one thread and on eight.
#[test]
fn is_deterministic() {
    let mesh = synthetic::uv_sphere(10.0, 60, 90);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(2.0)).unwrap();
    let p = Spiral3dParams {
        bottom: 4.0,
        ..params()
    };
    let path = crate::threads::same_on_one_and_eight(|| {
        spiral_3d_finish(&seat, &disc(12.0), &p).unwrap().0
    });
    let links = path
        .moves()
        .iter()
        .filter(|m| m.role != MoveRole::Cut)
        .count();
    assert_eq!(links, 1, "{} moves", path.moves().len());
    let first = path.moves()[0].to;
    let last = path.moves().last().unwrap().to;
    assert!(first.z > 9.0 && first.truncate().length() < 2.0, "{first}");
    assert!((last.z - 4.0).abs() < 0.01, "{last}");
}

/// On a dome whose area's boundary crosses its slope, the tool's centre on
/// the boundary, the ground ends on the boundary's own line, found along the
/// surface as its other ends are: the spiral's last turn runs round on it
/// and goes no further out, where it followed the lattice's steps beside it,
/// a third of a stepover out at most, and turned sharply at each.
#[test]
fn the_ground_ends_on_the_boundary() {
    let mesh = synthetic::uv_sphere(10.0, 60, 90);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(2.0)).unwrap();
    let p = Spiral3dParams {
        bottom: 4.0,
        ..params()
    };
    let r = 7.0;
    let (path, report) = spiral_3d_finish(&seat, &disc(r), &p).unwrap();
    assert_eq!(report.spirals.len(), 1, "{report:?}");
    assert_eq!(report.spirals[0].sharp, 0, "{report:?}");
    let cut: Vec<DVec3> = path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut)
        .map(|m| m.to)
        .collect();
    // The disc's corners are a degree apart, inside the circle by at most
    // r (1 - cos 0.5°), 0.0003.
    let tol = p.tolerance;
    let out = cut
        .iter()
        .map(|q| q.truncate().length() - r)
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(out <= tol, "{out} past the boundary");
    // From the end back, once round on the boundary to within the tolerance.
    let off = |q: &DVec3| (q.truncate().length() - r).abs();
    let from = cut.iter().rposition(|q| off(q) > tol).unwrap_or(0);
    let round: f64 = cut[from..]
        .windows(2)
        .map(|w| w[0].truncate().angle_to(w[1].truncate()).abs())
        .sum();
    assert!(round > 0.95 * std::f64::consts::TAU, "{round} round on it");
}

/// A level floor with a sharp inside corner round it, its wall rising
/// steeply and rounding over to a rim, and an area whose boundary runs just
/// outside the corner, across the foot of the wall: the ground ends on the
/// boundary where each lattice edge first leaves the area, and the spiral's
/// last turn along it is even. Where the boundary crossed a lattice edge
/// twice, or a side up the wall touched the floor at once from wherever it
/// started, the ground's border ran out along the edge and back, and the
/// turn along it turned back on itself there.
#[test]
fn a_boundary_across_the_foot_of_a_wall_ends_the_ground_evenly() {
    let wall =
        |r: f64| 6.0 * (std::f64::consts::FRAC_PI_2 * ((r - 10.0) / 3.0).clamp(0.0, 1.0)).sin();
    let mesh = field(|x, y| wall(x.hypot(y)), 24.0, 192);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(1.0)).unwrap();
    let p = Spiral3dParams {
        bottom: -1.0,
        ..params()
    };
    for r in [9.3, 10.4, 11.5] {
        let (_, report) = spiral_3d_finish(&seat, &disc(r), &p).unwrap();
        let s = &report.spirals[0];
        assert_eq!(
            (report.spirals.len(), s.sharp, s.backward),
            (1, 0, 0),
            "radius {r}: {report:?}"
        );
    }
}

/// Two raised squares joined by a narrow bridge: the floor's blend has two
/// peaks, one over each, and the spiral is refused, saying where.
#[test]
fn a_floor_with_two_peaks_is_refused() {
    let mesh = raised(|x, y| {
        ((x.abs() - 9.0).abs() <= 4.0 && y.abs() <= 4.0) || (x.abs() <= 6.0 && y.abs() <= 1.0)
    });
    match spiral_over(&mesh, 22.0) {
        Err(StrategyError::Spiral3d(Refusal::Peaks { count: 2, at })) => {
            assert!(at[0].x * at[1].x < 0.0, "{at:?}");
            assert!(at.iter().all(|p| (p.x.abs() - 9.0).abs() < 3.0), "{at:?}");
        }
        other => panic!("{:?}", other.map(|(_, r)| r)),
    }
}

/// A round dish, exactly centred on the origin: its floor of radius `r`
/// dished 1.5 deep in eight rings, 72 points round each, a wall up to a flat
/// rim at nought, `r + 6` round, and a side down to −8, each place as an STL
/// file holds it, in single precision.
fn round_dish(r: f64) -> TriMesh {
    const N: u32 = 72;
    let single = |p: DVec3| p.as_vec3().as_dvec3();
    let ring = |radius: f64, z: f64| -> Vec<DVec3> {
        (0..N)
            .map(|i| {
                let a = std::f64::consts::TAU * f64::from(i) / f64::from(N);
                single(dvec3(radius * a.cos(), radius * a.sin(), z))
            })
            .collect()
    };
    let mut rings: Vec<Vec<DVec3>> = (1..=8)
        .map(|k| {
            let k = f64::from(k) / 8.0;
            ring(k * r, -6.0 + 1.5 * k * k)
        })
        .collect();
    rings.push(ring(r + 3.0, 0.0));
    rings.push(ring(r + 6.0, 0.0));
    rings.push(ring(r + 6.0, -8.0));
    let mut v = vec![dvec3(0.0, 0.0, -6.0)];
    v.extend(rings.iter().flatten());
    let bottom = u32::try_from(v.len()).unwrap();
    v.push(dvec3(0.0, 0.0, -8.0));
    let at = |k: u32, i: u32| 1 + k * N + i % N;
    let mut t = Vec::new();
    for i in 0..N {
        t.push([0, at(0, i), at(0, i + 1)]);
    }
    for k in 0..u32::try_from(rings.len()).unwrap() - 1 {
        for i in 0..N {
            t.push([at(k, i), at(k + 1, i), at(k + 1, i + 1)]);
            t.push([at(k, i), at(k + 1, i + 1), at(k, i + 1)]);
        }
    }
    let side = u32::try_from(rings.len()).unwrap() - 1;
    for i in 0..N {
        t.push([bottom, at(side, i + 1), at(side, i)]);
    }
    TriMesh::new(v, t).unwrap()
}

/// The square `half` either way of the origin.
fn square(half: f64) -> Region {
    use camcraft_geom::contour::Contour;
    let c = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let points = c.iter().map(|&(x, y)| glam::dvec2(x, y) * half).collect();
    Region::new(vec![Contour::new(points).unwrap()])
}

/// A round dish exactly centred, a 3 mm ball at a stepover of 0.5, is one
/// spiral round one peak at its centre. Over these areas the lattice does
/// not fall on the centre, and the vertices round the floor's peak make two
/// highest points and a saddle between, a sixth of a millimetre apart and
/// about a thousandth apart in the blend, far nearer its top than its last
/// turn is: what is inside the last turn is the one peak, and
/// the spiral's centre the highest point counted there. Each was refused as
/// a floor of two peaks.
#[test]
fn a_round_dish_centred_is_one_spiral() {
    for (r, half) in [(5.0, 12.7), (8.0, 16.4)] {
        let mesh = round_dish(r);
        let part = PartSurfaces::whole(DropCutter::new(&mesh));
        let seat = part.under(&ball(1.5)).unwrap();
        let p = Spiral3dParams {
            stepover: 0.5,
            tolerance: 0.05,
            bottom: -7.0,
            ..Default::default()
        };
        let (path, report) = match spiral_3d_finish(&seat, &square(half), &p) {
            Ok(done) => done,
            Err(e) => panic!("floor radius {r}: {e}"),
        };
        assert_eq!(report.passes, 1, "{report:?}");
        let [s] = &report.spirals[..] else {
            panic!("{report:?}")
        };
        assert_eq!(s.off_spiral + s.backward, 0, "{report:?}");
        assert!(!s.too_wide(p.stepover), "{report:?}");
        let peak = s.peak.unwrap();
        assert!(peak.truncate().length() < 0.2, "{peak}");
        // Its first turn round the centre, and its last along the area's
        // edge.
        let cut: Vec<DVec3> = path
            .moves()
            .iter()
            .filter(|m| m.role == MoveRole::Cut)
            .map(|m| m.to)
            .collect();
        let first = cut[0].truncate().length();
        assert!(first < 1.0, "starts {first} from the centre");
        assert!((cut.last().unwrap().z - p.bottom).abs() < 0.01);
    }
}

/// The lattice is made coarser by the drops the surface needs, not by its
/// own nodes: a budget the dish's lattice has more nodes than, and its
/// surface needs fewer drops than, changes nothing; one the surface needs
/// more drops than makes the lattice coarser; and a lattice that would have
/// to be coarser than half a stepover is refused.
#[test]
fn the_lattice_is_made_coarser_only_by_the_drops_it_needs() {
    let mesh = round_dish(8.0);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(1.5)).unwrap();
    let with = |max_nodes: u32| {
        let p = Spiral3dParams {
            stepover: 0.5,
            tolerance: 0.05,
            bottom: -7.0,
            max_nodes,
            ..Default::default()
        };
        spiral_3d_finish(&seat, &square(16.4), &p)
    };
    let (path, report) = with(Spiral3dParams::default().max_nodes).unwrap();
    assert!(!report.coarsened, "{report:?}");
    // The lattice's own nodes: no fewer than the area's.
    let own = (2.0 * 16.4 / report.pitch).powi(2);
    let needs = u32::try_from(report.nodes).unwrap();
    assert!(f64::from(needs) < 0.8 * own, "{needs} drops, {own} nodes");
    let (same, as_before) = with(needs).unwrap();
    assert!(!as_before.coarsened && as_before.nodes == report.nodes);
    assert_eq!(same.moves(), path.moves());
    let fewer = needs / 5 * 4;
    let (_, coarser) = with(fewer).unwrap();
    assert!(
        coarser.coarsened && coarser.nodes <= u64::from(fewer) && coarser.pitch > report.pitch,
        "{coarser:?}"
    );
    assert!(matches!(with(50), Err(StrategyError::FieldTooLarge { .. })));
}

/// A plate 17 either way of the origin with a ridge 0.07 high and 0.2 wide
/// along `ridge`, 4 either way of the origin's row and closed to a point
/// 0.2 past each end, and a groove 1 deep and 0.6 wide along `groove`, the
/// plate's whole length: a few long triangles, the ridge standing on the
/// plate.
fn plate_with(ridge: f64, groove: f64) -> TriMesh {
    let across = [
        (-17.0, 0.0),
        (groove - 0.3, 0.0),
        (groove, -1.0),
        (groove + 0.3, 0.0),
        (17.0, 0.0),
    ];
    let mut v: Vec<DVec3> = across
        .iter()
        .flat_map(|&(x, z)| [dvec3(x, -17.0, z), dvec3(x, 17.0, z)])
        .collect();
    let mut t: Vec<[u32; 3]> = (0..4)
        .flat_map(|i| [[2 * i, 2 * i + 2, 2 * i + 3], [2 * i, 2 * i + 3, 2 * i + 1]])
        .collect();
    // The ridge: its two ends' points, then each end's left foot, top and
    // right foot.
    v.extend([dvec3(ridge, -4.2, 0.0), dvec3(ridge, 4.2, 0.0)]);
    for y in [-4.0, 4.0] {
        v.extend([
            dvec3(ridge - 0.1, y, 0.0),
            dvec3(ridge, y, 0.07),
            dvec3(ridge + 0.1, y, 0.0),
        ]);
    }
    let [low, high, l0, t0, r0, l1, t1, r1] = [10, 11, 12, 13, 14, 15, 16, 17];
    t.extend([
        [l0, t0, t1],
        [l0, t1, l1],
        [t0, r0, r1],
        [t0, r1, t1],
        [low, t0, l0],
        [low, r0, t0],
        [l1, t1, high],
        [t1, r1, high],
    ]);
    TriMesh::new(v, t).unwrap()
}

/// What the lattice cannot see moves no point off the part. Under a 4 mm
/// ball at a stepover of 0.6 the largest squares' nodes are 1.6 apart, the
/// smallest's on a plate 0.8, and the error a square is flat to is 0.03. A
/// ridge 0.07 high lifts the ball only within 0.75 of it, so one midway
/// between two columns of the largest squares' nodes lifts it at none of
/// them; a groove 0.6 wide lets it down a hundredth, and touches it only
/// within 0.3 of its middle, so one midway between two columns of any
/// square's nodes is touched at none. The lattice then drops the tool at no
/// more nodes than on the plate without them, where a ridge along a column
/// of nodes is found and followed on finer squares; and the spiral over the
/// unseen ridge and groove is still one pass, every point of it the exact
/// drop at its place, up over the ridge and down into the groove, no
/// farther from itself a revolution back than the stepover; the same on one
/// thread and on eight.
#[test]
fn a_ridge_and_a_groove_between_the_nodes_move_no_point_off_the_part() {
    let p = Spiral3dParams {
        stepover: 0.6,
        tolerance: 0.05,
        bottom: -5.0,
        ..Default::default()
    };
    let over = |mesh: &TriMesh| {
        let part = PartSurfaces::whole(DropCutter::new(mesh));
        let seat = part.under(&ball(4.0)).unwrap();
        let (path, report) = crate::threads::same_on_one_and_eight(|| {
            let (path, report) = spiral_3d_finish(&seat, &disc(12.0), &p).unwrap();
            (path.moves().to_vec(), report)
        });
        let cut: Vec<DVec3> = path
            .iter()
            .filter(|m| m.role == MoveRole::Cut)
            .map(|m| m.to)
            .collect();
        // Every point cut is the tool resting on the part there.
        let off = cut
            .iter()
            .map(|c| (seat.drop_at(c.x, c.y).unwrap() - c.z).abs())
            .fold(0.0, f64::max);
        assert!(off < 1e-9, "a point {off} off the part");
        (cut, report)
    };
    // The lattice's first column is 18 pitches before the area's least
    // side, at -15.6; the largest squares' nodes are every 1.6 from it and
    // the smallest's every 0.8: -2.8 is a column of the largest's, -3.6
    // midway between two of them, and 2.4 midway between two of any.
    let (_, plain) = over(&plate_with(40.0, 50.0));
    let (cut, unseen) = over(&plate_with(-3.6, 2.4));
    let (_, seen) = over(&plate_with(-2.8, 2.4));
    assert!((unseen.pitch - 0.2).abs() < 1e-12 && !unseen.coarsened);
    assert_eq!(
        unseen.nodes, plain.nodes,
        "the ridge or the groove was seen"
    );
    assert!(
        seen.nodes > unseen.nodes + 100,
        "{} drops with the ridge on a column, {} with it between two",
        seen.nodes,
        unseen.nodes
    );
    let [s] = &unseen.spirals[..] else {
        panic!("{unseen:?}")
    };
    assert_eq!(unseen.passes, 1, "{unseen:?}");
    assert_eq!(s.off_spiral + s.backward, 0, "{unseen:?}");
    assert!(
        !s.too_wide(p.stepover) && s.apart.1 <= 1.01 * p.stepover,
        "{s:?}"
    );
    let (lowest, highest) = cut
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), c| {
            (lo.min(c.z), hi.max(c.z))
        });
    assert!(highest > 0.05 && highest <= 0.07 + 1e-9, "{highest}");
    // A hundredth down at the groove's middle: its half width squared over
    // twice the ball's radius.
    let deepest = -0.3 * 0.3 / 8.0;
    assert!((deepest - 1e-6..-0.005).contains(&lowest), "{lowest}");
}

/// Two raised squares apart: two floors, each a disc and a piece of ground
/// of its own, are two spirals, each one pass round its own peak, nothing
/// off either or going back; the one nearer the area's least corner first,
/// each come to by a link; the same on one thread and on eight.
#[test]
fn two_floors_apart_are_two_spirals() {
    let mesh = raised(|x, y| (x.abs() - 9.0).abs() <= 4.0 && y.abs() <= 4.0);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(1.0)).unwrap();
    let (path, report) = crate::threads::same_on_one_and_eight(|| {
        spiral_3d_finish(&seat, &disc(22.0), &params()).unwrap()
    });
    assert_eq!((report.passes, report.spirals.len()), (2, 2), "{report:?}");
    for s in &report.spirals {
        assert_eq!((s.passes, s.bands), (1, 1), "{s:?}");
        assert_eq!((s.off_spiral, s.backward), (0, 0), "{s:?}");
        assert!(!s.too_wide(report.stepover), "{s:?}");
    }
    let peaks: Vec<DVec3> = report.spirals.iter().map(|s| s.peak.unwrap()).collect();
    assert!(peaks[0].x < -5.0 && peaks[1].x > 5.0, "{peaks:?}");
    assert!(peaks.iter().all(|p| p.y.abs() < 1.0), "{peaks:?}");
    let links: Vec<DVec3> = path
        .moves()
        .iter()
        .filter(|m| m.role != MoveRole::Cut)
        .map(|m| m.to)
        .collect();
    assert_eq!(links.len(), 2, "{links:?}");
    assert!(links[0].x < 0.0 && links[1].x > 0.0, "{links:?}");
}

/// Two raised pieces apart, one of them a band round two pits through it,
/// below the Bottom: the piece that is no chain refuses the whole operation,
/// saying where, and nothing is cut of the other.
#[test]
fn two_floors_apart_one_round_two_holes_are_refused() {
    let mesh = field(
        |x, y| {
            let holed = (x + 12.0).abs() <= 10.0
                && y.abs() <= 7.0
                && !(((x + 12.0).abs() - 5.0).abs() <= 2.5 && y.abs() <= 2.5);
            let plain = (x - 14.0).abs() <= 6.0 && y.abs() <= 6.0;
            if holed || plain { 5.0 } else { 0.0 }
        },
        30.0,
        240,
    );
    match spiral_over(&mesh, 27.0) {
        Err(StrategyError::Spiral3d(e @ Refusal::Band { borders: 3, at, .. })) => {
            assert!(at.x < -1.0, "{at}");
            assert!(e.to_string().contains(&format!("{:.2}", at.x)), "{e}");
        }
        other => panic!("{:?}", other.map(|(_, r)| r)),
    }
}

/// A band of `places`, its `borders` and its Euler number: all the chains
/// read of one.
fn band(places: Vec<DVec3>, borders: Vec<Vec<u32>>, euler: i64) -> SpiralBand {
    SpiralBand {
        triangles: Vec::new(),
        nodes: Vec::new(),
        faces: Vec::new(),
        places,
        borders,
        euler,
    }
}

/// Bands are grouped by what they are joined to: a disc and the ring round
/// it, joined at the disc's border, are one chain, the disc first; a disc
/// apart from them a chain of its own, after. A second disc joined to the
/// first makes a piece that is no chain, refused saying where.
#[test]
fn bands_joined_to_one_another_are_one_chain_each() {
    let square = |c: f64, half: f64, z: f64| -> Vec<DVec3> {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|&(x, y)| dvec3(c + half * x, half * y, z))
            .collect()
    };
    let inner = square(0.0, 1.0, 5.0);
    let disc_a = || band(inner.clone(), vec![vec![0, 1, 2, 3]], 1);
    let mut round = inner.clone();
    round.extend(square(0.0, 3.0, 1.0));
    let ring = band(round, vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7]], 0);
    let apart = band(square(20.0, 1.0, 5.0), vec![vec![0, 1, 2, 3]], 1);

    let chains = chained(vec![(1, ring), (1, disc_a()), (0, apart.clone())]).unwrap();
    let shape = |c: &[Link]| -> Vec<(usize, Shape, usize)> {
        c.iter()
            .map(|l| (l.ground, l.band.shape(), l.zero))
            .collect()
    };
    assert_eq!(chains.len(), 2);
    assert_eq!(
        shape(&chains[0]),
        [(1, Shape::Disc, 0), (1, Shape::Ring, 0)]
    );
    assert_eq!(shape(&chains[1]), [(0, Shape::Disc, 0)]);

    // The second disc's border the first's, point for point.
    match chained(vec![(0, apart), (1, disc_a()), (1, disc_a())]) {
        Err(
            e @ Refusal::Chain {
                bands: 2,
                discs: 2,
                at,
                ..
            },
        ) => {
            assert_eq!(at, inner[0]);
            assert!(e.to_string().contains("(-1.00, -1.00, 5.00)"), "{e}");
        }
        other => panic!("{:?}", other.map(|c| c.len())),
    }
}

/// A raised square with two pits through it, below the Bottom: the ground
/// round them is a band with three borders.
#[test]
fn a_band_round_two_holes_is_refused() {
    let mesh = raised(|x, y| {
        x.abs() <= 13.0 && y.abs() <= 8.0 && !((x.abs() - 6.0).abs() <= 3.0 && y.abs() <= 3.0)
    });
    match spiral_over(&mesh, 22.0) {
        Err(StrategyError::Spiral3d(Refusal::Band { borders: 3, .. })) => {}
        other => panic!("{:?}", other.map(|(_, r)| r)),
    }
}

/// A band of triangles: a hexagon round a vertex, and two more round it,
/// the outer always on the border; where `ring`, the inner too, and the
/// vertex in the middle not of the band, left out as a border's is.
fn hexagons(ring: bool) -> (Vec<[u32; 3]>, Vec<DVec3>, Vec<bool>) {
    let mut places = vec![DVec3::ZERO];
    for r in [1.0, 2.0, 3.0] {
        for k in 0..6 {
            let a = f64::from(k) * std::f64::consts::TAU / 6.0;
            places.push(dvec3(r * a.cos(), r * a.sin(), 0.0));
        }
    }
    let at = |ring: u32, k: u32| 1 + 6 * ring + k % 6;
    let mut faces = Vec::new();
    for k in 0..6 {
        if !ring {
            faces.push([0, at(0, k), at(0, k + 1)]);
        }
        for r in 0..2 {
            faces.push([at(r, k), at(r + 1, k), at(r + 1, k + 1)]);
            faces.push([at(r, k), at(r + 1, k + 1), at(r, k + 1)]);
        }
    }
    let on_border = (0..places.len())
        .map(|v| v > 12 || (ring && v <= 6))
        .collect();
    (faces, places, on_border)
}

/// The count of a blend's peaks and saddles: a disc's one peak passes, two
/// are refused as two peaks, and a ring's bump as a false peak; each names
/// where.
#[test]
fn the_count_refuses_a_second_peak_and_a_false_one() {
    let (faces, places, on_border) = hexagons(false);
    let one: Vec<f64> = places.iter().map(|p| 9.0 - p.length_squared()).collect();
    assert_eq!(
        shaped_as_asked((&faces, &places, &on_border), (true, None), &one, 1),
        Ok(())
    );
    // Two peaks on the middle hexagon, opposite, over a dip at the centre.
    let mut two: Vec<f64> = places
        .iter()
        .map(|p| match p.length() {
            r if r < 0.5 => 3.0,
            r if r < 1.5 => 4.0,
            r if r < 2.5 => 5.0,
            _ => 0.0,
        })
        .collect();
    two[7] = 9.0;
    two[10] = 9.0;
    match shaped_as_asked((&faces, &places, &on_border), (true, None), &two, 1) {
        Err(Refusal::Peaks { count: 2, at }) => assert_eq!(at, vec![places[7], places[10]]),
        other => panic!("{other:?}"),
    }
    let (faces, places, on_border) = hexagons(true);
    let rising: Vec<f64> = places.iter().map(|p| p.length() - 1.0).collect();
    assert_eq!(
        shaped_as_asked((&faces, &places, &on_border), (false, None), &rising, 2),
        Ok(())
    );
    let mut bump = rising;
    bump[9] = 5.0;
    match shaped_as_asked((&faces, &places, &on_border), (false, None), &bump, 2) {
        Err(Refusal::FalsePeaks {
            band: 2, peaks, at, ..
        }) => {
            assert_eq!(peaks, 1);
            assert_eq!(at[0], places[9]);
        }
        other => panic!("{other:?}"),
    }
}

/// On a disc, what is critical above its last turn is inside it, the one
/// peak: two highest points and the saddle between there pass, and the
/// highest of them is named. Below it they are two peaks still, and a
/// saddle below it is refused however few the highest points above.
#[test]
fn what_is_inside_the_last_turn_is_one_peak() {
    let (faces, places, on_border) = hexagons(false);
    let shape = (&faces[..], &places[..], &on_border[..]);
    // A smooth peak whose top is two points, opposite round the centre,
    // the centre a saddle between them.
    let mut tops: Vec<f64> = places.iter().map(|p| 9.0 - p.length_squared()).collect();
    tops[1] = 9.5;
    tops[4] = 9.5;
    match shaped_as_asked(shape, (true, None), &tops, 1) {
        Err(Refusal::Peaks { count: 2, .. }) => {}
        other => panic!("{other:?}"),
    }
    assert_eq!(shaped_as_asked(shape, (true, Some(8.5)), &tops, 1), Ok(()));
    match shaped_as_asked(shape, (true, Some(9.2)), &tops, 1) {
        Err(Refusal::FalsePeaks {
            peaks: 0,
            saddles: 1,
            at,
            ..
        }) => assert_eq!(at, vec![places[0]]),
        other => panic!("{other:?}"),
    }
    // Two peaks, the middle a third, a last turn above the middle's: the
    // middle is a second peak below it.
    let mut two: Vec<f64> = places
        .iter()
        .map(|p| {
            if p.length() < 2.5 {
                5.0 - p.length()
            } else {
                0.0
            }
        })
        .collect();
    two[7] = 9.0;
    two[10] = 9.0;
    match shaped_as_asked(shape, (true, Some(6.0)), &two, 1) {
        Err(Refusal::Peaks { count: 2, at }) => assert_eq!(at, vec![places[10], places[0]]),
        other => panic!("{other:?}"),
    }
    // The peak named is the highest in the count's order.
    assert_eq!(gb::highest(&tops), Some(4));
}

/// A turn of two lines, or of one open one, is refused, naming which.
#[test]
fn a_turn_not_one_closed_loop_is_refused() {
    let line = |x: f64, closed: bool| IsoLine {
        points: vec![Mark {
            at: dvec3(x, 0.0, 0.0),
            lies: Lies::Inside,
            onward: 0,
        }],
        closed,
        high: 0,
    };
    let mut turns = gb::Turns {
        levels: vec![0.0, 0.5, 1.0],
        lines: vec![
            vec![line(0.0, true)],
            vec![line(1.0, true)],
            vec![line(2.0, true)],
        ],
        ..Default::default()
    };
    assert_eq!(one_loop_each(&turns, 3), Ok(()));
    turns.lines[1].push(line(4.0, true));
    assert_eq!(
        one_loop_each(&turns, 3),
        Err(Refusal::Level {
            band: 3,
            turn: 1,
            lines: 2,
            at: dvec3(1.0, 0.0, 0.0)
        })
    );
    turns.lines[1].pop();
    turns.lines[2][0].closed = false;
    assert!(matches!(
        one_loop_each(&turns, 3),
        Err(Refusal::Level {
            turn: 2,
            lines: 1,
            ..
        })
    ));
}

/// A spiral out from a radius of 5 mm, a millimetre a revolution, a point
/// every 2°, from point `from` to point `to`.
fn even_spiral(from: u32, to: u32) -> Vec<DVec3> {
    (from..to)
        .map(|i| {
            let a = (2.0 * f64::from(i)).to_radians();
            let r = 5.0 + a / std::f64::consts::TAU;
            dvec3(r * a.cos(), r * a.sin(), 0.0)
        })
        .collect()
}

/// It goes back round its middle where the path as laid does, a run of
/// moves at a time and each piece on its own; and the line drawn across the
/// triangles, stepping back a millionth of a millimetre where it crosses a
/// sliver whose corners are one place to as little, as it did once on a
/// user's bowl, is smoothed as the path is into one that does not.
#[test]
fn it_goes_back_where_the_path_as_laid_does() {
    let sense = |p: DVec3| gb::fraction(p, DVec2::ZERO);
    let even = even_spiral(0, 900);
    assert!(path::going_back(std::slice::from_ref(&even), &sense).is_empty());

    // Two moves back the way it came, then on: one place, where it turns.
    let mut hooked = even.clone();
    hooked.splice(301..301, [even[299], even[298]]);
    assert_eq!(path::going_back(&[hooked], &sense), vec![even[300]]);

    // Broken, the second piece starts behind where the first ended.
    let pieces = [even[..450].to_vec(), even[440..].to_vec()];
    assert!(path::going_back(&pieces, &sense).is_empty());

    // The seam: a point a millionth of a millimetre back along the way.
    let mut seam = even.clone();
    let back = (even[500] - even[501]).normalize() * 1e-6;
    seam.insert(501, even[500] + back);
    assert_eq!(path::going_back(&[seam.clone()], &sense), vec![even[500]]);
    let stepover = 0.8;
    let smooth = gb::smoothed(&seam, stepover / 5.0, 20, stepover / 50.0);
    assert!(path::going_back(&[smooth.points], &sense).is_empty());
}

/// A round block whose top is a spherical dish `radius` across in plan,
/// sunk `depth` into a rim at `rim`, in `rings` rings of `segments` points,
/// its side straight down to nought.
fn cap_dish(radius: f64, depth: f64, rim: f64, (rings, segments): (u32, u32)) -> TriMesh {
    let sphere = (radius * radius + depth * depth) / (2.0 * depth);
    let top = |r: f64| rim - depth + sphere - (sphere * sphere - r * r).max(0.0).sqrt();
    let at = |r: f64, k: u32, z: f64| {
        let a = std::f64::consts::TAU * f64::from(k) / f64::from(segments);
        dvec3(r * a.cos(), r * a.sin(), z)
    };
    let mut v = vec![dvec3(0.0, 0.0, top(0.0))];
    for i in 1..=rings {
        let r = radius * f64::from(i) / f64::from(rings);
        v.extend((0..segments).map(|k| at(r, k, top(r))));
    }
    v.extend((0..segments).map(|k| at(radius, k, 0.0)));
    let foot = u32::try_from(v.len()).unwrap();
    v.push(dvec3(0.0, 0.0, 0.0));
    let id = |i: u32, k: u32| 1 + (i - 1) * segments + k % segments;
    let mut t = Vec::new();
    for k in 0..segments {
        t.push([0, id(1, k), id(1, k + 1)]);
    }
    for i in 1..=rings {
        for k in 0..segments {
            t.push([id(i, k), id(i + 1, k), id(i + 1, k + 1)]);
            t.push([id(i, k), id(i + 1, k + 1), id(i, k + 1)]);
        }
    }
    for k in 0..segments {
        t.push([foot, id(rings + 1, k + 1), id(rings + 1, k)]);
    }
    TriMesh::new(v, t).unwrap()
}

/// The spiral is fitted to the stepover as drawn on the tool's surface,
/// whose squares are kept whole where it is plain, and laid on the part. On
/// a dish 30 across and 6 deep, at a tolerance of 0.1, where the ball rolls
/// over its sharp rim the drawn surface is off the part enough that the
/// spiral as laid was found up to 0.6115 from itself a revolution back at a
/// stepover of 0.6, 100 points farther than a hundredth over it. As cut, no
/// point of it is farther than the stepover from the path a revolution back,
/// to a hundredth of it, and its count was made steeper for it.
#[test]
fn the_spiral_as_laid_is_within_the_stepover_of_itself() {
    let mesh = cap_dish(15.0, 6.0, 8.0, (80, 360));
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(3.0)).unwrap();
    let p = Spiral3dParams {
        stepover: 0.6,
        tolerance: 0.1,
        bottom: 1.0,
        ..Default::default()
    };
    let (path, report) = spiral_3d_finish(&seat, &square(21.0), &p).unwrap();
    assert_eq!(report.passes, 1, "{report:?}");
    let (measured, cut) = laid_apart(&path, p.stepover);
    assert!(measured.len() > cut / 2, "{} of {cut}", measured.len());
    let limit = (1.0 + WITHIN) * p.stepover;
    let over = measured.iter().filter(|&&g| g > limit).count();
    let widest = measured.iter().copied().fold(0.0, f64::max);
    assert_eq!(
        over, 0,
        "{over} points over {limit}, the widest {widest}; {report:?}"
    );
    assert!(report.spirals[0].rounds >= 1, "{report:?}");
}

/// How far each cut point of `path`, a spiral about the origin, is from
/// the path a revolution back, where anything is; and how many cut points
/// there are.
fn laid_apart(path: &RatedPath, stepover: f64) -> (Vec<f64>, usize) {
    let cut: Vec<DVec3> = path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut)
        .map(|m| m.to)
        .collect();
    // The revolutions made about the dish's centre, from the first point.
    let mut revolutions = vec![0.0];
    for w in cut.windows(2) {
        let made = revolutions.last().copied().unwrap_or(0.0);
        let (a, b) = (w[0].y.atan2(w[0].x), w[1].y.atan2(w[1].x));
        let turned =
            (b - a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        revolutions.push(made + turned / std::f64::consts::TAU);
    }
    let apart = gb::behind(&cut, &revolutions, 2.0 * stepover);
    let measured = apart.into_iter().filter(|g| !g.is_nan()).collect();
    (measured, cut.len())
}

/// A laid line's revolutions are the drawn line's after a break too, however
/// much of a turn it skips: laid with seven tenths of a revolution missing,
/// in one break or with a dive off the drawn line between, and the second
/// piece starting over on another turn, every point of it that lies on the
/// drawn line is held to it, a stepover from the turn before, and nothing is
/// measured to the breaks.
#[test]
fn a_laid_line_is_held_after_a_break_longer_than_half_a_turn() {
    let drawn = even_spiral(0, 1440);
    let made: Vec<f64> = (0..1440).map(|i| f64::from(i) / 180.0).collect();
    // The second piece starts over on the turn after its own.
    let mut second = drawn[826..].to_vec();
    second[0] = drawn[826 + 180];
    let sense = |p: DVec3| gb::fraction(p, DVec2::ZERO);
    let first = drawn[..700].to_vec();
    // One of a dive, nowhere on the drawn line.
    let dive = vec![drawn[760] - DVec3::Z, drawn[761] - DVec3::Z];
    for pieces in [
        vec![first.clone(), second.clone()],
        vec![first.clone(), dive, second.clone()],
    ] {
        let (laid, revolutions) = path::wound(&pieces, (&drawn, &made), &sense, 0.05);
        // The breaks between the pieces, and where the second starts.
        let from = laid.len() - second.len();
        let breaks: Vec<usize> = (0..laid.len())
            .filter(|&i| revolutions[i].is_nan())
            .collect();
        assert_eq!(breaks.len(), pieces.len() - 1);
        assert_eq!((breaks[0], breaks.last()), (700, Some(&(from - 1))));
        // A sample's worth from the drawn line's at the most, where the
        // piece was placed.
        let on = (0..700).chain((from..laid.len()).map(|i| i - from + 826));
        for (i, is) in (0..700).chain(from..laid.len()).zip(on) {
            let (r, is) = (revolutions[i], made[is]);
            assert!((r - is).abs() < 0.01, "{i}: {r}, drawn {is}");
        }
        let (_, held) = gb::behind_held((&laid, &revolutions), (&drawn, &made), 0.05, 2.0);
        let after: Vec<f64> = held[1000..]
            .iter()
            .copied()
            .filter(|g| !g.is_nan())
            .collect();
        assert!(after.len() > 300, "{} held", after.len());
        assert!(after.iter().all(|g| (g - 1.0).abs() < 0.02), "{after:?}");
        assert!(held[700..=from].iter().all(|g| g.is_nan()), "{breaks:?}");
    }
}

/// A round that brings a spiral no nearer itself is not kept, and ends the
/// rounds. Over two slots 4.4 wide meeting in a corner, a 4 mm ball at a
/// stepover of 0.5, laying leaves the spiral 0.534 from itself after one
/// round, and the next makes it 0.549: with rounds left and the spiral still
/// over the stepover, it ends as the one round left it, the same bit for bit
/// as where one is all it may take.
#[test]
fn a_round_that_brings_the_spiral_no_nearer_is_not_kept() {
    let slots = |x: f64, y: f64| {
        let along = (y - 3.0).abs() < 2.2 && x < 6.0;
        let across = (x - 4.0).abs() < 2.2 && y > 1.0;
        if along || across { -3.0 } else { 0.0 }
    };
    let mesh = field(slots, 17.0, 340);
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(2.0)).unwrap();
    let cut = |rounds: u32| {
        let p = Spiral3dParams {
            stepover: 0.5,
            tolerance: 0.05,
            bottom: -5.0,
            rounds,
            ..Default::default()
        };
        let (path, report) = spiral_3d_finish(&seat, &disc(12.0), &p).unwrap();
        (path.moves().to_vec(), report)
    };
    let (path, report) = cut(ROUNDS);
    let (stopped, told) = cut(1);
    let s = &report.spirals[0];
    assert_eq!(s.rounds, 1, "{report:?}");
    assert!(s.held > (1.0 + WITHIN) * 0.5, "{report:?}");
    assert!(path == stopped, "not the spiral of the one round");
    assert_eq!(report, told);
}

/// A round the laid spiral asks for that would give a band more turns than
/// it may have ends the rounds, and refuses nothing: on the dish of
/// [`the_spiral_as_laid_is_within_the_stepover_of_itself`], whose laid round
/// adds a turn, a band let have no more than the spiral as drawn was fitted
/// to is cut as that, the same bit for bit as with no round left for the
/// laid spiral, and is said to be as wide as it is.
#[test]
fn a_laid_round_of_too_many_turns_is_not_made() {
    let mesh = cap_dish(15.0, 6.0, 8.0, (80, 360));
    let part = PartSurfaces::whole(DropCutter::new(&mesh));
    let seat = part.under(&ball(3.0)).unwrap();
    let cut = |rounds: u32, most_turns: usize| {
        let p = Spiral3dParams {
            stepover: 0.6,
            tolerance: 0.1,
            bottom: 1.0,
            rounds,
            most_turns,
            ..Default::default()
        };
        let (path, report) = spiral_3d_finish(&seat, &square(21.0), &p).unwrap();
        (path.moves().to_vec(), report)
    };
    // As drawn it is fitted in one round, to 42 turns; as laid it asks for
    // one more of each.
    let (drawn, told) = cut(1, gb::MAX_TURNS);
    let turns = told.spirals[0].revolutions;
    assert!((turns - 42.0).abs() < 1e-6, "{told:?}");
    let (_, free) = cut(ROUNDS, gb::MAX_TURNS);
    assert_eq!(free.spirals[0].rounds, 2, "{free:?}");
    assert!(free.spirals[0].revolutions > turns + 0.5, "{free:?}");
    let (path, report) = cut(ROUNDS, 42);
    assert!(path == drawn, "not the spiral as drawn was fitted");
    assert_eq!(report, told);
    assert!(report.spirals[0].too_wide(0.6), "{report:?}");
}
