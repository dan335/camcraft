//! A job file of an older format, read as this build's: step by step, on its
//! TOML, before it is read as a job.
//!
//! What a file of format N means never changes. Its defaults are part of the
//! format: a setting a file leaves out has the value format N gave it, which
//! `crates/camcraft-core/job-defaults/version-N.txt` records and the test in
//! `job/defaults.rs` holds the code to. So a
//! change to what a file means, a default changed, a setting renamed or
//! restructured, or a new setting whose default cuts otherwise than files
//! did without it, is a new format: [`JOB_VERSION`] goes up by one and a step
//! is added here that reads a file of the old format as the new one, so that
//! it cuts as it did.
//!
//! Reading a file ([`migrate`]): its version first; a file newer than this
//! build is refused, naming both formats; an older one is taken through every
//! step from its format to this build's, one at a time, each setting
//! `version` to the format it reads the file as; then it is read as a job.
//! The file itself is not touched: it is written again, in this build's
//! format, only when it is saved.
//!
//! # Writing a step
//!
//! A step is a function from the file's TOML as format N leaves it to the
//! same file as format N + 1 says it, `STEPS[N - 1]`:
//!
//! - **A default changed.** The step writes the old default wherever a file
//!   of format N leaves the setting out, so the file cuts as it did, and
//!   leaves it alone wherever the file gives it. A default of an operation's
//!   section goes into every operation, the section made where the file has
//!   none ([`keep_default`]); one of a strategy's own settings only into the
//!   operations of that strategy:
//!
//!   ```
//!   # use camcraft_core::job::migrate::{keep_default, operations_mut};
//!   /// Format 1 to 2: the ramp angle a file leaves out went from 2° to 3°.
//!   fn ramp_angle_was_two(file: &mut toml::Table) -> Result<(), String> {
//!       for op in operations_mut(file) {
//!           keep_default(op, &["linking", "ramp_angle"], 2.0.into())?;
//!       }
//!       Ok(())
//!   }
//!   ```
//!
//! - **A setting renamed or restructured.** The step moves or rewrites it,
//!   and only where the file has it.
//! - **A setting added** whose default cuts as files did without it needs no
//!   step and no new format: the defaults are recorded again for the same
//!   format, saying so. One whose default cuts otherwise is a default
//!   changed: the step writes, wherever the file leaves it out, the value
//!   that cuts as before.
//!
//! A step says what it could not do as an error, which refuses the file
//! naming the format it was read from; it never guesses. Each step has a
//! test of its own that a file of the old format reads, after it, as the
//! same job.

use super::{JOB_VERSION, JobError};

/// One step: a file of a format read as the next.
pub type Step = fn(&mut toml::Table) -> Result<(), String>;

/// The formats this build reads, and the steps between them.
#[derive(Debug, Clone, Copy)]
pub struct Formats<'a> {
    /// The oldest format read.
    pub oldest: u32,
    /// `steps[i]` reads a file of format `oldest + i` as `oldest + i + 1`.
    pub steps: &'a [Step],
}

impl Formats<'_> {
    /// The format the last step reads a file as: this build's, for
    /// [`FORMATS`].
    pub fn current(&self) -> u32 {
        let steps = u32::try_from(self.steps.len()).unwrap_or(u32::MAX);
        self.oldest.saturating_add(steps)
    }
}

/// The steps from each older format to the next, oldest first.
const STEPS: &[Step] = &[setups_to_nc_programs, to_format_three];

