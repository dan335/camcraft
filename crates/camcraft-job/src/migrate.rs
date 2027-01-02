//! A job file of an older format, read as this build's: step by step, on its
//! TOML, before it is read as a job.
//!
//! What a file of format N means never changes. Its defaults are part of the
//! format: a setting a file leaves out has the value format N gave it, which
//! `crates/camcraft-job/job-defaults/version-N.txt` records and the test in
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
//!   # use camcraft_job::migrate::{keep_default, operations_mut};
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
//! naming the format it was read from; it never guesses. What it did that the
//! person should know, a setting dropped that did nothing, it says in a note,
//! shown with the word that the file was read from an older format. Each step has a
//! test of its own that a file of the old format reads, after it, as the
//! same job.

use std::collections::BTreeSet;

use super::{JOB_VERSION, JobError, Transform};
use crate::orientation::Orientation;

/// One step: a file of a format read as the next, with a note for each thing
/// it did that the person should know.
pub type Step = fn(&mut toml::Table, &mut Vec<String>) -> Result<(), String>;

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
const STEPS: &[Step] = &[
    setups_to_nc_programs,
    to_format_three,
    to_layouts,
    scallop_cut_both_ways,
    tabs_to_layouts,
    tools_lose_their_numbers,
    outputs_to_machines,
    machines_lose_their_notes,
];

