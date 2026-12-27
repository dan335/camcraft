use super::*;
use crate::cutter::allowance::{Allowance, EffectiveTool};
use crate::cutter::dropcutter::DropCutter;
use crate::cutter::keep_out::{KeepOut, Sweep, Touch};
use crate::cutter::surfaces::{Group, PartSurfaces};
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use camcraft_job::tool_shape::{Ball, Bullnose, Cone, Cutter, Flat, ToolProfile};
use glam::{DVec2, dvec2};

/// A stream of numbers in `[0, 1)`, the same every run.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        f64::from(u32::try_from(self.0 >> 40).unwrap()) / f64::from(1u32 << 24)
    }

    fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

/// Every kind of tool a drop serves: a flat, a ball, a bullnose, a sharp
/// V-bit and a cone with a flat tip, as they are, grown by stock to leave and
/// shrunk by a tolerance.
fn tools() -> Vec<EffectiveTool> {
    let cutters: [Cutter; 5] = [
        Flat::new(3.0).unwrap().into(),
        Ball::new(3.0).unwrap().into(),
        Bullnose::new(3.0, 1.0).unwrap().into(),
        Cone::new(3.0, 0.0, std::f64::consts::FRAC_PI_4)
            .unwrap()
            .into(),
        Cone::new(3.0, 0.5, 0.5).unwrap().into(),
    ];
    let mut out = Vec::new();
    for c in cutters {
        out.push(EffectiveTool::of(&c, Allowance::none()).unwrap());
        out.push(EffectiveTool::of(&c, Allowance::isotropic(-0.05).unwrap()).unwrap());
        if matches!(c, Cutter::Bullnose(_)) {
            out.push(EffectiveTool::of(&c, Allowance::new(0.5, 0.2).unwrap()).unwrap());
        }
    }
    out
}

/// A mesh of the triangles given.
fn mesh(tris: &[[DVec3; 3]]) -> TriMesh {
    let vertices: Vec<DVec3> = tris.iter().flatten().copied().collect();
    let triangles = (0..tris.len())
        .map(|k| {
            let o = u32::try_from(3 * k).unwrap();
            [o, o + 1, o + 2]
        })
        .collect();
    TriMesh::new(vertices, triangles).unwrap()
}

/// Four-cornered faces, each two triangles.
fn quads(quads: &[[DVec3; 4]]) -> TriMesh {
    let tris: Vec<[DVec3; 3]> = quads
        .iter()
        .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
        .collect();
    mesh(&tris)
}

fn close(a: DVec3, b: DVec3, tol: f64) -> bool {
    a.distance(b) <= tol
}

/// A random triangle near the origin, and a point to drop at near it.
fn random_case(r: &mut Seeded) -> ([DVec3; 3], DVec2) {
    let corner = |r: &mut Seeded| {
        dvec3(
            r.between(-4.0, 4.0),
            r.between(-4.0, 4.0),
            r.between(-2.0, 2.0),
        )
    };
    let tri = [corner(r), corner(r), corner(r)];
    (tri, dvec2(r.between(-5.0, 5.0), r.between(-5.0, 5.0)))
}

/// The contact drop onto one triangle comes to rest at the plain drop's
/// height, exactly, for every kind of tool, on random triangles and places;
/// the point it names is on the triangle, and the tool there, its tip at that
/// height, touches it: the point is as high above the tip as the tool's
/// profile at its distance from the axis.
#[test]
fn the_contact_drop_is_the_plain_drop() {
    let mut r = Seeded(5);
    let mut touched = 0;
    for tool in tools() {
        for _ in 0..3000 {
            let (tri, c) = random_case(&mut r);
            let plain = tool.drop_triangle(c.x, c.y, &tri);
            let contact = tool.contact_triangle(c.x, c.y, &tri);
            assert_eq!(plain, contact.map(|k| k.z), "{tool:?} {tri:?} {c}");
            let Some(k) = contact else { continue };
            touched += 1;
            let d = k.at.truncate().distance(c);
            let rise = tool.height_at(d.min(tool.max_radius())).unwrap();
            let shape_tip = k.z - tool.above_contact();
            assert!(
                (k.at.z - shape_tip - rise).abs() < 1e-6,
                "{tool:?} {tri:?} {c}: {k:?} at {d} rises {rise}"
            );
            assert!((k.normal.length() - 1.0).abs() < 1e-9, "{k:?}");
            assert!(k.normal.z >= -1e-12, "{k:?}");
        }
    }
    assert!(touched > 5000, "{touched}");
}

