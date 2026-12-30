//! How the tree looks: the states a person sees it in most, each pictured
//! at the size the app opens at (and one at the least it lets the window
//! be), with what it has in sight counted, its rows, words and +'s, and
//! nothing in it lying over anything else.

use super::*;

/// The size the app opens at, and the least it lets the window be.
const OPENING: egui::Vec2 = egui::vec2(1280.0, 820.0);
const LEAST: egui::Vec2 = egui::vec2(820.0, 520.0);

/// How wide the left column is dragged for a thin tree, in points.
const THIN: f32 = 210.0;

/// The left column made `width` points wide, as dragging its edge leaves it.
fn thin(h: &mut Harness<'_, App>, width: f32) {
    let ctx = h.ctx.clone();
    let side = egui::Id::new("side");
    let mut state = egui::containers::panel::PanelState::load(&ctx, side)
        .expect("the left column keeps its size");
    state.outer_rect.max.x = state.outer_rect.min.x + width;
    ctx.data_mut(|d| d.insert_persisted(side, state));
    h.run_steps(4);
}

/// What each + in the tree says under the pointer: it adds, and is not a
/// word of the tree's to read.
const PLUSSES: [&str; 9] = [
    "Add variable",
    "add models or a shape",
    "New layout",
    "New stock",
    "add a model",
    "New setup",
    "add an operation",
    "add a fixture",
    "add a machine",
];

/// What the tree has in sight in state `what`: its rows, its words and its
/// +'s, printed; and each two of its texts and buttons that lie over each
/// other, added to `over`.
fn in_sight(h: &mut Harness<'_, App>, what: &str, over: &mut Vec<String>) {
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT as _;
    h.run_steps(2);
    let sight = h
        .ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("tree-rect")))
        .expect("the tree is drawn");
    let inside = h
        .ctx
        .data(|d| d.get_temp::<egui::Id>(egui::Id::new("tree-ui")))
        .expect("the tree is drawn")
        .accesskit_id();
    // A label's text is its value; a button's, its label.
    let nodes: Vec<(String, egui::Rect, bool)> = h
        .query_all_by(|n| {
            matches!(
                n.role(),
                Role::Label
                    | Role::Button
                    | Role::CheckBox
                    | Role::ComboBox
                    | Role::ProgressIndicator
            ) && std::iter::successors(n.parent(), |p| p.parent()).any(|p| p.locate().0 == inside)
        })
        .map(|n| {
            let a = n.accesskit_node();
            let text = a.label().or_else(|| a.value()).unwrap_or_default();
            let bar = a.role() == Role::ProgressIndicator;
            (text, n.rect(), bar)
        })
        .filter(|(_, r, _)| r.width() > 0.0 && sight.contains_rect(*r))
        .collect();
    let plus = |l: &str| PLUSSES.contains(&l);
    // The texts drawn, where the tree says which (its rows draw what they
    // say rather than lay out a widget for each word); else every label
    // and button there but the +'s and the bars, whose percent is a label
    // of its own beside them.
    let drawn = h
        .ctx
        .data(|d| d.get_temp::<Vec<(String, egui::Rect)>>(egui::Id::new("tree-texts-drawn")));
    let texts: Vec<(String, egui::Rect)> = drawn.map_or_else(
        || {
            nodes
                .iter()
                .filter(|(l, _, bar)| !l.is_empty() && !plus(l) && !bar)
                .map(|(l, r, _)| (l.clone(), *r))
                .collect()
        },
        |drawn| {
            drawn
                .into_iter()
                .filter(|(_, r)| sight.contains_rect(*r))
                .collect()
        },
    );
    let mut rows: Vec<f32> = texts.iter().map(|(_, r)| r.center().y).collect();
    rows.sort_by(f32::total_cmp);
    rows.dedup_by(|a, b| (*a - *b).abs() < 6.0);
    let words: usize = texts
        .iter()
        .map(|(l, _)| l.split_whitespace().count())
        .sum();
    // The +'s drawn, where the tree says which; else every one there.
    let plusses = h
        .ctx
        .data(|d| d.get_temp::<Vec<egui::Rect>>(egui::Id::new("tree-plusses-shown")))
        .map_or_else(
            || nodes.iter().filter(|(l, _, _)| plus(l)).count(),
            |shown| shown.iter().filter(|r| sight.contains_rect(**r)).count(),
        );
    println!(
        "{what}: {} rows, {words} words, {plusses} + in sight",
        rows.len()
    );
    // The widgets, and what the rows draw: the twisty, the picture, the
    // name, each word of the second rank, the status and the +.
    let pieces: Vec<(String, egui::Rect)> = h
        .ctx
        .data(|d| d.get_temp::<Vec<(String, egui::Rect)>>(egui::Id::new("tree-pieces-drawn")))
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, r)| sight.contains_rect(*r))
        .collect();
    let widgets: Vec<(String, egui::Rect)> = nodes.into_iter().map(|(l, r, _)| (l, r)).collect();
    let apart = |a: &egui::Rect, b: &egui::Rect| !a.shrink(0.5).intersects(b.shrink(0.5));
    for (i, (a, ra)) in pieces.iter().enumerate() {
        for (b, rb) in pieces.iter().skip(i + 1) {
            if !apart(ra, rb) {
                over.push(format!("{what}: '{a}' {ra:?} over '{b}' {rb:?}"));
            }
        }
    }
    // A widget may hold another whole, as a row holds the bar of its run;
    // two lying partly over each other lie over each other.
    for (i, (a, ra)) in widgets.iter().enumerate() {
        for (b, rb) in widgets.iter().skip(i + 1) {
            if !apart(ra, rb) && !ra.contains_rect(*rb) && !rb.contains_rect(*ra) {
                over.push(format!("{what}: '{a}' {ra:?} over '{b}' {rb:?}"));
            }
        }
    }
    // A row's widget holds what the row draws in it: only a piece lying
    // partly over a widget, across its edge, lies over it.
    for (a, ra) in &pieces {
        for (b, rb) in &widgets {
            if !apart(ra, rb) && !rb.contains_rect(*ra) {
                over.push(format!("{what}: '{a}' {ra:?} across '{b}' {rb:?}"));
            }
        }
    }
}