/// Format 1 to 2: what was a particular machine's moved out of the setups
/// into NC programs.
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
fn setups_to_nc_programs(file: &mut toml::Table, _: &mut Vec<String>) -> Result<(), String> {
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
/// [decision 0081]: ../../../docs/decisions/0081-the-post-is-the-machines.md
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
/// ([decision 0083]), so the table is taken out of them here, with the
/// formulas of its settings, and the file cuts as it did.
///
/// [decision 0083]: ../../../docs/decisions/0083-metals.md
fn unread_finishing_dropped(file: &mut toml::Table) {
    for op in operations_mut(file) {
        let unread = matches!(
            op.get("strategy").and_then(toml::Value::as_str),
            Some("contour" | "profile")
        );
        if !unread {
            continue;
        }
        // A formula left for one would put the table back.
        drop_formulas(op, "passes.finishing");
        let Some(passes) = op.get_mut("passes").and_then(toml::Value::as_table_mut) else {
            continue;
        };
        passes.remove("finishing");
        if passes.is_empty() {
            op.remove("passes");
        }
    }
}

/// Take out of operation `op` each formula of a setting of its table `of`, and
/// whether it had any.
fn drop_formulas(op: &mut toml::Table, of: &str) -> bool {
    let Some(formulas) = op
        .get_mut("expressions")
        .and_then(toml::Value::as_table_mut)
    else {
        return false;
    };
    let had = formulas.len();
    formulas.retain(|setting, _| {
        !setting
            .strip_prefix(of)
            .is_some_and(|rest| rest.starts_with('.'))
    });
    let dropped = formulas.len() < had;
    if formulas.is_empty() {
        op.remove("expressions");
    }
    dropped
}

/// Format 2 to 3, whole: [`posts_to_machines`], then
/// [`unread_finishing_dropped`].
fn to_format_three(file: &mut toml::Table, _: &mut Vec<String>) -> Result<(), String> {
    posts_to_machines(file)?;
    unread_finishing_dropped(file);
    Ok(())
}

/// Format 3 to 4: a model is a shape, a layout holds the stocks and the
/// parts laid out in them, and a setup holds a layout at a place
/// ([decision 0091], its section "As built, stage 2", says each rule and why).
///
/// The setups go into groups that cut the same blocks. A setup that starts
/// from another goes with it, where the two use the same stocks; setups that
/// start from fresh blocks go together where they use the same stocks, in
/// the same order, each the same block: a sheet, a block around the models
/// it names, or, around none named, around the same models. Each group is a
/// layout:
///
/// - its stocks are the group's, copied: a sheet without its `parts`; a
///   block around no models named naming the models of the group's setups
///   that start from fresh blocks, where those are not all the layout's
///   parts;
/// - its parts are each sheet's parts in the sheet's order, then the models
///   of its setups, in the job's order, then those its stocks name, each
///   once, with its model's transform and the formulas of it; a sheet's part
///   names the sheet, with its copies, and its `rotation` as `turns`;
/// - each setup holds it at one place, the way up it had, and names the
///   models it machines (`models`) where they are not all the layout's parts
///   in the layout's order, so its part is merged as it was.
///
/// A stock no setup used is a layout of its own, with what it names or
/// lays. A layout is named after its stock, where it has one and the name is
/// free, else after its first setup, numbered where that is taken.
///
/// A model that is a fixture takes its model's transform as the fixture's
/// own, on the bed: turned by the setup's way up where that is not the
/// default. A model in no layout and no fixture keeps no transform, and a
/// note says where it stood.
///
/// A setup naming a stock the job does not have is refused, saying what to
/// change: what that block was cannot be read.
///
/// [decision 0091]: ../../../docs/decisions/0091-layouts.md
fn to_layouts(file: &mut toml::Table, notes: &mut Vec<String>) -> Result<(), String> {
    let mut models = take_list(file, "model")?;
    let stocks = take_list(file, "stock")?;
    let setups: Vec<OldSetup> = setups_mut(file)
        .map(|s| OldSetup::read(s))
        .collect::<Result<_, _>>()?;
    let stock = |name: &str| stocks.iter().find(|s| named(s) == Some(name));
    for s in &setups {
        if let Some(gone) = s.stocks.iter().find(|n| stock(n).is_none()) {
            return Err(format!(
                "setup '{}' uses stock '{gone}', which the job does not have: take it out of the \
                 setup's stocks, or add the stock",
                s.name
            ));
        }
    }
    let parents = parents(&setups);
    let root = |mut i: usize| {
        while let Some(p) = parents.get(i).copied().flatten() {
            i = p;
        }
        i
    };

    // The setups, each in the group of the setup it starts from by a chain,
    // the one that starts from fresh blocks.
    let mut groups: Vec<Group> = Vec::new();
    for i in 0..setups.len() {
        let r = root(i);
        let Some(head) = setups.get(r) else {
            continue;
        };
        let key = blocks_of(head, &stock);
        let found = groups
            .iter_mut()
            .find(|g| g.heads.contains(&r) || (!key.is_empty() && g.blocks == key));
        match found {
            Some(g) => {
                if !g.heads.contains(&r) {
                    g.heads.push(r);
                }
                g.members.push(i);
            }
            None => groups.push(Group {
                blocks: key,
                heads: vec![r],
                members: vec![i],
            }),
        }
    }

    let model_table = |name: &str| models.iter().find(|m| named(m) == Some(name)).cloned();
    let mut layouts: Vec<toml::Table> = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    // Each setup's layout, by its place, and the models of its parts.
    let mut held: Vec<Option<(String, Vec<String>)>> = vec![None; setups.len()];
    for g in &groups {
        let Some(first) = g.heads.first().and_then(|&r| setups.get(r)) else {
            continue;
        };
        let machined: Vec<&str> = g
            .members
            .iter()
            .filter_map(|&i| setups.get(i))
            .flat_map(|s| s.models.iter().map(String::as_str))
            .collect();
        let (layout, parts) = layout_of(
            &first.stocks,
            &first.models,
            &machined,
            &stock,
            &model_table,
        )?;
        let name = layout_name(&layout, &first.name, &taken);
        taken.push(name.clone());
        for &i in &g.members {
            if let Some(slot) = held.get_mut(i) {
                *slot = Some((name.clone(), parts.clone()));
            }
        }
        layouts.push(with_name(layout, &name));
    }
    // A stock no setup used: a layout of its own.
    for s in &stocks {
        let Some(name) = named(s) else {
            return Err("a stock has no name".into());
        };
        if setups.iter().any(|x| x.stocks.iter().any(|n| n == name)) {
            continue;
        }
        let (layout, _) = layout_of(&[name.to_string()], &[], &[], &stock, &model_table)?;
        let called = layout_name(&layout, name, &taken);
        taken.push(called.clone());
        layouts.push(with_name(layout, &called));
    }

    // The setups, each holding its layout at one place.
    let mut fixed: Vec<String> = Vec::new();
    for (setup, (old, held)) in setups_mut(file).zip(setups.iter().zip(&held)) {
        let orientation = setup.remove("orientation");
        setup.remove("stocks");
        setup.remove("models");
        let Some((layout, parts)) = held else {
            continue;
        };
        let mut place = toml::Table::new();
        place.insert("layout".into(), layout.clone().into());
        if let Some(o) = &orientation {
            place.insert("orientation".into(), o.clone());
        }
        setup.insert(
            "place".into(),
            toml::Value::Array(vec![toml::Value::Table(place)]),
        );
        if old.models != *parts {
            setup.insert(
                "models".into(),
                toml::Value::Array(old.models.iter().cloned().map(Into::into).collect()),
            );
        }
        for f in tables_mut(setup.get_mut("fixture")) {
            if f.get("shape").and_then(toml::Value::as_str) != Some("model") {
                continue;
            }
            let Some(model) = f.get("model").and_then(toml::Value::as_str) else {
                continue;
            };
            fixed.push(model.to_string());
            let transform = model_table(model).and_then(|m| m.get("transform").cloned());
            if let Some(t) = on_the_bed(transform, orientation.as_ref())? {
                f.insert("transform".into(), t);
            }
        }
    }

    // The models, each a shape alone.
    let in_layouts: Vec<String> = layouts
        .iter()
        .flat_map(|l| tables(l.get("part")))
        .filter_map(|p| named_model(p).map(str::to_string))
        .collect();
    for m in &mut models {
        let transform = m.remove("transform");
        if let Some(toml::Value::Table(e)) = m.get_mut("expressions") {
            e.retain(|k, _| !k.starts_with("transform."));
            if e.is_empty() {
                m.remove("expressions");
            }
        }
        let name = named(m).unwrap_or_default().to_string();
        let used = in_layouts.contains(&name) || fixed.contains(&name);
        if let (false, Some(t)) = (used, transform) {
            notes.push(format!(
                "model '{name}' is in no setup, stock or fixture: the place it was put at, {t}, \
                 is dropped, as a model is now a shape and a layout places it"
            ));
        }
    }
    put_list(file, "model", models);
    put_list(file, "layout", layouts);
    Ok(())
}

/// A format-3 setup as the step reads it.
#[derive(Debug, Clone)]
struct OldSetup {
    name: String,
    models: Vec<String>,
    stocks: Vec<String>,
    starts_from: Option<String>,
}

impl OldSetup {
    fn read(t: &toml::Table) -> Result<Self, String> {
        let name = named(t).ok_or("a setup has no name")?.to_string();
        let list = |key: &str| -> Result<Vec<String>, String> {
            match t.get(key) {
                None => Ok(Vec::new()),
                Some(toml::Value::Array(a)) => a
                    .iter()
                    .map(|v| v.as_str().map(str::to_string))
                    .collect::<Option<_>>()
                    .ok_or_else(|| format!("setup '{name}': `{key}` is not a list of names")),
                Some(_) => Err(format!("setup '{name}': `{key}` is not a list of names")),
            }
        };
        Ok(Self {
            models: list("models")?,
            stocks: list("stocks")?,
            starts_from: t
                .get("starts_from")
                .and_then(toml::Value::as_str)
                .map(str::to_string),
            name,
        })
    }

    fn stock_set(&self) -> BTreeSet<&str> {
        self.stocks.iter().map(String::as_str).collect()
    }
}

/// One group of setups that cut the same blocks: each block by its stock's
/// name and what it is around ([`blocks_of`]), none for a setup of no stock,
/// which is a group of its own; the setups of it that start from fresh
/// blocks; and all its setups, in the job's order, each by its place.
struct Group {
    blocks: Vec<(String, Option<BTreeSet<String>>)>,
    heads: Vec<usize>,
    members: Vec<usize>,
}

/// The setup each setup starts from, by its place, where it is one of the
/// job's of the same stocks, and not round a loop: where it is not, the
/// setup is taken as one that starts from fresh blocks, keeping what it
/// says, and the job's check refuses it as it did.
fn parents(setups: &[OldSetup]) -> Vec<Option<usize>> {
    let mut parents: Vec<Option<usize>> = setups
        .iter()
        .map(|s| {
            let from = s.starts_from.as_deref()?;
            let j = setups.iter().position(|x| x.name == from)?;
            setups
                .get(j)
                .is_some_and(|e| e.stock_set() == s.stock_set())
                .then_some(j)
        })
        .collect();
    for i in 0..setups.len() {
        let mut path = vec![i];
        let mut at = i;
        while let Some(p) = parents.get(at).copied().flatten() {
            if let Some(k) = path.iter().position(|&x| x == p) {
                for &x in path.iter().skip(k) {
                    if let Some(slot) = parents.get_mut(x) {
                        *slot = None;
                    }
                }
                break;
            }
            path.push(p);
            at = p;
        }
    }
    parents
}

/// The blocks `setup` cuts, each by its stock's name and, for a block
/// around models, the models it is around: those it names, or the setup's.
/// A sheet's are its own, whatever setup uses it.
fn blocks_of<'a>(
    setup: &OldSetup,
    stock: &impl Fn(&str) -> Option<&'a toml::Table>,
) -> Vec<(String, Option<BTreeSet<String>>)> {
    setup
        .stocks
        .iter()
        .map(|name| {
            let around = stock(name).and_then(|s| {
                if s.get("kind").and_then(toml::Value::as_str) == Some("arranged") {
                    return None;
                }
                let named = names_in(s.get("models"));
                Some(if named.is_empty() {
                    setup.models.iter().cloned().collect()
                } else {
                    named.into_iter().collect()
                })
            });
            (name.clone(), around)
        })
        .collect()
}

