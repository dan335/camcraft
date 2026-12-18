//! Models: which reader a file gets, what its numbers mean, and where a job's
//! model files are. A model is loaded once, as its file has it; each part of
//! a layout that places it elsewhere is that placed ([decision 0091]).
//!
//! [decision 0091]: ../../../docs/decisions/0091-layouts.md

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use camcraft_core::arrange::{Arrangement, Laid, LaidSheet, Outcome, Outlines, arrange};
use camcraft_core::control::Watch;
use camcraft_core::job::{Job, LayoutPart, LengthUnit, ModelDef, Shape, Transform};
use camcraft_core::run::RunError;
use camcraft_core::setup::Bodies;
use camcraft_geom::measure::{Measures, measure};
use camcraft_geom::mesh::{Aabb, TriMesh};
use camcraft_geom::topology::{Body, FaceSource};
use camcraft_import::step::{FileCheck, StepBody, StepError, read_step_body};
use camcraft_import::stl::{ImportError, Units, read_stl};
use glam::{DAffine3, DVec3};

use crate::fingerprint::content_of;
use crate::{SessionError, fs};

mod measures;
pub use measures::{MeasureKind, MeasureRow, measure_lines, measure_rows};

/// A model, loaded and measured: as its file has it, or a part of a layout,
/// placed where the layout puts it.
///
/// Where its copies stand is not the model's: a part a sheet arranges stands
/// where the job's [`Arrangement`] has it, which changes with the sheet while
/// the body stays as it is.
#[derive(Debug, Clone)]
pub struct Model {
    /// The triangles, in millimetres, and their faces, edges and vertices,
    /// where its file puts them or its part is placed: one body, however many
    /// copies of it stand.
    pub body: Body,
    /// The body's bounds, as it is placed.
    pub bounds: Aabb,
    /// The body where its file put it, to place it again from: never turned
    /// or scaled by the model's own [`ModelDef::matrix`], which `own` holds.
    pub file: Arc<Body>,
    /// The model's own turn and scale, as the job reads its file
    /// ([`ModelDef::matrix`]), which every placing of `file` comes after:
    /// `None` where it is read as drawn, so nothing is multiplied by it.
    pub own: Option<DAffine3>,
    /// Where it came from.
    pub path: String,
    /// What its file said when it was loaded, as the fingerprint takes a
    /// file's content ([`crate::fingerprint::content_of`]): the SHA-256 of
    /// the bytes its reader read, so the file is read once. None for a box,
    /// which has no file.
    pub content: Option<String>,
    /// What the model's numbers meant, as a person would say it.
    pub units: String,
    /// What loading did, in order, for a log.
    pub notes: Vec<String>,
    /// Anything about the import worth a person's attention.
    pub warnings: Vec<String>,
    /// The bodies of its file, in order, for a STEP file: whether the model
    /// is one of them or all of them, what its file holds. Empty for an STL
    /// and a box, which hold none.
    pub bodies: Vec<StepBody>,
    /// Its measures, worked out the first time they are asked for
    /// ([`Model::measures`]): a new one, placed elsewhere, has none yet.
    pub measured: Measured,
}

/// A model's measures, once worked out.
#[derive(Debug, Clone, Default)]
pub struct Measured(OnceLock<Option<Measures>>);

/// The grid a model's pockets are found on, in millimetres: fine enough that
/// a pocket's width is within it; a large model is seen coarser
/// ([`camcraft_geom::measure`]).
pub const MEASURE_PITCH: f64 = 0.25;

impl Model {
    /// The triangles, in millimetres.
    pub fn mesh(&self) -> &TriMesh {
        self.body.mesh()
    }

    /// Its smallest inside corners, its smallest hole and its deepest
    /// pocket, seen from above as it lies: for a model as its job reads its
    /// file, turned and scaled as the job says, before any layout. Worked
    /// out the first time they are asked for, not as it is loaded, so
    /// opening a job does not wait on them ([decision 0100]); `None` for a
    /// model with nothing to measure.
    ///
    /// [decision 0100]: ../../../docs/decisions/0100-a-models-measures.md
    pub fn measures(&self) -> Option<&Measures> {
        self.measured
            .0
            .get_or_init(|| measure(&self.body, DVec3::Z, MEASURE_PITCH))
            .as_ref()
    }

    /// The model placed by `transform` instead, without reading its file again:
    /// on top of its own turn and scale, from its file's body, so a body is
    /// never placed from one already placed.
    pub fn placed(&self, transform: &Transform) -> Result<Model, SessionError> {
        self.placed_by(match self.own {
            Some(own) => transform.matrix() * own,
            None => transform.matrix(),
        })
    }

    /// The model as `def` reads its file: turned and scaled about the file's
    /// origin where it says ([`ModelDef::matrix`]), and moved so its own
    /// origin is at 0, 0, 0 where it sets one ([`ModelDef::own`]); else as it
    /// is.
    pub fn read_as(self, def: &ModelDef) -> Result<Model, SessionError> {
        let Some(own) = def.own(self.file.mesh().vertices()) else {
            return Ok(self);
        };
        let mut model = self.placed_by(own)?;
        model.own = Some(own);
        let [x, y, z] = def.rotation;
        let e = model.bounds.extent();
        model.notes.push(format!(
            "turned {x}°, {y}°, {z}° about X, Y, Z and scaled {}× about its file's origin: \
             {:.1} x {:.1} x {:.1} mm",
            def.scale, e.x, e.y, e.z
        ));
        if def.origin.is_some() {
            let o = own.transform_point3(DVec3::ZERO);
            // Read with no job to hand, so in millimetres.
            model.notes.push(format!(
                "its origin set: its file's zero now at {}, in millimetres",
                camcraft_core::say::Lengths::MM.xyz(o)
            ));
        }
        Ok(model)
    }

    /// The model as `def` reads its file now, from what was read of it
    /// before: its file's body turned and scaled again, never read again. For
    /// a model whose own turn or scale has changed, and nothing else that
    /// reading depends on (its file, units, body and tolerance); what comes
    /// out is what [`load_job_model`] gives, as both place the same body by
    /// the same matrix.
    pub fn read_again_as(&self, def: &ModelDef) -> Result<Model, SessionError> {
        match def.own(self.file.mesh().vertices()) {
            Some(own) => self.with_body(self.file.placed(own)?, Some(own)),
            // As read, its body is its file's own, as `read_as` leaves it.
            None => self.with_body((*self.file).clone(), None),
        }
    }

