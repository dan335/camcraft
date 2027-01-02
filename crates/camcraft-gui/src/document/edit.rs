//! Editing a job: its models, stocks, setups, operations and tools, each change
//! carrying every reference to what it renames, moves or removes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use camcraft_geom::bvh::MeshBvh;
use camcraft_job::{
    Job, LayoutPart, LayoutPlace, LengthUnit, MadeFor, Material, ModelDef, Operation, Origin,
    Program, Setup, Shape, StrategySpec, ToolNumber, ToolSpec, Transform, starting,
};
use camcraft_session::files::fs::relative_path;
use camcraft_session::library::presets::{self, ForMachine};

use crate::tools::editor::WorkFor;
use camcraft_session::{Model, SessionError};

use super::{
    Document, Level, ModelKey, ModelSlot, Selection, SlotOf, checked_name, free, moved_index, shift,
};

/// Whether `path` names an STL, which says nothing of its units.
pub fn is_stl(path: impl AsRef<Path>) -> bool {
    path.as_ref()
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("stl"))
}

/// How a wanted model is to be had.
#[derive(Debug, Clone)]
pub enum Wanted {
    /// Read from its file.
    Read,
    /// Turned and scaled again as its model now says, from this, what was
    /// read of its file before: its file is not read again
    /// ([`Model::read_again_as`]).
    Again(Arc<Model>),
    /// Placed: this, its model loaded as its file has it, placed by this.
    Place(Arc<Model>, Transform),
}

/// A model to load, or a part to place.
#[derive(Debug, Clone)]
pub struct Load {
    /// What it fills.
    pub what: SlotOf,
    /// Its model.
    pub def: ModelDef,
    /// What it is asked for as, to tell a reply from one since superseded.
    pub key: ModelKey,
    /// How it is had.
    pub how: Wanted,
}

/// What model files chosen to add are for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelsFor {
    /// The job, laid in the layout of the setup in hand.
    Job,
    /// The job and setup `0`, which machines them: added from its panel.
    Setup(String),
    /// Fixtures of setup `0`: in the job, laid in no layout, each a fixture
    /// of the setup, added from its Fixtures +.
    Fixtures(String),
}

impl Document {
    // ---- models ---------------------------------------------------------------

    /// Models that should be loaded and are not, or are loaded from something that
    /// has since changed, and parts of layouts that should be placed and are not,
    /// or are placed otherwise: each with what to load it as, and how. A file
    /// is read once for its units, body and tolerance: a model turned or
    /// scaled otherwise is turned and scaled again from what was read. A part is
    /// placed once its model is loaded, from it; one being placed, or a model
    /// being read or turned again, waits for that to finish, so a part dragged
    /// about is placed as often as it can be and no more.
    pub fn wanted_loads(&self) -> Vec<Load> {
        let dir = self.dir();
        let mut out = Vec::new();
        for def in &self.job.models {
            // An STL waits for its units rather than failing without them.
            if is_stl(&def.path) && def.units.is_none() {
                continue;
            }
            let key = self.key_in(&dir, def);
            let current = self.models.get(&def.name);
            if current.map(ModelSlot::key) != Some(&key) {
                if self.reading.contains_key(&def.name) {
                    continue;
                }
                let how = match current {
                    Some(ModelSlot::Ready(was, model, _)) if was.same_read(&key) => {
                        Wanted::Again(model.clone())
                    }
                    _ => Wanted::Read,
                };
                out.push(Load {
                    what: SlotOf::Model(def.name.clone()),
                    def: def.clone(),
                    key,
                    how,
                });
                continue;
            }
            let Some(ModelSlot::Ready(_, model, _)) = current else {
                continue;
            };
            for layout in &self.job.layouts {
                for (i, part) in layout.parts_of(&def.name) {
                    if part.transform == Transform::default() {
                        continue;
                    }
                    let at = (layout.name.clone(), i);
                    let placed = key.placed(&part.transform);
                    if self.placing.contains_key(&at)
                        || self.parts.get(&at).map(ModelSlot::key) == Some(&placed)
                    {
                        continue;
                    }
                    out.push(Load {
                        what: SlotOf::Part(at.0, at.1),
                        def: def.clone(),
                        key: placed,
                        how: Wanted::Place(model.clone(), part.transform),
                    });
                }
            }
        }
        out
    }

    /// A model has started loading, or a part being placed: a model or a
    /// part loaded before is shown as it was until it is, never nothing.
    pub fn loading(&mut self, what: &SlotOf, key: ModelKey) {
        match what {
            SlotOf::Model(name) => {
                if matches!(self.models.get(name), Some(ModelSlot::Ready(..))) {
                    self.reading.insert(name.clone(), key);
                } else {
                    self.models.insert(name.clone(), ModelSlot::Loading(key));
                }
            }
            SlotOf::Part(layout, index) => match self.parts.entry((layout.clone(), *index)) {
                std::collections::btree_map::Entry::Occupied(at) => {
                    self.placing.insert(at.key().clone(), key);
                }
                std::collections::btree_map::Entry::Vacant(at) => {
                    at.insert(ModelSlot::Loading(key));
                }
            },
        }
    }

