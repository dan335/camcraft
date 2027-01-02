use super::*;
use crate::library::machines::MachineLibrary;
use dcpcam_job::Machine;

/// A folder of the test's own, empty: a run before this one may have had the
/// same process id, and left its own behind.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dcpcam-shared-{}-{name}", std::process::id()));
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

/// `DCPCAM_TOOL_LIBRARY` and `DCPCAM_MACHINE_LIBRARY` are over the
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

/// A computer that stops sharing has what the folder has, its machine's
/// profile file and its themes too; its own that differ are kept beside, one
/// kept before never written over, and the folder is left as it is.
#[test]
fn the_folders_files_are_taken_home() {
    let dir = scratch("home");
    let own = own_in(&dir.join("own"));
    let folder = dir.join("shared");
    let reach = Reach::Reached(folder.clone());
    let shared = Places::placed(&reach, own.clone(), |_| false);
    std::fs::create_dir_all(folder.join(THEMES)).unwrap();
    std::fs::write(folder.join(TOOLS), "theirs").unwrap();
    let mut lib = MachineLibrary::default();
    lib.machines.insert(
        "router".into(),
        Machine::posting(folder.join("mine.toml").display().to_string()),
    );
    lib.save(&folder.join(MACHINES)).unwrap();
    std::fs::write(folder.join("mine.toml"), "profile").unwrap();
    std::fs::write(folder.join(THEMES).join("dusk.toml"), "dusk").unwrap();
    let home = dir.join("own");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(TOOLS), "mine").unwrap();
    std::fs::write(home.join("tools.old.toml"), "older").unwrap();

    let filled = take_home(&own, &shared);
    assert!(filled.failed.is_empty(), "{:?}", filled.failed);
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
    assert_eq!(read(home.join(TOOLS)), "theirs");
    assert_eq!(read(home.join("tools.old.toml")), "older");
    assert_eq!(read(home.join("tools.old-2.toml")), "mine");
    assert_eq!(read(home.join("data").join("mine.toml")), "profile");
    assert_eq!(
        read(home.join("config").join(THEMES).join("dusk.toml")),
        "dusk"
    );
    let mine = MachineLibrary::load(own.machines.as_ref().unwrap()).unwrap();
    assert_eq!(
        Path::new(&mine.machines["router"].post),
        home.join("data").join("mine.toml")
    );
    assert_eq!(read(folder.join(TOOLS)), "theirs");

    // Again, with nothing different, nothing is copied nor kept beside.
    assert_eq!(take_home(&own, &shared), Filled::default());
}

/// Dcpcam's files among others are moved into a folder of their own, the
/// others left, and a computer that chose the first folder finds them there.
#[test]
fn dcpcams_files_are_moved_to_a_folder_of_their_own() {
    let folder = scratch("own-folder");
    std::fs::write(folder.join(".sync"), "").unwrap();
    std::fs::write(folder.join(TOOLS), "tools").unwrap();
    std::fs::write(folder.join(SETTINGS), "settings").unwrap();
    std::fs::create_dir_all(folder.join(THEMES)).unwrap();
    std::fs::create_dir_all(folder.join("posts")).unwrap();
    std::fs::write(folder.join("posts").join("mine.toml"), "profile").unwrap();
    std::fs::write(
        folder.join(MACHINES),
        "[machines.router]\npost = \"posts/mine.toml\"\n",
    )
    .unwrap();
    let alone = contents(&folder);
    assert_eq!(alone.ours, [TOOLS, MACHINES, SETTINGS, THEMES, "posts"]);
    assert!(!alone.others, "a sync service's own file is not another");
    std::fs::write(folder.join("part.step"), "model").unwrap();
    assert!(contents(&folder).others);
    assert_eq!(Reach::of(Some(&folder)), Reach::Reached(folder.clone()));

    let own = move_to_own(&folder).unwrap();
    assert_eq!(own, folder.join(OWN));
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
    assert_eq!(read(own.join(TOOLS)), "tools");
    assert_eq!(read(own.join("posts").join("mine.toml")), "profile");
    assert_eq!(contents(&own), alone);
    assert_eq!(read(folder.join("part.step")), "model");
    assert!(!folder.join(TOOLS).exists() && !folder.join(THEMES).exists());
    // Another computer's settings, written there meanwhile, hide nothing.
    std::fs::write(folder.join(SETTINGS), "late").unwrap();
    assert_eq!(Reach::of(Some(&folder)), Reach::Reached(own));
}

/// A folder whose libraries were moved into one of their own under the name
/// before is that one still, unless there is one under this name.
#[test]
fn a_folder_of_its_own_under_the_name_before_is_found() {
    let folder = scratch("own-before");
    let before = folder.join(crate::library::renamed::BEFORE);
    std::fs::create_dir_all(&before).unwrap();
    std::fs::write(before.join(TOOLS), "tools").unwrap();
    assert_eq!(Reach::of(Some(&folder)), Reach::Reached(before));
    std::fs::create_dir_all(folder.join(OWN)).unwrap();
    std::fs::write(folder.join(OWN).join(TOOLS), "tools").unwrap();
    assert_eq!(Reach::of(Some(&folder)), Reach::Reached(folder.join(OWN)));
}

/// A folder of that name with files in it, or a profile outside the folder,
/// stops the move with everything where it was.
#[test]
fn a_move_that_cannot_be_done_moves_nothing() {
    let folder = scratch("no-move");
    std::fs::write(folder.join(TOOLS), "tools").unwrap();
    std::fs::create_dir_all(folder.join(OWN)).unwrap();
    std::fs::write(folder.join(OWN).join("notes.txt"), "").unwrap();
    assert!(
        move_to_own(&folder)
            .unwrap_err()
            .contains("already has files")
    );
    std::fs::remove_file(folder.join(OWN).join("notes.txt")).unwrap();
    std::fs::write(
        folder.join(MACHINES),
        "[machines.router]\npost = \"../mine.toml\"\n",
    )
    .unwrap();
    assert!(
        move_to_own(&folder)
            .unwrap_err()
            .contains("outside the folder")
    );
    assert!(folder.join(TOOLS).is_file() && folder.join(MACHINES).is_file());
}
