use super::*;
use camcraft_geom::mesh::{TriMesh, distance_to_segment};
use camcraft_geom::synthetic;
use camcraft_job::tool_shape::Flat;
use camcraft_sim::stock::{CellRect, Stock, UnderBuilder};
use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
use camcraft_toolpath::cutter::dropcutter::DropCutter;
use camcraft_toolpath::path::toolpath::MoveRole;
use glam::DVec3;
use std::f64::consts::TAU;

const LO: DVec2 = DVec2::new(-12.0, -12.0);
const HI: DVec2 = DVec2::new(12.0, 12.0);

const TOLERANCE: f64 = 0.05;

fn flat(radius: f64) -> EffectiveTool {
    EffectiveTool::new(&Flat::new(radius).unwrap(), Allowance::none()).unwrap()
}

fn rough(
    mesh: &TriMesh,
    radius: f64,
    stock: &HeightMap,
    params: &ClearingParams,
) -> Result<(RatedPath, ClearingReport), StrategyError> {
    let tool = flat(radius);
    let mut reach = LevelReach::new(mesh, &tool, TOLERANCE).unwrap();
    let sweep = Region::rectangle(LO, HI);
    pocket_clearing(
        &mut reach,
        &sweep,
        None,
        &material(stock),
        tool.base(),
        params,
    )
}

fn full_stock(top: f64) -> HeightMap {
    HeightMap::covering(LO, HI, 0.5, top).unwrap()
}

/// `field` as the material: its tops as it holds them, each column solid
/// down to a floor under them all, nothing beneath.
fn material(field: &HeightMap) -> Stock {
    let mut s = Stock::block(LO, HI, 1.0, -100.0, field.pitch()).unwrap();
    assert_eq!((s.top().nx(), s.top().ny()), (field.nx(), field.ny()));
    s.write_cells(CellRect::all(field.nx(), field.ny()), field.data());
    s
}

fn params(top: f64, bottom: f64) -> ClearingParams {
    ClearingParams {
        stepdown: 2.0,
        stepover: 3.0,
        top,
        bottom,
        ..Default::default()
    }
}

#[test]
fn rejects_unusable_parameters() {
    let mesh = synthetic::plane(0.0, 20.0);
    let radius = 3.0;
    let stock = full_stock(10.0);
    for bad in [
        ClearingParams {
            stepdown: 0.0,
            ..params(10.0, 0.0)
        },
        ClearingParams {
            stepover: -1.0,
            ..params(10.0, 0.0)
        },
        params(0.0, 10.0),
    ] {
        assert!(rough(&mesh, radius, &stock, &bad).is_err());
    }
}

/// The point of threading stock: material already removed is not cut again.
#[test]
fn stock_already_cleared_is_not_cut_again() {
    let mesh = synthetic::plane(0.0, 20.0);
    let radius = 3.0;

    let full = rough(&mesh, radius, &full_stock(10.0), &params(10.0, 0.0))
        .unwrap()
        .1;
    // Same job, but the stock is already down to the plate.
    let done = rough(&mesh, radius, &full_stock(0.0), &params(10.0, 0.0))
        .unwrap()
        .1;

    assert!(full.rings > 0, "a full block must need clearing");
    assert_eq!(
        done.rings, 0,
        "stock already at the finished height needs no roughing"
    );
    assert!(done.empty_levels > 0);
}

/// The forbidden region is what keeps the cutter out of the part, and it comes
/// from the model, so nothing may cut below the CL surface at all: not at a
/// point, and not between points.
#[test]
fn a_tall_boss_is_cut_around_not_through() {
    // A step: plateau at 8 on one side, floor at 0 on the other.
    let mesh = synthetic::step(8.0, 20.0);
    let radius = 2.0;
    let stock = full_stock(12.0);
    let (path, report) = rough(&mesh, radius, &stock, &params(12.0, 0.0)).unwrap();
    assert!(report.rings > 0);
    no_cut_below_the_cl_surface(&mesh, &flat(radius), &path);
}