    /// Its file's body placed by `matrix`, the rest as it is.
    fn placed_by(&self, matrix: DAffine3) -> Result<Model, SessionError> {
        self.with_body(self.file.placed(matrix)?, self.own)
    }

    /// The same model with `body`, placed from its file by `own` on top of
    /// any layout's placing.
    fn with_body(&self, body: Body, own: Option<DAffine3>) -> Result<Model, SessionError> {
        let bounds = body.mesh().bounds().ok_or(SessionError::EmptyModel)?;
        // Field by field: cloning the whole model would copy the body only to
        // throw it away.
        Ok(Model {
            body,
            bounds,
            file: Arc::clone(&self.file),
            own,
            measured: Default::default(),
            path: self.path.clone(),
            content: self.content.clone(),
            units: self.units.clone(),
            notes: self.notes.clone(),
            warnings: self.warnings.clone(),
            bodies: self.bodies.clone(),
        })
    }
}

/// A label for units, as a person would write them.
fn units_label(units: Units) -> &'static str {
    match units {
        Units::Millimetres => "mm",
        Units::Inches => "inch",
    }
}

/// Tessellation tolerance for a B-rep, from the machining tolerance.
///
/// The simulator verifies against this mesh, so the gap between it and the true
/// surface is error nothing downstream can see. A quarter keeps it a small part of
/// the budget without making tessellation the slow step.
fn tessellation_tolerance(tolerance: f64) -> f64 {
    tolerance / 4.0
}

/// The machining tolerance whose tessellation tolerance is `tessellation`: the
/// inverse of [`tessellation_tolerance`].
fn machining_tolerance(tessellation: f64) -> f64 {
    tessellation * 4.0
}

/// `x`, rounded up at its first significant figure below one, or to a whole
/// number from one: 0.0291 to 0.03. Float noise just past a step does not round
/// it up a whole step: 0.03 stays 0.03.
fn round_up(x: f64) -> f64 {
    if !(x.is_finite() && x > 0.0) {
        return x;
    }
    let mut scale = 1.0;
    while x * scale < 1.0 {
        scale *= 10.0;
    }
    ((x * scale) - 1e-9).ceil() / scale
}

/// Read a model, choosing the reader by extension.
///
/// An STL carries no units, so `units` is required for one. A STEP file states its
/// own, and `units`, if given, must agree with it. `body`, where given, is
/// which body of a STEP file to load, counted from one
/// ([`ModelDef::body`]); an STL has none. `tolerance` is the job's
/// machining tolerance; a STEP file is tessellated to a quarter of it.
pub fn load_model(
    path: &Path,
    units: Option<Units>,
    body: Option<u32>,
    tolerance: f64,
) -> Result<Model, SessionError> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let mut notes = Vec::new();
    let mut warnings = Vec::new();
    let mut bodies = Vec::new();
    let name = path.display().to_string();
    // The file is read once, here: what it holds is both loaded and, as its
    // content, kept for the fingerprint.
    let content;
    let which = body;
    let (body, label) = match ext.as_str() {
        "stl" => {
            if which.is_some() {
                return Err(SessionError::NoBodies);
            }
            let units = units.ok_or(SessionError::StlNeedsUnits)?;
            let bytes = std::fs::read(path).map_err(|source| ImportError::Io {
                path: name.clone(),
                source,
            })?;
            content = Some(content_of(&bytes));
            let (mesh, import) = read_stl(&name, bytes, units)?;
            if import.degenerate > 0 {
                warnings.push(format!(
                    "The model file has {}, with no area.",
                    camcraft_core::say::many(
                        import.degenerate,
                        "broken triangle",
                        "broken triangles"
                    )
                ));
            }
            notes.push(format!(
                "loaded {} triangles, {} vertices after welding",
                import.triangles, import.vertices
            ));
            // An STL file has no faces; they are found from the triangles.
            (Body::derived(mesh), units_label(units).to_string())
        }
        "step" | "stp" => {
            let started = std::time::Instant::now();
            let bytes = std::fs::read(path).map_err(|source| StepError::Io {
                path: name.clone(),
                source,
            })?;
            content = Some(content_of(&bytes));
            // Counted from one in a job, from nought by the reader.
            let index = match which {
                Some(0) => return Err(SessionError::BodyNought),
                Some(b) => Some(b as usize - 1),
                None => None,
            };
            let tessellation = tessellation_tolerance(tolerance);
            let (body, report) =
                read_step_body(&name, &bytes, tessellation, index).map_err(|e| match e {
                    StepError::FinerThanFile { edges, .. } => SessionError::TooFine {
                        least: round_up(machining_tolerance(edges)),
                        source: e,
                    },
                    StepError::KernelLimit { off, .. } => SessionError::TooFine {
                        least: round_up(machining_tolerance(off)),
                        source: e,
                    },
                    e => e.into(),
                })?;
            if let Some(said) = units
                && (said.to_mm() - report.unit.mm).abs() > 1e-9 * said.to_mm()
            {
                return Err(SessionError::UnitsDisagree {
                    said: units_label(said),
                    file: report.unit.name,
                });
            }
            if report.degenerate > 0 {
                warnings.push(format!(
                    "Turning the model's faces into triangles made {}, with no area.",
                    camcraft_core::say::many(
                        report.degenerate,
                        "broken triangle",
                        "broken triangles"
                    )
                ));
            }
            if let FileCheck::Skipped(why) = report.check {
                warnings.push(format!(
                    "The triangles made from the model were not checked against its exact shape: \
                     {why}."
                ));
            }
            notes.push(format!(
                "read STEP in {}: {} face(s) all meshed, {} triangles at {} mm, checked: {}",
                report.unit.name,
                report.faces,
                report.triangles,
                report.tolerance,
                match report.check {
                    FileCheck::Passed => "yes",
                    FileCheck::Skipped(_) => "NO",
                },
            ));
            notes.push(format!(
                "tessellated in {:.1} s",
                started.elapsed().as_secs_f64()
            ));
            if let Some(i) = index {
                let named = report
                    .bodies
                    .get(i)
                    .and_then(|b| b.name.as_deref())
                    .map(|n| format!(" ('{n}')"))
                    .unwrap_or_default();
                notes.push(format!(
                    "body {} of the file's {}{named}",
                    i + 1,
                    report.bodies.len()
                ));
            }
            bodies = report.bodies;
            (body, format!("{} (from file)", report.unit.name))
        }
        _ => return Err(SessionError::UnknownFormat(path.display().to_string())),
    };
    let t = body.topology();
    notes.push(format!(
        "topology: {} face(s) {}, {} edge(s), {} vertices",
        t.faces().len(),
        match t.source() {
            FaceSource::File => "from the file",
            FaceSource::Derived => "found from the triangles",
        },
        t.edges().len(),
        t.vertices().len()
    ));

    let bounds = body.mesh().bounds().ok_or(SessionError::EmptyModel)?;
    let extent = bounds.extent();
    notes.push(format!(
        "model is {:.1} x {:.1} x {:.1} mm",
        extent.x, extent.y, extent.z
    ));
    Ok(Model {
        file: Arc::new(body.clone()),
        own: None,
        measured: Default::default(),
        body,
        bounds,
        path: name,
        content,
        units: label,
        notes,
        warnings,
        bodies,
    })
}

