//! Undo and redo: what each step is called, and where it changed.
//!
//! A step keeps the whole job as it was ([decision 0019]), so nothing an
//! edit touches can be missed. What it is called and where it is are worked
//! out from the two jobs, compared as job files setting by setting, the way
//! the panels tell a changed setting ([`camcraft_job::settings`]).
//!
//! [decision 0019]: ../../../../docs/decisions/0019-undo.md

use std::collections::BTreeMap;

use camcraft_job::settings::put;
use camcraft_job::{Job, JobMachine, Layout, Operation, Setup};
use serde::Serialize;
use serde::de::DeserializeOwned;
use toml::{Table, Value};

use super::Selection;

/// A job as it was before an edit, or after one undone, and the edit.
#[derive(Debug, Clone)]
pub struct Step {
    pub job: Job,
    pub change: Change,
}

/// An edit, as undoing it names it, and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// What it did, as the menu says it: "stepover of rough".
    pub what: String,
    /// Where it is, if it is in one place.
    pub at: Option<Place>,
}

/// Where an edit is: what to select to see it, and the setting, by its place
/// in an operation (`passes.stepover`), where it was one setting of one.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub selection: Selection,
    pub setting: Option<String>,
}

/// The edit that took the job from `before` to `after`.
pub fn change(before: &Job, after: &Job) -> Change {
    // A model, layout or stock added, removed or renamed is the edit: the
    // layouts, setups and stocks that name it change with it, as part of it.
    let models = named_list(
        "model",
        &names(&before.models, |m| &m.name),
        &names(&after.models, |m| &m.name),
        |name| Some(Selection::Model(name.to_string())),
    );
    let layouts = || {
        named_list(
            "layout",
            &names(&before.layouts, |l| &l.name),
            &names(&after.layouts, |l| &l.name),
            |name| Some(Selection::Layout(name.to_string())),
        )
    };
    let stocks = || {
        same_layouts(before, after).find_map(|(b, a)| {
            named_list(
                "stock",
                &names(&b.stocks, |s| &s.name),
                &names(&a.stocks, |s| &s.name),
                |name| Some(Selection::Stock(a.name.clone(), name.to_string())),
            )
        })
    };
    // A model laid in a layout or taken out of one, said with the layout, as
    // the same model may be laid in several: "add model bracket to layout
    // board".
    let parts = || {
        same_layouts(before, after).find_map(|(b, a)| {
            let (was, now) = (names(&b.parts, |p| &p.model), names(&a.parts, |p| &p.model));
            // One part added or taken out, which may be of a model the layout
            // holds besides: said by its model.
            let one = |long: &[&str], short: &[&str]| {
                if long.len() != short.len() + 1 {
                    return None;
                }
                let k = (long.iter().zip(short))
                    .position(|(l, s)| l != s)
                    .unwrap_or(short.len());
                (long.get(k + 1..) == short.get(k..)).then_some(k)
            };
            if let Some(k) = one(&now, &was) {
                return Some(Change {
                    what: format!("add model {} to layout {}", now.get(k)?, a.name),
                    at: Some(Place {
                        selection: Selection::Part(a.name.clone(), k),
                        setting: None,
                    }),
                });
            }
            if let Some(k) = one(&was, &now) {
                return Some(Change {
                    what: format!("remove model {} from layout {}", was.get(k)?, a.name),
                    at: None,
                });
            }
            let mut c = named_list("model", &was, &now, |name| {
                let (i, _) = a.parts_of(name).last()?;
                Some(Selection::Part(a.name.clone(), i))
            })?;
            let to = match c.what.split(' ').next() {
                Some("add") => "to",
                Some("delete") => "from",
                _ => "in",
            };
            // A model taken out of a layout stays in the job: it is removed
            // from the layout, not deleted.
            if let Some(rest) = c.what.strip_prefix("delete ") {
                c.what = format!("remove {rest}");
            }
            c.what = format!("{} {to} layout {}", c.what, a.name);
            Some(c)
        })
    };
    if let Some(c) = models.or_else(layouts).or_else(stocks).or_else(parts) {
        return c;
    }
    // A variable added, removed, renamed or given another number or formula
    // is the edit: the formulas renamed with it, and the settings worked out
    // from what it comes to, change with it, as part of it.
    if let Some(c) = variable_change(before, after) {
        return c;
    }
    // The job's unit: what the formulas' bare numbers then come to changes
    // with it.
    if before.unit != after.unit {
        return Change {
            what: "unit".into(),
            at: Some(Place {
                selection: Selection::Job,
                setting: None,
            }),
        };
    }
    let mut found: Vec<Change> = Vec::new();
    found.extend(named_list(
        "setup",
        &names(&before.setups, |s| &s.name),
        &names(&after.setups, |s| &s.name),
        |name| Some(Selection::Setup(name.to_string())),
    ));
    for (b, a) in before.setups.iter().zip(&after.setups) {
        if b.name == a.name {
            found.extend(setup_change(b, a));
        }
    }
    found.extend(named_list(
        "tool",
        &before.tools.keys().map(String::as_str).collect::<Vec<_>>(),
        &after.tools.keys().map(String::as_str).collect::<Vec<_>>(),
        |_| None,
    ));
    for (name, a) in &after.tools {
        if let Some(b) = before.tools.get(name) {
            found.extend(settings_change(b, a, &format!("tool {name}"), None, |_| {
                false
            }));
        }
    }
    // Any change to it, however small, is an edit.
    if before.tolerance.to_bits() != after.tolerance.to_bits() {
        found.push(Change {
            what: "tolerance".into(),
            at: Some(Place {
                selection: Selection::Job,
                setting: None,
            }),
        });
    }
    // The numbers a machine gives the job's tools, edited in its panel.
    for a in &after.machines {
        if before
            .spec(&a.name)
            .is_some_and(|b| b.tool_numbers != a.spec.tool_numbers)
        {
            found.push(Change {
                what: format!("tool numbers of machine {}", a.name),
                at: Some(Place {
                    selection: Selection::Machine(a.name.clone()),
                    setting: None,
                }),
            });
        }
    }
    // Models, parts and stocks edited in place, each by its setting: one
    // worked out from a formula is not what was edited.
    if found.is_empty() {
        for a in &after.models {
            if let Some(b) = before.models.iter().find(|m| m.name == a.name) {
                found.extend(settings_change(
                    b,
                    a,
                    &format!("model {}", a.name),
                    Some(Selection::Model(a.name.clone())),
                    |p| a.expressions.contains_key(p),
                ));
            }
        }
        for (bl, al) in same_layouts(before, after) {
            for (i, a) in al.parts.iter().enumerate() {
                if let Some(b) = bl.parts.get(i).filter(|b| b.model == a.model) {
                    let name = crate::document::part_name(al, i, &a.model);
                    found.extend(settings_change(
                        b,
                        a,
                        &format!("model {name} in layout {}", al.name),
                        Some(Selection::Part(al.name.clone(), i)),
                        |p| a.expressions.contains_key(p),
                    ));
                }
            }
            for a in &al.stocks {
                if let Some(b) = bl.stock(&a.name) {
                    found.extend(settings_change(
                        b,
                        a,
                        &format!("stock {}", a.name),
                        Some(Selection::Stock(al.name.clone(), a.name.clone())),
                        |p| a.expressions.contains_key(p),
                    ));
                }
            }
        }
    }
    // Its machines and their programs, where nothing else changed: a setup or
    // an operation renamed or removed changes them with it, as part of it.
    if found.is_empty() {
        found.extend(named_list(
            "machine",
            &names(&before.machines, |m| &m.name),
            &names(&after.machines, |m| &m.name),
            |name| Some(Selection::Machine(name.to_string())),
        ));
    }
    if found.is_empty() {
        for a in &after.machines {
            let Some(b) = before.machine(&a.name) else {
                continue;
            };
            // Which setups it cuts, then its own settings, then each program's.
            found.extend(named_list(
                &format!("program on {} of", a.name),
                &names(&b.programs, |p| &p.setup),
                &names(&a.programs, |p| &p.setup),
                |setup| Some(Selection::Program(a.name.clone(), setup.to_string())),
            ));
            let alone = |m: &JobMachine| JobMachine {
                programs: Vec::new(),
                ..m.clone()
            };
            found.extend(settings_change(
                &alone(b),
                &alone(a),
                &format!("machine {}", a.name),
                Some(Selection::Machine(a.name.clone())),
                |_| false,
            ));
            for p in &a.programs {
                if let Some(was) = b.program(&p.setup) {
                    found.extend(settings_change(
                        was,
                        p,
                        &format!("program for {} on {}", p.setup, a.name),
                        Some(Selection::Program(a.name.clone(), p.setup.clone())),
                        |path| path.starts_with("posted"),
                    ));
                }
            }
        }
    }
    match found.len() {
        0 => Change {
            what: "edit".into(),
            at: None,
        },
        1 => found.swap_remove(0),
        _ => Change {
            what: "several edits".into(),
            at: None,
        },
    }
}

