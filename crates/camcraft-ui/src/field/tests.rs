//! The field's rules, each held here, run on the field as a person uses it:
//! clicks, keys and drags a frame at a time.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;
use crate::measure::Measure;

/// Two fields side by side: the first bound to `value` and drawn by
/// `first`, the second only somewhere for the keyboard to go.
fn two_fields<T: Clone + 'static>(
    value: T,
    first: impl Fn(&mut egui::Ui, &mut T) + 'static,
) -> Harness<'static, (T, f64)> {
    let mut h = Harness::new_ui_state(
        move |ui, (v, other): &mut (T, f64)| {
            first(ui, v);
            ui.add(number(other).id_salt("other"));
        },
        (value, 1.0),
    );
    h.run();
    h
}

/// The `n`th number field drawn.
fn nth<'h, S>(h: &'h Harness<'_, S>, n: usize) -> egui_kittest::Node<'h> {
    h.get_all_by_role(egui::accesskit::Role::SpinButton)
        .nth(n)
        .unwrap()
}

/// What the `n`th number field says it holds.
fn says_holds<S>(h: &Harness<'_, S>, n: usize) -> String {
    nth(h, n).value().unwrap_or_default()
}

/// Whether the `n`th number field has the keyboard.
fn has_keyboard<S>(h: &Harness<'_, S>, n: usize) -> bool {
    nth(h, n).is_focused()
}

/// Click the `n`th number field.
fn click<S>(h: &mut Harness<'_, S>, n: usize) {
    nth(h, n).click();
    h.run();
}

/// Type `text` a key a frame into whatever has the keyboard.
fn type_text<S>(h: &mut Harness<'_, S>, text: &str) {
    for c in text.chars() {
        h.input_mut().events.push(egui::Event::Text(c.to_string()));
        h.run();
    }
}

/// Press `key` with `modifiers`.
fn press<S>(h: &mut Harness<'_, S>, key: egui::Key, modifiers: egui::Modifiers) {
    h.key_press_modifiers(modifiers, key);
    h.run();
}

/// Click into the first field, type `text`, press Enter.
fn type_into<S>(h: &mut Harness<'_, S>, text: &str) {
    click(h, 0);
    type_text(h, text);
    press(h, egui::Key::Enter, egui::Modifiers::NONE);
}

/// Whether a line on screen says `words`: egui gives a label's text as its
/// value.
fn says<S>(h: &Harness<'_, S>, words: &str) -> bool {
    h.query_all_by(|n| {
        n.role() == egui::accesskit::Role::Label && n.value().is_some_and(|l| l.contains(words))
    })
    .next()
    .is_some()
}

// Rule 1: at rest and typed into, one width; one width down a column.

/// Fields of a form's column are one width, whatever their values and
/// units, and keep it typed into.
#[test]
fn fields_down_a_column_are_one_width() {
    let mut h = Harness::new_ui_state(
        |ui, (a, b): &mut (f64, f64)| {
            ui.vertical(|ui| {
                ui.add(number(a).unit("mm").decimals(4));
                ui.add(number(b).unit("mm/min").decimals(1));
            });
        },
        (2.0, 1500.0),
    );
    h.run();
    let width = |h: &Harness<'_, (f64, f64)>, n| nth(h, n).rect().width();
    let (a, b) = (width(&h, 0), width(&h, 1));
    assert_eq!(a, b);
    assert_eq!(a, WIDTH);
    click(&mut h, 1);
    assert_eq!(width(&h, 1), b, "typed into");
}

// Rule 2: typed into, every place; all selected on the first click; a
// second places the cursor.

/// Typed into, a field holds its value to every place, not the places
/// shown at rest.
#[test]
fn typed_into_it_holds_every_place() {
    let mut h = two_fields(1.058_333_333_333_333_3_f64, |ui, v: &mut f64| {
        ui.add(number(v).unit("mm").decimals(4));
    });
    assert_eq!(says_holds(&h, 0), "1.0583 mm", "at rest");
    click(&mut h, 0);
    assert_eq!(says_holds(&h, 0), "1.0583333333333333");
}

/// A length in inches is given to edit to twelve figures, where the
/// conversion leaves noise past them.
#[test]
fn a_length_in_inches_is_given_to_twelve_figures() {
    let mut h = two_fields(6.35_f64, |ui, mm: &mut f64| {
        ui.add(
            Measure::Imperial
                .field(mm, Quantity::Length)
                .step(0.01)
                .at_least(0.0)
                .at_most(100.0),
        );
    });
    click(&mut h, 0);
    assert_eq!(says_holds(&h, 0), "0.25");
}

