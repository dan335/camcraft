//! What the command line takes: its commands and each one's flags.

use std::path::PathBuf;

use camcraft_core::job::{LengthUnit, Passes, StrategySpec};
use clap::{Parser, Subcommand, ValueEnum};

use crate::{Fallible, picture};

/// Generate 3-axis CNC toolpaths from a 3D model.
#[derive(Parser, Debug)]
#[command(name = "camcraft", version = camcraft_session::BUILD_NAME, about)]
pub struct Cli {
    /// How many threads to work on. When not given, as many as
    /// RAYON_NUM_THREADS says where it is set, else one for every core. The
    /// programs are the same, byte for byte, however many.
    #[arg(long, global = true, value_parser = clap::value_parser!(u32).range(1..))]
    pub threads: Option<u32>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Write a G-code program for a single finishing operation.
    ///
    /// Refuses unless the result passes its checks, the simulator's against the
    /// part among them, because a file that can reach a machine should have been
    /// checked against the stock it cuts and not merely against geometry.
    Post(PostArgs),
    /// Run a job file: its setups, each with its own models and stock, and
    /// write its NC programs.
    ///
    /// A setup's operations run in order against the setup's stock, each
    /// reading what the last one left. A setup is generated once for each
    /// machine among the NC programs that write it, and once for no machine
    /// where none does. Every run is checked and the findings printed. With
    /// `--post`, each NC program writes its files into its own folder, as it
    /// says: one for each setup, each operation or each tool, with its machine's
    /// post and its work offsets; with `--out`, all of them into one folder instead. No
    /// file is written unless every setup written passed its checks.
    Job(JobArgs),
    /// Cut any G-code program from the same stock as one of a job's operations
    /// and compare it with camcraft's own program for it.
    ///
    /// Runs one setup of a job, then cuts each program given from the stock
    /// camcraft had before that operation, with the operation's tool, and
    /// compares the two: what each program does, read back as a controller reads
    /// it, and the stock each leaves, column by column and against the part.
    /// A program is read as a Fanuc-style control (Masso, Haas, Centroid) reads
    /// it, with work zero where the setup has it. Writes nothing.
    Compare(CompareArgs),
    /// Draw a picture of a setup as a run leaves it, as a PNG file: the
    /// stock as cut, the part, the paths and the stock's box, drawn in software
    /// with no window and no graphics card.
    ///
    /// Runs the setup (and every setup it starts from) as `job` does, then
    /// draws the stock as it is after the operation asked for, or after the
    /// last, with the paths up to it, seen square-on from one side or from above
    /// the front right. The top of the stock is coloured as the checks
    /// judge it: left over the part, cut into it, or as it should be. Writes
    /// nothing else.
    Picture(PictureArgs),
}

#[derive(Parser, Debug)]
pub struct PictureArgs {
    /// The job file (`.camcraft`).
    pub job: PathBuf,

    /// The setup, by name: the job's first when not given.
    #[arg(long)]
    pub setup: Option<String>,

    /// Draw the stock as this operation leaves it, by name, and the paths
    /// up to it and its own: the whole setup when not given.
    #[arg(long)]
    pub operation: Option<String>,

    /// The machine the setup is generated for, by name, where the job has
    /// more than one: the first NC program's that writes it when not given.
    #[arg(long)]
    pub machine: Option<String>,

    /// Which way it looks: from above (top), from a side, or from above the
    /// front right corner (iso).
    #[arg(long, value_enum, default_value_t = picture::View::Iso)]
    pub view: picture::View,

    /// Look from underneath instead of from above, with `--view top` or
    /// `iso`: a setup that starts from another has an underside worth seeing.
    #[arg(long)]
    pub below: bool,

    /// What to draw, joined by commas: any of part, stock, paths, outline
    /// and fixtures. The stock is drawn as cut, the outline is the stock's
    /// box, and the fixtures are the setup's, each with its clearance. Stock
    /// and paths are drawn when this is not given, and fixtures where the
    /// setup has some.
    #[arg(long, value_enum, value_delimiter = ',')]
    pub show: Vec<picture::Show>,

