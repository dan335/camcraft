//! Renders the real app headlessly to PNG files, so it can be looked at without a
//! window and a person at the screen.
//!
//! The approach is nodemangler's (`mangler_gui/src/ui_snapshots.rs`). These are
//! not assertions about pixels. They exist because a visual defect (the part
//! upside down, a panel cramped, a label clipped) is invisible to ordinary tests.
//! The viewport renders offscreen through wgpu, so it appears in the snapshot too.
//!
//! Behind the off-by-default `ui-snapshots` feature and `#[ignore]`d. Run with
//! `--release`, because the job runs in the engine:
//!
//! ```text
//! cargo test --release -p camcraft-gui --features ui-snapshots -- --ignored --nocapture
//! ```
//!
//! and open the paths it prints (under `target/ui-snapshots/`).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use crate::app::App;
use camcraft_ui::field::choice;

mod control_states;
mod tool_lists;
mod tree_look;

fn output_dir() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-snapshots");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// How long the worker may say nothing before a picture gives up on it: a
/// piece of work that tells nothing as it goes (a job opened, a model loaded)
/// says its one word when it is done, and a machine busy with other work
/// makes it slower, not silent for ever.
const WORKER_QUIET: Duration = Duration::from_secs(600);

/// Step frames until the worker has replied, and anything the reply started (a
/// job's models, once it has opened) has finished too: for as long as it is
/// still saying something, however busy the machine is, and until it has
/// said nothing for [`WORKER_QUIET`].
pub(crate) fn settle(harness: &mut Harness<'_, App>) {
    let mut heard = harness.state().worker_heard_for_snapshot();
    let mut since = Instant::now();
    loop {
        harness.step();
        while harness.state().busy().is_some() {
            let now = harness.state().worker_heard_for_snapshot();
            if now != heard {
                (heard, since) = (now, Instant::now());
            }
            assert!(
                since.elapsed() < WORKER_QUIET,
                "the worker never finished: nothing from it for {} s, {heard} words in all",
                WORKER_QUIET.as_secs()
            );
            std::thread::sleep(Duration::from_millis(50));
            harness.step();
        }
        // Let the reply's effects land and the layout settle; stop once that
        // starts nothing more.
        harness.run_steps(4);
        if harness.state().busy().is_none() {
            break;
        }
    }
}

/// Step frames until the playback material stands, shaded, where the playhead
/// is; then let the frames after it land. It waits for as long as the
/// material's thread is still saying something, however busy the machine is,
/// and gives up once it has said nothing for `quiet` seconds: the longest it
/// is silent is at the start, while it turns the program into moves and
/// shades the first image.
fn catch_up(harness: &mut Harness<'_, App>, quiet: u64) {
    let quiet = Duration::from_secs(quiet);
    harness.run_steps(2);
    let mut heard = harness.state_mut().live_heard_for_snapshot();
    let mut since = Instant::now();
    while !harness.state_mut().live_caught_up_for_snapshot() {
        let now = harness.state_mut().live_heard_for_snapshot();
        if now != heard {
            (heard, since) = (now, Instant::now());
        }
        assert!(
            since.elapsed() < quiet,
            "the material never caught up: nothing from it for {} s; {}",
            quiet.as_secs(),
            harness.state_mut().live_why_for_snapshot()
        );
        std::thread::sleep(Duration::from_millis(20));
        harness.step();
    }
    harness.run_steps(3);
}

fn shoot<S>(harness: &mut Harness<'_, S>, name: &str) {
    // A busy GPU can outlast one wait: a second and third try, as the first
    // frame after a large upload often needs.
    let mut rendered = harness.render();
    for _ in 0..2 {
        if rendered.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_secs(2));
        harness.step();
        rendered = harness.render();
    }
    match rendered {
        Ok(image) => {
            let path = output_dir().join(format!("{name}.png"));
            image.save(&path).unwrap();
            println!("wrote {}", path.display());
        }
        // No GPU adapter (a headless box): say so rather than fail.
        Err(err) => println!("skipped {name}: could not render ({err})"),
    }
}

/// What the pictures are drawn on: this computer's graphics card where it has
/// one, as the app's window is, and a renderer in software only where there is
/// nothing else.
///
/// The harness's own choice is the other way round, software first, which
/// suits pictures compared pixel for pixel; these are looked at. In software a
/// full sheet's frame takes longer than the ten seconds the harness waits for
/// one, so every picture of it was skipped, and under a heavy build any
/// picture could be.
fn graphics() -> eframe::egui_wgpu::WgpuSetup {
    use eframe::wgpu;
    let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    // The pictures are read back by waiting on the device, which a browser's
    // cannot do.
    setup
        .instance_descriptor
        .backends
        .remove(wgpu::Backends::BROWSER_WEBGPU);
    setup.native_adapter_selector = Some(std::sync::Arc::new(|adapters, _surface| {
        adapters
            .iter()
            .min_by_key(|a| match a.get_info().device_type {
                wgpu::DeviceType::DiscreteGpu => 0,
                wgpu::DeviceType::IntegratedGpu => 1,
                wgpu::DeviceType::VirtualGpu | wgpu::DeviceType::Other => 2,
                wgpu::DeviceType::Cpu => 3,
            })
            .cloned()
            .ok_or_else(|| "no graphics adapter to draw the pictures on".to_owned())
    }));
    eframe::egui_wgpu::WgpuSetup::CreateNew(setup)
}

/// The app, generating only when a picture asks it to, so a setup pictured
/// before it is generated never races a run.
fn harness() -> Harness<'static, App> {
    harness_of(egui::vec2(1400.0, 1250.0), 1.0)
}

/// As [`harness`], the window `size` points and each point `pixels` pixels.
fn harness_of(size: egui::Vec2, pixels: f32) -> Harness<'static, App> {
    // As the app has it, so a picture taken while it generates is drawn.
    crate::leave_a_core_for_the_window();
    let mut h = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(pixels)
        .wgpu_setup(graphics())
        .build_eframe(|cc| App::new(cc));
    h.state_mut().generate_by_itself_for_snapshot(false);
    // Libraries of the harness's own: a job opened links to them, and would
    // write the person's.
    h.state_mut()
        .own_libraries_for_snapshot(&output_dir().join("libraries"));
    h
}

/// The line under the menu bar: the libraries' and Settings' buttons at its
/// right end on the start screen, there with the app's Log beside them once
/// it has a line, with a job open and the tool library opened from its
/// button, and in a narrow window with six jobs open; and the Job panel's
/// Log and a setup's Checks, each lit with its window open.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn top_line() {
    let press = |h: &mut Harness<'static, App>, text: &str| {
        h.get_by(|n| {
            n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(text)
        })
        .click();
        h.run_steps(4);
    };
    let mut h = harness_of(egui::vec2(1400.0, 800.0), 1.0);
    h.run_steps(3);
    shoot(&mut h, "top_line_start");
    // A job that is not there, said under the list, and a line in the app's
    // own log: its Log button shows beside Tools.
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, output_dir().join("no-such-job.camcraft"));
    h.state_mut()
        .log_for_snapshot("a file in the shared folder could not be read");
    settle(&mut h);
    press(&mut h, "Log");
    shoot(&mut h, "top_line_start_log");
    press(&mut h, "Log");
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    press(&mut h, "Tools");
    shoot(&mut h, "top_line_tool_library");
    press(&mut h, "Tools");
    press(&mut h, "Machines");
    shoot(&mut h, "top_line_machine_library");
    press(&mut h, "Machines");
    // The job's log from its panel, and a setup's checks from its own.
    press(&mut h, "Job");
    press(&mut h, "Log");
    shoot(&mut h, "top_line_job_log");
    press(&mut h, "Log");
    // The setup, and not its program, whose row further down is named as it is.
    h.get_all_by_label("top")
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
        .click();
    h.run_steps(4);
    press(&mut h, "Checks");
    shoot(&mut h, "top_line_setup_checks");
    press(&mut h, "Checks");

    let mut h = harness_of(egui::vec2(640.0, 600.0), 1.0);
    for _ in 0..6 {
        h.state_mut().new_job();
    }
    h.run_steps(4);
    shoot(&mut h, "top_line_narrow");
    press(&mut h, "Settings");
    shoot(&mut h, "top_line_narrow_settings");
}

/// A mesh of 3,920,000 triangles, as a part sheeted many times over makes:
/// more than one buffer of a graphics card's may hold (256 MiB, 3,728,270
/// triangles). Drawn whole, the corner its last triangles make up too.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn a_part_past_one_buffer() {
    use camcraft_geom::mesh::TriMesh;
    use camcraft_view::viewport::{Content, View, Viewport};
    use glam::DVec3;

    struct Shown(Viewport, TriMesh);
    impl eframe::App for Shown {
        fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
            let bounds = self.1.bounds();
            let content = Content {
                part: Some((1, &self.1)),
                part_bounds: bounds,
                framing: 1,
                view: View::default(),
                ..Content::empty()
            };
            self.0.show(ui, frame.wgpu_render_state(), &content);
        }
    }

    const SIDE: u32 = 1400;
    let at = |i: u32| f64::from(i) * 0.1;
    let vertices = (0..=SIDE)
        .flat_map(|y| (0..=SIDE).map(move |x| (x, y)))
        .map(|(x, y)| {
            DVec3::new(
                at(x),
                at(y),
                (at(x) / 8.0).sin() * (at(y) / 8.0).cos() * 4.0,
            )
        })
        .collect();
    let triangles = (0..SIDE)
        .flat_map(|y| (0..SIDE).map(move |x| y * (SIDE + 1) + x))
        .flat_map(|a| {
            let (b, c, d) = (a + 1, a + SIDE + 2, a + SIDE + 1);
            [[a, b, c], [a, c, d]]
        })
        .collect();
    let mesh = TriMesh::new(vertices, triangles).unwrap();
    assert!(mesh.len() > 3_728_270);
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 700.0))
        .wgpu_setup(graphics())
        .build_eframe(|cc| {
            camcraft_ui::theme::apply(&cc.egui_ctx);
            Shown(Viewport::default(), mesh)
        });
    h.run_steps(2);
    shoot(&mut h, "a_part_past_one_buffer");
}

/// The job's Models row in the tree: the topmost of the rows so called, a
/// layout's Models group being under its layout.
fn job_models_row<'h, S>(h: &'h Harness<'_, S>) -> egui_kittest::Node<'h> {
    h.get_all_by_label("Models")
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("the tree has a Models row")
}

/// The tree's +'s: a new job with Models chosen, the view saying where a
/// model is added; the router jig's whole tree, and the Models row's +
/// opened; then a setup with a long name, the left column made narrow, the
/// rows giving way to the +'s.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn tree_plus() {
    let mut h = harness_of(egui::vec2(1400.0, 800.0), 1.0);
    h.run_steps(2);
    h.state_mut().new_job();
    h.run_steps(4);
    job_models_row(&h).click();
    h.run_steps(4);
    shoot(&mut h, "tree_plus_empty_job");

    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    shoot(&mut h, "tree_plus_full");
    h.get_by_label("add models or a shape").click();
    h.run_steps(3);
    shoot(&mut h, "tree_plus_models_menu");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.add_setup();
        let last = doc.job.setups.len() - 1;
        doc.job.setups[last].name = "underside, second clamping".into();
    }
    h.run_steps(3);
    // The left column made 200 points wide, as dragging its edge leaves it.
    let side = egui::Id::new("side");
    let mut state = egui::containers::panel::PanelState::load(&ctx, side)
        .expect("the left column keeps its size");
    state.outer_rect.max.x = state.outer_rect.min.x + 200.0;
    ctx.data_mut(|d| d.insert_persisted(side, state));
    h.run_steps(4);
    shoot(&mut h, "tree_plus_narrow");
}

/// The tree's rows and what they do: with the jig's setup and a copy of it,
/// `top` shown, a right-click on the copy's first operation, which selects
/// it, the view on the copy and the panel the operation's, its menu open;
/// then the model shown, and no setup's row strong; then `top` simulated,
/// the playhead's mark on its operations' rows in turn.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn tree_rows() {
    use crate::document::Selection;

    let mut h = harness_of(egui::vec2(1400.0, 800.0), 1.0);
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.duplicate_setup("top");
        doc.select(Selection::Setup("top".into()));
    }
    h.run_steps(4);
    h.get_all_by_label("1. rough")
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
        .click_secondary();
    h.run_steps(4);
    shoot(&mut h, "tree_right_click");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    // The model shown: no setup's row strong, though `top copy` is in hand.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Model("sled_base".into()));
    }
    h.run_steps(4);
    shoot(&mut h, "tree_model_shown");

    // `top` generated and simulated: the playhead's mark on the row of the
    // operation it is in, part-way through roughing, then finishing, the
    // selection staying on the setup.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Setup("top".into()));
    }
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().playback_for_snapshot(false);
    for (op, at, name) in [
        (0, 0.4, "tree_playhead_rough"),
        (1, 0.5, "tree_playhead_finish"),
    ] {
        h.state_mut().set_view_for_snapshot(op, at, u32::MAX);
        h.run_steps(4);
        assert_eq!(
            h.state_mut().doc_for_snapshot().unwrap().selection,
            Selection::Setup("top".into())
        );
        shoot(&mut h, name);
    }
}

/// Drag and drop in the tree ([decision 0094]): the jig's job with a second
/// layout and a copy of its setup, each layout's Stocks and Models groups,
/// on the default palette and a light one; then, the pointer held, the jig's
/// stock carried over the second layout's Stocks group, lit, and the same
/// with Ctrl held, the carried label marked as a copy; an operation
/// carried between two rows of the copy, the line where it would go; and the
/// jig's model carried onto the layout it is laid in already, refused, the
/// pointer saying why.
///
/// [decision 0094]: ../../../docs/decisions/0094-tree-groups-and-drag-and-drop.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn tree_drag() {
    use crate::document::Selection;

    let mut h = harness_of(egui::vec2(1400.0, 800.0), 1.0);
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.add_layout();
        doc.duplicate_setup("top");
        doc.select(Selection::Setup("top".into()));
    }
    settle(&mut h);
    shoot(&mut h, "tree_drag_groups");
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "catppuccin-latte")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    camcraft_ui::theme::set_palette(&ctx, light);
    h.run_steps(3);
    shoot(&mut h, "tree_drag_groups_light");
    camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
    h.run_steps(3);
    let job = h.state_mut().doc_for_snapshot().unwrap().job.clone();

    // The rows of a label, top to bottom.
    let rows = |h: &Harness<'_, App>, label: &str| -> Vec<egui::Rect> {
        let mut r: Vec<egui::Rect> = h.get_all_by_label(label).map(|n| n.rect()).collect();
        r.sort_by(|a, b| a.top().total_cmp(&b.top()));
        r
    };
    // Held from `from` to `to`, a shot taken there, then put down with Esc.
    let carry = |h: &mut Harness<'_, App>, from: egui::Pos2, to: egui::Pos2, name: &str| {
        h.hover_at(from);
        h.run_steps(1);
        h.drag_at(from);
        h.run_steps(1);
        for step in 1..=8_u8 {
            h.hover_at(from.lerp(to, f32::from(step) / 8.0));
            h.run_steps(1);
        }
        h.run_steps(2);
        shoot(h, name);
        h.key_press(egui::Key::Escape);
        h.run_steps(1);
        h.drop_at(to);
        h.run_steps(2);
    };

    // The jig's stock, under its layout's row of the same name, over the
    // new layout's Stocks group.
    let stock = rows(&h, "block")[1].center();
    let stocks = rows(&h, "Stocks")[1].center();
    carry(&mut h, stock, stocks, "tree_drag_stock_over_stocks");
    // The same with Ctrl held: a copy, marked so.
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::CTRL));
    carry(&mut h, stock, stocks, "tree_drag_stock_copy");
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run_steps(1);

    // `top`'s finish over the top half of its copy's rough: before it.
    let finish = rows(&h, "2. finish")[0].center();
    let rough = rows(&h, "1. rough")[1];
    let before = egui::pos2(rough.center().x, rough.top() + 2.0);
    carry(&mut h, finish, before, "tree_drag_operation_line");

    // The job's model onto the layout it is laid in already.
    let model = rows(&h, "sled_base")[0].center();
    let layout = rows(&h, "block")[0].center();
    carry(&mut h, model, layout, "tree_drag_refused");
    assert_eq!(
        h.state_mut().doc_for_snapshot().unwrap().job,
        job,
        "Esc put each down where it was"
    );
}

/// The start screen with jobs opened lately, three of one name in three
/// folders (two on a share, one under the home folder) and a folder long
/// enough to be shortened, and one of the three failing to open because this
/// computer is not signed in to its share: on the dark palette and a light
/// one, in a window of the app's least size and in a narrow one. The paths
/// are made up and never read.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn start_screen_recent_and_a_failure() {
    let home = directories::BaseDirs::new()
        .map(|b| b.home_dir().to_path_buf())
        .unwrap();
    let (share, drive) = if cfg!(windows) {
        (PathBuf::from(r"\\nas\workshop"), PathBuf::from(r"E:\"))
    } else {
        (PathBuf::from("/mnt/nas/workshop"), PathBuf::from("/srv"))
    };
    let tray = "walnut-tray.camcraft";
    let recent = vec![
        share.join("customers").join("spring orders").join(tray),
        share.join("templates").join(tray),
        home.join("Documents").join("camcraft").join(tray),
        drive
            .join("projects")
            .join("2026 cabinet commission for the long hallway")
            .join("drawer fronts and carcass parts")
            .join("cabinet-doors.camcraft"),
        drive.join("jigs").join("rail-jig.camcraft"),
    ];
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    let signed_out = if cfg!(windows) { 1326 } else { 126 };
    for (size, name) in [
        (egui::vec2(820.0, 520.0), "start_screen_recent"),
        (egui::vec2(480.0, 900.0), "start_screen_recent_narrow"),
    ] {
        let mut h = harness_of(size, 1.0);
        h.state_mut().recent_for_snapshot(recent.clone());
        h.run_steps(3);
        shoot(&mut h, name);
        h.state_mut()
            .open_failed_for_snapshot(&recent[1], signed_out);
        h.run_steps(3);
        shoot(&mut h, &format!("{name}_failed"));
        let ctx = h.ctx.clone();
        camcraft_ui::theme::set_palette(&ctx, light);
        h.run_steps(3);
        shoot(&mut h, &format!("{name}_failed_light"));
    }
}

/// The start screen with the shared folder not there, looked for again and
/// still not, and a failure with a long path under it: on the dark palette and
/// a light one, and in a narrow window.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn start_screen_shared_folder_missing() {
    let folder = PathBuf::from(if cfg!(windows) {
        r"S:\cnc\share\models"
    } else {
        "/Volumes/cnc/share/models"
    });
    let recent = ["bowl.camcraft", "tray.camcraft"].map(|n| folder.join(n));
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    for (size, name) in [
        (egui::vec2(1200.0, 760.0), "start_screen_folder"),
        (egui::vec2(480.0, 900.0), "start_screen_folder_narrow"),
    ] {
        let mut h = harness_of(size, 1.0);
        h.state_mut().recent_for_snapshot(recent.to_vec());
        h.state_mut().folder_for_snapshot(&folder, false);
        h.run_steps(3);
        shoot(&mut h, name);
        h.get_by_label("Try again").click();
        h.state_mut().log_for_snapshot(
            "The shared folder is back, and camcraft is using it again. Your changes to tools \
             while it was away were saved on this computer only, in \
             /Users/someone/Library/Application Support/camcraft/tools.toml.",
        );
        h.run_steps(4);
        shoot(&mut h, &format!("{name}_still"));
        let ctx = h.ctx.clone();
        camcraft_ui::theme::set_palette(&ctx, light);
        h.run_steps(3);
        shoot(&mut h, &format!("{name}_still_light"));
    }
}

/// The router jig from STEP with the example job, run: the view a person gets
/// after pressing Run.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn main_window_after_a_run() {
    let mut h = harness();
    h.run_steps(2);
    shoot(&mut h, "start_screen");

    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    shoot(&mut h, "job_opened");

    h.state_mut().start_run(&ctx);
    settle(&mut h);

    let outcome = h.state().outcome().expect("the run produced a result");
    let passes: Vec<u64> = outcome.result.operations.iter().map(|o| o.passes).collect();
    println!("passes {passes:?}, verified {}", outcome.result.is_clean());
    h.run_steps(2);
    shoot(&mut h, "after_run");

    // M switches Simulate: the material as far as the playhead, a first run
    // at its start; finishing selected, the playhead goes to its end, the
    // whole cut. M again, the setup as designed.
    h.key_press(egui::Key::M);
    catch_up(&mut h, 60);
    assert!(h.state_mut().doc_for_snapshot().unwrap().simulating());
    shoot(&mut h, "simulate_at_start");
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let selected = doc.selection.clone();
    doc.select(crate::document::Selection::Operation("top".into(), 1));
    catch_up(&mut h, 60);
    shoot(&mut h, "simulate_finish_selected");
    h.state_mut().doc_for_snapshot().unwrap().select(selected);
    h.key_press(egui::Key::M);
    h.run_steps(2);
    assert!(!h.state_mut().doc_for_snapshot().unwrap().simulating());

    // Played back with the toolpaths: part-way through roughing, with the cutter
    // where the playhead stands.
    h.state_mut().playback_for_snapshot(true);
    h.state_mut().set_view_for_snapshot(0, 0.4, u32::MAX);
    h.run_steps(2);
    shoot(&mut h, "scrub_mid_rough");

    // Part-way through finishing: the ball riding the top of the part.
    h.state_mut().set_view_for_snapshot(1, 0.5, u32::MAX);
    h.run_steps(2);
    shoot(&mut h, "scrub_mid_finish");

    // Rapids alone, all the way through: every traverse in the program.
    h.state_mut().set_view_for_snapshot(1, 1.0, 1 << 1);
    h.run_steps(2);
    shoot(&mut h, "rapids_only");

    // The finished material, with its legend; then after roughing, what
    // finishing starts from.
    h.state_mut().playback_for_snapshot(false);
    for (op, name) in [(passes.len() - 1, "stock_final"), (0, "stock_after_rough")] {
        h.state_mut().set_view_for_snapshot(op, 1.0, u32::MAX);
        catch_up(&mut h, 60);
        shoot(&mut h, name);
    }

    // Playing: the material cut as far as the playhead, part-way through
    // roughing and then finishing, in the material's colour, with the transport.
    for (op, fraction, name) in [
        (0, 0.3, "playback_mid_rough"),
        (1, 0.5, "playback_mid_finish"),
    ] {
        h.state_mut().playback_for_snapshot(false);
        h.state_mut().set_view_for_snapshot(op, fraction, u32::MAX);
        catch_up(&mut h, 60);
        shoot(&mut h, name);
    }

    // From below, part-way through roughing: nothing of the material shades
    // its underside, however its top is cut.
    h.state_mut().set_view_for_snapshot(0, 0.3, u32::MAX);
    h.state_mut().orbit_for_snapshot(0.0, -180.0);
    catch_up(&mut h, 60);
    shoot(&mut h, "playback_mid_rough_below");
    h.state_mut().orbit_for_snapshot(0.0, 180.0);

    // Space plays: the playhead moves on in machining time, and Space again stops
    // it where it is.
    let (before, _) = h.state_mut().playhead_for_snapshot().unwrap();
    h.key_press(egui::Key::Space);
    h.run_steps(20);
    let (playing, is_playing) = h.state_mut().playhead_for_snapshot().unwrap();
    assert!(is_playing, "Space should start playback");
    assert!(playing.shown > before.shown, "{before:?} -> {playing:?}");
    h.key_press(egui::Key::Space);
    h.run_steps(2);
    let (stopped, is_playing) = h.state_mut().playhead_for_snapshot().unwrap();
    assert!(!is_playing, "Space again should pause");
    h.run_steps(5);
    assert_eq!(h.state_mut().playhead_for_snapshot().unwrap().0, stopped);
    println!("played from {before:?} to {stopped:?}");

    // Clicking the deepest steep descent: playhead, stock and camera all go there.
    let deepest = h.state_mut().jump_to_deepest_for_snapshot(&ctx);
    println!("deepest steep descent {deepest:?}");
    h.run_steps(3);
    shoot(&mut h, "steep_deepest");

    // Faces picked for finishing: lit in the view, listed in the panel, the
    // boundary they make drawn at the stock's top.
    let faces = h.state_mut().pick_faces_for_snapshot(1);
    println!("{faces} faces on the model");
    h.run_steps(4);
    shoot(&mut h, "faces_picked");
    h.state_mut().escape_for_snapshot();

    // The work zero, picked on a hole: the pointer over its rim offers the
    // centre, and a click puts the work zero there. Arming selects the
    // setup, whose panel is wider than the operation's, so the view narrows:
    // armed again once it has, for where the rim is on the screen now.
    let _ = h.state_mut().arm_work_zero_for_snapshot();
    h.run_steps(3);
    let (rim, centre) = h
        .state_mut()
        .arm_work_zero_for_snapshot()
        .expect("the model has a round rim in view");
    h.run_steps(2);
    h.hover_at(rim);
    h.run_steps(3);
    shoot(&mut h, "work_zero_hover");
    h.drag_at(rim);
    h.step();
    h.drop_at(rim);
    h.run_steps(4);
    shoot(&mut h, "work_zero_picked");
    let origin = h.state_mut().doc_for_snapshot().unwrap().job.setups[0]
        .origin
        .clone();
    let camcraft_job::Origin::Point { point, .. } = &origin else {
        panic!("the click did not set the work zero: {origin:?}");
    };
    assert_eq!(point.snap, camcraft_job::Snap::CircleCenter);
    println!("work zero on {point:?}, rim center was {centre}");
    // Back as it was, for the shots after.
    h.state_mut().doc_for_snapshot().unwrap().undo();
    h.run_steps(2);

    // The same, in inches, with the settings window that chose them open.
    h.state_mut()
        .settings_for_snapshot(camcraft_ui::measure::Measure::Imperial);
    h.run_steps(3);
    shoot(&mut h, "steep_deepest_imperial");

    // A check fails: the HALT banner, and posting asks before writing anyway.
    h.state_mut()
        .settings_for_snapshot(camcraft_ui::measure::Measure::Metric);
    let out = output_dir().join("posted");
    let _ = std::fs::remove_dir_all(&out);
    h.state_mut().fail_a_check_and_post_for_snapshot(&out);
    h.run_steps(3);
    shoot(&mut h, "checks_failed_post_prompt");
}

/// The example, run and showing its cut stock with an operation open, in
/// some of the themes Omarchy ships, dark and light, as bundled. The palette
/// is the whole window's: run alone.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn omarchy_themes() {
    const THEMES: [&str; 5] = [
        "tokyo-night",
        "catppuccin-latte",
        "gruvbox",
        "rose-pine",
        "white",
    ];
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.key_press(egui::Key::M);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(crate::document::Selection::Operation("top".into(), 0));
    }
    catch_up(&mut h, 60);
    // The first frame drawn after the stock is filled can outlast the GPU's
    // wait: drawn once first, unseen.
    let _ = h.render();
    for name in THEMES {
        let (_, colors) = camcraft_ui::themes::BUNDLED
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap();
        let palette = camcraft_ui::desktop::palette_of(colors, false).unwrap();
        camcraft_ui::theme::set_palette(&ctx, palette);
        h.run_steps(3);
        shoot(&mut h, &format!("omarchy_{}", name.replace('-', "_")));
    }
    camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
    // The Theme setting open, listing them all.
    h.state_mut()
        .settings_for_snapshot(camcraft_ui::measure::Measure::Metric);
    h.run_steps(2);
    h.get_by_value("System").click();
    h.run_steps(3);
    shoot(&mut h, "theme_list");
}

/// A job with a top and a bottom setup sharing one block, open beside the example,
/// with the tree, an operation's properties, the tool picker and the prompt before
/// unsaved work is lost.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn two_setups_in_tabs() {
    use crate::document::Selection;
    use camcraft_job::orientation::Orientation;
    use camcraft_job::{Along, BoxOf, Origin};

    // The example, with a second setup turned over and zeroed on the stock's top.
    let dir = output_dir().join("two-sided");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/sled_base.step").display().to_string();
    let mut bottom = job.setups[0].clone();
    bottom.name = "bottom".into();
    bottom.places[0].orientation = Orientation::default().flipped();
    bottom.origin = Origin::BoxPoint {
        of: BoxOf::Stock,
        x: Along::Center,
        y: Along::Center,
        z: Along::Max,
        offset: [0.0; 3],
    };
    bottom.operations.truncate(1);
    job.machines[0].programs.push(camcraft_job::Program {
        wcs: 55,
        ..camcraft_job::Program::new("bottom")
    });
    job.setups.push(bottom);
    let path = dir.join("two-sided.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    h.state_mut().library_for_snapshot(dir.join("library.toml"));
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);

    // The bottom setup: the part turned over, its zero on the stock's top.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(crate::document::Selection::Setup("bottom".into()));
    }
    h.run_steps(3);
    shoot(&mut h, "two_sided_bottom");

    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.run_steps(2);
    shoot(&mut h, "two_sided_bottom_generated");

    // An operation's properties.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 1));
        doc.active = Some("top".into());
    }
    h.run_steps(3);
    shoot(&mut h, "operation_properties");

    // Choosing its tool, from a folder of the library.
    h.state_mut().pick_tool_for_snapshot(Some(("top", 1)));
    // Many frames: a window that grows a little each frame only shows after a while.
    h.run_steps(60);
    shoot(&mut h, "tool_picker");
    h.state_mut().pick_tool_for_snapshot(None);

    // An edit makes the job unsaved, and its result out of date; closing asks.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.job.setups[1].operations[0].passes.stepover = 2.0;
        doc.select(Selection::Setup("bottom".into()));
        doc.active = Some("bottom".into());
    }
    h.run_steps(3);
    shoot(&mut h, "stale_after_edit");
    h.state_mut().close_for_snapshot();
    h.run_steps(3);
    shoot(&mut h, "close_unsaved_prompt");
}

/// The job's machines and their programs ([decision 0136]): the tree's Job row
/// and its groups, a program in each of the three states its dot shows (posted
/// and current, out of date, not posted yet); the Job panel, reached by
/// clicking the tree's empty space; the Job row chosen, with its menu; a
/// machine's panel cutting one setup, and two; a program's, some of its
/// operations ticked one by one; and a setup's panel with the line that names
/// the machines it is cut on.
///
/// [decision 0136]: ../../../docs/decisions/0136-machines-and-their-programs.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn nc_programs() {
    use crate::document::Selection;
    use camcraft_job::{Files, JobMachine, Program};

    let dir = output_dir().join("nc-programs");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/hinge_jig.step").display().to_string();
    // Masso, posted as the job is now; Avid, posted before something changed;
    // GRBL, not posted yet.
    job.machines[0].files = Files::PerSetup;
    job.machines.push(JobMachine {
        programs: vec![Program {
            folder: Some("avid".into()),
            posted: Some("posted before the finish changed".into()),
            ..Program::new("top")
        }],
        ..JobMachine::new("avid", camcraft_job::Machine::posting("centroid-avid"))
    });
    job.machines.push(JobMachine {
        programs: vec![Program {
            folder: Some("grbl".into()),
            ..Program::new("top")
        }],
        ..JobMachine::new("grbl", camcraft_job::Machine::posting("grbl"))
    });
    let path = dir.join("nc-programs.camcraft");
    let fingerprint = {
        let of = job.programs().next().unwrap();
        camcraft_session::posting::fingerprint::fingerprint(&job, of, &dir).unwrap()
    };
    job.machines[0].programs[0].posted = Some(fingerprint);
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Machine("router".into()));
    }
    h.run_steps(4);
    shoot(&mut h, "nc_programs_tree_and_panel");

    // The tree's empty space, clicked: the job's own panel. The tree is
    // scrolled to its end first, where that space is.
    let tree = job_models_row(&h).rect().center();
    h.hover_at(tree);
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -2000.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(3);
    // Past the last NC program's row and the setup it writes: the space left.
    let grbl = h
        .get_all_by_label("grbl")
        .map(|n| n.rect())
        .find(|r| r.right() < 320.0)
        .unwrap();
    let below = egui::pos2(tree.x, grbl.bottom() + 48.0);
    // The three programs in sight: posted and current, out of date, not posted
    // yet.
    shoot(&mut h, "nc_programs_three_states");
    h.hover_at(below);
    h.run();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: below,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run();
    }
    h.run_steps(2);
    assert_eq!(
        h.state_mut().doc_for_snapshot().unwrap().selection,
        Selection::Job,
        "the tree's empty space selects the job"
    );
    shoot(&mut h, "nc_programs_job_panel");

    // The Job row, at the top of the tree, chosen: its unit beside it, and
    // its menu.
    h.hover_at(tree);
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 2000.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(3);
    h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Job"))
        .click_secondary();
    h.run_steps(3);
    shoot(&mut h, "nc_programs_job_row");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    // The Setups row's menu: a new setup, and every setup generated again.
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Setups")
    })
    .click_secondary();
    h.run_steps(3);
    shoot(&mut h, "nc_programs_setups_menu");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    // Two setups written by Masso, the second some of its operations ticked
    // one by one, at G55 under a name of its own.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.duplicate_setup("top");
        let o = doc.machine_mut("router").unwrap();
        if let Some(second) = o.programs.get_mut(1) {
            second.operations = Some(vec!["finish".into()]);
            second.wcs = 55;
            second.file = Some("top_copy".into());
        }
        doc.select(Selection::Machine("router".into()));
    }
    h.run_steps(4);
    shoot(&mut h, "nc_programs_two_setups");

    // A setup's panel, with the line naming the NC programs that write it.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Setup("top".into()));
    }
    h.run_steps(4);
    shoot(&mut h, "nc_programs_setup_line");
}