/// A layout of the stocks named `stocks`, its blocks around no models named
/// being around `around`, its parts as [`to_layouts`] says, `machined` the
/// models of its setups in the job's order; and the models of its parts, in
/// its order.
fn layout_of<'a>(
    stocks: &[String],
    around: &[String],
    machined: &[&str],
    stock: &impl Fn(&str) -> Option<&'a toml::Table>,
    model: &impl Fn(&str) -> Option<toml::Table>,
) -> Result<(toml::Table, Vec<String>), String> {
    let mut copied: Vec<toml::Table> = Vec::new();
    // Each part: its model, and what is said of it beside its transform.
    let mut parts: Vec<(String, toml::Table, toml::Table)> = Vec::new();
    let add = |parts: &mut Vec<(String, toml::Table, toml::Table)>, m: &str| {
        if !parts.iter().any(|(n, ..)| n == m) {
            parts.push((m.to_string(), toml::Table::new(), toml::Table::new()));
        }
    };
    for name in stocks {
        let Some(mut s) = stock(name).cloned() else {
            continue;
        };
        if s.get("kind").and_then(toml::Value::as_str) == Some("arranged") {
            let laid = match s.remove("parts") {
                None => Vec::new(),
                Some(toml::Value::Array(a)) => a,
                Some(_) => return Err(format!("stock '{name}': `parts` is not a list")),
            };
            for (k, p) in laid.iter().enumerate() {
                let p = p
                    .as_table()
                    .ok_or_else(|| format!("stock '{name}': a part is not a table"))?;
                let m = named_model(p)
                    .ok_or_else(|| format!("stock '{name}': a part names no model"))?;
                let mut said = toml::Table::new();
                said.insert("sheet".into(), name.clone().into());
                if let Some(c) = p.get("copies") {
                    said.insert("copies".into(), c.clone());
                }
                if let Some(r) = p.get("rotation") {
                    said.insert("turns".into(), r.clone());
                }
                let mut formulas = toml::Table::new();
                if let Some(toml::Value::Table(e)) = s.get_mut("expressions") {
                    for (from, to) in [("copies", "copies"), ("rotation.step", "turns.step")] {
                        if let Some(f) = e.remove(&format!("parts.{k}.{from}")) {
                            formulas.insert(to.into(), f);
                        }
                    }
                }
                if parts.iter().any(|(n, ..)| n == m) {
                    // Which the job's check refused, as it does a part twice
                    // in a layout.
                    return Err(format!(
                        "model '{m}' is a part of sheet '{name}' and of another sheet of the \
                         same setups, or of the one twice: keep it on one sheet, once, and give \
                         that part more copies"
                    ));
                }
                parts.push((m.to_string(), said, formulas));
            }
            if let Some(toml::Value::Table(e)) = s.get_mut("expressions") {
                e.retain(|k, _| !k.starts_with("parts."));
                if e.is_empty() {
                    s.remove("expressions");
                }
            }
        }
        copied.push(s);
    }
    for m in machined {
        add(&mut parts, m);
    }
    for s in &copied {
        for m in names_in(s.get("models")) {
            add(&mut parts, &m);
        }
    }
    let order: Vec<String> = parts.iter().map(|(n, ..)| n.clone()).collect();
    let all: BTreeSet<&str> = order.iter().map(String::as_str).collect();
    let mut once: Vec<String> = Vec::new();
    for m in around {
        if !once.contains(m) {
            once.push(m.clone());
        }
    }
    let theirs: BTreeSet<&str> = once.iter().map(String::as_str).collect();
    for s in &mut copied {
        let is_sheet = s.get("kind").and_then(toml::Value::as_str) == Some("arranged");
        if !is_sheet && names_in(s.get("models")).is_empty() && !once.is_empty() && theirs != all {
            s.insert(
                "models".into(),
                toml::Value::Array(once.iter().cloned().map(Into::into).collect()),
            );
        }
    }
    let mut layout = toml::Table::new();
    let parts: Vec<toml::Value> = parts
        .into_iter()
        .map(|(m, mut said, mut formulas)| {
            let def = model(&m);
            if let Some(t) = def.as_ref().and_then(|d| d.get("transform")) {
                said.insert("transform".into(), t.clone());
            }
            if let Some(toml::Value::Table(e)) = def.as_ref().and_then(|d| d.get("expressions")) {
                for (k, v) in e.iter().filter(|(k, _)| k.starts_with("transform.")) {
                    formulas.insert(k.clone(), v.clone());
                }
            }
            if !formulas.is_empty() {
                said.insert("expressions".into(), toml::Value::Table(formulas));
            }
            said.insert("model".into(), m.into());
            toml::Value::Table(said)
        })
        .collect();
    if !parts.is_empty() {
        layout.insert("part".into(), toml::Value::Array(parts));
    }
    if !copied.is_empty() {
        layout.insert(
            "stock".into(),
            toml::Value::Array(copied.into_iter().map(toml::Value::Table).collect()),
        );
    }
    Ok((layout, order))
}

