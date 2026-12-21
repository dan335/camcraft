//! The range the job's tolerance and each number of a model, a stock, a
//! material, a fixture, an NC program, a tool and a machine is held to,
//! with the words it is said in: declared once, here, and read both by the
//! checks that refuse what is
//! outside it ([`Job::validate`](super::Job::validate) and what it calls,
//! [`ToolSpec::check`](super::ToolSpec::check),
//! [`Machine::fault`](super::Machine::fault)) and by the app's fields, so one
//! setting has one range wherever it is typed. An operation's settings' are
//! their entries' ([`super::entries`]); a setup's work zero is held to none.
//!
//! A range here is the setting's alone. Where a check holds one setting
//! against another (a sheet's border against its size, a tool's corner
//! against its diameter, a spindle's slowest against its fastest), the check
//! says so beside it, and a field held to it is given the other's value.

use super::entries::{End, Range};
use crate::must;

/// A range from `least` to `most`, said as `words`.
const fn range(least: End, most: End, words: &'static str) -> Range {
    Range { least, most, words }
}

/// From `least`, itself allowed, with no most, said as `words`.
const fn from(least: f64, words: &'static str) -> Range {
    range(End::At(least), End::Free, words)
}

/// The job's tolerance: how far a path may stray from the surface it
/// follows.
pub const TOLERANCE: Range = Range::POSITIVE;

/// The angle a ramp goes down at, from level: an operation's, a bore's
/// helix's and a tool's preset's. Nought would never go down, and upright
/// is a plunge.
pub const RAMP_ANGLE: Range = range(
    End::Past(0.0),
    End::Past(90.0),
    "greater than 0 and less than 90 degrees",
);

/// A model's.
pub mod model {
    use super::*;

    /// Each side of a box.
    pub const BOX: Range = range(End::Past(0.0), End::Free, "finite and above zero");
    /// Each size of a shape the job makes, but a cone's top.
    pub const SHAPE: Range = range(End::Past(0.0), End::Free, "finite and above zero");
    /// A cone's top: nothing makes a point.
    pub const CONE_TOP: Range = from(0.0, "finite and at least 0");
    /// Where it is put, each way.
    pub const POSITION: Range = Range::FINITE;
    /// How it is turned, about each axis, in degrees.
    pub const ROTATION: Range = Range::FINITE;
    /// How much bigger it is made, each way: a scale of nothing flattens it
    /// to a plane, and one below it mirrors the part, a left hand cut for a
    /// right.
    pub const SCALE: Range = from(1e-6, "finite and at least 0.000001");
    /// Which body of its file it is, where it is one: a file's bodies are
    /// counted from 1.
    pub const BODY: Range = from(1.0, "at least 1: a file's bodies are counted from 1");
}

/// A stock's: one around its models, a box, or a sheet.
pub mod stock {
    use super::*;

    /// How far it reaches past its models, each way.
    pub const MARGIN: Range = Range::AT_LEAST_ZERO;
    /// How far it reaches below its models.
    pub const BELOW: Range = Range::AT_LEAST_ZERO;
    /// A box's size, or a sheet's, each way.
    pub const SIZE: Range = Range::POSITIVE;
    /// Where a box is put, each way.
    pub const PLACE: Range = Range::FINITE;
    /// Where a sheet's corner is.
    pub const CORNER: Range = Range::FINITE;
    /// How far apart a sheet lays its parts.
    pub const SPACING: Range = Range::AT_LEAST_ZERO;
    /// How far in from a sheet's edges its parts are laid: and less than
    /// half its length and its width, which leaves room inside it.
    pub const BORDER: Range = Range::AT_LEAST_ZERO;
    /// The step a sheet turns its parts by, and each part's own, in degrees.
    pub const STEP: Range = range(End::At(1.0), End::At(180.0), "from 1 to 180 degrees");
    /// How many copies of a part a sheet lays.
    pub const COPIES: Range = range(
        End::At(1.0),
        End::At(super::super::MOST_COPIES as f64),
        "from 1 to 1000",
    );
}

/// A part of a layout's.
pub mod part {
    use super::*;

    /// The space between a repeated part's copies: less would overlap them.
    pub const GAP: Range = Range::AT_LEAST_ZERO;
}

/// A layout's tabs' ([`Tabs`](super::Tabs)).
pub mod tabs {
    use super::*;

    /// How wide each is along a part's outline, mm.
    pub const WIDTH: Range = Range::POSITIVE;
    /// How far above the stock's bottom its top is, mm.
    pub const HEIGHT: Range = Range::POSITIVE;
    /// About how far apart they are round an outline, mm.
    pub const SPACING: Range = Range::POSITIVE;
}

/// A stock's material's.
pub mod material {
    use super::*;

