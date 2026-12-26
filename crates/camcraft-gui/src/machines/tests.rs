//! The machine library's tests: what its edits do to it, that the System
//! machines stay as they are, and that the library saves itself.

use std::path::PathBuf;

use camcraft_core::job::{HolderSegment, Machine, TableTool, ToolSpec};

use super::tool_table::{loaded_on, renumber};
use super::{MachineManager, Which};
use crate::ui::widgets::Level;

/// A path no other test writes to, its file not there yet.
fn fresh(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-mm-{name}-{}", std::process::id()));
    let path = dir.join("machines.toml");
    let _ = std::fs::remove_file(&path);
    path
}

fn mine(name: &str) -> Which {
    Which::Mine(name.into())
}

/// A new library has no machines of the person's, the System ones beside it,
/// and nothing to save.
#[test]
fn a_new_library_has_only_the_system_machines() {
    let path = fresh("new");
    let mut m = MachineManager::with_library(path.clone());
    assert!(m.library.edited.is_empty());
    assert_eq!(m.system.len(), camcraft_session::builtin_machines().len());
    m.save_library();
    assert!(!path.exists(), "nothing edited, nothing written");
}

/// A machine edited is written as soon as it is kept, with nothing to press,
/// and read back as it was; the System machines are never written.
#[test]
fn the_library_saves_itself() {
    let path = fresh("save");
    let mut m = MachineManager::with_library(path.clone());
    m.new_machine();
    assert_eq!(m.selected, Some(mine("machine")));
    m.library.edit().get_mut("machine").unwrap().spindle = "ER11".into();
    m.save_library();
    assert!(!m.dirty());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        !text.contains("ISO30"),
        "no System machine is saved: {text}"
    );
    let again = MachineManager::with_library(path);
    assert_eq!(again.library.edited["machine"].spindle, "ER11");
}

/// A machine's spindle figures are saved with it and read back as they were,
/// each written only when given; a spindle slower at its fastest than at its
/// slowest holds the save back, saying why.
#[test]
fn the_spindle_is_saved_with_the_machine() {
    let path = fresh("spindle");
    let mut m = MachineManager::with_library(path.clone());
    let mill = camcraft_session::builtin_machine("Langmuir MR-1").unwrap();
    let mine = Machine { id: None, ..mill };
    m.library.edit().insert("mill".into(), mine.clone());
    m.save_library();
    let text = std::fs::read_to_string(&path).unwrap();
    for key in [
        "max_rpm = 8000",
        "power = 2.5",
        "rated_rpm = 5030",
        "reverses = false",
    ] {
        assert!(text.contains(key), "{key}: {text}");
    }
    assert!(text.contains("coolant = [\"flood\"]"), "{text}");
    assert!(!text.contains("rough_conventional"), "{text}");
    let again = MachineManager::with_library(path.clone());
    assert_eq!(again.library.edited["mill"], mine);
    m.library.edit().get_mut("mill").unwrap().min_rpm = Some(9000);
    m.save_library();
    assert_eq!(
        m.library_unsaved.as_deref(),
        Some("machine 'mill': its spindle's slowest speed must not be above its fastest")
    );
}

/// What the Spindle tab says of the torque its figures give: constant to the
/// speed it has all its power from, then falling, or the same at every speed
/// where that is its fastest; nothing where it says no power.
#[test]
fn the_spindle_tab_says_its_torque() {
    let mill = camcraft_session::builtin_machine("Langmuir MR-1").unwrap();
    assert_eq!(
        super::editor::torque_said(&mill).as_deref(),
        Some(
            "Your spindle's torque is 4.75 N·m up to 5030 rev/min. It falls to 2.98 N·m at 8000 rev/min."
        )
    );
    let router = Machine {
        power: Some(2.2),
        max_rpm: Some(24000),
        ..Machine::default()
    };
    assert_eq!(
        super::editor::torque_said(&router).as_deref(),
        Some("Your spindle's torque is 0.88 N·m at every speed up to 24000 rev/min.")
    );
    assert_eq!(super::editor::torque_said(&Machine::default()), None);
}

