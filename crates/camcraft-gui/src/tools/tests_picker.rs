//! The picker as a person works it: what is typed narrows it, the keys go
//! through it and take a tool, a header orders it, and tools the operation
//! cannot use are left out until asked for.

use std::cell::RefCell;
use std::rc::Rc;

use camcraft_job::{Job, Machine, StrategySpec, TableTool, ToolKind, ToolSpec};
use camcraft_session::library::Folder;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::picker::{Numbers, Outcome, Over, Picked, ToolPicker};
use camcraft_ui::measure::Measure;

fn tool(kind: ToolKind, diameter: f64, comment: &str) -> ToolSpec {
    ToolSpec {
        kind,
        diameter,
        comment: comment.into(),
        ..ToolSpec::default()
    }
}

/// A library of three, named by their makers' codes.
fn library() -> Folder {
    let mut root = Folder::default();
    let at = root.create(&[], "router").unwrap();
    for (name, tool) in [
        ("SRF4", tool(ToolKind::Flat, 6.35, "Up-Cut Spiral")),
        ("SRB4", tool(ToolKind::Ball, 3.175, "Ball Nose Up-Cut")),
        ("1504", tool(ToolKind::Cone, 12.7, "Vee Groove")),
    ] {
        root.at_mut(&at).unwrap().tools.insert(name.into(), tool);
    }
    root
}

type Said = Rc<RefCell<Outcome>>;

/// The picker drawn over `job`, and the last thing but *still open* it said.
fn open(picker: ToolPicker, job: Option<Job>) -> (Harness<'static, ToolPicker>, Said) {
    open_on(picker, job, library())
}

/// As [`open`], over the tool library `library`.
fn open_on(
    picker: ToolPicker,
    job: Option<Job>,
    library: Folder,
) -> (Harness<'static, ToolPicker>, Said) {
    open_at(picker, job, library, None)
}

/// As [`open_on`], over the job's machine `machine`.
fn open_at(
    picker: ToolPicker,
    job: Option<Job>,
    library: Folder,
    machine: Option<&'static str>,
) -> (Harness<'static, ToolPicker>, Said) {
    let said: Said = Rc::new(RefCell::new(Outcome::Open));
    let says = said.clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1300.0, 850.0))
        .build_ui_state(
            move |ui, picker: &mut ToolPicker| {
                let ctx = ui.ctx().clone();
                if !ctx.fonts(|f| f.definitions().font_data.contains_key("plex")) {
                    return;
                }
                let over = Over {
                    job: job.as_ref(),
                    numbers: match machine {
                        Some(name) => Numbers::Job(Some(name.into())),
                        None => Numbers::Machine(None),
                    },
                };
                let outcome = picker.show(&ctx, &over, &library, Measure::Metric);
                if outcome != Outcome::Open {
                    *says.borrow_mut() = outcome;
                }
            },
            picker,
        );
    camcraft_ui::theme::apply(&h.ctx);
    h.run_steps(4);
    (h, said)
}

/// What was taken, by name.
fn taken(said: &Said) -> Option<String> {
    match &*said.borrow() {
        Outcome::Chosen { tool, .. } => Some(match tool {
            Picked::Job(name) | Picked::Library(_, name, _) => name.clone(),
        }),
        _ => None,
    }
}

fn type_text(h: &mut Harness<'_, ToolPicker>, text: &str) {
    h.input_mut().events.push(egui::Event::Text(text.into()));
    h.run_steps(3);
}

fn press(h: &mut Harness<'_, ToolPicker>, key: egui::Key) {
    h.key_press(key);
    h.run_steps(3);
}

/// Opened, it takes what is typed; Down goes to the first tool found, and
/// Enter takes it, with no click.
#[test]
fn a_tool_is_picked_from_the_keyboard() {
    let (mut h, said) = open(ToolPicker::for_machine("m".into(), None), None);
    assert!(h.query_by_label("1504").is_some());
    type_text(&mut h, "upcut 1/8");
    assert!(h.query_by_label("SRB4").is_some(), "found by what it is");
    assert!(h.query_by_label("SRF4").is_none() && h.query_by_label("1504").is_none());
    press(&mut h, egui::Key::Enter);
    assert_eq!(taken(&said), None, "nothing is chosen yet");
    press(&mut h, egui::Key::ArrowDown);
    press(&mut h, egui::Key::Enter);
    assert_eq!(taken(&said).as_deref(), Some("SRB4"));
}

