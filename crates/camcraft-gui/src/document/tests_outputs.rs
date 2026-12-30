//! The document's NC programs: their edits, undo and the renames carried
//! through them; whether each is output and current; posting recorded; posting
//! by itself; and a setup generated for each machine its NC programs cut it on.

use std::path::Path;

use super::*;
use camcraft_engine::run::{Made, Plan};
use camcraft_job::{HolderMode, HolderSegment, Machine, NcProgram, OutputSetup};
use camcraft_session::{LaidOut, Posted, Ran, load_models, models_of, run_setup_watched};
use camcraft_toolpath::control::Control;
use camcraft_toolpath::threads::Threads;

/// The example, cutting the small fixture so a test runs quickly, saved
/// where it is, with its models found from its folder.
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

/// Setup `name` of `doc` generated for machine `machine`, as the app does it,
/// and its run taken as finished.
fn generate(doc: &mut Document, dir: &Path, name: &str, machine: Option<&str>) {
    let index = doc.setup_index(name).unwrap();
    let plans = doc.plans_for(index, machine, None);
    let control = Control::new(doc.setup(name).unwrap().operations.len());
    control.simulate_coarsely();
    let seq = doc.started_for(name, machine, control.clone(), &plans);
    let job = doc.job.clone();
    let loaded = load_models(&job, dir, &[index]).unwrap();
    let ran = run_setup_watched(
        &job,
        index,
        machine,
        &models_of(&loaded),
        &plans,
        LaidOut::Nothing,
        &control,
        &Threads::all().unwrap(),
        &mut |_| {},
    )
    .unwrap();
    let scene = crate::from_run::scene_of(
        &job,
        &job.setups[index],
        machine,
        (&ran.result, &ran.prepared.fixtures),
    );
    doc.finished(seq, Ok((ran, scene)));
}

/// What NC program `output` of `doc` would record, posted now: each setup it
/// writes at its fingerprint as the job has it.
fn posted(doc: &Document, output: &str) -> Vec<Posted> {
    let o = doc.output(output).unwrap();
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
            operations: camcraft_session::posting::fingerprint::operation_fingerprints(&doc.job, s)
                .unwrap(),
            files: Vec::new(),
        })
        .collect()
}

/// Where NC program `output` of `doc` stands, worked out again where the job
/// or what is loaded has changed.
fn state(doc: &mut Document, output: &str) -> OutputState {
    doc.refresh_standings();
    doc.output_state(output)
}

/// `doc`'s models loaded as the app loads them, each file read once by
/// itself, and the machine profile files its NC programs post with read.
fn load(doc: &mut Document) {
    crate::document::load_all(doc);
    for path in doc.wanted_profile_reads() {
        let read = camcraft_session::posting::fingerprint::file_content(&path);
        doc.profile_read(&path, read);
    }
}

/// A folder of the test's own, emptied, holding the example job with its
/// model an STL, `part.stl`, of `model`'s bytes: so the file can be changed
/// and taken away.
fn job_beside(name: &str, model: &str) -> (Job, PathBuf) {
    let dir = std::env::temp_dir().join(format!("camcraft-doc-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stl");
    std::fs::copy(fixtures.join(model), dir.join("part.stl")).unwrap();
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft"),
    )
    .unwrap()
    .replace("../fixtures/step/sled_base.step", "part.stl")
    .replace("path = \"part.stl\"", "path = \"part.stl\"\nunits = \"mm\"");
    let job = camcraft_session::parse_job(&text, "rail-jig").unwrap();
    (job, dir)
}

/// `job`, opened from `dir`, its models loaded.
fn opened(job: &Job, dir: &Path) -> Document {
    let mut doc = Document::opened(1, Some(dir.join("job.camcraft")), job.clone());
    load(&mut doc);
    doc
}

/// The files an NC program writes, as its panel names them: one for each
/// operation it takes that is turned on, numbered by its place in the setup,
/// or one for the setup under its file name; each with its post's extension;
/// none for a setup with nothing to write.
#[test]
fn the_files_an_nc_program_writes_are_named() {
    let (mut doc, _) = quick_example();
    assert_eq!(
        doc.output_files("masso"),
        ["top-01-rough.nc", "top-02-finish.nc"]
    );
    doc.operation_mut("top", 0).unwrap().enabled = false;
    assert_eq!(doc.output_files("masso"), ["top-02-finish.nc"]);
    let o = doc.output_mut("masso").unwrap();
    o.files = camcraft_job::Files::PerSetup;
    o.setups[0].file = Some("jig_top".into());
    assert_eq!(doc.output_files("masso"), ["jig_top.nc"]);
    let o = doc.output_mut("masso").unwrap();
    o.setups[0].operations = Some(vec!["rough".into()]);
    assert!(doc.output_files("masso").is_empty(), "its one turned off");
    assert!(doc.output_files("none").is_empty());
}

