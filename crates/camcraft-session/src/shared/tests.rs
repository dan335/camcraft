use super::*;
use crate::library::machines::MachineLibrary;
use camcraft_core::job::Machine;

/// A folder of the test's own, empty: a run before this one may have had the
/// same process id, and left its own behind.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-shared-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// This computer's places, all in `dir`.
fn own_in(dir: &Path) -> Places {
    Places {
        tools: Some(dir.join(TOOLS)),
        machines: Some(dir.join("data").join(MACHINES)),
        themes: Some(dir.join("config").join(THEMES)),
        settings: None,
    }
}

/// Two computers on one file: each writes only over what it read, so the one
/// behind is refused and keeps what the other wrote, and writes once it has
/// read the file again. One that read no file writes only where there is
/// still none.
#[test]
fn a_file_is_never_written_over_a_change_made_elsewhere() {
    let path = scratch("kept").join("a").join("settings.toml");
    let mut first = Kept::at(path.clone());
    let mut second = Kept::at(path.clone());
    first.write("one").unwrap();
    assert!(matches!(
        second.write("two"),
        Err(KeptError::ChangedElsewhere)
    ));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "one");

    let mut second = Kept::read(path.clone()).unwrap();
    assert_eq!(second.text(), Some("one"));
    assert!(!second.changed());
    first.write("one, then more").unwrap();
    assert!(second.changed());
    let why = second.write("two").unwrap_err().to_string();
    assert!(why.contains("changed since it was read here"), "{why}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "one, then more");

    let mut second = Kept::read(path.clone()).unwrap();
    second.write("two").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
    assert!(first.changed());
}

/// A folder chosen is there, or not: a drive not plugged in is not, and
/// then this computer's own places are used; there, each file is in it.
#[test]
fn each_is_in_the_folder_where_it_is_there() {
    let dir = scratch("reach");
    let own = own_in(&dir.join("own"));
    let folder = dir.join("shared");
    assert_eq!(Reach::of(None), Reach::Unchosen);
    assert_eq!(Reach::of(Some(&folder)), Reach::Unreached(folder.clone()));
    let none = |_: &str| false;
    for reach in [Reach::Unchosen, Reach::Unreached(folder.clone())] {
        assert_eq!(Places::placed(&reach, own.clone(), none), own);
    }
    std::fs::create_dir_all(&folder).unwrap();
    let reach = Reach::of(Some(&folder));
    assert_eq!(reach, Reach::Reached(folder.clone()));
    let placed = Places::placed(&reach, own.clone(), none);
    assert_eq!(placed.tools, Some(folder.join("tools.toml")));
    assert_eq!(placed.machines, Some(folder.join("machines.toml")));
    assert_eq!(placed.themes, Some(folder.join("themes")));
    assert_eq!(placed.settings, Some(folder.join("settings.toml")));
}

/// `CAMCRAFT_TOOL_LIBRARY` and `CAMCRAFT_MACHINE_LIBRARY` are over the
/// folder: the library each names stays where it says, each on its own;
/// the themes and the settings are the folder's still.
#[test]
fn the_variables_are_over_the_folder() {
    let dir = scratch("variables");
    let own = own_in(&dir.join("own"));
    let folder = dir.join("shared");
    std::fs::create_dir_all(&folder).unwrap();
    let reach = Reach::of(Some(&folder));
    let tools = Places::placed(&reach, own.clone(), |env| env == LIBRARY_ENV);
    assert_eq!(tools.tools, own.tools);
    assert_eq!(tools.machines, Some(folder.join("machines.toml")));
    let machines = Places::placed(&reach, own.clone(), |env| env == MACHINE_LIBRARY_ENV);
    assert_eq!(machines.tools, Some(folder.join("tools.toml")));
    assert_eq!(machines.machines, own.machines);
    assert_eq!(machines.themes, Some(folder.join("themes")));
    assert_eq!(machines.settings, Some(folder.join("settings.toml")));
    // A library its variable keeps where it was is not copied into it.
    std::fs::create_dir_all(dir.join("own")).unwrap();
    std::fs::write(own.tools.as_ref().unwrap(), "# mine\n").unwrap();
    let filled = fill(&tools, &own);
    assert!(
        filled.copied.is_empty() && filled.failed.is_empty(),
        "{filled:?}"
    );
    assert!(!folder.join("tools.toml").exists());
}

