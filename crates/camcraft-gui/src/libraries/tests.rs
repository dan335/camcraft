//! The open jobs following their libraries: the owner's case, a job opened
//! with its tools changed in the library or gone from it, a library not read,
//! a job made before ids, linking alone changing nothing, undo,
//! and machines.

use std::path::{Path, PathBuf};

use camcraft_core::control::Control;
use camcraft_core::job::{Job, Machine, Motion, ToolSpec};
use camcraft_session::Posted;
use camcraft_session::library::Library;
use camcraft_session::library::follow::{Place, Standing};
use camcraft_session::library::machines::MachineLibrary;

use super::*;
use crate::document::{Document, OpStatus, OutputState};
use crate::view::scene::Scene;

/// A folder of the test's own, emptied.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-follow-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The example, cutting the small fixture so a test runs quickly, with its
/// models found from the folder returned.
fn quick_example() -> (Document, PathBuf) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let text = std::fs::read_to_string(dir.join("rail-jig.camcraft")).unwrap();
    let text = text.replace("sled_base.step", "hinge_jig.step");
    let job = camcraft_session::parse_job(&text, "rail-jig").unwrap();
    (
        Document::opened(1, Some(dir.join("rail-jig.camcraft")), job),
        dir,
    )
}

/// A tool library in `dir` holding `job`'s tools in a folder `router`, with
/// no ids, as a library from before ids has them.
fn library_of(job: &Job, dir: &Path) -> ToolManager {
    let path = dir.join("tools.toml");
    let mut lib = Library::default();
    let router = lib.root.create(&[], "router").unwrap();
    for (name, tool) in &job.tools {
        lib.root
            .at_mut(&router)
            .unwrap()
            .tools
            .insert(name.clone(), tool.clone());
    }
    lib.save(&path).unwrap();
    ToolManager::with_library(path)
}

/// A machine library in `dir` holding `machines`.
fn machines_in(dir: &Path, machines: &[(&str, Machine)]) -> MachineManager {
    let path = dir.join("machines.toml");
    let lib = MachineLibrary {
        machines: machines
            .iter()
            .map(|(n, m)| ((*n).to_string(), m.clone()))
            .collect(),
    };
    lib.save(&path).unwrap();
    MachineManager::with_library(path)
}