/// One file for each tool: a file for each run of operations with one tool,
/// in the setup's order, numbered in the order cut and named for the tool,
/// as posting names them. For a machine whose post cannot change tools
/// inside a program, CutControl's with no tool change or GRBL's that stops
/// for the operator, one file for a setup of two tools cannot be posted, and
/// the panel says why before Post is pressed; one for each tool or each
/// operation can.
#[test]
fn files_for_each_tool_are_named_and_one_file_is_refused_without_a_tool_change() {
    let (mut doc, _) = quick_example();
    let mut again = doc.job.setups[0].operations[0].clone();
    again.name = "rough again".into();
    doc.job.setups[0].operations.push(again);
    let o = doc.output_mut("masso").unwrap();
    o.files = camcraft_job::Files::PerTool;
    assert_eq!(
        doc.output_files("masso"),
        ["top-01-T1.nc", "top-02-T2.nc", "top-03-T1.nc"]
    );
    doc.operation_mut("top", 1).unwrap().enabled = false;
    assert_eq!(
        doc.output_files("masso"),
        ["top-01-T1.nc"],
        "the rough and the rough again, one after the other once the finish is off"
    );
    doc.operation_mut("top", 1).unwrap().enabled = true;

    let machine = doc.job.outputs[0].machine.clone();
    let blocked = |doc: &Document| {
        doc.output_blocker("masso")
            .is_some_and(|w| w.contains("cannot change tools inside a program"))
    };
    for post in ["cutcontrol", "grbl"] {
        doc.job.machines.get_mut(&machine).unwrap().post = post.into();
        doc.output_mut("masso").unwrap().setups[0].operations = None;
        for (files, refused) in [
            (camcraft_job::Files::PerSetup, true),
            (camcraft_job::Files::PerTool, false),
            (camcraft_job::Files::PerOperation, false),
        ] {
            doc.output_mut("masso").unwrap().files = files;
            assert_eq!(blocked(&doc), refused, "{post} {files:?}");
        }
        // One tool in the setup: one file of it can be posted.
        doc.output_mut("masso").unwrap().files = camcraft_job::Files::PerSetup;
        doc.output_mut("masso").unwrap().setups[0].operations =
            Some(vec!["rough".into(), "rough again".into()]);
        assert!(!blocked(&doc), "{post}");
    }
    // A post that changes tools by M6 posts one file of two tools.
    doc.job.machines.get_mut(&machine).unwrap().post = "masso".into();
    doc.output_mut("masso").unwrap().setups[0].operations = None;
    assert!(!blocked(&doc));
}

/// The numbers the machine of `doc`'s first NC program gives tools.
fn numbers(doc: &mut Document) -> &mut std::collections::BTreeMap<String, u32> {
    let machine = doc.job.outputs[0].machine.clone();
    &mut doc.job.machines.get_mut(&machine).unwrap().tool_numbers
}