/// A folder with nothing in it gets this computer's tools, machines, the
/// profile files the machines name from their folder, and every theme; a
/// profile named by where it is stays named so. Read from the folder, the
/// machine finds its profile there.
#[test]
fn a_folder_without_them_gets_this_computers() {
    let dir = scratch("fill");
    let own = own_in(&dir.join("own"));
    let data = own
        .machines
        .as_ref()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(own.tools.as_ref().unwrap(), "# my tools\n").unwrap();
    let mine = data.join("profiles").join("mine.toml");
    std::fs::create_dir_all(mine.parent().unwrap()).unwrap();
    std::fs::write(&mine, "# a profile\n").unwrap();
    let elsewhere = dir.join("elsewhere.toml");
    std::fs::write(&elsewhere, "# another\n").unwrap();
    let mut lib = MachineLibrary::default();
    for (name, post) in [("mine", &mine), ("other", &elsewhere)] {
        let machine = Machine {
            post: post.display().to_string(),
            ..Machine::default()
        };
        lib.machines.insert(name.into(), machine);
    }
    lib.save(own.machines.as_ref().unwrap()).unwrap();
    let themes = own.themes.as_ref().unwrap();
    std::fs::create_dir_all(themes.join("dusk")).unwrap();
    std::fs::write(themes.join("dawn.toml"), "background = \"#fff\"\n").unwrap();
    std::fs::write(themes.join("dusk").join("colors.toml"), "x\n").unwrap();

    let folder = dir.join("shared");
    std::fs::create_dir_all(&folder).unwrap();
    let into = Places::placed(&Reach::of(Some(&folder)), own.clone(), |_| false);
    let filled = fill(&into, &own);
    assert!(filled.failed.is_empty(), "{:?}", filled.failed);
    assert_eq!(filled.copied.len(), 5, "{:?}", filled.copied);
    assert_eq!(
        std::fs::read_to_string(folder.join("tools.toml")).unwrap(),
        "# my tools\n"
    );
    assert!(folder.join("themes").join("dawn.toml").is_file());
    assert!(
        folder
            .join("themes")
            .join("dusk")
            .join("colors.toml")
            .is_file()
    );
    let there = folder.join("profiles").join("mine.toml");
    assert_eq!(std::fs::read_to_string(&there).unwrap(), "# a profile\n");
    assert!(!folder.join("elsewhere.toml").exists());
    let read = MachineLibrary::load(&folder.join("machines.toml")).unwrap();
    assert_eq!(Path::new(&read.machines["mine"].post), there);
    assert_eq!(Path::new(&read.machines["other"].post), elsewhere);
    // Nothing to give the second time.
    assert_eq!(fill(&into, &own), Filled::default());
}

/// A folder that holds a file keeps it: this computer's is not copied over
/// it, nor are its machines' profile files, nor any theme where it has a
/// themes folder.
#[test]
fn a_folder_with_them_keeps_its_own() {
    let dir = scratch("keep");
    let own = own_in(&dir.join("own"));
    let data = own
        .machines
        .as_ref()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(own.tools.as_ref().unwrap(), "# this computer's\n").unwrap();
    std::fs::write(own.machines.as_ref().unwrap(), "# this computer's\n").unwrap();
    std::fs::create_dir_all(own.themes.as_ref().unwrap()).unwrap();
    std::fs::write(own.themes.as_ref().unwrap().join("dawn.toml"), "x\n").unwrap();

    let folder = dir.join("shared");
    std::fs::create_dir_all(folder.join("themes")).unwrap();
    std::fs::write(folder.join("tools.toml"), "# the folder's\n").unwrap();
    std::fs::write(folder.join("machines.toml"), "# the folder's\n").unwrap();
    let into = Places::placed(&Reach::of(Some(&folder)), own.clone(), |_| false);
    assert_eq!(fill(&into, &own), Filled::default());
    for name in ["tools.toml", "machines.toml"] {
        let text = std::fs::read_to_string(folder.join(name)).unwrap();
        assert_eq!(text, "# the folder's\n");
    }
    assert!(!folder.join("themes").join("dawn.toml").exists());
}
