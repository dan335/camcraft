use super::*;
use camcraft_geom::engagement::engaged;
use camcraft_toolpath::path::rate::{FeedNumbers, Speeds, feed_from_cut, mm_per_min};
use camcraft_toolpath::path::toolpath::Toolpath;
use glam::dvec2;

/// The feeds the tests' paths are written at.
const FEEDS: FeedNumbers = FeedNumbers {
    cut: 1000.0,
    finishing: 1000.0,
    plunge: 300.0,
    retract: 1000.0,
    ramp: 500.0,
    speeds: None,
};

/// A clearing's own path and report with its feeds written, as a run writes
/// them: at [`FEEDS`], on a machine that may go at `speeds` where given.
fn fed(
    (laid, mut report): (RatedPath, AdaptiveReport),
    speeds: Option<Speeds>,
) -> (Toolpath, AdaptiveReport) {
    let numbers = FeedNumbers { speeds, ..FEEDS };
    let written = laid.written(&numbers).unwrap();
    report.tell_feeds(&laid, &written, &numbers);
    (written, report)
}

/// A 6 mm tool at a tenth of its width, climbing with a clockwise spindle.
pub(super) fn params() -> AdaptiveParams {
    AdaptiveParams {
        stepdown: 6.0,
        optimal_load: 0.6,
        radial_stock: 0.0,
        feed_from_cut: false,
        machine_moves: false,
        top: 0.0,
        bottom: -6.0,
        tolerance: 0.01,
        climb_right: true,
        direction: CutDirection::Climb,
        helix_radius: 2.7,
        least_helix_radius: 0.675,
        stay_down: 30.0,
        stay_down_level: 1.0,
        stay_down_clearance: 0.0,
        lift_height: 0.0,
        slot_clearing: false,
        slot_stepdown: 2.0,
        ramp_angle: 2f64.to_radians(),
        ramp_stepdown: None,
        safe_distance: 2.0,
        flats: Vec::new(),
        fine_stepdown: None,
        min_flat_stepdown: 0.0,
        min_axial_engagement: 0.0,
        shallow: None,
        machine_cavities: true,
        min_cutting_radius: 0.0,
        by_area: false,
        before: Vec::new(),
        ignore_less_than: 0.0,
        smoothing: None,
        carried: None,
        watch: camcraft_toolpath::control::Watch::default(),
    }
}

pub(super) const R: f64 = 3.0;

/// One level cleared on its own, from nowhere in particular.
pub(super) fn clear_level(
    z: f64,
    allowed: &Region,
    uncut: &Region,
    p: &LevelParams,
) -> Result<LevelCut, StrategyError> {
    Clearing::cut_level(
        (z, z.max(0.0)),
        allowed,
        (None, level_stock(uncut, allowed, p).unwrap()),
        p,
        None,
        Approach::default(),
    )
}

pub(super) fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::rectangle(dvec2(x0, y0), dvec2(x1, y1))
}

/// The engagement of every step of a level's passes, measured on a raster of
/// the material, apart from the regions: each cell is cut when the tool's
/// centre passes within its radius, and a step's engagement is the share of
/// the circle round where it ends that lands on cells still standing. Steps
/// within `entry` of where a pass went down are left out, as a helix's start
/// is loaded as it may be.
struct Raster {
    lo: DVec2,
    cell: f64,
    nx: usize,
    ny: usize,
    standing: Vec<bool>,
}

impl Raster {
    fn new(material: &Region, cell: f64) -> Self {
        let (lo, hi) = material.bounds().unwrap();
        let nx = ((hi.x - lo.x) / cell).ceil() as usize + 1;
        let ny = ((hi.y - lo.y) / cell).ceil() as usize + 1;
        let mut standing = vec![false; nx * ny];
        for j in 0..ny {
            for i in 0..nx {
                standing[j * nx + i] = material.contains(Self::centre_of(lo, cell, i, j));
            }
        }
        Self {
            lo,
            cell,
            nx,
            ny,
            standing,
        }
    }

    fn centre_of(lo: DVec2, cell: f64, i: usize, j: usize) -> DVec2 {
        lo + dvec2((i as f64 + 0.5) * cell, (j as f64 + 0.5) * cell)
    }

    fn at(&self, p: DVec2) -> bool {
        let q = (p - self.lo) / self.cell;
        if q.x < 0.0 || q.y < 0.0 {
            return false;
        }
        let (i, j) = (q.x as usize, q.y as usize);
        i < self.nx && j < self.ny && self.standing[j * self.nx + i]
    }

    /// Cut along the segment `a`–`b`.
    fn sweep(&mut self, a: DVec2, b: DVec2, r: f64) {
        let lo = ((a.min(b) - DVec2::splat(r) - self.lo) / self.cell).floor();
        let hi = ((a.max(b) + DVec2::splat(r) - self.lo) / self.cell).ceil();
        let (i0, j0) = (lo.x.max(0.0) as usize, lo.y.max(0.0) as usize);
        let (i1, j1) = (
            (hi.x.max(0.0) as usize).min(self.nx),
            (hi.y.max(0.0) as usize).min(self.ny),
        );
        for j in j0..j1 {
            for i in i0..i1 {
                let c = Self::centre_of(self.lo, self.cell, i, j);
                if camcraft_geom::engagement::segment_distance2(c, a, b) <= r * r {
                    self.standing[j * self.nx + i] = false;
                }
            }
        }
    }

    /// The angle of the circle about `c` on standing cells.
    fn engagement(&self, c: DVec2, r: f64) -> f64 {
        self.engagement_past(c, r, c)
    }

    /// The angle of the circle about `c` on standing cells that a step from
    /// `from` cuts: the half of it ahead, and all of it where the step goes
    /// nowhere. A point of the half behind, at an angle past a right one from
    /// the way the step goes, lies within `r` of the segment `from`–`c`: its
    /// foot is on the segment, `r` times the sine of that angle away, or
    /// past `from`, and then it is nearer `from` than `c`. The tool stood on
    /// it already. A point of the half ahead lies just `r` from the segment,
    /// nearest it at `c`: the step has not cut there.
    fn engagement_past(&self, c: DVec2, r: f64, from: DVec2) -> f64 {
        let n = 720;
        let way = c - from;
        let hits = (0..n)
            .map(|k| DVec2::from_angle(TAU * (k as f64 + 0.5) / n as f64))
            .filter(|d| way.dot(*d) >= 0.0 && self.at(c + *d * r))
            .count();
        TAU * hits as f64 / n as f64
    }

    fn left(&self) -> usize {
        self.standing.iter().filter(|s| **s).count()
    }
}

/// The largest engagement any step of `cut` takes, away from its entries, and
/// the mean over the steps that cut: measured by the raster, from `material`.
fn measured(cut: &LevelCut, material: &Region, target: f64) -> (f64, f64, Raster) {
    let mut raster = Raster::new(material, 0.02);
    for &(c, r) in &cut.helixes {
        // What the helix cut going down.
        let n = 256;
        for k in 0..n {
            let a = c + DVec2::from_angle(TAU * k as f64 / n as f64) * r;
            let b = c + DVec2::from_angle(TAU * (k + 1) as f64 / n as f64) * r;
            raster.sweep(a, b, R);
        }
    }
    let mut most: f64 = 0.0;
    let mut sum = 0.0;
    let mut cutting = 0;
    let mut at: Option<DVec2> = None;
    for Pass { arrive, points, .. } in &cut.passes {
        // What a ramp, or a slot along an area's middle, cut going down.
        if let Arrive::Ramp { way, .. } = arrive {
            for w in way.windows(2) {
                raster.sweep(w[0], w[1], R);
            }
        }
        if let (Arrive::Stay { via }, Some(a), Some(&b)) = (arrive, at, points.first()) {
            // A link at the level only grazes the material: nowhere along it does
            // the tool take more than a pass would.
            let way: Vec<DVec2> = std::iter::once(a)
                .chain(via.iter().copied())
                .chain(std::iter::once(b))
                .collect();
            for leg in way.windows(2) {
                let (a, b) = (leg[0], leg[1]);
                let n = (a.distance(b) / 0.1).ceil().max(1.0) as usize;
                // From where the tool is: what it touches there, as at the
                // end of a slot short of a corner, it does not take.
                for k in 1..=n {
                    let c = a.lerp(b, k as f64 / n as f64);
                    let e = raster.engagement(c, R);
                    assert!(
                        e <= target + 0.12,
                        "a stay-down link from {a} to {b} takes {e} rad of material at {c}"
                    );
                }
                raster.sweep(a, b, R);
            }
        }
        let entered = cut.helixes.iter().any(|(c, r)| {
            points
                .first()
                .is_some_and(|p| (p.distance(*c) - r).abs() < 1e-6)
        });
        let mut run = 0.0;
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            // Ahead of the step only: the circle's back half is its own sweep.
            let e = raster.engagement_past(b, R, a);
            run += a.distance(b);
            raster.sweep(a, b, R);
            if entered && run < 2.0 * R {
                continue;
            }
            most = most.max(e);
            if e > 0.05 {
                sum += e;
                cutting += 1;
            }
        }
        at = points.last().copied();
    }
    (most, sum / cutting.max(1) as f64, raster)
}

#[test]
fn an_open_block_is_cleared_at_the_load_asked_for() {
    let p = params();
    let level = LevelParams::new(&p, R);
    let block = rect(0.0, 0.0, 40.0, 25.0);
    // Room round it for the tool to start outside.
    let allowed = rect(-8.0, -8.0, 48.0, 33.0);
    let cut = clear_level(-6.0, &allowed, &block, &level).unwrap();
    assert!(!cut.passes.is_empty());
    assert!(cut.helixes.is_empty(), "went down into an open block");
    assert!(cut.left < 1.0, "left {} mm2", cut.left);
    let (most, mean, raster) = measured(&cut, &block, level.target);
    assert!(
        most <= level.limit + 0.12,
        "a step took {most} rad, over the limit {}",
        level.limit
    );
    assert!(
        (mean - level.target).abs() < 0.2 * level.target,
        "mean engagement {mean} rad against {} asked for",
        level.target
    );
    // Everything the raster still has standing is a sliver.
    assert!(raster.left() * 4 < 400 * 10, "{} cells left", raster.left());
}

#[test]
fn a_closed_pocket_is_entered_down_a_helix_and_cleared() {
    let p = params();
    let level = LevelParams::new(&p, R);
    let block = rect(-10.0, -10.0, 60.0, 50.0);
    // The tool kept to a pocket well inside the block.
    let allowed = rect(3.0, 3.0, 37.0, 27.0);
    let cut = clear_level(-6.0, &allowed, &block, &level).unwrap();
    assert_eq!(cut.helixes.len(), 1, "{:?}", cut.helixes);
    let (c, r) = cut.helixes[0];
    assert!((r - 2.7).abs() < 1e-9);
    assert!(allowed.offset(-r, 1e-3).contains(c));
    let reachable = block.intersection(&allowed.offset(R, 1e-3)).unwrap();
    assert!(
        cut.left < 1.0,
        "left {} of {} mm2",
        cut.left,
        reachable.area()
    );
    let (most, mean, _) = measured(&cut, &reachable, level.target);
    assert!(most <= level.limit + 0.12, "a step took {most} rad");
    assert!(mean > 0.6 * level.target, "mean engagement {mean}");
    // Every pass kept the tool's centre where it may be.
    for Pass { points, .. } in &cut.passes {
        for w in points.windows(2) {
            assert!(allowed.offset(1e-6, 1e-4).contains_segment(w[0], w[1]));
        }
    }
}

/// A closed pocket entered down a helix wider than the tool: the core its
/// last turn leaves standing is cleared by the passes after it, never taken
/// as gone, so no step from the helix on takes more than the limit, measured
/// on a raster that leaves the core standing, and nothing is left.
#[test]
fn a_helix_wider_than_the_tool_leaves_a_core_the_passes_clear() {
    let mut p = params();
    p.helix_radius = 4.5;
    let level = LevelParams::new(&p, R);
    let block = rect(-10.0, -10.0, 60.0, 50.0);
    let allowed = rect(3.0, 3.0, 37.0, 27.0);
    let cut = clear_level(-6.0, &allowed, &block, &level).unwrap();
    assert_eq!(cut.helixes.len(), 1, "{:?}", cut.helixes);
    let (c, r) = cut.helixes[0];
    assert!((r - 4.5).abs() < 1e-9, "{r}");
    let reachable = block.intersection(&allowed.offset(R, 1e-3)).unwrap();
    let (most, _, raster) = measured(&cut, &reachable, level.target);
    assert!(most <= level.limit + 0.12, "a step took {most} rad");
    assert!(cut.left < 1.0, "left {}", cut.left);
    // The core is gone at the end, passes went through it: of all the
    // raster has standing, the slivers along the pocket's walls, none is
    // within what the helix's last turn swept round it.
    let near = (0..raster.ny)
        .flat_map(|j| (0..raster.nx).map(move |i| (i, j)))
        .filter(|&(i, j)| raster.standing[j * raster.nx + i])
        .map(|(i, j)| Raster::centre_of(raster.lo, raster.cell, i, j).distance(c))
        .fold(f64::INFINITY, f64::min);
    assert!(near > r + R, "stock stands {near} from the helix's middle");
}

/// What a move newly takes ([`LevelStock::area_along`]): nothing along a way
/// already cut, both its ends standing against stock, where the last sweep's
/// round end is the tool's own circle; and into stock of a known shape its
/// true area, that of the stock within the move's sweep and not within the
/// tool's disc where it starts, worked out by regions, within the error its
/// doc states for how the width changes there.
#[test]
fn a_move_takes_the_stock_it_meets_and_nothing_twice() {
    let level = LevelParams::new(&params(), R);
    let allowed = rect(-60.0, -60.0, 60.0, 60.0);
    let standing = |stock: &Region| level_stock(stock, &allowed, &level).unwrap();
    let h = level.longest;
    assert!((h - 0.2 * R).abs() < 1e-12, "{h}");

    // Again along a way cut into a block, straight, slanting, a step long
    // and many: nothing, there or back.
    let block = rect(-30.0, -30.0, 30.0, 30.0);
    for b in [
        dvec2(0.3, 0.0),
        dvec2(0.0, -7.0),
        dvec2(4.1, 2.7),
        dvec2(-19.0, 0.4),
    ] {
        let mut c = standing(&block);
        c.sweep(DVec2::ZERO, b, R);
        for (from, to) in [(DVec2::ZERO, b), (b, DVec2::ZERO)] {
            let way = (to - from).normalize();
            for end in [from, to] {
                assert!(c.arcs(end, R, None).angle() > 1.0, "{end} is against stock");
            }
            assert!(
                c.arcs(to, R, Some(way)).width(way, R) > 5.9,
                "it ends against it"
            );
            let again = c.area_along(from, to, R, h);
            assert!(again < 1e-7, "{from} to {to} again takes {again}");
        }
    }

    // Stock, a way cut before if any, the move, and the most it is out by.
    let wedge = Region::union_of(&[Contour::new(vec![
        dvec2(5.0, 0.0),
        dvec2(25.0, -5.0),
        dvec2(25.0, 5.0),
    ])
    .unwrap()])
    .unwrap();
    let (jump, kink, root) = (2.0 / 9.0, 0.0175, 0.063);
    let x = |x: f64| dvec2(x, 0.0);
    let cases = [
        // A strip 1.2 wide along the way: the same width all along.
        (
            "a strip",
            rect(0.0, 1.0, 40.0, 2.2),
            None,
            (x(10.0), x(17.3)),
            0.0,
        ),
        // Onto a wedge's point: the width's slope turns once, by twice the
        // wedge's.
        ("a wedge", wedge, None, (x(0.0), x(9.0)), kink * 0.5 * h * h),
        // Onto a flat face: from nothing as 2 √(2 R s).
        (
            "a face",
            rect(5.0, -20.0, 40.0, 20.0),
            None,
            (x(0.0), x(4.3)),
            root * 2.0 * (2.0 * R).sqrt() * h.powf(1.5),
        ),
        // On past the end of a slot cut before: from nothing to the whole
        // tool at once.
        (
            "past a slot's end",
            rect(-20.0, -20.0, 40.0, 20.0),
            Some((x(0.0), x(5.0))),
            (x(1.0), x(8.0)),
            jump * 2.0 * R * h,
        ),
    ];
    for (name, stock, cut, (a, b), out_by) in cases {
        let mut c = standing(&stock);
        let mut stands = stock.clone();
        let swept = |line: Vec<DVec2>| Region::around_polylines(&[line], R, 1e-4);
        if let Some((p, q)) = cut {
            c.sweep(p, q, R);
            stands = stands.difference(&swept(vec![p, q])).unwrap();
        }
        let takes = |line| stands.intersection(&swept(line)).unwrap().area();
        let truth = takes(vec![a, b]) - takes(vec![a]);
        let got = c.area_along(a, b, R, h);
        eprintln!(
            "{name}: {got:.5} mm2 of {truth:.5}, out by {:.5}, at most {out_by:.5}",
            (got - truth).abs()
        );
        assert!(truth > 1.0, "{name}: {truth}");
        // The regions are drawn to a ten-thousandth.
        assert!(
            (got - truth).abs() <= out_by + 3e-3,
            "{name}: {got} of {truth}"
        );
    }
}