/// A job that knows the files it wrote ([decision 0112]): an NC program whose
/// file in its folder is not the one the job wrote, and one whose file is
/// gone, each with its dot and its panel saying so; then Post pressed on the
/// first, which asks before it replaces the file, naming it.
///
/// [decision 0112]: ../../../docs/decisions/0112-a-job-knows-the-files-it-wrote.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn posted_files() {
    use crate::document::Selection;
    use camcraft_job::{Files, JobMachine, PostedFile, Program};
    use camcraft_session::posting::fingerprint::{content_of, fingerprint};

    let dir = output_dir().join("posted-files");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/hinge_jig.step").display().to_string();
    job.machines[0].files = Files::PerSetup;
    job.machines.push(JobMachine {
        files: Files::PerSetup,
        programs: vec![Program {
            folder: Some("avid".into()),
            ..Program::new("top")
        }],
        ..JobMachine::new("avid", camcraft_job::Machine::posting("centroid-avid"))
    });
    // Each posted as the job is now. Masso's file holds something else than
    // the job wrote, as after another job in the folder posted; Avid's is not
    // there.
    for (i, name) in [(0, "top.nc"), (1, "top.tap")] {
        let posted = {
            let of = job.programs().nth(i).unwrap();
            fingerprint(&job, of, &dir).unwrap()
        };
        let entry = &mut job.machines[i].programs[0];
        entry.posted = Some(posted);
        entry.posted_files = Some(vec![PostedFile {
            name: name.into(),
            content: content_of(b"what this job wrote"),
        }]);
    }
    std::fs::write(dir.join("top.nc"), "(top)\n(another job's program)\n").unwrap();
    let path = dir.join("posted-files.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Program("router".into(), "top".into()));
    }
    settle(&mut h);
    {
        use crate::document::ProgramState;
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        let of = |o: &str| doc.programs().into_iter().find(|p| p.0 == o).unwrap();
        assert!(
            matches!(
                doc.program_state(&of("router")),
                ProgramState::ChangedOnDisk(_)
            ),
            "{:?}",
            doc.program_state(&of("router"))
        );
        assert!(
            matches!(doc.program_state(&of("avid")), ProgramState::NotOnDisk(_)),
            "{:?}",
            doc.program_state(&of("avid"))
        );
    }
    shoot(&mut h, "posted_files_changed_on_disk");
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Program("avid".into(), "top".into()));
    }
    h.run_steps(4);
    shoot(&mut h, "posted_files_not_on_disk");

    // Generated, and Post pressed on Masso: the file there is not this
    // job's, so it asks.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Program("router".into(), "top".into()));
    }
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Post"))
        .click();
    settle(&mut h);
    shoot(&mut h, "posted_files_replace_prompt");
    assert_eq!(
        std::fs::read_to_string(dir.join("top.nc")).unwrap(),
        "(top)\n(another job's program)\n",
        "nothing is replaced before the question is answered"
    );
}

/// An NC program for a small gantry mill whose control changes no tool, one
/// file for each tool, as the app gives it for that machine, so not marked
/// changed: the rough, the finish with another tool, and a second
/// rough with the first tool again, written as three files in the order they
/// are cut, listed under Writes. Then one file for the setup chosen instead,
/// which its post cannot write, and the panel says why before Post is
/// pressed.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn machine_panel_per_tool() {
    use crate::document::Selection;
    use camcraft_job::Files;

    let dir = output_dir().join("output-per-tool");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/hinge_jig.step").display().to_string();
    job.machines[0].name = "gantry mill".into();
    job.machines[0].spec = camcraft_job::Machine::posting("cutcontrol");
    job.machines[0].files = Files::PerTool;
    let mut again = job.setups[0].operations[0].clone();
    again.name = "rough again".into();
    job.setups[0].operations.push(again);
    let path = dir.join("output-per-tool.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        assert_eq!(
            doc.label_of(doc.job.programs().next().unwrap()).1,
            ["top-01-T1.nc", "top-02-T2.nc", "top-03-T1.nc"]
        );
        doc.select(Selection::Machine("gantry mill".into()));
    }
    h.run_steps(4);
    shoot(&mut h, "machine_panel_per_tool");

    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.machine_mut("gantry mill").unwrap().files = Files::PerSetup;
        let blocker = doc.program_blocker(&doc.programs()[0]).unwrap_or_default();
        assert!(
            blocker.contains("cannot change tools inside a program"),
            "{blocker}"
        );
    }
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Program("gantry mill".into(), "top".into()));
    }
    h.run_steps(4);
    shoot(&mut h, "machine_panel_per_setup_no_tool_change");
}

/// The example with six tools, cut on a machine whose tool table has them
/// every way it can: as the program uses them, under another number, another
/// cutter under a number, and not at all; two numbers typed for the job, one
/// onto another's; written under `name`.
fn job_of_many_tools(name: &str) -> PathBuf {
    use camcraft_job::{TableTool, ToolSpec};
    let dir = output_dir().join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/hinge_jig.step").display().to_string();
    let finish = job.setups[0].operations[1].clone();
    let ball = job.tools["finish-6-ball"].clone();
    for (tool, diameter) in [
        ("3 mm ball", 3.0),
        ("a long-reach ball end mill for the deep corners", 4.0),
        ("8 mm ball", 8.0),
    ] {
        let mut op = finish.clone();
        op.name = format!("{tool} pass");
        op.tool = Some(tool.into());
        op.preset = None;
        job.setups[0].operations.push(op);
        let spec = ToolSpec {
            diameter,
            id: None,
            ..ball.clone()
        };
        job.tools.insert(tool.into(), spec);
    }
    let of = |job: &camcraft_job::Job, t: &str| TableTool::of(t, &job.tools[t]);
    let table = std::collections::BTreeMap::from([
        (1, of(&job, "rough-6-flat")),
        (4, of(&job, "3 mm ball")),
        (
            7,
            TableTool::of(
                "1/4 downcut",
                &ToolSpec {
                    diameter: 6.35,
                    ..ToolSpec::default()
                },
            ),
        ),
    ]);
    let machine = job.machines[0].name.clone();
    let m = job.spec_mut(&machine).unwrap();
    m.tool_table = table;
    m.tool_numbers.insert("3 mm ball".into(), 5);
    m.tool_numbers.insert("finish-6-ball".into(), 7);
    let path = dir.join("tools.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();
    path
}

/// An NC program's panel with its Tools list: a tool loaded as the program
/// uses it, one loaded under another number and one whose number is another
/// cutter's, both typed for the job, and two not in the table; two tools
/// typed one number; then a machine with no tool table; in a window of the
/// ordinary size and in a small one.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn machine_panel_tools() {
    use crate::document::Selection;
    let path = job_of_many_tools("output-tools");
    for (suffix, size) in [
        ("", egui::vec2(1400.0, 1250.0)),
        ("_narrow", egui::vec2(900.0, 700.0)),
    ] {
        let mut h = harness_of(size, 1.0);
        h.run_steps(2);
        let ctx = h.ctx.clone();
        h.state_mut().open_job(&ctx, path.clone());
        settle(&mut h);
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.select(Selection::Machine("router".into()));
        h.run_steps(4);
        let scroll = |h: &mut Harness<'static, App>, by: f32| {
            h.hover_at(egui::pos2(size.x - 150.0, size.y / 2.0));
            h.input_mut().events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -by),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(20);
        };
        scroll(&mut h, 300.0);
        shoot(&mut h, &format!("machine_panel_tools{suffix}"));
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.type_tool_number("router", "3 mm ball", Some(7));
        h.run_steps(4);
        shoot(&mut h, &format!("machine_panel_tools_clash{suffix}"));
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.undo();
        let machine = doc.job.machines[0].name.clone();
        let m = doc.job.spec_mut(&machine).unwrap();
        m.tool_table.clear();
        m.tool_numbers.clear();
        h.run_steps(4);
        shoot(&mut h, &format!("machine_panel_tools_no_table{suffix}"));
    }
}

/// The Checks window with the warning that tools are not as the machine has
/// them loaded (CC264): one's number is another cutter's, and one is not in
/// the table; at a normal and a narrow window.
#[test]
#[ignore = "runs a job and writes a UI snapshot; run it by name"]
fn checks_tools_not_as_loaded() {
    use crate::document::Selection;
    use camcraft_job::{TableTool, ToolSpec};
    let dir = output_dir().join("cc264");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/hinge_jig.step").display().to_string();
    let machine = job.machines[0].name.clone();
    let m = job.spec_mut(&machine).unwrap();
    let held = ToolSpec {
        diameter: 6.35,
        ..ToolSpec::default()
    };
    m.tool_table.insert(1, TableTool::of("1/4 downcut", &held));
    m.tool_numbers.insert("rough-6-flat".into(), 1);
    let path = dir.join("cc264.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();
    for (suffix, size) in [
        ("", egui::vec2(1400.0, 1000.0)),
        ("_narrow", egui::vec2(900.0, 700.0)),
    ] {
        let mut h = harness_of(size, 1.0);
        h.run_steps(2);
        let ctx = h.ctx.clone();
        h.state_mut().open_job(&ctx, path.clone());
        settle(&mut h);
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.select(Selection::Setup("top".into()));
        doc.active = Some("top".into());
        h.run_steps(2);
        h.state_mut().start_run(&ctx);
        settle(&mut h);
        let ran = h.state().outcome().expect("the run produced a result");
        let mut found = ran.checks.groups.iter().flat_map(|g| &g.findings);
        assert!(found.any(|f| f.code == "CC264"));
        h.state_mut().checks_for_snapshot(true);
        h.run_steps(4);
        shoot(&mut h, &format!("checks_cc264{suffix}"));
    }
}

/// Replacing a tool: the picker, then the dialog with a tool of the same
/// size, another size with a preset and settings set by hand, and one an
/// operation cannot use; the offer of the tool the machine now has instead;
/// and the buttons on an operation's Tool tab. Each at a normal and a narrow
/// window.
#[test]
#[ignore = "writes a UI snapshot; run it by name"]
fn replace_tool() {
    use crate::document::{NewTool, Selection};
    use camcraft_job::{Material, MaterialKind, Preset, TableTool, ToolKind, ToolSpec};
    let path = job_of_many_tools("replace-tool");
    for (suffix, size) in [
        ("", egui::vec2(1400.0, 1250.0)),
        ("_narrow", egui::vec2(900.0, 700.0)),
    ] {
        let mut h = harness_of(size, 1.0);
        h.run_steps(2);
        let ctx = h.ctx.clone();
        h.state_mut().open_job(&ctx, path.clone());
        settle(&mut h);
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        // The rough's tool in the finish too, and in a facing.
        let mut face = doc.job.setups[0].operations[1].clone();
        face.name = "face the top".into();
        face.strategy = camcraft_job::StrategySpec::named("face").unwrap();
        doc.job.setups[0].operations.insert(0, face);
        for op in doc.job.setups[0].operations.iter_mut().take(3) {
            op.tool = Some("rough-6-flat".into());
        }
        doc.job.layouts[0].stocks[0].material = Some(Material::of(MaterialKind::Hardwood));
        doc.checkpoint();
        doc.select(Selection::Operation("top".into(), 1));
        h.run_steps(4);
        shoot(&mut h, &format!("replace_tool_tab{suffix}"));

        let old = "rough-6-flat";
        let rough = h.state_mut().doc_for_snapshot().unwrap().job.tools[old].clone();
        let same = ToolSpec {
            id: Some("same".into()),
            presets: Vec::new(),
            ..rough.clone()
        };
        let hardwood = Preset {
            name: "hardwood, slow".into(),
            material: Some(MaterialKind::Hardwood),
            rpm: Some(16_000),
            feed: Some(2400.0),
            ..Preset::default()
        };
        let bigger = ToolSpec {
            id: Some("bigger".into()),
            diameter: 6.35,
            flutes: Some(3),
            flute_length: Some(25.0),
            stickout: Some(38.0),
            presets: vec![hardwood],
            ..rough.clone()
        };
        let ball = ToolSpec {
            id: Some("ball".into()),
            kind: ToolKind::Ball,
            ..bigger.clone()
        };
        for (shot, name, spec) in [
            ("same_size", "6 mm upcut", same),
            ("another_size", "1/4 upcut", bigger),
            ("cannot", "1/4 ball", ball),
        ] {
            let new = NewTool::OfLibrary(name.into(), Box::new(spec));
            h.state_mut().replace_for_snapshot(old, new);
            h.run_steps(4);
            shoot(&mut h, &format!("replace_tool_{shot}{suffix}"));
            h.state_mut().close_replace_for_snapshot();
            h.run_steps(2);
        }
        h.state_mut()
            .pick_replacement_for_snapshot(old, Some("router"));
        h.run_steps(4);
        shoot(&mut h, &format!("replace_tool_picker{suffix}"));
        h.key_press(egui::Key::Escape);
        h.run_steps(4);

        // The new tool loaded under the number typed for the old one, which
        // one operation still uses, so the old one moves; and then one loaded
        // under the number typed for another tool of the job.
        for (shot, number) in [("old_moves", 1), ("clash", 5)] {
            let ball = ToolSpec {
                id: Some("loaded-ball".into()),
                kind: ToolKind::Ball,
                diameter: 6.35,
                ..rough.clone()
            };
            let doc = h.state_mut().doc_for_snapshot().unwrap();
            let was = doc.job.clone();
            let machine = doc.job.machines[0].name.clone();
            let m = doc.job.spec_mut(&machine).unwrap();
            m.tool_table
                .insert(number, TableTool::of("1/4 ball", &ball));
            m.tool_numbers.insert(old.into(), 1);
            let new = NewTool::OfLibrary("1/4 ball".into(), Box::new(ball));
            h.state_mut().replace_for_snapshot(old, new);
            h.run_steps(4);
            h.hover_at(egui::pos2(size.x / 2.0, size.y / 2.0));
            h.input_mut().events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -2000.0),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(20);
            shoot(&mut h, &format!("replace_tool_{shot}{suffix}"));
            h.state_mut().close_replace_for_snapshot();
            h.state_mut().doc_for_snapshot().unwrap().job = was;
            h.run_steps(2);
        }

        // The machine now has another tool of the library under the number.
        let tool = ToolSpec {
            id: Some("quarter-downcut".into()),
            diameter: 6.35,
            ..ToolSpec::default()
        };
        h.state_mut()
            .library_tool_for_snapshot("1/4 downcut", tool.clone());
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        let machine = doc.job.machines[0].name.clone();
        let m = doc.job.spec_mut(&machine).unwrap();
        m.tool_table.insert(1, TableTool::of("1/4 downcut", &tool));
        m.tool_numbers.insert(old.into(), 1);
        doc.checkpoint();
        doc.select(Selection::Machine("router".into()));
        h.run_steps(4);
        h.hover_at(egui::pos2(size.x - 150.0, size.y / 2.0));
        h.input_mut().events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -300.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(20);
        shoot(&mut h, &format!("replace_tool_offer{suffix}"));
    }
}

/// Where the labels of the cards of an NC program's panel start, in the
/// harness's window, the panel at its ordinary width.
const PANEL_LABELS: f32 = 936.0;

/// An NC program's panel at its ordinary width with everything long: a
/// machine with a long name, a folder given in full deep in folders with long
/// names, one program for each operation, six setups of eight operations,
/// one under a long file name, one not written and one writing only some of
/// its operations, their list wrapping.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn machine_panel_long() {
    use crate::document::Selection;
    use camcraft_job::Files;

    let dir = output_dir().join("output-long");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/hinge_jig.step").display().to_string();
    let machine = "Shop router with the 1500 by 3000 bed and the ten-pocket tool changer";
    job.machines[0].name = machine.into();
    job.machines[0].spec = camcraft_job::Machine::posting("centroid-avid");
    job.machines[0].files = Files::PerOperation;
    // Eight operations, so a list of some of them wraps.
    let finish = job.setups[0].operations[1].clone();
    for n in 2..=7 {
        let mut op = finish.clone();
        op.name = format!("finish pass {n}");
        job.setups[0].operations.push(op);
    }
    job.machines[0].programs[0].folder = Some(
        dir.join("programs for the router in the back of the workshop")
            .join("rail jig, second batch for the customer")
            .display()
            .to_string(),
    );
    let path = dir.join("output-long.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        for _ in 0..5 {
            doc.duplicate_setup("top");
        }
        let names: Vec<String> = doc.job.setups.iter().map(|s| s.name.clone()).collect();
        let o = doc.machine_mut(machine).unwrap();
        o.programs[0].file = Some("rail_jig_second_batch_top_side_roughing_and_finishing".into());
        if let Some(second) = o.programs.iter_mut().find(|s| s.setup == names[1]) {
            second.operations = Some(vec![
                "finish".into(),
                "finish pass 3".into(),
                "finish pass 6".into(),
            ]);
            second.wcs = 55;
        }
        o.programs.retain(|s| s.setup != names[2]);
        doc.select(Selection::Machine(machine.into()));
    }
    h.run_steps(4);
    // As wide as the panel of a machine of short names: nothing long widened it.
    let left = h.get_by_label("Post processor").rect().left();
    assert!(
        (left - PANEL_LABELS).abs() < 1.0,
        "the panel widened: its labels at {left}, not {PANEL_LABELS}"
    );
    shoot(&mut h, "machine_panel_long");

    // Scrolled to its setups.
    h.hover_at(egui::pos2(1200.0, 900.0));
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -2000.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(4);
    shoot(&mut h, "machine_panel_long_setups");
}

/// Variables: the tree with its Variables root, first; their panel, one of
/// them reading itself in red; a stock's panel and an operation's with a
/// field keeping a formula; the job's panel with its unit. The job is in
/// inches, the app shows millimetres.
/// The Job panel with the job's unit at its top, and the unit beside the
/// tree's Job row, in a job in millimetres and then the same job changed to
/// inches by its chooser, its formulas written with their unit.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn job_unit() {
    use crate::document::Selection;
    use camcraft_job::{LengthUnit, Variable};

    let dir = output_dir().join("job-unit");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/sled_base.step").display().to_string();
    job.unit = LengthUnit::Mm;
    job.variables
        .insert("stock_height".into(), Variable::Number(6.0));
    job.layouts[0].stocks[0]
        .expressions
        .insert("margin.2".into(), "stock_height - 3".into());
    let path = dir.join("job-unit.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness_of(egui::vec2(1400.0, 800.0), 1.0);
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Job);
    }
    h.run_steps(6);
    shoot(&mut h, "job_unit_mm");
    h.get_by_label("inches").click();
    h.run_steps(6);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert_eq!(doc.job.unit, LengthUnit::Inch);
    println!("log: {:?}", doc.log.last());
    println!(
        "margin.2: {:?}",
        doc.job.layouts[0].stocks[0].expressions.get("margin.2")
    );
    shoot(&mut h, "job_unit_inch");
}

#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn variables() {
    use crate::document::Selection;
    use camcraft_job::{LengthUnit, Variable};

    let dir = output_dir().join("variables");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/sled_base.step").display().to_string();
    job.unit = LengthUnit::Inch;
    for (name, v) in [
        ("x", Variable::Number(4.0)),
        ("y", Variable::Number(3.0)),
        ("stock_height", Variable::Number(0.25)),
        ("target_height", Variable::Number(0.125)),
        (
            "depth",
            Variable::Formula("(stock_height - 0.2) / 2".into()),
        ),
        ("lip", Variable::Formula("lip * 2".into())),
    ] {
        job.variables.insert(name.into(), v);
    }
    job.layouts[0].stocks[0]
        .expressions
        .insert("margin.2".into(), "stock_height - 3mm".into());
    job.setups[0].operations[0]
        .expressions
        .insert("passes.stepdown".into(), "depth".into());
    job.setups[0].operations[1].expressions.insert(
        "heights.clearance.offset".into(),
        "target_height * 2 + 6mm".into(),
    );
    let path = dir.join("variables.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Variable("stock_height".into()));
    }
    h.run_steps(12);
    shoot(&mut h, "variables_panel");

    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Stock("block".into(), "block".into()));
    }
    h.run_steps(12);
    shoot(&mut h, "variables_stock");

    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 0));
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 3_usize));
    h.run_steps(12);
    shoot(&mut h, "variables_operation_passes");
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 1));
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 2_usize));
    h.run_steps(12);
    shoot(&mut h, "variables_operation_heights");

    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Job);
    }
    h.run_steps(12);
    shoot(&mut h, "variables_job_unit");

    // Deleting one formulas read asks first, naming them.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.ask_delete_variable("stock_height");
    }
    h.run_steps(12);
    shoot(&mut h, "variables_delete_asks");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    // The same three panels in a small window: the formulas as wide as the
    // room they have, the stock's margins scrolled into view.
    h.set_size(egui::vec2(820.0, 520.0));
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Variables);
    }
    h.run_steps(12);
    shoot(&mut h, "variables_panel_small");
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 1));
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 2_usize));
    h.run_steps(12);
    shoot(&mut h, "variables_operation_heights_small");
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Stock("block".into(), "block".into()));
    }
    h.run_steps(12);
    h.get_by_label("Z underneath").scroll_to_me();
    h.run_steps(12);
    shoot(&mut h, "variables_stock_small");
}

/// A formula in a field, in the default theme and a light one: at rest, typed
/// into with its name list and what it comes to, a name no variable has
/// refused with Make it, its menu, the popup making a variable from it, and
/// the Variables panel with two variables, one read by formulas.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn formula_fields() {
    use crate::document::Selection;
    use camcraft_job::{LengthUnit, Variable};

    let dir = output_dir().join("formula-fields");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/sled_base.step").display().to_string();
    job.unit = LengthUnit::Mm;
    job.variables
        .insert("stock_height".into(), Variable::Number(19.0));
    job.variables
        .insert("width".into(), Variable::Number(120.0));
    job.layouts[0].stocks[0]
        .expressions
        .insert("margin.2".into(), "stock_height - 18".into());
    job.setups[0].operations[0]
        .expressions
        .insert("passes.stepdown".into(), "stock_height / 2".into());
    let path = dir.join("formula-fields.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness_of(egui::vec2(1400.0, 820.0), 1.0);
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    let keys = |h: &mut Harness<'_, App>, text: &str| {
        for c in text.chars() {
            h.input_mut().events.push(egui::Event::Text(c.to_string()));
            h.run_steps(1);
        }
        h.run_steps(2);
    };
    // The stepdown's field, which keeps `stock_height / 2`: 9.5 mm.
    let stepdown = |h: &Harness<'_, App>| {
        h.get_all_by_role(egui::accesskit::Role::SpinButton)
            .find(|n| n.value().is_some_and(|v| v.starts_with("9.5")))
            .map(|n| n.rect().center())
            .expect("the stepdown's field")
    };
    let click_at = |h: &mut Harness<'_, App>, at: egui::Pos2, button: egui::PointerButton| {
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run_steps(1);
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(1);
        }
        h.run_steps(3);
    };
    for theme in ["camcraft", "catppuccin-latte"] {
        let palette = if theme == "camcraft" {
            camcraft_ui::theme::Palette::CAMCRAFT
        } else {
            let (_, colors) = camcraft_ui::themes::BUNDLED
                .iter()
                .find(|(n, _)| *n == theme)
                .unwrap();
            camcraft_ui::desktop::palette_of(colors, false).unwrap()
        };
        camcraft_ui::theme::set_palette(&ctx, palette);
        let shot = |h: &mut Harness<'_, App>, what: &str| {
            shoot(h, &format!("formula_{what}_{}", theme.replace('-', "_")));
        };
        if let Some(doc) = h.state_mut().doc_for_snapshot() {
            doc.select(Selection::Operation("top".into(), 0));
        }
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 3_usize));
        h.run_steps(12);
        // At rest, hovered: the formula and what it reads.
        let at = stepdown(&h);
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run_steps(30);
        shot(&mut h, "at_rest");
        // Typed into: opened wide, the list narrowed to what is typed, and
        // what it comes to now.
        click_at(&mut h, at, egui::PointerButton::Primary);
        h.key_press(egui::Key::End);
        h.run_steps(1);
        keys(&mut h, " + wi");
        shot(&mut h, "typing");
        // A name no variable has, refused, with Make it.
        h.key_press(egui::Key::Escape);
        h.run_steps(1);
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(1);
        keys(&mut h, "stock_hieght / 2");
        h.key_press(egui::Key::Enter);
        h.run_steps(4);
        shot(&mut h, "refused");
        h.key_press(egui::Key::Escape);
        h.run_steps(1);
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        // Its menu, by a right-click.
        click_at(&mut h, at, egui::PointerButton::Secondary);
        shot(&mut h, "menu");
        // Make a variable from this…: its popup.
        h.get_by_label_contains("Make a variable from this").click();
        h.run_steps(4);
        shot(&mut h, "make_variable");
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        // The Variables panel: stock_height read by two formulas, width by
        // none.
        if let Some(doc) = h.state_mut().doc_for_snapshot() {
            doc.select(Selection::Variables);
        }
        h.run_steps(12);
        shot(&mut h, "variables_panel");
        // Its value typed into: the same list and what it comes to.
        let value = h
            .get_all_by_role(egui::accesskit::Role::TextInput)
            .find(|n| n.value().is_some_and(|v| v == "120"))
            .map(|n| n.rect().center())
            .unwrap();
        click_at(&mut h, value, egui::PointerButton::Primary);
        keys(&mut h, "stock_h");
        shot(&mut h, "variable_typing");
        h.key_press(egui::Key::Escape);
        h.run_steps(1);
        h.key_press(egui::Key::Escape);
        h.run_steps(1);
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
    }
    camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
}

/// The two-sided fixture's bottom setup's panel, which starts from what the
/// top left ([decision 0079]): the choice, as set, and open, offering a
/// fresh block and the top; a fresh block chosen from it.
///
/// [decision 0079]: ../../../docs/decisions/0079-material-beneath-the-top.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn setup_starts_from() {
    use crate::document::Selection;

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("fixtures/jobs/two-sides.camcraft"));
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Setup("bottom".into()));
        doc.active = Some("bottom".into());
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 0_usize));
    h.run_steps(4);
    shoot(&mut h, "setup_starts_from");

    h.get_by(|n| {
        n.role() == egui::accesskit::Role::ComboBox
            && n.value().as_deref() == Some("What 'top' left")
    })
    .click();
    h.run_steps(3);
    shoot(&mut h, "setup_starts_from_choice");
    h.get_by_label("A fresh block").click();
    h.run_steps(3);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert_eq!(doc.job.setups[1].starts_from, None);
}

/// The two-sided fixture with its block 25 mm longer each side along X and
/// its bottom setup located on 6 mm dowel pins ([decision 0125]): the
/// bottom's Position tab with Locate by, the top's view with the line the
/// block turns about and the two holes, the operation boring them, tagged
/// in the tree and saying what it is for, and the bottom's view, the pins
/// where the top bored them.
///
/// [decision 0125]: ../../../docs/decisions/0125-locating-a-block-turned-over.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn setup_locate_by_pins() {
    use crate::document::Selection;
    use camcraft_job::{Locate, Pins, StockSpec};

    let dir = output_dir().join("locate-by-pins");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("fixtures/jobs/two-sides.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/lego_4x2_01.step").display().to_string();
    for stock in &mut job.layouts[0].stocks {
        if let StockSpec::AroundModels { margin, .. } = &mut stock.spec {
            margin[0] = 25.0;
        }
    }
    job.setups[1].locate = Locate::Pins(Pins::default());
    assert!(job.keep_pin_holes());
    let path = dir.join("locate-by-pins.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    let show = |h: &mut Harness<'_, App>, what: Selection, setup: &str| {
        if let Some(doc) = h.state_mut().doc_for_snapshot() {
            doc.select(what);
            doc.active = Some(setup.into());
        }
    };
    show(&mut h, Selection::Setup("bottom".into()), "bottom");
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 2_usize));
    settle(&mut h);
    h.run_steps(3);
    shoot(&mut h, "locate_by_pins_bottom");
    let says = |h: &Harness<'_, App>, said: &str| {
        assert!(
            h.query_all_by(|n| n.value().is_some_and(|v| v.starts_with(said)))
                .next()
                .is_some(),
            "{said}"
        );
    };
    says(&h, "'top' bores two holes 6.1 mm across");
    // The work zero card says what to do at the machine: the block on the
    // pins, X and Y kept from the top's G54 and copied to the bottom's G55,
    // only Z touched off; nothing of finding X or Y on the block.
    says(
        &h,
        "Set the block on the two pins. Keep the X and Y zero that 'top' set on G54. This setup \
         is cut on G55, so copy X and Y from G54 to G55. Do not touch off X or Y on the block. \
         Touch off",
    );
    assert!(
        h.query_all_by(|n| n
            .value()
            .is_some_and(|v| v.starts_with("The work zero is at")))
            .next()
            .is_none(),
        "the card should not say where X and Y are on the block"
    );
    let grid = |h: &Harness<'_, App>| {
        h.query_all_by(|n| n.label().as_deref() == Some("Work zero, seen from above"))
            .count()
    };
    assert_eq!(grid(&h), 0, "no X and Y corner to choose on pins");

    show(&mut h, Selection::Setup("top".into()), "top");
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 2_usize));
    settle(&mut h);
    h.run_steps(3);
    shoot(&mut h, "locate_by_pins_top_setup");
    says(
        &h,
        "This setup bores the pin holes for 'bottom' through the stock and into the spoilboard.",
    );
    assert_eq!(grid(&h), 1, "the top setup chooses its X and Y corner");

    show(&mut h, Selection::Operation("top".into(), 0), "top");
    settle(&mut h);
    h.run_steps(3);
    shoot(&mut h, "locate_by_pins_top");
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert_eq!(
        doc.job.setups[0].operations[0].locates.as_deref(),
        Some("bottom")
    );
}

/// Two-sides with every operation of the top turned off: the bottom, which
/// starts from what the top left, says in the tree that the top has nothing
/// to generate, and its panel says why it cannot be generated, rather than
/// waiting for the top without end ([decision 0079]).
///
/// [decision 0079]: ../../../docs/decisions/0079-material-beneath-the-top.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn setup_starts_from_nothing() {
    use crate::document::Selection;

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("fixtures/jobs/two-sides.camcraft"));
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        for op in &mut doc.setup_mut("top").unwrap().operations {
            op.enabled = false;
        }
        doc.select(Selection::Setup("bottom".into()));
        doc.active = Some("bottom".into());
        assert_eq!(doc.starts_from_nothing("bottom"), Some("top".into()));
        assert!(doc.cannot_generate("bottom", None).is_some());
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 0_usize));
    h.run_steps(4);
    // In the tree, which paints its words and keeps what it drew for the
    // tests, and in the panel's refusal.
    let want = "'top' has nothing to generate";
    assert!(
        h.ctx
            .data(|d| d.get_temp::<Vec<(String, egui::Rect)>>(egui::Id::new("tree-texts-drawn")))
            .unwrap_or_default()
            .iter()
            .any(|(text, _)| text == want),
        "{want}"
    );
    let want = "setup 'bottom' starts from what setup 'top' left";
    assert!(
        h.query_all_by(|n| n.value().is_some_and(|v| v.starts_with(want)))
            .next()
            .is_some(),
        "{want}"
    );
    shoot(&mut h, "setup_starts_from_nothing");
}