fn no_cut_below_the_cl_surface(mesh: &TriMesh, tool: &EffectiveTool, path: &RatedPath) {
    let dc = DropCutter::new(mesh);
    let mut prev: Option<DVec3> = None;
    for m in path.moves() {
        if m.role == MoveRole::Cut
            && let Some(a) = prev
        {
            for s in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let p = a.lerp(m.to, s);
                if let Some(limit) = dc.drop_at(tool, p.x, p.y) {
                    assert!(
                        p.z >= limit - 1e-6,
                        "cut at {p:?} is below the CL surface {limit}"
                    );
                }
            }
        }
        prev = Some(m.to);
    }
}

/// The complaint that started this: a round part must give round rings, not a
/// staircase. A flat mill against a sphere at level `z` must stay out of the
/// disc of radius `sqrt(r^2 - z^2) + R`, and the ring against it must follow
/// that circle to within the tessellation's own error and the tolerance.
///
/// The tessellated sphere lies inside the true one, so staying out of the true
/// disc less the sag is already staying out of the mesh's; no drop-cutter check
/// is needed on top, and on a mesh this dense it would dominate the run.
#[test]
fn a_round_part_gives_round_rings() {
    let r = 9.0;
    let (lat, lon) = (120, 180);
    let mesh = synthetic::uv_sphere(r, lat, lon);
    let sag = synthetic::uv_sphere_max_sag(r, lat, lon);
    let radius = 2.0;
    let stock = full_stock(r + 2.0);
    let p = ClearingParams {
        stepdown: 2.5,
        stepover: 1.5,
        ..params(r + 2.0, 0.0)
    };
    let (path, _) = rough(&mesh, radius, &stock, &p).unwrap();

    let mut hugging = 0;
    let mut prev: Option<DVec3> = None;
    for m in path.moves() {
        let circle = (r * r - m.to.z * m.to.z).max(0.0).sqrt() + radius;
        if m.role == MoveRole::Cut
            && let Some(a) = prev
            && m.to.z < r
        {
            for s in [0.0, 0.5, 1.0] {
                let q = a.lerp(m.to, s);
                let d = q.truncate().length();
                if d < circle + p.stepover * 0.5 {
                    hugging += 1;
                    assert!(
                        d >= circle - sag - 1e-6,
                        "{q:?} is {:.4} inside the circle",
                        circle - d
                    );
                    assert!(
                        d <= circle + TOLERANCE,
                        "{q:?} is {:.4} outside the circle",
                        d - circle
                    );
                }
            }
        }
        prev = Some(m.to);
    }
    assert!(
        hugging > 100,
        "too few points on the ring against the part: {hugging}"
    );
}

/// After material is gone, rings are clipped to what is left rather than
/// reshaped by it: what remains of each ring lies in material, and every point
/// still comes from the model.
#[test]
fn rest_roughing_clips_rings_to_the_material_left() {
    let mesh = synthetic::plane(0.0, 20.0);
    let radius = 2.0;
    // Half the block already cut down to the plate: x > 0 is clear.
    let mut stock = full_stock(6.0);
    for iy in 0..stock.ny() {
        for ix in 0..stock.nx() {
            if stock.position(ix, iy).unwrap().x > 0.0 {
                stock.set(ix, iy, 0.0);
            }
        }
    }
    let (path, report) = rough(&mesh, radius, &stock, &params(6.0, 0.0)).unwrap();
    assert!(report.rings > 0);
    // The stock outline runs half a cell beyond the last full cell.
    let touch = radius + stock.pitch() * (0.5 + std::f64::consts::SQRT_2) + 0.01;
    for m in path.moves().iter().filter(|m| m.role == MoveRole::Cut) {
        assert!(
            m.to.x <= touch,
            "{:?} cuts where the cutter cannot reach any material",
            m.to
        );
    }
    let full = rough(&mesh, radius, &full_stock(6.0), &params(6.0, 0.0))
        .unwrap()
        .0;
    let cut = |p: &RatedPath| p.moves().iter().filter(|m| m.role == MoveRole::Cut).count();
    assert!(cut(&path) < cut(&full), "clipping removed nothing");
}

