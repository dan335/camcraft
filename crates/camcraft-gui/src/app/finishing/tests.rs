//! What is typed into a field is never lost and never left out: taken before
//! the job is saved, generated, closed or undone, before another operation
//! or tab is chosen, and in the tool library before another tool is. Each
//! case is run on the whole app, as a person does it, a frame at a time.

use std::path::PathBuf;

use camcraft_core::job::{FixedBox, LengthUnit, Place, StockSpec, StrategySpec, ToolSpec};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::super::App;
use super::super::prompts::Prompt;
use crate::document::Selection;

/// A folder of the test's own, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("camcraft-finishing").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// What the tests type over the first operation's clearance height.
const TYPED: f64 = 12.25;

/// The app with one job open: a plate cut from a fixed box by two adaptive
/// operations, `first` and `second`, with a tool, the first's clearance
/// 11.5 mm over the stock and its Heights tab showing. Libraries of its own.
fn app(name: &str) -> Harness<'static, App> {
    let dir = scratch(name);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 1000.0))
        .build_eframe(|cc| App::new(cc));
    h.state_mut().generate_by_itself_for_snapshot(false);
    h.state_mut()
        .own_libraries_for_snapshot(&dir.join("libraries"));
    let (mut doc, setup) = crate::document::with_plate();
    doc.job.unit = LengthUnit::Mm;
    doc.job.layouts[0].stocks[0].spec = StockSpec::FixedBox(FixedBox {
        size: [30.0, 30.0, 10.0],
        models: Vec::new(),
        place: [
            Place::Center {},
            Place::Center {},
            Place::Max { offset: 0.0 },
        ],
    });
    doc.job.tools.insert(
        "t".into(),
        ToolSpec {
            diameter: 6.35,
            flutes: Some(2),
            rpm: 18_000,
            ..ToolSpec::default()
        },
    );
    for name in ["first", "second"] {
        let i = doc
            .add_operation(&setup, StrategySpec::named("adaptive").unwrap())
            .unwrap();
        doc.use_tool(&setup, i, "t".into(), None);
        doc.rename_operation(&setup, i, name).unwrap();
    }
    doc.job.setups[0].operations[0].heights.clearance.offset = 11.5;
    doc.select(Selection::Operation(setup, 0));
    // Its model is made here, not read from a file: saved elsewhere, it is
    // not found there, which is not asked about.
    doc.asked_missing = true;
    doc.checkpoint();
    let app = h.state_mut();
    app.docs.push(doc);
    app.active = 0;
    let ctx = h.ctx.clone();
    crate::properties::show_tab_of(&ctx, "heights.clearance");
    h.run_steps(3);
    h
}

/// The first operation's clearance, as the job holds it.
fn clearance(h: &Harness<'_, App>) -> f64 {
    h.state().docs[0].job.setups[0].operations[0]
        .heights
        .clearance
        .offset
}

/// The number field that says it holds `value`.
fn field<'h>(h: &'h Harness<'_, App>, value: &str) -> egui_kittest::Node<'h> {
    h.get_all_by_role(egui::accesskit::Role::SpinButton)
        .find(|n| n.value().as_deref() == Some(value))
        .unwrap_or_else(|| panic!("no field holds {value}"))
}

/// Click the field holding `value` and type `text` into it, a key a frame,
/// pressing nothing after.
fn type_over(h: &mut Harness<'_, App>, value: &str, text: &str) {
    field(h, value).click();
    h.run_steps(2);
    for c in text.chars() {
        h.input_mut().events.push(egui::Event::Text(c.to_string()));
        h.step();
    }
}

/// Click the first thing on screen labelled `label`, or saying it: egui
/// gives a label's text as its value.
fn click(h: &mut Harness<'_, App>, label: &str) {
    h.query_all_by(|n| n.label().as_deref() == Some(label) || n.value().as_deref() == Some(label))
        .next()
        .unwrap_or_else(|| panic!("nothing says {label}"))
        .click();
    h.step();
}

