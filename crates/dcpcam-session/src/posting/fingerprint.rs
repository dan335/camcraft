//! Has a program been posted, and is it still what the job
//! makes?
//!
//! A setup's fingerprint in a program is a SHA-256 over everything that
//! decides the files the program writes of it, written out canonically:
//!
//! - of the program: its machine's post (a built-in by name and by its
//!   revision where that is above 1, a profile file by its content, not its
//!   path), its machine (but for its
//!   name, which decides nothing written, and its post, which is taken as the post; a machine
//!   that says nothing but its post as no machine, as a program that
//!   named none was before every program named one, decision 0081), and
//!   whether it writes a file for each setup, for each operation or for each
//!   tool's run of operations;
//! - of its entry for the setup: the work offset, the name its files are
//!   named after, and the operations it takes;
//! - of the job: the tolerance; the setup itself, its fixtures among it
//!   (written only where it has some, so a setup without is fingerprinted as
//!   before fixtures, decision 0080), but for whether it is held down from
//!   below, which only the checks read, and its operations up to the last one
//!   written, since each cuts the material the next one cuts and none after
//!   it changes it; the tools those operations name, and the number each one
//!   its programs write has on its machine
//!   ([`Job::tool_number_on`]): that number alone, so nothing else in the
//!   machine's tool table puts a program out of date (decision 0132); the
//!   layouts the setup holds, whole, their parts where they stand and their
//!   stocks; and each model it is made from or a fixture of it is
//!   ([`Job::models_for`]), by its file's content, not its path or the file's
//!   date, a box by its size. Which
//!   library tool or machine each is (its `id`) decides nothing written and
//!   is left out, so a job merely linked to its libraries is as it was
//!   posted; so are a tool's coating and what each of its presets is for
//!   ([`ToolSpec::as_cut`]), so a library that comes to say them puts no
//!   program out of date. A file's
//!   content is the SHA-256 of its bytes ([`content_of`]); a model's is taken
//!   from the bytes read when it was loaded ([`crate::Model::content`]), so
//!   what is recorded is of what the programs were made from, and a front end
//!   that has loaded the job need read nothing to say where it stands;
//! - of each setup it starts from ([`Job::starts`], decision 0079), which
//!   made the material it is planned against: the setup whole, every
//!   operation of it cutting what is carried, the tools they name, its layouts
//!   and models as the setup's own are, and the machine its run is for. A
//!   setup that starts from fresh blocks has none, and its fingerprint is
//!   what it was before setups could start from others.
//!
//! Not the dcpcam that wrote it: a program posted again by another build
//! is the same program but for the line naming the build, where that
//! build's built-in post writes as the last one did. Where it does not, the
//! post's revision was raised ([`Profile::revision`]; a test of the post
//! crate holds each to its held program), and the fingerprint changes with
//! it. A revision of 1 is left out, so a setup posted before posts had
//! revisions, by a post still at 1, reads as it did; the inch profiles were
//! raised to 2 by 0.19.1's feed words, and every built-in profile once more
//! by the lines saying where the work zero is (decision 0101) and by the list
//! of tools, and the inch ones again by the centres of arcs, so a setup posted
//! by a build before those reads as out of date. 0.19.0's drilling
//! dwell came before revisions, and is not told. When a setup's files
//! are written, its fingerprint is recorded in the program's entry for it
//! (`posted`); the program is current when every setup it writes has the
//! fingerprint recorded, out of date when any has another, and not posted when
//! none is recorded; where a fingerprint cannot be worked out, a model not
//! loaded, it is not known. It needs no run: it is known as soon as the job
//! is read and its models loaded.
//! It is the same on every system, and from one session to the next, for the
//! same job and files.
//!
//! With a setup's fingerprint, each operation it writes is fingerprinted by
//! itself when it is posted ([`operation_fingerprints`]): the operation and
//! the tool it names, as [`ToolSpec::as_cut`] reads it, recorded by name in
//! the entry's `posted_operation`. Where the setup's fingerprint differs
//! later, after the job is opened again too, these say which operations
//! changed, were added, taken out or put in another order, or that none of
//! them did and something else changed ([`operations_changed`]).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use dcpcam_engine::run::narrowest_tool;
use dcpcam_job::{
    Files, Job, Layout, Machine, ModelDef, Operation, PostedOperation, Program, ProgramOf, Setup,
    ToolSpec,
};
use dcpcam_post::profile::Profile;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::SessionError;
use crate::files::fs;