/// The first click selects everything, so what is typed replaces it; a
/// second places the cursor, so what is typed goes in among it.
#[test]
fn the_first_click_selects_all_and_a_second_places_the_cursor() {
    let mut h = two_fields(5.0_f64, |ui, v: &mut f64| {
        ui.add(number(v));
    });
    click(&mut h, 0);
    type_text(&mut h, "7");
    assert_eq!(says_holds(&h, 0), "7");
    click(&mut h, 0);
    type_text(&mut h, "8");
    assert_eq!(says_holds(&h, 0).len(), 2, "{}", says_holds(&h, 0));
}

// Rule 3: taken on Enter, Tab, Shift+Tab or leaving; Enter keeps the
// keyboard; Escape puts back; nothing at a key.

/// Enter takes what is typed and keeps the keyboard in the field, all of
/// it selected, ready for another.
#[test]
fn enter_takes_it_and_keeps_the_keyboard() {
    let mut h = two_fields(5.0_f64, |ui, v: &mut f64| {
        ui.add(number(v));
    });
    type_into(&mut h, "7");
    assert_eq!(h.state().0, 7.0);
    assert!(has_keyboard(&h, 0));
    type_text(&mut h, "9");
    assert_eq!(h.state().0, 7.0, "nothing at a key");
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().0, 9.0, "all of it was selected");
}

/// Tab, Shift+Tab and a click elsewhere each take what is typed.
#[test]
fn leaving_takes_it() {
    for leave in ["tab", "shift tab", "click"] {
        let mut h = Harness::new_ui_state(
            |ui, (a, b): &mut (f64, f64)| {
                ui.add(number(a).id_salt("a"));
                ui.add(number(b).id_salt("b"));
            },
            (1.0, 5.0),
        );
        h.run();
        click(&mut h, 1);
        type_text(&mut h, "8");
        match leave {
            "tab" => press(&mut h, egui::Key::Tab, egui::Modifiers::NONE),
            "shift tab" => press(&mut h, egui::Key::Tab, egui::Modifiers::SHIFT),
            _ => click(&mut h, 0),
        }
        assert_eq!(h.state().1, 8.0, "{leave}");
    }
}

/// Escape puts back what the field held and keeps the keyboard in it;
/// pressed again it leaves.
#[test]
fn escape_puts_it_back() {
    let mut h = two_fields(5.0_f64, |ui, v: &mut f64| {
        ui.add(number(v));
    });
    click(&mut h, 0);
    type_text(&mut h, "77");
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(says_holds(&h, 0), "5");
    assert!(has_keyboard(&h, 0));
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!has_keyboard(&h, 0));
    assert_eq!(h.state().0, 5.0);
}

// Rule 4: text not changed takes nothing.

/// A value clicked into and left, not changed, is as it was to the bit,
/// whatever places it has.
#[test]
fn a_field_left_unchanged_changes_nothing() {
    let third = 1.0_f64 / 3.0;
    let mut h = two_fields(third, |ui, v: &mut f64| {
        ui.add(number(v).decimals(2).range(0.0..=1.0));
    });
    click(&mut h, 0);
    press(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(h.state().0.to_bits(), third.to_bits());
    click(&mut h, 0);
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().0.to_bits(), third.to_bits(), "Enter");
}

// Rule 5: refused, never dropped or clamped.

/// A length unit typed into a field that is no length is refused, and
/// said so.
#[test]
fn a_length_unit_where_no_length_is_kept_is_refused() {
    let mut h = two_fields(30.0_f64, |ui, v: &mut f64| {
        ui.add(number(v).unit("°").range(0.0..=90.0));
    });
    type_into(&mut h, "2in");
    assert_eq!(h.state().0, 30.0);
    assert!(says(&h, "a length unit is not taken here; still 30°"));
}

/// A value past the field's range is refused with its end, not clamped
/// to it, and the line says what still holds.
#[test]
fn a_value_out_of_range_is_refused_with_its_end() {
    let mut h = two_fields(6.0_f64, |ui, mm: &mut f64| {
        ui.add(
            Measure::Metric
                .field(mm, Quantity::Length)
                .at_least(0.0)
                .at_most(100.0),
        );
    });
    type_into(&mut h, "150");
    assert_eq!(h.state().0, 6.0);
    assert_eq!(says_holds(&h, 0), "150", "the text kept");
    assert!(says(&h, "must be at most 100 mm; still 6 mm"));
}

