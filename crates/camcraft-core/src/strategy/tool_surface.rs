//! The surface of places the tool's tip can be over an area, walls included
//! ([`camcraft_geom::tool_surface`]), sampled on the lattice a field over the
//! area is sampled on: each node's drop and what holds the tool there, and on
//! each lattice edge, at each level it crosses, where a level move first goes
//! into the part; and where what holds it changes along the surface, for the
//! ground ([`ToolSurface::ground_and_flank`]): the ground Scallop and the 3D
//! spiral run over.
//!
//! What holds the tool at a vertex is told by one rule, by what the tool is
//! doing there ([`held_at`]): where it rests, the drop at the vertex's own
//! place at its height, as the drop classes that place, as a node's is; only
//! where it stands beside a wall, the drop there below it or none, by what
//! the level move goes into ([`Sweep::first_entry_held`]).

use camcraft_geom::contour::Region;
use camcraft_geom::tool_surface::{Change, Crossing, Lattice, Probe, ROUNDING, ToolSurface};
use camcraft_job::tool_shape::ToolProfile;
use camcraft_toolpath::control::Watch;
use camcraft_toolpath::cutter::keep_out::{Sweep, Touch};
use camcraft_toolpath::cutter::surfaces::Seat;
use glam::{DVec2, DVec3};

use crate::strategy::StrategyError;
use crate::strategy::field::{self, AreaGrid};

/// The most halvings a search along the surface makes for where what holds
/// the tool changes: far past any tolerance.
const MAX_HALVINGS: u32 = 48;

/// How near two places on the surface are to be one for `tolerance`: a
/// hundredth of it, what [`change_at`] is asked to find places to.
pub(crate) fn close(tolerance: f64) -> f64 {
    0.01 * tolerance
}

