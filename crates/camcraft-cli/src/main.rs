//! Command-line interface for camcraft.
//!
//! Argument parsing, logging and file writing. Everything else goes through
//! `camcraft-session`, which the desktop app shares, so the two cannot disagree
//! about what a file means, what runs or what is allowed to be posted.
//!
//! Every subcommand runs through one engine path, the one the desktop app runs.
//! `post` describes a single finishing operation with flags, and is turned into a
//! one-operation job before anything is computed; `job` reads a job file, with its
//! models, stocks and setups. What the app draws and what the post writes
//! therefore come from the same path, move for move.
//!
//! Every run is checked ([`camcraft_session::checks`]), and the list is printed.
//! `job` without `--post` or `--out` stops there: it runs and checks, and writes
//! nothing.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use camcraft_core::control::Control;
use camcraft_core::job::{
    Job as JobSpec, LengthUnit, ModelDef, NcProgram, Passes, StrategySpec, ToolKind,
};
use camcraft_core::run::Plan;
use camcraft_core::threads::Threads;
use camcraft_session::checks::{Checks, Level};
use camcraft_session::fingerprint::known;
use camcraft_session::fs::{job_dir, write_atomically};
use camcraft_session::{
    FinishSpec, LaidOut, Model, Models, Passed, Program, Ran, SessionError, SetupRun, gate,
    load_model, load_models, load_profile, models_of, open_job, output_profile, plan_posting_with,
    program, run_setup_watched, run_setups, single_operation, units_of, write_job, write_posting,
};
use clap::{Parser, Subcommand, ValueEnum};

/// Generate 3-axis CNC toolpaths from a 3D model.
#[derive(Parser, Debug)]
#[command(name = "camcraft", version = camcraft_session::BUILD_NAME, about)]
struct Cli {
    /// How many threads to work on. When not given, as many as
    /// RAYON_NUM_THREADS says where it is set, else one for every core. The
    /// programs are the same, byte for byte, however many.
    #[arg(long, global = true, value_parser = clap::value_parser!(u32).range(1..))]
    threads: Option<u32>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Write a G-code program for a single finishing operation.
    ///
    /// Refuses unless the result passes its checks, the simulator's against the
    /// part among them, because a file that can reach a machine should have been
    /// checked against material and not merely against geometry.
    Post(PostArgs),
    /// Run a job file: its setups, each with its own models and stock, and
    /// write its NC programs.
    ///
    /// A setup's operations run in order against one block of material, each
    /// reading what the last one left. A setup is generated once for each
    /// machine among the NC programs that write it, and once for no machine
    /// where none does. Every run is checked and the findings printed. With
    /// `--post`, each NC program writes its files into its own folder, as it
    /// says: one for each setup or one for each operation, with its post and
    /// work offsets; with `--out`, all of them into one folder instead. No
    /// file is written unless every setup written passed its checks.
    Job(JobArgs),
    /// Cut any G-code program from the same stock as one of a job's operations
    /// and compare it with camcraft's own program for it.
    ///
    /// Runs one setup of a job, then cuts each program given from the material
    /// camcraft had before that operation, with the operation's tool, and
    /// compares the two: what each program does, read back as a controller reads
    /// it, and the material each leaves, column by column and against the part.
    /// A program is read as a Fanuc-style control (Masso, Haas, Centroid) reads
    /// it, with work zero where the setup has it. Writes nothing.
    Compare(CompareArgs),
}

#[derive(Parser, Debug)]
struct CompareArgs {
    /// The job file (`.camcraft`).
    job: PathBuf,

    /// The setup, by name: the job's first when not given.
    #[arg(long)]
    setup: Option<String>,

    /// An operation and a G-code program to compare with it, as
    /// `OPERATION=PROGRAM`. Give it once for each operation to compare.
    #[arg(required = true, value_name = "OPERATION=PROGRAM")]
    programs: Vec<String>,