    /// How large, in pixels: a width, or a width and height as `WxH`, the
    /// legend under the drawing included. As high as the setup's shape asks
    /// when no height is given.
    #[arg(long, default_value = "1600")]
    pub size: String,

    /// What the picture fits: everything it shows, or the part alone.
    #[arg(long, value_enum, default_value_t = picture::Fit::All)]
    pub fit: picture::Fit,

    /// What the paths are coloured by: the kind of each move, or how each
    /// cutting stretch meets the stock's grain (with it, neither, or
    /// against it, conventional drawn wide), the operation asked's paths
    /// alone, or every operation's.
    #[arg(long, value_enum, default_value_t = picture::ColorBy::Kind)]
    pub color_by: picture::ColorBy,

    /// Where to write the picture (`.png`).
    #[arg(short, long)]
    pub out: PathBuf,
}

#[derive(Parser, Debug)]
pub struct CompareArgs {
    /// The job file (`.camcraft`).
    pub job: PathBuf,

    /// The setup, by name: the job's first when not given.
    #[arg(long)]
    pub setup: Option<String>,

    /// An operation and a G-code program to compare with it, as
    /// `OPERATION=PROGRAM`. Give it once for each operation to compare.
    #[arg(required = true, value_name = "OPERATION=PROGRAM")]
    pub programs: Vec<String>,

    /// How far apart the stock each program leaves may be and still be
    /// alike, in millimetres: the job's tolerance when not given.
    #[arg(long)]
    pub tolerance: Option<f64>,

    /// Write what was found to standard output as one JSON document, and
    /// nothing else there, in place of the table (docs/command-line.md).
    #[arg(long)]
    pub json: bool,
}

#[derive(Parser, Debug)]
#[command(group = clap::ArgGroup::new("writing").args(["post", "out"]))]
pub struct JobArgs {
    /// The job file (`.camcraft`). Its models are found relative to it.
    pub job: PathBuf,

    /// Run only this setup, by name. Give it more than once for several; without
    /// it, every setup runs, or every setup `--output` writes.
    #[arg(long = "setup")]
    pub setups: Vec<String>,

    /// Keep to this NC program, by name: only it is run for, and written.
    /// Without it, every NC program is.
    #[arg(long)]
    pub output: Option<String>,

    /// Machine profile for every NC program, instead of its machine's post: a
    /// builtin name, or a path to a TOML profile. With `--post` or `--out`.
    #[arg(long, requires = "writing")]
    pub profile: Option<String>,

    /// Write each NC program's files into its own folder, as it says, and
    /// record in the job file what was written, so the app can say whether
    /// they are still what the job makes. Without it or `--out`, the setups
    /// are run and checked, and nothing is written.
    #[arg(long, conflicts_with = "out")]
    pub post: bool,

    /// Write every NC program's files into this folder instead of each one's
    /// own. Nothing is recorded in the job file.
    #[arg(short, long)]
    pub out: Option<PathBuf>,

    /// Write programs even though checks failed. With `--post` or `--out`.
    #[arg(long, requires = "writing")]
    pub force: bool,

    /// Write over a file where a program goes that this job did not write,
    /// or that has changed since it wrote it: another job's program in the
    /// same folder, or one edited by hand. Without it such a file stops
    /// `--post` and nothing is written. With `--out`, which writes over what
    /// is there anyway, it lets a program resuming a setup
    /// (`--from-operation`) write over a file camcraft did not write.
    #[arg(long, requires = "writing")]
    pub replace: bool,

