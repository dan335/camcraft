//! The chips read from the material, against what they are by hand: the
//! textbook `fz · sin φ` and chip thinning at a radial width for a flat
//! cutter's side, a ball's chip at a depth and down a ramp, a plunge, the
//! constant-load roughing's own arc of engagement, a move's chips at the
//! feed asked and at the speed a machine reaches, and the window a bit wants.

use std::f64::consts::{FRAC_PI_2, PI};

use camcraft_geom::contour::Region;
use camcraft_geom::engagement::engaged;
use camcraft_sim::stock::{CellRect, Stock};
use glam::{DVec2, DVec3, dvec2, dvec3};

use super::engagement::Sample;
use super::window::{HARDWOOD, THINNEST};
use super::*;
use crate::cutter::tool::{Ball, Cutter, Flat};
use crate::job::{Grade, Material, MaterialKind, Motion, Species, SpindleDirection, ToolMaterial};
use crate::path::motion::plan;
use crate::path::toolpath::{Facts, MoveRole, Toolpath};

/// A 3/8 in bit's radius, in millimetres.
const R: f64 = 4.7625;

/// A block 60 mm square round the origin, `pitch` apart, each cell as high as
/// `height` says at its centre.
fn stock(pitch: f64, height: impl Fn(DVec2) -> f64) -> Stock {
    let mut s = Stock::block(dvec2(-30.0, -30.0), dvec2(30.0, 30.0), 10.0, -40.0, pitch).unwrap();
    let field = s.top();
    let (nx, ny) = (field.nx(), field.ny());
    let cells: Vec<f32> = (0..ny)
        .flat_map(|iy| (0..nx).map(move |ix| (ix, iy)))
        .map(|(ix, iy)| height(s.top().position(ix, iy).unwrap()) as f32)
        .collect();
    s.write_cells(CellRect::all(nx, ny), &cells);
    s
}

/// A flat cutter at level `-depth` with `width` of material on its left: the
/// material `depth` deep where `y > R − width`, cut down to the tool's level
/// elsewhere, as the last pass left it.
fn side_cut(pitch: f64, width: f64, depth: f64) -> Stock {
    stock(pitch, |p| if p.y > R - width { 0.0 } else { -depth })
}

fn sample(tool: Cutter, s: &Stock, tip: DVec3, dir: DVec3) -> Option<Sample> {
    Recorder::new(&tool, Some(2), s)
        .unwrap()
        .sample(s, tip, dir.normalize())
}

fn flat() -> Cutter {
    Flat::new(R).unwrap().into()
}

fn ball() -> Cutter {
    Ball::new(R).unwrap().into()
}

/// The textbook chip of a flat cutter's side cutting `width` wide: the
/// element at the entry angle `φ = acos(1 − width/R)` takes `fz · sin φ`, the
/// most of any, and the arc in material is `φ` (chip thinning; a slot's is a
/// half circle, its chip the whole `fz`). Found from the material to within
/// what a cell's width of the radial width moves it, and the arc to within a
/// cell's width at the rim and one place round the axis. The errors here are
/// the ones the decision gives.
#[test]
fn a_flat_cutters_side_takes_the_textbook_chip() {
    for pitch in [0.05, 0.132] {
        for width in [0.5, 1.0, 1.778, 3.0, R, 6.0, 2.0 * R] {
            let s = side_cut(pitch, width, 3.0);
            let got = sample(flat(), &s, dvec3(0.0, 0.0, -3.0), DVec3::X).unwrap();
            let phi = (1.0 - width / R).clamp(-1.0, 1.0).acos();
            let lead = if phi < FRAC_PI_2 { phi.sin() } else { 1.0 };
            // How much the chip and the arc move for a cell's width more or
            // less: d sin φ / d width and dφ / d width.
            let per_width = (1.0 - width / R).abs() / (R * phi.sin().max(0.05));
            let dphi = 1.0 / (R * phi.sin().max(0.05));
            let places = (std::f64::consts::TAU * (R + pitch) / pitch).ceil();
            let each = std::f64::consts::TAU / places;
            eprintln!(
                "flat side, pitch {pitch}, width {width:.3}: chip {:.4} fz against {lead:.4} \
                 ({:+.2}%), arc {:.2}° against {:.2}° ({:+.2}°)",
                got.lead,
                100.0 * (got.lead - lead) / lead,
                got.arc.to_degrees(),
                phi.to_degrees(),
                (got.arc - phi).to_degrees()
            );
            assert!(
                (got.lead - lead).abs() <= per_width * pitch + 1.0 / 255.0,
                "{pitch} {width}: {got:?} against {lead}"
            );
            assert!(
                (got.arc - phi).abs() <= dphi * pitch + 2.0 * each,
                "{pitch} {width}: {got:?} against {phi}"
            );
            assert!((got.depth - 3.0).abs() < 1e-6, "{got:?}");
        }
    }
}

/// Running along a wall it has already cut, a flat cutter's side meets
/// nothing the grid can tell from the wall's edge: nothing is in material,
/// though the cells just outside its rim at its flank hold the wall. A cut
/// a cell and a half wide is.
#[test]
fn a_wall_already_cut_is_not_material() {
    for pitch in [0.05, 0.132] {
        let wide = side_cut(pitch, 1.5 * pitch, 3.0);
        assert!(sample(flat(), &wide, dvec3(0.0, 0.0, -3.0), DVec3::X).is_some());
        for width in [0.0, -0.3 * pitch] {
            let s = side_cut(pitch, width, 3.0);
            assert_eq!(
                sample(flat(), &s, dvec3(0.0, 0.0, -3.0), DVec3::X),
                None,
                "{pitch} {width}"
            );
        }
    }
}

/// Over a void, the depth is what stands above the tip: a flat cutter's side
/// and its end going down, and a ball's profile, each 3 mm under the top of
/// material with a void 2 mm tall in it, 0.5 mm over the tip, read 1 mm
/// deep, the material under the void and over it; with nothing beneath, the
/// same material reads 3 mm, the top less the tip, as it always has. Where
/// it meets material is the same either way.
#[test]
fn over_a_void_the_depth_is_what_stands() {
    use camcraft_sim::stock::UnderBuilder;
    let solid = side_cut(0.132, 3.0, 3.0);
    let mut b = UnderBuilder::new(solid.clone());
    let (nx, ny) = (solid.top().nx(), solid.top().ny());
    for iy in 0..ny {
        for ix in 0..nx {
            b.remove(ix, iy, -2.5, -0.5);
        }
    }
    let carried = b.build().unwrap();
    assert!(carried.under().is_some());
    let tip = dvec3(0.0, 0.0, -3.0);
    for (tool, dir) in [(flat(), DVec3::X), (flat(), -DVec3::Z), (ball(), DVec3::X)] {
        let got = sample(tool, &carried, tip, dir).unwrap();
        let was = sample(tool, &solid, tip, dir).unwrap();
        assert!((got.depth - 1.0).abs() < 1e-6, "{tool:?} {dir}: {got:?}");
        assert!((was.depth - 3.0).abs() < 1e-6, "{tool:?} {dir}: {was:?}");
        assert_eq!((got.lead, got.arc, got.side), (was.lead, was.arc, was.side));
    }
}

/// A link that comes down beside a wall it does not reach, as adaptive
/// clearing's do onto the start of a pass, reads the wall just outside its
/// rim; the simulator cuts nothing along it, so nothing is kept of it. Where
/// the wall stands within its reach, the move cuts and what it met is kept.
#[test]
fn a_move_that_cuts_nothing_met_nothing() {
    use crate::cutter::allowance::{Allowance, EffectiveTool};
    use crate::path::simadapt::sim_moves;
    let pitch = 0.132;
    let tool = EffectiveTool::of(&flat(), Allowance::none()).unwrap();
    let met_by = |wall: f64| {
        let mut s = stock(pitch, |p| if p.y > wall { 0.0 } else { -2.0 });
        let mut path = Toolpath::new();
        path.rapid_to(dvec3(0.0, 0.0, -1.8)).unwrap();
        path.feed_to(dvec3(0.0, 0.04, -2.0), MoveRole::Transition, 5842.0)
            .unwrap();
        let mut rec = Recorder::new(&flat(), Some(2), &s).unwrap();
        let mut read = Reading::new(Some(&mut rec), path.moves(), 0);
        s.sweep_watched(&sim_moves(&path), &tool, &mut read);
        rec.finish().met(1)
    };
    // Beyond the rim by more than the move comes towards it, within where
    // the side reads.
    let beside = met_by(R + 0.06);
    assert!(!beside.engaged() && beside.removed == 0.0, "{beside:?}");
    let into = met_by(R - 0.5);
    assert!(into.engaged() && into.removed > 0.0, "{into:?}");
}

/// What the simulator took on each move is kept with what the tool met, for
/// every move that took any, read or not: together it is what the
/// material's volume fell by.
#[test]
fn what_each_move_took_is_the_simulators() {
    use crate::cutter::allowance::{Allowance, EffectiveTool};
    use crate::path::simadapt::sim_moves;
    let tool = EffectiveTool::of(&flat(), Allowance::none()).unwrap();
    let mut s = stock(0.132, |_| 0.0);
    let before = s.volume();
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-20.0, 0.0, 5.0)).unwrap();
    path.feed_to(dvec3(-20.0, 0.0, -2.0), MoveRole::Plunge, 600.0)
        .unwrap();
    path.feed_to(dvec3(10.0, 0.0, -2.0), MoveRole::Cut, 3000.0)
        .unwrap();
    path.feed_to(dvec3(10.0, 5.0, -3.0), MoveRole::Cut, 3000.0)
        .unwrap();
    path.feed_to(dvec3(10.0, 5.0, 5.0), MoveRole::Retract, 3000.0)
        .unwrap();
    let mut rec = Recorder::new(&flat(), Some(2), &s).unwrap();
    let mut read = Reading::new(Some(&mut rec), path.moves(), 0);
    s.sweep_watched(&sim_moves(&path), &tool, &mut read);
    let met = rec.finish();
    let fell = before - s.volume();
    let took: Vec<f64> = (0..path.len())
        .map(|i| f64::from(met.met(i).removed))
        .collect();
    let all: f64 = took.iter().sum();
    assert!((all - fell).abs() < 1e-5 * fell, "{took:?} against {fell}");
    // The plunge, a 3/8 in circle 2 mm into the block, and the slot 30 mm
    // long after it, which takes its rounded far end and leaves the near
    // one, the plunge's: by the grid, to a few cells' share.
    let plunge = PI * R * R * 2.0;
    assert!((took[1] - plunge).abs() < 0.02 * plunge, "{took:?}");
    let slot = 30.0 * 2.0 * R * 2.0;
    assert!((took[2] - slot).abs() < 0.02 * slot, "{took:?}");
    assert!(took[3] > 0.0 && took[4] == 0.0, "{took:?}");
}

/// The same arc as the constant-load roughing finds for the same material
/// ([`camcraft_geom::engagement::engaged`]), with the region exact where the
/// recorder reads cells: to within a cell's width at the rim and a place
/// round the axis.
#[test]
fn the_arc_is_the_roughings_own() {
    let pitch = 0.1;
    for width in [0.6, 1.2, 1.778, 2.5, 4.0] {
        let s = side_cut(pitch, width, 2.0);
        let got = sample(flat(), &s, dvec3(0.0, 0.0, -2.0), DVec3::X).unwrap();
        let uncut = Region::rectangle(dvec2(-30.0, R - width), dvec2(30.0, 30.0));
        let trail = [dvec2(-20.0, 0.0), DVec2::ZERO];
        let own = engaged(DVec2::ZERO, R, &uncut, &trail, R).angle();
        let dphi = 1.0 / (R * own.sin().max(0.05));
        // Read as a run reads it, along a pass, the cells ahead asked whether
        // the tool goes on to cut them.
        let path = path_along(&[dvec2(-15.0, 0.0), dvec2(15.0, 0.0)]);
        let (_, along, _) = most(&read_both_ways(&side_cut(pitch, width, 3.0), &path), &path);
        eprintln!(
            "against the roughing's arc, width {width}: {:.2}° at a sample, {:.2}° along a \
             pass, against {:.2}°",
            got.arc.to_degrees(),
            along.to_degrees(),
            own.to_degrees()
        );
        for arc in [got.arc, along] {
            assert!(
                (arc - own).abs() <= dphi * pitch + 2.0 * PI / 150.0,
                "{width}: {arc:.4} against {own:.4}"
            );
        }
    }
}

/// Read move 1 of `path` in `s` as it stands, nothing after it.
fn read_one(rec: &mut Recorder, s: &Stock, path: &Toolpath) {
    let (from, m) = (path.moves()[0].to, &path.moves()[1]);
    let own = s.pieces(from, &crate::path::simadapt::sim_move(m));
    rec.read(s, (1, from, m), (&own, &[]));
}

/// How high the walls earlier levels left stand above the tool's tip, as
/// a roughing three millimetres a level leaves them after thirteen levels.
const WALL: f64 = 40.0;

/// What a flat tool, its tip `-3` down, meets along a path in the material
/// `height` gives: the path's first move where it starts, then a feed along
/// `points`.
fn path_along(points: &[DVec2]) -> Toolpath {
    let mut path = Toolpath::new();
    let mut points = points.iter();
    if let Some(p) = points.next() {
        path.rapid_to(p.extend(-3.0)).unwrap();
    }
    for p in points {
        path.feed_to(p.extend(-3.0), MoveRole::Cut, 3000.0).unwrap();
    }
    path
}

/// What a flat tool meets along `path`, cut into `s`, swept `chunk` moves at
/// a time as the linker sweeps what it has linked, each stretch from the last
/// move of the one before: what follows a stretch is not known while it is
/// read.
fn read_along(s: Stock, path: &Toolpath, chunk: usize) -> Engagement {
    swept(s, path, chunk).0
}

/// What a flat tool meets along `path` in `s`, read as a run reads it, cut
/// `chunk` moves at a time, and the material it leaves.
fn swept(s: Stock, path: &Toolpath, chunk: usize) -> (Engagement, Stock) {
    swept_by(flat(), s, path, chunk)
}

/// [`swept`], by `cutter`, two-fluted.
fn swept_by(cutter: Cutter, mut s: Stock, path: &Toolpath, chunk: usize) -> (Engagement, Stock) {
    use crate::cutter::allowance::{Allowance, EffectiveTool};
    use crate::path::simadapt::sim_moves_of;
    let tool = EffectiveTool::of(&cutter, Allowance::none()).unwrap();
    let mut rec = Recorder::new(&cutter, Some(2), &s).unwrap();
    let moves = path.moves();
    let mut next = 0;
    while next + 1 < moves.len() {
        let end = (next + chunk).min(moves.len() - 1);
        let stretch = &moves[next..=end];
        let mut read = Reading::new(Some(&mut rec), stretch, next);
        s.sweep_watched(&sim_moves_of(stretch), &tool, &mut read);
        next = end;
    }
    (rec.finish(), s)
}

/// The most of what `met` says of each move of `path` after its first: how
/// deep, the arc, and how deep where full width.
fn most(met: &Engagement, path: &Toolpath) -> (f64, f64, f64) {
    (1..path.len())
        .map(|i| met.met(i))
        .fold((0.0, 0.0, 0.0), |(d, a, f), m| {
            (
                d.max(f64::from(m.depth)),
                a.max(f64::from(m.arc)),
                f.max(f64::from(m.full_width_depth)),
            )
        })
}

/// Read along `path` in `s` whole, and a move at a time: the same either
/// way, since what waits on the moves after a stretch is settled when they
/// come. What was read.
fn read_both_ways(s: &Stock, path: &Toolpath) -> Engagement {
    let whole = read_along(s.clone(), path, usize::MAX / 2);
    let piecemeal = read_along(s.clone(), path, 1);
    assert_eq!(whole, piecemeal, "read whole and a move at a time");
    whole
}

/// Along the bottom of a channel its own width, between walls earlier levels
/// left 40 mm above its tip, a flat tool taking the next 3 mm full width
/// reads 3 mm, full width: the walls at its flanks are beside it, and it
/// never cuts them.
#[test]
fn a_channel_its_own_width_reads_the_level_not_its_walls() {
    for pitch in [0.05, 0.132] {
        let s = stock(pitch, |p| {
            if p.y.abs() > R {
                WALL - 3.0
            } else if p.x > 0.0 {
                0.0
            } else {
                -3.0
            }
        });
        let path = path_along(&[dvec2(-15.0, 0.0), dvec2(15.0, 0.0)]);
        let (depth, arc, full) = most(&read_both_ways(&s, &path), &path);
        eprintln!(
            "channel, pitch {pitch}: {depth:.3} mm deep, arc {:.1}°, full width {full:.3} mm",
            arc.to_degrees()
        );
        assert!((depth - 3.0).abs() < 1e-5, "{pitch}: {depth}");
        assert!((full - 3.0).abs() < 1e-5, "{pitch}: {full}");
    }
}