/// What layout `layout` is called: its one stock's name where it has one
/// stock and the name is not `taken`, else `first`, the name of its first
/// setup or of its stock, numbered where that is taken.
fn layout_name(layout: &toml::Table, first: &str, taken: &[String]) -> String {
    let stocks: Vec<&toml::Table> = tables(layout.get("stock")).collect();
    if let [one] = stocks.as_slice()
        && let Some(name) = named(one)
        && !taken.iter().any(|t| t == name)
    {
        return name.to_string();
    }
    numbered(first, |n| taken.iter().any(|t| t == n))
}

/// `layout` with `name` first.
fn with_name(layout: toml::Table, name: &str) -> toml::Table {
    let mut t = toml::Table::new();
    t.insert("name".into(), name.into());
    t.extend(layout);
    t
}

/// The transform of a model that is a fixture, `transform` its model's, on
/// the bed of a setup that is the way up `orientation` says: the model's own
/// where that is the default, else turned by it, the turn put into its
/// angles. `None` for a model at no transform the default way up.
fn on_the_bed(
    transform: Option<toml::Value>,
    orientation: Option<&toml::Value>,
) -> Result<Option<toml::Value>, String> {
    let o: Orientation = match orientation {
        None => Orientation::default(),
        Some(v) => v
            .clone()
            .try_into()
            .map_err(|e| format!("a setup's orientation cannot be read: {e}"))?,
    };
    if o == Orientation::default() {
        return Ok(transform);
    }
    let t: Transform = match &transform {
        None => Transform::default(),
        Some(v) => v
            .clone()
            .try_into()
            .map_err(|e| format!("a model's transform cannot be read: {e}"))?,
    };
    let turned = t.turned(o);
    toml::Value::try_from(turned)
        .map(Some)
        .map_err(|e| format!("a fixture's transform cannot be written: {e}"))
}

/// The name a table gives itself.
fn named(t: &toml::Table) -> Option<&str> {
    t.get("name").and_then(toml::Value::as_str)
}

/// The model a part or a sheet's part names.
fn named_model(t: &toml::Table) -> Option<&str> {
    t.get("model").and_then(toml::Value::as_str)
}

/// The names in a list of them, where `value` is one.
fn names_in(value: Option<&toml::Value>) -> Vec<String> {
    value
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

/// The tables of an array of tables, if `value` is one.
fn tables(value: Option<&toml::Value>) -> impl Iterator<Item = &toml::Table> {
    value
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table)
}

/// Take the array of tables `key` out of `file`: none where it has none.
fn take_list(file: &mut toml::Table, key: &str) -> Result<Vec<toml::Table>, String> {
    match file.remove(key) {
        None => Ok(Vec::new()),
        Some(toml::Value::Array(a)) => a
            .into_iter()
            .map(|v| match v {
                toml::Value::Table(t) => Ok(t),
                _ => Err(format!("a `{key}` is not a table")),
            })
            .collect(),
        Some(_) => Err(format!("`{key}` is not a list of tables")),
    }
}

/// Put `list` into `file` as the array of tables `key`, where it has any.
fn put_list(file: &mut toml::Table, key: &str, list: Vec<toml::Table>) {
    if !list.is_empty() {
        file.insert(
            key.into(),
            toml::Value::Array(list.into_iter().map(toml::Value::Table).collect()),
        );
    }
}

/// Format 4 to 5: a scallop that leaves its `direction` out climbs
/// ([decision 0096]), where it cut both ways. Every scallop operation that
/// leaves it out is given `direction = "both-ways"`, so it cuts as it did;
/// one that says it is left as it is, and no other strategy is touched.
///
/// [decision 0096]: ../../../docs/decisions/0096-scallop-climbs-unless-asked.md
fn scallop_cut_both_ways(file: &mut toml::Table, _: &mut Vec<String>) -> Result<(), String> {
    for op in operations_mut(file) {
        if op.get("strategy").and_then(toml::Value::as_str) == Some("scallop") {
            keep_default(op, &["direction"], "both-ways".into())?;
        }
    }
    Ok(())
}

