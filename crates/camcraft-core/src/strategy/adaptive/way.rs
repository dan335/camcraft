//! The way round from where a pass ends to where the next starts, staying
//! down (trial): a field finds it and exact questions pass it.
//!
//! The field is a lattice of places a few to the tool's radius apart. A
//! place is open where the tool's middle may be there, which never changes
//! at a level and is kept as bits, and the tool there is off the stock as
//! far as a link keeps, asked of the stock exactly; a place once found so
//! stays so, as stock only ever goes, and that is kept as bits too. The
//! shortest way over open places, each to its eight neighbours, is found
//! best first, only through places that could be on a way short enough, and
//! by steps the tool can take: a step between places is asked exactly where
//! an end is nearer the stock than a link keeps and half the step, as stock
//! can reach between two places further from it than that. That way is then
//! drawn taut: from each corner kept, straight to the furthest
//! place on that the exact test of a leg lets it go straight to. Only the way
//! drawn taut is held to the length a link may be: over the lattice the same
//! way is longer, as it goes only eight ways, and one too long there can be
//! short enough taut. Every leg of
//! what comes back has passed that test, the same one a straight link passes;
//! its corners are places of the lattice, so it is taut to within a step of
//! the lattice, and a way the tool's middle has less room than a step and a
//! half across is not found. A link may start or end in such: a channel as wide
//! as the tool, which its pass has just cut. So a way leaves from anywhere
//! along the pass the tool comes from and comes to anywhere along the line
//! the next start was found on, going along each to its end as the tool
//! can, and the shortest of all of those is the one found.

use std::collections::BinaryHeap;

use camcraft_geom::contour::Region;
use glam::DVec2;

use super::bits::Bits;
use super::clearing::NoRoute;
use super::stock::LevelStock;

/// The most places of the lattice a way round is looked for among: past
/// them the link lifts.
const PLACES: usize = 16_000_000;

/// The most places a way round is looked for through before the link lifts.
const SPENT: usize = 400_000;

/// How much longer than a straight line the way over the lattice beside it
/// is at most, as it steps to eight neighbours: `1 / cos(22.5°)`, where the
/// line goes midway between two of the eight.
const ZIGZAG: f64 = 1.082_392_200_292_394;

/// How many of the lattice's steps longer besides: a way's ends and corners
/// are not at places, and each is gone to a place beside it from.
const BESIDE: f64 = 4.0;

/// How far clear of the stock past what a link keeps, in the lattice's
/// steps, a place is asked to be at most: the places within what it is clear
/// by need not be asked.
const SPARE_STEPS: f64 = 6.0;

/// Whether the tool can go straight from one place to another.
type Leg<'a> = &'a dyn Fn(DVec2, DVec2) -> bool;

/// A level's lattice of places a way round is looked for over.
pub(super) struct Lattice {
    /// The places the tool's middle may be at, their middles the lattice's.
    room: Bits,
    /// The places found off the stock as far as a link keeps: only ever more.
    clear: Vec<u64>,
    nx: usize,
    ny: usize,
    /// How far apart the places are.
    step: f64,
    /// Where the place (0, 0) is.
    base: DVec2,
}

/// A place a way round is looked for through, with the least a way through
/// it could be long: the least first, and of two as short the one put in the
/// lattice first, so the way found is the same however it is run.
struct Front(f64, usize);

impl PartialEq for Front {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}

impl Eq for Front {}

impl PartialOrd for Front {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Front {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // The heap gives its greatest: the shortest is that.
        other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap
)]
impl Lattice {
    /// The lattice over `allowed`, where the tool's middle may be, its
    /// places `step` apart.
    pub(super) fn new(allowed: &Region, step: f64) -> Self {
        let room = Bits::of(allowed, step);
        let (nx, ny) = room.dims();
        Self {
            base: room.middle(0, 0),
            clear: vec![0; (nx * ny).div_ceil(64)],
            room,
            nx,
            ny,
            step,
        }
    }

