// The cases the stages of an operation's work are held by (decision 0127),
// one for each strategy: what it is cut out of, the job it runs, and every
// setting that first reaches a stage after its strategy's own paths.
//
// camcraft-core's `run::tests_views` holds each case's program made through
// the stages to the program made with every stage given everything, and
// camcraft-session's `store::tests_kept` holds it, made with what an earlier
// run kept, to the program made afresh. Both read this one file, so that
// both hold the very same cases: each includes it in a module of its own
// that names camcraft-core `cc`, and it reads nothing of either crate but
// what camcraft-core makes public. It is formatted by hand (`rustfmt` on
// it), as `cargo fmt` does not follow an `include!`.

use camcraft_geom::mesh::TriMesh;
use camcraft_geom::synthetic;
use camcraft_geom::topology::Body;
use glam::{DVec2, DVec3, dvec2, dvec3};

use cc::job::{
    Entry, FeatureRef, FeedOptimization, Finishing, FixtureDef, Height, HeightRef, Holder, HolderClearance,
    HolderMode, HolderSegment, Job, Leads, Linking, Machine, Material, Operation, Retraction, Selection, StockSpec,
    StrategySpec, Tabs, ToolKind, ToolSpec,
};
use cc::setup::features::{find_edge, find_face};

/// Every strategy, by name, each with its case here.
pub(super) const STRATEGIES: [&str; 27] = [
    "parallel",
    "scallop",
    "3d-spiral",
    cc::job::GRAIN_FINISH,
    "contour",
    "ramp",
    "pencil",
    "project",
    "morph",
    "flat",
    "spiral",
    "radial",
    "morphed-spiral",
    "pocket-clearing",
    "adaptive",
    "profile",
    "pocket",
    "face",
    "drill",
    "bore",
    "circular",
    "thread",
    "slot",
    "trace",
    "chamfer-2d",
    "engrave",
    "adaptive-2d",
];

/// A dome, roughed in Z levels leaving stock with a flat mill, then finished
/// with a ball in parallel passes; traverses 6 mm over the stock. Its model is
/// called `dome`. camcraft-core's own test job.
const JOB: &str = r#"
version = 6
tolerance = 0.05

[tools.rough]
kind = "flat"
diameter = 6.0
number = 1

[tools.finish]
kind = "ball"
diameter = 4.0
number = 2

[[model]]
name = "dome"
path = "dome.stl"
units = "mm"

[[layout]]
name = "block"