#[test]
fn an_island_is_cut_round_and_never_into() {
    let p = params();
    let level = LevelParams::new(&p, R);
    let block = rect(0.0, 0.0, 50.0, 40.0);
    let island = rect(20.0, 15.0, 30.0, 25.0);
    let allowed = rect(-8.0, -8.0, 58.0, 48.0)
        .difference(&island.offset(R, 1e-3))
        .unwrap();
    let cut = clear_level(-6.0, &allowed, &block.difference(&island).unwrap(), &level).unwrap();
    assert!(cut.left < 1.0, "left {}", cut.left);
    // Never nearer the island than the tool's radius, to Clipper's tick.
    let (lo, hi) = (dvec2(20.0, 15.0), dvec2(30.0, 25.0));
    for Pass { points, .. } in &cut.passes {
        for q in points {
            let d = (*q - q.clamp(lo, hi)).length();
            assert!(d >= R - 1e-4, "{q} is {d} from the island");
        }
    }
}

/// A closed slot too narrow for the least helix is ramped into along its
/// middle, never a helix smaller than the least; a hole too small even to
/// ramp along is left, and said.
#[test]
fn a_slot_too_narrow_for_a_helix_is_ramped_into_along_it() {
    let p = params();
    let level = LevelParams::new(&p, R);
    let block = rect(-10.0, -10.0, 60.0, 50.0);
    // A slot whose centre line is too narrow for the least helix, 0.675.
    let allowed = rect(10.0, 10.0, 30.0, 10.4);
    let cut = clear_level(-6.0, &allowed, &block, &level).unwrap();
    assert!(cut.helixes.is_empty(), "{:?}", cut.helixes);
    assert_eq!(cut.no_room, 0);
    let Some(Pass {
        arrive: Arrive::Ramp { way, .. },
        ..
    }) = cut.passes.first()
    else {
        panic!("{:?}", cut.passes.first());
    };
    // Along the slot, as long as the largest helix goes round, inside it.
    let length = camcraft_geom::contour::polyline_length(way);
    assert!((length - TAU * 2.7).abs() < 1e-6, "{length}");
    assert!(
        way.windows(2)
            .all(|w| allowed.offset(1e-6, 1e-4).contains_segment(w[0], w[1]))
    );
    assert!(cut.left < 1.0, "left {}", cut.left);

    // Down it no steeper than the ramp angle, then along it at the level,
    // ending where it started.
    let moves = ramped(way, -6.0, (0.0, 2.0), &p, p.ramp_stepdown);
    assert_eq!(moves.last(), Some(&way[0].extend(-6.0)));
    assert!((moves[0].z - 2.0).abs() < 1e-9);
    for w in moves.windows(2) {
        let (a, b) = (w[0], w[1]);
        let run = a.truncate().distance(b.truncate());
        assert!(b.z <= a.z + 1e-9, "{a} {b}");
        assert!(
            a.z - b.z <= run * p.ramp_angle.tan() + 1e-9,
            "{a} to {b} is steeper than the ramp"
        );
    }
    let level_run: f64 = moves
        .windows(2)
        .filter(|w| (w[0].z + 6.0).abs() < 1e-9 && (w[1].z + 6.0).abs() < 1e-9)
        .map(|w| w[0].distance(w[1]))
        .sum();
    assert!((level_run - length).abs() < 1e-6, "{level_run}");

    // Too small for a ramp no shorter than the least helix is across.
    let cut = clear_level(-6.0, &rect(10.0, 10.0, 10.4, 10.4), &block, &level).unwrap();
    assert!(cut.passes.is_empty());
    assert_eq!(cut.no_room, 1);
}

#[test]
fn cutting_both_ways_cuts_back_conventional_and_holds_the_load() {
    let mut p = params();
    p.direction = CutDirection::BothWays;
    let level = LevelParams::new(&p, R);
    let block = rect(0.0, 0.0, 40.0, 25.0);
    let allowed = rect(-8.0, -8.0, 48.0, 33.0);
    let both = clear_level(-6.0, &allowed, &block, &level).unwrap();
    assert!(both.left < 1.0, "left {}", both.left);
    let (most, _, _) = measured(&both, &block, level.target);
    assert!(most <= level.limit + 0.12, "a step took {most} rad");

    let climb = clear_level(-6.0, &allowed, &block, &LevelParams::new(&params(), R)).unwrap();
    let links = |c: &LevelCut| c.passes.iter().filter(|p| p.arrive == Arrive::Link).count();
    assert!(
        links(&both) <= links(&climb),
        "both ways linked {} times, climbing {}",
        links(&both),
        links(&climb)
    );
}

#[test]
fn clearing_is_the_same_every_time() {
    let p = params();
    let level = LevelParams::new(&p, R);
    let block = rect(0.0, 0.0, 30.0, 20.0);
    let allowed = rect(-8.0, -8.0, 38.0, 28.0)
        .difference(&rect(12.0, 8.0, 18.0, 12.0).offset(R, 1e-3))
        .unwrap();
    let a = clear_level(-6.0, &allowed, &block, &level).unwrap();
    let b = clear_level(-6.0, &allowed, &block, &level).unwrap();
    assert_eq!(a.passes, b.passes);
}

/// A block standing in a bigger one, its top a flat face between two levels:
/// the flat level over it clears down to the stock to leave above it.
#[test]
fn a_flat_face_between_levels_gets_a_level_of_its_own() {
    use camcraft_geom::synthetic;
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    let mesh = synthetic::cuboid(dvec3(0.0, 0.0, 0.0), dvec3(40.0, 20.0, 10.0));
    let flat = Flat::new(R).unwrap();
    let tool = EffectiveTool::new(&flat, Allowance::new(0.5, 0.5).unwrap()).unwrap();
    let mut reach = LevelReach::new(&mesh, &tool, 0.01).unwrap();
    let mut p = params();
    p.top = 14.0;
    p.bottom = 0.0;
    p.stepdown = 6.0;
    p.flats = flat_heights(&mesh, 0.01)
        .into_iter()
        .map(|z| z + 0.5)
        .collect();
    assert_eq!(p.flats, vec![10.5]);
    let area = rect(-20.0, -20.0, 60.0, 40.0);
    let stocks = [(dvec2(-10.0, -10.0), dvec2(50.0, 30.0), 14.0)];
    let cut = adaptive_rough(&mut reach, &area, &stocks, tool.base(), &p).unwrap();
    let (path, report) = fed(cut, None);
    assert_eq!(report.flat_levels, 1, "{report:?}");
    // Something cut at the flat level, over the top of the block.
    let over = path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut && (m.to.z - 10.5).abs() < 1e-9)
        .filter(|m| (5.0..35.0).contains(&m.to.x) && (5.0..15.0).contains(&m.to.y))
        .count();
    assert!(over > 0, "{report:?}");
}

/// A slope rising across the stock, roughed 6 mm a level: with a fine
/// stepdown, levels between cut the terraces the levels leave on it, and
/// nothing where the levels below have cleared already; without, none.
#[test]
fn a_fine_stepdown_cuts_the_terraces_on_a_slope() {
    use camcraft_geom::synthetic;
    use camcraft_job::tool_shape::Flat;
    // z = x / 2, from -10 at x = -20 to 10 at x = 20.
    let mesh = synthetic::inclined_plane(0.5, 0.0, 0.0, 20.0);
    let flat = Flat::new(R).unwrap();
    let rough = |fine: Option<f64>| {
        let tool = camcraft_toolpath::cutter::allowance::EffectiveTool::new(
            &flat,
            camcraft_toolpath::cutter::allowance::Allowance::new(0.0, 0.0).unwrap(),
        )
        .unwrap();
        let mut reach = LevelReach::new(&mesh, &tool, 0.01).unwrap();
        let mut p = params();
        p.top = 10.0;
        p.bottom = -10.0;
        p.stepdown = 6.0;
        p.fine_stepdown = fine;
        let area = rect(-30.0, -30.0, 30.0, 30.0);
        let stocks = [(dvec2(-20.0, -20.0), dvec2(20.0, 20.0), 10.0)];
        fed(
            adaptive_rough(&mut reach, &area, &stocks, tool.base(), &p).unwrap(),
            None,
        )
    };
    // 20 deep at no more than 6 a level: levels at 5, 0, -5 and -10, evenly;
    // fine ones evenly up from each to the next, none more than 2 mm apart:
    // three steps of 5/3 mm.
    let at = |path: &Toolpath, z: f64| -> Vec<f64> {
        path.moves()
            .iter()
            .filter(|m| m.role == MoveRole::Cut && (m.to.z - z).abs() < 1e-9)
            .map(|m| m.to.x)
            .collect()
    };
    let (plain, report) = rough(None);
    assert_eq!(report.fine_levels, 0);
    // At -10 the slope leaves nothing to cut.
    assert_eq!(cut_levels(&plain), [5.0, 0.0, -5.0]);
    let first = 5.0 / 3.0;
    assert!(at(&plain, first).is_empty());

    let (fine, report) = rough(Some(2.0));
    assert!(report.fine_levels > 0, "{report:?}");
    let xs = at(&fine, first);
    assert!(!xs.is_empty(), "the terrace between 0 and 5/3 is cut");
    // At 5/3 mm the slope stands at x = 10/3, and the level at 0 cleared up
    // to where it stands at 0, x = 0, less the tool: only the terrace
    // between, and the tool beside it, is left to cut.
    assert!(
        xs.iter().all(|&x| x > -2.0 * R - 0.5 && x < 2.0 * first),
        "{:?}",
        xs.iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)))
    );
}

/// A frame 60 by 20 with a divider down its middle, standing on a floor: two
/// pockets, 24 by 12 and 8 deep, side by side, the stock its outline.
fn two_pockets() -> TriMesh {
    use camcraft_geom::synthetic::cuboid;
    let parts = [
        cuboid(dvec3(0.0, 0.0, -10.0), dvec3(60.0, 20.0, -8.0)),
        cuboid(dvec3(0.0, 0.0, -8.0), dvec3(4.0, 20.0, 0.0)),
        cuboid(dvec3(56.0, 0.0, -8.0), dvec3(60.0, 20.0, 0.0)),
        cuboid(dvec3(4.0, 0.0, -8.0), dvec3(56.0, 4.0, 0.0)),
        cuboid(dvec3(4.0, 16.0, -8.0), dvec3(56.0, 20.0, 0.0)),
        cuboid(dvec3(28.0, 4.0, -8.0), dvec3(32.0, 16.0, 0.0)),
    ];
    let refs: Vec<&TriMesh> = parts.iter().collect();
    TriMesh::merged(&refs).unwrap()
}

/// The two pockets roughed 3 mm a level with a 6 mm flat, as `p` asks.
fn rough_pockets(p: &AdaptiveParams) -> (Toolpath, AdaptiveReport) {
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    let mesh = two_pockets();
    let flat = Flat::new(R).unwrap();
    let tool = EffectiveTool::new(&flat, Allowance::new(0.0, 0.0).unwrap()).unwrap();
    let mut reach = LevelReach::new(&mesh, &tool, 0.01).unwrap();
    let mut p = p.clone();
    p.top = 0.0;
    p.bottom = -8.0;
    p.stepdown = 3.0;
    let area = rect(-10.0, -10.0, 70.0, 30.0);
    let stocks = [(dvec2(0.0, 0.0), dvec2(60.0, 20.0), 0.0)];
    let cut = adaptive_rough(&mut reach, &area, &stocks, tool.base(), &p).unwrap();
    fed(cut, None)
}

/// Which pocket each cutting move is in, in order, each change once: 0 for the
/// first, 1 for the second.
fn pockets_in_order(path: &Toolpath) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for m in path.moves().iter().filter(|m| m.role == MoveRole::Cut) {
        let k = u8::from(m.to.x > 30.0);
        if out.last() != Some(&k) {
            out.push(k);
        }
    }
    out
}

/// By depth, each level goes round both pockets before the next down; by
/// area, one pocket is cleared all the way down before the other. The 8 mm
/// is not a whole number of 3 mm stepdowns: the levels share it evenly.
#[test]
fn by_area_each_pocket_is_cleared_all_the_way_down_first() {
    let (by_depth, report) = rough_pockets(&params());
    assert!(report.levels >= 3 && report.helixes >= 6, "{report:?}");
    assert!(
        pockets_in_order(&by_depth).len() > 2,
        "by depth went between them at every level"
    );
    let mut p = params();
    p.by_area = true;
    let (by_area, area_report) = rough_pockets(&p);
    assert_eq!(pockets_in_order(&by_area).len(), 2, "one, then the other");
    // The same passes, only in another order.
    assert_eq!(area_report.passes, report.passes);
    assert_eq!(area_report.helixes, report.helixes);
    // Each pocket from the top down.
    for k in [0u8, 1] {
        let zs: Vec<f64> = by_area
            .moves()
            .iter()
            .filter(|m| m.role == MoveRole::Cut && u8::from(m.to.x > 30.0) == k)
            .map(|m| m.to.z)
            .collect();
        assert!(zs.windows(2).all(|w| w[1] <= w[0] + 1e-9), "pocket {k}");
    }
    let third = 8.0 / 3.0;
    let even = [-third, -2.0 * third, -8.0];
    let zs = cut_levels(&by_area);
    assert_eq!(zs.len(), 3, "{zs:?}");
    assert!(
        zs.iter().zip(even).all(|(a, b)| (a - b).abs() < 1e-9),
        "{zs:?}"
    );
}

/// A surface over `lo`-`hi`, `n` cells a side, at the height `h` gives.
fn surface(lo: DVec2, hi: DVec2, n: u32, h: impl Fn(DVec2) -> f64) -> TriMesh {
    let mut v = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            let t = dvec2(f64::from(i), f64::from(j)) / f64::from(n);
            let p = lo + (hi - lo) * t;
            v.push(p.extend(h(p)));
        }
    }
    let k = |i: u32, j: u32| j * (n + 1) + i;
    let mut t = Vec::new();
    for j in 0..n {
        for i in 0..n {
            t.push([k(i, j), k(i + 1, j), k(i + 1, j + 1)]);
            t.push([k(i, j), k(i + 1, j + 1), k(i, j + 1)]);
        }
    }
    TriMesh::new(v, t).unwrap()
}

/// The height at `r` from a centre, along straight lines between `knots`,
/// each a distance out and a height, the last's beyond it.
fn profile(r: f64, knots: &[(f64, f64)]) -> f64 {
    for w in knots.windows(2) {
        let ((r0, z0), (r1, z1)) = (w[0], w[1]);
        if r <= r1 {
            return z0 + (z1 - z0) * ((r - r0) / (r1 - r0)).clamp(0.0, 1.0);
        }
    }
    knots.last().unwrap().1
}