/// A flat tool taking a strip 1 or 2 mm wide, 3 mm deep, along a wall
/// earlier levels left 40 mm above its tip reads 3 mm, and the same arc as
/// with no wall there, not full width: the wall at its flank is beside it
/// either way.
#[test]
fn a_strip_along_a_tall_wall_reads_the_strip() {
    for pitch in [0.05, 0.132] {
        for width in [1.0, 2.0] {
            let walled = stock(pitch, |p| {
                if p.y > R {
                    WALL - 3.0
                } else if p.y > R - width {
                    0.0
                } else {
                    -3.0
                }
            });
            let plain = side_cut(pitch, width, 3.0);
            let path = path_along(&[dvec2(-15.0, 0.0), dvec2(15.0, 0.0)]);
            let (depth, arc, full) = most(&read_both_ways(&walled, &path), &path);
            let (_, without, _) = most(&read_both_ways(&plain, &path), &path);
            let exact = (1.0 - width / R).acos();
            eprintln!(
                "strip {width} mm along a {WALL} mm wall, pitch {pitch}: {depth:.3} mm deep, \
                 arc {:.2}° against {:.2}° with no wall and {:.2}° exact",
                arc.to_degrees(),
                without.to_degrees(),
                exact.to_degrees()
            );
            assert!((depth - 3.0).abs() < 1e-5, "{pitch} {width}: {depth}");
            assert_eq!(arc, without, "{pitch} {width}");
            assert_eq!(full, 0.0);
        }
    }
}

/// A flat tool truly cutting full width 40 mm deep, into a block standing
/// that high ahead of it, reads 40 mm, full width: what is ahead and cut is
/// what it meets.
#[test]
fn a_deep_slot_reads_deep() {
    let s = stock(0.132, |p| {
        if p.x > 0.0 || p.y.abs() > R {
            WALL - 3.0
        } else {
            -3.0
        }
    });
    let path = path_along(&[dvec2(-15.0, 0.0), dvec2(15.0, 0.0)]);
    let met = read_both_ways(&s, &path);
    let (depth, _, full) = most(&met, &path);
    assert!((depth - WALL).abs() < 1e-5, "{depth}");
    assert!((full - WALL).abs() < 1e-5, "{full}");
    // And it is noted, deeper than half the bit (CC239).
    let found = slots(&path, &met, R);
    assert_eq!(found.moves, 1);
    assert!(found.deepest.is_some_and(|p| (p.value - WALL).abs() < 1e-5));
}

/// A slot ramped down round a closed loop, 2 mm a lap, to 6 mm, its lap at
/// the level, and then widened by a pass round it 2 mm further in, as slot
/// clearing opens an area along its middle and its passes widen it: each lap
/// reads the layer it takes, full width and no deeper than its 2 mm and the
/// rounding of a cell, not the 6 mm its walls stand to, though the widening
/// pass, stepping in from the end of the lap at the level, cuts the inner
/// wall at once; the widening pass reads the 6 mm it takes, a strip, not
/// full width. None is noted as a full-width cut deeper than half the bit,
/// as none is one. Read as it was before decision 0054's amendment of
/// 2026-11-27, the lap at the level read the 6 mm wall beside it as its
/// depth.
#[test]
fn a_ramped_slots_laps_read_their_own_layer() {
    let s = stock(0.1, |_| 0.0);
    let ring = |out: f64| {
        let (a, b) = (15.0 + out, 10.0 + out);
        [dvec2(-a, -b), dvec2(a, -b), dvec2(a, b), dvec2(-a, b)]
    };
    let lap = ring(0.0);
    let perimeter = 100.0;
    let mut path = Toolpath::new();
    path.rapid_to(lap[0].extend(0.0)).unwrap();
    // Down 2 mm a lap round the loop, each corner a share of it on.
    let mut gone = 0.0;
    for k in 0..3 {
        for i in 1..=4 {
            let (p, q) = (lap[i - 1], lap[i % 4]);
            gone += p.distance(q);
            let z = -2.0 * (f64::from(k) + gone / perimeter);
            path.feed_to(q.extend(z), MoveRole::Ramp, 3000.0).unwrap();
        }
        gone = 0.0;
    }
    let slot_moves = path.len();
    for q in lap.iter().skip(1).chain([&lap[0]]) {
        path.feed_to(q.extend(-6.0), MoveRole::Ramp, 3000.0)
            .unwrap();
    }
    let laps = path.len();
    let wide = ring(-2.0);
    path.feed_to(wide[0].extend(-6.0), MoveRole::Cut, 3000.0)
        .unwrap();
    for q in wide.iter().skip(1).chain([&wide[0]]) {
        path.feed_to(q.extend(-6.0), MoveRole::Cut, 3000.0).unwrap();
    }
    let met = read_both_ways(&s, &path);
    let deepest = |range: std::ops::Range<usize>| {
        range.fold((0.0f64, 0.0f64), |(d, f), i| {
            let m = met.met(i);
            (
                d.max(f64::from(m.depth)),
                f.max(f64::from(m.full_width_depth)),
            )
        })
    };
    let (ramps, ramps_full) = deepest(1..slot_moves);
    let (level, level_full) = deepest(slot_moves..laps);
    let (widened, widened_full) = deepest(laps + 1..path.len());
    eprintln!(
        "slot ramps {ramps:.3} deep, {ramps_full:.3} full width; its level lap \
         {level:.3}, {level_full:.3}; widening {widened:.3}, {widened_full:.3}"
    );
    assert!(ramps_full > 1.5 && ramps_full < 2.5, "{ramps_full}");
    assert!(level_full > 1.5 && level_full < 2.5, "{level_full}");
    assert!(ramps < 2.5 && level < 2.5, "{ramps} {level}");
    assert!((widened - 6.0).abs() < 0.1, "{widened}");
    assert_eq!(widened_full, 0.0);
    assert_eq!(slots(&path, &met, R).moves, 0);
}

/// A straight slot ramped back and forth 1.25 mm a way to 5 mm, so that
/// each way takes up to 2.5 mm where the one before turned, its lap at the
/// level, and then widened from its end, the next move stepping sideways
/// into its wall and back along it, as the held slotted job does: near the
/// end of the lap at the level the tool reads the corner the next move
/// drives into, 5 mm, as the deepest it meets, but no lap is a full-width
/// cut deeper than the layer it takes, and none is noted (CC239). Read before
/// decision 0054's amendment of 2026-11-27, the lap at the level was a
/// full-width cut 5 mm deep.
#[test]
fn a_slot_widened_from_its_end_reads_its_laps_layers() {
    let s = stock(0.1, |_| 0.0);
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-10.0, 0.0, 0.0)).unwrap();
    for to in [
        dvec3(10.0, 0.0, -1.25),
        dvec3(-10.0, 0.0, -2.5),
        dvec3(10.0, 0.0, -3.75),
        dvec3(-10.0, 0.0, -5.0),
        dvec3(10.0, 0.0, -5.0),
    ] {
        path.feed_to(to, MoveRole::Ramp, 3000.0).unwrap();
    }
    let laps = path.len();
    for to in [dvec3(10.0, 2.0, -5.0), dvec3(-10.0, 2.0, -5.0)] {
        path.feed_to(to, MoveRole::Cut, 3000.0).unwrap();
    }
    let met = read_both_ways(&s, &path);
    let full = (1..laps)
        .map(|i| f64::from(met.met(i).full_width_depth))
        .fold(0.0, f64::max);
    let level = f64::from(met.met(laps - 1).depth);
    eprintln!(
        "slot widened from its end: laps {full:.3} full width, the level lap {level:.3} deep"
    );
    assert!(full > 1.5 && full < 3.0, "{full}");
    assert!((level - 5.0).abs() < 0.1, "{level}");
    assert_eq!(slots(&path, &met, R).moves, 0);
}

/// A pass taking 3 mm that ends against a wall 40 mm tall squarely ahead
/// reads 3 mm: it stops short of the wall and never cuts it. Taking a strip
/// 1 mm wide, its arc is the strip's, not full width; taking the layer full
/// width, it is full width, 3 mm deep.
#[test]
fn a_pass_that_stops_short_of_a_wall_reads_what_it_took() {
    for pitch in [0.05, 0.132] {
        for strip in [Some(1.0), None] {
            let s = stock(pitch, |p| {
                if p.x > 10.0 {
                    WALL - 3.0
                } else if strip.is_none_or(|w| p.y > R - w) && p.x > -5.0 {
                    0.0
                } else {
                    -3.0
                }
            });
            let path = path_along(&[dvec2(-15.0, 0.0), dvec2(10.0 - R, 0.0)]);
            let (depth, arc, full) = most(&read_both_ways(&s, &path), &path);
            eprintln!(
                "stopping short of a wall, pitch {pitch}, strip {strip:?}: {depth:.3} mm deep, \
                 arc {:.1}°, full width {full:.3} mm",
                arc.to_degrees()
            );
            assert!((depth - 3.0).abs() < 1e-5, "{pitch} {strip:?}: {depth}");
            match strip {
                Some(w) => {
                    let exact = (1.0 - w / R).acos();
                    assert!((arc - exact).abs() < 0.1, "{pitch}: {arc} against {exact}");
                    assert_eq!(full, 0.0, "{pitch}");
                }
                None => assert!((full - 3.0).abs() < 1e-5, "{pitch}: {full}"),
            }
        }
    }
}

/// A path of chords a tenth of a millimetre long, along a strip 1 mm wide
/// and 3 mm deep beside a 40 mm wall, reads what one move along it reads:
/// each sample looks on past the end of its move, through as many moves as
/// it takes. Round a curve of chords, beside a wall round its outside, it
/// reads 3 mm.
#[test]
fn a_path_of_short_chords_reads_as_one_move() {
    let pitch = 0.05;
    let width = 1.0;
    let walled = stock(pitch, |p| {
        if p.y > R {
            WALL - 3.0
        } else if p.y > R - width {
            0.0
        } else {
            -3.0
        }
    });
    let one = path_along(&[dvec2(-15.0, 0.0), dvec2(15.0, 0.0)]);
    let chords: Vec<DVec2> = (0..=300)
        .map(|k| dvec2(-15.0 + 0.1 * f64::from(k), 0.0))
        .collect();
    let short = path_along(&chords);
    let (d1, a1, _) = most(&read_both_ways(&walled, &one), &one);
    let (d2, a2, f2) = most(&read_both_ways(&walled, &short), &short);
    eprintln!(
        "chords along a strip: {d2:.3} mm deep, arc {:.2}°, against {d1:.3} mm and {:.2}° in one \
         move",
        a2.to_degrees(),
        a1.to_degrees()
    );
    assert!(
        (d2 - 3.0).abs() < 1e-5 && (d1 - 3.0).abs() < 1e-5,
        "{d1} {d2}"
    );
    assert!((a2 - a1).abs() < 1e-5, "{a2} against {a1}");
    assert_eq!(f2, 0.0);
    // Round a circle of 20 mm radius in chords of 0.1 mm, a strip 1 mm wide
    // on its outside and a wall beyond the tool's reach of it.
    let (r0, centre) = (20.0, DVec2::ZERO);
    let curved = stock(pitch, |p| {
        let out = p.distance(centre) - r0;
        if out > R {
            WALL - 3.0
        } else if out > R - width {
            0.0
        } else {
            -3.0
        }
    });
    let steps = (std::f64::consts::FRAC_PI_2 * r0 / 0.1).ceil() as u32;
    let round: Vec<DVec2> = (0..=steps)
        .map(|k| {
            DVec2::from_angle(std::f64::consts::FRAC_PI_2 * f64::from(k) / f64::from(steps)) * r0
        })
        .collect();
    let path = path_along(&round);
    let (depth, arc, full) = most(&read_both_ways(&curved, &path), &path);
    eprintln!(
        "chords round a curve beside a wall: {depth:.3} mm deep, arc {:.2}°",
        arc.to_degrees()
    );
    assert!((depth - 3.0).abs() < 1e-5, "{depth}");
    assert!(arc < 0.95 * PI && full == 0.0, "{arc}");
}

/// A full slot: the whole half circle ahead in material, the chip the whole
/// chip load, full width; and the cut a little narrower than the tool is
/// not full width.
#[test]
fn a_slot_is_full_width() {
    let pitch = 0.132;
    let slot = sample(
        flat(),
        &side_cut(pitch, 3.0 * R, 4.0),
        dvec3(0.0, 0.0, -4.0),
        DVec3::X,
    )
    .unwrap();
    assert!(slot.lead > 0.999 && slot.arc >= 0.95 * PI, "{slot:?}");
    let narrower = sample(
        flat(),
        &side_cut(pitch, 1.9 * R, 4.0),
        dvec3(0.0, 0.0, -4.0),
        DVec3::X,
    )
    .unwrap();
    assert!(narrower.arc < 0.95 * PI, "{narrower:?}");
}

/// A flat cutter going straight down cuts with its end, the whole chip load;
/// going level over material only as high as its end, it cuts nothing; going
/// straight up out of a hole, nothing.
#[test]
fn a_flat_end_cuts_only_going_down() {
    let s = stock(0.1, |_| 0.0);
    let down = sample(flat(), &s, dvec3(0.0, 0.0, -2.0), -DVec3::Z).unwrap();
    assert!(
        (down.lead - 1.0).abs() < 1e-12 && down.arc == 0.0,
        "{down:?}"
    );
    assert!((down.depth - 2.0).abs() < 1e-6);
    let floor = stock(0.1, |_| -2.0);
    assert_eq!(
        sample(flat(), &floor, dvec3(0.0, 0.0, -2.0), DVec3::X),
        None
    );
    let hole = stock(0.1, |p| if p.length() < R + 0.5 { -5.0 } else { 0.0 });
    assert_eq!(sample(flat(), &hole, dvec3(0.0, 0.0, -2.0), DVec3::Z), None);
}

/// A ball going level through a layer `a` deep cuts as far out as its
/// surface is under the layer's top, `r = √(a(2R − a))`, the element there
/// leaning out by `r / R`: its chip `fz · r / R`, `fz · sin ψ` for its
/// contact reaching `ψ = acos(1 − a/R)` from straight down. Going down a
/// ramp at `α`, the element `ψ` out leans into the way it goes by
/// `sin(α + ψ)`: its chip `fz · sin(α + ψ)`, the whole chip load where
/// `α + ψ` reaches square.
#[test]
fn a_balls_chip_is_the_feed_along_its_normal() {
    let pitch = 0.05;
    for a in [0.2, 0.5, 1.0, 2.0, 4.0] {
        let s = stock(pitch, |_| 0.0);
        let tip = dvec3(0.0, 0.0, -a);
        let level = sample(ball(), &s, tip, DVec3::X).unwrap();
        let r = (a * (2.0 * R - a)).sqrt();
        // A cell further out or in moves it by its share of the radius.
        let exact = r / R;
        eprintln!(
            "ball level, depth {a}: chip {:.4} fz against {exact:.4} ({:+.2}%)",
            level.lead,
            100.0 * (level.lead - exact) / exact
        );
        assert!(
            (level.lead - exact).abs() <= pitch / R + 1.0 / 255.0,
            "{a}: {level:?}"
        );
        let psi = (1.0 - a / R).acos();
        for alpha in [5.0_f64, 20.0, 45.0, 80.0] {
            let alpha = alpha.to_radians();
            let dir = dvec3(alpha.cos(), 0.0, -alpha.sin());
            let got = sample(ball(), &s, tip, dir).unwrap();
            let exact = (alpha + psi).min(FRAC_PI_2).sin();
            eprintln!(
                "ball ramp, depth {a}, {:.0}°: chip {:.4} fz against {exact:.4} ({:+.2}%)",
                alpha.to_degrees(),
                got.lead,
                100.0 * (got.lead - exact) / exact
            );
            assert!(
                (got.lead - exact).abs() <= 2.0 * pitch / R + 1.0 / 255.0,
                "{a} {alpha}: {got:?} against {exact}"
            );
        }
    }
}

