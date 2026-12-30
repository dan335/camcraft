//! A job's layouts in the app ([decision 0091]): each part's model loaded and
//! placed where its layout puts it, the layout of the setup in hand, and the
//! editing of layouts, of their stocks and of what a setup machines of its
//! layout's parts.
//!
//! A model is loaded once, as its file has it ([`Document::models`]); a part
//! that stands elsewhere is that model placed again
//! ([`Document::parts`]), by layout and the part's place in its list, since
//! one model may stand otherwise at each part of it ([decision 0114]).
//!
//! [decision 0091]: ../../../../docs/decisions/0091-layouts.md
//! [decision 0114]: ../../../../docs/decisions/0114-a-model-in-a-layout-more-than-once.md

use std::collections::BTreeMap;
use std::sync::Arc;

use camcraft_engine::arrange::Arrangement;
use camcraft_engine::setup::prepare;
use camcraft_geom::bvh::MeshBvh;
use camcraft_geom::mesh::Aabb;
use camcraft_geom::topology::Body;
use camcraft_job::{
    Job, LayoutPart, LayoutPlace, LengthUnit, Origin, Setup, StockDef, StockSpec, Transform,
    starting,
};
use camcraft_session::{Model, Models};

use super::{
    Document, Level, ModelKey, ModelSlot, Selection, checked_name, edit, free, new_layout,
};

/// How far apart a place added stands its blocks from those beside it, in
/// millimetres, in a job in `unit`: room for a clamp or a saw cut between
/// them ([`starting::GAP`]), and moved by its place's position where more is
/// wanted.
pub fn place_gap(unit: LengthUnit) -> f64 {
    starting::GAP.of(unit)
}

/// Models and parts as a run or an arrangement is given them: each model as
/// its file has it, and each part of a layout placed where the layout puts
/// it. Cheap to copy: each is shared.
#[derive(Debug, Clone, Default)]
pub struct Given {
    /// Each model as its file has it, by name.
    pub files: BTreeMap<String, Arc<Model>>,
    /// Each part, by its layout and its place in the layout's list, placed
    /// where the layout puts it: its file's model where that is where the
    /// file puts it.
    pub parts: BTreeMap<(String, usize), Arc<Model>>,
}

impl Given {
    /// These as a run takes them, the job's sheets standing their parts
    /// where `arrangement` has them.
    pub fn models<'a>(&'a self, arrangement: &'a Arrangement) -> Models<'a> {
        Models::arranged(
            self.files.iter().map(|(n, m)| (n.as_str(), &**m)),
            arrangement,
        )
        .with_placed(
            self.parts
                .iter()
                .map(|((l, i), m)| ((l.as_str(), *i), &**m)),
        )
    }

    /// The bodies of the parts sheets arrange in `job`, by layout and model,
    /// as the job's sheets are arranged with them: a model a sheet arranges
    /// is a part of its layout once.
    pub fn bodies<'a>(&'a self, job: &'a Job) -> BTreeMap<(&'a str, &'a str), &'a Body> {
        self.parts
            .iter()
            .filter_map(|((l, i), m)| {
                let part = job.layout(l)?.parts.get(*i)?;
                part.sheet.as_ref()?;
                Some(((l.as_str(), part.model.as_str()), &m.body))
            })
            .collect()
    }
}

/// Where models just added went ([`Document::take_in`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakenIn {
    /// The layout they became parts of.
    pub layout: String,
    /// The setup made to hold it, where the job had no layout to put them in.
    pub setup: Option<String>,
}

impl Document {
    /// Part `part` of layout `layout`, at `index` in its list, as far as
    /// loading and placing it has got: its model's slot where it stands where
    /// its file puts it; else, once its model is loaded, its own, and its
    /// model's while it is not. A slot left at its place by a part of
    /// another model, as an undo leaves one, is not its: it is placed anew.
    /// One placed before its model was turned or scaled otherwise is still
    /// its, drawn moved to where it now goes until it is placed again
    /// ([`Document::keep_stand_ins`]).
    pub fn part_slot(&self, layout: &str, index: usize, part: &LayoutPart) -> Option<&ModelSlot> {
        let file = self.models.get(&part.model);
        if part.transform == Transform::default() {
            return file;
        }
        match file {
            Some(ModelSlot::Ready(key, ..)) => self
                .parts
                .get(&(layout.to_string(), index))
                .filter(|slot| slot.key().same_read(key)),
            other => other,
        }
    }

