use super::super::migrate::migrate;
use super::super::{JOB_VERSION, JobError, MachineFault};
use super::*;

/// Three tools, the first two used, the second one before the first; two
/// machines, `router` and `mill`, each cutting it all.
const JOB: &str = r#"
[tools.a-flat]
kind = "flat"
diameter = 6.0

[tools.b-ball]
kind = "ball"
diameter = 4.0

[tools.c-spare]
kind = "flat"
diameter = 3.0

[[model]]
name = "part"
path = "part.step"

[[layout]]
name = "block"

[[layout.part]]
model = "part"

[[layout.stock]]
name = "block"
kind = "around-models"

[[setup]]
name = "top"
place = [{ layout = "block" }]

[[setup.operation]]
name = "one"
strategy = "parallel"
tool = "b-ball"

[[setup.operation]]
name = "two"
strategy = "pocket-clearing"
tool = "a-flat"
passes = { stepdown = 2.0 }

[[machine]]
name = "router"
program = [{ setup = "top" }]

[[machine]]
name = "mill"
program = [{ setup = "top", folder = "mill" }]
"#;

fn job() -> Job {
    toml::from_str(&format!("version = {JOB_VERSION}\n{JOB}")).unwrap()
}

fn router(j: &mut Job) -> &mut Machine {
    j.spec_mut("router").unwrap()
}

/// Tool `tool` of `j` put in the router's table under `number`, as the
/// library's of the same name.
fn load(j: &mut Job, number: u32, tool: &str) {
    let entry = TableTool::of(tool, &j.tools[tool]);
    router(j).tool_table.insert(number, entry);
}

/// Each tool's number on the router, by name, and where it came from.
fn numbers(j: &Job) -> Vec<(&str, u32, NumberFrom)> {
    j.tool_numbers_on(Some("router"))
        .into_iter()
        .map(|(t, n)| (t, n.number, n.from))
        .collect()
}

use NumberFrom::{Given, Table, Typed, WorkedOut};

/// With nothing typed, loaded or given, the tools are numbered from one in
/// the order the job first uses them, then the rest; on a machine as without
/// one.
#[test]
fn tools_are_numbered_in_the_order_they_are_used() {
    let j = job();
    let want = [
        ("a-flat", 2, WorkedOut),
        ("b-ball", 1, WorkedOut),
        ("c-spare", 3, WorkedOut),
    ];
    assert_eq!(numbers(&j), want);
    assert_eq!(
        j.tool_numbers_on(None),
        j.tool_numbers_on(Some("router")),
        "without a machine"
    );
    assert_eq!(j.tool_number_on(Some("router"), "gone"), None);
}

/// The machine's table numbers a tool it holds, and one worked out is above
/// every number of the table and the job.
#[test]
fn the_table_numbers_what_it_holds_and_the_rest_go_above_it() {
    let mut j = job();
    load(&mut j, 3, "a-flat");
    router(&mut j).tool_table.insert(
        12,
        TableTool {
            name: "another".into(),
            ..TableTool::of("", &ToolSpec::default())
        },
    );
    assert_eq!(
        numbers(&j),
        [
            ("a-flat", 3, Table),
            ("b-ball", 13, WorkedOut),
            ("c-spare", 14, WorkedOut),
        ]
    );
    // The other machine holds nothing.
    let mill = j.tool_number_on(Some("mill"), "a-flat").unwrap();
    assert_eq!((mill.number, mill.from), (2, WorkedOut));
}

/// A number typed for this job is over the table's, on its machine alone,
/// and counts among the highest.
#[test]
fn a_typed_number_is_over_the_tables() {
    let mut j = job();
    load(&mut j, 3, "a-flat");
    router(&mut j).tool_numbers.insert("a-flat".into(), 20);
    assert_eq!(
        numbers(&j),
        [
            ("a-flat", 20, Typed),
            ("b-ball", 21, WorkedOut),
            ("c-spare", 22, WorkedOut),
        ]
    );
    assert_eq!(j.tool_number_on(Some("mill"), "a-flat").unwrap().number, 2);
}

