use std::collections::BTreeSet;

use toml::{Table, Value as Toml};

use super::*;
use crate::job::settings::{Number, at, number_kind_uncached, put};
use crate::job::{JOB_VERSION, Job, LayoutPart, LengthUnit, ModelDef, Operation, Setup, StockDef};

/// The probes of the record of this build's format's defaults, each by its
/// title with the keys it may have.
fn record() -> Vec<(String, Vec<String>)> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("job-defaults")
        .join(format!("version-{JOB_VERSION}.txt"));
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            out.push((title.to_string(), Vec::new()));
        } else if let Some(keys) = line.strip_prefix("Its keys: ")
            && keys != "(none)"
            && let Some((_, k)) = out.last_mut()
        {
            *k = keys.split(", ").map(str::to_string).collect();
        }
    }
    out
}

const MODEL: &str = "name = \"m\"\npath = \"m.step\"";
const PART: &str = "model = \"m\"";
const AROUND: &str = "name = \"s\"\nkind = \"around-models\"";
const SHEET: &str = "name = \"s\"\nkind = \"arranged\"\nsize = [100.0, 100.0, 10.0]";
const SETUP: &str = "name = \"s\"";
const PICK: &str = "{ model = \"m\", index = 0, at = [0.0, 0.0, 0.0] }";

/// A fixed box placed `place` on each side.
fn fixed(place: &str) -> String {
    format!(
        "name = \"s\"\nkind = \"fixed-box\"\nsize = [1.0, 1.0, 1.0]\nx = {place}\ny = {place}\nz = {place}"
    )
}

/// An operation of `strategy`, and `more`.
fn operation(strategy: &str, more: &str) -> String {
    format!("name = \"o\"\nstrategy = \"{strategy}\"\n{more}")
}