    /// What part `part` is to be placed as now: its model's file, found from
    /// the job's folder, placed by its transform. `None` for a model the job
    /// does not have.
    pub fn part_key(&self, part: &LayoutPart) -> Option<ModelKey> {
        let def = self.job.model(&part.model)?;
        Some(ModelKey::of(&self.dir(), def, self.job.tolerance).placed(&part.transform))
    }

    /// Layout `layout`'s part at `index` in its list, loaded and placed
    /// where the layout puts it, with the index picking casts rays against.
    pub fn part_loaded(&self, layout: &str, index: usize) -> Option<(&Arc<Model>, &Arc<MeshBvh>)> {
        let part = self.job.layout(layout)?.parts.get(index)?;
        self.part_slot(layout, index, part)?.loaded()
    }

    /// Layout `layout`'s part at `index` in its list, loaded and placed
    /// where the layout puts it.
    pub fn part_model(&self, layout: &str, index: usize) -> Option<&Arc<Model>> {
        self.part_loaded(layout, index).map(|(m, _)| m)
    }

    /// The name the tree gives layout `layout`'s part at `index`: its
    /// model's, and for each part of the model after its first, its number
    /// among them, as `bowl (2)`.
    pub fn part_name(&self, layout: &str, index: usize) -> Option<String> {
        let l = self.job.layout(layout)?;
        let part = l.parts.get(index)?;
        Some(part_name(l, index, &part.model))
    }

    /// The layout setup `setup` holds at its first place, by name, where the
    /// job has it: the one models added from its panel go into, as the one
    /// it is first drawn from.
    pub fn layout_of_setup(&self, setup: &str) -> Option<&str> {
        let layout = self.setup(setup)?.layout()?;
        self.job.layout(layout).map(|l| l.name.as_str())
    }

    /// The setup in hand: the one selected, or whose operation or fixture is, else the
    /// one the view shows, else the first.
    pub fn setup_in_hand(&self) -> Option<String> {
        let exists = |s: &String| self.setup(s).is_some();
        match &self.selection {
            Selection::Setup(s)
            | Selection::Operation(s, _)
            | Selection::Fixture(s, _)
            | Selection::Program(_, s) => Some(s.clone()),
            _ => None,
        }
        .filter(exists)
        .or_else(|| self.active.clone().filter(exists))
        .or_else(|| self.job.setups.first().map(|s| s.name.clone()))
    }

    /// The layout in hand: the one selected, or whose stock or part is, else
    /// the setup in hand's, else the job's first.
    pub fn layout_in_hand(&self) -> Option<String> {
        let selected = match &self.selection {
            Selection::Layout(l) | Selection::Stock(l, _) | Selection::Part(l, _) => {
                self.job.layout(l).map(|l| l.name.clone())
            }
            _ => None,
        };
        selected
            .or_else(|| {
                let s = self.setup_in_hand()?;
                self.layout_of_setup(&s).map(str::to_string)
            })
            .or_else(|| self.job.layouts.first().map(|l| l.name.clone()))
    }

