//! The defaults of this build's job format, held to the record of them.
//!
//! What a job file means is what it says and, for every setting it leaves
//! out, the default its format gives it. So the defaults are part of the
//! format ([`super::migrate`]): `crates/camcraft-core/job-defaults/version-N.txt`
//! records format N's, and the test here fails the moment the code's differ
//! from the record of [`JOB_VERSION`]'s.
//!
//! The record is what small files read as, written out whole. Each probe is
//! the least a file of one kind of thing may say, and it is read by the job
//! format's own code and printed with `{:#?}`. A derived `Debug` prints every
//! field there is, so nothing a file may leave out is passed over, whatever
//! serde would skip writing; a setting added anywhere a probe reaches, or a
//! default changed, changes the record. What a probe cannot reach by itself
//! is reached by one of its own: a table a file may give empty (`passes = {}`,
//! `leads = {}`), each variant of every enum that carries settings, each
//! strategy. The strategies, and the variants of the enums that carry
//! settings, are listed by serde itself, from the error it gives for a name
//! it does not know, so a new one cannot go unprobed: a strategy is probed
//! by its name alone, and any other variant without a probe fails the test.
//! Beside each probe are the keys the file may give, also listed by serde,
//! and the names every enum takes: a key or a name renamed is a change to
//! the format too, which an old file is refused over.
//!
//! What the record cannot hold is a default that is not a value: a setting
//! left out as `None` and worked out from the tool, the strategy or another
//! setting when the operation runs (`linking.ramp_feed`, 60% of the cutting
//! feed). The record holds the `None`; the rule that turns it into a number
//! is code (`job/linking.rs`, `job/passes.rs`, `job/uses.rs`), and is not
//! held here. Decision 0047 lists them.

use std::fmt::Debug;
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::de::IntoDeserializer;
use serde::de::value::{Error as ValueError, MapDeserializer};

use super::{
    Boundary, Compensation, Containment, ContourOrder, Coolant, CutDirection, Entry, FaceDirection,
    FeedOptimization, Finishing, FixtureDef, FixturePlace, FixtureShape, Height, HeightRef,
    Heights, Holder, HolderClearance, HolderMode, JOB_VERSION, Job, Leads, LengthUnit, Linking,
    Machine, MachiningBoundary, ModelDef, ModelSurfaces, Motion, Operation, Outline, PassOrder,
    Passes, Place, Preset, ProfileSide, ProjectDirection, RadialDirection, Retraction, Seat,
    Selection, Snap, SpindleDirection, StockSpec, StockToLeave, StrategySpec, SurfaceAction,
    SurfaceGroup, Surfaces, TabShape, Tabs, ThreadHand, ToolKind, ToolMaterial, ToolSpec,
    Transform,
};
use crate::arrange::{Corner, Direction};
use crate::job::{Along, BoxOf, Files, NcProgram, Origin, OutputSetup};
use crate::setup::frame::Axis;

/// Set, the test records the code's defaults for this build's format instead
/// of holding them to the record.
const RECORD: &str = "CAMCRAFT_RECORD_DEFAULTS";

/// A key no file has, to have serde list the ones it does.
const NO_SUCH_KEY: &str = "no_such_setting_9f3";

/// A name no enum has, to have serde list the ones it does.
const NO_SUCH_NAME: &str = "no-such-name-9f3";

/// Where format `version`'s defaults are recorded.
fn record_of(version: u32) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("job-defaults")
        .join(format!("version-{version}.txt"))
}

/// The record being written: its text, and how many keys its probes say a
/// file may leave out.
#[derive(Default)]
struct Record {
    text: String,
    may_leave_out: usize,
    /// The kinds of thing whose keys are counted already: a kind probed
    /// twice, as linking is, is counted once.
    counted: std::collections::BTreeSet<String>,
}

impl Record {
    /// What the file `text` reads as, a `T`, recorded under `title` with the
    /// keys a `T` may have. Every key it may have and `text` does not give is
    /// one a file may leave out.
    fn probe<T: DeserializeOwned + Debug>(&mut self, title: &str, text: &str) -> T {
        self.probe_as(std::any::type_name::<T>(), title, text)
    }

