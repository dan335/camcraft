//! The scorecard against cases whose answer is known by construction
//! (decision 0069): a straight pass at the load and the full stepdown, the
//! same at half the depth, half the load wide, a full-width slot lap of a
//! known depth, a move through air, and the stock left on a slope, square to
//! it against as a height.

use std::f64::consts::FRAC_PI_2;

use camcraft_geom::mesh::TriMesh;
use camcraft_sim::stock::{CellRect, Stock};
use glam::{DVec2, DVec3, dvec2, dvec3};

use super::score::{
    BITE_CELLS, CUTS, Cut, Inputs, Scorecard, Target, WORKS, Work, raster_pitch, width,
};
use super::skin::{self, Skin};
use super::*;
use crate::cutter::allowance::{Allowance, EffectiveTool};
use crate::cutter::tool::{Cutter, Flat};
use crate::path::simadapt::sim_moves;
use crate::path::toolpath::{MoveRole, Toolpath};
use crate::strategy::adaptive::AdaptiveReport;

/// A 6 mm flat's radius, in millimetres.
const R: f64 = 3.0;
/// The load, a quarter of the tool, and the stepdown, in millimetres.
const LOAD: f64 = 1.5;
const STEPDOWN: f64 = 3.0;
/// The cutting feed, in mm/min.
const FEED: f64 = 1200.0;
/// Where the material starts along X, and where the pass starts and ends.
const BEGIN: f64 = -10.0;
const START: f64 = -20.0;
const END: f64 = 20.0;
/// The simulator's cell, in millimetres.
const PITCH: f64 = 0.05;

fn flat() -> Cutter {
    Flat::new(R).unwrap().into()
}

/// The target a quarter load and the full stepdown ask.
fn target() -> Target {
    let arc = (1.0 - LOAD / R).acos();
    Target {
        diameter: 2.0 * R,
        load: LOAD,
        stepdown: STEPDOWN,
        slab: STEPDOWN,
        feed: FEED,
        arc,
        limit: (1.0 - 2.0 * LOAD / R).clamp(-1.0, 1.0).acos(),
        tolerance: 0.05,
    }
}

/// A block 60 mm square round the origin, each cell as high as `height`
/// says at its centre.
fn stock(height: impl Fn(DVec2) -> f64) -> Stock {
    let mut s = Stock::block(dvec2(-30.0, -30.0), dvec2(30.0, 30.0), 10.0, -40.0, PITCH).unwrap();
    let field = s.top();
    let (nx, ny) = (field.nx(), field.ny());
    let cells: Vec<f32> = (0..ny)
        .flat_map(|iy| (0..nx).map(move |ix| (ix, iy)))
        .map(|(ix, iy)| height(s.top().position(ix, iy).unwrap()) as f32)
        .collect();
    s.write_cells(CellRect::all(nx, ny), &cells);
    s
}

/// A flat tool's pass along X at the level `-STEPDOWN`, from `START` to `END`.
fn pass() -> Toolpath {
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(START, 0.0, -STEPDOWN)).unwrap();
    path.feed_to(dvec3(END, 0.0, -STEPDOWN), MoveRole::Cut, FEED)
        .unwrap();
    path
}

/// What `path` comes to in `s`: what its tool met, its chips and its card.
fn scored(mut s: Stock, path: &Toolpath) -> (Engagement, Chips, Scorecard) {
    let tool = EffectiveTool::of(&flat(), Allowance::none()).unwrap();
    let mut rec = Recorder::new(&flat(), Some(2), &s).unwrap();
    let mut read = Reading::new(Some(&mut rec), path.moves(), 0);
    s.sweep_watched(&sim_moves(path), &tool, &mut read);
    let met = rec.finish();
    let chips = Chips::of(path, &met, 18000, None, (None, None)).unwrap();
    let asked = sense::seconds_of(path, None);
    let report = AdaptiveReport::default();
    let inputs = Inputs {
        target: target(),
        report: &report,
        fine: None,
        pitch: PITCH,
        asked: &asked,
        machine: None,
        planned: None,
        chips: Some(&chips),
        skin: None,
    };
    let card = Scorecard::of(path, &met, &inputs);
    (met, chips, card)
}

/// The material a pass along X takes where the material stands `depth` deep
/// beyond `y > R − wide` from `BEGIN` on: the band to the pass's end, and the
/// half of the circle's segment beyond it, in cubic millimetres.
fn taken(wide: f64, depth: f64) -> f64 {
    let d = R - wide;
    let segment = R * R * (d / R).acos() - d * (R * R - d * d).sqrt();
    (wide * (END - BEGIN) + segment / 2.0) * depth
}