/// Where the surface the tip moves on is smooth, the contact's normal is
/// that of the drop's own surface, found by differences a millionth of a
/// millimetre either side.
#[test]
fn the_normal_is_the_drops_own() {
    let mut r = Seeded(7);
    let mut checked = 0;
    for tool in tools() {
        for _ in 0..3000 {
            let (tri, c) = random_case(&mut r);
            let Some(k) = tool.contact_triangle(c.x, c.y, &tri) else {
                continue;
            };
            let h = 1e-6;
            let at = |dx: f64, dy: f64| tool.contact_triangle(c.x + dx, c.y + dy, &tri);
            let around = [at(h, 0.0), at(-h, 0.0), at(0.0, h), at(0.0, -h)];
            // Smooth only where the same feature holds the tool all round,
            // and not on a crease of the tool at a corner or under a tip.
            let same = around
                .iter()
                .all(|a| a.is_some_and(|a| a.feature == k.feature && a.at.distance(k.at) < 1e-3));
            let d = k.at.truncate().distance(c);
            let (inside, outside) = tool.slopes(d);
            let creased = (outside - inside).abs() > 1e-9 && !(inside.is_infinite());
            let sharp = matches!(k.feature, Feature::Corner(_)) && creased
                || d < 1e-6 && outside > 0.0
                || k.normal.z < 0.05;
            if !same || sharp {
                continue;
            }
            let [px, mx, py, my] = around.map(|a| a.map_or(0.0, |a| a.z));
            let (gx, gy) = ((px - mx) / (2.0 * h), (py - my) / (2.0 * h));
            let want = dvec3(-gx, -gy, 1.0).normalize();
            assert!(
                k.normal.distance(want) < 1e-4,
                "{tool:?} {tri:?} {c}: {k:?}, the drop's own {want}"
            );
            checked += 1;
        }
    }
    assert!(checked > 5000, "{checked}");
}

/// A plane at a slope: each tool rests where its closed form says, on the
/// face, and the normal is the face's.
#[test]
fn on_a_plane_at_a_slope() {
    let s: f64 = 0.4;
    let plane = |x: f64| s * x;
    let tri = [
        dvec3(-20.0, -20.0, plane(-20.0)),
        dvec3(20.0, -20.0, plane(20.0)),
        dvec3(0.0, 20.0, plane(0.0)),
    ];
    let n = dvec3(-s, 0.0, 1.0).normalize();
    let root = (1.0 + s * s).sqrt();
    let cases: [(Cutter, f64); 4] = [
        (Flat::new(3.0).unwrap().into(), 3.0 * s),
        (Ball::new(3.0).unwrap().into(), 3.0 * (root - 1.0)),
        (
            Bullnose::new(3.0, 1.0).unwrap().into(),
            2.0 * s + (root - 1.0),
        ),
        (
            Cone::new(3.0, 0.0, std::f64::consts::FRAC_PI_4)
                .unwrap()
                .into(),
            0.0,
        ),
    ];
    for (tool, above) in cases {
        let k = tool.contact_triangle(1.0, 2.0, &tri).unwrap();
        assert!((k.z - (plane(1.0) + above)).abs() < 1e-9, "{tool:?} {k:?}");
        assert_eq!(k.feature, Feature::Facet, "{tool:?}");
        assert!(close(k.normal, n, 1e-9), "{tool:?} {k:?}");
        assert_eq!(k.kind, Kind::Rests);
    }
}