    /// A density typed in, kg/m³: past the lightest balsa and the heaviest
    /// wood, a slip of the keys rather than a board.
    pub const DENSITY: Range = range(End::At(50.0), End::At(2000.0), "from 50 to 2000 kg/m³");
    /// The angle its grain runs at, in degrees.
    pub const GRAIN: Range = Range::FINITE;
}

/// A setup's own.
pub mod setup {
    use super::*;

    /// How far its work zero is moved from where it is put, each way.
    pub const OFFSET: Range = Range::FINITE;
    /// The diameter of the dowel pins it is located on (decision 0125): a
    /// pin is a few millimetres across, and never a bar.
    pub const PIN: Range = range(End::At(1.0), End::At(50.0), "from 1 to 50 mm");
    /// How much wider than a pin its holes are bored.
    pub const FIT: Range = range(End::At(0.0), End::At(2.0), "from 0 to 2 mm");
    /// How far the pin holes go into the spoilboard under the stock.
    pub const INTO_SPOILBOARD: Range = range(End::At(0.0), End::At(100.0), "from 0 to 100 mm");
}

/// A setup's fixture's.
pub mod fixture {
    use super::*;

    /// How far the tool keeps from it.
    pub const CLEARANCE: Range = Range::AT_LEAST_ZERO;
    /// A box's size, each way.
    pub const SIZE: Range = Range::POSITIVE;
    /// How a box is turned, in degrees.
    pub const ANGLE: Range = Range::FINITE;
    /// A cylinder's diameter.
    pub const DIAMETER: Range = Range::POSITIVE;
    /// Where it is put, each way.
    pub const PLACE: Range = Range::FINITE;
    /// How far its top is from where it is measured from.
    pub const TOP_OFFSET: Range = Range::FINITE;
}

/// An NC program's.
pub mod output {
    use super::*;

    /// The number a machine posts a tool under: most controllers read T0 as
    /// no tool, with no length offset.
    pub const TOOL_NUMBER: Range = from(1.0, "at least 1: T0 is no tool");
}

/// A tool's, and its presets'.
pub mod tool {
    use super::*;

    /// The number it is posted under: most controllers read T0 as no tool,
    /// with no length offset, and every depth would be off by its length.
    pub const NUMBER: Range = from(1.0, "at least 1: T0 is no tool");
    /// The spindle speed it cuts at, and a preset's, in rev/min.
    pub const RPM: Range = from(1.0, "greater than zero");
    /// How many flutes it has.
    pub const FLUTES: Range = from(1.0, "at least one");
    /// Its cutting diameter.
    pub const DIAMETER: Range = Range::POSITIVE;
    /// A bull nose's corner radius: and no more than half its diameter.
    pub const CORNER: Range = Range::AT_LEAST_ZERO;
    /// A chamfer mill's tip: and narrower than the tool.
    pub const TIP_DIAMETER: Range = Range::AT_LEAST_ZERO;
    /// A cone's included angle, a drill's point and a thread mill's profile,
    /// in degrees.
    pub const ANGLE: Range = range(
        End::Past(0.0),
        End::Past(180.0),
        "between 0 and 180 degrees",
    );
    /// A thread mill's pitch.
    pub const PITCH: Range = Range::POSITIVE;
    /// Each of its lengths and its shank's diameter: flute, shoulder,
    /// stickout, overall; and, tip upward, each no longer than the next.
    pub const LENGTH: Range = Range::POSITIVE;
    /// Each diameter and length of a holder's segment.
    pub const HOLDER: Range = Range::POSITIVE;
    /// A preset's feeds, stepdown and stepover.
    pub const PRESET: Range = Range::POSITIVE;
    /// A preset's stock to leave, beside and down.
    pub const STOCK_TO_LEAVE: Range = Range::FINITE;
}

/// A machine's.
pub mod machine {
    use super::*;

    /// The fastest its spindle turns, in rev/min.
    pub const MOST_RPM: Range = from(1.0, "greater than zero");
    /// The slowest its spindle turns: it may be from standing still, as any
    /// whole number of rev/min is; and no faster than its fastest.
    pub const LEAST_RPM: Range = from(0.0, "at least zero");
    /// The speed its spindle has all its power from: and no faster than its
    /// fastest.
    pub const RATED_RPM: Range = from(1.0, "greater than zero");
    /// Its spindle's power, in kW.
    pub const POWER: Range = Range::POSITIVE;
    /// The fastest it feeds.
    pub const FASTEST_FEED: Range = Range::POSITIVE;
    /// The fastest each axis goes.
    pub const TOP_SPEED: Range = Range::POSITIVE;
    /// How quickly each axis speeds up and slows down.
    pub const ACCELERATION: Range = Range::POSITIVE;
    /// How far from a corner it may stray going round it.
    pub const JUNCTION_DEVIATION: Range = range(End::At(0.0), End::Free, must::AT_LEAST_ZERO);
    /// Each diameter and length of its nose's segments.
    pub const NOSE: Range = Range::POSITIVE;
}
