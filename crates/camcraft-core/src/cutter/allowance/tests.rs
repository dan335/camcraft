use super::*;
use crate::cutter::dropcutter::DropCutter;
use crate::cutter::tool::{Ball, Flat};
use camcraft_geom::synthetic;
use glam::{DVec2, dvec2, dvec3};

#[test]
fn rejects_unusable_stock() {
    assert!(
        Allowance::new(-0.1, 0.0).is_ok(),
        "negative cuts past the part"
    );
    assert!(matches!(
        Allowance::new(0.0, f64::NAN),
        Err(AllowanceError::NotANumber { .. })
    ));
    assert!(matches!(
        Allowance::new(f64::INFINITY, 0.0),
        Err(AllowanceError::NotANumber { .. })
    ));
    assert!(Allowance::new(0.0, 0.0).is_ok());
    assert!(Allowance::none().is_none());
}

/// A flat mill leaving stock becomes a bullnose. Getting this wrong -- treating
/// stock as the same tool raised -- would cut through the corner it exists to
/// protect.
#[test]
fn isotropic_stock_rounds_a_flat_mill() {
    let e =
        EffectiveTool::new(&Flat::new(5.0).unwrap(), Allowance::isotropic(0.5).unwrap()).unwrap();
    assert_eq!(e.shape().max_radius(), 5.5);
    assert_eq!(e.shape().bullnose().unwrap().corner(), 0.5);
    assert_eq!(e.tip_offset(), 0.5);
}

#[test]
fn isotropic_stock_keeps_a_ball_a_ball() {
    let e =
        EffectiveTool::new(&Ball::new(3.0).unwrap(), Allowance::isotropic(0.5).unwrap()).unwrap();
    // corner == radius is exactly a ball.
    assert_eq!(e.shape().max_radius(), 3.5);
    assert_eq!(e.shape().bullnose().unwrap().corner(), 3.5);
}

#[test]
fn pure_axial_widens_nothing_and_pure_radial_raises_nothing() {
    let flat = Flat::new(4.0).unwrap();

    let axial = EffectiveTool::new(&flat, Allowance::new(0.0, 0.7).unwrap()).unwrap();
    assert_eq!(
        axial.shape().max_radius(),
        4.0,
        "axial stock must not widen"
    );
    assert_eq!(
        axial.shape().bullnose().unwrap().corner(),
        0.0,
        "axial stock must not round"
    );
    assert_eq!(axial.tip_offset(), 0.7);

    let radial = EffectiveTool::new(&flat, Allowance::new(0.7, 0.0).unwrap()).unwrap();
    assert_eq!(radial.shape().max_radius(), 4.7, "radial stock must widen");
    assert_eq!(radial.tip_offset(), 0.0, "radial stock must not raise");
}

/// Zero stock must be indistinguishable from the bare cutter, or the seam has
/// introduced an error at the very point it should be transparent.
#[test]
fn zero_stock_matches_the_bare_tool_exactly() {
    let mesh = synthetic::uv_sphere(9.0, 40, 60);
    let dc = DropCutter::new(&mesh);
    let ball = Ball::new(2.0).unwrap();
    let effective = EffectiveTool::new(&ball, Allowance::none()).unwrap();

    let mut compared = 0;
    for i in -7..=7 {
        for j in -7..=7 {
            let (x, y) = (f64::from(i) * 0.9, f64::from(j) * 0.8);
            match (dc.drop_at(&ball, x, y), dc.drop_at(&effective, x, y)) {
                (Some(a), Some(b)) => {
                    assert!((a - b).abs() < 1e-7, "at ({x},{y}) {a} vs {b}");
                    compared += 1;
                }
                (None, None) => {}
                (a, b) => panic!("coverage differs at ({x},{y}): {a:?} vs {b:?}"),
            }
        }
    }
    assert!(compared > 80, "expected real overlap, compared {compared}");
}

/// On a level floor the tool must end up exactly the axial stock above it,
/// whatever the radial amount does.
#[test]
fn leaves_exactly_the_axial_stock_on_a_floor() {
    let mesh = synthetic::plane(2.0, 30.0);
    let dc = DropCutter::new(&mesh);
    for (radial, axial) in [(0.0, 0.5), (0.5, 0.5), (1.0, 0.25), (0.8, 0.0)] {
        let stock = Allowance::new(radial, axial).unwrap();
        let tool = EffectiveTool::new(&Flat::new(4.0).unwrap(), stock).unwrap();
        let z = dc.drop_at(&tool, 0.0, 0.0).unwrap();
        assert!(
            (z - (2.0 + axial)).abs() < 1e-9,
            "radial {radial}, axial {axial}: got {z}, want {}",
            2.0 + axial
        );
    }
}