/// A ridge, two faces falling either side of a level edge: a ball just off
/// it rests on the edge, its normal from the edge to its centre; a flat mill
/// rests on it by its face, level; a flat mill's rim across a rising edge is
/// square to the edge and to the rim.
#[test]
fn over_a_straight_edge() {
    let ridge = [
        [
            dvec3(0.0, -10.0, 0.0),
            dvec3(0.0, 10.0, 0.0),
            dvec3(-10.0, 0.0, -10.0),
        ],
        [
            dvec3(0.0, 10.0, 0.0),
            dvec3(0.0, -10.0, 0.0),
            dvec3(10.0, 0.0, -10.0),
        ],
    ];
    let ball: Cutter = Ball::new(3.0).unwrap().into();
    let k = ball.contact_triangle(0.5, 1.0, &ridge[0]).unwrap();
    let zc = (9.0_f64 - 0.25).sqrt();
    assert!((k.z - (zc - 3.0)).abs() < 1e-9, "{k:?}");
    assert!(matches!(k.feature, Feature::Edge(_)), "{k:?}");
    assert!(close(k.at, dvec3(0.0, 1.0, 0.0), 1e-9), "{k:?}");
    assert!(close(k.normal, dvec3(0.5, 0.0, zc) / 3.0, 1e-9), "{k:?}");

    let flat: Cutter = Flat::new(3.0).unwrap().into();
    let k = flat.contact_triangle(0.5, 1.0, &ridge[0]).unwrap();
    assert!(
        k.z.abs() < 1e-12 && matches!(k.feature, Feature::Edge(_)),
        "{k:?}"
    );
    assert!(close(k.normal, DVec3::Z, 1e-12), "{k:?}");

    // An edge rising along Y, its rim crossing it.
    let rising = [
        dvec3(0.0, -10.0, -5.0),
        dvec3(0.0, 10.0, 5.0),
        dvec3(-10.0, 0.0, -10.0),
    ];
    let k = flat.contact_triangle(1.0, 0.0, &rising).unwrap();
    assert!(matches!(k.feature, Feature::Edge(_)), "{k:?}");
    let e = (rising[1] - rising[0]).normalize();
    let u = (k.at.truncate() - dvec2(1.0, 0.0)).normalize();
    let tangent = dvec3(-u.y, u.x, 0.0);
    assert!(
        k.normal.dot(e).abs() < 1e-9 && k.normal.dot(tangent).abs() < 1e-9,
        "{k:?}"
    );
}

/// A peak: a ball rests on its corner, its normal from the corner to its
/// centre; a flat mill on it by its face; a sharp V-bit's tip on it, up.
#[test]
fn over_a_corner() {
    let peak = [
        dvec3(0.0, 0.0, 0.0),
        dvec3(10.0, -10.0, -10.0),
        dvec3(10.0, 10.0, -10.0),
    ];
    let ball: Cutter = Ball::new(3.0).unwrap().into();
    let k = ball.contact_triangle(0.3, 0.2, &peak).unwrap();
    let zc = (9.0_f64 - 0.13).sqrt();
    assert_eq!(k.feature, Feature::Corner(0), "{k:?}");
    assert!(close(k.normal, dvec3(0.3, 0.2, zc) / 3.0, 1e-9), "{k:?}");
    let flat: Cutter = Flat::new(3.0).unwrap().into();
    let k = flat.contact_triangle(0.3, 0.2, &peak).unwrap();
    assert_eq!(k.feature, Feature::Corner(0), "{k:?}");
    assert!(close(k.normal, DVec3::Z, 1e-12), "{k:?}");
    let vee: Cutter = Cone::new(3.0, 0.0, 0.3).unwrap().into();
    let k = vee.contact_triangle(0.0, 0.0, &peak).unwrap();
    assert_eq!(k.feature, Feature::Corner(0), "{k:?}");
    assert!(close(k.normal, DVec3::Z, 1e-12), "{k:?}");
    // On a rising edge, up made square to it.
    let rising = [
        dvec3(0.0, -10.0, -1.0),
        dvec3(0.0, 10.0, 1.0),
        dvec3(-10.0, 0.0, -10.0),
    ];
    let k = vee.contact_triangle(0.0, 2.0, &rising).unwrap();
    assert!(matches!(k.feature, Feature::Edge(_)), "{k:?}");
    let e = (rising[1] - rising[0]).normalize();
    assert!(
        close(k.normal, (DVec3::Z - e * e.z).normalize(), 1e-9),
        "{k:?}"
    );
}

