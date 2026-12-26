//! The Tools tab as a person uses it, in the machine library's own window a
//! frame at a time: a tool's number changes only when one is typed and taken,
//! and then only that tool moves, or it and the one that had the number.

use camcraft_core::job::{Machine, TableTool, ToolSpec};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::MachineManager;

/// The Tools tab of a machine with a tool under each of `numbers`, each
/// called for the number it starts under: `was 3`.
fn tools_tab(name: &str, numbers: &[u32]) -> Harness<'static, MachineManager> {
    let dir = std::env::temp_dir().join(format!("camcraft-tt-{name}-{}", std::process::id()));
    let path = dir.join("machines.toml");
    let _ = std::fs::remove_file(&path);
    let mut router = Machine::posting("masso");
    for n in numbers {
        let tool = ToolSpec {
            id: Some(format!("id {n}")),
            ..ToolSpec::default()
        };
        let held = TableTool::of(format!("was {n}"), &tool);
        router.tool_table.insert(*n, held);
    }
    let mut manager = MachineManager::with_library(path);
    manager.show_for_snapshot("My router", router);
    let mut fonts = false;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1080.0, 700.0))
        .build_ui_state(
            move |ui, m: &mut MachineManager| {
                if !fonts {
                    crate::ui::theme::apply(ui.ctx());
                    fonts = true;
                    return;
                }
                m.ui(ui, None);
            },
            manager,
        );
    h.run_steps(3);
    h.get_by_label("Tools").click();
    h.run_steps(3);
    h
}

/// The table: each number, and the number its tool started under.
fn table(h: &Harness<'_, MachineManager>) -> Vec<(u32, u32)> {
    h.state().library.edited["My router"]
        .tool_table
        .iter()
        .map(|(n, t)| (*n, t.name.trim_start_matches("was ").parse().unwrap()))
        .collect()
}

/// The middle of the field of the tool under `n`.
fn field(h: &Harness<'_, MachineManager>, n: u32) -> egui::Rect {
    h.get_by(|node| {
        node.role() == egui::accesskit::Role::SpinButton
            && node.value().is_some_and(|v| v == format!("T {n}"))
    })
    .rect()
}

fn pointer(h: &mut Harness<'_, MachineManager>, pos: egui::Pos2, pressed: Option<bool>) {
    let event = match pressed {
        None => egui::Event::PointerMoved(pos),
        Some(pressed) => egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        },
    };
    h.event(event);
    h.run_steps(1);
}

/// Click at `pos`, as a person does: there, down, up.
fn click(h: &mut Harness<'_, MachineManager>, pos: egui::Pos2) {
    pointer(h, pos, None);
    pointer(h, pos, Some(true));
    pointer(h, pos, Some(false));
    h.run_steps(2);
}

/// Click into the field of the tool under `n` and type `text`, a key a
/// frame. The table is as it was at each.
fn type_over(h: &mut Harness<'_, MachineManager>, n: u32, text: &str) {
    let at = field(h, n).center();
    click(h, at);
    let was = table(h);
    for c in text.chars() {
        h.event(egui::Event::Text(c.to_string()));
        h.run_steps(2);
        assert_eq!(table(h), was, "not taken while it is typed");
    }
}

fn press(h: &mut Harness<'_, MachineManager>, key: egui::Key) {
    h.key_press(key);
    h.run_steps(3);
}

const FILLED: [u32; 4] = [3, 4, 5, 7];
const AS_FILLED: [(u32, u32); 4] = [(3, 3), (4, 4), (5, 5), (7, 7)];

/// A drag over a number, far enough to pass every other, changes nothing.
#[test]
fn a_drag_over_a_number_changes_nothing() {
    let mut h = tools_tab("drag", &FILLED);
    let at = field(&h, 3).center();
    pointer(&mut h, at, None);
    pointer(&mut h, at, Some(true));
    for x in 1..=30_u8 {
        pointer(&mut h, at + egui::vec2(2.0 * f32::from(x), 0.0), None);
        assert_eq!(table(&h), AS_FILLED, "{x} steps along");
    }
    pointer(&mut h, at + egui::vec2(60.0, 0.0), Some(false));
    h.run_steps(3);
    assert_eq!(table(&h), AS_FILLED);
}

