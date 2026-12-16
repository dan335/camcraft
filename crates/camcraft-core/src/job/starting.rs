//! What the app starts a length, a feed or a size at, in a job in each unit:
//! the millimetre value in a job in millimetres, and a round inch value near
//! it in a job in inches, so that a new box is 12 by 6 by 1 inches and not
//! 11.811 by 5.906 by 0.984.
//!
//! These are what things start at when the app makes them, written into the
//! job like any value set. They are not what a job file means where it
//! leaves a setting out: that is millimetres whatever the job's unit
//! ([`super::defaults`], [decision 0047]). A job's panels show each value at
//! its unit's start as not changed, and Reset goes back to it.
//!
//! How each inch value was chosen: the value a person working in inches would
//! type, near the millimetre one. What keeps the tool clear of the stock or a
//! clamp rounds up in real size, never down; what limits a cut rounds to the
//! nearer value. Ratios, counts, angles and whatever is worked out from the
//! tool or the stock are the same in either unit, and are not here.
//!
//! [`table`] lists every one, and docs/jobs.md shows the same table; a test
//! holds that they agree.
//!
//! [decision 0047]: ../../../../docs/decisions/0047-a-saved-job-keeps-its-meaning.md

use super::LengthUnit;

/// A length or a feed something starts at: `mm` in millimetres (mm/min) in a
/// job in millimetres, `inch` in inches (in/min) in a job in inches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Start {
    /// In a job in millimetres, in millimetres or mm/min.
    pub mm: f64,
    /// In a job in inches, in inches or in/min.
    pub inch: f64,
}

impl Start {
    /// In millimetres (mm/min), as a job holds every length, for a job in
    /// `unit`.
    pub fn of(self, unit: LengthUnit) -> f64 {
        match unit {
            LengthUnit::Mm => self.mm,
            LengthUnit::Inch => from_inches(self.inch),
        }
    }

    /// `value` made this start in `unit` where it is still the millimetre
    /// start: what a thing made for a job in inches takes. Any other value,
    /// as a preset or a metal gave it, is left as it is.
    pub fn fit(self, value: &mut f64, unit: LengthUnit) {
        if value.to_bits() == self.mm.to_bits() {
            *value = self.of(unit);
        }
    }
}

/// A size something starts at, `N` lengths: as [`Start`], each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size<const N: usize> {
    /// In a job in millimetres, in millimetres.
    pub mm: [f64; N],
    /// In a job in inches, in inches.
    pub inch: [f64; N],
}

impl<const N: usize> Size<N> {
    /// In millimetres, for a job in `unit`.
    pub fn of(self, unit: LengthUnit) -> [f64; N] {
        match unit {
            LengthUnit::Mm => self.mm,
            LengthUnit::Inch => self.inch.map(from_inches),
        }
    }

    /// Each of `values` made its start in `unit` where it is still the
    /// millimetre start, as [`Start::fit`].
    pub fn fit(self, values: [&mut f64; N], unit: LengthUnit) {
        for ((value, mm), inch) in values.into_iter().zip(self.mm).zip(self.inch) {
            Start { mm, inch }.fit(value, unit);
        }
    }
}

/// `inch` inches in millimetres, to the millionth of one, so that 2 inches
/// is 50.8 and not 50.800000000000004.
fn from_inches(inch: f64) -> f64 {
    (inch * camcraft_geom::MM_PER_INCH * 1e6).round() / 1e6
}

const fn start(mm: f64, inch: f64) -> Start {
    Start { mm, inch }
}

// ---- the job --------------------------------------------------------------

/// A new job's tolerance ([`super::NEW_JOB_TOLERANCE`]).
pub const TOLERANCE: Start = start(super::NEW_JOB_TOLERANCE, 0.002);
/// A new job's tolerance with a stock of metal ([`super::METAL_TOLERANCE`]).
pub const METAL_TOLERANCE: Start = start(super::METAL_TOLERANCE, 0.0004);

// ---- models, layouts and stocks ----------------------------------------------

