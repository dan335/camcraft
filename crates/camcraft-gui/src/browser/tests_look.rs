//! How a row is drawn ([`super::look`]): a row's + at rest and when it
//! shows, the second rank giving way to the name, a picture for every kind,
//! and the selected row told from the setup shown.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::*;

/// The tree of the rail jig, `width` wide, with a copy of its setup, `top
/// copy`, and what `change` makes of it; the setup `top` selected and shown.
fn tree(width: f32, change: impl FnOnce(&mut Document)) -> Harness<'static, Document> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    let job = camcraft_session::read_job(&path).unwrap();
    let mut doc = Document::opened(1, Some(path), job);
    doc.duplicate_setup("top");
    change(&mut doc);
    doc.select(Selection::Setup("top".into()));
    let mut h = Harness::builder()
        .with_size(egui::vec2(width, 800.0))
        .build_ui_state(
            themed(|ui, doc: &mut Document| {
                show(ui, doc, Measure::Metric);
            }),
            doc,
        );
    h.run_steps(3);
    h
}

/// The +'s drawn this frame.
fn plusses_shown(h: &Harness<'_, Document>) -> Vec<egui::Rect> {
    h.ctx
        .data(|d| d.get_temp::<Vec<egui::Rect>>(egui::Id::new("tree-plusses-shown")))
        .unwrap_or_default()
}

/// The texts drawn this frame, and where.
fn texts(h: &Harness<'_, Document>) -> Vec<(String, egui::Rect)> {
    h.ctx
        .data(|d| d.get_temp::<Vec<(String, egui::Rect)>>(egui::Id::new("tree-texts-drawn")))
        .unwrap_or_default()
}

/// The topmost row labelled `label`: a setup's before its copy's, the row
/// before the NC program's line of the same name.
fn button<'h>(h: &'h Harness<'_, Document>, label: &'h str) -> egui_kittest::Node<'h> {
    h.query_all_by(|n| {
        n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(label)
    })
    .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
    .unwrap_or_else(|| panic!("no row '{label}'"))
}

/// The row labelled `label` and the + on the same line labelled `plus`.
fn row_and_plus(h: &Harness<'_, Document>, label: &str, plus: &str) -> (egui::Rect, egui::Rect) {
    let row = button(h, label).rect();
    let plus = h
        .get_all_by_label(plus)
        .map(|n| n.rect())
        .find(|p| (p.center().y - row.center().y).abs() < 2.0)
        .unwrap_or_else(|| panic!("no + on the row '{label}'"));
    (row, plus)
}

/// The lowest row labelled `label`: the copy's group, under the
/// setup's.
fn lowest<'h>(h: &'h Harness<'_, Document>, label: &'h str) -> egui_kittest::Node<'h> {
    h.query_all_by(|n| n.label().as_deref() == Some(label))
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap_or_else(|| panic!("no row '{label}'"))
}

/// A section's + shows at rest, as does a group's holding nothing; one
/// holding something shows its + while it is hovered or has the keyboard,
/// and not otherwise. Tab from the row reaches its + all the same, and the +
/// key on it opens what it adds. A setup's own row has none: its groups
/// have them, as a layout's do.
#[test]
fn a_rows_plus_shows_when_it_is_wanted() {
    let mut h = tree(360.0, |doc| {
        doc.setup_mut("top copy").unwrap().fixtures.clear();
    });
    let shown = |h: &Harness<'_, Document>, rect: egui::Rect| plusses_shown(h).contains(&rect);
    let on_line = |h: &Harness<'_, Document>, row: egui::Rect, plus: &str| {
        h.get_all_by_label(plus)
            .map(|n| n.rect())
            .find(|p| (p.center().y - row.center().y).abs() < 2.0)
    };

    // At rest: the sections' +'s, and an empty group's.
    let (_, section) = row_and_plus(&h, "Setups", "New setup");
    assert!(shown(&h, section), "a section's + always shows");
    let empty = on_line(&h, lowest(&h, "Fixtures").rect(), "add a fixture").unwrap();
    assert!(shown(&h, empty), "an empty group's + always shows");
    let top = button(&h, "top").rect();
    assert!(
        on_line(&h, top, "add an operation").is_none(),
        "a setup's row has no +"
    );
    let copy_row = lowest(&h, "Operations").rect();
    let copy = on_line(&h, copy_row, "add an operation").unwrap();
    assert!(!shown(&h, copy), "a group's + is hidden at rest");

    // Hovered.
    h.hover_at(copy_row.center());
    h.run_steps(2);
    assert!(shown(&h, copy), "the hovered group's + shows");
    h.hover_at(egui::pos2(copy_row.center().x, 790.0));
    h.run_steps(2);
    assert!(!shown(&h, copy), "hidden again once the pointer leaves");

    // The keyboard on the row, then Tab to its +: shown, and the + key on
    // it opens its menu.
    lowest(&h, "Operations").focus();
    h.run_steps(2);
    assert!(shown(&h, copy), "the + of the row with the keyboard shows");
    h.key_press(egui::Key::Tab);
    h.run_steps(2);
    let id = egui::Id::new(("tree setup operations", h.state().id, "top copy")).with("plus");
    assert_eq!(
        h.ctx.memory(|m| m.focused()),
        Some(id),
        "Tab from the row reaches its +"
    );
    assert!(shown(&h, copy), "the + with the keyboard shows");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert!(
        h.query_by_label_contains("3D").is_some(),
        "Enter on the + opens its menu"
    );
}