/// In a vee the ball is held twice, by both faces, at two places; just off
/// its middle, by one; on the line two triangles of one face share, by one
/// place.
#[test]
fn in_a_vee_it_is_held_twice() {
    let vee = mesh(&[
        [
            dvec3(0.0, -10.0, 0.0),
            dvec3(-10.0, -10.0, 10.0),
            dvec3(0.0, 10.0, 0.0),
        ],
        [
            dvec3(0.0, 10.0, 0.0),
            dvec3(10.0, 10.0, 10.0),
            dvec3(0.0, -10.0, 0.0),
        ],
    ]);
    let dc = DropCutter::new(&vee);
    let ball = EffectiveTool::of(&Ball::new(3.0).unwrap().into(), Allowance::none()).unwrap();
    let held = dc.contact_at(&ball, 0.0, 1.0).unwrap();
    assert!(
        (held.z - (3.0 * 2.0_f64.sqrt() - 3.0)).abs() < 1e-9,
        "{held:?}"
    );
    let other = held.crease.expect("held twice");
    assert_ne!(other.triangle, held.by.triangle);
    // Each face touched where the ball's centre, 3√2 up, is 3 from it.
    let s = 3.0 / 2.0_f64.sqrt();
    let xs = [held.by.contact.at.x, other.contact.at.x];
    assert!(xs.iter().all(|x| (x.abs() - s).abs() < 1e-9), "{held:?}");
    assert!(xs[0] * xs[1] < 0.0, "{held:?}");
    let off = dc.contact_at(&ball, 0.1, 1.0).unwrap();
    assert!(off.crease.is_none(), "{off:?}");
    // One face of two triangles: held at one place on their shared line.
    let floor = synthetic::plane(0.0, 10.0);
    let dc = DropCutter::new(&floor);
    for (x, y) in [(0.0, 0.0), (1.0, 1.0), (-2.0, -2.0), (3.0, -1.0)] {
        let held = dc.contact_at(&ball, x, y).unwrap();
        assert_eq!(Some(held.z), dc.drop_at(&ball, x, y));
        assert!(held.crease.is_none(), "{held:?}");
    }
}

/// The contact drop over a mesh rests where the plain drop does, exactly, at
/// random places over a dome, a step and a plate with a hole; and over a part
/// in groups it says which group holds the tool and whether it is machined.
#[test]
fn the_contact_drop_over_a_mesh_is_the_plain_drop() {
    let shapes = [
        synthetic::uv_sphere(8.0, 24, 32),
        synthetic::step(4.0, 12.0),
        synthetic::plate_with_hole(12.0, 5.0, 4.0, 32),
    ];
    let mut r = Seeded(3);
    for mesh in &shapes {
        let dc = DropCutter::new(mesh);
        for tool in tools() {
            for _ in 0..200 {
                let (x, y) = (r.between(-14.0, 14.0), r.between(-14.0, 14.0));
                let held = dc.contact_at(&tool, x, y);
                assert_eq!(
                    held.map(|h| h.z),
                    dc.drop_at(&tool, x, y),
                    "{tool:?} {x} {y}"
                );
            }
        }
    }
    // The step in groups: its plateau avoided and grown, its wall and shelf
    // machined.
    let step = synthetic::step(5.0, 10.0);
    let points = step.vertices().to_vec();
    let group = |first: usize, machined: bool, grow: f64| {
        Group::new(
            TriMesh::new(points.clone(), step.triangles()[first..first + 2].to_vec()).unwrap(),
            Allowance::new(grow, grow).unwrap(),
            machined,
        )
    };
    let part = PartSurfaces::grouped(vec![
        group(0, false, 0.5),
        group(4, true, 0.0),
        group(2, true, 0.0),
    ]);
    let ball = EffectiveTool::of(&Ball::new(2.0).unwrap().into(), Allowance::none()).unwrap();
    let seat = part.under(&ball).unwrap();
    for x in [-5.0, -1.0, 1.0, 2.4, 6.0] {
        let held = seat.contact_at(x, 0.0).unwrap();
        assert_eq!(Some(held.z), seat.drop_at(x, 0.0), "{x}");
        let on_plateau = held.by.group == 0;
        assert_eq!(held.by.machined, !on_plateau, "{x}: {held:?}");
    }
    assert_eq!(seat.contact_at(-5.0, 0.0).unwrap().by.group, 0);
    assert_eq!(seat.contact_at(6.0, 0.0).unwrap().by.group, 2);
}

/// A seat over `mesh` for `tool`, as it is.
fn sweep_over(mesh: &TriMesh, tool: Cutter) -> (PartSurfaces<'_>, EffectiveTool) {
    let part = PartSurfaces::whole(DropCutter::new(mesh));
    (part, EffectiveTool::of(&tool, Allowance::none()).unwrap())
}

/// Where `tool` moved from `a` to `b` over `mesh` first goes into it.
fn first(mesh: &TriMesh, tool: Cutter, a: DVec3, b: DVec3) -> Touch {
    let (part, tool) = sweep_over(mesh, tool);
    let seat = part.under(&tool).unwrap();
    Sweep::new(&seat).first_entry(a, b)
}