/// The setup's panel on each of its tabs, the list of models to add from,
/// models picked in the view with the job's others shown faintly beside the
/// part, and its NC program's panel, where the machine is chosen, and says
/// whether it follows the machine library, which is where it is edited.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn setup_panel() {
    use crate::document::Selection;
    use crate::picking::slots::Slot;
    use camcraft_job::{FixedBox, LayoutPart, ModelDef, StockDef, StockSpec};

    // The example, with two more parts the setup does not machine and a
    // second stock.
    let dir = output_dir().join("setup-panel");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/sled_base.step").display().to_string();
    for (name, file) in [
        ("rail_guide", "rail_guide.step"),
        ("hinge_jig", "hinge_jig.step"),
    ] {
        job.models.push(ModelDef {
            box_size: None,
            shape: None,
            body: None,
            name: name.into(),
            path: repo(&format!("fixtures/step/{file}")).display().to_string(),
            units: None,
            expressions: Default::default(),
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        });
        job.layouts[0].parts.push(LayoutPart::of(name));
    }
    job.setups[0].models = vec!["sled_base".into()];
    job.layouts[0].stocks.push(StockDef {
        name: "offcut".into(),
        material: None,
        expressions: Default::default(),
        spec: StockSpec::FixedBox(FixedBox::at([120.0, 0.0, 0.0], [80.0, 60.0, 20.0])),
    });
    let path = dir.join("setup-panel.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Setup("top".into()));
        doc.active = Some("top".into());
    }
    for (tab, name) in [
        (0_usize, "setup_parts"),
        (1, "setup_fixtures"),
        (2, "setup_position"),
    ] {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), tab));
        h.run_steps(3);
        shoot(&mut h, name);
    }

    // The work zero on the stock's top back-left corner, chosen from the grid.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.job.setups[0].origin = camcraft_job::Origin::BoxPoint {
            of: camcraft_job::BoxOf::Stock,
            x: camcraft_job::Along::Min,
            y: camcraft_job::Along::Max,
            z: camcraft_job::Along::Max,
            offset: [0.0, 0.0, 1.5],
        };
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 2_usize));
    h.run_steps(4);
    shoot(&mut h, "setup_work_zero_grid");

    // The list of models to add from.
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 0_usize));
    h.run_steps(2);
    // The models card's button, above the fixtures card's.
    h.get_all_by_label("Add")
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
        .click();
    h.run_steps(3);
    shoot(&mut h, "setup_add_models");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    // Picking models in the view: the job's others drawn faintly where the setup
    // would put them.
    h.state_mut().arm_for_snapshot(Slot::Models {
        setup: "top".into(),
    });
    h.run_steps(4);
    shoot(&mut h, "setup_pick_models");
    h.state_mut().escape_for_snapshot();

    // A machine of the job's own on its panel: none of how it moves, which is
    // the machine library's; it says it is not from the library, with the way
    // to the library, where a machine is made.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        let m = &mut doc.job.machines[0];
        m.name = "router".into();
        m.spec = camcraft_job::Machine::default();
        doc.select(Selection::Machine("router".into()));
    }
    h.run_steps(3);
    assert!(
        h.query_by_label("Top speed X").is_none(),
        "nothing of how it moves on a job's machine's panel"
    );
    h.get_by_label("Open machine library");
    shoot(&mut h, "machine_not_in_library");

    // Changed for one of the library's: the list, and the machine chosen.
    let machines = dir.join("machines.toml");
    let _ = std::fs::remove_file(&machines);
    h.state_mut().machines_for_snapshot(
        machines,
        "my router",
        camcraft_job::Machine {
            post: "masso".into(),
            ..camcraft_session::holding_presets().remove(0).machine
        },
    );
    h.run_steps(2);
    h.get_by_label(crate::properties::CHANGE_MACHINE).click();
    h.run_steps(3);
    shoot(&mut h, "machine_change");
    h.get_by_label("my router").click();
    h.run_steps(3);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert_eq!(doc.job.machines.len(), 1);
    assert_eq!(doc.job.machines[0].name, "my router");
    assert!(
        doc.job.spec("my router").unwrap().id.is_some(),
        "the library's, given an id to follow"
    );
    h.get_by_label("Show in machine library");
    shoot(&mut h, "machine_changed");

    // A new machine asked for in its place: the dialog, empty, and filled in.
    h.get_by_label(crate::properties::CHANGE_MACHINE).click();
    h.run_steps(3);
    h.get_by_label("New machine…").click();
    h.run_steps(4);
    shoot(&mut h, "new_machine_empty");
    h.get_all_by_role(egui::accesskit::Role::TextInput)
        .find(|n| n.is_focused())
        .unwrap()
        .type_text("Hobby router");
    h.run_steps(2);
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("Choose…")
    })
    .click();
    h.run_steps(3);
    shoot(&mut h, "new_machine_posts");
    h.get_all_by_label("grbl").last().unwrap().click();
    h.run_steps(3);
    shoot(&mut h, "new_machine_filled");
    h.get_by_label("Cancel").click();
    h.run_steps(2);

    // An operation's panel, on its tabs.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 1));
    }
    for (tab, name) in [
        (0_usize, "operation_tool"),
        (1, "operation_geometry"),
        (2, "operation_heights"),
        (3, "operation_passes"),
        (4, "operation_entry_travel"),
    ] {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), tab));
        h.run_steps(3);
        shoot(&mut h, name);
    }

    // The same operation in a stock of mild steel cut on the MR-1, its tool
    // having no preset for steel: the Tool tab says its values were worked
    // out, and from what. The job is put back as it was after.
    let saved = h.state_mut().doc_for_snapshot().map(|doc| doc.job.clone());
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        let steel = camcraft_job::Material::of(camcraft_job::MaterialKind::Steel);
        doc.job.layouts[0].stocks[0].material = Some(steel);
        doc.job.machines[0].name = "MR-1".into();
        doc.job.machines[0].spec = camcraft_session::spindle_presets().remove(0).machine;
        let tool = doc.job.setups[0].operations[1].tool.clone().unwrap();
        let name = camcraft_session::library::presets::worked_name(&steel);
        doc.use_tool("top", 1, tool, Some(&name));
        assert_eq!(
            doc.job.setups[0].operations[1].preset.as_deref(),
            Some(name.as_str())
        );
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 0_usize));
    h.run_steps(3);
    shoot(&mut h, "operation_tool_worked_out");
    // A drilling added in the same steel job with a 6 mm HSS drill that has
    // no preset for steel: its Tool tab says the drill's preset worked out
    // and its feed a revolution, its Passes tab pecks by depth and breaks
    // through, as a new drilling in metal does, and says so.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.job.tools.insert(
            "drill6".into(),
            camcraft_job::ToolSpec {
                kind: camcraft_job::ToolKind::Drill,
                diameter: 6.0,
                angle: Some(118.0),
                material: Some(camcraft_job::ToolMaterial::Hss),
                ..camcraft_job::ToolSpec::default()
            },
        );
        let steel = camcraft_job::Material::of(camcraft_job::MaterialKind::Steel);
        let name = camcraft_session::library::presets::worked_name(&steel);
        let op = doc
            .add_operation("top", camcraft_job::StrategySpec::named("drill").unwrap())
            .unwrap();
        doc.use_tool("top", op, "drill6".into(), Some(&name));
        let o = &doc.job.setups[0].operations[op];
        assert!(
            matches!(
                o.strategy,
                camcraft_job::StrategySpec::Drill {
                    peck_by_depth: true,
                    break_through: Some(_),
                    ..
                }
            ),
            "{:?}",
            o.strategy
        );
        assert_eq!(o.passes.rpm, Some(806));
        assert!(
            (o.linking.plunge_feed - 91.0).abs() < 1e-9,
            "{}",
            o.linking.plunge_feed
        );
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 0_usize));
    h.run_steps(3);
    shoot(&mut h, "operation_tool_drill_steel");
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 3_usize));
    h.run_steps(3);
    shoot(&mut h, "operation_passes_drill_steel");
    if let (Some(doc), Some(job)) = (h.state_mut().doc_for_snapshot(), saved) {
        doc.job = job;
    }
    h.run_steps(2);

    // A roughing operation's heights: clearance, top and bottom, as planes.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 0));
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 2_usize));
    h.run_steps(3);
    shoot(&mut h, "operation_heights_rough");
    // And its passes: stock to leave ticked, the wall's and the floor's, and
    // slowing down in corners.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.job.setups[0].operations[0].passes.feed_optimization =
            Some(camcraft_job::FeedOptimization::default());
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 3_usize));
    h.run_steps(3);
    shoot(&mut h, "operation_passes_rough");
    // Made adaptive, with rest machining and its corner, cavity, slot,
    // order, flat and shallow area settings: its passes, rest machining on its
    // geometry, and how its links stay down.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        let op = &mut doc.job.setups[0].operations[0];
        op.strategy = camcraft_job::StrategySpec::named("adaptive").unwrap_or(op.strategy);
        if let camcraft_job::StrategySpec::Adaptive {
            min_cutting_radius,
            order,
            rest_machining,
            ignore_stock_less_than,
            slot_clearing,
            min_flat_stepdown,
            shallow_areas,
            min_axial_engagement,
            stay_down_level,
            lift_height,
            ..
        } = &mut op.strategy
        {
            *min_cutting_radius = 1.0;
            *order = camcraft_job::ContourOrder::ByArea;
            *rest_machining = true;
            *ignore_stock_less_than = 0.2;
            *slot_clearing = true;
            *min_flat_stepdown = 0.5;
            *shallow_areas = true;
            *min_axial_engagement = 0.5;
            *stay_down_level = 50.0;
            *lift_height = 1.0;
        }
        op.passes.smoothing = true;
        // Its width of cut from the tool, and a stepdown that cannot be
        // worked out: the one in the accent, the other in red.
        op.expressions
            .insert("passes.stepover".into(), "tool_diameter * 0.2".into());
        op.expressions
            .insert("passes.stepdown".into(), "tool_fluteLength * depth".into());
    }
    h.run_steps(3);
    shoot(&mut h, "operation_passes_adaptive");
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 4_usize));
    h.run_steps(3);
    shoot(&mut h, "operation_entry_travel_adaptive");
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 1_usize));
    h.run_steps(3);
    shoot(&mut h, "operation_geometry_adaptive");
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 0_usize));
    h.run_steps(3);
    shoot(&mut h, "operation_tool_adaptive");

    // The finish made a 3D spiral: its passes, a maximum stepover, climb or
    // conventional and middle out or outside in; and its geometry, the
    // boundary with no faces to machine or avoid.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 1));
        let op = &mut doc.job.setups[0].operations[1];
        op.strategy = camcraft_job::StrategySpec::named("3d-spiral").unwrap_or(op.strategy);
    }
    for (tab, name) in [
        (3_usize, "operation_passes_spiral_3d"),
        (1, "operation_geometry_spiral_3d"),
    ] {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), tab));
        h.run_steps(3);
        shoot(&mut h, name);
    }

    // The same finish made a grain finish: its turns' way round and its
    // split, and a maximum stepover.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        let op = &mut doc.job.setups[0].operations[1];
        op.strategy =
            camcraft_job::StrategySpec::named(camcraft_job::GRAIN_FINISH).unwrap_or(op.strategy);
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 3_usize));
    h.run_steps(3);
    shoot(&mut h, "operation_passes_grain_finish");

    // A fixed box at a corner, wherever the models are; then one placed against the
    // setup's models, with the block it comes to.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Stock("block".into(), "offcut".into()));
    }
    h.run_steps(3);
    shoot(&mut h, "stock_fixed_at_corner");
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Stock("block".into(), "block".into()));
    }
    h.run_steps(3);
    shoot(&mut h, "stock_around_models");
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Stock("block".into(), "offcut".into()));
    }
    if let Some(doc) = h.state_mut().doc_for_snapshot()
        && let Some(s) = doc.job.layouts[0]
            .stocks
            .iter_mut()
            .find(|s| s.name == "offcut")
    {
        s.spec = StockSpec::FixedBox(FixedBox {
            place: [
                camcraft_job::Place::Center {},
                camcraft_job::Place::Min { offset: 5.0 },
                camcraft_job::Place::Max { offset: 1.5 },
            ],
            ..FixedBox::centred([200.0, 120.0, 30.0])
        });
    }
    h.run_steps(4);
    shoot(&mut h, "stock_fixed_placed");
}

/// The example's stock and its Material card: not said, with the kinds to
/// pick from; picked; then a species and the grain along X, drawn on the
/// stock's underside in the view; and a softwood typed in by density, its grain at
/// an angle.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn stock_material() {
    use crate::document::Selection;
    use camcraft_job::{Grain, GrainAxis, Material, MaterialKind, Species};

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    let stock = h.state_mut().doc_for_snapshot().unwrap().job.layouts[0].stocks[0]
        .name
        .clone();
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Stock("block".into(), stock.clone()));
    }
    h.run_steps(3);
    shoot(&mut h, "stock_material_not_said");
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::ComboBox
            && n.value().as_deref() == Some("a kind of material…")
    })
    .click();
    h.run_steps(3);
    shoot(&mut h, "stock_material_kinds");
    h.get_by_label("hardwood").click();
    h.run_steps(3);
    let picked = h.state_mut().doc_for_snapshot().unwrap().job.layouts[0].stocks[0].material;
    assert_eq!(picked, Some(Material::of(MaterialKind::Hardwood)));
    shoot(&mut h, "stock_material_picked");

    let set = |h: &mut Harness<'_, App>, m: Material| {
        if let Some(doc) = h.state_mut().doc_for_snapshot() {
            doc.job.layouts[0].stocks[0].material = Some(m);
        }
        h.run_steps(4);
    };
    set(
        &mut h,
        Material {
            species: Some(Species::HardMaple),
            grain: Some(Grain::Along(GrainAxis::X)),
            ..Material::of(MaterialKind::Hardwood)
        },
    );
    shoot(&mut h, "stock_material_grain_x");
    set(
        &mut h,
        Material {
            density: Some(520.0),
            grain: Some(Grain::Angle(30.0)),
            ..Material::of(MaterialKind::Softwood)
        },
    );
    shoot(&mut h, "stock_material_grain_angle");
    // The same on a light palette, the grain still fainter than the
    // stock's outline. The palette is the whole window's: run alone.
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "catppuccin-latte")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    assert!(!light.dark);
    camcraft_ui::theme::set_palette(&ctx, light);
    h.run_steps(3);
    shoot(&mut h, "stock_material_grain_angle_light");
    camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
    h.run_steps(2);
    set(&mut h, Material::of(MaterialKind::SoftPlastic));
    shoot(&mut h, "stock_material_soft_plastic");
    // A steel: its grade, no wood, density or grain rows; not said, mild.
    set(&mut h, Material::of(MaterialKind::Steel));
    shoot(&mut h, "stock_material_steel");
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::ComboBox
            && n.value().as_deref() == Some("not set, using mild")
    })
    .click();
    h.run_steps(3);
    shoot(&mut h, "stock_material_steel_grades");
    h.get_by_label("alloy, pre-hardened").click();
    h.run_steps(3);
    let picked = h.state_mut().doc_for_snapshot().unwrap().job.layouts[0].stocks[0].material;
    assert_eq!(
        picked.and_then(|m| m.grade),
        Some(camcraft_job::Grade::AlloyPreHardened)
    );
    shoot(&mut h, "stock_material_steel_graded");
}

/// The operations a setup's Operations + offers: the 3D group, with only those
/// reviewed; the Untested group, with the rest under the names of their
/// groups; and the example's parallel finish, untested, its panel and its row
/// in the tree saying so.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn add_operation_menus() {
    use crate::document::Selection;

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    let open = |h: &mut Harness<'_, App>, group: &str, name: &str| {
        h.get_by_label("add an operation").click();
        h.run_steps(2);
        // The group's submenu button, its arrow after its name.
        h.get_by_label_contains(group).click();
        h.run_steps(3);
        shoot(h, name);
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
    };
    open(&mut h, "3D", "add_menu_3d_reviewed");
    open(&mut h, crate::browser::UNTESTED_GROUP, "add_menu_untested");
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 1));
    }
    h.run_steps(3);
    shoot(&mut h, "operation_untested");

    // Its Geometry on the part's silhouette: where the tool goes against it.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.job.setups[0].operations[1].boundary.kind = camcraft_job::Boundary::Silhouette;
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 1_usize));
    h.run_steps(3);
    shoot(&mut h, "operation_geometry_tool_position");
}

/// The router jig's parallel finish with two surface groups on its Geometry
/// tab: its largest upward face machined with more stock left on it, the next
/// avoided and kept clear of, and the part tinted by what is done to each
/// face. Then picking into the avoided group, its face drawn as picked.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn surface_groups() {
    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    assert!(h.state_mut().surface_groups_for_snapshot(1, false));
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 1_usize));
    h.run_steps(4);
    shoot(&mut h, "operation_geometry_surfaces");
    assert!(h.state_mut().surface_groups_for_snapshot(1, true));
    h.run_steps(4);
    shoot(&mut h, "operation_geometry_surfaces_picking");
}

/// An arranged sheet's panel: five parts, some in copies, laid live on a
/// sheet too short for them all, one too large for it, and a pin standing in
/// a plate's through hole. Then one part chosen, its copies lit in the
/// drawing and the view; and the sheet being arranged again, drawn faint as
/// it was last laid.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn stock_arranged() {
    use crate::document::{Selection, SheetNow};
    use camcraft_engine::arrange::Laid;
    use camcraft_job::StockSpec;

    let dir = output_dir().join("stock-arranged");
    std::fs::create_dir_all(&dir).unwrap();
    let step = |f: &str| repo(&format!("fixtures/step/{f}")).display().to_string();
    let job = format!(
        r#"version = 1
tolerance = 0.05

[[model]]
name = "plate"
path = '{plate}'

[[model]]
name = "brick"
path = '{brick}'

[[model]]
name = "jig"
path = '{jig}'

[[model]]
name = "pin"
path = '{pin}'
transform = {{ scale = [0.3, 0.3, 0.3] }}

[[model]]
name = "bowl"
path = '{bowl}'

[[stock]]
name = "sheet"
kind = "arranged"
size = [420.0, 112.0, 40.0]
spacing = 4.0
border = 4.0
parts = [
  {{ model = "plate", copies = 2 }},
  {{ model = "brick", copies = 3 }},
  {{ model = "jig", copies = 4, rotation = "none" }},
  {{ model = "pin" }},
  {{ model = "bowl" }},
]

[[setup]]
name = "top"
models = ["plate", "brick", "jig", "pin", "bowl"]
stocks = ["sheet"]
"#,
        plate = step("ops_2d.step"),
        brick = step("lego_4x2_01.step"),
        jig = step("hinge_jig.step"),
        pin = step("cone_point.step"),
        bowl = step("bowl_01.step"),
    );
    let path = dir.join("sheet.camcraft");
    std::fs::write(&path, job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    let id = {
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.select(Selection::Stock("sheet".into(), "sheet".into()));
        doc.active = Some("top".into());
        doc.id
    };
    settle(&mut h);
    h.run_steps(4);

    // Laid: the bowl too large, a brick or more with no room, and the pin in
    // a plate's hole: inside one of the rings that are its outline's holes.
    {
        use camcraft_geom::contour::Region;
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        let SheetNow::Laid(_, sheet) = doc.sheet_now("sheet", "sheet") else {
            panic!("the sheet was not laid");
        };
        let Laid::Done { parts, .. } = &sheet.laid else {
            panic!("the sheet was not laid: {:?}", sheet.laid);
        };
        let part = |m: &str| parts.iter().find(|p| p.model == m).unwrap();
        assert_eq!(part("bowl").too_large(), 1);
        assert!(part("brick").no_room() > 0, "every brick placed");
        let pin = part("pin").copies[0].outline.as_ref().unwrap();
        let (lo, hi) = pin.bounds().unwrap();
        let middle = (lo + hi) / 2.0;
        let in_a_hole = part("plate")
            .copies
            .iter()
            .filter_map(|c| c.outline.as_ref())
            .flat_map(|o| o.rings())
            .filter(|r| r.signed_area() < 0.0)
            .any(|r| Region::new(vec![r.clone()]).contains(middle));
        assert!(in_a_hole, "the pin is not in a plate's hole");
    }
    shoot(&mut h, "stock_arranged");

    // The bricks chosen: their row marked, their copies lit in the drawing
    // and in the view.
    ctx.data_mut(|d| {
        d.insert_temp(
            crate::properties::chosen_id(id, "sheet", "sheet"),
            "brick".to_string(),
        );
    });
    h.run_steps(4);
    shoot(&mut h, "stock_arranged_chosen");

    // Spaced further apart: drawn faint as it was last laid while it is
    // arranged again, if the picture is taken before it is.
    if let Some(doc) = h.state_mut().doc_for_snapshot()
        && let Some(StockSpec::Arranged(a)) =
            doc.job.layouts[0].stocks.first_mut().map(|s| &mut s.spec)
    {
        a.spacing = 8.0;
    }
    h.run_steps(1);
    shoot(&mut h, "stock_arranged_arranging");
}

/// The file dialog, open on the job filter: drawn inside the app, themed with it.
/// A part's panel with its transform, and three parts of one file moved,
/// turned and scaled through the app, one unevenly: each placed from the
/// model loaded, the stock around all three, generated clean and played
/// back.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn model_transform() {
    use crate::document::Selection;
    use camcraft_job::{LayoutPart, ModelDef, Transform};

    let dir = output_dir().join("model-transform");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    let hinge = ModelDef {
        box_size: None,
        shape: None,
        body: None,
        path: repo("fixtures/step/hinge_jig.step").display().to_string(),
        ..job.models[0].clone()
    };
    let names = ["a", "b", "c"];
    job.models = names
        .iter()
        .map(|n| ModelDef {
            box_size: None,
            shape: None,
            body: None,
            name: (*n).into(),
            ..hinge.clone()
        })
        .collect();
    job.layouts[0].parts = names.iter().map(|n| LayoutPart::of(*n)).collect();
    job.setups[0].models.clear();
    let path = dir.join("model-transform.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Part("block".into(), 1));
    }
    h.run_steps(4);
    shoot(&mut h, "models_at_file");

    let places = [
        ([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0; 3]),
        ([60.0, 5.0, 0.0], [0.0, 0.0, 30.0], [1.5; 3]),
        ([0.0, 60.0, 0.0], [0.0, 0.0, -90.0], [1.2, 1.0, 0.6]),
    ];
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        for (m, (position, rotation, scale)) in doc.job.layouts[0].parts.iter_mut().zip(places) {
            m.transform = Transform {
                position,
                rotation,
                scale,
            };
        }
    }
    settle(&mut h);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert!(doc.wanted_loads().is_empty(), "placed where the job says");
    for (i, n) in names.iter().enumerate() {
        println!("{n}: {:?}", doc.part_model("block", i).unwrap().bounds);
    }
    // All three in sight: the box round them.
    h.state_mut()
        .focus_for_snapshot(glam::DVec3::new(30.0, 28.0, 5.0), 75.0);
    h.run_steps(4);
    shoot(&mut h, "models_placed");

    // The setup chosen, as it is generated and played back: a part chosen
    // shows its layout alone.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Setup("top".into()));
    }
    h.run_steps(2);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    let outcome = h.state().outcome().expect("the run produced a result");
    println!(
        "passes {:?}, clean {}, warnings {:?}",
        outcome
            .result
            .operations
            .iter()
            .map(|o| o.passes)
            .collect::<Vec<_>>(),
        outcome.result.is_clean(),
        outcome.warnings
    );
    assert!(outcome.result.is_clean());
    h.run_steps(2);
    shoot(&mut h, "models_placed_generated");
    h.state_mut().playback_for_snapshot(false);
    h.state_mut().set_view_for_snapshot(1, 0.5, u32::MAX);
    catch_up(&mut h, 60);
    shoot(&mut h, "models_placed_playback");

    // Duplicated: another beside it, placed from the one loaded.
    h.state_mut().setup_for_snapshot();
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let copy = doc.duplicate_model("b").unwrap();
    settle(&mut h);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert!(doc.wanted_loads().is_empty(), "the copy is placed");
    let (b, c) = (
        doc.part_model("block", 1).unwrap().bounds,
        doc.part_model(
            "block",
            doc.job.layouts[0].parts_of(&copy).next().unwrap().0,
        )
        .unwrap()
        .bounds,
    );
    let gap = c.min.x - b.max.x;
    assert!((10.0..11.0).contains(&gap), "{b:?} {c:?}");
    assert!(doc.machines("top", &copy));
    // The copy is chosen, and a model chosen is shown alone as its file has
    // it: the layout is chosen to see the copy beside the others.
    doc.select(Selection::Layout("block".into()));
    h.run_steps(2);
    h.state_mut()
        .focus_for_snapshot(glam::DVec3::new(60.0, 28.0, 5.0), 100.0);
    h.run_steps(4);
    shoot(&mut h, "models_duplicated");

    // The same model laid twice (decision 0114): "b" duplicated in its
    // layout, the new part chosen, its row "b (2)" in the tree.
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let again = doc.duplicate_part("block", 1).unwrap();
    settle(&mut h);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert!(doc.wanted_loads().is_empty(), "placed from the one loaded");
    assert_eq!(doc.part_name("block", again).as_deref(), Some("b (2)"));
    doc.select(Selection::Part("block".into(), again));
    h.run_steps(4);
    shoot(&mut h, "part_duplicated");

    // That one repeated, three across: its Repeat rows, its count in the
    // tree, and its copies in a row clear of the rest.
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.job.layouts[0].parts[again].repeat = camcraft_job::Repeat {
        across: 3,
        down: 1,
        gap: 10.0,
    };
    settle(&mut h);
    h.state_mut()
        .focus_for_snapshot(glam::DVec3::new(200.0, 28.0, 5.0), 260.0);
    h.run_steps(4);
    shoot(&mut h, "part_repeated");
}

/// Layouts at several places, in a tall and narrow window and in a wide and
/// low one: a setup standing one layout at one place, then at four, three
/// added by Add place, its places' panel and the view; a setup standing two
/// layouts; a layout chosen, shown alone in its own coordinates, a part's
/// face lit under the pointer while Face up waits; and a model that is a
/// part of two layouts, its panel and the model alone. Each time what is
/// shown is whole in the view: framed afresh when it is newly shown, and
/// fitted again when a place is added.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn layouts_at_places() {
    let dir = output_dir().join("layouts-at-places");
    std::fs::create_dir_all(&dir).unwrap();
    let job = format!(
        r#"version = 9
tolerance = 0.05

[tools.rough-6-flat]
kind = "flat"
diameter = 6.0

[[model]]
name = "hinge"
path = '{}'

[[model]]
name = "lego"
path = '{}'

[[layout]]
name = "jig"

[[layout.part]]
model = "hinge"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [3.0, 3.0, 2.0]

[[layout]]
name = "bricks"

[[layout.part]]
model = "lego"

[[layout.part]]
model = "hinge"
transform = {{ position = [0.0, 70.0, 0.0], rotation = [0.0, 0.0, 90.0] }}

[[layout.stock]]
name = "board"
kind = "around-models"
margin = [5.0, 5.0, 2.0]

[[setup]]
name = "four"

[[setup.place]]
layout = "jig"

[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
tool = "rough-6-flat"
passes = {{ stepdown = 3.0, stepover = 3.0, feed = 2000.0 }}

[[setup]]
name = "two"

[[setup.place]]
layout = "jig"

[[setup.place]]
layout = "bricks"
position = [160.0, 0.0, 0.0]
"#,
        repo("fixtures/step/hinge_jig.step").display(),
        repo("fixtures/step/lego_4x2_01.step").display(),
    );
    let path = dir.join("layouts-at-places.camcraft");
    std::fs::write(&path, job).unwrap();
    // Tall and narrow, as the other pictures are; then wide and low.
    let tall = harness();
    layouts_pass(tall, &path, "");
    let wide = harness_of(egui::vec2(2200.0, 760.0), 1.0);
    layouts_pass(wide, &path, "_wide");
}

/// A model's panel for each kind of model: a STEP file's solid laid in a
/// layout a setup cuts, an STL laid nowhere, a box made in the job, and a
/// file that is not there. Each panel says what is so of its model under
/// its settings, in the form's own rows, and what it measures seen from
/// above in rows of their own: first the line said while they are worked
/// out, caught before the worker has answered, then the rows.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn model_panel() {
    use crate::document::Selection;
    let dir = output_dir().join("model-panel");
    std::fs::create_dir_all(&dir).unwrap();
    let job = format!(
        r#"version = 4
tolerance = 0.05

[[model]]
name = "sled_base"
path = '{}'

[[model]]
name = "boss_pocket"
path = '{}'
units = "mm"

[[model]]
name = "board"
box = [300.0, 200.0, 18.0]

[[model]]
name = "gone"
path = '{}'

[[layout]]
name = "block"

[[layout.part]]
model = "sled_base"

[[layout.part]]
model = "board"

[[layout.stock]]
name = "stock"
kind = "around-models"
margin = [3.0, 3.0, 2.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "block"
"#,
        repo("fixtures/step/sled_base.step").display(),
        repo("fixtures/stl/boss-pocket.stl").display(),
        dir.join("not-there.step").display(),
    );
    let path = dir.join("model-panel.camcraft");
    std::fs::write(&path, job).unwrap();
    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    // The missing model's question put off, so the view is clear.
    h.get_by_label("Later").click();
    h.run_steps(2);
    // Caught as it starts: the sled's measures take a tenth of a second or
    // more, and two frames, the second to let the panel's rows settle, far
    // less.
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.select(Selection::Model("sled_base".into()));
    h.run_steps(2);
    shoot(&mut h, "model_panel_measuring");
    for (model, name) in [
        ("sled_base", "model_panel_step"),
        ("boss_pocket", "model_panel_stl"),
        ("board", "model_panel_box"),
        ("gone", "model_panel_failed"),
    ] {
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.select(Selection::Model(model.into()));
        settle(&mut h);
        h.run_steps(4);
        shoot(&mut h, name);
    }
    // The board given a quarter turn about X from its panel, and scaled
    // twice its size: its panel, then its part's, which says so.
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.select(Selection::Model("board".into()));
    settle(&mut h);
    h.get_by_label("X +90°").click();
    h.run_steps(2);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let board = doc
        .job
        .models
        .iter_mut()
        .find(|d| d.name == "board")
        .unwrap();
    #[allow(clippy::float_cmp)] // rounded to a millionth: exactly this
    let turned = board.rotation == [90.0, 0.0, 0.0];
    assert!(turned, "the quarter turn: {:?}", board.rotation);
    board.scale = 2.0;
    settle(&mut h);
    h.run_steps(4);
    shoot(&mut h, "model_panel_turned");
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let board = doc.job.layouts[0].parts_of("board").next().unwrap().0;
    doc.select(Selection::Part("block".into(), board));
    settle(&mut h);
    h.run_steps(4);
    shoot(&mut h, "model_panel_turned_part");
}

/// A model turned from its panel, as a field dragged or typed into turns
/// it, is shown turned in the very frame it changes, before it is turned
/// again from what was read of its file, and the camera stays where it was:
/// then, and once the model turned again has taken the stand-in's place.
/// Pictured before, in that frame, and after.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn a_model_turned_shows_at_once_and_the_camera_stays() {
    use crate::document::Selection;
    let dir = output_dir().join("model-turned");
    std::fs::create_dir_all(&dir).unwrap();
    let job = format!(
        r#"version = 9
tolerance = 0.05

[[model]]
name = "sled_base"
path = '{}'

[[layout]]
name = "block"

[[layout.part]]
model = "sled_base"

[[layout.stock]]
name = "stock"
kind = "around-models"
margin = [3.0, 3.0, 2.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "block"
"#,
        repo("fixtures/step/sled_base.step").display(),
    );
    let path = dir.join("model-turned.camcraft");
    std::fs::write(&path, job).unwrap();
    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    h.state_mut()
        .select_for_snapshot(Selection::Model("sled_base".into()));
    settle(&mut h);
    // The camera as it was fitted, not touched since: it stays so too.
    h.run_steps(4);
    shoot(&mut h, "model_turned_before");
    let camera = h.state().camera_for_snapshot();
    let rect = h.state().view_rect_for_snapshot();
    let looks = |c: camcraft_view::camera::Camera| (c.eye(), c.basis());
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let was = doc.drawn_model("sled_base").unwrap().2;
    doc.job.models[0].rotation = [0.0, 0.0, 90.0];
    // One frame: the model drawn turned, a quarter about Z, its box's
    // sides changed over, while it is still being turned again.
    h.step();
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let (loaded, _, now) = doc.drawn_model("sled_base").unwrap();
    assert!(
        loaded.own.is_none(),
        "the model turned again has not come yet"
    );
    let (e, w) = (now.extent(), was.extent());
    assert!(
        (e.x - w.y).abs() < 1e-6 && (e.y - w.x).abs() < 1e-6,
        "drawn turned at once: {w:?} then {e:?}"
    );
    assert_eq!(looks(h.state().camera_for_snapshot()), looks(camera));
    shoot(&mut h, "model_turned_at_once");
    h.run_steps(2);
    assert_eq!(
        h.state().view_rect_for_snapshot(),
        rect,
        "the view keeps its shape"
    );
    assert_eq!(looks(h.state().camera_for_snapshot()), looks(camera));
    settle(&mut h);
    h.run_steps(4);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let (loaded, _, exact) = doc.drawn_model("sled_base").unwrap();
    assert!(loaded.own.is_some(), "the model turned again is in");
    assert!(exact.min.distance(now.min) < 1e-6 && exact.max.distance(now.max) < 1e-6);
    assert_eq!(
        h.state().view_rect_for_snapshot(),
        rect,
        "the view keeps its shape"
    );
    assert_eq!(looks(h.state().camera_for_snapshot()), looks(camera));
    shoot(&mut h, "model_turned_after");
}

/// The model selected stands out in the view: a layout's model repeated
/// three times is outlined in the selection's colour on every copy, and a
/// model under Models whose origin is a corner of its box is outlined with
/// a dot at that corner.
#[test]
#[ignore = "slow: the full run (scripts/check.sh --all) runs it"]
fn the_model_selected_is_outlined() {
    use crate::document::Selection;
    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("fixtures/jobs/repeated.camcraft"));
    settle(&mut h);
    h.state_mut()
        .select_for_snapshot(Selection::Part("row".into(), 0));
    settle(&mut h);
    h.run_steps(4);
    shoot(&mut h, "selected_part_outlined");

    h.state_mut()
        .open_job(&ctx, repo("fixtures/jobs/model-origin-corner.camcraft"));
    settle(&mut h);
    h.state_mut()
        .select_for_snapshot(Selection::Model("boss".into()));
    settle(&mut h);
    h.run_steps(4);
    shoot(&mut h, "selected_model_outlined");

    // A fixture that is a model: selected as a fixture, and its model
    // selected under Models.
    h.state_mut()
        .open_job(&ctx, repo("fixtures/jobs/clamped.camcraft"));
    settle(&mut h);
    h.state_mut()
        .select_for_snapshot(Selection::Fixture("top".into(), "vise".into()));
    settle(&mut h);
    h.run_steps(4);
    shoot(&mut h, "selected_fixture_model");
    h.state_mut()
        .select_for_snapshot(Selection::Model("vise".into()));
    settle(&mut h);
    h.run_steps(4);
    shoot(&mut h, "selected_model_of_a_fixture");
}

/// What is shown is whole in the view: every corner of the box round it
/// drawn inside it. `what` says which picture.
fn assert_whole(h: &Harness<'_, App>, what: &str) {
    match h.state().shown_whole_for_snapshot() {
        Ok(b) => println!("{what}: whole, {b:?}"),
        Err(why) => panic!("{what}: not whole in the view: {why}"),
    }
}

