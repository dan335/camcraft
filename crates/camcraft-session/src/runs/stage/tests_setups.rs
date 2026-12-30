//! What of a setup beside its operations reaches a run's keys: how it is
//! held, laid out, located, grouped and posted, each edited alone. A field a
//! key leaves out is a run kept when it no longer stands, so each is here
//! once, with every key it moves.

use camcraft_engine::arrange::Arrangement;
use camcraft_job::orientation::{Axis, Orientation};
use camcraft_job::{Files, Job, Locate, Origin, Pins, Repeat, Rotation, StrategySpec, Tabs};

use super::tests::{EVERY_CUT, Moves, READ, job, keys_of, moved, moved_beside};
use super::*;

type Edit = fn(&mut Job);
/// An edit made with a helper of its test's.
type MadeWith = Box<dyn Fn(&mut Job)>;

/// Each edit of `base`'s first setup moves exactly the keys it should.
fn holds(base: Edit, edits: &[(&str, Edit, Moves)]) {
    let mut was = job();
    base(&mut was);
    let before = keys_of(&was, 0);
    for (what, edit, (expected, beside)) in edits {
        let mut now = was.clone();
        edit(&mut now);
        assert_ne!(now, was, "{what} edits nothing");
        let after = keys_of(&now, 0);
        assert_eq!(moved(&before, &after), *expected, "{what}");
        assert_eq!(moved_beside(&before, &after), *beside, "{what}, beside");
    }
}

/// Where a layout is held, how its parts repeat and are laid in a sheet, and
/// whether the setup is cut tool by tool: each shapes every cut.
#[test]
fn how_a_setup_is_laid_out_reaches_every_cut() {
    holds(
        |_| {},
        &[
            (
                "place moved",
                |j| j.setups[0].places[0].position = [50.0, 0.0, 0.0],
                EVERY_CUT,
            ),
            (
                "part copied",
                |j| j.layouts[0].parts[0].copies = 2,
                EVERY_CUT,
            ),
            (
                "part laid in a sheet",
                |j| j.layouts[0].parts[0].sheet = Some("board".into()),
                EVERY_CUT,
            ),
            (
                "part's turns",
                |j| j.layouts[0].parts[0].turns = Some(Rotation::HalfTurn),
                EVERY_CUT,
            ),
            (
                "cut tool by tool",
                |j| j.setups[0].group_by_tool = true,
                EVERY_CUT,
            ),
        ],
    );
    holds(
        |j| {
            j.layouts[0].parts[0].repeat = Repeat {
                across: 2,
                down: 1,
                gap: 7.0,
            };
        },
        &[
            (
                "a copy more across",
                |j| j.layouts[0].parts[0].repeat.across = 3,
                EVERY_CUT,
            ),
            (
                "a row more",
                |j| j.layouts[0].parts[0].repeat.down = 2,
                EVERY_CUT,
            ),
            (
                "the gap between copies",
                |j| j.layouts[0].parts[0].repeat.gap = 8.0,
                EVERY_CUT,
            ),
        ],
    );
}

/// A layout's tabs reach the paths of a clearing, which plans round them,
/// and the passes of every operation; not what each cuts, the finish's own
/// paths, nor the part as it is met.
#[test]
fn tabs_reach_what_plans_round_them() {
    let tabbed: Moves = (
        EVERY_CUT.0,
        &[
            "paths0", "planned0", "planned1", "paths2", "planned2", "left",
        ],
    );
    holds(
        |_| {},
        &[(
            "tabs",
            |j| j.layouts[0].tabs = Some(Tabs::default()),
            tabbed,
        )],
    );
    holds(
        |j| j.layouts[0].tabs = Some(Tabs::default()),
        &[
            (
                "tabs wider",
                |j| j.layouts[0].tabs.as_mut().unwrap().width += 1.0,
                tabbed,
            ),
            (
                "tabs taller",
                |j| j.layouts[0].tabs.as_mut().unwrap().height += 1.0,
                tabbed,
            ),
            (
                "tabs nearer",
                |j| j.layouts[0].tabs.as_mut().unwrap().spacing -= 1.0,
                tabbed,
            ),
            (
                "tabs in openings",
                |j| j.layouts[0].tabs.as_mut().unwrap().openings = true,
                tabbed,
            ),
        ],
    );
}