/// `mesh` roughed with a 6 mm flat from 0 down to -8, 4 mm a level and
/// fine levels 1 mm apart, inside the stock `lo`-`hi`, as `p` asks.
fn rough_fine(
    mesh: &TriMesh,
    lo: DVec2,
    hi: DVec2,
    p: &AdaptiveParams,
) -> (Toolpath, AdaptiveReport) {
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    let flat = Flat::new(R).unwrap();
    let tool = EffectiveTool::new(&flat, Allowance::new(0.0, 0.0).unwrap()).unwrap();
    let mut reach = LevelReach::new(mesh, &tool, 0.01).unwrap();
    let mut p = p.clone();
    p.top = 0.0;
    p.bottom = -8.0;
    p.stepdown = 4.0;
    p.fine_stepdown = Some(1.0);
    let area = Region::rectangle(lo - DVec2::splat(10.0), hi + DVec2::splat(10.0));
    let stocks = [(lo, hi, 0.0)];
    let cut = adaptive_rough(&mut reach, &area, &stocks, tool.base(), &p).unwrap();
    fed(cut, p.machine_moves.then(|| router(4000.0)))
}

/// Which area each cutting move is in, by `area_of`, each change once, and
/// the levels each area's moves are at, in the order they are cut, each
/// change once.
fn areas_in_order(path: &Toolpath, area_of: impl Fn(DVec2) -> u8) -> (Vec<u8>, Vec<Vec<f64>>) {
    let mut order: Vec<u8> = Vec::new();
    let mut levels: Vec<Vec<f64>> = vec![Vec::new(); 2];
    for m in path.moves().iter().filter(|m| m.role == MoveRole::Cut) {
        let k = area_of(m.to.truncate());
        if order.last() != Some(&k) {
            order.push(k);
        }
        let zs = &mut levels[usize::from(k)];
        if zs.last().is_none_or(|z| (z - m.to.z).abs() > 1e-9) {
            zs.push(m.to.z);
        }
    }
    (order, levels)
}

/// Each slab's level and then its fine levels bottom up, the slabs from the
/// top: -4 and the three above it, then -8 and the three above it.
const SLAB_THEN_FINE: [f64; 8] = [-4.0, -3.0, -2.0, -1.0, -8.0, -7.0, -6.0, -5.0];

/// Two round pockets with drafted walls side by side, 8 deep, and a fine
/// stepdown: by area, each pocket is cut whole before the other, each slab's
/// level and then its fine levels up the wall from the bottom, then the next
/// slab down. The fine levels cut terraces outside where the tool may be at
/// their slab's level, and are still the pocket's.
#[test]
fn by_area_each_drafted_pocket_is_cut_slab_by_slab_with_its_fine_levels() {
    let centres = [dvec2(16.0, 16.0), dvec2(44.0, 16.0)];
    let knots = [(0.0, -8.0), (7.0, -8.0), (11.0, 0.0)];
    let mesh = surface(dvec2(0.0, 0.0), dvec2(60.0, 32.0), 120, |p| {
        centres
            .iter()
            .map(|c| profile(p.distance(*c), &knots))
            .fold(f64::INFINITY, f64::min)
    });
    let (lo, hi) = (dvec2(0.0, 0.0), dvec2(60.0, 32.0));
    let pocket = |p: DVec2| u8::from(p.x > 30.0);
    let (by_depth, report) = rough_fine(&mesh, lo, hi, &params());
    assert!(report.fine_levels >= 6, "{report:?}");
    assert!(areas_in_order(&by_depth, pocket).0.len() > 2);
    let mut p = params();
    p.by_area = true;
    // By area a level comes to each pocket where the tool last was in it,
    // so its passes there start elsewhere than by depth, and may be more or
    // fewer.
    let (path, area_report) = rough_fine(&mesh, lo, hi, &p);
    assert!(area_report.passes > 0, "{area_report:?}");
    let (order, levels) = areas_in_order(&path, pocket);
    assert_eq!(order.len(), 2, "one, then the other: {order:?}");
    for zs in &levels {
        assert_eq!(zs.len(), SLAB_THEN_FINE.len(), "{zs:?}");
        assert!(
            zs.iter()
                .zip(SLAB_THEN_FINE)
                .all(|(a, b)| (a - b).abs() < 1e-9),
            "{zs:?}"
        );
    }
}

/// A round pocket 8 deep in an island, and a channel as deep round the
/// island, their walls drafted: the channel's box holds the pocket whole.
fn island_in_a_channel() -> TriMesh {
    let centre = dvec2(32.0, 32.0);
    let knots = [
        (0.0, -8.0),
        (5.0, -8.0),
        (9.0, 0.0),
        (11.0, 0.0),
        (15.0, -8.0),
        (25.0, -8.0),
        (29.0, 0.0),
    ];
    surface(dvec2(0.0, 0.0), dvec2(64.0, 64.0), 128, |p| {
        profile(p.distance(centre), &knots)
    })
}

/// The pocket's fine levels cut terraces outside where the tool may be at
/// its slab's level, nearest the pocket but inside the channel's box: they
/// are the pocket's. By area, one is cut whole, slab by slab with its fine
/// levels, and then the other. On one core and on eight the program is the
/// same.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn by_area_a_pocket_inside_a_channel_is_cut_whole_apart_from_it() {
    let mesh = island_in_a_channel();
    let (lo, hi) = (dvec2(0.0, 0.0), dvec2(64.0, 64.0));
    let mut p = params();
    p.by_area = true;
    let (path, report) = rough_fine(&mesh, lo, hi, &p);
    assert!(report.fine_levels >= 6, "{report:?}");
    let area = |q: DVec2| u8::from(q.distance(dvec2(32.0, 32.0)) > 10.0);
    let (order, levels) = areas_in_order(&path, area);
    assert_eq!(
        order.len(),
        2,
        "the pocket and the channel, each whole: {order:?} {levels:?}"
    );
    for zs in &levels {
        assert_eq!(zs.len(), SLAB_THEN_FINE.len(), "{zs:?}");
        assert!(
            zs.iter()
                .zip(SLAB_THEN_FINE)
                .all(|(a, b)| (a - b).abs() < 1e-9),
            "{zs:?}"
        );
    }
    // The same on any number of cores.
    let on = |threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| rough_fine(&mesh, lo, hi, &p).0)
    };
    let (one, eight) = (on(1), on(8));
    assert_eq!(one.moves(), eight.moves());
    assert_eq!(one.moves(), path.moves());
    // Each of them steps up to its fine levels without lifting.
    assert_eq!(steps_up_lifted(&path, area), 0);
}

/// How many times `path` lifts, by a link, between a level and one above it
/// in the same area, by `area_of`.
fn steps_up_lifted(path: &Toolpath, area_of: impl Fn(DVec2) -> u8) -> usize {
    let mut last: Option<(f64, u8)> = None;
    let mut linked = false;
    let mut lifted = 0;
    for m in path.moves() {
        match m.role {
            MoveRole::Link => linked = true,
            MoveRole::Cut => {
                let here = (m.to.z, area_of(m.to.truncate()));
                if linked && last.is_some_and(|(z, a)| a == here.1 && here.0 > z + 1e-9) {
                    lifted += 1;
                }
                last = Some(here);
                linked = false;
            }
            _ => {}
        }
    }
    lifted
}

/// Up from each level to the next above it in the slab, a fine level up the
/// pockets' drafted walls, the tool rises beside where the level ended and
/// crosses at the new one through what is cleared, by depth or by area: it
/// never lifts out to step up.
#[test]
fn each_fine_level_is_risen_to_without_lifting() {
    let centres = [dvec2(16.0, 16.0), dvec2(44.0, 16.0)];
    let knots = [(0.0, -8.0), (7.0, -8.0), (11.0, 0.0)];
    let mesh = surface(dvec2(0.0, 0.0), dvec2(60.0, 32.0), 120, |p| {
        centres
            .iter()
            .map(|c| profile(p.distance(*c), &knots))
            .fold(f64::INFINITY, f64::min)
    });
    let (lo, hi) = (dvec2(0.0, 0.0), dvec2(60.0, 32.0));
    let pocket = |p: DVec2| u8::from(p.x > 30.0);
    for by_area in [false, true] {
        let mut p = params();
        p.by_area = by_area;
        let (path, report) = rough_fine(&mesh, lo, hi, &p);
        assert!(report.fine_levels >= 6, "{report:?}");
        assert_eq!(steps_up_lifted(&path, pocket), 0, "by area: {by_area}");
        // Rising, the tool goes straight up at the feed.
        let rises = path
            .moves()
            .windows(2)
            .filter(|w| {
                w[1].role == MoveRole::Transition
                    && w[1].to.z > w[0].to.z + 0.5
                    && w[1].to.truncate().distance(w[0].to.truncate()) < 1e-9
            })
            .count();
        assert!(rises >= 6, "by area: {by_area}: {rises} rises");
    }
}

/// Across a pocket far wider than the stay-down distance, climbing only, each
/// pass ends on the far side from where the next starts. The way back over
/// what the pass before cleared is no longer than lifting out of the pocket,
/// across and down again would be, so it is made staying down, however far:
/// once in, the tool never lifts. Nowhere along the way back does it take more
/// than a pass would.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_return_over_what_is_cleared_stays_down_however_far() {
    let p = params();
    let level = LevelParams::new(&p, R);
    let block = rect(-10.0, -10.0, 110.0, 50.0);
    let allowed = rect(3.0, 3.0, 97.0, 37.0);
    let cut = clear_level(-6.0, &allowed, &block, &level).unwrap();
    assert_eq!(cut.helixes.len(), 1);
    let lifts = cut
        .passes
        .iter()
        .skip(1)
        .filter(|p| p.arrive == Arrive::Link)
        .count();
    assert_eq!(lifts, 0, "{} passes", cut.passes.len());
    // Some of the way back is longer than the stay-down distance.
    let mut at: Option<DVec2> = None;
    let mut longest: f64 = 0.0;
    for Pass { arrive, points, .. } in &cut.passes {
        if let (Arrive::Stay { via }, Some(a), Some(&b)) = (arrive, at, points.first()) {
            let way: Vec<DVec2> = std::iter::once(a)
                .chain(via.iter().copied())
                .chain(std::iter::once(b))
                .collect();
            longest = longest.max(camcraft_geom::contour::polyline_length(&way));
        }
        at = points.last().copied();
    }
    assert!(longest > p.stay_down, "{longest}");
    let reachable = block.intersection(&allowed.offset(R, 1e-3)).unwrap();
    let (most, _, _) = measured(&cut, &reachable, level.target);
    assert!(most <= level.limit + 0.12, "a step took {most} rad");
}

/// Cut by area, a level comes to each area nearest where that area's own
/// last pass below ended, as the tool is there when it comes to the area,
/// not nearest where the level left the area before it.
#[test]
fn by_area_a_level_comes_to_each_area_where_it_was_last() {
    let p = params();
    let level = LevelParams::new(&p, R);
    let allowed = rect(-6.0, -6.0, 36.0, 26.0)
        .union(&rect(39.0, -6.0, 81.0, 26.0))
        .unwrap();
    let material = rect(0.0, 0.0, 30.0, 20.0)
        .union(&rect(45.0, 0.0, 75.0, 20.0))
        .unwrap();
    let (a, b) = (dvec2(-5.0, -5.0), dvec2(80.0, 25.0));
    let approach = || Approach {
        arrivals: vec![
            Arrival {
                at: a,
                after: (0, 0),
            },
            Arrival {
                at: b,
                after: (0, 1),
            },
        ],
        areas: Some(super::areas(&allowed)),
        level: 1,
    };
    let cut = Clearing::cut_level(
        (-6.0, 0.0),
        &allowed,
        (None, level_stock(&material, &allowed, &level).unwrap()),
        &level,
        Some(a),
        approach(),
    )
    .unwrap();
    let first_in_b = cut
        .passes
        .iter()
        .map(|p| p.points[0])
        .find(|q| q.x > 37.5)
        .unwrap();
    assert!(first_in_b.distance(b) < 12.0, "{first_in_b}");
    // Each comes up from there, rather than lifting.
    let rises = cut
        .passes
        .iter()
        .filter(|p| matches!(p.arrive, Arrive::Rise { .. }))
        .count();
    assert!(
        rises >= 2,
        "{:?}",
        cut.passes.iter().map(|p| &p.arrive).collect::<Vec<_>>()
    );
}

/// A level starts nearest where the tool is when it comes to it: given where
/// the tool is, an open block's first pass begins on the side nearest it, not
/// at the block's corner.
#[test]
fn a_level_starts_nearest_where_the_tool_is() {
    let p = params();
    let level = LevelParams::new(&p, R);
    let block = rect(0.0, 0.0, 60.0, 30.0);
    let allowed = rect(-8.0, -8.0, 68.0, 38.0);
    let start = |from: Option<DVec2>| {
        let cut = Clearing::cut_level(
            (-6.0, 0.0),
            &allowed,
            (None, level_stock(&block, &allowed, &level).unwrap()),
            &level,
            from,
            Approach::default(),
        )
        .unwrap();
        cut.passes[0].points[0]
    };
    let far = dvec2(70.0, 40.0);
    assert!(start(None).distance(dvec2(0.0, 0.0)) < start(None).distance(far));
    assert!(
        start(Some(far)).distance(far) < 15.0,
        "{}",
        start(Some(far))
    );
    // Slab after slab, each where the one above ended, the same on any
    // number of cores.
    let on = |threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| rough_slope(&params()).0)
    };
    assert_eq!(on(1).moves(), on(8).moves());
}

/// The most a pass's heading turns within the tool's radius along it, over
/// every stretch: a full turn or more is going round on the spot.
fn tightest_turn(points: &[DVec2]) -> f64 {
    let mut steps: Vec<(f64, f64)> = Vec::new();
    let (mut gone, mut turned) = (0.0, 0.0);
    for w in points.windows(3) {
        let (a, b, c) = (w[0], w[1], w[2]);
        let (u, v) = (b - a, c - b);
        turned += u.perp_dot(v).atan2(u.dot(v));
        gone += b.distance(c);
        steps.push((gone, turned));
    }
    let mut most: f64 = 0.0;
    for (i, &(g, t)) in steps.iter().enumerate() {
        for &(h, u) in &steps[i..] {
            if h - g > R {
                break;
            }
            most = most.max((u - t).abs());
        }
    }
    most
}

/// A ridge narrower than the optimal load, standing free where the tool may
/// go either side of it: no heading takes the load from it, so a pass turned
/// hard toward it at every step would go round on the spot. It is taken in a
/// bounded number of steps, and no pass turns round on the spot.
#[test]
fn a_ridge_narrower_than_the_load_is_taken_along_it_not_orbited() {
    let p = params();
    let level = LevelParams::new(&p, R);
    let ring = |r: f64| disc(DVec2::ZERO, r, 1e-3).unwrap();
    let ridge = Region::new(vec![ring(10.4), {
        let mut hole = ring(10.0).points().to_vec();
        hole.reverse();
        Contour::new(hole).unwrap()
    }]);
    assert!((ridge.area() - PI * (10.4f64.powi(2) - 100.0)).abs() < 0.1);
    let allowed = rect(-30.0, -30.0, 30.0, 30.0);
    let cut = clear_level(-6.0, &allowed, &ridge, &level).unwrap();
    assert!(cut.left < 0.5, "left {} mm2", cut.left);
    let points: usize = cut.passes.iter().map(|p| p.points.len()).sum();
    assert!(points < 20_000, "{points} points");
    for Pass { points, .. } in &cut.passes {
        let t = tightest_turn(points);
        assert!(t < TAU, "a pass turned {t} rad within the tool's radius");
    }
}

