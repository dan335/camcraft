//! The document's machines and programs: their edits, undo and the renames carried
//! through them; whether each is posted and current; posting recorded; posting
//! by itself; and a setup generated for each machine that cuts it.

use std::path::Path;

use super::*;
use camcraft_engine::run::{Made, Plan};
use camcraft_job::{Files, HolderMode, HolderSegment, JobMachine, Machine, Program};
use camcraft_session::{LaidOut, Ran, load_models, models_of, run_setup_watched};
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

/// Each program of machine `machine` of `doc` recorded as posted now.
fn record_all(doc: &mut Document, machine: &str) {
    for p in doc.machine(machine).unwrap().programs.clone() {
        let posted = crate::test_jobs::would_record(doc, (machine, &p.setup));
        crate::test_jobs::record(doc, &posted);
    }
}

/// The files the programs of machine `machine` of `doc` write.
fn files_on(doc: &Document, machine: &str) -> Vec<String> {
    let of = doc.job.programs().filter(|of| of.machine.name == machine);
    of.flat_map(|of| doc.label_of(of).1).collect()
}

/// `doc`'s copy of a machine as the library has it, renamed there to `to`.
fn renamed(doc: &mut Document, from: &str, to: &str) {
    let kept = doc.history.steps_mut().map(|step| &mut step.job);
    for job in [&mut doc.job, &mut doc.checkpoint].into_iter().chain(kept) {
        if let Some(m) = job.machine_mut(from) {
            m.name = to.into();
        }
    }
    doc.machine_renamed(from, to);
}

/// The first program of NC program `output` of `doc`.
fn first_of(doc: &Document, output: &str) -> ProgramId {
    let o = doc.machine(output).unwrap();
    (output.to_string(), o.programs[0].setup.clone())
}

/// Where the first program of NC program `output` of `doc` stands, worked out again where the job
/// or what is loaded has changed.
fn state(doc: &mut Document, output: &str) -> ProgramState {
    doc.refresh_standings();
    doc.program_state(&first_of(doc, output))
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
        files_on(&doc, "router"),
        ["top-01-rough.nc", "top-02-finish.nc"]
    );
    doc.operation_mut("top", 0).unwrap().enabled = false;
    assert_eq!(files_on(&doc, "router"), ["top-02-finish.nc"]);
    let o = doc.machine_mut("router").unwrap();
    o.files = camcraft_job::Files::PerSetup;
    o.programs[0].file = Some("jig_top".into());
    assert_eq!(files_on(&doc, "router"), ["jig_top.nc"]);
    let o = doc.machine_mut("router").unwrap();
    o.programs[0].operations = Some(vec!["rough".into()]);
    assert!(files_on(&doc, "router").is_empty(), "its one turned off");
    assert!(files_on(&doc, "none").is_empty());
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
    let o = doc.machine_mut("router").unwrap();
    o.files = camcraft_job::Files::PerTool;
    assert_eq!(
        files_on(&doc, "router"),
        ["top-01-T1.nc", "top-02-T2.nc", "top-03-T1.nc"]
    );
    doc.operation_mut("top", 1).unwrap().enabled = false;
    assert_eq!(
        files_on(&doc, "router"),
        ["top-01-T1.nc"],
        "the rough and the rough again, one after the other once the finish is off"
    );
    doc.operation_mut("top", 1).unwrap().enabled = true;

    let machine = doc.job.machines[0].name.clone();
    let blocked = |doc: &Document| {
        doc.program_blocker(&first_of(doc, "router"))
            .is_some_and(|w| w.contains("cannot change tools inside a program"))
    };
    for post in ["cutcontrol", "grbl"] {
        doc.job.spec_mut(&machine).unwrap().post = post.into();
        doc.machine_mut("router").unwrap().programs[0].operations = None;
        for (files, refused) in [
            (camcraft_job::Files::PerSetup, true),
            (camcraft_job::Files::PerTool, false),
            (camcraft_job::Files::PerOperation, false),
        ] {
            doc.machine_mut("router").unwrap().files = files;
            assert_eq!(blocked(&doc), refused, "{post} {files:?}");
        }
        // One tool in the setup: one file of it can be posted.
        doc.machine_mut("router").unwrap().files = camcraft_job::Files::PerSetup;
        doc.machine_mut("router").unwrap().programs[0].operations =
            Some(vec!["rough".into(), "rough again".into()]);
        assert!(!blocked(&doc), "{post}");
    }
    // A post that changes tools by M6 posts one file of two tools.
    doc.job.spec_mut(&machine).unwrap().post = "masso".into();
    doc.machine_mut("router").unwrap().programs[0].operations = None;
    assert!(!blocked(&doc));
}

