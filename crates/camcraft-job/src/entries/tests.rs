use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::*;
use crate::defaults::{expected, strategy_names};
use crate::quantity::Quantity;
use crate::{Compensation, JOB_VERSION, StandIn, StrategySpec};

/// A probe of the record of this build's format's defaults: the keys its
/// file gives, every key it may have, and what it reads as.
struct Probe {
    given: Vec<String>,
    keys: Vec<String>,
    reads: String,
}

/// The record's probes, by title.
fn record() -> BTreeMap<String, Probe> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("job-defaults")
        .join(format!("version-{JOB_VERSION}.txt"));
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    let mut out = BTreeMap::new();
    for section in text.split("\n## ").skip(1) {
        let (title, rest) = section.split_once('\n').unwrap();
        let file = rest
            .split_once("The file:\n\n")
            .and_then(|(_, f)| f.split_once("\n\nIts keys: "))
            .map(|(f, _)| f)
            .unwrap_or_default();
        let given = file
            .lines()
            .filter_map(|l| l.trim().split_once('=').map(|(k, _)| k.trim().to_string()))
            .collect();
        let keys = rest
            .split_once("Its keys: ")
            .map(|(_, k)| k.lines().next().unwrap_or_default())
            .filter(|k| *k != "(none)")
            .map(|k| k.split(", ").map(str::to_string).collect())
            .unwrap_or_default();
        let reads = rest
            .split_once("Reads as:\n\n")
            .map(|(_, r)| r.split("\n\n").next().unwrap_or_default().to_string())
            .unwrap_or_default();
        out.insert(title.to_string(), Probe { given, keys, reads });
    }
    out
}

/// The record's probe of the part of an operation the settings under
/// `prefix` (`passes.`, `linking.leads.`) are of.
fn probe_of(prefix: &str) -> &'static str {
    match prefix {
        "" => "An operation",
        "selection." => "Its selection, given empty",
        "surfaces." => "Its surfaces, given empty",
        "surfaces.model." => "Its surfaces' model, given empty",
        "surfaces.group." => "A group of its surfaces",
        "boundary." => "Its boundary, given empty",
        "heights." => "Its heights, given empty",
        "heights.clearance." | "heights.retract." | "heights.top." | "heights.bottom." => {
            "A height, given empty"
        }
        "passes." => "Its passes, given empty",
        "passes.stock_to_leave." => "Its stock to leave, given empty",
        "passes.holder." => "Its shank and holder clearance, given empty",
        "passes.finishing." => "Its finishing passes, given empty",
        "passes.feed_optimization." => "Its feed optimisation, given empty",
        "linking." => "Its linking, given empty",
        "linking.leads." => "Its leads, given empty",
        other => panic!(
            "job/entries/tests.rs places no probe of the record for settings under `{other}`: \
             add the record's probe of what they are part of to probe_of"
        ),
    }
}

/// `path` split into what it is under and its own key.
fn split(path: &str) -> (String, &str) {
    match path.rsplit_once('.') {
        Some((parent, key)) => (format!("{parent}."), key),
        None => (String::new(), path),
    }
}

/// Every key the record's probes of an operation's parts may have is a
/// setting with one entry for each strategy, and the entries have no other:
/// those every operation has, for every strategy; each strategy's own, for
/// it.
#[test]
fn the_entries_are_the_formats_keys() {
    let record = record();
    let shared: Vec<&Entry> = shared::ALL.to_vec();
    let mut prefixes: BTreeSet<String> = shared.iter().map(|e| split(e.path).0).collect();
    prefixes.insert(String::new());
    for strategy in strategy_names() {
        for prefix in &prefixes {
            let title = probe_of(prefix);
            let want: BTreeSet<&str> = record[title].keys.iter().map(String::as_str).collect();
            let have: BTreeSet<&str> = shared
                .iter()
                .filter(|e| split(e.path).0 == *prefix && e.of.has(&strategy))
                .map(|e| split(e.path).1)
                .collect();
            assert_eq!(
                have, want,
                "{strategy}: the entries in job/entries/shared.rs under `{prefix}` are not the \
                 keys the record of format {JOB_VERSION} has for '{title}': give each key one \
                 entry for every strategy, and no entry a key it does not have"
            );
        }
    }
    for strategy in strategy_names() {
        let title = format!("Strategy {strategy}");
        let want: BTreeSet<&str> = record[&title].keys.iter().map(String::as_str).collect();
        let have: BTreeSet<&str> = own::ALL
            .iter()
            .filter(|e| e.of.has(&strategy))
            .map(|e| e.path)
            .collect();
        assert_eq!(
            have, want,
            "{strategy}'s own entries in job/entries/own.rs are not the keys the record of \
             format {JOB_VERSION} has for it: give each one entry"
        );
    }
    for strategy in strategy_names() {
        let mut seen = BTreeSet::new();
        for e in all().filter(|e| e.of.has(&strategy)) {
            assert!(
                seen.insert(e.path),
                "{strategy} has two entries for `{}`: one setting of one strategy is one entry",
                e.path
            );
        }
    }
}