/// Format 5 to 6: tabs are a layout's, no longer an operation's
/// ([decision 0120]). In format 5 a profile's `passes.tabs` left tabs on the
/// loops it cut deepest, measured from its floor, and any other operation's
/// did nothing. In format 6 a layout's `tabs` hold every part of it round
/// its outline, from the stock's bottom, for every operation.
///
/// Each profile's tabs go to every layout its setup holds, the first
/// profile's where several ask for tabs, and are taken off the operation;
/// any other operation's are dropped. An inside profile's tabs held what it
/// cut out of a hole or window, so they are given `openings = true`, which
/// keeps tabs round the holes and windows through a part. Where they land cannot be where they
/// were, which was worked out from the profile's passes: so a program with
/// tabs changes, and a note says so for each layout given tabs, and for
/// each operation whose tabs are dropped or not taken. A layout keeps no
/// formula for its tabs, so those of an operation's are dropped, and a note
/// says that too.
///
/// [decision 0120]: ../../../docs/decisions/0120-tabs-on-the-layout.md
fn tabs_to_layouts(file: &mut toml::Table, notes: &mut Vec<String>) -> Result<(), String> {
    // Each layout named, with the tabs a profile of a setup that holds it
    // asked for, and the profile's name, in the setups' order.
    let mut moved: Vec<(String, toml::Value, String)> = Vec::new();
    for setup in setups_mut(file) {
        let layouts: Vec<String> = tables(setup.get("place"))
            .filter_map(|p| p.get("layout").and_then(toml::Value::as_str))
            .map(str::to_owned)
            .collect();
        for op in tables_mut(setup.get_mut("operation")) {
            let name = named(op).unwrap_or("an operation").to_owned();
            let profile = op.get("strategy").and_then(toml::Value::as_str) == Some("profile");
            let inside = op.get("side").and_then(toml::Value::as_str) == Some("inside");
            // Of tabs turned off too: there is no such setting to work out.
            let formulas = drop_formulas(op, "passes.tabs");
            let Some(passes) = op.get_mut("passes") else {
                continue;
            };
            let passes = passes
                .as_table_mut()
                .ok_or_else(|| format!("operation '{name}'s `passes` is not a table"))?;
            let Some(mut tabs) = passes.remove("tabs") else {
                continue;
            };
            if inside && let Some(t) = tabs.as_table_mut() {
                t.insert("openings".into(), true.into());
            }
            if !profile {
                notes.push(format!(
                    "Operation '{name}' asked for tabs, which only a profile made: they are \
                     dropped."
                ));
                continue;
            }
            if formulas {
                notes.push(format!(
                    "The formulas of operation '{name}'s tabs are dropped: a layout's tabs \
                     keep none, and have what they last came to."
                ));
            }
            for layout in &layouts {
                moved.push((layout.clone(), tabs.clone(), name.clone()));
            }
        }
    }
    for layout in tables_mut(file.get_mut("layout")) {
        let Some(name) = named(layout).map(str::to_owned) else {
            continue;
        };
        let mut asked = moved.iter().filter(|(l, _, _)| *l == name);
        let Some((_, tabs, op)) = asked.next() else {
            continue;
        };
        layout.insert("tabs".into(), tabs.clone());
        notes.push(format!(
            "The tabs operation '{op}' asked for now hold every part of layout '{name}' for \
             every operation, round each part's outline and from the stock's bottom: its \
             program changes."
        ));
        for (_, other, op) in asked {
            if other != tabs {
                notes.push(format!(
                    "Layout '{name}' takes the first tabs asked for: operation '{op}'s are \
                     dropped."
                ));
            }
        }
    }
    Ok(())
}

/// Format 6 to 7: a tool has no number of its own ([decision 0132]).
///
/// A format-6 tool said the number it was posted under. What number a cutter
/// is loaded as is its machine's to say, so each is dropped, and the tools
/// are numbered as [`super::Job::tool_numbers_on`] has it. The numbers typed
/// for a job on a machine (`tool_numbers`) are kept.
///
/// [decision 0132]: ../../../docs/decisions/0132-tool-numbers-are-the-machines.md
fn tools_lose_their_numbers(file: &mut toml::Table, notes: &mut Vec<String>) -> Result<(), String> {
    let tools = file.get_mut("tools").and_then(toml::Value::as_table_mut);
    let mut had = false;
    for tool in tools.into_iter().flat_map(|t| t.iter_mut().map(|(_, v)| v)) {
        had |= tool
            .as_table_mut()
            .is_some_and(|t| t.remove("number").is_some());
    }
    if had {
        notes.push(
            "A tool has no number of its own any more, so the numbers its tools had are not \
             used: each has the number its machine's tool table gives it, or one above \
             the highest number in use."
                .into(),
        );
    }
    Ok(())
}

