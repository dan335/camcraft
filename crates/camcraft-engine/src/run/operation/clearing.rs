//! The paths of the strategies that cut level by level or straight down:
//! clearing, 2D cutting, facing and drilling, and what they are cut to.

use camcraft_job::{HeightsUsed, LeadSizes, MachineSpeeds, Outline, Own, Pecks};
use camcraft_strategy::StrategyError;

use super::*;

/// Pocket clearing of the material as it stands, a level each stepdown and, with
/// flat areas, one on each flat face, within the sweep and `limit`, dropping rings
/// shorter than `min_ring_length`.
pub(super) fn pocket_clearing_paths(
    work: &Work<'_>,
    min_ring_length: f64,
    flat_areas: bool,
    limit: Option<&Region>,
    stock: &Stock,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (job, name) = (work.job, work.name);
    let mut reach = work.round_fixtures(work.held_reach(job.tolerance)?)?;
    let (top, bottom) = work.resolved.heights.levels_3d(work.heights);
    let params = ClearingParams {
        watch: work.watch.clone(),
        // Checked with the job: it always has one.
        stepdown: work.resolved.passes.stepdown.unwrap_or(f64::NAN),
        stepover: work.resolved.passes.stepover,
        top,
        bottom,
        min_ring_length,
        kept_on_right: work.kept_on_right(),
        flats: work.flat_levels(Flats::with_tops_if(flat_areas)),
    };
    let (sweep_lo, sweep_hi) = work.sweep();
    let sweep = Region::rectangle(sweep_lo, sweep_hi);
    let base = *work.tool.base();
    let (path, report) =
        pocket_clearing(&mut reach, &sweep, limit, stock, &base, &params).map_err(in_op(name))?;
    if report.rings == 0 {
        warnings.push(NOTHING_TO_CLEAR.into());
    }
    Ok((path, report.rings, StrategyDetail::PocketClearing(report)))
}

/// What adaptive clearing, 3D or 2D, asks of its strategy whichever it is:
/// the cutting direction, the tightest it turns, whether it goes down into
/// a closed area along a slot down its middle, and its links, staying down
/// as far round as `stay_down_level` asks, in percent, `stay_down_clearance`
/// off the material and lifted `lift_height`; and whether its cutting moves
/// are fed from the cut (decision 0070).
pub(super) struct AdaptiveShared {
    pub(super) direction: CutDirection,
    pub(super) min_cutting_radius: f64,
    pub(super) slot_clearing: bool,
    pub(super) stay_down_level: f64,
    pub(super) stay_down_clearance: f64,
    pub(super) lift_height: f64,
    pub(super) feed_from_cut: bool,
    /// The machine's top speeds, where its moves read the machine
    /// ([`Own::Adaptive`](camcraft_job::Own::Adaptive)).
    pub(super) machine: Option<MachineSpeeds>,
}

/// What an adaptive clearing operation asks of its strategy.
pub(super) struct AdaptiveAsked {
    pub(super) shared: AdaptiveShared,
    pub(super) flat_areas: bool,
    pub(super) machine_cavities: bool,
    pub(super) order: ContourOrder,
    pub(super) rest_machining: bool,
    pub(super) ignore_stock_less_than: f64,
    pub(super) min_flat_stepdown: f64,
    pub(super) min_axial_engagement: f64,
    pub(super) shallow_areas: bool,
    pub(super) min_shallow_stepdown: f64,
    pub(super) max_shallow_stepover: f64,
}

/// Adaptive clearing of the stock's blocks, or with rest machining of what the
/// operations before it left, a level each stepdown and one on each flat face,
/// within the sweep and `limit`.
///
/// Blocks apart ([`Work::groups`]) are cleared apart: each group from its
/// own top, within the box round it and the room past it, whole before the
/// next, the nearest to where the last ended; so the tool never stays down
/// across the air between them.
pub(super) fn adaptive_paths(
    work: &Work<'_>,
    asked: AdaptiveAsked,
    limit: Option<&Region>,
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (job, name, r) = (work.job, work.name, work.resolved);
    let AdaptiveAsked {
        shared,
        flat_areas,
        machine_cavities,
        order,
        rest_machining,
        ignore_stock_less_than,
        min_flat_stepdown,
        min_axial_engagement,
        shallow_areas,
        min_shallow_stepdown,
        max_shallow_stepover,
    } = asked;
    let mut reach = work.round_fixtures(work.held_reach(job.tolerance)?)?;
    let (top, bottom) = r.heights.levels_3d(work.heights);
    // Flat area detection finds peaks too, each a level as a flat face is: one
    // a hair from a flat is made one level with it by the strategy.
    let mut flats = work.flat_levels(Flats::with_tops_if(flat_areas));
    if flat_areas {
        let axial = r.passes.stock_to_leave.axial;
        let radius = work.tool.cutter_radius();
        flats.extend(
            peak_heights(&work.prepared.part, job.tolerance, radius)
                .into_iter()
                .map(|z| z + axial),
        );
    }
    let params = AdaptiveParams {
        // Checked with the job: it always has one.
        stepdown: r.passes.stepdown.unwrap_or(f64::NAN),
        top,
        bottom,
        flats,
        fine_stepdown: r.passes.fine_stepdown,
        min_flat_stepdown,
        min_axial_engagement,
        shallow: shallow_areas.then_some(Shallow {
            min_stepdown: min_shallow_stepdown,
            max_stepover: max_shallow_stepover,
        }),
        machine_cavities,
        by_area: order == ContourOrder::ByArea,
        before: if rest_machining {
            work.before.to_vec()
        } else {
            Vec::new()
        },
        ignore_less_than: ignore_stock_less_than,
        ..adaptive_params(work, &shared)
    };
    // Room past the stock's sides for the whole tool, so a pass can start
    // beside the block rather than going down into it.
    let room = apart_room(work.tool, r.margin, job.tolerance);
    let within = |(lo, hi): (DVec2, DVec2)| {
        let sweep = Region::rectangle(lo - DVec2::splat(room), hi + DVec2::splat(room));
        match limit {
            Some(l) => sweep.intersection(l).map_err(in_op(name)),
            None => Ok(sweep),
        }
    };
    let base = *work.tool.base();
    let groups = work.groups();
    if groups.len() <= 1 {
        let area = within(work.bounds)?;
        let (path, report) =
            adaptive_rough(&mut reach, &area, work.blocks, &base, &params).map_err(in_op(name))?;
        tell_adaptive(&params, &report, warnings);
        return Ok((path, report.passes, StrategyDetail::Adaptive(report)));
    }
    let mut path = RatedPath::new();
    let mut report = AdaptiveReport::default();
    group_by_group(work.blocks, &groups, &mut path, |k, path| {
        let Some(g) = groups.get(k) else {
            return Ok(());
        };
        let (lo, hi, stock_top) = group_box(work.blocks, g);
        let area = within((lo, hi))?;
        if area.area() <= 1e-9 {
            return Ok(());
        }
        let (top, _) = r.heights.levels_3d(&HeightContext {
            stock_top,
            ..*work.heights
        });
        let own = AdaptiveParams {
            top,
            ..params.clone()
        };
        let (cut, got) =
            adaptive_rough(&mut reach, &area, work.blocks, &base, &own).map_err(in_op(name))?;
        path.append_path(&cut).map_err(in_op(name))?;
        report += got;
        Ok(())
    })?;
    tell_adaptive(&params, &report, warnings);
    Ok((path, report.passes, StrategyDetail::Adaptive(report)))
}