/// Ctrl+S while typing saves what is typed.
#[test]
fn saving_while_typing_saves_what_is_typed() {
    let mut h = app("save");
    let path = scratch("save-job").join("job.camcraft");
    h.state_mut().docs[0].save_to(&path).unwrap();
    h.run_steps(2);
    type_over(&mut h, "11.5 mm", "12.25");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
    h.step();
    assert_eq!(
        clearance(&h),
        TYPED,
        "not taken: {:?}",
        h.state().docs[0].log
    );
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("12.25"), "saved without it");
    assert!(!h.state().docs[0].dirty(), "saved with it");
}

/// Another operation chosen in the tree while typing: the first keeps
/// what was typed.
#[test]
fn choosing_another_operation_keeps_what_is_typed() {
    let mut h = app("choose");
    type_over(&mut h, "11.5 mm", "12.25");
    click(&mut h, "2. second");
    h.run_steps(2);
    assert_eq!(clearance(&h), TYPED);
    assert!(matches!(
        h.state().docs[0].selection,
        Selection::Operation(_, 1)
    ));
}

/// A name typed and another operation chosen before the name's field is
/// left: the name is kept, though its field is gone once the other shows.
#[test]
fn a_name_typed_is_kept_when_something_else_is_chosen() {
    let mut h = app("name");
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::TextInput && n.value().as_deref() == Some("first")
    })
    .focus();
    h.run_steps(2);
    // At the end of what it holds, whatever is selected as it comes in.
    h.key_press(egui::Key::End);
    h.step();
    h.input_mut().events.push(egui::Event::Text(" pass".into()));
    h.step();
    click(&mut h, "2. second");
    h.run_steps(2);
    assert_eq!(
        h.state().docs[0].job.setups[0].operations[0].name,
        "first pass"
    );
}

/// Another tab chosen while typing: what was typed is kept.
#[test]
fn changing_tab_keeps_what_is_typed() {
    let mut h = app("tab");
    type_over(&mut h, "11.5 mm", "12.25");
    click(&mut h, "Passes");
    h.run_steps(2);
    assert_eq!(clearance(&h), TYPED);
}

/// Generate pressed while typing: the run is sent the job with what was
/// typed in it.
#[test]
fn generating_while_typing_uses_what_is_typed() {
    let mut h = app("generate");
    type_over(&mut h, "11.5 mm", "12.25");
    click(&mut h, "Generate");
    let doc = &h.state().docs[0];
    let state = doc.setups.values().next().unwrap();
    let running = state
        .machines()
        .into_iter()
        .find_map(|m| state.run_for(m.as_deref()).running)
        .expect("a run was started");
    assert_eq!(
        running.job.setups[0].operations[0].heights.clearance.offset, TYPED,
        "the run was sent without what was typed"
    );
}

/// Ctrl+W while typing: what is typed is taken first, so closing asks
/// about the job it changed.
#[test]
fn closing_while_typing_asks_about_what_is_typed() {
    let mut h = app("close");
    let path = scratch("close-job").join("job.camcraft");
    h.state_mut().docs[0].save_to(&path).unwrap();
    h.run_steps(2);
    assert!(!h.state().docs[0].dirty());
    type_over(&mut h, "11.5 mm", "12.25");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::W);
    h.step();
    assert_eq!(h.state().docs.len(), 1, "closed without asking");
    assert_eq!(clearance(&h), TYPED);
    let id = h.state().docs[0].id;
    assert!(h.state().prompt == Some(Prompt::Close(id)));
}

/// Ctrl+Tab to another job while typing: the first keeps what was typed.
#[test]
fn ctrl_tab_while_typing_keeps_what_is_typed() {
    let mut h = app("ctrl-tab");
    let (other, _) = crate::document::with_plate();
    h.state_mut().docs.push(other);
    h.run_steps(2);
    type_over(&mut h, "11.5 mm", "12.25");
    h.key_press_modifiers(egui::Modifiers::CTRL, egui::Key::Tab);
    h.run_steps(2);
    assert_eq!(h.state().active, 1, "Ctrl+Tab went to the other job");
    assert_eq!(clearance(&h), TYPED);
}

