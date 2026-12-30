use super::*;
use crate::posting::compare::sim_runs;
use crate::posting::post::tests::{drilled_holes, example, scratch};
use crate::{Listed, builtin_posts, listing, load_profile};
use camcraft_geom::synthetic::cuboid;
use camcraft_post::op::lower_traced;
use camcraft_post::readback::{self, Step};
use camcraft_post::render::render_traced;
use camcraft_post::work_zero::WorkZero;
use camcraft_sim::stock::Stock;
use camcraft_toolpath::fixtures::PlacedFixture;
use camcraft_toolpath::path::toolpath::{MoveRole, Toolpath};
use glam::{DVec3, dvec3};

/// The example job posted with `post`: one file for the setup where its
/// control changes tools inside a program, otherwise one for each tool.
fn posting_with(post: &str) -> (Job, PathBuf, Ran) {
    let (mut job, dir, ran) = example();
    let m = job.machines[0].name.clone();
    job.spec_mut(&m).unwrap().post = post.into();
    let profile = load_profile(post, None).unwrap();
    job.machines[0].files = if profile.changes_tools_in_program() {
        Files::PerSetup
    } else {
        Files::PerTool
    };
    (job, dir, ran)
}

fn resumed_at(job: &Job, dir: &Path, ran: &Ran, op: usize, at: usize) -> ResumedProgram {
    resume(
        (job, &job.setups[0], ran),
        dir,
        (None, None),
        ResumeAt { op, at },
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

/// The file `resumed` resumes, as the app lists it.
fn full_of(job: &Job, dir: &Path, ran: &Ran, resumed: &ResumedProgram) -> Listed {
    listing(job, &job.setups[0], ran, dir)
        .unwrap()
        .programs
        .into_iter()
        .find(|p| p.file == resumed.of)
        .unwrap()
}

/// A line without its block number.
fn unnumbered(line: &str) -> &str {
    match line.split_once(' ') {
        Some((n, rest)) if n.starts_with('N') && n[1..].bytes().all(|b| b.is_ascii_digit()) => rest,
        _ => line,
    }
}

/// The first of `lines` that does move `at` of operation `op` or one after.
fn first_line_from(lines: &[Option<Source>], op: usize, at: usize) -> usize {
    lines
        .iter()
        .position(|s| s.is_some_and(|s| (s.op as usize, s.last as usize) >= (op, at)))
        .unwrap()
}

/// Whether `full`, a line of the whole program, says what `resumed` says
/// but for words of what is in force that the resumed program says again:
/// a motion, a plane, a feed or the tool's length offset.
fn restates(full: &str, resumed: &str) -> bool {
    let mut said = resumed.split_whitespace();
    let mut again = Vec::new();
    for word in full.split_whitespace() {
        loop {
            match said.next() {
                Some(w) if w == word => break,
                Some(w) => again.push(w),
                None => return false,
            }
        }
    }
    again.extend(said);
    again.iter().all(|w| {
        matches!(
            *w,
            "G0" | "G1" | "G2" | "G3" | "G17" | "G18" | "G19" | "G43"
        ) || w.starts_with('F')
            || w.starts_with('H')
    })
}

/// The resumed program, from its first line of the move after the way down
/// to where it resumes (the move it resumes at, or where that is a rapid,
/// the one after it), is the whole program from its first line of that
/// move, line for line, the block numbers aside, but for at most three
/// lines that say again a motion, a plane, a feed or a length offset the
/// whole program had in force. Before it, only the preamble, the way down
/// and that rapid, which is come down from the clearance height: never
/// across lower. Says how many lines were compared.
fn tail_is_the_full_programs(full: &Listed, resumed: &ResumedProgram, path: &Toolpath) -> usize {
    let (op, at) = (resumed.from.op, resumed.from.at);
    let moves = path.moves();
    let rapid = at > 0 && moves[at].role == MoveRole::Rapid;
    let after = at + usize::from(rapid);
    let f = first_line_from(&full.lines, op, after);
    let r = first_line_from(&resumed.lines, op, after);
    let full_tail: Vec<&str> = full.text.lines().skip(f).map(unnumbered).collect();
    let tail: Vec<&str> = resumed.text.lines().skip(r).map(unnumbered).collect();
    assert_eq!(
        full_tail.len(),
        tail.len(),
        "{}: {:?} / {:?}",
        resumed.file(),
        full.text
            .lines()
            .skip(f.saturating_sub(4))
            .take(8)
            .collect::<Vec<_>>(),
        resumed
            .text
            .lines()
            .skip(r.saturating_sub(4))
            .take(8)
            .collect::<Vec<_>>()
    );
    let mut again = 0;
    for (a, b) in full_tail.iter().zip(&tail) {
        if a != b {
            assert!(restates(a, b), "{}: `{a}` became `{b}`", resumed.file());
            again += 1;
        }
    }
    assert!(again <= 3, "{} lines differ in {}", again, resumed.file());
    // Its sources are the whole program's, line for line.
    assert_eq!(&full.lines[f..], &resumed.lines[r..], "{}", resumed.file());
    // Before it, no line of a move but the rapid it resumes at.
    let first = first_line_from(&resumed.lines, op, at);
    assert!(resumed.lines[..first].iter().all(Option::is_none));
    assert!(
        resumed.lines[first..r]
            .iter()
            .all(|s| s.is_some_and(|s| s.last as usize == at))
    );
    // Nothing goes across below the clearance height before the cut: every
    // move read back before that line that goes across is at or above it.
    let clearance = resumed_clearance(resumed, full);
    for step in readback::read(&resumed.text).unwrap() {
        if step.line > r {
            break;
        }
        if let readback::Action::Move(m) = step.action
            && let ([Some(x0), Some(y0), _], [Some(x1), Some(y1), Some(z)]) = (m.from, m.to)
            && (x1 - x0).hypot(y1 - y0) > 1e-6
        {
            assert!(
                z >= clearance - 1e-6,
                "{}: across at {z}, under {clearance}, on line {}",
                resumed.file(),
                step.line
            );
        }
    }
    tail.len()
}

/// The height, as the program says heights, that the whole program arrives
/// at an operation at: the height of the first line of it that has one.
fn resumed_clearance(resumed: &ResumedProgram, full: &Listed) -> f64 {
    let op = u32::try_from(resumed.from.op).unwrap();
    let line = full
        .lines
        .iter()
        .position(|s| s.is_some_and(|s| s.op == op))
        .unwrap();
    readback::read(&full.text)
        .unwrap()
        .into_iter()
        .filter(|s| s.line > line)
        .find_map(|s| match s.action {
            readback::Action::Move(m) => m.to[2],
            _ => None,
        })
        .unwrap()
}

/// A move inside a helix of the roughing, past its first: the second half
/// turn of an entry.
fn in_a_helix(ran: &Ran) -> usize {
    let moves = ran.result.operations[0].path.moves();
    (1..moves.len())
        .find(|&k| {
            moves[k].role == MoveRole::Ramp
                && moves[k - 1].role == MoveRole::Ramp
                && matches!(
                    moves[k].kind,
                    camcraft_toolpath::path::toolpath::MoveKind::Arc(_)
                )
        })
        .expect("the roughing enters by a helix")
}

/// A cut in the middle of operation `op`'s path, after another cut.
fn mid_cut(ran: &Ran, op: usize) -> usize {
    let moves = ran.result.operations[op].path.moves();
    (moves.len() / 2..moves.len())
        .find(|&k| moves[k].role == MoveRole::Cut && moves[k - 1].role == MoveRole::Cut)
        .unwrap()
}

/// For every post built in, the example job resumed at the start of each
/// operation, inside a helix and in the middle of a cut of each: posted and
/// read back, each line held to its move, as every program is, and from
/// where it resumes, the program it resumes, line for line.
#[test]
fn a_resumed_program_reads_back_and_is_the_rest_of_its_program() {
    for post in builtin_posts() {
        let (job, dir, ran) = posting_with(post);
        let helix = in_a_helix(&ran);
        let asked = [
            (0, 0),
            (0, helix),
            (0, mid_cut(&ran, 0)),
            (1, 0),
            (1, mid_cut(&ran, 1)),
        ];
        let mut compared = 0;
        for (op, at) in asked {
            let r = resumed_at(&job, &dir, &ran, op, at);
            let full = full_of(&job, &dir, &ran, &r);
            compared += tail_is_the_full_programs(&full, &r, &ran.result.operations[op].path);
            assert_eq!(r.lines.len(), r.text.lines().count());
        }
        assert!(compared > 1000, "{post}: {compared}");
    }
}

/// Inside a helix, the program resumes where the helix began, come down to
/// by the rapid that came down to it; in the middle of a cut, at the move
/// asked, come down to by a rapid over it at the clearance height and a
/// feed at the plunge feed, 400 mm/min here, to where the cut is.
#[test]
fn a_resume_inside_a_helix_starts_where_it_began() {
    let (job, dir, ran) = posting_with("masso");
    let moves = ran.result.operations[0].path.moves();
    let helix = in_a_helix(&ran);
    let r = resumed_at(&job, &dir, &ran, 0, helix);
    assert!(r.moved_back());
    let from = r.from.at;
    assert!(from < helix);
    assert_eq!(moves[from].role, MoveRole::Rapid);
    assert!(
        moves[from + 1..=helix]
            .iter()
            .all(|m| m.role == MoveRole::Ramp)
    );
    assert_eq!(r.file(), format!("top-from-01-{from}.nc"));

    let cut = mid_cut(&ran, 0);
    let r = resumed_at(&job, &dir, &ran, 0, cut);
    assert!(!r.moved_back());
    let at = moves[cut - 1].to;
    let text = r
        .text
        .lines()
        .map(unnumbered)
        .collect::<Vec<_>>()
        .join("\n");
    let down = format!(
        "G1 Z{} F400.",
        load_profile("masso", None).unwrap().length(at.z, false)
    );
    assert!(text.contains(&down), "{down} in\n{}", &text[..2000]);
}

/// Resumed at the very start, the program is the whole program: every line
/// the same but the one that names it.
#[test]
fn a_resume_at_the_start_is_the_whole_program() {
    for post in builtin_posts() {
        let (job, dir, ran) = posting_with(post);
        let r = resumed_at(&job, &dir, &ran, 0, 0);
        let full = full_of(&job, &dir, &ran, &r);
        let stem = r.of.trim_end_matches(&format!(".{}", r.profile.extension));
        let named = |l: &str| l.to_lowercase().contains(&stem.to_lowercase());
        let (a, b): (Vec<&str>, Vec<&str>) =
            (full.text.lines().collect(), r.text.lines().collect());
        assert_eq!(a.len(), b.len(), "{post}");
        let differ: Vec<(&str, &str)> = a
            .iter()
            .zip(&b)
            .filter(|(x, y)| x != y)
            .map(|(x, y)| (*x, *y))
            .collect();
        assert!(differ.iter().all(|(x, _)| named(x)), "{post}: {differ:?}");
        assert_eq!(differ.len(), 1, "{post}");
        assert_eq!(full.lines, r.lines, "{post}");
    }
}

/// Where a control takes a file for each tool, the program resumed is the
/// file of the operation's tool from the move asked, and the files after it
/// are named to run after it, as posting writes them.
#[test]
fn a_file_for_each_tool_resumes_in_its_file() {
    let (job, dir, ran) = posting_with("grbl");
    let r = resumed_at(&job, &dir, &ran, 0, mid_cut(&ran, 0));
    assert_eq!(r.of, "top-01-T1.nc");
    assert_eq!(r.then, vec!["top-02-T2.nc".to_string()]);
    assert!(r.file().starts_with("top-01-T1-from-01-"), "{}", r.file());
    let r = resumed_at(&job, &dir, &ran, 1, mid_cut(&ran, 1));
    assert_eq!(r.of, "top-02-T2.nc");
    assert!(r.then.is_empty());
}

/// What `steps` cut into `stock` with `tool`.
fn cut(
    mut stock: Stock,
    steps: &[Step],
    tool: &camcraft_toolpath::cutter::allowance::EffectiveTool,
) -> Stock {
    for run in sim_runs(steps) {
        stock.apply(&run, tool);
    }
    stock
}

/// The stock the whole program leaves is the stock its lines before where
/// the resumed program starts leave, cut by the resumed program: cell for
/// cell, to the simulator's own resolution. In the middle of the finish,
/// the setup's last operation, of its one program; and in the middle of the
/// roughing, of a program of its own.
#[test]
fn the_rest_cuts_what_the_whole_program_cuts() {
    for (files, op) in [(Files::PerSetup, 1), (Files::PerOperation, 0)] {
        let (mut job, dir, ran) = example();
        job.machines[0].files = files;
        let r = resumed_at(&job, &dir, &ran, op, mid_cut(&ran, op));
        let full = full_of(&job, &dir, &ran, &r);
        let tool = cutting_tool(&job, &job.setups[0].operations[op]).unwrap();
        let start = ran.result.keyframes[op].unpack().unwrap();
        // The whole program's lines of the operation, and those before
        // where the resumed one starts, from one.
        let first = 1 + full
            .lines
            .iter()
            .position(|s| s.is_some_and(|s| s.op as usize == op))
            .unwrap();
        let tail = 1 + first_line_from(&full.lines, op, r.from.at);
        let steps = readback::read(&full.text).unwrap();
        let of_op: Vec<Step> = steps.iter().filter(|s| s.line >= first).cloned().collect();
        let before: Vec<Step> = of_op.iter().filter(|s| s.line < tail).cloned().collect();
        let whole = cut(start.clone(), &of_op, &tool);
        let resumed = cut(
            cut(start.clone(), &before, &tool),
            &readback::read(&r.text).unwrap(),
            &tool,
        );
        let (a, b) = (whole.top().data(), resumed.top().data());
        assert_eq!(a.len(), b.len());
        let most = a
            .iter()
            .zip(b)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0f32, f32::max);
        assert!(most <= 1.0e-4, "{files:?}: cells differ by up to {most} mm");
        assert!((whole.volume() - resumed.volume()).abs() < 1.0e-3);
        // And the run cut something there, so this compared a cut.
        assert!(start.volume() - whole.volume() > 100.0);
    }
}

/// A drilling posted as canned cycles, resumed in its second hole: one
/// cycle, the second hole's, from over it at the clearance height, and from
/// there the whole program's cycle and what follows it.
#[test]
fn a_drilling_resumes_at_its_hole_as_a_cycle() {
    let ran = drilled_holes("", "peck = 4.0", "");
    let op = &ran.result.operations[0];
    let mut profile = load_profile("masso", None).unwrap();
    profile.drill_cycles = true;
    let spec = program_spec(
        &crate::posting::post::tests::alone(op),
        54,
        &WorkZero::default(),
        &profile,
    );
    let second = op.path.spans()[1].clone();
    let asked = second.body.start + 1;
    let s = resume::start(&op.path, asked);
    let moves = op.path.moves();
    assert!(second.join.start <= s && s < second.body.start, "{s}");
    assert_eq!(moves[s].role, MoveRole::Rapid);
    assert!(
        moves[s]
            .to
            .truncate()
            .distance(moves[second.body.start].to.truncate())
            < 1e-9
    );
    let r = resume::resumed(&op.path, s, op.clearance_z, 300.0).unwrap();
    assert!(r.approach <= 1, "a hole is come to from above it");
    let (text, _, _) = posted(&[(&r.path, &spec)], &profile, "holes-from-01").unwrap();
    let full = posted(&[(&*op.path, &spec)], &profile, "holes").unwrap().0;
    assert_eq!(text.matches("G83").count(), 1, "{text}");
    assert!(text.contains("G83 X-30. Y35."), "{text}");
    let from_cycle = |t: &str| -> Vec<String> {
        t.lines()
            .map(|l| unnumbered(l).to_string())
            .skip_while(|l| !l.starts_with("G83 X-30."))
            .collect()
    };
    assert_eq!(from_cycle(&text), from_cycle(&full));
    // Lowered and rendered as any program: its sources are its moves.
    let (ops, from) = lower_traced(&[(&r.path, &spec)]).unwrap();
    let (_, _, lines) = render_traced(&ops, &from, &profile, "x", "y").unwrap();
    assert!(lines.iter().flatten().all(|l| l.op == 0));
}

/// Written beside its place and moved into it, over a program camcraft
/// wrote under that name, never over another file without being told.
#[test]
fn a_resumed_program_is_written_over_only_its_own() {
    let dir = scratch("resume-write");
    let (job, job_dir, ran) = posting_with("masso");
    let mut job = job;
    job.machines[0].programs[0].folder = Some(dir.display().to_string());
    let r = resumed_at(&job, &job_dir, &ran, 1, 3);
    assert_eq!(r.path.parent(), Some(dir.as_path()));
    write_resumed(&r, false).unwrap();
    assert_eq!(std::fs::read_to_string(&r.path).unwrap(), r.text);
    write_resumed(&r, false).unwrap();
    std::fs::write(&r.path, "G0 X0\n").unwrap();
    let e = write_resumed(&r, false).unwrap_err().to_string();
    assert!(e.contains("camcraft did not write it"), "{e}");
    write_resumed(&r, true).unwrap();
    assert_eq!(std::fs::read_to_string(&r.path).unwrap(), r.text);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `ran` with one more fixture, `name`, a box from `lo` to `hi` standing
/// clear of the table, its clearance 1 mm: as an arm of a clamp over the
/// stock would.
fn with_fixture(ran: &Ran, name: &str, (lo, hi): (DVec3, DVec3)) -> Ran {
    let mut ran = ran.clone();
    let mut prepared = (*ran.prepared).clone();
    prepared.fixtures.push(PlacedFixture {
        name: name.into(),
        clearance: 1.0,
        mesh: cuboid(lo, hi),
    });
    ran.prepared = std::sync::Arc::new(prepared);
    ran
}

/// A fixture over the column the way down comes down, between the
/// clearance height and where the cut resumes, refuses the resume, naming
/// it; the same fixture beside the column, well clear of the tool and its
/// holder, lets it be.
#[test]
fn a_fixture_over_the_way_down_refuses_it() {
    let (job, dir, ran) = posting_with("masso");
    let op = &ran.result.operations[0];
    let cut = mid_cut(&ran, 0);
    let p = op.path.moves()[cut - 1].to;
    let clearance = op.clearance_z;
    let (lo, hi) = (p.z + 2.0, clearance - 3.0);
    assert!(hi > lo + 1.0, "room over the cut: {lo} to {hi}");
    let over = with_fixture(
        &ran,
        "arm",
        (
            dvec3(p.x - 3.0, p.y - 3.0, lo),
            dvec3(p.x + 3.0, p.y + 3.0, hi),
        ),
    );
    let e = resume(
        (&job, &job.setups[0], &over),
        &dir,
        (None, None),
        ResumeAt { op: 0, at: cut },
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("fixture 'arm'"), "{e}");
    assert!(e.contains("way down"), "{e}");

    let beside = with_fixture(
        &ran,
        "arm",
        (
            dvec3(p.x + 97.0, p.y - 3.0, lo),
            dvec3(p.x + 103.0, p.y + 3.0, hi),
        ),
    );
    let r = resume(
        (&job, &job.setups[0], &beside),
        &dir,
        (None, None),
        ResumeAt { op: 0, at: cut },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(r.from.at, cut);

    // One taller than the clearance height: the program would come across
    // to where it resumes under it.
    let tall = with_fixture(
        &ran,
        "post",
        (
            dvec3(p.x + 97.0, p.y - 3.0, lo),
            dvec3(p.x + 103.0, p.y + 3.0, clearance + 5.0),
        ),
    );
    let e = resume(
        (&job, &job.setups[0], &tall),
        &dir,
        (None, None),
        ResumeAt { op: 0, at: cut },
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("fixture 'post'") && e.contains("across"), "{e}");
}

/// A move past the path's end, or an operation in no program, is refused,
/// saying why.
#[test]
fn a_resume_past_the_end_is_refused() {
    let (job, dir, ran) = posting_with("masso");
    let len = ran.result.operations[1].path.len();
    let e = resume(
        (&job, &job.setups[0], &ran),
        &dir,
        (None, None),
        ResumeAt { op: 1, at: len },
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains(&format!("0 to {}", len - 1)), "{e}");
    let e = resume(
        (&job, &job.setups[0], &ran),
        &dir,
        (None, None),
        ResumeAt { op: 7, at: 0 },
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("in no program"), "{e}");
}