/// What the record's `debug` of a value, a struct's field as `{:#?}` shows
/// it, reads as, with its spaces and line breaks left out.
fn field(reads: &str, key: &str) -> Option<String> {
    let name = match key {
        "ref" => "reference",
        "group" => "groups",
        other => other,
    };
    let start = format!("    {name}: ");
    let mut lines = reads.lines().skip_while(|l| !l.starts_with(&start));
    let first = lines.next()?.strip_prefix(&start)?.to_string();
    let mut value = first.clone();
    // A value of several lines runs to the line that closes it, back at the
    // field's own indent.
    if !first.ends_with(',') {
        for l in lines {
            value += l.trim();
            if l.starts_with("    ") && !l.starts_with("     ") {
                break;
            }
        }
    }
    Some(
        value
            .trim_end_matches(',')
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect(),
    )
}

/// A name as a job file writes it, as `Debug` shows its variant:
/// `both-ways` is `BothWays`.
fn variant(name: &str) -> String {
    name.split('-')
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

/// Whether `value` reads in the record as `debug`.
fn reads_as(value: Value, debug: &str) -> bool {
    match value {
        Value::Number(v) => debug == format!("{v:?}"),
        Value::Whole(v) => debug == v.to_string(),
        Value::Name(n) => debug == variant(n),
        Value::Switch(b) => debug == b.to_string(),
        Value::Height(from, offset) => {
            debug == format!("Height{{reference:{},offset:{offset:?},}}", variant(from))
        }
        Value::On => debug != "None" && debug != "[]" && debug != "{}",
        Value::Nothing => debug == "[]" || debug == "{}" || debug == "None",
    }
}

/// What each entry says a file that leaves it out means is what the record
/// of the format's defaults has: a value it has as it says, none where it is
/// off or worked out by a rule, and given by the probe where it cannot be
/// left out.
#[test]
fn the_entries_say_the_formats_defaults() {
    let record = record();
    let strategies = strategy_names();
    let every = shared::ALL.iter().map(|e| (e, true));
    for (e, shared) in every.chain(own::ALL.iter().map(|e| (e, false))) {
        let (prefix, key) = split(e.path);
        let titles: Vec<String> = if shared {
            vec![probe_of(&prefix).to_string()]
        } else {
            strategies
                .iter()
                .filter(|s| e.of.has(s))
                .map(|s| format!("Strategy {s}"))
                .collect()
        };
        for title in titles {
            let probe = &record[&title];
            let debug = field(&probe.reads, key)
                .unwrap_or_else(|| panic!("'{title}' in the record reads no `{key}`"));
            let says = match e.left_out {
                LeftOut::Given => probe.given.iter().any(|g| g == key),
                LeftOut::Is(v) | LeftOut::Stands(v, _) => reads_as(v, &debug),
                LeftOut::Off(_) | LeftOut::Rule(_) => debug == "None",
            };
            assert!(
                says,
                "`{}`'s entry says left out it is {:?}, and the record of format {JOB_VERSION} \
                 has '{title}' read it as {debug}: bring the entry in job/entries/ up to date",
                e.path, e.left_out
            );
        }
    }
}

/// Each choice's names are those serde reads there, in its order, for every
/// strategy that has it.
#[test]
fn each_choice_has_the_names_serde_reads() {
    for e in all() {
        let Kind::Choice(names) = e.kind else {
            continue;
        };
        for strategy in strategy_names().into_iter().filter(|s| e.of.has(s)) {
            let read = if e.path == "strategy" {
                strategy_names()
            } else {
                let mut table: toml::Table =
                    toml::from_str(&format!("name = \"o\"\nstrategy = \"{strategy}\"")).unwrap();
                // A group of surfaces is a place in their list.
                let path = match e.path.strip_prefix("surfaces.group.") {
                    Some(key) => {
                        crate::settings::put(
                            &mut table,
                            "surfaces",
                            Some(toml::from_str("group = [{ action = \"machine\" }]").unwrap()),
                        );
                        format!("surfaces.group.0.{key}")
                    }
                    None => e.path.to_string(),
                };
                crate::settings::put(
                    &mut table,
                    &path,
                    Some(toml::Value::String("no-such-name".into())),
                );
                match toml::Value::Table(table).try_into::<Operation>() {
                    Ok(_) => panic!("{strategy}: `{}` read a name it has not", e.path),
                    // What it expected, not the key it names after.
                    Err(err) => expected(&err.to_string())
                        .into_iter()
                        .filter(|n| !n.contains('.') && !path.ends_with(n.as_str()))
                        .collect(),
                }
            };
            assert_eq!(
                names.iter().map(|n| (*n).to_string()).collect::<Vec<_>>(),
                read,
                "{strategy}: `{}`'s entry in job/entries/ names other choices than a job file \
                 may give: bring it up to date",
                e.path
            );
        }
    }
}

/// A setting measures the same whichever strategy's entry is read, as a
/// formula sets it by its name alone, and is on one tab, as the panel puts
/// it by its name. Its range may differ: a count of passes of one strategy
/// is not another's.
#[test]
fn one_name_measures_one_thing_and_is_on_one_tab() {
    type Seen = (Option<Quantity>, Option<Tab>);
    let mut seen: BTreeMap<&str, Seen> = BTreeMap::new();
    for e in all() {
        let now = (e.quantity(), e.tab);
        let first = *seen.entry(e.path).or_insert(now);
        assert_eq!(
            first, now,
            "`{}`'s entries in job/entries/ measure different things or are on different tabs",
            e.path
        );
    }
}

/// The range a number is held to holds what it says and refuses the rest.
#[test]
fn a_range_holds_what_it_says() {
    let r = Range {
        least: End::Past(0.0),
        most: End::At(90.0),
        words: "w",
    };
    assert!(r.holds(90.0) && r.holds(0.5));
    assert!(!r.holds(0.0) && !r.holds(90.5) && !r.holds(f64::NAN));
    assert!(Range::FINITE.holds(-1e9) && !Range::FINITE.holds(f64::INFINITY));
    assert!(Range::AT_LEAST_ZERO.holds(0.0) && !Range::AT_LEAST_ZERO.holds(-0.1));
    assert!(!Range::POSITIVE.holds(0.0) && Range::POSITIVE.holds(1e-9));
    let fault = STEPOVER.check("s/o.passes.stepover", -1.0).unwrap_err();
    assert_eq!(
        fault.to_string(),
        "s/o.passes.stepover must be finite and greater than zero, got -1"
    );
}

/// An operation's settings of every strategy, each with the tab its
/// panel's row is on, as the app's `tab_of` reads it.
#[test]
fn a_setting_is_on_its_tab() {
    assert_eq!(tab_of("passes.stepover"), Some(Tab::Passes));
    assert_eq!(tab_of("passes.feed"), Some(Tab::Tool));
    assert_eq!(tab_of("linking.plunge_feed"), Some(Tab::Tool));
    assert_eq!(tab_of("stock_offset"), Some(Tab::Geometry));
    assert_eq!(tab_of("surfaces.group.0.radial"), Some(Tab::Geometry));
    assert_eq!(tab_of("heights.top.offset"), Some(Tab::Heights));
    assert_eq!(tab_of("stay_down_level"), Some(Tab::EntryTravel));
    assert_eq!(tab_of("linking.ramp_feed"), Some(Tab::Tool));
    assert_eq!(tab_of("linking.reorder"), Some(Tab::Passes));
    assert_eq!(tab_of("passes.holder.mode"), Some(Tab::Tool));
    assert_eq!(tab_of("slope_from"), Some(Tab::Geometry));
    assert_eq!(tab_of("name"), None);
}

/// What a number measures, as the reference says it.
fn measures(q: Quantity) -> &'static str {
    match q {
        Quantity::Length => "a length, mm",
        Quantity::Feed => "a feed, mm/min",
        Quantity::Angle => "an angle, degrees",
        Quantity::Count => "a count",
        Quantity::Speed => "a speed, rev/min",
        Quantity::Time => "a time, seconds",
        Quantity::Percent => "a percentage",
        Quantity::Ratio => "a ratio",
        Quantity::SurfaceSpeed => "a surface speed, m/min",
        Quantity::Acceleration => "an acceleration, mm/s²",
        Quantity::Density => "a density, kg/m³",
        Quantity::Power => "a power, kW",
        Quantity::ChipLoad => "a chip load, mm",
    }
}