/// The numbers an NC program's machine gives tools: the files named for a
/// tool take the machine's number; an edit of them is one undo, named for
/// the machine and shown in its NC program; two tools typed one number are a
/// clash; and saved, a machine keeps no number for a tool the job no longer
/// uses.
#[test]
fn a_machines_tool_numbers_name_files_and_are_undone() {
    let (mut doc, _) = quick_example();
    doc.output_mut("masso").unwrap().files = camcraft_job::Files::PerTool;
    doc.checkpoint();
    let machine = doc.job.outputs[0].machine.clone();
    numbers(&mut doc).insert("finish-6-ball".into(), 12);
    assert_eq!(doc.output_files("masso"), ["top-01-T1.nc", "top-02-T12.nc"]);
    doc.checkpoint();
    assert_eq!(
        doc.undo_name().as_deref(),
        Some(format!("tool numbers of machine {machine}").as_str())
    );
    doc.select(Selection::Job);
    doc.undo();
    assert!(numbers(&mut doc).is_empty(), "undone");
    assert_eq!(
        doc.selection,
        Selection::Output("masso".into()),
        "and shown"
    );
    doc.redo();

    assert_eq!(doc.number_clash(&machine, "rough-6-flat"), None);
    numbers(&mut doc).insert("rough-6-flat".into(), 12);
    assert_eq!(
        doc.number_clash(&machine, "rough-6-flat"),
        Some(("finish-6-ball".into(), 12))
    );
    assert!(doc.job.validate().is_err(), "and the job is refused");
    numbers(&mut doc).clear();

    let dir = std::env::temp_dir().join(format!("camcraft-doc-numbers-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    numbers(&mut doc).insert("finish-6-ball".into(), 12);
    doc.job.setups[0].operations.pop();
    doc.save_to(&dir.join("job.camcraft")).unwrap();
    let saved = camcraft_session::read_job(&dir.join("job.camcraft")).unwrap();
    assert!(
        saved.machines[&machine].tool_numbers.is_empty(),
        "the finish is gone"
    );
    let given = &saved.machines[&machine].given_numbers;
    assert_eq!(given.keys().collect::<Vec<_>>(), ["rough-6-flat"]);
    saved.validate().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Where an NC program stands is worked out from the job as it is loaded,
/// reading nothing: what the command line records, from the file, is current
/// once the model is loaded, and not known before; the model file changed on
/// disk, and then taken away, while the job is open, changes nothing and
/// says nothing, though it is worked out again; opened again with the file
/// changed, it is out of date, and with the file gone, not known.
#[test]
fn where_an_nc_program_stands_reads_nothing() {
    let (job, dir) = job_beside("standing", "dish.stl");
    let mut doc = Document::opened(1, Some(dir.join("job.camcraft")), job);
    // Recorded as the command line records it, from the file read now.
    let p = posted(&doc, "masso");
    doc.record_posted(&p);
    let posted_job = doc.job.clone();
    match state(&mut doc, "masso") {
        OutputState::NotKnown(why) => assert!(why.contains("is still loading"), "{why}"),
        other => panic!("not loaded yet: {other:?}"),
    }
    load(&mut doc);
    assert_eq!(state(&mut doc, "masso"), OutputState::Current, "loaded");

    // The file changed on disk, then gone: worked out again each time the job
    // changes, it is as it was, and nothing is said.
    let errors = |doc: &Document| doc.log.iter().filter(|(l, _)| *l == Level::Error).count();
    let before = errors(&doc);
    let other = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stl/boss-pocket.stl");
    std::fs::copy(&other, dir.join("part.stl")).unwrap();
    let stepover = doc.operation_mut("top", 1).unwrap().passes.stepover;
    for gone in [false, true] {
        if gone {
            std::fs::remove_file(dir.join("part.stl")).unwrap();
        }
        assert_eq!(
            state(&mut doc, "masso"),
            OutputState::Current,
            "gone: {gone}"
        );
        doc.operation_mut("top", 1).unwrap().passes.stepover = stepover + 0.25;
        assert!(matches!(
            state(&mut doc, "masso"),
            OutputState::OutOfDate(_)
        ));
        doc.operation_mut("top", 1).unwrap().passes.stepover = stepover;
        assert_eq!(
            state(&mut doc, "masso"),
            OutputState::Current,
            "gone: {gone}"
        );
    }
    assert_eq!(errors(&doc), before, "nothing said");

    // Opened again: the model is loaded again, from the file as it is now.
    std::fs::copy(&other, dir.join("part.stl")).unwrap();
    let mut again = opened(&posted_job, &dir);
    assert!(matches!(
        state(&mut again, "masso"),
        OutputState::OutOfDate(_)
    ));
    std::fs::remove_file(dir.join("part.stl")).unwrap();
    let mut gone = opened(&posted_job, &dir);
    match state(&mut gone, "masso") {
        OutputState::NotKnown(why) => assert!(why.contains("could not be loaded"), "{why}"),
        other => panic!("failed to load: {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// NC programs are added, copied, renamed, moved and removed, each one undo
/// named as the other edits are, and a setting of one named for it.
#[test]
fn nc_programs_are_edited_and_undone() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    doc.checkpoint();
    let added = doc.add_output(crate::test_jobs::MACHINE);
    assert_eq!(added, "My machine 2");
    assert_eq!(doc.selection, Selection::Output(added.clone()));
    doc.write_setup(&added, "Setup 1", true);
    assert!(doc.output(&added).unwrap().includes("Setup 1"));
    doc.checkpoint();
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("add NC program My machine 2")
    );

    let copy = doc.duplicate_output(&added).unwrap();
    assert_eq!(copy, "My machine 2 copy");
    doc.checkpoint();
    doc.rename_output(&copy, "router").unwrap();
    doc.checkpoint();
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("rename NC program My machine 2 copy to router")
    );
    assert!(doc.rename_output("router", "My machine").is_err(), "taken");
    doc.output_mut("router").unwrap().auto = true;
    doc.checkpoint();
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("auto of NC program router")
    );
    doc.move_output("router", -1);
    doc.checkpoint();
    let order: Vec<&str> = doc.job.outputs.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(order, ["My machine", "router", "My machine 2"]);
    assert_eq!(doc.undo_name().as_deref(), Some("reorder NC programs"));
    doc.remove_output("router");
    doc.checkpoint();
    assert_eq!(doc.undo_name().as_deref(), Some("delete NC program router"));
    assert_eq!(doc.selection, Selection::Outputs);
    doc.undo();
    assert!(doc.output("router").is_some(), "undone, it is back");
    assert_eq!(
        doc.selection,
        Selection::Output("router".into()),
        "and shown"
    );
}

/// An NC program removed takes what the app kept of it by name with it: put
/// back by an undo, it is not shown as being written by a writing that was
/// left behind. Renamed while it is written, the writing ends under the name
/// it was started with, and leaves nothing behind under either.
#[test]
fn what_is_kept_of_an_nc_program_goes_with_it() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    doc.checkpoint();
    doc.writing_output(crate::test_jobs::MACHINE, true);
    assert_eq!(
        doc.output_state(crate::test_jobs::MACHINE),
        OutputState::Writing
    );
    doc.remove_output(crate::test_jobs::MACHINE);
    doc.checkpoint();
    doc.undo();
    assert!(
        doc.output(crate::test_jobs::MACHINE).is_some(),
        "undone, it is back"
    );
    assert_ne!(
        doc.output_state(crate::test_jobs::MACHINE),
        OutputState::Writing
    );

    doc.writing_output(crate::test_jobs::MACHINE, true);
    doc.rename_output(crate::test_jobs::MACHINE, "router")
        .unwrap();
    doc.writing_output(crate::test_jobs::MACHINE, false);
    assert_ne!(doc.output_state("router"), OutputState::Writing);
    assert_ne!(
        doc.output_state(crate::test_jobs::MACHINE),
        OutputState::Writing
    );
}

/// A setup or an operation renamed or removed is carried through the NC
/// programs that write it, as part of that edit, named for it; undone, back.
#[test]
fn renames_are_carried_through_nc_programs() {
    let (mut doc, _) = quick_example();
    doc.job.outputs[0].setups[0].operations = Some(vec!["finish".into()]);
    doc.checkpoint();
    doc.rename_operation("top", 1, "smooth").unwrap();
    doc.checkpoint();
    assert_eq!(
        doc.job.outputs[0].setups[0].operations.as_deref(),
        Some(&["smooth".to_string()][..])
    );
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("rename operation finish to smooth")
    );
    doc.rename_setup("top", "upper").unwrap();
    doc.checkpoint();
    assert_eq!(doc.job.outputs[0].setups[0].name, "upper");
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("rename setup top to upper")
    );
    doc.remove_operation("upper", 1);
    doc.checkpoint();
    assert_eq!(
        doc.job.outputs[0].setups[0].operations.as_deref(),
        Some(&[][..])
    );
    doc.remove_setup("upper");
    doc.checkpoint();
    assert!(doc.job.outputs[0].setups.is_empty());
    assert_eq!(doc.undo_name().as_deref(), Some("delete setup upper"));
    doc.undo();
    doc.undo();
    doc.undo();
    assert_eq!(doc.job.outputs[0].setups[0].name, "top");
    assert_eq!(
        doc.job.outputs[0].setups[0].operations.as_deref(),
        Some(&["smooth".to_string()][..])
    );
    doc.job.check_outputs().unwrap();
}

