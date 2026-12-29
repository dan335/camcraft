use super::*;
use camcraft_job::{Job, MaterialKind, Preset, ToolKind};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-library-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("nested").join("tools.toml")
}

#[test]
fn a_missing_library_is_empty_not_an_error() {
    let lib = Library::load(&temp("missing")).unwrap();
    assert_eq!(lib.root.count(), 0);
}

/// Saved and read back, the library is the same, and its folder is made for it.
#[test]
fn the_library_round_trips() {
    let path = temp("round-trip");
    let mut lib = Library::default();
    lib.root.tools.insert(
        "6-ball".into(),
        ToolSpec {
            kind: ToolKind::Ball,
            diameter: 6.0,
            flutes: Some(2),
            stickout: Some(25.0),
            vendor: Some("Amana".into()),
            ..ToolSpec::default()
        },
    );
    lib.root.tools.insert("default".into(), ToolSpec::default());
    let m1 = lib.root.create(&[], "machine_01").unwrap();
    let shank = lib.root.create(&m1, "1-4 shank").unwrap();
    lib.root
        .at_mut(&shank)
        .unwrap()
        .tools
        .insert("default".into(), ToolSpec::default());
    lib.root.create(&[], "empty").unwrap();
    lib.save(&path).unwrap();
    assert_eq!(Library::load(&path).unwrap(), lib);
}