/// A field left with what was refused in it keeps it, marked, until
/// Escape puts the value back or something good is typed.
#[test]
fn a_refusal_stays_until_escape_or_a_good_entry() {
    let mut h = two_fields(6.0_f64, |ui, v: &mut f64| {
        ui.add(number(v).range(0.0..=10.0));
    });
    type_into(&mut h, "11");
    press(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(says_holds(&h, 0), "11", "kept, left");
    click(&mut h, 0);
    assert!(says(&h, "still 6"));
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(says_holds(&h, 0), "6");
    assert!(!says(&h, "still 6"));
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    type_into(&mut h, "12");
    assert!(says(&h, "still 6"));
    press(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    click(&mut h, 0);
    type_text(&mut h, "9");
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().0, 9.0);
    assert!(!says(&h, "still"));
}

/// A formula typed where none can be kept is refused, not dropped, with the
/// real reason: what the field is of keeps none, or its setting is a place
/// in a list.
#[test]
fn a_formula_where_none_is_kept_is_refused() {
    let mut h = two_fields(6.0_f64, |ui, v: &mut f64| {
        typed::without_formulas("a tool is in the library, which has no variables", || {
            ui.add(number(v));
        });
    });
    type_into(&mut h, "tool_diameter * 2");
    assert_eq!(h.state().0, 6.0);
    assert!(says(
        &h,
        "a tool is in the library, which has no variables; still 6"
    ));
    let mut h = two_fields(6.0_f64, |ui, v: &mut f64| {
        let form = formula::for_tests(&[], &[], &[("stock_height", "1.5 mm")]);
        let opens = typed::Opens {
            key: Some(egui::Id::new("a list")),
            lines: false,
            setting: None,
            form: Some(Rc::new(form)),
        };
        let _ = typed::row(opens, || ui.add(number(v).setting("parts.0.copies")));
    });
    type_into(&mut h, "stock_height");
    assert_eq!(h.state().0, 6.0);
    assert!(says(&h, "a place in a list keeps no formula; still 6"));
}

/// A row of a form says under itself why what was typed into its field is
/// refused, and a value already out of range shows marked and is said to
/// be, untouched.
#[test]
fn a_row_says_why_under_itself() {
    let mut h = Harness::new_ui_state(
        move |ui, mm: &mut f64| {
            crate::widgets::form(ui, "form", |ui| {
                crate::widgets::row(ui, &crate::help::topics::passes::STEPOVER, |ui| {
                    ui.add(
                        Measure::Metric
                            .field(mm, Quantity::Length)
                            .at_least(0.0)
                            .at_most(100.0),
                    );
                });
            });
        },
        150.0,
    );
    h.run();
    assert!(says(&h, "must be at most 100 mm"));
    assert_eq!(*h.state(), 150.0);
}

// Rule 6: Up and Down step from the exact value; Shift ten, Alt a tenth;
// the wheel does nothing.

/// Shift steps ten times the step, Alt a tenth, from the exact value, and
/// what the arithmetic leaves past the ninth place is not kept.
#[test]
fn shift_steps_ten_and_alt_a_tenth() {
    for (modifiers, to) in [
        (egui::Modifiers::NONE, 3.345),
        (egui::Modifiers::SHIFT, 12.345),
        (egui::Modifiers::ALT, 2.445),
    ] {
        let mut h = two_fields(2.345_f64, |ui, v: &mut f64| {
            ui.add(number(v).step(1.0));
        });
        click(&mut h, 0);
        press(&mut h, egui::Key::ArrowUp, modifiers);
        press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(h.state().0, to);
    }
}

/// Up stops at the field's range.
#[test]
fn up_stops_at_the_range() {
    let mut h = two_fields(9.5_f64, |ui, v: &mut f64| {
        ui.add(number(v).step(1.0).range(0.0..=10.0));
    });
    click(&mut h, 0);
    press(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
    press(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().0, 10.0);
}

/// The wheel over a field does nothing to it.
#[test]
fn the_wheel_does_nothing() {
    let mut h = two_fields(5.0_f64, |ui, v: &mut f64| {
        ui.add(number(v));
    });
    let at = nth(&h, 0).rect().center();
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run();
    click(&mut h, 0);
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 3.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    h.run();
    press(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(h.state().0, 5.0);
}

// Rule 7: dragging is deliberate.

/// Press at `from`, move by `by` a point a frame, and let go unless
/// `escape`, when Escape is pressed first.
fn drag<S>(h: &mut Harness<'_, S>, from: egui::Pos2, by: f32, escape: bool) -> Vec<String> {
    let button = |h: &mut Harness<'_, S>, pos: egui::Pos2, pressed: bool| {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run();
    };
    h.input_mut().events.push(egui::Event::PointerMoved(from));
    h.run();
    button(h, from, true);
    let mut seen = Vec::new();
    let mut x = 0.0;
    while x < by {
        x += 2.0;
        h.input_mut()
            .events
            .push(egui::Event::PointerMoved(from + egui::vec2(x, 0.0)));
        h.run();
        seen.push(says_holds(h, 0));
    }
    if escape {
        press(h, egui::Key::Escape, egui::Modifiers::NONE);
    }
    button(h, from + egui::vec2(x, 0.0), false);
    seen
}

/// A drag steps by the field's step from the exact value, shows where it
/// has got as it goes, and is one change when let go.
#[test]
fn a_drag_steps_from_the_exact_value_and_is_one_change() {
    let mut h = two_fields(1219.2_f64, |ui, v: &mut f64| {
        ui.add(number(v).step(1.0).decimals(1));
    });
    let at = nth(&h, 0).rect().center();
    let seen = drag(&mut h, at, 40.0, false);
    assert!(seen.iter().any(|s| s == "1229.2"), "{seen:?}");
    assert_eq!(h.state().0.to_bits(), (1219.2_f64 + 10.0).to_bits());
    assert!(!has_keyboard(&h, 0), "a drag is no click");
}

/// Escape while dragging puts the value back.
#[test]
fn escape_cancels_a_drag() {
    let mut h = two_fields(5.0_f64, |ui, v: &mut f64| {
        ui.add(number(v).step(1.0));
    });
    let at = nth(&h, 0).rect().center();
    drag(&mut h, at, 40.0, true);
    assert_eq!(h.state().0, 5.0);
}

/// A field typed only is not dragged or stepped, and takes what is typed.
#[test]
fn a_field_typed_only_is_not_dragged_or_stepped() {
    let mut h = two_fields(5_u32, |ui, v: &mut u32| {
        ui.add(number(v).typed_only());
    });
    let at = nth(&h, 0).rect().center();
    drag(&mut h, at, 40.0, false);
    assert_eq!(h.state().0, 5);
    click(&mut h, 0);
    press(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(says_holds(&h, 0), "5");
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().0, 5);
    type_text(&mut h, "12");
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().0, 12);
}

/// A field says it changed as its value does, once, and not at each key
/// typed into it: what writes a setting on that would write it untaken.
#[test]
fn it_changes_as_its_value_does_and_not_as_it_is_typed() {
    let mut h = two_fields((5_u32, 0), |ui, (v, times): &mut (u32, u32)| {
        if ui.add(number(v)).changed() {
            *times += 1;
        }
    });
    click(&mut h, 0);
    type_text(&mut h, "12");
    assert_eq!(h.state().0, (5, 0));
    press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(h.state().0, (5, 0));
    type_text(&mut h, "12");
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().0, (12, 1));
}

