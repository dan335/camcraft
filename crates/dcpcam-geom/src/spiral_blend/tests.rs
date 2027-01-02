use super::*;
use glam::DVec3;

/// A surface of triangles alone, for the tests.
struct Soup {
    points: Vec<DVec3>,
    tris: Vec<[u32; 3]>,
    round: Vec<Vec<u32>>,
}

impl Soup {
    fn new(points: Vec<DVec3>, tris: Vec<[u32; 3]>) -> Self {
        let mut round = vec![Vec::new(); points.len()];
        for (t, c) in (0u32..).zip(&tris) {
            for &n in c {
                round[n as usize].push(t);
            }
        }
        Self {
            points,
            tris,
            round,
        }
    }

    fn all(&self) -> Vec<u32> {
        (0..u32::try_from(self.tris.len()).unwrap()).collect()
    }
}

impl TriSurface for Soup {
    fn nodes(&self) -> u32 {
        u32::try_from(self.points.len()).unwrap()
    }
    fn point(&self, n: u32) -> Option<DVec3> {
        self.points.get(n as usize).copied()
    }
    fn triangle(&self, t: u32) -> Option<[u32; 3]> {
        self.tris.get(t as usize).copied()
    }
    fn triangles(&self) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
        (0u32..).zip(self.tris.iter().copied())
    }
    fn triangles_at(&self, n: u32) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
        self.round[n as usize]
            .iter()
            .map(|&t| (t, self.tris[t as usize]))
    }
}