/// A move along a side cut, from rest at its feed: at the feed asked the
/// chip is `F / (rpm · flutes) · sin φ` all along it; on a machine that is
/// slow to get going it is thinner where it speeds up and slows down, and
/// that time is below the window.
#[test]
fn a_moves_chips_are_at_the_speed_reached() {
    let pitch = 0.132;
    let width = 1.778;
    let s = side_cut(pitch, width, 3.0);
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-10.0, 0.0, -3.0)).unwrap();
    path.feed_to(dvec3(10.0, 0.0, -3.0), MoveRole::Cut, 5842.0)
        .unwrap();
    let mut rec = Recorder::new(&flat(), Some(2), &s).unwrap();
    read_one(&mut rec, &s, &path);
    let met = rec.finish();
    assert!(met.met(1).engaged() && !met.met(0).engaged());
    let phi = (1.0 - width / R).acos();
    let fz = 5842.0 / (18000.0 * 2.0);
    let asked = Chips::of(&path, &met, 18000, None, (None, None)).unwrap();
    assert!(!asked.machine);
    let largest = asked.largest.unwrap();
    assert_eq!(largest.at, 1);
    assert!(
        (largest.value / (fz * phi.sin()) - 1.0).abs() < 0.03,
        "{largest:?} against {}",
        fz * phi.sin()
    );
    // At the feed asked every sample's chip is the same: one state, the
    // move's, the window's for a 3/8 in bit (0.15 to 0.20 mm).
    let m = asked.moves()[1];
    assert!((m.seconds - 20.0 / 5842.0 * 60.0).abs() < 1e-9, "{m:?}");
    assert_eq!(m.state(), Some(State::Below), "{} mm", m.largest);
    assert!(asked.share(State::Below).0 > 0.999);
    // Its time by thickness is its time in material, nearly all of it in the
    // thousandth its largest chip is in, as far as that.
    let by = asked.by_thickness();
    #[allow(clippy::cast_sign_loss)]
    let step = (largest.value / THICKNESS_STEP).floor() as usize;
    assert_eq!(by.len(), step + 1);
    assert!((by.iter().sum::<f64>() - asked.in_material()).abs() < 1e-12);
    assert!(by[step] > 0.99 * asked.in_material(), "{by:?}");
    // Slow to get going: the middle at the feed, the ends thinner.
    let slow = Motion {
        top_speed: [15240.0, 15240.0, 7620.0],
        acceleration: [500.0; 3],
        junction_deviation: 0.006,
    };
    let planned = plan(&path, &slow);
    let reached = Chips::of(&path, &met, 18000, Some(&planned), (None, None)).unwrap();
    assert!(reached.machine);
    let r = reached.moves()[1];
    assert!(r.seconds > m.seconds, "{r:?}");
    assert!((r.largest - m.largest).abs() < 1e-9 * m.largest);
    // Spun slower, the same move cuts inside the window but where it is
    // getting going and slowing.
    let inside = Chips::of(&path, &met, 13000, Some(&planned), (None, None)).unwrap();
    let (time, length) = inside.share(State::Below);
    assert!(
        time > 0.05 && time < 0.95 && length < time,
        "{time} {length}"
    );
    assert!(inside.share(State::Inside).0 > 0.05);
    let thin = inside.thinnest.unwrap();
    assert_eq!(thin.at, 1);
    assert!(thin.point.x.abs() > 9.0, "at an end: {thin:?}");
    // Without flutes or a spindle speed there are no chips.
    let mut unsaid = met.clone();
    unsaid.flutes = None;
    assert_eq!(
        Chips::of(&path, &unsaid, 18000, None, (None, None)),
        Err(Unknown::Flutes)
    );
    assert_eq!(
        Chips::of(&path, &met, 0, None, (None, None)),
        Err(Unknown::Spindle)
    );
}

/// A move along a slot deeper than half the tool is found as such; along a
/// side cut, or a slot shallower, not.
#[test]
fn deep_full_width_cuts_are_found() {
    let pitch = 0.132;
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-10.0, 0.0, -6.0)).unwrap();
    path.feed_to(dvec3(10.0, 0.0, -6.0), MoveRole::Cut, 2000.0)
        .unwrap();
    let read = |s: &Stock| {
        let mut rec = Recorder::new(&flat(), Some(2), s).unwrap();
        read_one(&mut rec, s, &path);
        rec.finish()
    };
    let limit = SLOT_DEPTH * 2.0 * R;
    let slot = slots(&path, &read(&side_cut(pitch, 3.0 * R, 6.0)), limit);
    assert_eq!(slot.moves, 1);
    assert!((slot.length - 20.0).abs() < 1e-9);
    let deepest = slot.deepest.unwrap();
    assert!((deepest.value - 6.0).abs() < 1e-6 && deepest.point.x.abs() < 1e-9);
    assert_eq!(
        slots(&path, &read(&side_cut(pitch, 1.778, 6.0)), limit).moves,
        0
    );
    assert_eq!(
        slots(
            &path,
            &read(&stock(pitch, |p| if p.y.abs() < 10.0 { -6.0 } else { 0.0 })),
            limit
        )
        .moves,
        0,
        "the tool in air at the bottom of a wider pocket"
    );
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

/// The chart's rows are its own, a bit between two rows is between them,
/// and past the ends the chart goes on along its end rows, the least never
/// under the thinnest.
#[test]
fn the_window_is_the_charts() {
    for (d, least, most) in HARDWOOD {
        let w = Window::for_bit(MaterialKind::Hardwood, None, None, d).unwrap();
        assert!(close(w.least, least) && close(w.most, most), "{w:?}");
    }
    let w = Window::for_bit(MaterialKind::Hardwood, None, None, 8.0).unwrap();
    assert!(w.least > 0.13 && w.least < 0.15 && w.most > 0.18 && w.most < 0.20);
    let small = Window::for_bit(MaterialKind::Hardwood, None, None, 1.5875).unwrap();
    assert!(
        close(small.least, 0.055) && close(small.most, 0.105),
        "{small:?}"
    );
    // The chart's first two rows meet the thinnest at no diameter at all.
    assert!(close(
        Window::for_bit(MaterialKind::Hardwood, None, None, 0.0)
            .unwrap()
            .least,
        THINNEST
    ));
    assert_eq!(
        Window::for_bit(MaterialKind::Hardwood, None, None, -1.0)
            .unwrap()
            .least,
        THINNEST
    );
    let big = Window::for_bit(MaterialKind::Hardwood, None, None, 19.05).unwrap();
    assert!(close(big.least, 0.24) && close(big.most, 0.29), "{big:?}");
}

/// Up to a diameter deep the most is the chart's; at two diameters three
/// quarters of it, at three half, and no less deeper still; and never under
/// the least, so the window never closes.
#[test]
fn deeper_cuts_want_thinner_chips() {
    let w = Window::for_bit(MaterialKind::Hardwood, None, None, 6.35).unwrap();
    assert_eq!(w.most_at(3.0), 0.18);
    assert_eq!(w.most_at(6.35), 0.18);
    assert!(close(w.most_at(12.7), 0.135));
    let wide = Window::for_bit(MaterialKind::Hardwood, None, None, 12.7).unwrap();
    assert!(close(wide.most_at(19.05), 0.23 * 0.875));
    assert!(close(wide.most_at(38.1), 0.18), "half is under the least");
    assert!(close(w.most_at(40.0), 0.13), "never under the least");
    assert_eq!(w.state(0.1, 1.0, 0.0), State::Below);
    assert_eq!(w.state(0.15, 1.0, 0.0), State::Inside);
    assert_eq!(w.state(0.15, 19.05, 0.0), State::Above);
    // Out of the window only by more than the chip is known to.
    let known = chip_known(0.15);
    assert_eq!(w.state(w.least - 0.5 * known, 1.0, known), State::Inside);
    assert_eq!(w.state(w.least - 2.0 * known, 1.0, known), State::Below);
    assert_eq!(w.state(w.most + 0.5 * known, 1.0, known), State::Inside);
    assert!(!deeper_than(3.0 + 1.0e-6, 3.0) && deeper_than(3.01, 3.0));
}

// Whether a path makes sense ([`sense`]): each measure against a made-up
// shape that provokes it and one that does not.

use super::sense::{Asked, CLIMB, Kind, Sense, Side, seconds_of};

/// What `path`, read into `s` whole, comes to, asked as `asked`.
fn sense_of(s: Stock, path: &Toolpath, asked: &Asked) -> (Engagement, Sense) {
    let met = read_along(s, path, usize::MAX / 2);
    let seconds = seconds_of(path, None);
    let sense = Sense::of(path, &met, &seconds, None, (asked, None));
    (met, sense)
}

fn asked() -> Asked {
    Asked {
        direction: None,
        safe_distance: 2.0,
        finishing: false,
        drills: false,
        spindle: SpindleDirection::Clockwise,
    }
}

/// With the spindle turning clockwise seen from above, a tooth with the
/// material on the right of the way the tool goes meets it where its chip is
/// thickest and leaves it at the wall, where its chip is nothing: climb. On
/// the left, the other way round: conventional. Worked out from the teeth: a
/// tooth at angle θ, the way the tool goes along +X, takes `fz · cos θ`
/// across its radius; stepped clockwise round, it meets a strip of material
/// on one side and leaves it, and the chip there is read where it does.
#[test]
fn climb_is_on_the_right() {
    let (r, fz, width) = (R, 0.1, R / 2.0);
    // Where a tooth meets a strip `width` wide on the side `sign` (+1 left,
    // -1 right) of the way, stepping clockwise, and where it leaves it: the
    // chip at each.
    let chips = |sign: f64| {
        let n = 3600;
        let step = std::f64::consts::TAU / f64::from(n);
        let mut inside = false;
        let (mut meets, mut leaves) = (None, None);
        for k in 0..=n {
            // Clockwise from the front: the angle falls.
            let theta = -step * f64::from(k);
            let (x, y) = (r * theta.cos(), r * theta.sin());
            // Ahead of the axis, in the strip.
            let now = x > 0.0 && sign * y >= r - width;
            if now && !inside {
                meets = Some(fz * theta.cos());
            }
            if !now && inside {
                leaves = Some(fz * (theta + step).cos());
            }
            inside = now;
        }
        (meets.unwrap(), leaves.unwrap())
    };
    let (meets, leaves) = chips(-1.0);
    assert!(
        meets > 0.5 * fz && leaves < 0.01 * fz,
        "right: {meets} then {leaves}"
    );
    let (meets, leaves) = chips(1.0);
    assert!(
        meets < 0.01 * fz && leaves > 0.5 * fz,
        "left: {meets} then {leaves}"
    );
    assert_eq!(CLIMB, Side::Right);
}

/// A strip `R / 2` wide on the side `sign` (+1 left of +X, -1 right), 3 mm
/// deep, the rest cut away.
fn strip(pitch: f64, sign: f64) -> Stock {
    stock(
        pitch,
        move |p| if sign * p.y > R / 2.0 { 0.0 } else { -3.0 },
    )
}

/// The reading says which side of the way the material is: a strip on the
/// left, on the right, and a slot, on both; and asked to climb, a pass with
/// the material on its left goes against it.
#[test]
fn the_side_the_material_is_on_is_read() {
    let pitch = 0.1;
    let path = path_along(&[dvec2(-20.0, 0.0), dvec2(20.0, 0.0)]);
    for (shape, side) in [
        (strip(pitch, 1.0), 1),
        (strip(pitch, -1.0), 0),
        (stock(pitch, |_| 0.0), 2),
    ] {
        let met = read_along(shape, &path, usize::MAX / 2);
        let sides = met.met(1).sides;
        let all: u32 = sides.iter().sum();
        assert!(all > 0, "{side}: nothing read");
        assert!(
            f64::from(sides[side]) > 0.95 * f64::from(all),
            "{side}: {sides:?}"
        );
    }
    let climb = Asked {
        direction: Some(crate::job::CutDirection::Climb),
        ..asked()
    };
    let (_, s) = sense_of(strip(pitch, 1.0), &path, &climb);
    assert_eq!((s.passes, s.against.len()), (1, 1), "{s:?}");
    let (_, s) = sense_of(strip(pitch, -1.0), &path, &climb);
    assert_eq!((s.passes, s.against.len()), (1, 0));
    assert!(s.sides[0] > 0.0 && s.sides[1] == 0.0, "{:?}", s.sides);
}

/// With its spindle turning counter-clockwise, as a left-hand cutter's
/// does, a pass climbs with the material on its left: asked to climb, one
/// with the material on its left goes the way asked and one with it on its
/// right is noted. Its sides are counted as a clockwise spindle's are,
/// climbing first.
#[test]
fn a_counter_clockwise_spindle_climbs_with_the_material_on_its_left() {
    let pitch = 0.1;
    let path = path_along(&[dvec2(-20.0, 0.0), dvec2(20.0, 0.0)]);
    let climb = Asked {
        direction: Some(crate::job::CutDirection::Climb),
        spindle: SpindleDirection::CounterClockwise,
        ..asked()
    };
    let (_, s) = sense_of(strip(pitch, 1.0), &path, &climb);
    assert_eq!((s.passes, s.held, s.against.len()), (1, 1, 0), "{s:?}");
    assert!(s.sides[0] > 0.0 && s.sides[1] == 0.0, "{:?}", s.sides);
    let (_, s) = sense_of(strip(pitch, -1.0), &path, &climb);
    assert_eq!((s.passes, s.held, s.against.len()), (1, 1, 1), "{s:?}");
    assert!(s.sides[1] > 0.0 && s.sides[0] == 0.0, "{:?}", s.sides);
}

/// A pass its strategy laid whichever way the one before left the tool, as
/// lines cut back and forth are, is not held to the way asked: it is
/// counted as a pass that cuts, but not as one held to climbing, and
/// cutting conventional it is not noted.
#[test]
fn a_pass_laid_either_way_is_not_held_to_the_way_asked() {
    let pitch = 0.1;
    let mut path = path_along(&[dvec2(-20.0, 0.0), dvec2(20.0, 0.0)]);
    path.tell(Facts {
        held_to_way: Some(false),
        ..Facts::none()
    });
    let climb = Asked {
        direction: Some(crate::job::CutDirection::Climb),
        ..asked()
    };
    let (_, s) = sense_of(strip(pitch, 1.0), &path, &climb);
    assert_eq!((s.passes, s.held, s.against.len()), (1, 0, 0), "{s:?}");
    assert!(s.sides[1] > 0.0, "{:?}", s.sides);
    // Told it is held, as not told, it is noted.
    path.tell(Facts {
        held_to_way: Some(true),
        ..Facts::none()
    });
    let (_, s) = sense_of(strip(pitch, 1.0), &path, &climb);
    assert_eq!((s.passes, s.held, s.against.len()), (1, 1, 1), "{s:?}");
}

/// A ball going along a wall `degrees` steep that rises on its left, as a
/// ring going round a hollow anticlockwise has it, finishing a skin
/// `skin` thick, measured square to the wall, below the ring before it,
/// which left the wall finished from `above` along it uphill of where the
/// ball touches. Where the ball touches the finished wall, its tip, and the
/// stock.
fn along_a_wall(degrees: f64, skin: f64, above: f64) -> (DVec3, Stock) {
    let a = degrees.to_radians();
    let wall = move |y: f64| y * a.tan();
    // The ball touches the wall at y = 0, its centre a radius out along the
    // wall's normal, which leans away from the wall, to -y.
    let centre = dvec3(0.0, -R * a.sin(), R * a.cos());
    let tip = centre - dvec3(0.0, 0.0, R);
    let finished = above * a.cos();
    let s = stock(0.05, move |p| {
        if p.y > finished {
            wall(p.y)
        } else {
            wall(p.y) + skin / a.cos()
        }
    });
    (tip, s)
}

/// The side the tool cuts on is where what it takes lies: a ball going
/// along a wall that rises on its left cuts the wall's skin where it
/// touches, a radius times the wall's sine left of its axis, and below it
/// to where it leaves the skin, the arc `acos(1 − skin/R)` further round:
/// on a wall steeper than that arc, all of it on the wall's side. So it
/// cuts on the left, though the skin still to finish is downhill, on its
/// right, and its flutes above its equator meet nothing there. On level
/// ground stepping over to the left it cuts on the left, where the cut
/// reaches across; riding a groove its own width, ahead.
#[test]
fn a_ball_cuts_on_the_side_its_end_cuts() {
    let skin = 0.5;
    for degrees in [30.0, 45.0, 60.0, 80.0] {
        let (tip, s) = along_a_wall(degrees, skin, 0.3);
        let got = sample(ball(), &s, tip, DVec3::X).unwrap();
        let (weight, left) = got.profile;
        eprintln!(
            "a ball along a wall {degrees}° steep: its end's cut {:.2} of its radius left \
             of its axis on the whole, its side's arc {:.2}",
            left / weight,
            got.arc
        );
        assert!(left / weight > 0.2, "{degrees}°: {got:?}");
        assert_eq!(got.cuts_on(), Some(1), "{degrees}°: {got:?}");
    }
    // Level, the last pass a stepover to the right, its tip 0.3 down.
    let step = 1.0;
    let half = (0.3 * (2.0 * R - 0.3)).sqrt();
    let s = stock(0.05, move |p| if p.y < half - step { -0.3 } else { 0.0 });
    let got = sample(ball(), &s, dvec3(0.0, 0.0, -0.3), DVec3::X).unwrap();
    assert_eq!(got.cuts_on(), Some(1), "{got:?}");
    // A strip its own width straight ahead, ahead alone.
    let s = stock(0.05, move |p| if p.y.abs() < half { 0.0 } else { -0.3 });
    let got = sample(ball(), &s, dvec3(0.0, 0.0, -0.3), DVec3::X).unwrap();
    assert_eq!(got.cuts_on(), Some(2), "{got:?}");
}

/// A ramp down back and forth from 2 mm over `top` to 3 mm down, along x
/// from -5 to 5, then a cut along.
fn ramp_in(top: f64) -> Toolpath {
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-5.0, 0.0, top + 5.0)).unwrap();
    path.rapid_to(dvec3(-5.0, 0.0, top + 2.0)).unwrap();
    let mut z = top + 2.0;
    let mut x = 5.0;
    while z > -3.0 + 1e-9 {
        z = (z - 1.0).max(-3.0);
        path.feed_to(dvec3(x, 0.0, z), MoveRole::Ramp, 1000.0)
            .unwrap();
        x = -x;
    }
    path.feed_to(dvec3(20.0, 0.0, -3.0), MoveRole::Cut, 2000.0)
        .unwrap();
    path
}