/// Press or let go the pointer's button at `pos`.
fn button_at<S>(h: &mut Harness<'_, S>, pos: egui::Pos2, pressed: bool) {
    h.input_mut().events.push(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    h.run();
}

/// A drag writes the value as it goes, before it is let go, so that
/// whatever shows the job follows it.
#[test]
fn a_drag_writes_as_it_goes() {
    let mut h = two_fields(5.0_f64, |ui, v: &mut f64| {
        ui.add(number(v).step(1.0));
    });
    let at = nth(&h, 0).rect().center();
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run();
    button_at(&mut h, at, true);
    for x in 1..=10_u8 {
        let to = at + egui::vec2(2.0 * f32::from(x), 0.0);
        h.input_mut().events.push(egui::Event::PointerMoved(to));
        h.run();
    }
    assert_eq!(h.state().0, 10.0, "written while still held");
    button_at(&mut h, at + egui::vec2(20.0, 0.0), false);
    assert_eq!(h.state().0, 10.0);
}

/// A whole number's field has a pair of arrows at its right: a click on
/// the upper is one more and on the lower one fewer, stopped at its range.
#[test]
fn a_whole_numbers_arrows_step_it() {
    let mut h = two_fields(2_u32, |ui, v: &mut u32| {
        ui.add(number(v).range(1..=3));
    });
    let rect = nth(&h, 0).rect();
    let up = egui::pos2(rect.right() - 8.0, rect.top() + rect.height() * 0.25);
    let down = egui::pos2(rect.right() - 8.0, rect.top() + rect.height() * 0.75);
    let click_at = |h: &mut Harness<'_, (u32, f64)>, pos: egui::Pos2| {
        h.input_mut().events.push(egui::Event::PointerMoved(pos));
        h.run();
        button_at(h, pos, true);
        button_at(h, pos, false);
        h.state().0
    };
    assert_eq!(click_at(&mut h, up), 3);
    assert_eq!(click_at(&mut h, up), 3, "stopped at its most");
    assert_eq!(click_at(&mut h, down), 2);
    assert_eq!(click_at(&mut h, down), 1);
    assert_eq!(click_at(&mut h, down), 1, "stopped at its least");
    assert_eq!(says_holds(&h, 0), "1");
}