/// The numbers the machine of `doc`'s first NC program gives tools.
fn numbers(doc: &mut Document) -> &mut std::collections::BTreeMap<String, u32> {
    let machine = doc.job.machines[0].name.clone();
    &mut doc.job.spec_mut(&machine).unwrap().tool_numbers
}

/// The numbers an NC program's machine gives tools: the files named for a
/// tool take the machine's number; an edit of them is one undo, named for
/// the machine and shown in its NC program; two tools typed one number are a
/// clash; and saved, a machine keeps no number for a tool the job no longer
/// uses.
#[test]
fn a_machines_tool_numbers_name_files_and_are_undone() {
    let (mut doc, _) = quick_example();
    doc.machine_mut("router").unwrap().files = camcraft_job::Files::PerTool;
    doc.checkpoint();
    let machine = doc.job.machines[0].name.clone();
    numbers(&mut doc).insert("finish-6-ball".into(), 12);
    assert_eq!(files_on(&doc, "router"), ["top-01-T1.nc", "top-02-T12.nc"]);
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
        Selection::Machine("router".into()),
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
        saved.spec(&machine).unwrap().tool_numbers.is_empty(),
        "the finish is gone"
    );
    let given = &saved.spec(&machine).unwrap().given_numbers;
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
    record_all(&mut doc, "router");
    let posted_job = doc.job.clone();
    match state(&mut doc, "router") {
        ProgramState::NotKnown(why) => assert!(why.contains("is still loading"), "{why}"),
        other => panic!("not loaded yet: {other:?}"),
    }
    load(&mut doc);
    assert_eq!(state(&mut doc, "router"), ProgramState::Current, "loaded");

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
            state(&mut doc, "router"),
            ProgramState::Current,
            "gone: {gone}"
        );
        doc.operation_mut("top", 1).unwrap().passes.stepover = stepover + 0.25;
        assert!(matches!(
            state(&mut doc, "router"),
            ProgramState::OutOfDate(_)
        ));
        doc.operation_mut("top", 1).unwrap().passes.stepover = stepover;
        assert_eq!(
            state(&mut doc, "router"),
            ProgramState::Current,
            "gone: {gone}"
        );
    }
    assert_eq!(errors(&doc), before, "nothing said");

    // Opened again: the model is loaded again, from the file as it is now.
    std::fs::copy(&other, dir.join("part.stl")).unwrap();
    let mut again = opened(&posted_job, &dir);
    assert!(matches!(
        state(&mut again, "router"),
        ProgramState::OutOfDate(_)
    ));
    std::fs::remove_file(dir.join("part.stl")).unwrap();
    let mut gone = opened(&posted_job, &dir);
    match state(&mut gone, "router") {
        ProgramState::NotKnown(why) => assert!(why.contains("could not be loaded"), "{why}"),
        other => panic!("failed to load: {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Machines are added, moved and removed, each one undo named as the other
/// edits are, and a setting of one, or of a program on it, named for it.
#[test]
fn machines_are_edited_and_undone() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    doc.checkpoint();
    let added = doc.add_machine("router", &Machine::posting("grbl"));
    assert_eq!(added, "router");
    assert_eq!(doc.selection, Selection::Machine(added));
    doc.checkpoint();
    assert_eq!(doc.undo_name().as_deref(), Some("add machine router"));
    doc.cut_setup("router", "Setup 1", true);
    assert!(doc.machine("router").unwrap().cuts("Setup 1"));
    doc.checkpoint();
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("add program on router of Setup 1")
    );
    doc.machine_mut("router").unwrap().auto = true;
    doc.checkpoint();
    assert_eq!(doc.undo_name().as_deref(), Some("auto of machine router"));
    doc.machine_mut("router").unwrap().programs[0].wcs = 55;
    doc.checkpoint();
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("wcs of program for Setup 1 on router")
    );
    doc.move_machine("router", -1);
    doc.checkpoint();
    let order: Vec<&str> = doc.job.machines.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(order, ["router", "My machine"]);
    assert_eq!(doc.undo_name().as_deref(), Some("reorder machines"));
    doc.remove_machine("router");
    doc.checkpoint();
    assert_eq!(doc.undo_name().as_deref(), Some("delete machine router"));
    assert_eq!(doc.selection, Selection::Programs);
    doc.undo();
    assert!(doc.machine("router").is_some(), "undone, it is back");
    assert_eq!(
        doc.selection,
        Selection::Machine("router".into()),
        "and shown"
    );
}