/// An entry into solid material takes more than the tool's own body sunk
/// as deep; one down onto a thin post left standing in a hole takes less,
/// and is found. How far each is fed down before it meets material is read
/// against where it starts.
#[test]
fn an_entry_into_less_than_the_tool_is_found() {
    let pitch = 0.1;
    let path = ramp_in(0.0);
    let (met, s) = sense_of(stock(pitch, |_| 0.0), &path, &asked());
    assert_eq!(s.entries.len(), 1, "{:?}", s.entries);
    let e = s.entries[0];
    assert!(!e.helix);
    assert!((e.depth - 3.0).abs() < 0.05, "{e:?}");
    let own = PI * R * R * 3.0;
    assert!((e.own - own).abs() < 0.01 * own, "{} against {own}", e.own);
    assert!(e.removed > e.own, "{e:?}");
    assert_eq!(s.starved().count(), 0);
    // Fed down 2 mm through air before it meets the material.
    assert!((e.above - 2.0).abs() < 0.1, "{e:?}");
    assert!(met.own_volume(0.0) == 0.0);
    // A post a millimetre across standing in a hole 3 mm deep.
    let post = stock(pitch, |p| {
        if (p - dvec2(-5.0, 0.0)).length() < 0.5 {
            0.0
        } else {
            -3.0
        }
    });
    let (_, s) = sense_of(post, &path, &asked());
    let e = s.entries[0];
    assert!(e.removed < 0.1 * e.own, "{e:?}");
    assert_eq!(s.starved().count(), 1);
}

/// A lift from a cut, up, across and straight down to the next. Across a
/// channel already cut, the plunge goes down through air to the cut at the
/// channel's floor, and the lift with it: going straight across at the
/// floor would have cut nothing. Into solid material, the plunge meets it at
/// its top, and the lift comes down there, the plunge cutting from there on:
/// asked at the higher of where it left and the top, going straight across
/// over the top cuts nothing either, and it went further above that than
/// the safe distance. Read a move at a time, it comes down at the same
/// place, as the reading knows where each move meets material.
#[test]
fn a_lift_that_could_have_stayed_down_is_found() {
    let pitch = 0.1;
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-25.0, 0.0, -3.0)).unwrap();
    path.feed_to(dvec3(-15.0, 0.0, -3.0), MoveRole::Cut, 2000.0)
        .unwrap();
    path.feed_to(dvec3(-15.0, 0.0, 5.0), MoveRole::Retract, 2000.0)
        .unwrap();
    path.rapid_to(dvec3(15.0, 0.0, 5.0)).unwrap();
    path.feed_to(dvec3(15.0, 0.0, -3.0), MoveRole::Plunge, 400.0)
        .unwrap();
    path.feed_to(dvec3(25.0, 0.0, -3.0), MoveRole::Cut, 2000.0)
        .unwrap();
    let solid = stock(pitch, |_| 0.0);
    let channel = stock(pitch, |p| {
        if p.y.abs() < 8.0 && p.x.abs() < 21.0 {
            -3.0
        } else {
            0.0
        }
    });
    // The plunge's samples are half a cell apart, 160 of them down its 8 mm:
    // the first in the solid is the 101st, its tip 0.025 mm under the top,
    // and the lift comes down at the one before, 0.025 mm over it.
    let top = (100.0 - 0.5) / 160.0;
    for (shape, to, along, line) in [(solid, 4, top, 5.0 - 8.0 * top), (channel, 5, 0.0, -3.0)] {
        for chunk in [usize::MAX / 2, 1] {
            let met = read_along(shape.clone(), &path, chunk);
            let lifts = met.lifts();
            assert_eq!(lifts.len(), 1, "{lifts:?}");
            let l = lifts[0];
            assert_eq!((l.from, l.to), (1, to), "{l:?}");
            assert!((l.along - along).abs() < 1e-9, "{l:?}");
            assert!(l.clear, "{l:?}");
            assert!((l.rise - (5.0 - line)).abs() < 1e-9, "{l:?}");
            assert!(l.needless(2.0));
            // Asked to clear by more than it rose, it went no higher than
            // it had to.
            assert!(!l.needless(10.0));
        }
    }
    // Between cuts at their height, with the material between standing to
    // the top, going across at the higher end would cut it: needed.
    let mut low = Toolpath::new();
    low.rapid_to(dvec3(-25.0, 0.0, -3.0)).unwrap();
    low.feed_to(dvec3(-15.0, 0.0, -3.0), MoveRole::Cut, 2000.0)
        .unwrap();
    low.feed_to(dvec3(-15.0, 0.0, 5.0), MoveRole::Retract, 2000.0)
        .unwrap();
    low.rapid_to(dvec3(15.0, 0.0, 5.0)).unwrap();
    low.rapid_to(dvec3(15.0, 0.0, -3.0)).unwrap();
    low.feed_to(dvec3(25.0, 0.0, -3.0), MoveRole::Cut, 2000.0)
        .unwrap();
    let wells = stock(pitch, |p| {
        if p.x.abs() > 10.0 && p.y.abs() < 8.0 {
            -3.0
        } else {
            0.0
        }
    });
    let met = read_along(wells, &low, usize::MAX / 2);
    assert!(!met.lifts()[0].clear, "{:?}", met.lifts());
}

/// A lift down onto a ramp that cuts: it comes down where the ramp meets the
/// material, not where the ramp ends, and what it takes is the moves up,
/// across and down through air to there, at most what staying down could
/// have saved, none of the ramp's cutting after.
#[test]
fn a_lift_onto_a_ramp_that_cuts_ends_where_the_ramp_meets_material() {
    let pitch = 0.1;
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-20.0, 0.0, -3.0)).unwrap();
    path.feed_to(dvec3(-15.0, 0.0, -3.0), MoveRole::Cut, 2000.0)
        .unwrap();
    path.feed_to(dvec3(-15.0, 0.0, 5.0), MoveRole::Retract, 2000.0)
        .unwrap();
    path.rapid_to(dvec3(10.0, 0.0, 5.0)).unwrap();
    path.rapid_to(dvec3(10.0, 0.0, 2.0)).unwrap();
    path.feed_to(dvec3(10.0, 0.0, 0.5), MoveRole::Plunge, 400.0)
        .unwrap();
    // Down 1.5 mm over 15: it meets the top a third of the way along.
    path.feed_to(dvec3(25.0, 0.0, -1.0), MoveRole::Ramp, 600.0)
        .unwrap();
    path.feed_to(dvec3(28.0, 0.0, -1.0), MoveRole::Cut, 2000.0)
        .unwrap();
    // Cut away on the left, where it leaves; solid where it comes down.
    let s = stock(pitch, |p| {
        if p.x < 0.0 && p.y.abs() < 8.0 {
            -3.0
        } else {
            0.0
        }
    });
    let (met, sense) = sense_of(s, &path, &asked());
    let lifts = met.lifts();
    assert_eq!(lifts.len(), 1, "{lifts:?}");
    let l = lifts[0];
    assert_eq!((l.from, l.to), (1, 6), "{l:?}");
    // At the ramp's sample before the first in material, a sample's step
    // along it before a third of the way, where its tip is under the top.
    let step = pitch * 0.5 / (15.0_f64.powi(2) + 1.5_f64.powi(2)).sqrt();
    assert!(
        l.along < 1.0 / 3.0 && l.along > 1.0 / 3.0 - 2.0 * step,
        "{l:?}"
    );
    let land = path.moves()[6].point_at(path.moves()[5].to, l.along);
    // Asked at the higher of where it left, 3 mm down, and where it comes
    // back to the material, the top: straight across over the top cuts
    // nothing, and it rose 5 mm over it.
    assert!(l.clear);
    assert!((l.rise - (5.0 - land.z)).abs() < 1e-9, "{l:?}");
    let seconds = seconds_of(&path, None);
    let lifted: f64 = seconds[2..6].iter().sum::<f64>() + l.along * seconds[6];
    assert_eq!(sense.needless().count(), 1);
    assert!(
        (sense.needless_seconds - lifted).abs() < 1e-9,
        "{} against {lifted}: the ramp's {} s and the cut's {} s are not in it",
        sense.needless_seconds,
        seconds[6],
        seconds[7]
    );
}

/// Turning back in material: a cut along, then one back beside it, is
/// counted; one going on is not.
#[test]
fn turning_back_in_material_is_counted() {
    let pitch = 0.1;
    let back = path_along(&[dvec2(-10.0, 0.0), dvec2(0.0, 0.0), dvec2(-10.0, 4.0)]);
    let on = path_along(&[dvec2(-10.0, 0.0), dvec2(0.0, 0.0), dvec2(10.0, 4.0)]);
    let (_, s) = sense_of(stock(pitch, |_| 0.0), &back, &asked());
    assert_eq!(s.turned(), 1);
    assert_eq!(s.turns[Kind::Cut.index()], 1);
    let (i, angle) = s.sharpest.unwrap();
    assert_eq!(i, 2);
    let want = 180.0 - (4.0f64 / 10.0).atan().to_degrees();
    assert!((angle - want).abs() < 0.01, "{angle} against {want}");
    let (_, s) = sense_of(stock(pitch, |_| 0.0), &on, &asked());
    assert_eq!(s.turned(), 0);
}

/// A finish cutting deeper than its bit, and one that does not; and the
/// share of the time in material fed at the entry feeds, and in air.
#[test]
fn a_finish_asked_to_rough_and_the_entry_feeds() {
    let pitch = 0.1;
    let finishing = Asked {
        finishing: true,
        ..asked()
    };
    let deep = |z: f64| {
        let mut path = Toolpath::new();
        path.rapid_to(dvec3(-20.0, 0.0, z)).unwrap();
        path.feed_to(dvec3(20.0, 0.0, z), MoveRole::Cut, 2000.0)
            .unwrap();
        path
    };
    let (_, s) = sense_of(stock(pitch, |_| 0.0), &deep(-12.0), &finishing);
    assert!((s.deeper_than_bit.length - 40.0).abs() < 1e-9, "{s:?}");
    assert!((s.deeper_than_half.length - 40.0).abs() < 1e-9);
    let (_, s) = sense_of(stock(pitch, |_| 0.0), &deep(-3.0), &finishing);
    assert_eq!(s.deeper_than_bit.length, 0.0);
    assert_eq!(s.deeper_than_half.length, 0.0);
    // Roughing, it is not asked.
    let (_, s) = sense_of(stock(pitch, |_| 0.0), &deep(-12.0), &asked());
    assert_eq!(s.deeper_than_bit.length, 0.0);

    // The ramp in solid material, then 15 mm of cut: most of the time in
    // material at the ramp feed, as the ramp is long and slow.
    let path = ramp_in(0.0);
    let (_, s) = sense_of(stock(pitch, |_| 0.0), &path, &asked());
    assert!(s.entry_feed > 0.5 * s.in_material, "{s:?}");
    assert!(s.longest_entry_feed.is_some());
    // Fed through air: the ramp's first 2 mm down, before the material.
    let ramp_air = s.air[Kind::Ramp.index()];
    assert!(ramp_air.0 > 0.0 && ramp_air.1 > 0.0, "{ramp_air:?}");
    assert_eq!(s.air[Kind::Cut.index()].0, 0.0);
}

/// Each kind of material has its maker's chart, and soft plastic none; a
/// stock that does not say is held to hardwood's, and the chips say it was
/// assumed.
#[test]
fn each_kind_has_its_chart() {
    let rows = [
        (
            MaterialKind::Softwood,
            [0.15, 0.18, 0.20, 0.23],
            [0.20, 0.23, 0.25, 0.28],
        ),
        (
            MaterialKind::Hardwood,
            [0.08, 0.13, 0.15, 0.18],
            [0.13, 0.18, 0.20, 0.23],
        ),
        (
            MaterialKind::Plywood,
            [0.08, 0.13, 0.15, 0.18],
            [0.13, 0.18, 0.20, 0.23],
        ),
        (
            MaterialKind::Mdf,
            [0.13, 0.15, 0.18, 0.20],
            [0.18, 0.20, 0.23, 0.25],
        ),
        (
            MaterialKind::HardPlastic,
            [0.05, 0.10, 0.10, 0.15],
            [0.10, 0.15, 0.15, 0.20],
        ),
    ];
    for (kind, least, most) in rows {
        for (k, d) in [3.175, 6.35, 9.525, 12.7].into_iter().enumerate() {
            let w = Window::for_bit(kind, None, None, d).unwrap();
            assert!(close(w.least, least[k]) && close(w.most, most[k]), "{w:?}");
            assert_eq!(w.kind, kind);
        }
    }
    assert_eq!(
        Window::for_bit(MaterialKind::SoftPlastic, None, None, 6.35),
        None
    );

    // A wood's, a board's and a plastic's charts are for carbide bits and
    // read neither a grade nor the tool's material: an HSS bit, or a grade
    // that is not theirs, changes nothing.
    for kind in MaterialKind::ALL.into_iter().filter(|k| !k.is_metal()) {
        for d in [1.5875, 6.35, 19.05] {
            let plain = Window::for_bit(kind, None, None, d);
            for tool in [Some(ToolMaterial::Carbide), Some(ToolMaterial::Hss)] {
                assert_eq!(Window::for_bit(kind, Some(Grade::Mild), tool, d), plain);
            }
        }
    }

    let (path, met, _) = along_a_side_cut(5842.0);
    let unsaid = Chips::of(&path, &met, 18000, None, (None, None)).unwrap();
    assert!(unsaid.assumed && unsaid.window.kind == MaterialKind::Hardwood);
    assert!(!unsaid.grade_assumed && !unsaid.tool_assumed);
    let of = |kind| Some(Material::of(kind));
    let soft = Chips::of(&path, &met, 18000, None, (of(MaterialKind::Softwood), None)).unwrap();
    assert!(!soft.assumed && soft.window.kind == MaterialKind::Softwood);
    assert!(soft.window.least > unsaid.window.least);
    assert_eq!(
        Chips::of(
            &path,
            &met,
            18000,
            None,
            (of(MaterialKind::SoftPlastic), None)
        ),
        Err(Unknown::Window(MaterialKind::SoftPlastic))
    );
}

/// Each metal's drill figures are those decision 0083's stage 7 gives: the
/// least and most surface speed, and the least feed a revolution at 3, 6,
/// 10 and 12 mm, read from the sources straight between their rows.
#[test]
fn the_drill_table_is_the_decisions() {
    use super::metal::Metal;
    use crate::job::ToolMaterial::{Carbide, Hss};
    let g = |grade| (MaterialKind::Steel, Some(grade));
    let aluminium = (MaterialKind::Aluminium, None);
    let brass = (MaterialKind::Brass, None);
    // (metal, tool, speeds, least at 3, 6, 10, 12 mm)
    let rows = [
        (
            g(Grade::Mild),
            Hss,
            (15.2, 44.0),
            [0.06, 0.11399, 0.16, 0.17333],
        ),
        (
            g(Grade::Mild),
            Carbide,
            (80.0, 120.0),
            [0.06, 0.11667, 0.175, 0.2],
        ),
        (
            g(Grade::AlloyAnnealed),
            Hss,
            (12.2, 35.0),
            [0.058, 0.10636, 0.145, 0.163],
        ),
        (
            g(Grade::AlloyAnnealed),
            Carbide,
            (70.0, 110.0),
            [0.06, 0.11667, 0.175, 0.2],
        ),
        (
            g(Grade::AlloyPreHardened),
            Hss,
            (9.1, 30.0),
            [0.02, 0.04, 0.08, 0.10667],
        ),
        (
            g(Grade::AlloyPreHardened),
            Carbide,
            (45.7, 100.0),
            [0.04, 0.11667, 0.15, 0.17],
        ),
        (
            g(Grade::ToolAnnealed),
            Hss,
            (9.1, 20.0),
            [0.053, 0.0924, 0.127, 0.145],
        ),
        (
            g(Grade::ToolAnnealed),
            Carbide,
            (60.0, 80.0),
            [0.04, 0.11667, 0.15, 0.17],
        ),
        (aluminium, Hss, (25.3, 93.0), [0.051, 0.10667, 0.145, 0.168]),
        (
            aluminium,
            Carbide,
            (70.0, 300.0),
            [0.06667, 0.11286, 0.16444, 0.18222],
        ),
        (brass, Hss, (24.4, 80.0), [0.051, 0.10667, 0.145, 0.168]),
        (
            brass,
            Carbide,
            (70.0, 300.0),
            [0.03667, 0.08667, 0.15, 0.18],
        ),
    ];
    for ((kind, grade), tool, speed, least) in rows {
        let drill = Metal::of(kind, grade).unwrap().drill(tool);
        let what = format!("{kind:?} {grade:?} {tool:?}");
        assert_eq!(drill.speed, speed, "{what}");
        for (d, want) in [3.0, 6.0, 10.0, 12.0].into_iter().zip(least) {
            let got = drill.least(d).unwrap();
            assert!((got - want).abs() < 1e-5, "{what} at {d} mm: {got}");
        }
    }
}