/// Format 1 to 2: what was a particular machine's moved out of the setups
/// into NC programs ([`super::NcProgram`]).
///
/// A format-1 setup said its post (`masso` where left out), its work offset
/// (54), how its programs were written (`programs`, one per operation where
/// left out) and the machine it was cut on (none). The setups become NC
/// programs, one for each different post, machine and `programs` among them,
/// in the order the first setup of each comes in, each named after its post,
/// a profile file by its name without the folder or the extension, and a
/// second of the same name given a number (`masso 2`). Each lists its setups
/// with their work offsets, their files named after them, as they were, and
/// writes them all as the old `programs` said, into the job file's folder
/// (format 1 said no folder: each was asked for when posting). So every
/// program is written as it was, under the same name.
fn setups_to_nc_programs(file: &mut toml::Table) -> Result<(), String> {
    if file.contains_key("output") {
        return Err("a format-1 job has no `output`".into());
    }
    // Each NC program: what it is (post, machine, programs), and its setups.
    type Key = (String, Option<String>, Option<String>);
    let mut programs: Vec<(Key, Vec<toml::Table>)> = Vec::new();
    for setup in setups_mut(file) {
        let name = setup
            .get("name")
            .and_then(toml::Value::as_str)
            .ok_or("a setup has no name")?
            .to_string();
        let text = |setup: &mut toml::Table, key: &str| -> Result<Option<String>, String> {
            match setup.remove(key) {
                None => Ok(None),
                Some(toml::Value::String(v)) => Ok(Some(v)),
                Some(_) => Err(format!("setup '{name}': `{key}` is not text")),
            }
        };
        let post = text(setup, "post")?.unwrap_or_else(|| super::DEFAULT_POST.into());
        let machine = text(setup, "machine")?;
        let how = text(setup, "programs")?;
        let mut entry = toml::Table::new();
        entry.insert("name".into(), name.clone().into());
        if let Some(wcs) = setup.remove("wcs") {
            entry.insert("wcs".into(), wcs);
        }
        let key = (post, machine, how);
        match programs.iter_mut().find(|(k, _)| *k == key) {
            Some((_, setups)) => setups.push(entry),
            None => programs.push((key, vec![entry])),
        }
    }
    let mut names: Vec<String> = Vec::new();
    let mut outputs = Vec::new();
    for ((post, machine, how), setups) in programs {
        let name = numbered(&post_name(&post), |n| names.iter().any(|x| x == n));
        names.push(name.clone());
        let mut output = toml::Table::new();
        output.insert("name".into(), name.into());
        output.insert("post".into(), post.into());
        if let Some(machine) = machine {
            output.insert("machine".into(), machine.into());
        }
        if let Some(how) = how {
            output.insert("files".into(), how.into());
        }
        output.insert(
            "setup".into(),
            toml::Value::Array(setups.into_iter().map(toml::Value::Table).collect()),
        );
        outputs.push(toml::Value::Table(output));
    }
    if !outputs.is_empty() {
        file.insert("output".into(), toml::Value::Array(outputs));
    }
    Ok(())
}

/// What something named after post `post` is called: the post's name, or a
/// profile file's name without its folder or extension.
fn post_name(post: &str) -> String {
    std::path::Path::new(post)
        .file_stem()
        .map_or_else(|| post.to_string(), |s| s.to_string_lossy().into_owned())
}

/// `name`, or where `taken` says it is, the first of `name 2`, `name 3`, …
/// that is not.
fn numbered(name: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|n| {
            if n == 1 {
                name.to_string()
            } else {
                format!("{name} {n}")
            }
        })
        .find(|n| !taken(n))
        .unwrap_or_default()
}