/// A flat ring between circles of radii `r1` and `r2`, `nr` rings of
/// triangles round, `nt` round; its quads split alternately, so its
/// triangles are not all alike.
fn annulus(r1: f64, r2: f64, nr: u32, nt: u32) -> Soup {
    let mut points = Vec::new();
    for i in 0..=nr {
        let r = r1 + (r2 - r1) * f64::from(i) / f64::from(nr);
        for j in 0..nt {
            let t = std::f64::consts::TAU * f64::from(j) / f64::from(nt);
            points.push(DVec3::new(r * t.cos(), r * t.sin(), 0.0));
        }
    }
    let id = |i: u32, j: u32| i * nt + j % nt;
    let mut tris = Vec::new();
    for i in 0..nr {
        for j in 0..nt {
            let (a, b, c, d) = (id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
            if (i + j) % 2 == 0 {
                tris.push([a, b, c]);
                tris.push([a, c, d]);
            } else {
                tris.push([a, b, d]);
                tris.push([b, c, d]);
            }
        }
    }
    Soup::new(points, tris)
}

/// A flat disc of radius `r`, `nr` rings of triangles out from its centre,
/// each ring `6 i` vertices round.
fn disc(r: f64, nr: u32) -> Soup {
    let mut points = vec![DVec3::ZERO];
    let mut start = vec![0u32];
    for i in 1..=nr {
        start.push(u32::try_from(points.len()).unwrap());
        let n = 6 * i;
        for j in 0..n {
            let t = std::f64::consts::TAU * f64::from(j) / f64::from(n);
            let ri = r * f64::from(i) / f64::from(nr);
            points.push(DVec3::new(ri * t.cos(), ri * t.sin(), 0.0));
        }
    }
    let mut tris = Vec::new();
    // Ring i's vertices to ring i+1's, by angle.
    for i in 0..nr {
        let (ni, no) = (if i == 0 { 1 } else { 6 * i }, 6 * (i + 1));
        let at_in = |j: u32| start[i as usize] + j % ni;
        let at_out = |j: u32| start[i as usize + 1] + j % no;
        let (mut a, mut b) = (0u32, 0u32);
        while a < ni || b < no {
            // Advance whichever is behind in angle.
            let ta = f64::from(a) / f64::from(ni);
            let tb = f64::from(b) / f64::from(no);
            if b < no && (a >= ni || tb <= ta) {
                tris.push([at_in(a), at_out(b), at_out(b + 1)]);
                b += 1;
            } else {
                tris.push([at_in(a), at_out(b), at_in(a + 1)]);
                a += 1;
            }
        }
    }
    tris.retain(|c| c[0] != c[1] && c[1] != c[2] && c[0] != c[2]);
    Soup::new(points, tris)
}

#[test]
fn a_flat_ring_is_a_ring_and_a_flat_disc_a_disc() {
    let ring = annulus(10.0, 30.0, 20, 120);
    let band = SpiralBand::of(&ring, ring.all()).unwrap();
    assert_eq!(band.shape(), Shape::Ring);
    let true_area = std::f64::consts::PI * (30.0f64.powi(2) - 10.0f64.powi(2));
    assert!((band.area() - true_area).abs() < 0.01 * true_area);
    let d = disc(20.0, 15);
    let band = SpiralBand::of(&d, d.all()).unwrap();
    assert_eq!(band.shape(), Shape::Disc);
}

/// Two discs whose borders touch at one vertex, the triangles of both one
/// band: pinched there, its border passing through that vertex twice, so it
/// is no ring and no disc and has no blend; refused, naming the vertex. As
/// two pieces of ground do that meet at a point, where an area's boundary
/// crosses the ground so, or as the ground was once cut where a face of it
/// ran along the boundary (`strategy::ground::beyond`).
#[test]
fn a_band_whose_borders_meet_at_a_vertex_is_pinched() {
    let one = disc(5.0, 3);
    let mut points = one.points.clone();
    let mut tris = one.tris.clone();
    // The first disc's vertex on +X at its rim, and the second disc, as
    // the first, moved along +X to touch it there with its vertex on -X.
    let n = u32::try_from(points.len()).unwrap();
    let rim = |p: DVec3| (p.length() - 5.0).abs() < 1e-9;
    let touch = (0..n)
        .find(|&i| {
            rim(points[i as usize])
                && points[i as usize].y.abs() < 1e-9
                && points[i as usize].x > 0.0
        })
        .unwrap();
    let back = (0..n)
        .find(|&i| {
            rim(points[i as usize])
                && points[i as usize].y.abs() < 1e-9
                && points[i as usize].x < 0.0
        })
        .unwrap();
    let moved = |i: u32| if i == back { touch } else { n + i };
    points.extend(one.points.iter().map(|p| *p + DVec3::new(10.0, 0.0, 0.0)));
    tris.extend(one.tris.iter().map(|c| c.map(moved)));
    let both = Soup::new(points, tris);
    assert_eq!(
        SpiralBand::of(&both, both.all()),
        Err(Fault::Pinched(touch))
    );
    // Either alone is a disc.
    let alone = SpiralBand::of(&both, (0..u32::try_from(one.tris.len()).unwrap()).collect());
    assert_eq!(alone.map(|b| b.shape()), Ok(Shape::Disc));
}

#[test]
fn on_a_flat_ring_the_blend_is_the_logarithm() {
    let (r1, r2) = (10.0, 30.0);
    let ring = annulus(r1, r2, 30, 180);
    let band = SpiralBand::of(&ring, ring.all()).unwrap();
    // Which border is the inner.
    let inner = usize::from(band.place(band.borders[0][0]).length() > 20.0);
    let b = blend(
        &band,
        Kind::Between {
            zero: inner,
            one: 1 - inner,
        },
        10_000,
        &Timer::default(),
    )
    .unwrap();
    assert!(b.converged, "{}", b.iterations);
    let mut worst: f64 = 0.0;
    for (n, &u) in b.values.iter().enumerate() {
        let r = band.places[n].truncate().length();
        let want = (r / r1).ln() / (r2 / r1).ln();
        worst = worst.max((u - want).abs());
        assert!((-1e-12..=1.0 + 1e-12).contains(&u), "{u}");
    }
    assert!(worst < 2e-3, "{worst}");
}

#[test]
fn on_a_flat_disc_the_blend_with_a_source_is_the_paraboloid() {
    let r = 20.0;
    let d = disc(r, 24);
    let band = SpiralBand::of(&d, d.all()).unwrap();
    let b = blend(&band, Kind::Source { zero: 0 }, 10_000, &Timer::default()).unwrap();
    assert!(b.converged);
    let peak = r * r / 4.0;
    for (n, &u) in b.values.iter().enumerate() {
        let rr = band.places[n].truncate().length_squared();
        let want = (r * r - rr) / 4.0;
        assert!((u - want).abs() < 0.01 * peak, "{u} {want}");
        assert!(u >= -1e-12);
    }
    // One peak, no saddle, on the triangles solved on.
    let c = critical(&band.faces, &b.values, &band.on_border());
    assert_eq!(c.maxima.len(), 1);
    assert!(c.minima.is_empty() && c.saddles.is_empty() && c.irregular.is_empty());
}

#[test]
fn a_ring_s_blend_has_no_peak_or_saddle() {
    let ring = annulus(5.0, 25.0, 12, 60);
    let band = SpiralBand::of(&ring, ring.all()).unwrap();
    let b = blend(
        &band,
        Kind::Between { zero: 0, one: 1 },
        10_000,
        &Timer::default(),
    )
    .unwrap();
    assert!(critical(&band.faces, &b.values, &band.on_border()).is_none());
}

/// A square grid from −1 to 1, `n` cells a side, the field `f` at its
/// vertices.
fn grid(n: u32, f: impl Fn(f64, f64) -> f64) -> (Vec<[u32; 3]>, Vec<f64>, Vec<bool>) {
    let at = |i: u32| -1.0 + 2.0 * f64::from(i) / f64::from(n);
    let id = |i: u32, j: u32| j * (n + 1) + i;
    let mut values = Vec::new();
    let mut border = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            values.push(f(at(i), at(j)));
            border.push(i == 0 || j == 0 || i == n || j == n);
        }
    }
    let mut faces = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let (a, b, c, d) = (id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
            faces.push([a, b, c]);
            faces.push([a, c, d]);
        }
    }
    (faces, values, border)
}

