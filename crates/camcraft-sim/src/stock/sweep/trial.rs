//! A trial copy of the loop that lowers a row, generic over what is beneath
//! the top (decision 0079): to time it against the real one, which it does not
//! replace. Wired into nothing.

use camcraft_geom::heightmap::narrow;
use camcraft_geom::mesh::distance_to_segment;
use glam::{DVec2, DVec3, dvec2};

use super::super::under::Beneath;
use super::{CellRect, Piece, RowCut, Stock, SweptTool, Underside, capsule_row, lower_rows};

/// [`super::lower_row`], but a cell lowered to `depth` is left where
/// `beneath` says a cut to it leaves the column's top.
#[allow(clippy::too_many_arguments)]
fn lower_row_beneath<T: SweptTool, B: Beneath + ?Sized>(
    cells: &mut [f32],
    iy: u32,
    (i0, i1): (u32, u32),
    (origin, pitch): (DVec2, f64),
    under: &Underside<'_, T>,
    lowest: f64,
    distance: impl Fn(DVec2) -> f64,
    beneath: &B,
) -> Option<RowCut> {
    let floor = narrow(under.floor);
    let mut cut: Option<RowCut> = None;
    for ix in i0..=i1 {
        let Some(slot) = cells.get_mut(ix as usize) else {
            continue;
        };
        let cur = f64::from(*slot);
        if !cur.is_finite() || cur <= lowest {
            continue;
        }
        let p = origin + dvec2(f64::from(ix) * pitch, f64::from(iy) * pitch);
        let Some(h) = under.tool.height_at(distance(p)) else {
            continue;
        };
        let depth = (under.z + h).max(under.floor);
        if depth < cur {
            *slot = beneath.snap(ix, iy, narrow(depth), floor);
            let lowered = cur - f64::from(*slot);
            let c = cut.get_or_insert(RowCut {
                deepest: 0.0,
                lowered: 0.0,
                lo: ix,
                hi: ix,
            });
            c.deepest = c.deepest.max(cur - depth);
            c.lowered += lowered;
            c.hi = ix;
        }
    }
    cut
}