/// Format 2 to 3: an NC program's post moved to its machine, and an NC
/// program names a machine ([decision 0081]).
///
/// A format-2 NC program said its post (`masso` where left out) and, if it
/// liked, a machine of the job's. Each, in order:
///
/// - naming a machine no NC program before it gave another post, gives it its
///   post;
/// - naming a machine an NC program before it gave another post, names a copy
///   of it instead, called after the machine and the post (`router (grbl)`),
///   which posts with its post, the first NC program to ask for that machine
///   and post making it and the rest naming it too;
/// - naming no machine, names a machine that says nothing but its post,
///   called after the post as format 1's NC programs were (`masso`, a second
///   of the name numbered), which a run reads as it read no machine; the
///   first NC program to ask for that post making it and the rest naming it.
///
/// Which library machine a machine is (`id`) stays only with the one machine
/// of the job, the machine or a copy of it, that posts with [`DEFAULT_POST`]:
/// a library file written before this format says no post, so its machines
/// post with the default, and a job's machine that posts otherwise is not the
/// library's any more; were it kept, the app would make it the library's
/// again, post and all, and so another two machines of the job one.
///
/// So every program a format-2 file posts is posted again by the same post,
/// from the same run, byte for byte.
///
/// [decision 0081]: ../../../../docs/decisions/0081-the-post-is-the-machines.md
/// [`DEFAULT_POST`]: super::DEFAULT_POST
fn posts_to_machines(file: &mut toml::Table) -> Result<(), String> {
    let mut machines = match file.remove("machines") {
        None => toml::Table::new(),
        Some(toml::Value::Table(t)) => t,
        Some(_) => return Err("`machines` is not a table".into()),
    };
    let mut outputs = match file.remove("output") {
        None => Vec::new(),
        Some(toml::Value::Array(a)) => a,
        Some(_) => return Err("`output` is not a list of NC programs".into()),
    };
    // Each machine of the job an NC program named: the post it took, and
    // which library machine it was.
    let mut took: Vec<(String, String, Option<toml::Value>)> = Vec::new();
    // The machines this step made, each with what it was made for: a
    // machine and a post, or a post alone.
    let mut made: Vec<((Option<String>, String), String)> = Vec::new();
    for output in &mut outputs {
        let o = output
            .as_table_mut()
            .ok_or("an NC program is not a table")?;
        let name = o
            .get("name")
            .and_then(toml::Value::as_str)
            .ok_or("an NC program has no name")?
            .to_string();
        let mut text = |key: &str| -> Result<Option<String>, String> {
            match o.remove(key) {
                None => Ok(None),
                Some(toml::Value::String(v)) => Ok(Some(v)),
                Some(_) => Err(format!("NC program '{name}': `{key}` is not text")),
            }
        };
        let post = text("post")?.unwrap_or_else(|| super::DEFAULT_POST.into());
        let machine = text("machine")?;
        let default = post == super::DEFAULT_POST;
        let to = match machine {
            Some(m) => {
                let table = machines
                    .get_mut(&m)
                    .and_then(toml::Value::as_table_mut)
                    .ok_or_else(|| {
                        format!(
                            "NC program '{name}' names machine '{m}', which the job does not have"
                        )
                    })?;
                match took.iter().find(|(n, _, _)| *n == m) {
                    None => {
                        if table.contains_key("post") {
                            return Err(format!(
                                "machine '{m}' says a post, as no format-2 machine does"
                            ));
                        }
                        let id = table.get("id").cloned();
                        if !default {
                            table.insert("post".into(), post.clone().into());
                            table.remove("id");
                        }
                        took.push((m.clone(), post, id));
                        m
                    }
                    Some((_, p, _)) if *p == post => m,
                    Some((_, _, id)) => {
                        let key = (Some(m.clone()), post.clone());
                        match made.iter().find(|(k, _)| *k == key) {
                            Some((_, copy)) => copy.clone(),
                            None => {
                                // The machine took another post: this copy
                                // alone may post with the default, and then
                                // it is the library's machine.
                                let mut copy = table.clone();
                                copy.remove("post");
                                copy.remove("id");
                                match id {
                                    Some(id) if default => {
                                        copy.insert("id".into(), id.clone());
                                    }
                                    _ if !default => {
                                        copy.insert("post".into(), post.clone().into());
                                    }
                                    _ => {}
                                }
                                let called =
                                    numbered(&format!("{m} ({})", post_name(&post)), |n| {
                                        machines.contains_key(n)
                                    });
                                machines.insert(called.clone(), toml::Value::Table(copy));
                                made.push((key, called.clone()));
                                called
                            }
                        }
                    }
                }
            }
            None => {
                let key = (None, post.clone());
                match made.iter().find(|(k, _)| *k == key) {
                    Some((_, called)) => called.clone(),
                    None => {
                        let mut machine = toml::Table::new();
                        if !default {
                            machine.insert("post".into(), post.clone().into());
                        }
                        let called = numbered(&post_name(&post), |n| machines.contains_key(n));
                        machines.insert(called.clone(), toml::Value::Table(machine));
                        made.push((key, called.clone()));
                        called
                    }
                }
            }
        };
        o.insert("machine".into(), to.into());
    }
    if !machines.is_empty() {
        file.insert("machines".into(), toml::Value::Table(machines));
    }
    if !outputs.is_empty() {
        file.insert("output".into(), toml::Value::Array(outputs));
    }
    Ok(())
}