/// What the fingerprint is taken over, in the order it is written.
#[derive(Serialize)]
struct Decides<'a> {
    /// What kind of fingerprint this is, so none other is ever taken for one.
    what: &'static str,
    post: Post<'a>,
    machine: Option<Machine>,
    files: Files,
    wcs: u8,
    file: &'a str,
    operations: Option<&'a [String]>,
    tolerance: f64,
    /// How wide the narrowest tool the whole setup names is, where that is
    /// one of an operation after the last written alone: how finely the stock
    /// is simulated goes by it ([`narrowest_tool`]), and what reads the stock
    /// is laid by that.
    #[serde(skip_serializing_if = "Option::is_none")]
    narrowest: Option<f64>,
    /// The setup whole, but for its operations after the last written, which
    /// it has too where they are cut tool by tool: its fixtures with it, which
    /// it writes only where it has some.
    setup: Setup,
    tools: BTreeMap<&'a str, Tool>,
    /// The layouts it holds, whole.
    layouts: Vec<&'a Layout>,
    models: Vec<ModelContent>,
    /// The setups it starts from ([`Job::starts`]), in the order they run:
    /// none for one that starts from fresh blocks, which leaves every
    /// fingerprint taken before setups could start from others as it was.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    starts_from: Vec<Earlier<'a>>,
    /// The setup turned over onto dowel pins whose holes this setup bores
    /// (decision 0125), as it decides where they go and how far they keep
    /// from the models: whole, with the tools it names. None for a setup
    /// that bores none, which leaves every fingerprint taken before pins as
    /// it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    located: Option<Earlier<'a>>,
}

/// A setup the setup starts from, as it decides the material the setup
/// starts from: whole, every operation of it cutting what is carried; the
/// tools they name, its layouts and its models, as the setup's own are; and
/// the machine its run is for ([`crate::start_machine`]).
#[derive(Serialize)]
struct Earlier<'a> {
    machine: Option<Machine>,
    setup: Setup,
    tools: BTreeMap<&'a str, Tool>,
    layouts: Vec<&'a Layout>,
    models: Vec<ModelContent>,
}

/// A tool as it decides a program: the cutter, and its number on the
/// program's machine where the setup's programs write it. None for a tool of
/// an earlier setup, or of an operation the program does not write: what
/// it cut is the same under any number.
#[derive(Serialize)]
struct Tool {
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<u32>,
    tool: ToolSpec,
}

/// A post processor: built in, by name, and by its revision where that is
/// above 1, or a file of the job's own, by what it says.
#[derive(Serialize)]
enum Post<'a> {
    /// A built-in post at revision 1, by name alone: as every built-in post
    /// was before posts had revisions, so a setup posted then by a post
    /// still at 1 reads as it did.
    Builtin(&'a str),
    /// A built-in post at a revision above 1.
    Revised {
        name: &'a str,
        revision: u32,
    },
    File(String),
}

/// Something of the job's, with its name.
#[derive(Serialize)]
struct Named<'a, T> {
    name: &'a str,
    it: T,
}

/// A model as it decides a program: as the job defines it, but for where
/// its file is, and its file's content.
#[derive(Serialize)]
struct ModelContent {
    model: ModelDef,
    content: Option<String>,
}

/// Version of [`Decides`]: changed whenever what goes into a fingerprint
/// does, so no fingerprint recorded before reads as current after.
/// At 2 from layouts (decision 0091): a setup holds layouts, and a model is
/// a shape alone. At 3 from tool tables (decision 0132): a tool has no number
/// of its own, and one is written only for a tool the programs write. At 4
/// from machines that hold their programs (decision 0136): a machine's name
/// decides nothing written, so one renamed in the library puts no program out
/// of date.
/// It says camcraft, the name when it was settled, so that a program posted
/// under that name still reads as current.
const WHAT: &str = "camcraft program, 4";

