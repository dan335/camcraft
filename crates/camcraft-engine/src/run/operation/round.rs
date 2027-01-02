//! The paths of the strategies that cut round walls, Bore, Circular and
//! Thread, and the walls they cut, found from the picked faces.

use camcraft_geom::topology::{Face, FaceSurface, Facing};
use camcraft_job::BoreDown;
use camcraft_job::ThreadHand;
use camcraft_strategy::round::{
    Down, ExactWall, Levels, RoundParams, Wall, bore, circular, rounds, swept,
};
use camcraft_strategy::thread::{ThreadParams, thread};

use super::clearing::level_leads;
use super::curves::copies_of;
use super::*;
use crate::setup::Seat;
use crate::setup::features::{self, find_face};

/// What a bore or a circular asks of each wall: how many passes out to it,
/// whether the last is cut twice, and whether its leads go to the centre.
#[derive(Debug, Clone, Copy)]
pub(super) struct RoundAsked {
    pub(super) stepovers: u32,
    pub(super) repeat: bool,
    pub(super) lead_to_center: bool,
}

impl RoundAsked {
    /// What a bore or a circular, its own settings `own`, asks; `None` for
    /// any other.
    pub(super) fn of(own: &Own) -> Option<Self> {
        match *own {
            Own::Bore {
                stepovers,
                repeat,
                lead_to_center,
                ..
            }
            | Own::Circular {
                stepovers,
                repeat,
                lead_to_center,
                ..
            } => Some(Self {
                stepovers,
                repeat,
                lead_to_center,
            }),
            _ => None,
        }
    }
}

/// How `work`'s passes round each wall are laid out.
fn round_params(work: &Work<'_>, asked: RoundAsked) -> RoundParams {
    RoundParams {
        radius: work.tool.cutter_radius(),
        leave: work.resolved.passes.stock_to_leave.radial,
        stepovers: asked.stepovers,
        stepover: work.resolved.passes.stepover,
        // A bore has one finishing pass, at the cutting feed: its stepover is
        // all it is given.
        finishing: work.resolved.passes.finishing.map(|f| WallFinish {
            passes: 1,
            stepover: f.stepover,
            repeat: false,
        }),
        repeat: asked.repeat,
        kept_on_right: work.kept_on_right(),
        leads: work.resolved.linking.leads.map(level_leads),
        to_centre: asked.lead_to_center,
    }
}

/// What a bore or a circular did, said where it is worth a person's
/// attention.
fn tell(report: &RoundReport, u: camcraft_job::say::Lengths, warnings: &mut Vec<String>) {
    if report.cores > 0 {
        warnings.push(format!(
            "{} left with a core standing in the middle, up to {} across. More stepovers, or \
             wider ones, would cut it.",
            many(report.cores, "hole is", "holes are"),
            u.len(report.widest_core, 3)
        ));
    }
    tell_dropped(report.dropped, warnings);
    if report.no_room_to_lead > 0 {
        warnings.push(format!(
            "{} no room for a lead-in inside the hole, so {} entered and left without one.",
            many(report.no_room_to_lead, "pass has", "passes have"),
            if report.no_room_to_lead == 1 {
                "it is"
            } else {
                "they are"
            }
        ));
    }
}

/// The `dropped` passes past a hole's middle a bore, a circular or a thread
/// left out, said where there are any.
fn tell_dropped(dropped: u64, warnings: &mut Vec<String>) {
    if dropped > 0 {
        warnings.push(format!(
            "{} left out, as {} would go past the middle of the hole. Fewer stepovers, or \
             narrower ones, would keep them.",
            many(dropped, "pass is", "passes are"),
            if dropped == 1 { "it" } else { "they" }
        ));
    }
}

/// Each of `walls` bored down a helix, at `ramp_angle` degrees where given,
/// or else `pitch`.
pub(super) fn bore_paths(
    work: &Work<'_>,
    down: BoreDown,
    asked: RoundAsked,
    walls: &[Round],
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let name = work.name;
    let down = match down {
        BoreDown::Angle(a) => Down::Angle(a.to_radians()),
        BoreDown::Pitch(pitch) => Down::Pitch(pitch),
    };
    let (path, report) = bore(walls, down, &round_params(work, asked)).map_err(in_op(name))?;
    tell(&report, camcraft_job::say::Lengths(work.job.unit), warnings);
    Ok((path, report.passes, StrategyDetail::Bore(report)))
}