/// What adaptive clearing, 3D or 2D, takes from every operation of it: its
/// tool's load and feeds, its helix down into a closed area, and what
/// `shared` asks of either.
fn adaptive_params(work: &Work<'_>, shared: &AdaptiveShared) -> AdaptiveParams {
    let &AdaptiveShared {
        direction,
        min_cutting_radius,
        slot_clearing,
        stay_down_level,
        stay_down_clearance,
        lift_height,
        feed_from_cut,
        machine,
    } = shared;
    let r = work.resolved;
    let linking = &r.linking;
    // Into a closed area it goes down a helix, or straight; where no helix
    // fits, it ramps along the area.
    let helix_radius = match linking.entry {
        Some(Entry::Plunge) => 0.0,
        _ => linking.helix_diameter / 2.0,
    };
    AdaptiveParams {
        optimal_load: r.passes.stepover,
        radial_stock: r.passes.stock_to_leave.radial,
        feed_from_cut,
        machine_moves: machine.is_some(),
        smoothing: r.passes.smoothing,
        tolerance: work.job.tolerance,
        climb_right: r.tool.clockwise,
        direction,
        helix_radius,
        least_helix_radius: linking.least_helix_diameter / 2.0,
        stay_down: linking.stay_down,
        stay_down_level: stay_down_level / 100.0,
        stay_down_clearance,
        lift_height,
        slot_clearing,
        slot_stepdown: linking.slot_ramp_stepdown,
        ramp_angle: linking.ramp_angle.to_radians(),
        ramp_stepdown: Some(linking.ramp_stepdown),
        safe_distance: linking.safe_distance,
        min_cutting_radius,
        carried: work.carried.cloned(),
        watch: work.watch.clone(),
        ..AdaptiveParams::default()
    }
}

/// What adaptive clearing, 3D or 2D, did as `params` asked, said where it is
/// worth a person's attention: nothing cleared, areas it could not go down
/// into, and a feed from the cut asked for with no machine to hold it to.
/// What it could reach and left, level by level with its place and why, is
/// the checks' to tell (CC248), as is a guard that changed its path (CC247).
fn tell_adaptive(params: &AdaptiveParams, report: &AdaptiveReport, warnings: &mut Vec<String>) {
    if params.feed_from_cut && !params.machine_moves {
        warnings.push(
            "Feed from the cut is on, but there is no machine, or the machine does not say how \
             it moves, so every feed is used as set. Give the machine its top speeds to feed \
             from the cut."
                .into(),
        );
    }
    if report.passes == 0 {
        warnings.push(NOTHING_TO_CLEAR.into());
    }
    if report.no_room > 0 {
        warnings.push(format!(
            "{} left uncut, as there is no room for the tool to go down into {}.",
            many(report.no_room, "area is", "areas are"),
            if report.no_room == 1 { "it" } else { "them" }
        ));
    }
}

/// What clearing that found nothing to clear says.
const NOTHING_TO_CLEAR: &str =
    "This operation found nothing to clear. The stock may already be below its Top.";

/// What a 2D adaptive clearing operation asks of its strategy.
pub(super) struct Adaptive2dAsked {
    pub(super) shared: AdaptiveShared,
    pub(super) even_stepdowns: bool,
    pub(super) order: ContourOrder,
}

