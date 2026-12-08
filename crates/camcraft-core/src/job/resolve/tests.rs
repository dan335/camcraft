//! What [`Operation::resolve`] gives, held to the record of it.
//!
//! `crates/camcraft-core/job-resolved/version-N/<strategy>.txt` records, for
//! each strategy, which settings it uses and what an operation of it resolves
//! to with each reference tool it accepts: one that names only its strategy
//! and a tool, as a job file written by hand may, and a new one as the app
//! makes it in wood, in aluminium and in steel. A rule that works a setting
//! out when the job runs changed, the record differs and the test fails, as
//! [`super::super::defaults`] fails for a default changed: what a job file
//! already written cuts has changed, and that is to be decided, not let
//! through.
//!
//! Numbers are rounded to a billionth, as an expression's value is, so the
//! record is the same on every platform: a tangent may differ in its last
//! digit from one to another.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;
use serde::ser::{self, Impossible};

/// What writing the record fails with: serde's plain error.
type Fault = serde::de::value::Error;

use super::super::{
    JOB_VERSION, Job, METAL_TOLERANCE, MadeFor, MaterialKind, NEW_JOB_TOLERANCE, Operation,
    StrategySpec, ToolSpec,
};
use crate::load::metal::Metal;

/// Set, the test records what the code resolves instead of holding it to the
/// record.
const RECORD: &str = "CAMCRAFT_RECORD_RESOLVED";

/// The reference tools, each by what the record calls it and its job file
/// text: every one 6 mm across, so what a rule takes from the tool's size
/// reads alike across them.
const TOOLS: &[(&str, &str)] = &[
    (
        "flat",
        "kind = \"flat\"\ndiameter = 6.0\nflute_length = 20.0",
    ),
    ("flat, flutes unsaid", "kind = \"flat\"\ndiameter = 6.0"),
    (
        "ball",
        "kind = \"ball\"\ndiameter = 6.0\nflute_length = 20.0",
    ),
    (
        "bull nose",
        "kind = \"bullnose\"\ndiameter = 6.0\ncorner = 1.0\nflute_length = 20.0",
    ),
    ("V 90°", "kind = \"cone\"\ndiameter = 6.0\nangle = 90.0"),
    (
        "drill 135°",
        "kind = \"drill\"\ndiameter = 6.0\nangle = 135.0",
    ),
    ("drill, angle unsaid", "kind = \"drill\"\ndiameter = 6.0"),
    (
        "thread mill",
        "kind = \"thread-mill\"\ndiameter = 6.0\npitch = 1.5",
    ),
];

/// Where format `version`'s record is kept.
fn folder(version: u32) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("job-resolved")
        .join(format!("version-{version}"))
}

/// A job with every reference tool, to `tolerance`, or where none is given
/// the tolerance of a job file that leaves it out.
fn job(tolerance: Option<f64>) -> Job {
    let mut job: Job = toml::from_str(&format!("version = {JOB_VERSION}")).unwrap();
    if let Some(tolerance) = tolerance {
        job.tolerance = tolerance;
    }
    for (name, text) in TOOLS {
        let tool: ToolSpec = toml::from_str(text).unwrap();
        job.tools.insert((*name).to_string(), tool);
    }
    job
}

/// What a new operation of strategy `name` is, as the app makes one with
/// tool `tool` in `job`, its stock `metal` or wood where none: fitted to the
/// metal, fitted to the tool, its expressions worked out.
fn new_operation(job: &Job, name: &str, tool: &str, metal: Option<&'static Metal>) -> Operation {
    let strategy = StrategySpec::named(name).unwrap();
    let mut op = Operation::fresh_for(
        "o",
        strategy,
        (Some(tool.to_string()), job.tools.get(tool), None),
        MadeFor {
            metal,
            rough_conventional: false,
        },
    );
    job.work_out_operation(&mut op);
    op
}

/// How one kind of operation the record shows is made, with the tool it
/// names: its job, and it.
type Made<'a> = Box<dyn Fn(&str) -> (Job, Operation) + 'a>;