/// The keys take the list with them: the tool they come to is whole in sight,
/// going down a long list and back up it.
#[test]
fn the_tool_the_keys_come_to_is_in_sight() {
    let mut long = Folder::default();
    for n in 1..=60 {
        let t = tool(ToolKind::Flat, 6.0, "one of many");
        long.tools.insert(format!("bit-{n}"), t);
    }
    let picker = ToolPicker::for_machine("m".into(), None);
    let (mut h, _) = open_on(picker, None, long);
    let header = h.get_by_label("Sort by name").rect().bottom();
    let foot = h.get_by_label("Cancel").rect().top();
    let seen = |h: &mut Harness<'_, ToolPicker>, n: usize| {
        // Long enough for the list to come to rest.
        h.run_steps(40);
        // In the list, and named beside it.
        let name = format!("bit-{n}");
        let row = h
            .query_all_by_label(&name)
            .map(|r| r.rect())
            .min_by(|a, b| a.left().total_cmp(&b.left()))
            .unwrap();
        assert!(row.top() > header && row.bottom() < foot, "{name}: {row:?}");
    };
    for _ in 0..40 {
        press(&mut h, egui::Key::ArrowDown);
    }
    seen(&mut h, 40);
    for _ in 0..37 {
        press(&mut h, egui::Key::ArrowUp);
    }
    seen(&mut h, 3);
}

/// Escape empties the search, and closes the picker once it is empty.
#[test]
fn escape_empties_the_search_then_closes() {
    let (mut h, said) = open(ToolPicker::for_machine("m".into(), None), None);
    type_text(&mut h, "vee");
    press(&mut h, egui::Key::Escape);
    assert_eq!(*said.borrow(), Outcome::Open);
    assert!(h.query_by_label("SRF4").is_some(), "every tool again");
    press(&mut h, egui::Key::Escape);
    assert_eq!(*said.borrow(), Outcome::Cancelled);
}

/// A header clicked puts the tools in its order, and clicked again the other
/// way round.
#[test]
fn a_header_orders_the_tools() {
    let (mut h, _) = open(ToolPicker::for_machine("m".into(), None), None);
    let top = |h: &Harness<'_, ToolPicker>| {
        let y = |name: &str| h.get_by_label(name).rect().top();
        ["1504", "SRB4", "SRF4"]
            .into_iter()
            .min_by(|a, b| y(a).total_cmp(&y(b)))
            .unwrap()
    };
    h.get_by_label("Sort by ø").click();
    h.run_steps(3);
    assert_eq!(top(&h), "SRB4");
    h.get_by_label("Sort by ø").click();
    h.run_steps(3);
    assert_eq!(top(&h), "1504");
}

/// A tool the operation cannot cut with is left out, and how many are is
/// said; they come back when asked for. A stepover the preset changes rules
/// out none.
#[test]
fn tools_the_operation_cannot_use_are_left_out() {
    let mut job = camcraft_session::read_job(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/rail-jig.camcraft"
    )))
    .unwrap();
    job.tools.clear();
    let setup = job.setups[0].name.clone();
    let op = &mut job.setups[0].operations[0];
    op.strategy = StrategySpec::named("face").unwrap();
    op.passes.stepover = 10.0;
    let picker = ToolPicker::new(crate::worker::DocId::default(), setup, 0, &job);
    let (mut h, _) = open(picker, Some(job));
    assert!(
        h.query_by_label("SRB4").is_none(),
        "a ball faces nothing flat"
    );
    assert!(
        h.query_by_label("SRF4").is_some(),
        "narrower than the stepover"
    );
    let hide = h.get_by_label_contains("Hide tools this operation");
    hide.click();
    h.run_steps(3);
    assert!(h.query_by_label("SRB4").is_some());
}