/// Negative stock shrinks a ball to a smaller ball and puts its tip that far
/// below the contact: the same sum, taken away.
#[test]
fn negative_stock_shrinks_a_ball_to_a_ball() {
    let e = EffectiveTool::new(
        &Ball::new(3.0).unwrap(),
        Allowance::isotropic(-0.5).unwrap(),
    )
    .unwrap();
    assert_eq!(e.shape().max_radius(), 2.5);
    assert_eq!(e.shape().bullnose().unwrap().corner(), 2.5);
    assert_eq!(e.tip_offset(), -0.5);
    assert_eq!(e.cutter_radius(), 3.0, "the real tool is unchanged");
}

/// A flat mill's corner is already sharp: shrunk, it stays flat, and cuts a
/// floor exactly the axial amount below it.
#[test]
fn negative_stock_keeps_a_flat_mill_flat() {
    let stock = Allowance::isotropic(-0.3).unwrap();
    let e = EffectiveTool::new(&Flat::new(4.0).unwrap(), stock).unwrap();
    assert_eq!(e.shape().max_radius(), 3.7);
    assert_eq!(e.shape().bullnose().unwrap().corner(), 0.0);
    let mesh = synthetic::plane(2.0, 30.0);
    let z = DropCutter::new(&mesh).drop_at(&e, 0.0, 0.0).unwrap();
    assert!((z - 1.7).abs() < 1e-9, "got {z}");
}

/// A tool cannot shrink past nothing beside.
#[test]
fn negative_stock_cannot_take_the_whole_radius() {
    let flat = Flat::new(2.0).unwrap();
    assert!(EffectiveTool::new(&flat, Allowance::new(-2.0, 0.0).unwrap()).is_err());
    assert!(EffectiveTool::new(&flat, Allowance::new(-1.9, 0.0).unwrap()).is_ok());
}

/// The material is cut by the real tool at the points the grown one found,
/// so the stock left on a wall stays in the material.
#[test]
fn the_real_tool_is_kept() {
    let ball = Ball::new(3.0).unwrap();
    let e = EffectiveTool::new(&ball, Allowance::isotropic(0.5).unwrap()).unwrap();
    assert_eq!(e.base().max_radius(), 3.0);
    assert_eq!(e.base().bullnose().unwrap().corner(), 3.0);
}

/// A cone shrunk all round is a cone, its flank as far in as it is shrunk:
/// a sharp V-bit over a floor goes `s / sin α` below it, one with a wide flat
/// tip `s`, and over a lone point `d` from its axis the sharp one goes
/// `d / tan α + s / sin α` below the point. Grown, or shrunk only down, it is
/// still refused.
#[test]
fn a_cone_shrunk_all_round_is_a_cone() {
    use crate::cutter::tool::Cone;
    let s = 0.05;
    let half = 30.0_f64.to_radians();
    let shrunk = |cone: Cone| {
        EffectiveTool::of(&Cutter::Cone(cone), Allowance::isotropic(-s).unwrap()).unwrap()
    };
    let floor = synthetic::plane(2.0, 30.0);
    let dc = DropCutter::new(&floor);
    let sharp = shrunk(Cone::new(3.0, 0.0, half).unwrap());
    assert_eq!(sharp.shape().max_radius(), 3.0 - s);
    let z = dc.drop_at(&sharp, 0.0, 0.0).unwrap();
    assert!((z - (2.0 - s / half.sin())).abs() < 1e-12, "got {z}");
    let flat = shrunk(Cone::new(3.0, 1.0, half).unwrap());
    let z = dc.drop_at(&flat, 0.0, 0.0).unwrap();
    assert!((z - (2.0 - s)).abs() < 1e-12, "got {z}");
    // A tiny triangle about a point 1 mm from the axis.
    let point = camcraft_geom::mesh::TriMesh::new(
        vec![
            glam::dvec3(1.0, 0.0, 0.0),
            glam::dvec3(1.0 + 1e-9, 0.0, 0.0),
            glam::dvec3(1.0, 1e-9, 0.0),
        ],
        vec![[0, 1, 2]],
    )
    .unwrap();
    let z = DropCutter::new(&point).drop_at(&sharp, 0.0, 0.0).unwrap();
    let want = -(1.0 / half.tan() + s / half.sin());
    assert!((z - want).abs() < 1e-6, "got {z}, want {want}");
    let cone = Cutter::Cone(Cone::new(3.0, 0.0, half).unwrap());
    assert!(EffectiveTool::of(&cone, Allowance::isotropic(s).unwrap()).is_err());
    assert!(EffectiveTool::of(&cone, Allowance::new(0.0, -s).unwrap()).is_err());
}