/// The Edit menu's Undo while typing: what was typed is taken as a step
/// of its own, and Undo takes back that step, not the one before it.
#[test]
fn the_menus_undo_while_typing_undoes_what_was_typed() {
    let mut h = app("menu-undo");
    type_over(&mut h, "11.5 mm", "12.25");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    for c in "13".chars() {
        h.input_mut().events.push(egui::Event::Text(c.to_string()));
        h.step();
    }
    click(&mut h, "Edit");
    h.run_steps(2);
    assert_eq!(clearance(&h), 13.0, "taken as the menu was opened");
    h.query_all_by(|n| n.label().is_some_and(|l| l.starts_with("Undo")))
        .next()
        .expect("the menu's Undo")
        .click();
    h.run_steps(2);
    assert_eq!(clearance(&h), TYPED, "Undo took back 13, and only it");
}

/// The window closed while typing: what is typed is taken first, so the
/// app asks about the job it changed instead of closing.
#[test]
fn closing_the_window_while_typing_asks_about_what_is_typed() {
    let mut h = app("quit");
    let path = scratch("quit-job").join("job.camcraft");
    h.state_mut().docs[0].save_to(&path).unwrap();
    h.run_steps(2);
    assert!(!h.state().docs[0].dirty());
    type_over(&mut h, "11.5 mm", "12.25");
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
    assert_eq!(clearance(&h), TYPED);
    assert!(
        h.state().prompt == Some(Prompt::Quit),
        "closed without asking"
    );
}

/// Text refused in a field taken away is said in the job's log: what was
/// typed, why not, and what still holds.
#[test]
fn text_refused_in_a_field_taken_away_is_said_in_the_log() {
    let mut h = app("refused");
    type_over(&mut h, "11.5 mm", "3+");
    click(&mut h, "2. second");
    h.run_steps(2);
    assert_eq!(clearance(&h), 11.5);
    let log = &h.state().docs[0].log;
    assert!(
        log.iter()
            .any(|(_, l)| l.contains("'3+' was not taken") && l.contains("11.5")),
        "the log says nothing of it: {log:?}"
    );
}