/// A new job started on a machine is written by one NC program, named after
/// it, beside the job, and has nothing to save or undo; a setup added is ticked in every NC program that writes
/// every setup, and in no other.
#[test]
fn a_new_setup_is_written_where_every_setup_is() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    assert_eq!(doc.job.outputs.len(), 1);
    let o = &doc.job.outputs[0];
    assert_eq!(
        (o.name.as_str(), o.machine.as_str(), &o.folder),
        (crate::test_jobs::MACHINE, crate::test_jobs::MACHINE, &None)
    );
    assert_eq!(doc.job.machines.len(), 1);
    assert_eq!(doc.undo_name(), None);
    doc.job.check_outputs().unwrap();
    let second = doc.add_setup();
    assert!(doc.job.outputs[0].includes(&second));
    // One that writes only the first.
    doc.job.outputs.push(NcProgram {
        setups: vec![OutputSetup::new("Setup 1")],
        ..NcProgram::new("first only", crate::test_jobs::MACHINE)
    });
    let third = doc.add_setup();
    assert!(doc.job.outputs[0].includes(&third));
    assert!(!doc.output("first only").unwrap().includes(&third));
    // A copy is written wherever the original is.
    let copy = doc.duplicate_setup("Setup 1").unwrap();
    assert!(doc.output("first only").unwrap().includes(&copy));
}

/// A new job with no machine to start on has no NC program and shows no
/// tool's number, and one is added by choosing a machine: named after it,
/// writing every setup. Put on another machine, a program named after its
/// machine takes the new one's name; one named otherwise keeps its own.
#[test]
fn an_nc_program_is_added_by_its_machine() {
    let mut doc = Document::untitled(1, camcraft_job::LengthUnit::Mm, None);
    assert!(doc.job.outputs.is_empty() && doc.job.machines.is_empty());
    doc.job.check_outputs().unwrap();
    doc.job.tools.insert("t".into(), Default::default());
    assert_eq!(doc.tool_number("Setup 1", "t"), None);

    for name in ["router", "mill"] {
        doc.job
            .machines
            .insert(name.into(), Machine::posting("grbl"));
    }
    assert_eq!(doc.add_output("router"), "router");
    let o = doc.output("router").unwrap();
    assert!(o.machine == "router" && o.includes("Setup 1"));
    assert_eq!(doc.tool_number("Setup 1", "t").unwrap().number, 1);
    assert_eq!(doc.add_output("router"), "router 2", "a second on it");
    let second = doc.output("router 2").unwrap();
    assert!(second.setups.is_empty(), "Setup 1 is on a machine already");
    doc.job.check_outputs().unwrap();

    doc.select(Selection::Output("router".into()));
    doc.set_output_machine("router", "router");
    assert!(doc.output("router").is_some(), "the same machine");
    doc.set_output_machine("router", "mill");
    assert_eq!(doc.output("mill").unwrap().machine, "mill");
    assert_eq!(doc.selection, Selection::Output("mill".into()));
    doc.set_output_machine("router 2", "mill");
    assert_eq!(doc.output("router 2").unwrap().machine, "mill");
}