/// The fingerprint of program `of` of `job`: the SHA-256, in hex, of everything that decides its files (see the
/// module). Files are found from `job_dir`. An error where a model file or
/// profile file cannot be read: what it says cannot be known.
pub fn fingerprint(job: &Job, of: ProgramOf<'_>, job_dir: &Path) -> Result<String, SessionError> {
    fingerprint_with(job, of, job_dir, &mut file_content)
}

/// A file's content, as the fingerprint takes it: its SHA-256, in hex, or why
/// it is not known.
pub type Contents<'a> = dyn FnMut(&Path) -> Result<String, SessionError> + 'a;

/// [`fingerprint`], each file's content taken from `contents`, as
/// [`file_content`] gives it: a front end gives what it loaded, each model's
/// content as its file was read when it was loaded ([`crate::Model::content`]),
/// and reads nothing to answer.
pub fn fingerprint_with(
    job: &Job,
    of: ProgramOf<'_>,
    job_dir: &Path,
    contents: &mut Contents<'_>,
) -> Result<String, SessionError> {
    let ProgramOf {
        machine: on,
        program: entry,
    } = of;
    let Some((index, setup)) = job
        .setups
        .iter()
        .enumerate()
        .find(|(_, s)| s.name == entry.setup)
    else {
        return Err(dcpcam_job::JobError::UnknownProgramSetup {
            machine: on.name.clone(),
            setup: entry.setup.clone(),
        }
        .into());
    };
    let mut setup = setup.clone();
    // Its operations up to the last one written: each one before it cuts the
    // material it cuts. One after it changes what is written in two ways:
    // cut tool by tool, the order is chosen over all of them (decision 0122);
    // and its tool may be the narrowest.
    let mut narrowest = None;
    if !setup.group_by_tool {
        let whole = narrowest_tool(job, &setup);
        let last = entry.taken(&setup).last().map_or(0, |&i| i + 1);
        setup.operations.truncate(last);
        if narrowest_tool(job, &setup) != whole {
            narrowest = whole;
        }
    }
    let read = setup.operations.len();
    // Whether it is held down from below is read only by the checks
    // (CC121): it decides nothing written.
    setup.held_from_below = false;
    let (tools, layouts, models) = what_it_uses(
        job,
        (index, &setup),
        Some((&on.name, entry)),
        job_dir,
        contents,
    )?;
    let starts_from = job
        .starts(index)?
        .into_iter()
        .filter_map(|e| Some((e, job.setups.get(e)?)))
        .map(|(e, earlier)| {
            let (tools, layouts, models) =
                what_it_uses(job, (e, earlier), None, job_dir, contents)?;
            let machine = crate::start_machine(job, e, Some(&on.name));
            Ok(Earlier {
                machine: cut_machine(job, machine),
                setup: Setup {
                    held_from_below: false,
                    ..earlier.clone()
                },
                tools,
                layouts,
                models,
            })
        })
        .collect::<Result<_, SessionError>>()?;
    let located = match job.pin_holes_of(index) {
        Some((op, l)) if op < read => match job.setups.get(l) {
            Some(later) => {
                let (tools, layouts, models) =
                    what_it_uses(job, (l, later), None, job_dir, contents)?;
                Some(Earlier {
                    machine: None,
                    setup: Setup {
                        held_from_below: false,
                        ..later.clone()
                    },
                    tools,
                    layouts,
                    models,
                })
            }
            None => None,
        },
        _ => None,
    };
    let post = on.spec.post.as_str();
    let post = match Profile::builtin(post) {
        Some(p) => match p.map_or(1, |p| p.revision) {
            1 => Post::Builtin(post),
            revision => Post::Revised {
                name: post,
                revision,
            },
        },
        None => Post::File(contents(&fs::resolve(job_dir, post))?),
    };
    let machine = cut_machine(job, Some(&on.name));
    let file = entry.file_name();
    let decides = Decides {
        what: WHAT,
        post,
        machine,
        files: on.files,
        wcs: entry.wcs,
        file: &file,
        operations: entry.operations.as_deref(),
        tolerance: job.tolerance,
        narrowest,
        setup,
        tools,
        layouts,
        models,
        starts_from,
        located,
    };
    let text = toml::to_string(&decides)?;
    Ok(hex(&Sha256::digest(text.as_bytes())))
}

