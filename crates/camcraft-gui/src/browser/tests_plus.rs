//! The + at the right end of each row that can have something added: one
//! thing added at once, several in a menu with the words of the row's
//! right-click menu, the + key for the row chosen or holding the keyboard,
//! and the +'s in one column that a narrow tree keeps in sight.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::*;

/// The tree of the rail jig, what it asked the app to do kept beside it.
fn tree(width: f32) -> Harness<'static, (Document, Vec<BrowserAction>)> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    let job = camcraft_session::read_job(&path).unwrap();
    let doc = Document::opened(1, Some(path), job);
    let mut h = Harness::builder()
        .with_size(egui::vec2(width, 700.0))
        .build_ui_state(
            themed(|ui, (doc, actions): &mut (Document, Vec<BrowserAction>)| {
                actions.extend(show(
                    ui,
                    doc,
                    Measure::Metric,
                    &crate::test_jobs::no_libraries(),
                ));
            }),
            (doc, Vec::new()),
        );
    h.run_steps(3);
    h
}

/// Click the button labelled `label`, and let the tree take it.
fn press(h: &mut Harness<'_, (Document, Vec<BrowserAction>)>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(2);
}

/// Where only one thing can be added, the + adds it at once, and is named
/// for it.
#[test]
fn one_thing_is_added_at_once() {
    let mut h = tree(360.0);
    let before = |h: &Harness<'_, (Document, Vec<BrowserAction>)>| {
        let j = &h.state().0.job;
        [j.variables.len(), j.layouts.len(), j.setups.len()]
    };
    let was = before(&h);
    for (k, label) in ["Add variable", "New layout", "New setup"]
        .into_iter()
        .enumerate()
    {
        press(&mut h, label);
        let mut want = was;
        for n in want.iter_mut().take(k + 1) {
            *n += 1;
        }
        assert_eq!(before(&h), want, "after {label}");
    }
}

/// The Models row's + opens its menu: models from files, or a shape the job
/// makes, the box first and the others after it, in that order.
#[test]
fn models_offer_files_or_a_shape() {
    let mut h = tree(360.0);
    assert!(h.query_by_label("Add box").is_none(), "no menu yet");
    press(&mut h, "add models or a shape");
    let tops: Vec<f32> = [
        "Add models…",
        "Add box",
        "Add cylinder",
        "Add tube",
        "Add cone",
        "Add sphere",
        "Add dome",
        "Add wedge",
    ]
    .iter()
    .map(|l| h.get_by_label(l).rect().top())
    .collect();
    assert!(tops.is_sorted(), "{tops:?}");
    let models = h.state().0.job.models.len();
    press(&mut h, "Add box");
    assert_eq!(h.state().0.job.models.len(), models + 1);
    press(&mut h, "add models or a shape");
    press(&mut h, "Add cone");
    let made = h.state().0.job.models.last().unwrap();
    assert_eq!(made.name, "Cone");
    assert_eq!(made.shape.map(|s| s.kind()), Some("cone"));
    press(&mut h, "add models or a shape");
    press(&mut h, "Add models…");
    assert_eq!(h.state().1, [BrowserAction::AddModels(ModelsFor::Job)]);
}

/// A layout's groups each have a +: Stocks' adds a stock at once; Models'
/// opens a menu of every model of the job, the jig's one model too though
/// the layout lays it already, as a layout may lay a model again (decision
/// 0114), and of model files, which go into the layout, chosen for them.
#[test]
fn a_layouts_groups_offer_a_stock_or_a_model() {
    let mut h = tree(360.0);
    press(&mut h, "New stock");
    assert_eq!(h.state().0.job.layouts[0].stocks.len(), 2);
    let rows = h.get_all_by_label("sled_base").count();
    press(&mut h, "add a model");
    assert_eq!(
        h.get_all_by_label("sled_base").count(),
        rows + 1,
        "the jig's one model is offered though its layout lays it"
    );
    assert!(h.query_by_label("No model").is_none());
    press(&mut h, "Add model files…");
    assert_eq!(h.state().1, [BrowserAction::AddModels(ModelsFor::Job)]);
    assert_eq!(h.state().0.selection, Selection::Layout("block".into()));
}

