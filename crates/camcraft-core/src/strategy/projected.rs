//! Finishing by a pattern laid out seen from above and dropped onto the part:
//! what the 3D finishing strategies share once their passes are placed.
//!
//! A strategy lays out its pattern as lines in the plane, in the order they are
//! cut and each the way it runs: a spiral, spokes, a spiral morphed to the
//! boundary, a project's picked curves, passes between a morph's two.
//! [`project`] keeps them to the area, and to the slopes asked for, and lays
//! each on the part as every finish lays its lines ([`crate::strategy::lay`]):
//! refined until it is within tolerance, and broken where nothing is under the
//! tool, at a wall, and down a plunge. It keeps the pattern's order: the linker
//! joins each pass to the next.

use std::collections::HashMap;

use camcraft_geom::contour::{Region, polyline_length, simplify};
use camcraft_geom::mesh::distance_to_segment;
use camcraft_job::tool_shape::ToolProfile;
use camcraft_toolpath::control::{Watch, share};
use camcraft_toolpath::cutter::surfaces::Seat;
use camcraft_toolpath::path::rate::RatedPath;
use camcraft_toolpath::path::toolpath::Lay;
use glam::DVec2;
use rayon::prelude::*;

use crate::strategy::emit::{Emit, Run, start_near};
use crate::strategy::field;
use crate::strategy::lay::{LayParams, LayReport, sweep_open_polyline, sweep_polyline};
use crate::strategy::slope::{self, SlopeCounts};
use crate::strategy::{StrategyError, check};

/// A line of a pattern, seen from above.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    /// Its points; a closed curve does not repeat its first.
    pub points: Vec<DVec2>,
    /// Whether it closes on itself.
    pub closed: bool,
}

impl Curve {
    /// An open curve through `points`.
    pub fn open(points: Vec<DVec2>) -> Self {
        Self {
            points,
            closed: false,
        }
    }

    /// A closed curve through `points`.
    pub fn closed(points: Vec<DVec2>) -> Self {
        Self {
            points,
            closed: true,
        }
    }
}

/// How a pattern is dropped onto the part.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectParams {
    /// Distance between neighbouring passes, in millimetres: slopes are judged
    /// every third of it, or every half of the tool's radius where that is less,
    /// and a stretch shorter than two of those is not cut.
    pub stepover: f64,
    /// Chordal tolerance along each pass, in millimetres.
    pub tolerance: f64,
    /// Largest Z drop, in millimetres, that may be cut rather than linked.
    pub max_cut_step: f64,
    /// Where the surface is at least this steep, in radians from level.
    pub slope_from: f64,
    /// And at most this steep.
    pub slope_to: f64,
    /// How far above where the tool rests on the part each pass runs, in
    /// millimetres, negative to go below: a project's axial offset; none for
    /// a pattern.
    pub raise: f64,
    /// What it tells how far it has got, and asks whether to stop.
    pub watch: Watch,
}

impl Default for ProjectParams {
    fn default() -> Self {
        Self {
            stepover: 0.5,
            tolerance: 0.01,
            max_cut_step: 0.5,
            slope_from: 0.0,
            slope_to: std::f64::consts::FRAC_PI_2,
            raise: 0.0,
            watch: Watch::default(),
        }
    }
}

/// What happened while dropping a pattern onto the part.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ProjectReport {
    /// Passes cut.
    pub passes: u64,
    /// Stretches left out for being outside the slope range asked for.
    pub outside_slope: u64,
    /// Stretches too short to be worth cutting.
    pub fragments: u64,
    /// What laying the passes on the part found.
    pub sweep: LayReport,
    /// Rings round the walls the passes leave to them.
    pub walls: u64,
}

impl ProjectReport {
    /// Whether anything needs the caller's attention.
    pub fn is_clean(&self) -> bool {
        self.sweep.is_clean()
    }
}