#[test]
fn the_count_finds_what_is_known() {
    let (f, v, b) = grid(10, |x, y| x + 0.3 * y);
    assert!(critical(&f, &v, &b).is_none());
    let (f, v, b) = grid(10, |x, y| x * x + y * y);
    let c = critical(&f, &v, &b);
    assert_eq!((c.minima.len(), c.maxima.len(), c.saddles.len()), (1, 0, 0));
    let (f, v, b) = grid(10, |x, y| -(x * x + 2.0 * y * y));
    let c = critical(&f, &v, &b);
    assert_eq!((c.minima.len(), c.maxima.len(), c.saddles.len()), (0, 1, 0));
    let (f, v, b) = grid(10, |x, y| x * x - 2.0 * y * y);
    let c = critical(&f, &v, &b);
    assert_eq!((c.minima.len(), c.maxima.len()), (0, 0));
    assert_eq!(c.saddles, vec![(60, 1)]);
    // Two bumps: two peaks and the saddle between.
    let (f, v, b) = grid(20, |x, y| {
        (-((x - 0.5).powi(2) + y * y) * 8.0).exp() + (-((x + 0.5).powi(2) + y * y) * 8.0).exp()
    });
    let c = critical(&f, &v, &b);
    assert_eq!((c.maxima.len(), c.saddles.len()), (2, 1));
}

#[test]
fn the_gap_between_two_circles_is_their_distance() {
    let circle = |r: f64, z: f64| -> Vec<DVec3> {
        (0..200)
            .map(|j| {
                let t = std::f64::consts::TAU * f64::from(j) / 200.0;
                DVec3::new(r * t.cos(), r * t.sin(), z)
            })
            .collect()
    };
    let g = gap(&[circle(10.0, 0.0)], &[circle(11.0, 0.0)], 0.1);
    assert!((g - 1.0).abs() < 0.01, "{g}");
    let g = gap(&[circle(10.0, 0.0)], &[circle(10.0, 2.0)], 0.1);
    assert!((g - 2.0).abs() < 0.01, "{g}");
    let (a, b) = ([circle(10.0, 0.0)], [circle(11.0, 0.0)]);
    assert!((gap_within(&a, &b, 0.1, 2.0) - 1.0).abs() < 0.01);
    assert!(gap_within(&a, &b, 0.1, 0.5).is_infinite());
}