    /// A model has loaded, or a part has been placed, or either failed to. A
    /// reply for something since asked for differently is dropped.
    pub fn loaded(
        &mut self,
        what: &SlotOf,
        key: &ModelKey,
        result: Result<(Arc<Model>, Arc<MeshBvh>), SessionError>,
    ) {
        // A model renamed while its file was read waits under its new name.
        let waiting = match what {
            SlotOf::Model(name) => self.waiting_for(name, key).map(SlotOf::Model),
            SlotOf::Part(..) => None,
        };
        let what = waiting.as_ref().unwrap_or(what);
        let (name, placed) = match what {
            SlotOf::Model(name) => {
                let again = self.reading.get(name) == Some(key);
                if again {
                    self.reading.remove(name);
                }
                let first =
                    matches!(self.models.get(name), Some(ModelSlot::Loading(k)) if k == key);
                // Turned again from what was read, it says nothing new of
                // its file; one gone meanwhile is not put back.
                let gone = again && !self.models.contains_key(name);
                if !(again || first) || gone {
                    return;
                }
                let turned = again
                    && matches!(self.models.get(name), Some(ModelSlot::Ready(k, ..)) if k.same_read(key));
                (name.clone(), turned)
            }
            SlotOf::Part(layout, index) => {
                let at = (layout.clone(), *index);
                let again = self.placing.get(&at) == Some(key);
                if again {
                    self.placing.remove(&at);
                }
                let first = matches!(self.parts.get(&at), Some(ModelSlot::Loading(k)) if k == key);
                if !(again || first) {
                    return;
                }
                let model = self.job.layout(layout).and_then(|l| l.parts.get(*index));
                (model.map(|p| p.model.clone()).unwrap_or_default(), true)
            }
        };
        let slot = match result {
            Ok((model, bvh)) => {
                // Placed, it says nothing new of its file.
                if !placed {
                    for n in &model.notes {
                        self.log.push((Level::Info, format!("{name}: {n}")));
                    }
                    for w in &model.warnings {
                        self.log.push((Level::Warn, format!("{name}: {w}")));
                    }
                }
                ModelSlot::Ready(key.clone(), model, bvh)
            }
            Err(e) => {
                let missing = matches!(e, SessionError::ModelMissing { .. });
                let why = crate::app::explain(&e);
                self.note(Level::Error, why.clone());
                ModelSlot::Failed {
                    key: key.clone(),
                    why,
                    missing,
                }
            }
        };
        match what {
            SlotOf::Model(name) => {
                // Turned again, its panel shows what was measured of it as
                // it was until it is measured as it is, rather than its rows
                // giving way to a line that it is being measured.
                let was = self.models.insert(name.clone(), slot);
                match was {
                    Some(ModelSlot::Ready(_, old, _)) if placed && old.is_measured() => {
                        self.measured_before.insert(name.clone(), old);
                    }
                    _ if !placed => {
                        self.measured_before.remove(name);
                    }
                    _ => {}
                }
            }
            SlotOf::Part(layout, index) => {
                self.parts.insert((layout.clone(), *index), slot);
            }
        }
    }

    /// The model that waits for what was read under `key`, asked for as
    /// `name`: that one where it still waits, or else another that waits for
    /// the same.
    fn waiting_for(&self, name: &str, key: &ModelKey) -> Option<String> {
        let waits = |n: &str| {
            self.reading.get(n) == Some(key)
                || matches!(self.models.get(n), Some(ModelSlot::Loading(k)) if k == key)
        };
        if waits(name) {
            return Some(name.to_string());
        }
        self.models.keys().find(|n| waits(n)).cloned()
    }

    /// The names of models whose files are not where the job says.
    pub fn missing_models(&self) -> Vec<String> {
        self.models
            .iter()
            .filter(|(_, s)| matches!(s, ModelSlot::Failed { missing: true, .. }))
            .map(|(n, _)| n.clone())
            .collect()
    }

    /// How the job names `file`: relative to it when it has been saved, whole when
    /// it has not.
    pub(super) fn job_path_for(&self, file: &Path) -> String {
        match &self.path {
            Some(_) => relative_path(&self.dir(), file),
            None => file.display().to_string(),
        }
    }

    /// Add model files `files` for `into`: to the job, laid in the layout of
    /// the setup in hand ([`Document::add_models`]); to setup `s` too, which
    /// machines them ([`Document::include_models`]); or each as a fixture of
    /// setup `s`, in the job but laid in no layout, the last selected. One
    /// edit. Returns the names given.
    pub fn add_models_for(&mut self, files: &[PathBuf], into: &ModelsFor) -> Vec<String> {
        match into {
            ModelsFor::Fixtures(setup) => {
                let names = self.push_models(files);
                self.make_fixtures(setup, &names);
                names
            }
            ModelsFor::Job => self.add_models(files),
            ModelsFor::Setup(setup) => {
                let names = self.add_models(files);
                self.include_models(setup, &names);
                names
            }
        }
    }

    /// Make each of models `names` a fixture of setup `setup`, standing
    /// where its file puts it, the last selected.
    pub(super) fn make_fixtures(&mut self, setup: &str, names: &[String]) {
        for name in names {
            self.add_fixture(setup, &super::NewFixture::Model(name.clone()));
        }
    }

    /// Add model files, each under a name from its file name, each a part of
    /// the layout of the setup in hand where its file puts it
    /// ([`Document::take_in`]). Returns the names given.
    pub fn add_models(&mut self, files: &[PathBuf]) -> Vec<String> {
        let names = self.push_models(files);
        let taken = self.take_in(&names);
        if let Some(last) = names.last() {
            self.select_taken_in(taken, last);
        }
        names
    }