/// Slivers cost a retract, a traverse and a plunge. Past some point that is not
/// worth the entry, and the parameter must actually govern it.
#[test]
fn short_rings_are_dropped() {
    let mesh = synthetic::plane(0.0, 20.0);
    let radius = 3.0;
    let stock = full_stock(6.0);

    let keep = ClearingParams {
        min_ring_length: 0.0,
        ..params(6.0, 0.0)
    };
    let drop = ClearingParams {
        min_ring_length: 1.0e6,
        ..params(6.0, 0.0)
    };

    let a = rough(&mesh, radius, &stock, &keep).unwrap().1;
    let b = rough(&mesh, radius, &stock, &drop).unwrap().1;
    assert!(a.rings > 0);
    assert_eq!(b.rings, 0, "an enormous minimum should drop everything");
    assert!(b.rings_too_short > 0);
}

/// Every ring must close, or the cutter leaves a step where it stopped.
#[test]
fn rings_close() {
    let mesh = synthetic::plane(0.0, 20.0);
    let radius = 3.0;
    let (path, _) = rough(&mesh, radius, &full_stock(6.0), &params(6.0, 0.0)).unwrap();

    let mut start: Option<DVec3> = None;
    let mut closed = 0;
    let mut prev: Option<DVec3> = None;
    for m in path.moves() {
        if m.role == MoveRole::Link {
            if let (Some(s), Some(p)) = (start, prev) {
                assert!(
                    (s - p).length() < 1e-6,
                    "ring did not close: {s:?} vs {p:?}"
                );
                closed += 1;
            }
            start = Some(m.to);
        }
        prev = Some(m.to);
    }
    if let (Some(s), Some(p)) = (start, prev) {
        assert!((s - p).length() < 1e-6, "last ring did not close");
        closed += 1;
    }
    assert!(closed > 0, "expected closed rings");
}

#[test]
fn levels_never_go_below_the_bottom() {
    let mesh = synthetic::plane(-20.0, 20.0);
    let radius = 3.0;
    let stock = full_stock(10.0);
    let p = ClearingParams {
        stepdown: 3.0,
        ..params(10.0, -5.0)
    };
    let (path, _) = rough(&mesh, radius, &stock, &p).unwrap();
    for m in path.moves() {
        assert!(m.to.z >= -5.0 - 1e-9, "cut below the bottom: {:?}", m.to);
    }
}

/// How far `at` is from the nearest of `passes`, seen from above.
fn off_the_passes(passes: &[(f64, Vec<DVec2>)], at: DVec2) -> f64 {
    passes
        .iter()
        .flat_map(|(_, pts)| pts.iter().zip(pts.iter().skip(1)))
        .map(|(&a, &b)| distance_to_segment(at, a, b))
        .fold(f64::INFINITY, f64::min)
}

/// Each run of cutting in `path`, with the level it is at.
fn passes_of(path: &RatedPath) -> Vec<(f64, Vec<DVec2>)> {
    let mut out: Vec<(f64, Vec<DVec2>)> = Vec::new();
    for m in path.moves() {
        match m.role {
            MoveRole::Link => out.push((m.to.z, vec![m.to.truncate()])),
            _ => {
                if let Some((_, pts)) = out.last_mut() {
                    pts.push(m.to.truncate());
                }
            }
        }
    }
    out
}