/// [`layouts_at_places`] in the window `h` has, the job at `path`; each
/// picture's name ends with `tag`. The overlap, the hover and the part's
/// panel are pictured in the tall window only.
fn layouts_pass(mut h: Harness<'static, App>, path: &Path, tag: &str) {
    use crate::document::Selection;
    use crate::picking::ray::Target;

    let shot = |h: &mut Harness<'_, App>, name: &str| shoot(h, &format!("{name}{tag}"));
    let tall = tag.is_empty();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path.to_path_buf());
    settle(&mut h);
    // Its places' panel, where they are added.
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 2usize));
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.select(Selection::Setup("four".into()));
    doc.active = Some("four".into());
    settle(&mut h);
    assert_whole(&h, "one place");
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    for _ in 0..3 {
        assert!(doc.add_place("four").is_some(), "its blocks are measured");
    }
    settle(&mut h);
    h.run_steps(4);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    println!("four places: {:?}", doc.job.setups[0].places);
    // Fitted again, the three blocks added are in sight.
    assert_whole(&h, "four places");
    shot(&mut h, "places_four");

    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.select(Selection::Setup("two".into()));
    doc.active = Some("two".into());
    settle(&mut h);
    h.run_steps(4);
    assert_whole(&h, "two layouts");
    shot(&mut h, "places_two_layouts");

    if tall {
        // Two places overlapping: said under them, and in the view.
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.job.setups[1].places[1].position = [10.0, 0.0, 0.0];
        settle(&mut h);
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        let ready = doc.setups["two"].ready.as_ref().unwrap();
        println!(
            "overlap: {:?}, {}",
            ready.prepared.as_ref().err(),
            ready.overlap
        );
        assert!(ready.overlap, "the blocks overlap");
        shot(&mut h, "places_overlap");
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.job.setups[1].places[1].position = [160.0, 0.0, 0.0];
    }

    // A layout chosen after a setup: alone, in its own coordinates, fitted.
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.select(Selection::Layout("bricks".into()));
    settle(&mut h);
    h.run_steps(4);
    assert_whole(&h, "a layout alone");
    shot(&mut h, "layout_alone");

    if tall {
        // Its part chosen and Face up waiting: the face under the pointer
        // is lit, as in a setup.
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.select(Selection::Part("bricks".into(), 0));
        let lego = doc.part_model("bricks", 0).unwrap().bounds;
        settle(&mut h);
        h.get_by_label("Face up…").click();
        h.run_steps(4);
        let top = glam::DVec3::new(
            (lego.min.x + lego.max.x) / 2.0,
            (lego.min.y + lego.max.y) / 2.0,
            lego.max.z,
        );
        let at = h.state().screen_point_for_snapshot(top).unwrap();
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run_steps(4);
        let lit = h.state().hovered_for_snapshot();
        println!("under the pointer at {at:?}: {lit:?}");
        assert!(
            matches!(&lit, Some(Target::Face { model, .. }) if model == "lego"),
            "{lit:?}"
        );
        shot(&mut h, "layout_alone_hover");
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        h.input_mut().events.push(egui::Event::PointerGone);
        h.run_steps(2);
    }

    // A model in two layouts: its panel names both, and it is shown alone,
    // as its file has it, fitted. Nothing waits for a pick: nothing is lit
    // under the pointer.
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.select(Selection::Model("hinge".into()));
    settle(&mut h);
    h.run_steps(4);
    assert_whole(&h, "a model alone");
    let middle = h.state().shown_whole_for_snapshot().unwrap().center();
    let at = h.state().screen_point_for_snapshot(middle).unwrap();
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run_steps(4);
    assert_eq!(h.state().hovered_for_snapshot(), None);
    shot(&mut h, "model_in_two_layouts");
    if tall {
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.select(Selection::Part("bricks".into(), 1));
        settle(&mut h);
        shot(&mut h, "part_in_second_layout");
    }
}

/// The tool manager, rendered from its real UI: the library with a fully
/// described tool, the same in inches, and a validation error.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn tool_manager() {
    use crate::tools::manager::ToolManager;
    use camcraft_job::{
        Coolant, Holder, HolderSegment, Preset, SpindleDirection, StockToLeave, ToolKind,
        ToolMaterial, ToolSpec,
    };

    let library = output_dir().join("snapshot-library.toml");
    let _ = std::fs::remove_file(&library);
    let mut manager = ToolManager::with_library(library);

    // Each shot names the editor's tab to show, or none for the one it opens on.
    let shoot_tabs = |manager: ToolManager, shots: &[(&str, Option<&str>)]| {
        use egui_kittest::kittest::Queryable;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1280.0, 860.0))
            .wgpu_setup(graphics())
            .build_ui_state(
                |ui, m: &mut ToolManager| {
                    // The harness draws a frame before the theme can be applied,
                    // and the app never does: skip it, since the fonts the
                    // manager names are not loaded yet.
                    if ui
                        .ctx()
                        .fonts(|f| f.definitions().font_data.contains_key("plex"))
                    {
                        m.ui(ui);
                    }
                },
                manager,
            );
        camcraft_ui::theme::apply(&h.ctx);
        h.run_steps(3);
        for (name, tab) in shots {
            if let Some(tab) = tab {
                h.get_by_label(tab).click();
                h.run_steps(3);
            }
            match h.render() {
                Ok(image) => {
                    let path = output_dir().join(format!("{name}.png"));
                    image.save(&path).unwrap();
                    println!("wrote {}", path.display());
                }
                Err(err) => println!("skipped {name}: could not render ({err})"),
            }
        }
        h.into_state()
    };
    let shoot_manager = |manager: ToolManager, name: &str| shoot_tabs(manager, &[(name, None)]);
    let described = ToolSpec {
        id: None,
        library_name: None,
        kind: ToolKind::Bullnose,
        diameter: 8.0,
        corner: 1.0,
        angle: None,
        tip_diameter: 0.0,
        pitch: None,
        rpm: 16000,
        comment: "8mm bullnose r1".into(),
        flutes: Some(3),
        flute_length: Some(20.0),
        shoulder_length: Some(24.0),
        shank_diameter: Some(8.0),
        overall_length: Some(63.0),
        stickout: Some(32.0),
        material: Some(ToolMaterial::Carbide),
        coating: Some(camcraft_job::Coating::Altin),
        centre_cutting: Some(true),
        vendor: Some("Amana".into()),
        product: Some("46260".into()),
        holder: Some(Holder {
            name: "ER20 collet chuck".into(),
            segments: vec![
                HolderSegment::cylinder(34.0, 22.0),
                HolderSegment::cylinder(44.0, 30.0),
            ],
        }),
        spindle: SpindleDirection::Clockwise,
        coolant: Coolant::Mist,
        presets: vec![
            Preset {
                name: "Roughing".into(),
                rpm: Some(16000),
                feed: Some(2400.0),
                plunge_feed: Some(500.0),
                stepdown: Some(3.0),
                stepover: Some(3.0),
                stock_to_leave: Some(StockToLeave {
                    radial: 0.3,
                    axial: 0.2,
                }),
                ..Preset::default()
            },
            Preset {
                name: "Finishing".into(),
                comment: "from the maker's chart".into(),
                stepover: Some(0.4),
                stock_to_leave: Some(StockToLeave::default()),
                ..Preset::default()
            },
        ],
    };
    manager.show_for_snapshot("bullnose-8", Some(described.clone()));
    let mut manager = shoot_tabs(
        manager,
        &[
            ("tools_library", None),
            ("tools_library_general", Some("General")),
            ("tools_library_holder", Some("Holder")),
            ("tools_library_presets", Some("Presets")),
            ("tools_library_post", Some("Post")),
        ],
    );

    // The same tool shown in inches: the fields and labels are wider.
    manager.measure = camcraft_ui::measure::Measure::Imperial;
    let mut manager = shoot_manager(manager, "tools_library_imperial");
    manager.measure = camcraft_ui::measure::Measure::Metric;

    // Flutes longer than the stickout: the error sits beside the field.
    let wrong = ToolSpec {
        flute_length: Some(40.0),
        ..described
    };
    manager.show_for_snapshot("bullnose-8", Some(wrong));
    let mut manager = shoot_manager(manager, "tools_error");

    // A 60° V-bit with a small flat tip: the flank drawn to its angle.
    let vbit = ToolSpec {
        kind: ToolKind::Cone,
        diameter: 12.7,
        angle: Some(60.0),
        tip_diameter: 0.5,
        comment: "1/2in 60° V-bit".into(),
        flutes: Some(2),
        flute_length: Some(14.0),
        shank_diameter: Some(12.7),
        stickout: Some(25.0),
        overall_length: Some(50.0),
        ..ToolSpec::default()
    };
    manager.show_for_snapshot("vbit-60", Some(vbit));
    let mut manager = shoot_manager(manager, "tools_vbit");

    // A 1/4 in four-flute carbide end mill with a preset worked out for mild
    // steel on the MR-1, while a job in mild steel on it is open: the preset
    // tagged, the line saying from what, and the way to work it out again.
    let mr1 = camcraft_session::spindle_presets().remove(0).machine;
    manager.work_for = crate::tools::editor::WorkFor {
        material: Some(camcraft_job::Material::of(
            camcraft_job::MaterialKind::Steel,
        )),
        machine: Some(("MR-1".into(), mr1)),
    };
    let mut quarter = camcraft_session::library::system::system_library().folders["Metal end mills"]
        .tools["1/4 in 4-flute end mill"]
        .clone();
    quarter.id = None;
    quarter.presets = vec![manager.work_for.work_out(&quarter).unwrap().preset];
    manager.show_for_snapshot("quarter-4f", Some(quarter));
    let mut manager = shoot_tabs(manager, &[("tools_worked_out", Some("Presets"))]);
    manager.work_for = crate::tools::editor::WorkFor::default();

    // Folders for two machines, the first open with the tools inside it.
    manager.folders_for_snapshot();
    let mut manager = shoot_manager(manager, "tools_library_folders");

    // The System library: its bits, read-only, one with its presets.
    manager.system_for_snapshot();
    let mut manager = shoot_tabs(
        manager,
        &[
            ("tools_system", None),
            ("tools_system_presets", Some("Presets")),
        ],
    );

    // A folder with nothing in it: what to do instead of a blank table.
    manager.empty_folder_for_snapshot();
    shoot_manager(manager, "tools_empty_folder");
}

/// The machine library, rendered from its real UI: with none of the person's
/// yet, one of theirs on each of its tabs, its nose in inches, and a System
/// machine, read-only.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn machine_library() {
    use crate::machines::MachineManager;
    use camcraft_job::{HolderSegment, Machine};

    let library = output_dir().join("snapshot-machines.toml");
    let _ = std::fs::remove_file(&library);
    let manager = MachineManager::with_library(library);

    // Each shot names the editor's tab to show, or none for the one it opens on.
    let shoot_tabs = |manager: MachineManager, shots: &[(&str, Option<&str>)]| {
        use egui_kittest::kittest::Queryable;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1080.0, 720.0))
            .wgpu_setup(graphics())
            .build_ui_state(
                |ui, m: &mut MachineManager| {
                    // As the tool library's: not before the theme's fonts are in.
                    if ui
                        .ctx()
                        .fonts(|f| f.definitions().font_data.contains_key("plex"))
                    {
                        m.ui(ui, None);
                    }
                },
                manager,
            );
        camcraft_ui::theme::apply(&h.ctx);
        h.run_steps(3);
        for (name, tab) in shots {
            if let Some(tab) = tab {
                h.get_by_label(tab).click();
                h.run_steps(3);
            }
            match h.render() {
                Ok(image) => {
                    let path = output_dir().join(format!("{name}.png"));
                    image.save(&path).unwrap();
                    println!("wrote {}", path.display());
                }
                Err(err) => println!("skipped {name}: could not render ({err})"),
            }
        }
        h.into_state()
    };

    // Nothing of the person's yet.
    let mut manager = shoot_tabs(manager, &[("machines_empty", None)]);

    // A router of the person's: its nose a trim router's, roughly, measured
    // with a ruler, and its motion started from a kind of machine.
    let router = Machine {
        id: None,
        post: "grbl".into(),
        holders: false,
        nose: vec![
            HolderSegment::cylinder(22.0, 12.0),
            HolderSegment {
                length: 8.0,
                lower_diameter: 30.0,
                upper_diameter: 52.0,
            },
            HolderSegment::cylinder(70.0, 110.0),
        ],
        motion: Some(camcraft_session::motion_kinds()[1].motion),
        ..Machine::default()
    };
    manager.show_for_snapshot("my router", router);
    let mut manager = shoot_tabs(
        manager,
        &[
            ("machines_edit", None),
            ("machines_edit_nose", Some("Tool holding")),
            ("machines_edit_spindle", Some("Spindle")),
            ("machines_edit_motion", Some("Motion")),
        ],
    );
    manager.measure = camcraft_ui::measure::Measure::Imperial;
    let mut manager = shoot_tabs(
        manager,
        &[("machines_edit_nose_imperial", Some("Tool holding"))],
    );
    manager.measure = camcraft_ui::measure::Measure::Metric;

    // A tool changer's body, drawn standing on a bit's holder.
    let atc = camcraft_session::holding_presets()
        .into_iter()
        .find(|p| p.name.contains("4 HP"))
        .unwrap();
    manager.show_for_snapshot("shop router", atc.machine);
    let mut manager = shoot_tabs(manager, &[("machines_atc_nose", Some("Tool holding"))]);

    // A mill with its maker's figures: its spindle, its torque from them,
    // and its fastest feed beside a motion it does not say.
    manager.show_for_snapshot(
        "mill",
        camcraft_session::spindle_presets().remove(0).machine,
    );
    let mut manager = shoot_tabs(
        manager,
        &[
            ("machines_mill_spindle", Some("Spindle")),
            ("machines_mill_motion", Some("Motion")),
        ],
    );

    // The spindles to start from.
    manager.show_for_snapshot("my router", Machine::default());
    let mut h = machine_window(manager, egui::vec2(1080.0, 720.0), None);
    h.get_by_label("Spindle").click();
    h.run_steps(3);
    h.get_by_label("Start from…").click();
    h.run_steps(3);
    shoot(&mut h, "machines_spindle_start_from");
    // The menu's, drawn over the list, which names it too.
    h.get_all_by_label("Benchtop mill").last().unwrap().click();
    h.run_steps(3);
    shoot(&mut h, "machines_spindle_started");
    let mut manager = h.into_state();
    let started = &manager.library_for_snapshot()["my router"];
    assert_eq!(
        (started.min_rpm, started.max_rpm, started.rough_conventional),
        (Some(80), Some(5000), true),
        "started from the benchtop mill's figures"
    );

    // The noses to start from, grouped: collet spindles, then tool changers.
    manager.show_for_snapshot("my router", Machine::default());
    let mut h = machine_window(manager, egui::vec2(1080.0, 720.0), None);
    h.get_by_label("Tool holding").click();
    h.run_steps(3);
    h.get_by_label("Start from…").click();
    h.run_steps(3);
    shoot(&mut h, "machines_nose_start_from");
}

/// The example job, its roughing's bit given one flute and its finishing's
/// two, on machine 'router', written into `dir`: at its feed, the roughing's
/// chip in the window, and thinner where the machine slows.
fn rail_jig_chips(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let example = std::fs::read_to_string(repo("examples/rail-jig.camcraft")).unwrap();
    let model = repo("fixtures/step/sled_base.step");
    let job = example
        .replace("\r\n", "\n")
        .replace(
            "path = \"../fixtures/step/sled_base.step\"",
            &format!("path = '{}'", model.display()),
        )
        // One flute on the roughing's bit: at its feed, a chip in the
        // window, and thinner where the machine slows.
        .replace("rpm = 16000\n", "rpm = 16000\nflutes = 1\n")
        .replace("rpm = 18000\n", "rpm = 18000\nflutes = 2\n")
        // Its machine, the router, said to move so.
        .replace(
            "post = \"masso\"\n",
            "post = \"masso\"\nmotion = { top_speed = [15000.0, 15000.0, 5000.0], \
             acceleration = [700.0, 700.0, 700.0], junction_deviation = 0.006 }\n",
        );
    assert!(
        job.contains("flutes = 1") && job.contains("name = \"router\""),
        "{job}"
    );
    let path = dir.join("rail-jig-chips.camcraft");
    std::fs::write(&path, job).unwrap();
    path
}

/// The made-up dish in maple whose grain runs along X, roughed and finished
/// by the grain finish and its 3D spiral: the toolpaths coloured by how each
/// finishing move meets the grain, the roughing's not read, with the
/// legend; and the Analyze tab's figures, each finish's length against the
/// grain, conventional and climbing.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn toolpaths_by_grain() {
    use camcraft_view::shading::{ColorBy, MEASURES};
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("fixtures/jobs/grain.camcraft"));
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().playback_for_snapshot(true);
    h.state_mut().color_by_for_snapshot(ColorBy::Grain);
    h.state_mut().set_view_for_snapshot(1, 1.0, u32::MAX);
    catch_up(&mut h, 60);
    let counts = h.state_mut().shade_counts_for_snapshot().unwrap();
    let grain = MEASURES.iter().position(|m| *m == ColorBy::Grain).unwrap();
    let c = counts[grain];
    println!("by grain: {c:?} (air, not read, neither, with, against, against conventional)");
    assert!(c[3] > 0 && c[4] + c[5] > 0, "{c:?}");
    shoot(&mut h, "analysis_by_grain");
    h.state_mut()
        .select_for_snapshot(crate::document::Selection::Setup("top".into()));
    h.state_mut().analyze_for_snapshot(&ctx);
    h.run_steps(3);
    let _ = h.render();
    shoot(&mut h, "analyze_grain");
}

/// A finishing operation's Passes tab on a stock that gives a grain: its
/// *Grain* section, *Use grain direction* ticked and the feed against the
/// grain beneath it; then the same stock giving no grain, where the section
/// is not there; and a roughing's, which has none either.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn operation_passes_use_grain() {
    use crate::document::Selection;
    use camcraft_job::{Material, MaterialKind};
    use egui_kittest::kittest::Queryable as _;
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("fixtures/jobs/grain-eased.camcraft"));
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 1));
    }
    // The Passes tab, scrolled down to its Grain section.
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 3_usize));
    h.run_steps(12);
    h.get_by_label("Use grain direction").scroll_to_me();
    h.run_steps(6);
    assert!(h.query_by_label("Feed against the grain").is_some());
    shoot(&mut h, "operation_passes_grain");

    // The roughing has no switch.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 0));
    }
    h.run_steps(12);
    assert!(h.query_by_label("Use grain direction").is_none());

    // A stock that gives no grain: no switch, though the finish has it on.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.job.layouts[0].stocks[0].material = Some(Material::of(MaterialKind::Hardwood));
        doc.select(Selection::Operation("top".into(), 1));
    }
    h.run_steps(12);
    assert!(h.query_by_label("Use grain direction").is_none());
    shoot(&mut h, "operation_passes_no_grain");
}

/// The example job, its tools giving their flutes, on a machine that says
/// how it moves, played back: the panel's Info tab on a cut, on the dark
/// palette and a light one, in air, at the app's least width, on a move with
/// a finding, and with a tool that does not say its flutes; its Properties
/// tab on an operation; the toolpaths coloured by each measure with its
/// legend, on the dark palette and a light one; and a finding marked on the
/// path, hovered and clicked.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn cut_analysis() {
    use camcraft_toolpath::path::toolpath::MoveRole;
    use camcraft_view::scene::Contact;
    use camcraft_view::shading::ColorBy;
    let path = rail_jig_chips(&output_dir().join("cut-analysis"));

    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    let notes = h.state().outcome().unwrap().notes.clone();
    for n in notes.iter().filter(|n| n.contains("chips")) {
        println!("{n}");
    }
    let counts = h.state_mut().shade_counts_for_snapshot().unwrap();
    for (by, c) in camcraft_view::shading::MEASURES.iter().zip(counts) {
        println!("{by:?} classes: {c:?}");
    }
    for (op, c) in h.state_mut().op_shades_for_snapshot(ColorBy::Depth) {
        println!("{op}: depth classes {c:?}");
    }

    // On a cut part-way through roughing, the toolpaths drawn as they always
    // are: the dock opened says what the tool does there.
    h.state_mut().playback_for_snapshot(true);
    crate::dock::set_opened(&ctx, true);
    let cutting = |s: &camcraft_view::scene::Segment| {
        s.op == 0
            && s.ends_at > 600.0
            && s.role == MoveRole::Cut
            && s.cut.chip.is_some()
            && s.cut.depth > 2.0
    };
    let at = h.state_mut().stand_at_for_snapshot(cutting).unwrap();
    println!("cutting at move {at}");
    catch_up(&mut h, 60);
    // The first frame drawn after the stock is filled can outlast the GPU's
    // wait: drawn once first, unseen.
    let _ = h.render();
    shoot(&mut h, "playback_info_cutting");
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    camcraft_ui::theme::set_palette(&ctx, light);
    h.run_steps(3);
    shoot(&mut h, "playback_info_cutting_light");
    camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
    h.run_steps(3);

    // At the app's least width.
    h.set_size(egui::vec2(820.0, 520.0));
    h.run_steps(4);
    shoot(&mut h, "playback_info_least_width");
    h.set_size(egui::vec2(1400.0, 1250.0));
    h.run_steps(3);

    // The roughing selected in the tree, the playhead in it: it stays, and
    // the panel on the right is the roughing's, with its footer.
    let before = h.state_mut().playhead_for_snapshot().unwrap().0;
    h.state_mut()
        .select_for_snapshot(crate::document::Selection::Operation("top".into(), 0));
    h.run_steps(3);
    assert_eq!(h.state_mut().playhead_for_snapshot().unwrap().0, before);
    shoot(&mut h, "playback_properties");
    h.state_mut()
        .select_for_snapshot(crate::document::Selection::Setup("top".into()));

    // In air: a rapid between passes.
    let in_air = |s: &camcraft_view::scene::Segment| {
        s.op == 0 && s.ends_at > 600.0 && s.role == MoveRole::Rapid && s.cut.contact == Contact::Air
    };
    h.state_mut().stand_at_for_snapshot(in_air).unwrap();
    catch_up(&mut h, 60);
    shoot(&mut h, "playback_info_in_air");

    // Each measure, part-way through finishing, with its legend.
    h.state_mut().stand_at_for_snapshot(cutting).unwrap();
    for (by, name) in [
        (ColorBy::Chip, "analysis_by_chip"),
        (ColorBy::Speed, "analysis_by_speed"),
        (ColorBy::Depth, "analysis_by_depth"),
    ] {
        h.state_mut().color_by_for_snapshot(by);
        h.state_mut().set_view_for_snapshot(1, 0.5, u32::MAX);
        catch_up(&mut h, 60);
        shoot(&mut h, name);
    }

    // The chips on a light palette.
    h.state_mut().color_by_for_snapshot(ColorBy::Chip);
    camcraft_ui::theme::set_palette(&ctx, light);
    h.run_steps(3);
    shoot(&mut h, "analysis_by_chip_light");
    camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);

    // A finding marked on the path: hovered, it says what it is; clicked,
    // the playhead goes there. The example as set up above has none, so the
    // roughing's bit is given a second flute, which halves its chip and
    // brings a thin-chip finding.
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.job.tools.get_mut("rough-6-flat").unwrap().flutes = Some(2);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().playback_for_snapshot(true);
    h.state_mut().stand_at_for_snapshot(cutting).unwrap();
    h.state_mut().color_by_for_snapshot(ColorBy::Kind);
    h.state_mut().set_view_for_snapshot(0, 0.05, u32::MAX);
    // In the middle of the view.
    let at = h
        .state_mut()
        .first_pin_for_snapshot()
        .expect("a finding marked on the path");
    h.state_mut().focus_for_snapshot(at, 150.0);
    catch_up(&mut h, 60);
    let _ = h.render();
    let pin = h
        .state_mut()
        .pin_point_for_snapshot()
        .expect("the mark is in the view");
    h.hover_at(pin);
    h.run_steps(3);
    shoot(&mut h, "analysis_pin_hover");
    let before = h.state_mut().playhead_for_snapshot().unwrap().0;
    h.drag_at(pin);
    h.step();
    h.drop_at(pin);
    catch_up(&mut h, 60);
    let after = h.state_mut().playhead_for_snapshot().unwrap().0;
    println!("a mark clicked: playhead from {before:?} to {after:?}");
    assert_ne!(before, after, "clicking a mark moves the playhead");
    // The Info tab says what was found there.
    shoot(&mut h, "playback_info_on_a_finding");
    camcraft_ui::theme::set_palette(&ctx, light);
    h.run_steps(3);
    shoot(&mut h, "playback_info_on_a_finding_light");
    camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
    h.run_steps(3);

    // A tool that does not say its flutes: the Info tab says why there is no
    // chip.
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.job.tools.get_mut("rough-6-flat").unwrap().flutes = None;
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().playback_for_snapshot(true);
    let no_chip = |s: &camcraft_view::scene::Segment| {
        s.op == 0
            && s.ends_at > 600.0
            && s.role == MoveRole::Cut
            && s.cut.in_material()
            && s.cut.depth > 2.0
    };
    h.state_mut().stand_at_for_snapshot(no_chip).unwrap();
    catch_up(&mut h, 60);
    let _ = h.render();
    let _ = h.render();
    shoot(&mut h, "playback_info_no_flutes");
}

/// The Analyze tab on the example job, as [`cut_analysis`] has it: the whole
/// setup, one operation selected in the tree, two read, a graph clicked,
/// dragged and hovered, on a light palette, at the app's least width, and
/// with a tool that does not say its flutes. What a frame costs with the tab
/// open is printed beside what it costs playing back.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn analyze_tab() {
    use crate::document::Selection;
    let path = rail_jig_chips(&output_dir().join("analyze"));
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);

    // What a frame costs, playing back and with the tab open, standing.
    h.state_mut().playback_for_snapshot(false);
    h.state_mut().set_view_for_snapshot(0, 0.3, u32::MAX);
    catch_up(&mut h, 60);
    let _ = h.render();
    let frames = |h: &mut Harness<'_, App>| {
        h.run_steps(3);
        let start = Instant::now();
        for _ in 0..40 {
            h.step();
        }
        start.elapsed().as_secs_f64() * 1000.0 / 40.0
    };
    let playing = frames(&mut h);
    h.state_mut()
        .select_for_snapshot(Selection::Setup("top".into()));
    h.state_mut().analyze_for_snapshot(&ctx);
    let first = Instant::now();
    h.step();
    let built = first.elapsed().as_secs_f64() * 1000.0;
    let analyzing = frames(&mut h);
    println!(
        "a frame: {playing:.2} ms playing back, {analyzing:.2} ms with the Analyze tab open \
         ({built:.1} ms the frame it was first worked out)"
    );
    let _ = h.render();
    shoot(&mut h, "analyze_setup");

    // One operation, selected in the tree.
    h.state_mut()
        .select_for_snapshot(Selection::Operation("top".into(), 1));
    h.run_steps(3);
    shoot(&mut h, "analyze_one_operation");

    // Two, the second read too from the tab's own button, after selecting
    // the first.
    h.state_mut()
        .select_for_snapshot(Selection::Operation("top".into(), 0));
    h.run_steps(2);
    h.state_mut().toggle_analyzed_for_snapshot(1);
    h.run_steps(3);
    shoot(&mut h, "analyze_two_operations");

    // A graph clicked, then dragged: the playhead goes to the time under
    // the pointer.
    let plot = |h: &Harness<'_, App>, title: &str| {
        h.ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("analyze-plot").with(title)))
            .unwrap()
    };
    let scroll = |h: &mut Harness<'_, App>, y: f32| {
        h.ctx
            .data_mut(|d| d.insert_temp(egui::Id::new("analyze-scroll"), y));
        h.run_steps(3);
    };
    // The graphs lie low on the tab, the speed's at the window's foot or
    // under it: scrolled to the middle of what is in sight before it is
    // pointed at, so the pointer lands on it and not past the panel.
    let into_view = |h: &mut Harness<'_, App>, title: &str| {
        let seen = |h: &Harness<'_, App>| {
            h.ctx
                .data(|d| d.get_temp::<(egui::Rect, f32)>(egui::Id::new("analyze-view")))
                .unwrap()
        };
        let (view, top) = seen(h);
        let r = plot(h, title);
        println!("{title} graph at {r:?}, the tab in sight {view:?}");
        scroll(
            h,
            (view.top() - top + r.center().y - view.center().y).max(0.0),
        );
        let (view, _) = seen(h);
        let r = plot(h, title);
        assert!(
            view.contains(r.left_center()) && view.contains(r.right_center()),
            "{title}: {r:?} out of {view:?}"
        );
        r
    };
    let speed = into_view(&mut h, "speed");
    let at = |r: egui::Rect, share: f32| egui::pos2(r.left() + share * r.width(), r.center().y);
    let within = |h: &mut Harness<'_, App>, share: f64, what: &str| {
        let (want, got) = h.state_mut().analyze_times_for_snapshot(share).unwrap();
        println!("{what}: playhead at {got:.1} s, {want:.1} s under the pointer");
        // A pixel's time either way.
        let pixel =
            h.state_mut().analyze_times_for_snapshot(1.0).unwrap().0 / f64::from(speed.width());
        assert!(
            (got - want).abs() <= 1.5 * pixel,
            "{what}: {got} against {want}"
        );
    };
    h.drag_at(at(speed, 0.25));
    h.step();
    h.drop_at(at(speed, 0.25));
    h.run_steps(2);
    within(&mut h, 0.25, "clicked");
    h.drag_at(at(speed, 0.3));
    h.step();
    h.hover_at(at(speed, 0.45));
    h.step();
    h.hover_at(at(speed, 0.6));
    h.step();
    within(&mut h, 0.6, "dragged");
    h.drop_at(at(speed, 0.6));
    h.run_steps(2);

    // The pointer over the chip's graph.
    let chip = plot(&h, "chip per tooth");
    h.hover_at(at(chip, 0.4));
    h.run_steps(3);
    catch_up(&mut h, 60);
    shoot(&mut h, "analyze_pointer");
    scroll(&mut h, 0.0);

    // On a light palette.
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    camcraft_ui::theme::set_palette(&ctx, light);
    h.hover_at(egui::pos2(5.0, 5.0));
    h.run_steps(3);
    shoot(&mut h, "analyze_light");
    camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);

    // At the app's least width.
    h.set_size(egui::vec2(820.0, 520.0));
    h.run_steps(4);
    shoot(&mut h, "analyze_least_width");
    h.set_size(egui::vec2(1400.0, 1250.0));
    h.run_steps(3);

    // The lower part of the column beside the graphs: the time by chip and
    // the flags; the graphs scrolled to their foot.
    scroll(&mut h, 100_000.0);
    scroll_side(&mut h, 100_000.0);
    shoot(&mut h, "analyze_lower");
    scroll(&mut h, 0.0);
    // Whether the path makes sense, under the figures.
    scroll_side(&mut h, 420.0);
    shoot(&mut h, "analyze_sense");
    // A note's show me: the playhead goes to its move.
    let before = h.state_mut().playhead_for_snapshot().unwrap().0;
    assert!(
        h.query_all_by_label("show me").next().is_some(),
        "no note at a move to show"
    );
    click_beside(&mut h, "show me");
    catch_up(&mut h, 60);
    let after = h.state_mut().playhead_for_snapshot().unwrap().0;
    println!("show me: playhead from {before:?} to {after:?}");
    assert_ne!(before, after, "show me moves the playhead");
    shoot(&mut h, "analyze_show_me");
    scroll_side(&mut h, 0.0);

    // In inches.
    h.state_mut()
        .measure_for_snapshot(camcraft_ui::measure::Measure::Imperial);
    h.run_steps(3);
    shoot(&mut h, "analyze_imperial");
    h.state_mut()
        .measure_for_snapshot(camcraft_ui::measure::Measure::Metric);
}

/// The example opened, its finishing ball given `diameter`, run, and the
/// Analyze tab open on the whole setup, the playhead in operation `op`: a
/// harness of its own, as a run made again in one already drawing the
/// material outlasts the renderer's wait.
fn analyze_harness(name: &str, finish: f64, op: usize) -> Harness<'static, App> {
    use crate::document::Selection;
    let path = rail_jig_chips(&output_dir().join(name));
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.job.tools.get_mut("finish-6-ball").unwrap().diameter = finish;
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().playback_for_snapshot(false);
    h.state_mut()
        .select_for_snapshot(Selection::Setup("top".into()));
    h.state_mut().analyze_for_snapshot(&ctx);
    h.state_mut().set_view_for_snapshot(op, 0.3, u32::MAX);
    catch_up(&mut h, 60);
    let _ = h.render();
    h
}

/// Scroll the graphs in the dock opened to `y` points down.
fn scroll_analyze(h: &mut Harness<'_, App>, y: f32) {
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("analyze-scroll"), y));
    h.run_steps(3);
}

/// Scroll the column beside the graphs, what is at the playhead, what is
/// read, the figures, the time by chip and the flags, to `y` points down.
fn scroll_side(h: &mut Harness<'_, App>, y: f32) {
    h.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new("analyze-side-scroll"), y));
    h.run_steps(3);
}

/// Scroll the column beside the graphs to the first thing labelled `label`
/// in it, into the middle of what is in sight, and click it: a click lands
/// only on what is in sight.
fn click_beside(h: &mut Harness<'_, App>, label: &str) {
    let r = h.get_all_by_label(label).next().unwrap().rect();
    let (view, top) = h
        .ctx
        .data(|d| d.get_temp::<(egui::Rect, f32)>(egui::Id::new("analyze-side-view")))
        .expect("the column beside the graphs is drawn");
    scroll_side(
        h,
        (view.top() - top + r.center().y - view.center().y).max(0.0),
    );
    let r = h.get_all_by_label(label).next().unwrap().rect();
    let (view, _) = h
        .ctx
        .data(|d| d.get_temp::<(egui::Rect, f32)>(egui::Id::new("analyze-side-view")))
        .unwrap();
    assert!(view.contains(r.center()), "{label}: {r:?} out of {view:?}");
    h.get_all_by_label(label).next().unwrap().click();
    h.run_steps(3);
}