/// More stock can never put the tool lower. Monotonicity is the cheap sanity
/// check that catches a sign error anywhere in the dilation.
#[test]
fn more_stock_never_cuts_deeper() {
    let mesh = synthetic::uv_sphere(10.0, 50, 70);
    let dc = DropCutter::new(&mesh);
    let base = Ball::new(2.0).unwrap();

    for (x, y) in [(0.0, 0.0), (3.0, 2.0), (-5.0, 1.0), (6.0, -4.0)] {
        let mut previous = f64::NEG_INFINITY;
        for step in 0..5 {
            let s = f64::from(step) * 0.25;
            let tool = EffectiveTool::new(&base, Allowance::isotropic(s).unwrap()).unwrap();
            if let Some(z) = dc.drop_at(&tool, x, y) {
                assert!(
                    z >= previous - 1e-9,
                    "at ({x},{y}) stock {s} gave {z}, below the previous {previous}"
                );
                previous = z;
            }
        }
    }
}

/// A V-bit as the oracle below knows it: its radius, its flat tip's radius
/// and its half angle, and from them alone its profile, its height above its
/// tip at each distance from its axis.
#[derive(Debug, Clone, Copy)]
struct Vee {
    radius: f64,
    tip: f64,
    half_angle: f64,
}

impl Vee {
    fn profile(&self, u: f64) -> f64 {
        (u - self.tip).max(0.0) / self.half_angle.tan()
    }

    fn cutter(&self) -> Cutter {
        Cone::new(self.radius, self.tip, self.half_angle)
            .unwrap()
            .into()
    }
}

/// The least of `f`, convex on `lo` to `hi`, by golden section.
fn least(f: impl Fn(f64) -> f64, (lo, hi): (f64, f64)) -> f64 {
    let g = 0.5 * (5.0_f64.sqrt() - 1.0);
    let (mut p, mut q) = (lo, hi);
    let (mut m1, mut m2) = (q - g * (q - p), p + g * (q - p));
    let (mut f1, mut f2) = (f(m1), f(m2));
    for _ in 0..90 {
        if f1 > f2 {
            p = m1;
            (m1, f1) = (m2, f2);
            m2 = p + g * (q - p);
            f2 = f(m2);
        } else {
            q = m2;
            (m2, f2) = (m1, f1);
            m1 = q - g * (q - p);
            f1 = f(m1);
        }
    }
    f(0.5 * (p + q)).min(f(lo)).min(f(hi))
}

/// The lowest `vee` grown by stock `(radial, axial)` comes `d` from its axis,
/// below the real tool's tip, or `None` where it does not reach so far:
/// worked out from the profile alone, not from any tool the code builds. The
/// stock is a disc of `radial - m` beside, a segment of `axial - m` down and
/// a ball of `m`, `m` the less of the two (the module's docs): a solid of
/// revolution standing as a column above itself, widened by the disc, is
/// its profile drawn `radial - m` further out from a flat middle as wide; the
/// segment lowers it; and the ball's lowest at `d` is the lowest of every
/// ball round a point of the profile within `m` of `d`, by golden section
/// along it, the sum being convex there.
fn grown_lowest(vee: Vee, (radial, axial): (f64, f64), d: f64) -> Option<f64> {
    let m = radial.min(axial);
    let (wider, lower) = (radial - m, axial - m);
    let profile = |u: f64| vee.profile((u - wider).max(0.0));
    let (lo, hi) = ((d - m).max(0.0), (d + m).min(vee.radius + wider));
    if lo > hi {
        return None;
    }
    let ball = |u: f64| profile(u) - (m * m - (u - d) * (u - d)).max(0.0).sqrt();
    Some(least(ball, (lo, hi)) - lower)
}

