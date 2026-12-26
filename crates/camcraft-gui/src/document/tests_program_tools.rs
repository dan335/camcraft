//! The tools an NC program writes, as its panel lists them, and the number
//! typed for one.

use std::path::Path;

use camcraft_core::job::{Machine, NotAsLoaded, NumberFrom, TableTool, ToolSpec};

use super::*;

/// The example's job: `rough` cuts with `rough-6-flat` and `finish` with
/// `finish-6-ball`, both in setup `top`, which NC program `masso` writes.
fn example() -> Document {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let job = camcraft_session::read_job(&dir.join("rail-jig.camcraft")).unwrap();
    Document::opened(1, Some(dir.join("rail-jig.camcraft")), job)
}

/// The machine of `doc`'s NC program, to change as its library would.
fn machine(doc: &mut Document) -> &mut Machine {
    let name = doc.job.outputs[0].machine.clone();
    doc.job.machines.get_mut(&name).unwrap()
}

/// Each tool listed: its name, its number and how it is loaded.
fn listed(doc: &Document) -> Vec<(String, u32, Loaded)> {
    let tools = doc.program_tools("masso").unwrap();
    tools
        .into_iter()
        .map(|t| (t.tool, t.number.number, t.loaded))
        .collect()
}

fn row(tool: &str, number: u32, loaded: Loaded) -> (String, u32, Loaded) {
    (tool.into(), number, loaded)
}

/// Each tool is listed once, by its number, with the operations that use it;
/// how it is loaded is said only of a machine with a tool table whose
/// controller uses tool numbers.
#[test]
fn the_tools_of_an_nc_program_are_listed_as_its_machine_has_them() {
    const ROUGH: &str = "rough-6-flat";
    const FINISH: &str = "finish-6-ball";
    let mut doc = example();
    let tools = doc.program_tools("masso").unwrap();
    assert_eq!(tools[0].used_by, [("top".into(), vec!["rough".into()])]);
    assert_eq!(tools[0].number.from, NumberFrom::Given);
    assert_eq!(
        listed(&doc),
        [
            row(ROUGH, 1, Loaded::Unsaid),
            row(FINISH, 2, Loaded::Unsaid)
        ],
        "an empty table says nothing"
    );

    // Loaded as T4, and something else as T9.
    let rough = doc.job.tools[ROUGH].clone();
    let other = ToolSpec {
        diameter: 3.0,
        ..ToolSpec::default()
    };
    let table = &mut machine(&mut doc).tool_table;
    table.insert(4, TableTool::of(ROUGH, &rough));
    table.insert(9, TableTool::of("3 mm downcut", &other));
    doc.job.keep_tool_numbers();
    let not = |why| Loaded::Not(why);
    let finish = |doc: &Document| listed(doc).into_iter().find(|t| t.0 == FINISH).unwrap();
    assert!(listed(&doc).contains(&row(ROUGH, 4, Loaded::AsUsed)));
    assert_eq!(finish(&doc).2, not(NotAsLoaded::NotInTable));

    // Numbers typed for the job: the table is not changed by them.
    let table = machine(&mut doc).tool_table.clone();
    doc.type_tool_number("masso", ROUGH, Some(5));
    assert!(listed(&doc).contains(&row(ROUGH, 5, not(NotAsLoaded::LoadedAs(4)))));
    doc.type_tool_number("masso", ROUGH, Some(9));
    let held = NotAsLoaded::AnotherCutter("3 mm downcut".into());
    assert!(listed(&doc).contains(&row(ROUGH, 9, not(held))));
    assert_eq!(
        doc.program_tools("masso").unwrap()[1].number.from,
        NumberFrom::Typed,
        "listed by number"
    );
    doc.type_tool_number("masso", ROUGH, None);
    assert!(
        listed(&doc).contains(&row(ROUGH, 4, Loaded::AsUsed)),
        "back"
    );
    assert_eq!(machine(&mut doc).tool_table, table);

    // A controller that uses no tool numbers has nothing said of it.
    machine(&mut doc).post = "grbl".into();
    assert!(listed(&doc).iter().all(|t| t.2 == Loaded::Unsaid));
}

/// Two cutters under one number are said on both, each naming the other.
#[test]
fn a_clash_of_numbers_names_both_tools() {
    let mut doc = example();
    doc.type_tool_number("masso", "rough-6-flat", Some(2));
    doc.type_tool_number("masso", "finish-6-ball", Some(2));
    let clashes: Vec<Option<String>> = doc
        .program_tools("masso")
        .unwrap()
        .into_iter()
        .map(|t| t.clash)
        .collect();
    assert_eq!(
        clashes,
        [Some("rough-6-flat".into()), Some("finish-6-ball".into())]
    );
}
