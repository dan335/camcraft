//! Every number field of a job's panels, and of the tool and machine
//! libraries, is held where the job's checks hold the setting it edits: a value
//! just inside the field's range leaves what the checks say of its thing as
//! it was, and one just outside is refused, by the checks or by reading it.

use camcraft_job::{
    FixedBox, FixturePlace, FixtureShape, Grain, HolderSegment, Job, LengthUnit, Machine, Material,
    MaterialKind, Place, Preset, StockSpec, StockToLeave, ToolKind, ToolSpec, settings,
};
use egui_kittest::Harness;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::tests_formulas::{drawn, every_panel, owners_job, panel};
use super::*;
use crate::document::NewFixture;
use camcraft_ui::measure::Measure;
use camcraft_ui::typed::Field;

/// The values just inside and just outside each end of `f`'s range, with
/// which end: a whole one's a count apart, another's a ten-thousandth of
/// the end, or of one where the end is smaller.
fn ends(f: &Field) -> Vec<(&'static str, f64, f64)> {
    let apart = |at: f64| {
        if f.whole {
            1.0
        } else {
            1e-4 * at.abs().max(1.0)
        }
    };
    let mut out = Vec::new();
    if let Some((at, open)) = f.least.filter(|(at, _)| at.is_finite()) {
        let d = apart(at);
        let (inside, outside) = if open { (at + d, at) } else { (at, at - d) };
        out.push(("least", inside, outside));
    }
    if let Some((at, open)) = f.most.filter(|(at, _)| at.is_finite()) {
        let d = apart(at);
        let (inside, outside) = if open { (at - d, at) } else { (at, at + d) };
        out.push(("most", inside, outside));
    }
    out
}

/// A thing as its file holds it, and read back from what a file holds.
trait AsFile: Sized {
    /// What its file holds.
    fn file(&self) -> toml::Table;
    /// It read from `text`, or why it cannot be.
    fn read(text: &str) -> Result<Self, String>;
}

impl AsFile for Job {
    fn file(&self) -> toml::Table {
        toml::from_str(&camcraft_session::job_text(self).unwrap()).unwrap()
    }
    fn read(text: &str) -> Result<Self, String> {
        camcraft_session::parse_job(text, "range").map_err(|e| e.to_string())
    }
}

/// A tool or a machine, as its library's file holds it.
impl<T: Serialize + DeserializeOwned> AsFile for Library<T> {
    fn file(&self) -> toml::Table {
        toml::Table::try_from(&self.0).unwrap()
    }
    fn read(text: &str) -> Result<Self, String> {
        toml::from_str(text).map(Library).map_err(|e| e.to_string())
    }
}

/// A thing of a library's.
struct Library<T>(T);

/// `thing` with the settings at `paths`, several named with commas, in it
/// `value`, as a file giving it is read: why not where no file giving it
/// is, as a count below nought.
fn with<T: AsFile>(thing: &T, paths: &str, value: f64, whole: bool) -> Result<T, String> {
    let mut table = thing.file();
    #[allow(clippy::cast_possible_truncation)]
    let value = if whole {
        toml::Value::Integer(value as i64)
    } else {
        toml::Value::Float(value)
    };
    for path in paths.split(',').map(str::trim) {
        // A tool's number in a machine's tool table is where it is there,
        // not a value: the tool is moved to it.
        if path.starts_with("tool_table.") {
            let tool = settings::at(&table, path).cloned();
            settings::put(&mut table, path, None);
            settings::put(&mut table, &format!("tool_table.{value}"), tool);
            continue;
        }
        settings::put(&mut table, path, Some(value.clone()));
    }
    T::read(&toml::to_string(&table).map_err(|e| e.to_string())?)
}

/// What a thing is checked by: what the checks say of it, nothing where
/// they take it.
type Said<'a, T> = &'a dyn Fn(&T) -> String;