/// Each metal's figures are those decision 0083 gives: its surface speeds,
/// its sources' chip charts row by row, its cutting force, its steepest ramp
/// and its coolant.
#[test]
fn the_metal_table_is_the_decisions() {
    use super::metal::{Metal, Row, Wants};
    let metal = |kind, grade| Metal::of(kind, grade).unwrap();
    let steel = |grade| metal(MaterialKind::Steel, Some(grade));
    // (grade, carbide's speeds, HSS's, kc1, mc)
    let steels = [
        (Grade::Mild, (30.0, 168.0), (30.0, 37.0), 1600.0, 0.23),
        (
            Grade::AlloyAnnealed,
            (15.0, 168.0),
            (27.0, 32.0),
            1775.0,
            0.24,
        ),
        (
            Grade::AlloyPreHardened,
            (15.0, 117.0),
            (14.0, 15.0),
            1800.0,
            0.24,
        ),
        (
            Grade::ToolAnnealed,
            (15.0, 76.0),
            (27.0, 32.0),
            2450.0,
            0.23,
        ),
    ];
    for (grade, carbide, hss, kc1, mc) in steels {
        let m = steel(grade);
        assert_eq!(
            (m.carbide.speed, m.hss.speed, m.kc1, m.mc, m.ramp),
            (Some(carbide), Some(hss), kc1, mc, 3.0),
            "{grade:?}"
        );
        assert_eq!(
            (m.carbide.coolant, m.hss.coolant),
            (Some(Wants::DryOrAir), None)
        );
    }
    // A steel that does not say is mild.
    assert_eq!(
        Metal::of(MaterialKind::Steel, None),
        Some(steel(Grade::Mild))
    );
    let aluminium = metal(MaterialKind::Aluminium, None);
    assert_eq!(
        (
            aluminium.carbide.speed,
            aluminium.hss.speed,
            aluminium.kc1,
            aluminium.mc,
            aluminium.ramp
        ),
        (Some((101.0, 701.0)), Some((76.0, 111.0)), 800.0, 0.25, 10.0)
    );
    assert_eq!(
        (aluminium.carbide.coolant, aluminium.hss.coolant),
        (Some(Wants::MistOrFlood), Some(Wants::Flood))
    );
    let brass = metal(MaterialKind::Brass, None);
    assert_eq!(
        (
            brass.carbide.speed,
            brass.hss.speed,
            brass.kc1,
            brass.mc,
            brass.ramp
        ),
        (Some((91.0, 457.0)), Some((45.0, 80.0)), 740.0, 0.26, 10.0)
    );
    assert_eq!(
        (brass.carbide.coolant, brass.hss.coolant),
        (Some(Wants::Any), Some(Wants::Any))
    );
    assert_eq!(Metal::of(MaterialKind::Hardwood, None), None);
    assert_eq!(Metal::of(MaterialKind::Aluminium, Some(Grade::Mild)), None);

    // The sources' rows, as the decision lists them: (diameter, chip load,
    // width cut where it is under half the diameter).
    type Rows = Vec<(f64, f64, Option<f64>)>;
    let rows_of = |sources: &[&[Row]]| -> Vec<Rows> {
        sources
            .iter()
            .map(|rows| rows.iter().map(|r| (r.diameter, r.fz, r.width)).collect())
            .collect()
    };
    let inch = [3.175, 6.35, 9.525, 12.7];
    let mm = [3.0, 6.0, 10.0, 12.0];
    let at = |ds: &[f64], fz: &[f64]| -> Rows {
        ds.iter().zip(fz).map(|(&d, &f)| (d, f, None)).collect()
    };
    let tenth = |ds: &[f64], fz: &[f64]| -> Rows {
        ds.iter()
            .zip(fz)
            .map(|(&d, &f)| (d, f, Some(d / 10.0)))
            .collect()
    };
    let guide = [3.175, 6.35, 12.7];
    let tough = at(&inch, &[0.013, 0.025, 0.025, 0.025]);
    let builder = at(&mm, &[0.005, 0.015, 0.038, 0.048]);
    let cobalt_annealed = tenth(&mm[1..], &[0.023, 0.043, 0.056]);
    let expected: [(Grade, Vec<Rows>, Vec<Rows>); 4] = [
        (
            Grade::Mild,
            vec![
                at(&inch, &[0.013, 0.038, 0.051, 0.076]),
                builder.clone(),
                at(&guide, &[0.025, 0.051, 0.076]),
            ],
            vec![
                tenth(&mm[1..], &[0.025, 0.046, 0.064]),
                at(&guide, &[0.013, 0.025, 0.051]),
            ],
        ),
        (
            Grade::AlloyAnnealed,
            vec![tough.clone(), builder.clone()],
            vec![cobalt_annealed.clone()],
        ),
        (
            Grade::AlloyPreHardened,
            vec![tough.clone(), builder],
            vec![tenth(&mm[1..], &[0.015, 0.043, 0.048])],
        ),
        (
            Grade::ToolAnnealed,
            vec![tough, at(&mm, &[0.0025, 0.010, 0.028, 0.033])],
            vec![cobalt_annealed],
        ),
    ];
    for (grade, carbide, hss) in expected {
        let m = steel(grade);
        assert_eq!(rows_of(m.carbide.sources), carbide, "{grade:?}");
        assert_eq!(rows_of(m.hss.sources), hss, "{grade:?}");
    }
    assert_eq!(
        rows_of(aluminium.carbide.sources),
        [
            at(&mm, &[0.036, 0.061, 0.107, 0.132]),
            at(&mm, &[0.025, 0.076, 0.114, 0.152]),
            at(&inch, &[0.025, 0.051, 0.076, 0.102]),
            at(&inch, &[0.038, 0.076, 0.127, 0.152]),
            at(&guide, &[0.025, 0.051, 0.102]),
        ]
    );
    assert_eq!(
        rows_of(aluminium.hss.sources),
        [
            tenth(&inch[1..], &[0.020, 0.048, 0.056]),
            at(&guide, &[0.025, 0.038, 0.051]),
        ]
    );
    let brass_guide = at(&guide, &[0.025, 0.051, 0.076]);
    assert_eq!(
        rows_of(brass.carbide.sources),
        [
            at(&mm, &[0.020, 0.051, 0.102, 0.127]),
            at(&inch, &[0.025, 0.051, 0.064, 0.076]),
            at(&inch, &[0.025, 0.051, 0.066, 0.071]),
            brass_guide.clone(),
        ]
    );
    assert_eq!(rows_of(brass.hss.sources), [brass_guide]);
}

/// A metal's window expected at the charts' diameters: its kind, grade and
/// tool's material, and the least and most at 1/8, 1/4, 3/8 and 1/2 in.
type Expected = (
    MaterialKind,
    Option<Grade>,
    Option<ToolMaterial>,
    [f64; 4],
    [f64; 4],
);

/// A metal's window at the diameters its sources give: from the thinnest
/// chip any of them gives there, no thinner than an edge cuts, to the
/// thickest any gives, each thinned where its source cuts narrower than half
/// the diameter, and from the thinnest an edge cuts where one source alone
/// gives it; a steel that does not say is mild, a tool that does not say
/// carbide.
#[test]
fn metal_windows_at_the_charts_diameters() {
    use super::metal::THINNEST as EDGE;
    let near = |a: f64, b: f64| (a - b).abs() < 5e-6;
    let (steel, aluminium, brass) = (
        MaterialKind::Steel,
        MaterialKind::Aluminium,
        MaterialKind::Brass,
    );
    let (carbide, hss) = (Some(ToolMaterial::Carbide), Some(ToolMaterial::Hss));
    let one_source = [EDGE; 4];
    // (kind, grade, tool, least and most at 1/8, 1/4, 3/8 and 1/2 in)
    let windows: [Expected; 11] = [
        (
            steel,
            Some(Grade::Mild),
            carbide,
            [EDGE, 0.017_012, 0.035_269, 0.0515],
            [0.025, 0.051, 0.0635, 0.076],
        ),
        (
            steel,
            Some(Grade::Mild),
            hss,
            [EDGE, 0.016_102, 0.026_104, 0.042_18],
            [0.013, 0.025, 0.038, 0.051],
        ),
        (
            steel,
            Some(Grade::AlloyAnnealed),
            carbide,
            [EDGE, 0.017_012, 0.025, 0.025],
            [0.013, 0.025, 0.035_269, 0.0515],
        ),
        (
            steel,
            Some(Grade::AlloyAnnealed),
            hss,
            one_source,
            [EDGE, 0.014_85, 0.024_375, 0.036_33],
        ),
        (
            steel,
            Some(Grade::AlloyPreHardened),
            carbide,
            [EDGE, 0.017_012, 0.025, 0.025],
            [0.013, 0.025, 0.035_269, 0.0515],
        ),
        (
            steel,
            Some(Grade::AlloyPreHardened),
            hss,
            one_source,
            [EDGE, 0.010_47, 0.023_805, 0.029_85],
        ),
        (
            steel,
            Some(Grade::ToolAnnealed),
            carbide,
            [EDGE, 0.011_575, 0.025, 0.025],
            [0.013, 0.025, 0.025_863, 0.034_75],
        ),
        (
            steel,
            Some(Grade::ToolAnnealed),
            hss,
            one_source,
            [EDGE, 0.014_85, 0.024_375, 0.036_33],
        ),
        (
            aluminium,
            None,
            carbide,
            [0.025, 0.051, 0.076, 0.102],
            [0.038, 0.079_325, 0.127, 0.1653],
        ),
        (
            aluminium,
            None,
            hss,
            [EDGE, 0.012, 0.0288, 0.0336],
            [0.025, 0.038, 0.0445, 0.051],
        ),
        (
            brass,
            None,
            carbide,
            [0.021_808, 0.051, 0.0635, 0.071],
            [0.025, 0.055_462, 0.095_944, 0.135_75],
        ),
    ];
    for (kind, grade, tool, least, most) in windows {
        for (k, d) in [3.175, 6.35, 9.525, 12.7].into_iter().enumerate() {
            let w = Window::for_bit(kind, grade, tool, d).unwrap();
            assert!(
                near(w.least, least[k]) && near(w.most, most[k]),
                "{kind:?} {grade:?} {tool:?} {d}: {w:?}"
            );
            assert_eq!((w.kind, w.grade, w.tool), (kind, grade, tool));
        }
    }
    // Brass with HSS rests on one source.
    let brass_hss = Window::for_bit(brass, None, hss, 6.35).unwrap();
    assert!(
        near(brass_hss.least, EDGE) && near(brass_hss.most, 0.051),
        "{brass_hss:?}"
    );
    // Taken where not said: a steel as mild, a tool as carbide.
    let unsaid = Window::for_bit(steel, None, None, 6.35).unwrap();
    assert_eq!(
        unsaid,
        Window::for_bit(steel, Some(Grade::Mild), carbide, 6.35).unwrap()
    );
    assert_eq!(unsaid.material(), "mild steel");
    assert_eq!(
        Window::for_bit(aluminium, None, None, 6.35)
            .unwrap()
            .material(),
        "aluminium"
    );
    // A grade not of its kind is not read.
    assert_eq!(
        Window::for_bit(aluminium, Some(Grade::ToolAnnealed), None, 6.35),
        Window::for_bit(aluminium, None, None, 6.35)
    );
    // Past the sources' smallest rows the least holds at what an edge cuts,
    // and the most never under it.
    let tiny = Window::for_bit(steel, None, None, 1.0).unwrap();
    assert!(
        near(tiny.least, EDGE) && tiny.most >= tiny.least,
        "{tiny:?}"
    );
}

/// A steel's most holds to one and a half diameters deep, is half at three,
/// straight between, never under the least, as wood's; aluminium's from one;
/// a full-width cut may go one diameter deep in steel and brass, half of one
/// in aluminium, as in wood.
#[test]
fn a_metals_deeper_cut_and_slot() {
    let w = Window::for_bit(MaterialKind::Steel, None, None, 12.7).unwrap();
    assert!(close(w.most_at(12.7 * 1.5), 0.076));
    assert!(close(w.most_at(12.7 * 2.25), 0.076 * 0.75));
    assert!(close(w.most_at(12.7 * 3.0), w.least) && w.least > 0.038);
    let h = Window::for_bit(MaterialKind::Brass, None, Some(ToolMaterial::Hss), 6.35).unwrap();
    assert!(close(h.most_at(6.35 * 3.0), h.most * 0.5), "{h:?}");
    assert!(close(h.most_at(6.35 * 9.0), h.most * 0.5));
    let a = Window::for_bit(MaterialKind::Aluminium, None, None, 12.7).unwrap();
    assert!(close(a.most_at(12.7), a.most));
    assert!(close(a.most_at(12.7 * 2.0), a.most * 0.75));
    assert_eq!(super::slot_depth(MaterialKind::Steel), 1.0);
    assert_eq!(super::slot_depth(MaterialKind::Brass), 1.0);
    assert_eq!(super::slot_depth(MaterialKind::Aluminium), 0.5);
    assert_eq!(super::slot_depth(MaterialKind::Hardwood), SLOT_DEPTH);
    assert_eq!(SLOT_DEPTH, 0.5);
}

/// A steel stock's chips are held to its grade's window for its tool, a
/// grade and a tool not said taken as mild and carbide and said so.
#[test]
fn a_metal_stocks_chips_are_held_to_its_window() {
    let (path, met, _) = along_a_side_cut(1000.0);
    let steel = Some(Material::of(MaterialKind::Steel));
    let unsaid = Chips::of(&path, &met, 8000, None, (steel, None)).unwrap();
    assert_eq!(
        (unsaid.window.kind, unsaid.window.grade, unsaid.window.tool),
        (
            MaterialKind::Steel,
            Some(Grade::Mild),
            Some(ToolMaterial::Carbide)
        )
    );
    assert!(!unsaid.assumed && unsaid.grade_assumed && unsaid.tool_assumed);
    assert_eq!(
        unsaid.window,
        Window::for_bit(MaterialKind::Steel, Some(Grade::Mild), None, met.diameter).unwrap()
    );
    let said = Material {
        grade: Some(Grade::ToolAnnealed),
        ..Material::of(MaterialKind::Steel)
    };
    let hss = Chips::of(
        &path,
        &met,
        8000,
        None,
        (Some(said), Some(ToolMaterial::Hss)),
    )
    .unwrap();
    assert!(!hss.grade_assumed && !hss.tool_assumed);
    assert_eq!(hss.window.material(), "annealed tool steel");
    assert!(hss.window.most < unsaid.window.most);
    // 1000 mm/min at 8000 rev/min on two flutes is 0.0625 mm a tooth, and on
    // this 3/8 in tool's side 1.778 mm wide 0.049 mm, by chip thinning:
    // inside mild steel's 0.035 to 0.064 mm, where hardwood's would have it
    // far under.
    let largest = unsaid.largest.unwrap().value;
    assert!(
        (largest - 0.0625 * side_lead((1.0 - 2.0 * 1.778 / (2.0 * R)).acos())).abs() < 0.003,
        "{largest}"
    );
    assert!(
        unsaid.seconds.share(State::Inside) > 0.9,
        "{:?}",
        unsaid.seconds
    );
    let wood = Chips::of(&path, &met, 8000, None, (None, None)).unwrap();
    assert!(wood.seconds.share(State::Below) > 0.9, "{:?}", wood.seconds);
}

/// A flat cutter's path from X−10 to X10 at Z−3, at `feed`, along a side cut
/// 1.778 mm wide on its left, what it met there, and the material it left.
fn along_a_side_cut(feed: f64) -> (Toolpath, Engagement, Stock) {
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-10.0, 0.0, -3.0)).unwrap();
    path.feed_to(dvec3(10.0, 0.0, -3.0), MoveRole::Cut, feed)
        .unwrap();
    let (met, left) = swept(side_cut(0.132, 1.778, 3.0), &path, 1);
    (path, met, left)
}

/// A side cut leaves a wall on the side its material is: on the left going
/// one way along it, on the right going back; a slot leaves both, and a
/// plunge, cutting with its end, none.
#[test]
fn the_side_says_which_side_leaves_a_wall() {
    let s = side_cut(0.05, 1.778, 3.0);
    let tip = dvec3(0.0, 0.0, -3.0);
    let ahead = sample(flat(), &s, tip, DVec3::X).unwrap().walls;
    assert_eq!(
        ahead,
        Walls {
            left: true,
            right: false
        }
    );
    let back = sample(flat(), &s, tip, -DVec3::X).unwrap().walls;
    assert_eq!(
        back,
        Walls {
            left: false,
            right: true
        }
    );
    let slot = stock(0.05, |p| {
        if p.x > 0.0 || p.y.abs() > R {
            0.0
        } else {
            -3.0
        }
    });
    let both = sample(flat(), &slot, tip, DVec3::X).unwrap().walls;
    assert_eq!(
        both,
        Walls {
            left: true,
            right: true
        }
    );
    let level = stock(0.05, |_| 0.0);
    let down = sample(flat(), &level, tip, -DVec3::Z).unwrap().walls;
    assert_eq!(down, Walls::default());
}