/// Where an earlier setup took the material from under the tops, as one
/// turned over does: over `x > 0`, the block stands only from 5 up to its top
/// at 10. A level clears what stands between it and the level above it, so
/// the level at 4 clears the millimetre from 5 to 6 that the level at 6
/// left, and the levels at 2 and 0, with nothing between them and the level
/// above, stay over `x < 0`. Asked only whether material stands at its own
/// height, the level at 4 would have left that millimetre. With nothing
/// beneath, every level clears the whole block, as it always did.
#[test]
fn a_level_clears_only_what_stands_between_it_and_the_level_above() {
    let mesh = synthetic::plane(-20.0, 20.0);
    let radius = 3.0;
    let solid = material(&full_stock(10.0));
    let mut b = UnderBuilder::new(solid.clone());
    let f = solid.top();
    for iy in 0..f.ny() {
        for ix in 0..f.nx() {
            if f.position(ix, iy).unwrap().x > 0.0 {
                b.remove(ix, iy, -101.0, 5.0);
            }
        }
    }
    let carried = b.build().unwrap();
    assert!(carried.under().is_some());
    let run = |stock: &Stock| {
        let tool = flat(radius);
        let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
        let sweep = Region::rectangle(LO, HI);
        let (path, _) = pocket_clearing(
            &mut reach,
            &sweep,
            None,
            stock,
            tool.base(),
            &params(10.0, 0.0),
        )
        .unwrap();
        // The furthest along X each level's passes go.
        let mut most: Vec<(f64, f64)> = Vec::new();
        for (z, pts) in passes_of(&path) {
            let x = pts.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
            match most.iter_mut().find(|(at, _)| (at - z).abs() < 1e-9) {
                Some((_, m)) => *m = m.max(x),
                None => most.push((z, x)),
            }
        }
        most
    };
    let at = |most: &[(f64, f64)], z: f64| {
        most.iter()
            .find(|(at, _)| (at - z).abs() < 1e-9)
            .map_or(f64::NEG_INFINITY, |(_, x)| *x)
    };
    let carried = run(&carried);
    let solid = run(&solid);
    // Into the far half, as the whole block is cleared.
    for z in [8.0, 6.0, 4.0] {
        assert!(at(&carried, z) > 8.0, "{z}: {carried:?}");
    }
    // Over the near half and the cutter's reach past it, no further.
    for z in [2.0, 0.0] {
        assert!(at(&carried, z) < 2.0 * radius, "{z}: {carried:?}");
        assert!(at(&solid, z) > 8.0, "{z}: {solid:?}");
    }
}

fn signed_area(points: &[DVec2]) -> f64 {
    Contour::new(points.to_vec()).map_or(0.0, |c| c.signed_area())
}

/// A pocket, walled in by the machining boundary: a square 16 wide, in a
/// block with nothing to keep, one level down.
fn pocket(kept_on_right: bool) -> RatedPath {
    let mesh = synthetic::plane(0.0, 20.0);
    let tool = flat(2.0);
    let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
    let limit = Region::rectangle(DVec2::splat(-8.0), DVec2::splat(8.0));
    let p = ClearingParams {
        kept_on_right,
        ..params(2.0, 1.0)
    };
    let sweep = Region::rectangle(LO, HI);
    let (path, report) = pocket_clearing(
        &mut reach,
        &sweep,
        Some(&limit),
        &material(&full_stock(2.0)),
        tool.base(),
        &p,
    )
    .unwrap();
    assert_eq!(report.levels, 1, "{report:?}");
    path
}

/// How far in from the pocket's walls a point is.
fn in_from_the_walls(p: DVec2) -> f64 {
    8.0 - p.x.abs().max(p.y.abs())
}

/// A pocket: from the middle out, the ring along the walls last, so
/// the tool goes in where there is room and never cuts a full width beside
/// the wall.
#[test]
fn a_closed_pocket_is_cleared_from_its_middle_out() {
    let passes = passes_of(&pocket(true));
    assert!(passes.len() >= 3, "{}", passes.len());
    let depth = |pts: &[DVec2]| {
        pts.iter()
            .map(|&p| in_from_the_walls(p))
            .fold(f64::MAX, f64::min)
    };
    let depths: Vec<f64> = passes.iter().map(|(_, pts)| depth(pts)).collect();
    for pair in depths.windows(2) {
        let [a, b] = pair else { continue };
        assert!(b <= &(a + 1e-6), "not middle out: {depths:?}");
    }
    let last = depths.last().copied().unwrap();
    assert!(
        last.abs() < 1e-3,
        "the last ring is not on the walls: {depths:?}"
    );
    assert!(
        depths.first().is_some_and(|&d| d > 5.0),
        "the first ring is not in the middle: {depths:?}"
    );
}