/// Each of `walls` cut level by level, a stepdown apart, evenly when `even`.
pub(super) fn circular_paths(
    work: &Work<'_>,
    asked: RoundAsked,
    even: bool,
    walls: &[Round],
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let name = work.name;
    let levels = Levels {
        stepdown: work.resolved.passes.stepdown,
        even,
    };
    let (path, report) =
        circular(walls, levels, &round_params(work, asked)).map_err(in_op(name))?;
    tell(&report, camcraft_job::say::Lengths(work.job.unit), warnings);
    Ok((path, report.passes, StrategyDetail::Circular(report)))
}

/// `walls`, those a bore or a circular cuts, each from the top of `stock`, as
/// it stands before the operation, where its passes go down through stock
/// standing above its top by more than the tolerance: left there, as where
/// nothing faced it, it is cut as the wall is, down the helix or level by
/// level, and not gone straight down through to the wall's top. `None` where
/// every wall is cut from its own top, and for any other strategy: a thread's
/// mill goes down a hole that is open already.
pub(super) fn from_the_stocks_top(
    work: &Work<'_>,
    walls: &[Round],
    stock: &Stock,
) -> Result<Option<Vec<Round>>, RunError> {
    let Some(asked) = RoundAsked::of(&work.resolved.own) else {
        return Ok(None);
    };
    let params = round_params(work, asked);
    let tolerance = work.job.tolerance;
    let mut raised = false;
    let mut out = walls.to_vec();
    for wall in &mut out {
        let (near, far) = swept(wall, &params).map_err(in_op(work.name))?;
        // A tolerance in from the edges, as an arc's chords stray that far
        // inside it and leave a sliver that is nothing to cut.
        let (near, far) = (near + tolerance, far - tolerance);
        let mut over = wall.top + tolerance;
        cells_under(stock.top(), wall.at, wall.at, far, |height, d| {
            if let Some(h) = height.filter(|_| d >= near) {
                over = over.max(h);
            }
        });
        if over > wall.top + tolerance {
            wall.top = over;
            raised = true;
        }
    }
    Ok(raised.then_some(out))
}

/// What a thread asks of each hole, beyond its operation's passes.
#[derive(Debug, Clone, Copy)]
pub(super) struct ThreadAsked {
    pub(super) pitch: f64,
    pub(super) offset: f64,
    pub(super) hand: ThreadHand,
    pub(super) stepovers: u32,
    pub(super) helical: bool,
    pub(super) lead_to_center: bool,
}

/// Each of `walls` threaded with `work`'s thread mill. Where a lead goes below
/// a hole's floor, as in a blind hole whose thread runs to its
/// bottom, the run says where and how far; the part check then fails there,
/// unchanged.
pub(super) fn thread_paths(
    work: &Work<'_>,
    asked: ThreadAsked,
    walls: &[Round],
    warnings: &mut Vec<String>,
) -> Result<Paths, RunError> {
    let name = work.name;
    let p = ThreadParams {
        radius: work.tool.cutter_radius(),
        pitch: asked.pitch,
        offset: asked.offset,
        right_hand: asked.hand == ThreadHand::Right,
        kept_on_right: work.kept_on_right(),
        stepovers: asked.stepovers,
        stepover: work.resolved.passes.stepover,
        leads: work.resolved.linking.leads.map(level_leads),
        helical: asked.helical,
        to_centre: asked.lead_to_center,
    };
    let (path, mut report) = thread(walls, &p).map_err(in_op(name))?;
    // The floor under each hole's middle, where it has one, against the
    // lowest its leads go.
    let tolerance = work.job.tolerance;
    let seat = work.seat()?;
    for cut in &report.cuts {
        let Some(floor) = seat.drop_at(cut.at.x, cut.at.y) else {
            continue;
        };
        let deep = floor - cut.lowest;
        if deep > tolerance && report.below_floor.is_none_or(|(_, d)| deep > d) {
            report.below_floor = Some(([cut.at.x, cut.at.y], deep));
        }
    }
    if let Some(([x, y], deep)) = report.below_floor {
        let u = camcraft_job::say::Lengths(work.job.unit);
        warnings.push(format!(
            "The thread's lead goes {} below the floor of the hole at {}, as it can where a \
             thread runs to the bottom of a blind hole. Set the Bottom that much higher, or \
             make the leads level.",
            u.len(deep, 3),
            u.xy(x, y)
        ));
    }
    tell_dropped(report.dropped, warnings);
    if let Some(ground) = work.spec.pitch
        && (ground - asked.pitch).abs() > 1.0e-6
    {
        let u = camcraft_job::say::Lengths(work.job.unit);
        warnings.push(format!(
            "The thread's pitch, {}, is not the {} the thread mill's tooth is ground for, so \
             the thread will not have the right shape.",
            u.len(asked.pitch, 3),
            u.len(ground, 3)
        ));
    }
    Ok((path, report.passes, StrategyDetail::Thread(report)))
}