/// A machine removed while a program on it is posted, and put back by an undo:
/// the program is still being posted, until its posting ends, and then it is
/// not, whatever its machine is called by then.
#[test]
fn a_posting_ends_whatever_its_program_is_called() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    doc.checkpoint();
    let first = first_of(&doc, crate::test_jobs::MACHINE);
    let ticket = doc.begin_writing(&first);
    assert_eq!(doc.program_state(&first), ProgramState::Writing);
    doc.remove_machine(crate::test_jobs::MACHINE);
    doc.checkpoint();
    doc.undo();
    assert!(doc.machine(crate::test_jobs::MACHINE).is_some(), "back");
    doc.end_writing(ticket);
    assert_ne!(doc.program_state(&first), ProgramState::Writing);

    let ticket = doc.begin_writing(&first);
    renamed(&mut doc, crate::test_jobs::MACHINE, "router");
    let now = first_of(&doc, "router");
    assert_eq!(doc.program_state(&now), ProgramState::Writing);
    doc.end_writing(ticket);
    assert_ne!(doc.program_state(&now), ProgramState::Writing);
}

/// A setup renamed while its program is posted: what was written is recorded
/// on the program under its new name, so its files are still known as the
/// job's own; and undone back to the old name, there too. The same where its
/// machine is renamed in the library.
#[test]
fn a_program_renamed_while_it_posts_keeps_its_files() {
    let (mut doc, _) = quick_example();
    load(&mut doc);
    doc.checkpoint();
    let mut posted = crate::test_jobs::would_record(&doc, ("router", "top"));
    posted.files = vec![camcraft_job::PostedFile {
        name: "top.nc".into(),
        content: "abc".into(),
    }];
    let ticket = doc.begin_writing(&first_of(&doc, "router"));
    doc.rename_setup("top", "upper").unwrap();
    doc.checkpoint();
    renamed(&mut doc, "router", "shop");
    let writing = doc.writing(ticket).unwrap();
    assert_eq!(writing.now, ("shop".to_string(), "upper".to_string()));
    doc.end_writing(ticket);
    doc.record_posted(&writing, &posted);
    let kept = |doc: &Document| {
        let of = doc.job.programs().next().unwrap();
        (of.program.setup.clone(), of.program.posted_files.clone())
    };
    assert_eq!(kept(&doc), ("upper".into(), Some(posted.files.clone())));
    doc.undo();
    assert_eq!(kept(&doc), ("top".into(), Some(posted.files)));
}

/// The library calls a machine something else: its programs' runs, and where
/// each stands, are kept under the new name, with nothing generated again but
/// what names the machine.
#[test]
fn a_machine_renamed_keeps_where_its_programs_stand() {
    let (mut doc, _) = quick_example();
    load(&mut doc);
    record_all(&mut doc, "router");
    assert_eq!(state(&mut doc, "router"), ProgramState::Current);
    renamed(&mut doc, "router", "shop router");
    assert_eq!(state(&mut doc, "shop router"), ProgramState::Current);
}

/// A setup or an operation renamed or removed is carried through the NC
/// programs that write it, as part of that edit, named for it; undone, back.
#[test]
fn renames_are_carried_through_nc_programs() {
    let (mut doc, _) = quick_example();
    doc.job.machines[0].programs[0].operations = Some(vec!["finish".into()]);
    doc.checkpoint();
    doc.rename_operation("top", 1, "smooth").unwrap();
    doc.checkpoint();
    assert_eq!(
        doc.job.machines[0].programs[0].operations.as_deref(),
        Some(&["smooth".to_string()][..])
    );
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("rename operation finish to smooth")
    );
    doc.rename_setup("top", "upper").unwrap();
    doc.checkpoint();
    assert_eq!(doc.job.machines[0].programs[0].setup, "upper");
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("rename setup top to upper")
    );
    doc.remove_operation("upper", 1);
    doc.checkpoint();
    assert_eq!(
        doc.job.machines[0].programs[0].operations.as_deref(),
        Some(&[][..])
    );
    doc.remove_setup("upper");
    doc.checkpoint();
    assert!(doc.job.machines[0].programs.is_empty());
    assert_eq!(doc.undo_name().as_deref(), Some("delete setup upper"));
    doc.undo();
    doc.undo();
    doc.undo();
    assert_eq!(doc.job.machines[0].programs[0].setup, "top");
    assert_eq!(
        doc.job.machines[0].programs[0].operations.as_deref(),
        Some(&["smooth".to_string()][..])
    );
    doc.job.check_machines().unwrap();
}

