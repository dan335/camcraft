//! The levels the strategies cut at: a stepdown's slabs from a top down to a
//! bottom, evenly spaced or each a whole stepdown, the flat levels each slab
//! takes in, the fine levels between them, and when two levels are one.

use camcraft_job::must::is_positive;

use crate::StrategyError;

/// Levels closer than this are one, in millimetres.
pub(crate) const SAME_LEVEL: f64 = 1.0e-6;

/// The most levels a run is bounded to, so a tiny step against a tall part
/// cannot run away: where more would be needed, they are refused
/// ([`StrategyError::TooMany`]) rather than stop short of the bottom.
const MOST_LEVELS: usize = 10_000;

/// That `count` of `what` is no more than `MOST_LEVELS`.
fn within_most_levels(what: &'static str, count: f64) -> Result<(), StrategyError> {
    #[allow(clippy::cast_precision_loss)]
    if count > MOST_LEVELS as f64 {
        return Err(StrategyError::TooMany {
            what,
            count,
            most: MOST_LEVELS,
        });
    }
    Ok(())
}

/// `levels` in order, highest first when `down`, those within [`SAME_LEVEL`]
/// of the one before left out.
pub(crate) fn sort_levels(levels: &mut Vec<f64>, down: bool) {
    if down {
        levels.sort_by(|a, b| b.total_cmp(a));
    } else {
        levels.sort_by(f64::total_cmp);
    }
    levels.dedup_by(|a, b| (*a - *b).abs() < SAME_LEVEL);
}

/// Stock standing less than this above a level is not material to cut there, in
/// millimetres. Far below any tolerance, far above the grid's f32 storage error.
pub(crate) const MATERIAL_THICKNESS: f64 = 1.0e-3;

/// The levels from `top` down to `bottom`, evenly spaced no more than `stepdown`
/// apart, the last at `bottom`: `bottom` alone with no stepdown. None when
/// `bottom` is not below `top`; more than `MOST_LEVELS` are refused.
pub(crate) fn even_levels(
    top: f64,
    bottom: f64,
    stepdown: Option<f64>,
) -> Result<Vec<f64>, StrategyError> {
    let span = top - bottom;
    if !(span > 1e-9 && bottom.is_finite()) {
        return Ok(Vec::new());
    }
    let count = stepdown.map_or(1.0, |d| (span / d - 1e-9).ceil()).max(1.0);
    within_most_levels("levels", count)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = count as u32;
    Ok((1..=count)
        .map(|i| {
            if i == count {
                bottom
            } else {
                top - span * f64::from(i) / f64::from(count)
            }
        })
        .collect())
}

/// The levels from `top` down to `bottom`, each a whole `stepdown` below the
/// one above but the last, at `bottom`. More than `MOST_LEVELS` are refused.
fn whole_levels(top: f64, bottom: f64, stepdown: f64) -> Result<Vec<f64>, StrategyError> {
    let count = ((top - bottom) / stepdown).ceil().max(1.0);
    within_most_levels("levels", count)?;
    // A small whole number, so the narrowing is exact.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = count as u32;
    let mut levels: Vec<f64> = Vec::new();
    for i in 1..=count {
        let mut z = (top - f64::from(i) * stepdown).max(bottom);
        // A rounding error above the bottom is the bottom: a stepdown that
        // divides the depth exactly in millimetres need not in binary.
        if z - bottom < SAME_LEVEL {
            z = bottom;
        }
        levels.push(z);
        if z <= bottom {
            break;
        }
    }
    Ok(levels)
}

/// The levels a 2D cut goes down through from `top` to `bottom`: whole
/// stepdowns and what is left (`whole_levels`), or, `even`, the depth shared
/// out (`even_levels`); `bottom` alone with no stepdown, and none when
/// `bottom` is not below `top`; too many are refused, as theirs are.
pub fn stepped_levels(
    top: f64,
    bottom: f64,
    stepdown: Option<f64>,
    even: bool,
) -> Result<Vec<f64>, StrategyError> {
    match stepdown {
        Some(d) if !even && top - bottom > 1.0e-9 => whole_levels(top, bottom, d),
        d => even_levels(top, bottom, d),
    }
}