/// `curves`, in order, kept to `area` and the slopes asked for, and cut on the
/// part.
///
/// The path holds [`MoveRole::Cut`](camcraft_toolpath::path::toolpath::MoveRole::Cut)
/// passes separated by
/// [`MoveRole::Link`](camcraft_toolpath::path::toolpath::MoveRole::Link) moves,
/// in the pattern's order. A closed curve kept whole is started nearest where
/// the tool is.
pub fn project(
    seat: &Seat<'_>,
    area: &Region,
    curves: &[Curve],
    params: &ProjectParams,
) -> Result<(RatedPath, ProjectReport), StrategyError> {
    check("stepover", params.stepover)?;
    check("tolerance", params.tolerance)?;
    check("max_cut_step", params.max_cut_step)?;
    slope::check_range(params.slope_from, params.slope_to)?;
    if !params.raise.is_finite() {
        return Err(StrategyError::BadParameter {
            name: "raise",
            value: params.raise,
        });
    }
    let mut report = ProjectReport::default();
    // Slopes judged as scallop's grid does, and kept to the range asked for and
    // nothing else: a steep stretch is cut down the part as a
    // parallel pass is, broken only where it falls further than a cut step.
    let pitch = field::pitch(params.stepover, seat.tool().max_radius());
    let range = (params.slope_from, params.slope_to, params.slope_to);
    let thin = 0.25 * params.tolerance;
    let sweep = LayParams {
        seed: params.stepover,
        tolerance: params.tolerance,
        max_cut_step: params.max_cut_step,
    };

    // Each stage in parallel over what the last gave, and in its order: a
    // spiral is one line, but many stretches once kept to the area. The
    // stretches within the slopes asked for...
    let share = share(1, curves.len());
    let kept: Vec<(Vec<Stretch>, SlopeCounts)> = curves
        .par_iter()
        .map(|curve| {
            let mut counts = SlopeCounts::default();
            if params.watch.stopped() {
                return (Vec::new(), counts);
            }
            params.watch.add(share);
            let points = simplify(&curve.points, curve.closed, thin);
            let stretches = slope::keep(seat, (points, curve.closed), pitch, range, &mut counts);
            (stretches, counts)
        })
        .collect();
    params.watch.check()?;
    let mut stretches = Vec::new();
    for (some, counts) in kept {
        report.outside_slope += counts.outside_slope;
        stretches.extend(some);
    }
    // ...then within the area, long enough to be worth cutting...
    let clipped = stretches
        .par_iter()
        .map(|(points, closed)| clip_in_order(area, points, *closed))
        .collect::<Result<Vec<_>, StrategyError>>()?;
    let mut pieces = Vec::new();
    for (points, closed) in clipped.into_iter().flatten() {
        if !closed && polyline_length(&points) < 2.0 * pitch {
            report.fragments += 1;
        } else {
            pieces.push((points, closed));
        }
    }
    // ...and cut on the part.
    let swept: Vec<(Vec<Run>, LayReport)> = pieces
        .par_iter()
        .map(|(points, closed)| {
            let mut found = LayReport::default();
            let runs = if *closed {
                sweep_polyline(seat, points, true, &sweep, &mut found)
            } else {
                sweep_open_polyline(seat, points, &sweep, &mut found)
            };
            if params.watch.showing() {
                params.watch.show(runs.iter().map(Run::shown));
            }
            (runs, found)
        })
        .collect();

    let mut emit = Emit::new();
    // Every pass is dropped onto the part, where the tool rests on it.
    emit.told.lay = Some(Lay::OverPart);
    for (runs, found) in swept {
        report.sweep += found;
        for mut run in runs {
            if run.closed
                && let Some(at) = emit.at
            {
                start_near(&mut run, at);
            }
            // Judged and broken where the tool rests, then raised.
            for p in &mut run.points {
                p.z += params.raise;
            }
            emit.emit(&run)?;
        }
    }
    report.passes = emit.passes;
    Ok((emit.path, report))
}