/// A new job started on a machine has one program on it, written beside the
/// job, and nothing to save or undo; a setup added is cut on every machine that
/// cuts every setup, and on no other.
#[test]
fn a_new_setup_is_written_where_every_setup_is() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    assert_eq!(doc.job.machines.len(), 1);
    let m = &doc.job.machines[0];
    assert_eq!(m.name, crate::test_jobs::MACHINE);
    assert_eq!(m.programs[0].folder, None);
    assert_eq!(doc.undo_name(), None);
    doc.job.check_machines().unwrap();
    let second = doc.add_setup();
    assert!(doc.job.machines[0].cuts(&second));
    // One that writes only the first.
    doc.job.machines.push(JobMachine {
        programs: vec![Program::new("Setup 1")],
        ..JobMachine::new("first only", Machine::default())
    });
    let third = doc.add_setup();
    assert!(doc.job.machines[0].cuts(&third));
    assert!(!doc.machine("first only").unwrap().cuts(&third));
    // A copy is written wherever the original is.
    let copy = doc.duplicate_setup("Setup 1").unwrap();
    assert!(doc.machine("first only").unwrap().cuts(&copy));
}

/// A new job with no machine to start on has no program and shows no tool's
/// number, until a machine is put in it: called what the library calls it, and
/// cutting every setup. A job has a machine once: chosen again, it is selected.
/// Two of one name are told apart. Changed for another, its programs are cut on
/// that one, which may not be one the job has.
#[test]
fn a_machine_is_put_in_a_job_once() {
    let machine = |id: &str| Machine {
        id: Some(id.into()),
        ..Machine::posting("grbl")
    };
    let (router, mill) = (machine("r"), machine("m"));
    let mut doc = Document::untitled(1, camcraft_job::LengthUnit::Mm, None);
    assert!(doc.job.machines.is_empty());
    doc.job.check_machines().unwrap();
    doc.job.tools.insert("t".into(), Default::default());
    assert_eq!(doc.tool_number("Setup 1", "t"), None);

    assert_eq!(doc.add_machine("router", &router), "router");
    assert!(doc.machine("router").unwrap().cuts("Setup 1"));
    assert_eq!(doc.tool_number("Setup 1", "t").unwrap().number, 1);
    doc.select(Selection::Job);
    assert_eq!(doc.add_machine("router", &router), "router");
    assert_eq!(doc.job.machines.len(), 1);
    assert_eq!(doc.selection, Selection::Machine("router".into()));
    assert_eq!(doc.add_machine("router", &machine("s")), "router (2)");
    let second = doc.machine("router (2)").unwrap();
    assert!(
        second.programs.is_empty(),
        "Setup 1 is on a machine already"
    );
    doc.job.check_machines().unwrap();

    doc.select(Selection::Machine("router".into()));
    assert_eq!(
        doc.change_machine("router", ("router", &router)).unwrap(),
        "router",
        "the same machine"
    );
    assert_eq!(
        doc.change_machine("router", ("mill", &mill)).unwrap(),
        "mill"
    );
    let now = doc.machine("mill").unwrap();
    assert!(now.cuts("Setup 1") && now.spec == mill);
    assert_eq!(doc.selection, Selection::Machine("mill".into()));
    assert!(doc.change_machine("router (2)", ("mill", &mill)).is_err());
    assert!(doc.machine("router (2)").is_some(), "left as it was");
}

/// Two machines, each with setups of its own and one they share, whose files
/// go into one folder under two names; a setup taken off a machine stays in
/// the job, and its row selected gives way to its machine's.
#[test]
fn several_machines_cut_several_setups() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    let first = crate::test_jobs::MACHINE;
    doc.add_machine("mill", &Machine::posting("grbl"));
    doc.cut_setup("mill", "Setup 1", true);
    doc.add_setup_to("mill");
    let on = |doc: &Document, o: &str| -> Vec<(String, String)> {
        let setups = doc.machine(o).unwrap().programs.iter();
        setups.map(|s| (s.setup.clone(), s.file_name())).collect()
    };
    let pair = |s: &str, f: &str| (s.to_string(), f.to_string());
    let shared = on(&doc, "mill");
    assert_eq!(shared.len(), 2);
    assert_eq!(on(&doc, first).len(), 2, "both wrote every setup there was");
    assert_ne!(shared[0].1, on(&doc, first)[0].1);
    doc.job.check_machines().unwrap();

    let row = Selection::Program(first.into(), "Setup 2".into());
    doc.select(row.clone());
    renamed(&mut doc, first, "router");
    assert_eq!(
        doc.selection,
        Selection::Program("router".into(), "Setup 2".into())
    );
    doc.rename_setup("Setup 2", "back").unwrap();
    assert_eq!(
        doc.selection,
        Selection::Program("router".into(), "back".into())
    );
    doc.delete_selected();
    assert_eq!(doc.selection, Selection::Machine("router".into()));
    assert_eq!(on(&doc, "router"), [pair("Setup 1", "Setup-1")]);
    assert!(doc.setup("back").is_some(), "still in the job");
    assert!(doc.machine("mill").unwrap().cuts("back"));
}