/// The record of strategy `name`.
fn record_of(name: &str) -> String {
    let probe = StrategySpec::named(name).unwrap();
    let mut text = format!(
        "# What an operation of strategy {name} resolves to\n\n\
         Written by `{RECORD}=1 cargo test -p camcraft-core --lib job::resolve`, and held to \
         the code by that test: see `crates/camcraft-core/src/job/resolve.rs`. Every \
         reference tool is 6 mm across; a tool the operation cannot use has no column. \
         Numbers are rounded to a billionth; `none` is off.\n\n\
         ## The settings it uses\n\n```text\n{:#?}\n```\n\n",
        probe.uses()
    );
    let aluminium = Metal::of(MaterialKind::Aluminium, None);
    let steel = Metal::of(MaterialKind::Steel, None);
    let kinds: [(&str, Made<'_>); 4] = [
        (
            "Named by its strategy and a tool alone, as a job file may",
            Box::new(|tool: &str| {
                let job = job(None);
                let op: Operation = toml::from_str(&format!(
                    "name = \"o\"\nstrategy = \"{name}\"\ntool = \"{tool}\""
                ))
                .unwrap();
                (job, op)
            }),
        ),
        (
            "New, as the app makes one, in wood",
            Box::new(|tool: &str| {
                let job = job(Some(NEW_JOB_TOLERANCE));
                let op = new_operation(&job, name, tool, None);
                (job, op)
            }),
        ),
        (
            "New, as the app makes one, in aluminium",
            Box::new(move |tool: &str| {
                let job = job(Some(METAL_TOLERANCE));
                let op = new_operation(&job, name, tool, aluminium);
                (job, op)
            }),
        ),
        (
            "New, as the app makes one, in steel",
            Box::new(move |tool: &str| {
                let job = job(Some(METAL_TOLERANCE));
                let op = new_operation(&job, name, tool, steel);
                (job, op)
            }),
        ),
    ];
    for (title, make) in &kinds {
        // Each tool's column: its settings, flattened, by their path.
        let mut columns: Vec<(&str, BTreeMap<String, String>)> = Vec::new();
        let mut order: Vec<String> = Vec::new();
        for (tool, _) in TOOLS {
            let (job, op) = make(tool);
            let spec = &job.tools[*tool];
            if op.cannot_use(spec).is_some() {
                continue;
            }
            let resolved = op.resolve(spec, &job, None);
            let rows = flattened(&resolved);
            for (key, _) in &rows {
                if !order.contains(key) {
                    order.push(key.clone());
                }
            }
            columns.push((tool, rows.into_iter().collect()));
        }
        text += &format!("## {title}\n\n");
        if columns.is_empty() {
            text += "No reference tool can cut it.\n\n";
            continue;
        }
        text += &format!(
            "| setting | {} |\n|---|{}\n",
            columns
                .iter()
                .map(|(t, _)| *t)
                .collect::<Vec<_>>()
                .join(" | "),
            "---|".repeat(columns.len())
        );
        for key in &order {
            let cells: Vec<&str> = columns
                .iter()
                .map(|(_, rows)| rows.get(key).map_or("-", String::as_str))
                .collect();
            text += &format!("| {key} | {} |\n", cells.join(" | "));
        }
        text += "\n";
    }
    text
}

/// What the code resolves each strategy to, by the name its record is kept
/// under.
fn records() -> BTreeMap<String, String> {
    super::super::defaults::strategy_names()
        .into_iter()
        .map(|name| (format!("{name}.txt"), record_of(&name)))
        .collect()
}

/// What [`Operation::resolve`] gives is the record of it: a rule that works a
/// setting left out changed fails here until it is decided what the job files
/// already written mean by it.
#[test]
fn what_an_operation_resolves_to_is_the_record() {
    let now = records();
    let dir = folder(JOB_VERSION);
    if std::env::var_os(RECORD).is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "txt") {
                std::fs::remove_file(path).unwrap();
            }
        }
        for (file, text) in &now {
            std::fs::write(dir.join(file), text).unwrap();
        }
        return;
    }
    let held: BTreeMap<String, String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| {
            panic!(
                "no record of what operations resolve to at {} ({e}): record it with \
                 {RECORD}=1 cargo test -p camcraft-core --lib job::resolve",
                dir.display()
            )
        })
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "txt"))
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n");
            (name, text)
        })
        .collect();
    let recorded: Vec<&String> = held.keys().collect();
    let made: Vec<&String> = now.keys().collect();
    assert_eq!(
        recorded, made,
        "the strategies recorded are not the strategies there are: record them again with \
         {RECORD}=1"
    );
    for (file, text) in &now {
        let was = &held[file];
        if was == text {
            continue;
        }
        let actual = std::env::temp_dir().join(format!("camcraft-job-resolved-{file}"));
        std::fs::write(&actual, text).unwrap();
        let at = was
            .lines()
            .zip(text.lines())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| was.lines().count().min(text.lines().count()));
        let line = |t: &str| t.lines().nth(at).unwrap_or("(the end)").to_string();
        panic!(
            "what an operation resolves to is not the record, from line {} of {}:\n  \
             recorded: {}\n  now:      {}\nthe code's is written to {}.\n\n\
             A setting a job file leaves out is worked out by these rules, so this changes \
             what job files already written cut. Decide which it is:\n\
             - it changes what a file cuts (a rule changed): say so in the changelog, and \
             where files written before must keep cutting as they did, make JOB_VERSION {next} \
             with a step in job/migrate.rs that writes the old value where a file leaves the \
             setting out; then record again with {RECORD}=1, and say why in the commit;\n\
             - it does not (a value added that every operation cut with already, a name \
             changed): record again with {RECORD}=1, and say why in the commit.",
            at + 1,
            folder(JOB_VERSION).join(file).display(),
            line(was),
            line(text),
            actual.display(),
            next = JOB_VERSION + 1,
        );
    }
}

