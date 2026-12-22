//! The sweep through a stock with something beneath its tops (decision 0079).

use std::time::Instant;

use camcraft_geom::arc::Arc;
use glam::{dvec2, dvec3};

use super::*;
use crate::stock::under::Under;
use crate::stock::{MoveClass, MoveCut, UnderBuilder};

struct Flat(f64);
impl SweptTool for Flat {
    fn max_radius(&self) -> f64 {
        self.0
    }
    fn height_at(&self, d: f64) -> Option<f64> {
        (d <= self.0).then_some(0.0)
    }
}

struct Ball(f64);
impl SweptTool for Ball {
    fn max_radius(&self) -> f64 {
        self.0
    }
    fn height_at(&self, d: f64) -> Option<f64> {
        (d <= self.0).then(|| self.0 - (self.0 * self.0 - d * d).max(0.0).sqrt())
    }
}

/// A block 10 mm square and 10 high at 0.5 mm, floor at 0, with `take`
/// taking what it will from beneath each column's top.
fn carried(take: impl Fn(&mut UnderBuilder, u32, u32)) -> Stock {
    let s = Stock::block(dvec2(0.0, 0.0), dvec2(10.0, 10.0), 10.0, 0.0, 0.5).unwrap();
    let (nx, ny) = (s.top().nx(), s.top().ny());
    let mut b = UnderBuilder::new(s);
    for iy in 0..ny {
        for ix in 0..nx {
            take(&mut b, ix, iy);
        }
    }
    let s = b.build().unwrap();
    assert!(s.under().is_some());
    s
}

/// From `from` to `to`, as `class`: a start and one move.
fn pass(from: DVec3, to: DVec3, class: MoveClass) -> [SimMove; 2] {
    [from, to].map(|to| SimMove {
        to,
        class,
        arc: None,
    })
}

/// A level pass across the block along `y`, at `z`.
fn across(y: f64, z: f64, class: MoveClass) -> [SimMove; 2] {
    pass(dvec3(-5.0, y, z), dvec3(15.0, y, z), class)
}

/// A void under the cut: the top falls to the material under it, and only
/// there; and a cut through the material under it takes it down as usual.
#[test]
fn a_cut_into_a_void_leaves_the_material_under_it() {
    let mut s = carried(|b, ix, iy| b.remove(ix, iy, 4.0, 7.0));
    s.sweep(&across(5.0, 5.0, MoveClass::MayCut), &Flat(1.0));
    assert_eq!(s.top().get(3, 10), Some(4.0));
    assert_eq!(s.top().get(3, 0), Some(10.0));
    s.sweep(&across(0.0, 2.0, MoveClass::MayCut), &Flat(1.0));
    assert_eq!(s.top().get(3, 0), Some(2.0));
    assert_eq!(s.intervals(3, 0).collect::<Vec<_>>(), [(0.0, 2.0)]);
}

/// A column cut under its bottom holds nothing: its top is the floor.
#[test]
fn a_column_cut_through_empties_to_the_floor() {
    let mut s = carried(|b, ix, iy| b.remove(ix, iy, -1.0, 3.0));
    s.sweep(&across(5.0, 1.0, MoveClass::MayCut), &Flat(1.0));
    assert_eq!(s.top().get(3, 10), Some(0.0));
    assert_eq!(s.intervals(3, 10).count(), 0);
    assert_eq!(s.standing(3, 10, -100.0, 100.0), 0.0);
    // Its neighbours out of reach are as they were.
    assert_eq!(s.intervals(3, 0).collect::<Vec<_>>(), [(3.0, 10.0)]);
}

/// Looks at the stock before some of the moves, keeping what it sees, and what
/// it is told each move cut; the moves it looks at chosen by `at`.
struct Looks<'f> {
    at: &'f dyn Fn(usize) -> bool,
    seen: Vec<(usize, u64)>,
    cuts: Vec<(usize, u64, u64)>,
}

impl<'f> Looks<'f> {
    fn new(at: &'f dyn Fn(usize) -> bool) -> Self {
        Self {
            at,
            seen: Vec::new(),
            cuts: Vec::new(),
        }
    }
}

/// The tops of a stock, bit for bit, as one number.
fn tops(s: &Stock) -> u64 {
    s.top().data().iter().fold(0xcbf2_9ce4_8422_2325, |h, v| {
        (h ^ u64::from(v.to_bits())).wrapping_mul(0x0100_0000_01b3)
    })
}