    /// The way from the first point of the line `out` to the first of the
    /// line `back` round what stands between, no longer than `longest`, as the
    /// corners it turns at; or why there is none. The tool can go along each
    /// line, which it leaves, and comes to, wherever the whole way is
    /// shortest. It keeps `keep` off the `stock`, or within that of one of
    /// `ends` what that end stands off it; `clear` is the exact test of a leg,
    /// and `beside` that of one from a point of a line to a place beside it.
    pub(super) fn way(
        &mut self,
        stock: &LevelStock,
        (out, back): (&[DVec2], &[DVec2]),
        longest: f64,
        ends: &[(DVec2, f64)],
        keep: f64,
        (clear, beside): (Leg, Leg),
    ) -> Result<Vec<DVec2>, NoRoute> {
        const DECIDED: u8 = 1;
        const OPEN: u8 = 2;
        let (Some(&from), Some(&to)) = (out.first(), back.first()) else {
            return Err(NoRoute::NoPlace);
        };
        let Self {
            room,
            clear: known,
            nx,
            ny,
            step,
            base,
        } = self;
        let (nx, ny, c, base) = (*nx, *ny, *step, *base);
        let straight = from.distance(to);
        // What a way drawn taut to `longest` may be over the lattice, and the
        // ellipse about the two ends its places are within, and that within
        // this box.
        let over = longest * ZIGZAG + BESIDE * c;
        let wide = longest + BESIDE * c;
        let half = 0.5 * (wide * wide - straight * straight).max(0.0).sqrt() + 2.0 * c;
        let lo = ((from.min(to) - DVec2::splat(half) - base) / c)
            .floor()
            .max(DVec2::ZERO);
        let hi = ((from.max(to) + DVec2::splat(half) - base) / c)
            .ceil()
            .min(DVec2::new(nx as f64 - 1.0, ny as f64 - 1.0));
        if hi.x < lo.x || hi.y < lo.y {
            return Err(NoRoute::NoCorner);
        }
        let (i0, j0) = (lo.x as usize, lo.y as usize);
        let (bw, bh) = ((hi.x - lo.x) as usize + 1, (hi.y - lo.y) as usize + 1);
        if bw.saturating_mul(bh) > PLACES {
            return Err(NoRoute::Other);
        }
        let place = |k: usize| base + DVec2::new((i0 + k % bw) as f64, (j0 + k / bw) as f64) * c;
        let mut state = vec![0u8; bw * bh];
        // How far off the stock each open place is known to be, at least.
        let mut off_by = vec![0.0f64; bw * bh];
        let spare_most = SPARE_STEPS * c;
        let mut open = |k: usize| -> Option<f64> {
            let was = state.get(k).copied().unwrap_or(DECIDED);
            if was & DECIDED != 0 {
                return (was & OPEN != 0).then(|| off_by.get(k).copied().unwrap_or(0.0));
            }
            let (i, j) = (i0 + k % bw, j0 + k / bw);
            let p = place(k);
            let mut ok = room.stands(i, j) && from.distance(p) + p.distance(to) <= wide;
            let g = j * nx + i;
            // Found before, it is at least what a link keeps off.
            let mut off_at = keep;
            if ok && !known.get(g / 64).is_some_and(|w| w >> (g % 64) & 1 == 1) {
                let least = ends
                    .iter()
                    .filter(|(e, _)| e.distance(p) < keep)
                    .map(|&(_, near)| near)
                    .fold(keep, f64::min)
                    - 1e-9;
                let off = stock.nearest(p, p, keep + spare_most, least);
                ok = off >= least;
                off_at = off;
                // Every place within what this one is clear by is clear too,
                // and stays so.
                let spare = off - keep;
                if spare >= 0.0 {
                    let n = (spare / c).floor() as i64;
                    for dj in -n..=n {
                        for di in -n..=n {
                            let (x, y) = (i as i64 + di, j as i64 + dj);
                            if ((di * di + dj * dj) as f64) * c * c <= spare * spare
                                && x >= 0
                                && y >= 0
                                && (x as usize) < nx
                                && (y as usize) < ny
                            {
                                let g = y as usize * nx + x as usize;
                                if let Some(w) = known.get_mut(g / 64) {
                                    *w |= 1 << (g % 64);
                                }
                            }
                        }
                    }
                }
            }
            if let Some(s) = state.get_mut(k) {
                *s = DECIDED | if ok { OPEN } else { 0 };
            }
            if let Some(o) = off_by.get_mut(k) {
                *o = off_at;
            }
            ok.then_some(off_at)
        };
        // Whether the step between places `k` and `w`, `off` and `off_w` off
        // the stock, is clear: so for certain where neither end is nearer
        // the stock than what a link keeps and half the step, as no point of
        // it is further from an end; otherwise asked exactly. A way over the
        // lattice is then one the tool can go along as it is, and drawn taut
        // it never meets a step it cannot take.
        let step_clear = |k: usize, off: f64, w: usize, off_w: f64| {
            let (a, b) = (place(k), place(w));
            off.min(off_w) - 0.5 * a.distance(b) >= keep || clear(a, b)
        };
        // The four places about a point, of those in the box.
        let about = |p: DVec2| {
            let q = ((p - base) / c).floor();
            [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
                .into_iter()
                .filter_map(move |(di, dj)| {
                    let (x, y) = (q.x + di - lo.x, q.y + dj - lo.y);
                    (x >= 0.0 && y >= 0.0 && (x as usize) < bw && (y as usize) < bh)
                        .then(|| y as usize * bw + x as usize)
                })
        };
        // Each point of the two lines, how far along its line it is from the
        // line's end, and the places about it.
        let along = |line: &[DVec2]| -> Vec<(DVec2, f64)> {
            let mut gone = 0.0;
            let mut last = None;
            line.iter()
                .map(|&p| {
                    gone += last.replace(p).map_or(0.0, |l: DVec2| l.distance(p));
                    (p, gone)
                })
                .collect()
        };
        let (out_by, back_by) = (along(out), along(back));
        let goals: Vec<(usize, usize)> = back
            .iter()
            .enumerate()
            .flat_map(|(j, &q)| about(q).map(move |k| (k, j)))
            .collect();
        if !goals.iter().any(|&(k, _)| open(k).is_some()) {
            return Err(NoRoute::NoCorner);
        }
        // The nodes: the box's places, then the points of `out`, then those
        // of `back`, each last the way on along it to `to`.
        let places = bw * bh;
        let (first_out, first_back) = (places, places + out.len());
        let mut best = vec![f64::INFINITY; first_back + back.len()];
        let mut came = vec![usize::MAX; first_back + back.len()];
        let mut front = BinaryHeap::new();
        for (i, &(p, gone)) in out_by.iter().enumerate() {
            for k in about(p) {
                let g = gone + p.distance(place(k));
                if best.get(k).is_some_and(|&b| g < b) && open(k).is_some() && beside(p, place(k)) {
                    if let (Some(b), Some(c)) = (best.get_mut(k), came.get_mut(k)) {
                        (*b, *c) = (g, first_out + i);
                    }
                    front.push(Front(g + place(k).distance(to), k));
                }
            }
        }
        if front.is_empty() {
            return Err(NoRoute::NoPlace);
        }
        let mut is_goal = vec![false; places];
        for &(k, _) in &goals {
            if let Some(m) = is_goal.get_mut(k) {
                *m = true;
            }
        }
        let mut reached = None;
        let mut spent = 0;
        // Whether a way was given up only as it was too long.
        let mut too_long = false;
        while let Some(Front(f, k)) = front.pop() {
            let g = best.get(k).copied().unwrap_or(f64::INFINITY);
            if k >= first_back {
                reached = Some(k);
                break;
            }
            let at = place(k);
            // One put in before a shorter way to it was found.
            if f > g + at.distance(to) + 1e-9 {
                continue;
            }
            spent += 1;
            if f > over || spent > SPENT {
                too_long = true;
                break;
            }
            // By a point of the line to the end, on along that.
            if is_goal.get(k) == Some(&true) {
                for &(_, j) in goals.iter().filter(|goal| goal.0 == k) {
                    let Some(&(q, rest)) = back_by.get(j) else {
                        continue;
                    };
                    let through = g + at.distance(q) + rest;
                    if let (Some(b), Some(c)) =
                        (best.get_mut(first_back + j), came.get_mut(first_back + j))
                        && through < *b
                        && beside(q, at)
                    {
                        (*b, *c) = (through, k);
                        front.push(Front(through, first_back + j));
                    }
                }
            }
            let off_k = open(k).unwrap_or(0.0);
            let (i, j) = ((k % bw) as i64, (k / bw) as i64);
            for (di, dj) in [
                (1, 0),
                (1, 1),
                (0, 1),
                (-1, 1),
                (-1, 0),
                (-1, -1),
                (0, -1),
                (1, -1),
            ] {
                let (x, y) = (i + di, j + dj);
                if x < 0 || y < 0 || x as usize >= bw || y as usize >= bh {
                    too_long = true;
                    continue;
                }
                let w = y as usize * bw + x as usize;
                let through = g + if di != 0 && dj != 0 {
                    c * std::f64::consts::SQRT_2
                } else {
                    c
                };
                let on = place(w).distance(to);
                if through + 1e-12 >= best.get(w).copied().unwrap_or(0.0) {
                    continue;
                }
                if through + on > over || from.distance(place(w)) + on > wide {
                    too_long = true;
                    continue;
                }
                let Some(off_w) = open(w) else {
                    continue;
                };
                if !step_clear(k, off_k, w, off_w) {
                    continue;
                }
                if let Some(b) = best.get_mut(w) {
                    *b = through;
                }
                if let Some(from) = came.get_mut(w) {
                    *from = k;
                }
                front.push(Front(through + on, w));
            }
        }
        let Some(end) = reached else {
            // Been everywhere it could go from there, none of it the end: it
            // stands walled in.
            return Err(if too_long {
                NoRoute::Other
            } else {
                NoRoute::NoPlace
            });
        };
        // The way found, end to end: along the one line, over the places and
        // along the other. The legs of the lines, and those from and to them,
        // the tool can take as they are.
        let on = end - first_back;
        let mut over_places = Vec::new();
        let mut k = came.get(end).copied().unwrap_or(first_out);
        while k < places {
            over_places.push(place(k));
            k = came.get(k).copied().unwrap_or(first_out);
        }
        let off = (k - first_out).min(out.len() - 1);
        let mut way = out.get(..=off).unwrap_or(out).to_vec();
        way.extend(over_places.into_iter().rev());
        way.extend(back.get(..=on).unwrap_or(back).iter().rev());
        let last = way.len() - 1;
        let as_is = |k: usize| k <= off || k + on + 1 >= last;
        let (via, length) = taut(&way, clear, &as_is).ok_or(NoRoute::LegRefused)?;
        if length > longest {
            return Err(NoRoute::Other);
        }
        Ok(via)
    }
}

/// `way` drawn taut: from each corner kept, straight to the furthest point on
/// that `clear` lets it go straight to, found by halving, as what can be gone
/// straight to mostly comes before what cannot. The corners it turns at
/// between its ends, and how long it is; or `None` where it cannot go on from
/// a corner even to the next point, unless by the leg as it stands, which
/// `as_is` says of the leg from a point of `way`.
fn taut(
    way: &[DVec2],
    clear: &dyn Fn(DVec2, DVec2) -> bool,
    as_is: &dyn Fn(usize) -> bool,
) -> Option<(Vec<DVec2>, f64)> {
    let at = |k: usize| way.get(k).copied().unwrap_or_default();
    let last = way.len().checked_sub(1)?;
    let mut via = Vec::new();
    let mut i = 0;
    let mut length = 0.0;
    while i < last {
        let mut j = last;
        if !clear(at(i), at(j)) {
            let (mut near, mut far) = (i + 1, last);
            if !clear(at(i), at(near)) {
                if !as_is(i) {
                    return None;
                }
                far = near + 1;
            }
            while far - near > 1 {
                let mid = near + (far - near) / 2;
                if clear(at(i), at(mid)) {
                    near = mid;
                } else {
                    far = mid;
                }
            }
            j = near;
        }
        length += at(i).distance(at(j));
        if j < last {
            via.push(at(j));
        }
        i = j;
    }
    Some((via, length))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use camcraft_geom::contour::Contour;

    #[test]
    fn a_way_is_as_long_as_it_is_drawn_taut_not_as_it_is_over_the_lattice() {
        // Over the end of a wall and down again, each side going midway
        // between two of the lattice's eight directions, where its way is
        // longest beside the straight one.
        let (step, keep) = (0.5, 0.1);
        let allowed = Region::rectangle(DVec2::new(-10.0, -10.0), DVec2::new(10.0, 10.0));
        let wall = Region::rectangle(DVec2::new(-0.25, -10.0), DVec2::new(0.25, 0.0));
        let stock = LevelStock::of(&wall, 0.05);
        let clear = |a: DVec2, b: DVec2| stock.nearest(a, b, keep, keep) >= keep;
        let (from, to) = (DVec2::new(-8.0, -3.3), DVec2::new(8.0, -3.3));
        let ends = [(from, keep), (to, keep)];
        let way = |longest: f64| {
            Lattice::new(&allowed, step).way(
                &stock,
                (&[from], &[to]),
                longest,
                &ends,
                keep,
                (&clear, &clear),
            )
        };
        // No way is shorter than over the wall's end as far off as it keeps.
        let least = 2.0 * 8.0f64.hypot(3.3 + keep);
        assert!(way(least - 0.5).is_err());
        let longest = 18.0;
        let via = way(longest).unwrap();
        let points: Vec<DVec2> = std::iter::once(from)
            .chain(via)
            .chain(std::iter::once(to))
            .collect();
        let length: f64 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
        assert!(length <= longest && length >= least - 0.5, "{length}");
        for leg in points.windows(2) {
            assert!(clear(leg[0], leg[1]), "{leg:?}");
        }
    }

    #[test]
    fn a_way_round_never_steps_between_places_where_stock_reaches_between_them() {
        let (step, keep) = (0.5, 0.1);
        let allowed = Region::rectangle(DVec2::new(-10.0, -10.0), DVec2::new(10.0, 10.0));
        let mut lattice = Lattice::new(&allowed, step);
        // Two places a diagonal step apart, and a crumb of stock further
        // than `keep` and half the pitch from both, but nearer than `keep`
        // to the step's middle: half the step's own length, not half the
        // pitch, is how much nearer the stock a step can come than its ends.
        let p1 = lattice.base + DVec2::new(20.0, 20.0) * step;
        let p2 = p1 + DVec2::splat(step);
        let middle = 0.5 * (p1 + p2);
        let crumb = middle + DVec2::new(-1.0, 1.0).normalize() * (keep - 0.01);
        let d = 0.002;
        let square = Region::union_of(&[Contour::new(vec![
            crumb + DVec2::new(-d, -d),
            crumb + DVec2::new(d, -d),
            crumb + DVec2::new(d, d),
            crumb + DVec2::new(-d, d),
        ])
        .unwrap()])
        .unwrap();
        let stock = LevelStock::of(&square, 0.002);
        let near = |a: DVec2, b: DVec2| stock.nearest(a, b, 1.0, 0.0);
        let half = 0.5 * p1.distance(p2);
        for end in [p1, p2] {
            assert!(near(end, end) - 0.5 * step > keep, "{}", near(end, end));
            assert!(near(end, end) - half < keep, "{}", near(end, end));
        }
        assert!(near(p1, p2) < keep, "{}", near(p1, p2));
        let clear = |a: DVec2, b: DVec2| stock.nearest(a, b, keep, keep) >= keep;
        // From beyond one place to beyond the other, along the step's line:
        // the shortest way over the places takes that step.
        let (from, to) = (p1 - DVec2::splat(2.0 * step), p2 + DVec2::splat(2.0 * step));
        assert!(!clear(from, to));
        let ends = [(from, keep), (to, keep)];
        let via = lattice
            .way(
                &stock,
                (&[from], &[to]),
                3.0 * from.distance(to),
                &ends,
                keep,
                (&clear, &clear),
            )
            .unwrap();
        let way: Vec<DVec2> = std::iter::once(from)
            .chain(via)
            .chain(std::iter::once(to))
            .collect();
        for leg in way.windows(2) {
            assert!(clear(leg[0], leg[1]), "{leg:?}: {}", near(leg[0], leg[1]));
        }
    }
}