/// Two bits, two windows: the example's finishing ball an eighth of an inch.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn analyze_two_bits() {
    let mut h = analyze_harness("analyze-two-bits", 3.175, 1);
    shoot(&mut h, "analyze_two_bits");
    scroll_side(&mut h, 100_000.0);
    shoot(&mut h, "analyze_two_bits_lower");
}

/// Two cuts side by side: the example's roughing kept, its stepover
/// changed and the setup made again, kept against now, dark and light and
/// at the app's least width, with what a frame costs; then dropped, and its
/// two operations side by side.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn analyze_compare() {
    use crate::document::Selection;
    let mut h = analyze_harness("analyze-compare", 6.0, 0);
    let ctx = h.ctx.clone();
    h.state_mut()
        .select_for_snapshot(Selection::Operation("top".into(), 0));
    h.run_steps(3);
    click_beside(&mut h, "keep to compare");
    assert!(h.state_mut().doc_for_snapshot().unwrap().kept.is_some());
    // The stepover from 3 mm to 2.5, made again.
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.job.setups[0].operations[0].passes.stepover = 2.5;
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    assert!(
        h.state_mut().doc_for_snapshot().unwrap().kept.is_some(),
        "a kept reading outlives a run made again"
    );
    h.state_mut().analyze_for_snapshot(&ctx);
    h.state_mut().set_view_for_snapshot(0, 0.3, u32::MAX);
    catch_up(&mut h, 60);
    // The material drawn again after the run outlasts the renderer's wait
    // a while: drawn until it does not.
    for _ in 0..6 {
        if h.render().is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_secs(3));
        h.step();
    }
    let frames = |h: &mut Harness<'_, App>| {
        h.run_steps(3);
        let start = Instant::now();
        for _ in 0..40 {
            h.step();
        }
        start.elapsed().as_secs_f64() * 1000.0 / 40.0
    };
    println!("a frame with a reading kept: {:.2} ms", frames(&mut h));
    shoot(&mut h, "analyze_kept");
    scroll_analyze(&mut h, 700.0);
    shoot(&mut h, "analyze_kept_graphs");
    scroll_side(&mut h, 100_000.0);
    shoot(&mut h, "analyze_kept_lower");
    scroll_analyze(&mut h, 0.0);
    scroll_side(&mut h, 0.0);

    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    camcraft_ui::theme::set_palette(&ctx, light);
    h.run_steps(3);
    shoot(&mut h, "analyze_kept_light");
    scroll_analyze(&mut h, 700.0);
    shoot(&mut h, "analyze_kept_graphs_light");
    scroll_analyze(&mut h, 0.0);
    camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);

    h.set_size(egui::vec2(820.0, 520.0));
    h.run_steps(4);
    shoot(&mut h, "analyze_kept_least_width");
    h.set_size(egui::vec2(1400.0, 1250.0));
    h.run_steps(3);

    // Dropped; then the two operations side by side.
    click_beside(&mut h, "drop");
    assert!(h.state_mut().doc_for_snapshot().unwrap().kept.is_none());
    // The same, with nothing kept: what keeping costs a frame.
    println!("a frame with nothing kept: {:.2} ms", frames(&mut h));
    h.state_mut()
        .select_for_snapshot(Selection::Setup("top".into()));
    h.run_steps(3);
    click_beside(&mut h, "side by side");
    scroll_side(&mut h, 0.0);
    shoot(&mut h, "analyze_side_by_side");
    scroll_analyze(&mut h, 700.0);
    shoot(&mut h, "analyze_side_by_side_graphs");
}

/// The Analyze tab on the example, its roughing's bit not saying its flutes:
/// the chips row says whose shares it gives, and the roughing's stretch of
/// the chip graph says why it has none. A harness of its own, as a run made
/// again in one already drawing the material outlasts the renderer's wait.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn analyze_no_flutes() {
    use crate::document::Selection;
    let dir = output_dir().join("analyze-no-flutes");
    let path = rail_jig_chips(&dir);
    let job = std::fs::read_to_string(&path)
        .unwrap()
        .replace("rpm = 16000\nflutes = 1\n", "rpm = 16000\n");
    assert!(!job.contains("flutes = 1"));
    std::fs::write(&path, job).unwrap();
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().playback_for_snapshot(false);
    h.state_mut()
        .select_for_snapshot(Selection::Setup("top".into()));
    h.state_mut().analyze_for_snapshot(&ctx);
    h.state_mut().set_view_for_snapshot(0, 0.3, u32::MAX);
    catch_up(&mut h, 60);
    let _ = h.render();
    shoot(&mut h, "analyze_no_flutes");
}

/// The machine library's window, `size`, drawing `manager` once the theme's
/// fonts are in, beside the tool library `tools`.
fn machine_window(
    manager: crate::machines::MachineManager,
    size: egui::Vec2,
    tools: Option<camcraft_session::library::Folder>,
) -> Harness<'static, crate::machines::MachineManager> {
    let mut h = Harness::builder()
        .with_size(size)
        .wgpu_setup(graphics())
        .build_ui_state(
            move |ui, m: &mut crate::machines::MachineManager| {
                if ui
                    .ctx()
                    .fonts(|f| f.definitions().font_data.contains_key("plex"))
                {
                    m.ui(ui, tools.as_ref());
                }
            },
            manager,
        );
    camcraft_ui::theme::apply(&h.ctx);
    h.run_steps(3);
    h
}

/// A tool library with a folder of tools, each with an id: what a machine's
/// tool table is filled from.
fn tools_to_load() -> camcraft_session::library::Folder {
    use camcraft_job::{ToolKind, ToolSpec};
    let mut root = camcraft_session::library::Folder::default();
    let at = root.create(&[], "Shop router").unwrap();
    for (id, name, kind, diameter) in [
        ("a", "1/4 upcut", ToolKind::Flat, 6.35),
        (
            "b",
            "1/4 compression spiral, two flutes, long",
            ToolKind::Flat,
            6.35,
        ),
        ("c", "60 degree V-bit", ToolKind::Cone, 12.7),
        ("d", "1/8 ball", ToolKind::Ball, 3.175),
    ] {
        root.at_mut(&at).unwrap().tools.insert(
            name.into(),
            ToolSpec {
                id: Some(id.into()),
                kind,
                diameter,
                angle: (kind == ToolKind::Cone).then_some(60.0),
                ..ToolSpec::default()
            },
        );
    }
    root
}

/// A machine's Tools tab: its tool table filled, with a tool no longer in the
/// tool library, at the window's ordinary size and at its least; two tools
/// having swapped numbers; empty; and empty where the controller uses no tool
/// numbers.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn machine_tools() {
    use crate::machines::MachineManager;
    use camcraft_job::{Machine, TableTool};

    let library = output_dir().join("snapshot-machine-tools.toml");
    let _ = std::fs::remove_file(&library);
    let tools = tools_to_load();
    let mut router = Machine {
        post: "masso".into(),
        ..Machine::default()
    };
    for (n, (_, name, tool)) in [1, 2, 3, 12].into_iter().zip(tools.walk()) {
        router.tool_table.insert(n, TableTool::of(name, tool));
    }
    let mut gone = TableTool::of("3/8 downcut", &camcraft_job::ToolSpec::default());
    gone.id = Some("deleted".into());
    router.tool_table.insert(7, gone);

    let sizes = [
        ("", egui::vec2(1080.0, 700.0)),
        ("_narrow", egui::vec2(860.0, 500.0)),
    ];
    for (suffix, size) in sizes {
        let mut manager = MachineManager::with_library(library.clone());
        manager.show_for_snapshot("My router", router.clone());
        let mut h = machine_window(manager, size, Some(tools.clone()));
        h.get_by_label("Tools").click();
        h.run_steps(3);
        shoot(&mut h, &format!("machine_tools{suffix}"));

        let mut manager = MachineManager::with_library(library.clone());
        manager.show_for_snapshot(
            "My router",
            Machine {
                post: "masso".into(),
                ..Machine::default()
            },
        );
        let mut h = machine_window(manager, size, Some(tools.clone()));
        h.get_by_label("Tools").click();
        h.run_steps(3);
        shoot(&mut h, &format!("machine_tools_empty{suffix}"));
        h.state_mut()
            .library_edit_for_snapshot()
            .get_mut("My router")
            .unwrap()
            .post = "grbl".into();
        h.run_steps(3);
        shoot(&mut h, &format!("machine_tools_optional{suffix}"));
    }
}

/// The tool library saying where a tool is loaded, as it says it on every
/// machine whose tool table holds it or a copy of it.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn tool_library_loaded_as() {
    use camcraft_job::{Machine, TableTool};

    let dir = output_dir().join("loaded-as");
    let mut h = harness();
    h.run_steps(2);
    h.state_mut().own_libraries_for_snapshot(&dir);
    let tools = tools_to_load();
    let (_, name, tool) = tools.walk().into_iter().next().unwrap();
    let (name, tool) = (name.to_string(), tool.clone());
    h.state_mut()
        .loaded_for_snapshot(tools.clone(), |machines| {
            for (machine, n) in [("My router", 3), ("The big gantry mill in the shed", 12)] {
                let mut m = Machine {
                    post: "masso".into(),
                    ..Machine::default()
                };
                m.tool_table.insert(n, TableTool::of(name.clone(), &tool));
                machines.insert(machine.into(), m);
            }
        });
    h.run_steps(5);
    shoot(&mut h, "tool_library_loaded_as");
}

/// A machine that does not say how it moves, on its Motion tab: its rows
/// not said, on the dark palette and a light one; the kinds of machine to
/// start from, in Start from…'s menu; started from one; in inches, the rows
/// and the menu; and the menu at the window's least width. The palette is
/// the whole window's: run alone.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn machine_motion_kinds() {
    use crate::machines::MachineManager;
    use camcraft_job::Machine;

    let library = output_dir().join("snapshot-motion-kinds.toml");
    let _ = std::fs::remove_file(&library);
    let mut manager = MachineManager::with_library(library);
    manager.show_for_snapshot("my router", Machine::default());
    let wide = egui::vec2(1080.0, 720.0);
    let mut h = machine_window(manager, wide, None);
    h.get_by_label("Motion").click();
    h.run_steps(3);
    shoot(&mut h, "machine_motion_kinds");
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    camcraft_ui::theme::set_palette(&h.ctx, light);
    h.run_steps(3);
    shoot(&mut h, "machine_motion_kinds_light");
    camcraft_ui::theme::set_palette(&h.ctx, camcraft_ui::theme::Palette::CAMCRAFT);
    h.run_steps(3);

    // The kinds to compare, in the menu, the pointer on the fast gantry's.
    let kinds = camcraft_session::motion_kinds();
    let last = kinds.len() - 1;
    h.get_by_label("Start from…").click();
    h.run_steps(3);
    h.get_by_label(kinds[2].name).hover();
    // Long enough for its hover to come up.
    h.run_steps(60);
    shoot(&mut h, "machine_motion_start_from");

    // Started from the heaviest: its figures, and which kind they are.
    h.get_by_label(kinds[last].name).click();
    h.run_steps(3);
    shoot(&mut h, "machine_motion_started");
    let mut manager = h.into_state();
    assert_eq!(
        manager.library_for_snapshot()["my router"].motion,
        Some(kinds[last].motion)
    );

    // In inches: the figures started from, then the menu over rows not said.
    manager.measure = camcraft_ui::measure::Measure::Imperial;
    let mut h = machine_window(manager, wide, None);
    h.get_by_label("Motion").click();
    h.run_steps(3);
    shoot(&mut h, "machine_motion_started_imperial");
    let mut manager = h.into_state();
    if let Some(m) = manager.library_edit_for_snapshot().get_mut("my router") {
        m.motion = None;
    }
    let mut h = machine_window(manager, wide, None);
    h.get_by_label("Motion").click();
    h.run_steps(3);
    h.get_by_label("Start from…").click();
    h.run_steps(3);
    shoot(&mut h, "machine_motion_kinds_imperial");

    // The menu at the window's least width.
    let mut manager = h.into_state();
    manager.measure = camcraft_ui::measure::Measure::Metric;
    let mut h = machine_window(manager, egui::vec2(860.0, 720.0), None);
    h.get_by_label("Motion").click();
    h.run_steps(3);
    h.get_by_label("Start from…").click();
    h.run_steps(3);
    shoot(&mut h, "machine_motion_kinds_narrow");
}

/// The lego brick roughed from a block, as it plays: the material at the
/// simulator's fine pitch, with the walls the cutter leaves standing vertical.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn lego_playback() {
    let dir = output_dir().join("lego");
    std::fs::create_dir_all(&dir).unwrap();
    let model = repo("fixtures/step/lego_4x2_01.step");
    let job = format!(
        r#"version = 1
tolerance = 0.05

[tools.rough-6-flat]
kind = "flat"
diameter = 6.35
rpm = 16000

[[model]]
name = "lego"
path = '{}'

[[stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 2.0]

[[setup]]
name = "top"
models = ["lego"]
stocks = ["block"]

[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
passes = {{ stepdown = 2.0 }}
min_ring_length = 3.0
tool = "rough-6-flat"
"#,
        model.display()
    );
    let path = dir.join("lego.camcraft");
    std::fs::write(&path, job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);

    for (fraction, name) in [(0.5, "lego_half_roughed"), (1.0, "lego_roughed")] {
        h.state_mut().playback_for_snapshot(false);
        h.state_mut().set_view_for_snapshot(0, fraction, u32::MAX);
        catch_up(&mut h, 120);
        shoot(&mut h, name);
    }
    // How long a frame of the whole brick takes to draw and read back: an upper
    // bound on what drawing the material costs.
    let frame_ms = |h: &mut Harness<'_, App>| {
        let started = Instant::now();
        for _ in 0..20 {
            h.step();
            let _ = h.render();
        }
        started.elapsed().as_secs_f64() * 1e3 / 20.0
    };
    let with = frame_ms(&mut h);
    h.state_mut().setup_for_snapshot();
    let without = frame_ms(&mut h);
    h.state_mut().playback_for_snapshot(false);
    h.run_steps(3);
    println!(
        "lego frame, drawn and read back: {with:.1} ms with the material, {without:.1} ms without"
    );

    // Close in on a stud, to see the walls and the cells.
    h.state_mut()
        .focus_for_snapshot(glam::DVec3::new(20.0, 12.0, 30.0), 18.0);
    h.run_steps(3);
    shoot(&mut h, "lego_close");
}

/// The README's picture (`docs/images/app.png`): the app in a window sixteen
/// by nine, 1920 by 1080 pixels, playing a job back part-way, so the material
/// is seen half cut with the cutter in it, and under it the dock opened, the
/// graphs on the timeline's time and what the tool does at the playhead
/// beside them. Two jobs
/// are drawn, each of operations the owner has reviewed, so nothing in the
/// tree is marked untested: the made-up dish half-way through its 3D spiral,
/// smooth inside and still in terraces outside, and the clamped block
/// part-way through its roughing and its finishing, its clamps beside it. Each
/// is drawn on the design system's dark palette and again, `_light`, on
/// Catppuccin Latte, for a light page. The README shows
/// `readme_block_finish.png`, and `docs/images/app-light.png` is
/// `readme_block_finish_light.png`, both copied from `target/ui-snapshots` by
/// hand.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn readme_picture() {
    use camcraft_toolpath::path::toolpath::MoveRole;
    let dir = output_dir().join("readme");
    std::fs::create_dir_all(&dir).unwrap();
    let text = |file: &str| {
        std::fs::read_to_string(repo(file))
            .unwrap()
            .replace("\r\n", "\n")
    };
    let at = |file: &str| format!("path = '{}'", repo(file).display());
    // Flutes on the tools and a wood for the stock, so the readout says the
    // chip each tooth takes.
    let wood = "material = { kind = \"hardwood\", species = \"hard-maple\" }\n";
    let flutes = |job: String| job.replace("rpm = 18000\n", "rpm = 18000\nflutes = 2\n");

    // The dish, roughed in levels half as deep as the held job's, so the
    // terraces the spiral has not reached yet are seen.
    let dish = flutes(text("fixtures/jobs/dish.camcraft"))
        .replace("path = \"../stl/dish.stl\"", &at("fixtures/stl/dish.stl"))
        .replace(
            "margin = [6.0, 6.0, 0.0]\n",
            &format!("margin = [6.0, 6.0, 0.0]\n{wood}"),
        )
        .replace("stepdown = 6.0", "stepdown = 3.0");
    assert!(dish.contains("hard-maple") && dish.contains("stepdown = 3.0"));

    // The clamped block, faced, roughed and its walls finished by a contour.
    let block = text("fixtures/jobs/clamped.camcraft");
    let (head, rest) = block
        .split_once("[[setup.operation]]\nname = \"profile\"")
        .unwrap();
    let (_, tail) = rest.split_once("# What the machine is told").unwrap();
    let block = flutes(format!(
        "{head}[[setup.operation]]\nname = \"finish\"\nstrategy = \"contour\"\n\
         tool = \"flat-6\"\npasses = {{ stepdown = 2.0, feed = 1500.0 }}\n\
         heights = {{ clearance = {{ ref = \"stock-top\", offset = 6.0 }} }}\n\n\
         # What the machine is told{tail}"
    ))
    .replace(
        "path = \"../step/ops_block.step\"",
        &at("fixtures/step/ops_block.step"),
    )
    .replace(
        "path = \"../stl/vise-jaws.stl\"",
        &at("fixtures/stl/vise-jaws.stl"),
    )
    .replace(
        "margin = [10.0, 10.0, 2.0]\n",
        &format!("margin = [10.0, 10.0, 2.0]\n{wood}"),
    );
    assert!(block.contains("hard-maple") && block.contains("strategy = \"contour\""));

    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "catppuccin-latte")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();

    // Each job, and the pictures of it: the operation the playhead is in, how
    // far through it, and whether the toolpaths are drawn.
    type Pictures<'a> = &'a [(usize, f64, bool, &'a str)];
    let jobs: [(&str, String, Pictures<'_>); 2] = [
        (
            "dish",
            dish,
            &[
                (1, 0.45, false, "readme_dish_spiral"),
                (1, 0.45, true, "readme_dish_spiral_paths"),
                (0, 0.6, false, "readme_dish_rough"),
            ],
        ),
        (
            "block",
            block,
            &[
                (1, 0.62, false, "readme_block_rough"),
                (1, 0.62, true, "readme_block_rough_paths"),
                (2, 0.5, false, "readme_block_finish"),
            ],
        ),
    ];
    for (name, job, shots) in jobs {
        let path = dir.join(format!("{name}.camcraft"));
        std::fs::write(&path, job).unwrap();
        let mut h = harness_of(egui::vec2(1600.0, 900.0), 1.2);
        h.run_steps(2);
        let ctx = h.ctx.clone();
        h.state_mut().open_job(&ctx, path);
        settle(&mut h);
        h.state_mut().start_run(&ctx);
        settle(&mut h);
        crate::dock::set_opened(&ctx, true);
        for note in &h.state().outcome().unwrap().notes {
            println!("{name}: {note}");
        }
        for &(op, fraction, paths, shot) in shots {
            h.state_mut().playback_for_snapshot(paths);
            h.state_mut().set_view_for_snapshot(op, fraction, u32::MAX);
            // On the first move from there that cuts, so the readout says
            // what the tool is doing and not that it is in air.
            let (from, _) = h.state_mut().playhead_for_snapshot().unwrap();
            let seen = std::cell::Cell::new(0_usize);
            let cutting = |s: &camcraft_view::scene::Segment| {
                let index = seen.replace(seen.get() + 1);
                index >= from.shown
                    && usize::try_from(s.op) == Ok(op)
                    && s.role == MoveRole::Cut
                    && s.cut.chip.is_some()
            };
            if h.state_mut().stand_at_for_snapshot(cutting).is_none() {
                println!("{shot}: no cutting move from there");
            }
            catch_up(&mut h, 120);
            shoot(&mut h, shot);
            // The same again on the light palette, for a light page.
            camcraft_ui::theme::set_palette(&ctx, light);
            h.run_steps(3);
            shoot(&mut h, &format!("{shot}_light"));
            camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
            h.run_steps(3);
        }
    }
}

/// The lego brick in a block well past it, roughed only in a channel round its
/// silhouette: the Geometry tab with the boundary, the tool's centre's limit and
/// the hatched channel in the view, then the brick roughed with the block around
/// the channel left standing.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn lego_silhouette_boundary() {
    use crate::document::Selection;
    let dir = output_dir().join("lego-boundary");
    std::fs::create_dir_all(&dir).unwrap();
    let model = repo("fixtures/step/lego_4x2_01.step");
    let job = format!(
        r#"version = 1
tolerance = 0.05

[tools.rough-6-flat]
kind = "flat"
diameter = 6.35
rpm = 16000

[[model]]
name = "lego"
path = '{}'

[[stock]]
name = "block"
kind = "around-models"
margin = [20.0, 20.0, 2.0]

[[setup]]
name = "top"
models = ["lego"]
stocks = ["block"]

[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
passes = {{ stepdown = 2.0 }}
min_ring_length = 3.0
tool = "rough-6-flat"
boundary = {{ kind = "silhouette", containment = "outside", margin = 6.35 }}
"#,
        model.display()
    );
    let path = dir.join("lego-boundary.camcraft");
    std::fs::write(&path, job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 0));
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 1_usize));
    h.run_steps(4);
    shoot(&mut h, "lego_boundary_geometry");

    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().playback_for_snapshot(false);
    h.state_mut().set_view_for_snapshot(0, 1.0, u32::MAX);
    catch_up(&mut h, 120);
    shoot(&mut h, "lego_boundary_roughed");
}

/// The lego brick faced and cut out of its block with a 2D profile: the face's
/// Geometry and Passes tabs, the profile's Geometry tab with its contour in the
/// view, its Passes tab, and the brick played back to the end.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn lego_profile_and_pocket() {
    use crate::document::Selection;
    use camcraft_job::{ProfileSide, StrategySpec};
    let dir = output_dir().join("lego-2d");
    std::fs::create_dir_all(&dir).unwrap();
    let model = repo("fixtures/step/lego_4x2_01.step");
    let job = format!(
        r#"version = 1
tolerance = 0.05

[tools.eighth-flat]
kind = "flat"
diameter = 3.175
rpm = 18000

[[model]]
name = "lego"
path = '{}'

[[stock]]
name = "block"
kind = "around-models"
margin = [8.0, 8.0, 3.0]

[[setup]]
name = "top"
models = ["lego"]
stocks = ["block"]

[[setup.operation]]
name = "face"
strategy = "face"
tool = "eighth-flat"
passes = {{ stepdown = 2.0, feed = 1500.0, stepover = 3.0 }}

[[setup.operation]]
name = "cut out"
strategy = "profile"
tool = "eighth-flat"
passes = {{ stepdown = 3.0, feed = 1500.0 }}
"#,
        model.display()
    );
    let path = dir.join("lego-2d.camcraft");
    std::fs::write(&path, job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 0));
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 1_usize));
    h.run_steps(4);
    shoot(&mut h, "lego_2d_face_geometry");
    // Padded 10 mm past the right side and held back 5 mm from the front: the
    // rows show it, and the view draws what is faced.
    if let Some(doc) = h.state_mut().doc_for_snapshot()
        && let Some(o) = doc.operation_mut("top", 0)
        && let StrategySpec::Face {
            padding_right,
            padding_front,
            ..
        } = &mut o.strategy
    {
        *padding_right = 10.0;
        *padding_front = -5.0;
    }
    h.run_steps(4);
    shoot(&mut h, "lego_2d_face_padded");
    if let Some(doc) = h.state_mut().doc_for_snapshot()
        && let Some(o) = doc.operation_mut("top", 0)
        && let StrategySpec::Face {
            padding_right,
            padding_front,
            ..
        } = &mut o.strategy
    {
        *padding_right = 0.0;
        *padding_front = 0.0;
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 3_usize));
    h.run_steps(4);
    shoot(&mut h, "lego_2d_face_passes");
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 1));
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 1_usize));
    h.run_steps(4);
    shoot(&mut h, "lego_2d_profile_geometry");
    // The profile round a loop picked along the brick's bottom, from one click on
    // one of its edges.
    assert!(h.state_mut().pick_bottom_loop_for_snapshot(1));
    h.run_steps(4);
    shoot(&mut h, "lego_2d_profile_loop");
    // Choosing what side to cut redraws what the tool cuts away.
    for (side, name) in [
        (ProfileSide::Inside, "lego_2d_profile_inside"),
        (ProfileSide::On, "lego_2d_profile_on"),
    ] {
        if let Some(doc) = h.state_mut().doc_for_snapshot()
            && let Some(o) = doc.operation_mut("top", 1)
            && let StrategySpec::Profile { side: s, .. } = &mut o.strategy
        {
            *s = side;
        }
        h.run_steps(4);
        shoot(&mut h, name);
    }
    // Its heights, with the loop picked: without a Bottom it goes down to the
    // picks; then the Bottom measured from them, half a millimetre under, with
    // the list of what it can be measured from open.
    h.state_mut().picking_disarm_for_snapshot();
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 2_usize));
    h.run_steps(4);
    shoot(&mut h, "lego_2d_profile_heights_picks");
    if let Some(doc) = h.state_mut().doc_for_snapshot()
        && let Some(o) = doc.operation_mut("top", 1)
    {
        o.heights.bottom = Some(camcraft_job::Height {
            reference: camcraft_job::HeightRef::Selection,
            offset: -0.5,
        });
    }
    h.run_steps(4);
    h.get_by_value("selection").click();
    h.run_steps(4);
    shoot(&mut h, "lego_2d_profile_heights_selection");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    if let Some(doc) = h.state_mut().doc_for_snapshot()
        && let Some(o) = doc.operation_mut("top", 1)
    {
        o.heights.bottom = None;
        o.outline = camcraft_job::Outline::Silhouette;
        o.selection.edges.clear();
        if let StrategySpec::Profile { side, .. } = &mut o.strategy {
            *side = ProfileSide::Outside;
        }
    }
    // Held by its layout's tabs, triangular so none is plunged off.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        let layout = doc
            .job
            .setups
            .iter()
            .find(|s| s.name == "top")
            .and_then(|s| s.places.first())
            .map(|p| p.layout.clone());
        if let Some(l) = layout.and_then(|n| doc.job.layout_mut(&n)) {
            l.tabs = Some(camcraft_job::Tabs {
                shape: camcraft_job::TabShape::Triangular,
                ..Default::default()
            });
        }
        if let Some(o) = doc.operation_mut("top", 1) {
            o.linking.leads = Some(camcraft_job::Leads::default());
        }
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 3_usize));
    h.run_steps(4);
    shoot(&mut h, "lego_2d_profile_passes");
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 4_usize));
    h.run_steps(4);
    shoot(&mut h, "lego_2d_profile_entry_travel");

    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().playback_for_snapshot(false);
    h.state_mut().set_view_for_snapshot(1, 1.0, u32::MAX);
    catch_up(&mut h, 120);
    shoot(&mut h, "lego_2d_played");
    // The cut out's paths: leads on and off each ring, and the tabs ridden over.
    h.state_mut().playback_for_snapshot(true);
    h.run_steps(3);
    shoot(&mut h, "lego_2d_paths");
}

/// The view cube on the lego brick, faced and cut out: the first view, a face of
/// the cube under the pointer, then clicked to Top (orthographic, straight
/// down), to the edge between Top and Front, and to Front (orthographic again).
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn view_cube() {
    use glam::IVec3;
    let dir = output_dir().join("view-cube");
    std::fs::create_dir_all(&dir).unwrap();
    let model = repo("fixtures/step/lego_4x2_01.step");
    let job = format!(
        r#"version = 1
tolerance = 0.05

[tools.eighth-flat]
kind = "flat"
diameter = 3.175
rpm = 18000

[[model]]
name = "lego"
path = '{}'

[[stock]]
name = "block"
kind = "around-models"
margin = [8.0, 8.0, 3.0]

[[setup]]
name = "top"
models = ["lego"]
stocks = ["block"]

[[setup.operation]]
name = "rough"
strategy = "pocket-clearing"
tool = "eighth-flat"
passes = {{ stepdown = 3.0, feed = 1500.0, stepover = 1.9 }}
"#,
        model.display()
    );
    let path = dir.join("view-cube.camcraft");
    std::fs::write(&path, job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().playback_for_snapshot(false);
    h.state_mut().set_view_for_snapshot(0, 1.0, u32::MAX);
    catch_up(&mut h, 120);
    assert!(!h.state().camera_for_snapshot().orthographic());
    shoot(&mut h, "cube_first_view");

    let top = h.state().cube_point_for_snapshot(IVec3::Z).unwrap();
    h.hover_at(top);
    h.run_steps(2);
    shoot(&mut h, "cube_hover_top");

    let click = |h: &mut Harness<'_, App>, region: IVec3| {
        let at = h.state().cube_point_for_snapshot(region).unwrap();
        h.hover_at(at);
        h.step();
        h.drag_at(at);
        h.step();
        h.drop_at(at);
        // Long enough for the turn to arrive.
        h.run_steps(6);
    };
    click(&mut h, IVec3::Z);
    let c = h.state().camera_for_snapshot();
    assert!(c.orthographic(), "top is orthographic");
    shoot(&mut h, "cube_top");

    click(&mut h, IVec3::new(0, -1, 1));
    assert!(!h.state().camera_for_snapshot().orthographic());
    shoot(&mut h, "cube_top_front_edge");

    click(&mut h, IVec3::NEG_Y);
    assert!(h.state().camera_for_snapshot().orthographic(), "front");
    shoot(&mut h, "cube_front");

    click(&mut h, IVec3::new(1, -1, 1));
    assert!(!h.state().camera_for_snapshot().orthographic());
    shoot(&mut h, "cube_corner");
}

/// A full 5 by 12 foot sheet, 8 inches thick, with a sixteenth-inch cutter in the
/// setup: the largest stock a router here takes, at the finest pitch memory allows
/// for it, drawn as tiles. Surfaced down to the lego brick with a half-inch end
/// mill; the sixteenth has nothing to clear and only sets the pitch.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn sheet_playback() {
    let dir = output_dir().join("sheet");
    std::fs::create_dir_all(&dir).unwrap();
    let model = repo("fixtures/step/lego_4x2_01.step");
    let job = format!(
        r#"version = 1
tolerance = 0.05

[tools.half-inch]
kind = "flat"
diameter = 12.7

[tools.sixteenth]
kind = "flat"
diameter = 1.5875

[[model]]
name = "lego"
path = '{}'

[[stock]]
name = "sheet"
kind = "fixed-box"
size = [1524.0, 3658.0, 203.2]
x = {{ from = "at", coordinate = -700.0 }}
y = {{ from = "at", coordinate = -1800.0 }}
z = {{ from = "at", coordinate = -163.0 }}

[[setup]]
name = "top"
models = ["lego"]
stocks = ["sheet"]

[[setup.operation]]
name = "surface"
strategy = "pocket-clearing"
tool = "half-inch"
passes = {{ stepdown = 20.0, stepover = 6.0, feed = 5000.0 }}

[[setup.operation]]
name = "detail"
strategy = "pocket-clearing"
tool = "sixteenth"
heights = {{ top = {{ ref = "stock-top", offset = 3.0 }}, bottom = {{ ref = "stock-top", offset = 1.0 }} }}
passes = {{ stepdown = 1.0, stepover = 0.8, feed = 1500.0 }}
"#,
        model.display()
    );
    let path = dir.join("sheet.camcraft");
    std::fs::write(&path, job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    let started = Instant::now();
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    println!("sheet run: {:.1} s", started.elapsed().as_secs_f64());
    // The material is swept on one thread, through the whole of the finest
    // grid there is: alone on this PC it caught up in about three times as
    // long as the run took (124 s after 39 s, 2026-12-10), and as much slower
    // again as the run where other jobs share the processor. So it is given
    // eight runs' time, and five minutes at least: a material that never
    // catches up still fails, and a busy machine does not.
    let limit = started.elapsed().as_secs().saturating_mul(8).max(300);

    for (fraction, name) in [(0.4, "sheet_part_surfaced"), (1.0, "sheet_surfaced")] {
        h.state_mut().playback_for_snapshot(false);
        h.state_mut().set_view_for_snapshot(0, fraction, u32::MAX);
        let started = Instant::now();
        catch_up(&mut h, limit);
        println!(
            "{name}: caught up in {:.1} s",
            started.elapsed().as_secs_f64()
        );
        shoot(&mut h, name);
    }
    let frame = |h: &mut Harness<'_, App>| {
        let started = Instant::now();
        for _ in 0..10 {
            h.step();
            let _ = h.render();
        }
        started.elapsed().as_secs_f64() * 1e3 / 10.0
    };
    println!("sheet frame, drawn and read back: {:.1} ms", frame(&mut h));
    // In close on the brick, where the tiles meet nothing but material.
    h.state_mut()
        .focus_for_snapshot(glam::DVec3::new(0.0, 0.0, 40.0), 120.0);
    h.run_steps(3);
    shoot(&mut h, "sheet_close");
    // The whole sheet: eighteen tiles, and no seams between them.
    h.state_mut()
        .focus_for_snapshot(glam::DVec3::new(62.0, 29.0, 0.0), 2600.0);
    h.run_steps(3);
    shoot(&mut h, "sheet_whole");
}