// Rule 8: Tab from input to input in reading order.

/// Tab goes across a row of fields, X, Y, Z, as they are read, and
/// Shift+Tab back.
#[test]
fn tab_goes_across_a_row() {
    let mut h = Harness::new_ui_state(
        |ui, xyz: &mut [f64; 3]| {
            ui.horizontal(|ui| {
                narrow(ui, |ui| {
                    for (v, name) in xyz.iter_mut().zip(["X", "Y", "Z"]) {
                        ui.add(number(v).prefix(name).id_salt(name));
                    }
                });
            });
        },
        [1.0, 2.0, 3.0],
    );
    h.run();
    click(&mut h, 0);
    press(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(has_keyboard(&h, 1));
    press(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    assert!(has_keyboard(&h, 2));
    press(&mut h, egui::Key::Tab, egui::Modifiers::SHIFT);
    assert!(has_keyboard(&h, 1));
    assert_eq!(*h.state(), [1.0, 2.0, 3.0]);
}

// Rule 9: a field's name does not move as rows come and go around it.

/// The keyboard stays in a field of a form, and what was typed into it,
/// as a row appears above it and a ↺ beside it.
#[test]
fn the_keyboard_stays_as_rows_come_and_go() {
    struct Form {
        above: bool,
        depth: f64,
        other: f64,
    }
    let topic = crate::help::topics::passes::STEPOVER;
    let mut h = Harness::new_ui_state(
        move |ui, f: &mut Form| {
            crate::widgets::form(ui, "form", |ui| {
                if f.above {
                    crate::widgets::row_as(ui, "Above", &topic, |ui| {
                        ui.add(number(&mut f.other));
                    });
                }
                let changed = f.depth != 5.0;
                crate::widgets::setting_row(ui, "Depth", &topic, changed, |ui| {
                    ui.add(number(&mut f.depth));
                });
            });
        },
        Form {
            above: false,
            depth: 5.0,
            other: 0.0,
        },
    );
    h.run();
    click(&mut h, 0);
    type_text(&mut h, "6");
    h.state_mut().above = true;
    h.run();
    assert!(has_keyboard(&h, 1), "the keyboard stayed");
    type_text(&mut h, "2");
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().depth, 62.0);
    assert!(has_keyboard(&h, 1), "and with a ↺ beside it");
}

// Rule 11: a spin button, at rest and typed into.

/// A field is a spin button that says its value, with its unit at rest and
/// as typed while typed into.
#[test]
fn a_field_is_a_spin_button_at_rest_and_typed_into() {
    let mut h = two_fields(6.35_f64, |ui, mm: &mut f64| {
        ui.add(
            Measure::Metric
                .field(mm, Quantity::Length)
                .step(0.01)
                .at_least(0.0)
                .at_most(100.0)
                .prefix("Ø"),
        );
    });
    assert_eq!(says_holds(&h, 0), "Ø 6.35 mm");
    click(&mut h, 0);
    assert_eq!(says_holds(&h, 0), "6.35");
    assert_eq!(
        nth(&h, 0).accesskit_node().role(),
        egui::accesskit::Role::SpinButton
    );
}

// The old ones: what stage 0 pinned down.

/// A fraction typed into a whole number's field is refused, not cut to
/// the whole number under it: the count stays, and a line says so.
#[test]
fn a_count_refuses_a_fraction() {
    let mut h = two_fields(3_u32, |ui, n: &mut u32| {
        ui.add(number(n).range(1..=20));
    });
    type_into(&mut h, "2.9");
    assert_eq!(h.state().0, 3, "2.9 is no count");
    assert!(says(&h, "must be a whole number; still 3"), "said why");
}

/// Text that is no number is kept in the field and said to be wrong,
/// not thrown away for the number the field had.
#[test]
fn text_that_is_no_number_is_kept_and_refused() {
    let mut h = two_fields(3.0_f64, |ui, v: &mut f64| {
        ui.add(number(v).range(0.0..=10.0));
    });
    type_into(&mut h, "abc");
    assert_eq!(h.state().0, 3.0);
    assert_eq!(says_holds(&h, 0), "abc", "the text kept");
    assert!(says(&h, "still 3"), "said why");
    // Left and come back to: all of it selected again, and typed over.
    press(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    type_into(&mut h, "3+");
    assert_eq!(says_holds(&h, 0), "3+");
    assert!(says(&h, "not a number; still 3"));
}

/// A press on a field that moves a little before it is let go is a
/// click, which puts the keyboard in it, and changes nothing.
#[test]
fn a_click_that_moves_a_little_changes_nothing() {
    let mut h = two_fields(5.0_f64, |ui, v: &mut f64| {
        ui.add(number(v).step(1.0).range(0.0..=100.0));
    });
    let at = nth(&h, 0).rect().center();
    drag(&mut h, at, 3.0, false);
    assert_eq!(h.state().0, 5.0);
    assert!(has_keyboard(&h, 0));
}

/// Press at `from`, move to `to` a few frames at a time, and let go there.
fn sweep<S>(h: &mut Harness<'_, S>, from: egui::Pos2, to: egui::Pos2) {
    let button = |h: &mut Harness<'_, S>, pos: egui::Pos2, pressed: bool| {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run();
    };
    h.input_mut().events.push(egui::Event::PointerMoved(from));
    h.run();
    button(h, from, true);
    for k in 1..=8_u8 {
        let at = from + (to - from) * (f32::from(k) / 8.0);
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run();
    }
    button(h, to, false);
}

/// The text field drawn.
fn text_field<'h, S>(h: &'h Harness<'_, S>) -> egui_kittest::Node<'h> {
    h.get_by_role(egui::accesskit::Role::TextInput)
}

/// A press beside what a text field holds, drawn across it, selects what
/// it was drawn across, though the press is what brought the keyboard: what
/// is typed next takes its place.
#[test]
fn a_press_drawn_across_a_text_field_selects_what_it_crossed() {
    let mut h = two_fields(String::from("abcdef"), |ui, v: &mut String| {
        ui.add(text(v));
    });
    let rect = text_field(&h).rect();
    sweep(
        &mut h,
        rect.right_center() - egui::vec2(3.0, 0.0),
        rect.left_center() + egui::vec2(1.0, 0.0),
    );
    type_text(&mut h, "x");
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().0, "x");
}