/// A number given once stays, whatever is added or used before it; the
/// table's takes its place once the tool is loaded, and it is then no longer
/// kept, nor is a typed one, nor that of a tool taken out of the job.
#[test]
fn a_given_number_stays_until_the_table_has_the_tool() {
    let mut j = job();
    assert!(j.keep_tool_numbers());
    assert!(!j.keep_tool_numbers(), "kept once");
    j.setups[0].operations.swap(0, 1);
    let mut added = j.tools["c-spare"].clone();
    added.diameter = 2.0;
    j.tools.insert("a-first".into(), added);
    assert_eq!(
        numbers(&j),
        [
            ("a-first", 4, WorkedOut),
            ("a-flat", 2, Given),
            ("b-ball", 1, Given),
            ("c-spare", 3, Given),
        ]
    );

    load(&mut j, 7, "b-ball");
    router(&mut j).tool_numbers.insert("a-flat".into(), 5);
    j.tools.remove("c-spare");
    assert!(j.keep_tool_numbers());
    assert_eq!(
        numbers(&j),
        [
            ("a-first", 8, WorkedOut),
            ("a-flat", 5, Typed),
            ("b-ball", 7, Table),
        ]
        .map(|(t, n, from)| (t, n, if from == WorkedOut { Given } else { from }))
    );
    assert_eq!(
        router(&mut j).given_numbers,
        BTreeMap::from([("a-first".to_string(), 8)])
    );
    assert_eq!(
        j.spec("mill").unwrap().given_numbers.len(),
        3,
        "the other machine's own"
    );
}

/// A given number another cutter of the job has come to have, typed or
/// loaded, is given up: never two of the job's cutters under one number for
/// something nobody typed. One the table holds for a cutter the job does not
/// have stays, for the check to say.
#[test]
fn a_given_number_gives_way_to_the_jobs_own() {
    let mut j = job();
    j.keep_tool_numbers();
    router(&mut j).tool_numbers.insert("a-flat".into(), 1);
    assert_eq!(
        numbers(&j),
        [
            ("a-flat", 1, Typed),
            ("b-ball", 4, WorkedOut),
            ("c-spare", 3, Given),
        ]
    );
    j.validate().unwrap();

    let mut j = job();
    j.keep_tool_numbers();
    let other = TableTool::of("other", &ToolSpec::default());
    router(&mut j).tool_table.insert(1, other);
    assert_eq!(numbers(&j)[1], ("b-ball", 1, Given));
    assert_eq!(
        j.spec("router")
            .unwrap()
            .not_as_loaded("b-ball", &j.tools["b-ball"], 1),
        Some(NotAsLoaded::AnotherCutter("other".into()))
    );
}

/// The table's entry is the job's tool by the library tool's id, whatever
/// either is called or shaped now; or by its name in the library and its
/// shape; and by nothing less.
#[test]
fn an_entry_is_a_tool_by_id_or_by_name_and_shape() {
    let tool = |id: Option<&str>, diameter| ToolSpec {
        id: id.map(str::to_string),
        diameter,
        ..ToolSpec::default()
    };
    let held = TableTool::of("1-4-upcut", &tool(Some("a"), 6.35));
    assert!(held.holds("renamed", &tool(Some("a"), 6.0)), "by id");
    assert!(held.holds("1-4-upcut", &tool(Some("b"), 6.35)), "a copy");
    assert!(held.holds("1-4-upcut", &tool(None, 6.35)), "with no id");
    assert!(!held.holds("1-4-upcut", &tool(Some("b"), 6.0)), "its shape");
    assert!(
        !held.holds("1-4-downcut", &tool(Some("b"), 6.35)),
        "its name"
    );
    let ball = ToolSpec {
        kind: ToolKind::Ball,
        ..tool(None, 6.35)
    };
    assert!(!held.holds("1-4-upcut", &ball), "its kind");
    // The second copy in a job is called something else there.
    let mut copy = tool(Some("b"), 6.35);
    assert!(!held.holds("1-4-upcut-2", &copy));
    copy.library_name = Some("1-4-upcut".into());
    assert!(held.holds("1-4-upcut-2", &copy));
    // No id is no match for no id.
    let nameless = TableTool::of("x", &tool(None, 6.35));
    assert!(!nameless.holds("y", &tool(None, 6.35)));
}