/// The round walls a bore's, a circular's or a thread's picked faces make, in
/// the setup's frame, in the order they are cut: each from its own top to its
/// own bottom, or the Top and Bottom where they are set, its bottom raised by
/// the stock to leave down.
///
/// A face is the wall its model exactly says it is where the model carries its
/// surfaces: a cylinder by its axis and radius, a boss or a hole by which way
/// it faces, and a cone a tapered wall, refused by its angle. Where the model
/// does not (an STL file, a mesh from another kernel, a model stretched by its
/// placement), it is read from its round edges and its triangles.
pub(in crate::run) fn round_walls(
    job: &Job,
    (named, used): (Named<'_>, &Resolved),
    prepared: &Prepared,
    bodies: &Bodies<'_>,
    ctx: &HeightContext,
) -> Result<Vec<Round>, RunError> {
    let name = named.name;
    let mut walls: Vec<Wall> = Vec::new();
    // A face is on every copy or none, so each is seen once for them all.
    let mut seen: Vec<(&str, u32)> = Vec::new();
    let mut tol = job.tolerance.max(0.01);
    for pick in &named.selection.faces {
        let (body, seats) = copies_of(name, prepared, bodies, &pick.model)?;
        let near = features::tolerance(job.tolerance, body);
        tol = tol.max(near);
        let found = find_face(body, pick, near).map_err(in_op(name))?;
        if seen.contains(&(pick.model.as_str(), found.index)) {
            continue;
        }
        seen.push((&pick.model, found.index));
        // Each copy's wall, where the copy stands, from its own body.
        for seat in &seats {
            let t = seat.body.topology();
            let Some(face) = t.face(found.index) else {
                continue;
            };
            let circles = face
                .edges
                .iter()
                .filter_map(|&e| {
                    let c = t.edge(e)?.circle()?;
                    Some((
                        seat.to_setup(c.center),
                        c.radius,
                        seat.direction_to_setup(c.normal).z.abs() >= 1.0 - 1.0e-6,
                    ))
                })
                .collect();
            let triangles = face
                .triangles
                .iter()
                .filter_map(|&i| seat.body.mesh().triangle(i as usize))
                .map(|tri| tri.map(|p| seat.to_setup(p)))
                .collect();
            let exact = face.surface.map(|_| exact_wall(face, seat));
            walls.push(Wall {
                model: pick.model.clone(),
                face: found.index,
                circles,
                triangles,
                exact,
            });
        }
    }
    let mut found = rounds(&walls, tol).map_err(in_op(name))?;
    // A Top or Bottom set goes for every wall; left out, each its own, from
    // the face picked.
    let (top, bottom) = used.heights.levels_3d(ctx);
    let axial = used.passes.stock_to_leave.axial;
    for r in &mut found {
        if used.heights.top.is_given() {
            r.top = top;
        }
        if used.heights.bottom.is_given() {
            r.bottom = bottom;
        }
        r.bottom += axial;
    }
    Ok(nearest_first(found, |r| r.at))
}

/// What `face`, whose model carries its surface, exactly is as a round wall,
/// on the copy `seat`, in the setup's frame.
fn exact_wall(face: &Face, seat: &Seat<'_>) -> ExactWall {
    let upright = |axis| seat.direction_to_setup(axis).z.abs() >= 1.0 - 1.0e-6;
    match face.surface {
        Some(FaceSurface::Cylinder {
            origin,
            axis,
            radius,
            facing,
        }) if upright(axis) => ExactWall::Cylinder {
            at: seat.to_setup(origin).truncate(),
            radius,
            boss: facing == Facing::Away,
        },
        Some(FaceSurface::Cylinder { .. }) => ExactWall::Leaning,
        Some(FaceSurface::Cone { half_angle, .. }) => ExactWall::Cone { angle: half_angle },
        _ => ExactWall::NotRound,
    }
}
