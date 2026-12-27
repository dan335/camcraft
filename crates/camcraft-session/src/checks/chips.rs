//! The chip each tooth takes in each operation, at the speed its machine
//! reaches where the job says how it moves, and at the feeds asked where it
//! does not ([decision 0054]), against the window for what the stock is made
//! of, and the walls it cuts against the stock's grain where it gives one
//! ([decision 0061]): a line of the run's report for each operation, and
//! what the checks note of it.
//!
//! These are risk flags, not predictions: a chip under the window is where
//! an edge is likely to rub, one over it where it is likely to tear out, and
//! neither says that it will.
//!
//! [decision 0054]: ../../../../docs/decisions/0054-the-chip-a-tooth-takes.md
//! [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md

use std::sync::Arc;

use camcraft_core::job::chip_window::{State, slot_depth};
use camcraft_core::job::tool_shape::Cutter;
use camcraft_core::job::{
    Job, Material, MaterialKind, Motion, Setup, SpindleDirection, ToolMaterial,
};
use camcraft_core::load::power::{Beam, Law, Power};
use camcraft_core::load::{
    AGAINST, Chips, GrainReading, Grains, Slots, SurfaceTravel, TearOut, Unknown, slots,
};
use camcraft_core::path::grain::Eased;
use camcraft_core::path::grain::ways::Ways;
use camcraft_core::path::motion::{Planned, plan};
use camcraft_core::run::{OperationResult, StrategyDetail};
use camcraft_core::setup::{Placed, grains};
use camcraft_geom::mesh::Aabb;
use camcraft_sim::stock::PackedStock;
use rayon::prelude::*;

use crate::checks::timing::minutes;
use crate::checks::{Finding, Level};
use camcraft_core::say::{self, Lengths, made_of, xyz};

/// What a setup's chips are read against: what its stocks are made of, the
/// way their grain runs in the setup, where it is level there, and which way
/// each operation's spindle turns ([decision 0061]).
///
/// [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md
#[derive(Debug, Clone, Default)]
pub struct Stock {
    /// What its stocks are made of, where they say: a setup's stocks are one
    /// material.
    pub material: Option<Material>,
    /// Which way the grain runs in the setup's level: nothing where the
    /// stock gives no grain, or the setup looks at a side of the stock, where
    /// the grain stands upright; block by block where its places lay it
    /// different ways.
    pub grain: Grains,
    /// Which way each operation's spindle turns, in order.
    pub spindles: Vec<SpindleDirection>,
    /// What each operation's tool is made of, where it says, in order.
    pub tools: Vec<Option<ToolMaterial>>,
    /// Each operation's tool as a beam its cut bends, in order: nothing
    /// where it names no tool the job has.
    pub beams: Vec<Option<Beam>>,
    /// Each operation's cutter, its shape, in order: nothing where it names
    /// no tool the job has, or one that cannot be built.
    pub cutters: Vec<Option<Cutter>>,
    /// Whether each operation finishes what it cuts, in order, rather than
    /// clearing material another cuts again, as the grain's reading has it:
    /// the way it is asked to cut is read at the surface it makes
    /// ([`surface_of`]); a clearing's, where the chip is the point, from
    /// where what it takes lies.
    pub finishes: Vec<bool>,
}

impl Stock {
    /// Setup `s` of `job`, its layouts turned into its machine's axes at
    /// `places`, whose blocks are `blocks`, as its run laid them
    /// ([`SetupResult::places`](camcraft_core::run::SetupResult::places)).
    pub fn of(job: &Job, s: &Setup, places: &[Placed], blocks: &[Aabb]) -> Self {
        let material = job.first_stock(s).and_then(|stock| stock.material);
        // The grain lies in the stock's XY: level in a setup that looks at
        // its top or its bottom, turned as each place turns its layout. A
        // metal has none.
        let along = material
            .filter(|m| !m.kind.is_metal())
            .and_then(|m| m.grain)
            .map(|g| g.direction());
        let grain = grains(places, blocks, along);
        let tools: Vec<_> = s.operations.iter().map(|op| job.tool_for(op)).collect();
        Self {
            material,
            grain,
            spindles: tools
                .iter()
                .map(|t| t.map_or_else(Default::default, |t| t.spindle))
                .collect(),
            tools: tools.iter().map(|t| t.and_then(|t| t.material)).collect(),
            beams: tools.iter().map(|t| t.map(Beam::of)).collect(),
            cutters: tools
                .iter()
                .map(|t| t.and_then(|t| t.build().ok()))
                .collect(),
            finishes: s
                .operations
                .iter()
                .map(|op| !op.strategy.uses().clears)
                .collect(),
        }
    }

    /// The kind of material, where the stock says.
    pub fn kind(&self) -> Option<MaterialKind> {
        self.material.map(|m| m.kind)
    }
}