/// How far apart each two neighbouring turns of `t` are at their widest.
fn gaps(t: &Turns) -> Vec<f64> {
    t.lines
        .windows(2)
        .map(|w| gap(&turns::points(&w[0]), &turns::points(&w[1]), 0.125))
        .collect()
}

#[test]
fn turns_on_a_flat_ring_are_a_stepover_apart_and_land_on_its_far_border() {
    let ring = annulus(10.0, 30.0, 40, 240);
    let band = SpiralBand::of(&ring, ring.all()).unwrap();
    let inner = usize::from(band.place(band.borders[0][0]).length() > 20.0);
    let b = blend(
        &band,
        Kind::Between {
            zero: inner,
            one: 1 - inner,
        },
        20_000,
        &Timer::default(),
    )
    .unwrap();
    let d = band.spread(&ring, &b.values);
    let start = band.border_line(inner).unwrap();
    let far = band.border_line(1 - inner).unwrap();
    let t = slope_turns(&ring, &d, &band, start, &End::Border(far), 1.0);
    assert!(!t.stuck);
    assert_eq!(t.levels.first(), Some(&0.0));
    assert_eq!(t.levels.last(), Some(&1.0));
    // Twenty millimetres across at a millimetre: twenty steps, or one more
    // where each falls a hair short of it.
    assert!((21..=22).contains(&t.levels.len()), "{:?}", t.levels);
    assert_eq!(t.lines.len(), t.levels.len());
    for lines in &t.lines {
        assert_eq!(lines.len(), 1);
        assert!(lines[0].closed);
    }
    for g in gaps(&t) {
        assert!(g <= 1.0 + 1e-6 && g > 0.85, "{g}");
    }
}

#[test]
fn turns_on_a_flat_disc_close_in_on_its_peak() {
    let d = disc(10.0, 30);
    let band = SpiralBand::of(&d, d.all()).unwrap();
    let b = blend(&band, Kind::Source { zero: 0 }, 20_000, &Timer::default()).unwrap();
    let field = band.spread(&d, &b.values);
    let start = band.border_line(0).unwrap();
    let t = slope_turns(&d, &field, &band, start, &End::Peak, 1.0);
    assert!(!t.stuck);
    // Ten millimetres to the centre at a millimetre: the last turn is
    // within half a millimetre of everything inside it, and no speck.
    assert!(t.left <= 0.5 + 1e-9, "{}", t.left);
    assert!((10..=11).contains(&t.levels.len()), "{:?}", t.levels);
    let last = t.lines.last().unwrap();
    let r = last[0]
        .points
        .iter()
        .map(|m| m.at.length())
        .fold(0.0, f64::max);
    assert!((0.25..=0.75).contains(&r), "{r}");
    for lines in &t.lines {
        assert_eq!(lines.len(), 1);
    }
    for g in gaps(&t) {
        assert!(g <= 1.0 + 1e-6, "{g}");
    }
}

