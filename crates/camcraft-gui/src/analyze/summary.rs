//! The figures at the head of the tab: what the operations read come to in
//! all, added up over them.

use camcraft_job::chip_window::Window;
use camcraft_toolpath::load::power::Law;
use camcraft_toolpath::load::sense::{Deep, KINDS, Sense};
use camcraft_toolpath::load::{ByState, GrainFigures, Unknown};
use camcraft_toolpath::path::grain::Eased;
use camcraft_toolpath::path::grain::ways::Ways;
use camcraft_toolpath::path::toolpath::{MoveKind, MoveRole};
use camcraft_toolpath::path::walls::WallCount;

use super::series::Axis;
use camcraft_view::scene::{Contact, Scene, Segment};

/// How the tool goes down into the material, by kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Entries {
    /// Down a helix.
    pub helix: usize,
    /// Down a ramp.
    pub ramp: usize,
    /// Straight down.
    pub straight: usize,
}

/// The chips of the operations read, added up: each against its own bit's
/// window.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChipTotals {
    /// How long they are in material with the chip below, inside and above
    /// the window, in seconds.
    pub seconds: ByState,
    /// The largest, in millimetres, and the operation it is in.
    pub largest: Option<(f64, usize)>,
    /// How long they are in material with the chip in each thousandth of a
    /// millimetre, thinnest first, in seconds.
    pub by_thickness: Vec<f64>,
    /// The windows of their bits, each once, with the first operation of
    /// each.
    pub windows: Vec<(Window, usize)>,
    /// Whether the speeds are the machine's, as its motion says.
    pub machine: bool,
    /// The operations they are of, in order.
    pub ops: Vec<usize>,
}

/// What the operations read ask of the spindle and their tools in a metal,
/// added up: each on its own spindle speed and tool.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PowerTotals {
    /// The most power asked, in kW, its torque, in N·m, its share of the
    /// spindle's torque where the machine says its power, and its operation.
    pub most: Option<(f64, f64, Option<f64>, usize)>,
    /// The power half its time asks or less, in kW, where one operation is
    /// read: a middle is not added up over several.
    pub typical: Option<f64>,
    /// How long they ask more torque than the spindle has, in seconds.
    pub over_spindle: f64,
    /// The most a tool bends at its tip, in millimetres, the limit it is
    /// held to, and its operation.
    pub most_bend: Option<(f64, f64, usize)>,
    /// How long tools bend past their limits, in seconds.
    pub over_bend: f64,
    /// The operations they are of, in order.
    pub ops: Vec<usize>,
}

/// Whether the paths of the operations read make sense, added up over them
/// ([`camcraft_toolpath::load::sense`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SenseSum {
    /// The operations read whose tool's meeting was read.
    pub read: usize,
    /// Of those, how many finish a surface, how many are asked to cut one
    /// way, and how many moves are fed at an entry feed: what says whether
    /// the measures held to those apply to anything read.
    pub finishing: usize,
    pub directed: usize,
    pub entry_moves: usize,
    /// Helix and ramp entries that met material, and those that took less
    /// than the tool's own body sunk as deep.
    pub entries: usize,
    pub starved: usize,
    /// The least of those, as what it took of what the body would, and its
    /// operation.
    pub least: Option<(f64, f64, usize)>,
    /// How long and how far each kind of fed move goes through air.
    pub air: [(f64, f64); KINDS.len()],
    /// How long entries are fed down before they meet material, and the
    /// highest, how far, and its operation.
    pub above_seconds: f64,
    pub highest: Option<(f64, usize)>,
    /// Lifts; and those that could have stayed down and what they take.
    pub lifts: usize,
    pub needless: usize,
    pub needless_seconds: f64,
    /// Time in material with the material on the right, the left, and both.
    pub sides: [f64; 3],
    /// Passes held to the way asked, and those mostly against it.
    pub held: usize,
    pub against: usize,
    /// Turns back in material by kind, and the time slowing in material
    /// takes, where a machine says how it moves.
    pub turns: [usize; KINDS.len()],
    pub slowing: Option<f64>,
    /// Finishing cuts deeper than half the bit and than all of it.
    pub deeper_than_half: Deep,
    pub deeper_than_bit: Deep,
    /// Time in material, and of it at the entry feeds.
    pub in_material: f64,
    pub entry_feed: f64,
}