/// Pushed level against an upright wall, a flat mill and a ball meet it with
/// their sides, where their full radius reaches it, the contact the low end
/// of the line they touch, its normal level and away from the wall.
#[test]
fn pushed_level_against_an_upright_wall() {
    // 4 high over X < 0.
    let step = synthetic::step(4.0, 20.0);
    let (a, b) = (dvec3(10.0, 0.0, 1.0), dvec3(-10.0, 0.0, 1.0));
    let Touch::At { t, by, .. } = first(&step, Flat::new(3.0).unwrap().into(), a, b) else {
        panic!("a flat mill pushed into a wall touches it")
    };
    assert!((t - 7.0 / 20.0).abs() < 1e-9, "{t}");
    assert!(close(by.contact.at, dvec3(0.0, 0.0, 1.0), 1e-9), "{by:?}");
    assert!(close(by.contact.normal, DVec3::X, 1e-12), "{by:?}");
    assert_eq!(by.contact.kind, Kind::Side { up_to: 4.0 }, "{by:?}");
    // A ball's side starts at its equator.
    let (a, b) = (dvec3(10.0, 0.0, 0.5), dvec3(-10.0, 0.0, 0.5));
    let Touch::At { t, by, .. } = first(&step, Ball::new(3.0).unwrap().into(), a, b) else {
        panic!("a ball pushed into a wall touches it")
    };
    assert!((t - 7.0 / 20.0).abs() < 1e-9, "{t}");
    assert!(close(by.contact.at, dvec3(0.0, 0.0, 3.5), 1e-9), "{by:?}");
    assert!(matches!(by.contact.kind, Kind::Side { .. }), "{by:?}");
}

/// Against a wall at a draft: leaning away, a flat mill's rim meets it at the
/// tip's height and rests on it, its normal the face's; leaning over it, the
/// tool's side meets its top edge first.
#[test]
fn pushed_level_against_a_wall_at_a_draft() {
    let away = quads(&[[
        dvec3(0.0, -10.0, 0.0),
        dvec3(0.0, 10.0, 0.0),
        dvec3(-1.0, 10.0, 4.0),
        dvec3(-1.0, -10.0, 4.0),
    ]]);
    let flat: Cutter = Flat::new(3.0).unwrap().into();
    let (a, b) = (dvec3(10.0, 0.0, 1.0), dvec3(-10.0, 0.0, 1.0));
    let Touch::At { t, by, .. } = first(&away, flat, a, b) else {
        panic!("touches")
    };
    assert!((t - (10.0 - 2.75) / 20.0).abs() < 1e-9, "{t}");
    assert_eq!(by.contact.kind, Kind::Rests, "{by:?}");
    assert_eq!(by.contact.feature, Feature::Facet, "{by:?}");
    assert!(
        close(by.contact.normal, dvec3(4.0, 0.0, 1.0).normalize(), 1e-9),
        "{by:?}"
    );
    let over = quads(&[[
        dvec3(0.0, -10.0, 0.0),
        dvec3(1.0, -10.0, 4.0),
        dvec3(1.0, 10.0, 4.0),
        dvec3(0.0, 10.0, 0.0),
    ]]);
    let Touch::At { t, by, .. } = first(&over, flat, a, b) else {
        panic!("touches")
    };
    assert!((t - 6.0 / 20.0).abs() < 1e-9, "{t}");
    assert!(matches!(by.contact.kind, Kind::Side { .. }), "{by:?}");
    assert!(matches!(by.contact.feature, Feature::Edge(_)), "{by:?}");
    assert!(close(by.contact.at, dvec3(1.0, 0.0, 4.0), 1e-9), "{by:?}");
    assert!(close(by.contact.normal, DVec3::X, 1e-12), "{by:?}");
}

/// A box's corner: a flat mill passing it a hair out of reach touches
/// nothing; a hair within, it meets the corner's upright edge with its side,
/// where its circle first reaches it, its normal from the corner to its axis.
#[test]
fn pushed_level_past_a_corner() {
    let block = quads(&[
        [
            dvec3(-10.0, -10.0, 2.0),
            dvec3(0.0, -10.0, 2.0),
            dvec3(0.0, 0.0, 2.0),
            dvec3(-10.0, 0.0, 2.0),
        ],
        [
            dvec3(-10.0, 0.0, 0.0),
            dvec3(-10.0, 0.0, 2.0),
            dvec3(0.0, 0.0, 2.0),
            dvec3(0.0, 0.0, 0.0),
        ],
        [
            dvec3(0.0, 0.0, 0.0),
            dvec3(0.0, 0.0, 2.0),
            dvec3(0.0, -10.0, 2.0),
            dvec3(0.0, -10.0, 0.0),
        ],
    ]);
    let flat: Cutter = Flat::new(1.0).unwrap().into();
    let past = first(&block, flat, dvec3(5.0, 1.01, 1.0), dvec3(-5.0, 1.01, 1.0));
    assert_eq!(past, Touch::Never);
    let Touch::At { t, by, .. } =
        first(&block, flat, dvec3(5.0, 0.95, 1.0), dvec3(-5.0, 0.95, 1.0))
    else {
        panic!("touches")
    };
    let x = (1.0_f64 - 0.95 * 0.95).sqrt();
    assert!((t - (5.0 - x) / 10.0).abs() < 1e-9, "{t}");
    assert!(close(by.contact.at, dvec3(0.0, 0.0, 1.0), 1e-9), "{by:?}");
    assert!(
        close(by.contact.normal, dvec3(x, 0.95, 0.0), 1e-9),
        "{by:?}"
    );
    // Started inside the block's reach, below its top, it starts in.
    let inside = first(&block, flat, dvec3(-5.0, 0.5, 1.0), dvec3(-5.0, 5.0, 1.0));
    assert_eq!(inside, Touch::StartsIn);
}