/// Pictured as `name`, and what is in sight counted and held apart.
fn look(h: &mut Harness<'_, App>, name: &str, over: &mut Vec<String>) {
    h.run_steps(3);
    shoot(h, name);
    in_sight(h, name, over);
}

/// Click at `at`, as a pointer would, without asking what is there.
fn click_at(h: &mut Harness<'_, App>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(1);
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(1);
    }
    h.run_steps(2);
}

/// The topmost of the rows labelled `label`.
fn topmost(h: &Harness<'_, App>, label: &str) -> egui::Rect {
    h.get_all_by_label(label)
        .map(|n| n.rect())
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .unwrap_or_else(|| panic!("no row '{label}'"))
}

/// The rows labelled `label`, top to bottom.
fn rows(h: &Harness<'_, App>, label: &str) -> Vec<egui::Rect> {
    let mut r: Vec<egui::Rect> = h.get_all_by_label(label).map(|n| n.rect()).collect();
    r.sort_by(|a, b| a.top().total_cmp(&b.top()));
    r
}

/// The app at `size`, `path` opened and its models loaded.
fn opened(size: egui::Vec2, path: &Path) -> Harness<'static, App> {
    let mut h = harness_of(size, 1.0);
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path.to_path_buf());
    settle(&mut h);
    h
}