    /// How far apart the material may be and still be alike, in millimetres:
    /// the job's tolerance when not given.
    #[arg(long)]
    tolerance: Option<f64>,
}

#[derive(Parser, Debug)]
struct JobArgs {
    /// The job file (`.camcraft`). Its models are found relative to it.
    job: PathBuf,

    /// Run only this setup, by name. Give it more than once for several; without
    /// it, every setup runs, or every setup `--output` writes.
    #[arg(long = "setup")]
    setups: Vec<String>,

    /// Keep to this NC program, by name: only it is run for, and written.
    /// Without it, every NC program is.
    #[arg(long)]
    output: Option<String>,

    /// Machine profile for every NC program, instead of each one's own post:
    /// a builtin name, or a path to a TOML profile.
    #[arg(long)]
    profile: Option<String>,

    /// Write each NC program's files into its own folder, as it says, and
    /// record in the job file what was written, so the app can say whether
    /// they are still what the job makes. Without it or `--out`, the setups
    /// are run and checked, and nothing is written.
    #[arg(long, conflicts_with = "out")]
    post: bool,

    /// Write every NC program's files into this folder instead of each one's
    /// own. Nothing is recorded in the job file.
    #[arg(short, long)]
    out: Option<PathBuf>,

    /// Write programs even though checks failed.
    #[arg(long)]
    force: bool,

    /// Read, as each operation is cut, the chip each tooth takes on every
    /// move, and report it: the share below, inside and above the window its
    /// bit wants, the largest, and the notes on rubbing and deep full-width
    /// cuts. It changes no program, and adds a tenth to a half to the run's
    /// time.
    #[arg(long)]
    chips: bool,
}

/// A single finishing operation, described with flags.
#[derive(Parser, Debug)]
struct PostArgs {
    /// Model to machine (`.stl`, `.step` or `.stp`).
    model: PathBuf,

    /// Finishing strategy, named as a job file names it, with its own defaults.
    #[arg(long, value_enum, default_value_t = StrategyArg::Parallel)]
    strategy: StrategyArg,

    /// What the numbers in the model mean. Required for STL, which carries no
    /// units. A STEP file states its own; given anyway, it must agree.
    #[arg(long, value_enum)]
    units: Option<UnitArg>,

    /// Cutter shape.
    #[arg(long, value_enum, default_value_t = ToolArg::Ball)]
    tool: ToolArg,

    /// Cutter diameter in millimetres.
    #[arg(long, default_value_t = 6.0)]
    diameter: f64,

    /// Corner radius of a bullnose cutter, in millimetres.
    #[arg(long, default_value_t = 0.5)]
    corner: f64,

    /// Distance between passes, in millimetres.
    #[arg(long, default_value_t = Passes::default().stepover)]
    stepover: f64,

    /// Distance between levels, in millimetres, for contour and ramp: 1 mm
    /// unless given.
    #[arg(long)]
    stepdown: Option<f64>,

    /// Direction of parallel's passes, in degrees from +X.
    #[arg(long, default_value_t = 0.0)]
    angle: f64,

    /// Chordal tolerance, in millimetres.
    #[arg(long, default_value_t = 0.01)]
    tolerance: f64,

    /// Stock to leave perpendicular to the tool axis, in millimetres.
    #[arg(long, default_value_t = 0.0)]
    stock_radial: f64,

    /// Stock to leave along the tool axis, in millimetres.
    #[arg(long, default_value_t = 0.0)]
    stock_axial: f64,

    /// Largest Z drop that may be traversed as a cutting move, in millimetres.
    #[arg(long, default_value_t = Passes::default().max_cut_step)]
    max_cut_step: f64,

    /// How far above the model's top the tool arrives and leaves, in
    /// millimetres. Between cuts it lifts only clear of the material.
    #[arg(long, default_value_t = 10.0)]
    clearance: f64,