/// The rule CC240 was first written with (decision 0061), kept as the
/// reference the measure is held to on upright walls: how far, in degrees, a
/// wall along `line` is turned from the grain the way that cuts against it
/// with a spindle turning `spindle`, nothing where it is cut with it.
fn wall_turned_against(grain: DVec2, line: DVec2, spindle: SpindleDirection) -> f64 {
    // From the grain to the line, anticlockwise, in (−90°, 90°].
    let mut turned = grain.perp_dot(line).atan2(grain.dot(line)).to_degrees();
    if turned > 90.0 {
        turned -= 180.0;
    } else if turned <= -90.0 {
        turned += 180.0;
    }
    let clockwise = match spindle {
        SpindleDirection::Clockwise => -turned,
        SpindleDirection::CounterClockwise => turned,
    };
    clockwise.max(0.0)
}

/// The other way round.
fn other(spindle: SpindleDirection) -> SpindleDirection {
    match spindle {
        SpindleDirection::Clockwise => SpindleDirection::CounterClockwise,
        SpindleDirection::CounterClockwise => SpindleDirection::Clockwise,
    }
}

/// `(g · s)(g · n)`, the sign the measure reads, at a surface whose normal is
/// `n`.
fn signed(grain: DVec2, n: DVec3, spindle: SpindleDirection) -> f64 {
    edge_way(n, spindle).map_or(0.0, |s| grain.dot(s) * grain.dot(n.truncate()))
}