    /// Take models `names`, just added to the job, into the layout in hand
    /// ([`Document::layout_in_hand`]: the one chosen, or whose stock or part
    /// is, else the setup in hand's first place's), each where its file puts
    /// it, and into what the setup in hand machines where it holds that
    /// layout and says which parts it machines; or, in a job that has no
    /// layout, into a new one with a block around them, held by the setup in
    /// hand where it holds none, else by a new setup. The layout taken in
    /// to, and the setup made to hold it, where one was.
    pub(super) fn take_in(&mut self, names: &[String]) -> Option<TakenIn> {
        let mut made = None;
        let in_hand = self.setup_in_hand();
        let (holder, layout) = match self.layout_in_hand() {
            Some(layout) => {
                let holder = in_hand.filter(|s| self.setup(s).is_some_and(|s| s.holds(&layout)));
                (holder, layout)
            }
            None => {
                let layout = free("Layout", self.job.layouts.iter().map(|l| l.name.as_str()));
                let unit = self.job.unit;
                self.job.layouts.push(new_layout(&layout, "Stock 1", unit));
                let place = vec![LayoutPlace::of(&layout)];
                let holder = match in_hand.and_then(|s| self.setup_mut(&s).map(|x| (s, x))) {
                    Some((name, s)) if s.places.is_empty() => {
                        s.places = place;
                        name
                    }
                    _ => {
                        let name = free("Setup", self.job.setups.iter().map(|s| s.name.as_str()));
                        let mut setup = edit::fresh_setup(&name);
                        setup.places = place;
                        self.job.setups.push(setup);
                        let job_name = self.job_name();
                        edit::write_new_setup(&mut self.job, job_name.as_deref(), &name);
                        made = Some(name.clone());
                        name
                    }
                };
                (Some(holder), layout)
            }
        };
        let l = self.job.layout_mut(&layout)?;
        for n in names {
            l.parts.push(LayoutPart::of(n.clone()));
        }
        if let Some(s) = holder.and_then(|h| self.setup_mut(&h))
            && !s.models.is_empty()
        {
            for n in names {
                if !s.models.contains(n) {
                    s.models.push(n.clone());
                }
            }
        }
        Some(TakenIn {
            layout,
            setup: made,
        })
    }

    /// The models of the parts of every layout setup `setup` holds, each
    /// once, in the order of its places and of each layout's parts.
    pub fn setup_parts(&self, setup: &str) -> Vec<String> {
        let Some(s) = self.setup(setup) else {
            return Vec::new();
        };
        let mut all: Vec<String> = Vec::new();
        for l in self.job.layouts_of(s) {
            for m in l.models() {
                if !all.iter().any(|a| a == m) {
                    all.push(m.to_string());
                }
            }
        }
        all
    }

    /// The models setup `setup` machines, at every place that holds a layout
    /// with a part of each: those it names that are parts of its layouts,
    /// or, naming none, every one of them.
    pub fn setup_machined(&self, setup: &str) -> Vec<String> {
        let all = self.setup_parts(setup);
        match self.setup(setup) {
            Some(s) if !s.models.is_empty() => s
                .models
                .iter()
                .filter(|m| all.contains(m))
                .cloned()
                .collect(),
            Some(_) => all,
            None => Vec::new(),
        }
    }

    /// Whether setup `setup` machines model `model`, a part of one of its
    /// layouts.
    pub fn machines(&self, setup: &str, model: &str) -> bool {
        self.setup_machined(setup).iter().any(|m| m == model)
    }

    /// Have setup `setup` machine part `model` of its layouts, or not, where
    /// `on` is false: said by the models it names, none meaning every part.
    /// The last part it machines it keeps, as naming none would machine them
    /// all. Whether it changed.
    pub fn set_machined(&mut self, setup: &str, model: &str, on: bool) -> bool {
        let all = self.setup_parts(setup);
        if !all.iter().any(|m| m == model) {
            return false;
        }
        let machined = self.setup_machined(setup);
        let Some(s) = self.setup_mut(setup) else {
            return false;
        };
        let has = machined.iter().any(|m| m == model);
        match (on, has) {
            (true, false) => {
                s.models.push(model.to_string());
                true
            }
            (false, true) if machined.len() > 1 => {
                if s.models.is_empty() {
                    s.models = all;
                }
                s.models.retain(|m| m != model);
                true
            }
            _ => false,
        }
    }

    // ---- places ---------------------------------------------------------------

    /// The box round the blocks at each of setup `index`'s places, on the
    /// bed, measured from the models' own zero: each place laid out alone,
    /// so that places whose blocks overlap are measured too. `None` for a
    /// place that cannot be laid out yet, as while its parts load.
    pub fn place_boxes(&self, index: usize) -> Vec<Option<Aabb>> {
        let Some(s) = self.job.setups.get(index) else {
            return Vec::new();
        };
        let bodies = self.bodies_of_setup(index);
        s.places
            .iter()
            .map(|place| {
                let layout = self.job.layout(&place.layout)?;
                let alone = Setup {
                    places: vec![place.clone()],
                    models: s
                        .models
                        .iter()
                        .filter(|m| layout.holds(m))
                        .cloned()
                        .collect(),
                    origin: Origin::ModelOrigin { offset: [0.0; 3] },
                    starts_from: None,
                    fixtures: Vec::new(),
                    operations: Vec::new(),
                    expressions: Default::default(),
                    ..s.clone()
                };
                let job = Job {
                    tolerance: self.job.tolerance,
                    unit: self.job.unit,
                    models: self.job.models.clone(),
                    layouts: vec![layout.clone()],
                    setups: vec![alone],
                    ..Job::default()
                };
                let laid = prepare(&job, 0, &bodies).ok()?;
                Aabb::union_all(&laid.stocks)
            })
            .collect()
    }

