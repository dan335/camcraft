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
    let b = blend(&band, Kind::Source { zero: 0 }, 10_000).unwrap();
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
    let b = blend(&band, Kind::Between { zero: 0, one: 1 }, 10_000).unwrap();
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
    )
    .unwrap();
    let d = band.spread(&ring, &b.values);
    let start = band.border_line(inner).unwrap();
    let far = band.border_line(1 - inner).unwrap();
    let t = turns(&ring, &d, &band, start, &End::Border(far), 1.0);
    assert!(!t.stuck);
    assert_eq!(t.levels.first(), Some(&0.0));
    assert_eq!(t.levels.last(), Some(&1.0));
    // Twenty millimetres across at a millimetre: twenty steps, or one more
    // where each falls a hair short of it.
    assert!((21..=22).contains(&t.levels.len()), "{:?}", t.levels);
    for (g, lines) in t.gaps.iter().zip(&t.lines) {
        assert!(*g <= 1.0 && *g > 0.5, "{g}");
        assert_eq!(lines.len(), 1);
        assert!(lines[0].closed);
    }
}

#[test]
fn turns_on_a_flat_disc_close_in_on_its_peak() {
    let d = disc(10.0, 30);
    let band = SpiralBand::of(&d, d.all()).unwrap();
    let b = blend(&band, Kind::Source { zero: 0 }, 20_000).unwrap();
    let field = band.spread(&d, &b.values);
    let start = band.border_line(0).unwrap();
    let t = turns(&d, &field, &band, start, &End::Peak, 1.0);
    assert!(!t.stuck);
    // Ten millimetres to the centre at a millimetre: the turn a millimetre
    // round it is the last, the next one being a speck; what is left inside
    // is that millimetre.
    assert!(t.small);
    assert!(t.left <= 1.1, "{}", t.left);
    assert!((10..=11).contains(&t.levels.len()), "{:?}", t.levels);
    let last = t.lines.last().unwrap();
    let r = last[0]
        .points
        .iter()
        .map(|m| m.at.length())
        .fold(0.0, f64::max);
    assert!(r >= 0.5, "{r}");
    for (g, lines) in t.gaps.iter().zip(&t.lines) {
        assert!(*g <= 1.0, "{g}");
        assert_eq!(lines.len(), 1);
    }
}

/// On a flat ring whose blend goes out a quarter as fast past 20.5 as it
/// does inside it, the step between the turns either side of 20.5 changes
/// at once, and the spiral between them, at levels between theirs, is
/// farther than the stepover from itself a revolution before, though no two
/// turns are. Tightened where it is, and drawn again, it is within a
/// hundredth of the stepover in a few rounds; the steps tightened are those
/// beside the change, and the turns no more than one more.
#[test]
fn the_spiral_is_tightened_where_the_step_between_turns_changes_quickly() {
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
    // The spiral at `t`'s turns: the chain's count, and each of its points'
    // count and how far it is from itself a revolution before.
    let drawn = |t: &Turns| {
        let counts = chain(vec![(t.levels.clone(), false)]);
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
    let mut t = turns(&ring, &d, &band, start, &end, 1.0);
    assert!(t.gaps.iter().all(|&g| g <= 1.0), "{:?}", t.gaps);
    let whole = t.levels.len();
    let (_, _, apart) = drawn(&t);
    let before = widest(&apart);
    assert!(before > 1.1, "{before}");
    let mut tight: Vec<f64> = Vec::new();
    let mut rounds = 0;
    loop {
        let (counts, turn, apart) = drawn(&t);
        if widest(&apart) <= 1.01 {
            break;
        }
        rounds += 1;
        assert!(rounds <= 4, "{} after {rounds} rounds", widest(&apart));
        let blamed = blame(&counts, (&turn, &apart), 1.0);
        let mut from = usize::MAX;
        for (&(b, step), &by) in &blamed {
            assert_eq!(b, 0);
            if tight.len() <= step {
                tight.resize(step + 1, 1.0);
            }
            tight[step] *= by;
            from = from.min(step);
        }
        t = tightened(&ring, &d, &band, &end, (1.0, &tight), (&t, from));
    }
    assert!(rounds >= 1);
    for (k, &share) in tight.iter().enumerate() {
        if share < 1.0 {
            let u = t.levels[k] * top;
            let r = if u <= 10.5 {
                u + 10.0
            } else {
                20.5 + 4.0 * (u - 10.5)
            };
            assert!(
                (19.0..=22.5).contains(&r),
                "step {k} from {r} held to {share}"
            );
        }
    }
    assert!(
        t.levels.len() <= whole + 1,
        "{} turns, {whole} before",
        t.levels.len()
    );
    // Inside the change, where nothing was tightened, the spiral is still
    // the stepover from itself.
    let (_, turn, apart) = drawn(&t);
    let inside: Vec<f64> = turn
        .iter()
        .zip(&apart)
        .filter(|(c, g)| **c > 2.0 && **c < 8.0 && !g.is_nan())
        .map(|(_, g)| *g)
        .collect();
    assert!(inside.iter().all(|&g| g > 0.98), "{inside:?}");
}