/// A box added as a model, X, Y and Z: a board.
pub const BOX: Size<3> = Size {
    mm: [300.0, 150.0, 25.0],
    inch: [12.0, 6.0, 1.0],
};
/// A cylinder added as a model: diameter, height.
pub const CYLINDER: Size<2> = Size {
    mm: [50.0, 50.0],
    inch: [2.0, 2.0],
};
/// A tube added as a model: outer and inner diameters, height.
pub const TUBE: Size<3> = Size {
    mm: [50.0, 30.0, 50.0],
    inch: [2.0, 1.25, 2.0],
};
/// A cone added as a model: diameters at its foot and its top, height.
pub const CONE: Size<3> = Size {
    mm: [50.0, 0.0, 50.0],
    inch: [2.0, 0.0, 2.0],
};
/// A sphere added as a model: diameter.
pub const SPHERE: Start = start(50.0, 2.0);
/// A dome added as a model: diameter.
pub const DOME: Start = start(50.0, 2.0);
/// A wedge added as a model: length, width, height.
pub const WEDGE: Size<3> = Size {
    mm: [100.0, 50.0, 25.0],
    inch: [4.0, 2.0, 1.0],
};
/// Between a model and its copy, and between a setup's place and one added
/// beside it: room for a clamp or a saw cut.
pub const GAP: Start = start(10.0, 0.5);
/// Between one copy of a model repeated in a row or a grid and the next:
/// room for the cutter between them. A job file that leaves it out still
/// means 10 mm ([`super::Repeat`]).
pub const REPEAT_GAP: Start = start(10.0, 0.5);
/// The step a copy's or a place's position is rounded up to, and a place
/// picked for a clamp is rounded to, so it reads as a person would type it.
pub const ROUNDED_TO: Start = start(1.0, 0.0625);
/// `x` millimetres rounded up to [`ROUNDED_TO`] in a job in `unit`: up to a
/// whole millimetre, or up to a sixteenth of an inch.
pub fn rounded_up(x: f64, unit: LengthUnit) -> f64 {
    match unit {
        LengthUnit::Mm => x.ceil(),
        LengthUnit::Inch => {
            let steps = x / ROUNDED_TO.of(unit);
            // A whole number of steps that a division put a hair over stays.
            from_inches((steps - 1e-9).ceil() * ROUNDED_TO.inch)
        }
    }
}

/// A new stock round its models: its margin along X and Y on each side, and
/// on top. Nothing is added below.
pub const STOCK_MARGIN: Size<3> = Size {
    mm: [25.0, 25.0, 2.0],
    inch: [1.0, 1.0, 0.08],
};
/// A fixed box's size before its models are loaded, X, Y and Z.
pub const FIXED_BOX: Size<3> = Size {
    mm: [100.0, 100.0, 25.0],
    inch: [4.0, 4.0, 1.0],
};
/// A sheet's size, X, Y and Z: a full sheet of plywood or MDF.
pub const SHEET: Size<3> = Size {
    mm: [2440.0, 1220.0, 18.0],
    inch: [96.0, 48.0, 0.75],
};
/// How far apart a sheet's parts are laid: room for the tool between them.
pub const SHEET_SPACING: Start = start(10.0, 0.5);
/// How far in from a sheet's edges its parts are laid.
pub const SHEET_BORDER: Start = start(10.0, 0.5);

// ---- clamps ----------------------------------------------------------------------

/// How far the tool keeps from a clamp ([`super::FIXTURE_CLEARANCE`]).
pub const FIXTURE_CLEARANCE: Start = start(super::FIXTURE_CLEARANCE, 0.2);
/// A box clamp's size, along X and Y.
pub const CLAMP_BOX: Size<2> = Size {
    mm: [50.0, 25.0],
    inch: [2.0, 1.0],
};
/// A round clamp's diameter.
pub const CLAMP_ROUND: Start = start(25.0, 1.0);
/// How high a box or round clamp stands above the stock's top.
pub const CLAMP_ABOVE: Start = start(25.0, 1.0);

// ---- operations --------------------------------------------------------------------