/// An adaptive clearing, which clears nothing left before it and so reads no
/// grid the tabs are on, reads them for its own paths all the same.
#[test]
fn tabs_reach_an_adaptive_clearings_own_paths() {
    holds(
        |j| {
            j.setups[0].operations.truncate(1);
            j.setups[0].operations[0].strategy = StrategySpec::named("adaptive").unwrap();
            assert!(!j.setups[0].operations[0].strategy.uses().rest);
        },
        &[(
            "tabs",
            |j| j.layouts[0].tabs = Some(Tabs::default()),
            (
                &["ground", "ready", "grid", "op0", "passes0", "read"],
                &["paths0", "planned0", "left"],
            ),
        )],
    );
}

/// What only the checks read of how a setup is held and posted moves what is
/// read of the run and none of its cuts.
#[test]
fn what_the_checks_read_moves_what_is_read_alone() {
    holds(
        |_| {},
        &[
            (
                "held from below",
                |j| j.setups[0].held_from_below ^= true,
                READ,
            ),
            (
                "how it is split into programs",
                |j| j.machines[0].files = Files::PerSetup,
                READ,
            ),
            (
                "the machine's name",
                |j| j.machines[0].name = "other".into(),
                READ,
            ),
            (
                "its files' name",
                |j| j.machines[0].programs[0].file = Some("other".into()),
                READ,
            ),
            (
                "the operations written",
                |j| j.machines[0].programs[0].operations = Some(vec!["rough".into()]),
                READ,
            ),
        ],
    );
}

/// An operation added with a tool narrower than any before makes the grid
/// finer: what reads the material on it is made again, the finish is not.
#[test]
fn a_narrower_tool_makes_the_grid_finer() {
    holds(
        |j| {
            let mut fine = j.tools["rough-6-flat"].clone();
            fine.diameter = 2.0;
            j.tools.insert("fine".into(), fine);
        },
        &[(
            "a narrower operation added",
            |j| {
                let mut last = j.setups[0].operations[1].clone();
                last.name = "last".into();
                last.tool = Some("fine".into());
                j.setups[0].operations.push(last);
            },
            (
                &["grid", "passes0", "passes2", "read"],
                &["paths0", "planned0", "paths2", "planned2", "left"],
            ),
        )],
    );
}

/// The job with its second setup turned over on dowel pins, in holes the
/// first bores for it.
fn pinned() -> Job {
    let mut j = job();
    let mut bore = j.setups[0].operations[0].clone();
    bore.name = "pin holes".into();
    bore.locates = Some("under".into());
    j.setups[0].operations.push(bore);
    let under = &mut j.setups[1];
    under.starts_from = Some("top".into());
    under.locate = Locate::Pins(Pins::default());
    j
}

/// Where dowel pins stand decides where the holes are bored in one setup and
/// where the block stands in the other: what either says of them shapes
/// every cut of both.
#[test]
fn pins_shape_both_setups_on_them() {
    let pins = |j: &mut Job, set: fn(&mut Pins)| {
        let mut p = *j.setups[1].locate.pins().unwrap();
        set(&mut p);
        j.setups[1].locate = Locate::Pins(p);
    };
    let edits: Vec<(&str, MadeWith)> = vec![
        ("pin", Box::new(move |j| pins(j, |p| p.pin = 8.0))),
        ("fit", Box::new(move |j| pins(j, |p| p.fit += 0.05))),
        (
            "how far into the spoilboard",
            Box::new(move |j| pins(j, |p| p.into_spoilboard += 1.0)),
        ),
        (
            "a wider tool in the setup on the pins",
            Box::new(|j| {
                let mut wide = j.tools["rough-6-flat"].clone();
                wide.diameter = 12.0;
                j.tools.insert("wide".into(), wide);
                j.setups[1].operations[0].tool = Some("wide".into());
            }),
        ),
        (
            "a wider tool in the setup that bores",
            Box::new(|j| {
                let mut wide = j.tools["rough-6-flat"].clone();
                wide.diameter = 12.0;
                j.tools.insert("wide".into(), wide);
                j.setups[0].operations[0].tool = Some("wide".into());
            }),
        ),
        (
            "the work zero of the setup that bores",
            Box::new(|j| {
                j.setups[0].origin = Origin::ModelOrigin {
                    offset: [1.0, 0.0, 0.0],
                };
            }),
        ),
        (
            "the work zero of the setup on the pins",
            Box::new(|j| {
                j.setups[1].origin = Origin::ModelOrigin {
                    offset: [1.0, 0.0, 0.0],
                };
            }),
        ),
        (
            "how the setup on the pins is turned over",
            Box::new(|j| {
                j.setups[1].places[0].orientation = Orientation {
                    z: Axis::NegZ,
                    x: Axis::PosX,
                };
            }),
        ),
        (
            "where the setup on the pins holds it",
            Box::new(|j| j.setups[1].places[0].position = [5.0, 0.0, 0.0]),
        ),
        (
            "what the setup on the pins machines",
            Box::new(|j| {
                let name = j.models[0].name.clone();
                j.setups[1].models = vec![name];
            }),
        ),
    ];
    let was = pinned();
    assert!(was.pinned_from(1) == Some(0) && was.pin_holes_of(0).is_some());
    for (what, edit) in edits {
        let mut now = was.clone();
        edit(&mut now);
        for setup in 0..2 {
            let moved = moved(&keys_of(&was, setup), &keys_of(&now, setup));
            assert!(
                moved.contains(&"ground".to_string()),
                "{what}: setup {setup}: {moved:?}"
            );
        }
    }
    // What no pin is placed by reaches the other setup's cuts by nothing.
    let mut now = was.clone();
    now.setups[1].operations[1].passes.feed += 1.0;
    assert_eq!(
        moved(&keys_of(&was, 0), &keys_of(&now, 0)),
        Vec::<String>::new()
    );
}