/// Format 7 to 8: each `[[output]]` and the machine it named are one
/// `[[machine]]`, what it is under `spec`, and each `[[output.setup]]` is one of
/// its programs, which says the folder its files go into ([decision 0136]).
///
/// A second `[[output]]` on a machine is on a copy of it, `router (2)`, so that
/// each posts what it posted. A machine no `[[output]]` named cut nothing, and is
/// left out.
///
/// [decision 0136]: ../../../docs/decisions/0136-machines-and-their-programs.md
fn outputs_to_machines(file: &mut toml::Table, _: &mut Vec<String>) -> Result<(), String> {
    let specs = file.remove("machines");
    let specs = specs.as_ref().and_then(toml::Value::as_table);
    let mut machines: Vec<toml::Value> = Vec::new();
    let mut named: BTreeSet<String> = BTreeSet::new();
    let mut outputs = file.remove("output");
    for output in tables_mut(outputs.as_mut()) {
        let on = match output.remove("machine") {
            Some(toml::Value::String(on)) => on,
            _ => return Err("an NC program names no machine".into()),
        };
        let spec = specs.and_then(|s| s.get(&on)).ok_or_else(|| {
            format!("an NC program is on machine '{on}', which is not in the job")
        })?;
        let mut name = on.clone();
        let mut k = 2;
        while !named.insert(name.clone()) {
            name = format!("{on} ({k})");
            k += 1;
        }
        let folder = output.remove("folder");
        let mut machine = toml::Table::new();
        machine.insert("name".into(), name.into());
        for key in ["files", "auto"] {
            if let Some(v) = output.remove(key) {
                machine.insert(key.into(), v);
            }
        }
        machine.insert("spec".into(), spec.clone());
        let mut programs = output.remove("setup");
        for program in tables_mut(programs.as_mut()) {
            if let Some(setup) = program.remove("name") {
                program.insert("setup".into(), setup);
            }
            if let Some(folder) = &folder {
                program.insert("folder".into(), folder.clone());
            }
        }
        if let Some(programs) = programs {
            machine.insert("program".into(), programs);
        }
        machines.push(machine.into());
    }
    if !machines.is_empty() {
        file.insert("machine".into(), machines.into());
    }
    Ok(())
}

/// Format 8 to 9: a machine no longer says a `description`, or in `spindle` what
/// its spindle takes a tool in ([decision 0136]). Both were notes for the person
/// that decided nothing cut or posted, so each is dropped.
///
/// [decision 0136]: ../../../docs/decisions/0136-machines-and-their-programs.md
fn machines_lose_their_notes(file: &mut toml::Table, _: &mut Vec<String>) -> Result<(), String> {
    for machine in tables_mut(file.get_mut("machine")) {
        if let Some(spec) = machine.get_mut("spec").and_then(toml::Value::as_table_mut) {
            drop_notes(spec);
        }
    }
    Ok(())
}

