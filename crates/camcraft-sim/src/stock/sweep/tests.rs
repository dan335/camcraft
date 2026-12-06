//! The sweep through a stock with something beneath its tops (decision 0079).

use std::time::Instant;

use glam::{dvec2, dvec3};

use super::*;
use crate::stock::UnderBuilder;
use crate::stock::under::Under;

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