/// Drawn to the right from among what it holds, only what was crossed is
/// selected: what stood before the press is kept.
#[test]
fn a_press_drawn_rightwards_from_among_the_text_keeps_what_was_before_it() {
    let mut h = two_fields(String::from("wwwwwwwwwwww"), |ui, v: &mut String| {
        ui.add(text(v).width(400.0));
    });
    let rect = text_field(&h).rect();
    // Twelve letters at this size are more than 60 points wide.
    sweep(
        &mut h,
        rect.left_center() + egui::vec2(40.0, 0.0),
        rect.right_center() - egui::vec2(3.0, 0.0),
    );
    type_text(&mut h, "x");
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let got = h.state().0.clone();
    assert!(
        got.starts_with('w') && got.ends_with('x') && got.len() < 12,
        "{got}"
    );
}

/// A click on a text field, which brings the keyboard, selects all of it.
#[test]
fn a_click_on_a_text_field_selects_all_of_it() {
    let mut h = two_fields(String::from("abcdef"), |ui, v: &mut String| {
        ui.add(text(v));
    });
    text_field(&h).click();
    h.run();
    type_text(&mut h, "x");
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().0, "x");
}

/// A number field being typed into selects what a press is drawn across.
#[test]
fn a_press_drawn_across_a_number_typed_into_selects_it() {
    let mut h = two_fields(1234.5_f64, |ui, v: &mut f64| {
        ui.add(number(v));
    });
    click(&mut h, 0);
    press(&mut h, egui::Key::End, egui::Modifiers::NONE);
    let rect = nth(&h, 0).rect();
    sweep(
        &mut h,
        rect.right_center() - egui::vec2(3.0, 0.0),
        rect.left_center() + egui::vec2(3.0, 0.0),
    );
    type_text(&mut h, "7");
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().0, 7.0);
}

/// The node that has the keyboard, by what it reads as.
fn keyboard_on<S>(h: &Harness<'_, S>) -> String {
    h.query_all_by(|n| n.is_focused())
        .map(|n| {
            let n = n.accesskit_node();
            n.label().or(n.value()).unwrap_or_default()
        })
        .next()
        .unwrap_or_default()
}

