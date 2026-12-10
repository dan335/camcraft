//! The manager's tests: what its edits do to the library, and that the library
//! saves itself.

use std::path::Path;

use camcraft_core::job::ToolSpec;
use camcraft_session::library::system::SYSTEM;
use camcraft_session::library::{Folder, FolderPath, Library};

use super::ToolManager;
use super::library::fill_for_snapshot;
use super::tree::TreeAction;
use crate::ui::widgets::Level;
use crate::undo::Edited;

fn tools(names: &[&str]) -> Folder {
    Folder {
        tools: names
            .iter()
            .map(|n| ((*n).to_string(), ToolSpec::default()))
            .collect(),
        ..Folder::default()
    }
}

#[test]
fn a_rename_onto_a_taken_name_or_nothing_is_refused() {
    let mut set = Edited::new(tools(&["a", "b"]));
    assert!(set.rename(&[], "a", "b").is_err());
    assert!(set.rename(&[], "a", "  ").is_err());
    assert_eq!(set.edited.tools.len(), 2);
    set.rename(&[], "a", "c").unwrap();
    assert!(set.edited.tools.contains_key("c"));
}

/// A tool deleted from the library comes back on undo, and goes again on
/// redo; the tool selected is let go when it goes.
#[test]
fn a_deleted_tool_comes_back_on_undo() {
    let mut m = manager("undo");
    m.library
        .edit()
        .tools
        .insert("flat-6".into(), ToolSpec::default());
    m.library.checkpoint();
    m.select(Some((Vec::new(), "flat-6".into())));
    m.delete(&[], "flat-6");
    m.library.checkpoint();
    assert!(!m.library.edited.tools.contains_key("flat-6"));
    assert!(m.library.can_undo() && !m.library.can_redo());

    m.undo();
    assert!(m.library.edited.tools.contains_key("flat-6"));
    assert!(m.library.can_redo());
    m.select(Some((Vec::new(), "flat-6".into())));
    m.redo();
    assert!(!m.library.edited.tools.contains_key("flat-6"));
    assert_eq!(m.selected, None, "let go with the tool");
    m.undo();
    m.undo();
    assert!(m.library.edited.tools.is_empty(), "before it was added");
    assert!(!m.library.can_undo());
}

fn manager(name: &str) -> ToolManager {
    let dir = std::env::temp_dir().join(format!("camcraft-tm-{name}-{}", std::process::id()));
    ToolManager::with_library(dir.join("never-written.toml"))
}

/// A tool maker's CSV library lands in the folder showing, selected, and said
/// so; a file that is not one is said to be not one.
#[test]
fn a_csv_library_is_imported_into_the_folder_showing() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tools");
    let mut m = manager("import");
    let folder = m.library.edit().create(&[], "onefinity").unwrap();
    m.folder = folder.clone();
    m.import_csv(&fixtures.join("srf4-250up.csv"));
    let tool = &m.library.edited.at(&folder).unwrap().tools["SRF4-250UP"];
    assert_eq!(tool.presets.len(), 4);
    assert_eq!(m.selected, Some((folder, "SRF4-250UP".to_string())));
    let said = m.message.clone().unwrap();
    assert_eq!(said.level, Level::Ok);
    assert_eq!(
        said.text,
        "srf4-250up.csv: 1 tool added · hover for details"
    );
    assert_eq!(said.detail, ["added SRF4-250UP"]);

    m.import_csv(&fixtures.join("../step/sled_base.step"));
    assert!(
        m.message.as_ref().is_some_and(|s| s.level == Level::Err),
        "{:?}",
        m.message
    );
}