/// A box `size` long in X, Y and Z, millimetres, its corner of least X, Y and
/// Z at the origin: a model a job describes instead of naming a file. Its six
/// sides are its faces, as a file's would be, so it is picked from and cut as
/// a box read from a file is.
pub fn box_model(size: [f64; 3]) -> Result<Model, SessionError> {
    let mesh = camcraft_geom::synthetic::cuboid(DVec3::ZERO, DVec3::from_array(size));
    // Two triangles a side, side by side: `cuboid` makes them in that order.
    let labels = (0..6).flat_map(|side| [side, side]).collect();
    let body = Body::with_faces(mesh, labels, 6).map_err(|_| SessionError::EmptyModel)?;
    let [x, y, z] = size;
    made_model(body, format!("a box {x} x {y} x {z} mm, made by the job"))
}

/// A solid `shape` a job describes instead of naming a file, its round faces
/// meshed to `tolerance` as a file's are, and each face's exact surface known
/// as a STEP file's is ([`camcraft_geom::shapes`]): a round one on Z0 about
/// the Z axis, a wedge with its corner of least X, Y and Z at the origin.
pub fn shape_model(shape: &Shape, tolerance: f64) -> Result<Model, SessionError> {
    use camcraft_geom::shapes;
    let body = match *shape {
        Shape::Cylinder { diameter, height } => shapes::cylinder(diameter, height, tolerance),
        Shape::Tube {
            outer,
            inner,
            height,
        } => shapes::tube(outer, inner, height, tolerance),
        Shape::Cone {
            bottom,
            top,
            height,
        } => shapes::cone(bottom, top, height, tolerance),
        Shape::Sphere { diameter } => shapes::sphere(diameter, tolerance),
        Shape::Dome { diameter } => shapes::dome(diameter, tolerance),
        Shape::Wedge {
            length,
            width,
            height,
        } => shapes::wedge(length, width, height),
    }
    .ok_or(SessionError::EmptyModel)?;
    let sizes: Vec<String> = shape
        .sizes()
        .iter()
        .map(|(key, v)| format!("{key} {v}"))
        .collect();
    made_model(
        body,
        format!(
            "a {} of {} mm, made by the job",
            shape.kind(),
            sizes.join(", ")
        ),
    )
}

/// A model the job makes, of `body`, with `note` saying what it is.
fn made_model(body: Body, note: String) -> Result<Model, SessionError> {
    let bounds = body.mesh().bounds().ok_or(SessionError::EmptyModel)?;
    Ok(Model {
        file: Arc::new(body.clone()),
        own: None,
        measured: Default::default(),
        body,
        bounds,
        path: String::new(),
        content: None,
        units: "mm".into(),
        notes: vec![note],
        warnings: Vec::new(),
        bodies: Vec::new(),
    })
}

/// The bodies of the model file at `path`, in order, listed without meshing
/// it ([`camcraft_import::step::step_bodies`]): a STEP file's, which may be
/// several parts drawn together; none for an STL, which has no bodies.
pub fn file_bodies(path: &Path) -> Result<Vec<StepBody>, SessionError> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "step" | "stp" => Ok(camcraft_import::step::step_bodies(path)?),
        _ => Ok(Vec::new()),
    }
}

/// What a model's units, as a job states them, mean to the reader.
pub fn units_of(unit: Option<LengthUnit>) -> Option<Units> {
    unit.map(|u| match u {
        LengthUnit::Mm => Units::Millimetres,
        LengthUnit::Inch => Units::Inches,
    })
}

/// Load one of a job's models, found relative to `job_dir`, at the job's
/// tolerance, as the model reads its file: in its units, and turned and
/// scaled where it says ([`Model::read_as`]).
pub fn load_job_model(
    job_dir: &Path,
    model: &ModelDef,
    tolerance: f64,
) -> Result<Model, SessionError> {
    let loaded = match (model.box_size, &model.shape) {
        (Some(size), _) => box_model(size),
        (None, Some(shape)) => shape_model(shape, tolerance),
        (None, None) => {
            let path = fs::resolve(job_dir, &model.path);
            if !path.exists() {
                return Err(SessionError::ModelMissing {
                    name: model.name.clone(),
                    path: path.display().to_string(),
                });
            }
            load_model(&path, units_of(model.units), model.body, tolerance)
        }
    };
    loaded
        .and_then(|m| m.read_as(model))
        .map_err(|e| SessionError::InModel {
            name: model.name.clone(),
            source: Box::new(e),
        })
}

/// Part `part` of `model`, as the model reads its file: the model itself where
/// the part is where the model puts it, else the model placed, for `placed`
/// to hold.
pub fn place_part(model: &Model, part: &LayoutPart) -> Result<Option<Model>, SessionError> {
    if part.transform == Transform::default() {
        return Ok(None);
    }
    model
        .placed(&part.transform)
        .map(Some)
        .map_err(|e| SessionError::InModel {
            name: part.model.clone(),
            source: Box::new(e),
        })
}

/// A job's models, loaded, by name, its parts placed elsewhere than their
/// files put them, by layout and place in its list, and where the job's sheets stand
/// them: what a run takes besides the job.
///
/// Collected from name and model pairs, the job has no sheets, and each model
/// is a part where its file puts it, standing once.
#[derive(Debug, Clone)]
pub struct Models<'a> {
    files: BTreeMap<&'a str, &'a Model>,
    placed: BTreeMap<(&'a str, usize), &'a Model>,
    arrangement: &'a Arrangement,
}