/// Where a probe of the record titled `title` is for formulas: `Some(None)`
/// for one whose settings no formula may set, otherwise the kind of thing,
/// the places its keys are under, and a file of it that has them. `None` for
/// a probe not placed here, which fails the test.
fn place(title: &str) -> Option<Option<(Scope, Vec<&'static str>, String)>> {
    let op = |prefixes: Vec<&'static str>, more: &str| {
        Some(Some((
            Scope::Operation,
            prefixes,
            operation("parallel", more),
        )))
    };
    if let Some(strategy) = title.strip_prefix("Strategy ") {
        return Some(Some((Scope::Operation, vec![""], operation(strategy, ""))));
    }
    // A model made as a shape: its sizes under `shape`, each kind with its
    // own.
    if let Some(kind) = title.strip_prefix("model shape ") {
        let shape = crate::job::Shape::ALL
            .into_iter()
            .find(|s| s.kind() == kind)?;
        let sizes: Vec<String> = shape
            .sizes()
            .iter()
            .map(|(k, v)| format!("{k} = {v:?}"))
            .collect();
        let file = format!(
            "name = \"m\"\nshape = {{ kind = \"{kind}\", {} }}",
            sizes.join(", ")
        );
        return Some(Some((Scope::Model, vec!["shape."], file)));
    }
    Some(match title {
        // The job's own, a tool's, a machine's, a material's: their formats
        // are the libraries' too.
        "A job"
        | "A stock's material, its kind alone"
        | "A tool"
        | "A tool's holder, given empty"
        | "A tool's preset"
        | "An NC program"
        | "A setup an NC program writes"
        | "A machine, given empty"
        | "A machine's motion" => None,
        // A model's origin is chosen, a point of its box or a corner
        // picked, not typed: no formula sets it (decision 0117).
        "model origin box-point" | "model origin point" => None,
        // A setup's fixtures take no formulas yet: they come with the
        // setup's other settings' machinery (decision 0080).
        "A setup's fixture"
        | "fixture shape box"
        | "fixture shape cylinder"
        | "fixture shape model"
        | "fixture place center"
        | "fixture place min"
        | "fixture place max"
        | "fixture place at" => None,
        "A model" => Some((Scope::Model, vec![""], MODEL.into())),
        // A layout is its name and what it holds, each its own.
        "A layout" => None,
        // A layout's tabs take no formulas yet: a layout has none of its
        // own to work them out with (decision 0120).
        "A layout's tabs" => None,
        "A layout's part" => Some((Scope::Part, vec![""], PART.into())),
        "A part's transform, given empty" => Some((Scope::Part, vec!["transform."], PART.into())),
        "A part's repeat, given empty" => Some((Scope::Part, vec!["repeat."], PART.into())),
        // A place takes no formulas yet: this build holds it where its
        // layout is (decision 0091).
        "A setup's place" => None,
        // A setup's pins take no formulas: a pin is one of a few sizes,
        // chosen from a list (decision 0125).
        "How a setup is located, on pins" => None,
        "A stock" | "stock kind around-models" => Some((Scope::Stock, vec![""], AROUND.into())),
        "stock kind fixed-box" | "fixed box place center" => Some((
            Scope::Stock,
            vec!["", "x.", "y.", "z."],
            fixed("{ from = \"center\" }"),
        )),
        "fixed box place min" => Some((
            Scope::Stock,
            vec!["x.", "y.", "z."],
            fixed("{ from = \"min\", offset = 0.0 }"),
        )),
        "fixed box place max" => Some((
            Scope::Stock,
            vec!["x.", "y.", "z."],
            fixed("{ from = \"max\", offset = 0.0 }"),
        )),
        "fixed box place at" => Some((
            Scope::Stock,
            vec!["x.", "y.", "z."],
            fixed("{ from = \"at\", coordinate = 0.0 }"),
        )),
        "stock kind arranged" => Some((Scope::Stock, vec![""], SHEET.into())),
        "A setup" => Some((Scope::Setup, vec![""], SETUP.into())),
        "work zero model-origin" => Some((
            Scope::Setup,
            vec!["origin."],
            format!("{SETUP}\norigin = {{ kind = \"model-origin\" }}"),
        )),
        "work zero box-point" => Some((
            Scope::Setup,
            vec!["origin."],
            format!(
                "{SETUP}\norigin = {{ kind = \"box-point\", of = \"stock\", x = \"min\", y = \
                 \"min\", z = \"max\" }}"
            ),
        )),
        "work zero point" => Some((
            Scope::Setup,
            vec!["origin."],
            format!(
                "{SETUP}\norigin = {{ kind = \"point\", point = {{ model = \"m\", snap = \
                 \"vertex\", index = 0, at = [0.0, 0.0, 0.0] }} }}"
            ),
        )),
        "An operation" => return op(vec![""], ""),
        "Its selection, given empty" => return op(vec!["selection."], ""),
        "Its surfaces, given empty" => return op(vec!["surfaces."], ""),
        "Its surfaces' model, given empty" => return op(vec!["surfaces.model."], ""),
        "A group of its surfaces" => {
            return op(
                vec!["surfaces.group.0."],
                "surfaces = { group = [{ action = \"machine\" }] }",
            );
        }
        "Its boundary, given empty" => return op(vec!["boundary."], ""),
        "Its heights, given empty" => return op(vec!["heights."], ""),
        "A height, given empty" => {
            return op(
                vec![
                    "heights.clearance.",
                    "heights.retract.",
                    "heights.top.",
                    "heights.bottom.",
                ],
                "",
            );
        }
        "Its passes, given empty" => return op(vec!["passes."], ""),
        "Its stock to leave, given empty" => return op(vec!["passes.stock_to_leave."], ""),
        "Its shank and holder clearance, given empty" => return op(vec!["passes.holder."], ""),
        "Its finishing passes, given empty" => return op(vec!["passes.finishing."], ""),
        "Its feed optimisation, given empty" => {
            return op(vec!["passes.feed_optimization."], "");
        }
        "Its linking, given empty" | "Its linking, leads given as on" => {
            return op(vec!["linking."], "");
        }
        "Its leads, given empty" => {
            return op(vec!["linking.leads."], "linking = { leads = {} }");
        }
        _ => return None,
    })
}