/// `areas`, a 2D pocket's, each cleared by adaptive clearing at its levels:
/// from its top down to its floor in one, or with multiple depths a stepdown
/// at a time, evenly where asked. By depth, the areas with the same levels
/// are cleared together, level by level; by area, each all the way down
/// before the next.
pub(super) fn adaptive_2d_paths(
    work: &Work<'_>,
    asked: Adaptive2dAsked,
    (areas, narrow_floors): (&[Area], u64),
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let name = work.name;
    let base = adaptive_params(work, &asked.shared);
    let stepdown = work.resolved.passes.stepdown;
    let mut too_shallow = 0;
    let mut path = RatedPath::new();
    let mut report = AdaptiveReport::default();
    let cutter = *work.tool.base();
    // Where the setup's fixtures keep its tool out, at each level: an island
    // it goes round as it goes round the pocket's own.
    let mut fixtures = work.fixtures_reach()?;
    // Blocks apart are cleared apart, each group's areas whole before the
    // next's, the nearest next, so the tool never stays down across the air
    // between them.
    let blocks = work.groups();
    let mut theirs: Vec<Vec<(usize, &Area)>> = vec![Vec::new(); blocks.len()];
    for (index, area) in areas.iter().enumerate() {
        if let Some(own) = theirs.get_mut(work.group_at(&blocks, &area.region)) {
            own.push((index, area));
        }
    }
    group_by_group(work.blocks, &blocks, &mut path, |k, path| {
        let Some(areas) = theirs.get(k) else {
            return Ok(());
        };
        // Each area's levels, from its top down, and the areas that share
        // them.
        let mut groups: Vec<(f64, Vec<f64>, Vec<Region>)> = Vec::new();
        // Which group each area is in, by its index.
        let mut grouped: Vec<(usize, usize)> = Vec::new();
        for &(index, area) in areas {
            // As many as reach the floor, or refused: never cut short of it.
            if let Some(d) = stepdown {
                camcraft_strategy::levels::within_most_levels(
                    "levels",
                    ((area.top - area.bottom) / d).ceil(),
                )
                .map_err(in_op(name))?;
            }
            let zs = camcraft_strategy::levels::stepped_levels(
                area.top,
                area.bottom,
                stepdown,
                asked.even_stepdowns,
            );
            if zs.is_empty() {
                too_shallow += 1;
                continue;
            }
            let same = |top: f64, levels: &[f64]| {
                asked.order == ContourOrder::ByDepth
                    && (top - area.top).abs() < 1e-9
                    && levels.len() == zs.len()
                    && levels.iter().zip(&zs).all(|(a, b)| (a - b).abs() < 1e-9)
            };
            // Never with one cut before the area it is under.
            let over = area.under;
            let after = grouped
                .iter()
                .find(|(i, _)| Some(*i) == over)
                .map_or(0, |(_, group)| group + 1);
            let own = (after..groups.len())
                .find(|&k| groups.get(k).is_some_and(|(top, zs, _)| same(*top, zs)))
                .unwrap_or(groups.len());
            match groups.get_mut(own) {
                Some((_, _, regions)) => regions.push(area.region.clone()),
                None => groups.push((area.top, zs, vec![area.region.clone()])),
            }
            grouped.push((index, own));
        }
        for (top, zs, regions) in &groups {
            let room = Region::union_all(regions).map_err(in_op(name))?;
            let levels: Vec<(f64, Region)> = match fixtures.as_mut() {
                None => zs.iter().map(|&z| (z, room.clone())).collect(),
                Some(reach) => zs
                    .iter()
                    .zip(reach.at_levels(zs).map_err(in_op(name))?)
                    .map(|(&z, kept)| Ok((z, kept.outside(&room)?)))
                    .collect::<Result<_, camcraft_geom::contour::RegionError>>()
                    .map_err(in_op(name))?,
            };
            let params = AdaptiveParams {
                top: *top,
                bottom: zs.last().copied().unwrap_or(*top),
                ..base.clone()
            };
            let (cut, r) =
                adaptive_clear(&levels, work.blocks, &cutter, &params).map_err(in_op(name))?;
            path.append_path(&cut).map_err(in_op(name))?;
            report += r;
        }
        Ok(())
    })?;
    if too_shallow > 0 {
        warnings.push(too_shallow_said(too_shallow));
    }
    report.narrow_floors = narrow_floors;
    warnings.extend(narrow_floors_said(work, narrow_floors));
    tell_adaptive(&base, &report, warnings);
    Ok((path, report.passes, StrategyDetail::Adaptive2d(report)))
}

/// An operation's leads, `l`, as the 2D strategies and those round walls take
/// them: level arcs, their sweep in radians.
pub(super) fn level_leads(l: LeadSizes) -> LeadArc {
    LeadArc {
        radius: l.radius,
        sweep: l.sweep.to_radians(),
        straight: l.straight,
    }
}

/// A 2D profile or pocket of `areas`.
pub(super) fn planar_paths(
    work: &Work<'_>,
    (areas, narrow_floors): (&[Area], u64),
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (name, r) = (work.name, work.resolved);
    let params = PlanarParams {
        stepdown: work.resolved.passes.stepdown,
        stepover: work.resolved.passes.stepover,
        arc: work.job.tolerance * 0.5,
        radius: work.tool.cutter_radius(),
        kept_on_right: work.kept_on_right(),
        // A profile's leads go onto every ring; a pocket's onto its first
        // finishing pass and off its last.
        leads: match r.own {
            Own::Pocket { leads, .. } => leads,
            _ => r.linking.leads,
        }
        .map(level_leads),
        // Ramped into, a profile goes down each ring in one spiral;
        // a pocket ramps along its rings as the linker enters them.
        spiral: (matches!(r.own, Own::Profile { .. }) && r.linking.entry == Some(Entry::Ramp))
            .then(|| Spiral {
                angle: work.resolved.linking.ramp_angle.to_radians(),
                most: Some(work.resolved.linking.ramp_stepdown),
                above: work.resolved.linking.safe_distance,
            }),
        finishing: work.resolved.passes.finishing.map(|f| WallFinish {
            passes: f.passes,
            stepover: f.stepover,
            repeat: f.repeat,
        }),
        // A profile's walls, not a pocket's: a pocket is cleared.
        walls: matches!(r.own, Own::Profile { .. })
            .then(|| work.walls())
            .flatten(),
    };
    let (path, mut report, detail): (RatedPath, PlanarReport, fn(PlanarReport) -> StrategyDetail) =
        match r.own {
            Own::Profile { side, .. } => {
                let (path, report) = profile(areas, side, &params).map_err(in_op(name))?;
                (path, report, StrategyDetail::Profile)
            }
            _ => {
                let kept = fixtures_at_floors(work, areas)?;
                let (path, report) = pocket(areas, &kept, &params).map_err(in_op(name))?;
                (path, report, StrategyDetail::Pocket)
            }
        };
    if report.no_room_to_lead > 0 {
        warnings.push(format!(
            "{} no room for a lead-in beside {}, so {} entered and left without one.",
            many(report.no_room_to_lead, "ring has", "rings have"),
            if report.no_room_to_lead == 1 {
                "it"
            } else {
                "them"
            },
            if report.no_room_to_lead == 1 {
                "it is"
            } else {
                "they are"
            }
        ));
    }
    if report.too_shallow > 0 {
        warnings.push(too_shallow_said(report.too_shallow));
    }
    report.narrow_floors = narrow_floors;
    warnings.extend(narrow_floors_said(work, narrow_floors));
    Ok((path, report.passes, detail(report)))
}