/// A stretch of a line: its points, and whether it closes on itself.
type Stretch = (Vec<DVec2>, bool);

/// The stretches of the line `points` inside `area`, in the order the line runs
/// through them: the clipper hands them back in an order of its own.
fn clip_in_order(
    area: &Region,
    points: &[DVec2],
    closed: bool,
) -> Result<Vec<Stretch>, StrategyError> {
    let pieces = area.clip_lines(&[(points.to_vec(), closed)])?;
    if pieces.len() < 2 {
        return Ok(pieces);
    }
    // Where along the line each piece starts: by the first point of the line it
    // keeps, which the clipper hands back to within its tick; failing that, by
    // the segment nearest its start.
    let key = |p: DVec2| {
        // A hash key a micron across, not a coordinate.
        #[allow(clippy::cast_possible_truncation)]
        let k = ((p.x * 1.0e3).round() as i64, (p.y * 1.0e3).round() as i64);
        k
    };
    let mut at: HashMap<(i64, i64), usize> = HashMap::new();
    for (i, &p) in points.iter().enumerate() {
        at.entry(key(p)).or_insert(i);
    }
    let segments = if closed {
        points.len()
    } else {
        points.len().saturating_sub(1)
    };
    // Places counted in half segments: `2i` at vertex `i`, `2i + 1` along the
    // segment after it.
    let nearest_segment = |p: DVec2| -> usize {
        (0..segments)
            .filter_map(|i| {
                let a = *points.get(i)?;
                let b = *points.get((i + 1) % points.len())?;
                Some((i, distance_to_segment(p, a, b)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(usize::MAX, |(i, _)| 2 * i + 1)
    };
    let place = |piece: &[DVec2]| -> usize {
        let kept = piece.iter().skip(1).find_map(|&p| at.get(&key(p)).copied());
        match (kept, piece.first()) {
            // Along the segment before the vertex it keeps.
            (Some(i), _) => (2 * i).saturating_sub(1),
            (None, Some(&first)) => nearest_segment(first),
            (None, None) => usize::MAX,
        }
    };
    let mut placed: Vec<(usize, Stretch)> = pieces.into_iter().map(|p| (place(&p.0), p)).collect();
    placed.sort_by_key(|p| p.0);
    Ok(placed.into_iter().map(|(_, p)| p).collect())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use camcraft_geom::synthetic;
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
    use camcraft_toolpath::cutter::dropcutter::DropCutter;
    use camcraft_toolpath::cutter::surfaces::PartSurfaces;
    use glam::dvec2;

    use super::*;

    /// The slope range is the one asked for and nothing else: a
    /// step lower than a cut step, steeper than a plunge where the tool drops
    /// off it, is cut down to 89.9° as it is to 90°.
    #[test]
    fn a_range_short_of_a_wall_cuts_what_every_slope_does() {
        let mesh = synthetic::step(0.4, 6.0);
        let part = PartSurfaces::whole(DropCutter::new(&mesh));
        let tool = EffectiveTool::new(&Flat::new(1.0).unwrap(), Allowance::none()).unwrap();
        let seat = part.under(&tool).unwrap();
        let area = Region::rectangle(dvec2(-5.0, -5.0), dvec2(5.0, 5.0));
        let across = [Curve::open(vec![dvec2(-4.0, 0.0), dvec2(4.0, 0.0)])];
        let cut = |slope_to: f64| {
            let params = ProjectParams {
                stepover: 0.1,
                tolerance: 0.01,
                slope_to,
                ..Default::default()
            };
            project(&seat, &area, &across, &params).unwrap()
        };
        let (all, every) = cut(std::f64::consts::FRAC_PI_2);
        let (short, report) = cut(89.9_f64.to_radians());
        assert_eq!(every.passes, 1, "{every:?}");
        assert_eq!(report.passes, 1, "{report:?}");
        assert_eq!(short, all);
    }
}