    /// Add model files to the job's models alone, each under a name from its
    /// file name, laid in no layout. Returns the names given.
    fn push_models(&mut self, files: &[PathBuf]) -> Vec<String> {
        let mut names = Vec::new();
        for file in files {
            let base = file
                .file_stem()
                .map_or_else(|| "model".into(), |s| s.to_string_lossy().into_owned());
            let name = free(&base, self.job.models.iter().map(|m| m.name.as_str()));
            self.job.models.push(ModelDef {
                expressions: Default::default(),
                box_size: None,
                shape: None,
                body: None,
                name: name.clone(),
                path: self.job_path_for(file),
                // An STL says nothing of its units; millimetres is a start the
                // person sees, and can change, before anything is cut.
                units: is_stl(file).then_some(LengthUnit::Mm),
                rotation: [0.0; 3],
                scale: 1.0,
                origin: None,
            });
            names.push(name);
        }
        names
    }

    /// Select what model `name`, just added and taken in, `taken`, became:
    /// its part in the layout it went into, or the setup made to hold it
    /// where the job had none, so the view shows it where it stands.
    pub(super) fn select_taken_in(&mut self, taken: Option<super::layouts::TakenIn>, name: &str) {
        let selection = match taken {
            Some(super::layouts::TakenIn {
                setup: Some(setup), ..
            }) => Selection::Setup(setup),
            Some(super::layouts::TakenIn { layout, .. }) => {
                match self
                    .job
                    .layout(&layout)
                    .and_then(|l| l.parts_of(name).last())
                {
                    Some((at, _)) => Selection::Part(layout, at),
                    None => Selection::Layout(layout),
                }
            }
            None => Selection::Model(name.into()),
        };
        self.select(selection);
    }

    /// Add a box as a model, of a size to start from that its panel changes,
    /// a board ([`starting::BOX`], round inches in a job in inches), a part
    /// of the layout of the setup in hand ([`Document::take_in`]).
    /// The model is selected, not the part it became, as a model from a file
    /// is: a box's size, the first thing set, is on the model's panel.
    /// Returns the name given.
    pub fn add_box(&mut self) -> String {
        let size = starting::BOX.of(self.job.unit);
        self.add_made("Box", Some(size), None)
    }

    /// Add a new one of `shape`'s kind as a model, as [`Document::add_box`]
    /// adds a box, at the size its kind starts at in the job's unit
    /// ([`Shape::starting`]), named for its kind. Returns the name given.
    pub fn add_shape(&mut self, shape: Shape) -> String {
        let shape = shape.starting(self.job.unit);
        let kind = shape.kind();
        let mut base = kind[..1].to_ascii_uppercase();
        base.push_str(&kind[1..]);
        self.add_made(&base, None, Some(shape))
    }

    /// Add a model the job makes, a box of `box_size` or `shape`, named from
    /// `base`, as [`Document::add_box`] says.
    fn add_made(&mut self, base: &str, box_size: Option<[f64; 3]>, shape: Option<Shape>) -> String {
        let name = free(base, self.job.models.iter().map(|m| m.name.as_str()));
        self.job.models.push(ModelDef {
            expressions: Default::default(),
            name: name.clone(),
            path: String::new(),
            box_size,
            shape,
            body: None,
            units: None,
            rotation: [0.0; 3],
            scale: 1.0,
            origin: None,
        });
        // A setup made to hold it is the one in hand, the model shown.
        if let Some(made) = self
            .take_in(std::slice::from_ref(&name))
            .and_then(|t| t.setup)
        {
            self.active = Some(made);
        }
        self.select(Selection::Model(name.clone()));
        name
    }

    /// Have setup `setup` machine `names` too, each made a part of the
    /// layout at its first place where no layout it holds has it, and show
    /// it: models added from its panel are added to it.
    pub fn include_models(&mut self, setup: &str, names: &[String]) {
        let held = self.setup_parts(setup);
        let layout = self.layout_of_setup(setup).map(str::to_string);
        if let Some(l) = layout.and_then(|l| self.job.layout_mut(&l)) {
            for n in names.iter().filter(|n| !held.contains(n)) {
                if !l.holds(n) {
                    l.parts.push(LayoutPart::of(n.clone()));
                }
            }
        }
        for n in names {
            self.set_machined(setup, n, true);
        }
        self.select(Selection::Setup(setup.to_string()));
    }

    /// What model `def` is to be loaded as now.
    pub fn model_key(&self, def: &ModelDef) -> ModelKey {
        self.key_in(&self.dir(), def)
    }

    /// [`Document::model_key`], the job's folder `dir` known.
    pub(super) fn key_in(&self, dir: &Path, def: &ModelDef) -> ModelKey {
        let key = ModelKey::of(dir, def, self.job.tolerance);
        ModelKey {
            again: self.chosen_again.get(&key.path).copied().unwrap_or(0),
            ..key
        }
    }

    /// Point model `name` at `file`, as when it has been found elsewhere, or
    /// put back where it was, or written anew: the file is read again, though
    /// it is the one the model has.
    pub fn locate_model(&mut self, name: &str, file: &Path) {
        let path = self.job_path_for(file);
        let read = camcraft_session::files::fs::named(file);
        *self.chosen_again.entry(read).or_default() += 1;
        if let Some(m) = self.job.models.iter_mut().find(|m| m.name == name) {
            m.path = path;
        }
    }