fn names<T>(items: &[T], name: impl Fn(&T) -> &String) -> Vec<&str> {
    items.iter().map(|i| name(i).as_str()).collect()
}

/// Each layout of `after` with the one of `before` of its name.
fn same_layouts<'a>(
    before: &'a Job,
    after: &'a Job,
) -> impl Iterator<Item = (&'a Layout, &'a Layout)> {
    after
        .layouts
        .iter()
        .filter_map(|a| Some((before.layout(&a.name)?, a)))
}

/// A list of named things added to, taken from, renamed in or reordered:
/// `kind` names them, and `place` says where one is to be seen.
fn named_list(
    kind: &str,
    before: &[&str],
    after: &[&str],
    place: impl Fn(&str) -> Option<Selection>,
) -> Option<Change> {
    let at = |name: &str| {
        place(name).map(|selection| Place {
            selection,
            setting: None,
        })
    };
    let added: Vec<&str> = after
        .iter()
        .copied()
        .filter(|n| !before.contains(n))
        .collect();
    let gone: Vec<&str> = before
        .iter()
        .copied()
        .filter(|n| !after.contains(n))
        .collect();
    match (added.as_slice(), gone.as_slice()) {
        ([], []) if before == after => None,
        ([], []) => Some(Change {
            what: format!("reorder {kind}s"),
            at: None,
        }),
        ([new], [old]) if before.len() == after.len() => Some(Change {
            what: format!("rename {kind} {old} to {new}"),
            at: at(new),
        }),
        ([new], []) => Some(Change {
            what: format!("add {kind} {new}"),
            at: at(new),
        }),
        ([], [old]) => Some(Change {
            what: format!("delete {kind} {old}"),
            at: None,
        }),
        _ => Some(Change {
            what: format!("change {kind}s"),
            at: None,
        }),
    }
}