    /// Write, in place of the NC programs, one program that resumes the
    /// setup at this operation: its number in the setup, from 1, or its
    /// name. It is the program the app's Program tab shows, as the NC program
    /// (`--output`, or the first that writes the setup) posts it, from the
    /// operation's start, or the move `--from-move` names, and named for
    /// where it starts: `top-from-03-1520.nc`. Written into the NC program's
    /// folder with `--post`, or the folder `--out` names; nothing is recorded
    /// in the job file. With `--post` or `--out`, and one setup.
    #[arg(
        long,
        requires = "writing",
        conflicts_with = "profile",
        value_name = "OPERATION"
    )]
    pub from_operation: Option<String>,

    /// The move of `--from-operation` to resume at, as camcraft counts them:
    /// 0 is the move to the operation's start. In a hole, a plunge, a ramp or
    /// a helix, the program starts where that began.
    #[arg(long, requires = "from_operation", value_name = "MOVE")]
    pub from_move: Option<usize>,

    /// Read, as each operation is cut, the chip each tooth takes on every
    /// move, and report it: the share below, inside and above the window its
    /// bit wants, the largest, and the notes on rubbing and deep full-width
    /// cuts. It changes no program, and adds a tenth to a half to the run's
    /// time.
    #[arg(long)]
    pub chips: bool,

    /// Write what was found to standard output as one JSON document, and
    /// nothing else there (docs/command-line.md). What the tool met along
    /// each path is in it only with `--chips`.
    #[arg(long)]
    pub json: bool,
}

/// A single finishing operation, described with flags.
#[derive(Parser, Debug)]
pub struct PostArgs {
    /// Model to machine (`.stl`, `.step` or `.stp`).
    pub model: PathBuf,

    /// Finishing strategy, named as a job file names it, with its own defaults.
    #[arg(long, value_enum, default_value_t = StrategyArg::Parallel)]
    pub strategy: StrategyArg,

    /// What the numbers in the model mean. Required for STL, which carries no
    /// units. A STEP file states its own; given anyway, it must agree.
    #[arg(long, value_enum)]
    pub units: Option<UnitArg>,

    /// Cutter shape.
    #[arg(long, value_enum, default_value_t = ToolArg::Ball)]
    pub tool: ToolArg,

    /// Cutter diameter in millimetres.
    #[arg(long, default_value_t = 6.0)]
    pub diameter: f64,

    /// Corner radius of a bullnose cutter, in millimetres.
    #[arg(long, default_value_t = 0.5)]
    pub corner: f64,

    /// Distance between passes, in millimetres.
    #[arg(long, default_value_t = Passes::default().stepover)]
    pub stepover: f64,

    /// Distance between levels, in millimetres, for contour and ramp: 1 mm
    /// unless given.
    #[arg(long)]
    pub stepdown: Option<f64>,

    /// Direction of parallel's passes, in degrees from +X.
    #[arg(long, default_value_t = 0.0)]
    pub angle: f64,

    /// Chordal tolerance, in millimetres.
    #[arg(long, default_value_t = 0.01)]
    pub tolerance: f64,

    /// Stock to leave perpendicular to the tool axis, in millimetres.
    #[arg(long, default_value_t = 0.0)]
    pub stock_radial: f64,

    /// Stock to leave along the tool axis, in millimetres.
    #[arg(long, default_value_t = 0.0)]
    pub stock_axial: f64,

    /// Largest Z drop that may be traversed as a cutting move, in millimetres.
    #[arg(long, default_value_t = Passes::default().max_cut_step)]
    pub max_cut_step: f64,

    /// How far above the model's top the tool arrives and leaves, in
    /// millimetres. Between cuts it lifts only clear of the stock.
    #[arg(long, default_value_t = 10.0)]
    pub clearance: f64,

    /// Cutting feed, in mm/min. Retracts run at it, plunges at a quarter of it.
    #[arg(long, default_value_t = Passes::default().feed)]
    pub feed: f64,

    /// Where to write the program.
    #[arg(short, long)]
    pub out: PathBuf,

    /// Machine profile: a builtin name, or a path to a TOML profile.
    #[arg(long, default_value = "masso")]
    pub profile: String,

    /// Spindle speed, rev/min.
    #[arg(long, default_value_t = 18000)]
    pub rpm: u32,

    /// Work offset, 54 for G54.
    #[arg(long, default_value_t = 54)]
    pub wcs: u8,

    /// The tool's number on the machine, from 1: T0 is no tool on most controllers.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    pub tool_number: u32,

    /// Write the program even though checks failed.
    ///
    /// Prints what is wrong first. Reach for this only when you know why the
    /// checks object and have decided they are wrong.
    #[arg(long)]
    pub force: bool,