/// A setup cut tool by tool is kept whole or not at all: it has no stages,
/// as an operation in it may clear what one listed after it left, and a
/// setup that starts from it reads all of it, a feed too.
#[test]
fn a_setup_cut_tool_by_tool_is_kept_whole() {
    let mut was = job();
    was.setups[1].starts_from = Some("top".into());
    let mut fed = was.clone();
    fed.setups[0].operations[1].passes.feed += 1.0;
    let from = |a: &Job, b: &Job| keys_of(a, 1).from != keys_of(b, 1).from;
    assert!(keys_of(&was, 0).stages(0).is_some());
    assert!(!from(&was, &fed), "a feed moves no cut of what it leaves");
    for j in [&mut was, &mut fed] {
        j.setups[0].group_by_tool = true;
    }
    assert!((0..3).all(|i| keys_of(&was, 0).stages(i).is_none()));
    assert!(from(&was, &fed), "cut tool by tool, all of it is read");
}

/// A machine renamed in the library, which its id tells is the same one, moves
/// only what is read: no toolpath is made again, of its setups or of one that
/// starts from another.
#[test]
fn a_machine_renamed_keeps_its_toolpaths() {
    let mut was = job();
    was.machines[0].spec.id = Some("one".into());
    was.setups[1].starts_from = Some("top".into());
    let mut now = was.clone();
    now.machines[0].name = "shop router".into();
    let (a, b) = (keys_of(&was, 0), keys_of(&now, 0));
    assert_eq!(moved(&a, &b), ["read"]);
    let (a, b) = (keys_of(&was, 1), keys_of(&now, 1));
    assert_eq!(a.from, b.from);
    for i in 0..3 {
        assert_eq!(a.linked(i), b.linked(i), "operation {i}");
    }
}

/// A setup starts from the run made for one machine: the same setup run for
/// another, however alike the machines, is another start, and what a run for
/// one kept is found under that one's start alone.
#[test]
fn a_start_is_one_machines() {
    let mut j = job();
    let twin = j.spec("router").unwrap().clone();
    j.put_machine("twin", twin);
    j.setups[1].starts_from = Some("top".into());
    let models = Models::arranged(std::iter::empty(), Arrangement::none());
    let top = |machine| keys(&j, 0, Some(machine), &models, &[]).unwrap();
    let (router, twin) = (top("router"), top("twin"));
    let on = |start: &SetupKeys| keys(&j, 1, Some("router"), &models, &[start]).unwrap();
    let (a, b) = (on(&router), on(&twin));
    let (moved, beside) = (moved(&a, &b), moved_beside(&a, &b));
    assert_eq!(moved, ["starts", "passes0", "passes1", "passes2", "read"]);
    assert!(beside.contains(&"from".to_string()), "{beside:?}");
    for i in 0..3 {
        assert_ne!(a.linked(i), b.linked(i), "operation {i}");
        assert_eq!(a.linked_starting_as(i, &b), b.linked(i), "operation {i}");
        assert_eq!(b.linked_starting_as(i, &a), a.linked(i), "operation {i}");
    }
}
