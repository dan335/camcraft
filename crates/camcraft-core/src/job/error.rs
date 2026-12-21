//! Why a job cannot be run as written.

use super::{JOB_VERSION, MOST_COPIES, ToolFieldError};
use crate::setup::frame::BadOrientation;

/// A job that cannot be run as written.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum JobError {
    /// The file is a format this build does not read.
    #[error("job format {0} is not this build's ({JOB_VERSION})")]
    UnsupportedVersion(u32),
    /// The file is a format newer than any this build reads.
    #[error(
        "the job is format {file}, newer than this build's, format {build}: it was saved by a \
         later camcraft; open it with a newer camcraft"
    )]
    NewerVersion {
        /// The file's format.
        file: u32,
        /// The newest this build reads.
        build: u32,
    },
    /// A file of an older format could not be read as the next.
    #[error("the job is format {from}, and could not be read from format {at} as the next: {why}")]
    Migration {
        /// The file's format.
        from: u32,
        /// The format the step that failed reads.
        at: u32,
        /// Why.
        why: String,
    },
    /// Something was left without a name.
    #[error("a {what} has no name")]
    NoName {
        /// What kind of thing.
        what: &'static str,
    },
    /// Two things of one kind share a name, so a reference to it is ambiguous.
    #[error("there are two {what}s called '{name}'")]
    DuplicateName {
        /// What kind of thing.
        what: &'static str,
        /// The name.
        name: String,
    },
    /// A setup or a stock names a model the job does not have.
    #[error("{owner} uses model '{model}', which is not in the job")]
    UnknownModel {
        /// Who asked for it.
        owner: String,
        /// Which model.
        model: String,
    },
    /// A model is not one of a file, a box or a shape, or is more than one,
    /// or its box or shape cannot be made.
    #[error("model '{model}' {why}")]
    ModelSource {
        /// Which model.
        model: String,
        /// What is wrong with it.
        why: String,
    },
    /// A machine is named that the job does not have.
    #[error("{owner} is cut on machine '{machine}', which is not in the job")]
    UnknownMachine {
        /// Who named it: an NC program, or a run.
        owner: String,
        /// Which machine.
        machine: String,
    },
    /// An NC program writes a setup the job does not have.
    #[error("NC program '{output}' writes setup '{setup}', which is not in the job")]
    UnknownOutputSetup {
        /// Which NC program.
        output: String,
        /// Which setup.
        setup: String,
    },
    /// An NC program lists a setup twice.
    #[error("NC program '{output}' writes setup '{setup}' twice")]
    SetupTwice {
        /// Which NC program.
        output: String,
        /// Which setup.
        setup: String,
    },
    /// An NC program writes an operation its setup does not have, or names
    /// one twice.
    #[error(
        "NC program '{output}' writes operation '{operation}' of setup '{setup}', which the \
         setup does not have, or names it twice"
    )]
    UnknownOutputOperation {
        /// Which NC program.
        output: String,
        /// Which setup.
        setup: String,
        /// Which operation.
        operation: String,
    },
    /// A file name an NC program gives a setup that is not one as it is.
    #[error(
        "NC program '{output}' names setup '{setup}''s files '{file}': a file name is letters, \
         digits, - and _ only"
    )]
    BadFileName {
        /// Which NC program.
        output: String,
        /// Which setup.
        setup: String,
        /// The name.
        file: String,
    },
    /// Two setups' files named alike in one folder.
    #[error("{first} and {second} name their files '{file}' in the same folder")]
    SameFileName {
        /// The name, as a file system that ignores case sees it.
        file: String,
        /// The first that names it.
        first: String,
        /// The second.
        second: String,
    },
    /// A machine's spindle nose has a segment that is not physically meaningful.
    #[error("machine '{machine}': nose segment {segment} needs positive diameters and a length")]
    BadNose {
        /// Which machine.
        machine: String,
        /// Which segment, from one.
        segment: usize,
    },
    /// A machine's fastest feed is not above zero.
    #[error("machine '{0}': its fastest feed must be above zero")]
    BadFastestFeed(String),
    /// A machine's spindle has a figure no spindle can have.
    #[error("machine '{machine}': {fault}")]
    BadSpindle {
        /// Which machine.
        machine: String,
        /// Which figure.
        fault: super::SpindleFault,
    },
    /// A machine's motion has a figure no machine can have.
    #[error("machine '{machine}': {fault}")]
    BadMotion {
        /// Which machine.
        machine: String,
        /// Which figure.
        fault: super::MotionFault,
    },
    /// A stock's material says something that cannot be.
    #[error("stock '{stock}': {why}")]
    BadMaterial {
        /// Which stock.
        stock: String,
        /// What is wrong with it.
        why: &'static str,
    },
    /// A setup starts from stocks that say they are made of different
    /// things, where its chips are read against one material.
    #[error(
        "setup '{setup}' starts from stocks '{first}' and '{second}', which are made of different \
         materials; a setup's stocks are one material"
    )]
    MixedMaterials {
        /// Which setup.
        setup: String,
        /// The first of its stocks.
        first: String,
        /// One that differs from it.
        second: String,
    },
    /// Two stocks of one layout share a name.
    #[error("layout '{layout}' has two stocks called '{name}': give each a name of its own")]
    DuplicateStock {
        /// The layout.
        layout: String,
        /// The name.
        name: String,
    },
    /// A setup holds no layout.
    #[error("setup '{0}' holds no layout: choose the layout it cuts")]
    NoLayout(String),
    /// A setup holds a layout the job does not have.
    #[error("setup '{setup}' holds layout '{layout}', which is not in the job")]
    UnknownLayout {
        /// Which setup.
        setup: String,
        /// Which layout.
        layout: String,
    },
    /// A setup or a stock names a model that is not a part of the layout it
    /// is of.
    #[error("{owner} names model '{model}', which is not in layout '{layout}'")]
    NotAPart {
        /// What names it: a setup or a stock.
        owner: String,
        /// The model.
        model: String,
        /// The layout.
        layout: String,
    },
    /// A layout has one model as a part twice, and a sheet arranges one of
    /// them: the sheet lays as many copies as its part asks for.
    #[error(
        "layout '{layout}' has model '{model}' twice, and a sheet lays it: a model a sheet \
         arranges is in its layout once; give its part on the sheet more copies"
    )]
    RepeatedPart {
        /// The layout.
        layout: String,
        /// The model.
        model: String,
    },
    /// A part names a sheet its layout does not have.
    #[error(
        "model '{model}' of layout '{layout}' is on sheet '{sheet}', which is not a stock of the \
         layout that arranges its models"
    )]
    UnknownSheet {
        /// The layout.
        layout: String,
        /// The part's model.
        model: String,
        /// The sheet it names.
        sheet: String,
    },
    /// A part on no sheet says how many copies or which turns, which only a
    /// sheet lays.
    #[error(
        "model '{model}' of layout '{layout}' is on no sheet, and says its copies or turns, \
         which only a sheet lays: put it on a sheet, or take them out"
    )]
    OffSheet {
        /// The layout.
        layout: String,
        /// The part's model.
        model: String,
    },
    /// A setup starts from a setup the job does not have.
    #[error(
        "setup '{setup}' starts from setup '{from}', which is not in the job: name one of the \
         job's setups, or start it from fresh blocks"
    )]
    UnknownStart {
        /// The setup that names it.
        setup: String,
        /// The name it gives.
        from: String,
    },
    /// Setups start from each other round a loop, or one from itself, so none
    /// of them has material to start from.
    #[error("{}", start_loop(.setups))]
    StartLoop {
        /// The setups round the loop, each starting from the next, the last
        /// the first again: `["a", "b", "a"]`, or `["a", "a"]` for one that
        /// starts from itself.
        setups: Vec<String>,
    },
    /// A setup starts from a setup that holds another layout than it does.
    #[error(
        "setup '{setup}' starts from what setup '{from}' left, and the two do not hold the same \
         layouts, each as many times: a setup can start only from what was cut out of its own \
         layouts' blocks, each place from the place of the same layout; give them the same \
         places, or start '{setup}' from fresh blocks"
    )]
    StartOtherLayout {
        /// The setup that starts from the other.
        setup: String,
        /// The setup it starts from.
        from: String,
    },
    /// A setup starts from a setup that has nothing to generate: none of its
    /// operations is turned on. Not a fault of the job, which stands: only
    /// the setup that starts from it cannot be generated until one is.
    #[error(
        "setup '{setup}' starts from what setup '{from}' left, but '{from}' has nothing to \
         generate, as none of its operations is turned on, so there is nothing to start from; \
         turn one of them on, or start '{setup}' from fresh blocks"
    )]
    StartHasNothing {
        /// The setup that starts from the other.
        setup: String,
        /// The setup it starts from, by a chain or itself, that has nothing
        /// to generate.
        from: String,
    },
    /// A setup located on dowel pins cannot be ([decision 0125]).
    ///
    /// [decision 0125]: ../../../../docs/decisions/0125-locating-a-block-turned-over.md
    #[error("setup '{setup}' cannot be located on pins: {why}")]
    Pins {
        /// The setup.
        setup: String,
        /// Why not, and what to change.
        why: String,
    },
    /// An operation that bores pin holes cannot bore them as it says.
    #[error("operation '{op}' cannot bore pin holes: {why}")]
    PinHoles {
        /// The operation, as `setup/operation`.
        op: String,
        /// Why not, and what to change.
        why: String,
    },
    /// A fixture of a setup has no name, so nothing can say which it is.
    #[error(
        "a fixture of setup '{setup}' has no name: give it one, so that what is said of it \
         can say which fixture it means"
    )]
    FixtureNoName {
        /// The setup.
        setup: String,
    },
    /// Two fixtures of a setup share a name.
    #[error("setup '{setup}' has two fixtures called '{name}': give each a name of its own")]
    DuplicateFixture {
        /// The setup.
        setup: String,
        /// The name.
        name: String,
    },
    /// A fixture's top is measured from the selection, which only an
    /// operation has.
    #[error(
        "fixture '{fixture}' of setup '{setup}' stands as high as the selection, which only an \
         operation has: measure its top from the stock or the models, or give it as a height \
         from the work zero (absolute)"
    )]
    FixtureTopFromSelection {
        /// The setup.
        setup: String,
        /// The fixture.
        fixture: String,
    },
    /// A setup machines no model.
    #[error("setup '{0}' has no model: its layout has none, or it machines none of them")]
    NoModels(String),
    /// A setup has no stock.
    #[error("setup '{0}' has no stock: its layout has none")]
    NoStock(String),
    /// The job has no setups.
    #[error("job has no setups")]
    NoSetups,
    /// A setup would do nothing.
    #[error("setup '{0}' has no operations")]
    NoOperations(String),
    /// A setup's axes are not square to each other.
    #[error("setup '{setup}': {source}")]
    BadOrientation {
        /// Which setup.
        setup: String,
        /// Why.
        source: BadOrientation,
    },
    /// An operation's tool cannot do what the operation asks of it.
    #[error("operation '{op}' cannot use tool '{tool}': {why}")]
    WrongTool {
        /// Which operation, as `setup/operation`.
        op: String,
        /// The tool.
        tool: String,
        /// Why not.
        why: String,
    },
    /// An operation's height is measured from something it cannot be.
    #[error("operation '{op}': {why}")]
    BadHeight {
        /// Which operation, as `setup/operation`.
        op: String,
        /// Why not.
        why: &'static str,
    },
    /// An operation has no tool yet.
    #[error("operation '{op}' has no tool")]
    NoTool {
        /// Which operation, as `setup/operation`.
        op: String,
    },
    /// An operation's strategy cuts in levels, and it has no stepdown.
    #[error("operation '{op}' cuts in levels, and has no stepdown")]
    NoStepdown {
        /// Which operation, as `setup/operation`.
        op: String,
    },
    /// An operation named a tool the job does not have.
    #[error("operation '{op}' uses tool '{tool}', which is not in the job's tools")]
    UnknownTool {
        /// Which operation, as `setup/operation`.
        op: String,
        /// Which tool it asked for.
        tool: String,
    },
    /// A setting's formula could not be worked out.
    #[error("{of}: {setting}'s expression cannot be worked out: {message}")]
    BadExpression {
        /// Whose formula: "operation 'setup/operation'", "stock 'block'".
        of: String,
        /// The setting, by its place (`passes.stepover`).
        setting: String,
        /// Why.
        message: String,
    },
    /// A value was outside its usable range.
    #[error("{field} must be {range}, got {value}")]
    BadValue {
        /// Which field.
        field: String,
        /// What it was.
        value: f64,
        /// What it must be: finite and greater than zero, say.
        range: &'static str,
    },
    /// A choice the operation's strategy does not offer.
    #[error("{field} is '{value}', which {strategy} does not offer")]
    NotOffered {
        /// Which field.
        field: String,
        /// What it was given.
        value: &'static str,
        /// The strategy, as a job file names it.
        strategy: &'static str,
    },
    /// A work offset outside the usual range.
    #[error("{owner}: work offset {wcs} is not in the range 54..=59")]
    BadWorkOffset {
        /// Whose: an NC program's setup.
        owner: String,
        /// The offset.
        wcs: u8,
    },
    /// A tool field that is not physically meaningful.
    #[error("tool '{name}', {source}")]
    BadToolField {
        /// Which tool.
        name: String,
        /// What is wrong.
        source: ToolFieldError,
    },
    /// A pick names a model that is not a part of the setup's layout.
    #[error(
        "{owner} was picked on model '{model}', which is not in the layout setup '{setup}' \
         holds"
    )]
    PickedFromOtherModel {
        /// Which setup.
        setup: String,
        /// What it was picked for.
        owner: String,
        /// The model it names.
        model: String,
    },
    /// A pick's point is not a point.
    #[error("{owner}: a picked point is not finite: {at:?}")]
    BadPick {
        /// What it was picked for.
        owner: String,
        /// The point.
        at: [f64; 3],
    },
    /// A surface group with no faces machines or avoids nothing, and is
    /// surely a group still being made.
    #[error("operation '{op}': surface group {group} has no faces")]
    EmptyGroup {
        /// Which operation, as `setup/operation`.
        op: String,
        /// Which group, from one.
        group: usize,
    },
    /// The model is avoided and no group is machined: there is nothing to
    /// cut.
    #[error(
        "operation '{op}': the model is avoided and no surface group is machined, so there is \
         nothing to cut"
    )]
    NothingToMachine {
        /// Which operation, as `setup/operation`.
        op: String,
    },
    /// A part a sheet arranges is repeated as well: the sheet lays its
    /// copies itself.
    #[error(
        "layout '{layout}' repeats model '{model}', which stock '{stock}' arranges: a sheet lays \
         its own copies; give the model more copies on the sheet, or take it off the sheet to \
         repeat it"
    )]
    RepeatOnSheet {
        /// The layout.
        layout: String,
        /// The model.
        model: String,
        /// The sheet.
        stock: String,
    },
    /// A part repeated no times across or down, or more than
    /// [`MOST_COPIES`] times in all.
    #[error(
        "layout '{layout}' repeats model '{model}' {across} across and {down} down: each is at \
         least 1, and together at most {} copies",
        MOST_COPIES
    )]
    RepeatCopies {
        /// The layout.
        layout: String,
        /// The model.
        model: String,
        /// Copies along X.
        across: u32,
        /// Rows along Y.
        down: u32,
    },
    /// A sheet asks for no copy of a part, or for more than a sheet lays.
    #[error(
        "stock '{stock}' asks for {copies} copies of '{model}': a model is from 1 to {} copies",
        MOST_COPIES
    )]
    Copies {
        /// The sheet.
        stock: String,
        /// The model.
        model: String,
        /// How many it asks for.
        copies: u32,
    },
    /// A setup's work zero is picked on a model it stands more than once,
    /// laid by a sheet or at several places: the pick is on every copy, so
    /// it is no one place, and which copy is first is no reason to choose
    /// it.
    #[error(
        "setup '{setup}': the work zero is picked on '{model}', which {how} it, so it is no one \
         place: pick it on the stock, or on a model that stands once"
    )]
    ZeroOnCopies {
        /// The setup.
        setup: String,
        /// The model.
        model: String,
        /// How many copies the setup stands.
        copies: u32,
        /// How they come to stand, as a sentence says it: `stock 'sheet'
        /// lays 6 copies of`, or `the setup's places stand 2 copies of`.
        how: String,
    },
    /// A Morph's curves are picked on a model its setup stands more than
    /// once: a Morph lays its passes between two curves, and picked on
    /// several copies they are two on each.
    #[error(
        "operation '{op}': Morph cannot yet morph across copies, and its curves are picked on \
         '{model}', which {how} it: give the model one copy, or make each copy a model of its \
         own with a Morph of its own"
    )]
    MorphOnCopies {
        /// Which operation, as `setup/operation`.
        op: String,
        /// The model.
        model: String,
        /// How many copies the setup stands.
        copies: u32,
        /// How they come to stand, as [`JobError::ZeroOnCopies`] says it.
        how: String,
    },
    /// A part a sheet arranges has a position of its own, which would do
    /// nothing: the sheet places it. Refused rather than not read, so that
    /// no number in a job is one that does nothing.
    #[error(
        "model '{model}' has a position, {position:?}, which does nothing: sheet '{stock}' \
         places it; its position must be zero"
    )]
    PlacedBySheet {
        /// The part's model.
        model: String,
        /// Its position.
        position: [f64; 3],
        /// The sheet that arranges it.
        stock: String,
    },
    /// Two different tools the job uses share one tool number. The machine would
    /// load one cutter and run the other's program.
    #[error(
        "tools '{first}' and '{second}' are both T{number}; the machine would load one \
         and cut with the other's program"
    )]
    DuplicateToolNumber {
        /// The number.
        number: u32,
        /// One tool.
        first: String,
        /// The other.
        second: String,
    },
    /// Two different tools the NC programs on one machine write share one
    /// number as that machine numbers them ([`crate::job::Job::tool_number_on`]).
    #[error(
        "on machine '{machine}', tools '{first}' and '{second}' are both T{number}; the \
         machine would load one and cut with the other's program"
    )]
    DuplicateToolNumberOn {
        /// The machine.
        machine: String,
        /// The number.
        number: u32,
        /// One tool.
        first: String,
        /// The other.
        second: String,
    },
    /// A machine's tool numbers name a tool the job does not have.
    #[error("machine '{machine}' gives tool '{tool}' a number, and the job has no such tool")]
    UnknownNumberedTool {
        /// The machine.
        machine: String,
        /// The tool it names.
        tool: String,
    },
    /// A machine's tool numbers give a tool the number nought.
    #[error(
        "machine '{machine}' gives tool '{tool}' the number 0: tool numbers start at 1, T0 is no \
         tool"
    )]
    ZeroToolNumberOn {
        /// The machine.
        machine: String,
        /// The tool.
        tool: String,
    },
}

/// What [`JobError::StartLoop`] says of the loop `setups`, each starting from
/// the next and the last the first again.
fn start_loop(setups: &[String]) -> String {
    match setups {
        [one, again] if one == again => format!(
            "setup '{one}' starts from itself, so it has no stock to start from; start it \
             from fresh blocks"
        ),
        [first, rest @ ..] => {
            let rest: Vec<String> = rest.iter().map(|s| format!("'{s}'")).collect();
            format!(
                "setup '{first}' starts from {}: they start from each other round a loop, so \
                 none of them has stock to start from; start one of them from fresh blocks",
                rest.join(", which starts from ")
            )
        }
        [] => "setups start from each other round a loop".to_string(),
    }
}