/// A value as the reference writes it.
fn written(v: Value) -> String {
    match v {
        Value::Number(x) => format!("{x}"),
        Value::Whole(n) => n.to_string(),
        Value::Name(n) => format!("`\"{n}\"`"),
        Value::Switch(b) => format!("`{b}`"),
        Value::Height(from, offset) => format!("`\"{from}\"` + {offset}"),
        Value::On => "given, each of its settings as left out".into(),
        Value::Nothing => "none".into(),
    }
}

/// The strategies whose operations read `e`, as the reference says them: by
/// what each uses, whichever way it is set, so a setting that some take and
/// do not read names only those that do.
fn read_by(e: &Entry) -> String {
    let strategies = strategy_names();
    let reads = |name: &String| {
        let Some(strategy) = StrategySpec::named(name) else {
            return false;
        };
        // Beside its curve, and not along it, a trace has a side to leave
        // stock on.
        let mut beside = strategy.fresh();
        if let StrategySpec::Trace { compensation, .. } = &mut beside {
            *compensation = Compensation::Left;
        }
        e.of.has(name)
            && [strategy.fresh(), beside]
                .into_iter()
                .any(|s| e.reads(&Operation::new(String::new(), s)))
    };
    let (read, not): (Vec<String>, Vec<String>) = strategies.into_iter().partition(reads);
    match (read.len(), not.len()) {
        (_, 0) => "every strategy".to_string(),
        (r, n) if r <= n => read.join(", "),
        _ => format!("all but {}", not.join(", ")),
    }
}