/// Two machines, each with setups of its own and one they share, whose files
/// go into one folder under two names; a setup taken off a machine stays in
/// the job, and its row selected gives way to its machine's.
#[test]
fn several_machines_cut_several_setups() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    let first = crate::test_jobs::MACHINE;
    doc.job
        .machines
        .insert("mill".into(), Machine::posting("grbl"));
    doc.add_output("mill");
    doc.write_setup("mill", "Setup 1", true);
    doc.add_setup_to("mill");
    let on = |doc: &Document, o: &str| -> Vec<(String, String)> {
        let setups = doc.output(o).unwrap().setups.iter();
        setups.map(|s| (s.name.clone(), s.file_name())).collect()
    };
    let pair = |s: &str, f: &str| (s.to_string(), f.to_string());
    let shared = on(&doc, "mill");
    assert_eq!(shared.len(), 2);
    assert_eq!(on(&doc, first).len(), 2, "both wrote every setup there was");
    assert_ne!(shared[0].1, on(&doc, first)[0].1);
    doc.job.check_outputs().unwrap();

    let row = Selection::OutputSetup(first.into(), "Setup 2".into());
    doc.select(row.clone());
    doc.rename_output(first, "router").unwrap();
    assert_eq!(
        doc.selection,
        Selection::OutputSetup("router".into(), "Setup 2".into())
    );
    doc.rename_setup("Setup 2", "back").unwrap();
    assert_eq!(
        doc.selection,
        Selection::OutputSetup("router".into(), "back".into())
    );
    doc.delete_selected();
    assert_eq!(doc.selection, Selection::Output("router".into()));
    assert_eq!(on(&doc, "router"), [pair("Setup 1", "Setup-1")]);
    assert!(doc.setup("back").is_some(), "still in the job");
    assert!(doc.output("mill").unwrap().includes("back"));
}

/// The files an NC program gets as the app makes one follow its machine's
/// post (decision 0111): one for each setup on a machine that changes tools
/// inside a program, one for each tool on one that cannot, GRBL's or
/// CutControl's. Put on another machine, it follows that one's while its
/// files are still the last machine's; chosen otherwise, they are kept.
#[test]
fn a_new_nc_program_for_a_machine_that_cannot_change_tools_writes_a_file_for_each_tool() {
    use camcraft_job::Files;
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    assert_eq!(doc.job.outputs[0].files, Files::PerSetup, "on Masso");
    doc.job
        .machines
        .insert("router".into(), Machine::posting("grbl"));
    doc.job
        .machines
        .insert("mill".into(), Machine::posting("cutcontrol"));
    doc.rename_output(crate::test_jobs::MACHINE, "first")
        .unwrap();
    let first = "first".to_string();
    let files = |doc: &Document, name: &str| doc.output(name).unwrap().files;

    doc.set_output_machine(&first, "router");
    assert_eq!(doc.job.outputs[0].machine, "router");
    assert_eq!(files(&doc, &first), Files::PerTool, "on GRBL");
    let added = doc.add_output("router");
    assert_eq!(doc.output(&added).unwrap().machine, "router");
    assert_eq!(files(&doc, &added), Files::PerTool, "added on GRBL");
    doc.set_output_machine(&first, "mill");
    assert_eq!(files(&doc, &first), Files::PerTool, "on CutControl");
    doc.set_output_machine(&first, crate::test_jobs::MACHINE);
    assert_eq!(files(&doc, &first), Files::PerSetup, "back on Masso");

    doc.output_mut(&first).unwrap().files = Files::PerOperation;
    doc.set_output_machine(&first, "router");
    assert_eq!(files(&doc, &first), Files::PerOperation, "as chosen");
}

/// A post changed on a machine puts out of date the NC programs on that
/// machine, and no other: the post is the machine's (decision 0081), and two
/// NC programs on two machines of one post are each their own.
#[test]
fn a_machines_post_changed_puts_only_its_programs_out_of_date() {
    let (mut doc, _) = quick_example();
    load(&mut doc);
    let mut other = doc.job.outputs[0].clone();
    other.name = "other".into();
    other.machine = "other machine".into();
    other.folder = Some("other".into());
    doc.job
        .machines
        .insert("other machine".into(), Machine::default());
    doc.job.outputs.push(other);
    for o in ["masso", "other"] {
        let p = posted(&doc, o);
        doc.record_posted(&p);
    }
    assert_eq!(state(&mut doc, "masso"), OutputState::Current);
    assert_eq!(state(&mut doc, "other"), OutputState::Current);
    let first = doc.job.outputs[0].machine.clone();
    doc.job.machines.get_mut(&first).unwrap().post = "grbl".into();
    assert!(matches!(
        state(&mut doc, "masso"),
        OutputState::OutOfDate(_)
    ));
    assert_eq!(
        state(&mut doc, "other"),
        OutputState::Current,
        "another machine's"
    );
    doc.job.machines.get_mut(&first).unwrap().post = "masso".into();
    assert_eq!(state(&mut doc, "masso"), OutputState::Current, "back");
}