/// Moved level along a floor at its tip's height towards a wall, the tool
/// touches the floor at once, standing on it, and goes into the part only
/// where the wall rises above it: its side at the wall, its full radius off.
/// Level with the top of the wall it never goes in; started inside the
/// wall's reach below its top, it starts in.
#[test]
fn a_first_entry_leaves_out_the_floor_the_tool_stands_on() {
    let step = synthetic::step(4.0, 20.0);
    for tool in [
        Flat::new(3.0).unwrap().into(),
        Ball::new(3.0).unwrap().into(),
    ] {
        let (part, tool) = sweep_over(&step, tool);
        let seat = part.under(&tool).unwrap();
        let sweep = Sweep::new(&seat);
        let (a, b) = (dvec3(10.0, 0.0, 0.0), dvec3(-10.0, 0.0, 0.0));
        let Touch::At { t, tip, by } = sweep.first_entry(a, b) else {
            panic!("{tool:?} goes into the wall")
        };
        assert!((t - 7.0 / 20.0).abs() < 1e-12, "{tool:?} {t}");
        assert!(matches!(by.contact.kind, Kind::Side { .. }), "{by:?}");
        assert!(close(by.contact.normal, DVec3::X, 1e-12), "{by:?}");
        assert!(seat.drop_at(tip.x, tip.y).is_some_and(|z| z <= 1e-9));
        assert!(seat.drop_at(tip.x - 1e-6, tip.y).is_some_and(|z| z > 0.5));
        let top = sweep.first_entry(dvec3(10.0, 0.0, 4.0), dvec3(-10.0, 0.0, 4.0));
        assert_eq!(top, Touch::Never, "{tool:?}");
        let inside = sweep.first_entry(dvec3(-1.0, 0.0, 1.0), dvec3(10.0, 0.0, 1.0));
        assert_eq!(inside, Touch::StartsIn, "{tool:?}");
    }
}

/// A rounded edge: a quarter round of eight faces from a level top down to
/// an upright face.
fn rolled_over() -> TriMesh {
    let mut rounded = Vec::new();
    let steps = 8;
    let arc = |k: u32| {
        let a = f64::from(k) / f64::from(steps) * std::f64::consts::FRAC_PI_2;
        (-2.0 + 2.0 * a.sin(), -2.0 + 2.0 * a.cos())
    };
    rounded.push([
        dvec3(-10.0, -10.0, 0.0),
        dvec3(-2.0, -10.0, 0.0),
        dvec3(-2.0, 10.0, 0.0),
        dvec3(-10.0, 10.0, 0.0),
    ]);
    for k in 0..steps {
        let ((x0, z0), (x1, z1)) = (arc(k), arc(k + 1));
        rounded.push([
            dvec3(x0, -10.0, z0),
            dvec3(x0, 10.0, z0),
            dvec3(x1, 10.0, z1),
            dvec3(x1, -10.0, z1),
        ]);
    }
    rounded.push([
        dvec3(0.0, -10.0, -2.0),
        dvec3(0.0, 10.0, -2.0),
        dvec3(0.0, 10.0, -10.0),
        dvec3(0.0, -10.0, -10.0),
    ]);
    quads(&rounded)
}

