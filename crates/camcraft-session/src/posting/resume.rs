//! Resuming a program partway ([decision 0124]): after a tool broke, the
//! power went or the job was stopped, a program of the setup that starts at
//! an operation, or at a move of it, and does the rest.
//!
//! It is the program the app's *Program* tab shows, as the program
//! posts it for the machine the setup was generated for ([`crate::listing`]):
//! of the files that program writes of the setup, the one that holds the
//! operation, from the move asked, and the files after it, which posting
//! writes unchanged, to run after it. The move it starts at is moved back
//! where starting there would not be safe ([`camcraft_post::resume::start`]):
//! to the start of a hole, or of the plunge, ramp or helix the move is in.
//!
//! It is posted as every program is, the way down to where it starts and
//! the rest of the operations ([`camcraft_post::resume::resumed`]), and read
//! back as every program is, each line held to its move. And it is checked
//! against the stock as the setup leaves it at that point: the material
//! before the operation ([`SetupResult::keyframes`]), cut by the
//! operation's moves before where it starts, which the way down must not
//! cut at all.
//!
//! [decision 0124]: ../../../../docs/decisions/0124-resuming-a-program.md
//! [`SetupResult::keyframes`]: camcraft_engine::run::SetupResult::keyframes

use std::path::{Path, PathBuf};

use camcraft_engine::run::{OperationResult, cutting_tool};
use camcraft_job::{Files, Job, Operation, Setup};
use camcraft_post::op::{ProgramSpec, Source};
use camcraft_post::profile::Profile;
use camcraft_post::render::{RenderReport, written_by_camcraft};
use camcraft_post::resume::{self, Resumed};
use camcraft_sim::stock::{MoveClass, SimMove};
use camcraft_toolpath::fixtures::{Fixtures, Inside};
use camcraft_toolpath::path::simadapt::sim_moves_of;
use glam::dvec3;

use crate::files::fs;
use crate::posting::post::{
    one_program_of, posted, program_folder, program_spec, setup_programs, shown, work_zero_at,
};
use crate::{Ran, SessionError};

/// Where a program is asked to resume, or does: an operation, by its place
/// in the order its setup's operations are cut from 0, and a move of its
/// path, from 0, the move that brings the tool to the operation's start
/// being 0. The order cut is the order listed but where the setup groups
/// them by tool ([`SetupResult::place_of`](camcraft_engine::run::SetupResult::place_of),
/// decision 0122): as the run's operations, its programs and their lines
/// number them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResumeAt {
    /// The operation, by its place in the order cut, from 0.
    pub op: usize,
    /// The move of its path, from 0.
    pub at: usize,
}

/// A program resumed partway, posted and checked, not yet written
/// ([`resume`], [`write_resumed`]).
#[derive(Debug, Clone)]
pub struct ResumedProgram {
    /// The setup.
    pub setup: String,
    /// The operation it resumes, by name.
    pub op_name: String,
    /// Where it was asked to resume.
    pub asked: ResumeAt,
    /// Where it resumes: where it was asked, or moved back to where a hole,
    /// or a plunge, ramp or helix, began.
    pub from: ResumeAt,
    /// The program it is of: none where none writes the setup on the
    /// machine, and it is of the one program the default post writes.
    pub machine: Option<String>,
    /// The machine profile it is rendered for.
    pub profile: Profile,
    /// The file it resumes, as posting names it.
    pub of: String,
    /// The files to run after it, as posting names and writes them: the
    /// files of the setup after the one it resumes, where there is more than
    /// one, as for a control that takes a file for each tool.
    pub then: Vec<String>,
    /// Where it is written: in the program's folder, or the job's where
    /// no machine cuts the setup, named for where it resumes
    /// ([`resumed_name`]).
    pub path: PathBuf,
    /// What it says.
    pub text: String,
    /// What rendering it wrote.
    pub report: RenderReport,
    /// Which moves each of its lines does, as [`crate::Listed::lines`]: the
    /// lines of the way down to where it resumes, none.
    pub lines: Vec<Option<Source>>,
}