/// How long the pass is fed through air before its side meets material
/// `wide` in: until its rim reaches `BEGIN` where the material starts, in
/// seconds.
fn in_air(wide: f64) -> f64 {
    let d = R - wide;
    let reach = (R * R - d * d).sqrt();
    (BEGIN - reach - START) / FEED * 60.0
}

fn within(a: f64, b: f64, share: f64) -> bool {
    (a - b).abs() <= share * b.abs()
}

/// A straight pass at exactly the load and the full stepdown takes the
/// target removal rate: its time in material is all at the target, its
/// cross-section the target's, and its efficiency one less the time it is
/// fed through air before it meets the material.
#[test]
fn a_pass_at_the_load_and_the_stepdown_is_at_the_target() {
    let (_, _, card) = scored(
        stock(|p| {
            if p.y > R - LOAD && p.x > BEGIN {
                0.0
            } else {
                -STEPDOWN
            }
        }),
        &pass(),
    );
    let t = target();
    let all = (END - START) / FEED * 60.0;
    let air = in_air(LOAD);
    let expected = taken(LOAD, STEPDOWN) / (t.rate() * all / 60.0);
    let e = card.efficiency(false).unwrap();
    eprintln!(
        "at the load: efficiency {e:.4} against {expected:.4}; removed {:.1} against {:.1}; \
         air {:.3} s against {air:.3}; section {:.3} of the target",
        card.removed,
        taken(LOAD, STEPDOWN),
        card.air,
        card.section_share()
    );
    assert!(within(e, expected, 0.02), "{e} against {expected}");
    assert!(within(card.removed, taken(LOAD, STEPDOWN), 0.02));
    assert!((card.air - air).abs() < 0.02, "{} against {air}", card.air);
    // Less its time in air, it is at the target.
    let at = card.work[0].seconds;
    assert!(within(at, all - air, 0.01), "{at} against {}", all - air);
    assert!(card.work[1].seconds == 0.0 && card.work[2].seconds == 0.0);
    assert!(
        within(card.section_share(), 1.0, 0.03),
        "{}",
        card.section_share()
    );
    assert!(card.within_limit());
    assert!(
        within(card.arc.unwrap().value, t.arc, 0.06),
        "{:?}",
        card.arc
    );
    assert!(card.cuts[Cut::Full.index()].seconds > 0.99 * (all - air));
}

/// A pass at the load, half as wide as its limit, that ends in a move
/// shorter than a cell: whatever cells that move happens to be counted, it
/// is never told as over the limit, as it is not.
#[test]
fn a_pass_ending_in_less_than_a_cell_is_not_told_over_its_limit() {
    let t = target();
    let limit = t.limit_section() + PITCH * t.stepdown;
    let mut most = 0.0f64;
    for k in 0..24 {
        // One whole bite, then what is left of the way: a ninth of a cell
        // to most of one, its end elsewhere in a cell each time.
        let last = PITCH * (0.11 + 0.035 * f64::from(k));
        let whole = BITE_CELLS * PITCH * 1.001;
        let from = 1.0 + 0.0137 * f64::from(k);
        let mut path = Toolpath::new();
        path.rapid_to(dvec3(from, 0.0, -STEPDOWN)).unwrap();
        for x in [from + whole, from + whole + last] {
            path.feed_to(dvec3(x, 0.0, -STEPDOWN), MoveRole::Cut, FEED)
                .unwrap();
        }
        path.rapid_to(dvec3(from + whole + last, 0.0, 20.0))
            .unwrap();
        let (_, _, card) = scored(
            stock(|p| {
                let swept = p.x < from || p.distance(dvec2(from, 0.0)) <= R;
                if p.y <= R - LOAD || swept {
                    -STEPDOWN
                } else {
                    0.0
                }
            }),
            &path,
        );
        let section = card.section.unwrap().value;
        most = most.max(section / limit);
        assert_eq!(
            card.over_limit, 0,
            "a last move of {last:.4}: {section:.2} against {limit:.2}"
        );
    }
    eprintln!(
        "the most of the limit told {most:.3}, cut {:.3}",
        t.section() / limit
    );
}

/// A slot four cells long, twice as wide as the limit, is told as over it,
/// short as it is.
#[test]
fn a_slot_a_few_cells_long_is_told_over_the_limit() {
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(0.0, 0.0, -STEPDOWN)).unwrap();
    path.feed_to(dvec3(4.0 * PITCH, 0.0, -STEPDOWN), MoveRole::Cut, FEED)
        .unwrap();
    let (_, _, card) = scored(
        stock(|p| if p.length() <= R { -STEPDOWN } else { 0.0 }),
        &path,
    );
    assert_eq!(card.over_limit, 1, "{:?}", card.section);
    // Told no wider than it is.
    assert!(card.section.unwrap().value <= 2.0 * R * STEPDOWN * 1.001);
}