    /// Add a place to setup `setup`: a copy of its last place, the same
    /// layout the same way up, moved along X clear of every block the setup
    /// stands ([`Document::duplicate_place`]). Its index, or `None` where the
    /// blocks cannot be measured yet.
    pub fn add_place(&mut self, setup: &str) -> Option<usize> {
        let last = self.setup(setup)?.places.len().checked_sub(1)?;
        self.duplicate_place(setup, last)
    }

    /// Add a copy of place `k` of setup `setup` after its last: the same
    /// layout the same way up, moved along X by as much as puts its blocks
    /// [`place_gap`] to the right of every block the setup stands, rounded
    /// up to a whole millimetre or a sixteenth of an inch; the view fits the setup again. Its index, or
    /// `None` where there is no such place or the blocks cannot be measured
    /// yet.
    pub fn duplicate_place(&mut self, setup: &str, k: usize) -> Option<usize> {
        let index = self.setup_index(setup)?;
        let boxes = self.place_boxes(index);
        let own = (*boxes.get(k)?)?;
        let right = boxes
            .iter()
            .flatten()
            .map(|b| b.max.x)
            .fold(own.max.x, f64::max);
        let unit = self.job.unit;
        let s = self.job.setups.get_mut(index)?;
        let mut copy = s.places.get(k)?.clone();
        let x = copy.position[0] + (right - own.min.x) + place_gap(unit);
        copy.position[0] = starting::rounded_up(x, unit);
        s.places.push(copy);
        let added = s.places.len() - 1;
        // The app chose where it stands: the view fits the setup again, so
        // the new block is seen.
        self.state_mut(setup).view.framing = super::next_key();
        Some(added)
    }

    /// Remove place `k` of setup `setup`, never its last: what it machines
    /// stops naming a model no place left holds, and its picks on one go
    /// ([`Document::keep_to_places`]). Whether it was removed.
    pub fn remove_place(&mut self, setup: &str, k: usize) -> bool {
        let Some(s) = self.setup_mut(setup) else {
            return false;
        };
        if s.places.len() < 2 || k >= s.places.len() {
            return false;
        }
        s.places.remove(k);
        self.keep_to_places(setup);
        true
    }

    /// Take out of setup `setup` every model it names, as one it machines or
    /// one a pick is on, that none of its places holds a part of now: the
    /// setup could not read it, and would not run. Called when its places
    /// change, not before: a model a file names that no layout holds is said
    /// to be wrong, not mended.
    pub fn keep_to_places(&mut self, setup: &str) {
        let held = self.setup_parts(setup);
        let Some(s) = self.setup_mut(setup) else {
            return;
        };
        let mut named: Vec<String> = s.models.clone();
        if let Origin::Point { point, .. } = &s.origin {
            named.push(point.model.clone());
        }
        for op in &s.operations {
            let picks = op.selection.faces.iter().chain(&op.selection.edges);
            named.extend(picks.map(|r| r.model.clone()));
            for g in &op.surfaces.groups {
                named.extend(g.faces.iter().map(|r| r.model.clone()));
            }
        }
        for gone in named.iter().filter(|m| !held.contains(m)) {
            s.take_model_out(gone);
        }
    }

    // ---- layouts --------------------------------------------------------------

    /// Add a layout with one stock, "Layout n" with "Stock 1", and choose it.
    /// Its name.
    pub fn add_layout(&mut self) -> String {
        let name = free("Layout", self.job.layouts.iter().map(|l| l.name.as_str()));
        let unit = self.job.unit;
        self.job.layouts.push(new_layout(&name, "Stock 1", unit));
        self.select(Selection::Layout(name.clone()));
        name
    }