[[layout.part]]
model = "dome"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [1.0, 1.0, 2.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "block"

[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
tool = "rough"
passes = { stepdown = 2.5, stepover = 3.0, feed = 1800.0, stock_to_leave = { radial = 0.5, axial = 0.5 } }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }

[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "finish"
passes = { stepover = 0.8, feed = 2000.0 }
heights = { clearance = { ref = "stock-top", offset = 6.0 } }
"#;

/// The bowl grain finished with a 4 mm ball, its stock's grain along Y; a
/// 6 mm flat beside it.
const BOWL_JOB: &str = r#"
version = 6
tolerance = 0.05

[tools.ball]
kind = "ball"
diameter = 4.0
number = 1

[tools.rough]
kind = "flat"
diameter = 6.0
number = 2

[[model]]
name = "bowl"
path = "bowl.stl"
units = "mm"

[[layout]]
name = "block"

[[layout.part]]
model = "bowl"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [6.0, 6.0, 0.0]
material = { kind = "hardwood", grain = "y" }

[[setup]]
name = "top"

[[setup.place]]
layout = "block"

[[setup.operation]]
name = "finish"
strategy = "grain-finish"
tool = "ball"
passes = { stepover = 0.8, feed = 2000.0 }
heights = { clearance = { ref = "stock-top", offset = 6.0 }, bottom = { ref = "model-bottom", offset = 1.0 } }
"#;

/// A plate 16 across at Z0 with two ridges 2 wide and 1 high standing across
/// it along Y, about X-3.5 and X3.5, with their faces named: the plate 0, the
/// first ridge's top 1 and its sides 2, the second's top 3 and its sides 4.
fn ridges() -> Body {
    let plate = synthetic::plane(0.0, 8.0);
    let ridge = |x: f64| {
        let r = synthetic::cuboid(dvec3(x - 1.0, -9.0, 0.0), dvec3(x + 1.0, 9.0, 1.0));
        // Its bottom, on the plate, is not part of it.
        TriMesh::new(r.vertices().to_vec(), r.triangles()[2..].to_vec()).unwrap()
    };
    let (first, second) = (ridge(-3.5), ridge(3.5));
    let mesh = TriMesh::merged(&[&plate, &first, &second]).unwrap();
    let mut labels = vec![0; plate.len()];
    for (top, sides) in [(1, 2), (3, 4)] {
        labels.extend([top, top]);
        labels.extend(std::iter::repeat_n(sides, first.len() - 2));
    }
    Body::with_faces(mesh, labels, 5).unwrap()
}

/// The job's finish alone over the ridges, a new operation of `strategy`
/// with its 4 mm ball, its passes 1 mm apart, to a tolerance of 0.1 mm;
/// a projection along, and a morph between, the ridges' edges.
fn on_ridges(strategy: &str) -> Job {
    let mut job: Job = toml::from_str(JOB).unwrap();
    job.tolerance = 0.1;
    job.setups[0].operations.retain(|op| op.name == "finish");
    let op = &mut job.setups[0].operations[0];
    op.passes.stepover = 1.0;
    op.strategy = StrategySpec::named(strategy).unwrap();
    let edges: &[[f64; 3]] = match strategy {
        "project" => &[
            [-4.5, 0.0, 1.0],
            [-2.5, 0.0, 1.0],
            [2.5, 0.0, 1.0],
            [4.5, 0.0, 1.0],
        ],
        "morph" => &[[-4.5, 0.0, 1.0], [4.5, 0.0, 1.0]],
        _ => &[],
    };
    op.selection.edges = edges
        .iter()
        .map(|&at| FeatureRef {
            model: "dome".into(),
            index: 0,
            at,
        })
        .collect();
    job
}

/// A block 40 by 20 by 10 mm about the origin with a blind slot along X in its
/// top, its ends' centres at (-8, 0) and (8, 0), 6 mm wide, its floor at 6 mm:
/// faces named as a file would name them (top, bottom, outside, floor, the
/// two straight walls and the two round ends), the round ends' edges circles.
fn slotted_block() -> Body {
    use std::f64::consts::TAU;
    let (half, r, floor, top) = (8.0, 3.0, 6.0, 10.0);
    let (wx, wy) = (20.0, 10.0);
    // Where a ray from the middle at `a` leaves the slot, and the block.
    let slot_at = |a: f64| {
        let u = DVec2::from_angle(a);
        if u.y.abs() > 1e-12 && (r / u.y.abs() * u.x).abs() <= half + 1e-12 {
            return u * (r / u.y.abs());
        }
        let c = dvec2(half.copysign(u.x), 0.0);
        let b = u.dot(c);
        u * (b + (b * b - c.length_squared() + r * r).sqrt())
    };
    let block_at = |a: f64| {
        let u = DVec2::from_angle(a);
        u * (wx / u.x.abs()).min(wy / u.y.abs())
    };
    // Rays through every corner of either, and evenly between.
    let mut angles: Vec<f64> = (0..96).map(|i| TAU * f64::from(i) / 96.0).collect();
    for (x, y) in [(half, r), (wx, wy)] {
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            angles.push((sy * y).atan2(sx * x).rem_euclid(TAU));
        }
    }
    angles.sort_by(f64::total_cmp);
    angles.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let n = u32::try_from(angles.len()).unwrap();
    let mut v = Vec::new();
    // Rings: slot at the top, slot at the floor, block at the top and bottom.
    for (z, slot) in [(top, true), (floor, true), (top, false), (0.0, false)] {
        for &a in &angles {
            let p = if slot { slot_at(a) } else { block_at(a) };
            v.push(p.extend(z));
        }
    }
    v.push(DVec3::new(0.0, 0.0, floor));
    v.push(DVec3::new(0.0, 0.0, 0.0));
    let (floor_mid, bottom_mid) = (4 * n, 4 * n + 1);
    let at = |ring: u32, i: u32| ring * n + i % n;
    let mut t = Vec::new();
    let mut labels = Vec::new();
    for i in 0..n {
        let j = i + 1;
        let (st0, st1, sf0, sf1) = (at(0, i), at(0, j), at(1, i), at(1, j));
        let (ot0, ot1, ob0, ob1) = (at(2, i), at(2, j), at(3, i), at(3, j));
        let a0 = angles[i as usize];
        let a1 = if j == n {
            angles[0] + TAU
        } else {
            angles[j as usize]
        };
        let m = slot_at((a0 + a1) / 2.0);
        let wall = if m.x.abs() <= half + 1e-9 {
            if m.y > 0.0 { 4 } else { 5 }
        } else if m.x > 0.0 {
            6
        } else {
            7
        };
        for (tri, face) in [
            ([st0, ot0, ot1], 0),
            ([st0, ot1, st1], 0),
            ([ob0, bottom_mid, ob1], 1),
            ([ob0, ob1, ot1], 2),
            ([ob0, ot1, ot0], 2),
            ([floor_mid, sf0, sf1], 3),
            ([sf0, st1, sf1], wall),
            ([sf0, st0, st1], wall),
        ] {
            t.push(tri);
            labels.push(face);
        }
    }
    Body::with_faces(TriMesh::new(v, t).unwrap(), labels, 8).unwrap()
}

/// The slotted block's slot's floor, at 6 mm.
const FLOOR: [f64; 3] = [0.0, 0.0, 6.0];

/// The edges round the slotted block's slot's floor, by a point on each.
const FLOOR_EDGES: [[f64; 3]; 4] = [
    [0.0, 3.0, 6.0],
    [11.0, 0.0, 6.0],
    [0.0, -3.0, 6.0],
    [-11.0, 0.0, 6.0],
];

/// The slotted block's slot's top rim, by a point on each of its four edges.
const RIM: [[f64; 3]; 4] = [
    [0.0, 3.0, 10.0],
    [11.0, 0.0, 10.0],
    [0.0, -3.0, 10.0],
    [-11.0, 0.0, 10.0],
];

/// The slotted block's top outline, 40 by 20 at 10 mm, by a point on each
/// side.
const OUTLINE: [[f64; 3]; 4] = [
    [0.0, 10.0, 10.0],
    [20.0, 0.0, 10.0],
    [0.0, -10.0, 10.0],
    [-20.0, 0.0, 10.0],
];

/// A point on the wall of the plate's 8 mm hole.
const HOLE_WALL: [f64; 3] = [4.0, 0.0, 2.5];

/// Points round each ring of the bowl.
const AROUND: u32 = 180;

/// The bowl's radii at `theta` from +X: its floor's edge, the top of its
/// inside wall, the outside of its rim and its skirt.
fn radii(theta: f64) -> [f64; 4] {
    let floor = 12.0 + 3.0 * theta.cos() + 1.5 * (2.0 * theta).sin();
    let wall = floor + 0.6 + 2.7 * (1.0 + theta.sin());
    let rim = wall + 3.0;
    [floor, wall, rim, rim + 4.0]
}

/// A bowl standing on Z0 round the origin, its floor at 2 mm and its rim at
/// 12, with its faces named: the floor 0, the inside wall 1, the rim 2, the
/// outside wall 3, down a slope and then an upright skirt, and its base 4.
fn bowl() -> Body {
    let ring = |i: usize| move |theta: f64| radii(theta)[i];
    let (a, b, c, d) = (ring(0), ring(1), ring(2), ring(3));
    ringed(
        &[(&a, 2.0), (&b, 12.0), (&c, 12.0), (&d, 4.0), (&d, 0.0)],
        &[1, 2, 3, 3],
        4,
    )
}

/// A body of rings round the origin, ring `i` [`AROUND`] points `rings[i].0`
/// of `theta` from it at height `rings[i].1`, out from the first: closed over
/// from the middle of the first on face 0, each strip from a ring to the
/// next on face `faces[i]`, and closed under from below the last on face
/// `base`.
fn ringed(rings: &[(&dyn Fn(f64) -> f64, f64)], faces: &[u32], base: u32) -> Body {
    let n = AROUND;
    let mut v = vec![dvec3(0.0, 0.0, rings[0].1)];
    for (radius, z) in rings {
        for k in 0..n {
            let theta = std::f64::consts::TAU * f64::from(k) / f64::from(n);
            let r = radius(theta);
            v.push(dvec3(r * theta.cos(), r * theta.sin(), *z));
        }
    }
    let under = u32::try_from(v.len()).unwrap();
    v.push(dvec3(0.0, 0.0, rings[rings.len() - 1].1));
    let at = |ring: u32, k: u32| 1 + ring * n + k % n;
    let last = u32::try_from(rings.len() - 1).unwrap();
    let (mut t, mut labels) = (Vec::new(), Vec::new());
    for k in 0..n {
        t.push([0, at(0, k), at(0, k + 1)]);
        labels.push(0);
        for (ring, &face) in faces.iter().enumerate() {
            let ring = u32::try_from(ring).unwrap();
            t.push([at(ring, k), at(ring + 1, k), at(ring + 1, k + 1)]);
            t.push([at(ring, k), at(ring + 1, k + 1), at(ring, k + 1)]);
            labels.extend([face, face]);
        }
        t.push([under, at(last, k + 1), at(last, k)]);
        labels.push(base);
    }
    let count = base.max(faces.iter().copied().max().unwrap_or(0)) + 1;
    Body::with_faces(TriMesh::new(v, t).unwrap(), labels, count).unwrap()
}

/// The faces and edges of `body`, the model `dome`, nearest each of `faces`
/// and `edges`, picked.
fn picks_at(body: &Body, faces: &[[f64; 3]], edges: &[[f64; 3]]) -> Selection {
    let pick = |at: [f64; 3]| FeatureRef {
        model: "dome".into(),
        index: 0,
        at,
    };
    Selection {
        faces: faces
            .iter()
            .map(|&at| FeatureRef {
                index: find_face(body, &pick(at), 0.01).unwrap().index,
                ..pick(at)
            })
            .collect(),
        edges: edges
            .iter()
            .map(|&at| FeatureRef {
                index: find_edge(body, &pick(at), 0.01).unwrap().index,
                ..pick(at)
            })
            .collect(),
    }
}

/// A 90° V-bit 6 mm across, its flutes `flutes` long.
fn v_bit(number: u32, flutes: Option<f64>) -> ToolSpec {
    let job: Job = toml::from_str(JOB).unwrap();
    ToolSpec {
        kind: ToolKind::Cone,
        diameter: 6.0,
        angle: Some(90.0),
        number,
        flute_length: flutes,
        ..job.tools["rough"].clone()
    }
}

/// What a case is cut out of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum On {
    /// A plate with two ridges on it, a clamp between them at its far end.
    Ridges,
    /// A block with a slot in its top.
    Slotted,
    /// A plate with a hole through it.
    Plate,
    /// That plate in a sheet, cut out of it, the layout's tabs holding it.
    Sheet,
    /// A bowl, its floor 10 mm below its rim, in a block 6 mm wider all
    /// round.
    Bowl,
}