/// What `n` floors picked for a pocket that the tool is too wide for say;
/// nothing where there are none.
fn narrow_floors_said(work: &Work<'_>, n: u64) -> Option<String> {
    (n > 0).then(|| {
        format!(
            "{} left, as the {} tool is too wide for {}.",
            many(n, "picked floor is", "picked floors are"),
            camcraft_job::say::Lengths(work.job.unit).len(2.0 * work.tool.cutter_radius(), 3),
            if n == 1 { "it" } else { "them" }
        )
    })
}

/// What areas not cut, as their Bottom is not below their Top, say.
fn too_shallow_said(n: impl TryInto<u64>) -> String {
    format!(
        "{} not cut, as the Bottom is not below the Top there.",
        many(n, "area is", "areas are")
    )
}

/// Where the setup's fixtures keep a 2D pocket's tool's centre out of each of
/// its `areas`, at the area's floor: a pocket cuts the same rings at every
/// level, and a fixture, met from above, keeps the tool out of the most at
/// the lowest. None where the setup has none.
fn fixtures_at_floors(work: &Work<'_>, areas: &[Area]) -> Result<Vec<Region>, RunError> {
    let Some(mut reach) = work.fixtures_reach()? else {
        return Ok(Vec::new());
    };
    let floors: Vec<f64> = areas.iter().map(|a| a.bottom).collect();
    let kept = reach.at_levels(&floors).map_err(in_op(work.name))?;
    // Each fixture that takes something of an area is gone round.
    for (k, area) in kept.iter().zip(areas) {
        k.mark(&area.region).map_err(in_op(work.name))?;
    }
    Ok(kept.into_iter().map(|k| k.region().clone()).collect())
}

/// The stock's top faced: its footprint grown by the stock offset and each
/// side's padding ([`faced_area`]), from the top down to the bottom, the
/// model's top unless another is asked for, raised by the stock to leave down;
/// the passes at `angle`, cut the way `direction` says, and their tool centre
/// run on `pass_extension` past the faced area (as resolved: the tool's
/// radius, just clear, where the operation gives none).
///
/// Blocks apart are faced apart: those whose footprints, each grown by as
/// far as the facing reaches past a side, meet seen from above are one
/// group ([`block_groups`]), faced over the box round it from its own top,
/// as one block is; a group is faced whole before the next, the nearest to
/// where the last ended, so no pass runs across the air between them.
pub(super) fn face_paths(
    work: &Work<'_>,
    (angle, direction): (f64, FaceDirection),
    (pass_extension, stock_offset, padding): (f64, f64, Padding),
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (name, r) = (work.name, work.resolved);
    let radius = work.tool.cutter_radius();
    // As far as the tool reaches past a side of a block it faces.
    let past = stock_offset
        + [padding.left, padding.right, padding.front, padding.back]
            .into_iter()
            .fold(0.0, f64::max)
        + pass_extension
        + radius;
    let groups = block_groups(work.blocks, past);
    let params = |bounds: (DVec2, DVec2), heights: &HeightContext| {
        let area = faced_area(bounds, stock_offset, &padding).map_err(in_op(name))?;
        let (top, bottom) = r.heights.levels_3d(heights);
        Ok::<_, RunError>(FaceParams {
            area,
            angle: angle.to_radians(),
            stepover: r.passes.stepover,
            extension: pass_extension,
            radius,
            levels: LevelsAsked {
                top,
                bottom: bottom + r.passes.stock_to_leave.axial,
                stepdown: r.passes.stepdown,
            },
            direction,
            clockwise: r.tool.clockwise,
            held: Held::of(&padding),
        })
    };
    // One group, one block or blocks that meet, is faced as the setup's
    // stock always was.
    let faced: Vec<FaceParams> = if groups.len() <= 1 {
        vec![params(work.bounds, work.heights)?]
    } else {
        groups
            .iter()
            .map(|g| {
                let (lo, hi, top) = group_box(work.blocks, g);
                params(
                    (lo, hi),
                    &HeightContext {
                        stock_top: top,
                        ..*work.heights
                    },
                )
            })
            .collect::<Result<_, _>>()?
    };
    let mut path = RatedPath::new();
    let mut report = PlanarReport::default();
    let mut left: Vec<&FaceParams> = faced.iter().collect();
    let mut shallow = Vec::new();
    while !left.is_empty() {
        // The first group first; then the nearest to where the last ended.
        let next = match path.end() {
            None => 0,
            Some(at) => (0..left.len())
                .min_by(|&a, &b| {
                    let off = |k: usize| {
                        left.get(k)
                            .map_or(f64::INFINITY, |p| apart_from(p.area, at.truncate()))
                    };
                    off(a).total_cmp(&off(b))
                })
                .unwrap_or(0),
        };
        let p = left.remove(next);
        let (own, r) = face(p).map_err(in_op(name))?;
        path.append_path(&own).map_err(in_op(name))?;
        if r.too_shallow > 0 {
            shallow.push(p.levels.top);
        }
        report.areas += r.areas;
        report.too_shallow += r.too_shallow;
        report.rings += r.rings;
        report.levels = report.levels.max(r.levels);
        report.passes += r.passes;
        report.no_room_to_lead += r.no_room_to_lead;
    }
    for top in shallow {
        warnings.push(format!(
            "Nothing is faced, as the Bottom is not below the Top, {}.",
            camcraft_job::say::Lengths(work.job.unit).len(top, 3)
        ));
    }
    Ok((path, report.passes, StrategyDetail::Face(report)))
}