impl<'a> Models<'a> {
    /// The models `files`, by name, as their files have them, standing where
    /// `arrangement` has them.
    pub fn arranged(
        files: impl IntoIterator<Item = (&'a str, &'a Model)>,
        arrangement: &'a Arrangement,
    ) -> Self {
        Self {
            files: files.into_iter().collect(),
            placed: BTreeMap::new(),
            arrangement,
        }
    }

    /// The same, with `placed` the parts placed elsewhere than their files
    /// put them, by layout and place in its list.
    #[must_use]
    pub fn with_placed(
        mut self,
        placed: impl IntoIterator<Item = ((&'a str, usize), &'a Model)>,
    ) -> Self {
        self.placed.extend(placed);
        self
    }

    /// Model `name` as its file has it, if it is loaded.
    pub fn get(&self, name: &str) -> Option<&'a Model> {
        self.files.get(name).copied()
    }

    /// Layout `layout`'s part `part`, at `index` in its list, where it is
    /// placed: its model as its file has it where the part is where its file
    /// puts it, else the part placed, if it is given. `None` for a part
    /// placed elsewhere and not given, which is never taken for its file's.
    pub fn part(&self, layout: &str, index: usize, part: &LayoutPart) -> Option<&'a Model> {
        if part.transform == Transform::default() {
            return self.get(&part.model);
        }
        self.placed.get(&(layout, index)).copied()
    }

    /// Where the job's sheets stand their parts.
    pub fn arrangement(&self) -> &'a Arrangement {
        self.arrangement
    }

    /// Setup `index` of `job` as the engine takes it: each part of each
    /// layout it holds its body, as that layout places it, and where its
    /// copies stand, and each model as its file has it, for its fixtures.
    pub(crate) fn bodies(&self, job: &Job, index: usize) -> Bodies<'a> {
        let mut bodies = Bodies::default();
        for l in job
            .setups
            .get(index)
            .map(|s| job.layouts_of(s))
            .unwrap_or_default()
        {
            // Named by the files' own names, which live as long as the bodies.
            let parts: Vec<(usize, &'a str, &'a Body, &LayoutPart)> = l
                .parts
                .iter()
                .enumerate()
                .filter_map(|(i, p)| {
                    let body = &self.part(&l.name, i, p)?.body;
                    Some((i, *self.files.get_key_value(p.model.as_str())?.0, body, p))
                })
                .collect();
            bodies = bodies.and_arranged(parts, self.arrangement, &l.name);
        }
        bodies.with_files(self.files.iter().map(|(&n, &m)| (n, m.file.as_ref())))
    }
}

impl<'a> FromIterator<(&'a str, &'a Model)> for Models<'a> {
    /// Each model standing once, where its file puts it.
    fn from_iter<I: IntoIterator<Item = (&'a str, &'a Model)>>(models: I) -> Self {
        Self::arranged(models, Arrangement::none())
    }
}

/// A job's models loaded, by name, its parts placed, and its sheets arranged
/// with them.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// Each model as its file has it, by name.
    pub models: BTreeMap<String, Model>,
    /// Each part of a layout placed elsewhere than its file puts it, by
    /// layout and its place in the layout's list.
    pub placed: BTreeMap<(String, usize), Model>,
    /// Where the job's sheets stand their parts.
    pub arrangement: Arrangement,
}

/// Load every model the setups at `setups` use, each once however many use it,
/// found relative to `job_dir` at the job's tolerance, by name; place each
/// part of their layouts that is placed elsewhere than its file puts it;
/// then arrange the job's sheets with them. A sheet those setups use that
/// cannot be arranged is an error, named.
pub fn load_models(job: &Job, job_dir: &Path, setups: &[usize]) -> Result<Loaded, SessionError> {
    let mut models = BTreeMap::new();
    for &i in setups {
        for m in job.models_for(i) {
            if !models.contains_key(&m.name) {
                models.insert(m.name.clone(), load_job_model(job_dir, m, job.tolerance)?);
            }
        }
    }
    let mut placed = BTreeMap::new();
    let layouts: Vec<&str> = setups
        .iter()
        .filter_map(|&i| job.setups.get(i))
        .flat_map(|s| s.places.iter().map(|p| p.layout.as_str()))
        .collect();
    for layout in job
        .layouts
        .iter()
        .filter(|l| layouts.contains(&l.name.as_str()))
    {
        for (i, part) in layout.parts.iter().enumerate() {
            let key = (layout.name.clone(), i);
            if let Some(model) = models.get(&part.model)
                && !placed.contains_key(&key)
                && let Some(p) = place_part(model, part)?
            {
                placed.insert(key, p);
            }
        }
    }
    let arrangement = arrange_loaded(job, &models, &placed)?;
    for sheet in arrangement.sheets() {
        if let Laid::Failed(e) = &sheet.laid
            && layouts.contains(&sheet.layout.as_str())
        {
            return Err(SessionError::Arrange {
                stock: sheet.stock.clone(),
                source: e.clone(),
            });
        }
    }
    Ok(Loaded {
        models,
        placed,
        arrangement,
    })
}

/// `job`'s sheets arranged with the parts loaded: `models` as their files
/// have them, `placed` the parts placed elsewhere, by layout and place in
/// its list. A sheet's parts are by layout and model, a model a sheet
/// arranges being a part of its layout once.
fn arrange_loaded(
    job: &Job,
    models: &BTreeMap<String, Model>,
    placed: &BTreeMap<(String, usize), Model>,
) -> Result<Arrangement, SessionError> {
    let mut bodies: BTreeMap<(&str, &str), &Body> = BTreeMap::new();
    for layout in &job.layouts {
        for (i, part) in layout
            .parts
            .iter()
            .enumerate()
            .filter(|(_, p)| p.sheet.is_some())
        {
            let key = (layout.name.clone(), i);
            let model = match placed.get(&key) {
                Some(m) => Some(m),
                None if part.transform == Transform::default() => models.get(&part.model),
                None => None,
            };
            if let Some(m) = model {
                bodies.insert((layout.name.as_str(), part.model.as_str()), &m.body);
            }
        }
    }
    arrange(job, &bodies, &mut Outlines::default(), &Watch::default())
        .map_err(|_| SessionError::Run(RunError::Stopped))
}

impl Loaded {
    /// Each model file's content as it was loaded, by where `job`, in
    /// `job_dir`, finds it: what the programs made from these models are
    /// recorded as posted from ([`crate::plan_posting_with`],
    /// [`crate::fingerprint::known`]).
    pub fn contents(&self, job: &Job, job_dir: &Path) -> HashMap<PathBuf, String> {
        job.models
            .iter()
            .filter_map(|def| {
                let content = self.models.get(&def.name)?.content.clone()?;
                Some((fs::resolve(job_dir, &def.path), content))
            })
            .collect()
    }
}