/// Every topic's popup laid out side by side, those with a sketch first, to
/// look over together; then a real one, shown on hovering a field itself
/// rather than its label.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn help_popups() {
    use camcraft_ui::help::{self, Topic, topics};
    use camcraft_ui::widgets;

    let fonts_loaded = |ui: &egui::Ui| {
        ui.ctx()
            .fonts(|f| f.definitions().font_data.contains_key("plex"))
    };
    let all: Vec<&Topic> = [
        topics::feeds::ALL,
        topics::geometry::ALL,
        topics::heights::ALL,
        topics::passes::ALL,
        topics::entry_travel::ALL,
        topics::library::ALL,
        topics::stock::ALL,
        topics::setup::ALL,
        topics::model::ALL,
        topics::app::ALL,
    ]
    .concat();
    let (drawn, told): (Vec<&Topic>, Vec<&Topic>) =
        all.into_iter().partition(|t| t.figure.is_some());
    let pages = drawn
        .chunks(16)
        .map(|c| (4, c))
        .chain(told.chunks(40).map(|c| (4, c)));
    for (page, (columns, chunk)) in pages.enumerate() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(1240.0, 1500.0))
            .wgpu_setup(graphics())
            .build_ui(|ui| {
                if !fonts_loaded(ui) {
                    return;
                }
                egui::Grid::new("popups")
                    .spacing([12.0, 12.0])
                    .show(ui, |ui| {
                        for (i, t) in chunk.iter().enumerate() {
                            ui.vertical(|ui| help::show_in_place(ui, t));
                            if (i + 1) % columns == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });
        camcraft_ui::theme::apply(&h.ctx);
        h.run_steps(3);
        match h.render() {
            Ok(image) => {
                let path = output_dir().join(format!("help-popups-{page}.png"));
                image.save(&path).unwrap();
                println!("wrote {}", path.display());
            }
            Err(err) => println!("skipped help popups: could not render ({err})"),
        }
    }

    // A form's field, hovered over the field rather than its label.
    struct Form {
        stepover: f64,
        stepdown: f64,
        field: egui::Rect,
    }
    let mut h = Harness::builder()
        .with_size(egui::vec2(560.0, 420.0))
        .wgpu_setup(graphics())
        .build_ui_state(
            |ui, f: &mut Form| {
                if !fonts_loaded(ui) {
                    return;
                }
                ui.add_space(24.0);
                widgets::form(ui, "help-form", |ui| {
                    widgets::row(ui, &topics::passes::STEPOVER, |ui| {
                        f.field = ui.add(camcraft_ui::field::number(&mut f.stepover)).rect;
                    });
                    widgets::row(ui, &topics::passes::STEPDOWN, |ui| {
                        ui.add(camcraft_ui::field::number(&mut f.stepdown));
                    });
                });
            },
            Form {
                stepover: 3.0,
                stepdown: 2.0,
                field: egui::Rect::NOTHING,
            },
        );
    camcraft_ui::theme::apply(&h.ctx);
    h.run_steps(3);
    let at = h.state().field.center();
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    h.run_steps(90);
    match h.render() {
        Ok(image) => {
            let path = output_dir().join("help-hover-field.png");
            image.save(&path).unwrap();
            println!("wrote {}", path.display());
        }
        Err(err) => println!("skipped help hover: could not render ({err})"),
    }
}

/// A number field in every state it has, down a form, on camcraft's palette,
/// a light one and three more: at rest, under the pointer, typed into,
/// partly selected, differing from its default, with a formula, refused, out
/// of range, not given and disabled; and a box the keyboard was moved to
/// with Tab, ringed. Three pictures a palette: the pointer over one field
/// and the keyboard on the box; the keyboard in a field, all of it
/// selected; and part of it selected.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn field_states() {
    use camcraft_ui::help::topics::passes::STEPOVER;
    use camcraft_ui::{field, typed, widgets};

    #[derive(Default)]
    struct Form {
        values: [f64; 9],
        absent: Option<f64>,
        boxed: bool,
        /// Where each field was drawn, by its row's name.
        at: Vec<(&'static str, egui::Rect)>,
    }
    let fonts_loaded = |ui: &egui::Ui| {
        ui.ctx()
            .fonts(|f| f.definitions().font_data.contains_key("plex"))
    };
    let start = || Form {
        values: [6.35, 12.5, 3.175, 25.4, 0.6, 2.0, 30.0, 150.0, 4.0],
        ..Form::default()
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(560.0, 470.0))
        .wgpu_setup(graphics())
        .build_ui_state(
            move |ui, f: &mut Form| {
                if !fonts_loaded(ui) {
                    return;
                }
                f.at.clear();
                ui.add_space(12.0);
                let m = camcraft_ui::measure::Measure::Metric;
                widgets::form(ui, "field-states", |ui| {
                    let [
                        rest,
                        hover,
                        typed_into,
                        partly,
                        differs,
                        formula,
                        refused,
                        out,
                        disabled,
                    ] = &mut f.values;
                    let row = |ui: &mut egui::Ui,
                               name: &'static str,
                               changed: bool,
                               v: &mut f64,
                               at: &mut Vec<_>| {
                        widgets::setting_row(ui, name, &STEPOVER, changed, |ui| {
                            let r = ui.add(
                                m.field(v, camcraft_job::quantity::Quantity::Length)
                                    .at_least(0.0)
                                    .at_most(100.0),
                            );
                            at.push((name, r.rect));
                        });
                    };
                    row(ui, "at rest", false, rest, &mut f.at);
                    row(ui, "hovered", false, hover, &mut f.at);
                    row(ui, "typed into", false, typed_into, &mut f.at);
                    widgets::setting_row(ui, "keyboard", &STEPOVER, false, |ui| {
                        choice::toggle(ui, &mut f.boxed, "a box");
                    });
                    row(ui, "partly selected", false, partly, &mut f.at);
                    row(ui, "differs", true, differs, &mut f.at);
                    widgets::setting_row(ui, "formula", &STEPOVER, false, |ui| {
                        let form = camcraft_ui::field::formula::for_tests(
                            &[("stepover", "stock_height / 2")],
                            &[],
                            &[("stock_height", "38.1 mm")],
                        );
                        let opens = typed::Opens {
                            key: Some(egui::Id::new("field-states formula")),
                            lines: false,
                            setting: Some("stepover".into()),
                            form: Some(std::rc::Rc::new(form)),
                        };
                        typed::row(opens, || {
                            ui.add(
                                m.field(formula, camcraft_job::quantity::Quantity::Length)
                                    .at_least(0.0)
                                    .at_most(100.0),
                            )
                        });
                    });
                    row(ui, "refused", false, refused, &mut f.at);
                    widgets::setting_row(ui, "out of range", &STEPOVER, false, |ui| {
                        ui.add(field::number(out).range(0.0..=100.0).unit("%"));
                    });
                    widgets::setting_row(ui, "not given", &STEPOVER, false, |ui| {
                        choice::optional(ui, &mut f.absent, 1.0, "not given", |ui, v| {
                            ui.add(
                                m.field(v, camcraft_job::quantity::Quantity::Length)
                                    .at_least(0.0)
                                    .at_most(100.0),
                            );
                        });
                    });
                    widgets::setting_row(ui, "disabled", &STEPOVER, false, |ui| {
                        ui.add_enabled_ui(false, |ui| {
                            ui.add(
                                m.field(disabled, camcraft_job::quantity::Quantity::Length)
                                    .at_least(0.0)
                                    .at_most(100.0),
                            );
                        });
                    });
                });
                field::paint_focus_ring(ui.ctx());
            },
            start(),
        );
    camcraft_ui::theme::apply(&h.ctx);
    h.run_steps(3);
    let centre = |h: &Harness<'_, Form>, name: &str| {
        h.state()
            .at
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, r)| r.center())
            .unwrap()
    };
    let click = |h: &mut Harness<'_, Form>, at: egui::Pos2| {
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run_steps(2);
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(2);
        }
    };
    let light = |name: &str| {
        let (_, colors) = camcraft_ui::themes::BUNDLED
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap();
        camcraft_ui::desktop::palette_of(colors, false).unwrap()
    };
    let palettes = [
        ("camcraft", camcraft_ui::theme::Palette::CAMCRAFT),
        ("catppuccin_latte", light("catppuccin-latte")),
        ("tokyo_night", light("tokyo-night")),
        ("gruvbox", light("gruvbox")),
        ("flexoki_light", light("flexoki-light")),
    ];
    for (name, palette) in palettes {
        camcraft_ui::theme::set_palette(&h.ctx, palette);
        *h.state_mut() = start();
        h.run_steps(3);
        // Refused: typed into and left, its text kept.
        let at = centre(&h, "refused");
        click(&mut h, at);
        for c in "3+".chars() {
            h.input_mut().events.push(egui::Event::Text(c.to_string()));
            h.run_steps(2);
        }
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        // The keyboard moved to the box with Tab, the pointer over a field.
        let at = centre(&h, "typed into");
        click(&mut h, at);
        h.key_press(egui::Key::Tab);
        h.run_steps(2);
        let at = centre(&h, "hovered");
        h.input_mut().events.push(egui::Event::PointerMoved(at));
        h.run_steps(3);
        shoot(&mut h, &format!("field_states_{name}"));
        // Typed into: all of it selected by the click.
        let at = centre(&h, "typed into");
        click(&mut h, at);
        h.input_mut()
            .events
            .push(egui::Event::PointerMoved(egui::pos2(540.0, 460.0)));
        h.run_steps(3);
        shoot(&mut h, &format!("field_states_{name}_typed_into"));
        // Partly selected: the last three characters.
        let at = centre(&h, "partly selected");
        click(&mut h, at);
        h.key_press(egui::Key::End);
        for _ in 0..3 {
            h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowLeft);
        }
        h.input_mut()
            .events
            .push(egui::Event::PointerMoved(egui::pos2(540.0, 460.0)));
        h.run_steps(3);
        shoot(&mut h, &format!("field_states_{name}_partly_selected"));
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
    }
    camcraft_ui::theme::set_palette(&h.ctx, camcraft_ui::theme::Palette::CAMCRAFT);
}

/// The choices, in a column as wide as the properties panel starts: a select
/// closed, and one dropped by the keyboard with the keyboard on a choice; a
/// yes, no or neither and Settings' units, each a row of choices with the
/// keyboard on it in turn; a box ticked and one not, the keyboard on one;
/// and a value left out and one given. On the default palette and a light
/// one.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn choices() {
    use camcraft_job::quantity::Quantity;
    use camcraft_ui::help::topics::{app, library, stock};
    use camcraft_ui::measure::Measure;
    use camcraft_ui::{field, widgets};

    struct Choices {
        machine: u8,
        kind: u8,
        centre_cutting: Option<bool>,
        measure: Measure,
        coolant: bool,
        probe: bool,
        left_out: Option<f64>,
        given: Option<f64>,
        /// The select the keyboard starts from.
        start: Option<egui::Id>,
    }
    let start = || Choices {
        machine: 0,
        kind: 2,
        centre_cutting: Some(true),
        measure: Measure::Metric,
        coolant: true,
        probe: false,
        left_out: None,
        given: Some(12.0),
        start: None,
    };
    let fonts_loaded = |ui: &egui::Ui| {
        ui.ctx()
            .fonts(|f| f.definitions().font_data.contains_key("plex"))
    };
    let kinds = [
        "Softwood",
        "Hardwood",
        "Plywood",
        "MDF",
        "Aluminium",
        "Mild steel",
    ];
    let machines = ["A router with a long name for its column", "Small mill"];
    let mut h = Harness::builder()
        .with_size(egui::vec2(380.0, 300.0))
        .wgpu_setup(graphics())
        .build_ui_state(
            move |ui, c: &mut Choices| {
                if !fonts_loaded(ui) {
                    return;
                }
                // The panel's ground all the way down, under the list.
                ui.set_min_size(ui.available_size());
                ui.add_space(12.0);
                let m = Measure::Metric;
                widgets::form(ui, "choices", |ui| {
                    widgets::row_as(ui, "Machine", &stock::KIND, |ui| {
                        choice::select(ui, "machine", &mut c.machine, &[0, 1], |k| {
                            machines[usize::from(*k)]
                        });
                    });
                    widgets::row_as(ui, "Material", &stock::KIND, |ui| {
                        let r = choice::select(ui, "kind", &mut c.kind, &[0, 1, 2, 3, 4, 5], |k| {
                            kinds[usize::from(*k)]
                        });
                        c.start = Some(r.id);
                    });
                    widgets::row(ui, &library::CENTRE_CUTTING, |ui| {
                        choice::segmented(ui, &mut c.centre_cutting, &choice::NOT_SURE_YES_NO);
                    });
                    widgets::row(ui, &app::UNITS, |ui| {
                        let units = Measure::ALL.map(|m| (m, m.name()));
                        choice::segmented(ui, &mut c.measure, &units);
                    });
                    widgets::row_as(ui, "Coolant", &stock::KIND, |ui| {
                        choice::toggle(ui, &mut c.coolant, "flood the cut");
                    });
                    widgets::row_as(ui, "Probe", &stock::KIND, |ui| {
                        choice::toggle(ui, &mut c.probe, "touch off each tool");
                    });
                    widgets::row_as(ui, "Left out", &stock::KIND, |ui| {
                        choice::optional(ui, &mut c.left_out, 6.0, "as the tool's", |ui, v| {
                            ui.add(m.field(v, Quantity::Length).at_least(0.0));
                        });
                    });
                    widgets::row_as(ui, "Given", &stock::KIND, |ui| {
                        choice::optional(ui, &mut c.given, 6.0, "as the tool's", |ui, v| {
                            ui.add(m.field(v, Quantity::Length).at_least(0.0));
                        });
                    });
                });
                field::paint_focus_ring(ui.ctx());
            },
            start(),
        );
    camcraft_ui::theme::apply(&h.ctx);
    h.run_steps(3);
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "catppuccin-latte")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    // The keyboard on the material's select, then `tabs` Tabs on.
    let keyboard_to = |h: &mut Harness<'_, Choices>, tabs: usize| {
        let at = h.state().start.unwrap();
        h.ctx.memory_mut(|m| m.request_focus(at));
        h.run_steps(2);
        for _ in 0..tabs {
            h.key_press(egui::Key::Tab);
            h.run_steps(2);
        }
        h.run_steps(2);
    };
    for (name, palette) in [
        ("camcraft", camcraft_ui::theme::Palette::CAMCRAFT),
        ("catppuccin_latte", light),
    ] {
        camcraft_ui::theme::set_palette(&h.ctx, palette);
        *h.state_mut() = start();
        h.run_steps(3);
        // Dropped by the keyboard, the keyboard moved down one.
        keyboard_to(&mut h, 0);
        h.key_press(egui::Key::Space);
        h.run_steps(3);
        h.key_press(egui::Key::ArrowDown);
        h.run_steps(3);
        shoot(&mut h, &format!("choices_select_open_{name}"));
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        // The yes, no or neither; the units; the box ticked.
        for (tabs, what) in [(1, "yes_no"), (2, "units"), (3, "box")] {
            keyboard_to(&mut h, tabs);
            shoot(&mut h, &format!("choices_{what}_{name}"));
        }
    }
}

/// The operation panel on each of its tabs, in millimetres and in inches: the
/// fields of every section, and of every tab, in one column.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn operation_panel_on_each_tab() {
    use crate::document::Selection;
    let mut h = harness_of(egui::vec2(1400.0, 1000.0), 1.0);
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    for unit in [camcraft_job::LengthUnit::Mm, camcraft_job::LengthUnit::Inch] {
        if let Some(doc) = h.state_mut().doc_for_snapshot() {
            doc.change_unit(unit).unwrap();
            doc.select(Selection::Operation("top".into(), 0));
        }
        h.run_steps(4);
        for tab in ["Tool", "Geometry", "Heights", "Passes", "Entry & travel"] {
            h.get_by(|n| {
                n.role() == egui::accesskit::Role::Tab && n.label().as_deref() == Some(tab)
            })
            .click();
            h.run_steps(4);
            let name = tab.to_lowercase().replace(" & ", "_");
            shoot(
                &mut h,
                &format!("panel_operation_{unit:?}_{name}").to_lowercase(),
            );
        }
    }
}

/// The Settings window on its own, close up, dark and light: as it opens,
/// every setting at its default and no shared folder; then with every one
/// changed, so each row ends in its ↺, and a shared folder there; then with
/// one that cannot be reached, said in the warning colour.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn settings_window() {
    use std::path::PathBuf;

    use crate::settings::Settings;
    use crate::shared::Shared;
    use camcraft_ui::measure::Measure;
    use camcraft_ui::theme::Palette;
    use camcraft_ui::themes::{BUNDLED, Choice};

    let folder = PathBuf::from(if cfg!(windows) {
        r"S:\Sync\camcraft"
    } else {
        "/mnt/sync/camcraft"
    });
    let changed = Settings {
        measure: Measure::Imperial,
        decimals: crate::settings::Decimals { mm: 2, inch: 4 },
        drag: false,
        generate: false,
        theme: Choice::Bundled(BUNDLED[0].0.to_owned()),
        shared_folder: Some(folder.clone()),
        ..Settings::default()
    };
    let gone = Settings {
        shared_folder: Some(folder.clone()),
        ..Settings::default()
    };
    let (_, latte) = BUNDLED
        .iter()
        .find(|(n, _)| *n == "catppuccin-latte")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(latte, false).unwrap();
    for (name, settings, there) in [
        ("settings_window", Settings::default(), true),
        ("settings_window_changed", changed, true),
        ("settings_window_unreached", gone, false),
    ] {
        for (shade, palette) in [("", Palette::CAMCRAFT), ("_light", light)] {
            let shared = Shared::for_snapshot(settings.shared_folder.clone(), there);
            let mut h = Harness::builder()
                .with_size(egui::vec2(620.0, 640.0))
                .wgpu_setup(graphics())
                .build_ui_state(
                    {
                        // The fonts it uses take a frame to arrive.
                        let mut fonts = false;
                        move |ui, s: &mut Settings| {
                            if !fonts {
                                camcraft_ui::theme::apply(ui.ctx());
                                camcraft_ui::theme::set_palette(ui.ctx(), palette);
                                fonts = true;
                                return;
                            }
                            let mut open = true;
                            s.show(ui.ctx(), &mut open, &shared, ui.ctx().content_rect());
                        }
                    },
                    settings.clone(),
                );
            camcraft_ui::theme::apply(&h.ctx);
            h.run_steps(4);
            let name = format!("{name}{shade}");
            match h.render() {
                Ok(image) => {
                    let path = output_dir().join(format!("{name}.png"));
                    image.save(&path).unwrap();
                    println!("wrote {}", path.display());
                }
                Err(err) => println!("skipped {name}: could not render ({err})"),
            }
        }
    }
}

/// The fine stepdown typed into in the app, a key at a time: the field keeps
/// the keyboard from key to key, as a lost one sends each key nowhere, which
/// Windows answers with its error sound.
#[test]
#[ignore = "drives the whole app; run with --features ui-snapshots"]
fn the_fine_stepdown_keeps_the_keyboard_in_the_app() {
    use crate::document::Selection;
    use egui_kittest::kittest::Queryable as _;
    let dir = output_dir().join("fine-stepdown");
    std::fs::create_dir_all(&dir).unwrap();
    let model = repo("fixtures/step/lego_4x2_01.step");
    let job = format!(
        r#"version = 1
tolerance = 0.05

[tools.flat]
kind = "flat"
diameter = 6.35

[[model]]
name = "lego"
path = '{}'

[[stock]]
name = "block"
kind = "around-models"
margin = [8.0, 8.0, 3.0]

[[setup]]
name = "top"
models = ["lego"]
stocks = ["block"]

[[setup.operation]]
name = "rough"
strategy = "adaptive"
tool = "flat"
passes = {{ stepdown = 12.7, fine_stepdown = 3.25 }}
"#,
        model.display()
    );
    let path = dir.join("fine.camcraft");
    std::fs::write(&path, job).unwrap();
    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 0));
    }
    // The Passes tab.
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("operation-tab"), 3_usize));
    h.run_steps(4);
    h.get_all_by_role(egui::accesskit::Role::SpinButton)
        .find(|n| n.value().is_some_and(|v| v.starts_with("3.25")))
        .expect("the fine stepdown's field")
        .click();
    h.run_steps(2);
    for c in "2.54".chars() {
        let focused = h
            .get_all_by_role(egui::accesskit::Role::SpinButton)
            .filter(|n| n.is_focused())
            .count();
        assert_eq!(focused, 1, "the keyboard was lost before {c:?}");
        h.get_all_by_role(egui::accesskit::Role::SpinButton)
            .find(|n| n.is_focused())
            .unwrap()
            .type_text(&c.to_string());
        h.run_steps(2);
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert_eq!(
        doc.job.setups[0].operations[0].passes.fine_stepdown,
        Some(2.54)
    );
}

/// The example opened with generating by itself on, as a person has it: it
/// generates as soon as its models load, the tree and the operation's panel
/// saying how far each operation has got, and each operation drawn as soon as
/// it is made; then a change to the finish generates the finish again alone,
/// the roughing kept as it was.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn generating_as_it_goes() {
    use crate::document::Selection;
    let mut h = harness();
    h.state_mut().generate_by_itself_for_snapshot(true);
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    // Opened on the worker: the finish selected once it is.
    let deadline = Instant::now() + Duration::from_secs(60);
    while h.state_mut().doc_for_snapshot().is_none() {
        assert!(Instant::now() < deadline, "the job never opened");
        std::thread::sleep(Duration::from_millis(20));
        h.step();
    }
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Operation("top".into(), 1));
        doc.active = Some("top".into());
    }
    // Under way, and then with the roughing made but the finish not.
    let deadline = Instant::now() + Duration::from_secs(600);
    let (mut started, mut part_way) = (false, false);
    loop {
        h.step();
        let made = h
            .state()
            .outcome()
            .map(|r| (r.finished, r.result.operations.len()));
        let busy = h.state().busy().is_some();
        let generating = h.state().generating_for_snapshot();
        if generating && made.is_none() && !started {
            // A moment in, so how far it has got shows.
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(50));
                h.step();
            }
            shoot(&mut h, "generating_started");
            started = true;
        }
        if let Some((false, n)) = made
            && n >= 1
            && !part_way
        {
            h.run_steps(2);
            shoot(&mut h, "generating_part_way");
            part_way = true;
        }
        if matches!(made, Some((true, _))) && !busy {
            break;
        }
        assert!(Instant::now() < deadline, "it never finished generating");
        std::thread::sleep(Duration::from_millis(30));
    }
    h.run_steps(3);
    shoot(&mut h, "generated_by_itself");

    // The finish changed: it alone is generated again, once editing settles.
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.job.setups[0].operations[1].passes.stepover *= 1.5;
    }
    let deadline = Instant::now() + Duration::from_secs(600);
    let mut shot = false;
    loop {
        h.step();
        let busy = h.state().busy().is_some();
        if busy && !shot {
            // Past the moment before the dock's bars appear.
            for _ in 0..16 {
                std::thread::sleep(Duration::from_millis(50));
                h.step();
            }
            shoot(&mut h, "regenerating_the_finish");
            shot = true;
        }
        if shot && !busy {
            break;
        }
        assert!(Instant::now() < deadline, "it never generated the change");
        std::thread::sleep(Duration::from_millis(30));
    }
    let kept = h.state().outcome().map(|r| r.result.operations[0].made);
    assert_eq!(
        kept,
        Some(camcraft_engine::run::Made::Kept),
        "the roughing kept"
    );
    h.run_steps(3);
    shoot(&mut h, "regenerated_the_finish");
}

/// The left column's tree, the whole column ([decision 0093], stage 4): a
/// job of one setup, and one of five with three NC programs, in a window as
/// small as the app lets it be and in one the size it opens at, the dock
/// under it all.
///
/// [decision 0093]: ../../../docs/decisions/0093-what-is-shown.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn tree_panel() {
    use camcraft_job::{JobMachine, Program};

    let dir = output_dir().join("tree-panel");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/sled_base.step").display().to_string();
    let small = dir.join("small.camcraft");
    camcraft_session::write_job(&small, &job).unwrap();
    let top = job.setups[0].clone();
    for n in 2..=5 {
        let mut s = top.clone();
        s.name = format!("side {n}");
        job.setups.push(s);
    }
    for (name, post) in [("avid", "centroid-avid"), ("grbl", "grbl")] {
        job.machines.push(JobMachine {
            programs: ["top", "side 2"]
                .map(|s| Program {
                    folder: Some(name.into()),
                    ..Program::new(s)
                })
                .into(),
            ..JobMachine::new(name, camcraft_job::Machine::posting(post))
        });
    }
    let large = dir.join("large.camcraft");
    camcraft_session::write_job(&large, &job).unwrap();

    for (size, window) in [
        (egui::vec2(820.0, 520.0), "least"),
        (egui::vec2(1280.0, 820.0), "opening"),
    ] {
        for (path, which) in [(&small, "small"), (&large, "large")] {
            crate::leave_a_core_for_the_window();
            let mut h = Harness::builder()
                .with_size(size)
                .wgpu_setup(graphics())
                .build_eframe(|cc| App::new(cc));
            h.state_mut().generate_by_itself_for_snapshot(false);
            h.state_mut()
                .own_libraries_for_snapshot(&output_dir().join("libraries"));
            h.run_steps(2);
            let ctx = h.ctx.clone();
            h.state_mut().open_job(&ctx, path.clone());
            settle(&mut h);
            h.run_steps(4);
            shoot(&mut h, &format!("tree_{which}_job_{window}_window"));
        }
    }
}

/// Generating laid over the foot of the view ([decision 0103]), on a job
/// whose second setup starts from what its first left: at rest; one setup
/// generating; both, the second waiting its turn; the overlay lingering at
/// full once the top is generated; a run that failed, its words in the
/// dock's line; and one stopped. Then, with Simulate on, the top generated
/// again with its last run's material kept. Each at the size the app opens
/// at and at the least it lets it be, dark and light, no text in the dock
/// or the overlay over another. Through all of it the dock keeps its
/// rectangle, and Generate's place, where Stop shows, keeps its own.
///
/// [decision 0103]: ../../../docs/decisions/0103-generating-over-the-view.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn generating_over_the_view() {
    use crate::document::Selection;

    let dir = output_dir().join("generating-over-the-view");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/sled_base.step").display().to_string();
    let mut second = job.setups[0].clone();
    second.name = "second".into();
    second.starts_from = Some("top".into());
    job.setups.push(second);
    job.validate().unwrap();
    let path = dir.join("two-setups.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    // Each frame a moment apart, as the window's are while it generates.
    let wait = |h: &mut Harness<'_, App>, steps: usize| {
        for _ in 0..steps {
            std::thread::sleep(Duration::from_millis(50));
            h.step();
        }
    };
    let both = |h: &mut Harness<'_, App>, name: &str| {
        shoot(h, name);
        dock_text_apart(h, name);
        overlay_text_apart(h, name);
        camcraft_ui::theme::set_palette(&h.ctx.clone(), light);
        h.run_steps(2);
        shoot(h, &format!("{name}_light"));
        camcraft_ui::theme::set_palette(&h.ctx.clone(), camcraft_ui::theme::Palette::CAMCRAFT);
        h.run_steps(2);
    };
    // The dock's rectangle, and the place Generate and Stop share.
    let rects = |h: &Harness<'_, App>| {
        let get = |id: &str| {
            h.ctx
                .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(id)))
                .unwrap_or_else(|| panic!("no {id}"))
        };
        (get("dock-rect"), get("dock-slot"))
    };
    let same = |h: &Harness<'_, App>, at_rest: (egui::Rect, egui::Rect), when: &str| {
        let now = rects(h);
        assert_eq!(now, at_rest, "{when}: the dock or its Generate place moved");
        println!(
            "{when}: dock {:?}, Generate's place {:?}, as at rest",
            now.0, now.1
        );
    };
    let stop = |h: &mut Harness<'_, App>, label: &str| {
        h.get_by(|n| {
            n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(label)
        })
        .click();
        h.run_steps(3);
        // The worker winds down what it had begun.
        let deadline = Instant::now() + Duration::from_secs(120);
        while h.state().busy().is_some() {
            assert!(Instant::now() < deadline, "it never stopped");
            wait(h, 1);
        }
        assert!(!h.state().generating_any_for_snapshot(), "{label} stops it");
    };
    // Until the worker is idle, a moment apart.
    let finish = |h: &mut Harness<'_, App>| {
        let deadline = Instant::now() + Duration::from_secs(600);
        while h.state().busy().is_some() || h.state().generating_any_for_snapshot() {
            assert!(Instant::now() < deadline, "it never finished generating");
            std::thread::sleep(Duration::from_millis(20));
            h.step();
        }
    };
    let open = |size: egui::Vec2| {
        let mut h = harness_of(size, 1.0);
        let ctx = h.ctx.clone();
        h.state_mut().open_job(&ctx, path.clone());
        settle(&mut h);
        h.state_mut()
            .select_for_snapshot(Selection::Setup("top".into()));
        h.state_mut().doc_for_snapshot().unwrap().active = Some("top".into());
        h.run_steps(3);
        h
    };

    for (size, window) in [
        (egui::vec2(1280.0, 820.0), ""),
        (egui::vec2(820.0, 520.0), "_least"),
    ] {
        let mut h = open(size);
        let ctx = h.ctx.clone();
        both(&mut h, &format!("generating_at_rest{window}"));
        let at_rest = rects(&h);

        // One setup: the overlay over the view, Stop in Generate's place.
        h.state_mut().start_run(&ctx);
        wait(&mut h, 24);
        assert!(
            h.state().generating_any_for_snapshot(),
            "generated before it could be seen"
        );
        same(&h, at_rest, "generating one");
        both(&mut h, &format!("generating_one{window}"));
        stop(&mut h, "Stop");
        h.run_steps(3);
        same(&h, at_rest, "stopped");
        both(&mut h, &format!("generating_stopped{window}"));

        // Both, the second waiting for the first: a row for each.
        h.state_mut().generate_all_for_snapshot(&ctx);
        wait(&mut h, 24);
        assert!(h.state().generating_any_for_snapshot());
        same(&h, at_rest, "generating both");
        both(&mut h, &format!("generating_all{window}"));
        stop(&mut h, "Stop all");

        // A run that failed: the overlay goes at once, and the dock's line
        // says why.
        h.state_mut().start_run(&ctx);
        wait(&mut h, 16);
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        let running = doc.setups["top"].running.as_ref().expect("the top runs");
        let seq = running.seq;
        // The worker told to stop, and its word, when it comes, dropped.
        running.control.stop();
        doc.finished(seq, Err(camcraft_session::SessionError::EmptyModel));
        wait(&mut h, 8);
        same(&h, at_rest, "failed");
        both(&mut h, &format!("generating_failed{window}"));
        finish(&mut h);

        // The top generated whole: the overlay stays a moment at full.
        h.state_mut().start_run(&ctx);
        let deadline = Instant::now() + Duration::from_secs(600);
        loop {
            h.step();
            let lingering = !h.state().generating_any_for_snapshot()
                && h.ctx
                    .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("progress-overlay-rect")))
                    .is_some()
                && h.state().outcome().is_some_and(|r| r.finished);
            if lingering {
                break;
            }
            assert!(Instant::now() < deadline, "it never finished generating");
            std::thread::sleep(Duration::from_millis(20));
        }
        same(&h, at_rest, "lingering");
        shoot(&mut h, &format!("generating_linger{window}"));
        overlay_text_apart(&mut h, "lingering");
        finish(&mut h);
        h.run_steps(3);
        same(&h, at_rest, "after");
    }

    // Simulate on, the top generated, then changed and generated again: its
    // last run's material kept, played back under the overlay.
    for (size, window) in [
        (egui::vec2(1280.0, 820.0), ""),
        (egui::vec2(820.0, 520.0), "_least"),
    ] {
        let mut h = open(size);
        let ctx = h.ctx.clone();
        h.state_mut().start_run(&ctx);
        settle(&mut h);
        finish(&mut h);
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.simulate(true);
        h.run_steps(4);
        let at_rest = rects(&h);
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.job.setups[0].operations[1].passes.stepover *= 1.5;
        h.run_steps(4);
        h.state_mut().start_run(&ctx);
        wait(&mut h, 16);
        assert!(h.state().generating_any_for_snapshot());
        same(&h, at_rest, "simulating, generating");
        both(&mut h, &format!("generating_simulating{window}"));
        stop(&mut h, "Stop");
        h.run_steps(3);
        same(&h, at_rest, "simulating, stopped");
    }
}