/// On a flat ring whose blend goes out a quarter as fast past 20.5 as it
/// does inside it, the step between the turns either side of 20.5 changes
/// at once, and the spiral between them, at levels between theirs, is
/// farther than the stepover from itself a revolution before, though no two
/// turns are. The count of turns made steeper where it is, and the spiral
/// drawn again, it is within a hundredth of the stepover in a few rounds,
/// with no more than a turn more for each; and inside the change, where
/// nothing was made steeper, the spiral is nearer itself than the stepover
/// only by those turns' share of the whole, under a tenth, the knots being
/// laid again evenly.
#[test]
fn the_count_is_made_steeper_where_the_step_between_turns_changes_quickly() {
    let ring = annulus(10.0, 30.0, 40, 360);
    let band = SpiralBand::of(&ring, ring.all()).unwrap();
    let inner = usize::from(band.place(band.borders[0][0]).length() > 20.0);
    let pace = |r: f64| {
        if r <= 20.5 {
            r - 10.0
        } else {
            10.5 + 0.25 * (r - 20.5)
        }
    };
    let top = pace(30.0);
    let d: Vec<f64> = ring
        .points
        .iter()
        .map(|p| pace(p.truncate().length()) / top)
        .collect();
    let start = band.border_line(inner).unwrap();
    let end = End::Border(band.border_line(1 - inner).unwrap());
    let fractions: Vec<f64> = ring
        .points
        .iter()
        .map(|&p| fraction(p, glam::DVec2::ZERO))
        .collect();
    let t = slope_turns(&ring, &d, &band, start, &end, 1.0);
    assert!(!t.stuck);
    for g in gaps(&t) {
        assert!(g <= 1.0 + 1e-6, "{g}");
    }
    let per_turn = t.per_turn.max(1);
    // The spiral at a count's knots: the chain's count, and each of its
    // points' count and how far it is from itself a revolution before.
    let drawn = |levels: &[f64]| {
        let counts = chain_of_knots(vec![(levels.to_vec(), false, per_turn)]);
        let turn: Vec<f64> = d.iter().map(|&v| counts[0].at(v)).collect();
        let s = spiral(&ring.points, &ring.tris, &turn, &fractions, 0.0).unwrap();
        let at: Vec<DVec3> = s.points.iter().map(|p| p.at).collect();
        let turn: Vec<f64> = s.points.iter().map(|p| p.turn).collect();
        let apart = behind(&at, &turn, 2.0);
        (counts, turn, apart)
    };
    let widest = |g: &[f64]| {
        g.iter()
            .copied()
            .filter(|g| !g.is_nan())
            .fold(0.0, f64::max)
    };
    let mut levels = t.levels.clone();
    let whole = levels.len();
    let before = widest(&drawn(&levels).2);
    assert!(before > 1.1, "{before}");
    let mut rounds = 0;
    loop {
        let (counts, turn, apart) = drawn(&levels);
        if widest(&apart) <= 1.01 {
            break;
        }
        rounds += 1;
        assert!(rounds <= 4, "{} after {rounds} rounds", widest(&apart));
        let factors = fitted(&counts, (&turn, &apart), 1.0, false);
        assert!(!factors[0].is_empty());
        levels = retimed(&levels, per_turn, &factors[0], MAX_TURNS).unwrap();
    }
    assert!(rounds >= 1);
    assert!(
        levels.len() <= whole + rounds,
        "{} turns after {rounds} rounds, {whole} before",
        levels.len()
    );
    let (_, turn, apart) = drawn(&levels);
    let inside: Vec<f64> = turn
        .iter()
        .zip(&apart)
        .filter(|(c, g)| **c > 2.0 && **c < 8.0 && !g.is_nan())
        .map(|(_, g)| *g)
        .collect();
    assert!(inside.iter().all(|&g| g > 0.9), "{inside:?}");
}

/// On a flat ring 20 wide whose count has 25 turns, each 0.8 from the
/// last, at a stepover of 0.97 the spiral is nearer itself than the
/// stepover everywhere. Nothing is made steeper; asked to ease, every step
/// is made gentler by what was measured across it, and the band has the 21
/// turns the stepover asks, the spiral still within it, with nothing more
/// to save.
#[test]
fn the_count_is_made_gentler_where_that_saves_a_whole_turn() {
    let ring = annulus(10.0, 30.0, 40, 360);
    let d: Vec<f64> = ring
        .points
        .iter()
        .map(|p| (p.truncate().length() - 10.0) / 20.0)
        .collect();
    let fractions: Vec<f64> = ring
        .points
        .iter()
        .map(|&p| fraction(p, glam::DVec2::ZERO))
        .collect();
    let drawn = |levels: &[f64]| {
        let counts = chain_of_knots(vec![(levels.to_vec(), false, 1)]);
        let turn: Vec<f64> = d.iter().map(|&v| counts[0].at(v)).collect();
        let s = spiral(&ring.points, &ring.tris, &turn, &fractions, 0.0).unwrap();
        let at: Vec<DVec3> = s.points.iter().map(|p| p.at).collect();
        let turn: Vec<f64> = s.points.iter().map(|p| p.turn).collect();
        let apart = behind(&at, &turn, 2.0);
        (counts, turn, apart)
    };
    let widest = |g: &[f64]| {
        g.iter()
            .copied()
            .filter(|g| !g.is_nan())
            .fold(0.0, f64::max)
    };
    let levels: Vec<f64> = (0..=25).map(|k| f64::from(k) / 25.0).collect();
    let (counts, turn, apart) = drawn(&levels);
    let before = widest(&apart);
    assert!(before > 0.78 && before < 0.82, "{before}");
    assert!(fitted(&counts, (&turn, &apart), 0.97, false)[0].is_empty());
    let factors = fitted(&counts, (&turn, &apart), 0.97, true);
    assert_eq!(factors[0].len(), 25);
    let eased = retimed(&levels, 1, &factors[0], MAX_TURNS).unwrap();
    assert_eq!(eased.len(), 22, "{eased:?}");
    let (counts, turn, apart) = drawn(&eased);
    let after = widest(&apart);
    assert!(after > 0.93 && after <= 0.97, "{after}");
    assert!(fitted(&counts, (&turn, &apart), 0.97, true)[0].is_empty());
}

