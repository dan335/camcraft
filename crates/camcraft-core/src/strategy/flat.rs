//! Flat finishing: each flat face of the part cleared at its own height, in rings
//! a stepover apart in from its edges, and nothing else.
//!
//! # Where the tool rests on a flat
//!
//! The flat faces' heights are found from the part ([`crate::strategy::adaptive::flat_heights`]).
//! At a flat's height `z` the tool's tip may not be inside
//! [`LevelReach::forbidden`]`(z)`: that keeps it off every wall standing on the
//! flat, since a face lying exactly at the height does not stand in the way. A
//! little lower it may not be where the flat itself is under it. What lies
//! between the two is where the tool rests on the flat and touches nothing else,
//! with the stock to leave beside and below included in the tool.
//!
//! Each piece of that is cleared as a pocket clearing level is
//! ([`crate::strategy::pocket_clearing`]): rings a stepover apart in from its edges, so the
//! ring along the walls is exact. From the outside in, or from the middle out;
//! the highest flat first.
//!
//! # Which way each ring goes
//!
//! Each ring takes what it cuts on the side asked, climbing unless asked
//! otherwise, for the way the spindle turns ([decision 0106]). What a ring
//! cuts is the walls beyond it or the floor still to cut beside it. From the
//! middle out both lie outside every ring, toward the edges. From the edges
//! in, the ring along the edges is cut first, in a floor still whole either
//! side of it, so the walls beyond it alone say: beside walls it goes round
//! with them on the side asked, and every ring after it with the floor still
//! to cut, inside it, there. Along an edge of the flat with nothing past it,
//! the ring runs a radius out over the drop and takes only a sliver, inside.
//! A ring that runs along both cannot have both on the side asked: it goes
//! the way that puts the longer of the two there, as a scallop's ring that
//! makes its surface on both sides does ([decision 0096]), walls where they
//! are as long. A region's ring round an island goes the other way from its
//! ring along the outer walls, as the island is beyond it.
//!
//! [decision 0096]: ../../../../docs/decisions/0096-scallop-climbs-unless-asked.md
//! [decision 0106]: ../../../../docs/decisions/0106-flat-rings-climb.md

use camcraft_geom::contour::Region;
use camcraft_job::PassOrder;
use camcraft_toolpath::control::{Watch, share};
use camcraft_toolpath::path::rate::RatedPath;
use camcraft_toolpath::reach::LevelReach;
use glam::DVec2;
use rayon::prelude::*;

use crate::strategy::emit::{Emit, Run};
use crate::strategy::nesting::Nested;
use crate::strategy::pocket_clearing::{Concentric, Cut, at_level};
use crate::strategy::{StrategyError, check};

/// How to lay out the passes.
#[derive(Debug, Clone, PartialEq)]
pub struct FlatParams {
    /// Distance between rings, in millimetres.
    pub stepover: f64,
    /// Chordal tolerance, in millimetres.
    pub tolerance: f64,
    /// Heights of the flat faces, with the stock to leave down on them.
    pub flats: Vec<f64>,
    /// Whether the material cut is on the tool's right: climbing with a
    /// clockwise spindle.
    pub kept_on_right: bool,
    /// Which way round the rings are cut.
    pub order: PassOrder,
    /// Stretches shorter than this are not worth the entry.
    pub min_ring_length: f64,
    /// What it tells how far it has got, and asks whether to stop.
    pub watch: Watch,
}

impl Default for FlatParams {
    fn default() -> Self {
        Self {
            stepover: 1.0,
            tolerance: 0.01,
            flats: Vec::new(),
            kept_on_right: true,
            order: PassOrder::OutsideIn,
            min_ring_length: 0.0,
            watch: Watch::default(),
        }
    }
}

/// What happened while laying out the passes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FlatReport {
    /// Flat faces found at a height of their own.
    pub flats: u64,
    /// Of those, the ones with room for the tool.
    pub cleared: u64,
    /// Pieces of flat cleared.
    pub pieces: u64,
    /// Rings cut.
    pub passes: u64,
    /// Rings too short to be worth the entry.
    pub too_short: u64,
}