    /// Rename a model, and every reference to it: its parts, what setups
    /// machine, stocks' lists, fixtures and picks.
    pub fn rename_model(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = checked_name(to, "model", self.job.models.iter().map(|m| &*m.name), from)?;
        if to == from {
            return Ok(());
        }
        let Some(m) = self.job.models.iter_mut().find(|m| m.name == from) else {
            return Err(format!("there is no model '{from}'"));
        };
        m.name.clone_from(&to);
        self.job.rename_model_refs(from, &to);
        if let Some(slot) = self.models.remove(from) {
            self.models.insert(to.clone(), slot);
        }
        if let Some(key) = self.reading.remove(from) {
            self.reading.insert(to.clone(), key);
        }
        // A fixture that is it is renamed in its setup with it: said, as
        // removing it says which went with it.
        let fixtures: Vec<String> = self
            .job
            .model_users(&to)
            .into_iter()
            .filter(|u| u.starts_with("fixture "))
            .collect();
        if !fixtures.is_empty() {
            let mut said = format!("Renamed model '{from}' to '{to}'.");
            for f in &fixtures {
                said += &format!(" Its {f} is '{to}' now.");
            }
            self.note(Level::Info, said);
        }
        self.rename_shown(
            &super::Showing::Model(from.to_string()),
            super::Showing::Model(to.clone()),
        );
        self.selection = match &self.selection {
            Selection::Model(m) if m == from => Selection::Model(to),
            other => other.clone(),
        };
        Ok(())
    }

    /// Copy a model, as another of the same part: the same file, and, in each
    /// layout the original is a part of, a part of the copy turned and scaled
    /// the same, beside it along X by its width and a gap
    /// ([`starting::GAP`]), rounded up to a whole millimetre or a sixteenth
    /// of an inch ([`starting::rounded_up`]), so it is seen as another; or, on a sheet, laid by
    /// the same sheet, as many copies with the same turns. Every setup and
    /// stock that names it names the copy too, so it is machined with it. Its
    /// picks stay the original's. Loaded, the copy starts from the one loaded
    /// rather than reading the file again.
    pub fn duplicate_model(&mut self, name: &str) -> Option<String> {
        let unit = self.job.unit;
        let gap = starting::GAP.of(unit);
        let i = self.job.models.iter().position(|m| m.name == name)?;
        let mut copy = self.job.models.get(i)?.clone();
        copy.name = free(
            &format!("{name} copy"),
            self.job.models.iter().map(|m| m.name.as_str()),
        );
        let new = copy.name.clone();
        // How wide its first part in each layout is, as the layout places it.
        let widths: BTreeMap<String, f64> = self
            .job
            .layouts
            .iter()
            .filter_map(|l| {
                let (at, _) = l.parts_of(name).next()?;
                let model = self.part_model(&l.name, at)?;
                Some((l.name.clone(), model.bounds.extent().x))
            })
            .collect();
        let was = self.job.clone();
        self.job.models.insert(i + 1, copy);
        for l in &mut self.job.layouts {
            let Some(at) = l.parts.iter().position(|p| p.model == name) else {
                continue;
            };
            let Some(mut part) = l.parts.get(at).cloned() else {
                continue;
            };
            part.model.clone_from(&new);
            if part.sheet.is_none()
                && let Some(w) = widths.get(&l.name)
            {
                // In whole millimetres or sixteenths of an inch, so the
                // copy's position reads as typed.
                part.transform.position[0] += starting::rounded_up(w + gap, unit);
            }
            l.parts.insert(at + 1, part);
            for s in &mut l.stocks {
                s.spec.copy_model(name, &new);
            }
        }
        for s in &mut self.job.setups {
            if s.models.iter().any(|m| m == name) {
                s.models.push(new.clone());
            }
        }
        self.follow_parts(&was);
        // Its file is the original's: the copy is placed from it, not read.
        if let Some(slot @ ModelSlot::Ready(..)) = self.models.get(name).cloned() {
            self.models.insert(new.clone(), slot);
        }
        self.select(Selection::Model(new.clone()));
        Some(new)
    }

    /// Remove a model, taking it out of every layout, setup and stock that
    /// names it, and removing every fixture that is it
    /// ([`camcraft_job::Job::remove_model`]), in one edit that one undo
    /// puts back whole, and say so in the log.
    pub fn remove_model(&mut self, name: &str) {
        let was = self.job.clone();
        let Some(out) = self.job.remove_model(name) else {
            return;
        };
        self.models.remove(name);
        self.follow_parts(&was);
        self.select(Selection::Models);
        let from = [listed("layout", &out.layouts), listed("setup", &out.setups)];
        let mut said = removed("model", name, &from);
        for (setup, fixture) in &out.fixtures {
            said += &format!(" Fixture '{fixture}' of setup '{setup}' went with it.");
        }
        self.note(Level::Info, said);
    }

    // ---- setups ---------------------------------------------------------------

    /// Where setup `name` is in the job.
    pub fn setup_index(&self, name: &str) -> Option<usize> {
        self.job.setups.iter().position(|s| s.name == name)
    }

    /// Setup `name`.
    pub fn setup(&self, name: &str) -> Option<&Setup> {
        self.job.setups.iter().find(|s| s.name == name)
    }

    /// Setup `name`, to change.
    pub fn setup_mut(&mut self, name: &str) -> Option<&mut Setup> {
        self.job.setups.iter_mut().find(|s| s.name == name)
    }

    /// Operation `index` of setup `setup`.
    pub fn operation(&self, setup: &str, index: usize) -> Option<&Operation> {
        self.setup(setup)?.operations.get(index)
    }

    /// Operation `index` of setup `setup`, to change.
    pub fn operation_mut(&mut self, setup: &str, index: usize) -> Option<&mut Operation> {
        self.setup_mut(setup)?.operations.get_mut(index)
    }

    /// What setup `name` would be, new: its settings as [`Document::add_setup`]
    /// gives them, and the layouts it holds, the parts it machines and its
    /// operations its own, which are chosen, not set; each place the way its
    /// layout is drawn. What each of its settings shows as changed from, and
    /// goes back to. A new setup starts from fresh blocks, so a setup that
    /// starts from another shows that as changed, and goes back to fresh
    /// blocks.
    pub fn setup_defaults(&self, name: &str) -> Option<Setup> {
        let s = self.setup(name)?;
        Some(Setup {
            places: s
                .places
                .iter()
                .map(|p| LayoutPlace::of(p.layout.clone()))
                .collect(),
            models: s.models.clone(),
            operations: s.operations.clone(),
            ..fresh_setup(name)
        })
    }