/// A machine no job would take holds the save back, and says why, until it
/// is fixed.
#[test]
fn a_bad_machine_is_not_saved() {
    let path = fresh("bad");
    let mut m = MachineManager::with_library(path.clone());
    let bad = Machine {
        nose: vec![HolderSegment::cylinder(35.0, 0.0)],
        ..Machine::default()
    };
    m.library.edit().insert("router".into(), bad);
    m.save_library();
    assert!(m.dirty());
    assert_eq!(
        m.library_unsaved.as_deref(),
        Some("machine 'router': nose segment 1 needs positive diameters and a length")
    );
    assert!(!path.exists());
    m.library.edit().get_mut("router").unwrap().nose[0].length = 19.5;
    m.save_library();
    assert!(!m.dirty() && m.library_unsaved.is_none());
}

/// A library file that could not be read is never written over.
#[test]
fn an_unreadable_library_is_not_written_over() {
    let path = fresh("unread");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "this is not toml [").unwrap();
    let mut m = MachineManager::with_library(path.clone());
    assert!(m.library_error.is_some());
    m.new_machine();
    m.save_library();
    assert!(m.dirty());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "this is not toml ["
    );
}

/// A System machine cannot be deleted, renamed or changed; copied out, it is
/// the person's to change, under its own name, and selected, another machine
/// with an id of its own.
#[test]
fn a_system_machine_is_copied_out_not_changed() {
    let mut m = MachineManager::with_library(fresh("system"));
    let (name, machine) = m.system[0].clone();
    let which = Which::System(name.to_string());
    m.delete(&which);
    assert!(
        m.message.as_ref().is_some_and(|s| s.level == Level::Err),
        "{:?}",
        m.message
    );
    m.duplicate(&which);
    assert_eq!(m.selected, Some(mine(name)));
    let copy = &m.library.edited[name];
    assert!(copy.same_but_id(&machine));
    assert!(copy.id.is_some() && copy.id != machine.id, "{:?}", copy.id);
    m.duplicate(&which);
    let again = &m.library.edited[&format!("{name}-2")];
    assert!(again.id.is_some() && again.id != m.library.edited[name].id);
    assert_eq!(m.system[0].1, machine, "the System machine is as it was");
}

/// A rename onto a taken name or none is refused, the machine keeping its
/// name; a rename keeps the machine selected under its new name.
#[test]
fn a_machine_is_renamed_only_to_a_free_name() {
    let mut m = MachineManager::with_library(fresh("rename"));
    m.new_machine();
    m.new_machine();
    assert_eq!(m.library.edited.len(), 2);
    assert!(m.rename("machine-2", "machine").is_err());
    assert!(m.library.edited.contains_key("machine-2"));
    assert_eq!(m.selected, Some(mine("machine-2")));
    assert!(m.rename("machine-2", "   ").is_err());
    assert!(m.library.edited.contains_key("machine-2"));
    m.rename("machine-2", " my router ").unwrap();
    assert!(m.library.edited.contains_key("my router"));
    assert_eq!(m.selected, Some(mine("my router")));
}

/// A machine deleted comes back on undo, and goes again on redo; the machine
/// selected is let go when it goes.
#[test]
fn a_deleted_machine_comes_back_on_undo() {
    let mut m = MachineManager::with_library(fresh("undo"));
    m.new_machine();
    m.library.checkpoint();
    m.duplicate(&mine("machine"));
    m.library.checkpoint();
    assert_eq!(m.selected, Some(mine("machine-copy")));
    m.delete(&mine("machine-copy"));
    m.library.checkpoint();
    assert_eq!(m.selected, None);
    m.undo();
    assert!(m.library.edited.contains_key("machine-copy"));
    m.select(Some(mine("machine-copy")));
    m.redo();
    assert!(!m.library.edited.contains_key("machine-copy"));
    assert_eq!(m.selected, None, "let go with the machine");
    m.undo();
    m.undo();
    m.undo();
    assert!(m.library.edited.is_empty(), "before any was made");
    assert!(!m.library.can_undo());
}

/// A flat end mill `diameter` across, of the tool library, its id `id`.
fn cutter(id: &str, diameter: f64) -> ToolSpec {
    ToolSpec {
        id: Some(id.into()),
        diameter,
        ..ToolSpec::default()
    }
}