/// How long `op` stands still in all, in seconds, where no move holds it: a
/// drilling's pause at the bottom of each hole it drills, as its program
/// pauses there, in a cycle or after the move that reaches it.
pub fn paused(op: &OperationResult) -> f64 {
    match &op.detail {
        StrategyDetail::Drill(r) => r.dwell.filter(|&s| s > 0.0).map_or(0.0, |s| {
            #[allow(clippy::cast_precision_loss)]
            let holes = camcraft_core::path::drilling::hole_bottoms(&op.path).len() as f64;
            s * holes
        }),
        _ => 0.0,
    }
}

/// What is worked out of an operation once it is made, once in a run, for
/// its lines in the run's report and for the checks alike: its path as its
/// machine makes it, where the job says how the machine moves; its chips, at
/// the speeds that gives, against the window for its bit in the stock's
/// material, where the run read what its tool met; in a metal, the power and
/// torque it asks and how far it bends its tool; and its walls cut against
/// the grain, where the stock gives a grain.
#[derive(Debug, Clone, Default)]
pub struct Worked {
    /// Its path as the machine makes it: nothing where the job does not say
    /// how the machine moves, or the operation has no paths.
    pub planned: Option<Planned>,
    /// Its chips, or what they cannot be worked out without: nothing where
    /// the run did not read what its tool met.
    pub chips: Option<Result<Chips, Unknown>>,
    /// What it asks of the spindle and its tool, or what that cannot be
    /// worked out without: nothing where the run did not read what its tool
    /// met, or the stock is not a metal (decision 0083).
    pub power: Option<Result<Power, Unknown>>,
    /// Its walls against the grain: nothing where the run did not read what
    /// its tool met, or the stock gives no grain level in the setup.
    pub tear_out: Option<TearOut>,
    /// How its travel meets the surfaces it makes, where it finishes one
    /// ([`surface_of`]): what the way it is asked to cut is held to.
    pub surface: Option<SurfaceTravel>,
    /// What it cut, where the stock says: hardwood where it does not.
    pub material: Option<Material>,
}

impl Worked {
    /// `op`, operation `i` of its setup, cut from `stock`, on a machine
    /// that moves as `motion` says where there is one: its path as the
    /// machine makes it and its chips, not its walls, which need the
    /// material it leaves ([`Worked::all`]).
    pub fn of(op: &OperationResult, i: usize, motion: Option<&Motion>, stock: &Stock) -> Self {
        let planned = motion
            .filter(|_| op.made.has_paths())
            .map(|m| plan(&op.path, m).paused(paused(op)));
        let tool = stock.tools.get(i).copied().flatten();
        let met = op.engagement.as_deref();
        let chips = met.map(|met| {
            Chips::of(
                &op.path,
                met,
                op.rpm,
                planned.as_ref(),
                (stock.material, tool),
            )
        });
        let cutting = Law::of(stock.material).zip(stock.beams.get(i).copied().flatten());
        let power = met
            .zip(cutting)
            .map(|(met, cutting)| Power::of(&op.path, met, op.rpm, planned.as_ref(), cutting));
        Self {
            planned,
            chips,
            power,
            tear_out: None,
            surface: None,
            material: stock.material,
        }
    }

    /// Each of `operations`, in order, side by side, cut from `stock`; and,
    /// held to the material each leaves, `keyframes[i + 1]` for operation
    /// `i` ([`SetupResult::keyframes`]), unpacked one at a time, as a sheet's
    /// is large: their walls against the grain, where the stock gives a
    /// grain level in the setup, and how a finish's travel meets the
    /// surfaces it makes.
    ///
    /// [`SetupResult::keyframes`]: camcraft_core::run::SetupResult::keyframes
    pub fn all(
        operations: &[OperationResult],
        keyframes: &[Arc<PackedStock>],
        motion: Option<&Motion>,
        stock: &Stock,
    ) -> Vec<Self> {
        let mut out: Vec<Self> = operations
            .par_iter()
            .enumerate()
            .map(|(i, op)| Self::of(op, i, motion, stock))
            .collect();
        let grain = &stock.grain;
        for (i, (worked, op)) in out.iter_mut().zip(operations).enumerate() {
            let finishes = stock.finishes.get(i).copied().unwrap_or(false);
            if grain.is_none() && !finishes {
                continue;
            }
            let Some(met) = op.engagement.as_deref() else {
                continue;
            };
            let Some(left) = keyframes.get(i + 1).and_then(|k| k.unpack().ok()) else {
                continue;
            };
            let spindle = stock.spindles.get(i).copied().unwrap_or_default();
            if !grain.is_none() {
                worked.tear_out = Some(TearOut::of(&op.path, met, grain, spindle, &left));
            }
            if finishes && op.made.has_paths() {
                worked.surface = stock
                    .cutters
                    .get(i)
                    .copied()
                    .flatten()
                    .map(|tool| SurfaceTravel::of(&op.path, met, spindle, &left, &tool));
            }
        }
        out
    }
}