/// The same pass at half the stepdown takes half the target removal rate:
/// its efficiency is half, its time a quarter to three quarters of the
/// target, its cut half to full depth.
#[test]
fn a_pass_at_half_the_depth_is_half_as_efficient() {
    let half = STEPDOWN / 2.0;
    let (_, _, card) = scored(
        stock(|p| {
            if p.y > R - LOAD && p.x > BEGIN {
                -half
            } else {
                -STEPDOWN
            }
        }),
        &pass(),
    );
    let all = (END - START) / FEED * 60.0;
    let expected = taken(LOAD, half) / (target().rate() * all / 60.0);
    let e = card.efficiency(false).unwrap();
    eprintln!("half the depth: efficiency {e:.4} against {expected:.4}");
    assert!(within(e, expected, 0.02), "{e} against {expected}");
    assert!(card.work[0].seconds == 0.0 && card.work[1].seconds > 0.0);
    assert_eq!(Work::of(0.5), WORKS[1]);
    assert!(card.cuts[Cut::Half.index()].seconds > 0.0);
    assert!(
        within(card.section_share(), 0.5, 0.03),
        "{}",
        card.section_share()
    );
}

/// A pass half the load wide takes half the target removal rate, and its
/// chip is thinner by chip thinning's factor: `sin φ` at each width's arc,
/// `φ = acos(1 − ae/R)`.
#[test]
fn a_pass_half_the_load_wide_takes_a_thinner_chip() {
    let full = scored(
        stock(|p| {
            if p.y > R - LOAD && p.x > BEGIN {
                0.0
            } else {
                -STEPDOWN
            }
        }),
        &pass(),
    );
    let half = LOAD / 2.0;
    let narrow = scored(
        stock(|p| {
            if p.y > R - half && p.x > BEGIN {
                0.0
            } else {
                -STEPDOWN
            }
        }),
        &pass(),
    );
    let all = (END - START) / FEED * 60.0;
    let expected = taken(half, STEPDOWN) / (target().rate() * all / 60.0);
    let e = narrow.2.efficiency(false).unwrap();
    let thinning = |w: f64| (1.0 - w / R).acos().sin();
    let factor = thinning(half) / thinning(LOAD);
    let got = narrow.1.largest.unwrap().value / full.1.largest.unwrap().value;
    eprintln!(
        "half the load: efficiency {e:.4} against {expected:.4}; chip {got:.4} of the load's \
         against {factor:.4}"
    );
    assert!(within(e, expected, 0.03), "{e} against {expected}");
    assert!(within(got, factor, 0.03), "{got} against {factor}");
    // Each chip is under nine tenths of the chip asked: the side of a flat
    // cutter under half its width in never takes all of it.
    for (_, chips, card) in [&full, &narrow] {
        let c = card.chip;
        let all: f64 = c.iter().sum();
        assert!(c[1] > 0.95 * all, "{c:?}");
        assert!(chips.in_material() > 0.0);
    }
}

/// A full-width lap of a slot a millimetre deep cuts the tool's whole width
/// by its depth: a slot, its cross-section the diameter by the depth, its
/// rate that over the target's.
#[test]
fn a_full_width_lap_is_a_slot_of_its_depth() {
    let lap = 1.0;
    let (_, _, card) = scored(
        stock(|p| {
            if p.x > BEGIN {
                -STEPDOWN + lap
            } else {
                -STEPDOWN
            }
        }),
        &pass(),
    );
    let t = target();
    let section = 2.0 * R * lap;
    let got = card.section.unwrap().value;
    eprintln!("a lap {lap} deep: section {got:.3} against {section:.3}");
    assert!(within(got, section, 0.03), "{got} against {section}");
    let slot = card.cuts[Cut::Slot.index()].seconds;
    let in_material: f64 = card.cuts.iter().map(|c| c.seconds).sum();
    assert!(slot > 0.99 * in_material, "{:?}", card.cuts);
    let share = section / t.section();
    let hardest = card.hardest.unwrap().value;
    assert!(within(hardest, share, 0.03), "{hardest} against {share}");
    assert_eq!(CUTS[0], Cut::Slot);
    assert!(card.within_limit(), "{} under {}", got, t.limit_section());
}

/// A move through air removes nothing: its efficiency is nought and all its
/// time is in air.
#[test]
fn a_move_through_air_is_nought() {
    let (_, _, card) = scored(stock(|_| -STEPDOWN - 2.0), &pass());
    let all = (END - START) / FEED * 60.0;
    assert_eq!(card.efficiency(false), Some(0.0));
    assert!(within(card.air, all, 1e-9), "{}", card.air);
    assert!(card.work.iter().all(|w| w.seconds == 0.0));
    assert!(card.section.is_none());
}