/// What an operation's own fingerprint is taken over: the operation as the
/// job has it and the tool it names, but for which library tool it is
/// ([`ToolSpec::as_cut`]).
#[derive(Serialize)]
struct OperationDecides<'a> {
    /// What kind of fingerprint this is, so none other is ever taken for one.
    what: &'static str,
    operation: &'a Operation,
    tool: Option<Named<'a, ToolSpec>>,
}

/// Version of [`OperationDecides`], as [`WHAT`] is of a setup's. At 2 from
/// tools without numbers (decision 0132).
/// Under the name it was settled under, as [`WHAT`] is.
const OPERATION_WHAT: &str = "camcraft NC program operation, 2";

/// The fingerprint of each operation program entry `entry` writes of
/// `job`'s setup, by name, in the setup's order: of the operation alone and
/// the tool it names, as [`ToolSpec::as_cut`] reads it, the SHA-256, in hex,
/// of both written out canonically. Recorded with the setup's own when it is
/// posted, so that where the setup's differs later, which operation changed
/// can be told ([`operations_changed`]). Empty where the job has no such
/// setup; an error where one cannot be written out.
pub fn operation_fingerprints(
    job: &Job,
    entry: &Program,
) -> Result<Vec<PostedOperation>, SessionError> {
    let Some(setup) = job.setups.iter().find(|s| s.name == entry.setup) else {
        return Ok(Vec::new());
    };
    entry
        .taken(setup)
        .into_iter()
        .filter_map(|i| setup.operations.get(i))
        .map(|op| -> Result<PostedOperation, SessionError> {
            let tool = op
                .tool
                .as_deref()
                .and_then(|t| job.tools.get_key_value(t))
                .map(|(name, spec)| Named {
                    name: name.as_str(),
                    it: spec.as_cut(),
                });
            let decides = OperationDecides {
                what: OPERATION_WHAT,
                operation: op,
                tool,
            };
            let text = toml::to_string(&decides)?;
            Ok(PostedOperation {
                name: op.name.clone(),
                fingerprint: hex(&Sha256::digest(text.as_bytes())),
            })
        })
        .collect()
}

/// What changed of a setup a program wrote, since it was posted, as its
/// operations' own fingerprints tell it ([`operations_changed`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    /// Its operations, by name: those whose own fingerprint differs, those
    /// written now that were not then, those written then that are not now,
    /// and those written both times in another order, each in the setup's
    /// order (`removed` in the order they were written).
    Operations {
        /// Changed, in themselves or in the tool they name.
        changed: Vec<String>,
        /// Written now, not then.
        added: Vec<String>,
        /// Written then, not now.
        removed: Vec<String>,
        /// Written both times, in another order.
        moved: Vec<String>,
    },
    /// None of the operations it writes: something else, as the stock, a
    /// model, the machine, a tool's number, the program's settings, the tolerance or
    /// another operation of the setup that it does not write.
    SomethingElse,
    /// Not known: no operation's fingerprint was recorded when it was
    /// posted, as by a build before they were.
    NotRecorded,
}