/// The jig's job written beside the pictures with its model found from
/// there, and with a second setup that starts from what its first left.
fn two_setups(dir: &Path) -> PathBuf {
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/sled_base.step").display().to_string();
    let mut second = job.setups[0].clone();
    second.name = "second".into();
    second.starts_from = Some("top".into());
    job.setups.push(second);
    job.validate().unwrap();
    let path = dir.join("two-setups.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();
    path
}

/// The tree in the states a person sees it in most: the jig as opened, its
/// layout open, and with every section folded; the sheet example; two
/// setups generating; Simulate on, the playhead in one operation and
/// another selected; a stock carried over another layout; the light theme;
/// the least window; and a new job. Each picture's rows, words and +'s in
/// sight are printed, and no text or button in the tree lies over another.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn tree_look() {
    use crate::document::Selection;

    let dir = output_dir().join("tree-look");
    std::fs::create_dir_all(&dir).unwrap();
    let mut over = Vec::new();

    // The jig as it opens, then each section folded, from the foot up so
    // the rows above stay where they are; the twisty left of the name.
    let mut h = opened(OPENING, &repo("examples/rail-jig.camcraft"));
    look(&mut h, "tree_look_jig", &mut over);
    for label in ["NC programs", "Setups", "Layouts", "Models", "Variables"] {
        let row = topmost(&h, label);
        click_at(&mut h, egui::pos2(row.left() - 8.0, row.center().y));
    }
    look(&mut h, "tree_look_jig_folded", &mut over);

    let mut h = opened(OPENING, &repo("examples/sheet.camcraft"));
    look(&mut h, "tree_look_sheet", &mut over);

    // Two setups generating, the second waiting for the first.
    let mut h = opened(OPENING, &two_setups(&dir));
    let ctx = h.ctx.clone();
    h.state_mut()
        .select_for_snapshot(Selection::Setup("top".into()));
    h.run_steps(3);
    h.state_mut().generate_all_for_snapshot(&ctx);
    for _ in 0..24 {
        std::thread::sleep(Duration::from_millis(50));
        h.step();
    }
    assert!(h.state().generating_any_for_snapshot());
    look(&mut h, "tree_look_generating", &mut over);
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Stop all")
    })
    .click();
    settle(&mut h);

    // The jig with a second layout and a copy of its setup, its first
    // generated and simulated: the playhead in the rough, the finish
    // selected; then a stock carried over the second layout's stocks; then
    // the light theme.
    let mut h = opened(OPENING, &repo("examples/rail-jig.camcraft"));
    let ctx = h.ctx.clone();
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.add_layout();
        doc.duplicate_setup("top");
        doc.select(Selection::Operation("top".into(), 1));
    }
    settle(&mut h);
    h.state_mut().playback_for_snapshot(false);
    h.state_mut().set_view_for_snapshot(0, 0.4, u32::MAX);
    look(&mut h, "tree_look_playhead", &mut over);

    let stock = rows(&h, "block")[1].center();
    let stocks = rows(&h, "Stocks")[1].center();
    // The pointer over a group, a heading that only folds, then over a row
    // that is selected by a click: the first lights only its chevron.
    h.hover_at(stocks);
    h.run_steps(2);
    shoot(&mut h, "tree_hover_group");
    h.hover_at(stock);
    h.run_steps(2);
    shoot(&mut h, "tree_hover_item");
    h.hover_at(stock);
    h.run_steps(1);
    h.drag_at(stock);
    h.run_steps(1);
    for step in 1..=8_u8 {
        h.hover_at(stock.lerp(stocks, f32::from(step) / 8.0));
        h.run_steps(1);
    }
    h.run_steps(2);
    shoot(&mut h, "tree_look_drag");
    h.key_press(egui::Key::Escape);
    h.run_steps(1);
    h.drop_at(stocks);
    h.run_steps(2);

    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "catppuccin-latte")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    camcraft_ui::theme::set_palette(&ctx, light);
    look(&mut h, "tree_look_light", &mut over);
    camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);

    // The least window: the jig generated, with a copy of its setup.
    let mut h = opened(LEAST, &repo("examples/rail-jig.camcraft"));
    let ctx = h.ctx.clone();
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.duplicate_setup("top");
        doc.select(Selection::Setup("top".into()));
    }
    look(&mut h, "tree_look_narrow", &mut over);

    // The same with a second layout, the left column dragged thin: the
    // names keep their room and the words beside them give way.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.add_layout();
    }
    settle(&mut h);
    thin(&mut h, THIN);
    look(&mut h, "tree_look_thin", &mut over);
    // And with Models and Layouts folded, so its setups are in sight, the
    // second setup selected.
    for label in ["Layouts", "Models"] {
        let row = topmost(&h, label);
        click_at(&mut h, egui::pos2(row.left() - 8.0, row.center().y));
    }
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Setup("top copy".into()));
    }
    look(&mut h, "tree_look_thin_setups", &mut over);

    // A new job, nothing in it yet.
    let mut h = harness_of(OPENING, 1.0);
    h.run_steps(2);
    h.state_mut().new_job();
    h.run_steps(4);
    look(&mut h, "tree_look_new_job", &mut over);
    // The machines it can be on, from the row that asks for one.
    h.get_by_label(crate::machines::choice::CHOOSE_A_MACHINE)
        .click();
    h.run_steps(4);
    shoot(&mut h, "tree_look_choose_machine");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Outputs);
    }
    h.run_steps(3);
    shoot(&mut h, "tree_look_no_machine_panel");

    // Two machines, each with setups under it.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        for name in ["shop router", "small mill"] {
            doc.job
                .machines
                .insert(name.into(), camcraft_job::Machine::posting("masso"));
        }
        doc.add_setup();
        doc.add_output("shop router");
        doc.add_output("small mill");
        doc.write_setup("small mill", "Setup 1", true);
        if let Some(s) = doc.output_mut("small mill").unwrap().setup_mut("Setup 1") {
            s.wcs = 56;
        }
        doc.select(Selection::OutputSetup(
            "small mill".into(),
            "Setup 1".into(),
        ));
    }
    h.run_steps(4);
    shoot(&mut h, "tree_look_machines");
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Output("shop router".into()));
    }
    h.run_steps(4);
    shoot(&mut h, "tree_look_machine_panel");

    assert!(over.is_empty(), "{}", over.join("\n"));
}