/// Tab comes to a segmented control's choice that is chosen, not to the
/// others; Left and Right choose the one beside it, the keyboard going with
/// the choice, and stop at its ends.
#[test]
fn a_segmented_control_is_worked_by_the_arrows() {
    let mut h = Harness::new_ui_state(
        |ui, (v, other): &mut (u8, f64)| {
            ui.add(number(other).id_salt("before"));
            choice::segmented(ui, v, &[(0, "one"), (1, "two"), (2, "three")]);
        },
        (1_u8, 1.0),
    );
    h.run();
    h.key_press(egui::Key::Tab);
    h.run();
    h.key_press(egui::Key::Tab);
    h.run();
    assert_eq!(keyboard_on(&h), "two", "Tab comes to the one chosen");
    h.key_press(egui::Key::ArrowRight);
    h.run();
    h.run();
    assert_eq!(h.state().0, 2);
    assert_eq!(keyboard_on(&h), "three");
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(h.state().0, 2, "stops at its end");
    h.key_press(egui::Key::ArrowLeft);
    h.run();
    h.key_press(egui::Key::ArrowLeft);
    h.run();
    h.run();
    assert_eq!(h.state().0, 0);
    assert_eq!(keyboard_on(&h), "one");
}

/// Space or Enter on a select drops its list with the keyboard on the one
/// chosen; Down goes to the next, Enter takes it and closes the list, and
/// the keyboard goes back to the select. Escape closes it, taking nothing.
#[test]
fn a_select_is_worked_by_the_keyboard() {
    let mut h = Harness::new_ui_state(
        |ui, v: &mut u8| {
            choice::select(ui, "pick", v, &[0, 1, 2], |v| format!("choice {v}"));
        },
        0_u8,
    );
    h.run();
    h.key_press(egui::Key::Tab);
    h.run();
    h.key_press(egui::Key::Space);
    h.run();
    h.run();
    assert_eq!(
        keyboard_on(&h),
        "choice 0",
        "in its list, on the one chosen"
    );
    assert!(
        !h.get_by_role(egui::accesskit::Role::ComboBox).is_focused(),
        "in its list, not on the select"
    );
    h.key_press(egui::Key::ArrowDown);
    h.run();
    h.run();
    assert_eq!(keyboard_on(&h), "choice 1");
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    assert_eq!(*h.state(), 1);
    assert!(h.query_by_label("choice 2").is_none(), "closed once taken");
    assert!(
        h.get_by_role(egui::accesskit::Role::ComboBox).is_focused(),
        "back on the select"
    );
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    h.run();
    assert!(h.query_by_label("choice 2").is_none(), "Escape closes it");
    assert_eq!(*h.state(), 1, "taking nothing");
}

/// Space ticks a toggle with the keyboard on it, as a click does.
#[test]
fn space_ticks_a_toggle() {
    let mut h = Harness::new_ui_state(
        |ui, on: &mut bool| {
            choice::toggle(ui, on, "on");
        },
        false,
    );
    h.run();
    h.key_press(egui::Key::Tab);
    h.run();
    h.key_press(egui::Key::Space);
    h.run();
    assert!(*h.state());
}

/// Every control with an on and an off says which it is to what reads the
/// window, a screen reader or a test, as well as by its look (decision
/// 0098): a row of choices which is chosen, a box whether it is ticked, a
/// button that stays lit whether it is, a tab whether it shows.
#[test]
fn every_control_says_whether_it_is_on() {
    use crate::widgets;
    let mut h = Harness::new_ui_state(
        |ui, (unit, ticked, tab): &mut (u8, bool, usize)| {
            // Drawn once the theme's fonts are: the tabs' are its own.
            if !ui.fonts(|f| f.definitions().font_data.contains_key("plex")) {
                return;
            }
            choice::segmented(ui, unit, &[(0, "millimetres"), (1, "inches")]);
            choice::toggle(ui, ticked, "flood the cut");
            widgets::lit_button(ui, true, "Machines", 14.0, None);
            widgets::lit_button(ui, false, "Tools", 14.0, None);
            widgets::tabs(
                ui,
                tab,
                &[widgets::Tab::new("Models"), widgets::Tab::new("Position")],
            );
        },
        (1_u8, true, 0_usize),
    );
    crate::theme::apply(&h.ctx);
    h.run();
    // egui says a widget's on or off as accesskit's toggled.
    let on = |h: &Harness<'_, (u8, bool, usize)>, label: &str| {
        h.get_by_label(label).accesskit_node().toggled()
    };
    let (yes, no) = (
        Some(egui::accesskit::Toggled::True),
        Some(egui::accesskit::Toggled::False),
    );
    assert_eq!(on(&h, "inches"), yes);
    assert_eq!(on(&h, "millimetres"), no);
    assert_eq!(on(&h, "flood the cut"), yes);
    assert_eq!(on(&h, "Machines"), yes);
    assert_eq!(on(&h, "Tools"), no);
    assert_eq!(on(&h, "Models"), yes);
    assert_eq!(on(&h, "Position"), no);
}

