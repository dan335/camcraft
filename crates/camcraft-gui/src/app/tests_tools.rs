//! An NC program's Tools list as a person uses it, in the whole app a frame
//! at a time: a number changed there is its own tool's and no other's, and
//! **Replace…**, from its button to the job changed and back.

use std::path::Path;

use camcraft_job::{Job, NumberFrom, ToolSpec};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::App;
use crate::document::{Document, Selection};

const ROUGH: &str = "rough-6-flat";
const BALL: &str = "finish-6-ball";

/// The app with the example's job open, its operations three: two of the
/// rough's tool and one of each other tool, on a machine with no tool
/// table; its NC program's panel shown.
fn app(name: &str) -> Harness<'static, App> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut job = camcraft_session::read_job(&dir.join("rail-jig.camcraft")).unwrap();
    let finish = job.setups[0].operations[1].clone();
    let mut third = finish.clone();
    third.name = "third".into();
    third.tool = Some("third".into());
    let ball = ToolSpec {
        diameter: 3.0,
        id: None,
        ..job.tools[BALL].clone()
    };
    job.tools.insert("third".into(), ball);
    let mut again = finish;
    again.name = "again".into();
    again.tool = Some(ROUGH.into());
    job.setups[0].operations.extend([third, again]);

    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 1700.0))
        .build_eframe(|cc| App::new(cc));
    h.state_mut().generate_by_itself_for_snapshot(false);
    let libraries = std::env::temp_dir().join("camcraft-tools-list").join(name);
    h.state_mut().own_libraries_for_snapshot(&libraries);
    let mut doc = Document::opened(1, Some(dir.join("rail-jig.camcraft")), job);
    doc.asked_missing = true;
    doc.checkpoint();
    doc.select(Selection::Output("masso".into()));
    let app = h.state_mut();
    app.docs.push(doc);
    app.active = 0;
    h.run_steps(6);
    h
}

fn job(h: &Harness<'_, App>) -> Job {
    h.state().docs[0].job.clone()
}

/// The number of `tool` on the NC program's machine.
fn number(h: &Harness<'_, App>, tool: &str) -> u32 {
    let job = job(h);
    let machine = job.outputs[0].machine.as_str();
    job.tool_number_on(Some(machine), tool).unwrap().number
}

fn numbers(h: &Harness<'_, App>) -> [u32; 3] {
    [ROUGH, BALL, "third"].map(|t| number(h, t))
}

/// Where the field of the tool under `n` is.
fn field(h: &Harness<'_, App>, n: u32) -> egui::Rect {
    h.get_by(|node| {
        node.role() == egui::accesskit::Role::SpinButton
            && node.value().is_some_and(|v| v == format!("T {n}"))
    })
    .rect()
}

fn pointer(h: &mut Harness<'_, App>, pos: egui::Pos2, pressed: Option<bool>) {
    h.event(match pressed {
        None => egui::Event::PointerMoved(pos),
        Some(pressed) => egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        },
    });
    h.run_steps(1);
}

fn click(h: &mut Harness<'_, App>, pos: egui::Pos2) {
    pointer(h, pos, None);
    pointer(h, pos, Some(true));
    pointer(h, pos, Some(false));
    h.run_steps(3);
}