/// `value`'s settings, each by its path, as the record writes them.
fn flattened<T: Serialize>(value: &T) -> Vec<(String, String)> {
    let mut out = Vec::new();
    value
        .serialize(Flat {
            path: String::new(),
            out: &mut out,
        })
        .unwrap();
    out
}

/// A number as the record writes it: to a billionth, a whole one with no
/// point, nought never negative.
fn number(v: f64) -> String {
    let v = (v * 1e9).round() / 1e9;
    if v == 0.0 {
        "0".to_string()
    } else {
        format!("{v}")
    }
}

/// Writes what it is given as rows of settings, each under its path.
struct Flat<'o> {
    path: String,
    out: &'o mut Vec<(String, String)>,
}

impl Flat<'_> {
    fn leaf(self, text: String) -> Result<(), Fault> {
        self.out.push((self.path, text));
        Ok(())
    }

    fn under(&self, key: &str) -> String {
        if self.path.is_empty() {
            key.to_string()
        } else {
            format!("{}.{key}", self.path)
        }
    }
}

/// A struct's or a variant's fields, each under its name.
struct Fields<'o> {
    path: String,
    out: &'o mut Vec<(String, String)>,
}

impl Fields<'_> {
    fn field<T: ?Sized + Serialize>(&mut self, key: &'static str, value: &T) -> Result<(), Fault> {
        let path = if self.path.is_empty() {
            key.to_string()
        } else {
            format!("{}.{key}", self.path)
        };
        value.serialize(Flat {
            path,
            out: self.out,
        })
    }
}

impl ser::SerializeStruct for Fields<'_> {
    type Ok = ();
    type Error = Fault;
    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        self.field(key, value)
    }
    fn skip_field(&mut self, _key: &'static str) -> Result<(), Self::Error> {
        Ok(())
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl ser::SerializeStructVariant for Fields<'_> {
    type Ok = ();
    type Error = Fault;
    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        self.field(key, value)
    }
    fn end(self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// A list of numbers or names, written on one row.
struct Items<'o> {
    path: String,
    out: &'o mut Vec<(String, String)>,
    items: Vec<String>,
}

impl Items<'_> {
    fn item<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Fault> {
        let mut one = Vec::new();
        value.serialize(Flat {
            path: String::new(),
            out: &mut one,
        })?;
        self.items.extend(one.into_iter().map(|(k, v)| {
            if k.is_empty() {
                v
            } else {
                format!("{k} = {v}")
            }
        }));
        Ok(())
    }

    fn done(self) -> Result<(), Fault> {
        self.out
            .push((self.path, format!("[{}]", self.items.join(", "))));
        Ok(())
    }
}

impl ser::SerializeSeq for Items<'_> {
    type Ok = ();
    type Error = Fault;
    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.item(value)
    }
    fn end(self) -> Result<(), Self::Error> {
        self.done()
    }
}

impl ser::SerializeTuple for Items<'_> {
    type Ok = ();
    type Error = Fault;
    fn serialize_element<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.item(value)
    }
    fn end(self) -> Result<(), Self::Error> {
        self.done()
    }
}

impl ser::SerializeTupleStruct for Items<'_> {
    type Ok = ();
    type Error = Fault;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.item(value)
    }
    fn end(self) -> Result<(), Self::Error> {
        self.done()
    }
}

impl ser::SerializeTupleVariant for Items<'_> {
    type Ok = ();
    type Error = Fault;
    fn serialize_field<T: ?Sized + Serialize>(&mut self, value: &T) -> Result<(), Self::Error> {
        self.item(value)
    }
    fn end(self) -> Result<(), Self::Error> {
        self.done()
    }
}