/// A rim on a wall, its top nearly level, a hair above where a fine level
/// counted up from the slab would fall: the rim has one level, its flat
/// level, and no other near it; the fine levels below it are spaced evenly
/// up to it. No pass at it goes round on the spot, and it takes a bounded
/// number of moves.
#[test]
fn a_nearly_level_rim_just_above_a_fine_level_is_one_level() {
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    let centre = dvec2(24.0, 24.0);
    // The rim rises a thousandth over its 2 mm: nearly level, one flat face,
    // whose highest is its level.
    let knots = [
        (0.0, -10.0),
        (6.0, -10.0),
        (8.0, -2.491),
        (10.0, -2.49),
        (12.0, -10.0),
    ];
    let mesh = surface(dvec2(0.0, 0.0), dvec2(48.0, 48.0), 96, |p| {
        profile(p.distance(centre), &knots)
    });
    let flat = Flat::new(R).unwrap();
    let tool = EffectiveTool::new(&flat, Allowance::new(0.0, 0.0).unwrap()).unwrap();
    let mut reach = LevelReach::new(&mesh, &tool, 0.01).unwrap();
    let mut p = params();
    p.top = 0.0;
    p.bottom = -10.0;
    p.stepdown = 10.0;
    p.fine_stepdown = Some(2.5);
    p.flats = flat_heights(&mesh, 0.01)
        .into_iter()
        .filter(|z| *z > -10.0 + 1e-6)
        .collect();
    assert_eq!(p.flats.len(), 1, "{:?}", p.flats);
    assert!((p.flats[0] + 2.49).abs() < 1e-3, "{:?}", p.flats);
    let area = rect(-10.0, -10.0, 58.0, 58.0);
    let stocks = [(dvec2(0.0, 0.0), dvec2(48.0, 48.0), 0.0)];
    let cut = adaptive_rough(&mut reach, &area, &stocks, tool.base(), &p).unwrap();
    let (path, report) = fed(cut, None);
    assert_eq!(report.flat_levels, 1, "{report:?}");
    let zs = cut_levels(&path);
    let rim = p.flats[0];
    assert!(
        zs.iter()
            .all(|z| (z - rim).abs() < 1e-9 || (z - rim).abs() > 1.0),
        "{zs:?}"
    );
    // Evenly up to the rim from the slab's level: 7.51 in four steps.
    let step = (rim + 10.0) / 4.0;
    for k in 1..4 {
        let z = -10.0 + step * f64::from(k);
        assert!(zs.iter().any(|l| (l - z).abs() < 1e-9), "{z}: {zs:?}");
    }
    let at_rim: Vec<DVec2> = path
        .moves()
        .iter()
        .filter(|m| (m.to.z - rim).abs() < 1e-9)
        .map(|m| m.to.truncate())
        .collect();
    assert!(!at_rim.is_empty());
    assert!(at_rim.len() < 20_000, "{} moves at the rim", at_rim.len());
    let mut pass: Vec<DVec2> = Vec::new();
    for m in path.moves() {
        if m.role == MoveRole::Cut && (m.to.z - rim).abs() < 1e-9 {
            pass.push(m.to.truncate());
        } else if !pass.is_empty() {
            assert!(tightest_turn(&pass) < TAU, "a pass at the rim orbits");
            pass.clear();
        }
    }
}

/// Not to machine cavities, pockets with no way in from the side are left,
/// and said to be.
#[test]
fn without_cavities_closed_pockets_are_left() {
    let mut p = params();
    p.machine_cavities = false;
    let (path, report) = rough_pockets(&p);
    assert_eq!(report.passes, 0, "{report:?}");
    assert_eq!(report.entries, 0, "{report:?}");
    assert!(report.cavities >= 3, "{report:?}");
    assert!(report.cavity_mm2 > 100.0, "{report:?}");
    assert!(
        report.left_mm2 < 1.0,
        "left as asked, not missed: {report:?}"
    );
    assert!(path.moves().iter().all(|m| m.role != MoveRole::Cut));

    // Open on every side, a block is still cleared.
    let level = LevelParams::new(&p, R);
    let block = rect(0.0, 0.0, 40.0, 25.0);
    let cut = clear_level(-6.0, &rect(-8.0, -8.0, 48.0, 33.0), &block, &level).unwrap();
    assert!(!cut.passes.is_empty() && !cut.cavities && cut.left < 1.0);
}

/// A minimum cutting radius rounds the corners of where the tool may be: it
/// never comes nearer an inside corner than the blend lets it.
#[test]
fn a_minimum_cutting_radius_keeps_out_of_the_corners() {
    let square = rect(0.0, 0.0, 20.0, 10.0);
    let round = blended(&square, 2.0, 1e-3).unwrap();
    // Nearest the corner: the blend's arc, 2(sqrt 2 - 1) from it.
    assert!(!round.contains(dvec2(0.3, 0.3)));
    assert!(round.contains(dvec2(0.9, 0.9)));
    assert!(round.contains(dvec2(10.0, 0.01)), "the sides are kept");
    assert!((square.area() - round.area() - 4.0 * (4.0 - PI)).abs() < 0.05);
    // Too narrow for it, nothing is left.
    assert!(
        blended(&rect(0.0, 0.0, 20.0, 3.0), 2.0, 1e-3)
            .unwrap()
            .is_empty()
    );

    let mut p = params();
    p.min_cutting_radius = 2.0;
    let (path, report) = rough_pockets(&p);
    assert!(report.passes > 0, "{report:?}");
    // Where the tool's centre may be in the first pocket: 7 to 25 by 7 to 13.
    let corners = [
        dvec2(7.0, 7.0),
        dvec2(25.0, 7.0),
        dvec2(7.0, 13.0),
        dvec2(25.0, 13.0),
    ];
    let nearest = path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut)
        .flat_map(|m| corners.map(|c| m.to.truncate().distance(c)))
        .fold(f64::INFINITY, f64::min);
    assert!(
        nearest > 2.0 * (2f64.sqrt() - 1.0) - 0.02,
        "came within {nearest} of a corner"
    );
}

/// Where the way straight between two passes runs through what stands, a
/// stay-down link goes round it, by the corners of what is clear, as short as
/// it can and no longer than the stay-down distance.
#[test]
fn a_stay_down_link_goes_round_what_stands_between() {
    let p = LevelParams::new(&params(), R);
    // Clear of the material: all of it but a block in the way, grown by the
    // tool.
    let block = rect(10.0, -5.0, 14.0, 5.0);
    let free = rect(-20.0, -20.0, 40.0, 20.0)
        .difference(&block.offset(R, 1e-3))
        .unwrap();
    let block_index = Indexed::of(&block);
    let clear = |a: DVec2, b: DVec2| steer::clear_of(&block_index, a, b, 0.9 * R);
    let (from, to) = (dvec2(0.0, 0.0), dvec2(24.0, 0.0));
    assert!(!clear(from, to));
    let via = clearing::route(&free, from, to, 60.0, &p, |_| true, clear).unwrap();
    assert!(!via.is_empty());
    let way: Vec<DVec2> = std::iter::once(from)
        .chain(via.iter().copied())
        .chain(std::iter::once(to))
        .collect();
    let length: f64 = way.windows(2).map(|w| w[0].distance(w[1])).sum();
    assert!(way.windows(2).all(|w| clear(w[0], w[1])));
    // Round the block's end, 5 + 3 from the line: about 2 x sqrt(12^2 + 8^2).
    assert!(length < 31.0, "{length}");
    // Too far round for the distance allowed, it lifts.
    assert!(clearing::route(&free, from, to, 26.0, &p, |_| true, clear).is_err());
}

/// Rest machining's material: what an earlier pass swept is gone at its level
/// and every level above, the tool's width at each; the levels below it keep
/// it; and what is left thinner than the stock to ignore is let be.
#[test]
fn rest_material_is_what_the_operations_before_left() {
    use camcraft_job::tool_shape::{Bullnose, Cutter};
    let stocks = [(dvec2(0.0, 0.0), dvec2(40.0, 20.0), 0.0)];
    // A 6 mm flat once along the middle at -6.
    let mut flat_path = Toolpath::new();
    flat_path.rapid_to(dvec3(-5.0, 10.0, 5.0)).unwrap();
    flat_path
        .feed_to(dvec3(-5.0, 10.0, -6.0), MoveRole::Plunge, 300.0)
        .unwrap();
    flat_path
        .feed_to(dvec3(45.0, 10.0, -6.0), MoveRole::Cut, 1000.0)
        .unwrap();
    let flat = Earlier {
        path: std::sync::Arc::new(flat_path),
        cutter: Cutter::Bullnose(Bullnose::new(R, 0.0).unwrap()),
    };
    let watch = camcraft_toolpath::control::Watch::default();
    let area_at = |left: &[(f64, Region)], z: f64| {
        left.iter()
            .find(|(at, _)| (*at - z).abs() < 1e-9)
            .unwrap()
            .1
            .area()
    };
    let left = rest::material_at(
        &stocks,
        &[-8.0, -6.0, -3.0],
        std::slice::from_ref(&flat),
        (0.0, 0.01),
        None,
        &watch,
    )
    .unwrap();
    assert!(
        (area_at(&left, -8.0) - 800.0).abs() < 0.5,
        "below it, untouched"
    );
    assert!((area_at(&left, -6.0) - 560.0).abs() < 0.5);
    assert!((area_at(&left, -3.0) - 560.0).abs() < 0.5);

    // A 6 mm ball the same way: at its tip it cuts nothing, and wider up it.
    let ball = Earlier {
        cutter: Cutter::Bullnose(Bullnose::new(R, R).unwrap()),
        ..flat.clone()
    };
    let left = rest::material_at(
        &stocks,
        &[-6.0, -5.0, -3.0],
        &[ball],
        (0.0, 0.01),
        None,
        &watch,
    )
    .unwrap();
    let w5 = (2.0 * R - 1.0f64).sqrt();
    assert!((area_at(&left, -6.0) - 800.0).abs() < 0.5);
    let cut5 = 800.0 - area_at(&left, -5.0);
    assert!(cut5 > 0.0 && cut5 <= 40.0 * 2.0 * w5 + 0.5, "{cut5}");
    assert!((area_at(&left, -3.0) - 560.0).abs() < 0.5);

    // A second pass 5.8 mm over leaves a strip 0.2 mm wide: ignored at 0.5.
    let mut twice = flat.clone();
    for x in [45.0, -5.0] {
        std::sync::Arc::make_mut(&mut twice.path)
            .feed_to(dvec3(x, 7.0 - 0.2 - R, -6.0), MoveRole::Cut, 1000.0)
            .unwrap();
    }
    let kept = rest::material_at(
        &stocks,
        &[-6.0],
        std::slice::from_ref(&twice),
        (0.0, 0.01),
        None,
        &watch,
    )
    .unwrap();
    let let_be = rest::material_at(&stocks, &[-6.0], &[twice], (0.5, 0.01), None, &watch).unwrap();
    let strip = area_at(&kept, -6.0) - area_at(&let_be, -6.0);
    assert!((strip - 40.0 * 0.2).abs() < 0.5, "{strip}");
}

/// Peaks are where nothing within the tool's width stands higher, on a face
/// that faces up: a sphere's top, a block's top, a slope's top edge; never
/// its bottom.
#[test]
fn peaks_are_where_nothing_near_stands_higher() {
    use camcraft_geom::synthetic;
    let sphere = synthetic::uv_sphere(10.0, 16, 32);
    assert_eq!(peak_heights(&sphere, 0.01, R), vec![10.0]);
    let block = synthetic::cuboid(dvec3(0.0, 0.0, -5.0), dvec3(10.0, 10.0, 2.0));
    assert_eq!(peak_heights(&block, 0.01, R), vec![2.0]);
    let slope = synthetic::inclined_plane(0.5, 0.0, 0.0, 20.0);
    assert_eq!(peak_heights(&slope, 0.01, R), vec![10.0]);
}

/// The slope `z = x / 2`, from -10 to 10, roughed 6 mm a level with a 6 mm
/// flat as `p` asks.
fn rough_slope(p: &AdaptiveParams) -> (Toolpath, AdaptiveReport) {
    use camcraft_geom::synthetic;
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    let mesh = synthetic::inclined_plane(0.5, 0.0, 0.0, 20.0);
    let flat = Flat::new(R).unwrap();
    let tool = EffectiveTool::new(&flat, Allowance::new(0.0, 0.0).unwrap()).unwrap();
    let mut reach = LevelReach::new(&mesh, &tool, 0.01).unwrap();
    let mut p = p.clone();
    p.top = 10.0;
    p.bottom = -10.0;
    p.stepdown = 6.0;
    let area = rect(-30.0, -30.0, 30.0, 30.0);
    let stocks = [(dvec2(-20.0, -20.0), dvec2(20.0, 20.0), 10.0)];
    let cut = adaptive_rough(&mut reach, &area, &stocks, tool.base(), &p).unwrap();
    fed(cut, None)
}

/// The heights of the levels a path cuts at, highest first.
fn cut_levels(path: &Toolpath) -> Vec<f64> {
    let mut zs: Vec<f64> = path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut)
        .map(|m| m.to.z)
        .collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    zs
}

/// On a slope rising 1 in 2, a level 6 mm down leaves terraces 12 mm wide:
/// shallow areas add levels halfway, and halfway again, until they are no
/// wider than the most allowed, or the levels would come closer than the
/// least; each cutting only on the slope.
#[test]
fn shallow_areas_add_levels_where_the_terraces_are_wide() {
    let (plain, report) = rough_slope(&params());
    assert_eq!(report.shallow_levels, 0);
    let mut p = params();
    p.shallow = Some(Shallow {
        min_stepdown: 0.5,
        max_stepover: 2.0,
    });
    let (path, report) = rough_slope(&p);
    assert!(report.shallow_levels > 0, "{report:?}");
    let zs = cut_levels(&path);
    assert!(zs.len() > cut_levels(&plain).len(), "{zs:?}");
    // 5 mm halved three times leaves terraces 1.25 mm wide, 0.625 mm apart;
    // once more would leave levels nearer than 0.5.
    let gaps: Vec<f64> = zs.windows(2).map(|w| w[0] - w[1]).collect();
    assert!(
        gaps.iter().all(|g| *g > 0.5 - 1e-9 && *g < 1.0 + 1e-6),
        "{zs:?}"
    );
    // Each level added cuts only on the slope: where the terrace it was
    // added for is, and the tool's width beside it.
    let own = |z: f64| [5.0, 0.0, -5.0, -10.0].iter().any(|l| (l - z).abs() < 1e-9);
    for m in path
        .moves()
        .iter()
        .filter(|m| m.role == MoveRole::Cut && !own(m.to.z))
    {
        // The slope stands at x = 2z; at a level halfway between two 5 mm
        // apart, the terrace runs 5 mm either side of it.
        assert!(
            (m.to.x - 2.0 * m.to.z).abs() < 12.0 + 2.0 * R + 0.5,
            "{m:?}"
        );
    }

    // Walls and a flat top with a level of its own leave no terraces.
    use camcraft_geom::synthetic;
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    let mesh = synthetic::cuboid(dvec3(0.0, 0.0, 0.0), dvec3(40.0, 20.0, 10.0));
    let flat = Flat::new(R).unwrap();
    let tool = EffectiveTool::new(&flat, Allowance::new(0.5, 0.5).unwrap()).unwrap();
    let block = |flats: Vec<f64>| {
        let mut reach = LevelReach::new(&mesh, &tool, 0.01).unwrap();
        let mut p = p.clone();
        p.top = 14.0;
        p.bottom = 0.0;
        p.flats = flats;
        let area = rect(-20.0, -20.0, 60.0, 40.0);
        let stocks = [(dvec2(-10.0, -10.0), dvec2(50.0, 30.0), 14.0)];
        adaptive_rough(&mut reach, &area, &stocks, tool.base(), &p)
            .unwrap()
            .1
    };
    assert_eq!(block(vec![10.5]).shallow_levels, 0);
    // Without, its top between two levels is a terrace too.
    assert!(block(Vec::new()).shallow_levels > 0);
}

/// A flat face too near the level above for a level of its own to be worth
/// cutting is left out, as is a fine level cutting too little depth.
#[test]
fn levels_too_thin_are_left_out() {
    let mut slabs = vec![(8.0, vec![9.0, 13.5]), (2.0, vec![5.0, 7.8])];
    levels::without_thin(&mut slabs, 14.0, 1.0, |z| z != 5.0);
    assert_eq!(slabs, vec![(8.0, vec![9.0]), (2.0, vec![5.0])]);

    let mut p = params();
    p.fine_stepdown = Some(2.0);
    let (_, all) = rough_slope(&p);
    p.min_axial_engagement = 3.0;
    let (path, fewer) = rough_slope(&p);
    assert!(fewer.fine_levels < all.fine_levels, "{fewer:?} {all:?}");
    // Levels at 5, 0, -5 and -10; none between less than 3 below one.
    for z in cut_levels(&path) {
        let above = [10.0, 5.0, 0.0, -5.0]
            .into_iter()
            .filter(|a| *a > z + 1e-9)
            .fold(f64::INFINITY, f64::min);
        let own = [5.0, 0.0, -5.0, -10.0].iter().any(|l| (l - z).abs() < 1e-9);
        assert!(own || above - z >= 3.0 - 1e-9, "{z}");
    }
}