/// `doc`'s first setup generated, as the app does, and its run taken as
/// finished.
fn generate(doc: &mut Document, dir: &Path) {
    let operations = doc.job.setups[0].operations.len();
    let seq = doc.started("top", Control::new(operations), &[]);
    let ran = crate::test_jobs::run_setup_zero(&doc.job, dir);
    let scene = Scene::build(
        &doc.job,
        &doc.job.setups[0],
        doc.job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    doc.finished(seq, Ok((ran, scene)));
}

fn done(status: &OpStatus) -> bool {
    matches!(status, OpStatus::Done | OpStatus::Warnings)
}

/// The owner's case: a job's tool picked from the library, its setup
/// generated; the tool's stickout made longer in the tool library. The job's
/// copy follows at once, the operation that uses it is out of date, the job
/// wants saving and says why; generated again, it is checked with the new
/// stickout. The other operation, whose tool is another, is not out of date.
#[test]
fn a_tool_changed_in_the_library_changes_the_job() {
    let (mut doc, examples) = quick_example();
    let dir = scratch("owner");
    let mut tools = library_of(&doc.job, &dir);
    let machines = machines_in(&dir, &[]);
    // Picked from the library: the job's copy is of the library's tool.
    let router = vec!["router".to_string()];
    let spec = tools.followed().unwrap().at(&router).unwrap().tools["rough-6-flat"].clone();
    let name = adopt_tool(&mut doc, &mut tools, (&router, "rough-6-flat"), &spec);
    doc.use_tool("top", 0, name.clone(), None);
    let id = doc.job.tools[&name].id.clone().unwrap();
    let saved = Library::load(&dir.join("tools.toml")).unwrap();
    assert_eq!(
        saved.root.find_id(&id).map(|f| f.1),
        Some("rough-6-flat"),
        "the library's tool given its id, and saved"
    );
    doc.checkpoint();
    let undo = doc.undo_name();
    generate(&mut doc, &examples);
    let saved = doc.job.clone();
    doc.follow_libraries(&libraries(&tools, &machines));
    assert_eq!(doc.job, saved, "the same as the library: nothing follows");
    assert!(doc.op_statuses("top").iter().all(done));

    let stickout = doc.job.tools[&name].stickout.unwrap_or(20.0) + 15.0;
    tools.edit_for_test(|lib| {
        lib.tool_mut(&router, "rough-6-flat").unwrap().stickout = Some(stickout);
    });
    doc.follow_libraries(&libraries(&tools, &machines));
    assert_eq!(doc.job.tools[&name].stickout, Some(stickout));
    assert_eq!(doc.op_status("top", 0), OpStatus::Stale);
    assert!(done(&doc.op_status("top", 1)), "the other operation is not");
    assert!(doc.dirty(), "the job wants saving");
    assert!(
        doc.log
            .iter()
            .any(|(_, l)| l
                .starts_with(&format!("tool '{name}' follows the tool library: stickout"))),
        "{:?}",
        doc.log
    );
    assert_eq!(doc.undo_name(), undo, "no edit to undo");

    generate(&mut doc, &examples);
    assert!(doc.op_statuses("top").iter().all(done));
}

/// A job opened whose tool differs from the library's takes the library's;
/// one whose tool is gone from the library keeps its own, and its standing
/// says so; with the library not read, nothing follows, and that is said
/// once.
#[test]
fn a_job_opened_follows_what_is_there() {
    let (mut doc, _) = quick_example();
    let dir = scratch("opened");
    let mut tools = library_of(&doc.job, &dir);
    let mut machines = machines_in(&dir, &[]);
    link_opened(&mut doc, &mut tools, &mut machines);
    let router = vec!["router".to_string()];
    tools.edit_for_test(|lib| {
        lib.tool_mut(&router, "rough-6-flat").unwrap().rpm = 16000;
        lib.at_mut(&router).unwrap().tools.remove("finish-6-ball");
    });
    let job = doc.job.clone();

    let mut opened = Document::opened(2, None, job.clone());
    link_opened(&mut opened, &mut tools, &mut machines);
    let libs = libraries(&tools, &machines);
    opened.follow_libraries(&libs);
    assert_eq!(opened.job.tools["rough-6-flat"].rpm, 16000);
    assert_eq!(
        opened.job.tools["finish-6-ball"],
        job.tools["finish-6-ball"]
    );
    assert_eq!(
        libs.tool_standing(&opened.job.tools["finish-6-ball"]),
        Standing::NotInLibrary
    );
    assert_eq!(
        libs.tool_standing(&opened.job.tools["rough-6-flat"]),
        Standing::Follows(Place::Tool(router.clone(), "rough-6-flat".into()))
    );

    // A library that is not one: nothing follows, said once.
    let bad = dir.join("bad.toml");
    std::fs::write(&bad, "not a library [").unwrap();
    let unread = ToolManager::with_library(bad);
    let mut third = Document::opened(3, None, job.clone());
    for _ in 0..3 {
        third.follow_libraries(&libraries(&unread, &machines));
    }
    assert_eq!(third.job, job);
    let said = third
        .log
        .iter()
        .filter(|(_, l)| l.contains("the tool library could not be read"))
        .count();
    assert_eq!(said, 1, "{:?}", third.log);
}

/// A job made before ids, opened: each tool linked to the library's of its
/// name, the library's given an id and saved; linking alone changes nothing
/// that is cut or posted: no operation out of date, the NC program still
/// current.
#[test]
fn linking_alone_changes_nothing() {
    let (mut doc, examples) = quick_example();
    let dir = scratch("link");
    let mut tools = library_of(&doc.job, &dir);
    let mut machines = machines_in(&dir, &[]);
    load(&mut doc);
    generate(&mut doc, &examples);
    assert!(doc.op_statuses("top").iter().all(done));
    // Posted as it is.
    let posted: Vec<Posted> = {
        let o = doc.output("masso").unwrap();
        o.setups
            .iter()
            .map(|s| Posted {
                output: o.name.clone(),
                setup: s.name.clone(),
                fingerprint: camcraft_session::posting::fingerprint::fingerprint(
                    &doc.job,
                    o,
                    s,
                    &doc.dir(),
                )
                .unwrap(),
                operations: camcraft_session::posting::fingerprint::operation_fingerprints(
                    &doc.job, s,
                )
                .unwrap(),
                files: Vec::new(),
            })
            .collect()
    };
    doc.record_posted(&posted);
    doc.refresh_standings();
    assert_eq!(doc.output_state("masso"), OutputState::Current);

    link_opened(&mut doc, &mut tools, &mut machines);
    doc.follow_libraries(&libraries(&tools, &machines));
    assert!(doc.job.tools.values().all(|t| t.id.is_some()), "linked");
    let saved = Library::load(&dir.join("tools.toml")).unwrap();
    assert!(saved.root.walk().iter().all(|(_, _, t)| t.id.is_some()));
    assert!(
        doc.op_statuses("top").iter().all(done),
        "nothing out of date"
    );
    doc.refresh_standings();
    assert_eq!(
        doc.output_state("masso"),
        OutputState::Current,
        "still green"
    );
    assert!(
        doc.log
            .iter()
            .any(|(_, l)| l.contains("is linked to the tool library's 'router/rough-6-flat'"))
    );
}

/// `doc`'s models loaded as the app loads them.
fn load(doc: &mut Document) {
    crate::document::load_all(doc);
}

/// An edit of the job undone after the library changed does not bring back
/// the copy from before: the jobs kept to undo to follow too.
#[test]
fn undo_does_not_bring_back_an_old_copy() {
    let (mut doc, _) = quick_example();
    let dir = scratch("undo");
    let mut tools = library_of(&doc.job, &dir);
    let mut machines = machines_in(&dir, &[]);
    link_opened(&mut doc, &mut tools, &mut machines);
    doc.checkpoint();
    doc.job.setups[0].operations[1].passes.stepover += 0.25;
    doc.checkpoint();
    let router = vec!["router".to_string()];
    tools.edit_for_test(|lib| {
        lib.tool_mut(&router, "finish-6-ball").unwrap().flutes = Some(3);
    });
    doc.follow_libraries(&libraries(&tools, &machines));
    assert_eq!(doc.undo_name().as_deref(), Some("stepover of finish"));
    doc.undo();
    assert_eq!(doc.job.tools["finish-6-ball"].flutes, Some(3));
    doc.redo();
    assert_eq!(doc.job.tools["finish-6-ball"].flutes, Some(3));
}

/// A library tool renamed, or moved to another folder, is still the one the
/// job's copy follows.
#[test]
fn a_tool_renamed_or_moved_is_still_followed() {
    let (mut doc, _) = quick_example();
    let dir = scratch("moved");
    let mut tools = library_of(&doc.job, &dir);
    let mut machines = machines_in(&dir, &[]);
    link_opened(&mut doc, &mut tools, &mut machines);
    let router = vec!["router".to_string()];
    tools.edit_for_test(|lib| {
        let other = lib.create(&[], "other machine").unwrap();
        let moved = lib.move_tool(&router, "rough-6-flat", &other).unwrap();
        let t = lib.at_mut(&other).unwrap().tools.remove(&moved).unwrap();
        lib.at_mut(&other)
            .unwrap()
            .tools
            .insert("roughing".into(), ToolSpec { rpm: 15000, ..t });
    });
    let libs = libraries(&tools, &machines);
    doc.follow_libraries(&libs);
    assert_eq!(doc.job.tools["rough-6-flat"].rpm, 15000);
    assert_eq!(
        libs.tool_standing(&doc.job.tools["rough-6-flat"]),
        Standing::Follows(Place::Tool(vec!["other machine".into()], "roughing".into())),
        "the job keeps its name for it"
    );
}

/// Machines follow as tools do: one of the person's, changed in the library,
/// is changed in the job; a job's machine of no library machine is added to
/// the library, and follows it; one made before ids is linked to the System
/// machine of its name.
#[test]
fn machines_follow_their_library() {
    let motion = Motion {
        top_speed: [8000.0, 8000.0, 500.0],
        acceleration: [500.0, 500.0, 50.0],
        junction_deviation: 0.02,
    };
    let dir = scratch("machines");
    let (mut doc, _) = quick_example();
    let mut tools = library_of(&doc.job, &dir);
    let mut machines = machines_in(&dir, &[("router", Machine::default())]);
    let system = machines.system()[0].0.to_string();
    doc.job.machines.insert("router".into(), Machine::default());
    doc.job.machines.insert(system.clone(), Machine::default());
    doc.job.machines.insert(
        "shop".into(),
        Machine {
            description: "the job's own".into(),
            ..Machine::default()
        },
    );
    link_opened(&mut doc, &mut tools, &mut machines);
    let libs = libraries(&tools, &machines);
    doc.follow_libraries(&libs);
    assert!(doc.job.machines["router"].id.is_some());
    let followed = &doc.job.machines[&system];
    assert_eq!(
        *followed,
        Machine {
            given_numbers: followed.given_numbers.clone(),
            ..machines.system()[0].1.clone()
        },
        "the System one's, but for the numbers the job gave its tools"
    );
    assert_eq!(
        libs.machine_standing(&doc.job.machines["shop"]),
        Standing::NotLinked
    );

    machines.edit_for_test(|lib| lib.get_mut("router").unwrap().motion = Some(motion));
    doc.follow_libraries(&libraries(&tools, &machines));
    assert_eq!(doc.job.machines["router"].motion, Some(motion));

    // Chosen from the library for an NC program: the job's copy of it.
    let other = scratch("machines-choose");
    let mut fresh = Document::opened(2, None, Job::default());
    let mut machines = machines_in(&other, &[("router", Machine::default())]);
    let name = adopt_machine(&mut fresh, &mut machines, &Which::Mine("router".into())).unwrap();
    let id = fresh.job.machines[&name].id.clone().unwrap();
    assert_eq!(
        MachineLibrary::load(&other.join("machines.toml"))
            .unwrap()
            .machines["router"]
            .id,
        Some(id)
    );
}

/// A tool of the library loaded in a machine is given an id for the table to
/// find it by, so that the tool library's new name for it is the table's in a
/// job; a tool deleted from the library stays in the machine's table.
#[test]
fn a_loaded_tool_is_found_by_its_id() {
    let (mut doc, _) = quick_example();
    let dir = scratch("loaded");
    let mut tools = library_of(&doc.job, &dir);
    let mut machines = machines_in(&dir, &[("my router", Machine::default())]);
    let router = vec!["router".to_string()];
    let spec = tools.followed().unwrap().at(&router).unwrap().tools["rough-6-flat"].clone();
    assert_eq!(spec.id, None, "none yet");
    let at = ((router.as_slice(), "rough-6-flat"), &spec);
    load_tool(&mut machines, &mut tools, ("my router", Some(3)), at);
    let table = |m: &MachineManager| m.followed().unwrap()["my router"].tool_table.clone();
    let id = table(&machines)[&3].id.clone();
    assert!(id.is_some());
    let given = &tools.followed().unwrap().at(&router).unwrap().tools["rough-6-flat"];
    assert_eq!(given.id, id, "the library's tool has the same");

    // The job cut on that machine has its table, the tool called what the
    // library calls it now.
    let which = Which::Mine("my router".into());
    let name = adopt_machine(&mut doc, &mut machines, &which).unwrap();
    tools.edit_for_test(|lib| {
        let tools = &mut lib.at_mut(&router).unwrap().tools;
        let tool = tools.remove("rough-6-flat").unwrap();
        tools.insert("upcut".into(), tool);
    });
    doc.follow_libraries(&libraries(&tools, &machines));
    assert_eq!(doc.job.machines[&name].tool_table[&3].name, "upcut");
    let shown = machines_with_tools(&tools, &machines);
    assert_eq!(shown[0].1.tool_table[&3].name, "upcut");

    // Deleted: the cutter may still be in the machine.
    tools.edit_for_test(|lib| {
        lib.at_mut(&router).unwrap().tools.remove("upcut");
    });
    doc.follow_libraries(&libraries(&tools, &machines));
    assert_eq!(table(&machines)[&3].id, id, "it stays");
    assert!(doc.job.machines[&name].tool_table.contains_key(&3));
}

/// Nothing done in a job writes the machine library: each control of a job
/// that touches a tool, a number or a machine, tried in turn, leaves the
/// person's machines and their file as they were.
#[test]
fn no_control_of_a_job_writes_the_machine_library() {
    let (mut doc, examples) = quick_example();
    let dir = scratch("job-controls");
    let mut tools = library_of(&doc.job, &dir);
    let mut machines = machines_in(&dir, &[("my router", Machine::posting("masso"))]);
    let router = vec!["router".to_string()];
    let library = tools.followed().unwrap().at(&router).unwrap().tools.clone();
    let rough = &library["rough-6-flat"];
    let at = ((router.as_slice(), "rough-6-flat"), rough);
    load_tool(&mut machines, &mut tools, ("my router", Some(3)), at);
    // An id for the job to follow the machine by is the one thing given it.
    let which = Which::Mine("my router".into());
    let name = adopt_machine(&mut doc, &mut machines, &which).unwrap();
    let file = dir.join("machines.toml");
    let was = std::fs::read_to_string(&file).unwrap();
    assert!(was.contains("tool_table.3"), "{was}");
    let held = machines.followed().unwrap().clone();

    let mut check = |what: &str, doc: &mut Document, tools: &ToolManager| {
        doc.checkpoint();
        // The job's copy too, before following the library puts it right.
        let copy = &doc.job.machines[&name];
        assert_eq!(copy.tool_table, held["my router"].tool_table, "{what}");
        doc.follow_libraries(&libraries(tools, &machines));
        machines.settle();
        machines.save_library();
        assert_eq!(*machines.followed().unwrap(), held, "{what}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), was, "{what}");
        let copy = &doc.job.machines[&name];
        assert_eq!(copy.tool_table, held["my router"].tool_table, "{what}");
    };
    // Its NC program's machine chosen.
    doc.set_output_machine("masso", &name);
    check("the machine chosen", &mut doc, &tools);
    // A number typed in its Tools list, and taken back.
    doc.type_tool_number("masso", "finish-6-ball", Some(3));
    check("a number typed", &mut doc, &tools);
    doc.type_tool_number("masso", "finish-6-ball", None);
    check("a number taken back", &mut doc, &tools);
    // An operation's Select tool.
    let picked = adopt_tool(&mut doc, &mut tools, (&router, "rough-6-flat"), rough);
    doc.use_tool("top", 1, picked, None);
    check("a tool selected", &mut doc, &tools);
    // Replace tool, with a tool of the library: one the machine has loaded,
    // and one it does not.
    let ball = &library["finish-6-ball"];
    let mut old = "rough-6-flat".to_string();
    for (name, spec) in [("finish-6-ball", ball), ("rough-6-flat", rough)] {
        let users: Vec<At> = (0..doc.job.setups[0].operations.len())
            .filter(|i| doc.job.setups[0].operations[*i].tool.as_deref() == Some(&old))
            .map(|i| ("top".to_string(), i))
            .collect();
        let new = NewTool::OfLibrary(name.into(), Box::new(spec.clone()));
        old = replace_tool(&mut doc, &mut tools, (&old, new, &router), &users).unwrap();
        check("a tool replaced", &mut doc, &tools);
    }
    // Undone, redone, and saved.
    doc.undo();
    check("undone", &mut doc, &tools);
    doc.redo();
    check("redone", &mut doc, &tools);
    let copy = examples.join(format!("job-controls-{}.camcraft", std::process::id()));
    let saved = doc.save_to(&copy);
    let _ = std::fs::remove_file(&copy);
    saved.unwrap();
    check("saved", &mut doc, &tools);
}