/// Loaded models as a run takes them.
pub fn models_of(loaded: &Loaded) -> Models<'_> {
    Models::arranged(
        loaded.models.iter().map(|(n, m)| (n.as_str(), m)),
        &loaded.arrangement,
    )
    .with_placed(
        loaded
            .placed
            .iter()
            .map(|((l, i), m)| ((l.as_str(), *i), m)),
    )
}

/// What became of each part of sheet `sheet`, a line each, for a log: where
/// it stands, or why it was left out, and how much of the sheet they use.
pub fn sheet_notes(sheet: &LaidSheet) -> Vec<String> {
    let name = &sheet.stock;
    let (parts, used, length) = match &sheet.laid {
        Laid::Done {
            parts,
            used,
            length,
        } => (parts, used, length),
        Laid::Waiting(missing) => {
            return vec![format!(
                "sheet '{name}': not arranged, waiting for {}",
                quoted(missing.iter().map(String::as_str))
            )];
        }
        Laid::Failed(e) => return vec![format!("sheet '{name}': cannot be arranged: {e}")],
    };
    let (placed, copies) = sheet.placed();
    let mut out = vec![format!(
        "sheet '{name}': {placed} of {copies} part(s) placed, {used:.1} of {length:.1} mm used"
    )];
    for p in parts {
        // A part of one copy is named alone; of several, each copy by its
        // place among them.
        let n = p.copies.len();
        for (k, c) in p.copies.iter().enumerate() {
            let which = match n {
                1 => format!("'{}'", p.model),
                _ => format!("'{}' copy {} of {n}", p.model, k + 1),
            };
            out.push(match c.outcome {
                Outcome::Placed(s) => format!(
                    "sheet '{name}': {which} at ({:.3}, {:.3}, {:.3}), turned {}°",
                    s.offset.x,
                    s.offset.y,
                    s.offset.z,
                    s.turn.degrees()
                ),
                Outcome::TooLarge => format!(
                    "sheet '{name}': {which} left out: it does not fit inside the border at any \
                     turn it may take"
                ),
                Outcome::NoRoom => {
                    format!("sheet '{name}': {which} left out: there is no room left for it")
                }
            });
        }
    }
    out
}

