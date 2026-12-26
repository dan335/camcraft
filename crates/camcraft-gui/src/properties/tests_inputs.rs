//! Every control that takes a value, in every panel of a job, the tool and
//! machine library windows and Settings, is one of `ui::field`'s, and in a
//! job's panels names the setting it edits.

use camcraft_core::job::{LengthUnit, Machine, ToolKind};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::tests_formulas::{every_panel, owners_job, panel};
use super::tests_ranges::{full_tool, taper};
use super::*;
use crate::document::NewFixture;
use crate::ui::typed::{FIELDS, INPUTS, Input};

/// Whether `n` takes a value: a number, text, a list that drops, a box, a
/// radio button, a slider, or a button that stays down where chosen.
fn takes_a_value(role: Role, toggled: bool) -> bool {
    matches!(
        role,
        Role::SpinButton
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::ComboBox
            | Role::CheckBox
            | Role::RadioButton
            | Role::Slider
            | Role::Switch
    ) || (role == Role::Button && toggled)
}

/// What is wrong with `h` as it stands, `what` it shows: each control that
/// takes a value and is none of `ui::field`'s, and where `named`, each that
/// names no setting. How many controls there were.
fn strays<S>(h: &mut Harness<'_, S>, what: &str, named: bool, wrong: &mut Vec<String>) -> usize {
    // A sheet's drawing spins while it waits on its arrangement: a few
    // frames, not as many as it takes to stop.
    h.run_steps(2);
    INPUTS.with(|i| i.borrow_mut().clear());
    FIELDS.with(|f| f.borrow_mut().clear());
    h.run_steps(1);
    let inputs = INPUTS.with(|i| i.borrow().clone());
    let fields = FIELDS.with(|f| f.borrow().clone());
    // No two of one frame answer to one id: such fields are one field to
    // egui, sharing the keyboard, what is typed and a drag.
    let mut ids: Vec<_> = inputs.iter().collect();
    ids.sort_by_key(|(_, id, _)| id.value());
    for pair in ids.windows(2) {
        if pair[0].1 == pair[1].1 {
            wrong.push(format!(
                "{what}: two inputs answer to one id, a {:?} of row {:?} and a {:?} of row {:?}",
                pair[0].0, pair[0].2, pair[1].0, pair[1].2
            ));
        }
    }
    let mut seen = 0;
    for n in h.query_all_by(|n| takes_a_value(n.role(), n.toggled().is_some())) {
        seen += 1;
        let n = n.accesskit_node();
        let said = format!(
            "{what}: {:?} {:?}",
            n.role(),
            n.label().or(n.value()).unwrap_or_default()
        );
        let (id, _) = n.locate();
        let Some((kind, _, row)) = inputs.iter().find(|(_, i, _)| i.accesskit_id() == id) else {
            wrong.push(format!("{said} is none of ui::field's"));
            continue;
        };
        // A number field names its own; any other the row's it is in. A
        // window's button is no value of the job.
        let names = match kind {
            Input::Number | Input::Window => true,
            _ => row.is_some(),
        };
        if named && !names {
            wrong.push(format!("{said} ({kind:?}) names no setting"));
        }
    }
    if named {
        for f in fields
            .iter()
            .filter(|f| f.setting.is_none() && f.row.is_none())
        {
            wrong.push(format!(
                "{what}: a number field of {} names no setting",
                f.of
            ));
        }
    }
    seen
}

/// Every control of every panel of a job takes a value through `ui::field`
/// and names its setting: the job's, a stock of each shape, a box and a
/// model, a setup's tabs, every operation tab of every strategy, and an NC
/// program.
#[test]
fn every_input_of_a_jobs_panels_is_a_field_naming_its_setting() {
    let (doc, setup) = owners_job(LengthUnit::Mm);
    let mut doc = doc;
    let boxed = doc.add_box();
    let tube = doc.add_shape(camcraft_core::job::Shape::ALL[1]);
    // Two fixtures of each kind, so that the cards of one kind stand
    // together with fields of the same names.
    for new in [NewFixture::Box, NewFixture::Box, NewFixture::Cylinder] {
        doc.add_fixture(&setup, &new).unwrap();
        doc.add_fixture(&setup, &new).unwrap();
    }
    let mut h = panel(doc, Measure::Metric);
    let mut wrong = Vec::new();
    let mut seen = 0;
    let mut look = |h: &mut Harness<'_, Document>, what: &str, _: &str| {
        seen += strays(h, what, true, &mut wrong);
    };
    h.state_mut().select(Selection::Job);
    look(&mut h, "job", "");
    h.state_mut().select(Selection::Model(tube));
    look(&mut h, "tube", "");
    every_panel(&mut h, (&setup, &boxed), &mut look);
    let output = h.state().job.outputs[0].name.clone();
    h.state_mut().select(Selection::Output(output));
    look(&mut h, "NC program", "");
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(seen > 500, "{seen} controls looked at");
}

