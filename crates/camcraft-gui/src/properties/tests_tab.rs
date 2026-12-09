//! Tab pressed through the panels: an operation's on each of its tabs, a
//! stock's, and the tool editor's on each of its pages. After each press
//! the keyboard is on an input, never on nothing and never on a field's ƒx,
//! ↺ or ×; every number field is reached; and tabbing through a form changes
//! nothing in what it edits.
//!
//! Each walk is printed (`--nocapture`), the node with the keyboard after
//! each press, to read where it goes.

use camcraft_core::job::{FixedBox, LengthUnit, Place, StockSpec, StrategySpec, ToolSpec};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;
use crate::ui::measure::Measure;

/// No tools nor machines of the person's nor System ones.
fn no_machines() -> Libraries<'static> {
    static NONE: std::collections::BTreeMap<String, camcraft_core::job::Machine> =
        std::collections::BTreeMap::new();
    Libraries {
        tools: None,
        machines: Some(&NONE),
        system_machines: &[],
    }
}

/// A plate cut from a fixed box by an adaptive operation with a tool.
fn job() -> (Document, String) {
    let (mut doc, setup) = crate::document::with_plate();
    doc.job.unit = LengthUnit::Mm;
    doc.job.stocks[0].spec = StockSpec::FixedBox(FixedBox {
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
    let i = doc
        .add_operation(&setup, StrategySpec::named("adaptive").unwrap())
        .unwrap();
    doc.use_tool(&setup, i, "t".into(), None);
    doc.checkpoint();
    (doc, setup)
}

/// The panel for `doc`'s selection, as the app draws it.
fn panel(doc: Document) -> Harness<'static, Document> {
    let mut fonts = false;
    let mut h = Harness::builder()
        .with_size(egui::vec2(560.0, 1400.0))
        .build_ui_state(
            move |ui, doc: &mut Document| {
                if !fonts {
                    theme::apply(ui.ctx());
                    fonts = true;
                    return;
                }
                doc.work_out_expressions();
                show(
                    ui,
                    doc,
                    Measure::Metric,
                    ViewPicks::default(),
                    &no_machines(),
                );
            },
            doc,
        );
    h.run();
    h
}

/// The node with the keyboard: its id, and its role and what it reads as;
/// or "nothing".
fn focused<S>(h: &Harness<'_, S>) -> Step {
    h.query_all_by(|n| n.is_focused())
        .map(|n| (Some(node_id(&n)), describe(&n)))
        .next()
        .unwrap_or_else(|| (None, "nothing".to_string()))
}

/// A node's id, to tell one node from another from frame to frame.
fn node_id(n: &egui_kittest::Node<'_>) -> String {
    format!("{:?}", n.accesskit_node().id())
}

fn describe(n: &egui_kittest::Node<'_>) -> String {
    let node = n.accesskit_node();
    format!(
        "{:?} {:?} {:?}",
        node.role(),
        node.label().unwrap_or_default(),
        node.value().unwrap_or_default()
    )
}

/// Whether a node described by [`describe`] is a field's ƒx, ↺ or ×: what
/// Tab skips.
fn is_aside(described: &str) -> bool {
    described.contains("ƒx")
        || described.contains('\u{e148}')
        || described.contains("remove the expression")
        || described.contains("\"clear: ")
        || described.contains("Back to the default")
}

/// One press of a walk: what has the keyboard after it, its node's id and
/// how it reads.
type Step = (Option<String>, String);

/// Press Tab from nothing with the keyboard until it comes round to where
/// the first press put it, or `most` times, and say what has it after each.
fn walk<S>(h: &mut Harness<'_, S>, most: usize) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    for _ in 0..most {
        h.key_press(egui::Key::Tab);
        h.run();
        let step = focused(h);
        let round = steps
            .first()
            .is_some_and(|(first, _)| first.is_some() && *first == step.0);
        steps.push(step);
        if round {
            break;
        }
    }
    steps
}

/// Every number field drawn: its id, and how it reads.
fn number_fields<S>(h: &Harness<'_, S>) -> Vec<Step> {
    h.query_all_by_role(egui::accesskit::Role::SpinButton)
        .map(|n| (Some(node_id(&n)), describe(&n)))
        .collect()
}

/// What is wrong with a walk: a press that left the keyboard on nothing,
/// one that stopped on a ƒx, ↺ or ×, and a number field never reached.
fn faults(steps: &[Step], fields: &[Step]) -> Vec<String> {
    let mut faults = Vec::new();
    for (i, (id, s)) in steps.iter().enumerate() {
        if id.is_none() {
            faults.push(format!("press {}: the keyboard is on nothing", i + 1));
        } else if is_aside(s) {
            faults.push(format!("press {}: stopped on {s}", i + 1));
        }
    }
    for (id, f) in fields {
        if !steps.iter().any(|(s, _)| s == id) {
            faults.push(format!("never reached: {f}"));
        }
    }
    faults
}