/// Where the tip of `vee` grown by `stock` comes to rest dropped at `c` onto
/// `tri`, worked out apart: the highest, over every point `q` of the
/// triangle, of `q` less how low the grown tool reaches that far from its
/// axis ([`grown_lowest`]). That is concave over the triangle where the tool
/// reaches, so its greatest is found by golden section across the
/// triangle's lines one way, each line's own greatest by golden section
/// along it, over the stretch of lines the tool reaches, found by halving.
/// `None` where it reaches none of it.
fn drop_apart(vee: Vee, stock: (f64, f64), tri: &[DVec3; 3], c: DVec2) -> Option<f64> {
    let reach = vee.radius + stock.0;
    let [p0, p1, p2] = *tri;
    let (e1, e2) = (p1 - p0, p2 - p0);
    let at = |s: f64, t: f64| {
        let q = p0 + e1 * s + e2 * t;
        grown_lowest(vee, stock, q.truncate().distance(c)).map_or(f64::NEG_INFINITY, |h| q.z - h)
    };
    // The line `s` across, `t` from 0 to `1 - s`: where on it the tool
    // reaches, a circle's quadratic.
    let span = |s: f64| -> Option<(f64, f64)> {
        let a = (p0 + e1 * s).truncate() - c;
        let d = e2.truncate();
        let (qa, qb, qc) = (d.dot(d), 2.0 * a.dot(d), a.dot(a) - reach * reach);
        let disc = qb * qb - 4.0 * qa * qc;
        if disc < 0.0 {
            return None;
        }
        let root = disc.sqrt();
        let (lo, hi) = (
            ((-qb - root) / (2.0 * qa)).max(0.0),
            ((-qb + root) / (2.0 * qa)).min(1.0 - s),
        );
        (lo <= hi).then_some((lo, hi))
    };
    let line = |s: f64| span(s).map(|(lo, hi)| -least(|t| -at(s, t), (lo, hi)));
    // How far the line `s` across is from the axis: convex in `s`.
    let apart = |s: f64| {
        let a = (p0 + e1 * s).truncate();
        camcraft_geom::mesh::distance_to_segment(c, a, a + e2.truncate() * (1.0 - s))
    };
    let g = 0.5 * (5.0_f64.sqrt() - 1.0);
    let (mut p, mut q) = (0.0, 1.0);
    for _ in 0..90 {
        let (m1, m2) = (q - g * (q - p), p + g * (q - p));
        if apart(m1) > apart(m2) {
            p = m1;
        } else {
            q = m2;
        }
    }
    let nearest = [0.5 * (p + q), 0.0, 1.0]
        .into_iter()
        .min_by(|a, b| apart(*a).total_cmp(&apart(*b)))
        .unwrap();
    if apart(nearest) > reach {
        return None;
    }
    // Out from the nearest line each way to where the tool reaches no more.
    let edge = |outside: f64| {
        if apart(outside) <= reach {
            return outside;
        }
        let (mut i, mut o) = (nearest, outside);
        for _ in 0..90 {
            let m = 0.5 * (i + o);
            if apart(m) <= reach {
                i = m;
            } else {
                o = m;
            }
        }
        i
    };
    let best = -least(
        |s| -line(s).unwrap_or(f64::NEG_INFINITY),
        (edge(0.0), edge(1.0)),
    );
    best.is_finite().then_some(best)
}