/// The lattice over `area`, whose bounds are `bounds`, as Scallop samples it
/// for `stepover` (a third of one apart, fine enough for the tool's own
/// curvature, coarsened to `max_nodes`), each node's class (`class_of` whether
/// a face machined holds the tool there and whether it rolls over a sharp
/// edge, as [`Seat::rest_in`] tells), and the surface of `seat`'s tool on it,
/// levels a lattice pitch apart up from the Bottom, `bottom`, where it is cut;
/// with no Bottom, `tolerance` under the lowest drop. A wall's foot nearer
/// a node's vertex than [`close`] is that vertex.
///
/// Where `coarse` is given, the lattice is sampled only as finely as the
/// surface needs, flat to that error across each square kept whole
/// ([`crate::strategy::sparse`]), and the surface is built over its triangles.
pub(crate) fn over(
    seat: &Seat<'_>,
    area: &Region,
    bounds: (DVec2, DVec2),
    (stepover, tolerance, bottom): (f64, f64, f64),
    (max_nodes, watch, coarse): (u32, &Watch, Option<f64>),
    class_of: impl Fn(bool, bool) -> u32 + Sync,
) -> Result<(AreaGrid, Vec<u32>, ToolSurface), StrategyError> {
    let radius = seat.tool().max_radius();
    let pitch = field::pitch(stepover, radius);
    let sweep = Sweep::new(seat);
    // Where a level move goes in with nothing found holding the tool there,
    // the least such place by its coordinates, the same on any number of
    // threads: by the search, none does.
    let unheld = std::sync::Mutex::new(None::<DVec3>);
    let cross = |a: DVec3, b: DVec3| match sweep.first_entry_held(a, b) {
        (Touch::At { t, tip, .. }, Some(moved)) => {
            let (machined, rolling) = held_at(seat, tip, moved, &mut Vec::new());
            Crossing::At {
                t,
                class: class_of(machined, rolling),
            }
        }
        (Touch::At { tip, .. }, None) => {
            if let Ok(mut least) = unheld.lock() {
                let lower = |p: DVec3, q: DVec3| {
                    p.x.total_cmp(&q.x)
                        .then(p.y.total_cmp(&q.y))
                        .then(p.z.total_cmp(&q.z))
                        .is_lt()
                };
                if least.is_none_or(|q| lower(tip, q)) {
                    *least = Some(tip);
                }
            }
            Crossing::Never
        }
        (Touch::StartsIn, _) => Crossing::StartsIn,
        (Touch::Never, _) => Crossing::Never,
    };
    // Walls are kept whole where the levels are known before the drops: with
    // a Bottom.
    let walls: Option<field::WallsBy<'_>> =
        bottom
            .is_finite()
            .then_some((bottom, close(tolerance), &cross));
    let (on, classes, triangles) = AreaGrid::sampled_as(
        area,
        bounds,
        (pitch, stepover / 2.0, max_nodes),
        (coarse.map(|error| (radius, error, bottom)), walls),
        watch,
        |x, y, scratch| {
            let (r, rolling) = seat.rest_in(x, y, scratch)?;
            Some((r.z, class_of(r.machined, rolling)))
        },
    )?;
    let bottom = if bottom.is_finite() {
        bottom
    } else {
        on.heights
            .iter()
            .copied()
            .filter(|h| h.is_finite())
            .fold(f64::INFINITY, f64::min)
            - tolerance
    };
    let lattice = Lattice {
        grid: &on.grid,
        drops: &on.heights,
        classes: &classes,
        domain: on.asked(),
        bottom,
        close: close(tolerance),
        triangles: triangles.as_ref().map(|(t, ..)| t.as_slice()),
        plain: triangles.as_ref().map(|(_, p, ..)| p.as_slice()),
        moves: triangles.as_ref().map(|(.., moves)| moves),
    };
    // Timed as the stage `surface`, each level move a piece of its
    // `levels` (decision 0126).
    let surface_span = watch.timer().start("surface");
    let surface = ToolSurface::build(
        &lattice,
        on.grid.pitch(),
        cross,
        &watch.timer().within("surface"),
    )?;
    surface_span.end();
    if let Some(at) = unheld.into_inner().ok().flatten() {
        return Err(StrategyError::Fault(format!(
            "a level move went into the part at ({:.3}, {:.3}, {:.3}) with nothing found \
             holding the tool there",
            at.x, at.y, at.z
        )));
    }
    Ok((on, classes, surface))
}

/// Where what holds the tool changes along `change`, from its ground end:
/// the measurements between its ends halved until they are `close` apart
/// and the place found moves by less than that, each a drop, held as
/// [`Seat::rest_in`] tells, or a level move, held as
/// [`Sweep::first_entry_held`] tells; the last place found where `same` says
/// the tool is held as at the ground end, from whether a face machined holds
/// it and whether it rolls over a sharp edge, and that `keep` keeps to, as
/// inside an area. `None` where no place between is. And whether the halvings stopped at their bound, [`MAX_HALVINGS`],
/// before the place settled: the place found is still one held as the
/// ground end is, but may be short of where the hold changes.
pub(crate) fn change_at(
    (seat, sweep): (&Seat<'_>, &Sweep<'_>),
    change: &Change,
    (same, keep): (impl Fn(bool, bool) -> bool, impl Fn(DVec3) -> bool),
    close: f64,
) -> (Option<DVec3>, bool) {
    let mut scratch = Vec::new();
    let mut probe = |s: f64| match change.along.at(s) {
        Probe::Drop(p) => {
            let (r, rolling) = seat.rest_in(p.x, p.y, &mut scratch)?;
            Some((p.extend(r.z), r.machined, rolling))
        }
        Probe::Level(a, b) => match sweep.first_entry_held(a, b) {
            (Touch::At { tip, .. }, Some(moved)) => {
                let (machined, rolling) = held_at(seat, tip, moved, &mut scratch);
                Some((tip, machined, rolling))
            }
            _ => None,
        },
    };
    let span = change.ground.1.distance(change.other.1);
    let (mut near, mut away) = (0.0, 1.0);
    let (mut found, mut moved): (Option<DVec3>, f64) = (None, f64::INFINITY);
    let settled =
        |near: f64, away: f64, moved: f64| (away - near) * span <= close && moved <= close;
    for _ in 0..MAX_HALVINGS {
        if settled(near, away, moved) {
            return (found, false);
        }
        let mid = 0.5 * (near + away);
        match probe(mid) {
            Some((at, machined, rolling)) if same(machined, rolling) && keep(at) => {
                moved = found.map_or(f64::INFINITY, |f| f.distance(at));
                (near, found) = (mid, Some(at));
            }
            _ => away = mid,
        }
    }
    (found, !settled(near, away, moved))
}