impl Stock {
    /// [`Stock::stamp_level`] through [`lower_row_beneath`].
    fn stamp_level_beneath<T: SweptTool, B: Beneath + ?Sized>(
        &mut self,
        from: DVec3,
        to: DVec3,
        tool: &T,
        beneath: &B,
    ) -> Piece {
        let r = tool.max_radius();
        let Some(rect) = CellRect::join(self.footprint(from, r), self.footprint(to, r)) else {
            return Piece::default();
        };
        let (a, b) = (from.truncate(), to.truncate());
        let under = Underside {
            tool,
            z: from.z.min(to.z),
            floor: self.floor,
        };
        let pitch = self.field.pitch();
        let origin = self.field.origin();
        let nx = self.field.nx() as usize;
        let row = |iy: u32, cells: &mut [f32]| -> Option<RowCut> {
            let y = origin.y + f64::from(iy) * pitch;
            let (lo, hi) = capsule_row(a, b, r, y)?;
            let first = ((lo - origin.x) / pitch).floor() - 1.0;
            let last = ((hi - origin.x) / pitch).ceil() + 1.0;
            let (x0, x1) = (f64::from(rect.x0), f64::from(rect.x1));
            if !first.is_finite() || !last.is_finite() || last < x0 || first > x1 {
                return None;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (i0, i1) = (first.max(x0) as u32, last.min(x1) as u32);
            let lowest = f64::NEG_INFINITY;
            lower_row_beneath(
                cells,
                iy,
                (i0, i1),
                (origin, pitch),
                &under,
                lowest,
                |p| distance_to_segment(p, a, b),
                beneath,
            )
        };
        let work = u64::from(rect.width()) * u64::from(rect.height());
        lower_rows(self.field.data_mut(), (nx, pitch * pitch), rect, work, row)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests {
    use std::time::Instant;

    use glam::{dvec2, dvec3};

    use super::*;
    use crate::stock::under::{RowBuilder, Solid, UnderBuilder};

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

    /// The trial's loop through [`Solid`] cuts exactly as the real one, cell
    /// for cell and in what it says it cut.
    #[test]
    fn solid_cuts_as_today() {
        let base = Stock::block(dvec2(0.0, 0.0), dvec2(20.0, 20.0), 10.0, 0.0, 0.1).unwrap();
        let moves = raster(20.0, 1.3, &[8.0, 6.5]);
        let (mut a, mut b) = (base.clone(), base);
        for &(from, to) in &moves {
            let x = a.stamp_level(from, to, &Ball(2.0));
            let y = b.stamp_level_beneath(from, to, &Ball(2.0), &Solid);
            assert_eq!(x, y);
        }
        assert_eq!(a, b);
    }

    /// A void under the cut: the top falls to the material under it.
    #[test]
    fn a_cut_into_a_void_leaves_the_material_under_it() {
        let mut s = Stock::block(dvec2(0.0, 0.0), dvec2(10.0, 10.0), 10.0, 0.0, 0.5).unwrap();
        let (nx, ny) = (s.field.nx(), s.field.ny());
        let tops = vec![10.0_f32; nx as usize];
        let mut b = UnderBuilder {
            nx,
            floor: 0.0,
            rows: (0..ny).map(|_| RowBuilder::solid(&tops, 0.0)).collect(),
        };
        for iy in 0..ny {
            for ix in 0..nx {
                b.remove(ix, iy, 4.0, 7.0);
            }
        }
        let d = b.dense();
        s.stamp_level_beneath(dvec3(-5.0, 5.0, 5.0), dvec3(15.0, 5.0, 5.0), &Flat(1.0), &d);
        assert_eq!(s.field.get(3, 10), Some(4.0));
        assert_eq!(s.field.get(3, 0), Some(10.0));
        s.stamp_level_beneath(dvec3(-5.0, 0.0, 2.0), dvec3(15.0, 0.0, 2.0), &Flat(1.0), &d);
        assert_eq!(s.field.get(3, 0), Some(2.0));
    }

    /// A way to cut the grid, to time.
    type Run<'a> = Box<dyn Fn() -> Stock + 'a>;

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

    /// Measurement 2 of decision 0079: the time to lower rows through the
    /// trial loop, with nothing beneath (`Solid`), a flat bottom and voids,
    /// against today's loop. For a release build:
    /// `cargo test -p camcraft-sim --release --lib stock::sweep::trial -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, run by hand in a release build: decision 0079"]
    fn lowering_rows_timed() {
        // 200 mm square at 0.05 mm: 16 million cells.
        let (size, pitch, top) = (200.0, 0.05, 20.0);
        let base = Stock::block(dvec2(0.0, 0.0), dvec2(size, size), top, 0.0, pitch).unwrap();
        let (nx, ny) = (base.field.nx(), base.field.ny());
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
        let tops = vec![narrow(top); nx as usize];
        let beneath = |void: Option<(f32, f32)>| {
            let mut b = UnderBuilder {
                nx,
                floor: 0.0,
                rows: (0..ny).map(|_| RowBuilder::solid(&tops, 0.0)).collect(),
            };
            for r in &mut b.rows {
                for ix in 0..nx {
                    match void {
                        Some((lo, hi)) => r.remove(ix, lo, hi),
                        None => r.remove(ix, -1.0, 1.0),
                    }
                }
            }
            b
        };
        // A bottom only; a void under every cut (the same work as with none,
        // every lookup walking a void); a void from 13 to 17 that the second
        // pass cuts into, so that the top falls to 13 and the ball after it
        // finds less to cut.
        let (flat_b, under_b, into_b) = (
            beneath(None),
            beneath(Some((5.0, 8.0))),
            beneath(Some((13.0, 17.0))),
        );
        let dense = [flat_b.dense(), under_b.dense(), into_b.dense()];
        let offsets = [
            flat_b.offsets().unwrap(),
            under_b.offsets().unwrap(),
            into_b.offsets().unwrap(),
        ];
        let hybrid = [
            flat_b.hybrid().unwrap(),
            under_b.hybrid().unwrap(),
            into_b.hybrid().unwrap(),
        ];
        drop((flat_b, under_b, into_b));
        for (i, case) in ["a bottom only", "a void in every column"]
            .into_iter()
            .enumerate()
        {
            eprintln!(
                "beneath, {case}: Dense {} MB, Offsets {} MB, Hybrid {} MB",
                dense[i].bytes() / 1_000_000,
                offsets[i].bytes() / 1_000_000,
                hybrid[i].bytes() / 1_000_000,
            );
        }
        let today = || {
            let mut s = base.clone();
            for &(a, b) in &flat {
                s.stamp_level(a, b, &Flat(3.0));
            }
            for &(a, b) in &ball {
                s.stamp_level(a, b, &Ball(3.0));
            }
            s
        };
        fn trial<B: Beneath + ?Sized>(
            base: &Stock,
            flat: &[(DVec3, DVec3)],
            ball: &[(DVec3, DVec3)],
            beneath: &B,
        ) -> Stock {
            let mut s = base.clone();
            for &(a, b) in flat {
                s.stamp_level_beneath(a, b, &Flat(3.0), beneath);
            }
            for &(a, b) in ball {
                s.stamp_level_beneath(a, b, &Ball(3.0), beneath);
            }
            s
        }
        // The clone of the grid each round costs, alone.
        let clone = times(|| base.clone(), 5);
        eprintln!("clone of the grid alone: best {:.3} s", clone[0]);
        // The same result, cell for cell.
        assert_eq!(today(), trial(&base, &flat, &ball, &Solid));
        let rounds = 7;
        // Interleaved, so whatever else the machine does falls on all alike.
        let mut all: Vec<(String, Vec<f64>)> = Vec::new();
        for _ in 0..rounds {
            let mut runs: Vec<(String, Run<'_>)> = vec![
                ("today".into(), Box::new(today)),
                ("today again".into(), Box::new(today)),
                (
                    "trial, Solid".into(),
                    Box::new(|| trial(&base, &flat, &ball, &Solid)),
                ),
            ];
            let (b0, f0, b1) = (&base, &flat, &ball);
            for (i, case) in ["bottom only", "void under the cut", "void cut into"]
                .into_iter()
                .enumerate()
            {
                let (d, o, h) = (&dense[i], &offsets[i], &hybrid[i]);
                runs.push((
                    format!("Dense, {case}"),
                    Box::new(move || trial(b0, f0, b1, d)),
                ));
                runs.push((
                    format!("Offsets, {case}"),
                    Box::new(move || trial(b0, f0, b1, o)),
                ));
                runs.push((
                    format!("Hybrid, {case}"),
                    Box::new(move || trial(b0, f0, b1, h)),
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
}
