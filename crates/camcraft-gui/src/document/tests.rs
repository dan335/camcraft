//! The document's tests: editing, renaming, undo, what runs, and when a result
//! is out of date.

use super::*;
use camcraft_engine::run::{Plan, RunError, Stage};
use camcraft_job::{Files, LayoutPart, Origin, Preset, StrategySpec, ToolSpec};
use camcraft_session::Ran;
use camcraft_toolpath::control::Control;
use glam::DVec3;

use camcraft_view::scene::{Playhead, Scene};
use camcraft_view::viewport::OutlineKind;

/// What the worker hands back for a run of `job`'s first setup, its models found
/// from `dir`: what the run made, with its toolpaths laid out for drawing.
/// Start a run of setup `name`, as the app does, generating everything.
pub(super) fn start(doc: &mut Document, name: &str) -> u64 {
    let operations = doc.setup(name).map_or(0, |s| s.operations.len());
    doc.started(name, Control::new(operations), &[])
}

pub(super) fn ran_zero(job: &Job, dir: &Path) -> Result<(Ran, Scene), SessionError> {
    let ran = crate::test_jobs::run_setup_zero(job, dir);
    let scene = crate::from_run::scene_of(
        job,
        &job.setups[0],
        job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    Ok((ran, scene))
}

/// The example, cutting the small fixture so a test runs quickly, with its
/// models found from the folder returned.
pub(super) fn quick_example() -> (Document, PathBuf) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let text = std::fs::read_to_string(dir.join("rail-jig.camcraft")).unwrap();
    let text = text.replace("sled_base.step", "hinge_jig.step");
    let job = camcraft_session::parse_job(&text, "rail-jig").unwrap();
    (
        Document::opened(1, Some(dir.join("rail-jig.camcraft")), job),
        dir,
    )
}

fn example() -> Document {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rail-jig.camcraft");
    let job = camcraft_session::read_job(&path).unwrap();
    Document::opened(1, Some(path), job)
}

/// `mesh` as a model read from a file of millimetres.
fn model_of(mesh: camcraft_geom::mesh::TriMesh) -> (Arc<Model>, Arc<MeshBvh>) {
    let body = camcraft_geom::topology::Body::derived(mesh);
    let bvh = Arc::new(MeshBvh::new(body.mesh()));
    let model = Arc::new(Model {
        bounds: body.mesh().bounds().unwrap(),
        file: Arc::new(body.clone()),
        own: None,
        measured: Default::default(),
        body,
        path: "p.stl".into(),
        content: None,
        units: "mm".into(),
        notes: Vec::new(),
        warnings: Vec::new(),
        bodies: Vec::new(),
    });
    (model, bvh)
}

/// `job` opened, its one model `mesh` rather than what its file holds.
pub(crate) fn opened_on(job: Job, mesh: camcraft_geom::mesh::TriMesh) -> Document {
    job.validate().unwrap();
    let mut doc = Document::opened(1, None, job);
    let [load] = doc.wanted_loads().try_into().unwrap();
    doc.loading(&load.what, load.key.clone());
    doc.loaded(&load.what, &load.key, Ok(model_of(mesh)));
    assert!(doc.wanted_loads().is_empty());
    doc
}

/// A small plate cut from both sides (`two_sides.toml`), as `edit` leaves it,
/// opened, its model loaded: the top faced, cleared round and its walls cut,
/// and the bottom, which starts from what that left, cut out.
pub(crate) fn two_sides(edit: impl FnOnce(&mut Job)) -> Document {
    let mut job = camcraft_session::parse_job(include_str!("two_sides.toml"), "two-sides").unwrap();
    edit(&mut job);
    opened_on(job, camcraft_geom::parts::plate::mesh())
}

/// A new job whose setup machines a plate with a hole, the one part of its
/// layout, loaded as if from disk.
pub(crate) fn with_plate() -> (Document, String) {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    let def = ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "p".into(),
        path: "p.stl".into(),
        units: Some(LengthUnit::Mm),
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    };
    let (model, bvh) = model_of(camcraft_geom::synthetic::plate_with_hole(
        20.0, 5.0, 4.0, 32,
    ));
    let key = ModelKey::of(&doc.dir(), &def, doc.job.tolerance);
    doc.models
        .insert("p".into(), ModelSlot::Ready(key, model, bvh));
    doc.job.models.push(def);
    doc.job.layouts[0].parts.push(LayoutPart::of("p"));
    let setup = doc.job.setups[0].name.clone();
    (doc, setup)
}

/// `doc`'s models loaded as the app loads them: each file read once by
/// itself, then each part its layout moves placed from it.
pub(crate) fn load_all(doc: &mut Document) {
    let dir = doc.dir();
    loop {
        let wanted = doc.wanted_loads();
        if wanted.is_empty() {
            break;
        }
        for Load {
            what,
            def,
            key,
            how,
        } in wanted
        {
            doc.loading(&what, key.clone());
            let loaded = match how {
                Wanted::Read => camcraft_session::load_job_model(&dir, &def, doc.job.tolerance),
                Wanted::Again(model) => model.read_again_as(&def),
                Wanted::Place(model, transform) => model.placed(&transform),
            }
            .map(|m| {
                let bvh = Arc::new(MeshBvh::new(m.mesh()));
                (Arc::new(m), bvh)
            });
            doc.loaded(&what, &key, loaded);
        }
    }
}

/// Whether `drawn` is `was` moved by `by`, point for point, to a millionth
/// of a millimetre.
fn moved_by(
    drawn: &camcraft_geom::topology::Body,
    was: &camcraft_geom::topology::Body,
    by: glam::DAffine3,
) -> bool {
    drawn.mesh().vertices().len() == was.mesh().vertices().len()
        && drawn
            .mesh()
            .vertices()
            .iter()
            .zip(was.mesh().vertices())
            .all(|(d, w)| d.distance(by.transform_point3(*w)) < 1e-6)
}

/// The public file of five pins, `Body1` to `Body5`.
fn pins() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/step/lego_3_pins.step")
}

/// A job of model `name`, body `body` of the pins' file (the whole of it for
/// `None`), loaded as the app would load it, its one setup machining it.
pub(crate) fn with_pins(name: &str, body: Option<u32>) -> Document {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    let tolerance = 0.1;
    doc.job.tolerance = tolerance;
    let def = ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body,
        name: name.into(),
        path: pins().display().to_string(),
        units: None,
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    };
    let model =
        camcraft_session::load_job_model(std::path::Path::new("/"), &def, tolerance).unwrap();
    let bvh = Arc::new(MeshBvh::new(model.body.mesh()));
    let key = ModelKey::of(&doc.dir(), &def, tolerance);
    doc.models
        .insert(name.into(), ModelSlot::Ready(key, Arc::new(model), bvh));
    doc.job.models.push(def);
    doc.job.layouts[0].parts.push(LayoutPart::of(name));
    doc
}

/// Moving the work zero moves everything drawn, by as much the other way:
/// the setup made ready says so, so the view can stay on the part.
#[test]
fn a_moved_work_zero_says_how_far_the_drawing_moved() {
    let (mut doc, setup) = with_plate();
    doc.job.setups[0].origin = Origin::ModelOrigin { offset: [0.0; 3] };
    assert_eq!(
        doc.refresh_ready(&setup),
        None,
        "the first ready moves nothing"
    );
    doc.job.setups[0].origin = Origin::ModelOrigin {
        offset: [1.0, 2.0, 5.0],
    };
    assert_eq!(
        doc.refresh_ready(&setup),
        Some(DVec3::new(-1.0, -2.0, -5.0))
    );
    assert_eq!(doc.refresh_ready(&setup), None, "nothing changed since");
    // Turned over, the picture changes altogether: nothing to keep.
    doc.job.setups[0].places[0].orientation = doc.job.setups[0].places[0].orientation.flipped();
    assert_eq!(doc.refresh_ready(&setup), None);
}

/// A made-ready setup's part's shadow is asked of a worker, once, and nothing here casts
/// it: the silhouette waits for it, and is then the one the engine works out.
/// Kept in the setup's turned frame, it serves a setup made ready again with the
/// work zero moved, or the stock changed, and a run, without casting it again;
/// one turned another way is cast afresh, and one that cannot be cast says
/// why, and is not asked for again.
#[test]
fn a_ready_setups_shadow_is_cast_off_the_window_once() {
    let (mut doc, setup) = with_plate();
    doc.refresh_ready(&setup);
    let wanted = doc.shadows_wanted();
    assert_eq!(wanted.len(), 1);
    let (key, prepared) = wanted.into_iter().next().unwrap();
    let ready = |doc: &Document| doc.setups[&setup].ready.clone().unwrap();
    assert_eq!(
        ready(&doc).silhouette(),
        Ok(None),
        "waits, and casts nothing"
    );
    assert!(prepared.cast_shadow().is_none());
    assert!(doc.turned_shadow(0).is_none());

    doc.casting(key);
    assert!(doc.shadows_wanted().is_empty(), "one at a time");
    // Laid out again meanwhile, from another work zero.
    doc.job.setups[0].origin = Origin::ModelOrigin {
        offset: [1.0, 2.5, 0.0],
    };
    doc.refresh_ready(&setup);
    assert!(doc.shadows_wanted().is_empty());

    // The worker casts it into the setup made ready it was sent, the old one, and hands
    // it back turned: the new setup made ready takes it, moved, and nothing more is cast.
    prepared.shadow().unwrap();
    doc.cast(key, Ok(Arc::new(prepared.turned_shadow().unwrap())));
    assert!(doc.shadows_wanted().is_empty(), "taken, not cast again");
    let laid = ready(&doc);
    let cast = laid.silhouette().unwrap().unwrap();
    let moved = laid.prepared.clone().unwrap();
    let fresh = camcraft_engine::setup::features::silhouette(&moved.part).unwrap();
    assert!(cast.difference(&fresh).unwrap().area() < 1e-9);
    assert!(fresh.difference(cast).unwrap().area() < 1e-9);
    // The plate, less its hole.
    let hole = std::f64::consts::PI * 16.0;
    assert!(
        (cast.area() - (1600.0 - hole)).abs() < 5.0,
        "{}",
        cast.area()
    );
    // A run of it takes it too.
    assert!(doc.turned_shadow(0).is_some());

    // Another stock: laid out again, with the shadow at once.
    doc.job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: Vec::new(),
        margin: [5.0, 5.0, 1.0],
        below: 0.0,
    };
    doc.refresh_ready(&setup);
    assert!(doc.shadows_wanted().is_empty());
    assert!(ready(&doc).silhouette().unwrap().is_some());

    // Turned over, the part casts another shadow, asked for afresh; one that
    // cannot be cast says why, and is not asked for again.
    doc.job.setups[0].places[0].orientation = doc.job.setups[0].places[0].orientation.flipped();
    doc.refresh_ready(&setup);
    let (failing, _) = doc.shadows_wanted().into_iter().next().unwrap();
    doc.casting(failing);
    doc.cast(failing, Err("too tangled".into()));
    assert!(doc.shadows_wanted().is_empty());
    assert_eq!(
        ready(&doc).silhouette(),
        Err("the part's silhouette: too tangled".into())
    );
}

/// A part of the setup's layout the setup does not machine casts no shadow,
/// so machining it casts the part's shadow afresh, with it. The shadow was
/// kept by every part the stock was around: one cast before the part was
/// machined was taken after, and a silhouette boundary left out every copy of
/// the part (a user's sheet of two trays, two copies each, cut only one
/// tray's two).
#[test]
fn a_model_added_from_the_stock_casts_the_shadow_again() {
    let (mut doc, setup) = with_plate();
    // A second plate beside the first, a part of the layout, not yet machined.
    let def = ModelDef {
        expressions: Default::default(),
        box_size: None,
        shape: None,
        body: None,
        name: "q".into(),
        path: "q.stl".into(),
        units: Some(LengthUnit::Mm),
        rotation: [0.0; 3],
        scale: 1.0,
        origin: None,
    };
    let mesh = camcraft_geom::synthetic::plate_with_hole(20.0, 5.0, 4.0, 32)
        .mapped(|p| p + DVec3::new(60.0, 0.0, 0.0))
        .unwrap();
    let body = camcraft_geom::topology::Body::derived(mesh);
    let bvh = Arc::new(MeshBvh::new(body.mesh()));
    let model = Arc::new(Model {
        bounds: body.mesh().bounds().unwrap(),
        file: Arc::new(body.clone()),
        own: None,
        measured: Default::default(),
        body,
        path: "q.stl".into(),
        content: None,
        units: "mm".into(),
        notes: Vec::new(),
        warnings: Vec::new(),
        bodies: Vec::new(),
    });
    let key = ModelKey::of(&doc.dir(), &def, doc.job.tolerance);
    doc.models
        .insert("q".into(), ModelSlot::Ready(key, model, bvh));
    doc.job.models.push(def);
    doc.job.layouts[0].parts.push(LayoutPart::of("q"));
    doc.job.setups[0].models = vec!["p".into()];
    doc.job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: Vec::new(),
        margin: [5.0, 5.0, 1.0],
        below: 0.0,
    };
    let silhouette = |doc: &Document| {
        let ready = doc.setups[&setup].ready.clone().unwrap();
        ready.silhouette().unwrap().cloned()
    };
    let cast_wanted = |doc: &mut Document| {
        let wanted = doc.shadows_wanted();
        assert_eq!(wanted.len(), 1, "one shadow to cast");
        let (key, prepared) = wanted.into_iter().next().unwrap();
        doc.casting(key);
        prepared.shadow().unwrap();
        doc.cast(key, Ok(Arc::new(prepared.turned_shadow().unwrap())));
    };
    let plate = 1600.0 - std::f64::consts::PI * 16.0;

    doc.refresh_ready(&setup);
    cast_wanted(&mut doc);
    let one = silhouette(&doc).unwrap();
    assert!((one.area() - plate).abs() < 5.0, "{}", one.area());

    assert!(doc.set_machined(&setup, "q", true));
    doc.refresh_ready(&setup);
    assert!(
        doc.turned_shadow(0).is_none(),
        "nothing kept for a run of it"
    );
    assert_eq!(silhouette(&doc), None, "the one-plate shadow is not taken");
    cast_wanted(&mut doc);
    let two = silhouette(&doc).unwrap();
    assert!((two.area() - 2.0 * plate).abs() < 10.0, "{}", two.area());
}

/// A work zero picked on something no longer there still draws the part, from
/// the model's own zero and without axes, so it can be picked again.
#[test]
fn a_lost_work_zero_still_shows_the_part() {
    use camcraft_job::{PointRef, Snap};
    let (mut doc, setup) = with_plate();
    doc.job.setups[0].origin = Origin::Point {
        point: PointRef {
            model: "p".into(),
            snap: Snap::Vertex,
            index: 0,
            at: [99.0, 99.0, 99.0],
        },
        offset: [0.0; 3],
    };
    doc.refresh_ready(&setup);
    let ready = doc.setups[&setup].ready.as_ref().unwrap();
    let p = ready.prepared.as_ref().unwrap();
    assert!(p.places[0].frame.origin.length() < 1e-12);
    assert!(!ready.outline.is_empty());
    assert!(ready.outline.iter().all(|l| l.kind == OutlineKind::Stock));
}