/// A stepover wider than the tool's radius, as the one offered is, leaves
/// nothing standing down the middle: not where a pocket, or an arm of one
/// that is wider elsewhere, is too narrow for another ring, nor where the
/// ring in the middle is too short to be worth an entry of its own.
#[test]
fn a_wide_stepover_leaves_no_core_standing() {
    let (radius, stepover) = (3.0, 3.6);
    let rect = |lo: (f64, f64), hi: (f64, f64)| Region::rectangle(lo.into(), hi.into());
    let round = |r: f64| {
        let round = (0..64).map(|i| r * DVec2::from_angle(f64::from(i) * TAU / 64.0));
        Region::new(vec![Contour::new(round.collect()).unwrap()])
    };
    // Where the tool's centre has room.
    let arm = Region::union_all(&[
        rect((-11.0, -11.0), (-4.4, 11.0)),
        rect((-5.0, -1.0), (2.0, 1.0)),
        rect((1.0, -11.0), (11.0, 11.0)),
    ])
    .unwrap();
    for (name, room) in [("arm", arm), ("round", round(3.4)), ("post", round(3.8))] {
        let mesh = synthetic::plane(0.0, 20.0);
        let tool = flat(radius);
        let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
        let (path, _) = pocket_clearing(
            &mut reach,
            &Region::rectangle(LO, HI),
            Some(&room),
            &material(&full_stock(2.0)),
            tool.base(),
            &ClearingParams {
                stepover,
                ..params(2.0, 1.0)
            },
        )
        .unwrap();
        let passes = passes_of(&path);
        let mut at = LO;
        while at.y <= HI.y {
            if room.contains(at) {
                let off = off_the_passes(&passes, at);
                assert!(off <= radius, "{name}: {at} is {off} from any pass");
            }
            at.x += 0.1;
            if at.x > HI.x {
                at = DVec2::new(LO.x, at.y + 0.1);
            }
        }
    }
}

/// Climbing with a clockwise spindle has the walls on the tool's right,
/// anticlockwise round the inside of a pocket; conventional goes the other
/// way.
#[test]
fn climbing_keeps_the_walls_on_the_right() {
    for (climb, sign) in [(true, 1.0), (false, -1.0)] {
        let passes = passes_of(&pocket(climb));
        let rings: Vec<f64> = passes
            .iter()
            .map(|(_, pts)| signed_area(pts))
            .filter(|a| a.abs() > 1.0)
            .collect();
        assert!(!rings.is_empty());
        for a in rings {
            assert!(a * sign > 0.0, "climb {climb}: a ring winds {a}");
        }
    }
}

/// A boss, 6 wide and 10 tall, in the middle of the block.
fn boss() -> TriMesh {
    synthetic::cuboid(DVec3::new(-3.0, -3.0, 0.0), DVec3::new(3.0, 3.0, 10.0))
}

/// How far a point is from where a tool `radius` wide may be beside the
/// boss.
fn off_the_boss(q: DVec2, radius: f64) -> f64 {
    (q.abs() - DVec2::splat(3.0)).max(DVec2::ZERO).length() - radius
}

/// How far a point is in from the sweep's edge.
fn in_from_the_edge(q: DVec2) -> f64 {
    12.0 - q.x.abs().max(q.y.abs())
}

/// Round a boss: the rings a stepover apart in from
/// the boss and the sweep's edge alike, cut from the middle out, the ring
/// beside the boss last of its level.
#[test]
fn a_boss_is_cleared_from_the_middle_out() {
    let mesh = boss();
    let radius = 2.0;
    let stock = full_stock(10.0);
    let p = params(10.0, 6.0);
    let (path, report) = rough(&mesh, radius, &stock, &p).unwrap();
    assert_eq!(report.levels, 2, "{report:?}");
    // Round the boss's corners the ring on it is the forbidden region's own
    // chords, to the clipper's tick: a micron narrower is clear of it.
    no_cut_below_the_cl_surface(&mesh, &flat(radius - 1e-3), &path);

    let edge = |q: DVec2| off_the_boss(q, radius).min(in_from_the_edge(q));
    for level in [8.0, 6.0] {
        let depths: Vec<f64> = passes_of(&path)
            .into_iter()
            .filter(|(z, _)| (z - level).abs() < 1e-9)
            .map(|(_, pts)| pts.iter().map(|&q| edge(q)).fold(f64::MAX, f64::min))
            .collect();
        assert!(depths.len() >= 3, "{depths:?}");
        for pair in depths.windows(2) {
            assert!(
                pair.get(1) <= pair.first().map(|a| a + 0.05).as_ref(),
                "not from the middle out: {depths:?}"
            );
        }
        assert!(
            depths.first().is_some_and(|&d| d > 2.0),
            "the first ring is not in the middle: {depths:?}"
        );
        let last = passes_of(&path)
            .into_iter()
            .rfind(|(z, _)| (z - level).abs() < 1e-9)
            .map(|(_, pts)| pts)
            .unwrap_or_default();
        assert!(
            last.iter().all(|&q| off_the_boss(q, radius).abs() < 0.05)
                || last.iter().all(|&q| in_from_the_edge(q).abs() < 0.05),
            "the last ring is on neither the boss nor the edge: {last:?}"
        );
    }
}