impl<'o> ser::Serializer for Flat<'o> {
    type Ok = ();
    type Error = Fault;
    type SerializeSeq = Items<'o>;
    type SerializeTuple = Items<'o>;
    type SerializeTupleStruct = Items<'o>;
    type SerializeTupleVariant = Items<'o>;
    type SerializeMap = Impossible<(), Fault>;
    type SerializeStruct = Fields<'o>;
    type SerializeStructVariant = Fields<'o>;

    fn serialize_bool(self, v: bool) -> Result<(), Self::Error> {
        self.leaf(v.to_string())
    }
    fn serialize_i8(self, v: i8) -> Result<(), Self::Error> {
        self.leaf(v.to_string())
    }
    fn serialize_i16(self, v: i16) -> Result<(), Self::Error> {
        self.leaf(v.to_string())
    }
    fn serialize_i32(self, v: i32) -> Result<(), Self::Error> {
        self.leaf(v.to_string())
    }
    fn serialize_i64(self, v: i64) -> Result<(), Self::Error> {
        self.leaf(v.to_string())
    }
    fn serialize_u8(self, v: u8) -> Result<(), Self::Error> {
        self.leaf(v.to_string())
    }
    fn serialize_u16(self, v: u16) -> Result<(), Self::Error> {
        self.leaf(v.to_string())
    }
    fn serialize_u32(self, v: u32) -> Result<(), Self::Error> {
        self.leaf(v.to_string())
    }
    fn serialize_u64(self, v: u64) -> Result<(), Self::Error> {
        self.leaf(v.to_string())
    }
    fn serialize_f32(self, v: f32) -> Result<(), Self::Error> {
        self.leaf(number(f64::from(v)))
    }
    fn serialize_f64(self, v: f64) -> Result<(), Self::Error> {
        self.leaf(number(v))
    }
    fn serialize_char(self, v: char) -> Result<(), Self::Error> {
        self.leaf(v.to_string())
    }
    fn serialize_str(self, v: &str) -> Result<(), Self::Error> {
        self.leaf(v.to_string())
    }
    fn serialize_bytes(self, _: &[u8]) -> Result<(), Self::Error> {
        Err(ser::Error::custom("bytes are not recorded"))
    }
    fn serialize_none(self) -> Result<(), Self::Error> {
        self.leaf("none".to_string())
    }
    fn serialize_some<T: ?Sized + Serialize>(self, value: &T) -> Result<(), Self::Error> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Result<(), Self::Error> {
        self.leaf("()".to_string())
    }
    fn serialize_unit_struct(self, name: &'static str) -> Result<(), Self::Error> {
        self.leaf(name.to_string())
    }
    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<(), Self::Error> {
        self.leaf(variant.to_string())
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), Self::Error> {
        let path = self.under(variant);
        value.serialize(Flat {
            path,
            out: self.out,
        })
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Items<'o>, Self::Error> {
        Ok(Items {
            path: self.path,
            out: self.out,
            items: Vec::new(),
        })
    }
    fn serialize_tuple(self, _: usize) -> Result<Items<'o>, Self::Error> {
        self.serialize_seq(None)
    }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Items<'o>, Self::Error> {
        self.serialize_seq(None)
    }
    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Items<'o>, Self::Error> {
        Ok(Items {
            path: self.under(variant),
            out: self.out,
            items: Vec::new(),
        })
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        Err(ser::Error::custom("maps are not recorded"))
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Fields<'o>, Self::Error> {
        Ok(Fields {
            path: self.path,
            out: self.out,
        })
    }
    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Fields<'o>, Self::Error> {
        // Which variant it is, then its fields under where it is.
        self.out.push((self.path.clone(), variant.to_string()));
        Ok(Fields {
            path: self.path,
            out: self.out,
        })
    }
}

/// The record writes every setting, an option left off as `none`, and its
/// numbers to a billionth.
#[test]
fn the_record_writes_every_setting() {
    let job = job(Some(NEW_JOB_TOLERANCE));
    let op = new_operation(&job, "spiral", "ball", None);
    let rows = flattened(&op.resolve(&job.tools["ball"], &job, None));
    let get = |key: &str| {
        rows.iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .unwrap_or_else(|| panic!("no row {key} in {rows:?}"))
    };
    assert_eq!(get("passes.tabs"), "none");
    assert_eq!(get("own"), "Spiral");
    assert_eq!(get("own.centre"), "AreasMiddle");
    assert_eq!(get("own.outer_radius"), "WholeArea");
    assert_eq!(get("slopes"), "[0, 90]");
    assert_eq!(get("tool.diameter"), "6");
    assert_eq!(number(0.1 + 0.2), "0.3");
    assert_eq!(number(-0.0), "0");
}