/// The library tool itself is looked for over the whole table before a copy
/// of it is.
#[test]
fn a_tool_is_its_own_entry_before_a_copys() {
    let mut j = job();
    let mut mine = j.tools["a-flat"].clone();
    mine.id = Some("mine".into());
    j.tools.insert("a-flat".into(), mine.clone());
    let mut copy = mine.clone();
    copy.id = Some("copy".into());
    let table = &mut router(&mut j).tool_table;
    table.insert(2, TableTool::of("a-flat", &copy));
    table.insert(6, TableTool::of("a-flat", &mine));
    assert_eq!(numbers(&j)[0], ("a-flat", 6, Table));
}

/// Copies of one cutter, kept for other materials, are one number: the
/// table's where it is loaded, else one worked out; and a program may write
/// both.
#[test]
fn copies_of_one_cutter_share_its_number() {
    let mut j = job();
    let mut copy = j.tools["a-flat"].clone();
    copy.library_name = Some("a-flat".into());
    copy.rpm = 9000;
    j.tools.insert("a-flat-2".into(), copy);
    j.setups[0].operations[0].tool = Some("a-flat-2".into());
    assert_eq!(
        numbers(&j)[..2].iter().map(|n| n.1).collect::<Vec<_>>(),
        [1, 1]
    );
    j.validate().unwrap();
    load(&mut j, 5, "a-flat");
    assert_eq!(
        numbers(&j)[..2],
        [("a-flat", 5, Table), ("a-flat-2", 5, Table)]
    );
    j.validate().unwrap();
}

/// How the table disagrees with the job, each way it can, and that an empty
/// one, being no table in use, never does.
#[test]
fn a_table_says_how_it_disagrees() {
    let mut j = job();
    let ball = j.tools["b-ball"].clone();
    let says = |j: &Job, n| j.spec("router").unwrap().not_as_loaded("b-ball", &ball, n);
    assert_eq!(says(&j, 1), None, "an empty table is not in use");
    load(&mut j, 3, "a-flat");
    assert_eq!(says(&j, 4), Some(NotAsLoaded::NotInTable));
    assert_eq!(
        says(&j, 3),
        Some(NotAsLoaded::AnotherCutter("a-flat".into()))
    );
    load(&mut j, 9, "b-ball");
    assert_eq!(says(&j, 9), None);
    assert_eq!(says(&j, 4), Some(NotAsLoaded::LoadedAs(9)));
}

/// Two cutters a machine's NC programs write may not have one number there,
/// as numbers typed for the job can make them, and the message says what to
/// do; on another machine, or where one is not written, they may.
#[test]
fn two_cutters_of_one_program_may_not_share_a_number() {
    let mut j = job();
    router(&mut j).tool_numbers = BTreeMap::from([("a-flat".into(), 4), ("b-ball".into(), 4)]);
    let refused = j.validate().unwrap_err();
    assert_eq!(
        refused.to_string(),
        "tools 'b-ball' and 'a-flat' are both T4 on machine 'router': the machine would load \
         one and cut with the other's program. Give one of them another number in this job"
    );
    j.machines[0].programs[0].operations = Some(vec!["one".into()]);
    j.validate().unwrap();
    // A spare's number clashes with nothing.
    j.machines[0].programs[0].operations = None;
    router(&mut j).tool_numbers = BTreeMap::from([("c-spare".into(), 4), ("b-ball".into(), 4)]);
    j.validate().unwrap();
    // Both cutters an NC program writes, across its setups.
    let mut other = j.setups[0].clone();
    other.name = "bottom".into();
    j.setups[0].operations.truncate(1);
    other.operations.remove(0);
    j.setups.push(other);
    j.machines[0].programs.push(crate::Program::new("bottom"));
    router(&mut j).tool_numbers = BTreeMap::from([("a-flat".into(), 4), ("b-ball".into(), 4)]);
    assert!(matches!(
        j.validate(),
        Err(JobError::DuplicateToolNumberOn { number: 4, .. })
    ));
}