/// Round a boss, with the sweep the tool's radius past the stock as an
/// operation has it, no ring goes round the sweep's edge, where the tool
/// only touches the stock's sides; and the stock is cleared to its sides all
/// the same.
#[test]
fn no_ring_goes_round_the_stock_in_air() {
    let radius = 2.0;
    let tool = flat(radius);
    let mesh = boss();
    let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
    let out = DVec2::splat(radius);
    let (path, _) = pocket_clearing(
        &mut reach,
        &Region::rectangle(LO - out, HI + out),
        None,
        &material(&full_stock(10.0)),
        tool.base(),
        &params(10.0, 8.0),
    )
    .unwrap();
    let passes = passes_of(&path);
    assert!(!passes.is_empty());
    for (_, pts) in &passes {
        assert!(
            pts.iter().any(|&q| in_from_the_edge(q) > 0.1 - radius),
            "{pts:?}"
        );
    }
    // Along the stock's sides, its corners with them.
    for i in 0..=24 {
        let t = -12.0 + f64::from(i);
        for side in [(t, -12.0), (t, 12.0), (-12.0, t), (12.0, t)] {
            let off = off_the_passes(&passes, side.into());
            assert!(off <= radius, "{side:?} is {off} from any pass");
        }
    }
}

/// A part whose walls are its stock's sides, all but one: the tool clears
/// beside that one, and does not go round the part's far corners in air.
#[test]
fn no_ring_goes_round_a_corner_of_the_part_with_no_stock_by_it() {
    let radius = 2.0;
    let tool = flat(radius);
    let mesh = synthetic::cuboid(LO.extend(0.0), DVec3::new(0.0, HI.y, 10.0));
    let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
    let out = DVec2::splat(radius);
    // On a grid whose outermost columns stand past the stock's far sides.
    let stock = Stock::block(LO, HI, 10.0, -1.0, 0.35).unwrap();
    assert!(stock.top().position(0, 69).unwrap().y > HI.y + 0.1);
    let p = ClearingParams {
        blocks: vec![(LO, HI)],
        ..params(10.0, 8.0)
    };
    let sweep = Region::rectangle(LO - out, HI + out);
    let (path, _) = pocket_clearing(&mut reach, &sweep, None, &stock, tool.base(), &p).unwrap();
    let passes = passes_of(&path);
    assert!(!passes.is_empty());
    for (_, pts) in &passes {
        assert!(pts.iter().any(|q| q.x > 0.0), "{pts:?}");
    }
}

/// Climbing, the material cut is on the tool's right: clockwise round the
/// boss, which is kept, and anticlockwise along the stock's edge, where the
/// material is outward.
#[test]
fn climbing_round_a_boss_keeps_it_on_the_right() {
    let (path, _) = rough(&boss(), 2.0, &full_stock(10.0), &params(10.0, 8.0)).unwrap();
    let (mut round, mut along) = (0, 0);
    for (_, pts) in passes_of(&path) {
        let a = signed_area(&pts);
        if a.abs() < 1.0 {
            continue;
        }
        let nearer_the_boss = pts
            .iter()
            .all(|&q| off_the_boss(q, 2.0) < in_from_the_edge(q) + 1e-6);
        if nearer_the_boss {
            round += 1;
            assert!(a < 0.0, "a ring round the boss winds {a}");
        } else {
            along += 1;
            assert!(a > 0.0, "a ring along the edge winds {a}");
        }
    }
    assert!(round > 0 && along > 0, "{round} round, {along} along");
}