/// Level moves at several heights over a floor at a level with a wall (at
/// the floor's own height among them), a slope, a rolled-over edge and a
/// dome, with every kind of tool: the first entry is where looking along the
/// move a ten-thousandth of a millimetre apart first finds the drop more than
/// a hair above the tip, to that spacing; the tool there is clear to
/// rounding, and a micron on it is in. A move started in the part starts in.
#[test]
fn the_first_entry_is_where_dense_sampling_finds_it() {
    let shapes = [
        synthetic::step(4.0, 14.0),
        synthetic::inclined_plane(0.3, 0.1, 0.0, 14.0),
        rolled_over(),
        synthetic::uv_sphere(8.0, 24, 32),
    ];
    let heights: [&[f64]; 4] = [
        &[0.0, 1.3, 4.0],
        &[-1.7, 0.2, 2.9],
        &[-3.0, -1.4, -0.3, 0.0],
        &[0.0, 3.1, 6.5],
    ];
    let (mut entries, mut starts) = (0, 0);
    for (mesh, zs) in shapes.iter().zip(heights) {
        let dc = DropCutter::new(mesh);
        for tool in tools() {
            let part = PartSurfaces::whole(DropCutter::new(mesh));
            let seat = part.under(&tool).unwrap();
            let sweep = Sweep::new(&seat);
            for &z in zs {
                for (y0, y1) in [(0.37, -1.1), (-4.2, 3.3)] {
                    let (a, b) = (dvec3(12.0, y0, z), dvec3(-12.0, y1, z));
                    let len = a.distance(b);
                    let into = |t: f64| {
                        let p = a.lerp(b, t);
                        dc.drop_at(&tool, p.x, p.y).is_some_and(|h| h - z > 1e-10)
                    };
                    // The first place looked at found in: a hundredth of a
                    // millimetre apart, then a ten-thousandth before it.
                    let (coarse, fine) = (2500u32, 100u32);
                    let first_in = (0..=coarse)
                        .map(|k| f64::from(k) / f64::from(coarse))
                        .find(|&t| into(t))
                        .map(|t| {
                            let from = (t - 1.0 / f64::from(coarse)).max(0.0);
                            (0..=fine)
                                .map(|k| from + f64::from(k) / f64::from(fine) * (t - from))
                                .find(|&s| into(s))
                                .unwrap_or(t)
                        });
                    match sweep.first_entry(a, b) {
                        Touch::Never => assert_eq!(first_in, None, "{tool:?} {a} {b}"),
                        Touch::StartsIn => {
                            starts += 1;
                            assert_eq!(first_in, Some(0.0), "{tool:?} {a} {b}");
                        }
                        Touch::At { t, tip, .. } => {
                            entries += 1;
                            let s = first_in.unwrap();
                            assert!(
                                t <= s && (s - t) * len <= 1.01e-4,
                                "{tool:?} {a} {b}: entry {t} where looking finds {s}"
                            );
                            assert!(
                                dc.drop_at(&tool, tip.x, tip.y)
                                    .is_none_or(|h| h <= z + 1e-9),
                                "{tool:?} {a} {b}: in at the entry {t}"
                            );
                            let on = a.lerp(b, (t + 1e-6 / len).min(1.0));
                            assert!(
                                dc.drop_at(&tool, on.x, on.y).is_some_and(|h| h > z),
                                "{tool:?} {a} {b}: not in a micron past {t}"
                            );
                        }
                    }
                }
            }
            // Started a millimetre or more under where it would rest: under
            // the step's top, or the dome's.
            let inside = sweep.first_entry(dvec3(-1.0, 0.3, 1.0), dvec3(9.0, 0.3, 1.0));
            if dc.drop_at(&tool, -1.0, 0.3).is_some_and(|h| h > 2.0) {
                starts += 1;
                assert_eq!(inside, Touch::StartsIn, "{tool:?}");
            }
        }
    }
    assert!(
        entries > 200 && starts > 0,
        "{entries} entries, {starts} started in"
    );
}

/// A ball resting on the top edge of an upright wall by its full radius,
/// its centre the slack short of its radius from the wall: shrunk by the
/// slack it is the slack clear of the edge and of the wall below, so a move
/// along the wall there keeps out. On a part of the tests' jobs (ops_3d) such
/// a move was refused as 2.40 mm in, at the slack from the wall to rounding.
#[test]
fn a_ball_its_shrunk_radius_from_a_wall_it_rests_on_keeps_out() {
    let step = synthetic::step(4.0, 20.0);
    let (part, tool) = sweep_over(&step, Ball::new(3.0).unwrap().into());
    let seat = part.under(&tool).unwrap();
    let keep = KeepOut::new(&seat, 0.05);
    // Within rounding of the shrunk radius, either side: on ops_3d the centre was 1.2e-14 past it.
    for x in [
        3.0 - 0.05,
        2.95,
        2.95 + 1.2e-14,
        2.95 + 4e-15,
        2.95 - 1.2e-14,
    ] {
        let z = seat.drop_at(x, 0.0).unwrap();
        // On the edge, by the full radius.
        assert!(
            (z - (4.0 + (9.0 - x * x).sqrt() - 3.0)).abs() < 1e-9,
            "{x}: {z}"
        );
        let v = keep.straight(dvec3(x, -1.0, z), dvec3(x, 1.0, z));
        assert!(v.clear(), "at x {x}: {v:?}");
    }
}

