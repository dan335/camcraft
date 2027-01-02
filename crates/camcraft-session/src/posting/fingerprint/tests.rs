use std::collections::HashMap;
use std::path::PathBuf;

use camcraft_job::TableTool;

use super::*;
use crate::{parse_job, read_job, write_job};

/// A folder of the test's own, emptied.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "camcraft-fingerprint-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A model file's bytes, written by the test, so its fingerprint is the same
/// wherever the test runs.
const PART: &[u8] = b"solid part\nendsolid part\n";

/// The example job, its model a file of [`PART`] in `dir`, and a third
/// operation after its two that its NC program does not write.
fn job_in(dir: &Path) -> Job {
    std::fs::write(dir.join("part.stl"), PART).unwrap();
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft"),
    )
    .unwrap()
    .replace("../fixtures/step/sled_base.step", "part.stl")
    .replace("path = \"part.stl\"", "path = \"part.stl\"\nunits = \"mm\"");
    let mut job = parse_job(&text, "rail-jig").unwrap();
    let mut last = job.setups[0].operations[1].clone();
    last.name = "again".into();
    job.setups[0].operations.push(last);
    job.machines[0].programs[0].operations = Some(vec!["rough".into(), "finish".into()]);
    job.validate().unwrap();
    job
}

/// `job`'s first program.
fn first_of(job: &Job) -> ProgramOf<'_> {
    job.programs().next().unwrap()
}

fn of(job: &Job, dir: &Path) -> String {
    fingerprint(job, first_of(job), dir).unwrap()
}

/// A job unchanged has the same fingerprint after it is saved and read
/// again, and the same on every system and in every session: the one held
/// here.
#[test]
fn an_unchanged_job_keeps_its_fingerprint() {
    let dir = scratch("unchanged");
    let job = job_in(&dir);
    let first = of(&job, &dir);
    assert_eq!(first.len(), 64);
    assert_eq!(of(&job, &dir), first);
    let path = dir.join("again.camcraft");
    write_job(&path, &job).unwrap();
    let again = read_job(&path).unwrap();
    assert_eq!(of(&again, &dir), first);
    // A model file written again as it was, a newer file of the same
    // content, and the job's files moved together to another folder: the
    // same.
    std::fs::write(dir.join("part.stl"), PART).unwrap();
    assert_eq!(of(&job, &dir), first);
    let moved = scratch("unchanged-moved");
    let moved_job = job_in(&moved);
    assert_eq!(of(&moved_job, &moved), first);
    // The model under another name, the job naming it there: the same.
    std::fs::rename(moved.join("part.stl"), moved.join("renamed.stl")).unwrap();
    let mut renamed = moved_job.clone();
    renamed.models[0].path = "renamed.stl".into();
    assert_eq!(of(&renamed, &moved), first);
    // What it is, held, so a fingerprint taken another way, or on another
    // system, is caught.
    assert_eq!(
        first, "494ff4fa4e0b8299006c9ca1e88a3287aaab2c0ca2774b4bfb5987e0406259d7",
        "the fingerprint of the example job moved: if what goes into it changed on \
         purpose, change WHAT, so none recorded before reads as current"
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&moved);
}