/// A flat face between two levels gets a level of its own, cut after the
/// level below it, over only the face: the rest the level below cleared.
#[test]
fn a_flat_face_between_levels_gets_a_level_of_its_own() {
    // A plateau at 5 for x < 0, a shelf at 0 beyond.
    let mesh = synthetic::step(5.0, 20.0);
    let radius = 2.0;
    let tool = EffectiveTool::new(
        &Flat::new(radius).unwrap(),
        Allowance::new(0.5, 0.5).unwrap(),
    )
    .unwrap();
    let stock = full_stock(10.0);
    let run = |flats: Vec<f64>| {
        let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
        let p = ClearingParams {
            stepdown: 4.0,
            flats,
            ..params(10.0, 0.5)
        };
        let sweep = Region::rectangle(LO, HI);
        pocket_clearing(&mut reach, &sweep, None, &material(&stock), tool.base(), &p).unwrap()
    };
    let (path, report) = run(vec![5.5]);
    assert_eq!(report.flat_levels, 1, "{report:?}");
    let zs: Vec<f64> = passes_of(&path).iter().map(|(z, _)| *z).collect();
    let first = |z: f64| zs.iter().position(|&at| (at - z).abs() < 1e-9).unwrap();
    // Levels at 6, 2 and 0.5; the flat one after 2, over the plateau. The
    // level at 2 cleared to half a millimetre past the plateau's edge, and
    // the tool reaches that and a grid cell beyond.
    assert!(first(6.0) < first(2.0) && first(2.0) < first(5.5) && first(5.5) < first(0.5));
    let reach = 0.5 + radius + stock.pitch() * 2.0;
    for (z, pts) in passes_of(&path) {
        if (z - 5.5).abs() < 1e-9 {
            assert!(pts.iter().all(|q| q.x < reach), "{pts:?}");
        }
    }
    no_cut_below_the_cl_surface(&mesh, &tool, &path);

    let (without, report) = run(Vec::new());
    assert_eq!(report.flat_levels, 0);
    assert!(
        passes_of(&without)
            .iter()
            .all(|(z, _)| (z - 5.5).abs() > 1e-9)
    );
}

/// Round the boss, the material an operation before left, `before` thick
/// on its walls, the rest cleared to `floor`.
fn left_round_the_boss(before: f64, floor: f64) -> HeightMap {
    let mut stock = full_stock(10.0);
    for iy in 0..stock.ny() {
        for ix in 0..stock.nx() {
            let q = stock.position(ix, iy).unwrap();
            if off_the_boss(q, 0.0) > before {
                stock.set(ix, iy, floor);
            }
        }
    }
    stock
}

/// Clearing round the boss again with a tool leaving `leave`.
fn again(stock: &HeightMap, leave: f64) -> (RatedPath, ClearingReport) {
    let radius = 2.0;
    let tool = EffectiveTool::new(
        &Flat::new(radius).unwrap(),
        Allowance::new(leave, 0.0).unwrap(),
    )
    .unwrap();
    let mesh = boss();
    let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
    let sweep = Region::rectangle(LO, HI);
    pocket_clearing(
        &mut reach,
        &sweep,
        None,
        &material(stock),
        tool.base(),
        &params(10.0, 6.0),
    )
    .unwrap()
}

/// What an operation before left as this one leaves it is not cut again:
/// the grid's outline of it is inside what is kept.
#[test]
fn stock_left_as_this_leaves_it_is_not_cut() {
    let (_, report) = again(&left_round_the_boss(0.5, 6.0), 0.5);
    assert_eq!(report.rings, 0, "{report:?}");
}