/// Lifted, a link it stays down for rises off the level and comes down again
/// no more steeply than a link may, so it is never taken for a plunge.
#[test]
fn a_lift_height_lifts_the_links_it_stays_down_for() {
    use camcraft_toolpath::path::toolpath::PLUNGE_RATIO;
    let way = [dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0)];
    let (up, lowered) = lifted(&way, -3.0, 1.0);
    assert_eq!(up.last(), Some(&dvec3(10.0, 10.0, -3.0)));
    assert!(up.iter().any(|q| (q.z + 2.0).abs() < 1e-9), "{up:?}");
    assert!(!lowered);
    // Too short to rise so far and come down, lower, and said to be.
    let (short, lowered) = lifted(&[dvec2(0.0, 0.0), dvec2(0.2, 0.0)], 0.0, 1.0);
    let top = short.iter().map(|q| q.z).fold(0.0, f64::max);
    assert!(top > 0.0 && top < 1.0, "{short:?}");
    assert!(lowered);

    let (flat, report) = rough_pockets(&params());
    let mut p = params();
    p.lift_height = 1.0;
    let (path, lifted_report) = rough_pockets(&p);
    assert_eq!(lifted_report.stayed_down, report.stayed_down);
    assert!(report.stayed_down > 0, "{report:?}");
    let highest = |path: &Toolpath| {
        path.moves()
            .iter()
            .filter(|m| m.role == MoveRole::Transition)
            .map(|m| m.to.z)
            .fold(f64::MIN, f64::max)
    };
    assert!(highest(&path) > highest(&flat) + 0.5);
    let start = path.moves()[0].to;
    let (_, deepest) = path.steep_cut_descents(start, PLUNGE_RATIO);
    let (_, before) = flat.steep_cut_descents(flat.moves()[0].to, PLUNGE_RATIO);
    assert!(deepest <= before + 1e-9, "{deepest} against {before}");
}

/// At the least stay-down level, links stay down only straight; and a way
/// round keeps the clearance asked for off the material.
#[test]
fn the_stay_down_level_and_clearance_say_how_links_stay_down() {
    let routed = |level: f64| {
        let mut p = params();
        p.stay_down_level = level;
        let level = LevelParams::new(&p, R);
        let block = rect(0.0, 0.0, 50.0, 40.0);
        let island = rect(20.0, 15.0, 30.0, 25.0);
        let allowed = rect(-8.0, -8.0, 58.0, 48.0)
            .difference(&island.offset(R, 1e-3))
            .unwrap();
        let cut = clear_level(-6.0, &allowed, &block.difference(&island).unwrap(), &level).unwrap();
        cut.passes
            .iter()
            .filter(|p| matches!(&p.arrive, Arrive::Stay { via } if !via.is_empty()))
            .count()
    };
    assert!(routed(1.0) > 0);
    assert_eq!(routed(0.0), 0);

    let mut p = params();
    p.stay_down_clearance = 1.0;
    let p = LevelParams::new(&p, R);
    let block = rect(10.0, -5.0, 14.0, 5.0);
    let free = rect(-20.0, -20.0, 40.0, 20.0)
        .difference(&block.offset(R, 1e-3))
        .unwrap();
    let block_index = Indexed::of(&block);
    let clear = |a: DVec2, b: DVec2| steer::clear_of(&block_index, a, b, R + 1.0);
    let (from, to) = (dvec2(0.0, 0.0), dvec2(24.0, 0.0));
    let via = clearing::route(&free, from, to, 60.0, &p, |_| true, clear).unwrap();
    assert!(!via.is_empty());
    let (lo, hi) = (dvec2(10.0, -5.0), dvec2(14.0, 5.0));
    for v in &via {
        let d = (*v - v.clamp(lo, hi)).length();
        assert!(d >= R + 1.0, "{v} is {d} from the block");
    }
}

/// With slot clearing, a closed pocket is gone down into along a slot the
/// length of the trunk of its middle line, ramped down it: half way across it
/// along its middle, the whole tool's width, ending where the trunk branches
/// to the corners; the first pass goes on round it; it is all cleared still,
/// nowhere loaded past the limit outside the slot, and the tool kept where
/// it may be.
#[test]
fn slot_clearing_ramps_down_a_slot_along_the_middle_first() {
    let block = rect(-10.0, -10.0, 60.0, 50.0);
    let allowed = rect(3.0, 3.0, 47.0, 27.0);
    let mut p = params();
    p.slot_clearing = true;
    let level = LevelParams::new(&p, R);
    let cut = clear_level(-6.0, &allowed, &block, &level).unwrap();
    assert_eq!(cut.slots, 1);
    assert!(cut.helixes.is_empty(), "{:?}", cut.helixes);
    let Pass {
        arrive: Arrive::Ramp { way, .. },
        points,
        ..
    } = &cut.passes[0]
    else {
        panic!("{:?}", cut.passes[0].arrive);
    };
    // The first pass starts where the slot ends and goes on round it, the
    // material on the same side all the way, out toward the walls.
    let turned: f64 = points
        .windows(3)
        .map(|w| {
            let (u, v) = (w[1] - w[0], w[2] - w[1]);
            u.perp_dot(v).atan2(u.dot(v))
        })
        .sum();
    assert!(turned.abs() > 2.0 * TAU, "turned {turned} rad");
    // Open: half way across along the middle, ending within a step of where
    // it branches to the corners, as far from the ends as from the sides.
    let (a, b) = (way[0], *way.last().unwrap());
    let (lo, hi) = (a.x.min(b.x), a.x.max(b.x));
    assert!(
        (lo - 15.0).abs() < 0.5 && (hi - 35.0).abs() < 0.5,
        "{a} {b}"
    );
    let off = |q: DVec2| {
        way.windows(2)
            .map(|w| camcraft_geom::mesh::distance_to_segment(q, w[0], w[1]))
            .fold(f64::INFINITY, f64::min)
    };
    for x in [16.0, 20.0, 25.0, 30.0, 34.0] {
        assert!(off(dvec2(x, 15.0)) < 1e-6, "{x}: {way:?}");
    }
    let reachable = block.intersection(&allowed.offset(R, 1e-3)).unwrap();
    assert!(cut.left < 1.0, "left {}", cut.left);
    let (most, _, _) = measured(&cut, &reachable, level.target);
    assert!(most <= level.limit + 0.12, "a step took {most} rad");
    for Pass { arrive, points, .. } in &cut.passes {
        let way = match arrive {
            Arrive::Ramp { way, .. } => way.as_slice(),
            _ => &[],
        };
        for w in points.windows(2).chain(way.windows(2)) {
            assert!(allowed.offset(1e-3, 1e-4).contains_segment(w[0], w[1]));
        }
    }
}

/// A channel round a boss in a block, the boss's wall and the block's walls
/// round it: with slot clearing it is gone down into round its middle, a
/// closed slot round the boss, and the passes after it go round along its
/// walls rather than cutting it across from a helix: most of their length,
/// more than half, is in passes at least once round, as long as the slot's
/// way round its middle, where from a helix most is not; all cleared,
/// nowhere loaded past the limit outside the slot.
#[test]
fn a_channel_is_slotted_round_its_middle_and_cleared_along_it() {
    let block = rect(-10.0, -10.0, 70.0, 60.0);
    let boss = rect(18.0, 15.0, 42.0, 35.0);
    let allowed = rect(3.0, 3.0, 57.0, 47.0)
        .difference(&boss.offset(R, 1e-3))
        .unwrap();
    let material = block.difference(&boss).unwrap();
    let reachable = material.intersection(&allowed.offset(R, 1e-3)).unwrap();
    let cut_with = |slot: bool| {
        let mut p = params();
        p.slot_clearing = slot;
        let level = LevelParams::new(&p, R);
        (
            clear_level(-6.0, &allowed, &material, &level).unwrap(),
            level,
        )
    };
    let (cut, level) = cut_with(true);
    let (without, _) = cut_with(false);
    assert_eq!(cut.slots, 1);
    let Pass {
        arrive: Arrive::Ramp { way, .. },
        ..
    } = &cut.passes[0]
    else {
        panic!("{:?}", cut.passes[0].arrive);
    };
    // Closed, round the boss.
    assert!(
        way[0].distance(*way.last().unwrap()) < 1e-9,
        "{} points, {:?} .. {:?}: {:?}",
        way.len(),
        way.first(),
        way.last(),
        cut.passes
            .iter()
            .map(|p| (matches!(p.arrive, Arrive::Ramp { .. }), p.points.len()))
            .collect::<Vec<_>>()
    );
    let ring = camcraft_geom::contour::Contour::new(way.clone()).unwrap();
    assert!(Region::new(vec![ring]).contains(dvec2(30.0, 25.0)));
    assert!(cut.left < 1.0, "left {}", cut.left);
    let (most, _, _) = measured(&cut, &reachable, level.target);
    assert!(most <= level.limit + 0.12, "a step took {most} rad");
    let lengths = |c: &LevelCut| {
        c.passes
            .iter()
            .map(|p| camcraft_geom::contour::polyline_length(&p.points))
            .collect::<Vec<_>>()
    };
    let (with, alone) = (lengths(&cut), lengths(&without));
    // Once round: the slot's own way round the channel's middle.
    let round = camcraft_geom::contour::polyline_length(way);
    // The share of all the passes' length in passes at least once round.
    let along = |l: &[f64]| l.iter().filter(|&&x| x >= round).sum::<f64>() / l.iter().sum::<f64>();
    let (share, share_alone) = (along(&with), along(&alone));
    println!(
        "slotted: {} passes, {:.0}% of their length once round or more ({round:.0} mm); \
         without: {} passes, {:.0}%",
        with.len(),
        share * 100.0,
        alone.len(),
        share_alone * 100.0
    );
    assert!(share > 0.5, "slotted: {share}");
    assert!(share_alone < 0.5, "without: {share_alone}");
}

/// Round a closed way, a slot round a band's middle: down from the safe
/// distance through the air above the material at the ramp angle, then lap
/// after lap into it, no steeper than the ramp angle and no more than the
/// ramp stepdown a lap, then once round at the level, ending where it
/// started. The most a lap goes down is the material's: kept through the
/// air, the slot went a lap at its shallow slope before it touched anything.
#[test]
fn a_closed_way_is_ramped_round_lap_by_lap() {
    let mut p = params();
    p.ramp_stepdown = Some(1.5);
    let way = vec![
        dvec2(0.0, 0.0),
        dvec2(20.0, 0.0),
        dvec2(20.0, 10.0),
        dvec2(0.0, 10.0),
        dvec2(0.0, 0.0),
    ];
    // The material's top at 0, the safe distance 2 above it.
    let moves = ramped(&way, -6.0, (0.0, 2.0), &p, p.ramp_stepdown);
    assert_eq!(moves.first(), Some(&way[0].extend(2.0)));
    assert_eq!(moves.last(), Some(&way[0].extend(-6.0)));
    // The 2 mm of air at the ramp angle, 57.3 mm along the 60 mm lap; the
    // 6 mm of material at no more than 1.5 a lap: five laps down where
    // eight millimetres at 1.5 a lap took six, its corner where it meets the
    // material, and one lap at the level.
    let air = 2.0 / p.ramp_angle.tan();
    assert_eq!(moves.len(), 1 + 5 * 4 + 1 + 4);
    let mut gone = 0.0;
    for w in moves.windows(2) {
        let (a, b) = (w[0], w[1]);
        let run = a.truncate().distance(b.truncate());
        gone += run;
        assert!(b.z <= a.z + 1e-9, "{a} {b}");
        assert!(a.z - b.z <= run * p.ramp_angle.tan() + 1e-9, "{a} {b}");
        if b.z >= -1e-9 {
            // Through the air, as steeply as it may.
            assert!(
                (a.z - b.z - run * p.ramp_angle.tan()).abs() < 1e-9,
                "{a} {b}"
            );
            assert!(gone <= air + 1e-9, "{gone} along at {b}");
        } else {
            assert!(a.z - b.z <= run / 60.0 * 1.5 + 1e-9, "{a} {b}");
        }
    }
    assert!(moves.iter().any(|m| m.z.abs() < 1e-12));
    assert!(
        moves[moves.len() - 4..]
            .iter()
            .all(|m| (m.z + 6.0).abs() < 1e-12)
    );
}

/// The deepest fresh material the tool meets across its width on each way
/// along `moves`, a ramp along the line from the origin along x, the
/// material standing up to `top` before it: a flat tool `R` across in radius
/// cuts down to its tip everywhere within its radius of where it is. For each
/// move, at every place along the line the tool covers on it, what stood there
/// less how low it went; the most of each move, in order.
fn layers_along_a_line(moves: &[DVec3], top: f64) -> Vec<f64> {
    let cell = 0.05;
    let lo = moves.iter().map(|m| m.x).fold(f64::INFINITY, f64::min) - R;
    let hi = moves.iter().map(|m| m.x).fold(f64::NEG_INFINITY, f64::max) + R;
    let n = ((hi - lo) / cell).ceil() as usize + 1;
    let mut stands = vec![top; n];
    let mut out = Vec::new();
    for w in moves.windows(2) {
        let (a, b) = (w[0], w[1]);
        let steps = ((a.x - b.x).abs() / cell).ceil().max(1.0) as usize;
        // The lowest the tool goes over each cell on this move.
        let mut low = vec![f64::INFINITY; n];
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            let (x, z) = (a.x + (b.x - a.x) * t, a.z + (b.z - a.z) * t);
            let i0 = (((x - R) - lo) / cell).floor().max(0.0) as usize;
            let i1 = ((((x + R) - lo) / cell).ceil() as usize).min(n - 1);
            for l in &mut low[i0..=i1] {
                *l = l.min(z);
            }
        }
        let mut most: f64 = 0.0;
        for (s, l) in stands.iter_mut().zip(&low) {
            if l.is_finite() {
                most = most.max(*s - l);
                *s = s.min(*l);
            }
        }
        out.push(most);
    }
    out
}

/// A slot along a line that does not close, ramped there and back along it:
/// the tool's way out and its way back each pass over every place on the
/// line, and at each end the one turns into the other, so between two passes
/// over a place near an end it has gone the whole line out and back. The
/// deepest fresh material it meets across its width anywhere is no more than
/// the slot's stepdown, as round a slot that closes: the stepdown is a lap's,
/// there and back, not one way's. (By one way along, it met twice the
/// stepdown as it came to each end.)
#[test]
fn an_open_slot_meets_no_more_than_its_stepdown_anywhere() {
    let mut p = params();
    p.ramp_angle = 5f64.to_radians();
    let most = 2.0;
    let way = vec![dvec2(0.0, 0.0), dvec2(45.0, 0.0)];
    let moves = ramped(&way, -9.0, (0.0, 2.0), &p, Some(most));
    let layers = layers_along_a_line(&moves, 0.0);
    let deepest = layers.iter().copied().fold(0.0, f64::max);
    println!("layers met, each way along: {layers:.3?}");
    assert!(deepest <= most + 1e-6, "{deepest} mm against {most}");
    // And near as deep as that: the stepdown is what limits it, the drop
    // spread evenly over a whole number of ways along.
    assert!(deepest > 0.9 * most, "{deepest} mm against {most}");
    assert_eq!(moves.last(), Some(&way[0].extend(-9.0)));
}

