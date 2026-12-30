//! Posting as a person does it, in the whole app a frame at a time ([decision
//! 0136]): from an empty machine library to files in the job's folder, each
//! program by itself, so that one that cannot be posted stops no other and
//! those that ask are asked about in turn.
//!
//! [decision 0136]: ../../../../docs/decisions/0136-machines-and-their-programs.md

use std::path::{Path, PathBuf};

use camcraft_job::LengthUnit;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::App;
use super::tests_job::{app, settle};
use super::tests_machines::{choose_a_post, press};
use crate::document::{Document, ProgramState};
use crate::machines::choice::CHOOSE_A_MACHINE;

/// The app with a job saved in a folder of its own, a wedge faced in one setup, on no machine, the machine library empty.
fn saved(name: &str) -> (Harness<'static, App>, PathBuf) {
    let mut h = app(name, LengthUnit::Mm);
    let dir = std::env::temp_dir().join("camcraft-posting").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let stl = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stl/wedge.stl");
    std::fs::copy(stl, dir.join("p.stl")).unwrap();
    let doc = &mut h.state_mut().docs[0];
    doc.job.machines.clear();
    // The quickest there is, as nothing here is about what is cut.
    let setup = doc.job.setups[0].name.clone();
    doc.job.setups[0].operations.clear();
    let face = camcraft_job::StrategySpec::named("face").unwrap();
    let i = doc.add_operation(&setup, face).unwrap();
    doc.use_tool(&setup, i, "t".into(), None);
    doc.job.setups[0].held_from_below = true;
    // Long enough for the wedge, so that the setup passes its checks.
    let tool = doc.job.tools.get_mut("t").unwrap();
    tool.flute_length = Some(40.0);
    tool.stickout = Some(45.0);
    doc.path = Some(dir.join("part.camcraft"));
    settle(&mut h);
    (h, dir)
}

fn doc<'h>(h: &'h Harness<'_, App>) -> &'h Document {
    &h.state().docs[0]
}

/// A machine posting GRBL made for the job, from the tree.
fn make_a_machine(h: &mut Harness<'_, App>) {
    press(h, CHOOSE_A_MACHINE, false);
    press(h, "New machine…", true);
    h.get_all_by_role(egui::accesskit::Role::TextInput)
        .find(|n| n.is_focused())
        .unwrap()
        .type_text("shop router");
    h.run_steps(4);
    choose_a_post(h, "grbl");
    press(h, "Create", true);
}

fn generate(h: &mut Harness<'_, App>) {
    let ctx = h.ctx.clone();
    h.state_mut().generate_all_for_snapshot(&ctx);
    settle(h);
}

fn post_all(h: &mut Harness<'_, App>) {
    let (ctx, id) = (h.ctx.clone(), doc(h).id);
    h.state_mut().post_all(&ctx, id);
    settle(h);
}

/// Where each program stands, in the tree's order.
fn standing(h: &Harness<'_, App>) -> Vec<ProgramState> {
    let doc = doc(h);
    let all = doc.programs();
    all.iter().map(|p| doc.program_state(p)).collect()
}

/// The G-code files in `dir`, by name.
fn files(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .filter(|f| f.ends_with(".nc") || f.ends_with(".gcode"))
        .collect();
    all.sort();
    all
}

/// From nothing but a name and a post processor to a file on disk, which is
/// written for that post processor: no tool change in it, as its control has
/// none.
#[test]
fn a_new_machine_posts_its_programs() {
    let (mut h, dir) = saved("new machine");
    make_a_machine(&mut h);
    generate(&mut h);
    assert_eq!(standing(&h), [ProgramState::NotPosted]);
    post_all(&mut h);
    assert_eq!(standing(&h), [ProgramState::Current], "{:?}", doc(&h).log);
    let written = files(&dir);
    assert_eq!(written.len(), 1, "a file for its one tool: {written:?}");
    let text = std::fs::read_to_string(dir.join(&written[0])).unwrap();
    assert!(text.contains("G21") && text.contains("M3"), "{text}");
    assert!(!text.contains("M6"), "{text}");
}

/// A program whose setup is not generated is left, and says so; the one after
/// it is posted.
#[test]
fn one_that_cannot_be_posted_stops_no_other() {
    let (mut h, dir) = saved("one not ready");
    make_a_machine(&mut h);
    generate(&mut h);
    let doc = &mut h.state_mut().docs[0];
    let empty = doc.add_setup();
    let machine = doc.job.machines[0].name.clone();
    if !doc.job.machines[0].cuts(&empty) {
        doc.add_setup_to(&machine);
    }
    doc.job.machines[0].programs.reverse();
    assert_eq!(doc.job.machines[0].programs[0].setup, empty);
    h.run_steps(4);
    post_all(&mut h);
    let now = standing(&h);
    assert_eq!(now, [ProgramState::NotPosted, ProgramState::Current]);
    assert_eq!(files(&dir).len(), 1);
    let said = &self::doc(&h).log;
    assert!(
        said.iter().any(|(_, l)| l.contains("was not posted")),
        "{said:?}"
    );
}

/// Two programs whose files are in the way of what someone else wrote are asked
/// about one after the other: the first kept, the second replaced.
#[test]
fn programs_that_ask_are_asked_about_in_turn() {
    let (mut h, dir) = saved("asked in turn");
    make_a_machine(&mut h);
    let doc = &mut h.state_mut().docs[0];
    let first = doc.job.setups[0].name.clone();
    doc.duplicate_setup(&first).unwrap();
    h.run_steps(4);
    assert_eq!(self::doc(&h).programs().len(), 2);
    generate(&mut h);
    post_all(&mut h);
    let written = files(&dir);
    assert_eq!(written.len(), 2, "{written:?} {:?}", self::doc(&h).log);

    for f in &written {
        std::fs::write(dir.join(f), "theirs").unwrap();
    }
    post_all(&mut h);
    press(&mut h, "Cancel", true);
    settle(&mut h);
    press(&mut h, "Replace and post", true);
    settle(&mut h);
    assert!(h.query_by_label("Replace and post").is_none());
    let kept = |f: &String| std::fs::read_to_string(dir.join(f)).unwrap() == "theirs";
    let kept: Vec<bool> = written.iter().map(kept).collect();
    assert_eq!(kept.iter().filter(|k| **k).count(), 1, "{kept:?}");
}