/// Each value taken is one step to undo, with Enter as with leaving; Ctrl+Z
/// while typing undoes only the typing.
#[test]
fn each_value_taken_is_a_step_to_undo() {
    let mut h = app("undo");
    type_over(&mut h, "11.5 mm", "12.25");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    for c in "13".chars() {
        h.input_mut().events.push(egui::Event::Text(c.to_string()));
        h.step();
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(clearance(&h), 13.0);
    // Typed, not taken: Ctrl+Z is the typing's.
    h.input_mut().events.push(egui::Event::Text("9".into()));
    h.step();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(clearance(&h), 13.0, "Ctrl+Z while typing undid the job");
    // Nothing typed: Ctrl+Z is the job's, a value at a time.
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(clearance(&h), TYPED);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(clearance(&h), 11.5);
}

/// In the tool library, another tool chosen while one's diameter is typed
/// into: the first keeps it, and the library is saved with it.
#[test]
fn choosing_another_tool_keeps_what_is_typed() {
    let mut h = app("library");
    let tool = |d| ToolSpec {
        diameter: d,
        flutes: Some(2),
        ..ToolSpec::default()
    };
    let tools = &mut h.state_mut().tools;
    tools.show_for_snapshot("broad", Some(tool(7.5)));
    tools.show_for_snapshot("narrow", Some(tool(2.5)));
    tools.show_for_snapshot("broad", None);
    tools.open = true;
    h.run_steps(3);
    type_over(&mut h, "7.5 mm", "8.25");
    click(&mut h, "narrow");
    h.run_steps(3);
    let library = h.state().tools.library();
    assert_eq!(library.tools["broad"].diameter, 8.25);
    assert_eq!(library.tools["narrow"].diameter, 2.5);
}

/// Where the button saying `text` is.
fn button_at(h: &Harness<'_, App>, text: &str) -> egui::Pos2 {
    h.query_all_by(|n| {
        n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(text)
    })
    .next()
    .map(|n| n.rect().center())
    .unwrap_or_else(|| panic!("no {text} to click"))
}

/// Press and let go `button` at `at`, a frame each.
fn press(h: &mut Harness<'_, App>, at: egui::Pos2, button: egui::PointerButton) {
    h.hover_at(at);
    h.step();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
}

/// Right-click the tree's row `row` and click `item` in its menu.
fn from_menu(h: &mut Harness<'_, App>, row: &str, item: &str) {
    let at = button_at(h, row);
    press(h, at, egui::PointerButton::Secondary);
    h.run_steps(2);
    let at = button_at(h, item);
    press(h, at, egui::PointerButton::Primary);
}

/// The clearance the run under way was sent, if a run is under way.
fn running_clearance(h: &Harness<'_, App>) -> Option<f64> {
    let state = h.state().docs[0].setups.values().next()?;
    let running = state
        .machines()
        .into_iter()
        .find_map(|m| state.run_for(m.as_deref()).running)?;
    Some(running.job.setups[0].operations[0].heights.clearance.offset)
}

/// Generate again from a setup's menu in the tree while typing: the run is
/// sent what was typed.
#[test]
fn generating_a_setup_from_the_tree_uses_what_is_typed() {
    let mut h = app("tree-generate");
    let setup = h.state().docs[0].job.setups[0].name.clone();
    type_over(&mut h, "11.5 mm", "12.25");
    from_menu(&mut h, &setup, "Generate again");
    assert_eq!(
        running_clearance(&h),
        Some(TYPED),
        "not sent what was typed"
    );
}

/// Generate all again from the Setups row's menu while typing: the run is
/// sent what was typed.
#[test]
fn generating_all_from_the_tree_uses_what_is_typed() {
    let mut h = app("tree-generate-all");
    type_over(&mut h, "11.5 mm", "12.25");
    from_menu(&mut h, "Setups", "Generate all again");
    assert_eq!(
        running_clearance(&h),
        Some(TYPED),
        "not sent what was typed"
    );
}

/// A setup being generated is stopped from its menu in the tree. A large
/// block, so the run is still under way when it is stopped.
#[test]
fn stopping_from_the_tree() {
    let mut h = app("tree-stop");
    let doc = &mut h.state_mut().docs[0];
    if let StockSpec::FixedBox(b) = &mut doc.job.layouts[0].stocks[0].spec {
        b.size = [600.0, 600.0, 40.0];
    }
    let setup = doc.job.setups[0].name.clone();
    h.run_steps(3);
    from_menu(&mut h, &setup, "Generate again");
    h.step();
    let status = |h: &Harness<'_, App>| h.state().docs[0].status(&setup);
    assert_eq!(
        status(&h),
        crate::document::Status::Running,
        "not under way"
    );
    from_menu(&mut h, &setup, "Stop generating");
    // The run lets go at its next step, and says so.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while status(&h) == crate::document::Status::Running {
        assert!(std::time::Instant::now() < deadline, "never let go");
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.step();
    }
    assert_eq!(status(&h), crate::document::Status::Stopped);
}

/// The menu bar has no Setup menu: generating is the tree's.
#[test]
fn the_menu_bar_has_no_setup_menu() {
    let h = app("bar");
    use egui_kittest::kittest::NodeT as _;
    let bar: Vec<String> = h
        .query_all_by(|n| n.role() == egui::accesskit::Role::Button)
        .filter(|n| n.rect().top() < 30.0)
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    assert!(bar.contains(&"File".to_string()), "{bar:?}");
    assert!(!bar.contains(&"Setup".to_string()), "{bar:?}");
}
