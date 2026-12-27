//! The chip each tooth takes along a path, at the speed the machine reaches
//! there, against the window its bit wants.

use camcraft_job::chip_window::{State, Window};
use camcraft_job::{Material, MaterialKind, ToolMaterial};
use glam::DVec3;

use super::engagement::{Engagement, chip_known, deeper_than};
use crate::path::motion::Planned;
use crate::path::toolpath::{Move, Toolpath};

/// A figure for each place a chip can stand against its bit's window: a
/// time or a length.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ByState {
    /// With the chip below the window.
    pub below: f64,
    /// With it inside.
    pub inside: f64,
    /// With it above.
    pub above: f64,
}

impl ByState {
    /// The figure for `state`.
    pub fn of(&self, state: State) -> f64 {
        match state {
            State::Below => self.below,
            State::Inside => self.inside,
            State::Above => self.above,
        }
    }

    /// Add `v` to the figure for `state`.
    fn add(&mut self, state: State, v: f64) {
        let figure = match state {
            State::Below => &mut self.below,
            State::Inside => &mut self.inside,
            State::Above => &mut self.above,
        };
        *figure += v;
    }

    /// All three together.
    pub fn total(&self) -> f64 {
        self.below + self.inside + self.above
    }

    /// The share of the whole that is `state`'s: nothing where the whole is
    /// nothing.
    pub fn share(&self, state: State) -> f64 {
        let all = self.total();
        if all > 0.0 { self.of(state) / all } else { 0.0 }
    }
}

/// What one move's chips come to.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveChip {
    /// The largest chip along it, in millimetres: nothing where it met no
    /// material.
    pub largest: f64,
    /// How far above the tip the material it met reached, at most, in
    /// millimetres.
    pub depth: f64,
    /// The side's arc of engagement, at most, in radians, where the side met
    /// material.
    pub arc: Option<f64>,
    /// How far above the tip the material reached where it stood across the
    /// whole width: nothing where the cut was never full width.
    pub full_width_depth: f64,
    /// How long it is in material, in seconds.
    pub seconds: f64,
    /// How far it goes in material, in millimetres.
    pub length: f64,
    /// How long it is in material with its chip below, inside and above the
    /// window, in seconds.
    pub by_state: ByState,
}

impl MoveChip {
    /// Whether it met material anywhere along it.
    pub fn engaged(&self) -> bool {
        self.seconds > 0.0
    }

    /// Whether the cut was ever full width.
    pub fn full_width(&self) -> bool {
        self.full_width_depth > 0.0
    }

    /// Where most of its time in material falls against the window: `None`
    /// where it met none.
    pub fn state(&self) -> Option<State> {
        if !self.engaged() {
            return None;
        }
        STATES
            .into_iter()
            .map(|s| (s, self.by_state.of(s)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(s, _)| s)
    }
}

/// The three states, thinnest first.
pub const STATES: [State; 3] = [State::Below, State::Inside, State::Above];

/// A place on a path: a move, by its place in the path, a point along it,
/// and what was found there, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// The move.
    pub at: usize,
    /// Where along it.
    pub point: DVec3,
    /// What was found: a chip's thickness, or a depth.
    pub value: f64,
}

/// What the chips cannot be worked out without.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unknown {
    /// The tool does not say how many flutes it has.
    Flutes,
    /// The operation has no spindle speed.
    Spindle,
    /// No chart of the chips a bit wants was found for the kind of material
    /// the stock is made of.
    Window(MaterialKind),
}

/// What an operation's chips come to, move by move and in all.
#[derive(Debug, Clone, PartialEq)]
pub struct Chips {
    /// The window its bit wants.
    pub window: Window,
    /// Whether the window's kind of material is taken to be hardwood, the
    /// stock not saying what it is made of.
    pub assumed: bool,
    /// Whether the window's grade is taken to be mild, the stock being a
    /// steel that does not say its grade.
    pub grade_assumed: bool,
    /// Whether the window's tool is taken to be carbide, the stock being a
    /// metal and the tool not saying what it is made of.
    pub tool_assumed: bool,
    /// Whether the speeds are the machine's, as its motion says; else the
    /// feeds asked.
    pub machine: bool,
    moves: Vec<MoveChip>,
    /// How long it is in material with its chip below, inside and above the
    /// window, in seconds.
    pub seconds: ByState,
    /// How far it goes in material so, in millimetres.
    pub length: ByState,
    /// Its largest chip, and where.
    pub largest: Option<Place>,
    /// The move that is longest in material with a chip below the window,
    /// at its thinnest chip.
    pub thinnest: Option<Place>,
    /// How long it is in material with its chip in each step of
    /// [`THICKNESS_STEP`], thinnest first, in seconds.
    by_thickness: Vec<f64>,
}