    /// The setups setup `name` may start from, in the job's order: each the
    /// job takes as where it starts
    /// ([`Job::check_starts`](camcraft_job::Job::check_starts)), asked
    /// of the job with that one named, so no chain comes back round and every
    /// setup of it uses the same stocks.
    pub fn starts_offered(&self, name: &str) -> Vec<String> {
        let Some(index) = self.setup_index(name) else {
            return Vec::new();
        };
        let mut job = self.job.clone();
        let names: Vec<String> = job.setups.iter().map(|s| s.name.clone()).collect();
        names
            .into_iter()
            .filter(|from| {
                let Some(setup) = job.setups.get_mut(index) else {
                    return false;
                };
                setup.starts_from = Some(from.clone());
                job.check_starts(index).is_ok()
            })
            .collect()
    }

    /// Add a setup holding the layout in hand ([`Document::layout_in_hand`]:
    /// the one chosen, or whose stock or part is, else the first place's of
    /// the setup in hand, else the job's first) at one place, and machining
    /// every part of it.
    pub fn add_setup(&mut self) -> String {
        let name = free("Setup", self.job.setups.iter().map(|s| s.name.as_str()));
        let mut setup = fresh_setup(&name);
        if let Some(layout) = self.layout_in_hand() {
            setup.places = vec![LayoutPlace::of(layout)];
        }
        self.job.setups.push(setup);
        let job_name = self.job_name();
        write_new_setup(&mut self.job, job_name.as_deref(), &name);
        self.select(Selection::Setup(name.clone()));
        name
    }

    /// A copy of setup `name`, after it. It starts from the setup the
    /// original starts from where the job takes that
    /// ([`Job::check_starts`](camcraft_job::Job::check_starts)), and
    /// from fresh blocks otherwise.
    pub fn duplicate_setup(&mut self, name: &str) -> Option<String> {
        let i = self.setup_index(name)?;
        let mut copy = self.job.setups.get(i)?.clone();
        copy.name = free(
            &format!("{name} copy"),
            self.job.setups.iter().map(|s| s.name.as_str()),
        );
        let new = copy.name.clone();
        self.job.setups.insert(i + 1, copy);
        if self.job.check_starts(i + 1).is_err()
            && let Some(copy) = self.job.setups.get_mut(i + 1)
        {
            copy.starts_from = None;
        }
        // Written wherever the original is, as it is, its files named after it.
        let job_name = self.job_name();
        for k in 0..self.job.machines.len() {
            let Some(o) = self.job.machines.get(k) else {
                continue;
            };
            if let Some(entry) = o.program(name) {
                let file = super::programs::free_file(
                    &self.job,
                    job_name.as_deref(),
                    (&o.name, &new),
                    entry.folder.as_deref(),
                );
                let entry = Program {
                    setup: new.clone(),
                    file,
                    posted: None,
                    posted_operations: Vec::new(),
                    posted_files: None,
                    ..entry.clone()
                };
                if let Some(o) = self.job.machines.get_mut(k) {
                    o.programs.push(entry);
                }
            }
        }
        self.select(Selection::Setup(new.clone()));
        Some(new)
    }

    /// Rename a setup, carrying its state with it.
    pub fn rename_setup(&mut self, from: &str, to: &str) -> Result<(), String> {
        let to = checked_name(to, "setup", self.job.setups.iter().map(|s| &*s.name), from)?;
        if to == from {
            return Ok(());
        }
        let Some(s) = self.setup_mut(from) else {
            return Err(format!("there is no setup '{from}'"));
        };
        s.name.clone_from(&to);
        self.job.rename_setup_refs(from, &to);
        // Its files named for it in this job, as the app names them, still are.
        // One that says no name is named after the setup as it is.
        let job_name = self.job_name();
        let job_name = job_name.as_deref();
        super::programs::follow_names(
            &mut self.job,
            (job_name, Some(from)),
            (job_name, Some(&to)),
            |s| s.setup == to && s.file.is_some(),
        );
        self.setup_called(from, &to);
        if let Some(state) = self.setups.remove(from) {
            self.setups.insert(to.clone(), state);
        }
        if self.active.as_deref() == Some(from) {
            self.active = Some(to.clone());
        }
        self.rename_shown(
            &super::Showing::Setup(from.to_string()),
            super::Showing::Setup(to.clone()),
        );
        self.selection = match &self.selection {
            Selection::Setup(s) if s == from => Selection::Setup(to),
            Selection::Operation(s, i) if s == from => Selection::Operation(to, *i),
            Selection::Fixture(s, f) if s == from => Selection::Fixture(to, f.clone()),
            Selection::Program(o, s) if s == from => Selection::Program(o.clone(), to),
            other => other.clone(),
        };
        Ok(())
    }

    /// Remove a setup and what it ran, taking it out of everything that names
    /// it ([`camcraft_job::Job::remove_setup`]), in one edit that one
    /// undo puts back whole, and say in the log which setups started from it.
    pub fn remove_setup(&mut self, name: &str) {
        let Some(started) = self.job.remove_setup(name) else {
            return;
        };
        if let Some(those) = listed("setup", &started) {
            let starts = if started.len() == 1 {
                "starts"
            } else {
                "start"
            };
            self.note(
                Level::Info,
                format!(
                    "Deleted setup '{name}': {those} started from it, and {starts} from fresh \
                     blocks now."
                ),
            );
        }
        self.setups.remove(name);
        if self.active.as_deref() == Some(name) {
            self.active = self.job.setups.first().map(|s| s.name.clone());
        }
        self.select(Selection::Setups);
        self.tidy_shown();
    }