/// The side of a flat cutter cutting at the load, read on a raster at the
/// cell its target asks, reads the arc within its share of the target's, at
/// loads from a fortieth of the tool to half of it: the derivation of the
/// cell, held to the reading itself.
#[test]
fn the_raster_holds_the_arc_to_its_share() {
    for share in [0.025, 0.1, 0.25, 0.4, 0.5] {
        let load = share * 2.0 * R;
        let arc = (1.0 - load / R).acos();
        let cell = raster_pitch(R, arc);
        let mut s = Stock::block(dvec2(-5.0, -5.0), dvec2(5.0, 5.0), 10.0, -40.0, cell).unwrap();
        let field = s.top();
        let (nx, ny) = (field.nx(), field.ny());
        let cells: Vec<f32> = (0..ny)
            .flat_map(|iy| (0..nx).map(move |ix| (ix, iy)))
            .map(|(ix, iy)| {
                let p = s.top().position(ix, iy).unwrap();
                if p.y > R - load {
                    0.0
                } else {
                    -STEPDOWN as f32
                }
            })
            .collect();
        s.write_cells(CellRect::all(nx, ny), &cells);
        let got = Recorder::new(&flat(), Some(2), &s)
            .unwrap()
            .sample(&s, dvec3(0.0, 0.0, -STEPDOWN), DVec3::X)
            .unwrap();
        let off = (got.arc - arc).abs() / arc;
        eprintln!(
            "a load {share} of the tool on a {cell:.4} mm raster: arc {:.2}° against {:.2}°, \
             {:+.1}%",
            got.arc.to_degrees(),
            arc.to_degrees(),
            100.0 * (got.arc - arc) / arc
        );
        assert!(off <= score::ARC_SHARE, "{share}: {off}");
        assert!(within(width(R, arc), load, 1e-12));
    }
    assert!(within(width(R, FRAC_PI_2), R, 1e-12));
    // An eighth of the load or so at a fortieth of the tool.
    let light = 0.025 * 2.0 * R;
    let cell = raster_pitch(R, (1.0 - light / R).acos());
    assert!((light / 9.0..light / 7.0).contains(&cell), "{cell}");
}

/// The slope `z = −x`, its normal `(1, 0, 1)/√2`, over a square 40 mm a side.
fn slope() -> TriMesh {
    let v = |x: f64, y: f64| dvec3(x, y, -x);
    TriMesh::new(
        vec![
            v(-20.0, -20.0),
            v(20.0, -20.0),
            v(20.0, 20.0),
            v(-20.0, 20.0),
        ],
        vec![[0, 1, 2], [0, 2, 3]],
    )
    .unwrap()
}

/// The stock left on a 45° slope, a millimetre thick square to it: read
/// square to the surface it is a millimetre everywhere, as a height √2.
#[test]
fn the_skin_on_a_slope_is_read_square_to_it() {
    let thick = 1.0;
    // The slope z = −x, its normal (1, 0, 1)/√2, over a square 20 mm a side.
    let v = |x: f64, y: f64| dvec3(x, y, -x);
    let part = TriMesh::new(
        vec![
            v(-10.0, -10.0),
            v(10.0, -10.0),
            v(10.0, 10.0),
            v(-10.0, 10.0),
        ],
        vec![[0, 1, 2], [0, 2, 3]],
    )
    .unwrap();
    let before = stock(|_| 20.0);
    let after = stock(|p| -p.x + thick * std::f64::consts::SQRT_2);
    let asked = skin::Asked {
        leave: (thick, thick),
        tolerance: 0.05,
        lowest: -20.0,
        reach: 10.0,
        spacing: 2.0 * PITCH,
    };
    let k = Skin::of(&part, &before, &after, &asked).unwrap();
    eprintln!("on a slope: {k:?}");
    for got in [k.least, k.median, k.most] {
        assert!((got - thick).abs() <= PITCH, "{k:?}");
    }
    assert!(
        (k.as_height - thick * std::f64::consts::SQRT_2).abs() <= 2.0 * PITCH,
        "{k:?}"
    );
    assert!(k.over < 0.01 && (k.asked - thick).abs() <= PITCH, "{k:?}");
    assert!(
        within(k.area, 400.0 * std::f64::consts::SQRT_2, 0.05),
        "{k:?}"
    );
    // Left half a millimetre more than asked, all of it is over.
    let thicker = stock(|p| -p.x + (thick + 0.5) * std::f64::consts::SQRT_2);
    let over = Skin::of(&part, &before, &thicker, &asked).unwrap();
    assert!(
        over.over > 0.95
            && (over.median - thick - 0.5).abs() <= PITCH
            && (over.excess - 0.5).abs() <= PITCH,
        "{over:?}"
    );
    let _ = DVec3::ZERO;
}