/// A slot's ramp is fed by its slope: the cutting feed along it and at the
/// level, its side cutting a full-width cut no deeper a lap than the slot's
/// stepdown, but never going down faster than the plunge feed, its end
/// cutting. Steeper than the plunge feed over the cutting feed allows, it is
/// slowed so it goes down at the plunge feed.
#[test]
fn a_slot_is_fed_by_its_slope() {
    let (f, plunge) = (FEEDS.cut, FEEDS.plunge);
    let slot_feed = |a: DVec3, b: DVec3| mm_per_min(Rate::found(Found::Down), (a, b), &FEEDS);
    let a = dvec3(0.0, 0.0, 0.0);
    // Level: the cutting feed.
    assert_eq!(slot_feed(a, dvec3(10.0, 0.0, 0.0)), f);
    // Shallow: down at 1 in 100, a tenth of the plunge feed at the cutting
    // feed, so the cutting feed.
    assert_eq!(slot_feed(a, dvec3(10.0, 0.0, -0.1)), f);
    // Steep: 1 in 1 would go down at 0.71 of the cutting feed, over the
    // plunge feed, so it goes down at the plunge feed.
    let b = dvec3(1.0, 0.0, -1.0);
    let feed = slot_feed(a, b);
    assert!(feed < f);
    assert!(
        (feed * (1.0 / a.distance(b)) - plunge).abs() < 1e-9,
        "{feed}"
    );
    // Straight down: the plunge feed.
    assert!((slot_feed(a, dvec3(0.0, 0.0, -1.0)) - plunge).abs() < 1e-9);
}

/// A slot gone into in a part: every move of its ramp and its lap at the
/// level goes down no faster than the plunge feed and along no faster than
/// the cutting feed, and above the material it goes down at the ramp angle,
/// not at the slot's shallow slope.
#[test]
fn a_slots_ramp_goes_down_steeply_through_air_and_by_its_slope_in_material() {
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    // A long closed pocket in a block whose top is at 0: a slot down its
    // middle, 20 mm long, 1 mm a way along.
    let allowed = rect(3.0, 3.0, 47.0, 27.0);
    let mut p = params();
    p.slot_clearing = true;
    p.slot_stepdown = 1.0;
    p.top = 0.0;
    let levels = vec![(-6.0, allowed)];
    let stocks = [(dvec2(-10.0, -10.0), dvec2(60.0, 50.0), 0.0)];
    let flat = Flat::new(R).unwrap();
    let tool = EffectiveTool::new(&flat, Allowance::new(0.0, 0.0).unwrap()).unwrap();
    let cut = adaptive_clear(&levels, &stocks, tool.base(), &p).unwrap();
    let (path, report) = fed(cut, None);
    assert_eq!(report.slots, 1);
    let (mut air, mut level, mut ramps) = (0.0, 0.0, 0);
    let mut from: Option<DVec3> = None;
    for m in path.moves() {
        let (Some(a), b) = (from, m.to) else {
            from = Some(m.to);
            continue;
        };
        from = Some(b);
        if m.role != MoveRole::Ramp {
            continue;
        }
        ramps += 1;
        let feed = m.feed.unwrap();
        let run = a.distance(b);
        let down = (a.z - b.z).max(0.0);
        assert!(feed <= FEEDS.cut + 1e-9, "{a} {b} at {feed}");
        assert!(
            feed * down / run <= FEEDS.plunge + 1e-9,
            "{a} {b} at {feed}"
        );
        if b.z > -1e-9 {
            // Above the block's top, in the air: at the ramp angle.
            let slope = down / a.truncate().distance(b.truncate());
            assert!((slope - p.ramp_angle.tan()).abs() < 1e-9, "{a} {b}");
            air += a.truncate().distance(b.truncate());
        }
        if down < 1e-12 {
            assert_eq!(feed, FEEDS.cut, "{a} {b}");
            level += run;
        }
    }
    assert!(ramps > 0);
    // The air, the 2 mm safe distance at the ramp angle, and no further.
    assert!(
        (air - p.safe_distance / p.ramp_angle.tan()).abs() < 1e-6,
        "{air} mm through the air"
    );
    assert!(level > 0.0);
}

/// A ring of `width` about the centre, its inside `inner` across.
fn ring_of(inner: f64, width: f64) -> Region {
    let circle = |r: f64| disc(DVec2::ZERO, r, 1e-3).unwrap();
    let mut hole = circle(inner).points().to_vec();
    hole.reverse();
    Region::new(vec![circle(inner + width), Contour::new(hole).unwrap()])
}

/// What share of `material`, as it was before the level, each of `cut`'s
/// entries went down into: a helix's bore, the disc of its radius and the
/// tool's, or what a ramp or a slot sweeps along its way, each against the
/// whole of it.
fn entry_shares(cut: &LevelCut, material: &Region) -> Vec<f64> {
    let mut bores: Vec<Region> = cut
        .helixes
        .iter()
        .map(|&(c, r)| Region::union_of(&[disc(c, r + R, 1e-3).unwrap()]).unwrap())
        .collect();
    for Pass { arrive, .. } in &cut.passes {
        if let Arrive::Ramp { way, .. } = arrive {
            bores.push(Region::around_polylines(std::slice::from_ref(way), R, 1e-3));
        }
    }
    bores
        .iter()
        .map(|b| material.intersection(b).unwrap().area() / b.area())
        .collect()
}

/// How many of `cut`'s passes after its first are lifted to, rather than
/// come to staying down.
fn lifted_to(cut: &LevelCut) -> usize {
    cut.passes
        .iter()
        .skip(1)
        .filter(|p| !matches!(p.arrive, Arrive::Stay { .. }))
        .count()
}

/// A ring of material standing free, far narrower than the load, as a level
/// a hair above another finds over a flat band the lower one could not go
/// over: 0.06 mm wide, worth a pass as the level judges what it leaves,
/// shrunk once, and nothing shrunk twice. Passes along it go round on the
/// spot, as narrower than the load. It is taken along it from the side,
/// staying down, with slot clearing and without, and never gone down into:
/// no helix or ramp goes down where its bore holds less than half of what a
/// full one would. (Its way along it judged it nothing, it went down a helix
/// into it again and again, each holding a few hundredths of a bore.)
#[test]
fn a_sliver_of_a_ring_is_taken_along_it_never_gone_down_into() {
    let sliver = ring_of(10.0, 0.06);
    let allowed = rect(-30.0, -30.0, 30.0, 30.0);
    for slot in [false, true] {
        let mut p = params();
        p.slot_clearing = slot;
        let level = LevelParams::new(&p, R);
        let worth = |m: &Region| m.offset(-level.sliver, level.coarse);
        assert!(!worth(&sliver).is_empty() && worth(&worth(&sliver)).is_empty());
        let cut = clear_level(-6.0, &allowed, &sliver, &level).unwrap();
        let shares = entry_shares(&cut, &sliver);
        assert!(
            shares.iter().all(|s| *s >= 0.5),
            "slot clearing {slot}: went down where its bore held {shares:?} of a full one"
        );
        assert!(
            cut.left < 1e-3,
            "slot clearing {slot}: left {} mm2",
            cut.left
        );
        let why: Vec<_> = cut.guards.counts().filter(|(_, n)| *n > 0).collect();
        assert_eq!(lifted_to(&cut), 0, "slot clearing {slot}: {why:?}");
    }
}

/// A closed band round an island, a little wider than the tool, as a rim's
/// is, slotted round its middle: the slot leaves a strip along each side,
/// narrower than the load, with nowhere beside it the tool stands clear of
/// material. Each is taken along, staying down from the slot, not gone down
/// into; only the slot goes down, holding all a slot can. Each strip is taken
/// in a pass round the band, or two where one ends part way, not a couple of
/// millimetres a pass: a pass turned onto the edge of where the tool may be,
/// with a step longer than the room beside it, found no way on and ended
/// (decision 0062).
#[test]
fn a_band_a_little_wider_than_the_tool_is_slotted_then_taken_along_its_sides() {
    let block = rect(-40.0, -40.0, 40.0, 40.0);
    // Where the tool may be, 0.4 mm wide: material 6.4 mm wide round it.
    let allowed = ring_of(20.0, 0.4);
    let material = block.intersection(&allowed.offset(R, 1e-3)).unwrap();
    let mut p = params();
    p.slot_clearing = true;
    let level = LevelParams::new(&p, R);
    let cut = clear_level(-6.0, &allowed, &block, &level).unwrap();
    assert_eq!(cut.slots, 1);
    assert!(cut.helixes.is_empty(), "{:?}", cut.helixes);
    let shares = entry_shares(&cut, &material);
    assert_eq!(shares.len(), 1, "{shares:?}");
    assert!(shares[0] > 0.9, "{shares:?}");
    assert!(cut.left < 1.0, "left {} mm2", cut.left);
    assert_eq!(lifted_to(&cut), 0, "{:?}", cut.passes);
    // After the slot, the two strips, each once round or twice: every pass
    // longer than half the way round the inside of the room, 20 mm from the
    // centre.
    let lengths: Vec<f64> = cut.passes[1..]
        .iter()
        .map(|p| camcraft_geom::contour::polyline_length(&p.points))
        .collect();
    assert!(lengths.len() <= 2 * 2, "{lengths:?}");
    assert!(lengths.iter().all(|l| *l > PI * 20.0), "{lengths:?}");
}

/// A flat band round a pocket, a little wider than the tool, its face said
/// half a micrometre below where its triangles lie, as a model can say its
/// planes exactly while its mesh rounds them; its peak, found from those,
/// that half a micrometre above. The two are one level, the higher, with
/// slot clearing and without: the lower would keep off the band, its
/// triangles that hair above it, and leave the higher only the stock over
/// the band's middle, a sliver to go down into.
#[test]
fn a_flat_and_a_peak_a_hair_apart_are_one_level() {
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    let centre = dvec2(24.0, 24.0);
    let rim = -2.49;
    let knots = [
        (0.0, -10.0),
        (6.0, -10.0),
        (8.0, rim),
        (14.4, rim),
        (16.4, -10.0),
    ];
    let mesh = surface(dvec2(0.0, 0.0), dvec2(48.0, 48.0), 96, |p| {
        profile(p.distance(centre), &knots)
    });
    let flat = Flat::new(R).unwrap();
    let tool = EffectiveTool::new(&flat, Allowance::new(0.0, 0.0).unwrap()).unwrap();
    for slot in [false, true] {
        let mut reach = LevelReach::new(&mesh, &tool, 0.01).unwrap();
        let mut p = params();
        p.slot_clearing = slot;
        p.top = 0.0;
        p.bottom = -10.0;
        p.stepdown = 10.0;
        p.flats = vec![rim - 5e-4, rim];
        let area = rect(-10.0, -10.0, 58.0, 58.0);
        let stocks = [(dvec2(0.0, 0.0), dvec2(48.0, 48.0), 0.0)];
        let cut = adaptive_rough(&mut reach, &area, &stocks, tool.base(), &p).unwrap();
        let (path, report) = fed(cut, None);
        assert_eq!(report.flat_levels, 1, "slot clearing {slot}: {report:?}");
        let zs = cut_levels(&path);
        assert!(
            zs.iter()
                .all(|z| (z - rim).abs() < 1e-9 || (z - rim).abs() > 1.0),
            "slot clearing {slot}: {zs:?}"
        );
        // Nothing goes down at the band: its stock is come at from the side.
        let down = path
            .moves()
            .iter()
            .filter(|m| matches!(m.role, MoveRole::Ramp | MoveRole::Plunge))
            .filter(|m| (m.to.z - rim).abs() < 1e-9)
            .count();
        assert_eq!(down, 0, "slot clearing {slot}");
    }
}

/// The most of the tool's edge in material anywhere along `cut`'s passes,
/// read exactly, each pass's points `step` apart, from `material`, each pass
/// taken out of it as it goes as the tool sweeps it; and the most read where
/// each move of the passes ends: how much, and where. Entries' helixes and
/// ramps are taken out first where they go down.
fn read_along(cut: &LevelCut, material: &Region, step: f64) -> [(f64, DVec2); 4] {
    let mut left = material.clone();
    let (mut along, mut ends) = ((0.0, DVec2::ZERO), (0.0, DVec2::ZERO));
    let (mut wide_along, mut wide_ends) = ((0.0, DVec2::ZERO), (0.0, DVec2::ZERO));
    for &(c, r) in &cut.helixes {
        if let Some(d) = disc(c, r + R, 1e-4) {
            left = left.difference(&Region::union_of(&[d]).unwrap()).unwrap();
        }
    }
    for Pass { arrive, points, .. } in &cut.passes {
        if let Arrive::Ramp { way, .. } = arrive {
            left = left
                .difference(&Region::around_polylines(
                    std::slice::from_ref(way),
                    R,
                    1e-4,
                ))
                .unwrap();
        }
        // Each point, and whether a move of the pass ends there.
        let mut dense = vec![(points[0], true)];
        for w in points.windows(2) {
            let n = (w[0].distance(w[1]) / step).ceil().max(1.0) as usize;
            for k in 1..=n {
                dense.push((w[0].lerp(w[1], k as f64 / n as f64), k == n));
            }
        }
        let mut index = Indexed::of(&left);
        let mut trail: Vec<DVec2> = vec![points[0]];
        for &(c, end) in dense.iter().skip(1) {
            let dir = (c - trail[trail.len() - 1]).normalize_or_zero();
            trail.push(c);
            let engaged = engaged(c, R, &index, &trail, R);
            let e = engaged.angle();
            let w = engaged.width(dir, R);
            if e > along.0 {
                along = (e, c);
            }
            if end && e > ends.0 {
                ends = (e, c);
            }
            if w > wide_along.0 {
                wide_along = (w, c);
            }
            if end && w > wide_ends.0 {
                wide_ends = (w, c);
            }
            if trail.len() > 64 {
                left = left
                    .difference(&Region::around_polylines(&[trail.clone()], R, 1e-4))
                    .unwrap();
                index = Indexed::of(&left);
                trail = vec![c];
            }
        }
        if trail.len() >= 2 {
            left = left
                .difference(&Region::around_polylines(&[trail], R, 1e-4))
                .unwrap();
        }
    }
    [along, ends, wide_along, wide_ends]
}

/// Whether the steering's engagement, read where each step ends, is the most
/// along it: a block's outside and a pocket at a fortieth and a quarter of the
/// tool, every pass read exactly every 0.01 mm and where each move ends.
#[test]
#[ignore = "a measurement: reads every pass of four levels exactly"]
fn the_engagement_along_a_step_against_where_it_ends() {
    for load in [0.15, 1.5] {
        let mut p = params();
        p.optimal_load = load;
        p.tolerance = 0.05;
        let level = LevelParams::new(&p, R);
        let block = rect(0.0, 0.0, 30.0, 20.0);
        let around = rect(-8.0, -8.0, 38.0, 28.0);
        let pocket = rect(3.0, 3.0, 27.0, 17.0);
        for (name, allowed, material) in [
            ("outside", around, block.clone()),
            ("pocket", pocket, rect(-10.0, -10.0, 40.0, 30.0)),
        ] {
            let cut = clear_level(-6.0, &allowed, &material, &level).unwrap();
            let reachable = material.intersection(&allowed.offset(R, 1e-3)).unwrap();
            let [along, ends, wide_along, wide_ends] = read_along(&cut, &reachable, 0.01);
            eprintln!(
                "{name} at {load}: along {:.4} rad at {}, at the moves' ends {:.4} at {}; the steering's own most {:.4}; target {:.4}, limit {:.4}",
                along.0, along.1, ends.0, ends.1, cut.guards.largest, level.target, level.limit
            );
            eprintln!(
                "{name} at {load}: width along {:.4} mm at {}, at the moves' ends {:.4} at {}; load {load}, limit's width {:.4}",
                wide_along.0,
                wide_along.1,
                wide_ends.0,
                wide_ends.1,
                level.wide(level.limit)
            );
        }
    }
}