/// Four setups generating at once over the view ([decision 0103]), one with a
/// long name, at the size the app opens at and at the least it lets it be,
/// dark and light: each row's Stop wholly inside the overlay, no text over
/// another, the long name shortened and whole on hovering it.
///
/// [decision 0103]: ../../../docs/decisions/0103-generating-over-the-view.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn generating_several() {
    use crate::document::Selection;
    use egui::accesskit::Role;

    let long = "second side, turned over with the clamps moved to the ends";
    let dir = output_dir().join("generating-several");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/sled_base.step").display().to_string();
    let top = job.setups[0].clone();
    for name in [long, "third", "fourth"] {
        let mut s = top.clone();
        s.name = name.into();
        job.setups.push(s);
    }
    job.validate().unwrap();
    let path = dir.join("four-setups.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();

    for (size, window) in [
        (egui::vec2(1280.0, 820.0), ""),
        (egui::vec2(820.0, 520.0), "_least"),
    ] {
        let mut h = harness_of(size, 1.0);
        let ctx = h.ctx.clone();
        h.state_mut().open_job(&ctx, path.clone());
        settle(&mut h);
        h.state_mut()
            .select_for_snapshot(Selection::Setup("top".into()));
        h.state_mut().doc_for_snapshot().unwrap().active = Some("top".into());
        h.run_steps(3);
        h.state_mut().generate_all_for_snapshot(&ctx);
        for _ in 0..24 {
            std::thread::sleep(Duration::from_millis(50));
            h.step();
        }
        assert!(
            h.state().generating_any_for_snapshot(),
            "generated before it could be seen"
        );
        let name = format!("generating_several{window}");
        shoot(&mut h, &name);
        overlay_text_apart(&mut h, &name);

        // Each row's Stop wholly inside the overlay.
        let over = h
            .ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("progress-overlay-rect")))
            .expect("the overlay is drawn");
        let stops: Vec<egui::Rect> = h
            .query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("Stop"))
            .map(|n| n.rect())
            .collect();
        assert!(stops.len() >= 3, "{name}: {} Stops", stops.len());
        for s in &stops {
            assert!(
                over.contains_rect(*s),
                "{name}: Stop {s:?} not inside {over:?}"
            );
        }
        println!(
            "{name}: overlay {over:?}, {} Stops inside it: {stops:?}",
            stops.len()
        );

        // The long name, shortened, is whole on hovering it.
        let at = h
            .query_all_by(|n| {
                n.role() == Role::Label && n.value().is_some_and(|v| v.starts_with("second side"))
            })
            .map(|n| n.rect())
            .next();
        println!("{name}: the long name's label {at:?}");
        if let Some(at) = at {
            h.input_mut()
                .events
                .push(egui::Event::PointerMoved(at.center()));
            h.run_steps(3);
            std::thread::sleep(Duration::from_millis(600));
            h.run_steps(3);
            shoot(&mut h, &format!("{name}_hover"));
            h.input_mut()
                .events
                .push(egui::Event::PointerMoved(egui::pos2(1.0, 1.0)));
            h.run_steps(2);
        }

        camcraft_ui::theme::set_palette(&h.ctx.clone(), light);
        h.run_steps(2);
        shoot(&mut h, &format!("{name}_light"));
        camcraft_ui::theme::set_palette(&h.ctx.clone(), camcraft_ui::theme::Palette::CAMCRAFT);

        h.get_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("Stop all"))
            .click();
        let deadline = Instant::now() + Duration::from_secs(120);
        while h.state().busy().is_some() || h.state().generating_any_for_snapshot() {
            assert!(Instant::now() < deadline, "it never stopped");
            std::thread::sleep(Duration::from_millis(50));
            h.step();
        }
    }
}

/// No text in the overlay over another: every label and button drawn in it
/// apart from every other, `what` saying when. Nothing where it is not shown.
fn overlay_text_apart(h: &mut Harness<'_, App>, what: &str) {
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT as _;
    h.run_steps(1);
    let Some(inside) = h
        .ctx
        .data(|d| d.get_temp::<egui::Id>(egui::Id::new("progress-overlay-ui")))
    else {
        return;
    };
    let inside = inside.accesskit_id();
    let texts: Vec<(String, egui::Rect)> = h
        .query_all_by(|n| {
            matches!(n.role(), Role::Label | Role::Button)
                && std::iter::successors(n.parent(), |p| p.parent()).any(|p| p.locate().0 == inside)
        })
        .map(|n| {
            let a = n.accesskit_node();
            (
                a.label().or_else(|| a.value()).unwrap_or_default(),
                n.rect(),
            )
        })
        .filter(|(l, r)| !l.is_empty() && r.width() > 0.0)
        .collect();
    for (i, (a, ra)) in texts.iter().enumerate() {
        for (b, rb) in texts.iter().skip(i + 1) {
            assert!(
                !ra.shrink(0.5).intersects(rb.shrink(0.5)),
                "{what}: '{a}' {ra:?} over '{b}' {rb:?}"
            );
        }
    }
    println!(
        "{what}: {} texts in the overlay, none over another",
        texts.len()
    );
}

/// The viewport alone, drawing a stock built by hand: what nothing runs yet,
/// a stock carried from an earlier setup with material beneath its tops.
struct HandStock {
    viewport: camcraft_view::viewport::Viewport,
    image: std::sync::Mutex<camcraft_view::stock::stock_view::StockImage>,
    bounds: camcraft_geom::mesh::Aabb,
    /// A speck inside the material, so the view frames it as it frames a part.
    speck: camcraft_geom::mesh::TriMesh,
    uploaded: bool,
    /// Not drawn yet: for timing its first frame.
    hidden: bool,
}

impl HandStock {
    fn new(cc: &eframe::CreationContext<'_>, stock: &camcraft_sim::stock::Stock) -> Self {
        let beneath = camcraft_view::stock::beneath::Kept::default().of(stock);
        Self::with(cc, stock, beneath)
    }

    fn with(
        cc: &eframe::CreationContext<'_>,
        stock: &camcraft_sim::stock::Stock,
        beneath: Option<std::sync::Arc<camcraft_view::stock::beneath::BeneathImage>>,
    ) -> Self {
        Self::with_part(cc, stock, None, beneath)
    }

    /// `stock`, its tops classed against `part` where there is one, as a run's
    /// material is; with none, every cell is outside it, drawn in the
    /// material's colour.
    fn with_part(
        cc: &eframe::CreationContext<'_>,
        stock: &camcraft_sim::stock::Stock,
        part: Option<(
            &camcraft_sim::stock::PartSurface,
            camcraft_view::stock::stock_view::Judge,
        )>,
        beneath: Option<std::sync::Arc<camcraft_view::stock::beneath::BeneathImage>>,
    ) -> Self {
        use camcraft_sim::stock::PartSurface;
        use camcraft_view::stock::stock_view::{Judge, StockImage};
        use glam::{DVec3, dvec3};
        camcraft_ui::theme::apply(&cc.egui_ctx);
        let top = stock.top();
        let lo = top.origin();
        let hi =
            lo + glam::DVec2::new(f64::from(top.nx() - 1), f64::from(top.ny() - 1)) * top.pitch();
        let none = PartSurface::from_mesh(
            &camcraft_geom::synthetic::plane(-1000.0, 1.0),
            lo,
            hi,
            top.pitch(),
        )
        .unwrap();
        let (part, judge) = part.unwrap_or((&none, Judge::not_metal(0.1)));
        let (image, _) = StockImage::build_shaded(stock, part, judge, beneath);
        let z = stock.floor() + 1.0;
        let at = |x: f64, y: f64| dvec3(lo.x + x, lo.y + y, z);
        let speck = camcraft_geom::mesh::TriMesh::new(
            vec![at(1.0, 1.0), at(1.1, 1.0), at(1.0, 1.1)],
            vec![[0, 1, 2]],
        )
        .unwrap();
        let top_z = top.data().iter().copied().fold(f32::MIN, f32::max);
        Self {
            viewport: camcraft_view::viewport::Viewport::default(),
            image: std::sync::Mutex::new(image),
            bounds: camcraft_geom::mesh::Aabb {
                min: DVec3::new(lo.x, lo.y, stock.floor()),
                max: DVec3::new(hi.x, hi.y, f64::from(top_z)),
            },
            speck,
            uploaded: false,
            hidden: false,
        }
    }
}

impl eframe::App for HandStock {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        use camcraft_view::stock::stock_view::ColorMode;
        use camcraft_view::viewport::{Content, StockChange, StockRef, StockShow};
        let mut content = Content::empty();
        content.part = Some((1, &self.speck));
        content.part_bounds = Some(self.bounds);
        content.stock_box = Some(self.bounds);
        content.framing = 1;
        content.stock = (!self.hidden).then_some(StockShow {
            key: 1,
            image: StockRef(&self.image),
            changed: if self.uploaded {
                StockChange::Nothing
            } else {
                StockChange::All
            },
            mode: ColorMode::Material,
        });
        egui::CentralPanel::default().show(ui, |ui| {
            self.viewport.show(ui, frame.wgpu_render_state(), &content);
        });
        self.uploaded = !self.hidden && frame.wgpu_render_state().is_some();
    }
}

/// `stock` drawn by the viewport alone, from above as a part is first framed,
/// then from below, into `name_above` and `name_below`; left looking from
/// below.
fn shoot_hand_stock(
    stock: &camcraft_sim::stock::Stock,
    name_above: &str,
    name_below: &str,
) -> Harness<'static, HandStock> {
    let stock = stock.clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 760.0))
        .wgpu_setup(graphics())
        .build_eframe(move |cc| HandStock::new(cc, &stock));
    h.run_steps(4);
    shoot(&mut h, name_above);
    h.state_mut().viewport.orbit_for_snapshot(0.0, -180.0);
    h.run_steps(3);
    shoot(&mut h, name_below);
    h
}

/// What lies beneath a stock's tops, drawn: a block 60 by 40 by 20 mm at
/// 0.25 mm, built by hand as a second setup turned over would start from it,
/// with a round pocket 8 mm deep, a hole through and a groove 3 mm deep cut
/// from what is now its underside; and the same block stood on its side after
/// a slot through it and a blind one were cut along it, both now voids inside
/// its columns. From above, as a part is first framed, then from below.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn material_beneath() {
    use camcraft_sim::stock::{Stock, UnderBuilder};
    use glam::dvec2;
    let pitch = 0.25;
    let block = || Stock::block(dvec2(0.0, 0.0), dvec2(60.0, 40.0), 20.0, 0.0, pitch).unwrap();
    let (nx, ny) = (block().top().nx(), block().top().ny());
    let at = |i: u32| f64::from(i) * pitch;

    let mut flip = UnderBuilder::new(block());
    for iy in 0..ny {
        for ix in 0..nx {
            let (x, y) = (at(ix), at(iy));
            if (x - 20.0).hypot(y - 18.0) <= 10.0 {
                flip.remove(ix, iy, -1.0, 8.0);
            }
            if (x - 46.0).hypot(y - 18.0) <= 4.0 {
                flip.remove(ix, iy, -1.0, 21.0);
            }
            if (31.0..=34.0).contains(&y) && (6.0..=54.0).contains(&x) {
                flip.remove(ix, iy, -1.0, 3.0);
            }
        }
    }
    let flip = flip.build().unwrap();
    let mut h = shoot_hand_stock(
        &flip,
        "material_beneath_flip_above",
        "material_beneath_flip_below",
    );
    // Close, from below and more steeply, into the pocket and the hole.
    h.state_mut().viewport.orbit_for_snapshot(0.0, -60.0);
    h.state_mut()
        .viewport
        .focus(glam::dvec3(32.0, 18.0, 4.0), 22.0);
    h.run_steps(3);
    shoot(&mut h, "material_beneath_flip_below_close");

    // To compare: the same pocket and hole cut into the top of a stock with
    // nothing beneath, as a single setup cuts them, close from above.
    let mut top = block();
    for iy in 0..ny {
        for ix in 0..nx {
            let (x, y) = (at(ix), at(iy));
            let to = if (x - 20.0).hypot(y - 18.0) <= 10.0 {
                12.0
            } else if (x - 46.0).hypot(y - 18.0) <= 4.0 {
                0.0
            } else {
                continue;
            };
            top.write_cells(camcraft_sim::stock::CellRect::cell(ix, iy), &[to]);
        }
    }
    let stock = top.clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 760.0))
        .wgpu_setup(graphics())
        .build_eframe(move |cc| HandStock::new(cc, &stock));
    h.run_steps(4);
    h.state_mut().viewport.orbit_for_snapshot(0.0, 60.0);
    h.state_mut()
        .viewport
        .focus(glam::dvec3(32.0, 18.0, 16.0), 22.0);
    h.run_steps(3);
    shoot(&mut h, "material_beneath_none_above_close");

    let mut side = UnderBuilder::new(block());
    for iy in 0..ny {
        for ix in 0..nx {
            let (x, y) = (at(ix), at(iy));
            if (15.0..=25.0).contains(&y) {
                side.remove(ix, iy, 6.0, 12.0);
            }
            if (4.0..=9.0).contains(&y) && x <= 30.0 {
                side.remove(ix, iy, 14.0, 17.0);
            }
        }
    }
    let side = side.build().unwrap();
    let mut h = shoot_hand_stock(
        &side,
        "material_beneath_side_above",
        "material_beneath_side_below",
    );
    // From the other end, a little above it: the blind slot's mouth too, and
    // into the slot through.
    h.state_mut().viewport.orbit_for_snapshot(628.0, 230.0);
    h.state_mut()
        .viewport
        .focus(glam::dvec3(0.0, 20.0, 10.0), 26.0);
    h.run_steps(3);
    shoot(&mut h, "material_beneath_side_end");
}

/// A real carried stock drawn: the lego brick's bottom setup
/// (`fixtures/jobs/two-sides.camcraft`), run by the session after its top
/// setup, so its material is the one carried from what the top left. Its
/// start, then its end, each from above, as the bottom setup cuts it, and
/// from beneath, where the top setup cut; then the end close, from beneath
/// at a slant onto the studs and from above into the hollow. Then, from
/// beneath, the same with the millimetre under the block taken out, which
/// hides the rest (`_block`). Drawn by the viewport alone, its tops classed
/// against the part as a run's are.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn material_beneath_two_sides() {
    let file = repo("fixtures/jobs/two-sides.camcraft");
    let job = camcraft_session::read_job(&file).unwrap();
    let dir = camcraft_session::files::fs::job_dir(&file);
    let ran = crate::test_jobs::run_setup_after_its_starts(&job, &dir, 1);
    let result = &ran.result;
    assert_eq!(result.started_from, ["top"]);
    let part = std::sync::Arc::clone(&result.part);
    let judge = crate::from_run::judge_of(result);
    let start = result.keyframes.first().unwrap().unpack().unwrap();
    let end = result.keyframes.last().unwrap().unpack().unwrap();
    assert!(start.under().is_some() && end.under().is_some(), "carried");
    let drawn = |stock: &camcraft_sim::stock::Stock| {
        let stock = stock.clone();
        let part = std::sync::Arc::clone(&part);
        let mut h = Harness::builder()
            .with_size(egui::vec2(1000.0, 760.0))
            .wgpu_setup(graphics())
            .build_eframe(move |cc| {
                let beneath = camcraft_view::stock::beneath::Kept::default().of(&stock);
                HandStock::with_part(cc, &stock, Some((&part, judge)), beneath)
            });
        h.run_steps(4);
        h
    };
    let shot = |stock: &camcraft_sim::stock::Stock, above: &str, below: &str| {
        let mut h = drawn(stock);
        shoot(&mut h, above);
        h.state_mut().viewport.orbit_for_snapshot(0.0, -180.0);
        h.run_steps(3);
        shoot(&mut h, below);
        h
    };
    shot(
        &start,
        "material_beneath_two_sides_start_above",
        "material_beneath_two_sides_start_below",
    );
    let mut h = shot(
        &end,
        "material_beneath_two_sides_end_above",
        "material_beneath_two_sides_end_below",
    );
    let b = h.state().bounds;
    let middle = (b.min + b.max) * 0.5;
    let close_below = |h: &mut Harness<'static, HandStock>, name: &str| {
        // From beneath, more steeply, onto the studs and the brick's top
        // round them.
        h.state_mut().viewport.orbit_for_snapshot(0.0, -60.0);
        h.state_mut()
            .viewport
            .focus(glam::dvec3(middle.x, middle.y, b.min.z), 30.0);
        h.run_steps(3);
        shoot(h, name);
    };
    close_below(&mut h, "material_beneath_two_sides_end_close_below");
    // From above, into the hollow.
    let mut h = drawn(&end);
    h.state_mut().viewport.orbit_for_snapshot(0.0, 60.0);
    h.state_mut()
        .viewport
        .focus(glam::dvec3(middle.x, middle.y, middle.z), 30.0);
    h.run_steps(3);
    shoot(&mut h, "material_beneath_two_sides_end_close_above");
    // The simulator lays the block as bought, its floor a millimetre under
    // that. The carried block stands on the lowest of what the top left of
    // it (decision 0108), at or over where it was bought, and nothing under
    // that is material, so seen from beneath every cut the top made shows.
    let bought = ran.prepared.block_bounds().min.z;
    let bottom = ran.prepared.heights().stock_bottom;
    assert!(
        bottom >= bought - 1e-4,
        "stands on what is left: {bottom} over {bought}"
    );
    for stock in [&start, &end] {
        assert!(
            (bought - stock.floor() - 1.0).abs() < 1e-4,
            "a millimetre: {bought} over {}",
            stock.floor()
        );
        let f = stock.top();
        for iy in 0..f.ny() {
            for ix in 0..f.nx() {
                assert!(
                    stock.intervals(ix, iy).all(|(a, _)| a >= bottom - 1e-4),
                    "under the block at {ix}, {iy}"
                );
            }
        }
    }
}

/// The example job with three fixtures in its setup, a box clamp, a round
/// post and one of the job's models ([decision 0080]): the Parts tab with
/// their cards and the view with each drawn and its clearance round it; a
/// card under the pointer lit in the view; the Add menu; a box being placed
/// by picking, the pointer beside the stock; then played back, the fixtures
/// shown and hidden.
///
/// [decision 0080]: ../../../docs/decisions/0080-fixtures.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn fixtures() {
    use crate::document::Selection;
    use crate::picking::slots::Slot;
    use camcraft_job::{
        FixtureDef, FixturePlace, FixtureShape, Height, HeightRef, ModelDef, Transform,
    };

    let dir = output_dir().join("fixtures");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("examples/rail-jig.camcraft")).unwrap();
    job.models[0].path = repo("fixtures/step/sled_base.step").display().to_string();
    job.models.push(ModelDef {
        box_size: None,
        shape: None,
        body: None,
        name: "rail_guide".into(),
        path: repo("fixtures/step/rail_guide.step").display().to_string(),
        units: None,
        expressions: Default::default(),
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    });
    let over = |offset: f64| Height {
        reference: HeightRef::StockTop,
        offset,
    };
    job.setups[0].fixtures = vec![
        FixtureDef {
            name: "left clamp".into(),
            shape: FixtureShape::Box {
                size: [50.0, 25.0],
                angle: 0.0,
                x: FixturePlace::Min { offset: -5.0 },
                y: FixturePlace::Center {},
                top: over(25.0),
            },
            clearance: 5.0,
        },
        FixtureDef {
            name: "screw".into(),
            shape: FixtureShape::Cylinder {
                diameter: 16.0,
                x: FixturePlace::Max { offset: 12.0 },
                y: FixturePlace::Max { offset: -10.0 },
                top: over(8.0),
            },
            clearance: 3.0,
        },
        FixtureDef {
            name: "stop".into(),
            shape: FixtureShape::Model {
                model: "rail_guide".into(),
                // Along the stock's back, a stop to push it against.
                transform: Transform {
                    position: [0.0, 45.0, 0.0],
                    ..Transform::default()
                },
            },
            clearance: 5.0,
        },
    ];
    job.check_fixtures(0).unwrap();
    let path = dir.join("fixtures.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Setup("top".into()));
        doc.active = Some("top".into());
        let p = doc.setups["top"].ready.as_ref().map(|l| l.prepared.clone());
        if let Some(Ok(p)) = p {
            println!("stock {:?}", p.stock_bounds());
            for f in &p.fixtures {
                println!("{} {:?}", f.name, f.mesh.bounds());
            }
        }
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 1_usize));
    h.run_steps(2);
    // Far enough out to see the stock whole, the fixtures round it.
    h.state_mut()
        .focus_for_snapshot(glam::DVec3::new(130.0, 130.0, 40.0), 340.0);
    h.run_steps(4);
    shoot(&mut h, "fixtures_parts");

    // The screw's card under the pointer: lit in the view.
    let screw = h.get_all_by_value("screw").next().unwrap().rect().center();
    h.hover_at(screw);
    h.run_steps(3);
    shoot(&mut h, "fixtures_lit");

    // The Add menu: a box, a round post, or a model the setup may stand.
    h.get_all_by_label("Add")
        .find(|n| n.rect().top() > screw.y - 600.0 && n.rect().left() > 1000.0)
        .unwrap()
        .click();
    h.run_steps(3);
    shoot(&mut h, "fixtures_add");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    // Placing the clamp: the pointer on the table beside the stock's right
    // side, halfway along it; the clamp's outline stands there.
    h.state_mut().arm_for_snapshot(Slot::PlaceFixture {
        setup: "top".into(),
        fixture: "left clamp".into(),
    });
    h.run_steps(3);
    let beside = h
        .state_mut()
        .stock_point_for_snapshot(glam::DVec3::new(1.1, 0.5, 0.0))
        .unwrap();
    h.hover_at(beside);
    h.run_steps(4);
    shoot(&mut h, "fixtures_pick");
    h.drag_at(beside);
    h.step();
    h.drop_at(beside);
    h.run_steps(4);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let placed = &doc.job.setups[0].fixtures[0];
    println!("placed {placed:?}");
    assert!(
        matches!(
            placed.shape,
            FixtureShape::Box {
                x: FixturePlace::Max { .. },
                ..
            }
        ),
        "now against the right side: {placed:?}"
    );
    h.run_steps(3);
    shoot(&mut h, "fixtures_placed");

    // Played back: the fixtures standing in the material's way, then hidden.
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().playback_for_snapshot(false);
    h.state_mut().set_view_for_snapshot(0, 0.5, u32::MAX);
    // The whole rail jig's material, played to halfway through roughing,
    // took 149 s on a busy PC (2026-12-06).
    let waited = Instant::now();
    catch_up(&mut h, 300);
    println!("caught up in {:.1} s", waited.elapsed().as_secs_f64());
    shoot(&mut h, "fixtures_playback");
    h.get_by_label(crate::display::DISPLAY).click();
    h.run_steps(2);
    h.get_by_label("fixtures").click();
    h.run_steps(2);
    catch_up(&mut h, 60);
    shoot(&mut h, "fixtures_playback_hidden");
}

/// A block's two pockets cleared, a clamp standing over the stock and a screw
/// beside it, after a run ([decision 0080]). First the clamp over the left
/// pocket: the pocket goes round it, CC117 passes, and the Checks window
/// notes, under CC249, that the pockets went round the clamp; then the same
/// further out, the clamp, the pocket round it and the screw. No ordinary job
/// fails CC117 now: every operation keeps a fixture's clearance, and every
/// link and the program's first and last moves rise over it. Then the clamp
/// between the pockets, clear of them: played back with the toolpaths and
/// the fixtures, the link from one pocket to the other lifting over it.
///
/// [decision 0080]: ../../../docs/decisions/0080-fixtures.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn fixtures_checked() {
    use crate::document::Selection;

    let dir = output_dir().join("fixtures-checked");
    std::fs::create_dir_all(&dir).unwrap();
    let model = repo("fixtures/step/ops_block.step");
    // The clamp at `x`, 15 mm over the stock, 2 mm kept clear; a screw
    // beside the stock's right side, clear of every move.
    let job = |x: f64| {
        format!(
            r#"version = 1
tolerance = 0.05

[tools.flat-6]
kind = "flat"
diameter = 6.0
rpm = 18000
flute_length = 20.0
shank_diameter = 6.0
stickout = 22.5

[[model]]
name = "block"
path = "{model}"

[[stock]]
name = "block-stock"
kind = "around-models"
models = ["block"]
margin = [5.0, 5.0, 0.0]

[[setup]]
name = "block"
models = ["block"]
stocks = ["block-stock"]
wcs = 54
post = "masso"

[[setup.fixture]]
name = "clamp"
shape = "box"
size = [7.0, 55.0]
x = {{ from = "at", coordinate = {x} }}
y = {{ from = "at", coordinate = 2.5 }}
top = {{ ref = "stock-top", offset = 15.0 }}
clearance = 2.0

[[setup.fixture]]
name = "screw"
shape = "cylinder"
diameter = 12.0
x = {{ from = "max", offset = 10.0 }}
y = {{ from = "center" }}
top = {{ ref = "stock-top", offset = 5.0 }}

[[setup.operation]]
name = "pockets"
strategy = "pocket"
tool = "flat-6"
outline = "selection"
selection = {{ faces = [
  {{ model = "block", index = 11, at = [-20.0, 0.0, 14.0] }},
  {{ model = "block", index = 5, at = [25.0, 10.0, 12.0] }},
] }}
passes = {{ stepdown = 3.0, stepover = 3.0, feed = 1500.0 }}
heights = {{ clearance = {{ ref = "stock-top", offset = 6.0 }} }}
"#,
            model = model.display().to_string().replace('\\', "/"),
        )
    };
    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    for (x, name) in [(-20.0, "in"), (6.0, "clear")] {
        let path = dir.join(format!("{name}.camcraft"));
        std::fs::write(&path, job(x)).unwrap();
        h.state_mut().open_job(&ctx, path);
        settle(&mut h);
        if let Some(doc) = h.state_mut().doc_for_snapshot() {
            doc.select(Selection::Setup("block".into()));
            doc.active = Some("block".into());
        }
        h.run_steps(2);
        h.state_mut().start_run(&ctx);
        settle(&mut h);
        let ran = h.state().outcome().expect("the run produced a result");
        let said = |code: &str| -> Vec<String> {
            ran.checks
                .groups
                .iter()
                .flat_map(|g| g.findings.iter().map(move |f| (g, f)))
                .filter(|(_, f)| f.code == code)
                .map(|(g, f)| format!("{}: {:?} {} | {}", g.title, f.level, f.message, f.detail))
                .collect()
        };
        let (cc117, cc249) = (said("CC117"), said("CC249"));
        println!("{name}: {cc117:#?} {cc249:#?}");
        assert!(ran.checks.passed(), "{:?}", ran.checks.failure_lines());
        h.state_mut().playback_for_snapshot(true);
        if name == "in" {
            // The Checks window, CC249 noting that the pockets went round
            // the clamp.
            assert!(
                cc249.iter().any(|f| f.contains("'clamp'")),
                "CC249 names the clamp: {cc249:?}"
            );
            // Played to its end, the pocket cut round the clamp; the window
            // scrolled to its end, where the operation's notes are.
            h.state_mut().set_view_for_snapshot(0, 1.0, u32::MAX);
            h.state_mut().checks_for_snapshot(true);
            h.state_mut()
                .focus_for_snapshot(glam::DVec3::new(-20.0, 0.0, 10.0), 70.0);
            h.run_steps(2);
            // The notes, CC249 among them, are folded away: unfolded.
            h.get_by_label_contains("checks passed").click();
            h.run_steps(2);
            h.hover_at(egui::pos2(220.0, 250.0));
            h.input_mut().events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -2000.0),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(3);
            catch_up(&mut h, 60);
            shoot(&mut h, "fixtures_cc249");
            h.state_mut().checks_for_snapshot(false);
            // Further out: the clamp, the pocket round it and the screw.
            h.state_mut().set_view_for_snapshot(0, 1.0, u32::MAX);
            h.state_mut()
                .focus_for_snapshot(glam::DVec3::new(0.0, 0.0, 10.0), 110.0);
            h.run_steps(2);
            catch_up(&mut h, 60);
            shoot(&mut h, "fixtures_round_wide");
        } else {
            // Every move shown, the link between the pockets standing over
            // the clamp; then seen lower, from nearer the table.
            h.state_mut().set_view_for_snapshot(0, 1.0, u32::MAX);
            h.state_mut()
                .focus_for_snapshot(glam::DVec3::new(6.0, 2.5, 10.0), 70.0);
            h.run_steps(2);
            catch_up(&mut h, 60);
            shoot(&mut h, "fixtures_clear_links");
            h.state_mut().orbit_for_snapshot(0.0, -30.0);
            h.run_steps(2);
            catch_up(&mut h, 60);
            shoot(&mut h, "fixtures_clear_links_front");
        }
    }
}

/// The example job in mild steel, on a small mill of 2.5 kW from 5030
/// rev/min that says how it moves: its roughing a four-flute tool at 6000
/// rev/min and 600 mm/min, its finishing two flutes at 8000 rev/min and 800,
/// written into `dir`.
fn rail_jig_steel(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let example = std::fs::read_to_string(repo("examples/rail-jig.camcraft")).unwrap();
    let model = repo("fixtures/step/sled_base.step");
    let job = example
        .replace("\r\n", "\n")
        .replace(
            "path = \"../fixtures/step/sled_base.step\"",
            &format!("path = '{}'", model.display()),
        )
        .replace("rpm = 16000\n", "rpm = 6000\nflutes = 4\n")
        .replace("rpm = 18000\n", "rpm = 8000\nflutes = 2\n")
        .replace("feed = 2000.0", "feed = 600.0")
        .replace("plunge_feed = 400.0", "plunge_feed = 150.0")
        .replace("feed = 2400.0", "feed = 800.0")
        .replace(
            "margin = [2.0, 2.0, 3.0]\n",
            "margin = [2.0, 2.0, 3.0]\nmaterial = { kind = \"steel\", grade = \"mild\" }\n",
        )
        .replace(
            "post = \"masso\"\n",
            "post = \"masso\"\nmin_rpm = 0\nmax_rpm = 8000\npower = 2.5\nrated_rpm = 5030\n\
             motion = { top_speed = [2540.0, 2540.0, 1016.0], \
             acceleration = [700.0, 700.0, 700.0], junction_deviation = 0.006 }\n",
        );
    assert!(
        job.contains("flutes = 4")
            && job.contains("kind = \"steel\"")
            && job.contains("power = 2.5"),
        "{job}"
    );
    let path = dir.join("rail-jig-steel.camcraft");
    std::fs::write(&path, job).unwrap();
    path
}

/// The example job in steel: the panel's Info tab on a roughing cut, saying
/// the power it asks, its share of the spindle and the tool's bend; and the
/// Analyze tab on the whole setup, its power figures, and its power graph
/// with what the spindle has dashed, on the dark palette and a light one.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn metal_power() {
    use crate::document::Selection;
    use camcraft_toolpath::path::toolpath::MoveRole;
    let path = rail_jig_steel(&output_dir().join("metal-power"));
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    let notes = h.state().outcome().unwrap().notes.clone();
    for n in notes
        .iter()
        .filter(|n| n.contains("power") || n.contains("chips"))
    {
        println!("{n}");
    }

    // On a roughing cut with its power worked out.
    h.state_mut().playback_for_snapshot(true);
    let cutting = |s: &camcraft_view::scene::Segment| {
        s.op == 0
            && s.ends_at > 120.0
            && s.role == MoveRole::Cut
            && s.cut.power.is_some()
            && s.cut.bend.is_some_and(|b| b > 0.0)
            && s.cut.depth > 2.0
    };
    let at = h.state_mut().stand_at_for_snapshot(cutting).unwrap();
    println!("cutting at move {at}");
    catch_up(&mut h, 60);
    let _ = h.render();
    shoot(&mut h, "playback_info_metal");

    // The Analyze tab on the whole setup.
    h.state_mut().playback_for_snapshot(false);
    h.state_mut()
        .select_for_snapshot(Selection::Setup("top".into()));
    h.state_mut().analyze_for_snapshot(&ctx);
    h.run_steps(3);
    catch_up(&mut h, 60);
    let _ = h.render();
    shoot(&mut h, "analyze_metal");

    // Its power graph, scrolled into the middle of what is in sight.
    let (view, top) = h
        .ctx
        .data(|d| d.get_temp::<(egui::Rect, f32)>(egui::Id::new("analyze-view")))
        .unwrap();
    let plot = h
        .ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("analyze-plot").with("power")))
        .unwrap();
    println!("power graph at {plot:?}, the tab in sight {view:?}");
    scroll_analyze(
        &mut h,
        (view.top() - top + plot.center().y - view.center().y).max(0.0),
    );
    shoot(&mut h, "analyze_metal_power");
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    camcraft_ui::theme::set_palette(&ctx, light);
    h.run_steps(3);
    shoot(&mut h, "analyze_metal_power_light");
    camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
}

/// A STEP file of five parts added to a new job: the question it asks, each
/// part a model of its own once answered, and one of them turned so that its
/// largest flat side is up, as Face up… and a click on that side do.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn step_parts() {
    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().new_job();
    h.run_steps(2);
    h.state_mut()
        .add_models_for_snapshot(&ctx, vec![repo("fixtures/step/lego_3_pins.step")]);
    settle(&mut h);
    h.run_steps(2);
    shoot(&mut h, "parts_question");

    h.get_by_label("A model for each part").click();
    settle(&mut h);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let added: Vec<(String, Option<u32>)> = doc
        .job
        .models
        .iter()
        .map(|m| (m.name.clone(), m.body))
        .collect();
    println!("added {added:?}");
    assert_eq!(added.len(), 5);
    assert_eq!(doc.job.layouts[0].parts.len(), 5);
    assert!(doc.wanted_loads().is_empty(), "every part loaded");
    shoot(&mut h, "parts_added");

    assert!(h.state_mut().face_up_for_snapshot("Body2", false));
    settle(&mut h);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let (body2, part) = doc.job.layouts[0].parts_of("Body2").next().unwrap();
    let t = part.transform;
    println!("Body2 turned: {t:?}");
    println!(
        "Body2 now {:?}",
        doc.part_model("Layout 1", body2).unwrap().bounds
    );
    h.run_steps(4);
    shoot(&mut h, "part_face_up");
}