/// The clearance height, above the stock's top.
pub const CLEARANCE_HEIGHT: Start = start(15.0, 0.6);
/// The retract height, above the stock's top.
pub const RETRACT_HEIGHT: Start = start(5.0, 0.2);
/// The stepover, where no formula works it out from the tool.
pub const STEPOVER: Start = start(1.0, 0.04);
/// The stepdown of a contour, a ramp, a circular, a slot, a trace and an
/// engraving.
pub const FINE_LEVELS: Start = start(1.0, 0.04);
/// The stepdown of any other operation that cuts in levels, where no formula
/// works it out from the tool.
pub const LEVELS: Start = start(2.0, 0.08);
/// The cutting feed, where no preset gives one, mm/min or in/min.
pub const FEED: Start = start(1200.0, 50.0);
/// The plunge feed, where no formula or preset gives one.
pub const PLUNGE_FEED: Start = start(300.0, 12.0);
/// The retract feed.
pub const RETRACT_FEED: Start = start(1500.0, 60.0);
/// The longest step along a cut.
pub const MAX_CUT_STEP: Start = start(0.5, 0.02);
/// What roughing leaves each way.
pub const STOCK_TO_LEAVE: Start = start(0.5, 0.02);
/// What roughing leaves each way in a metal
/// ([`super::METAL_STOCK_TO_LEAVE`]).
pub const METAL_STOCK_TO_LEAVE: Start = start(super::METAL_STOCK_TO_LEAVE, 0.01);
/// How far the shank is kept off the stock.
pub const SHANK_CLEARANCE: Start = start(1.0, 0.04);
/// How far the holder is kept off the stock.
pub const HOLDER_CLEARANCE: Start = start(5.0, 0.2);
/// How far above the stock a plunge starts at the plunge feed.
pub const SAFE_DISTANCE: Start = start(2.0, 0.08);
/// A tab's width, height and spacing round a loop.
pub const TABS: Size<3> = Size {
    mm: [6.0, 3.0, 150.0],
    inch: [0.25, 0.125, 6.0],
};
/// How high adaptive clearing lifts off the floor between its cuts.
pub const LIFT_HEIGHT: Start = start(0.2, 0.01);
/// Adaptive clearing's least stepdown on shallow ground.
pub const MIN_SHALLOW_STEPDOWN: Start = start(0.5, 0.02);
/// Adaptive clearing's greatest stepover on shallow ground.
pub const MAX_SHALLOW_STEPOVER: Start = start(2.0, 0.08);
/// The shortest ring 3D pocket clearing cuts.
pub const MIN_RING_LENGTH: Start = start(3.0, 0.125);
/// How deep a drill pecks, when pecking is ticked.
pub const PECK: Start = start(2.0, 0.08);
/// How far past its point a drill goes out of a hole through
/// ([`crate::strategy::drilling::BREAK_THROUGH`]).
pub const BREAK_THROUGH: Start = start(crate::strategy::drilling::BREAK_THROUGH, 0.04);
/// How far down a bore's helix goes each turn.
pub const BORE_PITCH: Start = start(1.0, 0.04);
/// A thread's pitch, and a new thread mill's: 20 threads an inch, as a
/// quarter-inch bolt has, in inches.
pub const THREAD_PITCH: Start = start(1.0, 0.05);
/// How far above the stock a slot's ramp starts.
pub const SLOT_RAMP_CLEARANCE: Start = start(2.5, 0.1);
/// How far below the chamfer a chamfer's tip goes.
pub const CHAMFER_TIP_OFFSET: Start = start(1.0, 0.04);

// ---- tools -----------------------------------------------------------------------

/// A new tool's diameter, in the tool library.
pub const TOOL_DIAMETER: Start = start(6.0, 0.25);

// ---- machines --------------------------------------------------------------------

/// A machine's fastest feed, when ticked on a machine whose top speeds are
/// not given, in the machine library.
pub const FASTEST_FEED: Start = start(5000.0, 200.0);

/// What a row of [`table`] measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Per {
    /// A length, in mm or in.
    Length,
    /// A feed, in mm/min or in/min.
    Feed,
}

/// One row of [`table`]: what starts at what, in each unit.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// What it is a setting of: the job, a model, an operation.
    pub of: &'static str,
    /// The setting, as a person names it.
    pub what: &'static str,
    /// Its value, or each of its sizes, in a job in millimetres.
    pub mm: Vec<f64>,
    /// The same in a job in inches.
    pub inch: Vec<f64>,
    /// A length or a feed.
    pub per: Per,
}

