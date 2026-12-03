//! The document's NC programs: their edits, undo and the renames carried
//! through them; whether each is output and current; posting recorded; posting
//! by itself; and a setup generated for each machine its NC programs cut it on.

use std::path::Path;

use super::*;
use camcraft_core::control::Control;
use camcraft_core::job::{HolderSegment, Machine, NcProgram, OutputSetup};
use camcraft_core::threads::Threads;
use camcraft_session::{LaidOut, Posted, Ran, load_models, models_of, run_setup_watched};

use crate::view::scene::Scene;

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
    let scene = Scene::build(&job, &job.setups[index], machine, &ran.result);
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
            fingerprint: camcraft_session::fingerprint::fingerprint(&doc.job, o, s, &doc.dir())
                .unwrap(),
        })
        .collect()
}

/// Where NC program `output` of `doc` stands, worked out afresh.
fn state(doc: &mut Document, output: &str) -> OutputState {
    doc.refresh_standings(std::time::Instant::now() + std::time::Duration::from_secs(60));
    doc.output_state(output)
}

/// NC programs are added, copied, renamed, moved and removed, each one undo
/// named as the other edits are, and a setting of one named for it.
#[test]
fn nc_programs_are_edited_and_undone() {
    let mut doc = Document::untitled(1);
    doc.checkpoint();
    let added = doc.add_output();
    assert_eq!(added, "masso 2");
    assert_eq!(doc.selection, Selection::Output(added.clone()));
    assert!(
        doc.output(&added).unwrap().includes("Setup 1"),
        "every setup"
    );
    doc.checkpoint();
    assert_eq!(doc.undo_name().as_deref(), Some("add NC program masso 2"));

    let copy = doc.duplicate_output(&added).unwrap();
    assert_eq!(copy, "masso 2 copy");
    doc.checkpoint();
    doc.rename_output(&copy, "router").unwrap();
    doc.checkpoint();
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("rename NC program masso 2 copy to router")
    );
    assert!(doc.rename_output("router", "masso").is_err(), "taken");
    doc.output_mut("router").unwrap().post = "grbl".into();
    doc.checkpoint();
    assert_eq!(
        doc.undo_name().as_deref(),
        Some("post of NC program router")
    );
    doc.move_output("router", -1);
    doc.checkpoint();
    let order: Vec<&str> = doc.job.outputs.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(order, ["masso", "router", "masso 2"]);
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

/// A new job is written by one NC program, named after its post, beside the
/// job; a setup added is ticked in every NC program that writes every setup,
/// and in no other.
#[test]
fn a_new_setup_is_written_where_every_setup_is() {
    let mut doc = Document::untitled(1);
    assert_eq!(doc.job.outputs.len(), 1);
    let o = &doc.job.outputs[0];
    assert_eq!(
        (o.name.as_str(), o.post.as_str(), &o.folder),
        ("masso", "masso", &None)
    );
    let second = doc.add_setup();
    assert!(doc.job.outputs[0].includes(&second));
    // One that writes only the first.
    doc.job.outputs.push(NcProgram {
        setups: vec![OutputSetup::new("Setup 1")],
        ..NcProgram::new("first only", "grbl")
    });
    let third = doc.add_setup();
    assert!(doc.job.outputs[0].includes(&third));
    assert!(!doc.output("first only").unwrap().includes(&third));
    // A copy is written wherever the original is.
    let copy = doc.duplicate_setup("Setup 1").unwrap();
    assert!(doc.output("first only").unwrap().includes(&copy));
}

/// Not output; output and current once recorded; out of date, saying what
/// changed, once an operation it writes changes; current again once that is
/// undone. Recording is no edit to undo, and the job wants saving.
#[test]
fn an_nc_program_stands_by_what_it_wrote() {
    let (mut doc, _) = quick_example();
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
    // While its files are written, a spinner.
    doc.writing_output("masso", true);
    assert_eq!(doc.output_state("masso"), OutputState::Writing);
    doc.writing_output("masso", false);
}

/// Posting from the app records what was posted without making the result
/// out of date; an NC program that posts by itself wants writing once its
/// every setup is generated and passed, and no longer once written; never
/// where a check failed.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn posting_records_and_posts_by_itself_once() {
    let (mut doc, dir) = quick_example();
    doc.job.outputs[0].auto = true;
    assert!(doc.outputs_to_post().is_empty(), "not generated");
    generate(&mut doc, &dir, "top", None);
    let status = doc.status("top");
    assert!(
        matches!(status, Status::Verified | Status::Warnings),
        "{status:?}"
    );
    doc.refresh_standings(std::time::Instant::now());
    assert_eq!(doc.outputs_to_post(), ["masso"]);

    // Written as the app writes it, into a folder of the test's own.
    let out = std::env::temp_dir().join(format!("camcraft-doc-post-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    doc.job.outputs[0].folder = Some(out.display().to_string());
    doc.checkpoint();
    let runs = doc.runs_for_output("masso");
    let outputs: Vec<&NcProgram> = doc.job.outputs.iter().collect();
    let plan = camcraft_session::plan_posting(
        &doc.job,
        &outputs,
        &|i, m| {
            runs.iter()
                .find(|(j, n, _)| *j == i && n.as_deref() == m)
                .map(|(.., r)| r)
        },
        &doc.dir(),
        None,
        None,
    )
    .unwrap();
    camcraft_session::write_posting(&plan).unwrap();
    let undo = doc.undo_name();
    doc.record_posted(&plan.posted);
    assert_eq!(doc.undo_name(), undo);
    assert_eq!(doc.status("top"), status, "the result stands");
    assert_eq!(state(&mut doc, "masso"), OutputState::Current);
    assert!(doc.outputs_to_post().is_empty(), "written once");
    let _ = std::fs::remove_dir_all(&out);

    // Changed and generated again, but a check failed: not posted by itself.
    doc.operation_mut("top", 1).unwrap().passes.stepover = 1.25;
    doc.invalidate_changed_operations();
    generate(&mut doc, &dir, "top", None);
    let state_of = doc.setups.get_mut("top").unwrap();
    let ran = &mut state_of.ran.as_mut().unwrap().ran;
    ran.checks.groups[1].findings[0].level = camcraft_session::checks::Level::Fail;
    assert_eq!(doc.status("top"), Status::Refused);
    doc.refresh_standings(std::time::Instant::now() + std::time::Duration::from_secs(60));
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
    doc.job.outputs[0].machine = Some("bare".into());
    let mut b = doc.job.outputs[0].clone();
    b.name = "other".into();
    b.machine = Some("nose".into());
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

    // The view follows the selected NC program's machine.
    doc.follow_shown_machines();
    assert_eq!(doc.setups["top"].machine.as_deref(), Some("bare"));
    doc.selection = Selection::Output("other".into());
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
    doc.output_mut("other").unwrap().machine = Some("third".into());
    doc.invalidate_changed_operations();
    assert_eq!(doc.status_for("top", Some("bare")), before);
    assert_eq!(doc.status_for("top", Some("third")), Status::NotRun);
}