/// The four triangles of ops_3d's part next to the move CC112 refused as
/// 2.40 mm in, a flat top at 20 and the upright face at y -13 below it, and
/// that move: its end is a 3 mm ball resting on the top edge of the face, its
/// axis 2.95 from it to rounding.
fn ops_3d_wall() -> (TriMesh, (DVec3, DVec3)) {
    let (x0, x1, x2) = (-26.0, 7.0, -24.392_304_845_413_3);
    let tris = [
        [
            dvec3(x0, -13.0, 20.0),
            dvec3(-30.0, -20.0, 20.0),
            dvec3(x1, -13.0, 20.0),
        ],
        [
            dvec3(x0, -13.0, 20.0),
            dvec3(x1, -13.0, 20.0),
            dvec3(x2, -13.0, 14.0),
        ],
        [
            dvec3(x1, -13.0, 14.0),
            dvec3(x2, -13.0, 14.0),
            dvec3(x1, -13.0, 20.0),
        ],
        [
            dvec3(x0, -13.0, 20.0),
            dvec3(x2, -13.0, 14.0),
            dvec3(x2, 13.0, 14.0),
        ],
    ];
    let a = dvec3(
        -21.372_671_175_769_078,
        -10.038_843_601_433_02,
        17.481_669_156_103_03,
    );
    let b = dvec3(
        -21.333_214_348_782_853,
        -10.049_999_999_999_999,
        17.545_435_605_731_79,
    );
    (mesh(&tris), (a, b))
}

/// The same, along that move: shrunk by the slack, the tool is the slack
/// clear of the edge all along it.
#[test]
fn the_move_ops_3d_was_refused_for_keeps_out() {
    let (part, (a, b)) = ops_3d_wall();
    let (surfaces, tool) = sweep_over(&part, Ball::new(3.0).unwrap().into());
    let seat = surfaces.under(&tool).unwrap();
    assert!((seat.drop_at(b.x, b.y).unwrap() - b.z).abs() < 1e-9);
    let v = KeepOut::new(&seat, 0.05).straight(a, b);
    assert!(v.clear(), "{v:?}");
}

/// The tool of that move shrunk by the slack, moved along it and level past
/// the same edge at the height it ends at, its axis the shrunk radius from
/// the face to rounding: it is the slack clear of the part, so it touches
/// nothing, where a triangle past its radius by rounding was taken as one it
/// could touch with its tip.
#[test]
fn the_shrunk_tool_past_ops_3d_s_wall_touches_nothing() {
    let (part, (a, b)) = ops_3d_wall();
    let shrunk = EffectiveTool::of(
        &Ball::new(3.0).unwrap().into(),
        Allowance::isotropic(-0.05).unwrap(),
    )
    .unwrap();
    let surfaces = PartSurfaces::whole(DropCutter::new(&part));
    let seat = surfaces.under(&shrunk).unwrap();
    let sweep = Sweep::new(&seat);
    assert_eq!(sweep.first_entry(a, b), Touch::Never);
    // Along the edge, the face's top running level in X there.
    let level = (b - DVec3::X * 0.5, b + DVec3::X * 0.5);
    assert_eq!(sweep.first_entry(level.0, level.1), Touch::Never);
    assert_eq!(sweep.first_entry(level.1, level.0), Touch::Never);
    // The full tool, resting on the edge all along that line, keeps out.
    let (surfaces, tool) = sweep_over(&part, Ball::new(3.0).unwrap().into());
    let seat = surfaces.under(&tool).unwrap();
    for x in [level.0.x, b.x, level.1.x] {
        assert!((seat.drop_at(x, b.y).unwrap() - b.z).abs() < 1e-9, "{x}");
    }
    let v = KeepOut::new(&seat, 0.05).straight(level.0, level.1);
    assert!(v.clear(), "{v:?}");
}