    /// A copy of layout `name`, after it, with its stocks and its parts each
    /// where it places them, under a name no layout has, and chosen. Its
    /// parts are placed as the original's are, so nothing is placed again.
    pub fn duplicate_layout(&mut self, name: &str) -> Option<String> {
        let i = self.job.layouts.iter().position(|l| l.name == name)?;
        let mut copy = self.job.layouts.get(i)?.clone();
        copy.name = free(
            &format!("{name} copy"),
            self.job.layouts.iter().map(|l| l.name.as_str()),
        );
        let new = copy.name.clone();
        self.job.layouts.insert(i + 1, copy);
        let placed: Vec<(usize, ModelSlot)> = self
            .parts
            .iter()
            .filter(|((l, _), _)| l == name)
            .map(|((_, i), slot)| (*i, slot.clone()))
            .collect();
        for (m, slot) in placed {
            self.parts.insert((new.clone(), m), slot);
        }
        self.select(Selection::Layout(new.clone()));
        Some(new)
    }

    /// Why layout `name` cannot be removed, if it cannot: a setup holds no
    /// other, and would be left holding nothing.
    pub fn layout_kept(&self, name: &str) -> Option<String> {
        let only: Vec<String> = self
            .job
            .setups
            .iter()
            .filter(|s| !s.places.is_empty() && s.places.iter().all(|p| p.layout == name))
            .map(|s| s.name.clone())
            .collect();
        let who = edit::listed("setup", &only)?;
        let verb = if only.len() == 1 { "holds" } else { "hold" };
        Some(format!(
            "{who} {verb} no other layout: give {} another layout first",
            if only.len() == 1 { "it" } else { "each" }
        ))
    }

    /// Remove layout `name`, with its stocks and parts: each setup that
    /// holds it at some of its places loses those places, and stops naming
    /// what no place left holds ([`Document::keep_to_places`]). Refused, and
    /// why, where a setup holds no other ([`Document::layout_kept`]). One
    /// edit, which one undo puts back whole, said in the log.
    pub fn remove_layout(&mut self, name: &str) -> Result<(), String> {
        if let Some(why) = self.layout_kept(name) {
            return Err(why);
        }
        let Some(i) = self.job.layouts.iter().position(|l| l.name == name) else {
            return Err(format!("there is no layout '{name}'"));
        };
        self.job.layouts.remove(i);
        let losing: Vec<String> = self
            .job
            .setups
            .iter()
            .filter(|s| s.holds(name))
            .map(|s| s.name.clone())
            .collect();
        for setup in &losing {
            if let Some(s) = self.setup_mut(setup) {
                s.places.retain(|p| p.layout != name);
            }
            self.keep_to_places(setup);
        }
        self.parts.retain(|(l, _), _| l != name);
        self.placing.retain(|(l, _), _| l != name);
        self.select(Selection::Layouts);
        let mut said = format!("Deleted layout '{name}'.");
        if let Some(who) = edit::listed("setup", &losing) {
            said += &format!(" Its places in {who} went with it.");
        }
        self.note(Level::Info, said);
        Ok(())
    }

    // ---- parts ----------------------------------------------------------------

    /// Add model `model`, already in the job, to layout `layout` as a part,
    /// and choose the part: where its file puts it, or, where the layout
    /// holds the model already, as its last part of it is, set clear of
    /// every part ([`Document::duplicate_part`]), or, where its models are
    /// still being placed, nothing, said in the log as Duplicate says it
    /// ([`not_duplicated`]). Whether it was added.
    pub fn add_part(&mut self, layout: &str, model: &str) -> bool {
        if self.job.model(model).is_none() {
            return false;
        }
        let Some(l) = self.job.layout(layout) else {
            return false;
        };
        if let Some((last, _)) = l.parts_of(model).last() {
            if self.duplicate_part(layout, last).is_some() {
                return true;
            }
            self.note(Level::Warn, not_duplicated(layout));
            return false;
        }
        let Some(l) = self.job.layout_mut(layout) else {
            return false;
        };
        l.parts.push(LayoutPart::of(model));
        let added = l.parts.len() - 1;
        self.select(Selection::Part(layout.to_string(), added));
        true
    }