/// The lines of `after` written as a job file that `before` has not.
fn changes<T: serde::Serialize>(before: &T, after: &T) -> Vec<String> {
    let text = |v: &T| toml::to_string(v).unwrap_or_default();
    let was = text(before);
    text(after)
        .lines()
        .filter(|l| !was.lines().any(|w| w == *l))
        .map(str::to_string)
        .collect()
}

/// The most presses a walk takes to come round: more than any form here
/// has inputs.
const MOST: usize = 120;

/// Walk `h` with Tab, print the walk under `title`, and say what is wrong
/// with it.
fn check<S>(h: &mut Harness<'_, S>, title: &str) -> Vec<String> {
    let fields = number_fields(h);
    let steps = walk(h, MOST);
    println!("== {title}: {} number fields", fields.len());
    for (_, f) in &fields {
        println!("     field {f}");
    }
    for (i, (_, s)) in steps.iter().enumerate() {
        println!("  {:2}. {s}", i + 1);
    }
    faults(&steps, &fields)
        .into_iter()
        .map(|f| format!("{title}: {f}"))
        .collect()
}

/// Tab through each of an operation's tabs: from input to input, never on
/// nothing nor on a ƒx, ↺ or ×, every number field reached, and the job as
/// it was.
#[test]
#[ignore = "fails until stage 1 of the inputs rework: run with --features ui-snapshots -- --ignored"]
fn tab_goes_through_an_operations_inputs() {
    let mut wrong = Vec::new();
    for (k, name) in ["Tool", "Geometry", "Heights", "Passes", "Linking"]
        .into_iter()
        .enumerate()
    {
        let (mut doc, setup) = job();
        doc.selection = Selection::Operation(setup, 0);
        let mut h = panel(doc);
        h.ctx
            .data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), k));
        h.run();
        let job_before = h.state().job.clone();
        wrong.extend(check(&mut h, &format!("operation, {name}")));
        if h.state().job != job_before {
            wrong.push(format!(
                "operation, {name}: the job changed: {:?}",
                changes(&job_before, &h.state().job)
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Tab through a stock's panel, as through an operation's.
#[test]
#[ignore = "fails until stage 1 of the inputs rework: run with --features ui-snapshots -- --ignored"]
fn tab_goes_through_a_stocks_inputs() {
    let (mut doc, _) = job();
    doc.selection = Selection::Stock(doc.job.stocks[0].name.clone());
    let mut h = panel(doc);
    let job_before = h.state().job.clone();
    let mut wrong = check(&mut h, "stock");
    if h.state().job != job_before {
        wrong.push(format!(
            "stock: the job changed: {:?}",
            changes(&job_before, &h.state().job)
        ));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Tab through each page of the tool editor, as through a panel.
#[test]
#[ignore = "fails until stage 1 of the inputs rework: run with --features ui-snapshots -- --ignored"]
fn tab_goes_through_the_tool_editors_inputs() {
    use crate::tools::editor::{WorkFor, tool_fields};
    let mut wrong = Vec::new();
    for page in ["General", "Cutter", "Holder", "Presets", "Post"] {
        let tool = ToolSpec {
            diameter: 6.35,
            flutes: Some(2),
            rpm: 18_000,
            presets: vec![camcraft_core::job::Preset {
                name: "Roughing".into(),
                feed: Some(1000.0),
                plunge_feed: Some(300.0),
                ..camcraft_core::job::Preset::default()
            }],
            ..ToolSpec::default()
        };
        let mut fonts = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(560.0, 1400.0))
            .build_ui_state(
                move |ui, tool: &mut ToolSpec| {
                    if !fonts {
                        theme::apply(ui.ctx());
                        fonts = true;
                        return;
                    }
                    tool_fields(ui, tool, Measure::Metric, true, &WorkFor::default());
                },
                tool,
            );
        h.run();
        h.get_by_label(page).click();
        h.run();
        // Clicking the page's tab gave it the keyboard: start from nothing.
        h.key_press(egui::Key::Escape);
        h.run();
        let before = h.state().clone();
        wrong.extend(check(&mut h, &format!("tool editor, {page}")));
        if *h.state() != before {
            wrong.push(format!(
                "tool editor, {page}: the tool changed: {:?}",
                changes(&before, h.state())
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