/// Up and Down change nothing, and nor does what is left after them. There
/// is no spinner to step it by.
#[test]
fn up_and_down_change_no_number() {
    let mut h = tools_tab("arrows", &FILLED);
    let at = field(&h, 3).center();
    click(&mut h, at);
    for key in [
        egui::Key::ArrowUp,
        egui::Key::ArrowUp,
        egui::Key::ArrowDown,
        egui::Key::ArrowUp,
    ] {
        press(&mut h, key);
    }
    press(&mut h, egui::Key::Enter);
    assert_eq!(table(&h), AS_FILLED);
    press(&mut h, egui::Key::Tab);
    assert_eq!(table(&h), AS_FILLED);
}

/// Where other whole numbers have a spinner, a click steps nothing.
#[test]
fn a_click_where_a_spinner_would_be_changes_nothing() {
    let mut h = tools_tab("spinner", &FILLED);
    let rect = field(&h, 3);
    for y in [-5.0, 5.0] {
        click(&mut h, rect.right_center() + egui::vec2(-7.0, y));
        assert_eq!(table(&h), AS_FILLED);
    }
}

/// 12 typed does not pass through 1, which another tool has: only the tool
/// it is typed for moves. Enter, Tab and a click elsewhere each take it.
#[test]
fn a_number_typed_moves_its_tool_only() {
    for (how, done) in [("enter", 0), ("tab", 1), ("click", 2)] {
        let mut h = tools_tab(how, &[1, 3, 4, 5, 7]);
        type_over(&mut h, 3, "12");
        match done {
            0 => press(&mut h, egui::Key::Enter),
            1 => press(&mut h, egui::Key::Tab),
            _ => click(&mut h, egui::pos2(700.0, 620.0)),
        }
        assert_eq!(
            table(&h),
            [(1, 1), (4, 4), (5, 5), (7, 7), (12, 3)],
            "{how}"
        );
    }
}

/// A number another tool has swaps the two and no others, once, and the
/// keyboard stays with the tool it was typed for: a second number typed at
/// once is that tool's.
#[test]
fn a_taken_number_swaps_two_and_the_keyboard_stays_with_the_tool() {
    let mut h = tools_tab("swap", &FILLED);
    type_over(&mut h, 3, "5");
    press(&mut h, egui::Key::Enter);
    let swapped = [(3, 5), (4, 4), (5, 3), (7, 7)];
    assert_eq!(table(&h), swapped);
    press(&mut h, egui::Key::Enter);
    assert_eq!(table(&h), swapped, "Enter again does nothing");
    h.event(egui::Event::Text("9".into()));
    h.run_steps(2);
    press(&mut h, egui::Key::Enter);
    assert_eq!(table(&h), [(3, 5), (4, 4), (7, 7), (9, 3)]);
}

/// Escape puts the number back.
#[test]
fn escape_changes_no_number() {
    let mut h = tools_tab("escape", &FILLED);
    type_over(&mut h, 3, "5");
    press(&mut h, egui::Key::Escape);
    press(&mut h, egui::Key::Escape);
    click(&mut h, egui::pos2(700.0, 620.0));
    assert_eq!(table(&h), AS_FILLED);
}

/// The Remove pressed is its own tool's, though the press takes a number
/// typed and so moves the rows: not the tool's that comes to that place.
#[test]
fn a_press_that_takes_a_number_removes_no_other_tool() {
    let mut h = tools_tab("remove", &FILLED);
    type_over(&mut h, 3, "5");
    // The last button of the row of T5.
    let row = field(&h, 5).center().y;
    let remove = h
        .get_all_by_role(egui::accesskit::Role::Button)
        .map(|b| b.rect())
        .filter(|r| (r.center().y - row).abs() < 8.0 && r.left() > 600.0)
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap();
    click(&mut h, remove.center());
    assert_eq!(table(&h), [(4, 4), (5, 3), (7, 7)]);
}