/// Each end of each of `fields` that names a setting tried in `thing`, the
/// setting at what `place` gives for its form's thing and then its place
/// there: what is wrong put in `wrong`. How many ends were tried.
fn try_ends<T: AsFile>(
    (what, thing): (&str, &T),
    fields: &[Field],
    place: &dyn Fn(&Field) -> String,
    said: Said<'_, T>,
    wrong: &mut Vec<String>,
) -> usize {
    let before = said(thing);
    if !before.is_empty() {
        // Nothing could be told from what the checks say.
        wrong.push(format!("{what}: refused as it is: {before}"));
        return 0;
    }
    let mut tried = 0;
    for f in fields.iter().filter(|f| !f.derived) {
        let Some(setting) = &f.setting else {
            wrong.push(format!("{what}: a number field names no setting"));
            continue;
        };
        let at = format!("{}{}", place(f), f.prefix);
        let path = setting
            .split(',')
            .map(|s| format!("{at}{}", s.trim()))
            .collect::<Vec<_>>()
            .join(",");
        for (end, inside, outside) in ends(f) {
            tried += 1;
            match with(thing, &path, inside, f.whole).map(|t| said(&t)) {
                Ok(now) if now == before => {}
                Ok(now) => wrong.push(format!(
                    "{what}: {path} = {inside}, just inside its {end}: {now}"
                )),
                Err(why) => wrong.push(format!(
                    "{what}: {path} = {inside}, just inside its {end}, not read: {why}"
                )),
            }
            if with(thing, &path, outside, f.whole).is_ok_and(|t| said(&t) == before) {
                wrong.push(format!(
                    "{what}: {path} = {outside}, just outside its {end}: taken"
                ));
            }
        }
    }
    tried
}

/// `job` with no formulas: reading it would work each out over the value
/// put in its setting.
fn without_formulas(mut job: Job) -> Job {
    job.models.iter_mut().for_each(|m| m.expressions.clear());
    for l in &mut job.layouts {
        l.stocks.iter_mut().for_each(|s| s.expressions.clear());
        l.parts.iter_mut().for_each(|p| p.expressions.clear());
    }
    for setup in &mut job.setups {
        setup.expressions.clear();
        setup
            .operations
            .iter_mut()
            .for_each(|o| o.expressions.clear());
    }
    job
}

/// What the job's checks say of `job`.
fn job_said(job: &Job) -> String {
    job.validate()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default()
}

/// Where the thing a field's form edits is in the job, the panel showing
/// what is at `base`: a fixture is the first of its setup's, the job itself
/// at its top, a part on a sheet's panel the first of its layout's that the
/// sheet holds, and anything else what the panel shows.
fn in_job<'a>(base: &'a str, job: &'a Job) -> impl Fn(&Field) -> String + 'a {
    move |f: &Field| {
        let of = f.of.rsplit("::").next().unwrap_or_default();
        match of {
            "Job" => String::new(),
            "FixtureDef" => format!("{base}.fixture.0."),
            "LayoutPart" if base.contains(".stock.") => {
                let (layout, stock) = base.split_once(".stock.").unwrap_or_default();
                let l = layout
                    .rsplit('.')
                    .next()
                    .and_then(|k| k.parse::<usize>().ok())
                    .and_then(|k| job.layouts.get(k));
                let at = l.and_then(|l| {
                    let name = &l.stocks.get(stock.parse::<usize>().ok()?)?.name;
                    l.parts.iter().position(|p| p.sheet.as_ref() == Some(name))
                });
                format!("{layout}.part.{}.", at.unwrap_or(usize::MAX))
            }
            _ if base.is_empty() => String::new(),
            _ => format!("{base}."),
        }
    }
}