/// The example's job with no tools, facing, and on its machine, `router`: the
/// library's SRF4 as T3, its ball as T5 and a tool since deleted as T9. The
/// library, and a picker for the facing.
fn on_a_router() -> (Job, Folder, ToolPicker) {
    let mut library = library();
    let folder = library.at_mut(&["router".to_string()]).unwrap();
    for (name, tool) in &mut folder.tools {
        tool.id = Some(format!("id-{name}"));
    }
    let mut machine = Machine::default();
    for (n, name) in [(3, "SRF4"), (5, "SRB4")] {
        let held = TableTool::of(name, &folder.tools[name]);
        machine.tool_table.insert(n, held);
    }
    let mut gone = TableTool::of("gone", &tool(ToolKind::Flat, 20.0, ""));
    gone.id = Some("id-gone".into());
    machine.tool_table.insert(9, gone);
    let mut job = camcraft_session::read_job(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/rail-jig.camcraft"
    )))
    .unwrap();
    job.tools.clear();
    *job.spec_mut("router").unwrap() = machine;
    job.setups[0].operations[0].strategy = StrategySpec::named("face").unwrap();
    job.setups[0].operations[0].tool = None;
    let setup = job.setups[0].name.clone();
    let picker = ToolPicker::new(crate::worker::DocId::default(), setup, 0, &job);
    (job, library, picker)
}

/// Where the machine has a tool table the picker opens on what is loaded in it,
/// each under its number; those the operation cannot use are left out, one the
/// library no longer has is said, and one taken is the library's.
#[test]
fn it_opens_on_the_tools_loaded_in_the_machine() {
    let (job, library, picker) = on_a_router();
    let (mut h, said) = open_at(picker, Some(job), library, Some("router"));
    assert!(h.query_by_label("On router (1)").is_some());
    assert!(h.query_by_label("T3").is_some() && h.query_by_label("SRF4").is_some());
    assert!(h.query_by_label("SRB4").is_none(), "a ball faces nothing");
    assert!(h.query_by_label("1504").is_none(), "not loaded");
    assert!(
        h.query_by_label_contains("1 loaded tool is not listed")
            .is_some()
    );
    press(&mut h, egui::Key::ArrowDown);
    press(&mut h, egui::Key::Enter);
    assert!(matches!(
        &*said.borrow(),
        Outcome::Chosen { tool: Picked::Library(folder, name, _), .. }
            if *folder == ["router"] && name == "SRF4"
    ));
}

/// The operation's own tool, loaded in the machine, is the one chosen there,
/// and taking it again takes the job's, its preset kept. Not loaded, the picker
/// opens on the job's tools instead.
#[test]
fn it_opens_on_the_operations_own_tool() {
    let (mut job, library, _) = on_a_router();
    let mine = library.at(&["router".to_string()]).unwrap().tools["SRF4"].clone();
    job.tools.insert("my bit".into(), mine);
    job.setups[0].operations[0].tool = Some("my bit".into());
    let setup = job.setups[0].name.clone();
    let open_it = |job: &Job| {
        let picker = ToolPicker::new(crate::worker::DocId::default(), setup.clone(), 0, job);
        open_at(picker, Some(job.clone()), library.clone(), Some("router"))
    };
    let (mut h, said) = open_it(&job);
    assert!(h.query_by_label("SRF4").is_some(), "on the machine");
    press(&mut h, egui::Key::Enter);
    assert_eq!(taken(&said).as_deref(), Some("my bit"));

    let machine = job.spec_mut("router").unwrap();
    machine.tool_table.remove(&3);
    let (h, _) = open_it(&job);
    assert!(h.query_all_by_label("my bit").count() > 0, "in the job");
    assert!(h.query_by_label("SRF4").is_none());
}

/// A machine with no tool the operation can use, or no tool table, is not
/// opened on; the one with no table is not offered either.
#[test]
fn a_machine_with_nothing_to_use_is_not_opened_on() {
    let (mut job, library, picker) = on_a_router();
    job.spec_mut("router").unwrap().tool_table.remove(&3);
    let (h, _) = open_at(
        picker.clone(),
        Some(job.clone()),
        library.clone(),
        Some("router"),
    );
    assert!(h.query_by_label("On router (0)").is_some());
    assert!(h.query_by_label("SRF4").is_some(), "the library's");
    job.spec_mut("router").unwrap().tool_table.clear();
    let (h, _) = open_at(picker, Some(job), library, Some("router"));
    assert!(h.query_by_label_contains("On router").is_none());
}