/// An import that leaves rows out still brings the rest in: it says so as a
/// warning, not an error, with counts short enough for the status bar and each
/// tool and skip on its own line for the hover.
#[test]
fn rows_left_out_of_an_import_are_a_warning_listed_on_hover() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tools");
    let text = std::fs::read_to_string(fixtures.join("srf4-250up.csv")).unwrap();
    // The last of its four rows made a tool type this build cannot cut with.
    let at = text.rfind("\"flat end mill\"").unwrap();
    let text = format!(
        "{}\"probe\"{}",
        &text[..at],
        &text[at + "\"flat end mill\"".len()..]
    );
    let dir = std::env::temp_dir().join(format!("camcraft-tm-skip-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("mixed.csv");
    std::fs::write(&file, text).unwrap();

    let mut m = manager("skip");
    let folder = m.library.edit().create(&[], "onefinity").unwrap();
    m.folder = folder.clone();
    m.import_csv(&file);
    assert_eq!(
        m.library.edited.at(&folder).unwrap().tools["SRF4-250UP"]
            .presets
            .len(),
        3
    );
    let said = m.message.clone().unwrap();
    assert_eq!(said.level, Level::Warn);
    assert_eq!(
        said.text,
        "mixed.csv: 1 tool added, 1 skipped · hover for details"
    );
    assert_eq!(
        said.detail,
        [
            "added SRF4-250UP",
            "skipped row 5: 'probe' tools are not supported yet"
        ]
    );

    // Again: nothing new, which is not a warning of its own.
    m.import_csv(&file);
    let said = m.message.clone().unwrap();
    assert_eq!(
        said.text,
        "mixed.csv: 1 tool already there, 1 skipped · hover for details"
    );
    assert_eq!(said.detail[0], "'SRF4-250UP' already has these presets");
    let _ = std::fs::remove_file(&file);
}

/// Moving the tool being edited keeps it selected where it went, and a folder
/// renamed under the selection carries it along.
#[test]
fn the_selection_follows_moves_and_renames() {
    let mut m = manager("follow");
    fill_for_snapshot(m.library.edit());
    let flat = vec!["machine_01".to_string(), "flat".to_string()];
    m.select(Some((flat.clone(), "flat-6".into())));
    let ball = vec!["machine_01".to_string(), "ball".to_string()];
    m.move_tool(&flat, "flat-6", &ball);
    assert_eq!(m.selected, Some((ball.clone(), "flat-6".into())));
    m.folder = ball.clone();
    m.apply(TreeAction::Rename(
        vec!["machine_01".into()],
        "router".into(),
    ));
    let moved = vec!["router".to_string(), "ball".to_string()];
    assert_eq!(m.folder, moved);
    assert_eq!(m.selected, Some((moved.clone(), "flat-6".into())));
    assert!(m.selected_tool().is_some());
}

/// A folder with tools in it is deleted only once confirmed; an empty one at
/// once.
#[test]
fn deleting_a_full_folder_asks_first() {
    let mut m = manager("delete");
    fill_for_snapshot(m.library.edit());
    m.apply(TreeAction::Delete(vec!["machine_02".into()]));
    assert!(m.confirm_delete.is_some());
    assert!(m.library.edited.at(&["machine_02".into()]).is_some());
    let empty = m.library.edit().create(&[], "empty").unwrap();
    m.apply(TreeAction::Delete(empty.clone()));
    assert!(m.library.edited.at(&empty).is_none());
}

/// A library edit is written as soon as it is kept, with nothing to press.
#[test]
fn the_library_saves_itself() {
    let dir = std::env::temp_dir().join(format!("camcraft-tm-lib-{}", std::process::id()));
    let path = dir.join("library.toml");
    let _ = std::fs::remove_file(&path);
    let mut m = ToolManager::with_library(path.clone());
    let folder = m.library.edit().create(&[], "machine_01").unwrap();
    m.library
        .edit()
        .at_mut(&folder)
        .unwrap()
        .tools
        .insert("flat-6".into(), ToolSpec::default());
    m.save_library();
    assert!(!m.library.dirty());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        !text.contains(SYSTEM),
        "the System library is not saved: {text}"
    );
    let again = ToolManager::with_library(path);
    assert!(
        again
            .library
            .edited
            .at(&folder)
            .unwrap()
            .tools
            .contains_key("flat-6")
    );
}

/// A tool that does not check clean holds the save back, and says why, until
/// it is fixed.
#[test]
fn a_bad_library_tool_is_not_saved() {
    let dir = std::env::temp_dir().join(format!("camcraft-tm-bad-{}", std::process::id()));
    let path = dir.join("library.toml");
    let _ = std::fs::remove_file(&path);
    let mut m = ToolManager::with_library(path.clone());
    let bad = ToolSpec {
        diameter: -1.0,
        ..ToolSpec::default()
    };
    m.library.edit().tools.insert("bad".into(), bad);
    m.save_library();
    assert!(m.library.dirty());
    assert!(m.library_unsaved.is_some());
    assert!(!path.exists());
    m.library.edit().tools.get_mut("bad").unwrap().diameter = 6.0;
    m.save_library();
    assert!(!m.library.dirty());
    assert!(m.library_unsaved.is_none());
}