/// Every control of the tool library's window and its editor, each kind of
/// tool and each tab, and of the machine library's window and its editor,
/// each tab, takes a value through `ui::field`.
#[test]
fn every_input_of_the_libraries_is_a_field() {
    use crate::machines::MachineManager;
    use crate::machines::editor::machine_fields;
    use crate::tools::editor::{WorkFor, tool_fields};
    use crate::tools::manager::ToolManager;
    let work_for = WorkFor {
        material: None,
        machine: None,
    };
    let dir = std::env::temp_dir().join(format!("camcraft-inputs-{}", std::process::id()));
    let mut wrong = Vec::new();
    let mut seen = 0;
    let kinds = [
        ToolKind::Flat,
        ToolKind::Ball,
        ToolKind::Bullnose,
        ToolKind::Cone,
        ToolKind::Drill,
        ToolKind::ThreadMill,
    ];
    for kind in kinds {
        for page in 0..5_usize {
            let mut h = drawing(full_tool(kind), |ui, tool| {
                let id = ui.id().with("tool-page");
                ui.data_mut(|d| d.insert_temp(id, page));
                tool_fields(ui, tool, Measure::Metric, true, &work_for);
            });
            seen += strays(
                &mut h,
                &format!("{kind:?} tool, tab {page}"),
                false,
                &mut wrong,
            );
        }
    }
    let mut tools = ToolManager::with_library(dir.join("tools.toml"));
    tools.show_for_snapshot("t", Some(full_tool(ToolKind::Flat)));
    let mut h = drawing(tools, |ui, tools| tools.ui(ui));
    seen += strays(&mut h, "tool library", false, &mut wrong);
    let machine = Machine {
        nose: vec![taper()],
        tool_table: std::iter::once((
            3,
            camcraft_core::job::TableTool::of("flat-6", &camcraft_core::job::ToolSpec::default()),
        ))
        .collect(),
        ..Machine::default()
    };
    for page in 0..5_usize {
        let mut h = drawing(machine.clone(), |ui, machine| {
            let id = ui.id().with("machine-page");
            ui.data_mut(|d| d.insert_temp(id, page));
            machine_fields(ui, machine, (&[], None), Measure::Metric, true);
        });
        seen += strays(&mut h, &format!("machine, tab {page}"), false, &mut wrong);
    }
    let mut machines = MachineManager::with_library(dir.join("machines.toml"));
    machines.show_for_snapshot("router", machine);
    let mut h = drawing(machines, |ui, machines| machines.ui(ui, None));
    seen += strays(&mut h, "machine library", false, &mut wrong);
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(seen > 100, "{seen} controls looked at");
}

/// A harness drawing `state` with `draw`, its fonts loaded first.
fn drawing<'a, S: 'a>(
    state: S,
    mut draw: impl FnMut(&mut egui::Ui, &mut S) + 'a,
) -> Harness<'a, S> {
    let mut fonts = false;
    Harness::builder()
        .with_size(egui::vec2(1200.0, 1000.0))
        .build_ui_state(
            move |ui, state: &mut S| {
                if !fonts {
                    theme::apply(ui.ctx());
                    fonts = true;
                    return;
                }
                draw(ui, state);
            },
            state,
        )
}

/// Every control of Settings takes a value through `ui::field`.
#[test]
fn every_input_of_settings_is_a_field() {
    let mut h = drawing(crate::settings::Settings::default(), |ui, settings| {
        let mut open = true;
        let ctx = ui.ctx().clone();
        settings.show(
            &ctx,
            &mut open,
            &crate::shared::Shared::default(),
            ctx.content_rect(),
        );
    });
    let mut wrong = Vec::new();
    let seen = strays(&mut h, "Settings", false, &mut wrong);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(seen >= 5, "{seen} controls looked at");
}