/// What the checks found, said plainly: the example job, run, as it is, a
/// check's warning and an operation's own both listed; then with its warnings
/// taken out, the Checks window one line; then with a
/// failure and a warning put among what
/// its checks found, so the window shows the failure first and then the
/// warning, each its sentence with Show me and its code small at the end, and
/// the notes and passes folded under one line. Then the tree: the setup's
/// mark and an operation's, hovered, say the first thing found, and a click
/// on the operation's selects it.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn plain_findings() {
    use crate::document::Selection;
    use camcraft_session::checks::{Finding, Level};
    let mut h = harness_of(egui::vec2(1400.0, 900.0), 1.0);
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Setup("top".into()));
        doc.active = Some("top".into());
    }
    h.run_steps(2);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.state_mut().checks_for_snapshot(true);
    h.run_steps(4);
    shoot(&mut h, "plain_findings_as_run");
    // Its warnings taken out, the window is one line.
    if let Some(ran) = h
        .state_mut()
        .doc_for_snapshot()
        .and_then(|doc| doc.setups.get_mut("top"))
        .and_then(|s| s.ran.as_mut())
    {
        for g in &mut ran.ran.checks.groups {
            g.findings.retain(|f| f.level != Level::Warn);
        }
        for op in &mut ran.ran.result.operations {
            op.warnings.clear();
        }
        ran.ran.warnings.clear();
    }
    h.run_steps(4);
    shoot(&mut h, "plain_findings_all_well");
    if let Some(ran) = h
        .state_mut()
        .doc_for_snapshot()
        .and_then(|doc| doc.setups.get_mut("top"))
        .and_then(|s| s.ran.as_mut())
    {
        let groups = &mut ran.ran.checks.groups;
        if let Some(g) = groups.iter_mut().find(|g| g.op == Some(0)) {
            g.findings.insert(
                0,
                Finding {
                    level: Level::Fail,
                    code: "CC112",
                    message: "The tool cuts into the model on 3 moves.".into(),
                    detail: "It goes up to 0.412 mm too deep, past the 0.050 mm tolerance, and \
                             would have to be 0.380 mm higher to clear it. The first is at \
                             X12.000 Y40.000 Z-3.000."
                        .into(),
                    at_move: Some(10),
                },
            );
        }
        if let Some(g) = groups.iter_mut().find(|g| g.op.is_none()) {
            g.findings.insert(
                0,
                Finding {
                    level: Level::Warn,
                    code: "CC256",
                    message: "The tool goes up to 1.50 mm below the bottom of the stock, into \
                              what the stock stands on."
                        .into(),
                    detail: "Nothing in the job asks it to go there. Look at the toolpath \
                             there, and give the operation a Bottom no lower than the bottom \
                             of the stock."
                        .into(),
                    at_move: None,
                },
            );
        }
    }
    h.run_steps(4);
    shoot(&mut h, "plain_findings_checks");

    // The tree: the setup's mark red for the failure, and the first
    // operation's amber for a warning of its own, each hovered.
    h.state_mut().checks_for_snapshot(false);
    if let Some(ran) = h
        .state_mut()
        .doc_for_snapshot()
        .and_then(|doc| doc.setups.get_mut("top"))
        .and_then(|s| s.ran.as_mut())
        && let Some(op) = ran.ran.result.operations.first_mut()
    {
        op.warnings.push(
            "The tool's shank or holder would hit the stock, so the cut is left out in 3 \
             places, leaving stock there."
                .into(),
        );
    }
    h.run_steps(4);
    // A row's status mark sits just right of what the row's own response
    // reaches: 4 px on, in a column 14 px wide.
    let mark = |h: &Harness<'static, App>, label: &str| {
        let row = h
            .get_all_by_label(label)
            .filter(|n| n.rect().left() < 500.0)
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .unwrap_or_else(|| panic!("the tree has a row '{label}'"))
            .rect();
        egui::pos2(row.right() + 11.0, row.center().y)
    };
    let at = mark(&h, "top");
    h.hover_at(at);
    h.run_steps(30);
    shoot(&mut h, "plain_findings_tree_setup");
    let at = mark(&h, "1. rough");
    h.hover_at(at);
    h.run_steps(30);
    shoot(&mut h, "plain_findings_tree_operation");
    // Clicked, the operation's mark selects it and opens its setup's checks.
    h.drag_at(at);
    h.run_steps(1);
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(4);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert!(
        matches!(&doc.selection, Selection::Operation(s, 0) if s == "top"),
        "{:?}",
        doc.selection
    );
    shoot(&mut h, "plain_findings_tree_clicked");
}

/// What the view shows ([decision 0093]), on the example job, run: the
/// model selected while its setup played back, and while it was analysed
/// (the model's panel, the model alone, the setup paused); the job selected
/// after the model (the view still the model, the caption saying so); a
/// "go there" from the Checks window with the layout shown; the caption on
/// an operation, dark and light; and the "as run on" choice on a job that
/// writes its setup for two machines, dark and light.
///
/// [decision 0093]: ../../../docs/decisions/0093-what-is-shown.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn what_is_shown() {
    use crate::document::{Selection, Showing};
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    let both = |h: &mut Harness<'_, App>, name: &str| {
        h.run_steps(3);
        shoot(h, name);
        camcraft_ui::theme::set_palette(&ctx, light);
        h.run_steps(3);
        shoot(h, &format!("{name}_light"));
        camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
        h.run_steps(3);
    };
    let select = |h: &mut Harness<'_, App>, s: Selection| {
        h.state_mut().select_for_snapshot(s);
        h.run_steps(4);
    };
    let showing = |h: &mut Harness<'_, App>| h.state_mut().doc_for_snapshot().unwrap().showing();

    // Playing back part-way through roughing, playing; then the model
    // selected: its panel, the model alone, and the setup paused.
    h.state_mut().playback_for_snapshot(true);
    h.state_mut().set_view_for_snapshot(0, 0.4, u32::MAX);
    catch_up(&mut h, 60);
    h.key_press(egui::Key::Space);
    h.run_steps(3);
    assert!(h.state_mut().playhead_for_snapshot().unwrap().1, "playing");
    select(&mut h, Selection::Model("sled_base".into()));
    assert_eq!(showing(&mut h), Some(Showing::Model("sled_base".into())));
    let (left, playing) = h.state_mut().playhead_for_snapshot().unwrap();
    assert!(!playing, "the setup left is paused");
    shoot(&mut h, "shown_model_after_playback");

    // The job selected after the model: its panel, the view still the model.
    select(&mut h, Selection::Job);
    assert_eq!(showing(&mut h), Some(Showing::Model("sled_base".into())));
    both(&mut h, "shown_job_after_model");

    // The setup selected again: where it was left.
    select(&mut h, Selection::Setup("top".into()));
    catch_up(&mut h, 60);
    assert_eq!(h.state_mut().playhead_for_snapshot().unwrap().0, left);
    shoot(&mut h, "shown_setup_again");

    // Analysed, then the model selected: the model's panel, not the analysis.
    h.state_mut().analyze_for_snapshot(&ctx);
    h.run_steps(4);
    select(&mut h, Selection::Model("sled_base".into()));
    shoot(&mut h, "shown_model_after_analyze");
    select(&mut h, Selection::Setup("top".into()));
    h.state_mut().playback_for_snapshot(true);
    h.run_steps(3);

    // The layout shown, the Checks window open: a "go there" selects the
    // operation the move is in and shows its setup, brought in on the move.
    select(&mut h, Selection::Layout("block".into()));
    h.state_mut().checks_for_snapshot(true);
    h.run_steps(4);
    shoot(&mut h, "go_there_from_layout_before");
    // The findings at a move are among the notes, folded away: unfolded.
    if h.query_all_by_label("Show me").next().is_none() {
        h.get_by_label_contains("checks passed").click();
        h.run_steps(4);
    }
    // Scrolled to the first finding at a move, then clicked.
    h.query_all_by_label("Show me")
        .next()
        .expect("a finding at a move to go to")
        .scroll_to_me();
    h.run_steps(4);
    h.get_all_by_label("Show me").next().unwrap().click();
    h.run_steps(4);
    catch_up(&mut h, 60);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert!(
        matches!(&doc.selection, Selection::Operation(s, _) if s == "top"),
        "{:?}",
        doc.selection
    );
    assert_eq!(doc.showing(), Some(Showing::Setup("top".into())));
    shoot(&mut h, "go_there_from_layout");
    h.state_mut().checks_for_snapshot(false);

    // The caption on an operation, the job selected: dark and light.
    select(&mut h, Selection::Operation("top".into(), 1));
    select(&mut h, Selection::Job);
    both(&mut h, "caption_operation");

    // Written for two machines: the "as run on" choice under the view, on
    // the first program's machine; then the other chosen, not yet generated
    // for it.
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let mut b = doc.job.machines[0].clone();
    b.name = "bench".into();
    b.programs[0].file = Some("top_bench".into());
    doc.job.machines.push(b);
    select(&mut h, Selection::Setup("top".into()));
    both(&mut h, "run_on_two_machines");
    h.get_by(|n| {
        n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some("router")
    })
    .click();
    h.run_steps(3);
    h.get_all_by_label("bench").last().unwrap().click();
    h.run_steps(4);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert_eq!(doc.shown_machine(0), Some("bench"));
    shoot(&mut h, "run_on_other_machine");
}

/// No text in the dock over another's: every label, button, box and tab
/// drawn in it apart from every other, `what` saying when. Text painted in
/// a graph is not seen by this, and what is scrolled out of sight is found
/// where it would be: the dock is checked with its columns at their top.
fn dock_text_apart(h: &mut Harness<'_, App>, what: &str) {
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT as _;
    h.run_steps(2);
    let dock = h
        .ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("dock-rect")))
        .expect("the dock is drawn");
    // Drawn in the dock, not in a panel above it scrolled out of sight
    // behind it.
    let inside = h
        .ctx
        .data(|d| d.get_temp::<egui::Id>(egui::Id::new("dock-ui")))
        .expect("the dock is drawn")
        .accesskit_id();
    let texts: Vec<(String, egui::Rect)> = h
        .query_all_by(|n| {
            matches!(
                n.role(),
                Role::Label | Role::Button | Role::CheckBox | Role::ComboBox | Role::Tab
            ) && std::iter::successors(n.parent(), |p| p.parent()).any(|p| p.locate().0 == inside)
        })
        .map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect()))
        .filter(|(_, r)| r.width() > 0.0 && dock.contains_rect(*r))
        .collect();
    assert!(!texts.is_empty(), "{what}: nothing found in the dock");
    for (i, (a, ra)) in texts.iter().enumerate() {
        for (b, rb) in texts.iter().skip(i + 1) {
            assert!(
                !ra.shrink(0.5).intersects(rb.shrink(0.5)),
                "{what}: '{a}' {ra:?} over '{b}' {rb:?}"
            );
        }
    }
    println!(
        "{what}: {} texts in the dock, none over another",
        texts.len()
    );
}

/// No text in the Display panel, or in its button and the legend under it,
/// over another: `what` names the state, for the failure.
fn display_text_apart(h: &mut Harness<'_, App>, what: &str) {
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT as _;
    h.run_steps(2);
    let shown = h
        .ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("display-rect")))
        .expect("the Display button is drawn");
    // Drawn in the button, the panel or the legend, not in a panel under
    // them, as at the least window, where the view is narrower than it.
    let inside: Vec<_> = h
        .ctx
        .data(|d| d.get_temp::<Vec<egui::Id>>(egui::Id::new("display-uis")))
        .unwrap_or_default()
        .iter()
        .map(|id| id.accesskit_id())
        .collect();
    let texts: Vec<(String, egui::Rect)> = h
        .query_all_by(|n| {
            matches!(
                n.role(),
                Role::Label | Role::Button | Role::CheckBox | Role::ComboBox | Role::RadioButton
            ) && std::iter::successors(n.parent(), |p| p.parent())
                .any(|p| inside.contains(&p.locate().0))
        })
        .map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect()))
        .filter(|(_, r)| r.width() > 0.0 && shown.contains_rect(*r))
        .collect();
    assert!(
        !texts.is_empty(),
        "{what}: nothing found in the Display panel"
    );
    for (i, (a, ra)) in texts.iter().enumerate() {
        for (b, rb) in texts.iter().skip(i + 1) {
            assert!(
                !ra.shrink(0.5).intersects(rb.shrink(0.5)),
                "{what}: '{a}' {ra:?} over '{b}' {rb:?}"
            );
        }
    }
    println!(
        "{what}: {} texts in the Display panel, none over another",
        texts.len()
    );
}

/// The Display panel of a setup whose layout has tabs: a *tabs* box,
/// apart from the stock's outline, that hides them and shows them again.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn display_tabs_box() {
    use crate::document::Selection;
    use camcraft_view::viewport::OutlineKind;
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("fixtures/jobs/grain-walls.camcraft"));
    settle(&mut h);
    h.state_mut()
        .select_for_snapshot(Selection::Setup("top".into()));
    settle(&mut h);
    let tabs = |h: &mut Harness<'_, App>| {
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        let state = doc.setups.get_mut("top").unwrap();
        let drawn = state
            .ready
            .as_ref()
            .is_some_and(|l| l.outline.iter().any(|o| o.kind == OutlineKind::Tab));
        (drawn, state.view.view.tabs, state.view.view.stock)
    };
    assert_eq!(
        tabs(&mut h),
        (true, true, true),
        "drawn, the box on, the stock's outline on"
    );
    h.get_by_label(crate::display::DISPLAY).click();
    h.run_steps(3);
    shoot(&mut h, "display_tabs_on");
    h.get_by_label("tabs").click();
    h.run_steps(3);
    assert_eq!(
        tabs(&mut h),
        (true, false, true),
        "the stock's outline shown, the tabs hidden"
    );
    shoot(&mut h, "display_tabs_off");
}

/// The view's Display panel ([decision 0093], stage 4), on the example job:
/// shut and open, for the setup as designed, coloured by depth with the
/// legend left in the corner when shut, simulated with the cut stock
/// compared, a layout alone and a model alone; dark and light, at the size
/// the window opens at and the least; no text in it over another.
///
/// [decision 0093]: ../../../docs/decisions/0093-what-is-shown.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn the_display_panel() {
    use crate::document::Selection;
    use camcraft_view::shading::ColorBy;
    use camcraft_view::stock::stock_view::ColorMode;
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    let both = |h: &mut Harness<'_, App>, name: &str| {
        h.run_steps(3);
        shoot(h, name);
        display_text_apart(h, name);
        camcraft_ui::theme::set_palette(&ctx, light);
        h.run_steps(3);
        shoot(h, &format!("{name}_light"));
        camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
        h.run_steps(3);
    };
    let select = |h: &mut Harness<'_, App>, s: Selection| {
        h.state_mut().select_for_snapshot(s);
        h.run_steps(4);
    };
    let toggle = |h: &mut Harness<'_, App>| {
        h.get_by_label(crate::display::DISPLAY).click();
        h.run_steps(3);
    };
    let view = |h: &mut Harness<'_, App>| {
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.setups.get_mut("top").unwrap().view.clone()
    };

    // The setup as designed: shut, the button alone; open.
    select(&mut h, Selection::Setup("top".into()));
    assert!(!crate::display::is_open(&ctx));
    both(&mut h, "display_shut");
    toggle(&mut h);
    assert!(crate::display::is_open(&ctx), "the button opens it");
    both(&mut h, "display_open");
    // A box in it does what it says: the work zero hidden, and back.
    assert!(view(&mut h).view.origin);
    h.get_by_label("work zero").click();
    h.run_steps(2);
    assert!(!view(&mut h).view.origin, "the box hides the work zero");
    h.get_by_label("work zero").click();
    h.run_steps(2);

    // Coloured by depth: its legend in the panel, and left in the corner
    // when it is shut.
    {
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.setups.get_mut("top").unwrap().view.view.color_by = ColorBy::Depth;
    }
    both(&mut h, "display_open_depth");
    toggle(&mut h);
    assert!(!crate::display::is_open(&ctx));
    both(&mut h, "display_shut_legend");

    // Simulated, the cut stock compared with the part: shut, both legends;
    // open, the cutter, each operation and the cut stock too.
    h.state_mut().playback_for_snapshot(true);
    h.state_mut().set_view_for_snapshot(0, 0.6, u32::MAX);
    {
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        doc.setups.get_mut("top").unwrap().view.transport.color = ColorMode::Compare;
    }
    catch_up(&mut h, 120);
    both(&mut h, "display_simulating_shut");
    toggle(&mut h);
    catch_up(&mut h, 60);
    assert!(
        h.query_by_label("cutter").is_some(),
        "simulated, the cutter"
    );
    both(&mut h, "display_simulating_open");
    {
        let doc = h.state_mut().doc_for_snapshot().unwrap();
        let v = &mut doc.setups.get_mut("top").unwrap().view;
        v.view.color_by = ColorBy::Kind;
        v.transport.color = ColorMode::Material;
    }
    h.state_mut().doc_for_snapshot().unwrap().simulate(false);
    h.run_steps(3);

    // A layout alone: its stocks' outline and its zero; a model alone: its
    // zero. Simulate means nothing to either.
    select(&mut h, Selection::Layout("block".into()));
    settle(&mut h);
    assert!(h.query_by_label("stocks' outline").is_some());
    assert!(h.query_by_label("toolpaths").is_none());
    both(&mut h, "display_layout");
    // The pointer on the layout's zero, its quiet cross, where the view
    // frames this layout: it says what the cross is.
    h.hover_at(egui::pos2(370.0, 709.0));
    // Long enough at rest for a tooltip to show.
    h.run_steps(45);
    shoot(&mut h, "display_layout_zero");
    select(&mut h, Selection::Model("sled_base".into()));
    settle(&mut h);
    assert!(h.query_by_label("zero").is_some());
    assert!(h.query_by_label("stocks' outline").is_none());
    both(&mut h, "display_model");

    // The setup again at the least window: the panel scrolls in what is
    // left of the view, its text still apart.
    select(&mut h, Selection::Setup("top".into()));
    h.set_size(egui::vec2(820.0, 520.0));
    h.run_steps(4);
    shoot(&mut h, "display_least");
    display_text_apart(&mut h, "least");
    toggle(&mut h);
    shoot(&mut h, "display_least_shut");
}

/// The dock under the view ([decision 0093], stage 2), on the example job:
/// Simulate off; on; on and opened; an operation selected with the
/// playhead in it, and outside it; a reading kept and compared; too narrow
/// for its sections side by side, tabs; the app's least width; out of date after an edit, what
/// still stands kept; a setup not generated; a model shown with Simulate
/// on. Dark and light, and no text in the dock over another at the window's
/// size and a narrow one.
///
/// [decision 0093]: ../../../docs/decisions/0093-what-is-shown.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn the_dock() {
    use crate::document::{Selection, Status};
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    let both = |h: &mut Harness<'_, App>, name: &str| {
        h.run_steps(3);
        shoot(h, name);
        camcraft_ui::theme::set_palette(&ctx, light);
        h.run_steps(3);
        shoot(h, &format!("{name}_light"));
        camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
        h.run_steps(3);
    };
    let select = |h: &mut Harness<'_, App>, s: Selection| {
        h.state_mut().select_for_snapshot(s);
        h.run_steps(4);
    };
    let playhead = |h: &mut Harness<'_, App>| h.state_mut().playhead_for_snapshot().unwrap().0;

    // Off: the line alone, the setup as designed.
    select(&mut h, Selection::Setup("top".into()));
    both(&mut h, "dock_off");
    dock_text_apart(&mut h, "off");

    // On: the timeline and the transport, part-way through roughing.
    h.state_mut().playback_for_snapshot(false);
    h.state_mut().set_view_for_snapshot(0, 0.4, u32::MAX);
    catch_up(&mut h, 60);
    both(&mut h, "dock_on");
    dock_text_apart(&mut h, "on");

    // Opened from its control on the line.
    h.get_by_label(crate::dock::OPEN).click();
    h.run_steps(4);
    assert!(crate::dock::opened(&ctx));
    catch_up(&mut h, 60);
    both(&mut h, "dock_opened");
    dock_text_apart(&mut h, "opened");

    // Roughing selected, the playhead in it: it stays.
    let before = playhead(&mut h);
    select(&mut h, Selection::Operation("top".into(), 0));
    assert_eq!(playhead(&mut h), before, "in it, it stays");
    catch_up(&mut h, 60);
    shoot(&mut h, "dock_operation_inside");
    // Finishing selected, the playhead outside it: to its end, the end of
    // the program.
    select(&mut h, Selection::Operation("top".into(), 1));
    let end = playhead(&mut h);
    assert!(end.shown > before.shown && end.fraction == 0.0, "{end:?}");
    catch_up(&mut h, 60);
    shoot(&mut h, "dock_operation_outside");

    // A reading kept, roughing's, and finishing's read against it.
    select(&mut h, Selection::Operation("top".into(), 0));
    click_beside(&mut h, "keep to compare");
    select(&mut h, Selection::Operation("top".into(), 1));
    both(&mut h, "dock_compared");
    // Held apart from the column's top: scrolled, what is scrolled out of
    // sight is still found where it would be, over the line.
    scroll_side(&mut h, 0.0);
    dock_text_apart(&mut h, "compared");
    click_beside(&mut h, "drop");
    scroll_side(&mut h, 0.0);
    select(&mut h, Selection::Setup("top".into()));

    // A narrow window, the graphs and the column still side by side; the
    // app's least, the graphs, what is at the playhead and the figures tabs
    // over the timeline. Each state of the dock in each, held apart.
    for (size, name) in [
        (egui::vec2(1100.0, 820.0), "narrow"),
        (egui::vec2(820.0, 520.0), "least"),
    ] {
        h.set_size(size);
        h.run_steps(4);
        catch_up(&mut h, 60);
        shoot(&mut h, &format!("dock_{name}"));
        dock_text_apart(&mut h, name);
        if name == "least" {
            h.get_by_label("At the playhead").click();
            h.run_steps(4);
            shoot(&mut h, "dock_least_playhead");
            dock_text_apart(&mut h, "least, at the playhead");
            h.get_by_label("Figures").click();
            h.run_steps(4);
            shoot(&mut h, "dock_least_figures");
            dock_text_apart(&mut h, "least, the figures");
            h.get_by_label("Over time").click();
            h.run_steps(3);
        } else {
            assert!(
                h.query_by_label("Figures").is_none(),
                "{name}: side by side, only the graphs' and the program's tabs"
            );
        }
        h.get_by_label(crate::dock::CLOSE).click();
        h.run_steps(3);
        shoot(&mut h, &format!("dock_{name}_on"));
        dock_text_apart(&mut h, &format!("{name}, on"));
        h.state_mut().doc_for_snapshot().unwrap().simulate(false);
        h.run_steps(3);
        shoot(&mut h, &format!("dock_{name}_off"));
        dock_text_apart(&mut h, &format!("{name}, off"));
        h.state_mut().doc_for_snapshot().unwrap().simulate(true);
        h.run_steps(3);
        h.get_by_label(crate::dock::OPEN).click();
        h.run_steps(3);
    }
    h.set_size(egui::vec2(1400.0, 1250.0));
    h.run_steps(4);
    h.get_by_label(crate::dock::CLOSE).click();
    h.run_steps(3);
    assert!(!crate::dock::opened(&ctx));

    // Finishing edited, generated by itself off: roughing still stands and
    // is shown, the dock says the program is out of date and offers
    // Generate, Simulate still on.
    h.state_mut().set_view_for_snapshot(0, 0.6, u32::MAX);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    doc.job.setups[0].operations[1].passes.stepover *= 0.8;
    h.run_steps(4);
    catch_up(&mut h, 60);
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert!(doc.simulating());
    assert_eq!(doc.status("top"), Status::Stale);
    both(&mut h, "dock_out_of_date");
    dock_text_apart(&mut h, "out of date");
    assert!(h.query_by_label("Generate").is_some(), "Generate offered");

    // A setup not generated: its own playhead, the dock says so.
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    let second = doc.add_setup();
    select(&mut h, Selection::Setup(second.clone()));
    let doc = h.state_mut().doc_for_snapshot().unwrap();
    assert_eq!(doc.status(&second), Status::NotRun);
    both(&mut h, "dock_not_generated");
    dock_text_apart(&mut h, "not generated");

    // A model shown, Simulate on: it has no program.
    select(&mut h, Selection::Model("sled_base".into()));
    assert!(h.state_mut().doc_for_snapshot().unwrap().simulating());
    both(&mut h, "dock_model");
    dock_text_apart(&mut h, "a model");
    h.set_size(egui::vec2(820.0, 520.0));
    h.run_steps(4);
    dock_text_apart(&mut h, "a model, narrow");
}

/// The dock's G-code tab ([decision 0121]) on the example job: posted for
/// the machine shown, the line the machine is on lit while it plays and
/// kept in sight; a line clicked, the playhead at the end of its move and
/// the move lit in the view; finishing selected in the tree, its first line
/// in sight; a search; *Resume from here…* and what it asks
/// ([decision 0124]); and the app's least width, where it is a fourth tab.
/// Dark and light, no text in the dock over another.
///
/// [decision 0121]: ../../../docs/decisions/0121-the-program-in-the-app.md
/// [decision 0124]: ../../../docs/decisions/0124-resuming-a-program.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn the_program_tab() {
    use crate::document::Selection;
    use crate::playback::program::{Program, target};
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut()
        .open_job(&ctx, repo("examples/rail-jig.camcraft"));
    settle(&mut h);
    h.state_mut().start_run(&ctx);
    settle(&mut h);
    let (_, colors) = camcraft_ui::themes::BUNDLED
        .iter()
        .find(|(n, _)| *n == "white")
        .unwrap();
    let light = camcraft_ui::desktop::palette_of(colors, false).unwrap();
    let both = |h: &mut Harness<'_, App>, name: &str| {
        h.run_steps(3);
        shoot(h, name);
        camcraft_ui::theme::set_palette(&ctx, light);
        h.run_steps(3);
        shoot(h, &format!("{name}_light"));
        camcraft_ui::theme::set_palette(&ctx, camcraft_ui::theme::Palette::CAMCRAFT);
        h.run_steps(3);
    };
    fn top<R>(
        h: &mut Harness<'_, App>,
        f: impl FnOnce(&mut crate::document::SetupState) -> R,
    ) -> R {
        f(h.state_mut()
            .doc_for_snapshot()
            .unwrap()
            .setups
            .get_mut("top")
            .unwrap())
    }
    // The rows in sight and where each is drawn.
    let drawn = |h: &Harness<'_, App>| {
        h.ctx
            .data(|d| {
                d.get_temp::<(egui::Rect, std::ops::Range<usize>, Vec<(usize, egui::Rect)>)>(
                    egui::Id::new("program-rows"),
                )
            })
            .expect("the program's rows are drawn")
    };

    h.state_mut()
        .select_for_snapshot(Selection::Setup("top".into()));
    h.state_mut().playback_for_snapshot(true);
    h.state_mut().set_view_for_snapshot(0, 0.4, u32::MAX);
    h.run_steps(3);
    h.get_by_label(crate::dock::OPEN).click();
    h.run_steps(3);
    h.get_by_label("G-code").click();
    h.run_steps(3);
    // Posted by the worker.
    settle(&mut h);
    catch_up(&mut h, 60);

    // Playing: the line the machine is on lit, and in sight.
    top(&mut h, |s| {
        assert!(s.program.rows().is_some_and(|r| r.len() > 100), "posted");
        s.view.transport.playing = true;
    });
    h.run_steps(20);
    top(&mut h, |s| s.view.transport.playing = false);
    h.run_steps(3);
    catch_up(&mut h, 60);
    let lit = top(&mut h, |s| Program::lit_row(s).expect("a line lit"));
    let (_, seen, _) = drawn(&h);
    assert!(seen.contains(&lit), "line {lit} lit, {seen:?} in sight");
    both(&mut h, "program_playing");
    dock_text_apart(&mut h, "the program, playing");

    // A line clicked: the playhead at the end of its move, the move lit in
    // the view.
    // A line wholly in sight, half way down, that does a move other than
    // the one under the playhead.
    let (inner, _, rows) = drawn(&h);
    let (row, rect, source) = top(&mut h, |s| {
        let r = s.program.rows().unwrap();
        let whole: Vec<_> = rows
            .iter()
            .filter(|(row, rect)| {
                inner.top() <= rect.top() && rect.bottom() <= inner.bottom() && *row != lit
            })
            .filter_map(|&(row, rect)| Some((row, rect, r.source(row)?)))
            .collect();
        whole
            .get(whole.len() / 2)
            .copied()
            .expect("a line of a move in sight")
    });
    let at = rect.center();
    h.input_mut().events.push(egui::Event::PointerMoved(at));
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
    h.run_steps(3);
    catch_up(&mut h, 60);
    top(&mut h, |s| {
        let scene = &s.ran.as_ref().unwrap().scene;
        assert_eq!(
            Some(s.view.at),
            target(scene, source),
            "row {row}: {source}"
        );
        assert_eq!(Program::lit_row(s), Some(row));
        assert!(Program::lit_move(s).is_some(), "its move lit in the view");
    });
    both(&mut h, "program_clicked");
    // Close, the move lit: the line it does, and where it ends.
    let end = top(&mut h, |s| Program::lit_move(s).expect("lit").1.markers[0]);
    h.state_mut().focus_for_snapshot(end, 12.0);
    h.run_steps(4);
    shoot(&mut h, "program_clicked_near");

    // Finishing selected in the tree: its first line in sight.
    h.state_mut()
        .select_for_snapshot(Selection::Operation("top".into(), 1));
    h.run_steps(4);
    catch_up(&mut h, 60);
    let first = top(&mut h, |s| s.program.rows().unwrap().first_of(1).unwrap());
    let (_, seen, _) = drawn(&h);
    assert!(seen.contains(&first), "line {first}, {seen:?} in sight");
    shoot(&mut h, "program_operation");

    // A search: the rapids found.
    let dock = h
        .ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::new("dock-rect")))
        .unwrap();
    let in_dock = |n: &egui_kittest::Node<'_>| dock.contains_rect(n.rect());
    h.get_all_by_role(egui::accesskit::Role::TextInput)
        .find(in_dock)
        .expect("the search box")
        .click();
    h.run_steps(2);
    h.get_all_by_role(egui::accesskit::Role::TextInput)
        .find(|n| in_dock(n) && n.is_focused())
        .expect("the search box has the keyboard")
        .type_text("g0 x");
    h.run_steps(2);
    shoot(&mut h, "program_search");
    h.run_steps(4);
    {
        use egui_kittest::kittest::NodeT as _;
        let counted = |l: &str| {
            l.split_once(" of ")
                .is_some_and(|(a, b)| a.parse::<usize>().is_ok() && b.parse::<usize>().is_ok())
        };
        let labels: Vec<String> = h
            .query_all_by_label_contains(" of ")
            .filter_map(|n| n.accesskit_node().label().or_else(|| n.value()))
            .collect();
        assert!(
            labels.iter().any(|l| counted(l)),
            "how many found is said: {labels:?}"
        );
    }
    dock_text_apart(&mut h, "the program, searched");

    // Resume from here: the program from the move under the playhead,
    // posted off the window's thread, then what it will write asked about
    // (decision 0124).
    h.get_by_label("Resume from here…").click();
    settle(&mut h);
    h.run_steps(4);
    both(&mut h, "program_resume");
    assert!(
        h.query_by_label_contains("does the rest of").is_some(),
        "the prompt says where it starts"
    );
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert!(h.query_by_label("Write the program").is_none());

    // The app's least width: a fourth tab.
    h.set_size(egui::vec2(820.0, 520.0));
    h.run_steps(4);
    catch_up(&mut h, 60);
    shoot(&mut h, "program_least");
    // Drawn elsewhere, still where it was scrolled to.
    let found = top(&mut h, |s| s.program.rows().unwrap().find("g0 x"));
    let (_, seen, _) = drawn(&h);
    assert!(
        found.iter().any(|r| seen.contains(r)),
        "{found:?}, {seen:?} in sight"
    );
    dock_text_apart(&mut h, "the program, least");
    assert!(h.query_by_label("Figures").is_some(), "four tabs");
    crate::dock::set_tab(&ctx, 0);
}

/// A setup cut tool by tool ([decision 0122]): the held `passes` job's plate,
/// its round pocket traced and engraved with the V-bit and a hole beside it
/// drilled between them as listed. Its panel with *Group by tool* on, before
/// it is generated, the tree listing the operations as listed; generated,
/// the tree listing and numbering them in the order cut, the engraving moved
/// up beside the trace; and its checks, the notes unfolded, the note naming
/// what moved.
///
/// [decision 0122]: ../../../docs/decisions/0122-group-operations-by-tool.md
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn group_by_tool() {
    use crate::document::Selection;

    let dir = output_dir().join("group-by-tool");
    std::fs::create_dir_all(&dir).unwrap();
    let mut job = camcraft_session::read_job(&repo("fixtures/jobs/passes.camcraft")).unwrap();
    for m in &mut job.models {
        let file = std::path::Path::new(&m.path)
            .file_name()
            .unwrap()
            .to_owned();
        m.path = repo("fixtures/step").join(file).display().to_string();
    }
    job.setups.retain(|s| s.name == "plate");
    let setup = &mut job.setups[0];
    let all = std::mem::take(&mut setup.operations);
    for name in ["trace-twice", "drill-held", "engrave"] {
        let mut op = all.iter().find(|o| o.name == name).unwrap().clone();
        if name == "drill-held" {
            op.selection.edges.remove(0);
        }
        setup.operations.push(op);
    }
    setup.group_by_tool = true;
    job.machines
        .retain(|o| o.programs.iter().any(|e| e.setup == "plate"));
    for o in &mut job.machines {
        o.programs.retain(|e| e.setup == "plate");
    }
    let path = dir.join("group-by-tool.camcraft");
    camcraft_session::write_job(&path, &job).unwrap();

    let mut h = harness();
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_job(&ctx, path);
    settle(&mut h);
    if let Some(doc) = h.state_mut().doc_for_snapshot() {
        doc.select(Selection::Setup("plate".into()));
        doc.active = Some("plate".into());
    }
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), 0_usize));
    h.run_steps(3);
    shoot(&mut h, "group_by_tool_listed");

    h.state_mut().start_run(&ctx);
    settle(&mut h);
    h.run_steps(3);
    let order = h.state_mut().doc_for_snapshot().unwrap().cut_order("plate");
    assert_eq!(order, [0, 2, 1]);
    shoot(&mut h, "group_by_tool_cut");

    h.state_mut().checks_for_snapshot(true);
    h.run_steps(4);
    // The notes, CC262 among them, are folded away: unfolded.
    h.get_by_label_contains("checks passed").click();
    h.run_steps(3);
    assert!(
        h.query_by_label_contains("cut tool by tool").is_some()
            || h.query_by_label_contains("fewer tool change").is_some(),
        "the note says what moved"
    );
    shoot(&mut h, "group_by_tool_checks");
    h.state_mut().checks_for_snapshot(false);
}
