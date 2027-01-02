//! Saving, closing and opening as a person does them, in the whole app a
//! frame at a time: a save that fails is said over the job and nothing that
//! was to follow it does, a job is open in one tab only, and the app does not
//! close over what is not saved.

use std::path::{Path, PathBuf};

use camcraft_job::{LengthUnit, Machine, ModelDef};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::App;
use super::prompts::Prompt;
use super::tests_job::{app, settle};
use super::tests_machines::press;

/// The app with a job saved, and where.
fn saved(name: &str) -> (Harness<'static, App>, PathBuf) {
    let mut h = app(name, LengthUnit::Mm);
    let dir = std::env::temp_dir().join("camcraft-saving").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("job.camcraft");
    h.state_mut().docs[0].save_to(&path).unwrap();
    settle(&mut h);
    (h, path)
}

/// Change the first job.
fn change(h: &mut Harness<'_, App>) {
    let doc = &mut h.state_mut().docs[0];
    doc.job.tolerance *= 2.0;
    doc.checkpoint();
    assert!(doc.dirty());
    h.run_steps(2);
}

/// A folder in place of `file`, which nothing can be saved over.
fn block(file: &Path) {
    let _ = std::fs::remove_file(file);
    std::fs::create_dir_all(file.join("in the way")).unwrap();
}

/// The window's own close button pressed.
fn close_window(h: &mut Harness<'_, App>) {
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .clear();
    h.run_steps(2);
}

/// Whether `text` is somewhere on screen.
fn says(h: &Harness<'_, App>, text: &str) -> bool {
    let has = |s: Option<String>| s.is_some_and(|s| s.contains(text));
    h.query_all_by(|n| has(n.label()) || has(n.value()))
        .next()
        .is_some()
}

/// A job closed by saving it first stays open where the save fails, which is
/// said over it; saved somewhere that works, it is saved there.
#[test]
fn a_job_that_cannot_be_saved_is_not_closed() {
    let (mut h, path) = saved("close");
    change(&mut h);
    block(&path);
    let id = h.state().docs[0].id;
    h.state_mut().close(id);
    h.run_steps(2);
    press(&mut h, "Save", true);
    assert_eq!(h.state().docs.len(), 1, "closed with its changes");
    assert_eq!(h.state().prompt, Some(Prompt::NotSaved));
    assert!(says(&h, "was not saved"));

    std::fs::remove_dir_all(&path).unwrap();
    press(&mut h, "Try again", true);
    assert_eq!(h.state().prompt, None);
    assert!(!h.state().docs[0].dirty() && path.is_file());
}

/// *Save all and quit* does not quit while a job is not saved.
#[test]
fn the_app_does_not_quit_over_a_job_that_cannot_be_saved() {
    let (mut h, path) = saved("quit");
    change(&mut h);
    block(&path);
    close_window(&mut h);
    assert_eq!(h.state().prompt, Some(Prompt::Quit));
    press(&mut h, "Save all and quit", true);
    assert!(!h.state().quitting);
    assert_eq!(h.state().prompt, Some(Prompt::NotSaved));

    std::fs::remove_dir_all(&path).unwrap();
    press(&mut h, "Try again", true);
    close_window(&mut h);
    assert_eq!(h.state().prompt, None, "nothing is unsaved");
}

/// The app asks before it closes over a machine library that could not be
/// saved, with every job saved.
#[test]
fn the_app_does_not_quit_over_a_library_that_cannot_be_saved() {
    let (mut h, _) = saved("library");
    let file = h.state().machines.path().unwrap().to_path_buf();
    block(&file);
    h.state_mut().machines.edit_for_test(|m| {
        m.insert("mill".into(), Machine::default());
    });
    h.run_steps(2);
    assert!(!h.state().docs[0].dirty());
    close_window(&mut h);
    assert_eq!(h.state().prompt, Some(Prompt::Quit));
    assert!(says(&h, "The machine library could not be saved"));
    press(&mut h, "Save all and quit", true);
    assert!(!h.state().quitting);
    assert_eq!(h.state().prompt, Some(Prompt::Quit), "asked again");

    std::fs::remove_dir_all(&file).unwrap();
    press(&mut h, "Save all and quit", true);
    assert!(h.state().quitting);
    assert!(h.state().machines.unsaved().is_none());
}

/// A job asked for twice before it has opened is open once, and another is
/// not saved over it.
#[test]
fn a_job_is_open_in_one_tab() {
    let (mut h, path) = saved("twice");
    let id = h.state().docs[0].id;
    h.state_mut().remove(id);
    assert!(h.state().docs.is_empty());
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path.clone());
    h.state_mut().open_job(&ctx, path.clone());
    settle(&mut h);
    assert_eq!(h.state().docs.len(), 1, "open in two tabs");
    // Its model is not there, which is asked about.
    h.state_mut().prompt = None;

    let (mut doc, _) = crate::document::with_plate();
    doc.asked_missing = true;
    let other = doc.id;
    h.state_mut().docs.push(doc);
    let was = std::fs::read(&path).unwrap();
    h.state_mut().save_job(other, Some(path.clone()));
    h.run_steps(2);
    assert_eq!(h.state().prompt, Some(Prompt::NotSaved));
    assert!(says(&h, "open in another tab"));
    assert_eq!(std::fs::read(&path).unwrap(), was, "written over");
}

/// Models that are not found are asked about once whatever was asked first
/// is answered.
#[test]
fn missing_models_wait_for_the_question_before() {
    let mut h = app("missing", LengthUnit::Mm);
    h.state_mut().prompt = Some(Prompt::Quit);
    let doc = &mut h.state_mut().docs[0];
    let gone = ModelDef {
        name: "gone".into(),
        path: "not there.stl".into(),
        ..doc.job.models[0].clone()
    };
    doc.job.models.push(gone);
    doc.asked_missing = false;
    settle(&mut h);
    assert_eq!(h.state().docs[0].missing_models(), ["gone"]);
    assert_eq!(h.state().prompt, Some(Prompt::Quit));
    press(&mut h, "Cancel", true);
    let id = h.state().docs[0].id;
    assert_eq!(h.state().prompt, Some(Prompt::Missing(id)));
}