/// The jig with two copies of its model, all three selected by a click and
/// a Shift click ([decision 0116]): each row lit as selected, and the panel
/// the last clicked's, under one quiet line that says how many.
///
/// [decision 0116]: ../../../../docs/decisions/0116-several-rows-selected.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn tree_several_selected() {
    use crate::document::Selection;

    let mut over = Vec::new();
    let mut h = opened(OPENING, &repo("examples/rail-jig.camcraft"));
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.duplicate_model("sled_base");
        doc.duplicate_model("sled_base");
        doc.select_alone(Selection::Model("sled_base".into()));
        doc.select_through(Selection::Model("sled_base copy".into()));
    }
    settle(&mut h);
    look(&mut h, "tree_several_selected", &mut over);
    assert!(
        h.query_by_label("3 models selected").is_some(),
        "the panel says how many"
    );
    assert!(over.is_empty(), "{}", over.join("\n"));
}

/// Every status a row of the tree shows, at once, as the tree draws them,
/// in the dark theme and the light.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn tree_look_statuses() {
    let mut themed = false;
    let mut h = Harness::builder()
        .with_size(egui::vec2(320.0, 860.0))
        .wgpu_setup(graphics())
        .build_ui(move |ui| {
            // The fonts are bound from the frame after.
            if !themed {
                camcraft_ui::theme::apply(ui.ctx());
                ui.ctx().request_repaint();
                themed = true;
                return;
            }
            egui::Frame::new()
                .fill(ui.visuals().panel_fill)
                .inner_margin(egui::Margin::same(8))
                .show(ui, crate::browser::every_status);
        });
    h.run_steps(4);
    shoot(&mut h, "tree_look_statuses");
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "catppuccin-latte")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    camcraft_ui::theme::set_palette(&h.ctx.clone(), light);
    h.run_steps(4);
    shoot(&mut h, "tree_look_statuses_light");
}

/// No text or button in the setup's panel, in sight, over another: `what`
/// names the picture, for the failure.
fn panel_apart(h: &mut Harness<'_, App>, what: &str) {
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT as _;
    h.run_steps(2);
    let sight = h
        .ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("setup-panel-rect")))
        .expect("the setup's panel is drawn");
    let inside = h
        .ctx
        .data(|d| d.get_temp::<egui::Id>(egui::Id::new("setup-panel-ui")))
        .expect("the setup's panel is drawn")
        .accesskit_id();
    let texts: Vec<(String, egui::Rect)> = h
        .query_all_by(|n| {
            matches!(
                n.role(),
                Role::Label
                    | Role::Link
                    | Role::Button
                    | Role::CheckBox
                    | Role::ComboBox
                    | Role::Tab
            ) && std::iter::successors(n.parent(), |p| p.parent()).any(|p| p.locate().0 == inside)
        })
        .map(|n| {
            let a = n.accesskit_node();
            (
                a.label().or_else(|| a.value()).unwrap_or_default(),
                n.rect(),
            )
        })
        .filter(|(_, r)| r.width() > 0.0 && sight.contains_rect(*r))
        .collect();
    assert!(!texts.is_empty(), "{what}: nothing found in the panel");
    for (i, (a, ra)) in texts.iter().enumerate() {
        for (b, rb) in texts.iter().skip(i + 1) {
            assert!(
                !ra.shrink(0.5).intersects(rb.shrink(0.5)),
                "{what}: '{a}' {ra:?} over '{b}' {rb:?}"
            );
        }
    }
    println!(
        "{what}: {} texts in the panel, none over another",
        texts.len()
    );
}

/// A setup's panel, where it says which layout the setup cuts: the jig's,
/// with its one place; then with two more of the same layout and one of a
/// second. Each at the size the app opens at and at the least.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn setup_layout() {
    use crate::document::Selection;
    use camcraft_job::LayoutPlace;

    let both = |h: &mut Harness<'_, App>, name: &str| {
        h.set_size(OPENING);
        h.run_steps(4);
        shoot(h, name);
        panel_apart(h, name);
        h.set_size(LEAST);
        h.run_steps(4);
        shoot(h, &format!("{name}_least"));
        panel_apart(h, &format!("{name}_least"));
        h.set_size(OPENING);
        h.run_steps(4);
    };
    let mut h = opened(OPENING, &repo("examples/rail-jig.camcraft"));
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 0_usize));
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Setup("top".into()));
        doc.active = Some("top".into());
    }
    settle(&mut h);
    both(&mut h, "setup_layout_one");

    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        for _ in 0..2 {
            assert!(doc.add_place("top").is_some(), "its blocks are measured");
        }
        let second = doc.add_layout();
        doc.setup_mut("top")
            .expect("the jig has its setup")
            .places
            .push(LayoutPlace::of(second));
        doc.select(Selection::Setup("top".into()));
    }
    settle(&mut h);
    both(&mut h, "setup_layout_several");
}