/// Every number field of every panel of a job is held to what the job's
/// checks hold its setting to: the job's own, a stock of each shape with a
/// wood given by its density and grain, a box and a model, a setup's tabs
/// with a box clamp and then a round one, and every operation tab of every
/// strategy.
#[test]
fn every_fields_range_is_the_checks() {
    let (mut doc, setup) = owners_job(LengthUnit::Mm);
    let boxed = doc.add_box();
    doc.job.setups[0].origin = camcraft_job::Origin::stock_corner().with_offset([1.0, 1.0, 1.0]);
    doc.job.layouts[0].stocks[0].spec = StockSpec::FixedBox(FixedBox {
        size: [30.0, 30.0, 10.0],
        models: Vec::new(),
        place: [
            Place::Min { offset: 1.0 },
            Place::At { coordinate: 2.0 },
            Place::Max { offset: 0.0 },
        ],
    });
    let wood = MaterialKind::ALL.into_iter().find(|k| k.is_wood()).unwrap();
    doc.job.layouts[0].stocks[0].material = Some(Material {
        density: Some(600.0),
        grain: Some(Grain::Angle(30.0)),
        ..Material::of(wood)
    });
    // Scaled, so its file gives each way's.
    for part in &mut doc.job.layouts[0].parts {
        part.transform.scale = [2.0; 3];
    }
    let mut h = panel(doc, Measure::Metric);
    let mut wrong = Vec::new();
    let mut tried = 0;
    let mut look = |h: &mut Harness<'_, Document>, what: &str, base: &str| {
        let fields = drawn(h);
        let job = without_formulas(h.state().job.clone());
        let place = in_job(base, &job);
        tried += try_ends((what, &job), &fields, &place, &job_said, &mut wrong);
    };
    h.state_mut().select(Selection::Job);
    look(&mut h, "job", "");
    // A setup's fixtures, a box clamp then a round one, each the only one.
    for new in [NewFixture::Box, NewFixture::Cylinder] {
        let doc = h.state_mut();
        doc.job.setups[0].fixtures.clear();
        doc.add_fixture(&setup, &new).unwrap();
        if let FixtureShape::Box { y, .. } | FixtureShape::Cylinder { y, .. } =
            &mut doc.job.setups[0].fixtures[0].shape
        {
            *y = FixturePlace::At { coordinate: 10.0 };
        }
        doc.select(Selection::Setup(setup.clone()));
        for k in 0..3_usize {
            h.ctx
                .data_mut(|d| d.insert_temp(egui::Id::new("setup-tab"), k));
            look(&mut h, &format!("{new:?} clamp, setup tab {k}"), "setup.0");
        }
    }
    h.state_mut().job.setups[0].fixtures.clear();
    every_panel(&mut h, (&setup, &boxed), &mut look);
    // A machine of the job's own, numbering the tool its program cuts with.
    let doc = h.state_mut();
    let machine = doc.job.machines[0].name.clone();
    let mut own = Machine::default();
    own.tool_numbers.insert("t".into(), 5);
    doc.job.put_machine(&machine, own);
    doc.select(Selection::Machine(machine));
    look(&mut h, "machine", "machine.0.spec");
    assert!(
        drawn(&mut h)
            .iter()
            .any(|f| f.setting.as_deref() == Some("tool_numbers.t")),
        "the machine's tool number is drawn"
    );
    let doc = h.state_mut();
    let (machine, setup) = doc.programs().remove(0);
    doc.select(Selection::Program(machine, setup));
    look(&mut h, "program", "machine.0.program.0");
    wrong.dedup();
    assert!(
        wrong.is_empty(),
        "fields held otherwise than the checks hold their settings:\n{}",
        wrong.join("\n")
    );
    assert!(tried > 300, "{tried} ends tried");
}

/// A segment of a holder or a nose that tapers, so its file gives both its
/// diameters.
pub(super) fn taper() -> HolderSegment {
    HolderSegment {
        upper_diameter: 32.0,
        ..HolderSegment::cylinder(20.0, 15.0)
    }
}

/// A tool of `kind` with every length, a tapering holder and a preset
/// given.
pub(super) fn full_tool(kind: ToolKind) -> ToolSpec {
    let holder = camcraft_session::builtin_holders()
        .into_iter()
        .next()
        .map(|h| camcraft_job::Holder {
            segments: vec![taper()],
            ..h
        });
    ToolSpec {
        kind,
        diameter: 6.0,
        corner: 1.0,
        flutes: Some(2),
        flute_length: Some(18.0),
        shoulder_length: Some(20.0),
        shank_diameter: Some(6.0),
        stickout: Some(25.0),
        overall_length: Some(50.0),
        holder,
        // What a cone and a thread mill cannot be without.
        angle: (kind == ToolKind::Cone).then_some(90.0),
        pitch: (kind == ToolKind::ThreadMill).then_some(1.0),
        presets: vec![Preset {
            name: "roughing".into(),
            rpm: Some(18_000),
            feed: Some(1000.0),
            plunge_feed: Some(300.0),
            ramp_feed: Some(500.0),
            ramp_angle: Some(3.0),
            stepdown: Some(2.0),
            stepover: Some(2.5),
            stock_to_leave: Some(StockToLeave {
                radial: 0.5,
                axial: 0.5,
            }),
            ..Preset::default()
        }],
        ..ToolSpec::default()
    }
}