    /// Cutting feed, in mm/min. Retracts run at it, plunges at a quarter of it.
    #[arg(long, default_value_t = Passes::default().feed)]
    feed: f64,

    /// Where to write the program.
    #[arg(short, long)]
    out: PathBuf,

    /// Machine profile: a builtin name, or a path to a TOML profile.
    #[arg(long, default_value = "masso")]
    profile: String,

    /// Spindle speed, rev/min.
    #[arg(long, default_value_t = 18000)]
    rpm: u32,

    /// Work offset, 54 for G54.
    #[arg(long, default_value_t = 54)]
    wcs: u8,

    /// Tool number, from 1: T0 is no tool on most controllers.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    tool_number: u32,

    /// Write the program even though checks failed.
    ///
    /// Prints what is wrong first. Reach for this only when you know why the
    /// checks object and have decided they are wrong.
    #[arg(long)]
    force: bool,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
enum UnitArg {
    /// Millimetres.
    Mm,
    /// Inches.
    Inch,
}

impl UnitArg {
    /// As a job states it; what that means to the reader is the session's to say
    /// ([`units_of`]).
    fn length(self) -> LengthUnit {
        match self {
            UnitArg::Mm => LengthUnit::Mm,
            UnitArg::Inch => LengthUnit::Inch,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StrategyArg {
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
/// marked as not yet reviewed; every one is taken alike.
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
            format!("{help} {}", camcraft_core::job::NOT_REVIEWED)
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
    fn spec(self) -> Fallible<StrategySpec> {
        let name = STRATEGY_ARGS
            .iter()
            .find(|(a, ..)| *a == self)
            .map(|(_, name, _)| *name);
        name.and_then(StrategySpec::named)
            .ok_or_else(|| format!("no strategy called {name:?}").into())
    }
}

#[derive(ValueEnum, Clone, Copy, Debug)]
enum ToolArg {
    /// Ball-nose end mill.
    Ball,
    /// Flat (square-end) end mill.
    Flat,
    /// Flat end mill with rounded corners, of `--corner`.
    Bullnose,
}

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    // Logs and errors go to stderr, as a command-line tool's should: stdout is kept
    // clean for anything a caller might pipe.
    tracing_subscriber::fmt()
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
    let cli = Cli::parse();
    let outcome = threads_of(cli.threads).and_then(|threads| match cli.command {
        Command::Job(args) => job(args, &threads),
        Command::Post(args) => post(args, &threads),
        Command::Compare(args) => compare(args, &threads),
    });
    match outcome {
        Ok(0) => ExitCode::SUCCESS,
        Ok(n) => {
            tracing::warn!("{n} warning(s) or failed check(s); review before cutting");
            ExitCode::from(2)
        }
        Err(e) => {
            tracing::error!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// The threads `--threads` asks for; when not given, the shared pool
/// ([`Threads::all`]).
fn threads_of(count: Option<u32>) -> Fallible<Threads> {
    Ok(match count {
        Some(n) => Threads::new(usize::try_from(n)?)?,
        None => Threads::all()?,
    })
}

/// Say a session error the way this command line would, naming its flags.
fn explain(e: SessionError) -> Box<dyn std::error::Error> {
    match e {
        SessionError::StlNeedsUnits => "an STL file carries no units: pass --units mm or \
                                        --units inch. Guessing would make an inch part \
                                        25.4 times too small."
            .into(),
        SessionError::UnitsDisagree { said, file } => format!(
            "--units {said} was given, but the file is in {file}. A STEP file states \
             its own units; drop --units, or check this is the right file."
        )
        .into(),
        SessionError::InModel { name, source }
            if matches!(*source, SessionError::StlNeedsUnits) =>
        {
            format!(
                "model '{name}' is an STL, which carries no units: give it \
                 units = \"mm\" or units = \"inch\" in the job. Guessing would make an \
                 inch part 25.4 times too small."
            )
            .into()
        }
        other => other.into(),
    }
}

fn load(path: &Path, units: Option<UnitArg>, tolerance: f64) -> Fallible<Model> {
    let units = units_of(units.map(UnitArg::length));
    let model = load_model(path, units, tolerance).map_err(explain)?;
    log_notes(None, &model);
    Ok(model)
}

/// Log what loading `model` did, each line after `name` when there are several.
fn log_notes(name: Option<&str>, model: &Model) {
    for n in &model.notes {
        match name {
            Some(name) => tracing::info!("{name}: {n}"),
            None => tracing::info!("{n}"),
        }
    }
}

/// Setup `setup` of `job` generated for `machine`, doing with each operation
/// what `plans` says ([`run_setup_watched`]), its notes and warnings logged.
fn execute(
    job: &JobSpec,
    (setup, machine): (usize, Option<&str>),
    plans: &[Plan],
    models: &Models<'_>,
    threads: &Threads,
    chips: bool,
) -> Fallible<Ran> {
    let control = Control::new(job.setups.get(setup).map_or(0, |s| s.operations.len()));
    if chips {
        control.read_chips();
    }
    let ran = run_setup_watched(
        job,
        setup,
        machine,
        models,
        plans,
        LaidOut::Nothing,
        &control,
        threads,
        &mut |_| {},
    )?;
    log_run(&ran);
    Ok(ran)
}

/// Log `ran`'s notes and warnings.
fn log_run(ran: &Ran) {
    for n in &ran.notes {
        tracing::info!("{n}");
    }
    for w in &ran.warnings {
        tracing::warn!("{w}");
    }
}
/// The shared verification policy, with this command line's explanation.
///
/// The failures themselves were printed with the checks.
fn check_gate(ran: &Ran, force: bool, look_first: &str) -> Fallible<()> {
    match gate(ran, force) {
        Ok(Passed::Verified) => Ok(()),
        Ok(Passed::Forced) => {
            tracing::warn!("--force given: writing a program that did NOT pass its checks");
            Ok(())
        }
        Err(e) => {
            tracing::error!(
                "refusing to write a program that did not pass its checks. Look at it \
                 first:\n  {look_first}\n\
                 If you understand why the checks object, re-run with --force."
            );
            Err(e.into())
        }
    }
}

/// Print what the checks found: failures as errors, advisories as warnings and
/// notes, and a line for what passed.
fn report_checks(title: &str, checks: &Checks) {
    let mut passed = 0;
    for group in &checks.groups {
        for f in &group.findings {
            let line = f.line(group);
            match f.level {
                Level::Fail => tracing::error!("{line}"),
                Level::Warn => tracing::warn!("{line}"),
                Level::Note => tracing::info!("{line}"),
                Level::Pass => passed += 1,
            }
        }
    }
    let failed = checks.failures().count();
    if failed == 0 {
        tracing::info!("{title}: all {passed} checks passed");
    } else {
        tracing::error!("{title}: {failed} check(s) FAILED. Do not run this program.");
    }
}

/// Say what was written.
fn report_program(p: &Program) {
    tracing::info!(
        "{}: {} lines, {} motion blocks for {} -> {}",
        p.op,
        p.report.lines,
        p.report.motion_blocks,
        p.profile,
        p.path.display()
    );
}

/// Read job file `path`, saying which camcraft saved it and, for a file of
/// an older format, which it was read from.
fn read_job_saying(path: &Path) -> Result<JobSpec, SessionError> {
    let file = open_job(path)?;
    let name = path.display().to_string();
    if let Some(note) = file.saved_by(&name) {
        tracing::info!("{note}");
    }
    if let Some(note) = file.read_from_older(&name) {
        tracing::warn!("{note}");
    }
    Ok(file.job)
}

fn job(args: JobArgs, threads: &Threads) -> Fallible<usize> {
    let mut job = read_job_saying(&args.job)?;
    let job_dir = job_dir(&args.job);
    job.check_outputs()?;

    // The NC programs it keeps to.
    let outputs: Vec<&NcProgram> = match &args.output {
        Some(name) => vec![
            job.output(name)
                .ok_or_else(|| SessionError::NoOutput(name.clone()))?,
        ],
        None => job.outputs.iter().collect(),
    };
    let chosen: Vec<usize> = if !args.setups.is_empty() {
        args.setups
            .iter()
            .map(|name| {
                job.setups
                    .iter()
                    .position(|s| s.name == *name)
                    .ok_or_else(|| format!("the job has no setup called '{name}'"))
            })
            .collect::<Result<_, _>>()?
    } else if args.output.is_some() {
        (0..job.setups.len())
            .filter(|&i| {
                job.setups
                    .get(i)
                    .is_some_and(|s| outputs.iter().any(|o| o.includes(&s.name)))
            })
            .collect()
    } else {
        (0..job.setups.len()).collect()
    };
    if chosen.is_empty() {
        return Err("the job has no setups to run".into());
    }
    // What is written: each NC program kept to, of the setups chosen.
    let writing = args.post || args.out.is_some();
    let written: Vec<NcProgram> = outputs
        .iter()
        .map(|o| {
            let mut o = (*o).clone();
            o.setups.retain(|s| {
                chosen
                    .iter()
                    .filter_map(|&i| job.setups.get(i))
                    .any(|x| x.name == s.name)
            });
            o
        })
        .filter(|o| !o.setups.is_empty())
        .collect();
    if writing && written.is_empty() {
        return Err("no NC program writes the setups chosen: nothing to write".into());
    }

    // The machine profiles first, when writing: a wrong one should not cost a
    // whole run.
    if writing {
        for o in &written {
            output_profile(o, &job_dir, args.profile.as_deref())?;
        }
    }

    // Each model once, however many setups use it, at the job's tolerance: it
    // decides how finely a STEP model is tessellated.
    // Each sheet's layout is logged with each setup that uses it.
    // Those of every setup they start from too, which runs before them.
    let needed = job.run_order(&chosen)?;
    let loaded = threads
        .install(|| load_models(&job, &job_dir, &needed))
        .map_err(explain)?;
    for (name, model) in &loaded.models {
        log_notes(Some(name), model);
    }
    let models = models_of(&loaded);

    // Each setup once for each machine among the NC programs kept to that
    // write it, or once for no machine where none does; each after every
    // setup it starts from, which runs too, but is written only if chosen.
    let machines = |i: usize| -> Vec<Option<String>> {
        let Some(name) = job.setups.get(i).map(|s| s.name.as_str()) else {
            return Vec::new();
        };
        let mut machines: Vec<Option<String>> = Vec::new();
        for o in outputs.iter().filter(|o| o.includes(name)) {
            let m = o.machine.clone();
            if !machines.contains(&m) {
                machines.push(m);
            }
        }
        if machines.is_empty() {
            machines.push(None);
        }
        machines
    };
    let runs: Vec<SetupRun> = run_setups(
        &job,
        &chosen,
        &machines,
        &models,
        (threads, args.chips),
        &mut log_run,
    )?;

    for ((i, machine), ran) in &runs {
        let name = job.setups.get(*i).map_or("setup", |s| s.name.as_str());
        let title = match machine {
            Some(m) => format!("setup {name} on machine '{m}'"),
            None => format!("setup {name}"),
        };
        report_checks(&title, &ran.checks);
    }

    if writing {
        // Every setup written passes, or no program is written: half a job's
        // programs are a trap on the machine.
        for ((i, machine), ran) in &runs {
            let Some(name) = job.setups.get(*i).map(|s| s.name.as_str()) else {
                continue;
            };
            if written
                .iter()
                .any(|o| o.includes(name) && o.machine == *machine)
            {
                check_gate(
                    ran,
                    args.force,
                    "bash scripts/run.sh JOB, to open it in the app",
                )?;
            }
        }
        // Everything is rendered before anything is written.
        let refs: Vec<&NcProgram> = written.iter().collect();
        let run_of = |i: usize, m: Option<&str>| {
            runs.iter()
                .find(|((j, n), _)| *j == i && n.as_deref() == m)
                .map(|(_, ran)| ran)
        };
        // What is recorded is of the models as they were loaded to run.
        let contents = loaded.contents(&job, &job_dir);
        let posting = plan_posting_with(
            &job,
            &refs,
            &run_of,
            &job_dir,
            (args.out.as_deref(), args.profile.as_deref()),
            &mut known(&contents),
        )?;
        write_posting(&posting)?;
        posting.programs.iter().for_each(report_program);
        // What was written, recorded where it was the NC programs' own.
        if args.post {
            if posting.record(&mut job) {
                write_job(&args.job, &job)?;
                tracing::info!("recorded what was posted in {}", args.job.display());
            } else if args.profile.is_some() {
                tracing::info!(
                    "written with --profile, not each NC program's own post: nothing recorded"
                );
            }
        }
    }

    let failed: usize = runs.iter().map(|(_, r)| r.checks.failures().count()).sum();
    if !writing && failed > 0 {
        return Err(format!("{failed} check(s) failed").into());
    }
    // Written anyway with --force, a failed check is still worth reading.
    Ok(runs.iter().map(|(_, r)| r.warnings.len()).sum::<usize>() + failed)
}

fn compare(args: CompareArgs, threads: &Threads) -> Fallible<usize> {
    let job = read_job_saying(&args.job)?;
    let job_dir = job_dir(&args.job);
    let setup = match &args.setup {
        Some(name) => job
            .setups
            .iter()
            .position(|s| s.name == *name)
            .ok_or_else(|| format!("the job has no setup called '{name}'"))?,
        None if job.setups.is_empty() => return Err("the job has no setups".into()),
        None => 0,
    };
    let pairs: Vec<(String, String)> = args
        .programs
        .iter()
        .map(|p| {
            let (op, path) = p
                .split_once('=')
                .ok_or_else(|| format!("'{p}' is not OPERATION=PROGRAM"))?;
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
            Ok::<_, Box<dyn std::error::Error>>((op.to_string(), text))
        })
        .collect::<Result<_, _>>()?;

    // Its models and those of every setup it starts from.
    let needed = job.run_order(&[setup])?;
    let loaded = threads
        .install(|| load_models(&job, &job_dir, &needed))
        .map_err(explain)?;
    let models = models_of(&loaded);
    // For the machine of the first NC program that writes it, and compared
    // with its program as that one posts it; after every setup it starts
    // from.
    let machine = job.first_machine(setup).map(str::to_string);
    let runs = run_setups(
        &job,
        &[setup],
        &|_| vec![machine.clone()],
        &models,
        (threads, false),
        &mut log_run,
    )?;
    let ran = runs
        .into_iter()
        .find(|((i, _), _)| *i == setup)
        .map(|(_, ran)| ran)
        .ok_or("the setup did not run")?;
    let name = job.setups.get(setup).map_or("setup", |s| s.name.as_str());
    report_checks(&format!("setup {name}"), &ran.checks);

    let tolerance = args.tolerance.unwrap_or(job.tolerance);
    let mut out = String::new();
    for (op, text) in &pairs {
        let c =
            camcraft_session::compare::compare(&job, setup, &job_dir, &ran, op, text, tolerance)?;
        out.push_str(&compared_report(&c, tolerance));
    }
    print!("{out}");
    Ok(0)
}

/// One operation's comparison, as a table and a map.
fn compared_report(c: &camcraft_session::compare::Compared, tolerance: f64) -> String {
    use std::fmt::Write as _;
    let (a, b, d) = (&c.ours, &c.theirs, &c.difference);
    let mut s = String::new();
    let _ = writeln!(s, "\n== {}", c.op);
    let _ = writeln!(s, "{:<26}{:>14}{:>14}", "", "camcraft", "other");
    let mut row = |label: &str, x: String, y: String| {
        let _ = writeln!(s, "{label:<26}{x:>14}{y:>14}");
    };
    row("moves", a.moves.to_string(), b.moves.to_string());
    row("  of them arcs", a.arcs.to_string(), b.arcs.to_string());
    row("fed, mm", format!("{:.1}", a.fed), format!("{:.1}", b.fed));
    row(
        "rapid, mm",
        format!("{:.1}", a.rapid),
        format!("{:.1}", b.rapid),
    );
    row(
        "feeding, min",
        format!("{:.2}", a.feed_minutes),
        format!("{:.2}", b.feed_minutes),
    );
    row("plunges", a.plunges.to_string(), b.plunges.to_string());
    row("lifts at rapid", a.lifts.to_string(), b.lifts.to_string());
    row(
        "lowest Z",
        format!("{:.3}", a.lowest),
        format!("{:.3}", b.lowest),
    );
    row(
        "removed, mm3",
        format!("{:.0}", d.removed.0),
        format!("{:.0}", d.removed.1),
    );
    row(
        "left on the part, mm3",
        format!("{:.0}", d.left.0),
        format!("{:.0}", d.left.1),
    );
    row(
        "gouged columns",
        c.ours_verify.gouged.to_string(),
        c.theirs_verify.gouged.to_string(),
    );
    row(
        "  deepest, mm",
        format!("{:.3}", c.ours_verify.deepest_gouge_mm),
        format!("{:.3}", c.theirs_verify.deepest_gouge_mm),
    );
    row(
        "rapids into material",
        c.ours_cut.rapid_contacts.to_string(),
        c.theirs_cut.rapid_contacts.to_string(),
    );
    // A share of the columns cut, in percent; counts past four billion read
    // as that many, which a grid never holds.
    let share = |n: usize| {
        let count = |n: usize| f64::from(u32::try_from(n).unwrap_or(u32::MAX));
        if d.cut == 0 {
            0.0
        } else {
            100.0 * count(n) / count(d.cut)
        }
    };
    let _ = writeln!(
        s,
        "columns cut {} at {:.3} mm: alike within {tolerance} mm {:.1}%, camcraft lower {:.1}% \
         (most {:.3}), other lower {:.1}% (most {:.3})",
        d.cut,
        d.pitch,
        share(d.agree),
        share(d.ours_lower.0),
        d.ours_lower.1,
        share(d.theirs_lower.0),
        d.theirs_lower.1
    );
    let _ = writeln!(
        s,
        "difference, mm: p50 {:.3}  p95 {:.3}  p99 {:.3}  most {:.3}",
        d.quantiles[0], d.quantiles[1], d.quantiles[2], d.quantiles[3]
    );
    let _ = writeln!(s, "map (. alike, + camcraft lower, x other lower, # both):");
    for line in &d.map {
        let _ = writeln!(s, "  |{line}|");
    }
    s
}

/// The job `post` describes with flags, and its model, loaded.
fn flag_job(args: &PostArgs) -> Fallible<(JobSpec, Model)> {
    let model = load(&args.model, args.units, args.tolerance)?;
    let def = ModelDef {
        expressions: Default::default(),
        box_size: None,
        name: "model".into(),
        path: args.model.display().to_string(),
        units: args.units.map(UnitArg::length),
        transform: Default::default(),
    };
    let job = single_operation(&finish_spec(args)?, def);
    Ok((job, model))
}

fn post(args: PostArgs, threads: &Threads) -> Fallible<usize> {
    // The profile first: a wrong name should not cost a whole run.
    let profile = load_profile(&args.profile, None)?;
    let (job, model) = threads.install(|| flag_job(&args).map_err(|e| e.to_string()))?;
    let models: Models<'_> = [("model", &model)].into_iter().collect();
    let ran = execute(
        &job,
        (0, job.first_machine(0)),
        &[],
        &models,
        threads,
        false,
    )?;
    report_checks("post", &ran.checks);
    check_gate(
        &ran,
        args.force,
        "camcraft job with a job file and no --out, or open it in the app",
    )?;

    let op = ran
        .result
        .operations
        .first()
        .ok_or("the job produced no operation")?;
    let out = &args.out;
    let name = out
        .file_stem()
        .map_or_else(|| "camcraft".into(), |s| s.to_string_lossy().to_string());
    let (text, report) = program(op, args.wcs, &profile, &name)?;
    write_atomically(out, &text)?;
    report_program(&Program {
        path: out.clone(),
        text,
        op: op.name.clone(),
        profile: profile.name.clone(),
        report,
        output: "post".into(),
        setup: "finish".into(),
    });
    Ok(ran.warnings.len() + ran.checks.failures().count())
}

/// The finishing operation that `post` describes with flags.
fn finish_spec(args: &PostArgs) -> Fallible<FinishSpec> {
    let mut strategy = args.strategy.spec()?;
    if let StrategySpec::Parallel { angle } = &mut strategy {
        *angle = args.angle;
    }
    Ok(FinishSpec {
        strategy,
        tool: match args.tool {
            ToolArg::Ball => ToolKind::Ball,
            ToolArg::Flat => ToolKind::Flat,
            ToolArg::Bullnose => ToolKind::Bullnose,
        },
        corner: args.corner,
        diameter: args.diameter,
        stepover: args.stepover,
        stepdown: args.stepdown,
        tolerance: args.tolerance,
        stock_radial: args.stock_radial,
        stock_axial: args.stock_axial,
        max_cut_step: args.max_cut_step,
        clearance: args.clearance,
        feed: args.feed,
        wcs: args.wcs,
        rpm: args.rpm,
        number: args.tool_number,
    })
}
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    /// Every strategy `--strategy` offers is the 3D finishing strategy a job
    /// file calls by the same name: kept to a boundary, and cutting to size.
    #[test]
    fn every_strategy_flag_is_a_finishing_strategy() {
        for arg in StrategyArg::value_variants() {
            let spec = arg.spec().unwrap();
            assert_eq!(spec.name(), arg.to_possible_value().unwrap().get_name());
            assert!(spec.uses().boundary);
            assert_eq!(spec.default_stock_to_leave().radial, 0.0);
        }
    }

    /// `--strategy`'s help lists the strategies reviewed first, the 3D
    /// spiral and contour today, and marks each of the rest, every one of
    /// which it still takes.
    #[test]
    fn the_strategy_flag_lists_the_reviewed_first() {
        let listed: Vec<(String, bool)> = StrategyArg::value_variants()
            .iter()
            .map(|a| {
                let v = a.to_possible_value().unwrap();
                let marked = v
                    .get_help()
                    .unwrap()
                    .to_string()
                    .ends_with(camcraft_core::job::NOT_REVIEWED);
                assert_eq!(marked, !a.spec().unwrap().reviewed(), "{}", v.get_name());
                (v.get_name().to_string(), marked)
            })
            .collect();
        assert_eq!(listed.len(), 10);
        let reviewed: Vec<&str> = listed
            .iter()
            .take_while(|(_, marked)| !*marked)
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(reviewed, ["3d-spiral", "contour"]);
        assert!(
            listed
                .iter()
                .skip(reviewed.len())
                .all(|(_, marked)| *marked),
            "{listed:?}"
        );
        for (name, _) in &listed {
            let taken = <StrategyArg as ValueEnum>::from_str(name, false);
            assert!(taken.is_ok_and(|a| a.spec().is_ok()), "{name}");
        }
    }
}