/// The machine library with one machine, `router`, whose table holds
/// `rougher` as T3 and `finisher` as T5.
fn loaded(name: &str) -> MachineManager {
    let mut m = MachineManager::with_library(fresh(name));
    m.new_machine();
    m.rename("machine", "router").unwrap();
    m.library.checkpoint();
    for (n, name, id, d) in [(3, "rougher", "a", 6.0), (5, "finisher", "b", 3.0)] {
        m.load_tool("router", Some(n), TableTool::of(name, &cutter(id, d)));
    }
    m
}

/// The names in `router`'s tool table, by number.
fn held(m: &MachineManager) -> Vec<(u32, String)> {
    let table = &m.library.edited["router"].tool_table;
    table.iter().map(|(n, t)| (*n, t.name.clone())).collect()
}

fn as_held(rows: &[(u32, &str)]) -> Vec<(u32, String)> {
    rows.iter().map(|(n, t)| (*n, (*t).to_string())).collect()
}

/// A number typed that another tool has swaps the two, so none is lost; a
/// free one moves the tool.
#[test]
fn a_taken_tool_number_swaps_the_two_tools() {
    let mut table = loaded("swap").library.edited["router"].tool_table.clone();
    let names = |t: &std::collections::BTreeMap<u32, TableTool>| {
        t.iter()
            .map(|(n, t)| (*n, t.name.clone()))
            .collect::<Vec<_>>()
    };
    renumber(&mut table, 3, 5);
    assert_eq!(names(&table), as_held(&[(3, "finisher"), (5, "rougher")]));
    renumber(&mut table, 3, 8);
    assert_eq!(names(&table), as_held(&[(5, "rougher"), (8, "finisher")]));
    renumber(&mut table, 5, 5);
    renumber(&mut table, 1, 5);
    assert_eq!(names(&table), as_held(&[(5, "rougher"), (8, "finisher")]));
}

/// A tool added goes one above the highest number, not into a gap; one put
/// under a number takes the place of the tool there; each is saved, is one
/// step to undo, and is said. The same library tool is not loaded twice.
#[test]
fn a_tool_is_loaded_in_a_machine_and_undone() {
    let mut m = loaded("load");
    m.load_tool("router", None, TableTool::of("vee", &cutter("c", 10.0)));
    let three = as_held(&[(3, "rougher"), (5, "finisher"), (6, "vee")]);
    assert_eq!(held(&m), three);
    assert!(!m.dirty(), "saved");
    m.load_tool("router", Some(5), TableTool::of("ball", &cutter("d", 4.0)));
    assert_eq!(
        held(&m),
        as_held(&[(3, "rougher"), (5, "ball"), (6, "vee")])
    );
    m.undo();
    assert_eq!(held(&m), three, "one step");

    m.load_tool("router", None, TableTool::of("vee", &cutter("c", 10.0)));
    assert_eq!(held(&m), three, "refused");
    let said = m.message.as_ref().unwrap();
    assert_eq!(said.level, Level::Err);
    assert!(said.text.contains("already T6"), "{}", said.text);
    // Put back under the number it has, it is as it was.
    m.load_tool("router", Some(6), TableTool::of("vee", &cutter("c", 10.0)));
    assert_eq!(held(&m), three);
    m.undo();
    m.undo();
    assert_eq!(held(&m), as_held(&[(3, "rougher")]), "the finisher's");
}

/// The tool library says where a tool is loaded: the tool itself, and a copy
/// of it of the same name and shape; not one of its name and another shape.
#[test]
fn a_tool_and_its_copies_are_loaded_as_one_number() {
    let m = loaded("where");
    let machines = [("router".to_string(), m.library.edited["router"].clone())];
    let on = |name: &str, tool: &ToolSpec| loaded_on(&machines, name, tool);
    assert_eq!(on("renamed", &cutter("a", 6.0)), [("router", 3)], "by id");
    assert_eq!(on("rougher", &cutter("z", 6.0)), [("router", 3)], "a copy");
    assert!(on("rougher", &cutter("z", 8.0)).is_empty(), "another size");
    assert!(on("other", &cutter("z", 6.0)).is_empty(), "another name");
}