/// What changed in setup `b`, now `a`: its operations, or its own settings.
fn setup_change(b: &Setup, a: &Setup) -> Vec<Change> {
    let setup = &a.name;
    let mut found = Vec::new();
    found.extend(named_list(
        "operation",
        &names(&b.operations, |o| &o.name),
        &names(&a.operations, |o| &o.name),
        |name| {
            let i = a.operations.iter().position(|o| o.name == name)?;
            Some(Selection::Operation(setup.clone(), i))
        },
    ));
    for (i, op) in a.operations.iter().enumerate() {
        if let Some(was) = b.operations.iter().find(|o| o.name == op.name) {
            found.extend(operation_change(was, op, setup, i));
        }
    }
    found.extend(fixtures_change(b, a));
    let own = |s: &Setup| Setup {
        operations: Vec::new(),
        fixtures: Vec::new(),
        ..s.clone()
    };
    found.extend(settings_change(
        &own(b),
        &own(a),
        &format!("setup {setup}"),
        Some(Selection::Setup(setup.clone())),
        |p| a.expressions.contains_key(p),
    ));
    found
}

/// What changed in setup `b`'s fixtures, now `a`'s: one added, removed or
/// renamed, said with the setup ("add fixture clamp to setup top"), or one
/// setting of one ("clearance of fixture clamp of setup top").
fn fixtures_change(b: &Setup, a: &Setup) -> Vec<Change> {
    let setup = &a.name;
    let at = Some(Selection::Setup(setup.clone()));
    let mut found = Vec::new();
    if let Some(mut c) = named_list(
        "fixture",
        &names(&b.fixtures, |f| &f.name),
        &names(&a.fixtures, |f| &f.name),
        |_| at.clone(),
    ) {
        let with = if c.what.starts_with("add ") {
            "to"
        } else {
            "of"
        };
        c.what = format!("{} {with} setup {setup}", c.what);
        found.push(c);
    }
    for f in &a.fixtures {
        if let Some(was) = b.fixtures.iter().find(|w| w.name == f.name) {
            found.extend(settings_change(
                was,
                f,
                &format!("fixture {} of setup {setup}", f.name),
                at.clone(),
                |_| false,
            ));
        }
    }
    found
}