/// How `op`, operation `i` of its setup, cut from `stock`, meets the
/// surfaces it makes along its path ([`SurfaceTravel`]), read from
/// `keyframes[i + 1]`, the material it leaves: what the way a finish is
/// asked to cut is held to. Nothing where it does not finish a surface, the
/// run did not read what its tool met, or its tool is not one the job has.
pub fn surface_of(
    op: &OperationResult,
    i: usize,
    stock: &Stock,
    keyframes: &[Arc<PackedStock>],
) -> Option<SurfaceTravel> {
    if !stock.finishes.get(i).copied().unwrap_or(false) || !op.made.has_paths() {
        return None;
    }
    let met = op.engagement.as_deref()?;
    let tool = stock.cutters.get(i).copied().flatten()?;
    let after = keyframes.get(i + 1)?.unpack().ok()?;
    let spindle = stock.spindles.get(i).copied().unwrap_or_default();
    Some(SurfaceTravel::of(&op.path, met, spindle, &after, &tool))
}

/// How `op`, operation `i` of its setup, cut from `stock`, meets the stock's
/// grain along its path ([`GrainReading`], [decision 0097]), the surfaces it
/// makes read from `keyframes[i + 1]`, the material it leaves
/// ([`SetupResult::keyframes`]): nothing where the stock gives no grain
/// level in the setup, the run did not read what its tool met, or its tool
/// is not one the job has.
///
/// [decision 0097]: ../../../../docs/decisions/0097-cut-by-the-grain.md
/// [`SetupResult::keyframes`]: camcraft_core::run::SetupResult::keyframes
pub fn grain_of(
    op: &OperationResult,
    i: usize,
    stock: &Stock,
    keyframes: &[Arc<PackedStock>],
) -> Option<GrainReading> {
    if stock.grain.is_none() || !op.made.has_paths() {
        return None;
    }
    let met = op.engagement.as_deref()?;
    let tool = stock.cutters.get(i).copied().flatten()?;
    let after = keyframes.get(i + 1)?.unpack().ok()?;
    let spindle = stock.spindles.get(i).copied().unwrap_or_default();
    Some(GrainReading::of(
        &op.path,
        met,
        &stock.grain,
        spindle,
        &after,
        &tool,
    ))
}

/// An operation that spends more than this share of its time in material
/// with a chip under its bit's window is noted (CC238). A judgement: a
/// quarter of the time is more than the corners and reversals of a pass
/// that otherwise cuts as its bit wants account for, and few enough that
/// the note means something when it is raised.
pub const RUBBING: f64 = 0.25;

/// At what speeds the chips are worked out, on `machine` where there is
/// one, as a report says it.
fn speeds(chips: &Chips, machine: Option<&str>) -> String {
    say::speeds(chips.machine, machine)
}

/// The material whose window `chips` were held to, as a report says it, a
/// steel by its grade, saying where it or its grade was taken.
fn material(chips: &Chips) -> String {
    made_of(chips.window.material(), chips.assumed, chips.grade_assumed)
}

/// The tool whose window `chips` were held to, as a report says it: in
/// wood, a board or a plastic its bit; in a metal the tool, by what it is
/// made of, saying where that was assumed; its diameter in `u`.
fn bit(chips: &Chips, u: Lengths) -> String {
    let w = chips.window;
    let across = u.len(w.diameter, 2);
    match w.tool {
        None => format!("{across} bit"),
        Some(t) if chips.tool_assumed => format!(
            "{across} {} tool, taken as the tool does not say what it is made of,",
            t.name()
        ),
        Some(t) => format!("{across} {} tool", t.name()),
    }
}

/// What cuts, as a report says it: a bit in wood, a board or a plastic, a
/// tool in a metal.
fn cutter(metal: bool) -> &'static str {
    if metal { "tool" } else { "bit" }
}

/// The run's line for `op`'s chips, `chips` ([`Worked::chips`]), where it
/// was cut, on `machine` where the job says how it moves.
pub(crate) fn line(
    op: &OperationResult,
    chips: Option<&Result<Chips, Unknown>>,
    machine: Option<&str>,
) -> Option<String> {
    let chips = match chips? {
        Ok(c) => c,
        Err(Unknown::Flutes) => {
            return Some(format!(
                "{}: no chips worked out: its tool does not say how many flutes it has",
                op.name
            ));
        }
        Err(Unknown::Spindle) => {
            return Some(format!(
                "{}: no chips worked out: it has no spindle speed",
                op.name
            ));
        }
        Err(Unknown::Window(kind)) => {
            return Some(format!(
                "{}: no chips measured: no chart of the chips a bit wants in {} was found",
                op.name,
                kind.name()
            ));
        }
    };
    // Moves past what the reading holds, where there were any.
    let unread = match op.engagement.as_deref().map_or(0, |met| met.unread()) {
        0 => String::new(),
        n => format!(
            "; {n} move(s) not read, past the {} samples an operation's reading holds",
            u32::MAX
        ),
    };
    if chips.in_material() <= 0.0 {
        return Some(format!("{}: chips: its tool met no stock{unread}", op.name));
    }
    let pct = |v: f64| format!("{:.0}%", 100.0 * v);
    let (time, length) = (chips.seconds, chips.length);
    let w = chips.window;
    Some(format!(
        "{}: chips {}: cutting {}, of that time {} below, {} inside and {} above the \
         {:.3} to {:.3} mm window for a {} in {}, of that length {}, {} and {}{}{unread}",
        op.name,
        speeds(chips, machine),
        minutes(chips.in_material()),
        pct(time.share(State::Below)),
        pct(time.share(State::Inside)),
        pct(time.share(State::Above)),
        w.least,
        w.most,
        bit(chips, Lengths::MM),
        material(chips),
        pct(length.share(State::Below)),
        pct(length.share(State::Inside)),
        pct(length.share(State::Above)),
        chips.largest.map_or(String::new(), |p| format!(
            "; largest {:.3} mm at {}",
            p.value,
            xyz(p.point)
        ))
    ))
}