/// A built-in post is taken by its name and, above 1, its revision: Masso in
/// inches, at 5 since 0.19.1 changed its feed words, a program came to say
/// its work zero and list its tools, and the centres of its arcs were written
/// equally far from their ends, is taken with its revision, so a
/// setup posted with it by a build before reads as out of date; Masso, at 3,
/// too (the held fingerprint above). A post at 1 is taken by its name alone, as
/// every built-in post was before posts had revisions.
#[test]
fn a_built_in_post_is_taken_with_its_revision() {
    let dir = scratch("revision");
    let mut job = job_in(&dir);
    for m in job.specs_mut() {
        "masso-inch".clone_into(&mut m.post);
    }
    let revised = Post::Revised {
        name: "masso-inch",
        revision: 5,
    };
    #[derive(Serialize)]
    struct Of<'a> {
        post: Post<'a>,
    }
    assert_eq!(
        toml::to_string(&Of { post: revised }).unwrap().trim(),
        "[post.Revised]\nname = \"masso-inch\"\nrevision = 5"
    );
    assert_eq!(
        toml::to_string(&Of {
            post: Post::Builtin("masso")
        })
        .unwrap()
        .trim(),
        "[post]\nBuiltin = \"masso\""
    );
    // Its post written as above, where before revisions it was written
    // `Builtin = "masso-inch"`: a fingerprint recorded then is not this one.
    assert_eq!(
        of(&job, &dir),
        "693f89815967a4226464921fef24f7fc5771ab52646704a1373734df0563f1f3",
        "the fingerprint of the example job posted in inches moved"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a tool says that decides no move leaves the fingerprint as it was: its
/// coating, and what each preset is for. So the System library's presets
/// coming to say their materials put no posted program out of date. A
/// preset's feed, which was always in it, still does.
#[test]
fn what_a_preset_is_for_does_not_decide_the_fingerprint() {
    use camcraft_job::{Coating, Grade, MaterialKind, Preset};
    let dir = scratch("preset-for");
    let mut job = job_in(&dir);
    let name = job.setups[0].operations[0].tool.clone().unwrap();
    let preset: Preset = toml::from_str(
        "name = \"Hardwood\"
feed = 1500.0
",
    )
    .unwrap();
    job.tools.get_mut(&name).unwrap().presets = vec![preset];
    let first = of(&job, &dir);

    let mut said = job.clone();
    let tool = said.tools.get_mut(&name).unwrap();
    tool.coating = Some(Coating::Tin);
    tool.presets[0].material = Some(MaterialKind::Steel);
    tool.presets[0].grade = Some(Grade::Mild);
    tool.presets[0].worked_out = true;
    tool.presets[0].ramp_angle = Some(2.0);
    assert_eq!(of(&said, &dir), first);

    let mut faster = job.clone();
    faster.tools.get_mut(&name).unwrap().presets[0].feed = Some(1600.0);
    assert_ne!(of(&faster, &dir), first);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Whether the stock is held down from below is read only by the checks,
/// and decides nothing written: turned either way, the fingerprint stays.
#[test]
fn held_from_below_does_not_decide_the_fingerprint() {
    let dir = scratch("held-from-below");
    let job = job_in(&dir);
    let first = of(&job, &dir);
    let mut other = job.clone();
    other.setups[0].held_from_below = !job.setups[0].held_from_below;
    assert_eq!(of(&other, &dir), first);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An operation the NC program writes, changed, changes the fingerprint; so
/// does one before it, which cuts the material it cuts, and its tool. One
/// after the last it writes, which changes nothing it writes, does not.
#[test]
fn what_is_written_decides_the_fingerprint() {
    let dir = scratch("decides");
    let job = job_in(&dir);
    let first = of(&job, &dir);

    let mut changed = job.clone();
    changed.setups[0].operations[1].passes.stepover = 1.25;
    assert_ne!(of(&changed, &dir), first, "an operation written");

    let mut changed = job.clone();
    changed.machines[0].programs[0].operations = Some(vec!["finish".into()]);
    let finish_only = of(&changed, &dir);
    assert_ne!(finish_only, first, "which operations are written");
    changed.setups[0].operations[0].passes.stepover = 2.5;
    assert_ne!(
        of(&changed, &dir),
        finish_only,
        "an operation before one written, not written itself"
    );

    let mut changed = job.clone();
    let tool = changed.setups[0].operations[0].tool.clone().unwrap();
    changed.tools.get_mut(&tool).unwrap().rpm += 1000;
    assert_ne!(of(&changed, &dir), first, "the tool of one written");

    let mut changed = job.clone();
    changed.setups[0].operations[2].passes.stepover = 0.5;
    changed.setups[0].operations[2].name = "polish".into();
    assert_eq!(of(&changed, &dir), first, "one after the last written");

    type Change<'a> = (&'a str, &'a dyn Fn(&mut Job));
    let changes: [Change<'_>; 7] = [
        ("the work offset", &|j| j.machines[0].programs[0].wcs = 55),
        ("the file name", &|j| {
            j.machines[0].programs[0].file = Some("other".into());
        }),
        ("the post", &|j| {
            let m = j.machines[0].name.clone();
            j.spec_mut(&m).unwrap().post = "grbl".into();
        }),
        ("one file or several", &|j| {
            j.machines[0].files = camcraft_job::Files::PerSetup;
        }),
        ("the tolerance", &|j| j.tolerance = 0.04),
        ("the stock", &|j| {
            j.layouts[0].stocks[0].spec = camcraft_job::StockSpec::AroundModels {
                models: Vec::new(),
                margin: [3.0; 3],
                below: 0.0,
            };
        }),
        ("the work zero", &|j| {
            j.setups[0].origin = camcraft_job::Origin::stock_corner();
        }),
    ];
    for (what, change) in changes {
        let mut changed = job.clone();
        change(&mut changed);
        assert_ne!(of(&changed, &dir), first, "{what}");
    }

    // The machine: one that says nothing but its post is no machine (decision
    // 0081); one that says more is taken as what it is, but for its post, which
    // is taken as the post. What it is called decides nothing (decision 0136).
    let mut changed = job.clone();
    changed.machines[0].name = "bare".into();
    assert_eq!(of(&changed, &dir), first, "the machine's name");
    changed.spec_mut("bare").unwrap().fastest_feed = Some(5000.0);
    let fast = of(&changed, &dir);
    assert_ne!(fast, first, "what the machine is");
    let mut renamed = changed.clone();
    renamed.machines[0].name = "router 2".into();
    assert_eq!(of(&renamed, &dir), fast, "renamed in the library");
    let mut posted_otherwise = changed.clone();
    posted_otherwise.spec_mut("bare").unwrap().post = "grbl".into();
    assert_ne!(of(&posted_otherwise, &dir), fast, "the post of a machine");

    // Which library tool and machine each is: linked, a job is as it was
    // posted.
    changed.spec_mut("bare").unwrap().id = Some("m-1".into());
    let tool = changed.setups[0].operations[0].tool.clone().unwrap();
    changed.tools.get_mut(&tool).unwrap().id = Some("t-1".into());
    assert_eq!(of(&changed, &dir), fast, "linked to a library");

    // Whether it is written of its own accord, or recorded as posted, is not
    // what is written.
    let mut changed = job.clone();
    changed.machines[0].auto = true;
    changed.machines[0].programs[0].posted = Some("anything".into());
    changed.machines[0].name = "renamed".into();
    assert_eq!(of(&changed, &dir), first);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An operation after the last a program writes changes what it writes where
/// the setup is cut tool by tool, as the order is chosen over every operation;
/// and where its tool is narrower than every other, as the stock what is
/// written was laid on is simulated more finely for it.
#[test]
fn an_operation_after_the_last_written_counts_where_it_changes_them() {
    let dir = scratch("after-the-last");
    let job = job_in(&dir);
    let first = of(&job, &dir);

    let mut grouped = job.clone();
    grouped.setups[0].group_by_tool = true;
    let as_grouped = of(&grouped, &dir);
    grouped.setups[0].operations[2].tool = job.setups[0].operations[0].tool.clone();
    assert_ne!(of(&grouped, &dir), as_grouped, "the order chosen over it");

    let mut narrower = job.clone();
    let mut tool = job.tool_for(&job.setups[0].operations[2]).unwrap().clone();
    tool.diameter = 0.5;
    narrower.tools.insert("narrow".into(), tool);
    assert_eq!(of(&narrower, &dir), first, "named by no operation");
    narrower.setups[0].operations[2].tool = Some("narrow".into());
    assert_ne!(of(&narrower, &dir), first, "the stock simulated finer");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The number a tool the programs write has on their machine is in the
/// fingerprint, wherever it comes from, and nothing else of that machine's
/// tool table is: another tool in it, one of the job's that the programs do
/// not use, what the table calls a tool, and where the same number comes from
/// move nothing. No machine's numbers move another's programs.
#[test]
fn a_tools_number_moves_only_the_programs_that_write_it() {
    let dir = scratch("tool-numbers");
    let mut job = job_in(&dir);
    let mut second = job.machines[0].clone();
    second.name = "mill".into();
    second.programs[0].folder = Some("mill".into());
    second.name = "mill".into();
    job.machines.push(second);
    let spare = ToolSpec {
        diameter: 3.0,
        ..job.tools["rough-6-flat"].clone()
    };
    job.tools.insert("spare".into(), spare);
    job.keep_tool_numbers();
    let both = |j: &Job| {
        j.validate().unwrap();
        j.programs()
            .map(|of| fingerprint(j, of, &dir).unwrap())
            .collect::<Vec<_>>()
    };
    let first = both(&job);
    let with = |edit: &dyn Fn(&mut Machine, &Job)| {
        let mut j = job.clone();
        edit(j.spec_mut("router").unwrap(), &job);
        both(&j)
    };
    let typed = |tool: &'static str, n: u32| {
        with(&move |m, _| {
            m.tool_numbers.insert(tool.into(), n);
        })
    };
    let held = |tool: &'static str, n: u32| {
        with(&move |m, job| {
            m.tool_table
                .insert(n, TableTool::of(tool, &job.tools[tool]));
        })
    };

    for moved in [typed("finish-6-ball", 7), held("finish-6-ball", 7)] {
        assert_ne!(moved[0], first[0], "the router's NC program");
        assert_eq!(moved[1], first[1], "the mill's");
    }
    assert_eq!(
        typed("finish-6-ball", 7),
        held("finish-6-ball", 7),
        "typed or in the table, the program is the same"
    );
    assert_eq!(typed("finish-6-ball", 2), first, "the number it had");
    assert_eq!(typed("spare", 9), first, "a tool not used");

    // A table that has both tools the programs write, and then more.
    let full = |edit: &dyn Fn(&mut Machine, &Job)| {
        with(&|m, job| {
            for (n, tool) in [(4, "rough-6-flat"), (7, "finish-6-ball")] {
                m.tool_table
                    .insert(n, TableTool::of(tool, &job.tools[tool]));
            }
            edit(m, job);
        })
    };
    let table = full(&|_, _| {});
    assert_ne!(table[0], first[0]);
    let more = full(&|m, job| {
        m.tool_table
            .insert(9, TableTool::of("spare", &job.tools["spare"]));
        m.tool_numbers.insert("rough-6-flat".into(), 4);
    });
    assert_eq!(more, table, "another tool loaded, and T4 typed as T4");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the program calls a cutter, and the cutter itself, are in the
/// fingerprint; what the library calls it is not.
#[test]
fn the_cutter_a_program_writes_moves_it() {
    let dir = scratch("tool-cutter");
    let job = job_in(&dir);
    let first = of(&job, &dir);
    let with = |edit: &dyn Fn(&mut ToolSpec)| {
        let mut j = job.clone();
        edit(j.tools.get_mut("finish-6-ball").unwrap());
        of(&j, &dir)
    };
    assert_ne!(with(&|t| t.comment = "another".into()), first);
    assert_ne!(with(&|t| t.diameter = 5.0), first);
    assert_eq!(with(&|t| t.library_name = Some("6 ball".into())), first);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A model's file changed on disk changes the fingerprint, though the job
/// is the same; one that cannot be read has none.
#[test]
fn a_model_file_changed_changes_the_fingerprint() {
    let dir = scratch("model");
    let job = job_in(&dir);
    let first = of(&job, &dir);
    std::fs::write(dir.join("part.stl"), b"solid part\n\nendsolid part\n").unwrap();
    assert_ne!(of(&job, &dir), first);
    std::fs::write(dir.join("part.stl"), PART).unwrap();
    assert_eq!(of(&job, &dir), first);
    std::fs::remove_file(dir.join("part.stl")).unwrap();
    assert!(fingerprint(&job, first_of(&job), &dir).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Which body of its file a model is decides what is cut, so another body
/// changes the fingerprint, of the same file; the whole file, which names
/// none, is what it was before bodies could be named.
#[test]
fn the_body_a_model_is_changes_the_fingerprint() {
    let dir = scratch("body");
    let job = job_in(&dir);
    let first = of(&job, &dir);
    let body = |b: Option<u32>| {
        let mut j = job.clone();
        j.models[0].body = b;
        of(&j, &dir)
    };
    assert_eq!(body(None), first);
    assert_ne!(body(Some(1)), first);
    assert_ne!(body(Some(1)), body(Some(2)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A setup that starts from what another left is fingerprinted with that
/// setup, which made the material it is planned against: a change to the
/// top changes the bottom's fingerprint. From fresh blocks, the top is
/// nothing to it; and the top's own fingerprint is the same either way.
#[test]
fn a_setup_is_fingerprinted_with_the_setups_it_starts_from() {
    use camcraft_job::orientation::{Axis, Orientation};
    let dir = scratch("starts");
    let mut job = job_in(&dir);
    let mut bottom = job.setups[0].clone();
    bottom.name = "bottom".into();
    bottom.places[0].orientation = Orientation {
        z: Axis::NegZ,
        x: Axis::PosX,
    };
    job.setups.push(bottom);
    let mut entry = job.machines[0].programs[0].clone();
    entry.setup = "bottom".into();
    entry.wcs = 55;
    job.machines[0].programs.push(entry);
    job.validate().unwrap();
    let bottom_of = |job: &Job| fingerprint(job, job.programs().nth(1).unwrap(), &dir).unwrap();
    let top_change = |job: &Job| {
        let mut changed = job.clone();
        changed.setups[0].operations[0].passes.stepover = 2.5;
        changed
    };

    let fresh = bottom_of(&job);
    assert_eq!(bottom_of(&top_change(&job)), fresh, "from fresh blocks");
    let top = of(&job, &dir);

    job.setups[1].starts_from = Some(job.setups[0].name.clone());
    job.validate().unwrap();
    let carried = bottom_of(&job);
    assert_ne!(carried, fresh, "the setting");
    assert_eq!(of(&job, &dir), top, "the top's own");
    assert_ne!(
        bottom_of(&top_change(&job)),
        carried,
        "an operation of the top"
    );
    let mut changed = job.clone();
    let tool = changed.setups[0].operations[0].tool.clone().unwrap();
    changed.tools.get_mut(&tool).unwrap().diameter += 1.0;
    assert_ne!(bottom_of(&changed), carried, "a tool of the top");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A setup's fixtures decide its fingerprint, the file of a model one is
/// among them: each added, moved or its file changed changes it. A setup
/// without any has the fingerprint it had before fixtures, held in
/// [`an_unchanged_job_keeps_its_fingerprint`].
#[test]
fn a_setup_is_fingerprinted_with_its_fixtures() {
    use camcraft_job::{
        FIXTURE_CLEARANCE, FixtureDef, FixturePlace, FixtureShape, Height, HeightRef,
    };
    let dir = scratch("fixtures");
    let job = job_in(&dir);
    let first = of(&job, &dir);

    let mut clamped = job.clone();
    clamped.setups[0].fixtures.push(FixtureDef {
        name: "clamp".into(),
        shape: FixtureShape::Box {
            size: [40.0, 25.0],
            angle: 0.0,
            x: FixturePlace::Min { offset: -10.0 },
            y: FixturePlace::Center {},
            top: Height {
                reference: HeightRef::StockTop,
                offset: 18.0,
            },
        },
        clearance: FIXTURE_CLEARANCE,
    });
    clamped.validate().unwrap();
    let clamp = of(&clamped, &dir);
    assert_ne!(clamp, first, "a clamp added");
    let mut moved = clamped.clone();
    if let FixtureShape::Box { x, .. } = &mut moved.setups[0].fixtures[0].shape {
        *x = FixturePlace::Min { offset: -12.0 };
    }
    assert_ne!(of(&moved, &dir), clamp, "the clamp moved");
    let mut wider = clamped.clone();
    wider.setups[0].fixtures[0].clearance = 8.0;
    assert_ne!(of(&wider, &dir), clamp, "its clearance");

    // A vise made of a model file: what the file says decides it too.
    std::fs::write(dir.join("vise.stl"), b"solid vise\nendsolid vise\n").unwrap();
    let mut vised = clamped.clone();
    let mut vise = vised.models[0].clone();
    vise.name = "vise".into();
    vise.path = "vise.stl".into();
    vised.models.push(vise);
    vised.setups[0].fixtures.push(FixtureDef {
        name: "vise".into(),
        shape: FixtureShape::Model {
            model: "vise".into(),
            transform: Default::default(),
        },
        clearance: FIXTURE_CLEARANCE,
    });
    vised.validate().unwrap();
    let held = of(&vised, &dir);
    assert_ne!(held, clamp, "a vise added");
    std::fs::write(dir.join("vise.stl"), b"solid vise\n\nendsolid vise\n").unwrap();
    assert_ne!(of(&vised, &dir), held, "the vise's file changed");

    // Taken away again, the setup is as it was.
    let mut bare = vised.clone();
    bare.setups[0].fixtures.clear();
    bare.models.retain(|m| m.name != "vise");
    assert_eq!(of(&bare, &dir), first);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A program is not posted until it is recorded as posted, current while what
/// it writes is unchanged, out of date when that changes, and current again
/// when the change is undone.
#[test]
fn a_program_stands_by_its_fingerprints() {
    let dir = scratch("standing");
    let mut job = job_in(&dir);
    let stands = |job: &Job| standing(job, first_of(job), &dir);
    assert_eq!(stands(&job), Standing::NotPosted);
    job.machines[0].programs[0].posted = Some(of(&job, &dir));
    assert_eq!(stands(&job), Standing::Current);
    let before = job.clone();
    job.setups[0].operations[1].passes.feed = 1000.0;
    assert_eq!(stands(&job), Standing::OutOfDate);
    job = before;
    assert_eq!(stands(&job), Standing::Current);
    std::fs::write(dir.join("part.stl"), b"solid other\nendsolid other\n").unwrap();
    assert_eq!(stands(&job), Standing::OutOfDate);
    // What its model file says not known, it cannot be read or it is given
    // by nothing: not known, which is not out of date.
    std::fs::remove_file(dir.join("part.stl")).unwrap();
    assert_eq!(stands(&job), Standing::NotKnown);
    let none = HashMap::new();
    assert_eq!(
        standing_with(&job, first_of(&job), &dir, &mut known(&none)),
        Standing::NotKnown
    );
    // Given as it was, without the file: current.
    let given = HashMap::from([(dir.join("part.stl"), content_of(PART))]);
    assert_eq!(
        standing_with(&job, first_of(&job), &dir, &mut known(&given)),
        Standing::Current
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each operation an NC program writes is fingerprinted by itself as well,
/// so that where the setup changed, which of them did can be told from the
/// job alone, after it is opened again: one changed, or its tool; one added
/// to what is written, one taken out; two put in another order; none of
/// them, where only the tolerance changed; and nothing to tell by, where no
/// operation was recorded, as by a build before they were.
#[test]
fn which_operations_changed_is_told_from_the_job() {
    let dir = scratch("which");
    let mut job = job_in(&dir);
    let entry = |job: &Job| job.machines[0].programs[0].clone();
    let recorded = operation_fingerprints(&job, &entry(&job)).unwrap();
    let names: Vec<&str> = recorded.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["rough", "finish"]);
    assert!(recorded.iter().all(|p| p.fingerprint.len() == 64));
    job.machines[0].programs[0].posted = Some(of(&job, &dir));
    job.machines[0].programs[0].posted_operations = recorded;
    let posted = job.clone();
    let changed = |job: &Job| operations_changed(job, &entry(job));
    let ops = |changed: &[&str], added: &[&str], removed: &[&str], moved: &[&str]| {
        let v = |n: &[&str]| n.iter().map(ToString::to_string).collect::<Vec<_>>();
        Changed::Operations {
            changed: v(changed),
            added: v(added),
            removed: v(removed),
            moved: v(moved),
        }
    };

    // As posted, none of them.
    assert_eq!(changed(&posted), Changed::SomethingElse);

    let mut finish = posted.clone();
    finish.setups[0].operations[1].passes.stepover = 1.25;
    assert_eq!(changed(&finish), ops(&["finish"], &[], &[], &[]));
    assert_eq!(
        changed(&finish).said("top"),
        "operation 'finish' of 'top' has changed since it was posted"
    );

    let mut tool = posted.clone();
    let name = tool.setups[0].operations[0].tool.clone().unwrap();
    tool.tools.get_mut(&name).unwrap().diameter += 1.0;
    let with_it: Vec<&str> = posted.setups[0]
        .operations
        .iter()
        .filter(|o| o.tool.as_deref() == Some(name.as_str()) && o.name != "again")
        .map(|o| o.name.as_str())
        .collect();
    assert_eq!(changed(&tool), ops(&with_it, &[], &[], &[]));

    let mut added = posted.clone();
    added.machines[0].programs[0].operations = None;
    assert_eq!(changed(&added), ops(&[], &["again"], &[], &[]));

    let mut removed = posted.clone();
    removed.machines[0].programs[0].operations = Some(vec!["finish".into()]);
    assert_eq!(changed(&removed), ops(&[], &[], &["rough"], &[]));
    assert_eq!(
        changed(&removed).said("top"),
        "operation 'rough' has been taken out of 'top' since it was posted"
    );

    let mut moved = posted.clone();
    moved.setups[0].operations.swap(0, 1);
    assert_eq!(changed(&moved), ops(&[], &[], &[], &["finish", "rough"]));
    assert_eq!(
        changed(&moved).said("top"),
        "operations 'finish', 'rough' of 'top' have been put in another order since it was \
         posted"
    );

    let mut tolerance = posted.clone();
    tolerance.tolerance /= 2.0;
    assert_ne!(of(&tolerance, &dir), of(&posted, &dir));
    assert_eq!(changed(&tolerance), Changed::SomethingElse);
    let said = changed(&tolerance).said("top");
    assert!(
        said.starts_with("setup 'top' has changed since it was posted, but none of the"),
        "{said}"
    );

    let mut before = finish.clone();
    before.machines[0].programs[0].posted_operations.clear();
    assert_eq!(changed(&before), Changed::NotRecorded);
    assert_eq!(
        changed(&before).said("top"),
        "setup 'top' has changed since it was posted"
    );

    // Saved and read again, what was recorded is as it was.
    let path = dir.join("posted.camcraft");
    write_job(&path, &posted).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("[[machine.program.posted_operation]]"),
        "{text}"
    );
    let again = read_job(&path).unwrap();
    assert_eq!(entry(&again), entry(&posted));
    let _ = std::fs::remove_dir_all(&dir);
}

/// What camcraft 0.23.0 wrote, posting the 3D test part roughed and
/// finished by two scallops, one leaving its direction out and one asked
/// to climb, before format 5 made a scallop climb unless asked (decision
/// 0096): its record of what was posted is as it wrote it, its model's path
/// the repository's.
const POSTED_IN_FORMAT_FOUR: &str = r#"version = 4
written_by = "camcraft 0.23.0+3dcec59"
tolerance = 0.05

[tools.ball-6]
kind = "ball"
diameter = 6.0
rpm = 18000
comment = "6mm ball"
flute_length = 20.0
shank_diameter = 6.0
stickout = 22.5

[tools.flat-6]
kind = "flat"
diameter = 6.0
rpm = 18000
comment = "6mm flat"
flute_length = 20.0
shank_diameter = 6.0
stickout = 22.5

[machines.masso]

[[model]]
name = "part"
path = "fixtures/step/ops_3d.step"

[[layout]]
name = "block"

[[layout.part]]
model = "part"

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [5.0, 5.0, 0.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "block"

[[setup.operation]]
name = "rough"
strategy = "adaptive"
tool = "flat-6"

[setup.operation.heights.clearance]
ref = "stock-top"
offset = 6.0

[setup.operation.passes]
stepover = 2.0
stepdown = 6.0
feed = 1500.0
max_cut_step = 0.5

[setup.operation.passes.stock_to_leave]
radial = 0.5
axial = 0.5

[[setup.operation]]
name = "scallop"
strategy = "scallop"
tool = "ball-6"

[setup.operation.heights.clearance]
ref = "stock-top"
offset = 6.0

[setup.operation.passes]
stepover = 1.0
feed = 1500.0
max_cut_step = 0.5

[[setup.operation]]
name = "scallop-climb"
strategy = "scallop"
direction = "climb"
tool = "ball-6"

[setup.operation.heights.clearance]
ref = "stock-top"
offset = 6.0

[setup.operation.passes]
stepover = 1.0
feed = 1500.0
max_cut_step = 0.5

[[output]]
name = "masso"
machine = "masso"

[[output.setup]]
name = "top"
posted = "5a5b5d187329a1603e4ad6f6a0baf3d1f0052c33ccfc2cbed24b4bf731a7e86c"

[[output.setup.posted_operation]]
name = "rough"
fingerprint = "8576b44d5dfd3df3e2316c5697fc697625c33412a6924fdff8a2cf8f49c77dbc"

[[output.setup.posted_operation]]
name = "scallop"
fingerprint = "774a6d56868ed5ba18873ede8e0b01054186b1858389a09ab6601abebe07ffa3"

[[output.setup.posted_operation]]
name = "scallop-climb"
fingerprint = "cab35b9f96c705b834c1707c09c4ec5ce31a9eefb62c599f465345fa1e87ccf5"
"#;

/// A setup posted before format 7 reads as needing posting again, once: the
/// record of each of its operations was taken with its tool's own number,
/// which a tool has no more (decision 0132). This one was posted in format 4.
/// Recorded anew, it is current.
#[test]
fn a_setup_posted_before_format_seven_reads_as_changed_once() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut job = parse_job(POSTED_IN_FORMAT_FOUR, "posted").unwrap();
    let entry = job.machines[0].programs[0].clone();
    assert_eq!(standing(&job, first_of(&job), &dir), Standing::OutOfDate);
    assert_eq!(
        operations_changed(&job, &entry),
        Changed::Operations {
            changed: vec!["rough".into(), "scallop".into(), "scallop-climb".into()],
            added: Vec::new(),
            removed: Vec::new(),
            moved: Vec::new(),
        }
    );
    job.machines[0].programs[0].posted = Some(of(&job, &dir));
    assert_eq!(standing(&job, first_of(&job), &dir), Standing::Current);
}