/// Every value in this module, in the order docs/jobs.md lists them.
pub fn table() -> Vec<Row> {
    fn one(of: &'static str, what: &'static str, s: Start) -> Row {
        Row {
            of,
            what,
            mm: vec![s.mm],
            inch: vec![s.inch],
            per: Per::Length,
        }
    }
    fn feed(of: &'static str, what: &'static str, s: Start) -> Row {
        Row {
            per: Per::Feed,
            ..one(of, what, s)
        }
    }
    fn size<const N: usize>(of: &'static str, what: &'static str, s: Size<N>) -> Row {
        Row {
            of,
            what,
            mm: s.mm.to_vec(),
            inch: s.inch.to_vec(),
            per: Per::Length,
        }
    }
    vec![
        one("Job", "Tolerance", TOLERANCE),
        one("Job", "Tolerance, with a stock of metal", METAL_TOLERANCE),
        size("Model", "Box, X by Y by Z", BOX),
        size("Model", "Cylinder, diameter by height", CYLINDER),
        size("Model", "Tube, outer by inner diameter by height", TUBE),
        size("Model", "Cone, foot by top diameter by height", CONE),
        one("Model", "Sphere, diameter", SPHERE),
        one("Model", "Dome, diameter", DOME),
        size("Model", "Wedge, length by width by height", WEDGE),
        one("Model", "Gap beside a copy, or a place added", GAP),
        one("Model", "Gap between a repeated model's copies", REPEAT_GAP),
        one(
            "Model",
            "A copy's or place's position rounded up to",
            ROUNDED_TO,
        ),
        size(
            "Stock",
            "Margin round its models, X by Y by top",
            STOCK_MARGIN,
        ),
        size("Stock", "Fixed box before its models load", FIXED_BOX),
        size("Stock", "Sheet, X by Y by Z", SHEET),
        one("Stock", "Sheet spacing between parts", SHEET_SPACING),
        one("Stock", "Sheet border", SHEET_BORDER),
        one("Clamp", "Clearance", FIXTURE_CLEARANCE),
        size("Clamp", "Box clamp, X by Y", CLAMP_BOX),
        one("Clamp", "Round clamp, diameter", CLAMP_ROUND),
        one("Clamp", "Height above the stock's top", CLAMP_ABOVE),
        one("Operation", "Clearance height", CLEARANCE_HEIGHT),
        one("Operation", "Retract height", RETRACT_HEIGHT),
        one("Operation", "Stepover, where no formula gives it", STEPOVER),
        one(
            "Operation",
            "Stepdown of a contour, ramp, circular, slot, trace or engraving",
            FINE_LEVELS,
        ),
        one(
            "Operation",
            "Stepdown of other levels, where no formula gives it",
            LEVELS,
        ),
        feed("Operation", "Cutting feed", FEED),
        feed("Operation", "Plunge feed", PLUNGE_FEED),
        feed("Operation", "Retract feed", RETRACT_FEED),
        one("Operation", "Maximum cut step", MAX_CUT_STEP),
        one("Operation", "Stock to leave, roughing", STOCK_TO_LEAVE),
        one(
            "Operation",
            "Stock to leave, roughing in metal",
            METAL_STOCK_TO_LEAVE,
        ),
        one("Operation", "Shank clearance", SHANK_CLEARANCE),
        one("Operation", "Holder clearance", HOLDER_CLEARANCE),
        one("Operation", "Safe distance", SAFE_DISTANCE),
        size("Operation", "Tabs, width by height by spacing", TABS),
        one("Operation", "Adaptive lift height", LIFT_HEIGHT),
        one(
            "Operation",
            "Adaptive minimum shallow stepdown",
            MIN_SHALLOW_STEPDOWN,
        ),
        one(
            "Operation",
            "Adaptive maximum shallow stepover",
            MAX_SHALLOW_STEPOVER,
        ),
        one(
            "Operation",
            "Pocket clearing's shortest ring",
            MIN_RING_LENGTH,
        ),
        one("Operation", "Drilling's peck, when ticked", PECK),
        one("Operation", "Drilling's break-through", BREAK_THROUGH),
        one("Operation", "Bore pitch", BORE_PITCH),
        one("Operation", "Thread pitch", THREAD_PITCH),
        one(
            "Operation",
            "Slot ramp clearance height",
            SLOT_RAMP_CLEARANCE,
        ),
        one("Operation", "Chamfer tip offset", CHAMFER_TIP_OFFSET),
        one("Tool", "Diameter", TOOL_DIAMETER),
        one("Tool", "Thread mill pitch", THREAD_PITCH),
        feed("Machine", "Fastest feed, when ticked", FASTEST_FEED),
    ]
}

/// [`table`] as docs/jobs.md shows it: a Markdown table, one row a setting.
pub fn table_markdown() -> String {
    let join = |v: &[f64]| v.iter().map(f64::to_string).collect::<Vec<_>>().join(" x ");
    let mut out = String::from("| Of | Setting | Millimetres | Inches |\n|---|---|---|---|\n");
    for r in table() {
        let (mm, inch) = match r.per {
            Per::Length => ("mm", "in"),
            Per::Feed => ("mm/min", "in/min"),
        };
        out += &format!(
            "| {} | {} | {} {mm} | {} {inch} |\n",
            r.of,
            r.what,
            join(&r.mm),
            join(&r.inch)
        );
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::float_cmp)]
mod tests {
    use super::*;