/// How far point `p` is from the box `(lo, hi)` seen from above: nought
/// inside it.
fn apart_from((lo, hi): (DVec2, DVec2), p: DVec2) -> f64 {
    (lo - p).max(p - hi).max(DVec2::ZERO).length()
}

/// `groups` of `blocks` cut one after another onto `path` by `each`, given
/// each group's place among them: the first first, then always the one
/// whose box is nearest where `path` then ends, seen from above, the first
/// of two as near.
pub(super) fn group_by_group(
    blocks: &[(DVec2, DVec2, f64)],
    groups: &[Vec<usize>],
    path: &mut RatedPath,
    mut each: impl FnMut(usize, &mut RatedPath) -> Result<(), RunError>,
) -> Result<(), RunError> {
    let mut left: Vec<usize> = (0..groups.len()).collect();
    while !left.is_empty() {
        let next = match path.end() {
            None => 0,
            Some(at) => {
                let off = |k: usize| {
                    groups.get(k).map_or(f64::INFINITY, |g| {
                        let (lo, hi, _) = group_box(blocks, g);
                        apart_from((lo, hi), at.truncate())
                    })
                };
                (0..left.len())
                    .min_by(|&a, &b| {
                        let d = |i: usize| left.get(i).map_or(f64::INFINITY, |&k| off(k));
                        d(a).total_cmp(&d(b))
                    })
                    .unwrap_or(0)
            }
        };
        let k = left.remove(next);
        each(k, path)?;
    }
    Ok(())
}

