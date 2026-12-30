//! The lists of tools: the tool library, the picker and a machine's tool
//! table, holding tools named as makers name them, in folders that hold the
//! same cutters again.

use super::*;
use camcraft_job::{Machine, MaterialKind, Preset, TableTool, ToolKind, ToolSpec};
use camcraft_session::library::Folder;

/// A library as one fills up: eleven bits by their makers' codes, at the top
/// and again in a folder for a machine, and the System library.
fn library() -> Folder {
    let mut root = Folder {
        folders: [(
            camcraft_session::library::system::SYSTEM.to_string(),
            camcraft_session::library::system::system_library(),
        )]
        .into(),
        ..Folder::default()
    };
    let bits = [
        (
            "SP-1504",
            ToolKind::Cone,
            12.7,
            2,
            "90 degree V groove - carbide tipped",
        ),
        ("3-8 up flat", ToolKind::Flat, 9.525, 2, "3/8 up flat"),
        (
            "425-CM250",
            ToolKind::Flat,
            6.35,
            2,
            "425-CM250 coated 1/4\" spiral compression bit",
        ),
        (
            "425-DC250",
            ToolKind::Flat,
            6.35,
            2,
            "425-DC250 coated 1/4\" down-cut spiral bit",
        ),
        (
            "535-RB375",
            ToolKind::Ball,
            9.525,
            2,
            "3/8\" ball nose up-cut spiral bit - 1/2\" shank",
        ),
        (
            "RB4-125UP",
            ToolKind::Ball,
            3.175,
            2,
            "1/8\" ball nose up-cut spiral bit",
        ),
        (
            "RF4-125UP",
            ToolKind::Flat,
            3.175,
            2,
            "1/8\" up-cut spiral bit",
        ),
        (
            "RF4-250UP",
            ToolKind::Flat,
            6.35,
            3,
            "1/4\" up-cut spiral bit",
        ),
        (
            "BB-5075",
            ToolKind::Bullnose,
            19.05,
            2,
            "3/4\" bowl bit - 1/2\" shank",
        ),
        (
            "W-6210",
            ToolKind::Flat,
            25.4,
            3,
            "1 inch spoilboard cutter - carbide tipped",
        ),
        ("6 mm", ToolKind::Flat, 6.0, 1, ""),
    ];
    let shop = root.create(&[], "Shop router").unwrap();
    for folder in [Vec::new(), shop] {
        for (i, (name, kind, diameter, flutes, comment)) in bits.into_iter().enumerate() {
            let tool = ToolSpec {
                id: Some(format!("{i}-{}", folder.len())),
                kind,
                diameter,
                corner: if kind == ToolKind::Bullnose { 6.0 } else { 0.0 },
                angle: (kind == ToolKind::Cone).then_some(90.0),
                flutes: Some(flutes),
                comment: comment.into(),
                vendor: Some("A bit maker".into()),
                presets: vec![Preset {
                    name: "hardwood".into(),
                    material: Some(MaterialKind::Hardwood),
                    rpm: Some(18_000),
                    feed: Some(2400.0),
                    ..Preset::default()
                }],
                ..ToolSpec::default()
            };
            root.at_mut(&folder)
                .unwrap()
                .tools
                .insert(name.into(), tool);
        }
    }
    root
}

/// A router with ten of the library's tools in its table.
fn router(tools: &Folder) -> Machine {
    let mut m = Machine {
        post: "masso".into(),
        ..Machine::default()
    };
    for (n, (name, tool)) in (1..).zip(tools.tools.iter().take(10)) {
        m.tool_table.insert(n, TableTool::of(name.clone(), tool));
    }
    m
}

fn type_text<S>(h: &mut Harness<'_, S>, text: &str) {
    h.input_mut().events.push(egui::Event::Text(text.into()));
    h.run_steps(4);
}

/// The tool library, all of it, then searched; and the picker over an
/// operation: the library's tools, searched, and at a narrow window.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn tool_lists() {
    let dir = output_dir().join("tool-lists");
    for (suffix, size) in [
        ("", egui::vec2(1400.0, 900.0)),
        ("_narrow", egui::vec2(900.0, 640.0)),
    ] {
        let mut h = harness_of(size, 1.0);
        h.run_steps(2);
        h.state_mut().own_libraries_for_snapshot(&dir);
        let ctx = h.ctx.clone();
        h.state_mut()
            .open_job(&ctx, repo("examples/rail-jig.camcraft"));
        settle(&mut h);
        let tools = library();
        let machine = router(&tools);
        h.state_mut().loaded_for_snapshot(tools, |machines| {
            machines.insert("My router".into(), machine);
        });
        // Long enough for the list to scroll to the tool selected.
        h.run_steps(40);
        shoot(&mut h, &format!("tool_list_library{suffix}"));
        h.get_by_label("Tools").click();
        h.run_steps(4);

        let setup = h.state_mut().doc_for_snapshot().unwrap().job.setups[0]
            .name
            .clone();
        // The machine the setup is cut on holds ten of them.
        let loaded = router(&library()).tool_table;
        let job = &mut h.state_mut().doc_for_snapshot().unwrap().job;
        job.machines[0].spec.tool_table = loaded;
        h.state_mut().pick_tool_for_snapshot(Some((&setup, 0)));
        h.run_steps(40);
        h.get_by_label_contains("On router (").click();
        h.run_steps(6);
        shoot(&mut h, &format!("tool_list_picker_machine{suffix}"));
        h.get_by_label_contains("In this job (").click();
        // Many frames: a window that grows a little each frame only shows
        // after a while.
        h.run_steps(60);
        shoot(&mut h, &format!("tool_list_picker_job{suffix}"));
        h.get_by_label_contains("Tool library (").click();
        h.run_steps(6);
        shoot(&mut h, &format!("tool_list_picker{suffix}"));
        type_text(&mut h, "hardwood 1/4");
        h.key_press(egui::Key::ArrowDown);
        h.run_steps(4);
        shoot(&mut h, &format!("tool_list_picker_searched{suffix}"));
    }
}

/// A machine's tool table of ten tools, at the window's ordinary size and
/// its least.
#[test]
#[ignore = "renders to PNG for looking at; run with --features ui-snapshots"]
fn tool_list_machine() {
    let tools = library();
    for (suffix, size) in [
        ("", egui::vec2(1080.0, 760.0)),
        ("_narrow", egui::vec2(860.0, 500.0)),
    ] {
        let path = output_dir().join("snapshot-tool-list-machine.toml");
        let mut manager = crate::machines::MachineManager::with_library(path);
        manager.show_for_snapshot("My router", router(&tools));
        let mut h = machine_window(manager, size, Some(tools.clone()));
        h.get_by_label("Tools").click();
        h.run_steps(4);
        shoot(&mut h, &format!("tool_list_machine{suffix}"));
    }
}