    /// Move a setup up (`-1`) or down (`1`).
    pub fn move_setup(&mut self, name: &str, by: isize) {
        if let Some(i) = self.setup_index(name) {
            shift(&mut self.job.setups, i, by);
        }
    }

    // ---- operations -----------------------------------------------------------

    /// Add an operation of `strategy` at the end of setup `setup`, with the tool
    /// its last operation used and the preset it takes in the setup's stock
    /// ([`presets::choose`]).
    pub fn add_operation(&mut self, setup: &str, strategy: StrategySpec) -> Option<usize> {
        let s = self.setup(setup)?;
        let base = match strategy {
            StrategySpec::Parallel { .. } => "finish",
            StrategySpec::PocketClearing { .. } => "rough",
            _ => strategy.name(),
        };
        let name = free(base, s.operations.iter().map(|o| o.name.as_str()));
        let last = s.operations.last();
        let tool = last.and_then(|o| o.tool.clone());
        let spec = last.and_then(|o| self.job.tool_for(o));
        let (material, machine) = self.made_in(setup);
        let took = spec.and_then(|t| presets::choose(t, material, machine));
        let preset = took.as_ref().map(|t| t.preset.as_ref());
        let made_for = self.made_for(setup);
        let op = Operation::fresh_for(name, strategy, (tool, spec, preset), made_for);
        let s = self.setup_mut(setup)?;
        s.operations.push(op);
        let i = s.operations.len() - 1;
        self.select(Selection::Operation(setup.to_string(), i));
        // Its settings worked out from its tool at once, not a frame later.
        self.work_out_expressions();
        Some(i)
    }

    /// Rename operation `index` of setup `setup`: no two of a setup's operations
    /// share a name.
    pub fn rename_operation(&mut self, setup: &str, index: usize, to: &str) -> Result<(), String> {
        let Some(s) = self.setup_mut(setup) else {
            return Err(format!("there is no setup '{setup}'"));
        };
        let Some(from) = s.operations.get(index).map(|o| o.name.as_str()) else {
            return Err(format!("setup '{setup}' has no operation {}", index + 1));
        };
        let to = checked_name(to, "operation", s.operations.iter().map(|o| &*o.name), from)?;
        let from = from.to_string();
        if let Some(op) = s.operations.get_mut(index) {
            op.name.clone_from(&to);
        }
        self.job.rename_operation_refs(setup, &from, &to);
        // Left out of the toolpaths as its run named it, and as the next will.
        if let Some(state) = self.setups.get_mut(setup)
            && state.view.hidden.contains(&from)
        {
            state.view.hidden.insert(to);
        }
        Ok(())
    }

    /// A copy of an operation, after it: of one that may have one
    /// ([`Document::operation_carry_refused`]).
    pub fn duplicate_operation(&mut self, setup: &str, index: usize) {
        let Some(s) = self.setup_mut(setup) else {
            return;
        };
        let Some(mut op) = s.operations.get(index).cloned() else {
            return;
        };
        op.name = free(
            &format!("{} copy", op.name),
            s.operations.iter().map(|o| o.name.as_str()),
        );
        s.operations.insert(index + 1, op);
        self.select(Selection::Operation(setup.to_string(), index + 1));
    }

    /// Delete an operation. The one boring a setup's pin holes takes the pins
    /// with it: the setup located on them is located by the edges (decision
    /// 0125), or the job would add the holes again.
    pub fn remove_operation(&mut self, setup: &str, index: usize) {
        if let Some(s) = self.setup_mut(setup)
            && index < s.operations.len()
        {
            let gone = s.operations.remove(index);
            let others_bore = s.operations.iter().any(|o| o.locates == gone.locates);
            self.job.remove_operation_refs(setup, &gone.name);
            if let Some(located) = gone.locates.as_deref()
                && !others_bore
                && let Some(l) = self.setup_mut(located)
            {
                l.locate = camcraft_job::Locate::Edges;
            }
        }
        self.select(Selection::Setup(setup.to_string()));
    }

    /// Move operation `from` of `setup` so it is at `to`, the others closing up
    /// behind it and making room; the selection stays on the operation it was on.
    pub fn reorder_operation(&mut self, setup: &str, from: usize, to: usize) {
        let Some(s) = self.setup_mut(setup) else {
            return;
        };
        let n = s.operations.len();
        if from >= n || to >= n || from == to {
            return;
        }
        let op = s.operations.remove(from);
        s.operations.insert(to, op);
        if let Selection::Operation(sel, k) = &mut self.selection
            && sel == setup
        {
            *k = moved_index(*k, from, to);
        }
        self.reorder_shown(setup, from, to);
    }