/// The reference table of every setting declared, as docs/jobs.md has it.
fn reference() -> String {
    let mut t = String::from(
        "| Setting | Read by | Value | Left out | Shown as |\n|---|---|---|---|---|\n",
    );
    for e in all() {
        let of = read_by(e);
        let value = match e.kind {
            Kind::Number(q, Some(r)) => format!("{}; {}", measures(q), r.words),
            Kind::Number(q, None) => format!("{}; any", measures(q)),
            Kind::Choice(names) => names
                .iter()
                .map(|n| format!("`\"{n}\"`"))
                .collect::<Vec<_>>()
                .join(", "),
            Kind::Switch => "`true` or `false`".into(),
            Kind::Group => "a table".into(),
            Kind::List => "a list of tables".into(),
            Kind::Name => "a name".into(),
            Kind::Picks => "faces or edges picked".into(),
            Kind::Formulas => "formulas, by setting".into(),
        };
        let left_out = match e.left_out {
            LeftOut::Given => "must be given".to_string(),
            LeftOut::Is(v) => written(v),
            LeftOut::Off(words) => words.to_string(),
            LeftOut::Rule(r) => r.words.to_string(),
            LeftOut::Stands(v, words) => format!("{}: {words}", written(v)),
        };
        let tab = |t: Option<Tab>| t.map(|t| format!(" ({})", t.name())).unwrap_or_default();
        let shown = e.shown().map(|s| s.label).collect::<Vec<_>>().join(" or ");
        let shown = if shown.is_empty() {
            tab(e.tab).trim().to_string()
        } else {
            format!("{shown}{}", tab(e.tab))
        };
        writeln!(
            t,
            "| `{}` | {of} | {value} | {left_out} | {shown} |",
            e.path
        )
        .unwrap();
    }
    // What a new operation starts with, where that is a formula of its tool
    // and not what a file leaving the setting out means: from where a new
    // operation is made (`StrategySpec::default_expressions`), in wood.
    t += "\nA new operation, in wood, starts with these formulas, each kept with it \
          ([Expressions](#expressions)):\n\n| Strategy | Setting | Formula |\n|---|---|---|\n";
    for s in strategy_names() {
        let Some(spec) = StrategySpec::named(&s) else {
            continue;
        };
        for (setting, formula) in spec.fresh().default_expressions(StandIn::WOOD) {
            let formula = formula.replace('|', "\\|");
            writeln!(t, "| {s} | `{setting}` | `{formula}` |").unwrap();
        }
    }
    t
}