/// A library tool drops into a job's tools unchanged: one schema.
#[test]
fn a_library_tool_is_a_job_tool() {
    let path = temp("schema");
    let mut lib = Library::default();
    lib.root.tools.insert(
        "fl".into(),
        ToolSpec {
            flutes: Some(3),
            ..ToolSpec::default()
        },
    );
    lib.save(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let job: Job =
        toml::from_str(&format!("version = {}\n{text}", camcraft_job::JOB_VERSION)).unwrap();
    job.check_common().unwrap();
    assert_eq!(job.tools["fl"], lib.root.tools["fl"]);
}

#[test]
fn a_bad_tool_is_not_saved() {
    let path = temp("bad");
    let mut lib = Library::default();
    let deep = lib.root.create(&[], "m").unwrap();
    lib.root.at_mut(&deep).unwrap().tools.insert(
        "bad".into(),
        ToolSpec {
            flutes: Some(0),
            ..ToolSpec::default()
        },
    );
    assert!(
        matches!(lib.save(&path), Err(LibraryError::BadTool { ref name, .. }) if name == "m/bad")
    );
    assert!(!path.exists());
}

/// The System library is shown, never saved: what comes back is only the
/// person's own.
#[test]
fn the_system_library_is_not_saved() {
    let path = temp("system");
    let mut lib = Library::default();
    lib.root.tools.insert("mine".into(), ToolSpec::default());
    let own = lib.clone();
    system::add_system(&mut lib.root);
    lib.save(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains(system::SYSTEM), "{text}");
    assert_eq!(Library::load(&path).unwrap(), own);
}

#[test]
fn free_names_count_up() {
    let mut taken = BTreeMap::new();
    assert_eq!(free_name("ball", &taken), "ball");
    taken.insert("ball".into(), ToolSpec::default());
    taken.insert("ball-2".into(), ToolSpec::default());
    assert_eq!(free_name("ball", &taken), "ball-3");
    assert_eq!(free_name("  ", &taken), "tool");
}

/// A library written before folders reads as its top folder.
#[test]
fn a_library_from_before_folders_reads() {
    let old = "# camcraft tool library.\n\n[tools.flat-6]\nkind = \"flat\"\ndiameter = 6.0\n";
    let lib: Library = toml::from_str(old).unwrap();
    assert_eq!(lib.root.tools.len(), 1);
    assert!(lib.root.folders.is_empty());
}

#[test]
fn folders_are_made_renamed_and_removed() {
    let mut root = Folder::default();
    let a = root.create(&[], "machine_01").unwrap();
    assert_eq!(
        root.create(&[], " machine_01 "),
        Err(FolderError::Taken("machine_01".into()))
    );
    assert_eq!(root.create(&[], "a/b"), Err(FolderError::Slash));
    assert_eq!(root.create(&[], "  "), Err(FolderError::NoName));
    let b = root.create(&a, "ball").unwrap();
    assert_eq!(b, ["machine_01", "ball"]);
    root.at_mut(&b)
        .unwrap()
        .tools
        .insert("t".into(), ToolSpec::default());
    let renamed = root.rename(&a, "machine_02").unwrap();
    assert!(root.at(&["machine_02".into(), "ball".into()]).is_some());
    assert_eq!(root.count(), 1);
    assert_eq!(root.rename(&[], "x"), Err(FolderError::Root));
    let gone = root.remove(&renamed).unwrap();
    assert_eq!(gone.count(), 1);
    assert_eq!(root.count(), 0);
    assert_eq!(root.folder_paths(), vec![Vec::<String>::new()]);
}

/// A tool moved onto a name that is taken gets a free one.
#[test]
fn tools_move_between_folders() {
    let mut root = Folder::default();
    let a = root.create(&[], "a").unwrap();
    root.tools.insert("t".into(), ToolSpec::default());
    root.at_mut(&a)
        .unwrap()
        .tools
        .insert("t".into(), ToolSpec::default());
    assert_eq!(root.move_tool(&[], "t", &a).unwrap(), "t-2");
    assert!(root.tools.is_empty());
    assert_eq!(root.at(&a).unwrap().tools.len(), 2);
    assert!(root.move_tool(&[], "nope", &a).is_err());
    assert!(root.move_tool(&a, "t", &["nowhere".into()]).is_err());
    assert_eq!(
        root.at(&a).unwrap().tools.len(),
        2,
        "a failed move keeps the tool"
    );
    let walked: Vec<String> = root
        .walk()
        .iter()
        .map(|(p, n, _)| format!("{}/{n}", folder_label(p)))
        .collect();
    assert_eq!(walked, ["a/t", "a/t-2"]);
}

/// A tool is found by any of what says what it is, its size as it is sold and
/// its folder among them, every word typed having to be there.
#[test]
fn a_tool_is_found_by_what_says_what_it_is() {
    use super::search::tool_matches;
    let tool = ToolSpec {
        diameter: 3.175,
        comment: "SRF4-125UP *Astra Coated* 1/8\" Up-Cut Spiral Bit - 1/4\" Shank".into(),
        vendor: Some("Bitsbits.com".into()),
        presets: vec![Preset {
            name: "slow".into(),
            material: Some(MaterialKind::Hardwood),
            ..Preset::default()
        }],
        ..ToolSpec::default()
    };
    let folder = ["Shop router".to_string()];
    let finds = |words: &str| tool_matches(&folder, "125-long", &tool, words);
    for words in [
        "",
        "  ",
        "125-LONG",
        "spiral",
        "upcut",
        "Up-Cut",
        "bitsbits",
        "flat",
        "shop",
        "hardwood",
        "1/8",
        "1/8\"",
        "0.125in",
        "3.175mm",
        "hardwood upcut 1/8",
    ] {
        assert!(finds(words), "{words}");
    }
    for words in ["ball", "1/4", "3mm", "upcut 1/4", "longsrf4", "1/0"] {
        assert!(!finds(words), "{words}");
    }
    let cone = ToolSpec {
        kind: ToolKind::Cone,
        ..ToolSpec::default()
    };
    assert!(tool_matches(&[], "1504", &cone, "vbit"));
    assert!(tool_matches(&[], "1504", &cone, "V-bit"));
}

/// A cutter's size is the one it is sold as, however its maker rounded it.
#[test]
fn a_size_is_as_it_is_sold() {
    use super::search::Size;
    let said = |mm: f64| Size::of(mm).to_string();
    for mm in [3.175, 3.17, 3.18] {
        assert_eq!(said(mm), "1/8 in");
    }
    assert_eq!(said(25.4), "1 in");
    assert_eq!(said(38.1), "1-1/2 in");
    assert_eq!(said(0.794), "1/32 in");
    assert_eq!(said(6.0), "6 mm");
    // 63/64 in is 25.003 mm, and no one means it by 25.
    assert_eq!(said(25.0), "25 mm");
    assert_eq!(said(0.25), "0.25 mm");
}

/// Each id made is one none other is; a tool is found by its id wherever it
/// is; and of two tools given one id, as by a file edited by hand, the later
/// is read as having none, and said, the first keeping it.
#[test]
fn ids_are_new_found_and_never_shared() {
    let ids: std::collections::BTreeSet<String> = (0..1000).map(|_| new_id()).collect();
    assert_eq!(ids.len(), 1000);
    assert!(ids.iter().all(|id| id.len() == 16));

    let with = |id: &str| ToolSpec {
        id: Some(id.into()),
        ..ToolSpec::default()
    };
    let mut root = Folder::default();
    let a = root.create(&[], "a").unwrap();
    let b = root.create(&a, "b").unwrap();
    root.tools.insert("top".into(), with("one"));
    root.at_mut(&b)
        .unwrap()
        .tools
        .insert("deep".into(), with("two"));
    root.at_mut(&a)
        .unwrap()
        .tools
        .insert("twin".into(), with("one"));
    let (path, name, _) = root.find_id("two").unwrap();
    assert_eq!((path, name), (b.clone(), "deep"));
    assert!(root.find_id("three").is_none());

    assert_eq!(root.clear_repeated_ids(), ["a/twin"]);
    assert_eq!(root.tools["top"].id.as_deref(), Some("one"));
    assert_eq!(root.at(&a).unwrap().tools["twin"].id, None);
    assert!(root.clear_repeated_ids().is_empty());

    // Written and read back, a tool keeps its id.
    let path = temp("ids");
    let lib = Library { root };
    lib.save(&path).unwrap();
    assert_eq!(Library::load(&path).unwrap(), lib);
}

/// A library written before tools lost their numbers opens: the numbers are
/// left out, in every folder, and everything else is as it was. Written
/// again, it has none. What else is wrong in a file is still said.
#[test]
fn a_library_with_tool_numbers_opens_without_them() {
    let old = r#"
[tools.flat-6]
id = "a1"
kind = "flat"
diameter = 6.0
number = 3
rpm = 16000
comment = "number = 3"
flutes = 2
vendor = "someone"

[[tools.flat-6.presets]]
name = "Oak"
feed = 1200.0

[folders.router.tools."1/4 ball"]
kind = "ball"
diameter = 6.35
number = 3

[folders.router.folders.small.tools.v]
kind = "cone"
diameter = 12.7
angle = 60.0
number = 17
"#;
    let path = Path::new("tools.toml");
    let read = Library::from_text(old, path).unwrap();
    let without: String = old
        .lines()
        .filter(|l| !l.starts_with("number"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_eq!(read, Library::from_text(&without, path).unwrap());
    assert_eq!(read.root.count(), 3);
    let six = &read.root.tools["flat-6"];
    assert_eq!((six.rpm, six.presets.len()), (16000, 1));
    assert_eq!(six.comment, "number = 3");
    let text = read.text().unwrap();
    assert!(!text.lines().any(|l| l.starts_with("number")), "{text}");
    assert_eq!(Library::from_text(&text, path).unwrap(), read);

    let wrong = old.replace("flutes = 2", "fluted = 2");
    let said = Library::from_text(&wrong, path).unwrap_err().to_string();
    assert!(said.contains("fluted"), "{said}");
}