impl ResumedProgram {
    /// Its file's name.
    pub fn file(&self) -> String {
        self.path
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Whether it starts elsewhere than it was asked to.
    pub fn moved_back(&self) -> bool {
        self.from != self.asked
    }
}

/// The name of the program that resumes program `program` at move `at` of
/// the operation at place `op` of its setup, from 0: `top-from-03-1520`,
/// the operation numbered from 1, as posting numbers a program for each
/// operation, and the move as camcraft counts them.
pub fn resumed_name(program: &str, op: usize, at: usize) -> String {
    format!("{program}-from-{:02}-{at}", op + 1)
}

/// How much the way down to where a program resumes may cut, in cubic
/// millimetres for each square millimetre of a cell of the stock: a
/// thousandth of a millimetre over one cell, rounding and nothing more.
const CUTS_NOTHING: f64 = 1.0e-3;

/// The program that resumes `ran`, a run of `setup` of `job`, at `asked`:
/// posted for the machine the run is for, as program `output` posts it
/// when named, which must write the setup there, else as the first that
/// does, or the default post where none does ([`crate::listing`]); and
/// checked. Nothing is written ([`write_resumed`]). `into`, when given, is
/// the folder it goes in instead of the program's own. A profile that is
/// a file is found from `job_dir`.
///
/// Refused where the operation is in no program of the setup, the move is
/// past its path's end, the program does not read back to its path, or the
/// way down to where it starts would cut the stock as the setup leaves it
/// there.
pub fn resume(
    (job, setup, ran): (&Job, &Setup, &Ran),
    job_dir: &Path,
    (machine, into): (Option<&str>, Option<&Path>),
    asked: ResumeAt,
) -> Result<ResumedProgram, SessionError> {
    // Its operations in the order cut, as `asked` counts them (decision
    // 0122).
    let cut = ran.result.cut_setup(setup);
    let setup: &Setup = &cut;
    let op_name = setup
        .operations
        .get(asked.op)
        .map_or_else(|| format!("{}", asked.op + 1), |o| o.name.clone());
    let refuse = |why: String| SessionError::CannotResume {
        what: format!(
            "operation '{op_name}' of setup '{}' at move {}",
            setup.name, asked.at
        ),
        why,
    };
    let shown = shown(job, setup, ran, job_dir, machine)?;
    let programs = setup_programs(shown.files, setup, &shown.entry, &shown.made);
    let Some((n, (name, _, ops, places))) = programs
        .iter()
        .enumerate()
        .find(|(_, (_, _, _, places))| places.contains(&asked.op))
    else {
        return Err(refuse(
            "it is in no program of the setup: it is turned off, left out of the program, or \
             makes no path"
                .into(),
        ));
    };
    let i = places.iter().position(|&p| p == asked.op).unwrap_or(0);
    let (Some(op), Some(spec_op)) = (ops.get(i), setup.operations.get(asked.op)) else {
        return Err(refuse("the run does not hold it".into()));
    };
    let len = op.path.len();
    if asked.at >= len {
        return Err(refuse(format!(
            "its path has {len} moves, 0 to {}",
            len.saturating_sub(1)
        )));
    }
    let s = resume::start(&op.path, asked.at);
    let tool = job
        .tool_for(spec_op)
        .ok_or_else(|| refuse("it names no tool the job has".into()))?;
    let plunge = spec_op
        .resolve(tool, job, ran.machine.as_deref().and_then(|m| job.spec(m)))
        .feeds
        .plunge;
    let r =
        resume::resumed(&op.path, s, op.clearance_z, plunge).map_err(|e| refuse(e.to_string()))?;
    way_down_cuts_nothing((job, ran), (asked.op, spec_op), (op, &r), &refuse)?;
    way_down_keeps_clear((job, ran), spec_op, (op, &r), &refuse)?;

    // Posted as the program it resumes is: the same work zero, work offset
    // and profile, held to what a program of several is held to where that
    // one is.
    let profile = shown.profile.clone();
    let rest = ops.get(i..).unwrap_or_default();
    if ops.len() > 1 || shown.files == Files::PerSetup {
        one_program_of(rest, &profile, name)?;
    }
    let zero = work_zero_at(job, setup, ran, places.first().copied().unwrap_or(0));
    let specs: Vec<ProgramSpec> = rest
        .iter()
        .map(|o| program_spec(o, shown.entry.wcs, &zero, &profile))
        .collect();
    let mut parts = vec![(
        &r.path,
        specs.first().ok_or_else(|| refuse("nothing".into()))?,
    )];
    parts.extend(
        rest.iter()
            .skip(1)
            .map(|o| &*o.path)
            .zip(specs.iter().skip(1)),
    );
    let program = resumed_name(name, asked.op, s);
    let (text, report, mut lines) = posted(&parts, &profile, &program)?;
    for line in &mut lines {
        *line = line.and_then(|source| {
            let k = source.op as usize;
            if k == 0 {
                let first = r.original((source.first as usize).max(r.approach))?;
                let last = r.original(source.last as usize)?;
                Some(Source::span(asked.op, first, last))
            } else {
                let place = places.get(i + k).copied().unwrap_or(usize::MAX);
                Some(Source {
                    op: u32::try_from(place).unwrap_or(u32::MAX),
                    ..source
                })
            }
        });
    }
    let dir = match shown.of {
        Some(of) => program_folder(of.program, job_dir, into),
        None => into.map_or_else(|| job_dir.to_path_buf(), Path::to_path_buf),
    };
    let file = |name: &str| format!("{name}.{}", profile.extension);
    Ok(ResumedProgram {
        setup: setup.name.clone(),
        op_name: op.name.clone(),
        asked,
        from: ResumeAt {
            op: asked.op,
            at: s,
        },
        machine: shown.of.map(|of| of.machine.name.clone()),
        of: file(name),
        then: programs
            .iter()
            .skip(n + 1)
            .map(|(name, ..)| file(name))
            .collect(),
        path: dir.join(file(&program)),
        profile,
        text,
        report,
        lines,
    })
}

/// Whether the way down to where `r` resumes operation `op` cuts nothing of
/// the stock as the setup leaves it there: the stock before the operation,
/// `spec_op` at place `place` of its setup, cut by its moves before where it
/// resumes, as the run cut them. From over its first move at the
/// operation's clearance height, which that stock stands below, down to
/// where the operation's own moves take over.
fn way_down_cuts_nothing(
    (job, ran): (&Job, &Ran),
    (place, spec_op): (usize, &Operation),
    (op, r): (&OperationResult, &Resumed),
    refuse: &dyn Fn(String) -> SessionError,
) -> Result<(), SessionError> {
    let packed = ran
        .result
        .keyframes
        .get(place)
        .ok_or_else(|| refuse("the run kept no stock from before it".into()))?;
    let mut stock = packed
        .unpack()
        .map_err(|e| refuse(format!("the stock before it cannot be read: {e}")))?;
    let tool = cutting_tool(job, spec_op)?;
    if let Some(before) = op.path.moves().get(..r.from).filter(|m| !m.is_empty()) {
        stock.sweep(&sim_moves_of(before), &tool);
    }
    let moves = r.path.moves();
    let Some(first) = moves.first() else {
        return Ok(());
    };
    let mut down = vec![SimMove {
        to: dvec3(first.to.x, first.to.y, op.clearance_z.max(first.to.z)),
        class: MoveClass::Rapid,
        arc: None,
    }];
    down.extend(sim_moves_of(moves.get(..r.down.max(1)).unwrap_or_default()));
    let cut = stock.apply(&down, &tool);
    let pitch = packed.pitch();
    if cut.rapid_contacts > 0 || cut.removed_mm3 > CUTS_NOTHING * pitch * pitch {
        return Err(refuse(format!(
            "the way down to where it would start cuts {:.3} mm³ of the stock as the setup \
             leaves it there{}: start it at another move",
            cut.removed_mm3,
            if cut.rapid_contacts > 0 {
                ", at rapid"
            } else {
                ""
            }
        )));
    }
    Ok(())
}

/// Whether the way down to where `r` resumes operation `op`, made of
/// `spec_op`, keeps clear of the setup's fixtures as CC117 holds every move
/// of a program ([`crate::checks::fixtures::kept`]): the tool and the rest of it,
/// its shank and holder, kept each fixture's clearance less the operation's
/// tolerance. Its first move, which the machine comes to across from
/// anywhere at its height, no lower than every fixture's top and clearance
/// above it; and each move of the way down from the one before, down the
/// column to where the cut resumes. Refused, naming the fixture, where one
/// is in the way.
fn way_down_keeps_clear(
    (job, ran): (&Job, &Ran),
    spec_op: &Operation,
    (op, r): (&OperationResult, &Resumed),
    refuse: &dyn Fn(String) -> SessionError,
) -> Result<(), SessionError> {
    let fixtures = Fixtures::of(&ran.prepared.fixtures);
    if fixtures.is_empty() {
        return Ok(());
    }
    let moves = r.path.moves();
    let Some(first) = moves.first() else {
        return Ok(());
    };
    let (cutter, assembly) = crate::checks::fixtures::tool(job, spec_op, op).map_err(refuse)?;
    let slack = op
        .resolved
        .as_ref()
        .map_or(job.tolerance, |r| r.total_tolerance(job.tolerance));
    let held = fixtures
        .held(&cutter, &assembly.body(0.0, 0.0), slack, slack)
        .map_err(|e| refuse(e.to_string()))?;
    let name = |k: usize| fixtures.get(k).map_or("", |f| f.name()).to_string();
    let tallest = fixtures
        .iter()
        .enumerate()
        .map(|(k, f)| (k, f.top() + f.clearance()))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((k, above)) = tallest
        && first.to.z < above - slack
    {
        return Err(refuse(format!(
            "it would come across to where it resumes at Z{:.3}, below Z{above:.3}, the top of \
             fixture '{}' and its clearance",
            first.to.z,
            name(k)
        )));
    }
    let in_the_way = |i: Inside| {
        refuse(format!(
            "the way down to where it would start comes {:.3} mm inside the {:.3} mm clearance \
             of fixture '{}', at X{:.3} Y{:.3} Z{:.3}: start it at another move",
            i.depth,
            fixtures.get(i.fixture).map_or(0.0, |f| f.clearance()),
            name(i.fixture),
            i.at.x,
            i.at.y,
            i.at.z
        ))
    };
    if let Some(i) = held.inside_at(first.to) {
        return Err(in_the_way(i));
    }
    let mut at = first.to;
    for m in moves.iter().take(r.down.max(1)).skip(1) {
        if let Some(i) = held.along(at, m) {
            return Err(in_the_way(i));
        }
        at = m.to;
    }
    Ok(())
}

/// Write `resumed` where it says, beside its place first and then moved
/// into it, as posting writes a program. A file there already is written
/// over only where it begins as the program camcraft writes under that
/// name, or `replace` says to: another file of that name is in the way.
pub fn write_resumed(resumed: &ResumedProgram, replace: bool) -> Result<(), SessionError> {
    let path = &resumed.path;
    let failed = |source| SessionError::ProgramWrite {
        path: path.display().to_string(),
        source,
    };
    if !replace && path.exists() {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let head = std::fs::read(path).map_err(failed)?;
        let head = String::from_utf8_lossy(head.get(..4096).unwrap_or(&head));
        if !written_by_camcraft(&resumed.profile, stem, &head) {
            return Err(SessionError::CannotResume {
                what: format!("into {}", path.display()),
                why: "a file of that name is there, and camcraft did not write it: move it, or \
                      write over it (--replace on the command line)"
                    .into(),
            });
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(failed)?;
    }
    let temp = fs::beside(path, "posting");
    if let Err(e) = fs::write_synced(&temp, resumed.text.as_bytes()) {
        let _ = std::fs::remove_file(&temp);
        return Err(failed(e));
    }
    if let Err(e) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(failed(e));
    }
    fs::sync_folder(path);
    Ok(())
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests;