/// A flat's pieces, each cleared in rings, and how many rings were too short.
type Cleared = (Vec<Nested<Run>>, u64);

/// Flat passes over `area`, where the tool's centre may go.
///
/// The path holds [`camcraft_toolpath::path::toolpath::MoveRole::Cut`] rings separated by
/// [`camcraft_toolpath::path::toolpath::MoveRole::Link`] moves, the highest flat first. The linker
/// resolves them.
pub fn flat_finish(
    reach: &mut LevelReach<'_>,
    area: &Region,
    params: &FlatParams,
) -> Result<(RatedPath, FlatReport), StrategyError> {
    check("stepover", params.stepover)?;
    check("tolerance", params.tolerance)?;
    let mut report = FlatReport::default();
    // Below a flat by this much, the flat is under the tool: more than the
    // heights of one face's triangles differ by, and a small part of the
    // tolerance.
    let under = 0.5 * params.tolerance;
    let mut flats: Vec<f64> = params
        .flats
        .iter()
        .copied()
        .filter(|z| z.is_finite())
        .collect();
    flats.sort_by(|a, b| b.total_cmp(a));
    flats.dedup_by(|lower, higher| *higher - *lower < 2.0 * under);
    report.flats = flats.len() as u64;
    if area.is_empty() {
        return Ok((RatedPath::new(), report));
    }

    let rings = Concentric {
        stepover: params.stepover,
        // Drawn as finely as the regions are, so the ring along the walls is
        // the boundary itself.
        arc: reach.arc_tolerance(),
        min_length: params.min_ring_length,
        kept_on_right: params.kept_on_right,
        children_first: params.order == PassOrder::InsideOut,
    };
    // Each flat's height and just under it, from the top down, all at once: the
    // shadows are built once.
    let heights: Vec<f64> = flats.iter().flat_map(|&z| [z, z - under]).collect();
    let regions = reach.forbidden_all(&heights)?;
    // Where the setup's fixtures keep it out at each flat's height: never a
    // flat or a wall of the part, only where it may not go.
    let fixtures = reach.fixtures_all(&flats)?;
    // Shrunk by what it may overstate, so a ring along an edge of the flat with
    // nothing beyond it still rests on it.
    let (overstated, arc) = (reach.overstates(), reach.arc_tolerance());
    // Each flat's pieces cleared on its own, in parallel, and cut in order.
    let share = share(1, flats.len());
    let worked: Vec<Result<Cleared, StrategyError>> = flats
        .par_iter()
        .zip(regions.par_chunks(2))
        .enumerate()
        .map(|(i, (&z, pair))| {
            params.watch.check()?;
            params.watch.add(share);
            let [clear, on] = pair else {
                return Ok((Vec::new(), 0));
            };
            let mut rest = on
                .offset(-overstated, arc)
                .difference(clear)?
                .intersection(area)?;
            if let Some(kept) = fixtures.as_ref().and_then(|f| f.get(i)) {
                rest = kept.outside(&rest)?;
            }
            // What lies just beyond each stretch of a ring along the edges,
            // its region on its left: a wall where the tool at the flat's
            // height would touch the part there, the drop past an edge of the
            // flat where nothing is under it a little lower, and else the
            // boundary or a fixture's keep-out, which say nothing. The ring
            // takes what lies beyond it where it runs beside walls for longer
            // than along edges with nothing past them.
            let beyond = 2.0 * (overstated + arc) + 1e-3;
            let walls_more = |ring: &[DVec2]| {
                let (mut walls, mut open) = (0.0, 0.0);
                for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                    let way = *b - *a;
                    let length = way.length();
                    if length <= 1e-9 {
                        continue;
                    }
                    let past = (*a + *b) / 2.0 - way.perp() / length * beyond;
                    if clear.contains(past) {
                        walls += length;
                    } else if !on.contains(past) {
                        open += length;
                    }
                }
                walls > 0.0 && walls >= open
            };
            let mut too_short = 0;
            let mut trees = Vec::new();
            for piece in rest.pieces() {
                let tree = rings.clear(&piece, None, z, Some(&walls_more), &mut too_short)?;
                if tree.anchor(0).is_some() {
                    trees.push(tree);
                }
            }
            Ok((trees, too_short))
        })
        .collect();
    let mut cut = Cut { emit: Emit::new() };
    for (worked, &z) in worked.into_iter().zip(&flats) {
        let (trees, too_short) = worked?;
        report.too_short += too_short;
        if trees.is_empty() {
            continue;
        }
        report.cleared += 1;
        report.pieces += trees.len() as u64;
        // Each ring at the flat's height, wound as the clearing winds them.
        cut.emit.told = at_level(z, params.kept_on_right);
        cut.pieces(trees)?;
    }
    report.passes = cut.emit.passes;
    Ok((cut.emit.path, report))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests {
    use super::*;
    use crate::strategy::adaptive::flat_heights;
    use camcraft_geom::mesh::TriMesh;
    use camcraft_geom::synthetic;
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    use camcraft_toolpath::cutter::dropcutter::DropCutter;
    use camcraft_toolpath::path::toolpath::{MoveRole, Toolpath};
    use glam::{DVec2, DVec3, dvec2};

    const TOLERANCE: f64 = 0.02;

    /// A 40 mm square plate 2 mm thick with a 10 mm square boss 5 mm tall on it:
    /// two flats, the plate's top round the boss and the boss's top.
    fn stepped() -> TriMesh {
        let plate = synthetic::cuboid(DVec3::new(-20.0, -20.0, 0.0), DVec3::new(20.0, 20.0, 2.0));
        let boss = synthetic::cuboid(DVec3::new(-5.0, -5.0, 2.0), DVec3::new(5.0, 5.0, 7.0));
        TriMesh::merged(&[&plate, &boss]).unwrap()
    }

    fn flat(r: f64, radial: f64) -> EffectiveTool {
        EffectiveTool::new(&Flat::new(r).unwrap(), Allowance::new(radial, 0.0).unwrap()).unwrap()
    }

    fn run(mesh: &TriMesh, tool: &EffectiveTool, params: &FlatParams) -> (RatedPath, FlatReport) {
        let mut reach = LevelReach::new(mesh, tool, TOLERANCE).unwrap();
        let area = Region::rectangle(dvec2(-20.0, -20.0), dvec2(20.0, 20.0));
        flat_finish(&mut reach, &area, params).unwrap()
    }

    fn params(mesh: &TriMesh) -> FlatParams {
        FlatParams {
            stepover: 2.0,
            tolerance: TOLERANCE,
            flats: flat_heights(mesh, TOLERANCE),
            ..Default::default()
        }
    }

    #[test]
    fn each_flat_is_cleared_at_its_height_and_nothing_else() {
        let mesh = stepped();
        let tool = flat(2.0, 0.0);
        let (path, report) = run(&mesh, &tool, &params(&mesh));
        assert_eq!(report.flats, 2, "{report:?}");
        assert_eq!(report.cleared, 2, "{report:?}");
        let cutter = DropCutter::new(&mesh);
        let mut heights: Vec<f64> = Vec::new();
        for m in path.moves() {
            // Every point where the tool rests on a flat, at its height.
            let h = cutter.drop_at(&tool, m.to.x, m.to.y).unwrap();
            assert!((h - m.to.z).abs() < 1e-6, "{} is {h} under the tool", m.to);
            if !heights.iter().any(|z| (z - m.to.z).abs() < 1e-9) {
                heights.push(m.to.z);
            }
        }
        heights.sort_by(f64::total_cmp);
        assert_eq!(heights, vec![2.0, 7.0]);
    }

    #[test]
    fn the_rings_keep_the_stock_to_leave_off_the_walls() {
        let mesh = stepped();
        let tool = flat(2.0, 0.5);
        let (path, _) = run(&mesh, &tool, &params(&mesh));
        for m in path.moves().iter().filter(|m| m.to.z < 3.0) {
            // Round the boss: the tool's side at least 0.5 mm off it.
            let off = (dvec2(m.to.x.abs(), m.to.y.abs()) - dvec2(5.0, 5.0)).max(DVec2::ZERO);
            let d = if off.x > 0.0 && off.y > 0.0 {
                off.length()
            } else {
                off.x.max(off.y)
            };
            assert!(d >= 2.5 - TOLERANCE, "{} is {d} off the boss", m.to);
        }
    }

    #[test]
    fn outside_in_ends_on_the_wall_and_inside_out_starts_there() {
        let mesh = stepped();
        let tool = flat(2.0, 0.0);
        let first_ring_on_top = |order: PassOrder| {
            let (path, _) = run(
                &mesh,
                &tool,
                &FlatParams {
                    order,
                    ..params(&mesh)
                },
            );
            // The first ring cut on the boss's top: its distance from the middle.
            path.moves()
                .iter()
                .find(|m| m.role == MoveRole::Link && m.to.z > 6.0)
                .map(|m| m.to.truncate().abs().max_element())
                .unwrap()
        };
        let outside_in = first_ring_on_top(PassOrder::OutsideIn);
        let inside_out = first_ring_on_top(PassOrder::InsideOut);
        assert!(outside_in > inside_out, "{outside_in} {inside_out}");
    }

    #[test]
    fn a_part_with_no_flat_has_nothing_to_cut() {
        let mesh = synthetic::uv_sphere(10.0, 30, 45);
        let tool = flat(2.0, 0.0);
        let (path, report) = run(&mesh, &tool, &params(&mesh));
        assert!(path.moves().is_empty(), "{report:?}");
    }

    /// The boxes, seen from above, that stand on a floor at Z2 up to Z10:
    /// walls and islands.
    type Walls = Vec<(DVec2, DVec2)>;

    /// A plate 40 mm square, its top at Z2, with `walls` standing on it up to
    /// Z10: a pocket, and what it holds.
    fn walled(walls: &Walls) -> TriMesh {
        let plate = synthetic::cuboid(DVec3::new(-20.0, -20.0, 0.0), DVec3::new(20.0, 20.0, 2.0));
        let boxes: Vec<TriMesh> = walls
            .iter()
            .map(|(lo, hi)| synthetic::cuboid(lo.extend(2.0), hi.extend(10.0)))
            .collect();
        let mut all = vec![&plate];
        all.extend(boxes.iter());
        TriMesh::merged(&all).unwrap()
    }

    /// A pocket 30 mm square in the plate: four walls round its floor.
    fn pocket() -> Walls {
        vec![
            (dvec2(-20.0, -20.0), dvec2(20.0, -15.0)),
            (dvec2(-20.0, 15.0), dvec2(20.0, 20.0)),
            (dvec2(-20.0, -15.0), dvec2(-15.0, 15.0)),
            (dvec2(15.0, -15.0), dvec2(20.0, 15.0)),
        ]
    }

    /// The pocket with an island 10 mm square in its middle.
    fn island() -> Walls {
        let mut walls = pocket();
        walls.push((dvec2(-5.0, -5.0), dvec2(5.0, 5.0)));
        walls
    }

    /// A channel 6.6 mm wide along Y between two walls: room for a 6 mm
    /// tool's one ring, 0.6 mm across, along both.
    fn channel() -> Walls {
        vec![
            (dvec2(-20.0, -20.0), dvec2(-3.3, 20.0)),
            (dvec2(3.3, -20.0), dvec2(20.0, 20.0)),
        ]
    }

    /// How far `p` is from the nearest of `walls`, seen from above: 0 in one.
    fn off_walls(walls: &Walls, p: DVec2) -> f64 {
        walls
            .iter()
            .map(|(lo, hi)| (*lo - p).max(p - *hi).max(DVec2::ZERO).length())
            .fold(f64::INFINITY, f64::min)
    }

    /// What a finish meets on the floor of `walls`: 0.5 mm left on the floor,
    /// and 0.3 mm on the walls, as a rough leaves them.
    fn roughed(walls: &Walls) -> camcraft_sim::stock::Stock {
        use camcraft_sim::stock::{CellRect, Stock};
        let mut s = Stock::block(dvec2(-20.0, -20.0), dvec2(20.0, 20.0), 10.0, -1.0, 0.1).unwrap();
        let field = s.top();
        let (nx, ny) = (field.nx(), field.ny());
        let cells: Vec<f32> = (0..ny)
            .flat_map(|iy| (0..nx).map(move |ix| (ix, iy)))
            .map(|(ix, iy)| {
                let p = s.top().position(ix, iy).unwrap();
                if off_walls(walls, p) <= 0.3 {
                    10.0
                } else {
                    2.5
                }
            })
            .collect();
        s.write_cells(CellRect::all(nx, ny), &cells);
        s
    }

    /// Each ring of `path` (a run of its cutting moves), cut in its order into
    /// `stock` by a flat end `radius` in radius, each come down onto from
    /// above: its points, and how many of its samples the checks' own measure
    /// (`load/sense.rs`) reads taking material on the tool's right, its left,
    /// and both or ahead.
    fn read_rings(
        path: &RatedPath,
        radius: f64,
        mut stock: camcraft_sim::stock::Stock,
    ) -> Vec<(Vec<DVec3>, [u32; 3])> {
        use camcraft_job::tool_shape::Cutter;
        use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
        use camcraft_toolpath::load::{Reading, Recorder};
        use camcraft_toolpath::path::simadapt::sim_moves_of;
        let mut rings: Vec<Vec<DVec3>> = Vec::new();
        let mut open = false;
        for (from, m) in path.steps() {
            match (m.role, from) {
                (MoveRole::Cut, Some(from)) => {
                    if !open {
                        rings.push(vec![from]);
                        open = true;
                    }
                    rings.last_mut().unwrap().push(m.to);
                }
                _ => open = false,
            }
        }
        // Each ring alone, come down onto from above and left upwards; which
        // ring each move cuts.
        let mut cut = Toolpath::new();
        let mut which = Vec::new();
        for (k, ring) in rings.iter().enumerate() {
            let start = ring[0];
            cut.rapid_to(start + DVec3::Z * 20.0).unwrap();
            cut.feed_to(start, MoveRole::Plunge, 300.0).unwrap();
            which.extend([None, None]);
            for p in &ring[1..] {
                cut.feed_to(*p, MoveRole::Cut, 1000.0).unwrap();
                which.push(Some(k));
            }
            cut.rapid_to(ring[ring.len() - 1] + DVec3::Z * 20.0)
                .unwrap();
            which.push(None);
        }
        let cutter: Cutter = Flat::new(radius).unwrap().into();
        let tool = EffectiveTool::of(&cutter, Allowance::none()).unwrap();
        let mut rec = Recorder::new(&cutter, Some(2), &stock).unwrap();
        let moves = cut.moves();
        let mut read = Reading::new(Some(&mut rec), moves, 0);
        stock.sweep_watched(&sim_moves_of(moves), &tool, &mut read);
        let met = rec.finish();
        let mut sides = vec![[0u32; 3]; rings.len()];
        for (i, k) in which.iter().enumerate() {
            if let Some(k) = k {
                for (s, n) in sides[*k].iter_mut().zip(met.met(i).sides) {
                    *s += n;
                }
            }
        }
        rings.into_iter().zip(sides).collect()
    }

    /// The flat finish of `walls`' floor by a flat end `radius` in radius,
    /// cut `order` with a spindle turning clockwise or not, read ring by
    /// ring: each ring that cuts, its start, and of what it cuts, the share
    /// taken on the climbing side and on the conventional.
    fn climbing(
        walls: &Walls,
        radius: f64,
        order: PassOrder,
        clockwise: bool,
    ) -> Vec<(DVec3, f64, f64)> {
        let mesh = walled(walls);
        let tool = flat(radius, 0.0);
        let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
        // The floor alone: the walls' tops are not wanted.
        let area = Region::rectangle(dvec2(-15.0, -15.0), dvec2(15.0, 15.0));
        let (path, _) = flat_finish(
            &mut reach,
            &area,
            &FlatParams {
                stepover: 0.8 * radius,
                order,
                kept_on_right: clockwise,
                ..params(&mesh)
            },
        )
        .unwrap();
        let (climb, conventional) = if clockwise { (0, 1) } else { (1, 0) };
        read_rings(&path, radius, roughed(walls))
            .into_iter()
            .filter_map(|(points, sides)| {
                let all = f64::from(sides.iter().sum::<u32>());
                (all > 0.0).then(|| {
                    (
                        points[0],
                        f64::from(sides[climb]) / all,
                        f64::from(sides[conventional]) / all,
                    )
                })
            })
            .collect()
    }

    /// Every ring that cuts takes at most `most` of what it cuts on the
    /// conventional side. The first ring, cut in the floor still whole either
    /// side of it, takes most of it on both sides, the walls beyond it on one.
    fn all_climb(rings: &[(DVec3, f64, f64)], most: f64) {
        assert!(!rings.is_empty());
        for (at, climb, conventional) in rings {
            assert!(
                *conventional <= most,
                "the ring from {at} cuts {:.0}% conventional, {:.0}% climbing: {rings:?}",
                100.0 * conventional,
                100.0 * climb
            );
        }
    }

    #[test]
    fn every_ring_of_a_pockets_floor_climbs() {
        for order in [PassOrder::OutsideIn, PassOrder::InsideOut] {
            for clockwise in [true, false] {
                let rings = climbing(&pocket(), 2.0, order, clockwise);
                assert!(rings.len() >= 5, "{order:?}: {rings:?}");
                all_climb(&rings, 0.05);
            }
        }
    }

    #[test]
    fn every_ring_round_an_island_climbs() {
        for order in [PassOrder::OutsideIn, PassOrder::InsideOut] {
            for clockwise in [true, false] {
                let rings = climbing(&island(), 2.0, order, clockwise);
                assert!(rings.len() >= 4, "{order:?}: {rings:?}");
                all_climb(&rings, 0.05);
            }
        }
    }

    /// One ring between two walls goes along each with it on the climbing
    /// side: down one and back up the other.
    #[test]
    fn one_ring_between_two_walls_climbs_along_both() {
        for order in [PassOrder::OutsideIn, PassOrder::InsideOut] {
            for clockwise in [true, false] {
                let rings = climbing(&channel(), 3.0, order, clockwise);
                assert_eq!(rings.len(), 1, "{order:?}: {rings:?}");
                all_climb(&rings, 0.05);
            }
        }
    }

    /// A ring along the edges of a flat with nothing past them, a boss's top,
    /// keeps the floor still to cut, inside it, on the climbing side: the
    /// boss's top from the edges in goes clockwise with the spindle turning
    /// clockwise, every ring of it.
    #[test]
    fn a_ring_along_open_edges_keeps_the_floor_inside_on_the_climbing_side() {
        let mesh = stepped();
        let tool = flat(2.0, 0.0);
        let (path, _) = run(&mesh, &tool, &params(&mesh));
        let tops: Vec<Vec<DVec3>> = read_rings(&path, 2.0, roughed(&Vec::new()))
            .into_iter()
            .map(|(ring, _)| ring)
            .filter(|ring| ring[0].z > 6.0)
            .collect();
        assert!(!tops.is_empty());
        for ring in &tops {
            assert!(
                twice_area(ring) < 0.0,
                "the ring from {} on the top",
                ring[0]
            );
        }
    }

    /// A shelf 20 mm square at Z2 with nothing round it, and `walls` standing
    /// on it up to Z10: the first ring cut on it, along its edges, and
    /// whether it goes anticlockwise, with the spindle turning `clockwise`.
    fn shelfs_first_ring(walls: &Walls, clockwise: bool) -> (DVec3, bool) {
        let floor = synthetic::cuboid(DVec3::new(-10.0, -10.0, 0.0), DVec3::new(10.0, 10.0, 2.0));
        let boxes: Vec<TriMesh> = walls
            .iter()
            .map(|(lo, hi)| synthetic::cuboid(lo.extend(2.0), hi.extend(10.0)))
            .collect();
        let mut all = vec![&floor];
        all.extend(boxes.iter());
        let mesh = TriMesh::merged(&all).unwrap();
        let tool = flat(2.0, 0.0);
        let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
        let area = Region::rectangle(dvec2(-15.0, -15.0), dvec2(15.0, 15.0));
        let (path, _) = flat_finish(
            &mut reach,
            &area,
            &FlatParams {
                kept_on_right: clockwise,
                ..params(&mesh)
            },
        )
        .unwrap();
        let rings = read_rings(&path, 2.0, roughed(&Vec::new()));
        let (first, _) = rings.iter().find(|(r, _)| r[0].z < 3.0).unwrap();
        (first[0], twice_area(first) > 0.0)
    }

    /// A ring along a shelf's walls and along its edges with nothing past
    /// them, as an open notch's, cannot have both on the climbing side: it
    /// goes the way the longer asks. Walls on three sides and one edge open,
    /// with the walls on the climbing side; one wall and three edges open,
    /// with the floor still to cut, inside it, there.
    #[test]
    fn a_ring_beside_walls_and_open_edges_goes_the_way_the_longer_asks() {
        let three = vec![
            (dvec2(-10.0, -10.0), dvec2(-7.0, 10.0)),
            (dvec2(-7.0, 7.0), dvec2(10.0, 10.0)),
            (dvec2(-7.0, -10.0), dvec2(10.0, -7.0)),
        ];
        let one = vec![(dvec2(-10.0, 7.0), dvec2(10.0, 10.0))];
        for clockwise in [true, false] {
            let (at, anticlockwise) = shelfs_first_ring(&three, clockwise);
            assert_eq!(
                anticlockwise, clockwise,
                "three walls, clockwise {clockwise}: {at}"
            );
            let (at, anticlockwise) = shelfs_first_ring(&one, clockwise);
            assert_eq!(
                anticlockwise, !clockwise,
                "one wall, clockwise {clockwise}: {at}"
            );
        }
    }

    /// Twice the area a closed ring bounds, seen from above: positive
    /// anticlockwise.
    fn twice_area(ring: &[DVec3]) -> f64 {
        ring.iter()
            .zip(ring.iter().skip(1))
            .map(|(a, b)| a.truncate().perp_dot(b.truncate()))
            .sum()
    }

    /// From the edges in, with the spindle turning clockwise, the ring along
    /// a pocket's walls goes anticlockwise, the walls on its right, and the
    /// rings inside it clockwise, the floor still to cut on their right; from
    /// the middle out every ring anticlockwise, the walls and the floor still
    /// to cut outside it. Turning the other way, each the other way round.
    #[test]
    fn the_ring_along_the_walls_turns_to_put_them_on_the_climbing_side() {
        let mesh = walled(&pocket());
        let tool = flat(2.0, 0.0);
        let area = Region::rectangle(dvec2(-15.0, -15.0), dvec2(15.0, 15.0));
        for (order, clockwise) in [
            (PassOrder::OutsideIn, true),
            (PassOrder::OutsideIn, false),
            (PassOrder::InsideOut, true),
            (PassOrder::InsideOut, false),
        ] {
            let mut reach = LevelReach::new(&mesh, &tool, TOLERANCE).unwrap();
            let (path, _) = flat_finish(
                &mut reach,
                &area,
                &FlatParams {
                    stepover: 1.6,
                    order,
                    kept_on_right: clockwise,
                    ..params(&mesh)
                },
            )
            .unwrap();
            // The floor's rings, not those on the walls' tops.
            let rings: Vec<_> = read_rings(&path, 2.0, roughed(&pocket()))
                .into_iter()
                .filter(|(ring, _)| ring[0].z < 3.0)
                .collect();
            assert!(rings.len() >= 5);
            for (ring, _) in &rings {
                let along_walls = ring
                    .iter()
                    .all(|p| (off_walls(&pocket(), p.truncate()) - 2.0).abs() < 0.05);
                let anticlockwise = twice_area(ring) > 0.0;
                let outward = along_walls || order == PassOrder::InsideOut;
                assert_eq!(
                    anticlockwise,
                    outward == clockwise,
                    "{order:?}, clockwise {clockwise}: the ring from {}, along the walls \
                     {along_walls}",
                    ring[0]
                );
            }
        }
    }
}