/// Not output; output and current once recorded; out of date, saying what
/// changed, once an operation it writes changes; current again once that is
/// undone. Recording is no edit to undo, and the job wants saving.
#[test]
fn an_nc_program_stands_by_what_it_wrote() {
    let (mut doc, _) = quick_example();
    load(&mut doc);
    assert_eq!(state(&mut doc, "masso"), OutputState::NotOutput);
    let undo = doc.undo_name();
    let p = posted(&doc, "masso");
    doc.record_posted(&p);
    assert_eq!(state(&mut doc, "masso"), OutputState::Current);
    assert_eq!(doc.undo_name(), undo, "no edit to undo");
    assert!(doc.dirty(), "recorded, the job wants saving");

    doc.operation_mut("top", 1).unwrap().passes.stepover = 1.0;
    doc.checkpoint();
    match state(&mut doc, "masso") {
        OutputState::OutOfDate(why) => {
            assert!(why.contains("operation 'finish' of 'top'"), "{why}");
        }
        other => panic!("{other:?}"),
    }
    doc.undo();
    assert_eq!(state(&mut doc, "masso"), OutputState::Current, "undone");
    // Opened again, with nothing kept of this session but the job: the
    // operation changed is still named, from what was recorded of each.
    let mut again = Document::opened(1, doc.path.clone(), doc.job.clone());
    load(&mut again);
    assert_eq!(state(&mut again, "masso"), OutputState::Current);
    again.operation_mut("top", 1).unwrap().passes.stepover = 1.0;
    again.checkpoint();
    match state(&mut again, "masso") {
        OutputState::OutOfDate(why) => {
            assert_eq!(
                why,
                "operation 'finish' of 'top' has changed since it was output"
            );
        }
        other => panic!("{other:?}"),
    }
    // While its files are written, a spinner.
    doc.writing_output("masso", true);
    assert_eq!(doc.output_state("masso"), OutputState::Writing);
    doc.writing_output("masso", false);
}