/// The texts drawn on the line of `row`.
fn on_line(h: &Harness<'_, Document>, row: egui::Rect) -> Vec<String> {
    texts(h)
        .into_iter()
        .filter(|(_, r)| (r.center().y - row.center().y).abs() < 4.0)
        .map(|(t, _)| t)
        .collect()
}

/// In a narrow tree the name wins: the words beside an operation, here
/// *untested*, give way before its name is shortened, and are there where
/// there is room.
#[test]
fn the_second_rank_gives_way_to_the_name() {
    let name = "roughing the top";
    let label = format!("1. {name}");
    let change = |doc: &mut Document| doc.job.setups[0].operations[0].name = name.into();

    let h = tree(420.0, change);
    let on_row = on_line(&h, button(&h, &label).rect());
    assert!(on_row.contains(&name.to_string()), "{on_row:?}");
    assert!(
        on_row.contains(&UNTESTED_TAG.to_string()),
        "said: {on_row:?}"
    );

    let h = tree(300.0, change);
    let on_row = on_line(&h, button(&h, &label).rect());
    assert!(
        on_row.contains(&name.to_string()),
        "the name is drawn whole: {on_row:?}"
    );
    assert!(
        !on_row.contains(&UNTESTED_TAG.to_string()),
        "untested gave way: {on_row:?}"
    );
}

/// A setup says which layout it cuts where the job has more than one, the
/// first word to give way in a narrow tree; with one, nothing.
#[test]
fn a_setup_says_its_layout_where_there_are_more() {
    let name = "underside, second clamping";
    let change = |doc: &mut Document| {
        doc.add_layout();
        let last = doc.job.setups.len() - 1;
        doc.job.setups[last].name = name.into();
    };
    let cut = |h: &Harness<'_, Document>| h.state().job.layouts[0].name.clone();

    let h = tree(420.0, change);
    let layout = cut(&h);
    let row = button(&h, name).rect();
    let on_row: Vec<String> = texts(&h)
        .into_iter()
        .filter(|(_, r)| (r.center().y - row.center().y).abs() < 4.0)
        .map(|(t, _)| t)
        .collect();
    assert!(on_row.contains(&name.to_string()), "{on_row:?}");
    assert!(
        on_row.contains(&layout),
        "the layout it cuts is said: {on_row:?}"
    );

    let h = tree(300.0, change);
    let row = button(&h, name).rect();
    let on_row: Vec<String> = texts(&h)
        .into_iter()
        .filter(|(_, r)| (r.center().y - row.center().y).abs() < 4.0)
        .map(|(t, _)| t)
        .collect();
    assert!(
        on_row.contains(&name.to_string()),
        "the name is drawn whole: {on_row:?}"
    );
    assert!(!on_row.contains(&layout), "the layout gave way: {on_row:?}");

    // With one layout in the job, a setup does not say which it cuts.
    let h = tree(420.0, |_| {});
    let layout = cut(&h);
    let row = button(&h, "top").rect();
    assert!(
        !texts(&h)
            .iter()
            .any(|(t, r)| *t == layout && (r.center().y - row.center().y).abs() < 4.0),
        "one layout: nothing to say"
    );
}