/// A grain given to the stock is drawn across its underside, along the grain as
/// the setup turns it, without laying the setup out again; taken away, it
/// goes. What the stock is made of changes nothing laid out.
#[test]
fn a_stocks_grain_is_drawn_on_its_underside() {
    use camcraft_job::{Grain, GrainAxis, Material, MaterialKind};
    let (mut doc, setup) = with_plate();
    doc.refresh_ready(&setup);
    let ready = |doc: &Document| doc.setups[&setup].ready.clone().unwrap();
    let key = ready(&doc).key;
    let grain = |doc: &Document| -> Vec<_> {
        ready(doc)
            .outline
            .iter()
            .filter(|l| l.kind == OutlineKind::Grain)
            .copied()
            .collect()
    };
    assert!(grain(&doc).is_empty());
    doc.job.layouts[0].stocks[0].material = Some(Material {
        grain: Some(Grain::Along(GrainAxis::Y)),
        ..Material::of(MaterialKind::Hardwood)
    });
    doc.refresh_ready(&setup);
    assert_eq!(ready(&doc).key, key, "laid out again");
    let lines = grain(&doc);
    let under = ready(&doc).prepared.as_ref().unwrap().stock_bounds().min.z;
    assert!(lines.len() > 8, "{}", lines.len());
    for l in &lines {
        let d = l.b - l.a;
        assert!(d.x.abs() < 1e-9 && d.y.abs() > 0.0, "{l:?}");
        assert!((l.a.z - under).abs() < 1e-9 && (l.b.z - under).abs() < 1e-9);
    }
    doc.job.layouts[0].stocks[0].material = Some(Material::of(MaterialKind::Mdf));
    doc.refresh_ready(&setup);
    assert!(grain(&doc).is_empty());
    assert_eq!(ready(&doc).key, key);
}

/// A new job is Layout 1 with Stock 1, and Setup 1 holding Layout 1.
#[test]
fn a_new_job_is_one_setup_holding_one_layout_of_one_stock() {
    let doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    assert_eq!(doc.title(), "Untitled");
    assert!(!doc.dirty());
    assert_eq!(doc.job.setups.len(), 1);
    assert_eq!(doc.job.layouts.len(), 1);
    assert_eq!(doc.job.layouts[0].name, "Layout 1");
    assert_eq!(doc.job.layouts[0].stocks[0].name, "Stock 1");
    assert!(doc.job.layouts[0].parts.is_empty());
    assert_eq!(doc.job.setups[0].name, "Setup 1");
    assert_eq!(doc.job.setups[0].layout(), Some("Layout 1"));
    assert!(doc.job.check_common().is_ok());
}

/// A new setup, the new job's and one added, has its work zero on the
/// stock's front-left corner at its bottom, where it stands on the bed, and
/// is marked changed when it is moved from there. A setup that leaves its
/// work zero out, as a job file may, still has the model's own zero.
#[test]
fn a_new_setup_is_zeroed_on_the_stocks_bottom() {
    use camcraft_job::{Along, BoxOf};
    let bed = Origin::BoxPoint {
        of: BoxOf::Stock,
        x: Along::Min,
        y: Along::Min,
        z: Along::Min,
        offset: [0.0; 3],
    };
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    assert_eq!(doc.job.setups[0].origin, bed);
    let added = doc.add_setup();
    assert_eq!(doc.setup(&added).unwrap().origin, bed);
    assert_eq!(doc.setup_defaults(&added).unwrap().origin, bed);
    assert_eq!(
        camcraft_job::Setup::new("left out").origin,
        Origin::ModelOrigin { offset: [0.0; 3] }
    );
}

/// A new job is posted by one NC program, for Masso, as one program for each
/// setup, and its file says so; a setup added, or a copy of one, is written
/// by it too, the copy as the original is; a setup renamed or removed is
/// carried through it, as an operation is. A job read from a file that does
/// not say is posted one program per operation, and saved without saying.
#[test]
fn a_new_setup_is_one_program_and_a_file_keeps_its_own() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    assert_eq!(doc.job.machines.len(), 1);
    assert_eq!(doc.job.machines[0].files, Files::PerSetup);
    assert!(doc.job.machines[0].cuts("Setup 1"));
    let added = doc.add_setup();
    assert!(doc.job.machines[0].cuts(&added));
    doc.job.machines[0].programs[0].wcs = 56;
    let copy = doc.duplicate_setup("Setup 1").unwrap();
    assert_eq!(doc.job.machines[0].program(&copy).unwrap().wcs, 56);
    let text = camcraft_session::job_text(&doc.job).unwrap();
    assert_eq!(text.matches("files = \"per-setup\"").count(), 1, "{text}");
    assert_eq!(text.matches("[[machine.program]]").count(), 3, "{text}");
    doc.rename_setup(&added, "renamed").unwrap();
    assert!(doc.job.machines[0].cuts("renamed"));
    doc.remove_setup(&copy);
    assert!(!doc.job.machines[0].cuts(&copy));
    doc.job.check_machines().unwrap();

    let read = example();
    assert!(
        read.job
            .machines
            .iter()
            .all(|o| o.files == Files::PerOperation)
    );
    let text = camcraft_session::job_text(&read.job).unwrap();
    assert!(!text.contains("files"), "{text}");
}

#[test]
fn an_edit_is_unsaved_until_saved() {
    let mut doc = example();
    assert!(!doc.dirty());
    doc.job.tolerance = 0.1;
    assert!(doc.dirty());
    doc.job.tolerance = 0.05;
    assert!(!doc.dirty(), "back as it was is not a change");
}