/// The levels from `top` down to `bottom` a whole `stepdown` apart
/// (`whole_levels`), each with the flat levels among `flats` that lie
/// between it and the one above, lowest first: each is cut after the level
/// just below it.
pub(crate) fn slabs(
    top: f64,
    bottom: f64,
    stepdown: f64,
    flats: &[f64],
) -> Result<Vec<(f64, Vec<f64>)>, StrategyError> {
    let levels = whole_levels(top, bottom, stepdown)?;
    Ok(with_flats(levels, top, bottom, flats))
}

/// As [`slabs`], but evenly spaced (`even_levels`). A depth that is not a
/// whole number of stepdowns is shared out, rather than left to a last slab
/// as thin as the remainder: that one costs a whole level of passes for
/// little material, and is never more levels than [`slabs`] makes.
pub(crate) fn even_slabs(
    top: f64,
    bottom: f64,
    stepdown: f64,
    flats: &[f64],
) -> Result<Vec<(f64, Vec<f64>)>, StrategyError> {
    let levels = even_levels(top, bottom, Some(stepdown))?;
    Ok(with_flats(levels, top, bottom, flats))
}

/// `levels`, from the top down, each with the flat levels among `flats` that
/// lie between it and the one above, lowest first.
fn with_flats(levels: Vec<f64>, top: f64, bottom: f64, flats: &[f64]) -> Vec<(f64, Vec<f64>)> {
    let mut slabs: Vec<(f64, Vec<f64>)> = levels.into_iter().map(|z| (z, Vec::new())).collect();
    for &f in flats {
        if !(f > bottom && f < top) || slabs.iter().any(|(z, _)| (z - f).abs() < SAME_LEVEL) {
            continue;
        }
        if let Some(slab) = slabs.iter_mut().find(|(z, _)| *z < f) {
            slab.1.push(f);
        }
    }
    for (_, flats) in &mut slabs {
        sort_levels(flats, false);
    }
    slabs
}