/// What holds the tool with its tip at `tip`, come to by a level move that
/// says it is held as `moved` says (whether a face machined holds it, and
/// whether it rolls over a sharp edge): where the tool rests there, the drop
/// at its place at its height to rounding, as the drop classes that place
/// ([`Seat::rest_in`]), as a node's is; where it stands beside a wall, the
/// drop there below it, or none, or on the leap above it, as the move says.
/// So a place where the tool rolls over a sharp edge is told so however it
/// was come to, and a strip of them has no hole a level move told otherwise.
fn held_at(
    seat: &Seat<'_>,
    tip: DVec3,
    moved: (bool, bool),
    scratch: &mut Vec<u32>,
) -> (bool, bool) {
    match seat.rest_in(tip.x, tip.y, scratch) {
        Some((rest, rolling)) if (rest.z - tip.z).abs() <= ROUNDING => (rest.machined, rolling),
        _ => moved,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use camcraft_geom::mesh::TriMesh;
    use camcraft_geom::surface::Origin;
    use camcraft_geom::synthetic;
    use camcraft_geom::tool_surface::{Placed, Vertex};
    use camcraft_geom::trigrid::TriSurface;
    use camcraft_job::tool_shape::{Ball, Bullnose, Cutter, Flat};
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    use camcraft_toolpath::cutter::dropcutter::DropCutter;
    use camcraft_toolpath::cutter::surfaces::{Group, PartSurfaces, by_an_edge};

    /// The tools tried: a flat, a ball and a bullnose.
    fn cutters() -> [Cutter; 3] {
        [
            Flat::new(1.5).unwrap().into(),
            Ball::new(1.5).unwrap().into(),
            Bullnose::new(1.5, 0.5).unwrap().into(),
        ]
    }

    /// Over `mesh`, for each kind of tool: the mesh closed, every edge two
    /// triangles' but on the domain's edge or the cut; every node's vertex at
    /// its drop; every level vertex a place the tool is clear at, its drop
    /// there no higher, and a micron further along its edge in.
    fn true_and_closed(mesh: &TriMesh, half: f64, stepover: f64, cut: bool) {
        for c in cutters() {
            let tool = EffectiveTool::of(&c, Allowance::none()).unwrap();
            let part = PartSurfaces::whole(DropCutter::new(mesh));
            let seat = part.under(&tool).unwrap();
            let area = Region::rectangle(DVec2::splat(-half), DVec2::splat(half));
            let bounds = area.bounds().unwrap();
            let (on, _, s) = over(
                &seat,
                &area,
                bounds,
                (stepover, 0.01, f64::NEG_INFINITY),
                (1 << 20, &Watch::default(), None),
                |_, _| 0,
            )
            .unwrap();
            let check = s.check();
            assert_eq!(
                (check.open, check.over_two, check.no_area),
                (0, 0, 0),
                "{c:?}: {check:?}"
            );
            assert_eq!(check.at_cut > 0, cut, "{c:?}: {check:?}");
            let built = s.built();
            assert_eq!(built.odd, 0, "{c:?}: {built:?}");
            for n in 0..s.nodes() {
                let p = s.point(n).unwrap();
                match s.vertex(n).unwrap() {
                    Vertex::Node(m) => assert_eq!(Some(p.z), on.heights.get(m as usize).copied()),
                    // A node blocked only by rounding, its drop at the level
                    // to a hair, or at the very edge of the tool's reach of a
                    // wall, where its drop leaps: a level move towards it
                    // finds nothing. The vertex is the node's place, and a
                    // micron back the tool is clear, to rounding.
                    Vertex::Level {
                        clear,
                        blocked,
                        z,
                        placed: Placed::Never,
                    } => {
                        let at = on.grid.xy(blocked).unwrap();
                        assert!(p.truncate().distance(at) < 1e-12, "{c:?} {p}");
                        let back = at + (on.grid.xy(clear).unwrap() - at).normalize() * 1e-6;
                        let h = seat.drop_at(back.x, back.y);
                        assert!(h.is_none_or(|h| h <= z + 1e-9), "{c:?} {p} {h:?}");
                    }
                    Vertex::Level {
                        blocked, z, placed, ..
                    } => {
                        // Clear to rounding, of its height and of its place:
                        // where the drop leaps, a part in 1e15 of the move
                        // either way is the leap.
                        let way = on.grid.xy(blocked).unwrap() - p.truncate();
                        let back = p.truncate() - way.normalize() * 1e-9;
                        let drop = seat.drop_at(back.x, back.y);
                        assert!(drop.is_none_or(|h| h <= z + 1e-9), "{c:?} {p} {placed:?}");
                        let q = p.truncate() + way.normalize() * 1e-6;
                        let on_past = seat.drop_at(q.x, q.y);
                        assert!(
                            on_past.is_some_and(|h| h > z),
                            "{c:?} {p} {placed:?}: {on_past:?} a micron on"
                        );
                    }
                }
            }
        }
    }

    /// A step, its wall upright between lattice nodes, the whole area on
    /// the part.
    #[test]
    fn over_a_step() {
        true_and_closed(&synthetic::step(4.0, 20.0), 6.0, 0.6, false);
    }

    /// A ball the tool leaves all round, below its middle: the surface goes
    /// down beside it to the cut.
    #[test]
    fn round_a_ball_it_leaves() {
        true_and_closed(&synthetic::uv_sphere(5.0, 16, 24), 9.0, 0.9, true);
    }

    /// Over a step a ball rolls over the top edge of: every level vertex the
    /// tool rests at, the drop at its place at its height, is classed as the
    /// drop classes that place, as a node is, the move that came to it
    /// notwithstanding; some of them where it rolls over the edge.
    #[test]
    fn a_level_vertex_the_tool_rests_at_is_classed_as_its_drop() {
        let class_of = |machined: bool, rolling: bool| match (machined, rolling) {
            (false, _) => 1,
            (true, true) => 2,
            (true, false) => 0,
        };
        let ball: Cutter = Ball::new(1.5).unwrap().into();
        let tool = EffectiveTool::of(&ball, Allowance::none()).unwrap();
        let mesh = synthetic::step(4.0, 20.0);
        let part = PartSurfaces::whole(DropCutter::new(&mesh));
        let seat = part.under(&tool).unwrap();
        let area = Region::rectangle(DVec2::splat(-6.0), DVec2::splat(6.0));
        let bounds = area.bounds().unwrap();
        let (_, _, s) = over(
            &seat,
            &area,
            bounds,
            (0.6, 0.01, f64::NEG_INFINITY),
            (1 << 20, &Watch::default(), None),
            class_of,
        )
        .unwrap();
        let (mut resting, mut rolling) = (0, 0);
        let mut scratch = Vec::new();
        for n in 0..s.nodes() {
            let Some(Vertex::Level {
                placed: Placed::Entered,
                ..
            }) = s.vertex(n)
            else {
                continue;
            };
            let p = s.point(n).unwrap();
            let Some((rest, rolls)) = seat.rest_in(p.x, p.y, &mut scratch) else {
                continue;
            };
            if (rest.z - p.z).abs() <= ROUNDING {
                resting += 1;
                rolling += usize::from(rolls);
                assert_eq!(s.class(n), Some(class_of(rest.machined, rolls)), "{p}");
            }
        }
        assert!(
            resting > 0 && rolling > 0,
            "{resting} resting, {rolling} rolling"
        );
    }

    /// A block machined standing on a floor avoided: the ground is the
    /// block's top and its walls, and it ends at the walls' foot, all round,
    /// each place where it ends a place the tool can be, the floor holding it
    /// there and the wall a hair up.
    #[test]
    fn a_block_on_a_floor_avoided_ends_at_its_foot() {
        let (ground, avoided) = (0, 1);
        let class_of = |machined: bool, _| if machined { ground } else { avoided };
        for c in cutters() {
            let tool = EffectiveTool::of(&c, Allowance::none()).unwrap();
            let block = synthetic::cuboid(DVec3::new(-2.0, -2.0, 0.0), DVec3::new(2.0, 2.0, 3.0));
            let floor = synthetic::plane(0.0, 8.0);
            let part = PartSurfaces::grouped(vec![
                Group::new(block, Allowance::none(), true),
                Group::new(floor, Allowance::none(), false),
            ]);
            let seat = part.under(&tool).unwrap();
            let area = Region::rectangle(DVec2::splat(-6.0), DVec2::splat(6.0));
            let bounds = area.bounds().unwrap();
            let (_, _, s) = over(
                &seat,
                &area,
                bounds,
                (0.6, 0.01, -1.0),
                (1 << 20, &Watch::default(), None),
                class_of,
            )
            .unwrap();
            let sweep = Sweep::new(&seat);
            let classes: Vec<u32> = (0..s.nodes()).map(|n| s.class(n).unwrap()).collect();
            let (g, _) = s.ground_and_flank(
                &classes,
                |c| c == ground,
                2,
                |ch| {
                    change_at(
                        (&seat, &sweep),
                        ch,
                        (|machined, _| machined, |_| true),
                        1e-4,
                    )
                    .0
                },
                &camcraft_geom::timer::Timer::default(),
            );
            assert_eq!(g.bands(), 1, "{c:?}");
            let chains = g.edges(0);
            assert_eq!(chains.len(), 1, "{c:?}");
            assert!(chains[0].closed, "{c:?}");
            for &n in &chains[0].cuts {
                let p = g.point(n).unwrap();
                assert_eq!(g.origin(n), Some(Origin::Border));
                assert_eq!(g.class(n), Some(avoided), "{c:?} {p}");
                // On the floor, by the tool's radius or less from the block.
                assert!(p.z.abs() < 1e-3, "{c:?} {p}");
                let out = (p.truncate().abs() - DVec2::splat(2.0)).max(DVec2::ZERO);
                assert!(out.length() <= 1.5 + 1e-6, "{c:?} {p}");
                // Clear to rounding: where the drop leaps, at the edge of the
                // tool's reach, a part in 1e15 of its place is the leap.
                let away = p.truncate().signum() * out.normalize_or_zero();
                let back = p.truncate() + away * 1e-9;
                let h = seat.drop_at(back.x, back.y).unwrap();
                assert!(h <= p.z + 1e-6, "{c:?} {p} {h}");
            }
        }
    }

    /// The lattice a finish samples, its level moves and its drops told with
    /// fewer drops onto the triangles, is the one it was when every one was
    /// made: each node's height and class, each square kept, plain or cut at
    /// the levels, and each level move, to the last bit. Over `most` of a quarter
    /// of each part, under a ball and a bullnose.
    fn the_lattice_is_as_it_was(parts: Vec<(&str, TriMesh)>, most: f64) {
        for (name, mesh) in parts {
            let on = mesh.bounds().unwrap();
            let (lo, hi) = (on.min.truncate(), on.max.truncate());
            let far = lo + (0.5 * (hi - lo)).min(DVec2::splat(most));
            let area = Region::rectangle(lo, far);
            let bounds = area.bounds().unwrap();
            for c in [
                Cutter::from(Ball::new(3.0).unwrap()),
                Bullnose::new(3.0, 1.0).unwrap().into(),
            ] {
                let tool = EffectiveTool::of(&c, Allowance::none()).unwrap();
                let cutter = DropCutter::new(&mesh);
                let part = PartSurfaces::whole(cutter.clone());
                let seat = part.under(&tool).unwrap();
                let sweep = Sweep::new(&seat);
                let bottom = on.min.z + 1.0;
                let told = |(touch, held): (Touch, Option<(bool, bool)>)| match (touch, held) {
                    (Touch::At { t, .. }, Some((_, edge))) => Crossing::At {
                        t,
                        class: u32::from(edge),
                    },
                    (Touch::StartsIn, _) => Crossing::StartsIn,
                    _ => Crossing::Never,
                };
                let sampled = |was: bool| {
                    let cross = |a: DVec3, b: DVec3| {
                        told(if was {
                            sweep.first_entry_held_as_it_was(a, b)
                        } else {
                            sweep.first_entry_held(a, b)
                        })
                    };
                    let (on, classes, squares) = AreaGrid::sampled_as(
                        &area,
                        bounds,
                        (0.4, 1.0, 1 << 22),
                        (Some((3.0, 0.02, bottom)), Some((bottom, 5e-4, &cross))),
                        &Watch::default(),
                        |x, y, scratch| {
                            let mut held = Vec::new();
                            let z = if was {
                                cutter.drop_as_it_was(&tool, (x, y), scratch, Some(&mut held))
                            } else {
                                cutter.rest_on_in(&tool, (x, y), scratch, &mut held)
                            }?;
                            Some((z, u32::from(by_an_edge(&mesh, &held))))
                        },
                    )
                    .unwrap();
                    let heights: Vec<u64> = on.heights.iter().map(|h| h.to_bits()).collect();
                    let (triangles, plain, counts, moves) = squares.unwrap();
                    let mut moves: Vec<_> = moves
                        .into_iter()
                        .map(|(k, c)| match c {
                            Crossing::At { t, class } => (k, t.to_bits(), class),
                            Crossing::StartsIn => (k, 1, u32::MAX),
                            Crossing::Never => (k, 2, u32::MAX),
                        })
                        .collect();
                    moves.sort_unstable();
                    (heights, classes, triangles, plain, counts, moves)
                };
                let (new, old) = (sampled(false), sampled(true));
                assert!(new == old, "{name} {c:?}: {:?}, was {:?}", new.4, old.4);
                assert!(
                    new.4.moves > 0 && !new.4.leaves.is_empty(),
                    "{name}: {:?}",
                    new.4
                );
            }
        }
    }

    /// The path of a part of the fixtures.
    fn at(name: &str) -> String {
        format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
    }

    /// The dish alone, for the runs made every day.
    fn dish() -> Vec<(&'static str, TriMesh)> {
        let mm = camcraft_import::stl::Units::Millimetres;
        let (mesh, _) = camcraft_import::stl::load_stl(at("stl/dish.stl"), mm).unwrap();
        vec![("dish", mesh)]
    }

    /// The bowl, the dish and a part of pockets, bosses and walls.
    fn parts() -> Vec<(&'static str, TriMesh)> {
        let step = |name: &str| {
            camcraft_import::step::load_step(at(name), 0.0175)
                .unwrap()
                .0
                .mesh()
                .clone()
        };
        let mut parts = vec![
            ("bowl", step("step/bowl_01.step")),
            ("ops-3d", step("step/ops_3d.step")),
        ];
        parts.extend(dish());
        parts
    }

    /// A corner of the dish.
    #[test]
    fn the_lattice_is_square_for_square_as_it_was() {
        the_lattice_is_as_it_was(dish(), 20.0);
    }

    /// The bowl, the dish and a part of pockets and bosses.
    #[test]
    #[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
    fn the_lattice_is_square_for_square_as_it_was_everywhere() {
        the_lattice_is_as_it_was(parts(), 120.0);
    }
}