impl Changed {
    /// Why program's setup `setup` is out of date, in words, as
    /// "operation 'finish' of 'top' has changed since it was posted".
    pub fn said(&self, setup: &str) -> String {
        let named = |names: &[String]| {
            names
                .iter()
                .map(|n| format!("'{n}'"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let some = |names: &[String], one: &str, more: &str| match names.len() {
            0 => None,
            1 => Some(format!("operation {} {one}", named(names))),
            _ => Some(format!("operations {} {more}", named(names))),
        };
        match self {
            Self::Operations {
                changed,
                added,
                removed,
                moved,
            } => {
                let said: Vec<String> = [
                    some(
                        changed,
                        &format!("of '{setup}' has changed"),
                        &format!("of '{setup}' have changed"),
                    ),
                    some(
                        added,
                        &format!("has been added to '{setup}'"),
                        &format!("have been added to '{setup}'"),
                    ),
                    some(
                        removed,
                        &format!("has been taken out of '{setup}'"),
                        &format!("have been taken out of '{setup}'"),
                    ),
                    some(
                        moved,
                        &format!("of '{setup}' has moved"),
                        &format!("of '{setup}' have been put in another order"),
                    ),
                ]
                .into_iter()
                .flatten()
                .collect();
                format!("{} since it was posted", said.join(", and "))
            }
            Self::SomethingElse => format!(
                "setup '{setup}' has changed since it was posted, but none of the operations it \
                 writes: something else, as its stock, a model, the machine, a tool's number, the NC \
                 program's settings or the tolerance"
            ),
            Self::NotRecorded => format!("setup '{setup}' has changed since it was posted"),
        }
    }
}

/// What changed of the setup program entry `entry` of `job` writes,
/// since it was posted, by the fingerprints recorded of its operations then
/// against theirs now ([`operation_fingerprints`]): which of them changed,
/// were added, taken out or put in another order, or none of them. For an
/// entry whose setup's own fingerprint differs from the one recorded: where
/// it does not, nothing changed, and this says nothing of it.
pub fn operations_changed(job: &Job, entry: &Program) -> Changed {
    let then = &entry.posted_operations;
    if then.is_empty() {
        return Changed::NotRecorded;
    }
    let Ok(now) = operation_fingerprints(job, entry) else {
        return Changed::NotRecorded;
    };
    let was = |name: &str| then.iter().find(|p| p.name == name);
    let is = |name: &str| now.iter().find(|p| p.name == name);
    let changed: Vec<String> = now
        .iter()
        .filter(|p| was(&p.name).is_some_and(|w| w.fingerprint != p.fingerprint))
        .map(|p| p.name.clone())
        .collect();
    let added: Vec<String> = now
        .iter()
        .filter(|p| was(&p.name).is_none())
        .map(|p| p.name.clone())
        .collect();
    let removed: Vec<String> = then
        .iter()
        .filter(|p| is(&p.name).is_none())
        .map(|p| p.name.clone())
        .collect();
    // Those written both times, each in the order it was written then and
    // now: one whose place among them differs has moved.
    let both_then: Vec<&str> = then
        .iter()
        .map(|p| p.name.as_str())
        .filter(|n| is(n).is_some())
        .collect();
    let both_now: Vec<&str> = now
        .iter()
        .map(|p| p.name.as_str())
        .filter(|n| was(n).is_some())
        .collect();
    let moved: Vec<String> = both_now
        .iter()
        .zip(&both_then)
        .filter(|(a, b)| a != b)
        .map(|(a, _)| (*a).to_string())
        .collect();
    if [&changed, &added, &removed, &moved]
        .iter()
        .all(|v| v.is_empty())
    {
        Changed::SomethingElse
    } else {
        Changed::Operations {
            changed,
            added,
            removed,
            moved,
        }
    }
}

/// Machine `name` of `job` as it decides a program: but for its name, which
/// library machine it is, and its post, which is taken as the post. None where
/// there is no machine, the job has none of that name, or it says nothing but
/// its post: a run, its checks and its programs are with it what they are with
/// none.
fn cut_machine(job: &Job, name: Option<&str>) -> Option<Machine> {
    let it = job.spec(name?)?;
    (!it.says_only_its_post()).then(|| it.as_cut())
}

/// What setup `setup`, at `index` in `job`, uses as it decides a program:
/// the tools its operations name, by name, each but for which library tool it
/// is; its layouts; and its models, each by its file's content from
/// `contents`. Where `written` gives its machine and its entry
/// for the setup, each tool the entry's programs write has its number there
/// ([`Job::tool_number_on`]).
#[allow(clippy::type_complexity)]
fn what_it_uses<'a>(
    job: &'a Job,
    (index, setup): (usize, &Setup),
    written: Option<(&str, &Program)>,
    job_dir: &Path,
    contents: &mut Contents<'_>,
) -> Result<(BTreeMap<&'a str, Tool>, Vec<&'a Layout>, Vec<ModelContent>), SessionError> {
    let numbers: BTreeMap<&str, u32> = written.map_or_else(BTreeMap::new, |(machine, entry)| {
        let on = job.tool_numbers_on(Some(machine));
        setup
            .operations
            .iter()
            .filter(|op| op.enabled && entry.takes(&op.name))
            .filter_map(|op| on.get_key_value(op.tool.as_deref()?))
            .map(|(name, n)| (*name, n.number))
            .collect()
    });
    let tools = setup
        .operations
        .iter()
        .filter_map(|op| op.tool.as_deref())
        .filter_map(|t| job.tools.get_key_value(t))
        .map(|(name, spec)| {
            let tool = Tool {
                number: numbers.get(name.as_str()).copied(),
                tool: spec.as_cut(),
            };
            (name.as_str(), tool)
        })
        .collect();
    let layouts = setup
        .places
        .iter()
        .filter_map(|p| job.layout(&p.layout))
        .collect();
    let models = job
        .models_for(index)
        .into_iter()
        .map(|m| model_content(m, job_dir, contents))
        .collect::<Result<_, _>>()?;
    Ok((tools, layouts, models))
}

/// Model `m` as it decides a program, its file found from `job_dir`.
fn model_content(
    m: &ModelDef,
    job_dir: &Path,
    contents: &mut Contents<'_>,
) -> Result<ModelContent, SessionError> {
    let content = if m.path.is_empty() {
        None
    } else {
        Some(contents(&fs::resolve(job_dir, &m.path))?)
    };
    Ok(ModelContent {
        model: ModelDef {
            path: String::new(),
            ..m.clone()
        },
        content,
    })
}

/// The SHA-256 of the file at `path`, in hex: a file's content, as the
/// fingerprint takes it ([`content_of`] its bytes).
pub fn file_content(path: &Path) -> Result<String, SessionError> {
    let bytes = std::fs::read(path).map_err(|source| SessionError::JobIo {
        path: path.display().to_string(),
        source,
    })?;
    Ok(content_of(&bytes))
}

/// Files' contents known already, by where they are, as [`Contents`]: a file
/// not among them is not known ([`SessionError::NotRead`]), and none is read.
pub fn known(
    contents: &HashMap<PathBuf, String>,
) -> impl FnMut(&Path) -> Result<String, SessionError> + '_ {
    |path| {
        contents
            .get(path)
            .cloned()
            .ok_or_else(|| SessionError::NotRead {
                path: path.display().to_string(),
            })
    }
}

/// The SHA-256 of `bytes`, in hex: what a file holding them says, as the
/// fingerprint takes it. A model is taken so as it is loaded, from the bytes
/// its reader read ([`crate::Model::content`]), so a front end has it without
/// reading the file again.
pub fn content_of(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(64), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// Where a program stands, by its fingerprint now against the one recorded
/// when it was last posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// It has not been posted.
    NotPosted,
    /// It was posted as the job has it now.
    Current,
    /// It was posted otherwise than the job has it now.
    OutOfDate,
    /// It cannot be fingerprinted now: what a file it is made from says is not
    /// known, a model not loaded yet or that failed to load, or a file that
    /// cannot be read.
    NotKnown,
    /// It was posted as the job has it now, but these files it recorded
    /// writing are not as it wrote them, each with how it is: missing, holding
    /// something else, or not readable ([`crate::posting::on_disk`], decision
    /// 0112). What is on disk is not this job's program.
    NotAsPosted(Vec<(PathBuf, crate::posting::on_disk::FileNow)>),
}

/// Where program `of` of `job` stands ([`Standing`]), files found from
/// `job_dir`: by the job, each model and profile file read, and by the files
/// it recorded writing, each read ([`crate::posting::on_disk::not_as_written`]).
pub fn standing(job: &Job, of: ProgramOf<'_>, job_dir: &Path) -> Standing {
    standing_with(job, of, job_dir, &mut file_content)
        .on_disk(crate::posting::on_disk::not_as_written(of, job_dir))
}

/// Where program `of` of `job` stands by the job alone, each file's content
/// taken from `contents` ([`fingerprint_with`]): nothing is read but through
/// `contents`, and the files it wrote are not looked at
/// ([`Standing::on_disk`] makes it true of them).
pub fn standing_with(
    job: &Job,
    of: ProgramOf<'_>,
    job_dir: &Path,
    contents: &mut Contents<'_>,
) -> Standing {
    let Some(posted) = of.program.posted.as_deref() else {
        return Standing::NotPosted;
    };
    match fingerprint_with(job, of, job_dir, contents) {
        Ok(now) if now == posted => Standing::Current,
        Ok(_) => Standing::OutOfDate,
        Err(_) => Standing::NotKnown,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests;