    /// [`Record::probe`], of a `kind` of `T`: one of its variants.
    fn probe_as<T: DeserializeOwned + Debug>(&mut self, kind: &str, title: &str, text: &str) -> T {
        let read: T = toml::from_str(text)
            .unwrap_or_else(|e| panic!("probe '{title}' does not read: {e}\n{text}"));
        let keys = keys_of::<T>(text);
        self.counted(kind, title, text, &keys, &format!("{read:#?}"));
        read
    }

    /// `debug`, what `text` reads as, a `kind`, recorded under `title`, with
    /// `keys`, the keys it may have.
    fn counted(&mut self, kind: &str, title: &str, text: &str, keys: &[String], debug: &str) {
        let given: Vec<&str> = text
            .lines()
            .filter_map(|l| l.split_once('=').map(|(k, _)| k.trim()))
            .collect();
        if self.counted.insert(kind.to_string()) {
            self.may_leave_out += keys.iter().filter(|k| !given.contains(&k.as_str())).count();
        }
        let shown = if text.is_empty() { "(nothing)" } else { text };
        self.text += &format!(
            "## {title}\n\nThe file:\n\n{}\n\nIts keys: {}\n\nReads as:\n\n{debug}\n\n",
            indent(shown),
            if keys.is_empty() {
                "(none)".to_string()
            } else {
                keys.join(", ")
            },
        );
    }

    /// The names enum `name` takes, `names`.
    fn names(&mut self, name: &str, names: &[String]) {
        self.text += &format!("- {name}: {}\n", names.join(", "));
    }
}