impl Watcher for Looks<'_> {
    fn looks(&self, i: usize) -> bool {
        (self.at)(i)
    }

    fn before(&mut self, stock: &Stock, i: usize) {
        assert!((self.at)(i), "shown move {i}, not asked for");
        assert_eq!(self.cuts.len(), i - 1, "a cut before move {i} not told");
        self.seen.push((i, tops(stock)));
    }

    fn cut(&mut self, i: usize, cut: MoveCut) {
        assert_eq!(self.cuts.len(), i - 1, "move {i} told out of turn");
        self.cuts
            .push((i, cut.deepest.to_bits(), cut.removed.to_bits()));
    }
}

/// Moves that wait and cut together leave the stock as each cutting at once
/// does, bit for bit, and what is said of each cut, what a rapid or the rest of
/// the tool met, and what is seen between moves are the same: however often
/// something looks and however few may wait, on any number of threads, with a
/// ball and a flat, over something beneath and over nothing, with a shank that
/// meets it and without.
#[test]
fn moves_that_wait_cut_as_each_at_once() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut run = move |lo: f64, hi: f64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        #[allow(clippy::cast_precision_loss)]
        let t = (seed >> 11) as f64 / (1u64 << 53) as f64;
        lo + (hi - lo) * t
    };
    // A wandering path of short moves, level, sloping and upright, some rapid,
    // some arcs, now and then a long one.
    let mut at = dvec3(5.0, 5.0, 9.0);
    let mut moves = vec![SimMove {
        to: at,
        class: MoveClass::Rapid,
        arc: None,
    }];
    while moves.len() < 1500 {
        let far = if run(0.0, 1.0) < 0.05 { 9.0 } else { 0.7 };
        let kind = run(0.0, 1.0);
        let mut to = at + dvec3(run(-far, far), run(-far, far), run(-0.6, 0.5));
        if kind < 0.4 {
            to.z = at.z;
        } else if kind < 0.5 {
            to = dvec3(at.x, at.y, to.z);
        }
        to = to.clamp(dvec3(-2.0, -2.0, -0.5), dvec3(22.0, 22.0, 11.0));
        let ab = (to - at).truncate();
        let arc = (kind < 0.2 && ab.length() > 0.1).then(|| {
            let mid = (at + to).truncate() / 2.0;
            // Its middle to the left of the way, three tenths of it off.
            Arc {
                centre: (mid + dvec2(-ab.y, ab.x) * 0.3).extend(at.z),
                axis: DVec3::Z,
                sweep: 2.0 * (0.5f64 / 0.3).atan(),
            }
        });
        let class = if run(0.0, 1.0) < 0.1 {
            MoveClass::Rapid
        } else {
            MoveClass::MayCut
        };
        moves.push(SimMove { to, class, arc });
        at = to;
    }
    let plain = Stock::block(dvec2(0.0, 0.0), dvec2(20.0, 20.0), 10.0, 0.0, 0.1).unwrap();
    let voids = {
        let mut b = UnderBuilder::new(plain.clone());
        for iy in 0..plain.top().ny() {
            for ix in 0..plain.top().nx() {
                if (ix / 20 + iy / 20) % 3 == 0 {
                    b.remove(ix, iy, 4.0, 6.5);
                }
            }
        }
        b.build().unwrap()
    };
    /// A shank as wide as this that starts this high.
    struct Shank(f64, f64);
    impl SweptTool for Shank {
        fn max_radius(&self) -> f64 {
            self.0
        }
        fn height_at(&self, d: f64) -> Option<f64> {
            (d <= self.0).then_some(self.1)
        }
    }
    fn check(stock: &Stock, moves: &[SimMove], tool: &impl SweptTool) {
        let each = |_: usize| true;
        let none = |_: usize| false;
        let some = |i: usize| i.is_multiple_of(97) || (700..720).contains(&i);
        for shank in [None, Some(Shank(1.4, 2.5)), Some(Shank(1.0, 60.0))] {
            let sweep = |at: &dyn Fn(usize) -> bool, most: usize| {
                let mut s = stock.clone();
                let mut watch = Looks::new(at);
                let said = match &shank {
                    None => {
                        let none = None::<&mut Guard<'_, Shank>>;
                        s.sweep_looking(moves, tool, none, &mut watch, most)
                    }
                    Some(b) => {
                        let mut guard = Guard::new(&s, b, 0.05);
                        s.sweep_looking(moves, tool, Some(&mut guard), &mut watch, most)
                    }
                };
                (s, said, watch.seen, watch.cuts)
            };
            let at_once = sweep(&each, MOST_WAITING);
            for threads in [1, 8, 12] {
                let pool = rayon::ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()
                    .unwrap();
                // As many waiting as ship, fewer, and none: every move at once.
                let seen = [&none as &(dyn Fn(usize) -> bool + Sync), &some];
                for (at, most) in seen
                    .into_iter()
                    .flat_map(|at| [MOST_WAITING, 1 << 14, 1].map(|most| (at, most)))
                {
                    let got = pool.install(|| sweep(at, most));
                    assert!(tops(&got.0) == tops(&at_once.0) && got.0 == at_once.0);
                    assert_eq!(got.1, at_once.1, "{threads} threads");
                    assert!(got.3 == at_once.3, "{threads} threads: the cuts told");
                    assert!(got.2.iter().all(|s| at_once.2.contains(s)));
                    assert_eq!(got.2.len(), (1..moves.len()).filter(|&i| at(i)).count());
                }
            }
            if let Some(Shank(_, high)) = shank {
                let met = !at_once.1.1.is_empty();
                assert_eq!(met, high < 10.0, "the shank met something");
            }
            assert!(at_once.1.0.rapid_contacts > 0);
        }
    }
    for stock in [&plain, &voids] {
        check(stock, &moves, &Ball(1.5));
        check(stock, &moves, &Flat(1.2));
    }
}