/// How thick a chip each of [`Chips::by_thickness`]'s figures spans, in
/// millimetres: a thousandth.
pub const THICKNESS_STEP: f64 = 0.001;

/// The thickest chip [`Chips::by_thickness`] tells apart, in its steps: one
/// thicker counts in its last.
const THICKNESS_STEPS: usize = 2000;

/// How fast the teeth go: teeth a minute, a speed in mm/min over which is a
/// chip load, and the path as a machine makes it, where it was planned on
/// one.
#[derive(Clone, Copy)]
struct Teeth<'a> {
    per_minute: f64,
    planned: Option<&'a Planned>,
}

impl Chips {
    /// The chips along `path`, which met what `met` says, its spindle at
    /// `rpm`, at the speeds a machine reaches along it as `planned`
    /// ([`plan`](crate::path::motion::plan)), or where none is given at the
    /// feeds asked, against the window for its bit in `material`, or in
    /// hardwood where the stock does not say, the bit made of `tool` where
    /// the job says. A chip is `fz · (f · n)` at its largest over the
    /// elements that cut, `fz = v / (rpm · flutes)` at the speed `v` there.
    pub fn of(
        path: &Toolpath,
        met: &Engagement,
        rpm: u32,
        planned: Option<&Planned>,
        (material, tool): (Option<Material>, Option<ToolMaterial>),
    ) -> Result<Self, Unknown> {
        let flutes = met.flutes.filter(|&f| f > 0).ok_or(Unknown::Flutes)?;
        if rpm == 0 {
            return Err(Unknown::Spindle);
        }
        let teeth = Teeth {
            per_minute: f64::from(rpm) * f64::from(flutes),
            planned,
        };
        let kind = material.map_or(MaterialKind::Hardwood, |m| m.kind);
        let grade = material.and_then(|m| m.grade);
        let window =
            Window::for_bit(kind, grade, tool, met.diameter).ok_or(Unknown::Window(kind))?;
        let mut out = Chips {
            window,
            assumed: material.is_none(),
            grade_assumed: grade.is_none() && window.grade.is_some(),
            tool_assumed: tool.is_none() && window.tool.is_some(),
            machine: planned.is_some(),
            moves: Vec::with_capacity(path.len()),
            seconds: ByState::default(),
            length: ByState::default(),
            largest: None,
            thinnest: None,
            by_thickness: Vec::new(),
        };
        // The most time a move has spent below the window.
        let mut rubbing = 0.0;
        for (i, (from, m)) in path.steps().enumerate() {
            // The first move is where the path starts.
            let Some(from) = from else {
                out.moves.push(MoveChip::default());
                continue;
            };
            let (chip, thinnest) = out.add_move(i, from, m, met, teeth);
            let below = chip.by_state.below;
            if let Some((h, t)) = thinnest.filter(|_| below > rubbing) {
                rubbing = below;
                out.thinnest = Some(Place {
                    at: i,
                    point: m.point_at(from, t),
                    value: h,
                });
            }
            out.moves.push(chip);
        }
        Ok(out)
    }