/// Choose `model` from layout `block`'s Models + menu: the lowest row of
/// that name, the menu's, below the tree's.
fn lay_from_menu(h: &mut Harness<'_, (Document, Vec<BrowserAction>)>, model: &str) {
    press(h, "add a model");
    h.get_all_by_label(model)
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
        .click();
    h.run_steps(2);
}

/// A model of the job the layout does not lay is laid by the Models
/// group's +, where its file puts it, and chosen there.
#[test]
fn a_model_of_the_job_is_laid_from_the_models_group() {
    let mut h = tree(360.0);
    let added = h.state_mut().0.add_box();
    // A box added is laid in the layout in hand: take it out again.
    let at = h.state().0.job.layouts[0].parts.len() - 1;
    assert!(h.state_mut().0.remove_part("block", at));
    h.run_steps(2);
    lay_from_menu(&mut h, &added);
    let parts = &h.state().0.job.layouts[0].parts;
    assert_eq!(parts.last().map(|p| p.model.as_str()), Some(added.as_str()));
    assert_eq!(
        h.state().0.selection,
        Selection::Part("block".into(), parts.len() - 1)
    );
}

/// A model the layout lays already, chosen from the Models group's +
/// before its parts are placed, adds nothing, as there is nowhere known
/// to set the new part clear of them, and the log says so as Duplicate
/// says it (decision 0114).
#[test]
fn a_model_laid_already_waits_until_its_parts_are_placed() {
    let mut h = tree(360.0);
    let before = h.state().0.job.clone();
    let notes = h.state().0.log.len();
    lay_from_menu(&mut h, "sled_base");
    assert_eq!(h.state().0.job, before);
    assert_eq!(h.state().0.log.len(), notes + 1);
    assert_eq!(
        h.state().0.log.last().map(|(_, t)| t.as_str()),
        Some(crate::document::not_duplicated("block").as_str())
    );
}

/// A setup's Operations + opens the groups of operations, as the setup's
/// right-click menu does.
#[test]
fn a_setup_offers_its_operations() {
    let mut h = tree(360.0);
    let count = h.state().0.job.setups[0].operations.len();
    press(&mut h, "add an operation");
    h.get_by_label_contains("3D").click();
    h.run_steps(2);
    press(&mut h, "Contour");
    let ops = &h.state().0.job.setups[0].operations;
    assert_eq!(ops.len(), count + 1);
    assert_eq!(ops[count].strategy.name(), "contour");
}

/// The + key adds to the row holding the keyboard, or to the row chosen
/// while nothing holds it; = does the same. A menu it opens is gone through
/// with the arrows and Enter.
#[test]
fn the_plus_key() {
    let mut h = tree(360.0);
    let variables = h.state().0.job.variables.len();
    h.get_by_label("Variables").focus();
    h.run_steps(2);
    h.key_press(egui::Key::Plus);
    h.run_steps(2);
    assert_eq!(h.state().0.job.variables.len(), variables + 1, "focused");

    h.state_mut().0.selection = Selection::Setups;
    h.ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    h.run_steps(2);
    let setups = h.state().0.job.setups.len();
    h.key_press(egui::Key::Equals);
    h.run_steps(2);
    assert_eq!(h.state().0.job.setups.len(), setups + 1, "chosen");

    // A layout's group holding the keyboard: Stocks adds a stock at once,
    // Models opens its menu.
    h.get_by_label("Stocks").focus();
    h.run_steps(2);
    h.key_press(egui::Key::Plus);
    h.run_steps(2);
    assert_eq!(h.state().0.job.layouts[0].stocks.len(), 2, "New stock");
    h.get_all_by_label("Models")
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
        .focus();
    h.run_steps(2);
    h.key_press(egui::Key::Plus);
    h.run_steps(2);
    assert!(
        h.query_by_label("Add model files…").is_some(),
        "its menu is open"
    );
}