impl SenseSum {
    /// Add operation `op`'s.
    fn add(&mut self, op: usize, s: &Sense) {
        self.read += 1;
        self.finishing += usize::from(s.finishing);
        self.directed += usize::from(s.directed);
        self.entry_moves += s.entry_moves;
        self.entries += s.entries.len();
        for e in s.starved() {
            self.starved += 1;
            let share = e.removed / e.own.max(1e-9);
            if self.least.is_none_or(|(r, o, _)| share < r / o.max(1e-9)) {
                self.least = Some((e.removed, e.own, op));
            }
        }
        for (sum, (t, d)) in self.air.iter_mut().zip(s.air) {
            sum.0 += t;
            sum.1 += d;
        }
        for e in &s.entries {
            self.above_seconds += e.above_seconds;
            if self.highest.is_none_or(|(h, _)| e.above > h) {
                self.highest = Some((e.above, op));
            }
        }
        self.lifts += s.lifts.len();
        self.needless += s.needless().count();
        self.needless_seconds += s.needless_seconds;
        for (sum, v) in self.sides.iter_mut().zip(s.sides) {
            *sum += v;
        }
        self.held += s.held;
        self.against += s.against.len();
        for (sum, n) in self.turns.iter_mut().zip(s.turns) {
            *sum += n;
        }
        if let Some(t) = s.slowing {
            *self.slowing.get_or_insert(0.0) += t;
        }
        self.deeper_than_half.length += s.deeper_than_half.length;
        self.deeper_than_half.seconds += s.deeper_than_half.seconds;
        self.deeper_than_bit.length += s.deeper_than_bit.length;
        self.deeper_than_bit.seconds += s.deeper_than_bit.seconds;
        self.in_material += s.in_material;
        self.entry_feed += s.entry_feed;
    }
}

/// How a finishing operation read meets the grain, by its place in the
/// setup: its figures, and what *Use grain direction* did to its feeds, its
/// closed passes round walls and its way of cutting.
pub type GrainRow = (
    usize,
    GrainFigures,
    Option<Eased>,
    Option<WallCount>,
    Option<Ways>,
);

/// What the operations read come to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Summary {
    /// Whether their paths make sense.
    pub sense: SenseSum,
    /// How long they take, in seconds: on the machine where the setup's says
    /// how it moves, else at the set feeds.
    pub time: f64,
    /// How long at the set feeds, where timed on a machine.
    pub asked: Option<f64>,
    /// How far the tool goes at a feed, in millimetres.
    pub fed: f64,
    /// How long in material, in seconds: from the chips where they are
    /// known, else from the share of each move the run read in material;
    /// `None` where no move was read.
    pub material: Option<f64>,
    /// The chips, where any operation's are known.
    pub chips: Option<ChipTotals>,
    /// Each operation read whose chips are not known, and why.
    pub no_chips: Vec<(usize, String)>,
    /// Whether the stock is a metal, where what a cut asks of the spindle
    /// and the tool is worked out.
    pub metal: bool,
    /// What they ask of the spindle and their tools, where any operation's
    /// is known.
    pub power: Option<PowerTotals>,
    /// In a metal, each operation read whose power is not known, and why.
    pub no_power: Vec<(usize, String)>,
    /// The deepest cut, in millimetres, where any was read.
    pub deepest: Option<f64>,
    /// How far it cuts full width, in millimetres.
    pub full_width: f64,
    /// The deepest of those, in millimetres.
    pub full_width_deepest: f64,
    /// How it goes down into the material.
    pub entries: Entries,
    /// How many times it lifts out.
    pub lifts: usize,
    /// How much material the simulation took, in cubic millimetres.
    pub removed: f64,
    /// Whether the stock gives a grain level in the setup.
    pub grained: bool,
    /// How each finishing operation read meets the grain, where the stock
    /// gives one: by its place in the setup.
    pub grain: Vec<GrainRow>,
}

/// Why an operation has no chips, as the tab says it.
pub fn why(unknown: Option<Unknown>) -> &'static str {
    match unknown {
        Some(Unknown::Flutes) => "the tool's flutes are not set",
        Some(Unknown::Spindle) => "the operation has no spindle speed",
        Some(Unknown::Window(_)) => "no chip chart was found for what the stock is made of",
        None => "not read on this run",
    }
}