/// The measure agrees with the rule CC240 was first written with on every
/// upright wall: for every wall's line, a twentieth of a degree apart all
/// the way round, both sides of it, grains along X, along Y, at 30° and
/// against X, and both spindle turns, the sign it reads is the old rule's,
/// against where the old rule turns the wall clockwise-for-the-spindle and
/// with where it turns it the other way; and a wall it calls against is one
/// the old rule notes, 20° to 80°, and with one the old rule notes for the
/// other spindle. Only within a millionth of a degree of a bound, where the
/// two work the angle out by different sums, is either let differ.
#[test]
fn the_measure_agrees_with_the_wall_rule_everywhere() {
    let grains = [
        DVec2::X,
        DVec2::Y,
        DVec2::from_angle(30.0_f64.to_radians()),
        -DVec2::X,
    ];
    let noted = |d: f64| (AGAINST.0..=AGAINST.1).contains(&d);
    let near_a_bound = |d: f64| (d - AGAINST.0).abs() < 1e-6 || (d - AGAINST.1).abs() < 1e-6;
    let mut checked = 0;
    for spindle in [
        SpindleDirection::Clockwise,
        SpindleDirection::CounterClockwise,
    ] {
        for grain in grains {
            for k in 0..7200 {
                let line = DVec2::from_angle((f64::from(k) * 0.05).to_radians());
                let old = wall_turned_against(grain, line, spindle);
                let mirror = wall_turned_against(grain, line, other(spindle));
                for n in [line.perp(), -line.perp()] {
                    let n = n.extend(0.0);
                    let m = signed(grain, n, spindle);
                    if m.abs() > 1e-12 {
                        assert_eq!(m < 0.0, old > 0.0, "{grain} {line} {spindle:?}");
                    }
                    if near_a_bound(old) || near_a_bound(mirror) {
                        continue;
                    }
                    let band = lean(grain, n, spindle).band;
                    let expected = if noted(old) {
                        Band::Against
                    } else if noted(mirror) {
                        Band::With
                    } else {
                        Band::Neutral
                    };
                    assert_eq!(band, expected, "{grain} {line} {spindle:?} {old} {mirror}");
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 100_000);
}

/// A wall's line turned clockwise from the grain is cut against it with a
/// clockwise spindle, whichever way along it the tool goes, whichever side
/// of it the tool is on and whichever way along the grain is given;
/// anticlockwise, with it; a counter-clockwise spindle the other way round.
/// Along and square across the grain, neither. Its strength is the oak
/// study's roughness at its turn: half at 30°.
#[test]
fn a_wall_turned_clockwise_from_the_grain_is_against_it() {
    let cw = SpindleDirection::Clockwise;
    let ccw = SpindleDirection::CounterClockwise;
    let at = |deg: f64| DVec2::from_angle(deg.to_radians());
    let wall = |line: DVec2| line.perp().extend(0.0);
    let x = DVec2::X;
    for line in [at(-30.0), at(150.0)] {
        for grain in [x, -x] {
            for n in [wall(line), -wall(line)] {
                let found = lean(grain, n, cw);
                assert_eq!(found.band, Band::Against);
                assert!((found.strength - 0.5).abs() < 1e-9, "{found:?}");
                assert_eq!(lean(grain, n, ccw).band, Band::With);
            }
        }
    }
    assert_eq!(lean(x, wall(at(30.0)), cw).band, Band::With);
    assert_eq!(lean(x, wall(at(30.0)), ccw).band, Band::Against);
    assert_eq!(lean(x, wall(x), cw), Lean::default());
    assert_eq!(lean(x, wall(DVec2::Y), cw).band, Band::Neutral);
    assert!(lean(x, wall(DVec2::Y), cw).strength < 1e-12);
    let band = |deg: f64| lean(x, wall(at(-deg)), cw).band;
    assert_eq!(band(10.0), Band::Neutral);
    assert_eq!(band(20.0 + 1e-9), Band::Against);
    assert_eq!(band(45.0), Band::Against);
    assert_eq!(band(80.0 - 1e-9), Band::Against);
    assert_eq!(band(85.0), Band::Neutral);
}

/// The roughness the oak study found, by the angle the fibres meet the
/// surface at, straight between its points: none to 20°, half at 30°, all
/// at 60°, half at 80°, none square to it. Written out here apart from the
/// code's table.
fn rough(deg: f64) -> f64 {
    if deg <= 20.0 || deg >= 90.0 {
        0.0
    } else if deg <= 30.0 {
        (deg - 20.0) / 20.0
    } else if deg <= 60.0 {
        0.5 + (deg - 30.0) / 60.0
    } else if deg <= 80.0 {
        1.0 - (deg - 60.0) / 40.0
    } else {
        0.5 - (deg - 80.0) / 20.0
    }
}

/// On an upright wall the strength is the roughness at its turn from the
/// grain: most at 60°, half at 30° and 80°, none at 20° or less.
#[test]
fn a_walls_strength_is_its_roughness() {
    let cw = SpindleDirection::Clockwise;
    let x = DVec2::X;
    for (deg, want) in [
        (10.0, 0.0),
        (20.0, 0.0),
        (30.0, 0.5),
        (45.0, 0.75),
        (60.0, 1.0),
        (80.0, 0.5),
        (85.0, 0.25),
    ] {
        let line = DVec2::from_angle(-f64::to_radians(deg));
        let found = lean(x, line.perp().extend(0.0), cw).strength;
        assert!((found - want).abs() < 1e-9, "{deg}: {found}");
    }
}

/// On a surface sloping `φ` from level whose normal points `θ` from the grain,
/// seen from above, the measure reads `−½ sin φ sin 2θ`. Of the grain's unit,
/// `|sin θ|` runs along the edge's way and `sin φ |cos θ|` out of the surface:
/// its strength is the roughness at the angle those make, times how much of
/// the grain they are; nothing on level ground. Its band is against where
/// that is below nothing and the fibres run out at 20° or more within 80° of
/// the edge's way; the same for either way along the grain.
#[test]
fn a_slope_reads_half_its_sine_by_twice_its_turn() {
    let cw = SpindleDirection::Clockwise;
    for grain_deg in [0.0_f64, 30.0, 90.0] {
        let grain = DVec2::from_angle(grain_deg.to_radians());
        for phi in [0.0_f64, 10.0, 30.0, 45.0, 60.0, 89.0] {
            for k in 0..72 {
                let theta = f64::from(k) * 5.0 + 2.5;
                let (p, t) = (phi.to_radians(), (theta + grain_deg).to_radians());
                let n = dvec3(p.sin() * t.cos(), p.sin() * t.sin(), p.cos());
                let expected = -0.5 * p.sin() * (2.0 * theta.to_radians()).sin();
                let (along, out) = (
                    theta.to_radians().sin().abs(),
                    (p.sin() * theta.to_radians().cos()).abs(),
                );
                let strength = rough(out.atan2(along).to_degrees()) * along.hypot(out);
                let found = lean(grain, n, cw);
                assert!(
                    phi == 0.0 && found.strength == 0.0 || (found.strength - strength).abs() < 1e-9,
                    "{found:?} {strength}"
                );
                assert_eq!(found, lean(-grain, n, cw));
                let dive = (p.sin() * theta.to_radians().cos())
                    .abs()
                    .asin()
                    .to_degrees();
                let turned = theta.to_radians().sin().abs().acos().to_degrees();
                let banded = dive >= AGAINST.0 && turned <= AGAINST.1;
                let band = match (banded, expected) {
                    (false, _) => Band::Neutral,
                    (true, e) if e < 0.0 => Band::Against,
                    (true, _) => Band::With,
                };
                assert_eq!(found.band, band, "{grain_deg} {phi} {theta}");
            }
        }
    }
    assert_eq!(lean(DVec2::X, DVec3::Z, cw), Lean::default());
}

/// Round a boss and inside a hollow alike, the grain along X and the spindle
/// clockwise, the surface is against the grain in the same two quarters by
/// where it is round the middle: between +X and +Y, and opposite; with it in
/// the two between; upright or sloping.
#[test]
fn round_a_boss_and_in_a_hollow_the_same_quarters_are_against() {
    let cw = SpindleDirection::Clockwise;
    for phi in [90.0_f64, 60.0] {
        let p = phi.to_radians();
        for k in 0..36 {
            let at = f64::from(k) * 10.0 + 5.0;
            let a = at.to_radians();
            let out = dvec3(a.cos() * p.sin(), a.sin() * p.sin(), p.cos());
            let boss = lean(DVec2::X, out, cw).band;
            let into = dvec3(-a.cos() * p.sin(), -a.sin() * p.sin(), p.cos());
            let hollow = lean(DVec2::X, into, cw).band;
            assert_eq!(boss, hollow, "{phi} {at}");
            let quarter = (at / 90.0).floor();
            if (35.0..=55.0).contains(&(at % 90.0)) {
                let expected = if quarter % 2.0 == 0.0 {
                    Band::Against
                } else {
                    Band::With
                };
                assert_eq!(boss, expected, "{phi} {at}");
            }
        }
    }
}

/// With a clockwise spindle the edge moves counter-clockwise round an
/// outside wall, and the travel then says how it meets the surface: going
/// the way the edge goes, conventional, as a tool going anticlockwise round
/// a boss, the boss on its left, cuts conventional; against it, climbing;
/// square to it, or straight down, across.
#[test]
fn the_travel_says_how_the_edge_meets_the_surface() {
    let cw = SpindleDirection::Clockwise;
    // A boss's wall on its +X side: the edge goes +Y, counter-clockwise.
    let s = edge_way(DVec3::X, cw).unwrap();
    assert!((s - DVec2::Y).length() < 1e-12);
    assert_eq!(
        edge_way(DVec3::X, SpindleDirection::CounterClockwise),
        Some(-s)
    );
    assert_eq!(edge_way(DVec3::Z, cw), None);
    assert_eq!(Travel::of(s, Some(DVec2::Y)), Travel::Conventional);
    assert_eq!(Travel::of(s, Some(-DVec2::Y)), Travel::Climbing);
    assert_eq!(Travel::of(s, Some(DVec2::X)), Travel::Across);
    assert_eq!(Travel::of(s, None), Travel::Across);
    // The tool at the boss's +X side going +Y has the boss on its left:
    // conventional, as the sides say for a clockwise spindle.
    assert!(!cw.keeps_on_right(true));
}

/// A ball finishing a slope of 45° along its level line, the grain at 45° to
/// it: the ground under it is read where the ball touches it, up the slope
/// from its tip, the slope's own normal within a few degrees; against the
/// grain all along, at about the slope's own strength; conventional going
/// the way the edge goes, climbing going back. With a counter-clockwise
/// spindle, with the grain. A flat end on level ground is neither.
#[test]
fn a_ball_on_a_slope_reads_the_slope() {
    let phi = 45.0_f64.to_radians();
    // The slope rises along +Y, 0.5 mm left on it to take.
    let s = stock(0.1, |p| (p.y * phi.tan()).clamp(-30.0, 8.0) + 0.5);
    let tip_z = R / phi.cos() - R;
    let along = |from: f64, to: f64| {
        let mut path = Toolpath::new();
        path.rapid_to(dvec3(from, 0.0, tip_z)).unwrap();
        for k in 1..=40 {
            let x = from + (to - from) * f64::from(k) / 40.0;
            path.feed_to(dvec3(x, 0.0, tip_z), MoveRole::Cut, 2000.0)
                .unwrap();
        }
        path
    };
    let grain = Grains::One(Some(DVec2::from_angle(45.0_f64.to_radians())));
    let cw = SpindleDirection::Clockwise;
    let normal = dvec3(0.0, -phi.sin(), phi.cos());
    // The normal read where the ball touches, at a sample in the middle.
    let (met, after) = swept_by(ball(), s.clone(), &along(-10.0, 10.0), 1);
    let read = super::grain::ground(&after, &ball(), dvec3(0.0, 0.0, tip_z)).unwrap();
    assert!(read.angle_between(normal).to_degrees() < 3.0, "{read}");
    let reading = GrainReading::of(&along(-10.0, 10.0), &met, &grain, cw, &after, &ball());
    let f = reading.figures;
    assert!(f.in_material > 15.0, "{f:?}");
    assert!((f.against - f.in_material).abs() < 1e-9, "{f:?}");
    assert!((f.conventional - f.against).abs() < 1e-9, "{f:?}");
    let middle = reading.of_move(20).unwrap();
    assert_eq!(
        (middle.band, middle.travel),
        (Band::Against, Travel::Conventional)
    );
    let slope = lean(DVec2::from_angle(45.0_f64.to_radians()), normal, cw).strength;
    assert!(
        (middle.strength() - slope).abs() < 0.05,
        "{middle:?} {slope}"
    );
    let ccw = GrainReading::of(
        &along(-10.0, 10.0),
        &met,
        &grain,
        SpindleDirection::CounterClockwise,
        &after,
        &ball(),
    );
    assert!((ccw.figures.with - ccw.figures.in_material).abs() < 1e-9);
    let (met, after) = swept_by(ball(), s, &along(10.0, -10.0), 1);
    let back = GrainReading::of(&along(10.0, -10.0), &met, &grain, cw, &after, &ball());
    assert!((back.figures.climbing - back.figures.in_material).abs() < 1e-9);
    // A flat end taking 0.5 mm off a strip of level ground narrower than
    // itself, leaving no wall.
    let level = stock(0.1, |p| if p.y.abs() < 2.0 { 0.5 } else { 0.0 });
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(-10.0, 0.0, 0.0)).unwrap();
    path.feed_to(dvec3(10.0, 0.0, 0.0), MoveRole::Cut, 2000.0)
        .unwrap();
    let (met, after) = swept(level, &path, 1);
    let flat_reading = GrainReading::of(&path, &met, &grain, cw, &after, &flat());
    let f = flat_reading.figures;
    assert!(
        f.in_material > 15.0 && (f.neutral - f.in_material).abs() < 1e-9,
        "{f:?}"
    );
}

/// A finish asked to climb is held to it at the surface it makes: a ball
/// along a 45° slope that rises on its left makes the slope with its edge
/// going its way, conventional, so its one pass is noted, read at the
/// surface; going back it climbs, and none is; with a counter-clockwise
/// spindle the first way climbs. Given no reading of its
/// surface, as an operation that clears is, it is read from where what it
/// takes lies.
#[test]
fn a_finish_is_held_to_its_way_at_the_surface_it_makes() {
    let phi = 45.0_f64.to_radians();
    let s = stock(0.1, |p| (p.y * phi.tan()).clamp(-30.0, 8.0) + 0.5);
    let tip_z = R / phi.cos() - R;
    let along = |from: f64, to: f64| {
        let mut path = Toolpath::new();
        path.rapid_to(dvec3(from, 0.0, tip_z)).unwrap();
        for k in 1..=40 {
            let x = from + (to - from) * f64::from(k) / 40.0;
            path.feed_to(dvec3(x, 0.0, tip_z), MoveRole::Cut, 2000.0)
                .unwrap();
        }
        path
    };
    let cw = SpindleDirection::Clockwise;
    let finish = Asked {
        direction: Some(crate::job::CutDirection::Climb),
        finishing: true,
        ..asked()
    };
    let read = |path: &Toolpath, at_surface: bool| {
        let (met, after) = swept_by(ball(), s.clone(), path, 1);
        let surface = SurfaceTravel::of(path, &met, cw, &after, &ball());
        let seconds = seconds_of(path, None);
        let surface = at_surface.then_some(&surface);
        Sense::of(path, &met, &seconds, None, (&finish, surface))
    };
    let there = read(&along(-10.0, 10.0), true);
    assert!(there.at_surface);
    let [climb, conventional, _] = there.sides;
    assert!(conventional > 0.0 && climb == 0.0, "{:?}", there.sides);
    assert_eq!((there.passes, there.against.len()), (1, 1), "{there:?}");
    let back = read(&along(10.0, -10.0), true);
    let [climb, conventional, _] = back.sides;
    assert!(climb > 0.0 && conventional == 0.0, "{:?}", back.sides);
    assert_eq!((back.passes, back.against.len()), (1, 0), "{back:?}");
    // A counter-clockwise spindle makes the slope climbing the first way,
    // and asked to climb with it, is not noted.
    let ccw = SpindleDirection::CounterClockwise;
    let path = along(-10.0, 10.0);
    let (met, after) = swept_by(ball(), s.clone(), &path, 1);
    let surface = SurfaceTravel::of(&path, &met, ccw, &after, &ball());
    let turned = Sense::of(
        &path,
        &met,
        &seconds_of(&path, None),
        None,
        (
            &Asked {
                spindle: ccw,
                ..finish
            },
            Some(&surface),
        ),
    );
    let [climb, conventional, _] = turned.sides;
    assert!(climb > 0.0 && conventional == 0.0, "{:?}", turned.sides);
    assert_eq!((turned.held, turned.against.len()), (1, 0), "{turned:?}");
    let cut = read(&along(-10.0, 10.0), false);
    assert!(!cut.at_surface);
    let [climb, conventional, _] = cut.sides;
    assert!(climb + conventional > 0.0, "{:?}", cut.sides);
    // On level ground the groove it leaves lies across its axis, made one
    // way on one side and the other on the other: both, every sample.
    let mut level = Toolpath::new();
    level.rapid_to(dvec3(-10.0, 0.0, -0.3)).unwrap();
    for k in 1..=40 {
        let x = -10.0 + 20.0 * f64::from(k) / 40.0;
        level
            .feed_to(dvec3(x, 0.0, -0.3), MoveRole::Cut, 2000.0)
            .unwrap();
    }
    let (met, after) = swept_by(ball(), stock(0.1, |_| 0.0), &level, 1);
    let surface = SurfaceTravel::of(&level, &met, cw, &after, &ball());
    let [climbing, across, conventional] = (1..=40)
        .map(|i| surface.of_move(i))
        .fold([0; 3], |a, m| [a[0] + m[0], a[1] + m[1], a[2] + m[2]]);
    assert!(
        across > 0 && climbing + conventional == 0,
        "{climbing} {across} {conventional}"
    );
    // A flat cutter's side cut, its material on the left: only its upright
    // side cuts, and the wall it makes is on the side it cuts on, so it is
    // conventional with a clockwise spindle, read from its side whatever
    // the material it leaves says, even where a later pass took the wall.
    let (path, met, after) = along_a_side_cut(2000.0);
    let total = |s: &SurfaceTravel| {
        (0..path.len())
            .map(|i| s.of_move(i))
            .fold([0; 3], |a, m| [a[0] + m[0], a[1] + m[1], a[2] + m[2]])
    };
    for left in [after, stock(0.132, |_| -3.0)] {
        let [climbing, across, conventional] =
            total(&SurfaceTravel::of(&path, &met, cw, &left, &flat()));
        assert!(
            conventional > 0 && climbing + across == 0,
            "{climbing} {across} {conventional}"
        );
    }
}

/// Along a side cut with its wall on the left, the grain at 45° to it: cut
/// with a clockwise spindle the wall is conventional and against the grain
/// along all its length in material, one stretch; the grain the other way
/// across it, with the grain; a counter-clockwise spindle climbs the same
/// wall, against the grain the second way round and not noted.
#[test]
fn walls_against_the_grain_are_found_along_a_path() {
    let (path, met, s) = along_a_side_cut(2000.0);
    let up = DVec2::from_angle(45.0_f64.to_radians());
    let down = DVec2::from_angle((-45.0_f64).to_radians());
    let cw = SpindleDirection::Clockwise;
    let found = TearOut::of(&path, &met, &Grains::One(Some(up)), cw, &s);
    assert!(found.in_material > 19.0, "{found:?}");
    assert!((found.conventional - found.in_material).abs() < 1e-9);
    assert!((found.share() - 1.0).abs() < 1e-9 && found.climbing == 0.0);
    let longest = found.longest.unwrap();
    assert_eq!(longest.at, 1);
    assert!((longest.length - found.conventional).abs() < 1e-9);
    assert!(longest.from.x < longest.to.x);
    let with = TearOut::of(&path, &met, &Grains::One(Some(down)), cw, &s);
    assert!(with.conventional == 0.0 && with.longest.is_none() && with.in_material > 19.0);
    let ccw = TearOut::of(
        &path,
        &met,
        &Grains::One(Some(down)),
        SpindleDirection::CounterClockwise,
        &s,
    );
    assert!(ccw.conventional == 0.0 && (ccw.climbing - ccw.in_material).abs() < 1e-9);
    // A later pass of the operation took the wall away: no wall is kept.
    let cleared = stock(0.132, |_| -3.0);
    let gone = TearOut::of(&path, &met, &Grains::One(Some(up)), cw, &cleared);
    assert!(gone.conventional == 0.0 && gone.longest.is_none() && gone.in_material > 19.0);
    // Block by block, as places turned differently lay it: the walls are
    // read against the grain of the block the cut is in, not the other's.
    let near = (DVec2::splat(-1000.0), DVec2::splat(1000.0));
    let far = (DVec2::splat(5000.0), DVec2::splat(6000.0));
    let blocks = |here: DVec2, there: DVec2| {
        Grains::ByBlock(vec![
            (far.0, far.1, Some(there)),
            (near.0, near.1, Some(here)),
        ])
    };
    assert_eq!(TearOut::of(&path, &met, &blocks(up, down), cw, &s), found);
    assert_eq!(TearOut::of(&path, &met, &blocks(down, up), cw, &s), with);
}

/// Round a disc, anticlockwise, the grain along X: the wall is on the
/// tool's left all the way round, conventional for a clockwise spindle, and
/// a third of it is turned 20° to 80° clockwise from the grain, in two
/// opposite quarters, the first and the third, as a woodworker routing round
/// a disc finds tear-out in two opposite quarters and not the two between.
#[test]
fn round_a_disc_two_opposite_quarters_are_against_the_grain() {
    let pitch = 0.1;
    // A disc 11 mm across standing 3 mm proud, the tool taking 1 mm off it.
    let s = stock(pitch, |p| if p.length() <= 11.0 { 0.0 } else { -3.0 });
    let r = 10.0 + R;
    let steps = 360;
    let mut path = Toolpath::new();
    let on = |k: u32| {
        let a = f64::from(k) / f64::from(steps) * std::f64::consts::TAU;
        dvec3(r * a.cos(), r * a.sin(), -3.0)
    };
    path.rapid_to(on(0)).unwrap();
    for k in 1..=steps {
        path.feed_to(on(k), MoveRole::Cut, 2000.0).unwrap();
    }
    let (met, s) = swept(s, &path, 1);
    let found = TearOut::of(
        &path,
        &met,
        &Grains::One(Some(DVec2::X)),
        SpindleDirection::Clockwise,
        &s,
    );
    let round = std::f64::consts::TAU * r;
    // In material all the way round but the last few millimetres, where it
    // comes back to where it began cutting, already cut.
    assert!(
        found.in_material < round && found.in_material > round - 2.0 * R,
        "{found:?} round {round}"
    );
    assert!(
        (found.conventional / round - 1.0 / 3.0).abs() < 0.01 && found.climbing == 0.0,
        "{found:?}"
    );
    let longest = found.longest.unwrap();
    assert!(
        (longest.length / (round / 6.0) - 1.0).abs() < 0.02,
        "{longest:?}"
    );
    let middle = (longest.from + longest.to) / 2.0;
    assert!(
        middle.x * middle.y > 0.0,
        "the first or third quarter: {longest:?}"
    );
}

/// A species' density is the handbook's specific gravity at 12% moisture
/// with the water it holds; and its kind is the list's.
#[test]
fn a_species_has_its_density() {
    assert!((Species::HardMaple.density() - 705.6).abs() < 1e-9);
    assert_eq!(Species::HardMaple.kind(), MaterialKind::Hardwood);
    assert_eq!(Species::WhitePine.kind(), MaterialKind::Softwood);
    assert!(Species::ALL.iter().all(|s| s.kind().is_wood()));
    let mut m = crate::job::Material::of(MaterialKind::Hardwood);
    assert_eq!(m.density(), None);
    m.species = Some(Species::Walnut);
    assert!((m.density().unwrap() - 616.0).abs() < 1e-9);
}

/// Which moves of `path` go straight down into `s` as it is cut, for a tool
/// R across in radius that says whether it cuts at its centre.
fn plunges_of(
    s: &mut Stock,
    path: &Toolpath,
    centre_cutting: Option<bool>,
) -> Option<plunges::Plunges> {
    use crate::cutter::allowance::{Allowance, EffectiveTool};
    use crate::path::simadapt::sim_moves;
    let tool = EffectiveTool::of(&flat(), Allowance::none()).unwrap();
    let spec = crate::job::ToolSpec {
        diameter: 2.0 * R,
        centre_cutting,
        ..crate::job::ToolSpec::default()
    };
    let mut watch = plunges::PlungeWatch::if_watched(&spec, &tool);
    let mut read = Reading::new(None, path.moves(), 0).with_plunges(watch.as_mut());
    s.sweep_watched(&sim_moves(path), &tool, &mut read);
    watch.map(plunges::PlungeWatch::finish)
}

/// Straight down at `x`, from 5 mm above the block to 3 mm into it, and up.
fn down_at(path: &mut Toolpath, x: f64) {
    path.rapid_to(dvec3(x, 0.0, 5.0)).unwrap();
    path.feed_to(dvec3(x, 0.0, -3.0), MoveRole::Plunge, 600.0)
        .unwrap();
    path.feed_to(dvec3(x, 0.0, 5.0), MoveRole::Retract, 3000.0)
        .unwrap();
}

/// A tool that says it does not cut at its centre is watched: going
/// straight down into the block is read as a plunge into material, as deep
/// as it went into it; going down again into the hole it made, or into a
/// pocket already cut, is not; a ramp down is not straight down at all. A
/// tool that cuts at its centre, or does not say, is not watched.
#[test]
fn a_plunge_into_material_is_read_from_the_material() {
    let mut path = Toolpath::new();
    down_at(&mut path, -15.0);
    down_at(&mut path, -15.0);
    down_at(&mut path, 15.0);
    // A ramp, 3 mm down over 20 mm.
    path.rapid_to(dvec3(-20.0, 15.0, 0.5)).unwrap();
    path.feed_to(dvec3(0.0, 15.0, -2.5), MoveRole::Ramp, 600.0)
        .unwrap();
    // A pocket already cut round x = 15, 4 mm deep.
    let mut s = stock(0.2, |p| {
        if p.distance(dvec2(15.0, 0.0)) < 8.0 {
            -4.0
        } else {
            0.0
        }
    });
    let read = plunges_of(&mut s, &path, Some(false)).unwrap();
    assert_eq!(read.straight_down, 3, "{read:?}");
    assert_eq!(read.into.len(), 1, "{read:?}");
    let first = read.into[0];
    assert_eq!(
        first.at, 1,
        "the first plunge, not the second into its hole"
    );
    assert!((first.depth - 3.0).abs() < 0.01, "{first:?}");
    assert!(first.to.distance(dvec3(-15.0, 0.0, -3.0)) < 1e-9);
    for said in [Some(true), None] {
        let mut s = stock(0.2, |_| 0.0);
        assert_eq!(plunges_of(&mut s, &path, said), None);
    }
}

/// A plunge into a hole narrower than the tool still meets material under
/// the middle of its end, across the inner half of its diameter; one into
/// a hole wider than that meets none there.
#[test]
fn a_plunge_into_a_narrow_hole_meets_material() {
    let mut path = Toolpath::new();
    down_at(&mut path, 0.0);
    for (hole, meets) in [(0.5, true), (R * plunges::CORE + 0.3, false)] {
        let mut s = stock(0.1, |p| if p.length() < hole { -10.0 } else { 0.0 });
        let read = plunges_of(&mut s, &path, Some(false)).unwrap();
        assert_eq!(!read.into.is_empty(), meets, "hole {hole}: {read:?}");
    }
}

/// The worked case of decision 0083, by hand: a 6 mm four-flute carbide
/// tool in mild steel, 3 mm wide, 9 mm deep, 516 mm/min at 8 064 rev/min.
///
/// - `fz = 516 / (4 · 8064) = 0.015997` mm;
/// - `cos φs = 1 − 2 · 3 / 6 = 0`, so `φs = π/2`, and the mean chip over the
///   arc `hm = fz (1 − 0) / (π/2) = 0.010184` mm;
/// - mild steel's `kc1 = 1600`, `mc = 0.23`: `kc = 1600 · 0.010184^−0.23 =
///   1600 · e^(0.23 · 4.5869) = 1600 · 2.8719 = 4595` N/mm²;
/// - `Pc = 3 · 9 · 516 · 4595 / (60 · 10⁶) = 13 932 · 4595 / 6·10⁷ = 1.067` kW;
/// - `Mc = 1.067 · 30 000 / (π · 8064) = 32 010 / 25 334 = 1.264` N·m;
/// - the force at the edge `2 Mc / D = 2000 · 1.264 / 6 = 421` N.
///
/// The plan's "about 0.8 kW and 0.96 N·m" was worked with the first kc
/// table's 1350 / 0.21 and a mean chip of `fz √(ae/D) = 0.0113` mm: kc 3460,
/// 0.80 kW, 0.95 N·m. The second table's figures, taken as the cautious
/// pair, ask 30% more at this chip (4595 against 3537 with the first table
/// and the exact mean), and the exact mean over the arc, thinner than
/// `fz √(ae/D)`, 2% more again: 1.07 kW and 1.26 N·m, as the decision's own
/// worked case says.
#[test]
fn the_worked_case_by_hand() {
    let law = power::Law::of(Some(Material::of(MaterialKind::Steel))).unwrap();
    assert_eq!((law.kc1, law.mc), (1600.0, 0.23));
    let fz = 516.0 / (4.0 * 8064.0);
    let arc = (1.0 - 2.0 * 3.0 / 6.0_f64).acos();
    assert!((arc - FRAC_PI_2).abs() < 1e-12);
    let hm = power::mean_chip(fz, arc);
    assert!((hm - 0.010_184).abs() < 1e-6, "{hm}");
    assert!((power::width(arc, 6.0) - 3.0).abs() < 1e-12);
    let kc = law.kc(hm);
    assert!((kc - 4595.1).abs() < 0.5, "{kc}");
    let p = power::power(3.0, 9.0, 516.0, kc);
    assert!((p - 1.067).abs() < 0.001, "{p}");
    let m = power::torque(p, 8064.0);
    assert!((m - 1.2635).abs() < 0.0005, "{m}");
    let f = power::force(m, 6.0);
    assert!((f - 421.2).abs() < 0.1, "{f}");
    // With the first table's figures, the same chip: 0.82 kW and 0.97 N·m,
    // as the decision says.
    let first = power::Law {
        kc1: 1350.0,
        mc: 0.21,
    };
    let p1 = power::power(3.0, 9.0, 516.0, first.kc(hm));
    assert!((p1 - 0.821).abs() < 0.001 && (power::torque(p1, 8064.0) - 0.973).abs() < 0.001);
    // The mean chip a tenth of the diameter wide is 0.31 of the chip load,
    // half 0.64, a slot 2/π; nothing where the side is in none.
    let share = |w: f64| power::mean_chip(1.0, (1.0 - 2.0 * w).acos());
    assert!((share(0.1) - 0.311).abs() < 1e-3, "{}", share(0.1));
    assert!((share(0.5) - 2.0 / PI).abs() < 1e-12);
    assert!((share(1.0) - 2.0 / PI).abs() < 1e-12);
    assert_eq!(power::mean_chip(1.0, 0.0), 0.0);
    // Wood, a board, a plastic and a stock that does not say have no law.
    assert_eq!(power::Law::of(None), None);
    assert_eq!(
        power::Law::of(Some(Material::of(MaterialKind::Hardwood))),
        None
    );
    let tool = power::Law::of(Some(Material {
        grade: Some(Grade::ToolAnnealed),
        ..Material::of(MaterialKind::Steel)
    }))
    .unwrap();
    assert_eq!((tool.kc1, tool.mc), (2450.0, 0.23));
}

/// A tool bends as a cantilever: one rod `F L³ / (3 E I)`, `I = π d⁴ / 64`;
/// its fluted part thinner than its shank, each stretch as its own rod.
///
/// A 6 mm carbide tool 20 mm out, all of it fluted, taken as a rod 4.2 mm
/// across: `I = π · 4.2⁴ / 64 = 15.27` mm⁴, and 100 N at its tip bends it
/// `100 · 20³ / (3 · 600 000 · 15.27) = 0.0291` mm; HSS, 207 000 N/mm²,
/// 0.0843 mm, 2.9 times as far. The worked case's 421 N on the same tool
/// 18 mm out, its flutes 12 mm (as one that does not say is taken: two
/// diameters) and a 6 mm shank above: `421 / 1 800 000 · (12³ / 15.27 +
/// (18³ − 12³) / 63.62) = 2.34·10⁻⁴ · (113.1 + 64.5) = 0.0416` mm, more
/// than the 0.025 mm a roughing pass is held to.
#[test]
fn a_tool_bends_as_a_cantilever() {
    use crate::job::ToolSpec;
    let rod = power::Beam::of(&ToolSpec {
        stickout: Some(20.0),
        flute_length: Some(25.0),
        material: Some(ToolMaterial::Carbide),
        ..ToolSpec::default()
    });
    assert_eq!((rod.stickout, rod.fluted, rod.shank), (20.0, 20.0, 6.0));
    assert!((rod.core - 4.2).abs() < 1e-12);
    assert!(!rod.stickout_assumed && !rod.material_assumed);
    let i = PI * 4.2_f64.powi(4) / 64.0;
    assert!((i - 15.2745).abs() < 1e-4);
    let by_hand = 100.0 * 20.0_f64.powi(3) / (3.0 * 600_000.0 * i);
    assert!((rod.bend(100.0) - by_hand).abs() < 1e-12 && (by_hand - 0.0291).abs() < 1e-4);
    let hss = power::Beam {
        material: ToolMaterial::Hss,
        ..rod
    };
    assert!((hss.bend(100.0) - 0.0843).abs() < 1e-4);
    assert!((hss.bend(100.0) / rod.bend(100.0) - 600.0 / 207.0).abs() < 1e-9);
    // Twice as far out, eight times the bend.
    let longer = power::Beam {
        stickout: 40.0,
        fluted: 40.0,
        ..rod
    };
    assert!((longer.bend(100.0) / rod.bend(100.0) - 8.0).abs() < 1e-9);
    // A tool that says nothing: its flutes two diameters, out three, carbide,
    // each said to be taken.
    let unsaid = power::Beam::of(&ToolSpec::default());
    assert_eq!((unsaid.stickout, unsaid.fluted), (18.0, 12.0));
    assert!(unsaid.stickout_assumed && unsaid.material_assumed);
    assert_eq!(unsaid.material, ToolMaterial::Carbide);
    let bend = unsaid.bend(421.17);
    assert!((bend - 0.04157).abs() < 1e-4, "{bend}");
    assert!(bend > power::bend_limit(true, 0.01));
    assert_eq!(power::bend_limit(true, 0.01), power::ROUGHING_BEND);
    assert_eq!(power::bend_limit(false, 0.01), 0.01);
}

/// What a side cut asks, read from the material, is the hand figure at the
/// width and depth read: the 3/8 in two-flute tool's side 1.778 mm wide,
/// 3 mm deep, at 1000 mm/min and 8000 rev/min in mild steel, `fz =
/// 0.0625` mm; its arc `acos(1 − 2 · 1.778 / 9.525) = acos 0.6267 = 51.2°`,
/// 0.894 rad, its mean chip `0.0625 · (1 − 0.6267) / 0.894 = 0.0261` mm,
/// `kc = 1600 · 0.0261^−0.23 = 3700` N/mm², and `1.778 · 3 · 1000 · 3700 /
/// 6·10⁷ = 0.329` kW, 0.393 N·m, to within what a cell's width moves the
/// width read.
#[test]
fn a_side_cuts_power_is_read_from_the_material() {
    use crate::job::ToolSpec;
    let (path, met, _) = along_a_side_cut(1000.0);
    let law = power::Law::of(Some(Material::of(MaterialKind::Steel))).unwrap();
    let beam = power::Beam::of(&ToolSpec {
        diameter: 2.0 * R,
        ..ToolSpec::default()
    });
    let asked = power::Power::of(&path, &met, 8000, None, (law, beam)).unwrap();
    let fz = 1000.0 / (8000.0 * 2.0);
    let arc = (1.0 - 2.0 * 1.778 / (2.0 * R)).acos();
    let by_hand = power::power(1.778, 3.0, 1000.0, law.kc(power::mean_chip(fz, arc)));
    assert!((by_hand - 0.329).abs() < 0.001, "{by_hand}");
    let most = asked.most.unwrap().value;
    assert!(
        (most / by_hand - 1.0).abs() < 0.1,
        "{most} against {by_hand}"
    );
    let typical = asked.typical().unwrap();
    assert!(
        typical <= most * 1.01 && typical > 0.8 * by_hand,
        "{typical}"
    );
    assert!((asked.most_torque().unwrap() - power::torque(most, 8000.0)).abs() < 1e-12);
    // All of its time in material is worked out, and none of it over twice
    // the most; all of it over half the hand figure.
    assert!(asked.seconds > 0.0 && asked.unworked == 0.0);
    assert_eq!(asked.seconds_over(2.0 * most), 0.0);
    assert!(asked.seconds_over(0.5 * by_hand) > 0.9 * asked.seconds);
    // A limit the most does not pass is passed for no time, though it falls
    // in the step the most is in.
    assert_eq!(asked.seconds_over(most), 0.0);
    assert_eq!(asked.seconds_over(most * 1.001), 0.0);
    // It bends the tool as the force at its edge bends the beam.
    let bend = asked.most_bend.unwrap().value;
    let force = power::force(power::torque(most, 8000.0), 2.0 * R);
    assert!((bend - beam.bend(force)).abs() < 1e-12);
    assert!(asked.seconds_bent_over(0.5 * bend) > 0.9 * asked.seconds);
    assert_eq!(asked.seconds_bent_over(bend), 0.0);
    assert_eq!(asked.moves().len(), path.len());
    // No flutes said, no power worked out; nor with no spindle.
    let mut unsaid = met.clone();
    unsaid.flutes = None;
    assert_eq!(
        power::Power::of(&path, &unsaid, 8000, None, (law, beam)),
        Err(Unknown::Flutes)
    );
    assert_eq!(
        power::Power::of(&path, &met, 0, None, (law, beam)),
        Err(Unknown::Spindle)
    );
}

/// A flat tool plunging straight down into a block cuts with its whole end:
/// `π D² / 4 · vf · kc(fz) / 6·10⁷`, and nothing pushes it sideways. At 300
/// mm/min and 8000 rev/min on two flutes, `fz = 0.01875` mm, `kc = 1600 ·
/// 0.01875^−0.23 = 3993` N/mm², and the 9.525 mm tool's end, 71.26 mm², asks
/// `71.26 · 300 · 3993 / 6·10⁷ = 1.42` kW.
#[test]
fn a_plunge_asks_its_whole_end() {
    use crate::job::ToolSpec;
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(0.0, 0.0, 1.0)).unwrap();
    path.feed_to(dvec3(0.0, 0.0, -3.0), MoveRole::Plunge, 300.0)
        .unwrap();
    let (met, _) = swept(stock(0.132, |_| 0.0), &path, 1);
    let law = power::Law::of(Some(Material::of(MaterialKind::Steel))).unwrap();
    let beam = power::Beam::of(&ToolSpec {
        diameter: 2.0 * R,
        ..ToolSpec::default()
    });
    let asked = power::Power::of(&path, &met, 8000, None, (law, beam)).unwrap();
    let by_hand = PI * R * R * 300.0 * law.kc(300.0 / 16000.0) / 60.0e6;
    assert!((by_hand - 1.423).abs() < 0.001, "{by_hand}");
    let most = asked.most.unwrap().value;
    assert!((most - by_hand).abs() < 1e-9, "{most} against {by_hand}");
    assert_eq!(asked.most_bend, None);
    assert!(asked.seconds > 0.0 && asked.unworked == 0.0);
}

/// A point plunging asks only what of its end is in the cut. A 12.7 mm 90°
/// spot drill spotting a hole 6.5 mm wide, its point 3.25 mm into the
/// block, at 100 mm/min and 1000 rev/min in mild steel, two lips, `f` = 0.1
/// mm a revolution: as a drill 6.5 mm across, `kc · f · 6.5² / 8000`, with
/// `kc` read at the chip the reading gives the end, and not the (12.7 /
/// 6.5)², 3.8, times as much its whole end would ask. By hand, at each lip's
/// `f / 2 · sin 45°`, 0.0354 mm, `kc` = 3 445 N/mm² and the torque 1.82 N·m,
/// as the reading takes it: the largest `f · n` over what cuts, the flank's
/// ([`a_points_plunge_takes_its_chip_along_the_flank`]).
#[test]
fn a_spotting_asks_what_a_drill_its_width_asks() {
    use crate::cutter::tool::Cone;
    use crate::job::ToolSpec;
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(0.0, 0.0, 1.0)).unwrap();
    path.feed_to(dvec3(0.0, 0.0, -3.25), MoveRole::Plunge, 100.0)
        .unwrap();
    let spot: Cutter = Cone::new(6.35, 0.0, 45.0_f64.to_radians()).unwrap().into();
    let (met, _) = swept_by(spot, stock(0.05, |_| 0.0), &path, 1);
    let law = power::Law::of(Some(Material::of(MaterialKind::Steel))).unwrap();
    let beam = power::Beam::of(&ToolSpec {
        diameter: 12.7,
        ..ToolSpec::default()
    });
    let asked = power::Power::of(&path, &met, 1000, None, (law, beam)).unwrap();
    let f = 100.0 / 1000.0;
    // The chip as the reading gives it, at its largest.
    let lead = met.leads(1).flatten().fold(0.0, f64::max);
    let kc = law.kc(f / 2.0 * lead);
    let drill = |d: f64| kc * f * d * d / 8000.0;
    let most = asked.most_torque().unwrap();
    assert!(
        (most / drill(6.5) - 1.0).abs() < 0.02,
        "{most} against {} at lead {lead}",
        drill(6.5)
    );
    // The whole end would ask (12.7 / 6.5)² as much.
    let whole = power::torque(
        power::plunge_power(PI * 12.7 * 12.7 / 4.0, 100.0, kc),
        1000.0,
    );
    assert!((whole / drill(6.5) - (12.7_f64 / 6.5).powi(2)).abs() < 1e-9);
    assert!(whole > 3.5 * most, "{whole} against {most}");
    // By hand, at each lip's chip thinned by the point.
    let by_hand = law.kc(f / 2.0 * 45.0_f64.to_radians().sin()) * f * 6.5 * 6.5 / 8000.0;
    assert!((by_hand - 1.82).abs() < 0.01, "{by_hand}");
    assert!(
        (most / by_hand - 1.0).abs() < 0.02,
        "{most} against {by_hand}"
    );
    assert_eq!(asked.most_bend, None);
}