    /// docs/jobs.md shows the table this module holds, between its markers.
    #[test]
    fn the_docs_show_the_table() {
        let doc = include_str!("../../../../docs/jobs.md");
        let begin = "<!-- starting values: begin -->\n";
        let end = "<!-- starting values: end -->";
        let shown = doc
            .split_once(begin)
            .and_then(|(_, rest)| rest.split_once(end))
            .map(|(table, _)| table.trim());
        assert_eq!(
            shown,
            Some(table_markdown().trim()),
            "docs/jobs.md's table of starting values differs from job::starting's: \
             put this between its markers:\n\n{}",
            table_markdown()
        );
    }

    /// What keeps the tool clear of the stock or a clamp is never less in an
    /// inch job than in a millimetre one.
    #[test]
    fn what_keeps_the_tool_clear_rounds_up() {
        for s in [
            CLEARANCE_HEIGHT,
            RETRACT_HEIGHT,
            SAFE_DISTANCE,
            SHANK_CLEARANCE,
            HOLDER_CLEARANCE,
            FIXTURE_CLEARANCE,
            LIFT_HEIGHT,
            SLOT_RAMP_CLEARANCE,
            BREAK_THROUGH,
            GAP,
            REPEAT_GAP,
            SHEET_SPACING,
            SHEET_BORDER,
            CLAMP_ABOVE,
        ] {
            assert!(s.of(LengthUnit::Inch) >= s.mm, "{s:?}");
        }
    }

    /// A new operation in a job in inches starts at the inch values; in one
    /// in millimetres, as an operation made for nothing does; and a value a
    /// preset gives stays the preset's.
    #[test]
    fn a_new_operation_starts_in_its_jobs_unit() {
        use crate::job::{MadeFor, Operation, Preset, StrategySpec};
        let made = |unit, preset: Option<&Preset>| {
            Operation::fresh_for(
                "o",
                StrategySpec::named("adaptive").unwrap(),
                (None, None, preset),
                MadeFor {
                    unit,
                    ..MadeFor::default()
                },
            )
        };
        let mm = made(LengthUnit::Mm, None);
        assert_eq!(
            mm,
            Operation::fresh(
                "o",
                StrategySpec::named("adaptive").unwrap(),
                (None, None, None)
            )
        );
        let inch = made(LengthUnit::Inch, None);
        assert_eq!(inch.heights.clearance.offset, 15.24);
        assert_eq!(inch.heights.retract.offset, 5.08);
        assert_eq!(inch.passes.feed, 1270.0);
        assert_eq!(inch.passes.stock_to_leave.radial, 0.508);
        assert_eq!(inch.linking.plunge_feed, 304.8);
        assert_eq!(inch.linking.safe_distance, 2.032);
        let StrategySpec::Adaptive { lift_height, .. } = inch.strategy else {
            panic!("adaptive");
        };
        assert_eq!(lift_height, 0.254);
        let preset = Preset {
            feed: Some(1200.0),
            ..Preset::default()
        };
        assert_eq!(made(LengthUnit::Inch, Some(&preset)).passes.feed, 1200.0);
    }

    /// In millimetres each start is its millimetre value, exactly; in inches
    /// its inch value in millimetres, to the millionth.
    #[test]
    fn a_start_in_each_unit() {
        assert_eq!(BOX.of(LengthUnit::Mm), [300.0, 150.0, 25.0]);
        assert_eq!(BOX.of(LengthUnit::Inch), [304.8, 152.4, 25.4]);
        assert_eq!(CYLINDER.of(LengthUnit::Inch), [50.8, 50.8]);
        assert_eq!(TOLERANCE.of(LengthUnit::Inch), 0.0508);
        assert_eq!(FEED.of(LengthUnit::Inch), 1270.0);
        let mut v = RETRACT_HEIGHT.mm;
        RETRACT_HEIGHT.fit(&mut v, LengthUnit::Mm);
        assert_eq!(v, 5.0);
        RETRACT_HEIGHT.fit(&mut v, LengthUnit::Inch);
        assert_eq!(v, 5.08);
        // A value it was not started at is left.
        let mut set = 7.0;
        RETRACT_HEIGHT.fit(&mut set, LengthUnit::Inch);
        assert_eq!(set, 7.0);
    }
}