/// Take off the notes for the person that `machine`, a machine's own table, had
/// before format 9: in a job file, and in a machine library, which says no format.
pub fn drop_notes(machine: &mut toml::Table) {
    for key in ["description", "spindle"] {
        machine.remove(key);
    }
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
/// than this build; puts the steps' notes in `notes`. A file whose version is
/// not a whole number is left for reading it as a job to refuse.
pub fn migrate(file: &mut toml::Table, notes: &mut Vec<String>) -> Result<Option<u32>, JobError> {
    migrate_by(file, &FORMATS, notes)
}

/// [`migrate`] with `formats` for the ones this build reads: for a test that
/// drives a made-up old format through a made-up step.
pub fn migrate_by(
    file: &mut toml::Table,
    formats: &Formats<'_>,
    notes: &mut Vec<String>,
) -> Result<Option<u32>, JobError> {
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
        step(file, notes).map_err(|why| JobError::Migration {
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
    fn one_to_two(file: &mut toml::Table, _: &mut Vec<String>) -> Result<(), String> {
        if let Some(tol) = file.remove("tol") {
            file.insert("tolerance".into(), tol);
        }
        for op in operations_mut(file) {
            keep_default(op, &["linking", "ramp_angle"], 2.0.into())?;
        }
        Ok(())
    }

    /// A made-up format 2 to 3, which says it was there.
    fn two_to_three(file: &mut toml::Table, _: &mut Vec<String>) -> Result<(), String> {
        file.insert("three".into(), true.into());
        Ok(())
    }

    fn refuses(_: &mut toml::Table, _: &mut Vec<String>) -> Result<(), String> {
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
        assert_eq!(migrate_by(&mut f, &MADE_UP, &mut Vec::new()), Ok(Some(1)));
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
        assert_eq!(migrate_by(&mut f, &MADE_UP, &mut Vec::new()), Ok(Some(2)));
        assert_eq!(f["version"].as_integer(), Some(3));
        assert!(f.contains_key("tol"), "the first step is not run again");
    }

    /// A file of the newest format is left as it is, and said to be.
    #[test]
    fn the_newest_format_is_left_alone() {
        let mut f = file("version = 3\ntol = 0.02\n");
        let before = f.clone();
        assert_eq!(migrate_by(&mut f, &MADE_UP, &mut Vec::new()), Ok(None));
        assert_eq!(f, before);
    }

    /// A file newer than the build is refused, naming both formats; one
    /// older than the oldest, or a step that cannot read it, is refused too.
    #[test]
    fn what_cannot_be_read_is_refused() {
        let err = migrate_by(&mut file("version = 4\n"), &MADE_UP, &mut Vec::new()).unwrap_err();
        assert_eq!(err, JobError::NewerVersion { file: 4, build: 3 });
        let said = err.to_string();
        assert!(
            said.contains("format 4") && said.contains("format 3"),
            "{said}"
        );
        assert!(said.contains("newer camcraft"), "{said}");
        assert_eq!(
            migrate_by(&mut file("version = 0\n"), &MADE_UP, &mut Vec::new()),
            Err(JobError::UnsupportedVersion(0))
        );
        let failing = Formats {
            oldest: 1,
            steps: &[one_to_two, refuses],
        };
        assert_eq!(
            migrate_by(&mut file(OLD), &failing, &mut Vec::new()),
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
        assert_eq!(migrate(&mut f, &mut Vec::new()), Ok(None));
        assert_eq!(
            migrate(
                &mut file(&format!("version = {}\n", JOB_VERSION + 1)),
                &mut Vec::new()
            ),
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
        assert_eq!(migrate(&mut f, &mut Vec::new()), Ok(Some(2)));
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
        assert_eq!(migrate(&mut f, &mut Vec::new()), Ok(None));
        assert!(operations_mut(&mut f).all(|op| {
            op["passes"]
                .as_table()
                .is_some_and(|p| p.contains_key("finishing"))
        }));
    }

    /// The formulas of the finishing passes format 2 did not read go with them,
    /// and those of a format-5 operation's tabs with the tabs, on or off: one
    /// left would put the finishing passes back, or stop the setup for a
    /// setting there is not. Every other formula stays.
    #[test]
    fn a_dropped_table_takes_its_formulas_with_it() {
        for (format, table, setting, said) in [
            (2, "finishing = { count = 1 }", "finishing.count", false),
            (5, "tabs = { width = 4.0 }", "tabs.width", true),
            (5, "stepdown = 3.0", "tabs.width", false),
        ] {
            let mut f = file(&format!(
                "version = {format}
[[setup]]
name = 'top'
[[setup.operation]]
name = 'a'
strategy = 'profile'
passes = {{ {table} }}
expressions = {{ 'passes.{setting}' = '1 + 1', 'passes.stepdown' = '1 + 2' }}
"
            ));
            let mut notes = Vec::new();
            migrate(&mut f, &mut notes).unwrap();
            let op = operations_mut(&mut f).next().unwrap();
            let left: Vec<&String> = op["expressions"].as_table().unwrap().keys().collect();
            assert_eq!(left, ["passes.stepdown"], "{table}");
            let noted = notes.iter().any(|n| n.contains("formulas"));
            assert_eq!(noted, said, "{notes:?}");
        }
    }

    /// A format-4 scallop that leaves its direction out cut both ways, and
    /// is read as saying so; one that says its direction keeps it, and no
    /// other strategy is given one. In a file of format 5 a scallop that
    /// leaves it out climbs.
    #[test]
    fn a_format_four_scallop_still_cuts_both_ways() {
        use crate::{CutDirection, Operation};
        const OPS: &str = "[[setup]]
name = \"top\"
            [[setup.operation]]
name = \"unsaid\"
strategy = \"scallop\"
            [[setup.operation]]
name = \"said\"
strategy = \"scallop\"
direction = \"conventional\"
            [[setup.operation]]
name = \"contour\"
strategy = \"contour\"
            [[setup.operation]]
name = \"pencil\"
strategy = \"pencil\"
";
        let directions = |f: &mut toml::Table| -> Vec<(Option<String>, Option<CutDirection>)> {
            operations_mut(f)
                .map(|op| {
                    let said = op.get("direction").and_then(toml::Value::as_str);
                    let read: Operation = toml::Value::Table(op.clone()).try_into().unwrap();
                    (said.map(str::to_string), read.strategy.direction())
                })
                .collect()
        };
        let mut f = file(&format!("version = 4\n{OPS}"));
        assert_eq!(migrate(&mut f, &mut Vec::new()), Ok(Some(4)));
        assert_eq!(f["version"].as_integer(), Some(i64::from(JOB_VERSION)));
        assert_eq!(
            directions(&mut f),
            [
                (Some("both-ways".into()), Some(CutDirection::BothWays)),
                (
                    Some("conventional".into()),
                    Some(CutDirection::Conventional)
                ),
                (None, Some(CutDirection::Climb)),
                (None, Some(CutDirection::BothWays)),
            ]
        );

        let mut f = file(&format!("version = 5\n{OPS}"));
        assert!(migrate(&mut f, &mut Vec::new()).is_ok());
        assert_eq!(
            directions(&mut f),
            [
                (None, Some(CutDirection::Climb)),
                (
                    Some("conventional".into()),
                    Some(CutDirection::Conventional)
                ),
                (None, Some(CutDirection::Climb)),
                (None, Some(CutDirection::BothWays)),
            ]
        );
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
        assert_eq!(migrate_by(&mut f, &TO_TWO, &mut Vec::new()), Ok(Some(1)));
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
        // it: the posts on the machines, by the next step, and its setups
        // each holding a layout, by the one after.
        posts_to_machines(&mut f).unwrap();
        to_layouts(&mut f, &mut Vec::new()).unwrap();
        outputs_to_machines(&mut f, &mut Vec::new()).unwrap();
        f.insert("version".into(), i64::from(JOB_VERSION).into());
        let job: crate::Job = toml::Value::Table(f).try_into().unwrap();
        job.check_machines().unwrap();
        assert_eq!(job.machines.len(), 4);
        assert_eq!(job.machines[0].programs[0].wcs, 55);
        assert_eq!(job.machines[0].programs[0].file_name(), "top");
        assert_eq!(job.machines[1].files, crate::Files::PerSetup);
        assert_eq!(job.machines[1].programs[0].wcs, 54);
        let posts: Vec<&str> = job.machines.iter().map(|m| m.spec.post.as_str()).collect();
        assert_eq!(posts, ["masso", "masso", "masso", "machines/my-mill.toml"]);

        // A job with no setups has no NC programs; one that is not text is
        // refused.
        let mut f = file("version = 1\ntolerance = 0.02\n");
        assert_eq!(migrate(&mut f, &mut Vec::new()), Ok(Some(1)));
        assert!(!f.contains_key("output"));
        let mut f = file("version = 1\n[[setup]]\nname = \"s\"\npost = 3\n");
        assert!(matches!(
            migrate(&mut f, &mut Vec::new()),
            Err(JobError::Migration { from: 1, at: 1, .. })
        ));
    }

    /// The first step alone: a file of format 1 read as format 2.
    const TO_TWO: Formats<'static> = Formats {
        oldest: 1,
        steps: &[setups_to_nc_programs],
    };

    /// `f` read as format 7, the last whose NC programs named their machines.
    fn to_seven(f: &mut toml::Table) -> Result<Option<u32>, JobError> {
        let formats = Formats {
            oldest: 1,
            steps: &STEPS[..6],
        };
        migrate_by(f, &formats, &mut Vec::new())
    }

    /// Each NC program's machine, and what that machine is in the file, of a
    /// file read as format 7.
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
        assert_eq!(to_seven(&mut f), Ok(Some(2)));
        assert_eq!(f["version"].as_integer(), Some(7));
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
        migrate(&mut f, &mut Vec::new()).unwrap();
        let job: crate::Job = toml::Value::Table(f).try_into().unwrap();
        job.check_machines().unwrap();
        let posts: Vec<&str> = job.machines.iter().map(|m| m.spec.post.as_str()).collect();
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
        assert!(job.spec("masso 2").unwrap().says_only_its_post());
        assert!(job.spec("my-mill").unwrap().says_only_its_post());
        assert!(job.spec("masso").is_none(), "no NC program was on it");
    }

    /// A format-8 machine's description and what its spindle takes a tool in are
    /// dropped, and nothing else: its tools keep their own keys of those names.
    #[test]
    fn format_eight_machines_lose_their_notes() {
        let mut f = file(
            "version = 8\n\
             [[machine]]\nname = \"router\"\n\
             [machine.spec]\ndescription = \"4 by 4 ft\"\nspindle = \"ER20\"\n\
             [machine.spec.tool_table.3]\nname = \"flat\"\n\
             description = \"1/4 upcut\"\nspindle = \"counter-clockwise\"\n\
             shape = { kind = \"flat\", diameter = 6.35 }\n\
             [[machine]]\nname = \"bare\"\n",
        );
        let mut expected = f.clone();
        expected.insert("version".into(), 9.into());
        let spec = expected["machine"][0]["spec"].as_table_mut().unwrap();
        spec.remove("description");
        spec.remove("spindle");
        let mut notes = Vec::new();
        assert_eq!(migrate(&mut f, &mut notes), Ok(Some(8)));
        assert_eq!(f, expected);
        assert!(notes.is_empty());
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
        to_seven(&mut f).unwrap();
        let named = machines_named(&f);
        let ids: Vec<(&str, Option<&str>)> = named
            .iter()
            .map(|(_, m, t)| (m.as_str(), t.get("id").and_then(toml::Value::as_str)))
            .collect();
        assert_eq!(ids, [("router", None), ("router (masso)", Some("r1"))]);
        migrate(&mut f, &mut Vec::new()).unwrap();
        let job: crate::Job = toml::Value::Table(f).try_into().unwrap();
        job.check_machines().unwrap();
    }

    /// An NC program naming a machine the job does not have is refused, never
    /// given one.
    #[test]
    fn a_machine_not_there_is_refused() {
        let mut f = file("version = 2\n[[output]]\nname = \"a\"\nmachine = \"gone\"\n");
        let err = migrate(&mut f, &mut Vec::new()).unwrap_err();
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

    /// Format 5 to 6: a profile's tabs go to the layout its setup holds, the
    /// first profile's where two ask, and come off every operation; another
    /// strategy's, which did nothing, are dropped; each said in a note. A
    /// layout no setup with tabs holds is given none.
    #[test]
    fn a_format_five_profiles_tabs_go_to_its_layout() {
        let mut f = file(
            r#"version = 5
[[layout]]
name = "board"

[[layout]]
name = "other"

[[setup]]
name = "top"

[[setup.place]]
layout = "board"

[[setup.operation]]
name = "rough"
strategy = "adaptive"
passes = { tabs = { width = 3.0, height = 1.0, spacing = 50.0 } }

[[setup.operation]]
name = "cutout"
strategy = "profile"
passes = { stepdown = 3.0, tabs = { width = 4.0, height = 2.0, spacing = 40.0 } }

[[setup.operation]]
name = "again"
strategy = "profile"
passes = { tabs = { width = 5.0, height = 2.0, spacing = 40.0 } }
"#,
        );
        let mut notes = Vec::new();
        assert_eq!(migrate(&mut f, &mut notes), Ok(Some(5)));
        let layouts: Vec<super::super::Layout> = f["layout"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.clone().try_into().unwrap())
            .collect();
        assert_eq!(
            layouts[0].tabs,
            Some(super::super::Tabs {
                width: 4.0,
                height: 2.0,
                spacing: 40.0,
                ..Default::default()
            })
        );
        assert_eq!(layouts[1].tabs, None);
        // An inside profile's tabs keep holding what it cuts out of a hole.
        let mut f2 = file(
            "version = 5\n[[layout]]\nname = \"board\"\n[[setup]]\nname = \"top\"\n\
             [[setup.place]]\nlayout = \"board\"\n[[setup.operation]]\nname = \"window\"\n\
             strategy = \"profile\"\nside = \"inside\"\n\
             passes = { tabs = { width = 4.0, height = 2.0, spacing = 40.0 } }\n",
        );
        assert_eq!(migrate(&mut f2, &mut Vec::new()), Ok(Some(5)));
        let inside: super::super::Layout = f2["layout"][0].clone().try_into().unwrap();
        assert!(inside.tabs.is_some_and(|t| t.openings));
        assert!(!layouts[0].tabs.unwrap().openings);
        for op in operations_mut(&mut f) {
            let passes = op.get("passes").and_then(toml::Value::as_table).unwrap();
            assert!(!passes.contains_key("tabs"), "{op:?}");
        }
        assert_eq!(
            operations_mut(&mut f).nth(1).unwrap()["passes"]["stepdown"].as_float(),
            Some(3.0)
        );
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert!(notes[0].contains("'rough'") && notes[0].contains("dropped"));
        assert!(notes[1].contains("'cutout'") && notes[1].contains("'board'"));
        assert!(notes[2].contains("'again'") && notes[2].contains("dropped"));
    }
}