/// Format 2 to 3, the other half: finishing passes a format-2 file gave an
/// operation that did not read them are dropped.
///
/// In format 2 only a 2D pocket read `passes.finishing`; a contour or a 2D
/// profile that had the table, left from a pocket it was changed from or
/// written by hand, cut as though it had none. Format 3 reads it on both
/// ([decision 0083]), so the table is taken out of them here, and the file
/// cuts as it did.
///
/// [decision 0083]: ../../../../docs/decisions/0083-metals.md
fn unread_finishing_dropped(file: &mut toml::Table) {
    for op in operations_mut(file) {
        let unread = matches!(
            op.get("strategy").and_then(toml::Value::as_str),
            Some("contour" | "profile")
        );
        if !unread {
            continue;
        }
        let Some(passes) = op.get_mut("passes").and_then(toml::Value::as_table_mut) else {
            continue;
        };
        passes.remove("finishing");
        if passes.is_empty() {
            op.remove("passes");
        }
    }
}

/// Format 2 to 3, whole: [`posts_to_machines`], then
/// [`unread_finishing_dropped`].
fn to_format_three(file: &mut toml::Table) -> Result<(), String> {
    posts_to_machines(file)?;
    unread_finishing_dropped(file);
    Ok(())
}

/// Every format this build reads, from format 1 to [`JOB_VERSION`].
pub const FORMATS: Formats<'static> = Formats {
    oldest: 1,
    steps: STEPS,
};

// A format with no step to it, or a step to none.
const _: () = assert!(STEPS.len() + 1 == JOB_VERSION as usize);

/// Read the TOML of job file `file` as this build's format: unchanged if it
/// is, taken through every step from its format to this one if it is older.
/// Says the format it was read from when it was older, and refuses one newer
/// than this build. A file whose version is not a whole number is left for
/// reading it as a job to refuse.
pub fn migrate(file: &mut toml::Table) -> Result<Option<u32>, JobError> {
    migrate_by(file, &FORMATS)
}

/// [`migrate`] with `formats` for the ones this build reads: for a test that
/// drives a made-up old format through a made-up step.
pub fn migrate_by(file: &mut toml::Table, formats: &Formats<'_>) -> Result<Option<u32>, JobError> {
    let current = formats.current();
    let Some(version) = file
        .get("version")
        .and_then(toml::Value::as_integer)
        .and_then(|v| u32::try_from(v).ok())
    else {
        return Ok(None);
    };
    if version > current {
        return Err(JobError::NewerVersion {
            file: version,
            build: current,
        });
    }
    if version < formats.oldest {
        return Err(JobError::UnsupportedVersion(version));
    }
    let mut at = version;
    for step in formats
        .steps
        .iter()
        .skip((version - formats.oldest) as usize)
    {
        step(file).map_err(|why| JobError::Migration {
            from: version,
            at,
            why,
        })?;
        at += 1;
        file.insert("version".into(), i64::from(at).into());
    }
    Ok((version < current).then_some(version))
}

/// Every setup of job file `file`, as tables.
pub fn setups_mut(file: &mut toml::Table) -> impl Iterator<Item = &mut toml::Table> {
    tables_mut(file.get_mut("setup"))
}

/// Every operation of every setup of job file `file`, as tables, in order.
pub fn operations_mut(file: &mut toml::Table) -> impl Iterator<Item = &mut toml::Table> {
    setups_mut(file).flat_map(|setup| tables_mut(setup.get_mut("operation")))
}

/// The tables of an array of tables, if `value` is one.
fn tables_mut(value: Option<&mut toml::Value>) -> impl Iterator<Item = &mut toml::Table> {
    value
        .and_then(toml::Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table_mut)
}