impl On {
    pub(super) fn body(self) -> Body {
        match self {
            On::Ridges => ridges(),
            On::Slotted => slotted_block(),
            On::Plate | On::Sheet => Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 48)),
            On::Bowl => bowl(),
        }
    }

    /// The name its job gives the model.
    pub(super) fn model(self) -> &'static str {
        match self {
            On::Bowl => "bowl",
            On::Ridges | On::Slotted | On::Plate | On::Sheet => "dome",
        }
    }
}

/// `JOB`'s tool `name` made `diameter` across, with a shank 4 mm wider than
/// it from `flutes` up and a holder 30 mm across 20 mm above its tip: so
/// that, with flutes shorter than the ridges are high, how the rest of the
/// tool is kept clear changes where it can go.
fn held(job: &Job, name: &str, flutes: f64) -> ToolSpec {
    let tool = &job.tools[name];
    ToolSpec {
        flute_length: Some(flutes),
        shoulder_length: Some(flutes),
        shank_diameter: Some(tool.diameter + 4.0),
        stickout: Some(20.0),
        holder: Some(Holder {
            name: "test holder".into(),
            segments: vec![HolderSegment::cylinder(30.0, 20.0)],
        }),
        ..tool.clone()
    }
}

/// The job a case of `strategy` runs, and what it is cut out of: one
/// operation of the strategy, set up as that strategy's own tests set it up.
pub(super) fn case(strategy: &str) -> (On, Job) {
    let on = match strategy {
        "slot" | "engrave" | "trace" | "chamfer-2d" | "pocket" | "adaptive-2d" => On::Slotted,
        "drill" | "bore" | "circular" | "thread" => On::Plate,
        "profile" => On::Sheet,
        cc::job::GRAIN_FINISH | "adaptive" => On::Bowl,
        _ => On::Ridges,
    };
    let body = on.body();
    if on == On::Bowl {
        // The grain finish lays its lines along the stock's grain over a
        // part ringed round its middle, and refuses any other: its own
        // tests' bowl, the ball's flutes shorter than the bowl is deep.
        // Adaptive clearing goes down into the bowl, closed all round, by
        // its own helixes or ramps, which how it goes into material
        // shapes: the flat's flutes shorter than the bowl is deep too.
        let mut job: Job = toml::from_str(BOWL_JOB).unwrap();
        for (name, flutes) in [("ball", 3.0), ("rough", 4.0)] {
            let tool = held(&job, name, flutes);
            job.tools.insert(name.into(), tool);
        }
        if strategy == "adaptive" {
            let op = &mut job.setups[0].operations[0];
            op.strategy = StrategySpec::named(strategy).unwrap();
            op.tool = Some("rough".into());
            op.passes.stepdown = Some(3.0);
            op.passes.stepover = 2.5;
        }
        return (on, job);
    }
    if on == On::Ridges {
        // The ridges all machined, with the 4 mm ball; those that clear,
        // and a flat finish, with the 6 mm flat. Each tool's flutes are
        // shorter than the ridges are high, and a clamp stands between them.
        let mut job = on_ridges(strategy);
        for name in ["rough", "finish"] {
            let tool = held(&job, name, 0.8);
            job.tools.insert(name.into(), tool);
        }
        job.setups[0].fixtures.push(
            toml::from_str::<FixtureDef>(
                "name = \"clamp\"\nshape = \"box\"\nsize = [3.0, 3.0]\n\
                 x = { from = \"at\", coordinate = 0.0 }\ny = { from = \"max\", offset = -2.0 }\n\
                 top = { ref = \"stock-top\", offset = 3.0 }\nclearance = 1.0\n",
            )
            .unwrap(),
        );
        let op = &mut job.setups[0].operations[0];
        if matches!(strategy, "flat" | "pocket-clearing" | "adaptive" | "face") {
            op.tool = Some("rough".into());
            op.passes.stepdown = Some(1.0);
            op.passes.stepover = 2.5;
        }
        // Those that go down by levels, a stepdown apart.
        if matches!(strategy, "contour" | "ramp") {
            op.passes.stepdown = Some(1.0);
        }
        return (on, job);
    }
    let mut job: Job = toml::from_str(JOB).unwrap();
    // A 2D chamfer of the block's outline, in a block exactly its size.
    if strategy == "chamfer-2d" {
        job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
            models: vec![],
            margin: [0.0, 0.0, 0.0],
            below: 0.0,
        };
    }
    job.setups[0].operations.clear();
    let small = ToolSpec {
        diameter: 4.0,
        ..job.tools["rough"].clone()
    };
    job.tools.insert("small".into(), small);
    job.tools.insert("vee".into(), v_bit(1, Some(10.0)));
    job.tools.insert("vbit".into(), v_bit(3, None));
    job.tools.insert(
        "drill".into(),
        toml::from_str::<ToolSpec>("kind = \"drill\"\ndiameter = 8.0\nnumber = 3\n").unwrap(),
    );
    job.tools.insert(
        "mill".into(),
        ToolSpec {
            kind: ToolKind::ThreadMill,
            diameter: 5.0,
            pitch: Some(1.0),
            number: 4,
            flute_length: Some(1.0),
            shoulder_length: Some(8.0),
            shank_diameter: Some(6.0),
            ..ToolSpec::default()
        },
    );
    let mut op = Operation::new("op", StrategySpec::named(strategy).unwrap());
    op.passes.feed = 1200.0;
    let (tool, faces, edges): (&str, &[[f64; 3]], &[[f64; 3]]) = match strategy {
        "slot" => ("rough", &[], &FLOOR_EDGES),
        "engrave" => ("vee", &[], &RIM),
        "trace" | "chamfer-2d" => ("vbit", &[], &OUTLINE),
        "pocket" | "adaptive-2d" => ("small", &[FLOOR], &[]),
        "drill" => ("drill", &[], &[[4.0, 0.0, 5.0]]),
        "bore" | "circular" => ("rough", &[HOLE_WALL], &[]),
        "thread" => ("mill", &[HOLE_WALL], &[]),
        _ => ("rough", &[], &[]),
    };
    op.tool = Some(tool.into());
    op.selection = picks_at(&body, faces, edges);
    match &mut op.strategy {
        StrategySpec::Trace { axial_offset, .. } => *axial_offset = -0.5,
        StrategySpec::Chamfer2d {
            width, clearance, ..
        } => (*width, *clearance) = (1.0, 0.6),
        StrategySpec::Thread {
            pitch,
            pitch_diameter_offset,
            ..
        } => (*pitch, *pitch_diameter_offset) = (1.0, 0.4),
        _ => {}
    }
    match strategy {
        "bore" | "circular" => op.passes.stepover = 5.7,
        // The block's whole outline cleared, not the slot: in the slot the
        // tool has no room for its leads, its order or its corners to show.
        "pocket" => op.passes.stepdown = Some(2.0),
        // The slot, whose floor is picked.
        "adaptive-2d" => {
            op.outline = cc::job::Outline::Selection;
            op.passes.stepdown = Some(2.0);
        }
        "profile" => {
            op.passes.stepdown = Some(2.0);
            job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
                models: vec![],
                margin: [10.0, 10.0, 0.0],
                below: 0.0,
            };
            job.layouts[0].tabs = Some(
                toml::from_str::<Tabs>("width = 4.0\nheight = 2.0\nspacing = 30.0\n").unwrap(),
            );
        }
        _ => {}
    }
    job.setups[0].operations.push(op);
    (on, job)
}