/// `slabs`, as [`slabs`] makes them from the top down to `top`, with the
/// fine stepdown in each: levels between the slab's level and each flat in
/// it, and from the highest of them up to the level above, or `top`, so the
/// steps between are no taller than `fine`. Each is cut, as a flat level is,
/// after the slab's level and the ones below it in the slab, over what they
/// left: on a slope, the terraces they leave cut down to steps `fine` tall.
///
/// Up to a flat, and up to the level above, they are as many as keep each
/// step within `fine`, spaced evenly: counted up from below, the last would
/// fall anywhere short of the flat or the level above, as close as a hair. A
/// level a hair below a flat that must be cut takes nothing the flat level
/// would not, while it leaves the flat face standing alone above it as a
/// ridge, narrower than the tool, for the flat level to take on its own; and
/// one a hair below the level above takes the hair of material the level
/// above left over the terrace, a whole level of passes for nothing worth
/// one (decision 0036, amended by 0066). None goes past a flat, whose own
/// come up from it. More than `MOST_LEVELS` between two levels is
/// refused.
pub(crate) fn with_fine_levels(
    mut slabs: Vec<(f64, Vec<f64>)>,
    top: f64,
    fine: f64,
) -> Result<Vec<(f64, Vec<f64>)>, StrategyError> {
    if !is_positive(fine) {
        return Ok(slabs);
    }
    let mut above = top;
    for (z, fills) in &mut slabs {
        let mut bases: Vec<f64> = std::iter::once(*z).chain(fills.iter().copied()).collect();
        sort_levels(&mut bases, false);
        for (k, &base) in bases.iter().enumerate() {
            let gap = bases.get(k + 1).copied().unwrap_or(above) - base;
            let steps = (gap / fine - 1e-9).ceil().max(1.0);
            within_most_levels("fine levels", steps)?;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let steps = steps as u32;
            fills.extend((1..steps).map(|i| base + gap * f64::from(i) / f64::from(steps)));
        }
        sort_levels(fills, false);
        above = *z;
    }
    Ok(slabs)
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_even_and_end_at_the_bottom() {
        assert_eq!(
            even_levels(0.0, -5.0, Some(2.0)).unwrap(),
            vec![-5.0 / 3.0, -10.0 / 3.0, -5.0]
        );
        assert_eq!(even_levels(0.0, -4.0, Some(2.0)).unwrap(), vec![-2.0, -4.0]);
        assert_eq!(even_levels(0.0, -1.0, Some(2.0)).unwrap(), vec![-1.0]);
        assert_eq!(
            even_levels(0.0, -5.0, None).unwrap(),
            vec![-5.0],
            "the bottom alone"
        );
        assert!(even_levels(0.0, 0.0, Some(2.0)).unwrap().is_empty());
        assert!(even_levels(0.0, 1.0, None).unwrap().is_empty());
    }

    /// Fine levels go up from each level and from each flat in its slab, as
    /// many as keep each step within the fine stepdown, evenly, to the level
    /// above, or the top, and to each flat; one that falls on a flat is that
    /// flat. Each slab's are lowest first, to be cut in order.
    #[test]
    fn fine_levels_fill_each_slab_up_to_the_level_above() {
        let s = with_fine_levels(slabs(10.0, 0.0, 4.0, &[5.0]).unwrap(), 10.0, 1.5).unwrap();
        let want: [(f64, Vec<f64>); 3] = [
            (6.0, vec![6.0 + 4.0 / 3.0, 6.0 + 8.0 / 3.0]),
            (2.0, vec![3.5, 5.0]),
            (0.0, vec![1.0]),
        ];
        assert_eq!(s.len(), want.len(), "{s:?}");
        for ((z, fills), (wz, wf)) in s.iter().zip(&want) {
            assert_eq!(z, wz, "{s:?}");
            assert_eq!(fills.len(), wf.len(), "{s:?}");
            assert!(
                fills.iter().zip(wf).all(|(a, b)| (a - b).abs() < 1e-9),
                "{s:?}"
            );
        }
        // Not a number, or no step at all: nothing added.
        let plain = slabs(10.0, 0.0, 4.0, &[5.0]).unwrap();
        for bad in [0.0, -1.0, f64::NAN] {
            assert_eq!(with_fine_levels(plain.clone(), 10.0, bad).unwrap(), plain);
        }
    }

    /// A depth that is not a whole number of stepdowns: even slabs share it
    /// out, as many as a stepdown apart from the top makes and never a
    /// sliver; one that is, as [`slabs`] has it.
    #[test]
    fn even_slabs_share_out_the_depth() {
        let zs = |s: Vec<(f64, Vec<f64>)>| s.into_iter().map(|s| s.0).collect::<Vec<f64>>();
        let stepped = zs(slabs(0.0, -39.37, 12.7, &[]).unwrap());
        let even = zs(even_slabs(0.0, -39.37, 12.7, &[]).unwrap());
        assert_eq!(stepped.len(), even.len());
        assert!((stepped[3] - stepped[2] + 1.27).abs() < 1e-9, "{stepped:?}");
        for (z, k) in even.iter().zip([1.0, 2.0, 3.0, 4.0]) {
            assert!((z + 39.37 * k / 4.0).abs() < 1e-9, "{even:?}");
        }
        assert_eq!(even.last(), Some(&-39.37));
        let (even, stepped) = (
            zs(even_slabs(19.05, 0.0, 6.35, &[]).unwrap()),
            zs(slabs(19.05, 0.0, 6.35, &[]).unwrap()),
        );
        assert_eq!(even.len(), stepped.len());
        assert!(
            even.iter().zip(&stepped).all(|(a, b)| (a - b).abs() < 1e-9),
            "{even:?}"
        );
        // Flats as slabs has them.
        let s = even_slabs(10.0, 0.0, 4.0, &[5.0, 9.0]).unwrap();
        let want = [10.0 - 10.0 / 3.0, 10.0 - 20.0 / 3.0, 0.0];
        assert!(
            zs(s.clone())
                .iter()
                .zip(want)
                .all(|(a, b)| (a - b).abs() < 1e-9)
        );
        assert_eq!(s[0].1, vec![9.0]);
        assert_eq!(s[1].1, vec![5.0]);
    }

    /// Fine levels below a flat in their slab are spaced evenly up to it,
    /// none a hair below it, and none go past it: those above it come up
    /// from it.
    #[test]
    fn fine_levels_never_crowd_a_flat() {
        let s = with_fine_levels(slabs(0.0, -10.0, 10.0, &[-2.49]).unwrap(), 0.0, 2.5).unwrap();
        assert_eq!(s.len(), 1);
        let (z, fills) = &s[0];
        assert_eq!(*z, -10.0);
        let step = 7.51 / 4.0;
        let want = [-10.0 + step, -10.0 + 2.0 * step, -10.0 + 3.0 * step, -2.49];
        assert_eq!(fills.len(), want.len(), "{fills:?}");
        for (a, b) in fills.iter().zip(want) {
            assert!((a - b).abs() < 1e-9, "{fills:?}");
        }
        // Above it, from it, evenly up to the top: 4.9 in two steps, -2.45,
        // none past 0, and none a hair below it.
        let s = with_fine_levels(slabs(0.0, -10.0, 10.0, &[-4.9]).unwrap(), 0.0, 2.5).unwrap();
        let fills = &s[0].1;
        assert!(fills.iter().any(|f| (f + 2.45).abs() < 1e-9), "{fills:?}");
        assert!(fills.iter().all(|f| *f < -1.0), "{fills:?}");
    }

    /// 3/4" stock at 1/8" and at 1/4" a level: the depth is a whole number of
    /// steps in millimetres, but not in binary, where the last step falls a
    /// rounding error short of the bottom. It is the bottom, cut once.
    #[test]
    fn a_step_that_divides_the_depth_ends_on_the_bottom_once() {
        for (step, count) in [(3.175, 6), (6.35, 3)] {
            let zs: Vec<f64> = slabs(19.05, 0.0, step, &[])
                .unwrap()
                .iter()
                .map(|s| s.0)
                .collect();
            assert_eq!(zs.len(), count, "{step}: {zs:?}");
            assert_eq!(zs.last(), Some(&0.0), "{step}: {zs:?}");
            for pair in zs.windows(2) {
                let [a, b] = pair else { continue };
                assert!(a - b > step * 0.5, "{step}: {zs:?}");
            }
        }
    }

    /// More levels than a run is bounded to are refused, never cut short of
    /// the bottom nor stepped deeper than asked; as many as it is are made.
    #[test]
    fn too_many_levels_are_refused() {
        let refused = |e: Option<StrategyError>| {
            let Some(StrategyError::TooMany { count, .. }) = e else {
                return false;
            };
            count == 20_000.0
        };
        assert!(refused(slabs(20.0, 0.0, 0.001, &[]).err()));
        assert!(refused(even_slabs(20.0, 0.0, 0.001, &[]).err()));
        for even in [false, true] {
            assert!(refused(stepped_levels(20.0, 0.0, Some(0.001), even).err()));
            let most = stepped_levels(10.0, 0.0, Some(0.001), even).unwrap();
            assert_eq!((most.len(), most.last()), (MOST_LEVELS, Some(&0.0)));
        }
    }

    #[test]
    fn levels_end_at_the_bottom_and_take_in_the_flats() {
        let s = slabs(10.0, 0.5, 4.0, &[5.5, 2.0, 7.0, 6.0]).unwrap();
        let zs: Vec<f64> = s.iter().map(|s| s.0).collect();
        assert_eq!(zs, vec![6.0, 2.0, 0.5]);
        // Each flat in the slab of the level just below it; one on a level is
        // that level.
        assert_eq!(s[0].1, vec![7.0]);
        assert_eq!(s[1].1, vec![5.5]);
        assert!(s[2].1.is_empty());
    }
}