/// A 2D operation's areas: its outline, `outline`, which the tool's centre
/// follows its radius and the stock to leave beside, or inside for a pocket,
/// split into its pieces, each with its top and floor
/// ([`HeightsUsed::levels_2d`](camcraft_job::HeightsUsed::levels_2d)); the
/// floor raised by the stock to leave down. As `named`, which resolves to
/// `r`, picks them, `picking`. And how many of the floors picked for a pocket
/// the tool is too wide for ([`fits_floor`]), so that none of the areas is
/// theirs.
pub(in crate::run) fn planar_areas(
    job: &Job,
    (named, r, outline): (Named<'_>, &Resolved, Outline),
    (picking, bodies): (&Picking<'_>, &Bodies<'_>),
    ctx: &HeightContext,
    tool: &EffectiveTool,
) -> Result<(Vec<Area>, u64), RunError> {
    let name = named.name;
    let prepared = picking.prepared();
    let (shape, picked) = picking
        .outline(outline, r.heights.measured_from_selection())
        .map_err(in_op(name))?;
    let leave = r.passes.stock_to_leave;
    let offset = centre_offset(r, tool.cutter_radius());
    let circles = level_circles(prepared, bodies);
    let selected = outline == Outline::Selection;
    // 2D adaptive goes past a picked pocket's open sides.
    let opening = matches!(r.own, Own::Adaptive2d { .. }) && selected;
    // A pocket's floors, each cut to its own height.
    let floors = if selected && matches!(r.own, Own::Pocket { .. } | Own::Adaptive2d { .. }) {
        picking
            .found()
            .and_then(crate::setup::features::Picked::floors)
            .map_err(in_op(name))?
    } else {
        Vec::new()
    };
    let heights = Picks::of(floors.iter().map(|f| f.1));
    let stepped = heights.is_some_and(|h| h.highest - h.lowest > job.tolerance);
    // Of each floor, whether there is stock over it, and whether the tool
    // fits into it.
    let mut reached = vec![(false, false); floors.len()];
    // Blocks apart are cut apart, each group from its own top as it stands:
    // what of the outline lies at each, or without one the box round its
    // blocks.
    let blocks = prepared.blocks_read();
    let room = apart_room(tool, r.margin, job.tolerance);
    let groups = block_groups(&blocks, room);
    let shapes: Vec<(Region, Option<Region>, HeightContext)> = if groups.len() <= 1 {
        // Without one, the stock: the box round it.
        let shape = match shape {
            Some(s) => s,
            None => {
                let b = prepared.stock_bounds();
                Region::rectangle(b.min.truncate(), b.max.truncate())
            }
        };
        vec![(shape, None, *ctx)]
    } else {
        let mut shapes = Vec::new();
        for g in &groups {
            let (lo, hi, stock_top) = group_box(&blocks, g);
            let near = Region::rectangle(lo - DVec2::splat(room), hi + DVec2::splat(room));
            let own = match &shape {
                Some(s) => s.intersection(&near).map_err(in_op(name))?,
                None => Region::rectangle(lo, hi),
            };
            if own.area() > 1e-9 {
                shapes.push((own, Some(near), HeightContext { stock_top, ..*ctx }));
            }
        }
        shapes
    };
    let arc = job.tolerance * 0.5;
    let mut found: Vec<Area> = Vec::new();
    for (shape, near, own) in &shapes {
        let levels = |picks: Option<Picks>| {
            let (top, bottom) = r.heights.levels_2d(own, picks);
            (top, bottom + leave.axial)
        };
        let open = |shape: &Region| {
            let open = if opening {
                opened(shape, prepared, tool.cutter_radius(), job.tolerance)?
            } else {
                shape.clone()
            };
            match near {
                Some(near) => open.intersection(near),
                None => Ok(open),
            }
        };
        let cut = if !stepped {
            let shape = open(shape).map_err(in_op(name))?;
            areas(&shape, &circles, offset, arc, &picked, &levels)
        } else {
            let floors = Floors {
                faces: &floors,
                part: prepared.shadow().map_err(in_op(name))?.area(),
            };
            floor_areas(
                (shape, &open),
                &circles,
                offset,
                arc,
                &picked,
                floors,
                &levels,
            )
        };
        let cut = cut.map_err(in_op(name))?;
        for ((floor, z), (stands, fits)) in floors.iter().zip(&mut reached) {
            let here = match near {
                Some(near) => floor.intersection(near).map_err(in_op(name))?,
                None => floor.clone(),
            };
            if *fits || here.area() <= 1e-9 {
                continue;
            }
            *stands = true;
            let own = levels(Some(Picks {
                lowest: *z,
                highest: *z,
            }));
            *fits =
                fits_floor(&here, own.1, &cut, tool.cutter_radius(), arc).map_err(in_op(name))?;
        }
        let before = found.len();
        found.extend(cut.into_iter().map(|a| Area {
            under: a.under.map(|k| before + k),
            ..a
        }));
    }
    if found.is_empty() {
        return Err(in_op(name)(FeatureError::TooWide {
            diameter: 2.0 * tool.cutter_radius(),
        }));
    }
    let narrow = reached.iter().filter(|(stands, fits)| *stands && !fits);
    Ok((found, narrow.count() as u64))
}

/// `shape`, picked pockets, with their open sides opened: where a pocket's
/// outline runs along the edge of the part seen from above, with nothing of
/// the part beyond it, what lies beyond is taken in, out past the stock's
/// edge far enough for the whole tool to stand clear of it, so the tool can
/// come at the pocket from outside it. Only what joins a pocket is taken in:
/// beyond a wall, however thin, is not.
fn opened(
    shape: &Region,
    prepared: &Prepared,
    radius: f64,
    tolerance: f64,
) -> Result<Region, camcraft_geom::contour::RegionError> {
    let stock = prepared.stock_bounds();
    let model = prepared.model_bounds;
    // As far as the stock reaches past the part, and room past that for the
    // whole tool to stand clear of the stock.
    let margin = [
        model.min.x - stock.min.x,
        model.min.y - stock.min.y,
        stock.max.x - model.max.x,
        stock.max.y - model.max.y,
    ]
    .into_iter()
    .fold(0.0, f64::max);
    let past = 3.0 * radius + tolerance;
    let room = Region::rectangle(
        stock.min.truncate() - DVec2::splat(past),
        stock.max.truncate() + DVec2::splat(past),
    );
    let beyond = shape
        .offset(margin + past, tolerance * 0.5)
        .intersection(&room)?
        .difference(prepared.shadow()?.area())?;
    if beyond.area() <= 1e-9 {
        return Ok(shape.clone());
    }
    let joined = shape.union(&beyond)?;
    let kept: Vec<Region> = joined
        .pieces()
        .into_iter()
        .filter(|piece| {
            piece
                .intersection(shape)
                .is_ok_and(|both| both.area() > 1e-9)
        })
        .collect();
    Region::union_all(&kept)
}

/// What the heights of operation `name`, as it resolves them, `heights`,
/// resolve against: the setup's `ctx`, and how high its picks, `picking`, go
/// when a height is measured from them.
pub(in crate::run) fn heights_of(
    (name, heights): (&str, &HeightsUsed),
    picking: &Picking<'_>,
    ctx: &HeightContext,
) -> Result<HeightContext, RunError> {
    if !heights.measured_from_selection() {
        return Ok(*ctx);
    }
    Ok(HeightContext {
        picked: picking.picks().map_err(in_op(name))?,
        ..*ctx
    })
}

/// Each of `holes` drilled straight down, pecking as the operation's
/// drilling asks ([`StrategySpec::Drill`](camcraft_job::StrategySpec::Drill));
/// a hole the tool is not the size of is drilled, and said. Spotted, each
/// goes down only until the tool's point is the spot's width at its top;
/// otherwise a hole through is drilled past its far face by the tool's point
/// and the break-through asked, where asked, and said where that comes out
/// under the stock.
pub(super) fn drill_paths(
    work: &Work<'_>,
    holes: &[Hole],
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let (job, name, r) = (work.job, work.name, work.resolved);
    let Own::Drill {
        pecks,
        peck_given,
        dwell,
        past_far_face: past,
        spot,
    } = r.own
    else {
        return Err(in_op(name)(StrategyError::Fault(
            "holes drilled for an operation that is not a drilling".into(),
        )));
    };
    let width = r.tool.diameter;
    let params = drill_params(pecks);
    let by_depth = params.by_depth;
    // How deep each is drilled: a spot's depth, or past a hole through.
    let spot_depth = match spot {
        Some(s) => Some(s.depth.ok_or_else(|| {
            in_op(name)(StrategyError::BadParameter {
                name: "spot",
                value: s.across,
            })
        })?),
        None => None,
    };
    let (holes, broken): (Vec<Hole>, Vec<bool>) = holes
        .iter()
        .map(|h| match (spot_depth, past) {
            // A spot is a dent at the top, opening nowhere.
            (Some(depth), _) => (
                Hole {
                    bottom: h.top - depth,
                    through: false,
                    ..*h
                },
                false,
            ),
            (None, Some(past)) if h.through => (
                Hole {
                    bottom: h.bottom - past,
                    ..*h
                },
                true,
            ),
            _ => (*h, false),
        })
        .unzip();
    let path = drill(&holes, &params).map_err(in_op(name))?;
    // A spot drill is not the size of the hole it spots.
    for h in holes.iter().filter(|_| spot.is_none()) {
        if (2.0 * h.radius - width).abs() > job.tolerance.max(0.01) {
            let u = camcraft_job::say::Lengths(job.unit);
            warnings.push(format!(
                "The hole at {} is {} across, but the tool is {}.",
                u.xy(h.at.x, h.at.y),
                u.len(2.0 * h.radius, 3),
                u.len(width, 3)
            ));
        }
    }
    // Broken through out under the stock, into what it stands on.
    let floor = work.heights.stock_bottom;
    let under: Vec<&Hole> = holes
        .iter()
        .zip(&broken)
        .filter(|(h, broke)| **broke && h.bottom < floor - job.tolerance.max(0.01))
        .map(|(h, _)| h)
        .collect();
    if let Some(deepest) = under.iter().map(|h| floor - h.bottom).reduce(f64::max) {
        warnings.push(format!(
            "{} of the holes {} drilled up to {} below the bottom of the stock, into what the \
             stock stands on. Stand the stock on a spoilboard, or on parallels clear of the \
             holes.",
            under.len(),
            if under.len() == 1 { "is" } else { "are" },
            camcraft_job::say::Lengths(job.unit).len(deepest, 2),
        ));
    }
    let report = DrillReport {
        holes,
        undrilled: Vec::new(),
        // As the operation gives it, which a program's peck cycle writes.
        peck: peck_given,
        peck_by_depth: by_depth.is_some(),
        dwell,
        // Told once the feeds are written.
        feed: 0.0,
    };
    let count = report.holes.len() as u64;
    Ok((path, count, StrategyDetail::Drill(report)))
}

/// How a drilling drills each hole, pecking as `pecks` says.
fn drill_params(pecks: Pecks) -> DrillParams {
    let (peck, by_depth) = match pecks {
        Pecks::Off => (None, None),
        Pecks::Each(p) => (Some(p), None),
        Pecks::ByDepth { peck, diameter } => (Some(peck), Some(diameter)),
    };
    DrillParams { peck, by_depth }
}

/// `ordered`, a drilling's holes as its report `detail` gives them, each
/// started from the top of `stock`, as it stands before the operation, over
/// it, where that is above its rim by more than the
/// tolerance: stock left over the rim, as where nothing faced it, is drilled
/// through from its top, its R plane the gap over that and its pecks
/// counted from there, as from the rim where the stock is no higher. The
/// holes the report gives start there too. `None` where every hole starts at
/// its rim.
///
/// The stock is as it stands before the operation: a facing before it
/// has taken its top down, and a drilling before it has made the hole.
pub(super) fn drilled_from_the_stock(
    work: &Work<'_>,
    ordered: &Toolpath,
    stock: &Stock,
    detail: &mut StrategyDetail,
) -> Result<Option<Toolpath>, RunError> {
    let (StrategyDetail::Drill(report), Own::Drill { pecks, .. }) = (detail, work.resolved.own)
    else {
        return Ok(None);
    };
    let tolerance = work.job.tolerance;
    // What the tool meets coming down over the hole: what stands within its
    // radius of the axis.
    let radius = work.tool.cutter_radius();
    let mut raised = false;
    for h in &mut report.holes {
        let over = highest_under(stock.top(), h.at, h.at, radius).top;
        if let Some(z) = over.filter(|&z| z > h.top + tolerance) {
            h.start = z;
            raised = true;
        }
    }
    if !raised {
        return Ok(None);
    }
    let params = drill_params(pecks);
    let feeds = DrillFeeds {
        down: work.resolved.feeds.plunge,
        out: work.resolved.feeds.retract,
    };
    let name = work.name;
    let mut out = Toolpath::new();
    for pass in ordered.pass_list() {
        let hole = pass
            .facts
            .target
            .filter(|_| pass.facts.lay == Some(Lay::Other))
            .and_then(|i| {
                let i = usize::try_from(i).ok()?;
                Some((i, report.holes.get(i)?))
            });
        match hole {
            Some((i, h)) => {
                drill_hole(&mut out, i, h, params.pecks(h), feeds).map_err(in_op(name))?;
            }
            None => out.append_pass(pass)?,
        }
    }
    Ok(Some(out))
}

/// The round edges of every copy of the setup's models that lie level as the
/// part sits, seen from above: each a centre and a radius, the model's own,
/// for a 2D cut to follow exactly.
///
/// Where the model carries its curves, every edge that is exactly a circle or
/// an arc of one, however few points it is drawn in, and none that is exactly
/// something else; where it does not, the circles fitted to the edges' points
/// ([`Edge::circle`](camcraft_geom::topology::Edge::circle)).
pub(super) fn level_circles(prepared: &Prepared, bodies: &Bodies<'_>) -> Vec<(DVec2, f64)> {
    let mut out: Vec<(DVec2, f64)> = Vec::new();
    for piece in &prepared.pieces {
        let Some(seat) = prepared.seat_of(bodies, piece) else {
            continue;
        };
        for edge in seat.body.topology().edges() {
            let Some(c) = edge.circle() else {
                continue;
            };
            if seat.direction_to_setup(c.normal).z.abs() < 1.0 - 1e-6 {
                continue;
            }
            let centre = seat.to_setup(c.center).truncate();
            // The top and bottom of a round wall are the same circle from above.
            let known = out
                .iter()
                .any(|&(p, r)| p.distance(centre) < 1e-6 && (r - c.radius).abs() < 1e-6);
            if !known {
                out.push((centre, c.radius));
            }
        }
    }
    out
}

/// The holes a drilling operation's picked rims make, in the setup's frame, in the
/// order they are drilled.
pub(in crate::run) fn drill_holes(
    job: &Job,
    (named, r): (Named<'_>, &Resolved),
    prepared: &Prepared,
    bodies: &Bodies<'_>,
    ctx: &HeightContext,
) -> Result<Vec<Hole>, RunError> {
    let name = named.name;
    let chains =
        picked_chains(named.selection, prepared, bodies, job.tolerance).map_err(in_op(name))?;
    // The body a chain was found on, where its copy stands.
    let on = |c: &Chain| prepared.seat(bodies, &c.model, c.copy);
    // A rim's circle: the exact one where the model carries its curves.
    let circle = |c: &Chain| {
        let seat = on(c)?;
        let circle = seat.body.topology().edge(c.edge)?.circle()?;
        Some((seat.to_setup(circle.center), circle.radius))
    };
    // A Bottom height set goes for every hole. Left as it starts, each hole goes
    // to its own bottom: a blind hole to its floor, not through the part to
    // the operation's default.
    let (_, op_bottom) = r.heights.levels_3d(ctx);
    let set = r.heights.bottom.is_given();
    // A hole drilled to the Bottom height set is not taken to open there.
    let bottom = |c: &Chain| {
        if set {
            return (op_bottom, false);
        }
        on(c)
            .and_then(|seat| {
                hole_bottom(
                    c.edge,
                    seat.body,
                    |p| seat.to_setup(p).z,
                    crate::setup::features::tolerance(job.tolerance, seat.body),
                )
            })
            .unwrap_or((op_bottom, false))
    };
    let found = holes(&chains, circle, bottom, job.tolerance.max(0.01)).map_err(in_op(name))?;
    Ok(nearest_first(found, |h| h.at))
}

/// Where the round wall below the rim `edge` of `body` ends, as `height` measures
/// it in the setup: the hole's own bottom. From the rim, down each face of the
/// wall to its next rim below (the same circle, further down its axis), until
/// what follows is something else: the hole's floor, its drill point, or the
/// far side of the part. So a drill's tip goes no deeper than the wall it was
/// picked by.
///
/// A face of the wall is a cylinder with the rim's axis and radius where the
/// model carries its exact surfaces, so a wall written as two half cylinders
/// is one, and a cone, a drill point or a countersink, is not; and any curved
/// face where it does not (an STL file, a mesh from another kernel). The rims
/// are the exact circles where the model carries its curves
/// ([`Edge::circle`](camcraft_geom::topology::Edge::circle)).
///
/// With the bottom, whether the hole opens there: whether a face the wall
/// ends at is flat and looks down, out of the part, so that below it is no
/// part but what the hole comes out into; or is curved and widens out below
/// round the hole's axis, a chamfer or a countersink on the far face, so that
/// a drill is out of the wall there. A floor looks up and a drill point
/// closes: a blind hole's do not open.
///
/// `None` where the rim is not round, or no wall runs down from it: the top
/// rim of a boss, say.
pub(in crate::run) fn hole_bottom(
    edge: u32,
    body: &camcraft_geom::topology::Body,
    height: impl Fn(DVec3) -> f64,
    tol: f64,
) -> Option<(f64, bool)> {
    use camcraft_geom::topology::{Circle, Face, FaceKind, FaceSurface};
    let t = body.topology();
    let rim = t.edge(edge)?.circle()?;
    // The rim's circle, further along its axis.
    let of_the_wall = |c: &Circle| {
        (c.radius - rim.radius).abs() <= tol
            && c.normal.cross(rim.normal).length() <= 1e-6
            && (c.center - rim.center).cross(rim.normal).length() <= tol
    };
    // A face the wall can run down.
    let wall_face = |face: &Face| match face.surface {
        Some(FaceSurface::Cylinder {
            origin,
            axis,
            radius,
            ..
        }) => {
            (radius - rim.radius).abs() <= tol
                && axis.cross(rim.normal).length() <= 1e-6
                && (origin - rim.center).cross(rim.normal).length() <= tol
        }
        Some(_) => false,
        None => matches!(face.kind, FaceKind::Curved),
    };
    let (mut at, mut z) = (edge, height(rim.center));
    let mut walls: Vec<u32> = Vec::new();
    let mut bottom = None;
    // A wall is never more faces than the model has.
    for _ in 0..t.faces().len() {
        let below = t.edge(at)?.faces.iter().find_map(|&f| {
            if walls.contains(&f) {
                return None;
            }
            let face = t.face(f)?;
            if !wall_face(face) {
                return None;
            }
            face.edges.iter().find_map(|&e| match t.edge(e)?.circle() {
                Some(c) if e != at && of_the_wall(&c) && height(c.center) < z - tol => {
                    Some((f, e, height(c.center)))
                }
                _ => None,
            })
        });
        let Some((wall, next, lower)) = below else {
            break;
        };
        walls.push(wall);
        (at, z) = (next, lower);
        bottom = Some(lower);
    }
    let bottom = bottom?;
    // The faces at the last rim that are not the wall: a plane there is level,
    // holding the rim's level circle, and opens the hole where it looks down;
    // a curved face opens it where it widens out below, round the same axis,
    // as a chamfer, a countersink or a round underneath does. A drill point
    // or a ball's end closes to a point, and widens nowhere.
    let widens = |face: &Face| {
        face.edges.iter().any(|&e| {
            e != at
                && t.edge(e).and_then(|edge| edge.circle()).is_some_and(|c| {
                    c.normal.cross(rim.normal).length() <= 1e-6
                        && (c.center - rim.center).cross(rim.normal).length() <= tol
                        && c.radius > rim.radius + tol
                        && height(c.center) < bottom - tol
                })
        })
    };
    let opens = t.edge(at).is_some_and(|e| {
        e.faces.iter().any(|&f| {
            !walls.contains(&f)
                && t.face(f).is_some_and(|face| match face.kind {
                    FaceKind::Plane { normal, .. } => {
                        let c = rim.center;
                        height(c + normal) < height(c) - 1e-9
                    }
                    FaceKind::Curved => widens(face),
                })
        })
    });
    Some((bottom, opens))
}