/// A new setup's files are named after the job and the setup: once the job is
/// saved, under its name, and again under another; as the setup is renamed;
/// and two jobs in one folder want two files. A name typed, one already posted
/// and one an older job leaves out are left alone.
#[test]
fn new_files_are_named_after_the_job() {
    let dir = std::env::temp_dir().join(format!("camcraft-names-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    let names = |doc: &Document| -> Vec<String> {
        let setups = doc.job.machines[0].programs.iter();
        setups.map(|s| s.file_name()).collect()
    };
    assert_eq!(names(&doc), ["Setup-1"]);
    doc.job.unit = camcraft_job::LengthUnit::Inch;
    doc.checkpoint();
    doc.save_to(&dir.join("fruit bowl.camcraft")).unwrap();
    assert_eq!(names(&doc), ["fruit-bowl-Setup-1"]);
    assert!(!doc.dirty());
    doc.undo();
    assert_eq!(names(&doc), ["fruit-bowl-Setup-1"], "undone past the save");
    doc.redo();

    doc.add_setup();
    doc.rename_setup("Setup 2", "back").unwrap();
    assert_eq!(names(&doc), ["fruit-bowl-Setup-1", "fruit-bowl-back"]);
    let copy = doc.duplicate_setup("back").unwrap();
    assert_eq!(
        names(&doc)[2],
        format!("fruit-bowl-{}", copy.replace(' ', "-"))
    );
    doc.add_machine("mill", &Machine::posting("grbl"));
    doc.cut_setup("mill", "back", true);
    let mill = |doc: &Document| doc.machine("mill").unwrap().programs[0].file_name();
    assert_eq!(mill(&doc), "fruit-bowl-back-mill");

    doc.job.machines[0].programs[2].file = Some("mine".into());
    doc.job.machines[0].programs[1].file = None;
    doc.save_to(&dir.join("plate.camcraft")).unwrap();
    assert_eq!(names(&doc), ["plate-Setup-1", "back", "mine"]);
    assert_eq!(mill(&doc), "plate-back-mill");
    doc.job.machines[0].programs[0].posted = Some("posted".into());
    doc.save_to(&dir.join("plate.camcraft")).unwrap();
    assert_eq!(names(&doc)[0], "plate-Setup-1");
    doc.job.check_machines().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The tree calls a setup under a machine by its file, or, of several, by
/// what they all start with, and lists them.
#[test]
fn a_setup_under_a_machine_is_called_by_its_file() {
    let (mut doc, _) = quick_example();
    let label = |doc: &Document| doc.label_of(doc.job.programs().next().unwrap());
    doc.job.machines[0].files = Files::PerSetup;
    assert_eq!(label(&doc), ("top.nc".into(), vec!["top.nc".into()]));
    doc.job.machines[0].files = Files::PerOperation;
    let (name, files) = label(&doc);
    assert_eq!(name, "top");
    assert!(files.len() > 1 && files.iter().all(|f| f.starts_with("top-")));
    doc.job.machines[0].files = Files::PerSetup;
    doc.job.machines[0].programs[0].operations = Some(Vec::new());
    assert_eq!(label(&doc), ("top.nc".into(), Vec::new()));
}

/// Each setup on a machine has a folder of its own. One put on the machine
/// later goes beside the others where they share one, and beside the job where
/// they do not; the same name in two folders is two files.
#[test]
fn each_setup_has_its_folder() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    let first = crate::test_jobs::MACHINE;
    let folder = |doc: &Document, o: &str, s: &str| {
        doc.machine(o).unwrap().program(s).unwrap().folder.clone()
    };
    let folders = |doc: &Document| {
        let of = doc.programs().into_iter();
        of.map(|p| doc.program_folder(&p))
            .collect::<std::collections::HashSet<_>>()
            .len()
    };
    doc.job.machines[0].programs[0].folder = Some("nc".into());
    let second = doc.add_setup();
    assert_eq!(folder(&doc, first, &second).as_deref(), Some("nc"));
    assert_eq!(folders(&doc), 1);
    doc.job.machines[0].programs[1].folder = Some("other".into());
    let third = doc.add_setup();
    assert_eq!(folder(&doc, first, &third), None);
    assert_eq!(folders(&doc), 3);

    doc.add_machine("mill", &Machine::posting("grbl"));
    doc.cut_setup("mill", "Setup 1", true);
    let entry = doc.machine("mill").unwrap().program("Setup 1").unwrap();
    assert_eq!(entry.file, None, "no other of the name beside the job");
    doc.job.check_machines().unwrap();
}

/// Two setups on one machine are two programs: each is written, stands and is
/// posted by itself, so one changed or never written says nothing of the other.
#[test]
fn each_program_stands_by_itself() {
    let (mut doc, _) = quick_example();
    load(&mut doc);
    let back = doc.duplicate_setup("top").unwrap();
    let (top, back) = (
        ("router".to_string(), "top".to_string()),
        ("router".into(), back),
    );
    assert_eq!(doc.programs(), [top.clone(), back.clone()]);
    let first = crate::test_jobs::would_record(&doc, ("router", "top"));
    crate::test_jobs::record(&mut doc, &first);
    doc.refresh_standings();
    assert_eq!(doc.program_state(&top), ProgramState::Current);
    assert_eq!(doc.program_state(&back), ProgramState::NotPosted);
    record_all(&mut doc, "router");
    doc.operation_mut("top", 1).unwrap().passes.stepover = 1.0;
    doc.refresh_standings();
    assert!(matches!(
        doc.program_state(&top),
        ProgramState::OutOfDate(_)
    ));
    assert_eq!(doc.program_state(&back), ProgramState::Current);
    doc.begin_writing(&back);
    assert_ne!(doc.program_state(&top), ProgramState::Writing);
}

/// The files a machine gets as the app puts it in a job follow its post
/// (decision 0111): one for each setup where it changes tools inside a program,
/// one for each tool where it cannot, GRBL's or CutControl's. Changed for
/// another machine, they follow that one's post while they are still as the last
/// one's has them; chosen otherwise, they are kept.
#[test]
fn a_machine_that_cannot_change_tools_writes_a_file_for_each_tool() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    assert_eq!(doc.job.machines[0].files, Files::PerSetup, "on Masso");
    let (router, mill) = (Machine::posting("grbl"), Machine::posting("cutcontrol"));
    let files = |doc: &Document| doc.job.machines[0].files;
    let change = |doc: &mut Document, name: &str, spec: &Machine| {
        let from = doc.job.machines[0].name.clone();
        doc.change_machine(&from, (name, spec)).unwrap();
        assert_eq!(doc.job.machines[0].name, name);
    };
    change(&mut doc, "router", &router);
    assert_eq!(files(&doc), Files::PerTool, "on GRBL");
    change(&mut doc, "mill", &mill);
    assert_eq!(files(&doc), Files::PerTool, "on CutControl");
    let added = doc.add_machine("router", &router);
    assert_eq!(
        doc.machine(&added).unwrap().files,
        Files::PerTool,
        "added on GRBL"
    );
    doc.remove_machine(&added);
    change(&mut doc, "atc", &Machine::posting("masso"));
    assert_eq!(files(&doc), Files::PerSetup, "back on Masso");

    doc.job.machines[0].files = Files::PerOperation;
    change(&mut doc, "router", &router);
    assert_eq!(files(&doc), Files::PerOperation, "as chosen");
}