    /// Add another part of the model of layout `layout`'s part at `index`,
    /// after the layout's last part: turned and scaled as that part is, with
    /// its formulas but those of its position, and moved along X by as much
    /// as sets it [`place_gap`] clear of every part
    /// ([`Document::clear_of_parts`]).
    /// A part a sheet arranges gives its sheet another copy to lay instead,
    /// a model a sheet arranges being a part of its layout once. The part
    /// added, chosen, or `None` where there is no such part, or where the
    /// parts are not yet loaded and cannot be measured.
    pub fn duplicate_part(&mut self, layout: &str, index: usize) -> Option<usize> {
        let l = self.job.layout(layout)?;
        let part = l.parts.get(index)?.clone();
        if part.sheet.is_some() {
            let p = self.job.layout_mut(layout)?.parts.get_mut(index)?;
            p.copies = (p.copies + 1).min(camcraft_job::MOST_COPIES);
            p.expressions.remove("copies");
            self.select(Selection::Part(layout.to_string(), index));
            return Some(index);
        }
        let own = self.part_model(layout, index)?.bounds;
        let mut copy = part;
        copy.transform.position[0] =
            self.clear_of_parts(layout, own, copy.transform.position[0])?;
        copy.expressions
            .retain(|k, _| !k.starts_with("transform.position."));
        let l = self.job.layout_mut(layout)?;
        l.parts.push(copy);
        let added = l.parts.len() - 1;
        self.select(Selection::Part(layout.to_string(), added));
        Some(added)
    }

    /// Where along X a part to be added to layout `layout`, standing at X
    /// `at` with its own box `own`, is to stand to be [`place_gap`] clear of
    /// every copy of every part off a sheet the layout lays, each repeated
    /// as far as it is: rounded up to a whole millimetre, or a sixteenth of
    /// an inch in a job in inches. `None` where one of them is not yet
    /// loaded, and so cannot be measured.
    pub(super) fn clear_of_parts(&self, layout: &str, own: Aabb, at: f64) -> Option<f64> {
        let l = self.job.layout(layout)?;
        let right = (l.parts.iter().enumerate())
            .filter(|(_, p)| p.sheet.is_none())
            .map(|(i, p)| Some(p.repeat.bounds(&self.part_model(layout, i)?.bounds).max.x))
            .collect::<Option<Vec<f64>>>()?
            .into_iter()
            .fold(own.max.x, f64::max);
        let unit = self.job.unit;
        Some(starting::rounded_up(
            at + (right - own.min.x) + place_gap(unit),
            unit,
        ))
    }

    /// Take layout `layout`'s part at `index` out of it, the model staying
    /// in the job: where it was the layout's last part of its model, the
    /// layout's stocks stop naming the model, and each setup that holds the
    /// layout stops naming it where none of its places holds it any more
    /// ([`Document::keep_to_places`]). One edit, said in the log. Whether
    /// there was such a part.
    pub fn remove_part(&mut self, layout: &str, index: usize) -> bool {
        let said = self.part_name(layout, index);
        let Some(l) = self.job.layout_mut(layout) else {
            return false;
        };
        let Some(gone) = l.remove_part(index) else {
            return false;
        };
        let model = gone.model;
        let holders: Vec<String> = self
            .job
            .setups
            .iter()
            .filter(|s| s.holds(layout))
            .map(|s| s.name.clone())
            .collect();
        for setup in &holders {
            self.keep_to_places(setup);
        }
        // The parts after it come one place nearer the front.
        let key = (layout.to_string(), index);
        self.parts.remove(&key);
        self.placing.remove(&key);
        let later =
            |(l, i): &(String, usize)| (l == layout && *i > index).then(|| (l.clone(), i - 1));
        rekey(&mut self.parts, later);
        rekey(&mut self.placing, later);
        self.select(Selection::Layout(layout.to_string()));
        let what = said.unwrap_or(model);
        let stays = if self.job.layout(layout).is_some_and(|l| l.holds(&what)) {
            "Its other parts and the model stay."
        } else {
            "The model stays in the job."
        };
        self.note(
            Level::Info,
            format!("Took model '{what}' out of layout '{layout}'. {stays}"),
        );
        true
    }