/// `names`, each in quotes, as a list in a sentence: 'a', 'b' and 'c'.
pub(crate) fn quoted<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let all: Vec<String> = names.into_iter().map(|n| format!("'{n}'")).collect();
    match all.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => all.concat(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::test_support::fixture;

    #[test]
    fn the_reader_is_chosen_by_extension() {
        let err = load_model(Path::new("part.obj"), Some(Units::Millimetres), None, 0.05);
        assert!(matches!(err, Err(SessionError::UnknownFormat(_))));
    }

    #[test]
    fn an_stl_without_units_is_refused_before_it_is_read() {
        // The file does not exist: refusing must not depend on reading it.
        let err = load_model(Path::new("does-not-exist.stl"), None, None, 0.05);
        assert!(matches!(err, Err(SessionError::StlNeedsUnits)));
    }

    #[test]
    fn step_units_that_contradict_the_file_are_refused() {
        let err = load_model(
            &fixture("hinge_jig.step"),
            Some(Units::Millimetres),
            None,
            0.05,
        );
        match err {
            Err(SessionError::UnitsDisagree { said, file }) => {
                assert_eq!(said, "mm");
                assert_eq!(file, "inch");
            }
            other => panic!("expected a disagreement, got {other:?}"),
        }
    }

    /// Its edges stand 0.006 mm off the round they bound, which a machining
    /// tolerance of 0.01 meshes finer than: the message names the tolerance that
    /// reads it, 0.006 at a quarter, rounded up.
    #[test]
    fn a_tolerance_finer_than_the_file_names_one_that_reads_it() {
        let err = load_model(&fixture("round_edge_loose_fit.step"), None, None, 0.01);
        let Err(SessionError::TooFine { least, .. }) = &err else {
            panic!("expected the file to be too coarse, got {:?}", err.err());
        };
        assert!((least - 0.03).abs() < 1e-12, "{least}");
        let message = err.err().unwrap().to_string();
        assert!(
            message.ends_with("machining tolerance of 0.03 mm or coarser"),
            "{message}"
        );
    }

    #[test]
    fn round_up_keeps_one_figure() {
        for (x, want) in [
            (0.0291, 0.03),
            (0.024, 0.03),
            (0.03, 0.03),
            (0.2, 0.2),
            (1.2, 2.0),
        ] {
            assert!((round_up(x) - want).abs() < 1e-12, "{x}: {}", round_up(x));
        }
    }

    #[test]
    fn step_units_that_agree_are_accepted_and_the_file_decides() {
        let m = load_model(&fixture("hinge_jig.step"), Some(Units::Inches), None, 0.05).unwrap();
        assert_eq!(m.units, "inch (from file)");
        let m = load_model(&fixture("hinge_jig.step"), None, None, 0.05).unwrap();
        assert!((m.bounds.extent().x - 25.4).abs() < 0.1);
        assert!(m.notes.iter().any(|n| n.starts_with("read STEP in inch")));
    }

    /// A model is loaded where its file puts it; a part of it is placed where
    /// its layout puts it, keeping the file's body to be placed again from,
    /// and a part where the file puts it is the model as loaded.
    #[test]
    fn a_part_is_placed_where_its_layout_puts_it() {
        let def = ModelDef {
            expressions: Default::default(),
            box_size: None,
            shape: None,
            body: None,
            name: "hinge".into(),
            path: fixture("hinge_jig.step").display().to_string(),
            units: None,
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        };
        let at_file = load_job_model(Path::new("/"), &def, 0.05).unwrap();
        let mut part = camcraft_core::job::LayoutPart::of("hinge");
        assert!(place_part(&at_file, &part).unwrap().is_none());
        part.transform = Transform {
            position: [100.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 90.0],
            scale: [2.0; 3],
        };
        let placed = place_part(&at_file, &part).unwrap().unwrap();
        let (a, b) = (at_file.bounds.extent(), placed.bounds.extent());
        assert!(
            (b.x - 2.0 * a.y).abs() < 1e-6,
            "turned and doubled: {a} {b}"
        );
        assert!(
            (b.y - 2.0 * a.x).abs() < 1e-6,
            "turned and doubled: {a} {b}"
        );
        assert!((b.z - 2.0 * a.z).abs() < 1e-6, "doubled: {a} {b}");
        assert_eq!(*placed.file, at_file.body, "the file's body is kept");
        let back = placed.placed(&Transform::default()).unwrap();
        assert!(back.bounds.min.distance(at_file.bounds.min) < 1e-9);
        assert!(back.bounds.max.distance(at_file.bounds.max) < 1e-9);
    }

    /// A model its job reads turned and scaled is its file's body placed by
    /// that matrix, and keeps the file's body. A layout's transform goes on
    /// top, from the file's body, as the two as one. A face picked on the
    /// file, its point in the file's coordinates, is found on it by its
    /// number. Read as drawn, a model is not placed at all.
    #[test]
    fn a_model_reads_its_file_turned_and_scaled() {
        let def = |rotation: [f64; 3], scale: f64| ModelDef {
            expressions: Default::default(),
            box_size: None,
            shape: None,
            body: None,
            name: "hinge".into(),
            path: fixture("hinge_jig.step").display().to_string(),
            units: None,
            rotation,
            scale,
            origin: None,
        };
        let drawn = load_job_model(Path::new("/"), &def([0.0; 3], 1.0), 0.05).unwrap();
        assert!(drawn.own.is_none());
        assert_eq!(*drawn.file, drawn.body, "as drawn, the file's body");
        let turned_def = def([90.0, 0.0, 30.0], 2.0);
        let turned = load_job_model(Path::new("/"), &turned_def, 0.05).unwrap();
        let own = turned_def.matrix();
        assert_eq!(turned.own, Some(own));
        assert_eq!(*turned.file, drawn.body, "the file's body is kept");
        let file_points = drawn.mesh().vertices();
        for (p, q) in file_points.iter().zip(turned.mesh().vertices()) {
            assert_eq!(own.transform_point3(*p), *q);
        }
        let (a, b) = (drawn.bounds.extent(), turned.bounds.extent());
        // A quarter turn about X stands the file's Y up; the turn about Z
        // leaves it standing.
        assert!((b.z - 2.0 * a.y).abs() < 1e-9, "{a} {b}");
        assert!(
            turned
                .notes
                .iter()
                .any(|n| n.starts_with("turned 90°, 0°, 30°")),
            "{:?}",
            turned.notes
        );

        // A part at the file's place is the model as its job reads it.
        let mut part = camcraft_core::job::LayoutPart::of("hinge");
        assert!(place_part(&turned, &part).unwrap().is_none());
        part.transform = Transform {
            position: [100.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 90.0],
            scale: [1.0, 1.0, 3.0],
        };
        let placed = place_part(&turned, &part).unwrap().unwrap();
        let whole = part.transform.matrix() * own;
        for (p, q) in file_points.iter().zip(placed.mesh().vertices()) {
            assert_eq!(whole.transform_point3(*p), *q);
        }
        assert_eq!(placed.own, Some(own));

        // A face picked on the file is the same face of the placed model.
        let topology = drawn.body.topology();
        let last = topology.faces().len() - 1;
        for (face, f) in topology.faces().iter().enumerate() {
            if ![0, 3, last].contains(&face) {
                continue;
            }
            let first = *f.triangles.first().unwrap();
            let [p, q, r] = drawn.mesh().triangle(first as usize).unwrap();
            let face = u32::try_from(face).unwrap();
            let pick = camcraft_core::job::FeatureRef {
                model: "hinge".into(),
                index: face,
                at: ((p + q + r) / 3.0).to_array(),
            };
            let found =
                camcraft_core::setup::features::find_face(&placed.body, &pick, 1e-6).unwrap();
            assert_eq!(found.index, face);
        }
    }

    /// A model loaded, STEP or STL, has as its content what the fingerprint
    /// takes its file's to be, read from the bytes it was loaded from: so a
    /// front end that has loaded it and the command line, which reads the
    /// file, record the same, and one sees the other's as current. Placed
    /// again, it is the same file; a box has none.
    #[test]
    fn a_loaded_model_keeps_its_files_content() {
        let stl = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stl/dish.stl");
        for (path, units) in [
            (fixture("hinge_jig.step"), None),
            (stl, Some(Units::Millimetres)),
        ] {
            let m = load_model(&path, units, None, 0.05).unwrap();
            let read = crate::fingerprint::file_content(&path).unwrap();
            assert_eq!(m.content.as_deref(), Some(read.as_str()), "{path:?}");
            let moved = m
                .placed(&Transform {
                    position: [5.0, 0.0, 0.0],
                    ..Transform::default()
                })
                .unwrap();
            assert_eq!(moved.content, m.content);
        }
        assert_eq!(box_model([1.0; 3]).unwrap().content, None);
    }

    /// Each shape a job makes is loaded as a box is, with no file: where the
    /// job's sizes put it, its faces exact, said in its notes, and measured
    /// with the plain answers: no corner a tool must fit anywhere, and the
    /// tube's bore a hole through it as wide as its inside.
    #[test]
    fn each_shape_is_made_where_its_sizes_put_it() {
        use camcraft_core::job::LengthUnit;
        use glam::dvec3;
        let made = |shape: Shape| {
            let def = ModelDef {
                expressions: Default::default(),
                box_size: None,
                shape: Some(shape),
                body: None,
                name: shape.kind().into(),
                path: String::new(),
                units: None,
                rotation: [0.0; 3],
                scale: 1.0,
                origin: None,
            };
            load_job_model(Path::new("/"), &def, 0.05).unwrap()
        };
        let reach = [
            (dvec3(-25.0, -25.0, 0.0), dvec3(25.0, 25.0, 50.0)),
            (dvec3(-25.0, -25.0, 0.0), dvec3(25.0, 25.0, 50.0)),
            (dvec3(-25.0, -25.0, 0.0), dvec3(25.0, 25.0, 50.0)),
            (dvec3(-25.0, -25.0, 0.0), dvec3(25.0, 25.0, 50.0)),
            (dvec3(-25.0, -25.0, 0.0), dvec3(25.0, 25.0, 25.0)),
            (DVec3::ZERO, dvec3(100.0, 50.0, 25.0)),
        ];
        for (shape, (lo, hi)) in Shape::ALL.into_iter().zip(reach) {
            let m = made(shape);
            assert_eq!((m.bounds.min, m.bounds.max), (lo, hi), "{shape:?}");
            assert!(m.body.exact().is_some(), "{shape:?}");
            assert_eq!(m.content, None);
            assert!(
                m.notes
                    .first()
                    .is_some_and(|n| n.starts_with(&format!("a {} of ", shape.kind()))),
                "{:?}",
                m.notes
            );
            let lines = m.measure_lines(LengthUnit::Mm);
            let tube = matches!(shape, Shape::Tube { .. });
            let want = [
                "Wall corners: none",
                "Floor corners: none",
                if tube {
                    "Smallest hole: 30 mm across, 1 hole, through"
                } else {
                    "Holes: none"
                },
                "Pockets: none",
            ];
            for w in want {
                assert!(lines.iter().any(|l| l == w), "{shape:?}: {lines:?}");
            }
            assert!(!lines.iter().any(|l| l.contains("about")), "{lines:?}");
        }
        assert_eq!(
            made(Shape::ALL[0]).notes,
            ["a cylinder of diameter 50, height 50 mm, made by the job"]
        );
    }

    /// A model that is not where the job says is named, with where it was looked
    /// for.
    #[test]
    fn a_missing_model_is_named() {
        let m = ModelDef {
            expressions: Default::default(),
            box_size: None,
            shape: None,
            body: None,
            name: "gone".into(),
            path: "nowhere/part.step".into(),
            units: None,
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        };
        match load_job_model(Path::new("/tmp"), &m, 0.05) {
            Err(SessionError::ModelMissing { name, path }) => {
                assert_eq!(name, "gone");
                assert!(path.ends_with("nowhere/part.step"), "{path}");
            }
            other => panic!("expected a missing model, got {other:?}"),
        }
    }

    /// A model turned and scaled again from what was read of its file is
    /// what reading the file afresh, turned and scaled so, gives, point for
    /// point; and turned back to as drawn, its body is its file's own.
    #[test]
    fn read_again_is_read_afresh() {
        let mut def = ModelDef {
            expressions: Default::default(),
            box_size: None,
            shape: None,
            body: Some(2),
            name: "pin".into(),
            path: fixture("lego_3_pins.step").display().to_string(),
            units: None,
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        };
        let read = load_job_model(Path::new("/"), &def, 0.1).unwrap();
        def.rotation = [90.0, 0.0, 30.0];
        def.scale = 2.0;
        let fresh = load_job_model(Path::new("/"), &def, 0.1).unwrap();
        let again = read.read_again_as(&def).unwrap();
        assert_eq!(again.mesh().vertices(), fresh.mesh().vertices());
        assert_eq!(again.mesh().triangles(), fresh.mesh().triangles());
        assert_eq!(again.bounds, fresh.bounds);
        assert_eq!(again.own, fresh.own);
        assert_eq!(again.body.placement(), fresh.body.placement());
        def.rotation = [0.0; 3];
        def.scale = 1.0;
        let back = fresh.read_again_as(&def).unwrap();
        assert_eq!(back.mesh().vertices(), read.mesh().vertices());
        assert_eq!(back.own, None);
    }

    /// Picks stay on the model whatever its origin (decision 0117). A pick
    /// keeps its point where the model's file has it, and the origin, as
    /// the model's turn and scale, is in its body's placement: a corner and
    /// a face picked as drawn are found where the model now has them, the
    /// same corner and the same face, as its origin is set and changed. Its
    /// own origin picked on that corner puts the corner at 0, 0, 0.
    #[test]
    fn picks_stay_on_the_model_whatever_its_origin() {
        use camcraft_core::job::{Along, FeatureRef, OwnOrigin, PointRef, Snap};
        use camcraft_core::setup::features::{find_face, find_point};
        let mut def = ModelDef {
            expressions: Default::default(),
            box_size: None,
            shape: None,
            body: Some(2),
            name: "pin".into(),
            path: fixture("lego_3_pins.step").display().to_string(),
            units: None,
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        };
        let drawn = load_job_model(Path::new("/"), &def, 0.1).unwrap();
        let (t, mesh) = (drawn.body.topology(), drawn.mesh());
        let corner = t.vertices().get(3).unwrap().position;
        let point = PointRef {
            model: "pin".into(),
            snap: Snap::Vertex,
            index: 3,
            at: corner.to_array(),
        };
        let tri = *t.faces().first().unwrap().triangles.first().unwrap();
        let [a, b, c] = mesh.triangle(tri as usize).unwrap();
        let on_face = (a + b + c) / 3.0;
        let face = FeatureRef {
            model: "pin".into(),
            index: 0,
            at: on_face.to_array(),
        };
        def.rotation = [90.0, 0.0, 30.0];
        def.scale = 2.0;
        // The corner as the model turned has it, with no origin set: a
        // turn may number the corners again, and the pick finds it where it
        // is.
        let turned = drawn.read_again_as(&def).unwrap();
        let (_, at_first) = find_point(&turned.body, &point, 1e-6).unwrap();
        for origin in [
            None,
            Some(OwnOrigin::corner()),
            Some(OwnOrigin::BoxPoint {
                x: Along::Center,
                y: Along::Center,
                z: Along::Max,
            }),
            Some(OwnOrigin::Point {
                snap: Snap::Vertex,
                index: 3,
                at: corner.to_array(),
            }),
        ] {
            def.origin = origin;
            let m = drawn.read_again_as(&def).unwrap();
            let own = m.own.unwrap();
            let (p, found) = find_point(&m.body, &point, 1e-6).unwrap();
            assert_eq!(found.index, at_first.index, "{origin:?}");
            assert!(
                p.distance(own.transform_point3(corner)) < 1e-9,
                "{origin:?}"
            );
            let found = find_face(&m.body, &face, 1e-6).unwrap();
            assert_eq!(found.index, 0, "{origin:?}");
            if matches!(origin, Some(OwnOrigin::Point { .. })) {
                assert!(p.length() < 1e-9, "the corner picked is its zero: {p:?}");
            }
        }
    }

    /// One body of a file of five loads alone, where the file puts it, with
    /// its faces and the file's list of bodies; a body the file does not have
    /// is refused, saying how many it has, and an STL has none.
    #[test]
    fn one_body_of_a_file_loads_alone() {
        let pins = fixture("lego_3_pins.step");
        let mut def = ModelDef {
            expressions: Default::default(),
            box_size: None,
            shape: None,
            body: Some(2),
            name: "pin".into(),
            path: pins.display().to_string(),
            units: None,
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        };
        let m = load_job_model(Path::new("/"), &def, 0.1).unwrap();
        assert_eq!(m.bodies.len(), 5);
        let listed = m.bodies.get(1).unwrap();
        assert_eq!(listed.name.as_deref(), Some("Body2"));
        assert_eq!(m.body.topology().faces().len(), listed.faces);
        assert!(m.bounds.min.distance(listed.min) < 1e-9);
        assert!(m.bounds.max.distance(listed.max) < 1e-9);
        assert!(
            m.notes
                .iter()
                .any(|n| n == "body 2 of the file's 5 ('Body2')"),
            "{:?}",
            m.notes
        );
        def.body = Some(6);
        let why = load_job_model(Path::new("/"), &def, 0.1)
            .unwrap_err()
            .to_string();
        assert!(
            why.starts_with("model 'pin': ")
                && why.ends_with("holds 5 bodies, so it has no body 6"),
            "{why}"
        );
        let stl = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stl/dish.stl");
        assert!(matches!(
            load_model(&stl, Some(Units::Millimetres), Some(1), 0.05),
            Err(SessionError::NoBodies)
        ));
    }

    /// The fixtures whose shapes their README gives measure as it says: their
    /// smallest corners, holes and deepest pockets, none where there are
    /// none; a model's measures worked out once and kept.
    #[test]
    fn the_fixtures_measure_as_drawn() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let step = |name: &str| load_model(&fixture(name), None, None, 0.05).unwrap();

        let block = step("ops_block.step");
        let m = block.measures().unwrap();
        assert!(
            std::ptr::eq(m, block.measures().unwrap()),
            "worked out once"
        );
        assert!(
            close(m.walls.smallest.unwrap().radius, 6.0),
            "{:?}",
            m.walls
        );
        assert_eq!((m.walls.rounds, m.walls.sharp), (4, 0));
        assert!(m.feet.smallest.is_none());
        let hole = m.holes.smallest.unwrap();
        assert!(close(hole.diameter, 6.0) && !hole.through, "{hole:?}");
        assert_eq!((m.holes.count, m.holes.through), (3, 0));
        assert!(close(m.deepest.unwrap().depth, 12.0), "{:?}", m.deepest);
        assert_eq!(m.pockets, 4);

        let m = step("ops_2d.step").measures().cloned().unwrap();
        assert!(m.exact);
        assert!(
            close(m.walls.smallest.unwrap().radius, 4.0),
            "{:?}",
            m.walls
        );
        assert_eq!(
            (m.walls.smallest_count, m.walls.rounds, m.walls.sharp),
            (4, 8, 1)
        );
        assert!(
            close(m.holes.smallest.unwrap().diameter, 14.0),
            "{:?}",
            m.holes
        );
        assert_eq!((m.holes.count, m.holes.through), (3, 1));
        assert!(close(m.deepest.unwrap().depth, 10.0));
        assert_eq!(m.pockets, 7);

        // One of its faces came with no exact surface: about.
        let m = step("ops_3d.step").measures().cloned().unwrap();
        assert!(!m.exact);
        assert!(
            close(m.walls.smallest.unwrap().radius, 5.0),
            "{:?}",
            m.walls
        );
        assert!(
            (m.feet.smallest.unwrap().radius - 4.0).abs() < 0.01,
            "{:?}",
            m.feet
        );
        assert!(m.holes.smallest.is_none());
        assert!(close(m.deepest.unwrap().depth, 10.0));

        let m = step("cone_point.step").measures().cloned().unwrap();
        assert!(m.walls.smallest.is_none() && m.feet.smallest.is_none());
        assert!(m.holes.smallest.is_none() && m.deepest.is_none());
        assert_eq!((m.walls.sharp, m.holes.count, m.pockets), (0, 0, 0));

        let stl = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/stl/dish.stl");
        let dish = load_model(&stl, Some(Units::Millimetres), None, 0.05).unwrap();
        let m = dish.measures().unwrap();
        assert!(!m.exact);
        assert!(close(m.deepest.unwrap().depth, 10.0), "{:?}", m.deepest);
    }

    /// A model its job reads turned is measured as it lies turned: a
    /// quarter turn about Z gives the same figures, their places turned with
    /// it; upside down, its pockets open downwards and hold nothing.
    #[test]
    fn a_model_is_measured_as_its_job_turns_it() {
        let def = |rotation: [f64; 3]| ModelDef {
            expressions: Default::default(),
            box_size: None,
            shape: None,
            body: None,
            name: "block".into(),
            path: fixture("ops_block.step").display().to_string(),
            units: None,
            rotation,
            scale: 1.0,
            origin: None,
        };
        let drawn = load_job_model(Path::new("/"), &def([0.0; 3]), 0.05).unwrap();
        let turned_def = def([0.0, 0.0, 90.0]);
        let turned = load_job_model(Path::new("/"), &turned_def, 0.05).unwrap();
        let (a, b) = (drawn.measures().unwrap(), turned.measures().unwrap());
        let (ra, rb) = (a.walls.smallest.unwrap(), b.walls.smallest.unwrap());
        assert!((ra.radius - rb.radius).abs() < 1e-9);
        assert_eq!(
            (a.walls.rounds, a.holes.count, a.pockets),
            (b.walls.rounds, b.holes.count, b.pockets)
        );
        let (pa, pb) = (a.deepest.unwrap(), b.deepest.unwrap());
        assert!((pa.depth - pb.depth).abs() < 1e-9);
        // The deepest pockets are blind holes 6 across with flat floors, so
        // the deepest point may be anywhere on one of their floors: on a
        // floor of one of the model's, turned.
        let own = turned_def.matrix();
        assert!(
            a.all_pockets
                .iter()
                .any(|p| (p.depth - pb.depth).abs() < 1e-9
                    && own.transform_point3(p.at).distance(pb.at) < 6.0 + MEASURE_PITCH
                    && (own.transform_point3(p.at).z - pb.at.z).abs() < 1e-9),
            "{pb:?} {:?}",
            a.all_pockets
        );
        let upside_down = load_job_model(Path::new("/"), &def([180.0, 0.0, 0.0]), 0.05).unwrap();
        let m = upside_down.measures().unwrap();
        assert_eq!(m.pockets, 0, "{:?}", m.deepest);
        // A copy placed elsewhere is measured afresh, not as the model it
        // came from.
        let placed = drawn.placed_by(own).unwrap();
        assert!(placed.measured.0.get().is_none());
    }
}