/// What a point of the stock stands in is told row by row just as asking of
/// every column in turn whether the piece holds it tells it: of thin rings
/// with few columns standing, their corners on the grid's own lines among
/// them.
#[test]
fn what_stands_is_told_as_asking_every_column_would() {
    let plainly = |region: &Region, stock: &HeightMap, level: f64| {
        let rings = region
            .pieces()
            .into_iter()
            .filter(|piece| {
                (0..stock.ny()).any(|iy| {
                    (0..stock.nx()).any(|ix| {
                        stock.get(ix, iy).is_some_and(|h| h >= level)
                            && piece.contains(stock.position(ix, iy).unwrap())
                    })
                })
            })
            .flat_map(|piece| piece.rings().to_vec())
            .collect();
        Region::new(rings)
    };
    let (mut kept, mut dropped) = (0, 0);
    for round in 0..60_u32 {
        // One column in so many stands.
        let mut stock = full_stock(0.0);
        for iy in 0..stock.ny() {
            for ix in 0..stock.nx() {
                if (ix * 7 + iy * 13 + round).is_multiple_of(5 + round % 37) {
                    stock.set(ix, iy, 10.0);
                }
            }
        }
        let mut region = Region::default();
        for k in 0..9_u32 {
            let at = DVec2::new(f64::from(k % 3), f64::from(k / 3)) * 8.0 - DVec2::splat(8.0);
            let corners = 3 + (k + round) % 6;
            let size = 1.0 + 0.5 * f64::from((k * 3 + round) % 6);
            let turned = f64::from(round) * 0.3;
            let outer: Vec<DVec2> = (0..corners)
                .map(|c| {
                    let p = DVec2::from_angle(turned + TAU * f64::from(c) / f64::from(corners));
                    // Every other one with its corners on the grid's points.
                    if k % 2 == 0 {
                        at + (p * size * 2.0).round() * 0.5
                    } else {
                        at + p * size
                    }
                })
                .collect();
            let outer = Region::new(vec![Contour::new(outer).unwrap()]);
            let thick = 0.05 + 0.1 * f64::from((k + round) % 5);
            let ring = outer.difference(&outer.offset(-thick, 0.01)).unwrap();
            region = region.union(&ring).unwrap();
        }
        let told = standing(&region, &stock, 5.0);
        assert_eq!(told, plainly(&region, &stock, 5.0), "round {round}");
        kept += told.pieces().len();
        dropped += region.pieces().len() - told.pieces().len();
    }
    assert!(kept > 50 && dropped > 50, "{kept} kept, {dropped} dropped");
}

/// More left on a wall than this operation leaves is cut at every level it
/// stands at, not only at the level below it, where the shank would rub
/// what stood above the flutes.
#[test]
fn more_left_on_a_wall_is_cut_at_every_level() {
    let (path, report) = again(&left_round_the_boss(1.5, 6.0), 0.5);
    assert!(report.rings > 0, "{report:?}");
    for level in [8.0, 6.0] {
        let beside = passes_of(&path)
            .into_iter()
            .filter(|(z, _)| (z - level).abs() < 1e-9)
            .any(|(_, pts)| pts.iter().all(|&q| off_the_boss(q, 2.5).abs() < 0.05));
        assert!(beside, "no ring beside the boss at {level}");
    }
}

/// Beside a step that runs to the stock's sides, the sweep the tool's radius
/// past them, the ring along the wall goes on into the air at both ends: a
/// pass that started at the stock's side would be gone down to in material.
#[test]
fn a_ring_along_a_wall_starts_and_ends_in_air() {
    let radius = 2.0;
    let tool = flat(radius);
    let mesh = synthetic::step(8.0, 20.0);
    let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
    let out = DVec2::splat(radius);
    let (path, _) = pocket_clearing(
        &mut reach,
        &Region::rectangle(LO - out, HI + out),
        None,
        &material(&full_stock(10.0)),
        tool.base(),
        &params(8.0, 6.0),
    )
    .unwrap();
    let passes = passes_of(&path);
    let wall: Vec<_> = passes
        .iter()
        .filter(|(_, pts)| pts.iter().any(|q| (q.x - radius).abs() < 0.1))
        .collect();
    assert!(!wall.is_empty());
    for (_, pts) in wall {
        for end in [pts.first().unwrap(), pts.last().unwrap()] {
            assert!(in_from_the_edge(*end) < 1e-6 - radius, "{end:?}");
        }
    }
}

/// Each ring says what it is: at its level, with what it cuts on its right as
/// it climbs with a clockwise spindle.
#[test]
fn a_ring_says_its_level_and_side() {
    use camcraft_toolpath::path::toolpath::{Hand, Lay};
    let mesh = synthetic::plane(0.0, 20.0);
    let (path, _) = rough(&mesh, 3.0, &full_stock(10.0), &params(10.0, 0.0)).unwrap();
    assert!(path.pass_list().count() > 1);
    for pass in path.pass_list() {
        let z = pass.join_moves.first().unwrap().to.z;
        assert_eq!(pass.facts.lay, Some(Lay::AtLevel(z)));
        assert_eq!(pass.facts.hand, Some(Hand::Right));
        assert!(pass.facts.closed.is_some());
    }
}