/// Posting from the app records what was posted, of the models as they were
/// loaded, without making the result out of date; an NC program that posts by
/// itself wants writing once its every setup is generated and passed, and no
/// longer once written; never where whether it is current is not known, nor
/// where a check failed.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn posting_records_and_posts_by_itself_once() {
    let (mut doc, dir) = quick_example();
    load(&mut doc);
    doc.job.outputs[0].auto = true;
    assert!(doc.outputs_to_post().is_empty(), "not generated");
    let machine = doc.job.outputs[0].machine.clone();
    generate(&mut doc, &dir, "top", Some(&machine));
    let status = doc.status("top");
    assert!(
        matches!(status, Status::Verified | Status::Warnings),
        "{status:?}"
    );
    doc.refresh_standings();
    assert_eq!(doc.outputs_to_post(), ["masso"]);

    // Written as the app writes it, into a folder of the test's own.
    let out = std::env::temp_dir().join(format!("camcraft-doc-post-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    doc.job.outputs[0].folder = Some(out.display().to_string());
    doc.checkpoint();
    let runs = doc.runs_for_output("masso");
    let outputs: Vec<&NcProgram> = doc.job.outputs.iter().collect();
    let models = doc.model_contents();
    let plan = camcraft_session::plan_posting_with(
        &doc.job,
        &outputs,
        &|i, m| {
            runs.iter()
                .find(|(j, n, _)| *j == i && n.as_deref() == m)
                .map(|(.., r)| r)
        },
        &doc.dir(),
        (None, None),
        &mut camcraft_session::posting::fingerprint::known(&models),
    )
    .unwrap();
    // The panel names the files as the posting does.
    let named = |plan: &camcraft_session::Posting| -> Vec<String> {
        plan.programs
            .iter()
            .filter(|p| p.output == "masso")
            .map(|p| p.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    };
    assert_eq!(doc.output_files("masso"), named(&plan));
    camcraft_session::write_posting(&plan, false).unwrap();
    let undo = doc.undo_name();
    doc.record_posted(&plan.posted);
    assert_eq!(doc.undo_name(), undo);
    assert_eq!(doc.status("top"), status, "the result stands");
    assert_eq!(state(&mut doc, "masso"), OutputState::Current);
    assert!(doc.outputs_to_post().is_empty(), "written once");
    let _ = std::fs::remove_dir_all(&out);

    // Its model loading again: not known, and not posted by itself, though
    // its setup is generated and passed and what was recorded is not what is
    // worked out now.
    let model = doc.job.models[0].name.clone();
    let key = ModelKey::of(&doc.dir(), &doc.job.models[0], doc.job.tolerance);
    let kept = doc
        .models
        .insert(model.clone(), ModelSlot::Loading(key))
        .unwrap();
    doc.job.outputs[0].setups[0].posted = Some("another".into());
    assert!(matches!(state(&mut doc, "masso"), OutputState::NotKnown(_)));
    // What its file says is not known while it loads, so neither is whether
    // the run made from it stands (decision 0086): it reads out of date, and
    // is not generated while the model loads.
    assert_eq!(doc.status("top"), Status::Stale, "not known to stand");
    assert_eq!(
        doc.cannot_generate("top", None),
        Some(format!("'{model}' is loading"))
    );
    assert!(doc.outputs_to_post().is_empty(), "not known");
    doc.models.insert(model, kept);
    assert!(matches!(
        state(&mut doc, "masso"),
        OutputState::OutOfDate(_)
    ));
    assert_eq!(doc.outputs_to_post(), ["masso"], "known, and out of date");
    doc.job.outputs[0].setups[0].posted = Some(plan.posted[0].fingerprint.clone());

    // Changed and generated again, but a check failed: not posted by itself.
    doc.operation_mut("top", 1).unwrap().passes.stepover = 1.25;
    doc.invalidate_changed_operations();
    generate(&mut doc, &dir, "top", Some(&machine));
    let state_of = doc.setups.get_mut("top").unwrap();
    let ran = &mut state_of.ran.as_mut().unwrap().ran;
    ran.checks.groups[1].findings[0].level = camcraft_session::checks::Level::Fail;
    assert_eq!(doc.status("top"), Status::Refused);
    doc.refresh_standings();
    assert!(doc.outputs_to_post().is_empty(), "a check failed");
}

/// A setup written by NC programs on two machines is generated once for
/// each, each postable from its own run; the view shows the selected NC
/// program's machine's, else the first's; the dot is the worse; and changing
/// one NC program's machine keeps the other's result.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_setup_is_generated_for_each_machine() {
    let (mut doc, dir) = quick_example();
    doc.job.machines.insert("bare".into(), Machine::default());
    doc.job.machines.insert(
        "nose".into(),
        Machine {
            nose: vec![HolderSegment::cylinder(30.0, 30.0)],
            ..Machine::default()
        },
    );
    doc.job.outputs[0].machine = "bare".into();
    let mut b = doc.job.outputs[0].clone();
    b.name = "other".into();
    b.machine = "nose".into();
    b.setups[0].file = Some("top_nose".into());
    doc.job.outputs.push(b);
    assert_eq!(doc.job.machines_of(0), [Some("bare"), Some("nose")]);
    assert_eq!(doc.shown_machine(0), Some("bare"), "the first's");

    generate(&mut doc, &dir, "top", Some("bare"));
    assert_eq!(doc.status_for("top", Some("nose")), Status::NotRun);
    assert_eq!(
        doc.worst_status("top"),
        Status::NotRun,
        "the worse of the two"
    );
    assert!(
        doc.output_blocker("other")
            .is_some_and(|w| w.contains("machine 'nose'"))
    );
    generate(&mut doc, &dir, "top", Some("nose"));
    for m in ["bare", "nose"] {
        let s = doc.status_for("top", Some(m));
        assert!(
            matches!(s, Status::Verified | Status::Warnings | Status::Refused),
            "{m}: {s:?}"
        );
    }
    let runs: Vec<Ran> = ["masso", "other"]
        .iter()
        .map(|o| doc.runs_for_output(o).remove(0).2)
        .collect();
    assert_eq!(runs[0].machine.as_deref(), Some("bare"));
    assert_eq!(runs[1].machine.as_deref(), Some("nose"));
    assert!(doc.output_blocker("masso").is_none() && doc.output_blocker("other").is_none());

    // Which machine's run is shown is a choice of its own (decision 0093):
    // selecting an NC program changes nothing; choosing the machine does,
    // and it is kept through other selections.
    doc.follow_shown_machines();
    assert_eq!(doc.setups["top"].machine.as_deref(), Some("bare"));
    doc.select(Selection::Output("other".into()));
    doc.follow_shown_machines();
    assert_eq!(doc.setups["top"].machine.as_deref(), Some("bare"));
    doc.run_on("top", "nose");
    assert_eq!(doc.shown_machine(0), Some("nose"));
    doc.select(Selection::Output("masso".into()));
    doc.follow_shown_machines();
    assert_eq!(doc.setups["top"].machine.as_deref(), Some("nose"));
    assert_eq!(
        doc.setups["top"]
            .ran
            .as_ref()
            .unwrap()
            .ran
            .machine
            .as_deref(),
        Some("nose")
    );

    // The other NC program put on another machine: the first's result stands.
    let before = doc.status_for("top", Some("bare"));
    doc.job.machines.insert("third".into(), Machine::default());
    doc.output_mut("other").unwrap().machine = "third".into();
    assert_eq!(
        doc.shown_machine(0),
        Some("bare"),
        "the machine chosen writes it no more: the first's again"
    );
    doc.invalidate_changed_operations();
    assert_eq!(doc.status_for("top", Some("bare")), before);
    assert_eq!(doc.status_for("top", Some("third")), Status::NotRun);
}

/// What the checks of `ran` found, each as a line, with its group.
fn findings(ran: &Ran) -> Vec<String> {
    ran.checks
        .groups
        .iter()
        .flat_map(|g| g.findings.iter().map(move |f| f.line(g)))
        .collect()
}

/// `doc`'s example on two machines: one that says nothing of its spindle's
/// nose, and one whose nose is wide; the roughing tool held short, so the
/// wide nose comes down onto the block; and the finish trimmed as
/// `trimmed` says. An NC program on each.
fn on_two_machines(doc: &mut Document, trimmed: bool) {
    doc.job.machines.insert("bare".into(), Machine::default());
    doc.job.machines.insert(
        "nose".into(),
        Machine {
            spindle: "ER20".into(),
            nose: vec![HolderSegment::cylinder(40.0, 30.0)],
            ..Machine::default()
        },
    );
    let rough = doc.job.tools.get_mut("rough-6-flat").unwrap();
    rough.flute_length = Some(8.0);
    rough.stickout = Some(10.0);
    if !trimmed {
        doc.job.setups[0].operations[1].passes.holder.mode = HolderMode::Off;
    }
    doc.job.outputs[0].machine = "bare".into();
    let mut b = doc.job.outputs[0].clone();
    b.name = "other".into();
    b.machine = "nose".into();
    b.setups[0].file = Some("top_nose".into());
    doc.job.outputs.push(b);
}

/// The run of setup `top` of `doc`'s job for `machine`, every operation
/// worked out afresh, as before a run for one machine took anything from a
/// run for another.
fn afresh(doc: &Document, dir: &Path, machine: &str) -> Ran {
    let job = doc.job.clone();
    let loaded = load_models(&job, dir, &[0]).unwrap();
    let control = Control::new(job.setups[0].operations.len());
    control.simulate_coarsely();
    run_setup_watched(
        &job,
        0,
        Some(machine),
        &models_of(&loaded),
        &[],
        LaidOut::Nothing,
        &control,
        &Threads::all().unwrap(),
        &mut |_| {},
    )
    .unwrap()
}

/// That `kept`, a run that took from another machine's, is `fresh`, the run
/// worked out afresh: the same moves, what the rest of the tool met, what
/// was said, and what its checks found.
fn same_run(kept: &Ran, fresh: &Ran) {
    assert_eq!(kept.result.operations.len(), fresh.result.operations.len());
    for (k, f) in kept.result.operations.iter().zip(&fresh.result.operations) {
        assert_eq!(k.path, f.path, "{}: the moves", f.name);
        assert_eq!(k.contacts, f.contacts, "{}: what the holder met", f.name);
        assert_eq!(k.warnings, f.warnings, "{}: what is said", f.name);
    }
    assert_eq!(findings(kept), findings(fresh), "the checks");
}

/// A setup cut on two machines is worked out once for what neither changes
/// ([decision 0075]): with no trimming the second machine's run keeps both
/// operations of the first's, reads what the rest of the tool meets as it
/// holds it, and is the run worked out afresh for it, its own checks
/// included: the wide nose meets the block (CC108) and the bare machine has
/// no nose to meet it. A change to the machine keeps what it cannot change.
/// With the finish trimmed, the finish is worked out for each.
///
/// [decision 0075]: ../../../../docs/decisions/0075-nc-programs.md
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_setup_on_two_machines_is_worked_out_once() {
    let (mut doc, dir) = quick_example();
    on_two_machines(&mut doc, false);
    generate(&mut doc, &dir, "top", Some("bare"));
    let plans = doc.plans_for(0, Some("nose"), None);
    assert!(
        plans.iter().all(|p| matches!(p, Plan::Keep(_))),
        "{plans:?}"
    );
    generate(&mut doc, &dir, "top", Some("nose"));
    let runs: Vec<Ran> = ["masso", "other"]
        .iter()
        .map(|o| doc.runs_for_output(o).remove(0).2)
        .collect();
    assert!(
        runs[1]
            .result
            .operations
            .iter()
            .all(|o| o.made == Made::Kept)
    );
    same_run(&runs[1], &afresh(&doc, &dir, "nose"));
    let cc108 = |ran: &Ran| ran.checks.failures().any(|(_, f)| f.code == "CC108");
    assert!(!cc108(&runs[0]), "{:?}", findings(&runs[0]));
    assert!(cc108(&runs[1]), "{:?}", findings(&runs[1]));

    // The wide nose made narrower: out of date, and its run made again
    // keeps every path, to read them anew; the other machine's stands.
    doc.job.machines.get_mut("nose").unwrap().nose = vec![HolderSegment::cylinder(20.0, 30.0)];
    doc.invalidate_changed_operations();
    assert_eq!(doc.status_for("top", Some("nose")), Status::Stale);
    assert!(matches!(
        doc.status_for("top", Some("bare")),
        Status::Verified | Status::Warnings
    ));
    let plans = doc.plans_for(0, Some("nose"), None);
    assert!(
        plans.iter().all(|p| matches!(p, Plan::Keep(_))),
        "{plans:?}"
    );

    // Trimmed, the finish is the machine's to change: worked out for each,
    // the roughing kept.
    let (mut doc, dir) = quick_example();
    on_two_machines(&mut doc, true);
    generate(&mut doc, &dir, "top", Some("bare"));
    let plans = doc.plans_for(0, Some("nose"), None);
    assert!(
        matches!(plans.as_slice(), [Plan::Keep(_), Plan::Make(_)]),
        "{plans:?}"
    );
    generate(&mut doc, &dir, "top", Some("nose"));
    let nose = doc.runs_for_output("other").remove(0).2;
    assert_eq!(nose.result.operations[0].made, Made::Kept);
    assert_eq!(nose.result.operations[1].made, Made::Generated);
    same_run(&nose, &afresh(&doc, &dir, "nose"));
}

/// While the run for one machine is in flight, the other machine's waits
/// for it, to take from it, and is let go once it is not; with every
/// operation the machine's to change, neither waits.
#[test]
fn a_second_machine_waits_for_the_first_to_take_from_it() {
    let (mut doc, _) = quick_example();
    on_two_machines(&mut doc, false);
    doc.started_for("top", Some("bare"), Control::new(2), &[]);
    assert!(doc.waits_for_another("top", Some("nose")));
    assert!(!doc.waits_for_another("top", Some("bare")));
    doc.generate_after("top", Some("nose"));
    assert!(doc.waited_runs().is_empty(), "still waiting");
    doc.stop_generating("top");
    assert!(doc.waited_runs().is_empty(), "stopped, it is not asked for");

    let (mut doc, _) = quick_example();
    on_two_machines(&mut doc, true);
    doc.job.setups[0].operations[0].passes.holder.mode = HolderMode::Trim;
    doc.started_for("top", Some("bare"), Control::new(2), &[]);
    assert!(!doc.waits_for_another("top", Some("nose")));
}