/// Let go of with moves still waiting, a sweep has cut the stock by them and
/// told of them, and its guard is kept to the stock.
#[test]
fn a_sweep_let_go_of_early_has_cut_all_it_was_given() {
    let block = || Stock::block(dvec2(0.0, 0.0), dvec2(10.0, 10.0), 10.0, 0.0, 0.1).unwrap();
    let ends = [(2.0, 8.0), (7.0, 7.0), (7.5, 5.5), (3.0, 4.0)].map(|(x, z)| dvec3(x, 5.0, z));
    let moves = ends.map(|to| SimMove {
        to,
        class: MoveClass::MayCut,
        arc: None,
    });
    let (tool, body) = (Ball(1.5), Flat(2.0));
    let none = |_: usize| false;
    fn early(
        s: &mut Stock,
        (tool, body): (&Ball, &mut Guard<'_, Flat>),
        moves: &[SimMove],
        watch: &mut Looks<'_>,
    ) -> Option<()> {
        let mut making = Making::new(s, (tool, &Solid), Some(body), watch, MOST_WAITING);
        for (i, pair) in moves.windows(2).enumerate() {
            making.add(i + 1, pair[0].to, &pair[1]);
        }
        None?;
        making.finish();
        Some(())
    }
    let mut left = block();
    let mut guard = Guard::new(&left, &body, 0.05);
    let mut watch = Looks::new(&none);
    assert!(early(&mut left, (&tool, &mut guard), &moves, &mut watch).is_none());
    let mut made = block();
    let mut kept = Guard::new(&made, &body, 0.05);
    let mut told = Looks::new(&none);
    made.sweep_guarded(&moves, &tool, &mut kept, &mut told);
    assert!(left == made && left != block());
    assert_eq!(watch.cuts, told.cuts);
    assert_eq!(watch.cuts.len(), 3);
    let rise = |g: &Guard<'_, Flat>, s: &Stock| g.rise_at(s, dvec3(5.0, 5.0, 1.0));
    assert_eq!(rise(&guard, &left).to_bits(), rise(&kept, &made).to_bits());
    assert!(rise(&guard, &left) > 1.0);
}

/// Each move's cut, as the sweep tells it.
#[derive(Default)]
struct Cuts(Vec<MoveCut>);

impl Watcher for Cuts {
    fn before(&mut self, _: &Stock, _: usize) {}

    fn cut(&mut self, _: usize, cut: MoveCut) {
        self.0.push(cut);
    }
}

/// What the moves of a sweep took, added up, is what the material's volume
/// fell by, though they cut down through voids: level, straight down and
/// sloping, with a ball and a flat.
#[test]
fn what_a_sweep_takes_is_what_the_volume_falls_by() {
    let mut s = carried(|b, ix, iy| {
        b.remove(ix, iy, 4.0, 6.0);
        b.remove(ix, iy, 7.5, 8.0);
        if ix < 8 {
            b.remove(ix, iy, -1.0, 1.25);
        }
    });
    let moves = [
        (dvec3(-2.0, 2.0, 9.0), MoveClass::MayCut),
        (dvec3(12.0, 2.0, 9.0), MoveClass::MayCut),
        (dvec3(12.0, 4.0, 7.0), MoveClass::MayCut),
        (dvec3(-2.0, 4.0, 7.0), MoveClass::MayCut),
        (dvec3(3.0, 6.0, 5.0), MoveClass::MayCut),
        (dvec3(3.0, 6.0, 0.5), MoveClass::MayCut),
        (dvec3(8.0, 8.0, 3.0), MoveClass::MayCut),
        (dvec3(1.0, 9.0, 4.5), MoveClass::MayCut),
    ]
    .map(|(to, class)| SimMove {
        to,
        class,
        arc: None,
    });
    let mut cuts = Cuts::default();
    let report = s.apply_watched(&moves, &Ball(1.3), &mut cuts);
    let took: f64 = cuts.0.iter().map(|c| c.removed).sum();
    assert!(report.removed_mm3 > 10.0, "{}", report.removed_mm3);
    assert!(
        (took - report.removed_mm3).abs() < 1e-9 * report.removed_mm3.max(1.0),
        "{took} taken, the volume fell {}",
        report.removed_mm3
    );
    let before = s.volume();
    let mut cuts = Cuts::default();
    let report = s.apply_watched(
        &moves.map(|m| SimMove {
            to: m.to - dvec3(0.0, 0.0, 0.75),
            ..m
        }),
        &Flat(0.9),
        &mut cuts,
    );
    let took: f64 = cuts.0.iter().map(|c| c.removed).sum();
    assert!((before - s.volume() - report.removed_mm3).abs() < 1e-9);
    assert!(
        (took - report.removed_mm3).abs() < 1e-9 * report.removed_mm3.max(1.0),
        "{took} taken, the volume fell {}",
        report.removed_mm3
    );
}

/// How deep a cut went is how much material it went through, not the air of
/// a void it went down through: a cut's deepest, and a rapid's.
#[test]
fn how_deep_counts_material_not_the_void() {
    // Material from 0 to 4 and from 9 to 10.
    let fresh = carried(|b, ix, iy| b.remove(ix, iy, 4.0, 9.0));
    let mut s = fresh.clone();
    let mut cuts = Cuts::default();
    s.sweep_watched(&across(5.0, 5.0, MoveClass::MayCut), &Flat(1.0), &mut cuts);
    assert_eq!(cuts.0.len(), 1);
    assert_eq!(cuts.0[0].deepest, 1.0);
    // Ten cells across the block, five rows, a millimetre each.
    let cells = f64::from(s.top().nx()) * 5.0;
    assert!(
        (cuts.0[0].removed - cells * 0.25).abs() < 1e-9,
        "{:?}",
        cuts.0[0]
    );

    // A rapid at the same height, through the same column: one contact,
    // a millimetre deep.
    let mut r = fresh.clone();
    let swept = r.sweep(&across(5.0, 5.0, MoveClass::Rapid), &Flat(1.0));
    assert_eq!(swept.rapid_contacts, 1);
    assert_eq!(swept.deepest_rapid_contact_mm, 1.0);
    // Again, over what is left: the void, then nothing to touch.
    let swept = r.sweep(&across(5.0, 4.5, MoveClass::Rapid), &Flat(1.0));
    assert_eq!(swept.rapid_contacts, 0);
    // Down into the material under the void: a millimetre of it, though the
    // top was 7 mm above.
    let swept = r.sweep(&across(5.0, 3.0, MoveClass::Rapid), &Flat(1.0));
    assert_eq!(swept.rapid_contacts, 1);
    assert_eq!(swept.deepest_rapid_contact_mm, 1.0);
}

/// Level passes across a block `size` square, `step` apart, at each of
/// `depths`, back and forth.
fn raster(size: f64, step: f64, depths: &[f64]) -> Vec<(DVec3, DVec3)> {
    let mut out = Vec::new();
    for &z in depths {
        let mut y = 0.0;
        let mut forward = true;
        while y <= size {
            let (a, b) = if forward {
                (-5.0, size + 5.0)
            } else {
                (size + 5.0, -5.0)
            };
            out.push((dvec3(a, y, z), dvec3(b, y, z)));
            forward = !forward;
            y += step;
        }
    }
    out
}

/// Seconds each round of `run` took, `rounds` times, best first.
fn times(mut run: impl FnMut() -> Stock, rounds: usize) -> Vec<f64> {
    let mut t: Vec<f64> = (0..rounds)
        .map(|_| {
            let at = Instant::now();
            let s = run();
            let took = at.elapsed().as_secs_f64();
            std::hint::black_box(s);
            took
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t
}

/// A way to cut the grid, to time.
type Run<'a> = Box<dyn Fn() -> Stock + 'a>;

/// Measurement 2 of decision 0079: the time to lower rows through the loop,
/// with nothing beneath ([`Solid`]), a bottom and voids beneath. For a
/// release build:
/// `cargo test -p camcraft-sim --release --lib stock::sweep::tests::lowering_rows_timed -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run by hand in a release build: decision 0079"]
fn lowering_rows_timed() {
    // 200 mm square at 0.05 mm: 16 million cells.
    let (size, pitch, top) = (200.0, 0.05, 20.0);
    let base = Stock::block(dvec2(0.0, 0.0), dvec2(size, size), top, 0.0, pitch).unwrap();
    let (nx, ny) = (base.top().nx(), base.top().ny());
    // A 6 mm flat mill 2 mm deep, then 2 mm more, 4 mm apart; then a 6 mm
    // ball across it at 4.5 mm deep, 1.5 mm apart.
    let flat = raster(size, 4.0, &[top - 2.0, top - 4.0]);
    let ball = raster(size, 1.5, &[top - 4.5]);
    let cells = f64::from(nx) * f64::from(ny);
    eprintln!(
        "grid {nx} x {ny} = {:.1} M cells; {} flat passes, {} ball passes",
        cells / 1e6,
        flat.len(),
        ball.len()
    );
    // Each column of the grid with what `void` takes out of it, or with
    // its bottom raised to 1 when it takes nothing.
    let beneath = |void: Option<(f32, f32)>| -> Under {
        let mut b = UnderBuilder::new(base.clone());
        for iy in 0..ny {
            for ix in 0..nx {
                match void {
                    Some((lo, hi)) => b.remove(ix, iy, lo, hi),
                    None => b.remove(ix, iy, -1.0, 1.0),
                }
            }
        }
        b.under().unwrap()
    };
    // A bottom only; a void under every cut (the same work as with none,
    // every lookup walking a void); a void from 13 to 17 that the second
    // pass cuts into, so that the top falls to 13 and the ball after it
    // finds less to cut.
    let under = [
        beneath(None),
        beneath(Some((5.0, 8.0))),
        beneath(Some((13.0, 17.0))),
    ];
    for (u, case) in under
        .iter()
        .zip(["a bottom only", "a void in every column"])
    {
        eprintln!("beneath, {case}: {} MB", u.bytes() / 1_000_000);
    }
    fn cut<B: Beneath>(
        base: &Stock,
        flat: &[(DVec3, DVec3)],
        ball: &[(DVec3, DVec3)],
        beneath: &B,
    ) -> Stock {
        let mut s = base.clone();
        for &(a, b) in flat {
            s.stamp_level(a, b, &Flat(3.0), beneath);
        }
        for &(a, b) in ball {
            s.stamp_level(a, b, &Ball(3.0), beneath);
        }
        s
    }
    // The clone of the grid each round costs, alone.
    let clone = times(|| base.clone(), 5);
    eprintln!("clone of the grid alone: best {:.3} s", clone[0]);
    let rounds = 7;
    // Interleaved, so whatever else the machine does falls on all alike.
    let mut all: Vec<(String, Vec<f64>)> = Vec::new();
    for _ in 0..rounds {
        let (b0, f0, b1) = (&base, &flat, &ball);
        let mut runs: Vec<(String, Run<'_>)> = vec![
            ("Solid".into(), Box::new(move || cut(b0, f0, b1, &Solid))),
            (
                "Solid again".into(),
                Box::new(move || cut(b0, f0, b1, &Solid)),
            ),
        ];
        for (u, case) in under
            .iter()
            .zip(["bottom only", "void under the cut", "void cut into"])
        {
            runs.push((
                format!("Under, {case}"),
                Box::new(move || cut(b0, f0, b1, u)),
            ));
        }
        for (name, run) in runs {
            let t = times(run, 1)[0];
            match all.iter_mut().find(|(n, _)| *n == name) {
                Some((_, v)) => v.push(t),
                None => all.push((name, vec![t])),
            }
        }
    }
    for (name, mut t) in all {
        t.sort_by(f64::total_cmp);
        eprintln!(
            "{name:32} best {:.3} s, median {:.3} s, worst {:.3} s",
            t[0],
            t[t.len() / 2],
            t[t.len() - 1]
        );
    }
}