/// What the checks note of `op`'s chips and walls, `worked` out of it, on
/// `machine` where the job says how it moves: time spent rubbing, where its
/// strategy clears material (`clears`, [`Uses::clears`]) and so is held to a
/// chart for cutting into the stock (CC238); and, for every operation,
/// full-width cuts deeper than chips clear from (CC239), and walls cut
/// conventional against the grain, where the stock gives one (CC240).
///
/// [`Uses::clears`]: camcraft_core::job::Uses::clears
pub(crate) fn findings(
    op: &OperationResult,
    worked: &Worked,
    machine: Option<&str>,
    clears: bool,
    u: Lengths,
) -> Vec<Finding> {
    let mut out = Vec::new();
    let Some(met) = op.engagement.as_deref() else {
        return out;
    };
    if let Some(Ok(chips)) = worked.chips.as_ref().filter(|_| clears) {
        out.extend(rubbing(chips, machine, u));
    }
    if let Some(tear) = &worked.tear_out {
        out.extend(tear_out(
            tear,
            met.diameter,
            (op.grain_eased.as_ref(), op.grain_ways.as_ref()),
            u,
        ));
    }
    let kind = worked.material.map_or(MaterialKind::Hardwood, |m| m.kind);
    let limit = slot_depth(kind) * met.diameter;
    out.extend(slotted(kind, limit, &slots(&op.path, met, limit), u));
    out
}

/// CC239, where `found` are full-width cuts in `kind` of material deeper
/// than `limit` millimetres.
fn slotted(kind: MaterialKind, limit: f64, found: &Slots, u: Lengths) -> Option<Finding> {
    let deepest = found.deepest?;
    let (how_deep, detail) = if kind.is_metal() {
        let share = if slot_depth(kind) < 1.0 { "half " } else { "" };
        (
            format!("{share}the tool's diameter"),
            format!(
                "That is the deepest that machine makers' charts slot {} at the chip sizes they \
                 give. Take shallower passes.",
                kind.name()
            ),
        )
    } else {
        (
            "half the bit's diameter".to_string(),
            "The usual limit is half the bit's diameter for a downcut bit and the whole diameter \
             for an upcut bit. The job does not say which kind the bit is, so the stricter limit \
             is used. Take shallower passes."
                .to_string(),
        )
    };
    Some(Finding {
        level: Level::Note,
        code: "CC239",
        message: format!(
            "{} deeper than {}, {how_deep}, where the chips have no way out but up: {} in all. \
             The deepest is {}, at {}.",
            camcraft_core::say::many(found.moves, "full-width cut goes", "full-width cuts go"),
            u.len(limit, 2),
            u.len(found.length, 0),
            u.len(deepest.value, 2),
            u.xyz(deepest.point)
        ),
        detail,
        at_move: Some(deepest.at),
    })
}

/// CC238, where more than [`RUBBING`] of the time in material cuts a chip
/// under the window.
fn rubbing(chips: &Chips, machine: Option<&str>, u: Lengths) -> Option<Finding> {
    let all = chips.in_material();
    let below = chips.seconds.below;
    if all <= 0.0 || below <= RUBBING * all {
        return None;
    }
    let worst = chips.thinnest?;
    Some(Finding {
        level: Level::Note,
        code: "CC238",
        message: format!(
            "{:.0}% of the cutting time makes a chip thinner than the {} its {} wants in {}, \
             {}, where an edge is likely to rub rather than cut. The longest such move is at {}, \
             with a {} chip.",
            100.0 * below / all,
            u.len(chips.window.least, 3),
            bit(chips, u),
            material(chips),
            speeds(chips, machine),
            u.xyz(worst.point),
            u.len(worst.value, 3)
        ),
        detail: format!(
            "{} of {} of cutting. It happens in corners, at reversals and in plunges, where \
             the feed slows and the spindle does not, and where the feed is low for the {}'s \
             chip load. A faster feed or a slower spindle makes a thicker chip.",
            minutes(below),
            minutes(all),
            cutter(chips.window.tool.is_some())
        ),
        at_move: Some(worst.at),
    })
}