    /// Move operation `from` of setup `from_setup` to place `to` of setup
    /// `to_setup`: within one setup, as [`Document::reorder_operation`]; into
    /// another, under a name free there, and shown there. It keeps its tool, its
    /// heights and its picks, which find what they can among the new setup's
    /// models.
    pub fn move_operation_to(&mut self, from_setup: &str, from: usize, to_setup: &str, to: usize) {
        if from_setup == to_setup {
            let last = self
                .setup(from_setup)
                .map_or(0, |s| s.operations.len().saturating_sub(1));
            self.reorder_operation(from_setup, from, to.min(last));
            return;
        }
        let (Some(si), Some(ti)) = (self.setup_index(from_setup), self.setup_index(to_setup))
        else {
            return;
        };
        let Some(source) = self.job.setups.get_mut(si) else {
            return;
        };
        if from >= source.operations.len() {
            return;
        }
        let mut op = source.operations.remove(from);
        // No longer the setup's, it is no longer listed in what its NC
        // programs write of it.
        self.job.remove_operation_refs(from_setup, &op.name);
        let Some(target) = self.job.setups.get_mut(ti) else {
            return;
        };
        op.name = free(&op.name, target.operations.iter().map(|o| o.name.as_str()));
        let to = to.min(target.operations.len());
        target.operations.insert(to, op);
        self.select(Selection::Operation(to_setup.to_string(), to));
    }

    /// Move an operation up (`-1`) or down (`1`) within its setup.
    pub fn move_operation(&mut self, setup: &str, index: usize, by: isize) {
        if let Some(s) = self.setup_mut(setup)
            && let Some(to) = shift(&mut s.operations, index, by)
        {
            self.select(Selection::Operation(setup.to_string(), to));
        }
    }

    // ---- tools ----------------------------------------------------------------

    /// Use `spec`, from the library as `hint`, for an operation: the job's own copy
    /// of it, by its id, where it has one, or one identical to it; otherwise a
    /// new copy under a free name, which follows the library's tool from then
    /// on ([`Document::follow_libraries`]). Returns the name in the job.
    pub fn adopt_tool(&mut self, hint: &str, spec: &ToolSpec) -> String {
        adopt_tool(&mut self.job.tools, hint, spec)
    }

    /// What operation `index` of `setup` would be, new, with its tool and the
    /// preset it names: its strategy's own settings as a fresh one of it has
    /// them, fitted to the stock's metal where it is one
    /// ([`Operation::fit_metal`]), the preset's values, and what is fitted
    /// to the tool, as
    /// [`Document::add_operation`] and [`Document::use_tool`] give them. What
    /// each of its settings shows as changed from, and goes back to.
    pub fn operation_defaults(&self, setup: &str, index: usize) -> Option<Operation> {
        defaults_of(&self.job, setup, index)
    }

    /// What a new operation in `setup` is made for: the metal its stock is,
    /// where it is one, whether its machine roughs conventional, and the
    /// job's unit.
    pub fn made_for(&self, setup: &str) -> MadeFor {
        made_for(&self.job, setup)
    }

    /// The material a new operation in `setup` is cut in and the machine it
    /// is cut on, as the presets it takes are chosen and worked out for
    /// ([`presets::made_in`]).
    pub fn made_in(&self, setup: &str) -> (Option<Material>, ForMachine<'_>) {
        made_in(&self.job, setup)
    }

    /// What the tool library works a preset out for while this job is open:
    /// the stock and machine of its active setup, or of its first.
    pub fn work_for(&self) -> WorkFor {
        let setup = self
            .active
            .clone()
            .or_else(|| self.job.setups.first().map(|s| s.name.clone()));
        let Some(setup) = setup else {
            return WorkFor::default();
        };
        let (material, machine) = self.made_in(&setup);
        WorkFor {
            material,
            machine: machine.map(|(n, m)| (n.to_string(), m.clone())),
        }
    }

    /// Give operation `op` of `setup` the job's tool `tool`, and copy in the values
    /// of its preset `preset`, its own or the one worked out for the setup's
    /// metal. Without one, the operation keeps its own values and no longer
    /// names a preset.
    pub fn use_tool(&mut self, setup: &str, op: usize, tool: String, preset: Option<&str>) {
        let spec = self.job.tools.get(&tool).cloned();
        let (material, machine) = self.made_in(setup);
        let preset = preset.and_then(|p| {
            presets::named(spec.as_ref()?, p, material, machine).map(std::borrow::Cow::into_owned)
        });
        let Some(o) = self.operation_mut(setup, op) else {
            return;
        };
        let first = o.tool.is_none();
        o.tool = Some(tool);
        match &preset {
            Some(p) => o.apply_preset(p),
            None => o.preset = None,
        }
        // The channel is made once, for the first tool: an offset of zero after
        // that is one chosen, and a new tool keeps it.
        if first {
            o.fit_channel(spec.as_ref());
        }
        // What follows the tool follows it at once, not a frame later.
        self.work_out_expressions();
    }

    /// The number job tool `tool` has on the machine setup `setup` is shown
    /// for ([`Document::shown_machine`]), as its programs there write it:
    /// none where no machine is chosen, as a number is a machine's.
    pub fn tool_number(&self, setup: &str, tool: &str) -> Option<ToolNumber> {
        let machine = self.shown_machine_of(setup)?;
        self.job.tool_number_on(Some(&machine), tool)
    }

    /// Another cutter the programs on machine `machine` cut with under the
    /// same number as tool `tool`, where they write that too: the machine
    /// would load one and cut with the other's program, so the job is refused
    /// (its `DuplicateToolNumberOn`). Its name in the job, and the number.
    pub fn number_clash(&self, machine: &str, tool: &str) -> Option<(String, u32)> {
        number_clash_of(&self.job, machine, tool)
    }

    /// The names of the tools the job's operations use.
    pub fn used_tools(&self) -> Vec<String> {
        let mut used: Vec<String> = self
            .job
            .setups
            .iter()
            .flat_map(|s| &s.operations)
            .filter_map(|o| o.tool.clone())
            .collect();
        used.sort();
        used.dedup();
        used
    }
}

