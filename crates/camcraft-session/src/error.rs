//! What stops a session before it produces anything.

use camcraft_core::arrange::ArrangeError;
use camcraft_core::job::JobError;
use camcraft_core::run::RunError;
use camcraft_core::setup::PrepareError;
use camcraft_import::step::StepError;
use camcraft_import::stl::ImportError;
use camcraft_post::op::LowerError;
use camcraft_post::profile::ProfileError;
use camcraft_post::render::RenderError;

/// Something that stopped a session before it produced anything.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// An STL file was given without saying what its numbers mean.
    #[error(
        "an STL file carries no units: say whether it is in millimetres or inches. \
         Guessing would make an inch part 25.4 times too small."
    )]
    StlNeedsUnits,
    /// The caller stated units that contradict what a STEP file declares.
    #[error(
        "{said} was given, but the file is in {file}. A STEP file states its own \
         units; check this is the right file."
    )]
    UnitsDisagree {
        /// What the caller said, as a label.
        said: &'static str,
        /// What the file declares.
        file: String,
    },
    /// One body was asked for of an STL file, which has none: only a STEP
    /// file holds bodies.
    #[error("an STL file holds no bodies to choose one of: leave body out")]
    NoBodies,
    /// Body 0 was asked for: a file's bodies are counted from one.
    #[error("a file's bodies are counted from 1: there is no body 0")]
    BodyNought,
    /// Not a format this can read.
    #[error("{0}: not a model this can read; expected .stl, .step or .stp")]
    UnknownFormat(String),
    /// The STL could not be read.
    #[error(transparent)]
    Stl(#[from] ImportError),
    /// The STEP file could not be read or did not check out.
    #[error(transparent)]
    Step(#[from] StepError),
    /// The job's tolerance is finer than the STEP file can be read to: finer
    /// than its own geometry holds, or than the kernel meshes one of its faces.
    #[error("{source}. It reads at a machining tolerance of {least} mm or coarser")]
    TooFine {
        /// What the import said.
        source: StepError,
        /// The finest machining tolerance that reads it, rounded up, in millimetres.
        least: f64,
    },
    /// The model had nothing in it.
    #[error("model has no geometry")]
    EmptyModel,
    /// The model could not be placed where the job says.
    #[error("the model cannot be placed there: {0}")]
    Placement(#[from] camcraft_geom::mesh::MeshError),
    /// What a file says is not known where it was asked: it has not been
    /// read, as a model not loaded yet, or could not be.
    #[error("what {path} says is not known: it has not been read")]
    NotRead {
        /// Which file.
        path: String,
    },
    /// The job file could not be read.
    #[error("cannot read job {path}: {source}")]
    JobIo {
        /// Which file.
        path: String,
        /// Why.
        source: std::io::Error,
    },
    /// The job file was not valid TOML for a job.
    #[error("job {path} is not valid: {source}")]
    JobParse {
        /// Which file.
        path: String,
        /// Why.
        source: toml::de::Error,
    },
    /// An operation in the job file has a setting of one of its sections, such as
    /// `passes`, written directly in it: in the file format this build refuses,
    /// or simply in the wrong place.
    #[error(
        "job {path} is not valid: `{key}` belongs under `[{section}]` in its operation ({source})"
    )]
    JobMisplaced {
        /// Which file.
        path: String,
        /// The setting.
        key: String,
        /// The section it belongs in.
        section: &'static str,
        /// What the parser said.
        source: Box<toml::de::Error>,
    },
    /// The job could not be written.
    #[error("cannot write job {path}: {source}")]
    JobWrite {
        /// Which file.
        path: String,
        /// Why.
        source: std::io::Error,
    },
    /// The job could not be put into words.
    #[error("cannot write the job: {0}")]
    JobSerialize(#[from] toml::ser::Error),
    /// A job's model file is not where the job says.
    #[error("model '{name}' is not at {path}")]
    ModelMissing {
        /// The model's name in the job.
        name: String,
        /// Where it was looked for.
        path: String,
    },
    /// A job's model could not be loaded.
    #[error("model '{name}': {source}")]
    InModel {
        /// The model's name in the job.
        name: String,
        /// Why.
        source: Box<SessionError>,
    },
    /// A sheet a setup uses could not be arranged.
    #[error("stock '{stock}' cannot be arranged: {source}")]
    Arrange {
        /// The sheet.
        stock: String,
        /// Why not.
        source: ArrangeError,
    },
    /// A setup's models and stock could not be laid out.
    #[error(transparent)]
    Prepare(#[from] PrepareError),
    /// The job described something that cannot be run.
    #[error(transparent)]
    Job(#[from] JobError),
    /// The engine could not run the job.
    #[error(transparent)]
    Run(#[from] RunError),
    /// The machine profile could not be loaded.
    #[error(transparent)]
    Profile(#[from] ProfileError),
    /// A path could not be lowered to instructions.
    #[error(transparent)]
    Lower(#[from] LowerError),
    /// Instructions could not be written for a profile.
    #[error(transparent)]
    Render(#[from] RenderError),
    /// Something went wrong posting one setup.
    #[error("setup '{setup}': {source}")]
    InSetup {
        /// The setup's name.
        setup: String,
        /// Why.
        source: Box<SessionError>,
    },
    /// Something went wrong posting one NC program.
    #[error("NC program '{output}': {source}")]
    InOutput {
        /// The NC program's name.
        output: String,
        /// Why.
        source: Box<SessionError>,
    },
    /// A program, or the folder for it, could not be written.
    #[error("cannot write {path}: {source}")]
    ProgramWrite {
        /// Which file or folder.
        path: String,
        /// Why.
        source: std::io::Error,
    },
    /// Two programs of one posting would be written to the same file: their
    /// names differ only in what a file name cannot hold, or in case.
    #[error("{first} and {second} would both be written to {path}: rename one")]
    SameProgram {
        /// The file.
        path: String,
        /// The one written first.
        first: String,
        /// The one that would replace it.
        second: String,
    },
    /// Files where a posting's programs go are not the job's own, and
    /// nothing said to replace them: nothing was written
    /// ([`crate::Posting::files_in_the_way`]).
    #[error(
        "nothing was written, because {} in the way: {}",
        if .0.len() == 1 { "a file is" } else { "files are" },
        .0.iter().map(crate::InTheWay::said).collect::<Vec<_>>().join("; ")
    )]
    InTheWay(Vec<crate::InTheWay>),
    /// An NC program writes a setup that has not been generated for its
    /// machine.
    #[error("setup '{setup}' has not been generated {machine} for NC program '{output}'")]
    NotGenerated {
        /// The NC program.
        output: String,
        /// The setup.
        setup: String,
        /// For which machine, as it is said: "for machine 'router'", "for no
        /// machine".
        machine: String,
    },
    /// There is no NC program of that name.
    #[error("the job has no NC program called '{0}'")]
    NoOutput(String),
    /// An NC program named for a setup it does not write.
    #[error("NC program '{output}' does not write setup '{setup}'")]
    NotWritten {
        /// The NC program.
        output: String,
        /// The setup.
        setup: String,
    },
    /// A program cannot be resumed where it was asked to
    /// ([`crate::resume`]).
    #[error("cannot resume {what}: {why}")]
    CannotResume {
        /// What was asked, as it is said: "operation 'rough' of setup
        /// 'top' at move 12".
        what: String,
        /// Why, in a sentence.
        why: String,
    },
    /// The job did not verify, and nobody insisted.
    #[error("verification failed")]
    Refused,
    /// A setup asked to be posted as one program with a profile that has no
    /// safe retract, which the tool is taken clear of everything by between
    /// two operations.
    #[error(
        "profile {profile} has no safe retract to take the tool clear between two operations: \
         post the setup one program per operation, or give the profile a safe_retract"
    )]
    NoSafeRetract {
        /// The profile's name.
        profile: String,
    },
    /// A program of operations with more than one tool asked of a profile
    /// that cannot change tools inside a program: its control has no tool
    /// change, or stops for the operator with nothing to zero the next tool.
    #[error(
        "program {name} would cut with {tools}, and post {profile} cannot change tools inside \
         a program: write one file for each tool, or one for each operation"
    )]
    NoToolChange {
        /// The program.
        name: String,
        /// The profile's name.
        profile: String,
        /// Its tools, `T1, T3`.
        tools: String,
    },
    /// A program, read back as a controller would, does not cut the path it
    /// was posted from: the post wrote something else.
    #[error("program {name} does not read back to its path: {problem}")]
    ReadsBackWrong {
        /// The program.
        name: String,
        /// The first thing found wrong.
        problem: camcraft_post::readback::Problem,
    },
}

impl SessionError {
    /// Whether this is a run being stopped ([`RunError::is_stopped`]), not
    /// anything gone wrong.
    pub fn is_stopped(&self) -> bool {
        matches!(self, SessionError::Run(e) if e.is_stopped())
    }
}