/// CC255, where operation `spec` of setup `setup` asks to *Use grain
/// direction*, its strategy has it, and `op`, as run, eased nothing for it:
/// the stock gives no grain, is a metal, or its grain stands upright in the
/// setup, which looks at a side of it. Nothing was eased, turned or ordered.
pub(crate) fn grain_unused(
    job: &Job,
    setup: &Setup,
    spec: &camcraft_core::job::Operation,
    op: &OperationResult,
) -> Option<Finding> {
    if !(spec.passes.use_grain && spec.strategy.uses().grain) || op.grain_eased.is_some() {
        return None;
    }
    let why = if job.metal_of(setup).is_some() {
        "the stock is a metal, which has no grain"
    } else if job.grain_of(setup).is_none() {
        "the stock does not say which way its grain runs"
    } else {
        "the setup looks at a side of the stock, where its grain stands upright"
    };
    Some(Finding {
        level: Level::Warn,
        code: "CC255",
        message: format!("Use grain direction is on, but {why}, so it changed nothing."),
        detail: "Give the stock's material a grain along X or Y of its layout, or turn the \
                 switch off."
            .into(),
        at_move: None,
    })
}

/// CC240, where a stretch of walls cut conventional against the grain is at
/// least as long as the bit, `diameter`, is wide: shorter, it is a corner
/// turning through the grain. What *Use grain direction* did, `(eased,
/// ways)`, is said: its feeds eased, and, on a finish that cuts both ways,
/// why what is still conventional was not turned to climb (decision 0107).
fn tear_out(
    tear: &TearOut,
    diameter: f64,
    (eased, ways): (Option<&Eased>, Option<&Ways>),
    u: Lengths,
) -> Option<Finding> {
    let longest = tear.longest.filter(|s| s.length >= diameter)?;
    // Turned, what is still conventional could not be: said why.
    let turned = ways.map_or(String::new(), |w| {
        format!(
            " Use grain direction turned what it could of this finish to climb milling. The \
             {} still cut conventional against the grain could not be turned: cut backwards it \
             would be conventional too, or it is a ramp, a lead or a pass down a wall, which are \
             never turned.",
            u.len(w.left, 0)
        )
    });
    // Eased, it is cut slower, not cured: said so, and how slow.
    let eased = eased.filter(|e| e.eased > 0.0).map_or(String::new(), |e| {
        format!(
            " Use grain direction slowed the feed for {} cut against the grain, to {} at the \
             slowest.",
            u.len(e.eased, 0),
            u.feed(e.slowest.map_or(0.0, |s| s.0), 0)
        )
    });
    let climbing = if tear.climbing > 0.0 {
        format!(
            " A further {} of wall against the grain is cut by climb milling, and is not \
             counted.",
            u.len(tear.climbing, 0)
        )
    } else {
        String::new()
    };
    Some(Finding {
        level: Level::Note,
        code: "CC240",
        message: format!(
            "{:.0}% of the cutting length, {}, cuts a wall by conventional milling {:.0}° to \
             {:.0}° against the grain, where the edge lifts the fibres and tear-out is likely. \
             The longest stretch, {}, runs from {} to {}.",
            100.0 * tear.share(),
            u.len(tear.conventional, 0),
            AGAINST.0,
            AGAINST.1,
            u.len(longest.length, 0),
            u.xyz(longest.from),
            u.xyz(longest.to)
        ),
        detail: format!(
            "This is a warning sign, not a prediction: the grain is taken to run as the stock \
             says, and a real board's grain wanders. Climb milling would press the fibres in \
             instead of lifting them.{climbing}{turned}{eased}"
        ),
        at_move: Some(longest.at),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use camcraft_core::load::Place;
    use camcraft_core::setup::frame::Frame;
    use glam::{DVec2, DVec3};

    use super::*;
    use crate::test_support::small_op;

    /// The run's line for `op`, on machine 'router' moving as `motion` says
    /// where there is one.
    fn line_of(op: &OperationResult, motion: Option<&Motion>) -> Option<String> {
        line_in(op, motion, &Stock::default())
    }

    /// The run's line for `op` cut from `stock`, on machine 'router' moving
    /// as `motion` says where there is one.
    fn line_in(op: &OperationResult, motion: Option<&Motion>, stock: &Stock) -> Option<String> {
        let worked = Worked::of(op, 0, motion, stock);
        line(op, worked.chips.as_ref(), motion.map(|_| "router"))
    }

    /// What the checks note of `op`'s chips at the feeds asked.
    fn findings_of(op: &OperationResult, clears: bool) -> Vec<Finding> {
        let worked = Worked::of(op, 0, None, &Stock::default());
        findings(op, &worked, None, clears, Lengths::MM)
    }

    /// A tool that does not say its flutes gets no chips, and the line says
    /// why; one that does gets the shares and the largest, at the feeds
    /// asked or at the speeds its machine reaches.
    #[test]
    fn the_report_says_the_chips() {
        let unsaid = line_of(&small_op(None, 18000), None).unwrap();
        assert_eq!(
            unsaid,
            "finish: no chips worked out: its tool does not say how many flutes it has"
        );
        let op = small_op(Some(2), 18000);
        let said = line_of(&op, None).unwrap();
        assert!(
            said.starts_with("finish: chips at the feeds asked: cutting ")
                && said.contains(
                    "of that time 100% below, 0% inside and 0% above the 0.124 to 0.174 mm"
                )
                && said.contains(
                    "window for a 6.00 mm bit in hardwood, taken as the stock does not say \
                     what it is made of, of that length"
                )
                && said.contains("; largest "),
            "{said}"
        );
        // A stock that says is held to its own kind's window, and says so.
        let softwood = Stock {
            material: Some(Material::of(MaterialKind::Softwood)),
            ..Stock::default()
        };
        let soft = line_in(&op, None, &softwood).unwrap();
        assert!(
            soft.contains("the 0.177 to 0.227 mm window for a 6.00 mm bit in softwood, of that"),
            "{soft}"
        );
        let plastic = Stock {
            material: Some(Material::of(MaterialKind::SoftPlastic)),
            ..Stock::default()
        };
        assert_eq!(
            line_in(&op, None, &plastic).unwrap(),
            "finish: no chips measured: no chart of the chips a bit wants in soft plastic was found"
        );
        let motion = Motion {
            top_speed: [15000.0, 15000.0, 7500.0],
            acceleration: [500.0; 3],
            junction_deviation: 0.01,
        };
        let on = line_of(&op, Some(&motion)).unwrap();
        assert!(
            on.starts_with("finish: chips at the speeds reached on machine 'router': "),
            "{on}"
        );
        let mut none = op.clone();
        none.rpm = 0;
        assert!(
            line_of(&none, None)
                .unwrap()
                .ends_with("it has no spindle speed")
        );
    }

    /// A steel stock's chips are held to steel's window for the tool, and
    /// the line says which steel and which tool, and what it assumed of
    /// either; a metal has no grain to read.
    #[test]
    fn a_steel_stocks_chips_are_held_to_steels_window() {
        use camcraft_core::job::chip_window::Window;
        use camcraft_core::job::{Grade, Grain, GrainAxis};
        let op = small_op(Some(2), 18000);
        let steel = Stock {
            material: Some(Material::of(MaterialKind::Steel)),
            ..Stock::default()
        };
        let line = line_in(&op, None, &steel).unwrap();
        assert!(
            line.contains(
                "the 0.015 to 0.048 mm window for a 6.00 mm carbide tool, taken as the tool \
                 does not say what it is made of, in mild steel, taken as the stock does not \
                 say its grade, of that length"
            ),
            "{line}"
        );
        let worked = Worked::of(&op, 0, None, &steel);
        let chips = worked.chips.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(
            chips.window,
            Window::for_bit(MaterialKind::Steel, None, None, 6.0).unwrap()
        );
        // The same pass held to hardwood's window is all under it; to
        // steel's, whose least is far thinner, less of it.
        let wood = Worked::of(&op, 0, None, &Stock::default());
        let wood = wood.chips.as_ref().unwrap().as_ref().unwrap();
        assert!(chips.seconds.share(State::Below) < wood.seconds.share(State::Below));
        // Its grade and its tool said, the line says them.
        let tool_steel = Stock {
            material: Some(Material {
                grade: Some(Grade::ToolAnnealed),
                ..Material::of(MaterialKind::Steel)
            }),
            tools: vec![Some(ToolMaterial::Hss)],
            ..Stock::default()
        };
        let line = line_in(&op, None, &tool_steel).unwrap();
        assert!(
            line.contains("mm window for a 6.00 mm HSS tool in annealed tool steel, of that"),
            "{line}"
        );
        // A grain is not read for a metal, even where a job were to give one.
        let mut job = crate::test_support::small_job();
        let stock = &mut job.layouts[0].stocks[0];
        stock.material = Some(Material {
            grain: Some(Grain::Along(GrainAxis::X)),
            ..Material::of(MaterialKind::Aluminium)
        });
        assert_eq!(
            Stock::of(&job, &job.setups[0], &one_place(Frame::default()), &[]).grain,
            Grains::One(None)
        );
    }

    /// CC239 says a metal's slot depth as a tool's, from the machine
    /// builder's sheets, and a wood's as before, by a downcut bit's rule.
    #[test]
    fn a_metals_slots_are_held_to_its_depth() {
        let found = Slots {
            moves: 3,
            length: 22.0,
            deepest: Some(Place {
                at: 7,
                point: DVec3::new(1.0, 2.0, -3.0),
                value: 9.0,
            }),
        };
        let steel = slotted(MaterialKind::Steel, 6.0, &found, Lengths::MM).unwrap();
        assert_eq!(
            steel.message,
            "3 full-width cuts go deeper than 6.00 mm, the tool's diameter, where the chips \
             have no way out but up: 22 mm in all. The deepest is 9.00 mm, at X1.000 Y2.000 \
             Z-3.000."
        );
        assert_eq!(
            steel.detail,
            "That is the deepest that machine makers' charts slot steel at the chip sizes they \
             give. Take shallower passes."
        );
        let aluminium = slotted(MaterialKind::Aluminium, 3.0, &found, Lengths::MM).unwrap();
        assert!(
            aluminium
                .message
                .contains("3.00 mm, half the tool's diameter,")
        );
        let wood = slotted(MaterialKind::Hardwood, 3.0, &found, Lengths::MM).unwrap();
        assert!(
            wood.message.contains("3.00 mm, half the bit's diameter,")
                && wood.detail.contains("downcut"),
            "{wood:?}"
        );
        assert!(slotted(MaterialKind::Steel, 6.0, &Slots::default(), Lengths::MM).is_none());
    }

    /// 1200 mm/min at 18 000 rev/min on two flutes is 0.033 mm a tooth, under
    /// a 6 mm bit's 0.13: the pass rubs, and, taken as one that clears
    /// material, is noted at the move longest so; taken as the finish it is,
    /// it is not. At 500 rev/min it is 1.2 mm, and nothing rubs.
    #[test]
    fn thin_chips_are_noted() {
        let found = findings_of(&small_op(Some(2), 18000), true);
        let codes: Vec<_> = found.iter().map(|f| f.code).collect();
        assert_eq!(codes, ["CC238"]);
        assert!(
            found[0]
                .message
                .contains("where an edge is likely to rub rather than cut")
                && found[0].at_move.is_some(),
            "{:?}",
            found[0]
        );
        assert!(findings_of(&small_op(Some(2), 500), true).is_empty());
        assert!(findings_of(&small_op(None, 18000), true).is_empty());
        // A finish takes a thin chip by design: the same pass, finishing, is
        // not noted.
        assert!(findings_of(&small_op(Some(2), 18000), false).is_empty());
    }

    /// A stretch of wall cut conventional against the grain as long as the
    /// bit is wide is noted, where it runs and how much is cut climbing said;
    /// a shorter one, a corner turning through the grain, is not.
    #[test]
    fn walls_against_the_grain_are_noted() {
        use camcraft_core::load::Stretch;
        let stretch = |length| Stretch {
            at: 7,
            from: DVec3::new(1.0, 2.0, -3.0),
            to: DVec3::new(11.0, 2.0, -3.0),
            length,
        };
        let tear = TearOut {
            in_material: 100.0,
            conventional: 30.0,
            climbing: 12.0,
            longest: Some(stretch(10.0)),
        };
        let found = tear_out(&tear, 6.0, (None, None), Lengths::MM).unwrap();
        assert_eq!(found.code, "CC240");
        assert_eq!(found.at_move, Some(7));
        assert_eq!(
            found.message,
            "30% of the cutting length, 30 mm, cuts a wall by conventional milling 20° to 80° \
             against the grain, where the edge lifts the fibres and tear-out is likely. The \
             longest stretch, 10 mm, runs from X1.000 Y2.000 Z-3.000 to X11.000 Y2.000 \
             Z-3.000."
        );
        assert!(
            found
                .detail
                .starts_with("This is a warning sign, not a prediction")
                && found.detail.ends_with(
                    "A further 12 mm of wall against the grain is cut by climb milling, and is \
                     not counted."
                ),
            "{}",
            found.detail
        );
        let corner = TearOut {
            longest: Some(stretch(5.0)),
            ..tear
        };
        assert!(tear_out(&corner, 6.0, (None, None), Lengths::MM).is_none());
        assert!(tear_out(&TearOut::default(), 6.0, (None, None), Lengths::MM).is_none());
    }

    /// CC240 eased says so: cut slower, not cured, and how slow.
    #[test]
    fn eased_walls_are_still_noted_and_say_so() {
        use camcraft_core::load::Stretch;
        let stretch = Stretch {
            at: 3,
            from: DVec3::ZERO,
            to: DVec3::X * 10.0,
            length: 10.0,
        };
        let tear = TearOut {
            in_material: 100.0,
            conventional: 40.0,
            climbing: 0.0,
            longest: Some(stretch),
        };
        let eased = Eased {
            against: 40.0,
            eased: 38.0,
            slowest: Some((1000.0, DVec3::ZERO)),
            ..Eased::default()
        };
        let found = tear_out(&tear, 6.0, (Some(&eased), None), Lengths::MM).unwrap();
        assert_eq!(found.code, "CC240");
        assert!(
            found.detail.ends_with(
                "Use grain direction slowed the feed for 38 mm cut against the grain, to 1000 \
                 mm/min at the slowest."
            ),
            "{}",
            found.detail
        );
    }

    /// Use grain direction on, and nothing eased for want of a grain: CC255,
    /// a warning saying why; nothing where the run eased, the switch is off,
    /// or the strategy has none.
    #[test]
    fn use_grain_without_a_grain_warns() {
        use camcraft_core::job::{Grain, GrainAxis};
        let mut job = crate::test_support::small_job();
        let op = crate::test_support::small_op(Some(2), 18000);
        job.setups[0].operations[0].passes.use_grain = true;
        let said = |job: &Job, op: &OperationResult| {
            grain_unused(job, &job.setups[0], &job.setups[0].operations[0], op)
        };
        let found = said(&job, &op).unwrap();
        assert_eq!((found.code, found.level), ("CC255", Level::Warn));
        assert!(
            found
                .message
                .contains("does not say which way its grain runs"),
            "{}",
            found.message
        );
        job.layouts[0].stocks[0].material = Some(Material::of(MaterialKind::Aluminium));
        assert!(said(&job, &op).unwrap().message.contains("is a metal"));
        job.layouts[0].stocks[0].material = Some(Material {
            grain: Some(Grain::Along(GrainAxis::X)),
            ..Material::of(MaterialKind::Hardwood)
        });
        let mut eased = op.clone();
        eased.grain_eased = Some(Eased::default());
        assert!(said(&job, &eased).is_none());
        job.setups[0].operations[0].passes.use_grain = false;
        assert!(said(&job, &op).is_none());
    }

    /// A grain along the stock's X runs along the setup's X where the setup
    /// looks down on the stock as drawn, along its Y where it is turned a
    /// quarter about Z, and is not read where it looks at a side.
    #[test]
    fn the_grain_is_turned_with_the_setup() {
        use camcraft_core::job::orientation::{Axis, Orientation};
        use camcraft_core::job::{Grain, GrainAxis};
        let mut job = crate::test_support::small_job();
        let stock = &mut job.layouts[0].stocks[0];
        stock.material = Some(Material {
            grain: Some(Grain::Along(GrainAxis::X)),
            ..Material::of(MaterialKind::Hardwood)
        });
        let grain = |orientation| {
            let frame = Frame {
                orientation,
                ..Frame::default()
            };
            Stock::of(&job, &job.setups[0], &one_place(frame), &[])
                .grain
                .at(DVec2::ZERO)
        };
        let along = grain(Orientation::default()).unwrap();
        assert!((along - DVec2::X).length() < 1e-12);
        let turned = grain(Orientation {
            z: Axis::PosZ,
            x: Axis::PosY,
        })
        .unwrap();
        assert!(turned.x.abs() < 1e-12 && (turned.y.abs() - 1.0).abs() < 1e-12);
        assert!(
            grain(Orientation {
                z: Axis::PosY,
                x: Axis::PosX,
            })
            .is_none()
        );
        assert_eq!(
            Stock::of(&job, &job.setups[0], &one_place(Frame::default()), &[])
                .spindles
                .len(),
            1
        );
        // Two places, the second turned a quarter: each block reads the
        // grain its own place lays.
        let turned = Frame {
            orientation: Orientation {
                z: Axis::PosZ,
                x: Axis::PosY,
            },
            ..Frame::default()
        };
        let mut places = one_place(Frame::default());
        places.extend(one_place(turned));
        places[0].blocks = 0..1;
        places[1].blocks = 1..2;
        let blocks = [
            Aabb {
                min: DVec3::ZERO,
                max: DVec3::new(10.0, 10.0, 5.0),
            },
            Aabb {
                min: DVec3::new(20.0, 0.0, 0.0),
                max: DVec3::new(30.0, 10.0, 5.0),
            },
        ];
        let laid = Stock::of(&job, &job.setups[0], &places, &blocks).grain;
        assert!((laid.at(DVec2::new(5.0, 5.0)).unwrap() - DVec2::X).length() < 1e-12);
        let there = laid.at(DVec2::new(25.0, 5.0)).unwrap();
        assert!(there.x.abs() < 1e-12 && (there.y.abs() - 1.0).abs() < 1e-12);
    }

    /// One place, its layout's way up as `frame` says.
    fn one_place(frame: Frame) -> Vec<Placed> {
        vec![Placed {
            layout: "block".into(),
            parts: Vec::new(),
            frame,
            position: DVec3::ZERO,
            blocks: 0..0,
        }]
    }

    /// The strategies that clear material, roughing and facing, are held to
    /// the chart; the finishes, and what cuts round a wall or along a line,
    /// are not.
    #[test]
    fn only_what_clears_material_is_held_to_the_chart() {
        use camcraft_core::job::StrategySpec;
        let clearing = [
            "adaptive",
            "adaptive-2d",
            "pocket-clearing",
            "pocket",
            "face",
        ];
        let not = [
            "parallel",
            "scallop",
            "3d-spiral",
            "contour",
            "flat",
            "profile",
            "trace",
        ];
        for (names, clears) in [(&clearing[..], true), (&not[..], false)] {
            for name in names {
                let uses = StrategySpec::named(name).unwrap().uses();
                assert_eq!(uses.clears, clears, "{name}");
            }
        }
    }
}