    /// Write what was found to standard output as one JSON document, and
    /// nothing else there (docs/command-line.md).
    #[arg(long)]
    pub json: bool,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum UnitArg {
    /// Millimetres.
    Mm,
    /// Inches.
    Inch,
}

impl UnitArg {
    /// As a job states it; what that means to the reader is the session's to say
    /// ([`units_of`]).
    pub fn length(self) -> LengthUnit {
        match self {
            UnitArg::Mm => LengthUnit::Mm,
            UnitArg::Inch => LengthUnit::Inch,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyArg {
    Parallel,
    Scallop,
    Spiral3d,
    Contour,
    Ramp,
    Flat,
    Pencil,
    Spiral,
    Radial,
    MorphedSpiral,
}

/// Each strategy `--strategy` takes, by the name a job file gives it, and what
/// it does.
const STRATEGY_ARGS: [(StrategyArg, &str, &str); 10] = [
    (
        StrategyArg::Parallel,
        "parallel",
        "Raster passes side by side.",
    ),
    (
        StrategyArg::Scallop,
        "scallop",
        "Passes a constant distance apart along the surface.",
    ),
    (
        StrategyArg::Spiral3d,
        "3d-spiral",
        "One continuous spiral over the part, its turns the shape of its edges and no \
         farther apart than the stepover.",
    ),
    (
        StrategyArg::Contour,
        "contour",
        "Passes round the part at levels a stepdown apart.",
    ),
    (
        StrategyArg::Ramp,
        "ramp",
        "Down each wall without stopping, a stepdown each time round.",
    ),
    (
        StrategyArg::Flat,
        "flat",
        "Each flat face cleared at its own height.",
    ),
    (
        StrategyArg::Pencil,
        "pencil",
        "Along where the tool touches the part in two places at once: inside corners and \
         valleys.",
    ),
    (
        StrategyArg::Spiral,
        "spiral",
        "A spiral about the middle, dropped onto the part.",
    ),
    (
        StrategyArg::Radial,
        "radial",
        "Spokes out from the middle, dropped onto the part.",
    ),
    (
        StrategyArg::MorphedSpiral,
        "morphed-spiral",
        "A spiral from the boundary into the middle.",
    ),
];

/// Listed with those reviewed first ([`StrategySpec::reviewed`]), each other
/// marked untested; every one is taken alike.
impl ValueEnum for StrategyArg {
    fn value_variants<'a>() -> &'a [Self] {
        static LISTED: std::sync::LazyLock<Vec<StrategyArg>> = std::sync::LazyLock::new(|| {
            let mut listed: Vec<StrategyArg> = STRATEGY_ARGS.iter().map(|(a, ..)| *a).collect();
            listed.sort_by_key(|a| !a.reviewed());
            listed
        });
        &LISTED
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        let (_, name, help) = STRATEGY_ARGS.iter().find(|(a, ..)| a == self)?;
        let help = if self.reviewed() {
            (*help).to_string()
        } else {
            format!("{help} {}", camcraft_core::job::UNTESTED)
        };
        Some(clap::builder::PossibleValue::new(*name).help(help))
    }
}

impl StrategyArg {
    /// Whether its strategy has been reviewed ([`StrategySpec::reviewed`]).
    fn reviewed(self) -> bool {
        self.spec().is_ok_and(|s| s.reviewed())
    }

    /// The strategy as a new one starts, by the name a job file gives it, which
    /// is the flag's.
    pub fn spec(self) -> Fallible<StrategySpec> {
        let name = STRATEGY_ARGS
            .iter()
            .find(|(a, ..)| *a == self)
            .map(|(_, name, _)| *name);
        name.and_then(StrategySpec::named)
            .ok_or_else(|| format!("no strategy called {name:?}").into())
    }
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum ToolArg {
    /// Ball-nose end mill.
    Ball,
    /// Flat (square-end) end mill.
    Flat,
    /// Flat end mill with rounded corners, of `--corner`.
    Bullnose,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;