/// The feed from the cut's known answers (decision 0070), a 6 mm tool at a
/// load of a quarter of it: a cut half the load wide is fed `g(L) / g(L/2)`
/// faster, where `g(a) = 2 √(a/D · (1 − a/D))` is chip thinning, the share of
/// the chip load the side takes; one at the load, and one wider, at the feed
/// set; air at the feed set. And what a raised cut removes a minute, its
/// width by its feed, never passes the load's, at loads under half the tool
/// and past it.
#[test]
fn the_feed_from_the_cut_brings_the_chip_back_and_no_further() {
    let d = 2.0 * R;
    let g = |a: f64| {
        if a < d / 2.0 {
            2.0 * (a / d * (1.0 - a / d)).sqrt()
        } else {
            1.0
        }
    };
    let lead = |a: f64| camcraft_toolpath::load::side_lead((1.0 - (a / R).min(2.0)).acos());
    for a in [0.075, 0.75, 1.5, 2.9, 3.0, 4.5] {
        assert!((lead(a) - g(a)).abs() < 1e-12, "{a}");
    }
    let set = 1200.0;
    let load = 1.5;
    let half = feed_from_cut(set, g(load), g(load / 2.0));
    assert!(
        (half - set * g(load) / g(load / 2.0)).abs() < 1e-9,
        "{half}"
    );
    // 0.866 of the chip load at the load, 0.661 at half of it.
    assert!((half / set - 1.3093).abs() < 1e-4, "{half}");
    assert_eq!(feed_from_cut(set, g(load), g(load)), set);
    assert_eq!(feed_from_cut(set, g(load), g(2.0 * load)), set);
    assert_eq!(feed_from_cut(set, g(load), 0.0), set);
    // The material may stand the slack wider than read: a cut read `a` wide
    // is taken as `a` and the slack, no wider than the tool's radius.
    for a in [0.01, 0.075, 0.75, 2.0, 2.98] {
        let got = with_slack(g(a), R, 0.025);
        assert!((got - g((a + 0.025).min(R))).abs() < 1e-9, "{a}: {got}");
    }
    assert_eq!(with_slack(0.0, R, 0.025), 0.0);
    assert_eq!(with_slack(1.0, R, 0.025), 1.0);
    for load in [0.15, 0.6, 1.5, 2.4, 3.0, 4.5] {
        for k in 1..=1000 {
            let a = load * f64::from(k) / 1000.0;
            let feed = feed_from_cut(set, g(load), g(a));
            assert!(feed >= set);
            assert!(
                a * feed <= load * set * (1.0 + 1e-12),
                "load {load}, {a} wide: {} against {}",
                a * feed,
                load * set
            );
        }
    }
}

/// A block's roughing, fed from the cut on a machine moving as `machine`
/// says where there is one, or not fed from the cut: its path and report.
fn block_roughed(on: bool, machine: Option<Speeds>) -> (Toolpath, AdaptiveReport) {
    use camcraft_geom::synthetic;
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    let mesh = synthetic::cuboid(dvec3(0.0, 0.0, 0.0), dvec3(40.0, 20.0, 10.0));
    let flat = Flat::new(R).unwrap();
    let tool = EffectiveTool::new(&flat, Allowance::new(0.5, 0.5).unwrap()).unwrap();
    let mut reach = LevelReach::new(&mesh, &tool, 0.01).unwrap();
    let mut p = params();
    p.top = 14.0;
    p.bottom = 0.0;
    p.stepdown = 6.0;
    p.feed_from_cut = on;
    p.machine_moves = machine.is_some();
    let area = rect(-20.0, -20.0, 60.0, 40.0);
    let stocks = [(dvec2(-10.0, -10.0), dvec2(50.0, 30.0), 14.0)];
    let cut = adaptive_rough(&mut reach, &area, &stocks, tool.base(), &p).unwrap();
    fed(cut, machine)
}

/// A router's speeds: 15 240 mm/min along X and Y, 7620 along Z, and the
/// fastest feed `limit`.
fn router(limit: f64) -> Speeds {
    Speeds {
        top: [15240.0, 15240.0, 7620.0],
        limit,
    }
}

/// Fed from the cut, a block's roughing goes where it went: the same moves,
/// but that a way staying down is cut in three where its middle is in air,
/// on the same line; only its cutting moves and those ways change their
/// feed, none slower than off nor past the machine's fastest feed; some cuts
/// go faster for their chip, and the moves fed as air are those the report
/// names, each a cut or a way across; its entries, ramps and links are as
/// they were. Off, every move is at its feed, or slower where it takes more
/// than the load along itself, and nothing is told of the feed from the cut.
#[test]
fn fed_from_the_cut_only_cutting_moves_and_ways_across_change_and_only_up() {
    let limit = 4000.0;
    let (off, off_report) = block_roughed(false, Some(router(limit)));
    let (on, on_report) = block_roughed(true, Some(router(limit)));
    let set = FEEDS.cut;
    assert!(off_report.fed.is_none() && off_report.air_moves.is_empty());
    let fed = on_report.fed.unwrap();
    let named = |a: DVec3, b: DVec3| {
        on_report
            .air_moves
            .iter()
            .any(|m| m[0].distance(a) < 1e-9 && m[1].distance(b) < 1e-9)
    };
    let (mut raised, mut fast, mut split) = (0, 0, 0);
    let (offs, ons) = (off.moves(), on.moves());
    let mut i = 0;
    for (j, b) in ons.iter().enumerate() {
        let from = ons[j.saturating_sub(1)].to;
        let a = offs[i];
        if a.to.distance(b.to) > 1e-9 {
            // A point put in along a way across, on its line.
            let before = offs[i.saturating_sub(1)].to;
            let on_line = camcraft_geom::mesh::distance_to_segment(
                b.to.truncate(),
                before.truncate(),
                a.to.truncate(),
            ) + (b.to.z - a.to.z).abs();
            assert!(
                a.role == MoveRole::Transition && b.role == a.role,
                "{a:?} {b:?}"
            );
            assert!(on_line < 1e-9, "{on_line}");
            split += 1;
        } else {
            assert_eq!((a.role, a.kind), (b.role, b.kind));
            i += 1;
        }
        match b.role {
            MoveRole::Cut | MoveRole::Transition => {
                // Off, a move is at the feed set, or slower where it takes
                // more than the load along itself; on, no slower than off.
                let (f, was) = (b.feed.unwrap(), a.feed.unwrap());
                assert!(was <= set + 1e-9, "{was}");
                assert!(
                    f >= was - 1e-9 && f <= limit.max(was) * (1.0 + 1e-9),
                    "{f} {was}"
                );
                if f > was && named(from, b.to) {
                    fast += 1;
                } else if f > was {
                    assert_eq!(b.role, MoveRole::Cut, "a way across raised but not as air");
                    raised += 1;
                }
            }
            _ => assert_eq!(a.feed, b.feed, "{:?}", a.role),
        }
    }
    assert_eq!(i, offs.len());
    eprintln!("fed from the cut: {fed:?}, {split} point(s) put in along ways across");
    assert!(raised > 0 && fast > 0 && split > 0, "{fed:?}");
    assert_eq!(u64::try_from(raised).unwrap(), fed.raised);
    assert_eq!(u64::try_from(fast).unwrap(), fed.air);
    assert_eq!(on_report.air_moves.len(), fast);
    assert!(fed.most <= limit / set + 1e-9);
}
/// With no machine to hold it to, feeding from the cut changes nothing: the
/// same program as with it off, and nothing told of it.
#[test]
fn fed_from_the_cut_with_no_machine_changes_nothing() {
    let (off, _) = block_roughed(false, None);
    let (on, report) = block_roughed(true, None);
    assert_eq!(off.moves(), on.moves());
    assert!(report.fed.is_none() && report.air_moves.is_empty());
}

/// The machine's fastest feed caps both kinds of move fed from the cut: the
/// thin cuts and the moves through air, each held to it where the cut asks
/// more and where the air is free; and each axis's share of a move is held to
/// its own top speed, Z's the slowest.
#[test]
fn the_fastest_feed_caps_thin_cuts_and_air() {
    let limit = 1500.0;
    let (on, report) = block_roughed(true, Some(router(limit)));
    let fed = report.fed.unwrap();
    let feeds: Vec<f64> = on
        .moves()
        .iter()
        .filter(|m| matches!(m.role, MoveRole::Cut | MoveRole::Transition))
        .filter_map(|m| m.feed)
        .collect();
    assert!(
        feeds.iter().all(|f| *f <= limit * (1.0 + 1e-9)),
        "{feeds:?}"
    );
    // Air at the limit, level; thin cuts held to it.
    let at_limit = feeds.iter().filter(|f| (**f - limit).abs() < 1e-6).count();
    assert!(fed.air > 0 && fed.capped > 0 && at_limit > 0, "{fed:?}");
    // A move down at 45° on a router whose Z is half as fast as X: Z's share
    // is held to its top speed, the move to √2 of it.
    let r = router(15240.0);
    let down = r.along(dvec3(1.0, 0.0, -1.0));
    assert!(
        (down - 7620.0 * std::f64::consts::SQRT_2).abs() < 1e-6,
        "{down}"
    );
    assert!((r.along(dvec3(1.0, 1.0, 0.0)) - 15240.0).abs() < 1e-6);
    assert!((router(2000.0).along(dvec3(0.0, 0.0, -1.0)) - 2000.0).abs() < 1e-9);
}

/// A move is air only where the tool meets no material along it: material a
/// hair inside its circle keeps it at the feed set, a hair outside does not,
/// round its ends too; and only further inside the room the tool may be in
/// than the job's tolerance, beyond whose edge the part stands, known only to
/// that.
#[test]
fn a_move_whose_circle_grazes_material_is_not_air() {
    let tolerance = 0.01;
    let (a, b) = (dvec2(0.0, 0.0), dvec2(10.0, 0.0));
    let material = |gap: f64| Indexed::of(&rect(-20.0, R + gap, 30.0, R + gap + 5.0));
    assert!(!steer::clear_of(&material(-1e-3), a, b, R));
    assert!(steer::clear_of(&material(1e-3), a, b, R));
    let ahead = Indexed::of(&rect(10.0 + R - 1e-3, -1.0, 20.0, 1.0));
    assert!(!steer::clear_of(&ahead, a, b, R));
    let room = |gap: f64| Indexed::of(&rect(-20.0, -5.0, 30.0, gap));
    assert!(!steer::inside_by(&room(tolerance / 2.0), a, b, tolerance));
    assert!(steer::inside_by(&room(2.0 * tolerance), a, b, tolerance));
}

/// A move fed slower for the cut it takes along itself (decision 0070,
/// amended): a block cleared from outside at a fortieth of the tool, whose
/// passes' steps take more than the load along them where they turn in. The
/// program read again move by move, each cutting move at the level against
/// the material the moves before it left, swept exactly: none removes more a
/// minute than a pass at the load, its width by its feed no more than the
/// load by the feed set, give or take what the level's sweeps are drawn to
/// (its arc tolerance at each edge); some are fed slower, and none faster.
#[test]
fn a_move_wider_than_the_load_is_fed_slower_to_the_loads_removal() {
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    assert!(!super::wider(0.6, 0.6));
    assert!(!super::wider(0.6, 0.3));
    assert!(super::wider(0.6, 1.2));
    let twice = Rate::found(Found::Wide {
        load: 0.6,
        width: 1.2,
    });
    let ends = (DVec3::ZERO, DVec3::X);
    assert!((mm_per_min(twice, ends, &FEEDS) - 500.0).abs() < 1e-12);
    let mut p = params();
    p.optimal_load = 0.15;
    p.tolerance = 0.05;
    p.top = 0.0;
    let level = LevelParams::new(&p, R);
    let block = rect(0.0, 0.0, 30.0, 20.0);
    let levels = vec![(-6.0, rect(-8.0, -8.0, 38.0, 28.0))];
    let stocks = [(dvec2(0.0, 0.0), dvec2(30.0, 20.0), 0.0)];
    let flat = Flat::new(R).unwrap();
    let tool = EffectiveTool::new(&flat, Allowance::new(0.0, 0.0).unwrap()).unwrap();
    let cut = adaptive_clear(&levels, &stocks, tool.base(), &p).unwrap();
    let (path, report) = fed(cut, None);
    assert!(report.slowed.moves > 0, "{:?}", report.slowed);
    let mut material = block;
    let (mut most, mut slowed) = (0.0_f64, 0);
    let mut from: Option<DVec3> = None;
    for m in path.moves() {
        let (Some(a), b) = (from, m.to) else {
            from = Some(m.to);
            continue;
        };
        from = Some(b);
        let at_level = (a.z + 6.0).abs() < 1e-9 && (b.z + 6.0).abs() < 1e-9;
        if !at_level || a.truncate().distance(b.truncate()) < 1e-9 {
            continue;
        }
        let (a, b) = (a.truncate(), b.truncate());
        let swept = Region::around_polylines(&[vec![a, b]], R, 1e-4);
        if m.role == MoveRole::Cut {
            let feed = m.feed.unwrap();
            assert!(feed <= FEEDS.cut + 1e-9, "{a} {b} at {feed}");
            if feed < FEEDS.cut - 1e-9 {
                slowed += 1;
            }
            let here = Region::around_polylines(&[vec![a, a]], R, 1e-4);
            let fresh = material.difference(&here).unwrap();
            let width = fresh.intersection(&swept).unwrap().area() / a.distance(b);
            let rate = width * feed / (level.load * FEEDS.cut);
            most = most.max(rate);
            assert!(
                width * feed <= (level.load + 2.0 * level.swept_arc) * FEEDS.cut + 1e-9,
                "{a} {b}: {width} mm wide at {feed}"
            );
        }
        material = material.difference(&swept).unwrap();
    }
    println!(
        "{} moves fed slower ({slowed} read again), the most removal a minute {most:.3} of the load's",
        report.slowed.moves
    );
    assert_eq!(slowed as u64, report.slowed.moves);
}

/// A move no longer than the record's arc tolerance is read together with
/// the moves after it, to a stretch longer than that, every move of it
/// taking the stretch's area over its length; a whole way shorter is one
/// stretch; a stretch that goes nowhere is not read.
#[test]
fn a_move_too_short_to_read_alone_is_read_with_those_after_it() {
    let read = |reads: &[Option<(f64, f64)>]| clearing::stretched(reads, 0.025);
    let w = read(&[
        None,
        Some((0.01, 0.01)),
        Some((0.06, 0.1)),
        Some((0.03, 0.2)),
    ]);
    assert_eq!(w[0], None);
    assert!((w[1].unwrap() - 0.07 / 0.11).abs() < 1e-12, "{w:?}");
    assert_eq!(w[1], w[2]);
    assert!((w[3].unwrap() - 0.15).abs() < 1e-12, "{w:?}");
    let short = read(&[None, Some((0.001, 0.005)), Some((0.002, 0.005))]);
    assert!(
        (short[1].unwrap() - 0.3).abs() < 1e-12 && short[1] == short[2],
        "{short:?}"
    );
    assert_eq!(read(&[None, Some((0.0, 0.0))]), vec![None, None]);
}

/// A straight piece of a finished path: from, to, the radius of the disc it
/// is taken to sweep, the radius it is asked about where it is fed as air,
/// the move it is of, and whether that move is an arc.
#[derive(Clone, Copy)]
struct Piece {
    a: DVec3,
    b: DVec3,
    sweeps: f64,
    air: Option<f64>,
    of: usize,
    arc: bool,
}

/// A whole turn level at height `z` in a finished path, as a helix ends:
/// about `centre`, `radius` from it, and how many pieces of the path there
/// are up to its end.
struct Turn {
    centre: DVec2,
    radius: f64,
    z: f64,
    pieces: usize,
}

/// Chords a finished arc is read as fall short of it by no more than this.
const SAG: f64 = 1e-3;