/// Dragged, stepped by the keys or clicked where a spinner is, a tool's
/// number moves no other tool's, whatever numbers it would pass; and it is
/// changed by typing one, which is one step to undo.
#[test]
fn a_number_there_is_its_own_tools_only() {
    for how in ["drag", "keys", "spinner"] {
        let mut h = app(how);
        let was = numbers(&h);
        assert_eq!(was, [1, 2, 3]);
        let rect = field(&h, 1);
        let at = rect.center();
        match how {
            "drag" => {
                pointer(&mut h, at, None);
                pointer(&mut h, at, Some(true));
                for x in 1..=20_u8 {
                    pointer(&mut h, at + egui::vec2(2.0 * f32::from(x), 0.0), None);
                    assert_eq!(numbers(&h)[1..], was[1..], "{how}, {x} steps along");
                }
                pointer(&mut h, at + egui::vec2(40.0, 0.0), Some(false));
            }
            "keys" => {
                click(&mut h, at);
                for _ in 0..4 {
                    h.key_press(egui::Key::ArrowUp);
                    h.run_steps(2);
                    assert_eq!(numbers(&h)[1..], was[1..], "{how}");
                }
                h.key_press(egui::Key::Enter);
            }
            _ => {
                for _ in 0..4 {
                    click(&mut h, rect.right_center() + egui::vec2(-7.0, -5.0));
                    assert_eq!(numbers(&h)[1..], was[1..], "{how}");
                }
            }
        }
        h.run_steps(3);
        assert_eq!(numbers(&h), was, "{how}");
        assert!(h.state().docs[0].undo_name().is_none(), "{how}: no step");
    }

    // Typed and put back: nothing is set for the job.
    let mut h = app("escaped");
    let before = job(&h);
    let at = field(&h, 1).center();
    click(&mut h, at);
    h.event(egui::Event::Text("7".into()));
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(job(&h) == before, "nothing typed for the job");

    // Typed: that tool's only, though it passes 1 and 2, and one step.
    let mut h = app("typed");
    let before = job(&h);
    let at = field(&h, 1).center();
    click(&mut h, at);
    for c in ["2", "1"] {
        h.event(egui::Event::Text(c.into()));
        h.run_steps(2);
        assert_eq!(numbers(&h), [1, 2, 3], "not taken while it is typed");
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(numbers(&h), [21, 2, 3]);
    h.state_mut().docs[0].undo();
    assert!(job(&h) == before, "one step");
    assert!(h.state().docs[0].undo_name().is_none());
}

/// Click what is called `label`, the first of them.
fn press(h: &mut Harness<'_, App>, label: &str) {
    let at = h
        .get_all_by_label(label)
        .next()
        .unwrap_or_else(|| panic!("nothing is called {label}"))
        .rect()
        .center();
    click(h, at);
}

/// From **Replace…** in the list to the job changed: a tool of the library
/// picked, one operation unticked, Replace; then one undo.
#[test]
fn replace_from_the_button_to_the_job_and_back() {
    let mut h = app("replace");
    let upcut = ToolSpec {
        diameter: 6.35,
        ..ToolSpec::default()
    };
    h.state_mut().library_tool_for_snapshot("1/4 upcut", upcut);
    h.run_steps(3);
    let before = job(&h);
    press(&mut h, "Replace…");
    let library = h
        .get_all_by(|n| n.label().is_some_and(|l| l.starts_with("Tool library (")))
        .next()
        .unwrap()
        .rect()
        .center();
    click(&mut h, library);
    // The keyboard is in the search still.
    h.event(egui::Event::Text("upcut 1/4".into()));
    h.run_steps(3);
    let row = h
        .get_all_by(|n| {
            n.value().is_some_and(|v| v == "1/4 upcut")
                || n.label().is_some_and(|l| l == "1/4 upcut")
        })
        .next()
        .unwrap()
        .rect()
        .center();
    click(&mut h, row);
    assert_eq!(job(&h), before, "nothing yet");
    press(&mut h, "Continue…");
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::CheckBox && n.label().as_deref() == Some("again")
    })
    .click();
    h.run_steps(3);
    assert_eq!(job(&h), before, "nothing yet");
    press(&mut h, "Replace");

    let after = job(&h);
    let tools: Vec<&str> = after.setups[0]
        .operations
        .iter()
        .map(|o| o.tool.as_deref().unwrap())
        .collect();
    assert_eq!(tools, ["1/4 upcut", BALL, "third", ROUGH]);
    assert!(
        after.tools["1/4 upcut"].id.is_some(),
        "linked to the library"
    );
    // The old tool is still used, so it keeps its number.
    let machine = after.outputs[0].machine.as_str();
    let new = after.tool_number_on(Some(machine), "1/4 upcut").unwrap();
    assert_eq!((new.number, new.from), (4, NumberFrom::Given));
    assert_eq!(numbers(&h), [1, 2, 3]);
    assert!(h.query_by_label("Continue…").is_none(), "both closed");

    h.state_mut().docs[0].undo();
    h.run_steps(3);
    assert_eq!(job(&h), before);
    assert!(h.state().docs[0].undo_name().is_none(), "it was one step");
}