/// A point going straight down takes, at each lip, the feed along the normal
/// of its flank: `fz · sin κ`, κ half the point's angle, 0.857 `fz` for a
/// 118° drill and 0.707 `fz` for a 90° spot drill, as a tool maker's
/// drilling figures take it. Its apex is a point of the flank, not a flat of
/// its own: on the axis it reads as the flank does, wherever the axis falls
/// among the cells. An 8 mm drill sunk 5 mm, its whole point in, and a 12.7
/// mm spot drill sunk 3.25 mm, each at 100 mm/min and 1000 rev/min on two
/// lips into mild steel, ask what their end in the cut asks at that chip.
#[test]
fn a_points_plunge_takes_its_chip_along_the_flank() {
    use crate::cutter::tool::Cone;
    use crate::job::ToolSpec;
    let law = power::Law::of(Some(Material::of(MaterialKind::Steel))).unwrap();
    let fz = 100.0 / (1000.0 * 2.0);
    for (what, diameter, point, sunk) in [
        ("a 118° drill", 8.0, 118.0_f64, 5.0),
        ("a 90° spot drill", 12.7, 90.0, 3.25),
    ] {
        let kappa = (point / 2.0).to_radians();
        let tool: Cutter = Cone::new(diameter / 2.0, 0.0, kappa).unwrap().into();
        // Its axis on a cell's centre, and between cells.
        for at in [dvec2(0.0, 0.0), dvec2(0.013, 0.021)] {
            let s = stock(0.05, |_| 0.0);
            let read = sample(tool, &s, at.extend(-1.0), dvec3(0.0, 0.0, -1.0)).unwrap();
            assert!(
                (read.lead - kappa.sin()).abs() < 1e-9,
                "{what} at {at}: read {} against sin κ {}",
                read.lead,
                kappa.sin()
            );
            let mut path = Toolpath::new();
            path.rapid_to(at.extend(1.0)).unwrap();
            path.feed_to(at.extend(-sunk), MoveRole::Plunge, 100.0)
                .unwrap();
            let (met, _) = swept_by(tool, s, &path, 1);
            let beam = power::Beam::of(&ToolSpec {
                diameter,
                ..ToolSpec::default()
            });
            let asked = power::Power::of(&path, &met, 1000, None, (law, beam)).unwrap();
            let end = met.end_in_cut(f64::from(met.met(1).depth));
            let by_hand = power::plunge_power(end, 100.0, law.kc(fz * kappa.sin()));
            let most = asked.most.unwrap().value;
            // The chip is kept to a 255th of `fz`, and `kc` goes as its
            // −0.23rd power: a tenth of a percent.
            assert!(
                (most / by_hand - 1.0).abs() < 1e-3,
                "{what} at {at}: {most} kW against {by_hand} kW"
            );
        }
    }
    // A ball's bottom and a bull nose's flat are level: going straight down
    // they take the whole feed there, the largest chip either takes.
    let bull: Cutter = crate::cutter::tool::Bullnose::new(R, 1.0).unwrap().into();
    for (what, tool) in [("a ball", ball()), ("a bull nose", bull)] {
        for at in [dvec2(0.0, 0.0), dvec2(0.013, 0.021)] {
            let s = stock(0.05, |_| 0.0);
            let read = sample(tool, &s, at.extend(-1.0), dvec3(0.0, 0.0, -1.0)).unwrap();
            assert!(read.lead > 0.9999, "{what} at {at}: read {}", read.lead);
        }
    }
}

/// The first mill's maker's heaviest roughing of mild steel with a 1/4 in
/// four-flute tool, 0.76 mm wide, 3.8 mm deep, 1270 mm/min at 8000 rev/min
/// (decision 0083), is well inside what its spindle has and what camcraft
/// holds a roughing tool's bend to: `fz = 0.0397` mm, its arc 40.5°, the
/// mean chip 0.0134 mm, kc 4311 N/mm², 0.26 kW, 0.31 N·m against the 3.0
/// N·m its spindle has at 8000 rev/min, and, the tool three diameters out,
/// its flutes two, a bend of 0.009 mm.
#[test]
fn the_mills_own_chart_is_inside_the_limits() {
    use crate::job::{Machine, ToolSpec};
    let law = power::Law::of(Some(Material::of(MaterialKind::Steel))).unwrap();
    let d: f64 = 6.35;
    let fz = 1270.0 / (4.0 * 8000.0);
    let arc = (1.0 - 2.0 * 0.76 / d).acos();
    let p = power::power(0.76, 3.8, 1270.0, law.kc(power::mean_chip(fz, arc)));
    assert!((p - 0.2635).abs() < 0.0005, "{p}");
    let m = power::torque(p, 8000.0);
    let mill = Machine {
        max_rpm: Some(8000),
        power: Some(2.5),
        rated_rpm: Some(5030),
        ..Machine::default()
    };
    let has = mill.torque_at(8000.0).unwrap();
    assert!((has - 2.98).abs() < 0.01 && m < 0.11 * has, "{m} of {has}");
    let bend = power::Beam::of(&ToolSpec {
        diameter: d,
        ..ToolSpec::default()
    })
    .bend(power::force(m, d));
    assert!((bend - 0.0092).abs() < 0.0002, "{bend}");
    assert!(bend < power::ROUGHING_BEND);
}

/// The profile read many cells at a time is the profile read cell by cell, to
/// the bit: over rough ground with holes in it, by a ball, a bullnose, a
/// pointed and a tipped V-bit, going every way, from clear of the ground to
/// deep in it, over its edge as well.
#[test]
fn many_cells_at_once_read_as_each_does() {
    use crate::cutter::tool::{Bullnose, Cone};
    let rough = |p: DVec2| {
        if (p - dvec2(6.0, 3.0)).length() < 1.5 {
            return f64::NAN;
        }
        1.5 * (0.7 * p.x).sin() * (0.9 * p.y).cos() + 0.4 * (5.1 * p.x + 3.3 * p.y).sin()
    };
    let tools: [Cutter; 4] = [
        ball(),
        Bullnose::new(R, 1.0).unwrap().into(),
        Cone::new(R, 0.0, 0.8).unwrap().into(),
        Cone::new(R, 1.0, 0.5).unwrap().into(),
    ];
    let mut met = 0;
    for pitch in [0.11, 0.37] {
        let s = stock(pitch, rough);
        for tool in &tools {
            let rec = Recorder::new(tool, Some(2), &s).unwrap();
            for (k, z) in (0_u32..).zip([-3.0, -1.0, 0.0, 0.5, 1.2, 1.89, 3.0]) {
                for turn in 0..24 {
                    let a = f64::from(turn) * PI / 12.0;
                    let at = dvec2(1.37 * f64::from(turn) - 3.0, 0.83 * f64::from(k) + 0.013);
                    for rise in [0.0, 0.6, -0.6, -1.0e3] {
                        let dir = DVec2::from_angle(a).extend(rise).normalize();
                        let [many, each] = rec.both_profiles(&s, at.extend(z), dir);
                        assert_eq!(many, each, "{tool:?} at {at:?}, {z}, going {dir:?}");
                        met += u32::from(each.is_some());
                    }
                }
            }
        }
    }
    assert!(met > 1000, "met the ground {met} times");
}