/// Over a void, the skin is what stands: the slope's millimetre, read square
/// to it, with a void half a millimetre tall lying on the part in every
/// column, reads no more than a cell or two, the ray out from the part
/// leaving the material at once; the same material with nothing beneath
/// reads its millimetre, as before.
#[test]
fn over_a_void_the_skin_is_what_stands() {
    use camcraft_sim::stock::UnderBuilder;
    let v = |x: f64, y: f64| dvec3(x, y, -x);
    let part = TriMesh::new(
        vec![
            v(-10.0, -10.0),
            v(10.0, -10.0),
            v(10.0, 10.0),
            v(-10.0, 10.0),
        ],
        vec![[0, 1, 2], [0, 2, 3]],
    )
    .unwrap();
    let before = stock(|_| 20.0);
    let after = stock(|p| -p.x + std::f64::consts::SQRT_2);
    let mut b = UnderBuilder::new(after.clone());
    let f = after.top();
    for iy in 0..f.ny() {
        for ix in 0..f.nx() {
            let x = f.position(ix, iy).unwrap().x;
            b.remove(ix, iy, (-x) as f32, (-x + 0.5) as f32);
        }
    }
    let carried = b.build().unwrap();
    assert!(carried.under().is_some());
    let asked = skin::Asked {
        leave: (1.0, 1.0),
        tolerance: 0.05,
        lowest: -20.0,
        reach: 10.0,
        spacing: 2.0 * PITCH,
    };
    let solid = Skin::of(&part, &before, &after, &asked).unwrap();
    assert!((solid.median - 1.0).abs() <= PITCH, "{solid:?}");
    let k = Skin::of(&part, &before, &carried, &asked).unwrap();
    assert!(k.median <= 2.0 * PITCH && k.least <= PITCH, "{k:?}");
    // As a height, where the face faces up: what stands above the part, the
    // millimetre's height less the void.
    let height = std::f64::consts::SQRT_2 - 0.5;
    assert!((k.as_height - height).abs() <= 2.0 * PITCH, "{k:?}");
}

/// The light load of the light pocket, a fortieth of the tool.
const LIGHT: f64 = 0.15;

/// A pocket's corner: the air the passes before left, the quadrant `x < 0`,
/// `y < 0`, its corner sharp, or rounded to the tool's radius as a pass
/// before it leaves it; the material everywhere else.
fn air(round: bool, p: DVec2) -> bool {
    let o = DVec2::splat(-R);
    p.x < 0.0 && p.y < 0.0 && (!round || p.x < o.x || p.y < o.y || p.distance(o) < R)
}

/// The next pass, a light load in from the air's edge: along `y = −(R − L)`
/// going +X, round the corner, then down `x = −(R − L)`; as points about
/// `step` apart.
fn corner_pass(round: bool, step: f64) -> Vec<DVec2> {
    let off = R - LIGHT;
    let mut pts = Vec::new();
    let along = |a: DVec2, b: DVec2, pts: &mut Vec<DVec2>| {
        let n = (a.distance(b) / step).ceil().max(1.0) as usize;
        for k in 1..=n {
            pts.push(a.lerp(b, k as f64 / n as f64));
        }
    };
    let start = dvec2(-10.0, -off);
    pts.push(start);
    if round {
        // Round the corner on a circle of the load's radius about the
        // rounded air's centre, clockwise from its top to its right.
        let o = DVec2::splat(-R);
        along(start, dvec2(o.x, -off), &mut pts);
        let n = 64;
        for k in 1..=n {
            let a = std::f64::consts::FRAC_PI_2 * (1.0 - k as f64 / n as f64);
            pts.push(o + LIGHT * dvec2(a.cos(), a.sin()));
        }
        along(dvec2(-off, o.y), dvec2(-off, -10.0), &mut pts);
    } else {
        let corner = dvec2(-off, -off);
        along(start, corner, &mut pts);
        along(corner, dvec2(-off, -10.0), &mut pts);
    }
    pts
}