/// `path` as the run leaves it, as straight pieces: smoothed to `smoothing`
/// where given ([`camcraft_toolpath::path::fit::fit_arcs`]), then each point rounded to a
/// ten-thousandth of an inch, the coarsest a shipped post writes; each feeding
/// move taken to sweep the disc of a flat tool `radius` across, an arc as
/// chords [`SAG`] short of it with the tool drawn that much narrower, so the
/// stock worked out from them holds no less than stands. A way across fed
/// faster than `set` is fed as air, and asked about at the tool's radius, an
/// arc's chords at that and their sag, so the question errs toward finding
/// stock. With the whole turns it makes level.
fn finished(
    path: &Toolpath,
    set: f64,
    radius: f64,
    smoothing: Option<f64>,
) -> (Vec<Piece>, Vec<Turn>) {
    use camcraft_toolpath::path::toolpath::MoveKind;
    const GRID: f64 = 0.00254;
    let smoothed = match smoothing {
        Some(t) => camcraft_toolpath::path::fit::fit_arcs(path, t).unwrap().0,
        None => path.clone(),
    };
    let posted = |p: DVec3| {
        dvec3(
            (p.x / GRID).round() * GRID,
            (p.y / GRID).round() * GRID,
            p.z,
        )
    };
    let moves = smoothed.moves();
    let (mut pieces, mut turns) = (Vec::new(), Vec::new());
    let Some(first) = moves.first() else {
        return (pieces, turns);
    };
    let mut from = posted(first.to);
    for (of, m) in moves.iter().enumerate().skip(1) {
        let to = posted(m.to);
        let sweeps = m.feed.is_some()
            && !matches!(m.role, MoveRole::Rapid | MoveRole::Link | MoveRole::Retract);
        let air = m.role == MoveRole::Transition && m.feed.is_some_and(|f| f > set * (1.0 + 1e-9));
        if sweeps {
            match m.kind {
                MoveKind::Linear => pieces.push(Piece {
                    a: from,
                    b: to,
                    sweeps: radius,
                    air: air.then_some(radius),
                    of,
                    arc: false,
                }),
                MoveKind::Arc(arc) => {
                    let mut at = from;
                    for p in m.chords(from, SAG) {
                        let p = posted(p);
                        pieces.push(Piece {
                            a: at,
                            b: p,
                            sweeps: radius - SAG,
                            air: air.then_some(radius + SAG),
                            of,
                            arc: true,
                        });
                        at = p;
                    }
                    if (arc.sweep.abs() - TAU).abs() < 1e-6 && (to.z - from.z).abs() < 1e-9 {
                        let centre = arc.centre.truncate();
                        turns.push(Turn {
                            centre,
                            radius: to.truncate().distance(centre),
                            z: to.z,
                            pieces: pieces.len(),
                        });
                    }
                }
            }
        }
        from = to;
    }
    (pieces, turns)
}

/// The points `pitch` apart between `lo` and `hi` that `within` keeps where
/// stock stands at height `z` after `pieces`: in one of the `blocks` that
/// stands above it, and not within the disc a piece sweeps where its tip is
/// no higher than `z`. Stock narrower than `pitch` times the square root of
/// two may stand between them unseen.
fn standing(
    pieces: &[Piece],
    blocks: &[(DVec2, DVec2, f64)],
    z: f64,
    (lo, hi): (DVec2, DVec2),
    pitch: f64,
    within: impl Fn(DVec2) -> bool,
) -> Vec<DVec2> {
    let near = |p: DVec2, a: DVec2, b: DVec2| camcraft_geom::mesh::distance_to_segment(p, a, b);
    let nx = ((hi.x - lo.x) / pitch).ceil() as usize + 1;
    let ny = ((hi.y - lo.y) / pitch).ceil() as usize + 1;
    let at = |i: usize, j: usize| lo + dvec2(i as f64, j as f64) * pitch;
    let mut up = vec![false; nx * ny];
    for j in 0..ny {
        for k in 0..nx {
            let p = at(k, j);
            up[j * nx + k] = within(p)
                && blocks
                    .iter()
                    .any(|&(l, h, top)| top > z + 1e-9 && p.cmpge(l).all() && p.cmple(h).all());
        }
    }
    for piece in pieces {
        let (p, q, r) = (piece.a, piece.b, piece.sweeps);
        // The part of it whose tip is no higher than the level.
        let (lowest, highest) = (p.z.min(q.z), p.z.max(q.z));
        if lowest > z + 1e-9 {
            continue;
        }
        let (p, q) = if highest <= z + 1e-9 {
            (p.truncate(), q.truncate())
        } else {
            let t = (z + 1e-9 - p.z) / (q.z - p.z);
            let cut = p.lerp(q, t).truncate();
            if p.z <= q.z {
                (p.truncate(), cut)
            } else {
                (cut, q.truncate())
            }
        };
        let (l, h) = (p.min(q) - DVec2::splat(r), p.max(q) + DVec2::splat(r));
        if l.x > hi.x || l.y > hi.y || h.x < lo.x || h.y < lo.y {
            continue;
        }
        let k0 = ((l.x - lo.x) / pitch).floor().max(0.0) as usize;
        let j0 = ((l.y - lo.y) / pitch).floor().max(0.0) as usize;
        let k1 = (((h.x - lo.x) / pitch).ceil().max(0.0) as usize + 1).min(nx);
        let j1 = (((h.y - lo.y) / pitch).ceil().max(0.0) as usize + 1).min(ny);
        for j in j0..j1 {
            for k in k0..k1 {
                let s = &mut up[j * nx + k];
                if *s && near(at(k, j), p, q) < r {
                    *s = false;
                }
            }
        }
    }
    (0..ny)
        .flat_map(|j| (0..nx).map(move |k| (k, j)))
        .filter(|&(k, j)| up[j * nx + k])
        .map(|(k, j)| at(k, j))
        .collect()
}

/// What [`air_clearance`] found.
#[derive(Debug)]
struct AirClearance {
    /// How much further than the radius asked the nearest stock stands
    /// from any move fed as air, in millimetres: negative where nearer.
    least: f64,
    /// The moves fed as air asked, and of them the arcs.
    moves: usize,
    arcs: usize,
    /// The points of stock found within the band past the radius asked.
    points: usize,
}

/// How near the stock every move fed as air among `pieces` comes, asked of
/// stock worked out from the moves before it alone ([`standing`]), points
/// `pitch` apart, up to `band` past the radius each is asked about.
fn air_clearance(
    pieces: &[Piece],
    blocks: &[(DVec2, DVec2, f64)],
    pitch: f64,
    band: f64,
) -> AirClearance {
    let near = |p: DVec2, a: DVec2, b: DVec2| camcraft_geom::mesh::distance_to_segment(p, a, b);
    let mut found = AirClearance {
        least: f64::INFINITY,
        moves: 0,
        arcs: 0,
        points: 0,
    };
    let mut last = None;
    for (i, piece) in pieces.iter().enumerate() {
        let Some(ask) = piece.air else {
            continue;
        };
        let (a, b) = (piece.a, piece.b);
        assert!(
            (a.z - b.z).abs() < 1e-9,
            "a move fed as air at one level: {a} {b}"
        );
        if last != Some(piece.of) {
            found.moves += 1;
            found.arcs += usize::from(piece.arc);
            last = Some(piece.of);
        }
        let (a2, b2) = (a.truncate(), b.truncate());
        let reach = ask + band;
        let box_ = (
            a2.min(b2) - DVec2::splat(reach),
            a2.max(b2) + DVec2::splat(reach),
        );
        let up = standing(&pieces[..i], blocks, a.z, box_, pitch, |p| {
            near(p, a2, b2) < reach
        });
        found.points += up.len();
        for p in up {
            found.least = found.least.min(near(p, a2, b2) - ask);
        }
    }
    found
}

/// The question [`no_move_fed_as_air_comes_near_the_stock`] asks answers
/// both ways, for a straight move and for an arc smoothing makes of straight
/// ones: fed as air past a block's flat face, two hundredths of a millimetre
/// clear of the tool where it comes nearest, it finds the stock that far
/// past the radius, and two hundredths inside, that far within it, to the
/// pitch of the points it asks: up to that much further than it is.
#[test]
fn a_move_fed_as_air_past_a_block_is_found_as_near_as_it_goes() {
    // Along `y` by the face, and round a circle 20 mm in radius whose
    // furthest point along `x` is as near it: at x 20, both.
    let straight = vec![dvec3(20.0, -8.0, -1.0), dvec3(20.0, 8.0, -1.0)];
    let round = (-8..=8)
        .map(|k| (f64::from(k) * 5.0).to_radians())
        .map(|t| dvec3(20.0 * t.cos(), 20.0 * t.sin(), -1.0))
        .collect();
    let (set, pitch, band) = (1000.0, 0.01, 0.5);
    for (name, points, arcs) in [("straight", straight, 0), ("an arc", round, 1)] {
        for clear in [0.02, -0.02] {
            let mut path = Toolpath::new();
            for (k, &p) in points.iter().enumerate() {
                if k == 0 {
                    path.rapid_to(p).unwrap();
                } else {
                    path.feed_to(p, MoveRole::Transition, 2.0 * set).unwrap();
                }
            }
            let face = 20.0 + R + clear;
            let block = [(dvec2(face, -20.0), dvec2(face + 20.0, 20.0), 0.0)];
            let (pieces, _) = finished(&path, set, R, Some(0.1));
            let found = air_clearance(&pieces, &block, pitch, band);
            eprintln!("{name}, {clear} mm clear: {found:?}");
            assert_eq!((found.moves, found.arcs), (1, arcs), "{name}: {found:?}");
            // Never further than it is by more than the points' pitch, nor
            // nearer by more than an arc's sag; and a post's rounding, half
            // a step of its grid on each axis.
            let rounded = 0.0018;
            assert!(
                found.least > clear - SAG - rounded && found.least < clear + pitch + rounded,
                "{name}: {clear} mm clear, found {found:?}"
            );
            assert_eq!(found.least >= 0.0, clear > 0.0, "{name}: {found:?}");
        }
    }
}

/// Fed from the cut, no move fed as air comes within the tool's radius of
/// stock, as the run leaves the moves, smoothed to ten times the job's
/// tolerance and not smoothed, asked of stock worked out from the finished
/// moves alone ([`air_clearance`]), arcs smoothing made of them included:
/// round a block standing in the stock, with ways across past what each
/// level has still to cut, drawn taut round it, and, smoothed, once more with
/// the ways kept off it by three times what smoothing may move them; and two
/// drafted pockets entered down helixes wider than the tool, cut a level at a time with fine levels between them
/// over what the levels below cleared, each core a helix leaves standing
/// after it and gone by the end; and a round boss. Smoothing makes arcs of
/// some ways kept off the block. Each case has moves fed as air to ask, but the
/// block's taut ways smoothed: they pass nearer the stock than a move fed as
/// air may, so there may be none.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn no_move_fed_as_air_comes_near_the_stock() {
    let tolerance = params().tolerance;
    let pitch = 0.01;
    // For the cores, 1.5 mm in radius: fine enough to see one by far.
    const CORE_PITCH: f64 = 0.03;
    // What was roughed, how, and the blocks it was roughed from.
    struct Case {
        name: &'static str,
        path: Toolpath,
        set: f64,
        blocks: Vec<(DVec2, DVec2, f64)>,
        smoothing: Option<f64>,
        // Whether it may have no move fed as air.
        may_have_none: bool,
    }
    let mut cases: Vec<Case> = Vec::new();
    for smoothing in [None, Some(10.0 * tolerance)] {
        // A block standing in the stock.
        for clearance in std::iter::once(0.0).chain(smoothing.map(|s| 3.0 * s)) {
            use camcraft_geom::synthetic;
            use camcraft_job::tool_shape::Flat;
            use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
            let mesh = synthetic::cuboid(dvec3(0.0, 0.0, 0.0), dvec3(40.0, 20.0, 10.0));
            let flat = Flat::new(R).unwrap();
            let tool = EffectiveTool::new(&flat, Allowance::new(0.5, 0.5).unwrap()).unwrap();
            let mut reach = LevelReach::new(&mesh, &tool, 0.01).unwrap();
            let mut p = params();
            p.top = 14.0;
            p.bottom = 0.0;
            p.stepdown = 6.0;
            p.feed_from_cut = true;
            p.machine_moves = true;
            p.smoothing = smoothing;
            p.stay_down_clearance = clearance;
            let area = rect(-20.0, -20.0, 60.0, 40.0);
            let stocks = vec![(dvec2(-10.0, -10.0), dvec2(50.0, 30.0), 14.0)];
            let cut = adaptive_rough(&mut reach, &area, &stocks, tool.base(), &p).unwrap();
            let (path, _) = fed(cut, Some(router(4000.0)));
            cases.push(Case {
                name: if clearance > 0.0 {
                    "a block in the stock, the ways kept off it"
                } else {
                    "a block in the stock"
                },
                path,
                set: FEEDS.cut,
                blocks: stocks,
                smoothing,
                may_have_none: smoothing.is_some() && clearance == 0.0,
            });
        }
        // Two drafted pockets, helixes wider than the tool.
        {
            let centres = [dvec2(16.0, 16.0), dvec2(44.0, 16.0)];
            let knots = [(0.0, -8.0), (7.0, -8.0), (11.0, 0.0)];
            let mesh = surface(dvec2(0.0, 0.0), dvec2(60.0, 32.0), 120, |p| {
                centres
                    .iter()
                    .map(|c| profile(p.distance(*c), &knots))
                    .fold(f64::INFINITY, f64::min)
            });
            let (lo, hi) = (dvec2(0.0, 0.0), dvec2(60.0, 32.0));
            let mut p = params();
            p.feed_from_cut = true;
            p.machine_moves = true;
            p.smoothing = smoothing;
            p.helix_radius = 4.5;
            let (path, report) = rough_fine(&mesh, lo, hi, &p);
            assert!(report.fine_levels >= 6, "{report:?}");
            assert!(report.helixes >= 2, "{report:?}");
            cases.push(Case {
                name: "two drafted pockets",
                path,
                set: FEEDS.cut,
                blocks: vec![(lo, hi, 0.0)],
                smoothing,
                may_have_none: false,
            });
        }
        // A round boss, the ways across kept a millimetre clear of the stock:
        // whole legs of one round the boss are in air one after another.
        {
            let (lo, hi) = (dvec2(0.0, 0.0), dvec2(50.0, 50.0));
            let mesh = surface(lo, hi, 120, |p| {
                profile(
                    p.distance(dvec2(25.0, 25.0)),
                    &[(0.0, 0.0), (12.0, 0.0), (13.0, -8.0)],
                )
            });
            let mut p = params();
            p.feed_from_cut = true;
            p.machine_moves = true;
            p.smoothing = smoothing;
            p.stay_down_clearance = 1.0;
            let (path, _) = rough_fine(&mesh, lo, hi, &p);
            cases.push(Case {
                name: "a round boss",
                path,
                set: FEEDS.cut,
                blocks: vec![(lo, hi, 0.0)],
                smoothing,
                may_have_none: false,
            });
        }
    }
    let band = 0.5;
    for Case {
        name,
        path,
        set,
        blocks,
        smoothing,
        may_have_none,
    } in &cases
    {
        let (pieces, turns) = finished(path, *set, R, *smoothing);
        let found = air_clearance(&pieces, blocks, pitch, band);
        eprintln!(
            "{name}, smoothed to {smoothing:?}: {} move(s) fed as air, {} of them arcs, {} point(s) \
             of stock within {band} mm past the radius asked, the nearest {:.4} mm past it",
            found.moves, found.arcs, found.points, found.least
        );
        let none = *may_have_none && found.moves == 0;
        assert!(found.moves > 0 || none, "{name}: nothing fed as air");
        assert!(
            found.points > 0 || none,
            "{name}: no stock near any move fed as air: {found:?}"
        );
        assert!(
            found.least >= 0.0,
            "{name}, smoothed to {smoothing:?}: stock {} mm inside the tool",
            found.least
        );
        if name.contains("kept off it") {
            assert!(found.arcs > 0, "{name}: no arc fed as air: {found:?}");
        }
        // Each helix's last turn, level all round: just after it the core of
        // one wider than the tool stands, and by the end nothing stands
        // within the ring it swept, the core included.
        let mut cores = 0;
        for t in &turns {
            let ring = t.radius + R - 2.0 * CORE_PITCH;
            let within = |k: usize| {
                standing(
                    &pieces[..k],
                    blocks,
                    t.z,
                    (t.centre - DVec2::splat(ring), t.centre + DVec2::splat(ring)),
                    CORE_PITCH,
                    |p| p.distance(t.centre) < ring,
                )
                .len()
            };
            if t.radius > R + 0.5 {
                assert!(within(t.pieces) > 0, "{name}: no core at {}", t.centre);
                cores += 1;
            }
            let left = within(pieces.len());
            assert_eq!(
                left, 0,
                "{name}: points standing in the helix at {} {}",
                t.centre, t.z
            );
        }
        eprintln!(
            "{name}: {} helix(es), {cores} of them left a core, all gone by the end",
            turns.len()
        );
        if name.contains("pockets") {
            assert!(cores >= 2, "{name}: {cores} core(s)");
        }
    }
}