impl Summary {
    /// What the operations of `scene` on `axis` come to.
    pub fn of(scene: &Scene, axis: &Axis) -> Self {
        let mut out = Self {
            time: axis.length,
            metal: Law::of(scene.material).is_some(),
            grained: scene.grained,
            asked: scene.machine.as_ref().map(|_| {
                axis.sections
                    .iter()
                    .filter_map(|s| scene.ops.get(s.op)?.asked)
                    .sum()
            }),
            ..Self::default()
        };
        let mut chips: Option<ChipTotals> = None;
        let mut power: Option<PowerTotals> = None;
        let mut material = None::<f64>;
        for section in &axis.sections {
            let Some(span) = scene.ops.get(section.op) else {
                continue;
            };
            let moves = scene
                .segments
                .get(span.first..span.first + span.count)
                .unwrap_or_default();
            let mut start = section.start;
            let mut read = 0.0;
            let mut any = false;
            for s in moves {
                let seconds = s.moving(start);
                start = s.ends_at;
                out.add_move(s);
                any |= s.cut.contact != Contact::Unread;
                read += f64::from(s.cut.share) * seconds;
            }
            out.entries_and_lifts(moves);
            if let Some(sense) = &span.sense {
                out.sense.add(section.op, sense);
            }
            if let Some(g) = span.grain {
                out.grain
                    .push((section.op, g, span.eased, span.walls, span.ways));
            }
            match &span.power {
                Some(Ok(p)) => {
                    let totals = power.get_or_insert_with(PowerTotals::default);
                    totals.ops.push(section.op);
                    totals.over_spindle += p.over_spindle;
                    totals.over_bend += p.over_bend;
                    if let Some(most) = p.most
                        && totals.most.is_none_or(|(v, ..)| most.value > v)
                    {
                        let kw = most.value;
                        totals.most = Some((kw, p.torque(kw), p.share(kw), section.op));
                    }
                    if let Some(b) = p.most_bend
                        && totals.most_bend.is_none_or(|(v, ..)| b.value > v)
                    {
                        totals.most_bend = Some((b.value, p.bend_limit, section.op));
                    }
                    totals.typical = if totals.ops.len() == 1 {
                        p.typical
                    } else {
                        None
                    };
                }
                Some(Err(e)) if out.metal => {
                    out.no_power.push((section.op, why(Some(*e)).into()));
                }
                None if out.metal => {
                    out.no_power.push((section.op, why(None).into()));
                }
                _ => {}
            }
            match &span.chips {
                Some(Ok(c)) => {
                    let totals = chips.get_or_insert_with(ChipTotals::default);
                    totals.machine |= c.machine;
                    totals.ops.push(section.op);
                    totals.seconds.below += c.seconds.below;
                    totals.seconds.inside += c.seconds.inside;
                    totals.seconds.above += c.seconds.above;
                    if let Some(p) = c.largest
                        && totals.largest.is_none_or(|(v, _)| p.value > v)
                    {
                        totals.largest = Some((p.value, section.op));
                    }
                    if totals.by_thickness.len() < c.by_thickness.len() {
                        totals.by_thickness.resize(c.by_thickness.len(), 0.0);
                    }
                    for (t, v) in totals.by_thickness.iter_mut().zip(&c.by_thickness) {
                        *t += v;
                    }
                    if !totals.windows.iter().any(|(w, _)| *w == c.window) {
                        totals.windows.push((c.window, section.op));
                    }
                    *material.get_or_insert(0.0) += c.seconds.total();
                }
                other => {
                    let unknown = match other {
                        Some(Err(e)) => Some(*e),
                        _ => None,
                    };
                    out.no_chips.push((section.op, why(unknown).into()));
                    if any {
                        *material.get_or_insert(0.0) += read;
                    }
                }
            }
        }
        out.chips = chips;
        out.power = power;
        out.material = material;
        out
    }

    /// Add move `s`'s distance, depth and what it took.
    fn add_move(&mut self, s: &Segment) {
        let cut = &s.cut;
        if s.feed.is_some() {
            self.fed += s.length();
        }
        self.removed += f64::from(cut.removed);
        if cut.contact != Contact::Material {
            return;
        }
        let depth = f64::from(cut.depth);
        self.deepest = Some(self.deepest.map_or(depth, |d| d.max(depth)));
        if cut.full_width() {
            self.full_width += s.length();
            self.full_width_deepest = self.full_width_deepest.max(f64::from(cut.full_width_depth));
        }
    }

    /// Count `moves`' ways down into the material and out of it: each run of
    /// ramps and plunges that meets material, down a helix where it goes
    /// round, else down a ramp where any of it slopes, else straight down;
    /// and each run of retracts.
    fn entries_and_lifts(&mut self, moves: &[Segment]) {
        let down = |s: &Segment| matches!(s.role, MoveRole::Ramp | MoveRole::Plunge);
        let mut i = 0;
        while let Some(s) = moves.get(i) {
            let rest = moves.get(i..).unwrap_or_default();
            if down(s) {
                let n = rest.iter().take_while(|s| down(s)).count();
                let run = rest.get(..n).unwrap_or_default();
                // A run not read is counted; one read, where it meets
                // material.
                let meets = run.iter().any(|s| s.cut.contact != Contact::Air);
                if meets {
                    let e = &mut self.entries;
                    if run.iter().any(|s| matches!(s.kind, MoveKind::Arc(_))) {
                        e.helix += 1;
                    } else if run.iter().any(|s| s.role == MoveRole::Ramp) {
                        e.ramp += 1;
                    } else {
                        e.straight += 1;
                    }
                }
                i += n;
            } else if s.role == MoveRole::Retract {
                let n = rest
                    .iter()
                    .take_while(|s| s.role == MoveRole::Retract)
                    .count();
                self.lifts += 1;
                i += n;
            } else {
                i += 1;
            }
        }
    }

    /// How long in air, in seconds, where how long in material is known.
    pub fn air(&self) -> Option<f64> {
        self.material.map(|m| (self.time - m).max(0.0))
    }
}