/// The arc of the leading half of a flat's rim in material by geometry, at
/// `pts[i]` going to `pts[i + 1]`: each place round it, a hundredth of a
/// degree apart, just outside the rim, in the material as it stood, that no
/// place before it reached and some place after it does.
fn exact_arc(round: bool, pts: &[DVec2], i: usize) -> f64 {
    let (c, next) = (pts[i], pts[i + 1]);
    let dir = (next - c).normalize();
    let before: Vec<DVec2> = pts[..i].iter().rev().take(400).copied().collect();
    let after: Vec<DVec2> = pts[i + 1..].iter().take(400).copied().collect();
    let n = 18_000;
    let each = std::f64::consts::PI / f64::from(n);
    let mut inside = 0;
    for k in 0..n {
        let th = -FRAC_PI_2 + (f64::from(k) + 0.5) * each;
        let u = dvec2(
            dir.x * th.cos() - dir.y * th.sin(),
            dir.x * th.sin() + dir.y * th.cos(),
        );
        let p = c + (R + 1e-6) * u;
        if air(round, p) || before.iter().any(|q| q.distance(p) < R) {
            continue;
        }
        if after.iter().any(|q| q.distance(p) < R) {
            inside += 1;
        }
    }
    f64::from(inside) * each
}

/// The most arc along a light pass round a pocket's corner, sharp and
/// rounded, by geometry and as the reading reads it on finer rasters. The
/// corner's arc is real: 54° at a sharp corner and 91° at one rounded to the
/// tool, three and five times the load's 18°. The reading reads it short by a
/// share that does not shrink with the cell, as it reads the move at the
/// middle of half-cell steps and a cell beyond the rim, both a cell's share
/// of the way from the corner: at most the geometry's, and no less than three
/// quarters of it (decision 0069).
#[test]
fn an_inside_corner_reads_its_own_arc() {
    let target = (1.0 - LIGHT / R).acos();
    for round in [false, true] {
        let pts = corner_pass(round, 0.1);
        let fine = corner_pass(round, 0.005);
        let exact = (0..fine.len() - 1)
            .map(|i| exact_arc(round, &fine, i))
            .fold(0.0, f64::max);
        let mut path = Toolpath::new();
        path.rapid_to(pts[0].extend(-STEPDOWN)).unwrap();
        for p in &pts[1..] {
            path.feed_to(p.extend(-STEPDOWN), MoveRole::Cut, FEED)
                .unwrap();
        }
        for pitch in [0.0316, 0.0183, 0.0092] {
            let mut s =
                Stock::block(dvec2(-12.0, -12.0), dvec2(4.0, 4.0), 10.0, -40.0, pitch).unwrap();
            let field = s.top();
            let (nx, ny) = (field.nx(), field.ny());
            let cells: Vec<f32> = (0..ny)
                .flat_map(|iy| (0..nx).map(move |ix| (ix, iy)))
                .map(|(ix, iy)| {
                    if air(round, s.top().position(ix, iy).unwrap()) {
                        -STEPDOWN as f32
                    } else {
                        0.0
                    }
                })
                .collect();
            s.write_cells(CellRect::all(nx, ny), &cells);
            let tool = EffectiveTool::of(&flat(), Allowance::none()).unwrap();
            let mut rec = Recorder::new(&flat(), Some(2), &s).unwrap();
            let mut read = Reading::new(Some(&mut rec), path.moves(), 0);
            s.sweep_watched(&sim_moves(&path), &tool, &mut read);
            let met = rec.finish();
            let (at, most) = (1..path.len())
                .map(|i| (i, f64::from(met.met(i).arc)))
                .fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
            eprintln!(
                "CORNER {} raster {pitch}: most {:.1}° at {:?}; by geometry {:.1}°; target {:.1}°",
                if round { "rounded" } else { "sharp" },
                most.to_degrees(),
                path.moves()[at].to.truncate(),
                exact.to_degrees(),
                target.to_degrees()
            );
            assert!(
                most <= exact + 1e-2 && most >= 0.75 * exact,
                "{round} {pitch}: {most} against {exact}"
            );
            assert!(exact > 2.9 * target, "{exact}");
        }
    }
}

/// Radial stock 1 mm and axial 0.5 on the 45° slope: the operation cuts with
/// its tool grown by a disc 0.5 across grown by a ball of 0.5, which stands
/// out from the slope along its normal `0.5 · sin 45° + 0.5 = 0.854` mm, by
/// hand. Left exactly that, the skin reads it as asked and nothing past it;
/// a blend of the two by the normal's upward share would ask 0.75.
#[test]
fn the_skin_asks_the_envelope_where_radial_and_axial_differ() {
    let part = slope();
    let asked_by_hand = 0.5 * std::f64::consts::FRAC_1_SQRT_2 + 0.5;
    let before = stock(|_| 40.0);
    let after = stock(|p| -p.x + asked_by_hand * std::f64::consts::SQRT_2);
    let asked = skin::Asked {
        leave: (1.0, 0.5),
        tolerance: 0.05,
        lowest: -40.0,
        reach: 10.0,
        spacing: 2.0 * PITCH,
    };
    let k = Skin::of(&part, &before, &after, &asked).unwrap();
    eprintln!("radial 1, axial 0.5: {k:?}");
    assert!((k.asked - asked_by_hand).abs() <= PITCH, "{k:?}");
    assert!((k.median - asked_by_hand).abs() <= PITCH, "{k:?}");
    assert!(k.over < 0.03, "{k:?}");
}