/// Settings the record's keys do not reach, each with a file that has it:
/// the turns a sheet's parts may take as a step, and the points picked.
fn beyond_the_record() -> Vec<(Scope, &'static str, String)> {
    vec![
        (
            Scope::Stock,
            "rotation.step",
            format!("{SHEET}\nrotation = {{ step = 15.0 }}"),
        ),
        (
            Scope::Part,
            "turns.step",
            format!("{PART}\nsheet = \"s\"\nturns = {{ step = 15.0 }}"),
        ),
        (
            Scope::Setup,
            "origin.point.index",
            format!(
                "{SETUP}\norigin = {{ kind = \"point\", point = {{ model = \"m\", snap = \
                 \"vertex\", index = 0, at = [0.0, 0.0, 0.0] }} }}"
            ),
        ),
        (
            Scope::Setup,
            "origin.point.at",
            format!(
                "{SETUP}\norigin = {{ kind = \"point\", point = {{ model = \"m\", snap = \
                 \"vertex\", index = 0, at = [0.0, 0.0, 0.0] }} }}"
            ),
        ),
        (
            Scope::Operation,
            "selection.faces.0.index",
            operation("parallel", &format!("selection = {{ faces = [{PICK}] }}")),
        ),
        (
            Scope::Operation,
            "selection.faces.0.at",
            operation("parallel", &format!("selection = {{ faces = [{PICK}] }}")),
        ),
        (
            Scope::Operation,
            "selection.edges.0.index",
            operation("parallel", &format!("selection = {{ edges = [{PICK}] }}")),
        ),
        (
            Scope::Operation,
            "selection.edges.0.at",
            operation("parallel", &format!("selection = {{ edges = [{PICK}] }}")),
        ),
        (
            Scope::Operation,
            "surfaces.group.0.faces.0.index",
            operation(
                "parallel",
                &format!("surfaces = {{ group = [{{ action = \"machine\", faces = [{PICK}] }}] }}"),
            ),
        ),
        (
            Scope::Operation,
            "surfaces.group.0.faces.0.at",
            operation(
                "parallel",
                &format!("surfaces = {{ group = [{{ action = \"machine\", faces = [{PICK}] }}] }}"),
            ),
        ),
    ]
}

/// What kind of number the setting at `path` holds in `table`, a `scope`.
fn kind(scope: Scope, table: &Table, path: &str) -> Option<Number> {
    match scope {
        Scope::Model => number_kind_uncached::<ModelDef>(table, path),
        Scope::Part => number_kind_uncached::<LayoutPart>(table, path),
        Scope::Stock => number_kind_uncached::<StockDef>(table, path),
        Scope::Setup => number_kind_uncached::<Setup>(table, path),
        Scope::Operation => number_kind_uncached::<Operation>(table, path),
    }
}

/// Whether `table` reads as a `scope`.
fn reads(scope: Scope, table: &Table) -> bool {
    let t = Toml::Table(table.clone());
    match scope {
        Scope::Model => t.try_into::<ModelDef>().is_ok(),
        Scope::Part => t.try_into::<LayoutPart>().is_ok(),
        Scope::Stock => t.try_into::<StockDef>().is_ok(),
        Scope::Setup => t.try_into::<Setup>().is_ok(),
        Scope::Operation => t.try_into::<Operation>().is_ok(),
    }
}

/// A number setting found: its kind of thing, a file of it that has it, its
/// place there, and the kind of number.
struct Found {
    scope: Scope,
    file: Table,
    path: String,
    number: Number,
}

/// Where in `file` the setting `path`, a `scope`'s, is a number, or a place
/// in a list of numbers, the list then put in the file: `None` where it is
/// neither.
fn number_at(scope: Scope, file: &Table, path: &str) -> Option<Found> {
    if let Some(number) = kind(scope, file, path) {
        return Some(Found {
            scope,
            file: file.clone(),
            path: path.to_string(),
            number,
        });
    }
    for len in [2, 3] {
        let mut t = file.clone();
        put(&mut t, path, Some(Toml::Array(vec![Toml::Float(0.0); len])));
        let first = format!("{path}.0");
        if reads(scope, &t)
            && let Some(number) = kind(scope, &t, &first)
        {
            return Some(Found {
                scope,
                file: t,
                path: first,
                number,
            });
        }
    }
    None
}