/// A V-bit grown by stock to leave, all round or more one way than the
/// other, is held as convex pieces ([`Grown`]): where they come to rest,
/// each dropped exactly, the highest of them, is where the tool grown comes
/// to rest, worked out apart from its profile alone ([`drop_apart`]), to
/// within the hundred-thousandth of a millimetre the fixtures' answer is held
/// to: on a corner, where a triangle falls away steeply from it; on an edge,
/// where it falls away steeply from one side; and on facets of four slopes,
/// so the rounded tip, the flank and the rounded rim each hold it somewhere.
/// For 60° and 90° V-bits, sharp and with a flat tip.
#[test]
fn a_vbit_grown_is_held_to_one_worked_out_apart() {
    let vees =
        [(90.0, 0.0), (90.0, 0.5), (60.0, 0.0), (60.0, 0.5)].map(|(angle, tip): (f64, f64)| Vee {
            radius: 3.0,
            tip,
            half_angle: (angle / 2.0).to_radians(),
        });
    // All round, more beside, more down, and beside alone.
    let stocks = [(0.5, 0.5), (1.0, 0.4), (0.4, 1.0), (0.8, 0.0)];
    // A corner at the origin, the triangle falling away steeply from it in
    // +X; the tool beyond it on the X axis, so it rests on the corner.
    let corner = [
        dvec3(0.0, 0.0, 0.0),
        dvec3(12.0, -2.0, -40.0),
        dvec3(12.0, 2.0, -40.0),
    ];
    // An edge along X, rising from -5 to 5, the triangle falling away
    // steeply from it in +Y; the tool on its other side.
    let edge = [
        dvec3(-20.0, 0.0, -5.0),
        dvec3(20.0, 0.0, 5.0),
        dvec3(0.0, 12.0, -40.0),
    ];
    let mut cases: Vec<([DVec3; 3], DVec2)> = Vec::new();
    for d in [0.0, 0.3, 1.7, 3.3, 3.9] {
        cases.push((corner, dvec2(-d, 0.0)));
    }
    for c in [
        dvec2(0.0, 0.0),
        dvec2(1.3, -0.4),
        dvec2(-2.0, -1.9),
        dvec2(0.7, -3.25),
    ] {
        cases.push((edge, c));
    }
    for slope in [10.0_f64, 40.0, 55.0, 70.0] {
        let k = slope.to_radians().tan();
        let facet = [
            dvec3(-40.0, -40.0, -40.0 * k),
            dvec3(40.0, -40.0, 40.0 * k),
            dvec3(0.0, 40.0, 0.0),
        ];
        for c in [dvec2(0.0, 0.0), dvec2(1.1, -0.6), dvec2(-2.3, 1.7)] {
            cases.push((facet, c));
        }
    }
    let (mut worst, mut held) = (0.0_f64, 0);
    for vee in vees {
        for stock in stocks {
            let grown =
                Grown::of(&vee.cutter(), Allowance::new(stock.0, stock.1).unwrap()).unwrap();
            let pieces = if stock.0.min(stock.1) > 0.0 { 3 } else { 1 };
            assert_eq!(grown.pieces().len(), pieces, "{vee:?} {stock:?}");
            for (tri, c) in &cases {
                let found = grown
                    .pieces()
                    .iter()
                    .filter_map(|p| p.drop_triangle(c.x, c.y, tri))
                    .reduce(f64::max);
                let apart = drop_apart(vee, stock, tri, *c);
                match (found, apart) {
                    (Some(f), Some(a)) => {
                        worst = worst.max((f - a).abs());
                        held += 1;
                        assert!(
                            (f - a).abs() <= 1e-5,
                            "{vee:?} {stock:?} {tri:?} at {c}: found {f}, apart {a}"
                        );
                    }
                    (None, None) => {}
                    _ => {
                        panic!("{vee:?} {stock:?} {tri:?} at {c}: found {found:?}, apart {apart:?}")
                    }
                }
            }
        }
    }
    eprintln!("{held} drops held to the answer worked out apart, worst {worst:e} mm");
    assert!(held > 300, "{held}");
}

/// A cone grown all round by a ball is the very pieces a setup's fixtures
/// grow it to, bit for bit, each set as far below the real tip as it is
/// above the fixtures' tool's: one construction, both ways.
#[test]
fn a_cone_grown_by_a_ball_is_the_fixtures_pieces() {
    let cone = Cone::new(3.0, 0.25, 40.0_f64.to_radians()).unwrap();
    let by = 0.7;
    let grown = Grown::of(&Cutter::Cone(cone), Allowance::isotropic(by).unwrap()).unwrap();
    let shared = ball_grown_cone(&cone, by).unwrap();
    assert_eq!(grown.pieces().len(), 3);
    for (piece, (shape, above)) in grown.pieces().iter().zip(shared) {
        assert_eq!(*piece.shape(), shape);
        assert_eq!(piece.tip_offset().to_bits(), (0.0 - above).to_bits());
        assert_eq!(*piece.base(), Cutter::Cone(cone));
        assert_eq!(*piece.allowance(), Allowance::isotropic(by).unwrap());
    }
}

/// Every tool and stock [`EffectiveTool::of`] takes is one piece, that very
/// tool: a flat, a ball and a corner radius grown or shrunk, and a cone with
/// no stock or shrunk all round. Nothing it took moves.
#[test]
fn what_one_tool_takes_is_one_piece_of_it() {
    let tools: [Cutter; 4] = [
        Flat::new(3.0).unwrap().into(),
        Ball::new(3.0).unwrap().into(),
        Bullnose::new(3.0, 1.0).unwrap().into(),
        Cone::new(3.0, 0.5, 45.0_f64.to_radians()).unwrap().into(),
    ];
    let mut ones = 0;
    for tool in tools {
        for (radial, axial) in [(0.0, 0.0), (0.5, 0.5), (0.4, 0.1), (-0.2, -0.2)] {
            let stock = Allowance::new(radial, axial).unwrap();
            let Ok(one) = EffectiveTool::of(&tool, stock) else {
                continue;
            };
            ones += 1;
            assert_eq!(
                Grown::of(&tool, stock).unwrap(),
                Grown::One(one),
                "{tool:?} {stock:?}"
            );
        }
    }
    assert_eq!(ones, 14);
}