/// A setting that first reaches a stage after the strategy's own paths, set
/// well away from its default ([`Operation::seen_by`]).
pub(super) type Later = (&'static str, fn(&mut Operation));

/// The first of `choices` that is not `now`.
fn other<T: PartialEq + Copy>(now: T, choices: &[T]) -> T {
    *choices.iter().find(|c| **c != now).unwrap()
}

/// The `n`th way, from 0, of going into material that `op`'s strategy
/// offers other than the one `op` asks: the strategy's own first (none
/// given), or one it offers by name. The last there is where it offers
/// fewer; `op`'s own where it offers no choice.
fn other_entry(op: &Operation, n: usize) -> Option<Entry> {
    let offered = op.strategy.uses().entries;
    let others: Vec<Option<Entry>> = [None]
        .into_iter()
        .chain(offered.iter().copied().map(Some))
        .filter(|e| !offered.is_empty() && *e != op.linking.entry)
        .collect();
    others
        .get(n)
        .or(others.last())
        .copied()
        .unwrap_or(op.linking.entry)
}

/// Whether setting `name` of [`LATER`] is one `op`'s strategy can be
/// given: every one but how it goes into material, where it offers no
/// choice of that.
pub(super) fn offered(name: &str, op: &Operation) -> bool {
    !name.starts_with("entry") || !op.strategy.uses().entries.is_empty()
}

/// Every setting the views leave out of a stage before the last, each set
/// otherwise than the new operation of its strategy has it.
pub(super) const LATER: [Later; 16] = [
    ("smoothing", |op| {
        op.passes.smoothing = true;
        op.passes.smoothing_tolerance = Some(0.03);
    }),
    ("feed optimization", |op| {
        op.passes.feed_optimization = Some(FeedOptimization {
            max_directional_change: 25.0,
            reduced_feed_radius: Some(2.5),
            reduced_feed_distance: Some(1.5),
            reduced_feed: Some(400.0),
            only_inner_corners: false,
        });
    }),
    ("order", |op| {
        op.linking.reorder = !Linking::default().reorder
    }),
    ("reverse", |op| {
        op.linking.allow_reverse = !Linking::default().allow_reverse;
    }),
    ("clearance height", |op| {
        op.heights.clearance = Height {
            reference: HeightRef::StockTop,
            offset: 17.0,
        };
    }),
    ("retract height", |op| {
        op.heights.retract = Height {
            reference: HeightRef::StockTop,
            offset: 4.5,
        };
    }),
    ("retraction", |op| {
        op.linking.retraction = other(
            op.linking.retraction,
            &[Retraction::Full, Retraction::Minimum],
        );
    }),
    ("lead radius", |op| op.linking.lead_radius = Some(1.7)),
    ("leads", |op| {
        op.linking.leads = Some(Leads {
            radius: Some(1.3),
            sweep: 60.0,
            straight: Some(0.6),
            vertical: Some(0.9),
        });
    }),
    ("entry, the first other", |op| {
        op.linking.entry = other_entry(op, 0);
    }),
    ("entry, the second other", |op| {
        op.linking.entry = other_entry(op, 1);
    }),
    ("ramp angle", |op| op.linking.ramp_angle = 7.0),
    ("helix diameter", |op| op.linking.helix_diameter = Some(2.6)),
    ("ramp stepdown", |op| op.linking.ramp_stepdown = Some(0.4)),
    ("holder trimmed", |op| {
        op.passes.holder = HolderClearance {
            mode: HolderMode::Trim,
            shank_clearance: 0.8,
            holder_clearance: 2.5,
        };
    }),
    ("holder pulled away", |op| {
        op.passes.holder = HolderClearance {
            mode: HolderMode::PullAway,
            shank_clearance: 1.2,
            holder_clearance: 3.0,
        };
    }),
];

/// The machine [`with_feeds_read`] gives a case, by name.
pub(super) const FED_ON: &str = "router";

/// `job`, a case's, with everything on that works a feed out by another:
/// finishing passes with a feed of their own, corners slowed, feeds eased
/// against the stock's grain, and clearing fed from the cut on a machine
/// that says how it moves; and, `fitted`, its moves smoothed.
pub(super) fn with_feeds_read(mut job: Job, fitted: bool) -> Job {
    let machine: Machine = toml::from_str(
        "post = \"grbl\"\nfastest_feed = 2600.0\n[motion]\n\
         top_speed = [6000.0, 5000.0, 1500.0]\nacceleration = [700.0, 700.0, 300.0]\n\
         junction_deviation = 0.006\n",
    )
    .unwrap();
    job.machines.insert(FED_ON.into(), machine);
    // So that the chip is known, by which feeds are eased.
    for tool in job.tools.values_mut() {
        tool.flutes = Some(2);
    }
    job.layouts[0].stocks[0].material =
        Some(toml::from_str::<Material>("kind = \"hardwood\"\ngrain = \"y\"\n").unwrap());
    let op = &mut job.setups[0].operations[0];
    let uses = op.strategy.uses();
    if uses.finishing {
        op.passes.finishing = Some(Finishing {
            passes: Some(1),
            stepover: Some(0.2),
            feed: Some(650.0),
            repeat: false,
        });
    }
    op.passes.feed_optimization = Some(FeedOptimization {
        max_directional_change: 25.0,
        reduced_feed_radius: Some(2.5),
        reduced_feed_distance: Some(1.5),
        reduced_feed: Some(400.0),
        only_inner_corners: false,
    });
    op.passes.use_grain = fitted && uses.grain;
    op.passes.smoothing = fitted;
    if let StrategySpec::Adaptive { feed_from_cut, .. }
    | StrategySpec::Adaptive2d { feed_from_cut, .. } = &mut op.strategy
    {
        *feed_from_cut = true;
    }
    job
}

/// Every setting of an operation that is a feed, or that only feeds are
/// worked out from, each set well away from what the cases have.
pub(super) const FEEDS: [Later; 8] = [
    ("cutting feed", |op| op.passes.feed = 1111.0),
    ("finishing feed", |op| {
        op.passes.finishing = op.passes.finishing.map(|f| Finishing {
            feed: Some(555.0),
            ..f
        });
    }),
    ("plunge feed", |op| op.linking.plunge_feed = 222.0),
    ("ramp feed", |op| op.linking.ramp_feed = Some(333.0)),
    ("retract feed", |op| op.linking.retract_feed = 2222.0),
    ("spindle speed", |op| op.passes.rpm = Some(7777)),
    ("corner feed", |op| {
        op.passes.feed_optimization = op.passes.feed_optimization.map(|f| FeedOptimization {
            reduced_feed: Some(300.0),
            ..f
        });
    }),
    ("feed against the grain", |op| {
        op.passes.against_grain_feed = 35.0;
    }),
];