/// A job is saved at exactly the path given, named otherwise or not: a job
/// opened from `rail.job` is saved back to it, not beside it as
/// `rail.job.camcraft`, over whatever that file held.
#[test]
fn a_job_is_saved_where_it_is_told() {
    let dir = std::env::temp_dir().join(format!("camcraft-doc-told-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    let path = dir.join("rail.job");
    doc.save_to(&path).unwrap();
    assert_eq!(doc.path.as_deref(), Some(path.as_path()));
    assert!(path.is_file());
    assert!(!dir.join("rail.job.camcraft").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Models added to a new job are parts of its layout, which its setup
/// machines, and save relative to the job.
#[test]
fn models_are_added_and_saved_relative() {
    let dir = std::env::temp_dir().join(format!("camcraft-doc-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("jobs")).unwrap();
    std::fs::create_dir_all(dir.join("models")).unwrap();
    let model = dir.join("models/part.step");
    std::fs::write(&model, "").unwrap();

    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    let names = doc.add_models(std::slice::from_ref(&model));
    assert_eq!(names, ["part"]);
    assert!(doc.job.layouts[0].holds("part"));
    assert!(doc.machines(&doc.job.setups[0].name.clone(), "part"));
    assert!(Path::new(&doc.job.models[0].path).is_absolute());

    doc.save_to(&dir.join("jobs/first.camcraft")).unwrap();
    assert_eq!(
        doc.path.as_deref(),
        Some(dir.join("jobs/first.camcraft").as_path())
    );
    assert_eq!(doc.job.models[0].path, "../models/part.step");
    assert!(!doc.dirty());

    // Saved somewhere else, it still finds the model.
    std::fs::create_dir_all(dir.join("jobs/deeper")).unwrap();
    doc.save_to(&dir.join("jobs/deeper/second.camcraft"))
        .unwrap();
    assert_eq!(doc.job.models[0].path, "../../models/part.step");
    let again = camcraft_session::read_job(&dir.join("jobs/deeper/second.camcraft")).unwrap();
    assert_eq!(again, doc.job);

    // A machine's profile that is a file found from the job moves with it,
    // a built-in one does not, nor one named by where it is on the computer,
    // as a machine of the library's is; and so do the edits there are to
    // undo: undone, they still find their files.
    std::fs::create_dir_all(dir.join("jobs/machines")).unwrap();
    std::fs::write(dir.join("jobs/machines/mine.toml"), "").unwrap();
    let machine = doc.job.machines[0].name.clone();
    let post = |doc: &Document| doc.job.spec(&machine).unwrap().post.clone();
    let set = |doc: &mut Document, post: &str| {
        let m = doc.job.machines[0].name.clone();
        doc.job.spec_mut(&m).unwrap().post = post.into();
    };
    set(&mut doc, "../machines/mine.toml");
    doc.job.machines[0].programs[0].folder = Some("../nc".into());
    doc.checkpoint();
    doc.job.setups[0].name = "renamed".into();
    doc.checkpoint();
    doc.save_to(&dir.join("jobs/third.camcraft")).unwrap();
    assert_eq!(post(&doc), "machines/mine.toml");
    assert_eq!(
        doc.job.machines[0].programs[0].folder.as_deref(),
        Some("nc")
    );
    doc.undo();
    assert_eq!(post(&doc), "machines/mine.toml");
    doc.undo();
    assert_eq!(doc.job.models[0].path, "../models/part.step");
    set(&mut doc, "masso");
    doc.save_to(&dir.join("jobs/deeper/fourth.camcraft"))
        .unwrap();
    assert_eq!(post(&doc), "masso");
    let kept = dir.join("library/mine.toml").display().to_string();
    set(&mut doc, &kept);
    doc.save_to(&dir.join("jobs/fifth.camcraft")).unwrap();
    assert_eq!(post(&doc), kept);
}

/// A new job with its model loaded from a folder beside where it is then saved:
/// saving names the model from there ("../models/part.stl"), which is still the
/// file it was loaded from, so nothing is loaded or laid out again. It was, and
/// casting the part's shadow for the setup made ready again froze the window.
#[test]
fn saving_a_new_job_beside_its_model_loads_nothing_again() {
    let dir = std::env::temp_dir().join(format!("camcraft-doc-beside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("jobs")).unwrap();
    std::fs::create_dir_all(dir.join("models")).unwrap();
    let file = dir.join("models/part.stl");
    std::fs::write(&file, "").unwrap();

    // The plate, as loaded from the file the dialog gave.
    let (mut doc, setup) = with_plate();
    doc.job.models[0].path = file.display().to_string();
    let key = ModelKey::of(&doc.dir(), &doc.job.models[0], doc.job.tolerance);
    let Some(ModelSlot::Ready(k, ..)) = doc.models.get_mut("p") else {
        panic!("the plate is loaded");
    };
    *k = key;
    assert!(doc.wanted_loads().is_empty());
    doc.refresh_ready(&setup);
    let laid = doc.setups[&setup].ready.as_ref().unwrap().key;

    doc.save_to(&dir.join("jobs/tray.camcraft")).unwrap();
    assert_eq!(doc.job.models[0].path, "../models/part.stl");
    assert!(doc.wanted_loads().is_empty(), "{:?}", doc.wanted_loads());
    doc.refresh_ready(&setup);
    assert_eq!(
        doc.setups[&setup].ready.as_ref().unwrap().key,
        laid,
        "laid out as it was"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A model's own rotation or scale changed is a model to turn again, never
/// to read again: its key is another, read alike, so it is turned again from
/// what was read of its file. Meanwhile the view draws what is loaded moved
/// by the difference between where it was placed and where it goes now, in
/// the same frame; the model as it was stays shown, never nothing, while it
/// is turned; and the exact one, when it comes, is where the stand-in was.
#[test]
fn a_models_own_turn_or_scale_turns_it_again_and_shows_it_at_once() {
    let (mut doc, _) = with_plate();
    assert!(doc.wanted_loads().is_empty());
    let key = |def: &ModelDef| ModelKey::of(Path::new("/"), def, 0.05);
    let plain = doc.job.models[0].clone();
    let mut turned = plain.clone();
    turned.rotation = [0.0, 0.0, 90.0];
    let mut scaled = plain.clone();
    scaled.scale = 2.0;
    assert_ne!(key(&turned), key(&plain));
    assert_ne!(key(&scaled), key(&plain));
    assert_ne!(key(&scaled), key(&turned));
    assert!(key(&turned).same_read(&key(&plain)));
    assert_eq!(key(&turned.clone()), key(&turned));
    let was = doc.models["p"].model().unwrap().clone();
    doc.job.models[0].rotation = [0.0, 0.0, 90.0];
    doc.job.models[0].scale = 2.0;
    let wanted = doc.wanted_loads();
    let [load] = wanted.as_slice() else {
        panic!("one load: {wanted:?}");
    };
    assert_eq!(load.what, SlotOf::Model("p".into()));
    assert!(
        matches!(load.how, Wanted::Again(_)),
        "not read: {:?}",
        load.how
    );
    // Drawn at once: what is loaded, moved by the difference.
    doc.keep_stand_ins();
    let wanted_matrix = doc.job.models[0].matrix();
    let (_, drawn, bounds) = doc.drawn_model("p").unwrap();
    let drawn = drawn.clone();
    let difference = wanted_matrix * was.body.placement().inverse();
    assert!(moved_by(&drawn, &was.body, difference));
    assert_eq!(drawn.placement(), wanted_matrix);
    // Turned again, it stays shown as it was, and nothing more is asked for
    // until it is.
    doc.loading(&load.what, load.key.clone());
    assert!(matches!(doc.models["p"], ModelSlot::Ready(..)));
    assert!(doc.drawn_model("p").is_some());
    assert!(doc.wanted_loads().is_empty());
    let Wanted::Again(model) = &load.how else {
        unreachable!()
    };
    let again = model.read_again_as(&load.def).map(|m| {
        let bvh = Arc::new(MeshBvh::new(m.mesh()));
        (Arc::new(m), bvh)
    });
    doc.loaded(&load.what, &load.key, again);
    doc.keep_stand_ins();
    assert!(doc.stand_ins.is_empty());
    let (_, exact, exact_bounds) = doc.drawn_model("p").unwrap();
    assert!(moved_by(exact, &drawn, glam::DAffine3::IDENTITY));
    assert!(exact_bounds.min.distance(bounds.min) < 1e-9);
    assert!(exact_bounds.max.distance(bounds.max) < 1e-9);
    assert!(doc.wanted_loads().is_empty());
}

/// The file a model has chosen for it again is read again, as one written
/// anew since: the setup waits for it, and stands on what it holds now. So is
/// one that was missing and has been put back.
#[test]
fn a_models_file_chosen_again_is_read_again() {
    let (mut doc, setup) = with_plate();
    doc.job.tools.insert("t".into(), ToolSpec::default());
    let face = StrategySpec::named("face").unwrap();
    let i = doc.add_operation(&setup, face).unwrap();
    doc.use_tool(&setup, i, "t".into(), None);
    assert!(doc.wanted_loads().is_empty());
    let file = doc.dir().join("p.stl");
    doc.locate_model("p", &file);
    let why = doc.cannot_generate(&setup, None).unwrap();
    assert!(why.contains("is loading"), "{why}");
    let [load] = doc.wanted_loads().try_into().unwrap();
    assert!(matches!(load.how, Wanted::Read));
    doc.loading(&load.what, load.key.clone());
    let gone = SessionError::ModelMissing {
        name: "p".into(),
        path: file.display().to_string(),
    };
    doc.loaded(&load.what, &load.key, Err(gone));
    assert!(doc.wanted_loads().is_empty());

    doc.locate_model("p", &file);
    let [load] = doc.wanted_loads().try_into().unwrap();
    doc.loading(&load.what, load.key.clone());
    let taller = camcraft_geom::synthetic::plate_with_hole(20.0, 8.0, 4.0, 32);
    doc.loaded(&load.what, &load.key, Ok(model_of(taller)));
    let (model, _) = doc.models["p"].loaded().unwrap();
    assert!((model.bounds.extent().z - 8.0).abs() < 1e-9);
    assert!(doc.wanted_loads().is_empty());
}

/// A model renamed while its file is read, first or again, is loaded when
/// the file has been read, under its new name.
#[test]
fn a_model_renamed_while_it_loads_is_loaded() {
    let mesh = || camcraft_geom::synthetic::plate_with_hole(20.0, 5.0, 4.0, 32);
    let (mut doc, _) = with_plate();
    doc.models.clear();
    for (from, to) in [("p", "q"), ("q", "r")] {
        let [load] = doc.wanted_loads().try_into().unwrap();
        doc.loading(&load.what, load.key.clone());
        doc.rename_model(from, to).unwrap();
        assert!(doc.wanted_loads().is_empty(), "{to}: it is being read");
        doc.loaded(&load.what, &load.key, Ok(model_of(mesh())));
        assert!(
            matches!(&doc.models[to], ModelSlot::Ready(k, ..) if *k == load.key),
            "{to} is still waiting"
        );
        assert!(!doc.models.contains_key(from), "{from} is back");
        assert!(doc.wanted_loads().is_empty());
        // Turned, it is read again.
        doc.job.models[0].rotation = [0.0, 0.0, 90.0];
    }
}

/// A part moved in its layout is drawn moved at once, before it is placed:
/// its model as loaded, moved by the part's placing; a run waits for the
/// exact one.
#[test]
fn a_part_moved_is_drawn_moved_before_it_is_placed() {
    let (mut doc, setup) = with_plate();
    let layout = doc.job.layouts[0].name.clone();
    doc.job.layouts[0].parts[0].transform.position = [10.0, 0.0, 0.0];
    doc.keep_stand_ins();
    let model = doc.models["p"].model().unwrap().clone();
    let part = doc.job.layouts[0].parts[0].clone();
    let (_, drawn, bounds) = doc.drawn_part(&layout, 0, &part).unwrap();
    let by = glam::DAffine3::from_translation(glam::DVec3::new(10.0, 0.0, 0.0));
    assert!(moved_by(drawn, &model.body, by));
    assert!((bounds.min.x - model.bounds.min.x - 10.0).abs() < 1e-9);
    let index = doc.setup_index(&setup).unwrap();
    assert!(doc.models_for_run(index).is_none());
    load_all(&mut doc);
    doc.keep_stand_ins();
    assert!(doc.stand_ins.is_empty());
    assert!(doc.models_for_run(index).is_some());
}

/// What the window's thread pays for each new position of a part of a
/// million triangles moved: its stand-in made, and its setup laid out from
/// it. A measurement, run by hand in a release build:
/// `cargo test --release -p camcraft-gui --bin camcraft-gui a_part_moved_timed -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run by hand in a release build"]
fn a_part_moved_timed() {
    let (mut doc, setup) = with_plate();
    let (w, h) = (1000u32, 500u32);
    let mut vertices = Vec::new();
    for j in 0..=h {
        for i in 0..=w {
            let (x, y) = (f64::from(i) * 0.1, f64::from(j) * 0.1);
            vertices.push(DVec3::new(x, y, 5.0 + (x * 0.3).sin() * (y * 0.2).cos()));
        }
    }
    let at = |i: u32, j: u32| j * (w + 1) + i;
    let mut triangles = Vec::new();
    for j in 0..h {
        for i in 0..w {
            triangles.push([at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
            triangles.push([at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
    let mesh = camcraft_geom::mesh::TriMesh::new(vertices, triangles).unwrap();
    let body = camcraft_geom::topology::Body::derived(mesh);
    let Some(ModelSlot::Ready(key, model, _)) = doc.models.get("p").cloned() else {
        panic!("the plate is loaded");
    };
    let model = Arc::new(Model {
        bounds: body.mesh().bounds().unwrap(),
        file: Arc::new(body.clone()),
        body,
        ..(*model).clone()
    });
    let bvh = Arc::new(MeshBvh::new(model.body.mesh()));
    doc.models
        .insert("p".into(), ModelSlot::Ready(key, model, bvh));
    doc.refresh_ready(&setup);
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1e3;
    for x in 1..=3 {
        doc.job.layouts[0].parts[0].transform.position = [f64::from(x) * 10.0, 0.0, 0.0];
        let start = std::time::Instant::now();
        doc.keep_stand_ins();
        let stand_in = ms(start);
        let start = std::time::Instant::now();
        doc.refresh_ready(&setup);
        let laid = ms(start);
        println!("moved: stand-in {stand_in:.1} ms, laid out {laid:.1} ms");
    }
}

/// While a part is drawn moved before it is placed, nothing is picked from
/// the view, as what could be picked of it is still where it was: picking
/// waits, and picks again once the part is placed where it is drawn.
#[test]
fn picking_waits_while_a_part_is_drawn_moved() {
    use crate::picking::Picking;
    let (mut doc, setup) = with_plate();
    doc.active = Some(setup.clone());
    let mut picking = Picking::default();
    let frame = |doc: &mut Document, picking: &mut Picking| {
        doc.keep_stand_ins();
        doc.refresh_ready(&setup);
        picking.refresh(Some(doc), camcraft_ui::measure::Measure::Metric);
        picking.waiting(doc.id)
    };
    assert!(!frame(&mut doc, &mut picking), "placed: picked from");
    doc.job.layouts[0].parts[0].transform.position = [10.0, 0.0, 0.0];
    assert!(frame(&mut doc, &mut picking), "drawn moved: picking waits");
    load_all(&mut doc);
    assert!(!frame(&mut doc, &mut picking), "placed again: picked from");
}

/// However a model's file is named, from wherever, it is one key: with `..`
/// in it, and on Windows as `\\?\` names it and with the drive letter in the
/// other case.
#[test]
fn a_file_named_another_way_is_the_same_key() {
    let dir = std::env::temp_dir().join(format!("camcraft-doc-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("jobs")).unwrap();
    std::fs::create_dir_all(dir.join("models")).unwrap();
    let file = dir.join("models/part.step");
    std::fs::write(&file, "").unwrap();
    let key = |dir: &Path, path: String| {
        let def = ModelDef {
            expressions: Default::default(),
            box_size: None,
            shape: None,
            body: None,
            name: "part".into(),
            path,
            units: None,
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        };
        ModelKey::of(dir, &def, 0.05)
    };
    let plain = key(&dir, file.display().to_string());
    let mut names = vec![
        key(&dir.join("jobs"), "../models/part.step".into()),
        key(
            &dir.join("jobs"),
            dir.join("jobs/../models/part.step").display().to_string(),
        ),
    ];
    if cfg!(windows) {
        let verbatim = file.canonicalize().unwrap().display().to_string();
        assert!(verbatim.starts_with(r"\\?\"), "{verbatim}");
        names.push(key(&dir, verbatim));
        let shown = file.display().to_string();
        let mut other_case = shown.clone();
        if let Some(d) = shown.get(..1) {
            let swapped = if d == d.to_lowercase() {
                d.to_uppercase()
            } else {
                d.to_lowercase()
            };
            other_case.replace_range(..1, &swapped);
        }
        names.push(key(&dir, other_case));
    }
    for k in &names {
        assert_eq!(*k, plain);
    }
    let _ = std::fs::remove_dir_all(&dir);

    // Found from the names alone, the file system never asked: a file in a
    // folder that is not there, as on a network share asleep, is one key
    // however it is named, though nothing could say where it really is.
    let away = dir.join("asleep");
    assert_eq!(
        key(&away.join("jobs"), "../models/part.step".into()),
        key(&away, away.join("models/part.step").display().to_string())
    );
}

/// A setup's rename undone, or redone, keeps what the setup ran, and the
/// selection on it, as the rename itself does.
#[test]
fn a_rename_undone_keeps_the_setup_run() {
    let mut doc = example();
    let seq = start(&mut doc, "top");
    doc.checkpoint();
    doc.rename_setup("top", "side").unwrap();
    doc.checkpoint();
    doc.select(Selection::Setup("side".into()));
    doc.undo();
    assert_eq!(doc.job.setups[0].name, "top");
    assert!(
        doc.setups["top"]
            .running
            .as_ref()
            .is_some_and(|r| r.seq == seq)
    );
    assert_eq!(doc.selection, Selection::Setup("top".into()));
    doc.redo();
    assert!(doc.setups["side"].running.is_some());
    assert_eq!(doc.active.as_deref(), Some("side"));
}

/// Another tool keeps an offset chosen as zero: the channel round the part is
/// made for the first tool only.
#[test]
fn another_tool_keeps_a_chosen_offset() {
    use camcraft_job::{Boundary, Containment};
    let mut doc = example();
    let b = &mut doc.job.setups[0].operations[0].boundary;
    b.kind = Boundary::Silhouette;
    b.containment = Containment::Outside;
    b.margin = 0.0;
    let other = doc.job.setups[0].operations[1].tool.clone().unwrap();
    doc.use_tool("top", 0, other, None);
    assert_eq!(doc.job.setups[0].operations[0].boundary.margin, 0.0);
}

/// Room is made round the part by one rule, wherever it is asked: a boundary
/// round the part, reached into from outside, with no offset at all. An offset
/// in, or any other boundary, is one chosen.
#[test]
fn room_is_made_only_where_there_is_none() {
    use camcraft_job::{Boundary, Containment, MachiningBoundary};
    let mut b = MachiningBoundary {
        kind: Boundary::Silhouette,
        containment: Containment::Outside,
        margin: 0.0,
    };
    assert!(b.needs_room());
    b.kind = Boundary::BoundingBox;
    assert!(b.needs_room());
    b.margin = -0.5;
    assert!(!b.needs_room(), "an offset in is chosen");
    b.margin = 0.0;
    b.containment = Containment::Center;
    assert!(!b.needs_room());
    b.containment = Containment::Outside;
    b.kind = Boundary::Stock;
    assert!(!b.needs_room());
}

/// Saving drops tools no operation uses.
#[test]
fn unused_tools_are_not_saved() {
    let dir = std::env::temp_dir().join(format!("camcraft-doc-prune-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut doc = example();
    doc.job.tools.insert("spare".into(), ToolSpec::default());
    doc.save_to(&dir.join("pruned.camcraft")).unwrap();
    assert!(!doc.job.tools.contains_key("spare"));
    assert_eq!(doc.job.tools.len(), 2);
}

/// An operation is renamed as models, stocks and setups are: trimmed, and never
/// to nothing or to the name of another of its setup's operations.
#[test]
fn an_operation_is_renamed_as_anything_else_is() {
    let mut doc = example();
    doc.rename_operation("top", 1, "  finish 2 ").unwrap();
    assert_eq!(doc.job.setups[0].operations[1].name, "finish 2");
    assert_eq!(
        doc.rename_operation("top", 1, "rough"),
        Err("there is already an operation called 'rough'".into())
    );
    assert_eq!(
        doc.rename_operation("top", 1, " "),
        Err("an operation needs a name".into())
    );
    doc.rename_operation("top", 1, "finish 2").unwrap();
    assert!(doc.rename_operation("top", 9, "other").is_err());
    assert_eq!(doc.job.setups[0].operations[1].name, "finish 2");
    assert_eq!(
        doc.rename_model("sled_base", ""),
        Err("a model needs a name".into())
    );
}

/// A model renamed is renamed in its parts, what setups machine, stocks'
/// lists and fixtures; a layout renamed, in every place that names it; a
/// stock renamed, within its layout.
#[test]
fn renames_carry_every_reference() {
    use camcraft_job::{FixtureDef, FixtureShape};
    let mut doc = example();
    doc.job.setups[0].models = vec!["sled_base".into()];
    doc.job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: vec!["sled_base".into()],
        margin: [2.0; 3],
        below: 0.0,
    };
    doc.job.setups[0].fixtures.push(FixtureDef {
        name: "jig".into(),
        shape: FixtureShape::Model {
            model: "sled_base".into(),
            transform: Default::default(),
        },
        clearance: 5.0,
    });
    doc.select(Selection::Part("block".into(), 0));
    doc.rename_model("sled_base", "sled").unwrap();
    assert_eq!(doc.job.layouts[0].parts[0].model, "sled");
    assert_eq!(doc.job.setups[0].models, ["sled"]);
    assert_eq!(doc.job.layouts[0].stocks[0].spec.models(), ["sled"]);
    assert!(matches!(&doc.job.setups[0].fixtures[0].shape,
        FixtureShape::Model { model, .. } if model == "sled"));
    assert_eq!(doc.selection, Selection::Part("block".into(), 0));
    doc.job.setups[0].fixtures.clear();

    doc.select(Selection::Stock("block".into(), "block".into()));
    doc.rename_layout("block", "bed").unwrap();
    assert_eq!(doc.job.layouts[0].name, "bed");
    assert_eq!(doc.job.setups[0].layout(), Some("bed"));
    assert_eq!(
        doc.selection,
        Selection::Stock("bed".into(), "block".into())
    );
    assert!(doc.rename_layout("nothing", "x").is_err());
    assert!(doc.rename_layout("bed", " ").is_err());

    doc.rename_stock("bed", "block", "blank").unwrap();
    assert_eq!(doc.job.layouts[0].stocks[0].name, "blank");
    assert_eq!(
        doc.selection,
        Selection::Stock("bed".into(), "blank".into())
    );
    assert!(
        doc.rename_stock("block", "blank", "x").is_err(),
        "no such layout now"
    );
    doc.setups.insert("top".into(), SetupState::new(&doc.keep));
    doc.select(Selection::Operation("top".into(), 1));
    doc.rename_setup("top", "front").unwrap();
    assert!(doc.setups.contains_key("front"));
    assert_eq!(doc.active.as_deref(), Some("front"));
    assert_eq!(doc.selection, Selection::Operation("front".into(), 1));
    assert!(doc.rename_setup("front", " ").is_err());
    doc.job.check_common().unwrap();
    doc.job.check_setup(0).unwrap();
}

/// A setup renamed is renamed wherever a setup starts from it; removed, the
/// setups that started from it start from fresh blocks, and the log says
/// which; one undo puts the start back.
#[test]
fn a_start_follows_its_setup() {
    let mut doc = example();
    let bottom = doc.duplicate_setup("top").unwrap();
    doc.setup_mut(&bottom).unwrap().starts_from = Some("top".into());
    doc.rename_setup("top", "front").unwrap();
    assert_eq!(
        doc.setup(&bottom).unwrap().starts_from.as_deref(),
        Some("front")
    );
    doc.job.validate().unwrap();

    let said = format!(
        "Deleted setup 'front': setup '{bottom}' started from it, and starts from fresh blocks now."
    );
    let after = removed_then_undone(&mut doc, |d| d.remove_setup("front"), &said);
    assert_eq!(after.setups.len(), 1);
    assert_eq!(after.setups[0].starts_from, None);
    after.check_setup(0).unwrap();
    assert_eq!(
        doc.setup(&bottom).unwrap().starts_from.as_deref(),
        Some("front")
    );
}

/// A stock's copy is the same block under a free name, after it, shown, and
/// used by nothing, so it can be changed or removed on its own.
#[test]
fn a_stock_is_duplicated() {
    let mut doc = example();
    let copy = doc.duplicate_stock("block", "block").unwrap();
    assert_eq!(copy, "block copy");
    assert_eq!(doc.job.layouts[0].stocks[1].name, "block copy");
    assert_eq!(
        doc.job.layouts[0].stocks[1].spec,
        doc.job.layouts[0].stocks[0].spec
    );
    assert_eq!(
        doc.selection,
        Selection::Stock("block".into(), copy.clone())
    );
    assert_eq!(
        doc.duplicate_stock("block", "block").unwrap(),
        "block copy 2"
    );
    doc.remove_stock("block", &copy);
    assert_eq!(doc.job.layouts[0].stocks.len(), 2);
    assert!(doc.duplicate_stock("block", "nothing").is_none());
    assert!(doc.duplicate_stock("nothing", "block").is_none());
}

/// A model duplicated is another of the same part beside it: the same file,
/// and in each layout the original is a part of, a part of the copy turned
/// and scaled the same, moved along X by its width and a gap, machined
/// wherever the original is; its file is the one loaded, not read again, and
/// its parts are placed from it.
#[test]
fn a_model_is_duplicated_beside_itself() {
    use camcraft_job::Transform;
    let (mut doc, setup) = with_plate();
    doc.job.layouts[0].stocks[0].spec = StockSpec::AroundModels {
        models: vec!["p".into()],
        margin: [2.0; 3],
        below: 0.0,
    };
    doc.job.setups[0].models = vec!["p".into()];
    doc.job.layouts[0].parts[0].transform = Transform {
        rotation: [0.0, 0.0, 90.0],
        ..Transform::default()
    };
    // A second layout, the plate in it as its file has it.
    let mut other = camcraft_job::Layout::new("other");
    other.parts.push(LayoutPart::of("p"));
    doc.job.layouts.push(other);
    let copy = doc.duplicate_model("p").unwrap();
    assert_eq!(copy, "p copy");
    assert_eq!(doc.selection, Selection::Model(copy.clone()));
    let (p, c) = (&doc.job.models[0], &doc.job.models[1]);
    assert_eq!(
        (c.name.as_str(), &c.path, c.units),
        ("p copy", &p.path, p.units)
    );
    for l in &doc.job.layouts {
        let (p, c) = (
            l.parts_of("p").next().unwrap().1,
            l.parts_of("p copy").next().unwrap().1,
        );
        assert_eq!(c.transform.rotation, p.transform.rotation);
    }
    // Where the plate stands as its file has it, the copy stands its width
    // and a gap beside it; turned, it is not placed yet, so its copy is put
    // where the original is, to be moved.
    assert_eq!(
        doc.job.layouts[1]
            .parts_of("p copy")
            .next()
            .unwrap()
            .1
            .transform
            .position,
        [50.0, 0.0, 0.0],
        "40 wide and 10 apart"
    );
    assert_eq!(doc.setup(&setup).unwrap().models, ["p", "p copy"]);
    assert!(matches!(&doc.job.layouts[0].stocks[0].spec,
        StockSpec::AroundModels { models, .. } if models == &["p", "p copy"]));
    // The copy's file is the one loaded; its turned part is placed from it.
    assert!(matches!(
        doc.models.get("p copy"),
        Some(ModelSlot::Ready(..))
    ));
    let wanted = doc.wanted_loads();
    assert!(
        wanted.iter().all(|l| matches!(l.how, Wanted::Place(..))),
        "nothing read again: {wanted:?}"
    );
    assert!(
        wanted
            .iter()
            .any(|l| l.what == SlotOf::Part("Layout 1".into(), 1)),
        "{wanted:?}"
    );
    assert_eq!(doc.duplicate_model("p").unwrap(), "p copy 2");
    assert!(doc.duplicate_model("nothing").is_none());
}

/// A part's transform edited moves it where its layout puts it, placed again
/// from its model's file rather than read; one undo puts it back, and its
/// file serves it again, and a redo finds it placed already.
#[test]
fn a_parts_transform_is_edited_and_undone() {
    use camcraft_job::Transform;
    let (mut doc, _) = with_plate();
    doc.checkpoint();
    assert!(doc.wanted_loads().is_empty(), "as its file puts it");
    doc.job.layouts[0].parts[0].transform = Transform {
        position: [5.0, 0.0, 0.0],
        ..Transform::default()
    };
    doc.checkpoint();
    let wanted = doc.wanted_loads();
    assert_eq!(wanted.len(), 1);
    let load = wanted[0].clone();
    assert_eq!(load.what, SlotOf::Part("Layout 1".into(), 0));
    let Wanted::Place(file, t) = &load.how else {
        panic!("placed, not read: {load:?}");
    };
    let placed = file.placed(t).unwrap();
    doc.loading(&load.what, load.key.clone());
    assert!(doc.wanted_loads().is_empty(), "being placed");
    let bvh = Arc::new(MeshBvh::new(placed.mesh()));
    doc.loaded(&load.what, &load.key, Ok((Arc::new(placed), bvh)));
    assert!(doc.wanted_loads().is_empty());
    let file = doc.models["p"].model().unwrap().bounds;
    let moved = doc.part_model("Layout 1", 0).unwrap().bounds;
    assert!((moved.min.x - file.min.x - 5.0).abs() < 1e-9);

    doc.undo();
    assert_eq!(doc.job.layouts[0].parts[0].transform, Transform::default());
    assert_eq!(doc.selection, Selection::Part("Layout 1".into(), 0));
    assert!(doc.wanted_loads().is_empty(), "its file serves it");
    let back = doc.part_model("Layout 1", 0).unwrap().bounds;
    assert!((back.min.x - file.min.x).abs() < 1e-9);
    doc.redo();
    assert_eq!(doc.job.layouts[0].parts[0].transform.position[0], 5.0);
    assert!(doc.wanted_loads().is_empty(), "placed there before");
}

/// While a setup runs, each operation waits until its work starts, then says
/// what it is doing, working out its passes at once with the others or
/// cutting them in its turn; word from a run since superseded is dropped. A
/// run that fails leaves the operation it failed at marked, and the setup as
/// it is.
#[test]
fn operations_follow_their_run() {
    let mut doc = example();
    assert_eq!(doc.op_status("top", 0), OpStatus::NotRun);
    let seq = start(&mut doc, "top");
    assert_eq!(doc.op_status("top", 0), OpStatus::Waiting);
    doc.progressed(seq, Stage::Operation(1));
    assert!(matches!(
        doc.op_status("top", 1),
        OpStatus::Running {
            work: OpWork::Planning,
            ..
        }
    ));
    assert_eq!(doc.op_status("top", 0), OpStatus::Waiting);
    doc.progressed(seq + 1, Stage::Operation(0));
    assert_eq!(doc.op_status("top", 0), OpStatus::Waiting, "superseded");
    doc.progressed(seq, Stage::Operation(0));
    doc.progressed(seq, Stage::Cutting(0));
    assert!(matches!(
        doc.op_status("top", 0),
        OpStatus::Running {
            work: OpWork::Cutting,
            ..
        }
    ));
    assert_eq!(doc.status("top"), Status::Running);
    doc.finished(seq, Err(SessionError::Refused));
    assert!(doc.setups["top"].running.is_none());
    assert_eq!(doc.op_status("top", 0), OpStatus::Failed);
    assert_eq!(doc.status("top"), Status::Failed);
}

/// A setup renamed while it runs keeps its run: word from it, and its end, go
/// to the setup by its new name, and it is not left running for ever.
#[test]
fn a_setup_renamed_while_it_runs_keeps_its_run() {
    let mut doc = example();
    let seq = start(&mut doc, "top");
    doc.rename_setup("top", "side").unwrap();
    doc.progressed(seq, Stage::Operation(0));
    assert!(matches!(doc.op_status("side", 0), OpStatus::Running { .. }));
    doc.finished(seq, Err(SessionError::Refused));
    assert_ne!(doc.status("side"), Status::Running);
    assert!(doc.setups["side"].running.is_none());
}

/// An operation dragged to a new place takes it, the others close up, and
/// the selection stays on the operation it was on.
#[test]
fn operations_are_reordered() {
    let mut doc = example();
    let names = |d: &Document| -> Vec<String> {
        d.job.setups[0]
            .operations
            .iter()
            .map(|o| o.name.clone())
            .collect()
    };
    doc.duplicate_operation("top", 1);
    assert_eq!(names(&doc), ["rough", "finish", "finish copy"]);
    doc.select(Selection::Operation("top".into(), 1));
    doc.reorder_operation("top", 2, 0);
    assert_eq!(names(&doc), ["finish copy", "rough", "finish"]);
    assert_eq!(doc.selection, Selection::Operation("top".into(), 2));
    doc.reorder_operation("top", 0, 2);
    assert_eq!(names(&doc), ["rough", "finish", "finish copy"]);
    assert_eq!(doc.selection, Selection::Operation("top".into(), 1));
    doc.reorder_operation("top", 1, 1);
    doc.reorder_operation("top", 0, 9);
    assert_eq!(names(&doc), ["rough", "finish", "finish copy"]);
}

/// An operation dragged into another setup leaves its own, takes its place
/// in the other under a name free there, and is shown there.
#[test]
fn an_operation_moves_to_another_setup() {
    let mut doc = example();
    let other = doc.duplicate_setup("top").unwrap();
    let names = |d: &Document, s: usize| -> Vec<String> {
        d.job.setups[s]
            .operations
            .iter()
            .map(|o| o.name.clone())
            .collect()
    };
    doc.move_operation_to("top", 0, &other, 1);
    assert_eq!(names(&doc, 0), ["finish"]);
    assert_eq!(names(&doc, 1), ["rough", "rough 2", "finish"]);
    assert_eq!(doc.selection, Selection::Operation(other.clone(), 1));
    assert_eq!(doc.active.as_deref(), Some(other.as_str()));
    // Past the end is the end; within a setup it is a reorder.
    doc.move_operation_to("top", 0, &other, 99);
    assert_eq!(names(&doc, 1), ["rough", "rough 2", "finish", "finish 2"]);
    assert!(names(&doc, 0).is_empty());
    doc.move_operation_to(&other, 0, &other, 99);
    assert_eq!(names(&doc, 1), ["rough 2", "finish", "finish 2", "rough"]);
}

/// A changed operation takes its toolpath with it, and every one after it, since
/// each cuts what the ones before left: the run is cut back to the operations
/// before it, still drawn, and the playhead comes back to their end. Changing
/// the first, or deleting it, forgets the run. What only goes to the post, or
/// a setup's name, keeps every path.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_changed_operation_takes_its_toolpath_with_it() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let text = std::fs::read_to_string(dir.join("rail-jig.camcraft")).unwrap();
    let text = text.replace("sled_base.step", "hinge_jig.step");
    let job = camcraft_session::parse_job(&text, "rail-jig").unwrap();
    let mut doc = Document::opened(1, Some(dir.join("rail-jig.camcraft")), job);
    let run = |doc: &mut Document| {
        let seq = start(doc, "top");
        let ran = ran_zero(&doc.job, &dir);
        doc.finished(seq, ran);
    };
    let ops = |doc: &Document| {
        doc.setups["top"]
            .ran
            .as_ref()
            .map_or(0, |r| r.ran.result.operations.len())
    };
    run(&mut doc);
    let whole = doc.setups["top"].ran.as_ref().unwrap().scene.segments.len();
    let state = doc.setups.get_mut("top").unwrap();
    state.view.at = Playhead::at(whole);
    state.view.transport.playing = true;

    // A new name, or posting only: every path stands.
    doc.rename_setup("top", "upper").unwrap();
    doc.invalidate_changed_operations();
    assert_eq!(ops_of(&doc, "upper"), 2, "a renamed setup cuts the same");
    doc.rename_setup("upper", "top").unwrap();
    doc.job.machines[0].programs[0].wcs = 55;
    doc.invalidate_changed_operations();
    assert_eq!(ops(&doc), 2, "a work offset changes no path");
    doc.job.machines[0].programs[0].wcs = 54;

    // The finish changed: the roughing stands, the finish is gone, and what
    // the timeline marks goes with it.
    doc.job.setups[0].operations[1].passes.feed += 100.0;
    doc.invalidate_changed_operations();
    assert_eq!(ops(&doc), 1);
    let state = &doc.setups["top"];
    let ran = state.ran.as_ref().unwrap();
    assert_eq!(
        ran.marks,
        crate::playback::transport::marks(&ran.ran, &ran.scene)
    );
    let left = ran.scene.segments.len();
    assert!(0 < left && left < whole, "{left} of {whole}");
    assert_eq!(
        state.view.at,
        Playhead::at(left),
        "back to the roughing's end"
    );
    assert!(!state.view.transport.playing);
    assert!(matches!(
        doc.op_status("top", 0),
        OpStatus::Done | OpStatus::Warnings
    ));
    assert_eq!(doc.op_status("top", 1), OpStatus::NotRun);
    assert_eq!(doc.status("top"), Status::Stale);
    // Asked again, nothing more goes.
    doc.invalidate_changed_operations();
    assert_eq!(ops(&doc), 1);
    // The finish put back as it was, as an edit undone before the setup was
    // generated again: the run holds the keys of this very job, and is still
    // not whole. It is not up to date, and nothing is posted from it.
    doc.job.setups[0].operations[1].passes.feed -= 100.0;
    doc.invalidate_changed_operations();
    assert_eq!(ops(&doc), 1);
    assert_eq!(
        doc.status("top"),
        Status::Stale,
        "a run cut back is not whole"
    );
    assert_eq!(doc.op_status("top", 1), OpStatus::NotRun);
    doc.job.setups[0].operations[1].passes.feed += 100.0;

    // Deleting the finish keeps the roughing.
    run(&mut doc);
    doc.remove_operation("top", 1);
    doc.invalidate_changed_operations();
    assert_eq!(ops(&doc), 1, "the operation before a deleted one stands");

    // Changing the first leaves nothing.
    doc.job.setups[0].operations[0].passes.feed += 100.0;
    doc.invalidate_changed_operations();
    let state = &doc.setups["top"];
    assert!(state.ran.is_none() && state.live.is_none());
    assert_eq!(state.view.at, Playhead::default());
    assert_eq!(doc.status("top"), Status::NotRun);
    assert_eq!(doc.op_status("top", 0), OpStatus::NotRun);

    // An undo that takes away an operation keeps what was before it.
    doc.checkpoint();
    doc.duplicate_operation("top", 0);
    doc.checkpoint();
    run(&mut doc);
    doc.undo();
    doc.invalidate_changed_operations();
    assert_eq!(ops(&doc), 1, "undoing the copy leaves what was before it");
}

/// A reading kept to compare with belongs to the document: it outlives a
/// run made again and an edit to the job, is not saved with the job, and goes
/// when dropped.
#[test]
fn a_kept_reading_outlives_runs_and_edits() {
    use crate::analyze::Kept;
    use crate::analyze::series::Axis;
    use crate::analyze::summary::Summary;
    let (mut doc, dir) = quick_example();
    let seq = start(&mut doc, "top");
    doc.finished(seq, ran_zero(&doc.job, &dir));
    let scene = &doc.setups["top"].ran.as_ref().unwrap().scene;
    let axis = Axis::of(scene, &[0]);
    let kept = Kept::new("1. rough".into(), Summary::of(scene, &axis), &axis, scene);
    let time = kept.summary.time;
    doc.kept = Some(kept);
    // Made again, and edited.
    let seq = start(&mut doc, "top");
    doc.finished(seq, ran_zero(&doc.job, &dir));
    doc.job.setups[0].operations[0].passes.feed += 100.0;
    doc.invalidate_changed_operations();
    assert_eq!(doc.kept.as_ref().map(|k| k.summary.time), Some(time));
    // Not in the job, so not in what is saved.
    let saved = toml::to_string(&doc.job).unwrap();
    assert!(!saved.contains("1. rough"), "{saved}");
    doc.kept = None;
    assert!(doc.kept.is_none());
}

/// What a stock is made of moves no path, but the chips are held to its
/// window and the walls to its grain. Changed on a generated job, the run is
/// out of date; made again, as the app makes it, it keeps every operation as
/// it was, its path and the material it left, and reads them anew: the
/// window the playback block and the Analyze tab read the chips against is
/// the new kind's, and the checks say so, while no path moves.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn a_material_changed_reads_the_run_again_keeping_every_path() {
    use camcraft_engine::run::Made;
    use camcraft_job::{Grain, Material, MaterialKind};
    use camcraft_session::{LaidOut, load_models, models_of, run_setup_watched};
    use camcraft_toolpath::threads::Threads;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let text = std::fs::read_to_string(dir.join("rail-jig.camcraft")).unwrap();
    // The small fixture, so the test runs quickly; its tools given flutes,
    // so they have chips.
    let text = text
        .replace("sled_base.step", "hinge_jig.step")
        .replace("rpm = 16000", "rpm = 16000\nflutes = 2")
        .replace("rpm = 18000", "rpm = 18000\nflutes = 2");
    let job = camcraft_session::parse_job(&text, "rail-jig").unwrap();
    let mut doc = Document::opened(1, Some(dir.join("rail-jig.camcraft")), job);
    let seq = start(&mut doc, "top");
    doc.finished(seq, ran_zero(&doc.job, &dir));
    assert_ne!(doc.status("top"), Status::Stale);
    // The window the block and the tab hold the rough's chips to, and what
    // the checks say of them.
    let window = |doc: &Document| {
        let scene = &doc.setups["top"].ran.as_ref().unwrap().scene;
        scene.ops[0]
            .chips
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .window
    };
    let rubbing = |doc: &Document| -> String {
        let ran = &doc.setups["top"].ran.as_ref().unwrap().ran;
        let found = ran.checks.groups.iter().flat_map(|g| &g.findings);
        found
            .filter(|f| f.code == "CC238")
            .map(|f| f.message.clone())
            .collect()
    };
    let paths = |doc: &Document| -> Vec<_> {
        let ran = &doc.setups["top"].ran.as_ref().unwrap().ran;
        ran.result
            .operations
            .iter()
            .map(|o| o.path.as_ref().clone())
            .collect()
    };
    assert_eq!(window(&doc).kind, MaterialKind::Hardwood);
    assert!(
        rubbing(&doc).contains("in hardwood, taken"),
        "{}",
        rubbing(&doc)
    );
    let before = paths(&doc);

    doc.job.layouts[0].stocks[0].material = Some(Material {
        grain: Some(Grain::Angle(30.0)),
        ..Material::of(MaterialKind::Softwood)
    });
    doc.invalidate_changed_operations();
    assert_eq!(doc.status("top"), Status::Stale);
    let plans = doc.plans(0, None);
    assert!(
        plans.iter().all(|p| matches!(p, Plan::Keep(_))),
        "every operation kept"
    );
    // Made again as the app makes it: its plans, reading what each tool meets.
    let loaded = load_models(&doc.job, &dir, &[0]).unwrap();
    let control = Control::new(plans.len());
    // On the grid of the run it is held to.
    control.simulate_coarsely();
    control.read_chips();
    let seq = doc.started("top", control.clone(), &plans);
    let ran = run_setup_watched(
        &doc.job,
        0,
        doc.job.first_machine(0),
        &models_of(&loaded),
        &plans,
        LaidOut::Nothing,
        &control,
        &Threads::all().unwrap(),
        &mut |_| {},
    )
    .unwrap();
    assert!(ran.result.operations.iter().all(|o| o.made == Made::Kept));
    let scene = crate::from_run::scene_of(
        &doc.job,
        &doc.job.setups[0],
        doc.job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    doc.finished(seq, Ok((ran, scene)));
    assert_ne!(doc.status("top"), Status::Stale);
    assert_eq!(paths(&doc), before, "no path moves");
    let soft = window(&doc);
    assert_eq!(soft.kind, MaterialKind::Softwood);
    assert!(soft.least > 0.15, "{soft:?}");
    assert!(rubbing(&doc).contains("in softwood,"), "{}", rubbing(&doc));
    // A wall noted against the grain is at a move, as every finding the
    // path is marked with and the tab goes to.
    let state = &doc.setups["top"];
    let r = state.ran.as_ref().unwrap();
    for g in &r.ran.checks.groups {
        for f in g.findings.iter().filter(|f| f.code == "CC240") {
            assert!(crate::playback::finding_segment(&r.scene, g.op, f).is_some());
        }
    }
}

/// A grain finish lays its lines along the stock's grain, so its passes
/// depend on the grain, where no other operation's do. The grain turned on a
/// generated job, the run made again as the app makes it keeps the roughing,
/// which does not read it, and works the grain finish out again along the new
/// grain: it is the run worked out afresh, and not the old one.
#[test]
#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]
fn the_grain_turned_lays_a_grain_finish_again() {
    use camcraft_engine::run::Made;
    use camcraft_job::{GRAIN_FINISH, Grain, GrainAxis, HolderMode, Material, MaterialKind};
    use camcraft_session::{LaidOut, load_models, models_of, run_setup_watched};
    use camcraft_toolpath::threads::Threads;
    let (mut doc, dir) = quick_example();
    let finish = &mut doc.job.setups[0].operations[1];
    finish.strategy = StrategySpec::named(GRAIN_FINISH).unwrap();
    finish.passes.holder.mode = HolderMode::Off;
    doc.job.layouts[0].stocks[0].material = Some(Material {
        grain: Some(Grain::Along(GrainAxis::X)),
        ..Material::of(MaterialKind::Hardwood)
    });
    let seq = start(&mut doc, "top");
    doc.finished(seq, ran_zero(&doc.job, &dir));
    let paths = |ran: &Ran| -> Vec<_> {
        ran.result
            .operations
            .iter()
            .map(|o| o.path.as_ref().clone())
            .collect()
    };
    let along_x = paths(&doc.setups["top"].ran.as_ref().unwrap().ran);
    assert!(!along_x[1].moves().is_empty(), "the grain finish cut");

    if let Some(m) = doc.job.layouts[0].stocks[0].material.as_mut() {
        m.grain = Some(Grain::Along(GrainAxis::Y));
    }
    doc.invalidate_changed_operations();
    assert_eq!(doc.status("top"), Status::Stale);
    let plans = doc.plans(0, None);
    assert!(matches!(plans[0], Plan::Keep(_)), "the roughing kept");
    assert!(
        !matches!(plans[1], Plan::Keep(_) | Plan::Relink(..)),
        "the grain finish laid again: {:?}",
        plans[1]
    );
    let loaded = load_models(&doc.job, &dir, &[0]).unwrap();
    let control = Control::new(plans.len());
    // On the grid of the run it is held to.
    control.simulate_coarsely();
    let seq = doc.started("top", control.clone(), &plans);
    let ran = run_setup_watched(
        &doc.job,
        0,
        doc.job.first_machine(0),
        &models_of(&loaded),
        &plans,
        LaidOut::Nothing,
        &control,
        &Threads::all().unwrap(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(ran.result.operations[0].made, Made::Kept);
    assert_eq!(ran.result.operations[1].made, Made::Generated);
    let scene = crate::from_run::scene_of(
        &doc.job,
        &doc.job.setups[0],
        doc.job.first_machine(0),
        (&ran.result, &ran.prepared.fixtures),
    );
    doc.finished(seq, Ok((ran, scene)));
    assert_ne!(doc.status("top"), Status::Stale);
    let along_y = paths(&doc.setups["top"].ran.as_ref().unwrap().ran);
    let afresh = paths(&crate::test_jobs::run_setup_zero(&doc.job, &dir));
    assert_eq!(along_y, afresh, "the run worked out afresh");
    assert_eq!(along_y[0], along_x[0], "the roughing as it was");
    assert_ne!(
        along_y[1], along_x[1],
        "the grain finish along the new grain"
    );
}

fn ops_of(doc: &Document, setup: &str) -> usize {
    doc.setups[setup]
        .ran
        .as_ref()
        .map_or(0, |r| r.ran.result.operations.len())
}

/// After a run, generating one operation keeps the others that have not
/// changed and leaves out the ones that have; one after a changed one, itself
/// unchanged, links its passes again; an operation turned off is shown so and
/// cannot be generated.
#[test]
fn one_operation_is_generated_alone() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let text = std::fs::read_to_string(dir.join("rail-jig.camcraft")).unwrap();
    // The small fixture, so the test runs quickly.
    let text = text.replace("sled_base.step", "hinge_jig.step");
    let job = camcraft_session::parse_job(&text, "rail-jig").unwrap();
    let mut doc = Document::opened(1, Some(dir.join("rail-jig.camcraft")), job);
    let seq = start(&mut doc, "top");
    let ran = ran_zero(&doc.job, &dir);
    doc.finished(seq, ran);
    let kinds = |plans: &[Plan]| -> Vec<&'static str> {
        plans
            .iter()
            .map(|p| match p {
                Plan::Generate => "generate",
                Plan::Make(_) => "make",
                Plan::Relink(..) => "relink",
                Plan::Keep(_) => "keep",
                Plan::Skip => "skip",
            })
            .collect()
    };
    assert!(matches!(
        doc.op_status("top", 0),
        OpStatus::Done | OpStatus::Warnings
    ));
    // Generated alone, unchanged, from the passes it found.
    assert_eq!(kinds(&doc.plans(0, Some(1))), ["keep", "relink"]);
    assert_eq!(
        kinds(&doc.plans(0, None)),
        ["keep", "keep"],
        "the setup keeps what stands"
    );
    // With the material each left, to put back rather than cut again.
    assert!(
        doc.plans(0, None)
            .iter()
            .all(|p| matches!(p, Plan::Keep(k) if k.between.is_some()))
    );

    doc.job.setups[0].operations[0].passes.feed += 100.0;
    assert_eq!(doc.op_status("top", 0), OpStatus::Stale);
    assert!(matches!(
        doc.op_status("top", 1),
        OpStatus::Done | OpStatus::Warnings
    ));
    assert_eq!(kinds(&doc.plans(0, Some(1))), ["skip", "relink"]);
    assert_eq!(
        kinds(&doc.plans(0, None)),
        ["make", "relink"],
        "what comes after a changed operation cuts what it leaves, from the          passes it found from the part"
    );
    assert_eq!(doc.status("top"), Status::Stale);

    // The run cut back to what stands keeps the operations all the same:
    // with the change undone, both are kept as they were linked, from the
    // document's keep (decision 0127).
    doc.invalidate_changed_operations();
    assert_eq!(kinds(&doc.plans(0, None)), ["make", "relink"]);
    doc.job.setups[0].operations[0].passes.feed -= 100.0;
    assert_eq!(kinds(&doc.plans(0, None)), ["keep", "keep"]);
    // The finish changed: its passes are not the ones kept.
    doc.job.setups[0].operations[1].passes.stepover += 0.5;
    assert_eq!(kinds(&doc.plans(0, None)), ["keep", "make"]);
    doc.job.setups[0].operations[1].passes.stepover -= 0.5;
    // Nor are they where the part is placed otherwise.
    doc.job.tolerance *= 0.5;
    assert_eq!(kinds(&doc.plans(0, None)), ["make", "make"]);
    doc.job.tolerance *= 2.0;

    doc.set_enabled("top", 0, false);
    assert_eq!(doc.op_status("top", 0), OpStatus::Disabled);
    assert!(doc.cannot_generate("top", Some(0)).is_some());
}

/// `remove` done as one edit: the log says `said`, the job it leaves is saved
/// and reads back as it is, and one undo puts back the job it was, exactly.
/// The job it left.
fn removed_then_undone(doc: &mut Document, remove: impl FnOnce(&mut Document), said: &str) -> Job {
    doc.checkpoint();
    let before = doc.job.clone();
    remove(doc);
    let after = doc.job.clone();
    assert_eq!(doc.log.last().map(|(_, t)| t.as_str()), Some(said));
    let text = camcraft_session::job_text(&after).unwrap();
    let read = camcraft_session::parse_job(&text, "removed").unwrap();
    assert_eq!(read, after, "saved, it reads back as it is");
    doc.undo();
    assert_eq!(doc.job, before, "one undo puts back the job it was");
    after
}

/// A model a setup machines is removed, and taken out of the setup, its
/// picks and the work zero picked on it with it.
#[test]
fn a_model_in_use_is_removed_with_its_picks() {
    use camcraft_job::{FeatureRef, Origin, PointRef, Snap};
    let mut doc = example();
    let s = &mut doc.job.setups[0];
    s.operations[0].selection.faces.push(FeatureRef {
        model: "sled_base".into(),
        index: 3,
        at: [1.0, 2.0, 3.0],
    });
    s.origin = Origin::Point {
        point: PointRef {
            model: "sled_base".into(),
            snap: Snap::Vertex,
            index: 1,
            at: [0.0; 3],
        },
        offset: [0.0; 3],
    };
    let after = removed_then_undone(
        &mut doc,
        |d| {
            d.remove_model("sled_base");
            assert_eq!(d.selection, Selection::Models);
        },
        "Deleted model 'sled_base', taking it out of layout 'block' and setup 'top'.",
    );
    assert!(after.models.is_empty() && after.layouts[0].parts.is_empty());
    assert!(after.setups[0].operations[0].selection.is_empty());
    assert_eq!(after.setups[0].origin, Origin::default());
    // Undone, it is shown where it was.
    assert_eq!(doc.selection, Selection::Model("sled_base".into()));
}

/// A model two setups name among the parts they machine is taken out of
/// both.
#[test]
fn a_model_two_setups_machine_is_taken_out_of_both() {
    let mut doc = example();
    let second = doc.add_setup();
    for s in &mut doc.job.setups {
        s.models = vec!["sled_base".into()];
    }
    let said = format!(
        "Deleted model 'sled_base', taking it out of layout 'block' and setups 'top' and '{second}'."
    );
    let after = removed_then_undone(&mut doc, |d| d.remove_model("sled_base"), &said);
    assert_eq!(after.setups.len(), 2);
    assert!(after.setups.iter().all(|s| s.models.is_empty()));
}

/// A model a stock is around is taken out of the stock, which is then around
/// the rest it names.
#[test]
fn a_model_a_stock_is_around_is_taken_out_of_it() {
    use camcraft_job::StockSpec;
    let mut doc = example();
    let StockSpec::AroundModels { models, .. } = &mut doc.job.layouts[0].stocks[0].spec else {
        panic!("the example's block is around its models");
    };
    *models = vec!["sled_base".into()];
    doc.job.setups[0].models = vec!["sled_base".into()];
    let copy = doc.duplicate_model("sled_base").unwrap();
    let after = removed_then_undone(
        &mut doc,
        |d| d.remove_model("sled_base"),
        "Deleted model 'sled_base', taking it out of layout 'block' and setup 'top'.",
    );
    assert_eq!(after.layouts[0].stocks[0].spec.models(), [copy.as_str()]);
    assert_eq!(after.setups[0].models, [copy]);
    after.check_setup(0).unwrap();
}

/// A model on a sheet is taken off it, with its copies.
#[test]
fn a_model_on_a_sheet_is_taken_off_it() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sheet.camcraft");
    let job = camcraft_session::read_job(&path).unwrap();
    let mut doc = Document::opened(1, Some(path), job);
    let after = removed_then_undone(
        &mut doc,
        |d| d.remove_model("block"),
        "Deleted model 'block', taking it out of layout 'sheet' and setup 'top'.",
    );
    let parts: Vec<&str> = after.layouts[0].models().collect();
    assert_eq!(parts, ["plate"]);
    after.check_common().unwrap();
}

/// A stock is removed from its layout, and its layout shown; a sheet's
/// parts are freed, each standing where its transform puts it.
#[test]
fn a_stock_is_removed_from_its_layout() {
    let mut doc = example();
    let after = removed_then_undone(
        &mut doc,
        |d| {
            d.remove_stock("block", "block");
            assert_eq!(d.selection, Selection::Layout("block".into()));
        },
        "Deleted stock 'block' of layout 'block'.",
    );
    assert!(after.layouts[0].stocks.is_empty());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sheet.camcraft");
    let job = camcraft_session::read_job(&path).unwrap();
    let mut doc = Document::opened(1, Some(path), job);
    let after = removed_then_undone(
        &mut doc,
        |d| d.remove_stock("sheet", "sheet"),
        "Deleted stock 'sheet' of layout 'sheet'. Its models 'plate' and 'block' stand where \
         their transforms put them now.",
    );
    assert!(after.layouts[0].parts.iter().all(|p| p.sheet.is_none()));
}

/// A setup left with no model, its last removed, forgets its run, plays
/// nothing back, and says why it cannot be generated.
#[test]
fn a_setup_left_with_no_model_forgets_its_run() {
    let (mut doc, dir) = quick_example();
    let seq = start(&mut doc, "top");
    let ran = ran_zero(&doc.job, &dir);
    doc.finished(seq, ran);
    assert!(doc.setups["top"].ran.is_some());
    doc.remove_model("sled_base");
    doc.invalidate_changed_operations();
    let state = &doc.setups["top"];
    assert!(state.ran.is_none(), "nothing stands of its run");
    assert!(!crate::document::paths_fit(state));
    assert_eq!(
        doc.cannot_generate("top", None).as_deref(),
        Some("setup 'top' has no model: its layout has none, or it machines none of them")
    );
}

#[test]
fn operations_are_added_moved_and_removed() {
    let mut doc = example();
    let i = doc
        .add_operation("top", StrategySpec::Parallel { angle: 90.0 })
        .unwrap();
    assert_eq!(i, 2);
    let op = &doc.job.setups[0].operations[2];
    assert_eq!(op.name, "finish 2");
    assert_eq!(
        op.tool.as_deref(),
        Some("finish-6-ball"),
        "the last tool, again"
    );
    doc.move_operation("top", 2, -1);
    assert_eq!(doc.job.setups[0].operations[1].name, "finish 2");
    assert_eq!(doc.selection, Selection::Operation("top".into(), 1));
    doc.move_operation("top", 0, -1);
    assert_eq!(
        doc.job.setups[0].operations[0].name, "rough",
        "nowhere to go"
    );
    doc.remove_operation("top", 1);
    assert_eq!(doc.job.setups[0].operations.len(), 2);
}

/// In a job whose stock is steel, an operation the app makes starts as
/// steel wants, and what its settings show as changed from is the same:
/// down a helix, 0.2 mm left; on a machine that roughs conventional,
/// conventional. In wood it starts as it always has.
#[test]
fn a_new_operation_in_a_metal_starts_as_the_metal_wants() {
    use camcraft_job::{CutDirection, Entry, Material, MaterialKind};
    let mut doc = example();
    for t in doc.job.tools.values_mut() {
        t.presets.clear();
    }
    let adaptive = || StrategySpec::named("adaptive").unwrap();
    let wood = doc.add_operation("top", adaptive()).unwrap();
    let wood = doc.job.setups[0].operations[wood].clone();
    assert_eq!(wood.linking.entry, None);
    assert_eq!(wood.passes.stock_to_leave.radial, 0.5);
    for s in doc.job.layouts.iter_mut().flat_map(|l| &mut l.stocks) {
        s.material = Some(Material::of(MaterialKind::Steel));
    }
    for m in doc.job.specs_mut() {
        m.rough_conventional = true;
    }
    let i = doc.add_operation("top", adaptive()).unwrap();
    let op = doc.job.setups[0].operations[i].clone();
    assert_eq!(op.linking.entry, Some(Entry::Helix));
    assert_eq!(op.passes.stock_to_leave.radial, 0.2);
    assert_eq!(op.passes.stock_to_leave.axial, 0.2);
    let machined = doc.job.first_machine(0).is_some();
    let way = op.strategy.direction();
    assert_eq!(
        way == Some(CutDirection::Conventional),
        machined,
        "conventional where its machine says: {way:?}"
    );
    let def = doc.operation_defaults("top", i).unwrap();
    assert_eq!(def.linking, op.linking);
    assert_eq!(def.passes.stock_to_leave, op.passes.stock_to_leave);
    assert_eq!(def.strategy, op.strategy);
}

/// A new operation starts on the part's silhouette: finishing with the tool's
/// centre inside it, roughing reaching in from outside with a channel a tool wide,
/// set once the tool is known. A 2D one cuts round the silhouette.
#[test]
fn new_operations_start_on_the_silhouette() {
    use camcraft_job::{Boundary, Containment, Outline};
    let mut doc = example();
    let finish = doc
        .add_operation("top", StrategySpec::Parallel { angle: 0.0 })
        .unwrap();
    let b = &doc.job.setups[0].operations[finish].boundary;
    assert_eq!(b.kind, Boundary::Silhouette);
    assert_eq!(b.containment, Containment::Center);
    assert_eq!(b.margin, 0.0);

    let rough = doc
        .add_operation(
            "top",
            StrategySpec::PocketClearing {
                min_ring_length: 3.0,
                conventional: false,
                flat_areas: true,
            },
        )
        .unwrap();
    let tool = doc.job.setups[0].operations[rough].tool.clone().unwrap();
    let diameter = doc.job.tools[&tool].diameter;
    let b = &doc.job.setups[0].operations[rough].boundary;
    assert_eq!(b.kind, Boundary::Silhouette);
    assert_eq!(b.containment, Containment::Outside);
    assert_eq!(b.margin, diameter);

    let profile = doc
        .add_operation(
            "top",
            StrategySpec::Profile {
                side: Default::default(),
                conventional: false,
            },
        )
        .unwrap();
    let o = &doc.job.setups[0].operations[profile];
    assert_eq!(o.outline, Outline::Silhouette);
    assert_eq!(o.boundary, Default::default());
    // And arcs on and off each ring.
    assert!(
        doc.job.setups[0].operations[profile]
            .linking
            .leads
            .is_some()
    );

    // A 2D operation has no additional offset, so a tool never gives it one,
    // even with a boundary round the part that reaches in from outside.
    let o = &mut doc.job.setups[0].operations[profile];
    o.boundary.kind = Boundary::Silhouette;
    o.boundary.containment = Containment::Outside;
    o.tool = None;
    doc.use_tool("top", profile, tool.clone(), None);
    assert_eq!(doc.job.setups[0].operations[profile].boundary.margin, 0.0);

    // Facing starts both ways at the bottom alone, and with a flat end mill
    // steps over 0.7 of its width, its passes running half a tool and the
    // tolerance past the stock.
    let [(_, two_d), ..] = crate::browser::operation_groups();
    let (_, face) = two_d[0][0];
    let face = doc.add_operation("top", face).unwrap();
    doc.use_tool("top", face, "rough-6-flat".into(), None);
    let o = &doc.job.setups[0].operations[face];
    assert_eq!(o.strategy.name(), "face");
    let tool = &doc.job.tools["rough-6-flat"];
    assert_eq!(o.resolve(tool, &doc.job, None).passes.stepdown, None);
    let d = tool.diameter;
    assert!(
        (o.passes.stepover - 0.7 * d).abs() < 1e-9,
        "{}",
        o.passes.stepover
    );
    let StrategySpec::Face { pass_extension, .. } = o.strategy else {
        unreachable!("a face is a face")
    };
    let pass_extension = pass_extension.unwrap();
    assert!((pass_extension - (d / 2.0 + doc.job.tolerance)).abs() < 1e-9);
}

/// A new roughing operation, a 2D pocket among them, leaves half a millimetre
/// for the finish; a new finish or profile cuts to size.
#[test]
fn new_roughing_leaves_stock_for_the_finish() {
    use camcraft_job::StockToLeave;
    let mut doc = example();
    let rough = doc
        .add_operation(
            "top",
            StrategySpec::PocketClearing {
                min_ring_length: 3.0,
                conventional: false,
                flat_areas: true,
            },
        )
        .unwrap();
    assert_eq!(
        doc.job.setups[0].operations[rough].passes.stock_to_leave,
        StockToLeave {
            radial: 0.5,
            axial: 0.5
        }
    );
    let pocket = doc
        .add_operation(
            "top",
            StrategySpec::Pocket {
                conventional: false,
            },
        )
        .unwrap();
    assert_eq!(
        doc.job.setups[0].operations[pocket].passes.stock_to_leave,
        StockToLeave {
            radial: 0.5,
            axial: 0.5
        }
    );
    let profile = doc
        .add_operation(
            "top",
            StrategySpec::Profile {
                side: Default::default(),
                conventional: false,
            },
        )
        .unwrap();
    assert_eq!(
        doc.job.setups[0].operations[profile].passes.stock_to_leave,
        StockToLeave::default()
    );
}

/// A library tool is copied in once: picking the same one again reuses it, and
/// a different one under a taken name gets a free name.
#[test]
fn tools_are_adopted_as_copies() {
    let mut doc = example();
    let same = doc.job.tools["finish-6-ball"].clone();
    assert_eq!(doc.adopt_tool("anything", &same), "finish-6-ball");
    let other = ToolSpec {
        diameter: 3.0,
        ..same
    };
    assert_eq!(doc.adopt_tool("finish-6-ball", &other), "finish-6-ball-2");
    assert_eq!(doc.job.tools.len(), 3);
    assert_eq!(
        doc.job.tools["finish-6-ball-2"].library_name, None,
        "of no library tool"
    );
    let linked = ToolSpec {
        id: Some("one".into()),
        ..other
    };
    assert_eq!(doc.adopt_tool("finish-6-ball", &linked), "finish-6-ball-3");
    assert_eq!(
        doc.job.tools["finish-6-ball-3"].library_name.as_deref(),
        Some("finish-6-ball"),
        "what the library calls it"
    );
}

/// Choosing a tool with a preset fills in the operation from it; choosing one
/// without keeps the operation's values and forgets the preset.
#[test]
fn a_tool_chosen_with_a_preset_fills_in_the_operation() {
    let mut doc = example();
    let mut spec = doc.job.tools["finish-6-ball"].clone();
    spec.diameter = 3.0;
    spec.presets = vec![Preset {
        name: "Finishing".into(),
        rpm: Some(20000),
        feed: Some(900.0),
        stepover: Some(0.2),
        ..Preset::default()
    }];
    let name = doc.adopt_tool("small-ball", &spec);
    let before = doc.job.setups[0].operations[1].clone();
    doc.use_tool("top", 1, name.clone(), Some("Finishing"));
    let op = &doc.job.setups[0].operations[1];
    assert_eq!(op.tool.as_deref(), Some(name.as_str()));
    assert_eq!(op.preset.as_deref(), Some("Finishing"));
    assert_eq!(op.passes.rpm, Some(20000));
    assert_eq!(op.passes.feed, 900.0);
    assert_eq!(op.passes.stepover, 0.2);
    assert_eq!(op.linking, before.linking, "the preset has no plunge feed");

    doc.use_tool("top", 1, "finish-6-ball".into(), None);
    let op = &doc.job.setups[0].operations[1];
    assert_eq!(op.preset, None);
    assert_eq!(op.passes.feed, 900.0, "values stay without a preset");
}

#[test]
fn undo_and_redo_step_through_finished_edits() {
    let mut doc = example();
    doc.job.tolerance = 0.1;
    doc.checkpoint();
    doc.add_setup();
    doc.checkpoint();
    assert_eq!(doc.job.setups.len(), 2);
    doc.undo();
    assert_eq!(doc.job.setups.len(), 1);
    assert_eq!(doc.job.tolerance, 0.1);
    doc.undo();
    assert_eq!(doc.job.tolerance, 0.05);
    assert!(!doc.dirty());
    doc.redo();
    doc.redo();
    assert_eq!(doc.job.setups.len(), 2);
    assert!(doc.redo_name().is_none());
}

/// A tool's edit and what its operations' expressions make of it are one
/// step, named for the tool: undone, both are back and stay back; redone,
/// both come again.
#[test]
fn what_an_edit_works_out_is_undone_with_it() {
    let (mut doc, setup) = with_plate();
    doc.job.tools.insert(
        "t".into(),
        ToolSpec {
            diameter: 6.0,
            ..ToolSpec::default()
        },
    );
    let i = doc
        .add_operation(&setup, StrategySpec::named("adaptive").unwrap())
        .unwrap();
    doc.use_tool(&setup, i, "t".into(), None);
    doc.checkpoint();
    let stepover = |doc: &Document| doc.operation(&setup, i).unwrap().passes.stepover;
    // Adaptive's load, a hardwood full-width cut's cross-section at its
    // stepdown, three quarters of flutes two tools long (decision 0064).
    let (six, ten) = (6.0 * 6.0 * 0.25 / 9.0, 10.0 * 10.0 * 0.25 / 15.0);
    assert!((stepover(&doc) - six).abs() < 1e-9);

    doc.job.tools.get_mut("t").unwrap().diameter = 10.0;
    doc.checkpoint();
    assert!((stepover(&doc) - ten).abs() < 1e-9, "worked out with it");
    assert_eq!(doc.undo_name().as_deref(), Some("diameter of tool t"));
    doc.undo();
    // The next frame works the expressions out again, and changes nothing.
    doc.checkpoint();
    assert_eq!(doc.job.tools["t"].diameter, 6.0);
    assert!((stepover(&doc) - six).abs() < 1e-9);
    assert_eq!(doc.redo_name().as_deref(), Some("diameter of tool t"));
    doc.redo();
    assert!((stepover(&doc) - ten).abs() < 1e-9);
}

/// Undoing a setting shows where it was: its operation selected, and the
/// setting given for its tab.
#[test]
fn undoing_shows_where_the_edit_was() {
    let (mut doc, setup) = with_plate();
    let i = doc
        .add_operation(&setup, StrategySpec::named("adaptive").unwrap())
        .unwrap();
    doc.checkpoint();
    doc.operation_mut(&setup, i).unwrap().linking.ramp_angle = 4.0;
    doc.checkpoint();
    doc.select(Selection::Job);
    assert_eq!(doc.undo().as_deref(), Some("linking.ramp_angle"));
    assert_eq!(doc.selection, Selection::Operation(setup.clone(), i));
    assert_eq!(doc.redo().as_deref(), Some("linking.ramp_angle"));
}

/// A run's reply lands only if it is the latest asked for, and its result goes
/// out of date when the setup changes.
#[test]
fn results_know_when_they_are_out_of_date() {
    let mut doc = example();
    let first = start(&mut doc, "top");
    let second = start(&mut doc, "top");
    assert_eq!(doc.status("top"), Status::Running);
    let failed = || Err(SessionError::Refused);
    doc.finished(first, failed());
    assert_eq!(
        doc.status("top"),
        Status::Running,
        "a superseded reply is dropped"
    );
    doc.finished(second, failed());
    assert_eq!(
        doc.status("top"),
        Status::Failed,
        "a failed run leaves the setup as it is until it changes"
    );

    // A stand-in result, as a run would leave it.
    let kept = doc.keys_shown(0).unwrap();
    // Whether it is made from what it was, asked both ways: its keys made
    // again, and what is read of it, as the tree asks every frame. The two
    // must agree.
    let same = |doc: &Document| {
        let made = doc.keys_shown(0).as_deref() == Some(&*kept);
        assert_eq!(made, doc.read_stands(0, &kept));
        made
    };
    assert!(same(&doc));
    doc.job.setups[0].operations[0].passes.stepover = 2.5;
    assert!(!same(&doc));
    doc.job.setups[0].operations[0].passes.stepover = 3.0;
    doc.job.tools.get_mut("rough-6-flat").unwrap().rpm = 12000;
    assert!(!same(&doc));
    doc.job.tools.get_mut("rough-6-flat").unwrap().rpm = 16000;
    // A tool no operation of this setup uses does not matter to it.
    doc.job.tools.insert("spare".into(), ToolSpec::default());
    assert!(same(&doc));
    // The machine it is generated for matters, and what decides where the
    // part and stock sit, and a tool an operation names going missing.
    let machine = doc.job.machines[0].name.clone();
    doc.job.put_machine("other", Default::default());
    doc.job.machines[0].name = "other".into();
    assert!(!same(&doc));
    doc.job.machines[0].name.clone_from(&machine);
    assert!(same(&doc));
    // Its machine's post changes what its checks note, and so does how its
    // programs are written, one or several, which CC257 reads; its work
    // offset cuts nothing.
    doc.job.spec_mut(&machine).unwrap().post = "grbl".into();
    assert!(!same(&doc));
    doc.job.spec_mut(&machine).unwrap().post = "masso".into();
    doc.job.machines[0].programs[0].wcs = 55;
    assert!(same(&doc));
    let files = doc.job.machines[0].files;
    doc.job.machines[0].files = match files {
        Files::PerSetup => Files::PerOperation,
        Files::PerOperation | Files::PerTool => Files::PerSetup,
    };
    assert!(!same(&doc));
    doc.job.machines[0].programs[0].wcs = 54;
    doc.job.machines[0].files = files;
    doc.job.tolerance = 0.1;
    assert!(!same(&doc));
    doc.job.tolerance = 0.05;
    doc.job.layouts[0].stocks[0].name = "other".into();
    assert!(!same(&doc));
    doc.job.layouts[0].stocks[0].name = "block".into();
    assert!(same(&doc));
    doc.job.tools.remove("rough-6-flat");
    assert!(!same(&doc));
}

/// A part moved is placed again from its model loaded, not read again, and
/// shown where it was until it is; one placement at a time, the latest
/// winning, and nothing generated until the part is where its layout says.
#[test]
fn a_moved_part_is_placed_again_not_read() {
    use camcraft_job::Transform;
    let (mut doc, setup) = with_plate();
    doc.job.tools.insert("t".into(), ToolSpec::default());
    let op = doc
        .add_operation(&setup, StrategySpec::Parallel { angle: 0.0 })
        .unwrap();
    doc.job.setups[0].operations[op].tool = Some("t".into());
    assert_eq!(doc.cannot_generate(&setup, None), None);
    assert!(doc.wanted_loads().is_empty());
    let at = SlotOf::Part("Layout 1".into(), 0);
    // Placed once, where nothing of it stood before.
    let place = |doc: &mut Document, x: f64| {
        doc.job.layouts[0].parts[0].transform = Transform {
            position: [x, 0.0, 0.0],
            ..Transform::default()
        };
        let wanted = doc.wanted_loads();
        let [load] = wanted.as_slice() else {
            panic!("expected one placement, got {wanted:?}");
        };
        let Wanted::Place(model, t) = &load.how else {
            panic!("expected a placement, got {load:?}");
        };
        assert_eq!(load.what, SlotOf::Part("Layout 1".into(), 0));
        (load.key.clone(), model.placed(t).unwrap())
    };
    let (key, placed) = place(&mut doc, 20.0);
    doc.loading(&at, key.clone());
    let bvh = Arc::new(MeshBvh::new(placed.mesh()));
    doc.loaded(&at, &key, Ok((Arc::new(placed), bvh)));
    assert_eq!(doc.cannot_generate(&setup, None), None);

    // Moved again: shown where it was until placed there.
    let (key, placed) = place(&mut doc, 50.0);
    doc.loading(&at, key.clone());
    assert!(
        doc.part_model("Layout 1", 0).is_some(),
        "still shown where it was"
    );
    assert!(
        doc.cannot_generate(&setup, None)
            .is_some_and(|why| why.contains("being placed")),
        "{:?}",
        doc.cannot_generate(&setup, None)
    );
    doc.job.layouts[0].parts[0].transform.position[1] = 10.0;
    assert!(doc.wanted_loads().is_empty(), "one placement at a time");

    let bvh = Arc::new(MeshBvh::new(placed.mesh()));
    let before = doc.log.len();
    doc.loaded(&at, &key, Ok((Arc::new(placed), bvh)));
    let bounds = doc.part_model("Layout 1", 0).unwrap().bounds;
    assert!((bounds.min.x - 30.0).abs() < 1e-9, "{bounds:?}");
    assert_eq!(doc.log.len(), before, "nothing new to say of its file");
    // The later move is placed next.
    assert!(matches!(
        doc.wanted_loads().as_slice(),
        [Load {
            how: Wanted::Place(..),
            ..
        }]
    ));
    // Another file is read, and its part placed once it is.
    doc.job.models[0].path = "q.stl".into();
    assert!(matches!(
        doc.wanted_loads().as_slice(),
        [Load {
            how: Wanted::Read,
            ..
        }]
    ));
}

/// A run cut back to its first operations keeps the scene a run of them alone
/// would have drawn: the same segments at the same times, the same steep
/// descents in the same order, and the same counts.
#[test]
fn a_scene_cut_back_is_the_one_built_for_what_is_left() {
    let (doc, dir) = quick_example();
    let job = &doc.job;
    let (ran, scene) = ran_zero(job, &dir).unwrap();
    let n = ran.result.operations.len();
    assert!(n >= 2 && scene.ops.iter().all(|o| o.count > 0));
    for kept in 0..=n {
        let mut cut = scene.clone();
        super::setup_state::keep_first(&mut cut, kept);
        let mut result = ran.result.clone();
        result.operations.truncate(kept);
        let built =
            crate::from_run::scene_of(job, &job.setups[0], job.first_machine(0), (&result, &[]));
        assert_eq!(cut.segments, built.segments, "{kept} kept");
        assert_eq!(cut.steep, built.steep, "{kept} kept");
        assert_eq!(cut.role_counts, built.role_counts, "{kept} kept");
        assert_eq!(cut.ops.len(), built.ops.len(), "{kept} kept");
        for (a, b) in cut.ops.iter().zip(&built.ops) {
            assert_eq!((&a.name, a.first, a.count), (&b.name, b.first, b.count));
            assert_eq!(a.cutter, b.cutter);
        }
    }
}

/// An operation's defaults are what it would be new with its tool and the
/// preset it names: one just made is all defaults, an edit shows against
/// them, and they stay put while it is edited; another preset is another
/// default.
#[test]
fn an_operations_defaults_are_a_new_one_with_its_tool() {
    let (mut doc, setup) = with_plate();
    let preset = |name: &str, feed: f64| Preset {
        name: name.into(),
        feed: Some(feed),
        ..Preset::default()
    };
    doc.job.tools.insert(
        "quarter".into(),
        ToolSpec {
            diameter: 6.35,
            presets: vec![preset("wood", 2500.0), preset("acrylic", 900.0)],
            ..ToolSpec::default()
        },
    );
    let i = doc
        .add_operation(&setup, StrategySpec::named("adaptive").unwrap())
        .unwrap();
    doc.use_tool(&setup, i, "quarter".into(), Some("wood"));
    let op = |doc: &Document| doc.operation(&setup, i).unwrap().clone();
    let def = doc.operation_defaults(&setup, i).unwrap();
    assert_eq!(op(&doc).passes, def.passes, "new, it is all defaults");
    assert_eq!(op(&doc).linking, def.linking);
    assert_eq!(def.passes.feed, 2500.0, "the preset's feed");

    doc.operation_mut(&setup, i).unwrap().passes.stepover = 9.0;
    let again = doc.operation_defaults(&setup, i).unwrap();
    assert_eq!(again.passes, def.passes, "an edit is not a default");
    assert_ne!(op(&doc).passes.stepover, again.passes.stepover);

    doc.use_tool(&setup, i, "quarter".into(), Some("acrylic"));
    assert_eq!(
        doc.operation_defaults(&setup, i).unwrap().passes.feed,
        900.0
    );
}

/// A new operation takes its tool's preset for the stock's material, and in
/// a metal the tool has none for, one worked out, which it names and its
/// defaults are; with a stock that does not say, the first, as before.
#[test]
fn a_new_operation_takes_the_preset_for_its_stock() {
    use camcraft_job::{Material, MaterialKind};
    let (mut doc, setup) = with_plate();
    let preset = |name: &str, kind: MaterialKind, feed: f64| Preset {
        name: name.into(),
        material: Some(kind),
        feed: Some(feed),
        ..Preset::default()
    };
    doc.job.tools.insert(
        "quarter".into(),
        ToolSpec {
            diameter: 6.35,
            flutes: Some(4),
            presets: vec![
                preset("soft", MaterialKind::Softwood, 2500.0),
                preset("hard", MaterialKind::Hardwood, 1800.0),
            ],
            ..ToolSpec::default()
        },
    );
    let first = doc
        .add_operation(&setup, StrategySpec::named("adaptive").unwrap())
        .unwrap();
    doc.use_tool(&setup, first, "quarter".into(), Some("soft"));
    let added = |doc: &mut Document| {
        let i = doc
            .add_operation(&setup, StrategySpec::named("adaptive").unwrap())
            .unwrap();
        doc.operation(&setup, i).unwrap().clone()
    };
    // The stock says nothing: the first.
    assert_eq!(added(&mut doc).preset.as_deref(), Some("soft"));
    let set = |doc: &mut Document, m: Material| {
        doc.job.layouts[0].stocks[0].material = Some(m);
    };
    set(&mut doc, Material::of(MaterialKind::Hardwood));
    let hard = added(&mut doc);
    assert_eq!(hard.preset.as_deref(), Some("hard"));
    assert_eq!(hard.passes.feed, 1800.0);
    // Mild steel, on no machine: worked out, 30 m/min at 6.35 mm.
    set(&mut doc, Material::of(MaterialKind::Steel));
    let steel = added(&mut doc);
    assert_eq!(steel.preset.as_deref(), Some("Mild steel, worked out"));
    assert_eq!(steel.passes.rpm, Some(1503));
    assert_eq!(steel.passes.feed, 170.0);
    let i = doc.job.setups[0].operations.len() - 1;
    let def = doc.operation_defaults(&setup, i).unwrap();
    assert_eq!(def.passes, steel.passes, "new, it is all defaults");
    assert_eq!(def.linking, steel.linking);
    assert_eq!(steel.linking.ramp_angle, 3.0);
}

/// A setup that can be generated and has not been wants a run, until it is
/// running; stopped, it waits as it is until it changes; and one whose run
/// failed is not tried again until it changes either.
#[test]
fn a_setup_wants_generating_until_it_runs_or_is_left_as_it_is() {
    let (mut doc, setup) = with_plate();
    doc.job.tools.insert("t".into(), ToolSpec::default());
    let op = doc
        .add_operation(&setup, StrategySpec::Parallel { angle: 0.0 })
        .unwrap();
    doc.job.setups[0].operations[op].tool = Some("t".into());
    assert_eq!(
        doc.wanting_runs(),
        vec![(setup.clone(), Some(crate::test_jobs::MACHINE.to_string()))]
    );

    let seq = start(&mut doc, &setup);
    assert!(doc.wanting_runs().is_empty(), "running");
    doc.stop_generating(&setup);
    let running = doc.setups[&setup].running.as_ref().unwrap();
    assert_eq!(running.control.stopped_from(), Some(0));
    doc.finished(seq, Err(SessionError::Run(RunError::Stopped)));
    assert_eq!(doc.status(&setup), Status::Stopped);
    assert!(doc.wanting_runs().is_empty(), "stopped where it stands");
    doc.job.setups[0].operations[op].passes.feed += 1.0;
    assert_eq!(
        doc.wanting_runs(),
        vec![(setup.clone(), Some(crate::test_jobs::MACHINE.to_string()))],
        "changed since"
    );

    let seq = start(&mut doc, &setup);
    doc.finished(seq, Err(SessionError::Refused));
    assert_eq!(doc.status(&setup), Status::Failed);
    assert!(doc.wanting_runs().is_empty(), "failed where it stands");
    doc.resume_generating(&setup);
    assert_eq!(
        doc.wanting_runs(),
        vec![(setup, Some(crate::test_jobs::MACHINE.to_string()))],
        "asked for again"
    );
}

/// A tool that says what decides no cut, its coating, which library tool it
/// is and what each preset is for, as every System library bit does, is as
/// it was generated: its run is not stopped, and its results are not out of
/// date, asked both ways. What does decide a cut still puts them out of date.
#[test]
fn what_a_tool_says_that_cuts_nothing_leaves_its_run_alone() {
    use camcraft_job::{Coating, Grade, MaterialKind, Preset};
    let mut doc = example();
    let preset: Preset = toml::from_str(
        "name = \"Mild steel\"
feed = 170.0
",
    )
    .unwrap();
    {
        let tool = doc.job.tools.get_mut("rough-6-flat").unwrap();
        tool.id = Some("system:quarter-upcut".into());
        tool.coating = Some(Coating::Tin);
        tool.presets = vec![preset];
        tool.presets[0].material = Some(MaterialKind::Steel);
        tool.presets[0].grade = Some(Grade::Mild);
        tool.presets[0].worked_out = true;
        tool.presets[0].ramp_angle = Some(2.0);
    }
    let kept = doc.keys_shown(0).unwrap();
    let same = |doc: &Document| {
        let made = doc.keys_shown(0).as_deref() == Some(&*kept);
        assert_eq!(made, doc.read_stands(0, &kept));
        made
    };
    let first_changed = |doc: &Document| doc.keys_shown(0).unwrap().against(&kept).first_changed();
    assert!(same(&doc), "nothing changed");
    assert_eq!(first_changed(&doc), None);

    let _ = start(&mut doc, "top");
    doc.stop_changed_runs();
    let stopped = doc.setups["top"]
        .running
        .as_ref()
        .unwrap()
        .control
        .stopped_from();
    assert_eq!(stopped, None, "a run just sent is not stopped");

    // What a preset is for, and the coating, changed: still as generated.
    {
        let tool = doc.job.tools.get_mut("rough-6-flat").unwrap();
        tool.coating = None;
        tool.presets[0].material = Some(MaterialKind::Aluminium);
        tool.presets[0].grade = None;
    }
    assert!(same(&doc));
    // What cuts, changed: out of date.
    doc.job.tools.get_mut("rough-6-flat").unwrap().diameter += 1.0;
    assert!(!same(&doc));
    assert_eq!(first_changed(&doc), Some(0));
}

/// A run in flight is stopped from the first of its operations changed since
/// it was sent, the ones before it going on; from the first of all when what
/// shapes every cut changes; and not at all for an operation added after them.
#[test]
fn a_run_is_stopped_from_what_changed() {
    let mut doc = example();
    let _ = start(&mut doc, "top");
    let stopped = |doc: &Document| {
        doc.setups["top"]
            .running
            .as_ref()
            .unwrap()
            .control
            .stopped_from()
    };
    doc.stop_changed_runs();
    assert_eq!(stopped(&doc), None);
    doc.duplicate_operation("top", 1);
    doc.stop_changed_runs();
    assert_eq!(stopped(&doc), None, "added after them all");
    doc.job.setups[0].operations[1].passes.feed += 1.0;
    doc.stop_changed_runs();
    assert_eq!(stopped(&doc), Some(1));
    doc.job.tolerance *= 2.0;
    doc.stop_changed_runs();
    assert_eq!(stopped(&doc), Some(0));
}

/// Editing settles once the job has stayed as it is a moment, or longer while
/// a field is still being typed in; until then it says how long is left, for
/// a frame to be drawn then, though nothing else moves.
#[test]
fn editing_settles_after_a_moment_as_it_is() {
    use std::time::{Duration, Instant};
    let mut doc = example();
    let t = Instant::now() + Duration::from_secs(10);
    let ms = Duration::from_millis;
    assert!(
        doc.until_settled(t, false).is_zero(),
        "nothing changed since it opened"
    );
    doc.job.tolerance *= 2.0;
    assert_eq!(doc.until_settled(t, false), ms(300), "just changed");
    assert_eq!(doc.until_settled(t + ms(100), false), ms(200));
    assert!(doc.until_settled(t + ms(400), false).is_zero());
    assert!(
        !doc.until_settled(t + ms(400), true).is_zero(),
        "still typing"
    );
    assert!(doc.until_settled(t + ms(1600), true).is_zero());
}

/// What a run has made so far shows as it is made: the operations made are
/// done, the rest still under way, and the setup still running; the
/// playhead of a setup shown before stays where it was.
#[test]
fn what_a_run_has_made_so_far_shows_at_once() {
    let (mut doc, dir) = quick_example();
    let seq = start(&mut doc, "top");
    let (ran, scene) = ran_zero(&doc.job, &dir).unwrap();
    doc.finished(seq, Ok((ran.clone(), scene.clone())));
    doc.setups.get_mut("top").unwrap().view.at = Playhead::at(3);

    let seq = start(&mut doc, "top");
    let mut first = ran.clone();
    first.result.operations.truncate(1);
    first.result.keyframes.truncate(2);
    first.result.named.truncate(2);
    first.finished = false;
    let scene = crate::from_run::scene_of(
        &doc.job,
        &doc.job.setups[0],
        doc.job.first_machine(0),
        (&first.result, &first.prepared.fixtures),
    );
    doc.so_far(seq, first, scene);
    assert_eq!(doc.status("top"), Status::Running);
    assert!(matches!(
        doc.op_status("top", 0),
        OpStatus::Done | OpStatus::Warnings
    ));
    assert_eq!(doc.op_status("top", 1), OpStatus::Waiting);
    let state = &doc.setups["top"];
    assert_eq!(state.ran.as_ref().unwrap().ran.result.operations.len(), 1);
    assert_eq!(state.view.at, Playhead::at(3), "kept where it was");
}

/// What an operation's work shows of its passes as it finds them is drawn,
/// no more often than a preview is made again; and once the operation is
/// made, its preview goes, since what it made is drawn instead.
#[test]
fn passes_show_as_they_are_found_until_their_operation_is_made() {
    use std::time::{Duration, Instant};
    let (mut doc, dir) = quick_example();
    let operations = doc.setup("top").map_or(0, |s| s.operations.len());
    let control = Control::new(operations);
    let seq = doc.started("top", control.clone(), &[]);
    let line = |y: f64| vec![DVec3::new(0.0, y, 0.0), DVec3::new(10.0, y, 0.0)];
    control.watch(1).show([line(0.0), line(1.0)]);
    let preview = |doc: &Document| {
        let r = doc.setups["top"].running.as_ref().unwrap();
        (r.preview.lines.len(), r.preview_key)
    };
    let (none, key) = preview(&doc);
    assert_eq!(none, 0);
    let later = Instant::now() + Duration::from_secs(1);
    doc.take_previews(later);
    let (lines, shown) = preview(&doc);
    assert!(lines >= 2, "{lines}");
    assert_ne!(shown, key, "drawn again");
    // Not made again before its time, whatever has come since.
    control.watch(1).show([line(2.0)]);
    doc.take_previews(later + Duration::from_millis(10));
    assert_eq!(preview(&doc).0, lines);
    doc.take_previews(later + Duration::from_secs(1));
    assert!(preview(&doc).0 > lines);

    // Both operations made: nothing is left to preview.
    let (ran, scene) = ran_zero(&doc.job, &dir).unwrap();
    let mut both = ran;
    both.finished = false;
    doc.so_far(seq, both, scene);
    assert_eq!(preview(&doc).0, 0);
}

/// Add box adds a box as a model with a size to start from, as a part of
/// the layout of the setup in hand, the model selected; a second gets a name of its own;
/// and a job saved elsewhere leaves a box, which has no file, as it is.
#[test]
fn a_box_is_added_as_a_model_with_no_file() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    let first = doc.add_box();
    let second = doc.add_box();
    assert_ne!(first, second);
    let def = doc.job.models.iter().find(|m| m.name == first).unwrap();
    assert!(def.path.is_empty());
    assert!(def.box_size.is_some_and(|s| s.iter().all(|v| *v > 0.0)));
    // The model is selected, whose panel has its size (decision 0093).
    assert_eq!(doc.selection, Selection::Model(second.clone()));
    let parts: Vec<&str> = doc.job.layouts[0].models().collect();
    assert_eq!(parts, [first.as_str(), second.as_str()]);
    assert!(doc.job.setups[0].models.is_empty(), "it machines them all");

    // Wanted as a model is, keyed by its size: a size changed is loaded again.
    let wanted = doc.wanted_loads();
    assert_eq!(wanted.len(), 2);
    let key = wanted[0].key.clone();
    assert_eq!(key.path, PathBuf::new());
    doc.job.models[0].box_size = Some([10.0, 20.0, 30.0]);
    assert_ne!(doc.wanted_loads()[0].key, key);

    super::rebase(&mut doc.job, Path::new("/a"), Path::new("/b/c"));
    assert!(doc.job.models.iter().all(|m| m.path.is_empty()));
}

/// In a job in inches, what is added starts at round inch sizes: a new job's
/// tolerance, a box, each shape, a clamp and its clearance; in a job in
/// millimetres, at the millimetre ones.
#[test]
fn what_is_added_in_inches_starts_round() {
    use camcraft_job::{FixtureShape, LengthUnit, Shape};
    let mut doc = crate::test_jobs::untitled(1, LengthUnit::Inch);
    assert_eq!(doc.job.tolerance, 0.0508);
    let around = |doc: &Document, layout: usize| {
        let camcraft_job::StockSpec::AroundModels { margin, below, .. } =
            doc.job.layouts[layout].stocks.last().unwrap().spec
        else {
            panic!("a stock round its models");
        };
        (margin, below)
    };
    assert_eq!(around(&doc, 0), ([25.4, 25.4, 2.032], 0.0));
    let layout = doc.add_layout();
    doc.add_stock(&layout).unwrap();
    assert_eq!(around(&doc, 1), ([25.4, 25.4, 2.032], 0.0));
    assert_eq!(
        around(&crate::test_jobs::untitled(1, LengthUnit::Mm), 0),
        ([25.0, 25.0, 2.0], 0.0)
    );
    let b = doc.add_box();
    let size = doc
        .job
        .models
        .iter()
        .find(|m| m.name == b)
        .unwrap()
        .box_size;
    assert_eq!(size, Some([304.8, 152.4, 25.4]));
    let tube = doc.add_shape(Shape::ALL[1]);
    let shape = doc
        .job
        .models
        .iter()
        .find(|m| m.name == tube)
        .unwrap()
        .shape;
    assert_eq!(
        shape,
        Some(Shape::Tube {
            outer: 50.8,
            inner: 31.75,
            height: 50.8
        })
    );
    let setup = doc.job.setups[0].name.clone();
    let clamp = doc.add_fixture(&setup, &NewFixture::Box).unwrap();
    let f = doc.job.setups[0]
        .fixtures
        .iter()
        .find(|f| f.name == clamp)
        .unwrap();
    assert_eq!(f.clearance, 5.08);
    let FixtureShape::Box { size, top, .. } = &f.shape else {
        panic!("a box: {f:?}");
    };
    assert_eq!(*size, [50.8, 25.4]);
    assert_eq!(top.offset, 25.4);
    assert_eq!(fixture_default(f, LengthUnit::Inch), *f);

    let mut mm = crate::test_jobs::untitled(1, LengthUnit::Mm);
    assert_eq!(mm.job.tolerance, camcraft_job::NEW_JOB_TOLERANCE);
    let b = mm.add_box();
    let size = mm.job.models.iter().find(|m| m.name == b).unwrap().box_size;
    assert_eq!(size, Some([300.0, 150.0, 25.0]));
}

/// Each shape is added as a box is: a model with no file, named for its
/// kind, of sizes the job takes, selected, and loaded again when a size
/// changes.
#[test]
fn a_shape_is_added_as_a_box_is() {
    use camcraft_job::Shape;
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    let names: Vec<String> = Shape::ALL.iter().map(|s| doc.add_shape(*s)).collect();
    assert_eq!(
        names,
        ["Cylinder", "Tube", "Cone", "Sphere", "Dome", "Wedge"]
    );
    assert_eq!(doc.add_shape(Shape::ALL[0]), "Cylinder 2");
    assert_eq!(doc.selection, Selection::Model("Cylinder 2".into()));
    for def in &doc.job.models {
        assert!(def.path.is_empty() && def.box_size.is_none() && def.is_made());
        assert_eq!(def.shape.and_then(|s| s.fault()), None);
    }
    let key = doc.wanted_loads()[0].key.clone();
    assert_eq!(key.path, PathBuf::new());
    *doc.job.models[0]
        .shape
        .as_mut()
        .unwrap()
        .size_mut("height")
        .unwrap() = 10.0;
    assert_ne!(doc.wanted_loads()[0].key, key);
    super::rebase(&mut doc.job, Path::new("/a"), Path::new("/b/c"));
    assert!(doc.job.models.iter().all(|m| m.path.is_empty()));
}

/// A model added to a job with no layout makes one, holding it, with a block
/// around it, held by the setup in hand where it holds none, else by a new
/// setup; added where a layout is, it is a part of the layout of the setup
/// in hand, and of what that setup machines where it names its parts.
#[test]
fn a_model_added_goes_into_the_layout_in_hand() {
    use camcraft_job::StockSpec;
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    doc.job.layouts.clear();
    doc.job.setups[0].places.clear();
    let first = doc.add_box();
    assert_eq!(doc.job.layouts.len(), 1);
    let l = &doc.job.layouts[0];
    assert_eq!(l.name, "Layout 1");
    assert_eq!(l.models().collect::<Vec<_>>(), [first.as_str()]);
    assert!(
        matches!(&l.stocks[0].spec, StockSpec::AroundModels { models, .. } if models.is_empty())
    );
    assert_eq!(doc.job.setups.len(), 1, "the setup in hand holds it");
    assert_eq!(doc.job.setups[0].layout(), Some("Layout 1"));

    // A job with no setup and no layout gets both.
    let mut bare = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    bare.job.layouts.clear();
    bare.job.setups.clear();
    bare.active = None;
    let only = bare.add_box();
    assert_eq!(bare.job.setups.len(), 1);
    assert_eq!(bare.job.setups[0].layout(), Some("Layout 1"));
    assert_eq!(
        bare.active.as_deref(),
        Some(bare.job.setups[0].name.as_str())
    );
    assert!(bare.job.layouts[0].holds(&only));
    bare.job.check_common().unwrap();

    // A second layout, held by a second setup in hand that names its parts:
    // the box goes there, and into what it machines.
    let mut other = camcraft_job::Layout::new("other");
    other
        .parts
        .push(camcraft_job::LayoutPart::of(first.clone()));
    doc.job.layouts.push(other);
    let setup = doc.add_setup();
    let s = doc.setup_mut(&setup).unwrap();
    s.places = vec![camcraft_job::LayoutPlace::of("other")];
    s.models = vec![first.clone()];
    doc.select(Selection::Setup(setup.clone()));
    let second = doc.add_box();
    assert!(doc.job.layouts[1].holds(&second));
    assert!(
        !doc.job.layouts[0].holds(&second),
        "only the layout in hand"
    );
    assert_eq!(doc.setup(&setup).unwrap().models, [first, second]);
}

/// What a setup machines is narrowed part by part, but never to nothing: the
/// last part left cannot be taken out. Taking one out of a setup that
/// machines them all names the rest.
#[test]
fn the_last_part_machined_cannot_be_taken_out() {
    let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
    let a = doc.add_box();
    let b = doc.add_box();
    let setup = doc.job.setups[0].name.clone();
    assert!(doc.machines(&setup, &a) && doc.machines(&setup, &b));
    assert!(doc.set_machined(&setup, &a, false));
    assert_eq!(doc.job.setups[0].models, std::slice::from_ref(&b));
    assert!(!doc.machines(&setup, &a));
    assert!(!doc.set_machined(&setup, &b, false), "the last");
    assert_eq!(doc.job.setups[0].models, std::slice::from_ref(&b));
    assert!(doc.set_machined(&setup, &a, true));
    assert!(doc.machines(&setup, &a) && doc.machines(&setup, &b));
}

/// Every setup keeps its runs in the document's keep: one with no state
/// yet, asked what a run of it does, and one whose state is made by any
/// way in, before or after it is asked. None keeps in one of its own.
#[test]
fn every_setup_keeps_in_the_documents_keep() {
    let mut doc = example();
    let name = doc.job.setups[0].name.clone();
    assert!(!doc.setups.contains_key(&name));
    assert!(Arc::ptr_eq(doc.store_of(&name).kept_in(), &doc.keep));
    doc.run_on(&name, "router");
    assert!(Arc::ptr_eq(doc.store_of(&name).kept_in(), &doc.keep));
    doc.state_mut(&name);
    assert!(Arc::ptr_eq(doc.setups[&name].store.kept_in(), &doc.keep));
}

/// Cut tool by tool, an operation moved up is made before one listed before
/// it: what is made, what waits and what failed are each the operation it is,
/// in the tree and in the bar.
#[test]
fn what_is_made_tool_by_tool_is_marked_where_it_is_listed() {
    use super::progress::Part;
    let (mut doc, dir) = quick_example();
    doc.duplicate_operation("top", 0);
    doc.job.setups[0].group_by_tool = true;
    let (ran, scene) = ran_zero(&quick_example().0.job, &dir).unwrap();
    let seq = start(&mut doc, "top");
    // Listed A, B, C, cut A, C, B: two made.
    let mut two = ran;
    two.finished = false;
    two.result.order = vec![0, 2, 1];
    assert_eq!(two.result.operations.len(), 2);
    doc.so_far(seq, two, scene);
    let waits: Vec<bool> = doc
        .op_statuses("top")
        .iter()
        .map(|s| *s == OpStatus::Waiting)
        .collect();
    assert_eq!(waits, [false, true, false]);
    let parts: Vec<bool> = doc
        .bar_of("top", doc.shown_machine_of("top").as_deref())
        .unwrap()
        .ops
        .iter()
        .map(|o| matches!(o.part, Part::Made))
        .collect();
    assert_eq!(parts, [true, false, true]);

    doc.lost(seq, "it broke".into());
    let failed: Vec<bool> = doc
        .op_statuses("top")
        .iter()
        .map(|s| *s == OpStatus::Failed)
        .collect();
    assert_eq!(failed, [false, true, false]);
}

/// What the Checks window says of `state`, standing as `status`.
#[cfg(feature = "ui-snapshots")]
fn checks_said(state: &mut SetupState, status: Status) -> String {
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    let h = egui_kittest::Harness::builder().build_ui(|ui| {
        let _ = crate::playback::checks(ui, state, status);
    });
    h.query_all_by(|n| n.label().is_some() || n.value().is_some())
        .flat_map(|n| {
            let n = n.accesskit_node();
            [n.label(), n.value()]
        })
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
}

/// The Checks window says that nothing is wrong only of a whole run that
/// stands: one still being made, or stopped, is not checked, and one cut back
/// by an edit has no checks.
#[cfg(feature = "ui-snapshots")]
#[test]
fn checks_pass_only_a_run_that_was_checked() {
    const FINE: &str = "No problems found.";
    let (mut doc, dir) = quick_example();
    let (ran, scene) = ran_zero(&doc.job, &dir).unwrap();
    let seq = start(&mut doc, "top");
    doc.finished(seq, Ok((ran.clone(), scene.clone())));
    let state = doc.setups.get_mut("top").unwrap();
    let said = checks_said(state, Status::Verified);
    assert!(said.contains(FINE) && said.contains("passed"), "{said}");

    for (status, why) in [
        (Status::Running, "Still generating"),
        (Status::Stopped, "stopped"),
        (Status::Failed, "failed"),
    ] {
        let seq = start(&mut doc, "top");
        let mut so_far = ran.clone();
        so_far.finished = false;
        so_far.checks = Default::default();
        doc.so_far(seq, so_far, scene.clone());
        let said = checks_said(doc.setups.get_mut("top").unwrap(), status);
        assert!(!said.contains(FINE), "{status:?}: {said}");
        assert!(said.contains(why), "{status:?}: {said}");
    }

    // Changed since: what was found stands as what was found then.
    let seq = start(&mut doc, "top");
    doc.finished(seq, Ok((ran, scene)));
    let state = doc.setups.get_mut("top").unwrap();
    let said = checks_said(state, Status::Stale);
    assert!(
        !said.contains(FINE) && said.contains("has changed since"),
        "{said}"
    );
    let seq = start(&mut doc, "top");
    doc.finished(seq, ran_zero(&doc.job, &dir));
    let state = doc.setups.get_mut("top").unwrap();
    state.trim_run(1);
    assert!(state.ran.as_ref().unwrap().ran.checks.groups.is_empty());
}

/// A setup cut on two machines: its mark is the worse run's, and says whose
/// it is, or the shown machine's where they stand alike.
#[test]
fn a_setups_mark_is_of_the_machine_that_stands_worst() {
    let (mut doc, _) = quick_example();
    let shown = doc.shown_machine_of("top").unwrap();
    let mut other = doc.job.machines[0].clone();
    other.name = "other".into();
    doc.job.machines.push(other);
    assert_eq!(doc.worst("top"), (Some(shown.clone()), Status::NotRun));
    let seq = doc.started_for("top", Some("other"), Control::new(2), &[]);
    doc.lost(seq, "it broke".into());
    assert_eq!(doc.worst("top"), (Some("other".into()), Status::Failed));
    assert_eq!(doc.status("top"), Status::NotRun);
    doc.run_on("top", "other");
    assert_eq!(doc.worst("top"), (Some("other".into()), Status::Failed));
}