/// A pocket's wall standing on its floor, 0.5 mm of stock asked on each and
/// left exactly as the operation's envelope has it: the wall's foot, under
/// the floor's own stock, reads nothing past what was asked though its ray
/// out runs through the floor's stock as far as it is followed. A wall left
/// a millimetre thick leaves, on the floor under its outer half millimetre,
/// the wall's height and the floor's stock: 5 mm past the 0.5 asked there.
#[test]
fn a_walls_foot_under_its_floors_stock_has_no_excess() {
    // A floor at Z0 for x < 0, a wall at x = 0 facing −X up to Z5, a top at
    // Z5 beyond: each face's corners wound so its normal points out.
    let part = TriMesh::new(
        vec![
            dvec3(-10.0, -10.0, 0.0),
            dvec3(0.0, -10.0, 0.0),
            dvec3(0.0, 10.0, 0.0),
            dvec3(-10.0, 10.0, 0.0),
            dvec3(0.0, -10.0, 5.0),
            dvec3(10.0, -10.0, 5.0),
            dvec3(10.0, 10.0, 5.0),
            dvec3(0.0, 10.0, 5.0),
        ],
        vec![
            [0, 1, 2],
            [0, 2, 3],
            [1, 7, 2],
            [1, 4, 7],
            [4, 5, 6],
            [4, 6, 7],
        ],
    )
    .unwrap();
    let leave = 0.5;
    let before = stock(|_| 20.0);
    // The envelope of a step grown by a ball of 0.5: the floor raised, the
    // wall moved out, the top raised with its edge rounded.
    let enveloped = stock(|p| {
        if p.x < -leave {
            leave
        } else if p.x < 0.0 {
            5.0 + (leave * leave - p.x * p.x).max(0.0).sqrt()
        } else {
            5.0 + leave
        }
    });
    let asked = skin::Asked {
        leave: (leave, leave),
        tolerance: 0.05,
        lowest: leave,
        reach: 10.0,
        spacing: 2.0 * PITCH,
    };
    let k = Skin::of(&part, &before, &enveloped, &asked).unwrap();
    eprintln!("a wall's foot: {k:?}");
    assert!(
        k.over < 0.02 && k.excess <= 2.0 * PITCH && k.beyond == 0.0,
        "{k:?}"
    );
    let thick = stock(|p| if p.x < -1.0 { leave } else { 5.0 + leave });
    let t = Skin::of(&part, &before, &thick, &asked).unwrap();
    eprintln!("a wall left a millimetre: {t:?}");
    assert!(
        (t.excess - 5.0).abs() <= 2.0 * PITCH && t.over > 0.15,
        "{t:?}"
    );
}