/// The widest rows of choices the app has fit a form in the properties
/// panel as wide as it opens, beside their label, their options side by
/// side and none over another.
#[test]
fn the_widest_rows_of_choices_fit_the_panel() {
    use crate::help::topics::passes;
    use crate::widgets;
    let rows: [&[(u8, &str)]; 4] = [
        &[(0, "both ways"), (1, "climb"), (2, "conventional")],
        &[(0, "clockwise"), (1, "counter-clockwise")],
        &[(0, "on the curve"), (1, "left"), (2, "right")],
        &[(0, "off"), (1, "pull away"), (2, "trim"), (3, "fail")],
    ];
    for options in rows {
        // The properties panel as it opens, less its margins.
        let mut h = Harness::builder()
            .with_size(egui::vec2(380.0 - 2.0 * 8.0, 80.0))
            .build_ui_state(
                move |ui, v: &mut (u8, Option<egui::Rect>)| {
                    // Drawn once the theme's fonts are.
                    if !ui.fonts(|f| f.definitions().font_data.contains_key("plex")) {
                        return;
                    }
                    widgets::form(ui, "widest", |ui| {
                        widgets::row(ui, &passes::DIRECTION_2D, |ui| {
                            let r = choice::segmented(ui, &mut v.0, options);
                            v.1 = Some(r.rect);
                        });
                    });
                },
                (0_u8, None),
            );
        // The theme's fonts, the heavier words among them, from the frame
        // after.
        crate::theme::apply(&h.ctx);
        h.run();
        let track = h.state().1.unwrap();
        let room = h.ctx.content_rect();
        assert!(
            room.contains_rect(track),
            "{options:?}: {track:?} not within {room:?}"
        );
        let pieces: Vec<egui::Rect> = options
            .iter()
            .map(|(_, name)| h.get_by_label(name).rect())
            .collect();
        for (k, a) in pieces.iter().enumerate() {
            assert!(
                track.contains_rect(*a),
                "{options:?}: a piece outside its track"
            );
            for b in pieces.iter().skip(k + 1) {
                assert!(
                    !a.shrink(0.5).intersects(b.shrink(0.5)),
                    "{options:?}: over another"
                );
            }
        }
    }
}

// What is kept is what was typed, in the field's unit.

/// A length's field keeps a length: a bare number beside one is in the unit
/// it shows, and what divides by a length is refused with what to write, the
/// value left as it was.
#[test]
fn a_length_field_keeps_lengths_alone() {
    let field = || {
        two_fields(6.35_f64, |ui, mm: &mut f64| {
            ui.add(Measure::Imperial.field(mm, Quantity::Length));
        })
    };
    let mut h = field();
    type_into(&mut h, "3/4in");
    assert_eq!(h.state().0, 6.35);
    assert!(says(&h, "write 3/4 * 1in"));
    for (typed, mm) in [
        ("3/4 * 1in", 19.05),
        ("3/4", 19.05),
        ("1in + 1/2", 38.1),
        ("2in / 1in", 50.8),
    ] {
        let mut h = field();
        type_into(&mut h, typed);
        assert!((h.state().0 - mm).abs() < 1e-9, "{typed}: {}", h.state().0);
    }
}

/// A step leaves no noise of the arithmetic in the value.
#[test]
fn a_step_leaves_no_noise() {
    let mut h = two_fields(0.2_f64, |ui, mm: &mut f64| {
        ui.add(Measure::Metric.field(mm, Quantity::Length).step(0.1));
    });
    click(&mut h, 0);
    press(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().0, 0.3);
}

/// Text refused for one thing is not shown in the same field of another with
/// the same value.
#[test]
fn refused_text_stays_with_what_it_was_typed_for() {
    let mut h = two_fields(6.0_f64, |ui, mm: &mut f64| {
        ui.add(Measure::Metric.field(mm, Quantity::Length));
    });
    type_into(&mut h, "abc");
    click(&mut h, 1);
    assert_eq!(says_holds(&h, 0), "abc mm");
    pending::shows_another(&h.ctx);
    h.run();
    assert_eq!(says_holds(&h, 0), "6 mm");
}