/// On a flat ring 20 wide whose count has 22 turns, one 1.05 from the last
/// and the others 0.9, at a stepover of 1 the spiral is wider than the
/// stepover across the one. Made steeper there, the band keeps its 22
/// turns: what the steeper steps add is taken from the others, which have
/// a tenth to spare each, and the spiral is within the stepover.
#[test]
fn a_step_made_steeper_adds_no_turn_where_its_band_has_room() {
    let ring = annulus(10.0, 30.0, 40, 360);
    let d: Vec<f64> = ring
        .points
        .iter()
        .map(|p| (p.truncate().length() - 10.0) / 20.0)
        .collect();
    let fractions: Vec<f64> = ring
        .points
        .iter()
        .map(|&p| fraction(p, glam::DVec2::ZERO))
        .collect();
    let drawn = |levels: &[f64]| {
        let counts = chain_of_knots(vec![(levels.to_vec(), false, 1)]);
        let turn: Vec<f64> = d.iter().map(|&v| counts[0].at(v)).collect();
        let s = spiral(&ring.points, &ring.tris, &turn, &fractions, 0.0).unwrap();
        let at: Vec<DVec3> = s.points.iter().map(|p| p.at).collect();
        let turn: Vec<f64> = s.points.iter().map(|p| p.turn).collect();
        let apart = behind(&at, &turn, 2.0);
        (counts, turn, apart)
    };
    let widest = |g: &[f64]| {
        g.iter()
            .copied()
            .filter(|g| !g.is_nan())
            .fold(0.0, f64::max)
    };
    let others = (20.0 - 1.05) / 21.0;
    let mut levels = vec![0.0];
    let mut at = 0.0;
    for k in 0..22 {
        at += if k == 10 { 1.05 } else { others };
        levels.push(if k == 21 { 1.0 } else { at / 20.0 });
    }
    let (counts, turn, apart) = drawn(&levels);
    let before = widest(&apart);
    assert!(before > 1.03 && before < 1.06, "{before}");
    let factors = fitted(&counts, (&turn, &apart), 1.0, false);
    assert_eq!(factors[0].len(), 22);
    assert!(factors[0].iter().any(|&f| f > 1.03), "{factors:?}");
    assert!(factors[0].iter().all(|&f| f > 0.9), "{factors:?}");
    let total: f64 = factors[0].iter().sum();
    assert!((total - 22.0).abs() < 1e-9, "{total}");
    let steeper = retimed(&levels, 1, &factors[0], MAX_TURNS).unwrap();
    assert_eq!(steeper.len(), 23, "{steeper:?}");
    let after = widest(&drawn(&steeper).2);
    assert!(after <= 1.01, "{after}");
}