/// What changed in the job's variables: one added, removed or renamed, or
/// one given another number or formula. `None` where they are as they were.
fn variable_change(before: &Job, after: &Job) -> Option<Change> {
    if before.variables == after.variables {
        return None;
    }
    let was: Vec<&str> = before.variables.keys().map(String::as_str).collect();
    let now: Vec<&str> = after.variables.keys().map(String::as_str).collect();
    if let Some(c) = named_list("variable", &was, &now, |name| {
        Some(Selection::Variable(name.to_string()))
    }) {
        return Some(c);
    }
    let changed: Vec<&String> = after
        .variables
        .iter()
        .filter(|(name, v)| before.variables.get(*name) != Some(*v))
        .map(|(name, _)| name)
        .collect();
    Some(match changed.as_slice() {
        [one] => Change {
            what: format!("variable {one}"),
            at: Some(Place {
                selection: Selection::Variable((*one).clone()),
                setting: None,
            }),
        },
        _ => Change {
            what: "edit variables".into(),
            at: Some(Place {
                selection: Selection::Variables,
                setting: None,
            }),
        },
    })
}

/// What changed in operation `b`, now `a`, the `i`th of `setup`. A setting
/// worked out from an expression is not what was edited: the expression, or
/// what it reads, was.
fn operation_change(b: &Operation, a: &Operation, setup: &str, i: usize) -> Option<Change> {
    let worked_out = |path: &str| a.expressions.contains_key(path);
    settings_change(
        b,
        a,
        &a.name,
        Some(Selection::Operation(setup.to_string(), i)),
        worked_out,
    )
}

/// What changed between `b` and `a`, `owner` naming them: the one setting,
/// as "stepover of rough", or "edit rough" for several. `selection` shows
/// them; `skip` leaves out settings that changed only because others did.
fn settings_change<T: Serialize + DeserializeOwned>(
    b: &T,
    a: &T,
    owner: &str,
    selection: Option<Selection>,
    skip: impl Fn(&str) -> bool,
) -> Option<Change> {
    let (before, after) = (leaves_of(b), leaves_of(a));
    // A setting written on one side only is changed unless it is that side's
    // default, written only because another beside it in its section changed.
    let changed = |path: &str| match (before.get(path), after.get(path)) {
        (Some(x), Some(y)) => x != y,
        (Some(x), None) => !is_default::<T>(a, path, x),
        (None, Some(y)) => !is_default::<T>(b, path, y),
        (None, None) => false,
    };
    let mut paths: Vec<&String> = before
        .keys()
        .chain(after.keys())
        .filter(|p| changed(p) && !skip(p))
        .collect();
    paths.sort();
    paths.dedup();
    let place = |setting: Option<String>| {
        selection
            .clone()
            .map(|selection| Place { selection, setting })
    };
    match paths.as_slice() {
        [] => None,
        [one] => {
            // An expression is named for its setting.
            let (setting, how) = match one.strip_prefix("expressions.") {
                Some(setting) => (setting, "expression for "),
                None => (one.as_str(), ""),
            };
            Some(Change {
                what: format!("{how}{} of {owner}", label(setting)),
                at: place(Some(setting.to_string())),
            })
        }
        _ => Some(Change {
            what: format!("edit {owner}"),
            at: place(None),
        }),
    }
}

/// Whether `value`, put at `path` in `other`, is a default there, written by
/// no job file: `other` with it reads back without it.
fn is_default<T: Serialize + DeserializeOwned>(other: &T, path: &str, value: &Value) -> bool {
    let Ok(mut table) = Table::try_from(other) else {
        return false;
    };
    put(&mut table, path, Some(value.clone()));
    Value::Table(table)
        .try_into::<T>()
        .is_ok_and(|back| !leaves_of(&back).contains_key(path))
}