/// Where docs/jobs.md's reference table begins and ends.
const BEGINS: &str = "<!-- The table below is written from the settings' entries";
const ENDS: &str = "<!-- The table above is written from the settings' entries. -->";

/// docs/jobs.md, and where its reference table is in it.
fn docs() -> (std::path::PathBuf, String, usize, usize) {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/jobs.md");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    let begins = text
        .find(BEGINS)
        .expect("docs/jobs.md has no reference table's beginning");
    let begins = begins + text[begins..].find("-->\n").unwrap() + "-->\n".len();
    let ends = text
        .find(ENDS)
        .expect("docs/jobs.md has no reference table's end");
    (path, text, begins, ends)
}

/// docs/jobs.md's reference table of every setting is the entries': a
/// change to an entry is written there with
/// `CAMCRAFT_RECORD_SETTINGS=1 cargo test -p camcraft-job --lib entries`.
#[test]
fn the_docs_reference_is_the_entries() {
    let (path, text, begins, ends) = docs();
    let table = format!("\n{}\n", reference());
    if std::env::var_os("CAMCRAFT_RECORD_SETTINGS").is_some() {
        let written = format!("{}{table}{}", &text[..begins], &text[ends..]);
        std::fs::write(&path, written).unwrap();
        return;
    }
    assert!(
        text[begins..ends] == table,
        "docs/jobs.md's reference table of every setting is not the entries': write it with \
         CAMCRAFT_RECORD_SETTINGS=1 cargo test -p camcraft-job --lib entries"
    );
}

/// The words `text`, a paragraph of docs/jobs.md, writes as code, in
/// backticks or in a block of it: each word, and, written with what it is in
/// (`setup.operation.passes.stepover`), each place it ends.
fn code_words(text: &str) -> BTreeSet<String> {
    let mut code = String::new();
    let mut block = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            block = !block;
        } else if block {
            code += line;
            code.push('\n');
        } else {
            for part in line.split('`').skip(1).step_by(2) {
                code += part;
                code.push('\n');
            }
        }
    }
    let mut words = BTreeSet::new();
    for w in code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')) {
        let w = w.trim_matches('.');
        words.insert(w.to_string());
        for (k, c) in w.char_indices() {
            if c == '.' {
                words.insert(w[k + 1..].to_string());
            }
        }
    }
    words
}

/// docs/jobs.md's prose, its reference table left out, names every setting
/// declared, so none goes undescribed: in code, by its place in the
/// operation (`passes.finishing.passes`), or by its own key where what it is
/// part of is named in the same paragraph or block (`passes` beside
/// `finishing`).
#[test]
fn the_docs_name_every_setting() {
    let (_, text, begins, ends) = docs();
    let prose = format!("{}{}", &text[..begins], &text[ends..]);
    // A paragraph runs to a blank line; a block of code is one, with the
    // paragraph before it.
    let mut paragraphs: Vec<String> = Vec::new();
    let mut here = String::new();
    let mut block = false;
    for line in prose.lines() {
        if line.trim_start().starts_with("```") {
            block = !block;
        }
        if line.trim().is_empty() && !block && !here.trim_end().ends_with(':') {
            paragraphs.push(std::mem::take(&mut here));
        } else {
            here += line;
            here.push('\n');
        }
    }
    paragraphs.push(here);
    let paragraphs: Vec<BTreeSet<String>> = paragraphs.iter().map(|p| code_words(p)).collect();
    let named = |path: &str| {
        let (parent, key) = split(path);
        let parent = parent.trim_end_matches('.');
        let parent_key = parent.rsplit('.').next().unwrap_or(parent);
        paragraphs.iter().any(|w| {
            w.contains(path)
                || (!parent.is_empty() && w.contains(key) && w.contains(parent_key))
                || (parent.is_empty() && w.contains(key))
        })
    };
    let mut missing: Vec<&str> = all().map(|e| e.path).filter(|p| !named(p)).collect();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "docs/jobs.md's prose never names these settings in code, by their place in an \
         operation or by their key beside what they are part of: say what each does, where its \
         strategy or what it is part of is described: {missing:?}"
    );
}