fn indent(text: &str) -> String {
    text.lines()
        .map(|l| format!("    {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The names in backticks after "expected" in serde's message `message`:
/// what it would have taken in place of the one it did not know.
pub(super) fn expected(message: &str) -> Vec<String> {
    let Some((_, list)) = message.split_once("expected") else {
        return Vec::new();
    };
    list.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The fields a struct's pretty `Debug`, `debug`, shows at its top level.
fn fields_of(debug: &str) -> Vec<String> {
    debug
        .lines()
        .filter_map(|l| l.strip_prefix("    "))
        .filter(|l| !l.starts_with(' '))
        .filter_map(|l| l.split_once(':').map(|(k, _)| k.to_string()))
        .collect()
}

/// The keys a `T` may have, as serde lists them when given one it does not
/// know alongside file `text`.
fn keys_of<T: DeserializeOwned + Debug>(text: &str) -> Vec<String> {
    match toml::from_str::<T>(&format!("{text}\n{NO_SUCH_KEY} = 0\n")) {
        Ok(read) => panic!("a key no file has was read: {read:?}"),
        Err(e) => expected(e.message()),
    }
}

/// The names an enum `T` written as a name takes.
fn names_of<T: DeserializeOwned + Debug>() -> Vec<String> {
    let name: serde::de::value::StrDeserializer<'_, ValueError> = NO_SUCH_NAME.into_deserializer();
    match T::deserialize(name) {
        Ok(read) => panic!("a name no enum has was read: {read:?}"),
        Err(e) => expected(&e.to_string()),
    }
}

/// The variants of an enum `T` written as a table that names its variant
/// under `tag`.
fn tagged_by<T: DeserializeOwned + Debug>(tag: &str) -> Vec<String> {
    let only = std::iter::once((tag, NO_SUCH_NAME));
    match T::deserialize(MapDeserializer::<_, ValueError>::new(only)) {
        Ok(read) => panic!("a variant no enum has was read: {read:?}"),
        Err(e) => expected(&e.to_string()),
    }
}

/// Every strategy's name in a job file, in serde's order.
pub(super) fn strategy_names() -> Vec<String> {
    tagged_by::<StrategySpec>("strategy")
}

/// A probe for each variant of an enum tagged by `tag`, each `(variant,
/// file)`; the test fails for a variant serde lists with no probe here, or
/// a probe for one it does not.
fn every_variant<T: DeserializeOwned + Debug>(
    record: &mut Record,
    what: &str,
    tag: &str,
    probes: &[(&str, &str)],
) {
    let variants = tagged_by::<T>(tag);
    let probed: Vec<String> = probes.iter().map(|(v, _)| (*v).to_string()).collect();
    assert_eq!(
        probed, variants,
        "every {what} serde reads needs a probe of the defaults, in serde's order: add one \
         for each new {what} to job/defaults.rs"
    );
    for (variant, text) in probes {
        let title = format!("{what} {variant}");
        let file = format!("{tag} = \"{variant}\"\n{text}");
        record.probe_as::<T>(&title, &title, file.trim_end());
    }
}

/// Everything this build's code says a file of [`JOB_VERSION`] means where it
/// leaves a setting out.
fn record() -> Record {
    let mut r = Record::default();

    r.text += "# A job's own settings, and its models, layouts, setups, NC programs, tools and machines\n\n";
    r.probe::<Job>("A job", &format!("version = {JOB_VERSION}"));
    r.probe::<ModelDef>("A model", "name = \"m\"\npath = \"m.step\"");
    // A shape has no defaults: each kind is probed with its sizes, so a kind
    // or a size renamed changes the record.
    every_variant::<super::Shape>(
        &mut r,
        "model shape",
        "kind",
        &[
            ("cylinder", "diameter = 1.0\nheight = 1.0"),
            ("tube", "outer = 2.0\ninner = 1.0\nheight = 1.0"),
            ("cone", "bottom = 1.0\ntop = 0.0\nheight = 1.0"),
            ("sphere", "diameter = 1.0"),
            ("dome", "diameter = 1.0"),
            ("wedge", "length = 1.0\nwidth = 1.0\nheight = 1.0"),
        ],
    );
    // An origin has no defaults either: each kind is probed with its keys.
    every_variant::<super::OwnOrigin>(
        &mut r,
        "model origin",
        "kind",
        &[
            ("box-point", "x = \"min\"\ny = \"min\"\nz = \"min\""),
            (
                "point",
                "snap = \"vertex\"\nindex = 0\nat = [0.0, 0.0, 0.0]",
            ),
        ],
    );
    r.probe::<super::Layout>("A layout", "name = \"l\"");
    r.probe::<super::LayoutPart>("A layout's part", "model = \"m\"");
    r.probe::<Tabs>(
        "A layout's tabs",
        "width = 6.0\nheight = 3.0\nspacing = 150.0",
    );
    r.probe::<Transform>("A part's transform, given empty", "");
    r.probe::<super::Repeat>("A part's repeat, given empty", "");
    r.probe::<super::StockDef>("A stock", "name = \"s\"\nkind = \"around-models\"");
    r.probe::<super::Material>("A stock's material, its kind alone", "kind = \"hardwood\"");
    every_variant::<StockSpec>(
        &mut r,
        "stock kind",
        "kind",
        &[
            ("around-models", ""),
            (
                "fixed-box",
                "size = [1.0, 1.0, 1.0]\nx = { from = \"center\" }\ny = { from = \"center\" }\n\
                 z = { from = \"center\" }",
            ),
            ("arranged", "size = [100.0, 100.0, 10.0]"),
        ],
    );
    every_variant::<Place>(
        &mut r,
        "fixed box place",
        "from",
        &[
            ("center", ""),
            ("min", "offset = 0.0"),
            ("max", "offset = 0.0"),
            ("at", "coordinate = 0.0"),
        ],
    );
    r.probe::<super::Setup>("A setup", "name = \"s\"");
    r.probe::<super::LayoutPlace>("A setup's place", "layout = \"l\"");
    r.probe::<super::Locate>("How a setup is located, on pins", "by = \"pins\"");
    r.probe::<FixtureDef>(
        "A setup's fixture",
        "name = \"f\"\nshape = \"model\"\nmodel = \"m\"",
    );
    every_variant::<FixtureShape>(
        &mut r,
        "fixture shape",
        "shape",
        &[
            (
                "box",
                "size = [1.0, 1.0]\nx = { from = \"center\" }\ny = { from = \"center\" }\n\
                 top = {}",
            ),
            (
                "cylinder",
                "diameter = 1.0\nx = { from = \"center\" }\ny = { from = \"center\" }\ntop = {}",
            ),
            ("model", "model = \"m\""),
        ],
    );
    every_variant::<FixturePlace>(
        &mut r,
        "fixture place",
        "from",
        &[
            ("center", ""),
            ("min", "offset = 0.0"),
            ("max", "offset = 0.0"),
            ("at", "coordinate = 0.0"),
        ],
    );
    every_variant::<Origin>(
        &mut r,
        "work zero",
        "kind",
        &[
            ("model-origin", ""),
            (
                "box-point",
                "of = \"stock\"\nx = \"min\"\ny = \"min\"\nz = \"max\"",
            ),
            (
                "point",
                "point = { model = \"m\", snap = \"vertex\", index = 0, at = [0.0, 0.0, 0.0] }",
            ),
        ],
    );
    r.probe::<ToolSpec>("A tool", "kind = \"flat\"\ndiameter = 6.0");
    r.probe::<Holder>("A tool's holder, given empty", "");
    r.probe::<Preset>("A tool's preset", "name = \"p\"");
    r.probe::<NcProgram>("An NC program", "name = \"n\"\nmachine = \"m\"");
    r.probe::<OutputSetup>("A setup an NC program writes", "name = \"s\"");
    r.probe::<Machine>("A machine, given empty", "");
    // All of it or none: a machine moves as it is said to, or is not said to.
    r.probe::<Motion>(
        "A machine's motion",
        "top_speed = [1.0, 1.0, 1.0]\nacceleration = [1.0, 1.0, 1.0]\njunction_deviation = 0.0",
    );

    r.text += "# An operation, and each of its sections given empty\n\n";
    // One operation whole; every strategy's own settings below. The
    // sections are the same whatever the strategy, which the test holds.
    // An unknown key in an operation goes to its strategy, whose keys serde
    // then lists: the operation's own are its fields, which have no names of
    // their own in the file.
    let text = "name = \"o\"\nstrategy = \"parallel\"";
    let op: Operation = toml::from_str(text).unwrap();
    let debug = format!("{op:#?}");
    r.counted(
        "operation",
        "An operation",
        text,
        &fields_of(&debug),
        &debug,
    );
    r.probe::<Selection>("Its selection, given empty", "");
    r.probe::<Surfaces>("Its surfaces, given empty", "");
    r.probe::<ModelSurfaces>("Its surfaces' model, given empty", "");
    r.probe::<SurfaceGroup>("A group of its surfaces", "action = \"machine\"");
    r.probe::<MachiningBoundary>("Its boundary, given empty", "");
    r.probe::<Heights>("Its heights, given empty", "");
    r.probe::<Height>("A height, given empty", "");
    r.probe::<Passes>("Its passes, given empty", "");
    r.probe::<StockToLeave>("Its stock to leave, given empty", "");
    r.probe::<HolderClearance>("Its shank and holder clearance, given empty", "");
    r.probe::<Finishing>("Its finishing passes, given empty", "");
    r.probe::<FeedOptimization>("Its feed optimisation, given empty", "");
    r.probe::<Linking>("Its linking, given empty", "");
    r.probe::<Leads>("Its leads, given empty", "");
    r.probe::<Linking>("Its linking, leads given as on", "leads = true");

    r.text += "# Each strategy's own settings\n\n";
    for name in tagged_by::<StrategySpec>("strategy") {
        let text = format!("name = \"o\"\nstrategy = \"{name}\"");
        let read: Operation = toml::from_str(&text)
            .unwrap_or_else(|e| panic!("strategy '{name}' does not read by its name alone: {e}"));
        let same = Operation {
            strategy: op.strategy,
            ..read.clone()
        };
        assert_eq!(
            same, op,
            "an operation of strategy '{name}' left with nothing but its name reads otherwise \
             than one of another strategy: record each strategy's operation whole"
        );
        let keys = keys_of::<Operation>(&text);
        let title = format!("Strategy {name}");
        r.counted(
            &title,
            &title,
            &text,
            &keys,
            &format!("{:#?}", read.strategy),
        );
    }

    r.text += "# The names each enum takes\n\n";
    r.names("strategy", &tagged_by::<StrategySpec>("strategy"));
    r.names("stock kind", &tagged_by::<StockSpec>("kind"));
    r.names("fixed box place", &tagged_by::<Place>("from"));
    r.names("work zero", &tagged_by::<Origin>("kind"));
    r.names("fixture shape", &tagged_by::<FixtureShape>("shape"));
    r.names("fixture place", &tagged_by::<FixturePlace>("from"));
    r.names("CutDirection", &names_of::<CutDirection>());
    r.names("PassOrder", &names_of::<PassOrder>());
    r.names("ContourOrder", &names_of::<ContourOrder>());
    r.names("ProjectDirection", &names_of::<ProjectDirection>());
    r.names("RadialDirection", &names_of::<RadialDirection>());
    r.names("ProfileSide", &names_of::<ProfileSide>());
    r.names("Compensation", &names_of::<Compensation>());
    r.names("ThreadHand", &names_of::<ThreadHand>());
    r.names("FaceDirection", &names_of::<FaceDirection>());
    r.names("Boundary", &names_of::<Boundary>());
    r.names("Outline", &names_of::<Outline>());
    r.names("Containment", &names_of::<Containment>());
    r.names("SurfaceAction", &names_of::<SurfaceAction>());
    r.names("HeightRef", &names_of::<HeightRef>());
    r.names("Entry", &names_of::<Entry>());
    r.names("Retraction", &names_of::<Retraction>());
    r.names("HolderMode", &names_of::<HolderMode>());
    r.names("TabShape", &names_of::<TabShape>());
    r.names("ToolKind", &names_of::<ToolKind>());
    r.names("SpindleDirection", &names_of::<SpindleDirection>());
    r.names("Coolant", &names_of::<Coolant>());
    r.names("ToolMaterial", &names_of::<ToolMaterial>());
    r.names("LengthUnit", &names_of::<LengthUnit>());
    r.names("Seat", &names_of::<Seat>());
    r.names("Corner", &names_of::<Corner>());
    r.names("Direction", &names_of::<Direction>());
    r.names("BoxOf", &names_of::<BoxOf>());
    r.names("Along", &names_of::<Along>());
    r.names("Files", &names_of::<Files>());
    r.names("Snap", &names_of::<Snap>());
    r.names("Axis", &names_of::<Axis>());

    let head = format!(
        "# The defaults of job format {JOB_VERSION}\n\n\
         What a job file of format {JOB_VERSION} means where it leaves a setting out: each \
         probe is the least a file may say of one thing, and what it reads as, every field \
         of it. {} keys in all may be left out.\n\n\
         Written by `{RECORD}=1 cargo test -p camcraft-core --lib job::defaults`, and held \
         to the code by that test. Never edited by hand: see `crates/camcraft-core/src/job/migrate.rs`.\n\n",
        r.may_leave_out
    );
    r.text = head + &r.text;
    r
}

/// The code's defaults are the record of this build's format's: a default
/// changed, or a setting added with one, fails here until it is decided what
/// files of the format already written mean by it.
#[test]
fn the_defaults_are_the_formats() {
    let now = record().text;
    let path = record_of(JOB_VERSION);
    if std::env::var_os(RECORD).is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &now).unwrap();
        return;
    }
    let held = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "no record of job format {JOB_VERSION}'s defaults at {} ({e}): record it with \
             {RECORD}=1 cargo test -p camcraft-core --lib job::defaults",
            path.display()
        )
    });
    let held = held.replace("\r\n", "\n");
    if held == now {
        return;
    }
    let actual = std::env::temp_dir().join(format!("camcraft-job-defaults-{JOB_VERSION}.txt"));
    std::fs::write(&actual, &now).unwrap();
    let at = held
        .lines()
        .zip(now.lines())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| held.lines().count().min(now.lines().count()));
    let line = |text: &str| text.lines().nth(at).unwrap_or("(the end)").to_string();
    panic!(
        "the code's defaults are not job format {JOB_VERSION}'s, from line {} of {}:\n  \
         recorded: {}\n  now:      {}\nthe code's are written to {}.\n\n\
         What a file leaves out means its format's default, so this changes what files \
         already written mean. Decide which it is:\n\
         - it changes what a file of format {JOB_VERSION} cuts (a default changed, a setting \
         renamed, or one added whose default cuts otherwise than files did without it): \
         make JOB_VERSION {next}, add the step from {JOB_VERSION} to {next} in \
         job/migrate.rs that writes the old value wherever a file leaves it out (or moves \
         what was renamed), with a test, and record format {next}'s defaults with \
         {RECORD}=1; the record of format {JOB_VERSION} stays as it is;\n\
         - it does not (a setting added whose default cuts exactly as files did without \
         it): record format {JOB_VERSION}'s defaults again with {RECORD}=1, and say why \
         in the commit.",
        at + 1,
        path.display(),
        line(&held),
        line(&now),
        actual.display(),
        next = JOB_VERSION + 1,
    );
}