/// A disc of triangles a millimetre and a quarter across, cut finer round
/// the peak of its blend, with what was cut.
fn cut_finer(least: f64) -> (Soup, SpiralBand, Vec<f64>, Option<Finer>) {
    let d = disc(20.0, 16);
    let mut band = SpiralBand::of(&d, d.all()).unwrap();
    let mut values = blend(&band, Kind::Source { zero: 0 }, 10_000, &Timer::default())
        .unwrap()
        .values;
    let fineness = Fineness { error: 0.03, least };
    let finer = finer_round_peak(
        &d,
        &mut band,
        &mut values,
        (fineness, 10_000),
        &Timer::default(),
    )
    .unwrap();
    (d, band, values, finer)
}

/// Round its peak a coarse disc is cut down to the least length asked, and
/// less and less finely further out, by the rule; its border is as it was,
/// it is still a disc, and its blend is still the paraboloid, nearer it
/// than the coarse one was at the peak.
#[test]
fn a_coarse_disc_is_cut_finer_round_its_peak() {
    let d = disc(20.0, 16);
    let before = SpiralBand::of(&d, d.all()).unwrap();
    let (_, band, values, finer) = cut_finer(0.3);
    let finer = finer.unwrap();
    assert!(finer.settled);
    assert!(finer.nodes_added() > 100, "{}", finer.nodes_added());
    assert_eq!(band.places.len(), before.places.len() + finer.nodes_added());
    assert_eq!(band.borders, before.borders);
    assert_eq!(band.euler, 1);
    assert_eq!(values.len(), band.places.len());
    // The band is the band of its triangles on the surface as cut.
    let over = Over {
        base: &d,
        finer: &finer,
    };
    let again = SpiralBand::of(&over, band.triangles.clone()).unwrap();
    assert_eq!(again, band);
    assert_eq!(again.shape(), Shape::Disc);
    // The rule: every side is as short as its distance from the peak asks,
    // the peak known to the side of the coarse triangles round it, a
    // millimetre and a quarter.
    let unsure = 1.24;
    for c in &band.faces {
        let p = c.map(|n| band.place(n));
        let side = p[0]
            .distance(p[1])
            .max(p[1].distance(p[2]))
            .max(p[2].distance(p[0]));
        let r = p.iter().map(|q| q.length()).fold(f64::INFINITY, f64::min);
        let allowed = (8.0 * 0.03 * (r - unsure).max(0.0)).sqrt().max(0.3);
        assert!(
            side <= allowed + 1e-9,
            "a side {side} long {r} from the peak"
        );
    }
    // Far from the peak nothing was cut.
    let far = |b: &SpiralBand| {
        b.faces
            .iter()
            .filter(|c| c.iter().all(|&n| b.place(n).length() > 15.0))
            .count()
    };
    assert_eq!(far(&band), far(&before));
    // The paraboloid, and one peak.
    let peak = 100.0;
    for (n, &u) in values.iter().enumerate() {
        let want = (400.0 - band.places[n].truncate().length_squared()) / 4.0;
        assert!((u - want).abs() < 0.01 * peak, "{u} {want}");
    }
    let c = critical(&band.faces, &values, &band.on_border());
    assert_eq!(c.maxima.len(), 1);
    assert!(c.minima.is_empty() && c.saddles.is_empty() && c.irregular.is_empty());
    let top = band.places[highest(&values).unwrap() as usize];
    assert!(top.length() < 0.3, "{top}");
}