/// A number typed for a tool the job does not have is refused, on any
/// machine, and so is a number nought, typed, kept or in the table; a number
/// kept for a tool taken out of the job is not.
#[test]
fn numbers_are_the_jobs_tools_from_one() {
    let mut j = job();
    router(&mut j).tool_numbers.insert("gone".into(), 5);
    assert_eq!(
        j.validate().unwrap_err().to_string(),
        "machine 'router' gives tool 'gone' a number, and the job has no such tool"
    );
    j.machines[0].programs.clear();
    assert!(matches!(
        j.validate(),
        Err(JobError::UnknownNumberedTool { .. })
    ));
    let mut j = job();
    router(&mut j).given_numbers.insert("gone".into(), 5);
    j.validate().unwrap();
    let zero = |j: &Job| matches!(j.validate(), Err(JobError::ZeroToolNumberOn { .. }));
    router(&mut j).given_numbers = BTreeMap::from([("a-flat".into(), 0)]);
    assert!(zero(&j));
    router(&mut j).given_numbers.clear();
    router(&mut j).tool_numbers.insert("a-flat".into(), 0);
    assert!(zero(&j));
    let mut j = job();
    load(&mut j, 0, "a-flat");
    assert_eq!(router(&mut j).fault(), Some(MachineFault::ToolZero));
    assert!(j.validate().is_err());
}

/// A machine writes only what it has of the three, the table by number, and
/// reads back the same; a key that is no number is refused by name.
#[test]
fn a_machines_table_and_numbers_round_trip() {
    let text = toml::to_string(&job()).unwrap();
    for key in ["tool_table", "tool_numbers", "given_numbers"] {
        assert!(!text.contains(key), "{key}: {text}");
    }
    let mut j = job();
    j.keep_tool_numbers();
    load(&mut j, 3, "a-flat");
    load(&mut j, 12, "b-ball");
    router(&mut j).tool_numbers.insert("b-ball".into(), 7);
    let text = toml::to_string(&j).unwrap();
    assert!(
        text.contains("[machine.spec.tool_table.3]\nname = \"a-flat\"\n"),
        "{text}"
    );
    assert!(
        text.contains("[machine.spec.tool_numbers]\nb-ball = 7\n"),
        "{text}"
    );
    assert_eq!(toml::from_str::<Job>(&text).unwrap(), j);
    for key in ["x", "03", "-1", "\"\""] {
        let bad = text.replace("tool_table.3", &format!("tool_table.{key}"));
        let why = toml::from_str::<Job>(&bad).unwrap_err().to_string();
        assert!(why.contains("is not a tool number"), "{key}: {why}");
    }
    assert!(
        toml::from_str::<Job>(&text.replace("tool_table.12", "tool_table.3")).is_err(),
        "one tool a number"
    );
}

/// [`JOB`] as format 6 wrote it, its machines apart from what they cut.
fn in_format_six() -> String {
    let machines = JOB.find("[[machine]]").unwrap();
    format!(
        "version = 6\n{}{}",
        &JOB[..machines],
        r#"
[machines.router]

[machines.mill]

[[output]]
name = "router"
machine = "router"
setup = [{ name = "top" }]

[[output]]
name = "mill"
machine = "mill"
folder = "mill"
setup = [{ name = "top" }]
"#
    )
}

/// A file of format 6 opens with everything it had but its tools' own
/// numbers, which are said to go; the numbers typed for a machine are kept.
#[test]
fn a_format_six_job_loses_only_its_tools_numbers() {
    let old = in_format_six()
        .replace("diameter = 6.0\n", "diameter = 6.0\nnumber = 14\n")
        .replace("diameter = 4.0\n", "diameter = 4.0\nnumber = 14\n")
        .replace(
            "[machines.router]\n",
            "[machines.router.tool_numbers]\na-flat = 9\n",
        );
    let mut file: toml::Table = toml::from_str(&old).unwrap();
    let mut notes = Vec::new();
    assert_eq!(migrate(&mut file, &mut notes), Ok(Some(6)));
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("no number of its own"), "{notes:?}");
    let read: Job = toml::Value::Table(file).try_into().unwrap();
    let mut want = job();
    router(&mut want).tool_numbers.insert("a-flat".into(), 9);
    assert_eq!(read, want);
    read.validate().unwrap();

    // One that says none says nothing of it.
    let mut file: toml::Table = toml::from_str(&in_format_six()).unwrap();
    let mut notes = Vec::new();
    migrate(&mut file, &mut notes).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
}