/// The format before this build's still means what its record says of each
/// strategy: every strategy's probe in its record, read as a file of that
/// format through the step to this build's ([`super::migrate`]), reads as
/// the record says, whatever this format's own defaults are. A default the
/// step's format changed is one the step must keep.
#[test]
fn the_last_formats_strategies_read_as_recorded() {
    let before = JOB_VERSION - 1;
    let held = std::fs::read_to_string(record_of(before))
        .unwrap()
        .replace("\r\n", "\n");
    let mut read_back = Vec::new();
    for section in held.split("\n## Strategy ").skip(1) {
        let (name, rest) = section.split_once('\n').unwrap();
        let probe = rest
            .split_once("The file:\n\n")
            .and_then(|(_, r)| r.split_once("\n\nIts keys:"))
            .unwrap()
            .0;
        let recorded = rest.split_once("Reads as:\n\n").unwrap().1;
        let recorded = recorded.split_once("\n\n").map_or(recorded, |(r, _)| r);
        let probe: Vec<&str> = probe.lines().map(str::trim).collect();
        let text = format!(
            "version = {before}\n[[setup]]\nname = \"s\"\n[[setup.operation]]\n{}\n",
            probe.join("\n")
        );
        let mut file: toml::Table = toml::from_str(&text).unwrap();
        let from = super::migrate::migrate(&mut file, &mut Vec::new()).unwrap();
        assert_eq!(from, Some(before));
        let op = super::migrate::operations_mut(&mut file)
            .next()
            .unwrap()
            .clone();
        let read: Operation = toml::Value::Table(op).try_into().unwrap();
        assert_eq!(
            format!("{:#?}", read.strategy),
            recorded.trim_end(),
            "strategy {name} of format {before}, read by this build"
        );
        read_back.push(name.to_string());
    }
    assert_eq!(read_back, strategy_names());
}