/// A library file that could not be read is never written over.
#[test]
fn an_unreadable_library_is_not_written_over() {
    let dir = std::env::temp_dir().join(format!("camcraft-tm-unread-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("library.toml");
    std::fs::write(&path, "this is not toml [").unwrap();
    let mut m = ToolManager::with_library(path.clone());
    assert!(m.library_error.is_some());
    assert_eq!(
        m.library.edited.at(&[SYSTEM.into()]).map(Folder::count),
        Some(94),
        "the System library is there all the same"
    );
    m.library
        .edit()
        .tools
        .insert("flat-6".into(), ToolSpec::default());
    m.save_library();
    assert!(m.library.dirty());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "this is not toml ["
    );
}

fn system(sub: &str) -> FolderPath {
    vec![SYSTEM.to_string(), sub.to_string()]
}

/// A library with nothing in it yet has the System library, and nothing to
/// save.
#[test]
fn a_new_library_has_the_system_bits() {
    let m = manager("fresh");
    // Twenty-three router bits and seventy-one tools for metal.
    assert_eq!(m.library.edited.count(), 94);
    assert!(!m.dirty());
    assert_eq!(
        m.library.next_number(),
        1,
        "its numbers are not the person's"
    );
}

/// Nothing in the System library can be deleted, renamed, moved or added to;
/// a bit moved out of it is copied.
#[test]
fn the_system_library_cannot_be_changed() {
    let mut m = manager("locked");
    let mine = m.library.edit().create(&[], "machine_01").unwrap();
    let ends = system("End mills");
    let before = m.library.edited.at(&[SYSTEM.into()]).unwrap().clone();

    m.delete(&ends, "1/4 upcut");
    m.apply(TreeAction::Delete(ends.clone()));
    m.apply(TreeAction::Rename(ends.clone(), "mine".into()));
    m.apply(TreeAction::NewIn(ends.clone()));
    m.folder = ends.clone();
    m.new_tool();
    m.move_tool(&mine, "nothing", &ends);
    m.move_tool(&ends, "1/4 upcut", &mine);
    assert!(
        m.message
            .as_ref()
            .is_some_and(|s| s.level == Level::Ok && s.text.contains("copied")),
        "{:?}",
        m.message
    );

    assert_eq!(m.library.edited.at(&[SYSTEM.into()]).unwrap(), &before);
    assert!(
        m.library
            .edited
            .at(&mine)
            .unwrap()
            .tools
            .contains_key("1/4 upcut")
    );
}

/// Copying a bit out puts it, numbered as the person's next, in the folder of
/// theirs last shown, and shows it there to be changed; and it is saved.
#[test]
fn a_system_bit_is_copied_to_the_folder_last_shown() {
    let dir = std::env::temp_dir().join(format!("camcraft-tm-copy-{}", std::process::id()));
    let path = dir.join("library.toml");
    let _ = std::fs::remove_file(&path);
    let mut m = ToolManager::with_library(path.clone());
    m.library.edit().tools.insert(
        "mine".into(),
        ToolSpec {
            number: 4,
            ..ToolSpec::default()
        },
    );
    let folder = m.library.edit().create(&[], "machine_01").unwrap();
    m.apply(TreeAction::Select(folder.clone()));
    let balls = system("Ball");
    m.apply(TreeAction::Select(balls.clone()));
    m.duplicate(&balls, "1/8 ball");
    m.duplicate(&balls, "1/8 ball");

    let here = &m.library.edited.at(&folder).unwrap().tools;
    assert_eq!(here["1/8 ball"].number, 5);
    assert_eq!(here["1/8 ball-2"].number, 6);
    assert_eq!(here["1/8 ball"].presets.len(), 4);
    assert_eq!(m.folder, folder);
    assert_eq!(m.selected, Some((folder.clone(), "1/8 ball-2".into())));

    m.save_library();
    assert!(!m.dirty());
    let saved = Library::load(&path).unwrap();
    assert_eq!(saved.root.at(&folder).unwrap().tools.len(), 2);
    assert!(saved.root.at(&[SYSTEM.into()]).is_none());
}

/// A tool made in the app has an id of its own: a new one, a duplicate, and a
/// System bit copied out, which is the person's own then, not the bit; a
/// tool moved or renamed keeps its id.
#[test]
fn a_tool_made_here_has_an_id_of_its_own() {
    let mut m = manager("ids");
    m.new_tool();
    let id = |m: &ToolManager, folder: &[String], name: &str| {
        m.library.edited.at(folder).unwrap().tools[name].id.clone()
    };
    let first = id(&m, &[], "tool").unwrap();
    m.duplicate(&[], "tool");
    let copy = id(&m, &[], "tool-copy").unwrap();
    assert_ne!(copy, first, "a duplicate is another tool");
    let balls = system("Ball");
    m.duplicate(&balls, "1/8 ball");
    let out = id(&m, &[], "1/8 ball").unwrap();
    assert_ne!(
        Some(out),
        id(&m, &balls, "1/8 ball"),
        "a bit copied out is the person's own"
    );
    let folder = m.library.edit().create(&[], "machine_01").unwrap();
    m.move_tool(&[], "tool", &folder);
    m.library.rename(&folder, "tool", "six").unwrap();
    assert_eq!(id(&m, &folder, "six"), Some(first.clone()));
    let (at, name, _) = m.library.edited.find_id(&first).unwrap();
    assert_eq!((at, name), (folder, "six"));
}

/// A new tool made while a job in steel is open turns as mild steel wants
/// on the job's machine, not at 18 000 rev/min: a 6 mm tool, carbide as it
/// does not say, at 30 m/min, 1 591 rev/min on the MR-1. With no job open,
/// or one in wood, as before.
#[test]
fn a_new_tool_in_a_steel_job_turns_as_steel_wants() {
    use crate::tools::editor::WorkFor;
    use camcraft_core::job::{Material, MaterialKind};
    let rpm = |work_for: WorkFor| {
        let name = format!("metal-rpm-{:?}", work_for.material.map(|m| m.kind));
        let mut m = manager(&name);
        m.work_for = work_for;
        m.new_tool();
        m.library.edited.at(&[]).unwrap().tools["tool"].rpm
    };
    assert_eq!(rpm(WorkFor::default()), 18000);
    let mr1 = camcraft_session::builtin_machine("Langmuir MR-1").unwrap();
    assert_eq!(
        rpm(WorkFor {
            material: Some(Material::of(MaterialKind::Steel)),
            machine: Some(("MR-1".into(), mr1.clone())),
        }),
        1591
    );
    assert_eq!(
        rpm(WorkFor {
            material: Some(Material::of(MaterialKind::Hardwood)),
            machine: Some(("MR-1".into(), mr1)),
        }),
        18000
    );
}

/// An id given for a job to follow a tool is no edit to undo: undoing the
/// library's edits before it leaves it, and it is saved with the library.
#[test]
fn an_id_given_is_not_undone() {
    let dir = fresh_dir("give-id");
    let path = dir.join("tools.toml");
    let mut lib = Library::default();
    lib.root.tools.insert("old".into(), ToolSpec::default());
    lib.save(&path).unwrap();
    let mut m = ToolManager::with_library(path.clone());
    m.library.edit().tools.get_mut("old").unwrap().rpm = 12000;
    m.library.checkpoint();
    let id = m.give_id(&[], "old").unwrap();
    assert_eq!(m.give_id(&[], "old").as_deref(), Some(id.as_str()), "once");
    m.save_library();
    assert_eq!(
        Library::load(&path).unwrap().root.tools["old"]
            .id
            .as_deref(),
        Some(id.as_str()),
        "saved"
    );
    m.undo();
    assert_eq!(m.library.edited.tools["old"].rpm, 18000, "the edit undone");
    assert_eq!(
        m.library.edited.tools["old"].id.as_deref(),
        Some(id.as_str()),
        "the id kept"
    );
    // A System bit has its own already.
    let balls = system("Ball");
    assert_eq!(
        m.give_id(&balls, "1/8 ball"),
        Some(camcraft_session::library::system_id("1/8 ball"))
    );
}

/// Two tools of a file edited by hand with one id: the later is read as
/// having none, and the status bar says which.
#[test]
fn a_repeated_id_is_said() {
    let dir = fresh_dir("repeated");
    let path = dir.join("tools.toml");
    let with = ToolSpec {
        id: Some("same".into()),
        ..ToolSpec::default()
    };
    let mut lib = Library::default();
    lib.root.tools.insert("a".into(), with.clone());
    lib.root.tools.insert("b".into(), with);
    lib.save(&path).unwrap();
    let m = ToolManager::with_library(path);
    assert_eq!(m.library.edited.tools["a"].id.as_deref(), Some("same"));
    assert_eq!(m.library.edited.tools["b"].id, None);
    let said = m.message.clone().unwrap();
    assert_eq!(said.level, Level::Warn);
    assert_eq!(said.detail, ["b"]);
}

/// Only an edit that lands is saved: the library is not looked through for
/// changes every frame, and reverted, nothing is left to save.
#[test]
fn only_an_edit_is_saved() {
    let dir = std::env::temp_dir().join(format!("camcraft-tm-edit-{}", std::process::id()));
    let path = dir.join("library.toml");
    let _ = std::fs::remove_file(&path);
    let mut m = ToolManager::with_library(path.clone());
    m.save_library();
    assert!(!path.exists(), "nothing edited, nothing written");
    m.library
        .edit()
        .tools
        .insert("flat-6".into(), ToolSpec::default());
    m.save_library();
    assert!(path.exists() && !m.dirty());
    m.library.edit().tools.clear();
    assert!(m.dirty());
    m.library.revert();
    m.save_library();
    assert!(!m.dirty() && m.library_unsaved.is_none());
}

/// A folder for a test's libraries, empty to start with.
fn fresh_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-tm-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Put a tool called `name` at the top of `m`'s library and let it save.
fn add(m: &mut ToolManager, name: &str) {
    m.library
        .edit()
        .tools
        .insert(name.into(), ToolSpec::default());
    m.library.checkpoint();
    m.save_library();
}

/// Two computers on one library file: neither writes over what the other
/// wrote since it last read the file. The one behind is told, keeps its
/// edit unsaved, and has the other's tools once it reads the file again;
/// and one with nothing unsaved reads it again by itself when asked.
#[test]
fn a_shared_library_is_not_written_over_anothers_changes() {
    let path = fresh_dir("shared").join("tools.toml");
    let mut a = ToolManager::with_library(path.clone());
    add(&mut a, "a");
    let mut b = ToolManager::with_library(path.clone());
    assert!(b.library.edited.tools.contains_key("a"));

    add(&mut a, "a2");
    add(&mut b, "b");
    let why = b.library_unsaved.clone().unwrap();
    assert!(why.contains("changed since it was read here"), "{why}");
    assert!(b.library.dirty());
    let on_disk = Library::load(&path).unwrap().root.tools;
    assert!(on_disk.contains_key("a2") && !on_disk.contains_key("b"));

    b.reload();
    assert!(!b.library.dirty() && b.library_unsaved.is_none());
    assert!(b.library.edited.tools.contains_key("a2"));
    assert!(!b.library.edited.tools.contains_key("b"));
    add(&mut b, "b");
    assert!(b.library_unsaved.is_none(), "{:?}", b.library_unsaved);

    // Nothing of its own unsaved: the other's change is read as it looks.
    a.refresh();
    assert!(a.library.edited.tools.contains_key("b"));
    // With an edit of its own it is left alone, for the save to refuse.
    add(&mut b, "b2");
    a.library
        .edit()
        .tools
        .insert("mine".into(), ToolSpec::default());
    a.refresh();
    assert!(a.library.edited.tools.contains_key("mine"));
    assert!(!a.library.edited.tools.contains_key("b2"));
}

/// The library kept somewhere else: what is there is used, this computer's
/// own left where it was; edits are saved there from then on. A place that
/// cannot be read leaves everything as it is, and one with edits that could
/// not be saved where it is now is not left.
#[test]
fn the_library_is_kept_where_it_is_moved() {
    let own = fresh_dir("own").join("tools.toml");
    let shared = fresh_dir("chosen").join("tools.toml");
    let mut first = ToolManager::with_library(own.clone());
    add(&mut first, "x");
    let mut there = ToolManager::with_library(shared.clone());
    add(&mut there, "y");

    first.save_before_leaving().unwrap();
    first.keep_at(Some(shared.clone())).unwrap();
    assert_eq!(first.path(), Some(shared.as_path()));
    let tools = &first.library.edited.tools;
    assert!(tools.contains_key("y") && !tools.contains_key("x"));
    assert!(first.library.edited.folders.contains_key(SYSTEM));
    add(&mut first, "x2");
    assert!(
        Library::load(&shared)
            .unwrap()
            .root
            .tools
            .contains_key("x2")
    );
    assert!(!Library::load(&own).unwrap().root.tools.contains_key("x2"));
    assert!(Library::load(&own).unwrap().root.tools.contains_key("x"));

    // A file there that is not a library: it cannot be read, so nothing moves.
    let broken = fresh_dir("broken").join("tools.toml");
    std::fs::write(&broken, "[[[ not a library").unwrap();
    assert!(first.keep_at(Some(broken)).is_err());
    assert_eq!(first.path(), Some(shared.as_path()));

    // An edit the shared file will not take, as another computer wrote it
    // since: the library stays where it is until it is read again.
    there.reload();
    add(&mut there, "z");
    add(&mut first, "w");
    assert!(first.dirty());
    let why = first.save_before_leaving().unwrap_err();
    assert!(why.contains("changed since it was read here"), "{why}");
}