    /// Move `i` of the path, `m` from `from`, which met what `met` says: its
    /// chips, added to the operation's, and its thinnest chip and how far
    /// along it, by distance, where it cut any.
    fn add_move(
        &mut self,
        i: usize,
        from: DVec3,
        m: &Move,
        met: &Engagement,
        teeth: Teeth<'_>,
    ) -> (MoveChip, Option<(f64, f64)>) {
        let e = met.met(i);
        let mut chip = MoveChip {
            depth: f64::from(e.depth),
            arc: (e.arc > 0.0).then(|| f64::from(e.arc)),
            full_width_depth: f64::from(e.full_width_depth),
            ..MoveChip::default()
        };
        let n = f64::from(e.samples().max(1));
        let share = m.length(from) / n;
        let mut thinnest: Option<(f64, f64)> = None;
        for (j, lead) in (0u32..).zip(met.leads(i)) {
            let Some(lead) = lead else {
                continue;
            };
            let t = (f64::from(j) + 0.5) / n;
            let Some(v) = speed_at(teeth.planned, i, m, t) else {
                continue;
            };
            let fz = v / teeth.per_minute;
            let h = fz * lead;
            let seconds = share / v * 60.0;
            let state = self.window.state(h, chip.depth, chip_known(fz));
            chip.by_state.add(state, seconds);
            self.seconds.add(state, seconds);
            self.length.add(state, share);
            chip.seconds += seconds;
            chip.length += share;
            chip.largest = chip.largest.max(h);
            // A chip's step: positive and below the last step, so whole.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let step = ((h / THICKNESS_STEP).floor().max(0.0) as usize).min(THICKNESS_STEPS - 1);
            if self.by_thickness.len() <= step {
                self.by_thickness.resize(step + 1, 0.0);
            }
            if let Some(t) = self.by_thickness.get_mut(step) {
                *t += seconds;
            }
            if self.largest.is_none_or(|p| h > p.value) {
                self.largest = Some(Place {
                    at: i,
                    point: m.point_at(from, t),
                    value: h,
                });
            }
            if thinnest.is_none_or(|(c, _)| h < c) {
                thinnest = Some((h, t));
            }
        }
        (chip, thinnest)
    }

    /// Each move's chips, as the path has its moves.
    pub fn moves(&self) -> &[MoveChip] {
        &self.moves
    }

    /// How long it is in material with its chip in each step of
    /// [`THICKNESS_STEP`], thinnest first, in seconds: as far as its
    /// thickest chip.
    pub fn by_thickness(&self) -> &[f64] {
        &self.by_thickness
    }

    /// How long it is in material, in seconds.
    pub fn in_material(&self) -> f64 {
        self.seconds.total()
    }

    /// The share of its time in material, and of its length, with its chip
    /// in `state`: nothing where it is never in material.
    pub fn share(&self, state: State) -> (f64, f64) {
        (self.seconds.share(state), self.length.share(state))
    }
}

/// How fast the tool goes on move `i` of a path, `m`, a share `t` of the
/// way along it, in mm/min: as a machine makes it, `planned`, where it was
/// planned on one, else at the feed asked. None where it does not go.
pub(super) fn speed_at(planned: Option<&Planned>, i: usize, m: &Move, t: f64) -> Option<f64> {
    match planned {
        Some(p) => p.speed_at(i, t),
        None => m.feed,
    }
    .filter(|v| v.is_finite() && *v > 0.0)
}

/// The largest share of the chip load a tooth of a flat cutter's side takes
/// where the side is in material over `arc` radians from its flank, as a pass
/// beside what it cut takes it: `sin φ` up to a quarter turn, all of it past.
/// The `f · n` the reading finds at its largest on such a cut, and, of a cut
/// `ae` wide, `2 √(ae/D · (1 − ae/D))` under half the diameter `D`: chip
/// thinning.
pub fn side_lead(arc: f64) -> f64 {
    arc.clamp(0.0, std::f64::consts::FRAC_PI_2).sin()
}

/// A path's full-width cuts deeper than a limit.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Slots {
    /// How many moves.
    pub moves: usize,
    /// How far they go, in millimetres.
    pub length: f64,
    /// The deepest, at its middle, its depth the value.
    pub deepest: Option<Place>,
}

/// The moves of `path` that cut full width, as `met` says, deeper than
/// `limit` millimetres above the tip.
pub fn slots(path: &Toolpath, met: &Engagement, limit: f64) -> Slots {
    let mut out = Slots::default();
    for (i, (from, m)) in path.steps().enumerate() {
        let Some(from) = from else {
            continue;
        };
        let depth = f64::from(met.met(i).full_width_depth);
        if !deeper_than(depth, limit) {
            continue;
        }
        out.moves += 1;
        out.length += m.length(from);
        if out.deepest.is_none_or(|p| depth > p.value) {
            out.deepest = Some(Place {
                at: i,
                point: m.point_at(from, 0.5),
                value: depth,
            });
        }
    }
    out
}