/// A setting's place as words: its last name, or its last two where the
/// last is one part of a pair or a place in a list (`stock_to_leave.radial`,
/// `size.0`).
fn label(path: &str) -> String {
    let mut parts = path.rsplit('.');
    let last = parts.next().unwrap_or(path);
    let part_of = last.parse::<usize>().is_ok() || matches!(last, "radial" | "axial");
    let words = match parts.next().filter(|_| part_of) {
        Some(parent) => format!("{parent} {last}"),
        None => last.to_string(),
    };
    words.replace('_', " ")
}

/// Every setting of `value` as a job file has it, by its place: what is
/// compared. Keys of `expressions` are settings' places themselves, so they
/// stay whole after it (`expressions.passes.stepover`).
pub(super) fn leaves_of<T: Serialize + ?Sized>(value: &T) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    match Value::try_from(value) {
        Ok(Value::Table(t)) => leaves(&t, "", &mut out),
        Ok(Value::Array(list)) => {
            for (i, v) in list.iter().enumerate() {
                leaf(&i.to_string(), v, &mut out);
            }
        }
        Ok(v) => {
            out.insert(String::new(), v);
        }
        Err(_) => {}
    }
    out
}

fn leaves(table: &Table, prefix: &str, out: &mut BTreeMap<String, Value>) {
    for (key, value) in table {
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        if key == "expressions"
            && let Value::Table(t) = value
        {
            for (setting, text) in t {
                out.insert(format!("{path}.{setting}"), text.clone());
            }
            continue;
        }
        leaf(&path, value, out);
    }
}