/// The feed from the cut read back (decision 0070): a pass half the load wide
/// fed `g(L) / g(L/2)` faster, as the rule has it, takes the chip a pass at
/// the load takes at the feed set, its bite, and all its time in material is
/// "as set" against it; a pass at the load is not raised and takes its bite;
/// one twice the load wide is not raised and takes more, over. The raised
/// pass removes no more a minute than the pass at the load.
#[test]
fn a_thin_pass_fed_from_the_cut_takes_the_loads_chip() {
    use crate::strategy::adaptive::feed_from_cut;
    let g = |w: f64| side_lead((1.0 - w / R).acos());
    let fed = |w: f64| feed_from_cut(FEED, g(LOAD), g(w));
    let band = |w: f64, feed: f64| {
        let mut path = Toolpath::new();
        path.rapid_to(dvec3(START, 0.0, -STEPDOWN)).unwrap();
        path.feed_to(dvec3(END, 0.0, -STEPDOWN), MoveRole::Cut, feed)
            .unwrap();
        let (_, _, card) = scored(
            stock(|p| {
                if p.y > R - w && p.x > BEGIN {
                    0.0
                } else {
                    -STEPDOWN
                }
            }),
            &path,
        );
        card
    };
    let half = LOAD / 2.0;
    assert!((fed(half) / FEED - g(LOAD) / g(half)).abs() < 1e-12);
    assert_eq!(fed(LOAD), FEED);
    assert_eq!(fed(2.0 * LOAD), FEED);
    let bite_share = |c: &Scorecard, k: usize| {
        let all: f64 = c.bite.iter().sum();
        c.bite[k] / all
    };
    let raised = band(half, fed(half));
    let at_load = band(LOAD, fed(LOAD));
    let wide = band(2.0 * LOAD, fed(2.0 * LOAD));
    eprintln!(
        "fed from the cut: half the load {:.4} of the feed set, bite {:?}, raised {:?}; at the \
         load {:?}; twice it {:?}",
        fed(half) / FEED,
        raised.bite,
        raised.raised,
        at_load.bite,
        wide.bite
    );
    // As set: within a tenth of the bite, all of it.
    assert!(bite_share(&raised, 2) > 0.99, "{:?}", raised.bite);
    assert!(bite_share(&at_load, 2) > 0.99, "{:?}", at_load.bite);
    assert!(bite_share(&wide, 3) > 0.99, "{:?}", wide.bite);
    // Its time is the raised moves', and none of it over.
    let up: f64 = raised.raised.iter().sum();
    assert!(within(up, raised.bite.iter().sum(), 1e-9) && raised.raised[3] == 0.0);
    assert!(at_load.raised.iter().all(|s| *s == 0.0));
    // Against the chip load the feed set asks, it is the load's thinning, as a
    // pass at the load's is: half to nine tenths.
    let thinned: f64 = raised.chip.iter().sum();
    assert!(raised.chip[1] > 0.99 * thinned, "{:?}", raised.chip);
    // No more removed a minute than at the load: its efficiency is under the
    // pass at the load's.
    let (e, at) = (
        raised.efficiency(false).unwrap(),
        at_load.efficiency(false).unwrap(),
    );
    eprintln!("efficiency raised {e:.4}, at the load {at:.4}");
    assert!(e < at, "{e} against {at}");
    assert!((Scorecard::bite_of(&target()) - g(LOAD)).abs() < 1e-12);
}

/// A pass a twentieth of the load wide, fed from the cut almost four times
/// faster, read on rasters finer and finer: the chip it reads over the bite
/// comes down to the bite as the raster resolves the cut. Its width is under
/// the cell the target asks, which reads the material's edge to a cell, and
/// a sliver's arc, and so its chip, much wider than it is: what the reading
/// says of the thinnest raised cuts is the raster's, not the rule's.
#[test]
fn a_sliver_fed_from_the_cut_reads_its_bite_as_the_raster_resolves_it() {
    use crate::strategy::adaptive::feed_from_cut;
    let g = |w: f64| side_lead((1.0 - w / R).acos());
    let thin = LOAD / 20.0;
    let feed = feed_from_cut(FEED, g(LOAD), g(thin));
    let mut path = Toolpath::new();
    path.rapid_to(dvec3(START, 0.0, -STEPDOWN)).unwrap();
    path.feed_to(dvec3(END, 0.0, -STEPDOWN), MoveRole::Cut, feed)
        .unwrap();
    let read = |pitch: f64| {
        let mut s = Stock::block(dvec2(-24.0, -4.0), dvec2(24.0, 4.0), 10.0, -40.0, pitch).unwrap();
        let field = s.top();
        let (nx, ny) = (field.nx(), field.ny());
        let cells: Vec<f32> = (0..ny)
            .flat_map(|iy| (0..nx).map(move |ix| (ix, iy)))
            .map(|(ix, iy)| {
                let p = s.top().position(ix, iy).unwrap();
                if p.y > R - thin && p.x > BEGIN {
                    0.0
                } else {
                    -STEPDOWN as f32
                }
            })
            .collect();
        s.write_cells(CellRect::all(nx, ny), &cells);
        let tool = EffectiveTool::of(&flat(), Allowance::none()).unwrap();
        let mut rec = Recorder::new(&flat(), Some(2), &s).unwrap();
        let mut reading = Reading::new(Some(&mut rec), path.moves(), 0);
        s.sweep_watched(&sim_moves(&path), &tool, &mut reading);
        let met = rec.finish();
        // The most chip along the pass over the bite, at its feed.
        let most = met.leads(1).flatten().fold(0.0_f64, f64::max);
        most * feed / FEED / g(LOAD)
    };
    let got: Vec<(f64, f64)> = [0.05, 0.025, 0.0125, 0.00625]
        .into_iter()
        .map(|c| (c, read(c)))
        .collect();
    eprintln!(
        "a pass {thin} mm wide fed {:.3} of the feed set: its most chip over the bite by \
         raster {got:?}",
        feed / FEED
    );
    let (coarse, fine) = (got[0].1, got[3].1);
    assert!(coarse > score::AS_SET[2], "{got:?}");
    assert!((fine - 1.0).abs() < (coarse - 1.0).abs(), "{got:?}");
    assert!(fine < score::AS_SET[2], "{got:?}");
}