/// A setup has no + of its own: the + key on it, or on it chosen while
/// nothing has the keyboard, opens its Operations' menu, the setup opened
/// first where it was folded; Enter on an operation adds it.
#[test]
fn the_plus_key_on_a_setup_adds_an_operation() {
    let mut h = tree(360.0);
    let count = h.state().0.job.setups[0].operations.len();
    let setup_id = egui::Id::new(("tree setup", h.state().0.id, "top"));
    let surrender = |h: &mut Harness<'_, (Document, Vec<BrowserAction>)>| {
        h.ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        h.run_steps(2);
    };
    for folded in [false, true] {
        if folded {
            let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
                &h.ctx, setup_id, true,
            );
            state.set_open(false);
            state.store(&h.ctx);
        }
        h.state_mut().0.selection = Selection::Setup("top".into());
        h.key_press(egui::Key::Escape);
        surrender(&mut h);
        assert!(h.query_by_label_contains("3D").is_none(), "no menu yet");
        h.key_press(egui::Key::Plus);
        h.run_steps(4);
        assert!(
            h.query_by_label_contains("3D").is_some(),
            "folded {folded}: the + key on the setup opens its Operations' menu"
        );
        assert!(look::is_open(&h.ctx, setup_id), "the setup is open");
    }
    h.get_by_label_contains("3D").click();
    h.run_steps(2);
    press(&mut h, "Contour");
    assert_eq!(h.state().0.job.setups[0].operations.len(), count + 1);
}

/// Every + is at the right end of the tree, in one column, past the end of
/// its row's name; in a narrow tree, a long name gives way to it.
#[test]
fn the_plusses_line_up_and_stay_in_sight() {
    for (width, long) in [(360.0, false), (180.0, true)] {
        let mut h = tree(width);
        let name = "a setup with a name far longer than the tree is wide";
        if long {
            h.state_mut().0.add_setup();
            let doc = &mut h.state_mut().0;
            let last = doc.job.setups.len() - 1;
            doc.job.setups[last].name = name.into();
            h.run_steps(2);
        }
        let plusses: Vec<egui::Rect> = [
            "Add variable",
            "add models or a shape",
            "New layout",
            "New stock",
            "add a model",
            "New setup",
            "add a machine",
        ]
        .into_iter()
        .map(|l| h.get_by_label(l).rect())
        .chain(h.get_all_by_label("add an operation").map(|n| n.rect()))
        .collect();
        for p in &plusses {
            assert!(
                (p.right() - plusses[0].right()).abs() < 0.5 && p.right() <= width,
                "{width}: {plusses:?}"
            );
        }
        for (row, plus) in [("Variables", "Add variable"), ("Setups", "New setup")] {
            let row = h.get_by_label(row).rect();
            assert!(
                row.right() <= h.get_by_label(plus).rect().left(),
                "{width}: {row:?}"
            );
        }
        if long {
            let row = h
                .query_all_by(|n| {
                    n.role() == egui::accesskit::Role::Button
                        && n.label().is_some_and(|l| l.starts_with("a setup with"))
                })
                .next()
                .unwrap()
                .rect();
            assert!(
                row.right() <= plusses[0].left(),
                "the long name runs under the +: {row:?}"
            );
        }
    }
}

/// A setup's Fixtures + offers a model from a file, which asks for model
/// files to be fixtures of that setup.
#[test]
fn the_fixtures_plus_offers_a_model_from_a_file() {
    let mut h = tree(360.0);
    press(&mut h, "add a fixture");
    press(&mut h, "Model from a file…");
    assert_eq!(
        h.state().1,
        [BrowserAction::AddModels(ModelsFor::Fixtures("top".into()))]
    );
}