/// Every number field of the tool library's editor, each kind of tool and
/// each tab, is held to what a tool's check holds its setting to: a
/// preset's, its first's.
#[test]
fn every_tool_fields_range_is_the_checks() {
    use crate::tools::editor::{WorkFor, tool_fields};
    let work_for = WorkFor {
        material: None,
        machine: None,
    };
    let mut wrong = Vec::new();
    let mut tried = 0;
    for kind in [
        ToolKind::Flat,
        ToolKind::Ball,
        ToolKind::Bullnose,
        ToolKind::Cone,
        ToolKind::Drill,
        ToolKind::ThreadMill,
    ] {
        for page in 0..5_usize {
            let mut fonts = false;
            let mut h = Harness::builder()
                .with_size(egui::vec2(720.0, 1000.0))
                .build_ui_state(
                    |ui, tool: &mut ToolSpec| {
                        if !fonts {
                            theme::apply(ui.ctx());
                            fonts = true;
                            return;
                        }
                        let id = ui.id().with("tool-page");
                        ui.data_mut(|d| d.insert_temp(id, page));
                        tool_fields(ui, tool, Measure::Metric, true, &work_for);
                    },
                    full_tool(kind),
                );
            let fields = drawn(&mut h);
            let tool = Library(h.state().clone());
            let place = |f: &Field| {
                if f.of.ends_with("::Preset") {
                    "presets.0.".to_string()
                } else {
                    String::new()
                }
            };
            let said = |t: &Library<ToolSpec>| {
                let faults = t.0.check();
                if faults.is_empty() {
                    String::new()
                } else {
                    format!("{faults:?}")
                }
            };
            let what = format!("{kind:?} tool, tab {page}");
            tried += try_ends((&what, &tool), &fields, &place, &said, &mut wrong);
        }
    }
    wrong.dedup();
    assert!(
        wrong.is_empty(),
        "fields held otherwise than a tool's check holds them:\n{}",
        wrong.join("\n")
    );
    assert!(tried > 50, "{tried} ends tried");
}

/// Every number field of the machine library's editor, each tab, is held to
/// what a machine's check holds its setting to.
#[test]
fn every_machine_fields_range_is_the_checks() {
    use crate::machines::editor::machine_fields;
    let machine = Machine {
        min_rpm: Some(6000),
        max_rpm: Some(24_000),
        rated_rpm: Some(12_000),
        power: Some(2.2),
        fastest_feed: Some(5000.0),
        motion: camcraft_session::motion_kinds()
            .into_iter()
            .next()
            .map(|k| k.motion),
        nose: vec![taper()],
        tool_table: std::iter::once((
            3,
            camcraft_job::TableTool::of("flat-6", &ToolSpec::default()),
        ))
        .collect(),
        ..Machine::default()
    };
    let mut wrong = Vec::new();
    let mut numbered = false;
    let mut tried = 0;
    for page in 0..5_usize {
        let mut fonts = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(720.0, 1000.0))
            .build_ui_state(
                |ui, machine: &mut Machine| {
                    if !fonts {
                        theme::apply(ui.ctx());
                        fonts = true;
                        return;
                    }
                    let id = ui.id().with("machine-page");
                    ui.data_mut(|d| d.insert_temp(id, page));
                    machine_fields(ui, machine, None, Measure::Metric);
                },
                machine.clone(),
            );
        let fields = drawn(&mut h);
        numbered |= (fields.iter()).any(|f| f.setting.as_deref() == Some("tool_table.3"));
        let now = Library(h.state().clone());
        let said = |m: &Library<Machine>| m.0.fault().map(|f| format!("{f:?}")).unwrap_or_default();
        let what = format!("machine, tab {page}");
        tried += try_ends(
            (&what, &now),
            &fields,
            &|_| String::new(),
            &said,
            &mut wrong,
        );
    }
    wrong.dedup();
    assert!(
        wrong.is_empty(),
        "fields held otherwise than a machine's check holds them:\n{}",
        wrong.join("\n")
    );
    assert!(tried > 15, "{tried} ends tried");
    assert!(
        numbered,
        "a tool's number in the tool table is among them, T0 refused"
    );
}