    /// The job's layouts' parts have just changed from `was`'s, by whole
    /// edits that add, take out or reorder parts, as an undo does: each
    /// part's slot follows it to its new place in its layout's list. It is
    /// found in `was`'s layout of the same name as a part of the same model
    /// not yet followed: first one at the same transform, then, for those
    /// left, any; at the same place before any other. A slot no part
    /// follows goes.
    pub(super) fn follow_parts(&mut self, was: &Job) {
        let mut parts = BTreeMap::new();
        let mut placing = BTreeMap::new();
        for l in &self.job.layouts {
            let before = was.layout(&l.name).map_or(&[][..], |b| &b.parts);
            // Each part of the layout before, and whether a part now follows
            // it already.
            let mut free: Vec<Option<&LayoutPart>> = before.iter().map(Some).collect();
            let mut from: Vec<Option<usize>> = vec![None; l.parts.len()];
            for exact in [true, false] {
                for ((j, p), came) in l.parts.iter().enumerate().zip(&mut from) {
                    if came.is_some() {
                        continue;
                    }
                    let fits = |i: &usize| {
                        free.get(*i).copied().flatten().is_some_and(|b| {
                            b.model == p.model && (!exact || b.transform == p.transform)
                        })
                    };
                    if let Some(i) = Some(j).filter(fits).or_else(|| (0..free.len()).find(fits)) {
                        if let Some(f) = free.get_mut(i) {
                            *f = None;
                        }
                        *came = Some(i);
                    }
                }
            }
            for (j, i) in from.into_iter().enumerate() {
                let Some(i) = i else { continue };
                let at = (l.name.clone(), i);
                if let Some(slot) = self.parts.get(&at) {
                    parts.insert((l.name.clone(), j), slot.clone());
                }
                if let Some(key) = self.placing.get(&at) {
                    placing.insert((l.name.clone(), j), key.clone());
                }
            }
        }
        self.parts = parts;
        self.placing = placing;
    }

    // ---- a layout's name ------------------------------------------------------

    /// Rename a layout, and every place that names it.
    pub fn rename_layout(&mut self, from: &str, to: &str) -> Result<(), String> {
        let names = self.job.layouts.iter().map(|l| l.name.as_str());
        let to = checked_name(to, "layout", names, from)?;
        if to == from {
            return Ok(());
        }
        let Some(l) = self.job.layout_mut(from) else {
            return Err(format!("there is no layout '{from}'"));
        };
        l.name.clone_from(&to);
        for p in self
            .job
            .setups
            .iter_mut()
            .flat_map(|s| &mut s.places)
            .filter(|p| p.layout == from)
        {
            p.layout.clone_from(&to);
        }
        // Its parts as placed are the same parts.
        rekey(&mut self.parts, |(l, i)| {
            (l == from).then(|| (to.clone(), *i))
        });
        rekey(&mut self.placing, |(l, i)| {
            (l == from).then(|| (to.clone(), *i))
        });
        self.rename_shown(
            &super::Showing::Layout(from.to_string()),
            super::Showing::Layout(to.clone()),
        );
        self.selection = match &self.selection {
            Selection::Layout(l) if l == from => Selection::Layout(to),
            Selection::Stock(l, s) if l == from => Selection::Stock(to, s.clone()),
            Selection::Part(l, i) if l == from => Selection::Part(to, *i),
            other => other.clone(),
        };
        Ok(())
    }

    // ---- stocks ---------------------------------------------------------------

    /// Add a stock to layout `layout`, around its parts, as a job in its
    /// unit starts one ([`StockSpec::starting`]). Its name.
    pub fn add_stock(&mut self, layout: &str) -> Option<String> {
        let unit = self.job.unit;
        let l = self.job.layout_mut(layout)?;
        let name = free("Stock", l.stocks.iter().map(|s| s.name.as_str()));
        l.stocks.push(StockDef {
            expressions: Default::default(),
            name: name.clone(),
            material: None,
            spec: StockSpec::starting(unit),
        });
        self.select(Selection::Stock(layout.to_string(), name.clone()));
        Some(name)
    }