/// Every kind of row has a picture, from the icon font the app bundles:
/// egui's own fonts have none of them, so it is the bundled one that draws.
#[test]
fn every_kind_has_a_picture() {
    let glyphs: Vec<char> = Kind::ALL.iter().map(|k| k.icon().glyph()).collect();
    let mut distinct = glyphs.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), glyphs.len(), "one picture for each kind");

    let font = egui::FontId::proportional(14.0);
    let mut plain = Harness::new_ui(|_| {});
    plain.run();
    let mut ours = Harness::new_ui(|ui| theme::apply(ui.ctx()));
    ours.run_steps(2);
    for c in glyphs {
        assert!(
            !plain.ctx.fonts_mut(|f| f.has_glyph(&font, c)),
            "egui's own fonts have U+{:04X}",
            u32::from(c)
        );
        assert!(
            ours.ctx.fonts_mut(|f| f.has_glyph(&font, c)),
            "the bundled font lacks U+{:04X}",
            u32::from(c)
        );
    }
    // A codepoint of the icon set the font was not cut with: not there.
    assert!(!ours.ctx.fonts_mut(|f| f.has_glyph(&font, '\u{e0ac}')));
}

/// The selected row is the lit one; the setup the view shows is told by its
/// name's weight, not by light, so the two are told apart at a glance.
#[test]
fn the_selected_row_and_the_setup_shown_differ() {
    let mut h = tree(360.0, |_| {});
    h.state_mut().select(Selection::Operation("top".into(), 0));
    h.run_steps(2);
    assert_eq!(h.state().shown_setup(), Some("top"));
    let lit: Vec<egui::Rect> = h
        .ctx
        .data(|d| d.get_temp::<Vec<egui::Rect>>(egui::Id::new("tree-lit")))
        .unwrap_or_default();
    let op = button(&h, "1. rough").rect();
    let setup = button(&h, "top").rect();
    assert_eq!(lit.len(), 1, "one row lit: {lit:?}");
    assert!(
        lit[0].contains(op.center()),
        "the operation selected is lit"
    );
    assert!(!lit[0].contains(setup.center()), "the setup shown is not");
    assert!(lit[0].width() >= 340.0, "lit across the tree: {:?}", lit[0]);
    let pieces: Vec<(String, egui::Rect)> = h
        .ctx
        .data(|d| d.get_temp::<Vec<(String, egui::Rect)>>(egui::Id::new("tree-pieces-drawn")))
        .unwrap_or_default();
    let named = |rect: egui::Rect| {
        pieces
            .iter()
            .find(|(p, r)| p.starts_with("name") && (r.center().y - rect.center().y).abs() < 2.0)
            .map(|(p, _)| p.clone())
    };
    assert_eq!(named(setup).as_deref(), Some("name shown"));
    assert_eq!(named(op).as_deref(), Some("name"));
}

/// The rows lit this frame.
fn lit(h: &Harness<'_, Document>) -> Vec<egui::Rect> {
    h.ctx
        .data(|d| d.get_temp::<Vec<egui::Rect>>(egui::Id::new("tree-lit")))
        .unwrap_or_default()
}

/// A layout's Stocks is a heading that folds: the pointer over it lights
/// no row, a click folds it and selects nothing, and a second opens it; to
/// a screen reader it is a heading that expands, saying whether it is open.
#[test]
fn a_layouts_group_only_folds() {
    let mut h = tree(360.0, |_| {});
    let stocks = h.get_by_label("Stocks").rect();
    h.hover_at(stocks.center());
    h.run_steps(2);
    assert!(
        !lit(&h).iter().any(|r| r.contains(stocks.center())),
        "a group is not lit as a row is"
    );
    assert_eq!(
        h.get_by_label("Stocks")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(true)
    );
    let before = h.state().selection.clone();
    let rows = |h: &Harness<'_, Document>| h.get_all_by_label("block").count();
    let open = rows(&h);
    h.get_by_label("Stocks").click();
    h.run_steps(3);
    assert_eq!(h.state().selection, before, "nothing selected");
    assert_eq!(rows(&h), open - 1, "its stock folded away");
    assert_eq!(
        h.get_by_label("Stocks")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(false)
    );
    h.get_by_label("Stocks").click();
    h.run_steps(3);
    assert_eq!(rows(&h), open, "open again");
}

/// A group holding nothing does not answer the pointer: not lit, a click
/// on it does nothing. Its + is still there.
#[test]
fn an_empty_group_does_not_respond() {
    let mut h = tree(360.0, |doc| {
        doc.add_layout();
    });
    // The new layout's Models, the lowest: it has none.
    let empty = h
        .get_all_by_label("Models")
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
        .rect();
    h.hover_at(empty.center());
    h.run_steps(2);
    assert!(
        !lit(&h).iter().any(|r| r.contains(empty.center())),
        "not lit"
    );
    let before = h.state().selection.clone();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: empty.center(),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(1);
    }
    h.run_steps(2);
    assert_eq!(h.state().selection, before, "a click does nothing");
    assert!(
        h.get_all_by_label("add a model")
            .any(|p| (p.rect().center().y - empty.center().y).abs() < 2.0),
        "its + is still there"
    );
}