fn leaf(path: &str, value: &Value, out: &mut BTreeMap<String, Value>) {
    match value {
        Value::Table(t) => leaves(t, path, out),
        Value::Array(list) if list.iter().all(Value::is_table) => {
            for (i, v) in list.iter().enumerate() {
                leaf(&format!("{path}.{i}"), v, out);
            }
        }
        v => {
            out.insert(path.to_string(), v.clone());
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use camcraft_job::{StrategySpec, ToolSpec};

    fn job() -> Job {
        let mut job = Job::default();
        let mut setup = Setup::new("top");
        let mut rough = Operation::new("rough", StrategySpec::named("adaptive").unwrap());
        rough.tool = Some("t".into());
        setup.operations.push(rough);
        job.setups.push(setup);
        job.tools.insert(
            "t".into(),
            ToolSpec {
                diameter: 6.0,
                ..ToolSpec::default()
            },
        );
        job
    }

    /// One setting is named for itself and its operation, and shown there;
    /// several are an edit of the operation.
    #[test]
    fn a_setting_is_named_and_placed() {
        let before = job();
        let mut after = before.clone();
        after.setups[0].operations[0].linking.ramp_angle = 4.0;
        let c = change(&before, &after);
        assert_eq!(c.what, "ramp angle of rough");
        assert_eq!(
            c.at,
            Some(Place {
                selection: Selection::Operation("top".into(), 0),
                setting: Some("linking.ramp_angle".into()),
            })
        );
        after.setups[0].operations[0].passes.stock_to_leave.radial = 0.2;
        assert_eq!(change(&before, &after).what, "edit rough");
        let mut leave = before.clone();
        leave.setups[0].operations[0].passes.stock_to_leave.radial = 0.2;
        assert_eq!(
            change(&before, &leave).what,
            "stock to leave radial of rough"
        );
    }

    /// A tool's edit is named for the tool, not for the settings its
    /// operations' expressions worked out from it.
    #[test]
    fn what_an_expression_worked_out_is_not_the_edit() {
        let before = job();
        let mut after = before.clone();
        after.tools.get_mut("t").unwrap().diameter = 10.0;
        after.setups[0].operations[0].passes.stepover = 4.0;
        assert_eq!(change(&before, &after).what, "diameter of tool t");
        let mut expr = before.clone();
        expr.setups[0].operations[0]
            .expressions
            .insert("passes.stepover".into(), "tool_diameter * 0.2".into());
        expr.setups[0].operations[0].passes.stepover = 1.2;
        assert_eq!(
            change(&before, &expr).what,
            "expression for stepover of rough"
        );
    }

    /// Things added, deleted, renamed and reordered are named so.
    #[test]
    fn lists_are_added_to_deleted_from_renamed_and_reordered() {
        let before = job();
        let mut added = before.clone();
        added.setups[0].operations.push(Operation::new(
            "finish",
            StrategySpec::named("scallop").unwrap(),
        ));
        let c = change(&before, &added);
        assert_eq!(c.what, "add operation finish");
        assert_eq!(
            c.at.map(|p| p.selection),
            Some(Selection::Operation("top".into(), 1))
        );
        assert_eq!(change(&added, &before).what, "delete operation finish");
        let mut swapped = added.clone();
        swapped.setups[0].operations.swap(0, 1);
        assert_eq!(change(&added, &swapped).what, "reorder operations");
        let mut renamed = before.clone();
        renamed.setups[0].name = "front".into();
        assert_eq!(change(&before, &renamed).what, "rename setup top to front");
        let mut tighter = before.clone();
        tighter.tolerance = 0.01;
        assert_eq!(change(&before, &tighter).what, "tolerance");
    }

    /// A model removed, with the layouts, setups and stocks that named it,
    /// is one edit named for it, not several: they change with it. A stock,
    /// a layout and a part are named for themselves, and a part's setting
    /// for the part, shown where it is.
    #[test]
    fn a_model_removed_is_named_for_itself() {
        use camcraft_job::{Layout, LayoutPart, LayoutPlace, ModelDef, StockDef, StockSpec};
        let mut before = job();
        before.models.push(ModelDef {
            expressions: Default::default(),
            box_size: None,
            shape: None,
            body: None,
            name: "part".into(),
            path: "part.step".into(),
            units: None,
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        });
        let mut layout = Layout::new("bed");
        layout.parts.push(LayoutPart::of("part"));
        layout.stocks.push(StockDef {
            expressions: Default::default(),
            name: "block".into(),
            material: None,
            spec: StockSpec::AroundModels {
                models: vec!["part".into()],
                margin: [2.0; 3],
                below: 0.0,
            },
        });
        before.layouts.push(layout);
        before.setups[0].places = vec![LayoutPlace::of("bed")];
        before.setups[0].models = vec!["part".into()];
        let mut after = before.clone();
        after.remove_model("part").unwrap();
        assert_ne!(before.setups, after.setups, "a setup named it");
        assert_ne!(
            before.layouts, after.layouts,
            "a layout and a stock named it"
        );
        assert_eq!(change(&before, &after).what, "delete model part");
        let mut no_stock = before.clone();
        no_stock.remove_stock("bed", "block").unwrap();
        assert_eq!(change(&before, &no_stock).what, "delete stock block");
        let mut renamed_layout = before.clone();
        renamed_layout.layouts[0].name = "table".into();
        renamed_layout.setups[0].places[0].layout = "table".into();
        let c = change(&before, &renamed_layout);
        assert_eq!(c.what, "rename layout bed to table");
        assert_eq!(
            c.at.map(|p| p.selection),
            Some(Selection::Layout("table".into()))
        );
        let mut moved = before.clone();
        moved.layouts[0].parts[0].transform.position[0] = 5.0;
        let c = change(&before, &moved);
        assert!(
            c.what.ends_with(" of model part in layout bed"),
            "{}",
            c.what
        );
        assert_eq!(
            c.at.map(|p| p.selection),
            Some(Selection::Part("bed".into(), 0))
        );
        // A model laid in a layout, or taken out of it, is said with the
        // layout: the same model may be laid in another.
        let mut out = before.clone();
        out.layouts[0].parts.clear();
        assert_eq!(change(&out, &before).what, "add model part to layout bed");
        assert_eq!(
            change(&before, &out).what,
            "remove model part from layout bed"
        );
        let mut renamed = before.clone();
        renamed.models[0].name = "bracket".into();
        renamed.rename_model_refs("part", "bracket");
        assert_eq!(
            change(&before, &renamed).what,
            "rename model part to bracket"
        );
    }
}