/// A post changed on a machine puts out of date the NC programs on that
/// machine, and no other: the post is the machine's (decision 0081), and two
/// NC programs on two machines of one post are each their own.
#[test]
fn a_machines_post_changed_puts_only_its_programs_out_of_date() {
    let (mut doc, _) = quick_example();
    load(&mut doc);
    let mut other = doc.job.machines[0].clone();
    other.name = "other".into();
    other.programs[0].folder = Some("other".into());
    doc.job.machines.push(other);
    for o in ["router", "other"] {
        record_all(&mut doc, o);
    }
    assert_eq!(state(&mut doc, "router"), ProgramState::Current);
    assert_eq!(state(&mut doc, "other"), ProgramState::Current);
    let first = doc.job.machines[0].name.clone();
    doc.job.spec_mut(&first).unwrap().post = "grbl".into();
    assert!(matches!(
        state(&mut doc, "router"),
        ProgramState::OutOfDate(_)
    ));
    assert_eq!(
        state(&mut doc, "other"),
        ProgramState::Current,
        "another machine's"
    );
    doc.job.spec_mut(&first).unwrap().post = "masso".into();
    assert_eq!(state(&mut doc, "router"), ProgramState::Current, "back");
}

/// Not output; output and current once recorded; out of date, saying what
/// changed, once an operation it writes changes; current again once that is
/// undone. Recording is no edit to undo, and the job wants saving.
#[test]
fn an_nc_program_stands_by_what_it_wrote() {
    let (mut doc, _) = quick_example();
    load(&mut doc);
    assert_eq!(state(&mut doc, "router"), ProgramState::NotPosted);
    let undo = doc.undo_name();
    record_all(&mut doc, "router");
    assert_eq!(state(&mut doc, "router"), ProgramState::Current);
    assert_eq!(doc.undo_name(), undo, "no edit to undo");
    assert!(doc.dirty(), "recorded, the job wants saving");

    doc.operation_mut("top", 1).unwrap().passes.stepover = 1.0;
    doc.checkpoint();
    match state(&mut doc, "router") {
        ProgramState::OutOfDate(why) => {
            assert!(why.contains("operation 'finish' of 'top'"), "{why}");
        }
        other => panic!("{other:?}"),
    }
    doc.undo();
    assert_eq!(state(&mut doc, "router"), ProgramState::Current, "undone");
    // Opened again, with nothing kept of this session but the job: the
    // operation changed is still named, from what was recorded of each.
    let mut again = Document::opened(1, doc.path.clone(), doc.job.clone());
    load(&mut again);
    assert_eq!(state(&mut again, "router"), ProgramState::Current);
    again.operation_mut("top", 1).unwrap().passes.stepover = 1.0;
    again.checkpoint();
    match state(&mut again, "router") {
        ProgramState::OutOfDate(why) => {
            assert_eq!(
                why,
                "operation 'finish' of 'top' has changed since it was posted"
            );
        }
        other => panic!("{other:?}"),
    }
    // While its files are written, a spinner.
    let masso = first_of(&doc, "router");
    let ticket = doc.begin_writing(&masso);
    assert_eq!(doc.program_state(&masso), ProgramState::Writing);
    doc.end_writing(ticket);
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
    doc.job.machines[0].auto = true;
    assert!(doc.programs_to_post().is_empty(), "not generated");
    let machine = doc.job.machines[0].name.clone();
    generate(&mut doc, &dir, "top", Some(&machine));
    let status = doc.status("top");
    assert!(
        matches!(status, Status::Verified | Status::Warnings),
        "{status:?}"
    );
    doc.refresh_standings();
    assert_eq!(doc.programs_to_post(), [first_of(&doc, "router")]);

    // Written as the app writes it, into a folder of the test's own.
    let out = std::env::temp_dir().join(format!("camcraft-doc-post-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    doc.job.machines[0].programs[0].folder = Some(out.display().to_string());
    doc.checkpoint();
    let (.., ran) = doc.run_for_program(&first_of(&doc, "router")).unwrap();
    let programs: Vec<_> = doc.job.programs().collect();
    let models = doc.model_contents();
    let plan = camcraft_session::plan_posting_with(
        &doc.job,
        &programs,
        &|_, _| Some(&ran),
        &doc.dir(),
        (None, None),
        &mut camcraft_session::posting::fingerprint::known(&models),
    )
    .unwrap();
    // The panel names the files as the posting does.
    let named: Vec<String> = plan
        .programs
        .iter()
        .map(|p| p.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(files_on(&doc, "router"), named);
    camcraft_session::write_posting(&plan, false).unwrap();
    let undo = doc.undo_name();
    crate::test_jobs::record(&mut doc, &plan.posted[0]);
    assert_eq!(doc.undo_name(), undo);
    assert_eq!(doc.status("top"), status, "the result stands");
    assert_eq!(state(&mut doc, "router"), ProgramState::Current);
    assert!(doc.programs_to_post().is_empty(), "written once");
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
    doc.job.machines[0].programs[0].posted = Some("another".into());
    assert!(matches!(
        state(&mut doc, "router"),
        ProgramState::NotKnown(_)
    ));
    // What its file says is not known while it loads, so neither is whether
    // the run made from it stands (decision 0086): it reads out of date, and
    // is not generated while the model loads.
    assert_eq!(doc.status("top"), Status::Stale, "not known to stand");
    assert_eq!(
        doc.cannot_generate("top", None),
        Some(format!("'{model}' is loading"))
    );
    assert!(doc.programs_to_post().is_empty(), "not known");
    doc.models.insert(model, kept);
    assert!(matches!(
        state(&mut doc, "router"),
        ProgramState::OutOfDate(_)
    ));
    assert_eq!(
        doc.programs_to_post(),
        [first_of(&doc, "router")],
        "known, and out of date"
    );
    doc.job.machines[0].programs[0].posted = Some(plan.posted[0].fingerprint.clone());

    // Changed and generated again, but a check failed: not posted by itself.
    doc.operation_mut("top", 1).unwrap().passes.stepover = 1.25;
    doc.invalidate_changed_operations();
    generate(&mut doc, &dir, "top", Some(&machine));
    let state_of = doc.setups.get_mut("top").unwrap();
    let ran = &mut state_of.ran.as_mut().unwrap().ran;
    ran.checks.groups[1].findings[0].level = camcraft_session::checks::Level::Fail;
    assert_eq!(doc.status("top"), Status::Refused);
    doc.refresh_standings();
    assert!(doc.programs_to_post().is_empty(), "a check failed");
}

/// A setup written by NC programs on two machines is generated once for
/// each, each postable from its own run; the view shows the selected NC
/// program's machine's, else the first's; the dot is the worse; and changing
/// one NC program's machine keeps the other's result.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_setup_is_generated_for_each_machine() {
    let (mut doc, dir) = quick_example();
    doc.job.machines[0].name = "bare".into();
    doc.job.machines[0].spec = Machine::default();
    let mut b = doc.job.machines[0].clone();
    b.name = "nose".into();
    b.spec.nose = vec![HolderSegment::cylinder(30.0, 30.0)];
    b.programs[0].file = Some("top_nose".into());
    doc.job.machines.push(b);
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
        doc.program_blocker(&first_of(&doc, "nose"))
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
    let runs: Vec<Ran> = ["bare", "nose"]
        .iter()
        .map(|o| doc.run_for_program(&first_of(&doc, o)).unwrap().2)
        .collect();
    assert_eq!(runs[0].machine.as_deref(), Some("bare"));
    assert_eq!(runs[1].machine.as_deref(), Some("nose"));
    assert!(
        doc.program_blocker(&first_of(&doc, "bare")).is_none()
            && doc.program_blocker(&first_of(&doc, "nose")).is_none()
    );

    // Which machine's run is shown is a choice of its own (decision 0093):
    // selecting a machine changes nothing; choosing the machine does,
    // and it is kept through other selections.
    doc.follow_shown_machines();
    assert_eq!(doc.setups["top"].machine.as_deref(), Some("bare"));
    doc.select(Selection::Machine("nose".into()));
    doc.follow_shown_machines();
    assert_eq!(doc.setups["top"].machine.as_deref(), Some("bare"));
    doc.run_on("top", "nose");
    assert_eq!(doc.shown_machine(0), Some("nose"));
    doc.select(Selection::Machine("bare".into()));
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

    // The other machine changed for another: the first's result stands.
    let before = doc.status_for("top", Some("bare"));
    let mut third = Machine::posting("grbl");
    third.id = Some("third".into());
    doc.change_machine("nose", ("third", &third)).unwrap();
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
/// `trimmed` says. A program on each.
fn on_two_machines(doc: &mut Document, trimmed: bool) {
    let rough = doc.job.tools.get_mut("rough-6-flat").unwrap();
    rough.flute_length = Some(8.0);
    rough.stickout = Some(10.0);
    if !trimmed {
        doc.job.setups[0].operations[1].passes.holder.mode = HolderMode::Off;
    }
    doc.job.machines[0].name = "bare".into();
    doc.job.machines[0].spec = Machine::default();
    let mut b = doc.job.machines[0].clone();
    b.name = "nose".into();
    b.spec.spindle = "ER20".into();
    b.spec.nose = vec![HolderSegment::cylinder(40.0, 30.0)];
    b.programs[0].file = Some("top_nose".into());
    doc.job.machines.push(b);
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
    let runs: Vec<Ran> = ["bare", "nose"]
        .iter()
        .map(|o| doc.run_for_program(&first_of(&doc, o)).unwrap().2)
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
    doc.job.spec_mut("nose").unwrap().nose = vec![HolderSegment::cylinder(20.0, 30.0)];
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
    let nose = doc.run_for_program(&first_of(&doc, "nose")).unwrap().2;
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
