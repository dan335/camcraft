use std::path::Path;

use camcraft_job::{Machine, ToolSpec};
use camcraft_session::library::Library;
use camcraft_session::library::machines::MachineLibrary;

use super::*;
use camcraft_ui::measure::Measure;

/// A folder of the test's own, empty: a run before this one may have had the
/// same process id, and left its own behind.
fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("camcraft-gui-shared-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Whether a variable puts a library somewhere of its own on this computer,
/// when these tests, which move them, say nothing.
fn variables_set() -> bool {
    std::env::var_os(camcraft_session::library::LIBRARY_ENV).is_some()
        || std::env::var_os(camcraft_session::library::machines::MACHINE_LIBRARY_ENV).is_some()
}

/// A computer of the test's own: its places in `dir`, a tool and a machine
/// of its own called `mine`, a theme, and its libraries open.
struct Computer {
    settings: Settings,
    shared: Shared,
    tools: ToolManager,
    machines: MachineManager,
    said: Vec<Said>,
}

impl Computer {
    fn new(dir: &Path, folder: Option<&Path>) -> Self {
        let own = Places {
            tools: Some(dir.join("tools.toml")),
            machines: Some(dir.join("machines.toml")),
            themes: Some(dir.join("themes")),
            settings: None,
        };
        let mut lib = Library::default();
        lib.root.tools.insert("mine".into(), ToolSpec::default());
        lib.save(own.tools.as_ref().unwrap()).unwrap();
        let mut machines = MachineLibrary::default();
        machines.machines.insert("mine".into(), Machine::default());
        machines.save(own.machines.as_ref().unwrap()).unwrap();
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        std::fs::write(dir.join("themes").join("dawn.toml"), "x\n").unwrap();

        let mut settings = Settings {
            shared_folder: folder.map(Path::to_path_buf),
            ..Settings::default()
        };
        let mut said = Vec::new();
        let shared = Shared::with_own(own).started(&mut settings, &mut said);
        let tools = ToolManager::at(shared.places().tools.clone());
        let machines = MachineManager::at(shared.places().machines.clone());
        Self {
            settings,
            shared,
            tools,
            machines,
            said,
        }
    }

    /// The app's frame: the folder followed, `look` as the window comes to
    /// the front, and the preferences written as editing settles.
    fn frame(&mut self, look: bool) {
        if look {
            self.shared.focused = false;
        }
        let mut said = self.shared.follow(
            &mut self.settings,
            &mut self.tools,
            &mut self.machines,
            (true, false),
        );
        said.extend(self.shared.write_preferences(&mut self.settings));
        self.said.extend(said);
    }

    /// Add tool `name` to the library, as the window would, and save it.
    fn add_tool(&mut self, name: &str) {
        self.tools.edit_for_test(|lib| {
            lib.tools.insert(name.into(), ToolSpec::default());
        });
        self.tools.save_library();
    }

    fn has_tool(&self, name: &str) -> bool {
        self.tools.library().tools.contains_key(name)
    }

    fn errors(&self) -> Vec<&str> {
        self.said
            .iter()
            .filter(|(level, _)| *level == Level::Error)
            .map(|(_, text)| text.as_str())
            .collect()
    }
}

fn tools_in(path: &Path) -> Vec<String> {
    Library::load(path)
        .unwrap()
        .root
        .tools
        .into_keys()
        .collect()
}

/// A folder chosen with nothing in it gets this computer's tools, machines,
/// themes and settings, and each is used from it from then on.
#[test]
fn an_empty_folder_chosen_gets_this_computers() {
    if variables_set() {
        return;
    }
    let dir = scratch("empty");
    let folder = dir.join("shared");
    std::fs::create_dir_all(&folder).unwrap();
    let mut first = Computer::new(&dir.join("one"), None);
    assert_eq!(first.shared.line().0, widgets::Level::Ok);
    first.settings.measure = Measure::Imperial;
    first.settings.shared_folder = Some(folder.clone());
    first.frame(false);
    assert!(first.errors().is_empty(), "{:?}", first.said);
    assert_eq!(
        first.tools.path(),
        Some(folder.join("tools.toml").as_path())
    );
    assert_eq!(
        first.machines.path(),
        Some(folder.join("machines.toml").as_path())
    );
    assert_eq!(first.shared.themes(), Some(folder.join("themes")));
    assert!(folder.join("themes").join("dawn.toml").is_file());
    assert!(first.has_tool("mine"));
    let settings = std::fs::read_to_string(folder.join("settings.toml")).unwrap();
    assert_eq!(
        Preferences::read(&settings).unwrap().measure,
        Measure::Imperial
    );
    first.add_tool("more");
    assert_eq!(tools_in(&folder.join("tools.toml")), ["mine", "more"]);
    assert_eq!(tools_in(&dir.join("one").join("tools.toml")), ["mine"]);
    assert_eq!(first.shared.line().1, folder.display().to_string());

    // None chosen again: this computer's own, with what the folder had, its
    // own older one kept beside.
    first.settings.shared_folder = None;
    first.frame(false);
    assert_eq!(
        first.tools.path(),
        Some(dir.join("one").join("tools.toml").as_path())
    );
    assert!(first.errors().is_empty(), "{:?}", first.said);
    assert!(first.has_tool("more"));
    let own = dir.join("one");
    assert_eq!(tools_in(&own.join("tools.toml")), ["mine", "more"]);
    assert_eq!(tools_in(&own.join("tools.old.toml")), ["mine"]);
    first.add_tool("alone");
    assert_eq!(tools_in(&folder.join("tools.toml")), ["mine", "more"]);
    assert_eq!(first.shared.themes(), Some(dir.join("one").join("themes")));
}

/// A second computer pointed at a folder the first filled takes what is
/// there, its preferences included, and its own are not copied over them.
#[test]
fn a_folder_that_holds_them_is_used_as_it_is() {
    if variables_set() {
        return;
    }
    let dir = scratch("holds");
    let folder = dir.join("shared");
    std::fs::create_dir_all(&folder).unwrap();
    let mut first = Computer::new(&dir.join("one"), Some(&folder));
    first.add_tool("theirs");
    first.settings.generate = false;
    first.frame(false);

    let second_dir = dir.join("two");
    let second = Computer::new(&second_dir, Some(&folder));
    assert!(second.errors().is_empty(), "{:?}", second.said);
    assert!(second.has_tool("theirs"));
    assert!(!second.settings.generate);
    assert_eq!(tools_in(&folder.join("tools.toml")), ["mine", "theirs"]);
    assert_eq!(tools_in(&second_dir.join("tools.toml")), ["mine"]);
}

/// The tool library folder an older camcraft kept, holding `tools.toml`
/// only, is the shared folder: its tools are used, and it gets this
/// computer's machines, themes and settings.
#[test]
fn the_tool_library_folder_is_filled_with_the_rest() {
    if variables_set() {
        return;
    }
    let dir = scratch("older");
    let folder = dir.join("shared");
    let mut lib = Library::default();
    lib.root.tools.insert("kept".into(), ToolSpec::default());
    lib.save(&folder.join("tools.toml")).unwrap();
    let older: Settings = toml::from_str(&format!(
        "tool_library = '{}'\nmeasure = \"Imperial\"\n",
        folder.display()
    ))
    .unwrap();
    assert_eq!(older.shared_folder.as_deref(), Some(folder.as_path()));

    let computer = Computer::new(&dir.join("one"), older.shared_folder.as_deref());
    assert!(computer.has_tool("kept") && !computer.has_tool("mine"));
    assert!(folder.join("machines.toml").is_file());
    assert!(folder.join("themes").join("dawn.toml").is_file());
    assert!(folder.join("settings.toml").is_file());
}

/// The folder gone, as a drive taken out: known to be missing, and this
/// computer's own copies used. Back: the folder's used again, and what was
/// changed here meanwhile is not written over them, which is said, with the
/// file it is in.
#[test]
fn the_folder_gone_and_back() {
    if variables_set() {
        return;
    }
    let dir = scratch("gone");
    let folder = dir.join("shared");
    std::fs::create_dir_all(&folder).unwrap();
    let mut computer = Computer::new(&dir.join("one"), Some(&folder));
    computer.add_tool("shared one");
    let away = dir.join("away");
    std::fs::rename(&folder, &away).unwrap();
    // What filling the folder said as it was first used.
    computer.said.clear();

    computer.frame(true);
    assert_eq!(computer.shared.missing(), Some(folder.as_path()));
    assert!(computer.said.is_empty(), "{:?}", computer.said);
    assert!(!computer.shared.still_missing());
    computer.shared.try_again();
    computer.frame(false);
    assert!(computer.shared.still_missing(), "looked for again");
    assert_eq!(computer.shared.line().0, widgets::Level::Warn);
    assert_eq!(
        computer.tools.path(),
        Some(dir.join("one").join("tools.toml").as_path())
    );
    assert!(computer.has_tool("mine") && !computer.has_tool("shared one"));
    assert_eq!(
        computer.settings.shared_folder.as_deref(),
        Some(folder.as_path())
    );
    computer.add_tool("while away");
    computer.settings.drag = false;
    computer.frame(false);

    std::fs::rename(&away, &folder).unwrap();
    computer.said.clear();
    computer.frame(true);
    assert!(computer.errors().is_empty(), "{:?}", computer.said);
    assert_eq!(computer.shared.missing(), None);
    assert!(!computer.shared.still_missing());
    let [(level, text)] = computer.said.as_slice() else {
        panic!("{:?}", computer.said);
    };
    assert_eq!(*level, Level::Warn);
    let own = dir.join("one").join("tools.toml");
    assert!(
        text.contains("Your changes to tools ") && text.contains(&own.display().to_string()),
        "{text}"
    );
    assert!(text.contains("Settings you changed"), "{text}");
    assert_eq!(
        computer.tools.path(),
        Some(folder.join("tools.toml").as_path())
    );
    assert!(computer.has_tool("shared one") && !computer.has_tool("while away"));
    assert_eq!(tools_in(&folder.join("tools.toml")), ["mine", "shared one"]);
    assert_eq!(
        tools_in(&dir.join("one").join("tools.toml")),
        ["mine", "while away"]
    );
    // The folder's settings are taken up again, not this computer's.
    assert!(computer.settings.drag);
}

/// The folder not there as the app starts, as before a network folder is
/// mounted, and there by the first look: nothing was changed here, so there is
/// nothing to say.
#[test]
fn the_folder_back_with_nothing_changed_says_nothing() {
    if variables_set() {
        return;
    }
    let dir = scratch("late");
    let folder = dir.join("shared");
    let mut computer = Computer::new(&dir.join("one"), Some(&folder));
    assert_eq!(computer.shared.missing(), Some(folder.as_path()));
    std::fs::create_dir_all(&folder).unwrap();
    for file in ["tools.toml", "machines.toml"] {
        std::fs::copy(dir.join("one").join(file), folder.join(file)).unwrap();
    }
    std::fs::create_dir_all(folder.join("themes")).unwrap();
    std::fs::write(folder.join("themes").join("dawn.toml"), "x\n").unwrap();
    computer.shared.try_again();
    computer.frame(false);
    assert_eq!(computer.shared.missing(), None);
    assert!(computer.said.is_empty(), "{:?}", computer.said);
}

/// Preferences another computer changed are taken up as the app comes to
/// the front; changed on both, each keeps the other's and its own.
#[test]
fn preferences_follow_another_computer() {
    if variables_set() {
        return;
    }
    let dir = scratch("preferences");
    let folder = dir.join("shared");
    std::fs::create_dir_all(&folder).unwrap();
    let mut a = Computer::new(&dir.join("a"), Some(&folder));
    let mut b = Computer::new(&dir.join("b"), Some(&folder));

    a.settings.measure = Measure::Imperial;
    a.frame(false);
    b.frame(false);
    assert_eq!(b.settings.measure, Measure::Metric);
    b.frame(true);
    assert_eq!(b.settings.measure, Measure::Imperial);

    a.settings.drag = false;
    a.frame(false);
    b.settings.generate = false;
    b.frame(false);
    assert!(b.errors().is_empty(), "{:?}", b.said);
    assert!(!b.settings.drag && !b.settings.generate);
    let kept =
        Preferences::read(&std::fs::read_to_string(folder.join("settings.toml")).unwrap()).unwrap();
    assert!(!kept.drag && !kept.generate);
    assert_eq!(kept.measure, Measure::Imperial);
}

/// A write of the preferences that fails, as while another program holds the
/// file, is said once and made good: with the next change, or as the app
/// comes to the front, and never lost at the next start.
#[test]
fn preferences_the_folder_would_not_take_are_written_later() {
    if variables_set() {
        return;
    }
    let dir = scratch("owed");
    let folder = dir.join("nas");
    std::fs::create_dir_all(&folder).unwrap();
    let mut here = Computer::new(&dir.join("here"), Some(&folder));
    let file = here.shared.places().settings.clone().unwrap();
    let held = || Preferences::read(&std::fs::read_to_string(&file).unwrap()).unwrap();
    // In the way of the write, which goes by a new file beside it: a folder
    // where the file was.
    let text = std::fs::read_to_string(&file).unwrap();
    let block = || {
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
    };
    let free = |text: &str| {
        std::fs::remove_dir(&file).unwrap();
        std::fs::write(&file, text).unwrap();
    };
    let other = |m: Measure| {
        if m == Measure::Metric {
            Measure::Imperial
        } else {
            Measure::Metric
        }
    };

    block();
    let was = here.settings.measure;
    here.settings.measure = other(was);
    for _ in 0..3 {
        here.frame(false);
    }
    assert_eq!(here.errors().len(), 1, "{:?}", here.errors());
    here.frame(true);
    assert_eq!(here.errors().len(), 1, "said again: {:?}", here.errors());

    // Free again: as the app comes to the front.
    free(&text);
    here.frame(false);
    assert_eq!(held().measure, was, "not tried every frame");
    here.frame(true);
    assert_eq!(held().measure, other(was));

    // Or with the next change, and nothing changed meanwhile is lost.
    let text = std::fs::read_to_string(&file).unwrap();
    block();
    here.settings.measure = was;
    here.frame(false);
    free(&text);
    here.settings.generate = !here.settings.generate;
    here.frame(false);
    assert_eq!(held(), here.settings.preferences());
    assert_eq!(held().measure, was);
    let next = Computer::new(&dir.join("here"), Some(&folder));
    assert_eq!(next.settings.preferences(), here.settings.preferences());
}

/// A library with an edit the shared file would not take, as another
/// computer changed it since, is not moved, and the folder chosen is not
/// taken up: Settings shows where everything still is.
#[test]
fn a_library_that_cannot_be_saved_is_not_moved() {
    if variables_set() {
        return;
    }
    let dir = scratch("unsaved");
    let folder = dir.join("shared");
    std::fs::create_dir_all(&folder).unwrap();
    let mut a = Computer::new(&dir.join("a"), Some(&folder));
    let mut b = Computer::new(&dir.join("b"), Some(&folder));
    a.add_tool("a's");
    b.add_tool("b's");
    assert!(b.tools.dirty());

    let elsewhere = dir.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    b.settings.shared_folder = Some(elsewhere.clone());
    b.frame(false);
    assert!(
        b.errors()
            .iter()
            .any(|e| e.contains("changed since it was read here")),
        "{:?}",
        b.said
    );
    assert_eq!(b.settings.shared_folder.as_deref(), Some(folder.as_path()));
    assert_eq!(b.tools.path(), Some(folder.join("tools.toml").as_path()));
    assert!(!elsewhere.join("tools.toml").exists());
}

/// Camcraft's files moved to a folder of their own in the shared folder: this
/// computer uses them there, and one still pointed at the first folder finds
/// them as it comes to the front, and as it starts.
#[test]
fn files_moved_to_their_own_folder_are_found_by_every_computer() {
    if variables_set() {
        return;
    }
    let dir = scratch("separate");
    let folder = dir.join("shared");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("part.step"), "model").unwrap();
    let mut a = Computer::new(&dir.join("a"), Some(&folder));
    let mut b = Computer::new(&dir.join("b"), Some(&folder));
    assert!(a.shared.inside().others);
    a.add_tool("shared one");
    a.settings.drag = false;
    let said = a
        .shared
        .separate(&mut a.settings, &mut a.tools, &mut a.machines);
    a.said.extend(said);
    assert!(a.errors().is_empty(), "{:?}", a.said);
    let own = folder.join("camcraft");
    assert_eq!(a.settings.shared_folder.as_deref(), Some(own.as_path()));
    assert_eq!(a.tools.path(), Some(own.join("tools.toml").as_path()));
    assert!(a.has_tool("shared one") && !a.settings.drag);
    assert!(!a.shared.inside().others);
    assert!(folder.join("part.step").is_file() && !folder.join("tools.toml").exists());
    // Nothing more to do on the next frame.
    a.said.clear();
    a.frame(false);
    assert!(a.said.is_empty(), "{:?}", a.said);

    b.frame(true);
    assert!(b.errors().is_empty(), "{:?}", b.said);
    assert_eq!(b.tools.path(), Some(own.join("tools.toml").as_path()));
    assert!(b.has_tool("shared one") && !b.settings.drag);
    let c = Computer::new(&dir.join("c"), Some(&folder));
    assert!(c.has_tool("shared one"));
    assert!(!folder.join("tools.toml").exists());
}