/// Write `value` at `path` in `table` where the file leaves it out, making
/// the tables on the way where it has none: an old format's default kept for
/// a file of it. Where the file gives it, it is left as given. Says so where
/// something on the way is not a table.
pub fn keep_default(
    table: &mut toml::Table,
    path: &[&str],
    value: toml::Value,
) -> Result<(), String> {
    let Some((last, on_the_way)) = path.split_last() else {
        return Err("no setting named".into());
    };
    let mut at = table;
    for key in on_the_way {
        at = at
            .entry(*key)
            .or_insert_with(|| toml::Value::Table(toml::Table::new()))
            .as_table_mut()
            .ok_or_else(|| format!("`{key}` is not a table"))?;
    }
    at.entry(*last).or_insert(value);
    Ok(())
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests {
    use super::*;

    /// A made-up format 1 to 2: the ramp angle a file left out was 2°, and is
    /// 3° in format 2; and the job's `tol` is `tolerance`.
    fn one_to_two(file: &mut toml::Table) -> Result<(), String> {
        if let Some(tol) = file.remove("tol") {
            file.insert("tolerance".into(), tol);
        }
        for op in operations_mut(file) {
            keep_default(op, &["linking", "ramp_angle"], 2.0.into())?;
        }
        Ok(())
    }

    /// A made-up format 2 to 3, which says it was there.
    fn two_to_three(file: &mut toml::Table) -> Result<(), String> {
        file.insert("three".into(), true.into());
        Ok(())
    }

    fn refuses(_: &mut toml::Table) -> Result<(), String> {
        Err("a pass it cannot read".into())
    }

    const MADE_UP: Formats<'static> = Formats {
        oldest: 1,
        steps: &[one_to_two, two_to_three],
    };

    fn file(text: &str) -> toml::Table {
        toml::from_str(text).unwrap()
    }

    const OLD: &str = "version = 1\ntol = 0.02\n\
        [[setup]]\nname = \"s\"\n\
        [[setup.operation]]\nname = \"left out\"\nstrategy = \"parallel\"\n\
        [[setup.operation]]\nname = \"given\"\nstrategy = \"parallel\"\n\
        linking = { ramp_angle = 5.0 }\n";

    /// A file of an old format goes through every step from its format to
    /// the newest, in order, each saying the format it reads it as; the old
    /// default is written where it was left out, and only there, and what
    /// was renamed is moved.
    #[test]
    fn an_old_format_is_read_step_by_step() {
        let mut f = file(OLD);
        assert_eq!(migrate_by(&mut f, &MADE_UP), Ok(Some(1)));
        assert_eq!(f["version"].as_integer(), Some(3));
        assert_eq!(f["tolerance"].as_float(), Some(0.02));
        assert!(!f.contains_key("tol"));
        assert_eq!(f["three"].as_bool(), Some(true));
        let angles: Vec<Option<f64>> = operations_mut(&mut f)
            .map(|op| op["linking"]["ramp_angle"].as_float())
            .collect();
        assert_eq!(angles, [Some(2.0), Some(5.0)]);

        // From format 2, the second step alone.
        let mut f = file("version = 2\ntol = 0.02\n");
        assert_eq!(migrate_by(&mut f, &MADE_UP), Ok(Some(2)));
        assert_eq!(f["version"].as_integer(), Some(3));
        assert!(f.contains_key("tol"), "the first step is not run again");
    }

    /// A file of the newest format is left as it is, and said to be.
    #[test]
    fn the_newest_format_is_left_alone() {
        let mut f = file("version = 3\ntol = 0.02\n");
        let before = f.clone();
        assert_eq!(migrate_by(&mut f, &MADE_UP), Ok(None));
        assert_eq!(f, before);
    }

    /// A file newer than the build is refused, naming both formats; one
    /// older than the oldest, or a step that cannot read it, is refused too.
    #[test]
    fn what_cannot_be_read_is_refused() {
        let err = migrate_by(&mut file("version = 4\n"), &MADE_UP).unwrap_err();
        assert_eq!(err, JobError::NewerVersion { file: 4, build: 3 });
        let said = err.to_string();
        assert!(
            said.contains("format 4") && said.contains("format 3"),
            "{said}"
        );
        assert!(said.contains("newer camcraft"), "{said}");
        assert_eq!(
            migrate_by(&mut file("version = 0\n"), &MADE_UP),
            Err(JobError::UnsupportedVersion(0))
        );
        let failing = Formats {
            oldest: 1,
            steps: &[one_to_two, refuses],
        };
        assert_eq!(
            migrate_by(&mut file(OLD), &failing),
            Err(JobError::Migration {
                from: 1,
                at: 2,
                why: "a pass it cannot read".into()
            })
        );
    }

    /// This build reads format 1 to its own, and a file of its own is left
    /// as it is.
    #[test]
    fn this_build_reads_its_own_format() {
        assert_eq!((FORMATS.oldest, FORMATS.current()), (1, JOB_VERSION));
        let mut f = file(&format!("version = {JOB_VERSION}\n"));
        assert_eq!(migrate(&mut f), Ok(None));
        assert_eq!(
            migrate(&mut file(&format!("version = {}\n", JOB_VERSION + 1))),
            Err(JobError::NewerVersion {
                file: JOB_VERSION + 1,
                build: JOB_VERSION
            })
        );
    }

    /// A format-2 contour or 2D profile with finishing passes, which format 2
    /// did not read there, loses them, and its `passes` table with them where
    /// that was all it held; a 2D pocket's, which format 2 read, stay; and a
    /// file already of this format is not touched.
    #[test]
    fn finishing_passes_format_two_did_not_read_are_dropped() {
        const OPS: &str = "[[setup]]
name = \"top\"
            [[setup.operation]]
name = \"a\"
strategy = \"contour\"
            passes = { finishing = { count = 2 } }
            [[setup.operation]]
name = \"b\"
strategy = \"profile\"
            passes = { stepdown = 1.0, finishing = { count = 2 } }
            [[setup.operation]]
name = \"c\"
strategy = \"pocket\"
            passes = { finishing = { count = 2 } }
";
        let mut f = file(&format!(
            "version = 2
{OPS}"
        ));
        assert_eq!(migrate(&mut f), Ok(Some(2)));
        let had: Vec<(bool, bool)> = operations_mut(&mut f)
            .map(|op| {
                let passes = op.get("passes").and_then(toml::Value::as_table);
                (
                    passes.is_some(),
                    passes.is_some_and(|p| p.contains_key("finishing")),
                )
            })
            .collect();
        assert_eq!(had, [(false, false), (true, false), (true, true)]);

        let mut f = file(&format!(
            "version = {JOB_VERSION}
{OPS}"
        ));
        assert_eq!(migrate(&mut f), Ok(None));
        assert!(operations_mut(&mut f).all(|op| {
            op["passes"]
                .as_table()
                .is_some_and(|p| p.contains_key("finishing"))
        }));
    }

    /// Format 1's setups become NC programs: one for each post, machine and
    /// `programs` among them, in order, named after the post, a second of the
    /// same name numbered; each setup listed with its work offset, its files
    /// named after it.
    #[test]
    fn format_one_setups_become_nc_programs() {
        let mut f = file(
            "version = 1\n\
             [[setup]]\nname = \"top\"\nwcs = 55\n\
             [[setup]]\nname = \"bottom\"\npost = \"masso\"\nprograms = \"per-setup\"\n\
             [[setup]]\nname = \"side\"\nmachine = \"router\"\n\
             [machines.router]\n\
             [[setup]]\nname = \"end\"\npost = \"machines/my-mill.toml\"\n\
             [[setup]]\nname = \"again\"\nwcs = 56\n",
        );
        assert_eq!(migrate_by(&mut f, &TO_TWO), Ok(Some(1)));
        assert_eq!(f["version"].as_integer(), Some(2));
        // Each NC program's name, and its setups' names and work offsets.
        type Written = Vec<(String, Vec<(String, Option<i64>)>)>;
        let outputs: Written = f["output"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| {
                let setups = o["setup"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| {
                        (
                            s["name"].as_str().unwrap().to_string(),
                            s.get("wcs").and_then(toml::Value::as_integer),
                        )
                    })
                    .collect();
                (o["name"].as_str().unwrap().to_string(), setups)
            })
            .collect();
        let s = |n: &str, w: Option<i64>| (n.to_string(), w);
        assert_eq!(
            outputs,
            [
                (
                    "masso".into(),
                    vec![s("top", Some(55)), s("again", Some(56))]
                ),
                ("masso 2".into(), vec![s("bottom", None)]),
                ("masso 3".into(), vec![s("side", None)]),
                ("my-mill".into(), vec![s("end", None)]),
            ]
        );
        let o = f["output"].as_array().unwrap();
        assert_eq!(o[1]["files"].as_str(), Some("per-setup"));
        assert_eq!(o[2]["machine"].as_str(), Some("router"));
        assert_eq!(o[3]["post"].as_str(), Some("machines/my-mill.toml"));
        assert!(o[0].get("files").is_none() && o[0].get("machine").is_none());
        for setup in setups_mut(&mut f) {
            for key in ["post", "wcs", "programs", "machine"] {
                assert!(!setup.contains_key(key), "{key} left in {setup:?}");
            }
        }
        // Read as a job of this build's format, every setting is where it has
        // it: the posts on the machines, by the next step.
        posts_to_machines(&mut f).unwrap();
        f.insert("version".into(), i64::from(JOB_VERSION).into());
        let job: crate::job::Job = toml::Value::Table(f).try_into().unwrap();
        job.check_outputs().unwrap();
        assert_eq!(job.outputs.len(), 4);
        assert_eq!(job.outputs[0].setups[0].wcs, 55);
        assert_eq!(job.outputs[0].setups[0].file_name(), "top");
        assert_eq!(job.outputs[1].files, crate::job::Files::PerSetup);
        assert_eq!(job.outputs[1].setups[0].wcs, 54);
        let posts: Vec<&str> = job
            .outputs
            .iter()
            .map(|o| job.post_of(o).unwrap())
            .collect();
        assert_eq!(posts, ["masso", "masso", "masso", "machines/my-mill.toml"]);

        // A job with no setups has no NC programs; one that is not text is
        // refused.
        let mut f = file("version = 1\ntolerance = 0.02\n");
        assert_eq!(migrate(&mut f), Ok(Some(1)));
        assert!(!f.contains_key("output"));
        let mut f = file("version = 1\n[[setup]]\nname = \"s\"\npost = 3\n");
        assert!(matches!(
            migrate(&mut f),
            Err(JobError::Migration { from: 1, at: 1, .. })
        ));
    }

    /// The first step alone: a file of format 1 read as format 2.
    const TO_TWO: Formats<'static> = Formats {
        oldest: 1,
        steps: &[setups_to_nc_programs],
    };

    /// Each NC program's machine, and what that machine is in the file, of a
    /// file read as format 3.
    fn machines_named(f: &toml::Table) -> Vec<(String, String, toml::Table)> {
        let machines = f.get("machines").and_then(toml::Value::as_table);
        f["output"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| {
                let m = o["machine"].as_str().unwrap().to_string();
                let it = machines
                    .and_then(|t| t.get(&m))
                    .and_then(toml::Value::as_table)
                    .cloned()
                    .unwrap_or_else(|| panic!("no machine '{m}'"));
                (o["name"].as_str().unwrap().to_string(), m, it)
            })
            .collect()
    }

    /// Format 2's NC programs' posts go to their machines. One naming a
    /// machine no NC program before it posted otherwise gives it its post;
    /// one naming a machine another posted otherwise names a copy of it,
    /// called after it and the post; one naming none names a machine that
    /// says nothing but its post, called after the post, numbered where the
    /// name is taken. Each such machine is made once and named by every NC
    /// program that asks for it. What was posted is kept as it was.
    #[test]
    fn format_two_posts_go_to_machines() {
        let mut f = file(
            "version = 2\n\
             [machines.router]\nid = \"r1\"\nspindle = \"ER20\"\n\
             [machines.masso]\ndescription = \"a router of that name\"\n\
             [[setup]]\nname = \"s\"\n\
             [[output]]\nname = \"a\"\nmachine = \"router\"\n\
             [[output.setup]]\nname = \"s\"\nposted = \"9f2c\"\n\
             [[output]]\nname = \"b\"\nmachine = \"router\"\npost = \"grbl\"\n\
             [[output]]\nname = \"c\"\n\
             [[output]]\nname = \"d\"\npost = \"posts/my-mill.toml\"\n\
             [[output]]\nname = \"e\"\npost = \"masso\"\n\
             [[output]]\nname = \"g\"\nmachine = \"router\"\npost = \"grbl\"\n",
        );
        assert_eq!(migrate(&mut f), Ok(Some(2)));
        assert_eq!(f["version"].as_integer(), Some(3));
        let named = machines_named(&f);
        let said =
            |t: &toml::Table, k: &str| t.get(k).and_then(toml::Value::as_str).map(str::to_string);
        let got: Vec<(&str, &str, Option<String>, Option<String>)> = named
            .iter()
            .map(|(o, m, t)| (o.as_str(), m.as_str(), said(t, "post"), said(t, "id")))
            .collect();
        let s = |x: &str| Some(x.to_string());
        assert_eq!(
            got,
            [
                ("a", "router", None, s("r1")),
                ("b", "router (grbl)", s("grbl"), None),
                ("c", "masso 2", None, None),
                ("d", "my-mill", s("posts/my-mill.toml"), None),
                ("e", "masso 2", None, None),
                ("g", "router (grbl)", s("grbl"), None),
            ]
        );
        // The copy is the machine but for its post and which library machine
        // it is; a machine made for a post says nothing else.
        let (_, _, copy) = &named[1];
        assert_eq!(said(copy, "spindle"), s("ER20"));
        assert_eq!(named[2].2.len(), 0);
        // What was posted is kept; no NC program says a post any more.
        let outputs = f["output"].as_array().unwrap();
        assert_eq!(outputs[0]["setup"][0]["posted"].as_str(), Some("9f2c"));
        assert!(outputs.iter().all(|o| o.get("post").is_none()));
        // And it reads as a job of this format, each NC program posting with
        // the post it said.
        let job: crate::job::Job = toml::Value::Table(f).try_into().unwrap();
        job.check_outputs().unwrap();
        let posts: Vec<&str> = job
            .outputs
            .iter()
            .map(|o| job.post_of(o).unwrap())
            .collect();
        assert_eq!(
            posts,
            [
                "masso",
                "grbl",
                "masso",
                "posts/my-mill.toml",
                "masso",
                "grbl"
            ]
        );
        assert!(job.machines["masso 2"].says_only_its_post());
        assert!(job.machines["my-mill"].says_only_its_post());
        assert!(!job.machines["masso"].says_only_its_post());
    }

    /// A machine whose first NC program posts with another post than the
    /// default is no longer its library machine, which says the default, and
    /// says none; a copy of it that posts with the default is, and says so.
    #[test]
    fn the_library_machine_is_the_one_posting_the_default() {
        let mut f = file(
            "version = 2\n\
             [machines.router]\nid = \"r1\"\n\
             [[output]]\nname = \"a\"\nmachine = \"router\"\npost = \"centroid-avid\"\n\
             [[output]]\nname = \"b\"\nmachine = \"router\"\n",
        );
        migrate(&mut f).unwrap();
        let named = machines_named(&f);
        let ids: Vec<(&str, Option<&str>)> = named
            .iter()
            .map(|(_, m, t)| (m.as_str(), t.get("id").and_then(toml::Value::as_str)))
            .collect();
        assert_eq!(ids, [("router", None), ("router (masso)", Some("r1"))]);
        let job: crate::job::Job = toml::Value::Table(f).try_into().unwrap();
        job.check_outputs().unwrap();
    }

    /// An NC program naming a machine the job does not have is refused, never
    /// given one.
    #[test]
    fn a_machine_not_there_is_refused() {
        let mut f = file("version = 2\n[[output]]\nname = \"a\"\nmachine = \"gone\"\n");
        let err = migrate(&mut f).unwrap_err();
        assert!(
            matches!(&err, JobError::Migration { from: 2, at: 2, why } if why.contains("gone")),
            "{err:?}"
        );
    }

    /// An old default is kept only where the file leaves it out, the tables
    /// on the way made; something on the way that is not a table is said.
    #[test]
    fn an_old_default_is_kept_where_it_was_left_out() {
        let mut op = file("name = \"o\"\n");
        keep_default(
            &mut op,
            &["passes", "holder", "shank_clearance"],
            1.0.into(),
        )
        .unwrap();
        assert_eq!(
            op["passes"]["holder"]["shank_clearance"].as_float(),
            Some(1.0)
        );
        keep_default(
            &mut op,
            &["passes", "holder", "shank_clearance"],
            2.0.into(),
        )
        .unwrap();
        assert_eq!(
            op["passes"]["holder"]["shank_clearance"].as_float(),
            Some(1.0)
        );
        let mut op = file("linking = { leads = false }\n");
        assert!(keep_default(&mut op, &["linking", "leads", "sweep"], 90.0.into()).is_err());
    }
}