/// Every number setting a formula may set, found from the record's keys and
/// those beyond it, each once.
fn every_number_setting() -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut found = |f: Found, from: &str| {
        let general = general(&f.path);
        assert!(
            of(f.scope, &f.path).is_some(),
            "{:?} setting `{general}` (from '{from}' in the record of format {JOB_VERSION}'s \
             defaults) is a number, and no table in job/quantity.rs says what it measures: \
             add it there, a length, a feed, an angle or what it is",
            f.scope
        );
        if seen.insert((f.scope, general)) {
            out.push(f);
        }
    };
    for (title, keys) in record() {
        let placed = place(&title).unwrap_or_else(|| {
            panic!(
                "the record of format {JOB_VERSION}'s defaults has a probe '{title}' the test \
                 in job/quantity/tests.rs does not place: say there whether a formula may set \
                 its settings, and where they are"
            )
        });
        let Some((scope, prefixes, file)) = placed else {
            continue;
        };
        let file: Table = toml::from_str(&file).unwrap();
        for prefix in prefixes {
            for key in &keys {
                if let Some(f) = number_at(scope, &file, &format!("{prefix}{key}")) {
                    found(f, &title);
                }
            }
        }
    }
    for (scope, path, file) in beyond_the_record() {
        let file: Table = toml::from_str(&file).unwrap();
        let f = number_at(scope, &file, path)
            .unwrap_or_else(|| panic!("{scope:?} `{path}` is no number setting"));
        found(f, "beyond the record");
    }
    out
}

/// Every number setting of a stock, a model, a setup or an operation is in
/// the tables, as the record of the format's keys has them, and the tables
/// have nothing else: a number setting added and left out of them fails
/// here, so none can be forgotten when a job is in inches.
#[test]
fn the_tables_have_every_number_setting() {
    let found = every_number_setting();
    let have: BTreeSet<(Scope, String)> =
        found.iter().map(|f| (f.scope, general(&f.path))).collect();
    for scope in [
        Scope::Model,
        Scope::Part,
        Scope::Stock,
        Scope::Setup,
        Scope::Operation,
    ] {
        for (path, _) in settings(scope) {
            assert!(
                have.contains(&(scope, path.clone())),
                "{scope:?} `{path}` is in job/quantity.rs's tables but is no number setting of \
                 one: take it out"
            );
        }
    }
    assert!(found.len() > 100, "{}", found.len());
}

/// A formula kept for each of them, in a job in inches, is worked out into
/// it: a bare 3 is three inches in a length or a feed (a feed, inches a
/// minute), three in anything else; a whole number where it is one.
#[test]
fn every_number_setting_takes_a_formula() {
    for f in every_number_setting() {
        let mut job = Job {
            unit: LengthUnit::Inch,
            ..Job::default()
        };
        let formula = || [(f.path.clone(), "3".to_string())].into_iter().collect();
        let file = Toml::Table(f.file.clone());
        match f.scope {
            Scope::Model => {
                let mut m: ModelDef = file.try_into().unwrap();
                m.expressions = formula();
                job.models.push(m);
            }
            Scope::Part => {
                let mut p: LayoutPart = file.try_into().unwrap();
                p.expressions = formula();
                let mut layout = crate::job::Layout::new("l");
                layout.parts.push(p);
                job.layouts.push(layout);
            }
            Scope::Stock => {
                let mut s: StockDef = file.try_into().unwrap();
                s.expressions = formula();
                let mut layout = crate::job::Layout::new("l");
                layout.stocks.push(s);
                job.layouts.push(layout);
            }
            Scope::Setup => {
                let mut s: Setup = file.try_into().unwrap();
                s.expressions = formula();
                job.setups.push(s);
            }
            Scope::Operation => {
                let mut o: Operation = file.try_into().unwrap();
                o.expressions = formula();
                let mut s = Setup::new("s");
                s.operations.push(o);
                job.setups.push(s);
            }
        }
        let faults = job.work_out_expressions();
        assert!(faults.is_empty(), "{:?} {}: {faults:?}", f.scope, f.path);
        let table = match f.scope {
            Scope::Model => Table::try_from(&job.models[0]),
            Scope::Part => Table::try_from(&job.layouts[0].parts[0]),
            Scope::Stock => Table::try_from(&job.layouts[0].stocks[0]),
            Scope::Setup => Table::try_from(&job.setups[0]),
            Scope::Operation => Table::try_from(&job.setups[0].operations[0]),
        }
        .unwrap();
        let measured = of(f.scope, &f.path).unwrap().measured();
        let want = if measured { 3.0 * 25.4 } else { 3.0 };
        let got = match (at(&table, &f.path), f.number) {
            (Some(Toml::Float(v)), Number::Real) => *v,
            #[allow(clippy::cast_precision_loss)]
            (Some(Toml::Integer(v)), Number::Whole) => *v as f64,
            (other, _) => panic!("{:?} {}: {other:?}", f.scope, f.path),
        };
        assert!(
            (got - want).abs() < 1e-9,
            "{:?} {}: {got}, not {want}",
            f.scope,
            f.path
        );
    }
}