/// The material a new operation in setup `setup` of `job` is cut in and the
/// machine it is cut on ([`presets::made_in`]); neither where it has no such
/// setup.
pub fn made_in<'a>(job: &'a Job, setup: &str) -> (Option<Material>, ForMachine<'a>) {
    job.setups
        .iter()
        .position(|s| s.name == setup)
        .map_or((None, None), |i| presets::made_in(job, i))
}

/// Another cutter the programs of `job` on machine `machine` cut with under
/// the number of `tool`, and the number ([`Document::number_clash`]).
pub(super) fn number_clash_of(job: &Job, machine: &str, tool: &str) -> Option<(String, u32)> {
    let written: Vec<&str> = job
        .machines
        .iter()
        .filter(|o| o.name == machine)
        .flat_map(|o| job.tools_written_by(o))
        .collect();
    if !written.contains(&tool) {
        return None;
    }
    let numbers = job.tool_numbers_on(Some(machine));
    let number = numbers.get(tool)?.number;
    written
        .into_iter()
        .find(|other| {
            numbers.get(other).is_some_and(|n| n.number == number) && !job.one_cutter(tool, other)
        })
        .map(|other| (other.to_string(), number))
}

/// What a new operation in setup `setup` of `job` is made for
/// ([`Document::made_for`]).
fn made_for(job: &Job, setup: &str) -> MadeFor {
    job.setups
        .iter()
        .position(|s| s.name == setup)
        .map(|i| MadeFor::of(job, i))
        .unwrap_or(MadeFor {
            unit: job.unit,
            ..MadeFor::default()
        })
}

/// What operation `index` of setup `setup` of `job` would be, new
/// ([`Document::operation_defaults`]).
pub(super) fn defaults_of(job: &Job, setup: &str, index: usize) -> Option<Operation> {
    let op = job
        .setups
        .iter()
        .find(|s| s.name == setup)?
        .operations
        .get(index)?;
    let strategy = StrategySpec::named(op.strategy.name()).unwrap_or(op.strategy);
    let spec = job.tool_for(op);
    let (material, machine) = made_in(job, setup);
    let preset = spec.and_then(|t| {
        op.preset
            .as_deref()
            .and_then(|p| presets::named(t, p, material, machine))
    });
    let mut fresh = Operation::fresh_for(
        op.name.clone(),
        strategy,
        (op.tool.clone(), spec, preset.as_deref()),
        made_for(job, setup),
    );
    // As one of the job's: its variables, its unit, the tool it names.
    job.work_out_operation(&mut fresh);
    Some(fresh)
}

/// The name in `tools` of library tool `spec`, called `hint` there: of the
/// copy it has already, or of one added ([`Document::adopt_tool`]).
pub(super) fn adopt_tool(
    tools: &mut BTreeMap<String, ToolSpec>,
    hint: &str,
    spec: &ToolSpec,
) -> String {
    let name = adopt(tools, hint, spec, |t| match &spec.id {
        Some(id) => t.id.as_ref() == Some(id),
        None => t == spec,
    });
    // Called something else here than in the library: what a machine's tool
    // table finds it by.
    if name != hint
        && let Some(t) = tools.get_mut(&name)
        && t.id.is_some()
        && t.library_name.is_none()
    {
        t.library_name = Some(hint.to_string());
    }
    name
}

/// The name in `items` of the one `same` takes for `item`, or, where none
/// is, of `item` added under a name free there, from `hint`.
fn adopt<T: Clone>(
    items: &mut BTreeMap<String, T>,
    hint: &str,
    item: &T,
    same: impl Fn(&T) -> bool,
) -> String {
    if let Some((name, _)) = items.iter().find(|(_, t)| same(t)) {
        return name.clone();
    }
    let name = camcraft_session::library::free_name(hint, items);
    items.insert(name.clone(), item.clone());
    name
}

/// A new setup's settings, called `name`: measured from the stock's corner on
/// the bed ([`Origin::stock_corner`]).
pub(crate) fn fresh_setup(name: &str) -> Setup {
    let mut setup = Setup::new(name);
    setup.origin = Origin::stock_corner();
    setup
}

/// Setup `name`, new to `job`, saved as `job_name`, cut on every machine that cuts
/// every other setup of it, and on no other: one that cuts some of them was
/// chosen for those.
pub(super) fn write_new_setup(job: &mut Job, job_name: Option<&str>, name: &str) {
    let others: Vec<String> = job
        .setups
        .iter()
        .filter(|s| s.name != name)
        .map(|s| s.name.clone())
        .collect();
    let to: Vec<String> = job
        .machines
        .iter()
        .filter(|o| others.iter().all(|s| o.cuts(s)))
        .map(|o| o.name.clone())
        .collect();
    for machine in to {
        super::programs::cut_on(job, job_name, &machine, name);
    }
}

/// `names` of things of `kind`, as a sentence says them: `setup 'top'`, or
/// `setups 'top' and 'bottom'`; `None` for none.
pub(super) fn listed(kind: &str, names: &[String]) -> Option<String> {
    let quoted: Vec<String> = names.iter().map(|n| format!("'{n}'")).collect();
    match quoted.as_slice() {
        [] => None,
        [one] => Some(format!("{kind} {one}")),
        [rest @ .., last] => Some(format!("{kind}s {} and {last}", rest.join(", "))),
    }
}

/// What the log says of `kind` `name` removed, and what it was taken out of.
fn removed(kind: &str, name: &str, from: &[Option<String>]) -> String {
    let from: Vec<&str> = from.iter().flatten().map(String::as_str).collect();
    if from.is_empty() {
        format!("Deleted {kind} '{name}'.")
    } else {
        format!(
            "Deleted {kind} '{name}', taking it out of {}.",
            from.join(" and ")
        )
    }
}