/// The surface as cut is one surface: each triangle is found at each of
/// its corners and nowhere else, the triangle across each side inside is
/// the one other with that side, and each new triangle lies in the triangle
/// it was cut from.
#[test]
fn the_surface_cut_finer_is_whole() {
    let (d, band, _, finer) = cut_finer(0.3);
    let finer = finer.unwrap();
    let over = Over {
        base: &d,
        finer: &finer,
    };
    assert_eq!(over.nodes() as usize, band.places.len());
    let all: Vec<(u32, [u32; 3])> = over.triangles().collect();
    assert_eq!(all.len(), band.faces.len());
    let mut area = 0.0;
    for &(t, c) in &all {
        assert_eq!(over.triangle(t), Some(c));
        let p = c.map(|n| over.point(n).unwrap());
        area += 0.5 * (p[1] - p[0]).cross(p[2] - p[0]).z;
        for &n in &c {
            assert!(over.triangles_at(n).any(|(u, cu)| u == t && cu == c));
        }
        for (a, b) in sides(&c) {
            let across: Vec<u32> = all
                .iter()
                .filter(|&&(u, cu)| u != t && cu.contains(&a) && cu.contains(&b))
                .map(|&(u, _)| u)
                .collect();
            assert!(across.len() <= 1);
            assert_eq!(
                over.beyond(t, a, b).map(|(u, _)| u),
                across.first().copied()
            );
        }
        // In the triangle it was cut from.
        let parent = d
            .triangle(finer.within(t))
            .unwrap()
            .map(|n| d.point(n).unwrap());
        let centre = (p[0] + p[1] + p[2]) / 3.0;
        for k in 0..3 {
            let (a, b) = (parent[k], parent[(k + 1) % 3]);
            assert!((b - a).cross(centre - a).z > 0.0, "triangle {t}");
        }
    }
    for n in 0..over.nodes() {
        for (t, c) in over.triangles_at(n) {
            assert!(c.contains(&n) && over.triangle(t) == Some(c));
        }
        let count = all.iter().filter(|(_, c)| c.contains(&n)).count();
        assert_eq!(over.triangles_at(n).count(), count, "node {n}");
    }
    // The disc's area, as before.
    let whole: f64 = d
        .triangles()
        .map(|(_, c)| {
            let p = c.map(|n| d.point(n).unwrap());
            0.5 * (p[1] - p[0]).cross(p[2] - p[0]).z
        })
        .sum();
    assert!((area - whole).abs() < 1e-9 * whole, "{area} {whole}");
}

/// A disc already as fine as the least length is left as it was; and the
/// cut is the same made again, and on one thread and on eight.
#[test]
fn a_fine_disc_is_not_cut_and_a_cut_is_the_same_on_any_threads() {
    let (_, band, _, finer) = cut_finer(5.0);
    assert!(finer.is_none());
    let d = disc(20.0, 16);
    assert_eq!(band, SpiralBand::of(&d, d.all()).unwrap());
    let on = |threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| {
                let (_, band, values, finer) = cut_finer(0.3);
                let bits: Vec<u64> = values.iter().map(|v| v.to_bits()).collect();
                (band, bits, finer)
            })
    };
    let one = on(1);
    assert!(one == on(8));
    assert!(one == on(1));
}

/// A line laid from a drawn one is measured from itself a revolution back at
/// every point, and held to it only where it lies near the drawn line at its
/// own revolution: not at a point moved off it, nor at one whose nearest
/// place a revolution back is there, though the point was moved to lie on
/// the turn before its own.
#[test]
fn a_laid_line_is_held_where_it_lies_on_the_drawn_one() {
    let revolutions: Vec<f64> = (0..=400).map(|i| f64::from(i) / 100.0).collect();
    let drawn: Vec<DVec3> = revolutions
        .iter()
        .map(|r| {
            let (s, c) = (r * std::f64::consts::TAU).sin_cos();
            DVec3::new((5.0 + r) * c, (5.0 + r) * s, 0.0)
        })
        .collect();
    let mut laid = drawn.clone();
    laid[250] *= 6.5 / 7.5;
    let (all, held) = behind_held((&laid, &revolutions), (&drawn, &revolutions), 0.05, 2.0);
    assert_eq!(all[..100].iter().filter(|g| !g.is_nan()).count(), 0);
    assert!(all[100..].iter().all(|g| g.is_finite()));
    assert!(
        all[250] < 0.01 && all[350] > 1.05,
        "{} {}",
        all[250],
        all[350]
    );
    for (i, (a, h)) in all.iter().zip(&held).enumerate() {
        let left = i < 100 || i == 250 || (345..=355).contains(&i) && h.is_nan();
        assert!(
            if left {
                h.is_nan()
            } else {
                a.to_bits() == h.to_bits()
            },
            "{i}: {a} {h}"
        );
    }
    assert!(held[350].is_nan());
}