    /// A copy of stock `name` of layout `layout`, after it, and shown. A
    /// sheet's copy lays none of the parts, each of which a sheet lays once.
    pub fn duplicate_stock(&mut self, layout: &str, name: &str) -> Option<String> {
        let l = self.job.layout_mut(layout)?;
        let i = l.stocks.iter().position(|s| s.name == name)?;
        let mut copy = l.stocks.get(i)?.clone();
        copy.name = free(
            &format!("{name} copy"),
            l.stocks.iter().map(|s| s.name.as_str()),
        );
        let new = copy.name.clone();
        l.stocks.insert(i + 1, copy);
        self.select(Selection::Stock(layout.to_string(), new.clone()));
        Some(new)
    }

    /// Rename stock `from` of layout `layout`, and the sheet its parts name,
    /// where it is one: no two stocks of a layout share a name.
    pub fn rename_stock(&mut self, layout: &str, from: &str, to: &str) -> Result<(), String> {
        let Some(l) = self.job.layout_mut(layout) else {
            return Err(format!("there is no layout '{layout}'"));
        };
        let to = checked_name(to, "stock", l.stocks.iter().map(|s| &*s.name), from)?;
        if to == from {
            return Ok(());
        }
        let Some(s) = l.stock_mut(from) else {
            return Err(format!("layout '{layout}' has no stock '{from}'"));
        };
        s.name.clone_from(&to);
        l.rename_sheet(from, &to);
        if self.selection == Selection::Stock(layout.to_string(), from.to_string()) {
            self.select(Selection::Stock(layout.to_string(), to));
        }
        Ok(())
    }

    /// Remove stock `name` of layout `layout`: the parts its sheet laid, if
    /// it is one, stand where their transforms put them
    /// ([`camcraft_job::Job::remove_stock`]). One edit, which one undo
    /// puts back whole, said in the log.
    pub fn remove_stock(&mut self, layout: &str, name: &str) {
        let Some(freed) = self.job.remove_stock(layout, name) else {
            return;
        };
        self.select(Selection::Layout(layout.to_string()));
        let mut said = format!("Deleted stock '{name}' of layout '{layout}'.");
        if let Some(models) = edit::listed("model", &freed) {
            said += &format!(" Its {models} stand where their transforms put them now.");
        }
        self.note(Level::Info, said);
    }
}

/// Part `p` put on sheet `sheet`, which places it: a position or a row of
/// copies would do nothing, and the job refuses either, so they and their
/// formulas go, with the same edit; the sheet lays its copies.
pub fn put_on_sheet(p: &mut LayoutPart, sheet: &str) {
    p.sheet = Some(sheet.to_string());
    p.transform.position = [0.0; 3];
    p.repeat = camcraft_job::Repeat::default();
    p.expressions
        .retain(|k, _| !k.starts_with("transform.position.") && !k.starts_with("repeat."));
}

/// The words for another part of a model that could not be laid in layout
/// `layout`, by Duplicate or by adding a model it lays already: its models
/// are still being placed, so there is nowhere known to put it clear of
/// them yet (decision 0114).
pub fn not_duplicated(layout: &str) -> String {
    format!(
        "The model was not duplicated in layout '{layout}': its models are still being placed, \
         so there is nowhere known to put it clear of them yet."
    )
}

/// The name the tree gives `layout`'s part at `index`, of model `model`:
/// the model's, and for each part of the model after its first, its number
/// among them, as `bowl (2)`.
pub fn part_name(layout: &camcraft_job::Layout, index: usize, model: &str) -> String {
    let k = layout
        .parts_of(model)
        .take_while(|(i, _)| *i < index)
        .count();
    if k == 0 {
        model.to_string()
    } else {
        format!("{model} ({})", k + 1)
    }
}

/// Each entry of `map` whose key `to` gives another key moved to it.
pub(super) fn rekey<K: Ord + Clone, V>(map: &mut BTreeMap<K, V>, to: impl Fn(&K) -> Option<K>) {
    let moved: Vec<(K, K)> = map
        .keys()
        .filter_map(|k| Some((k.clone(), to(k)?)))
        .collect();
    for (from, to) in moved {
        if let Some(v) = map.remove(&from) {
            map.insert(to, v);
        }
    }
}