/// A section given as an empty table means what leaving it out does: two
/// ways of saying nothing, which must not say two things.
#[test]
fn an_empty_section_means_what_leaving_it_out_does() {
    let left_out: Operation = toml::from_str("name = \"o\"\nstrategy = \"parallel\"").unwrap();
    for section in [
        "selection",
        "surfaces",
        "boundary",
        "heights",
        "passes",
        "linking",
    ] {
        let given: Operation = toml::from_str(&format!(
            "name = \"o\"\nstrategy = \"parallel\"\n{section} = {{}}"
        ))
        .unwrap();
        assert_eq!(given, left_out, "{section} = {{}}");
    }
    let part: super::LayoutPart = toml::from_str("model = \"m\"").unwrap();
    let given: super::LayoutPart = toml::from_str("model = \"m\"\ntransform = {}").unwrap();
    assert_eq!(given, part, "transform = {{}}");
}

/// The names serde gives are read from its messages: a name or key it does
/// not know lists the rest.
#[test]
fn serde_lists_what_it_would_take() {
    assert_eq!(names_of::<Retraction>(), ["minimum", "full"]);
    assert_eq!(
        names_of::<HolderMode>(),
        ["off", "pull-away", "trim", "fail"]
    );
    assert!(tagged_by::<StrategySpec>("strategy").len() > 20);
    assert_eq!(keys_of::<StockToLeave>(""), ["radial", "axial"]);
}
