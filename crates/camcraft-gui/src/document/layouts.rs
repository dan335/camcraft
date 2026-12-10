//! A job's layouts in the app ([decision 0091]): each part's model loaded and
//! placed where its layout puts it, the layout of the setup in hand, and the
//! editing of layouts, of their stocks and of what a setup machines of its
//! layout's parts.
//!
//! A model is loaded once, as its file has it ([`Document::models`]); a part
//! that stands elsewhere is that model placed again
//! ([`Document::parts`]), by layout and model, since one model may stand
//! otherwise in each layout it is a part of.
//!
//! [decision 0091]: ../../../../docs/decisions/0091-layouts.md

use std::collections::BTreeMap;
use std::sync::Arc;

use camcraft_core::arrange::Arrangement;
use camcraft_core::job::{LayoutPart, LayoutPlace, StockDef, StockSpec, Transform};
use camcraft_geom::bvh::MeshBvh;
use camcraft_geom::topology::Body;
use camcraft_session::{Model, Models};

use super::{
    Document, Level, ModelKey, ModelSlot, Selection, checked_name, edit, free, new_layout,
};

/// Models and parts as a run or an arrangement is given them: each model as
/// its file has it, and each part of a layout placed where the layout puts
/// it. Cheap to copy: each is shared.
#[derive(Debug, Clone, Default)]
pub struct Given {
    /// Each model as its file has it, by name.
    pub files: BTreeMap<String, Arc<Model>>,
    /// Each part, by its layout and its model, placed where the layout puts
    /// it: its file's model where that is where the file puts it.
    pub parts: BTreeMap<(String, String), Arc<Model>>,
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
                .map(|((l, n), m)| ((l.as_str(), n.as_str()), &**m)),
        )
    }

    /// The parts' bodies, by layout and model, as the job's sheets are
    /// arranged with them.
    pub fn bodies(&self) -> BTreeMap<(&str, &str), &Body> {
        self.parts
            .iter()
            .map(|((l, n), m)| ((l.as_str(), n.as_str()), &m.body))
            .collect()
    }
}

impl Document {
    /// Part `part` of layout `layout` as far as loading and placing it has
    /// got: its model's slot where it stands where its file puts it; else,
    /// once its model is loaded, its own, and its model's while it is not.
    pub fn part_slot(&self, layout: &str, part: &LayoutPart) -> Option<&ModelSlot> {
        let file = self.models.get(&part.model);
        if part.transform == Transform::default() {
            return file;
        }
        match file {
            Some(ModelSlot::Ready(..)) => self.parts.get(&(layout.to_string(), part.model.clone())),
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

    /// Model `model` as a part of layout `layout`, loaded and placed where
    /// the layout puts it, with the index picking casts rays against.
    pub fn part_loaded(&self, layout: &str, model: &str) -> Option<(&Arc<Model>, &Arc<MeshBvh>)> {
        let part = self.job.layout(layout)?.part(model)?;
        self.part_slot(layout, part)?.loaded()
    }

    /// Model `model` as a part of layout `layout`, loaded and placed where
    /// the layout puts it.
    pub fn part_model(&self, layout: &str, model: &str) -> Option<&Arc<Model>> {
        self.part_loaded(layout, model).map(|(m, _)| m)
    }

    /// The layout setup `setup` holds, by name, where the job has it.
    pub fn layout_of_setup(&self, setup: &str) -> Option<&str> {
        let layout = self.setup(setup)?.layout()?;
        self.job.layout(layout).map(|l| l.name.as_str())
    }

    /// The setup in hand: the one selected, or whose operation is, else the
    /// one the view shows, else the first.
    pub fn setup_in_hand(&self) -> Option<String> {
        let exists = |s: &String| self.setup(s).is_some();
        match &self.selection {
            Selection::Setup(s) | Selection::Operation(s, _) => Some(s.clone()),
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

    /// Show a setup that holds layout `layout`, where the one shown does not:
    /// a layout's stock or part chosen is seen where a setup has it.
    pub fn show_layout(&mut self, layout: &str) {
        let shown = self
            .active
            .as_deref()
            .and_then(|s| self.setup(s))
            .is_some_and(|s| s.holds(layout));
        if !shown && let Some(s) = self.job.setups.iter().find(|s| s.holds(layout)) {
            self.active = Some(s.name.clone());
        }
    }

    /// Take models `names`, just added to the job, into the layout of the
    /// setup in hand, each where its file puts it, and into what that setup
    /// machines where it says which parts it does; or, in a job that has no
    /// layout, into a new one with a block around them, held by the setup in
    /// hand where it holds none, else by a new setup. The layout taken in to.
    pub(super) fn take_in(&mut self, names: &[String]) -> Option<String> {
        let in_hand = self.setup_in_hand();
        // The setup whose layout takes them, and that layout.
        let held = in_hand
            .as_deref()
            .and_then(|s| Some((s.to_string(), self.layout_of_setup(s)?.to_string())))
            .or_else(|| {
                self.job.setups.iter().find_map(|s| {
                    let l = self.job.layout_of(s)?;
                    Some((s.name.clone(), l.name.clone()))
                })
            });
        let (holder, layout) = match held {
            Some((holder, layout)) => (Some(holder), layout),
            None if !self.job.layouts.is_empty() => (None, self.job.layouts.first()?.name.clone()),
            None => {
                let layout = free("Layout", self.job.layouts.iter().map(|l| l.name.as_str()));
                self.job.layouts.push(new_layout(&layout, "Stock 1"));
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
                        edit::write_new_setup(&mut self.job, &name);
                        self.active = Some(name.clone());
                        name
                    }
                };
                (Some(holder), layout)
            }
        };
        let l = self.job.layout_mut(&layout)?;
        for n in names {
            if !l.holds(n) {
                l.parts.push(LayoutPart::of(n.clone()));
            }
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
        Some(layout)
    }

    /// Whether setup `setup` machines model `model` of its layout's parts.
    pub fn machines(&self, setup: &str, model: &str) -> bool {
        let Some(s) = self.setup(setup) else {
            return false;
        };
        self.job
            .layout_of(s)
            .is_some_and(|l| s.machined(l).contains(&model))
    }

    /// Have setup `setup` machine part `model` of its layout, or not, where
    /// `on` is false: said by the models it names, none meaning every part.
    /// The last part it machines it keeps, as naming none would machine them
    /// all. Whether it changed.
    pub fn set_machined(&mut self, setup: &str, model: &str, on: bool) -> bool {
        let Some(s) = self.setup(setup) else {
            return false;
        };
        let Some(layout) = self.job.layout_of(s) else {
            return false;
        };
        if !layout.holds(model) {
            return false;
        }
        let all: Vec<String> = layout.models().map(str::to_string).collect();
        let machined: Vec<String> = s.machined(layout).into_iter().map(str::to_string).collect();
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

    // ---- layouts --------------------------------------------------------------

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
        rekey(&mut self.parts, |(l, m)| {
            (l == from).then(|| (to.clone(), m.clone()))
        });
        rekey(&mut self.placing, |(l, m)| {
            (l == from).then(|| (to.clone(), m.clone()))
        });
        self.selection = match &self.selection {
            Selection::Layout(l) if l == from => Selection::Layout(to),
            Selection::Stock(l, s) if l == from => Selection::Stock(to, s.clone()),
            Selection::Part(l, m) if l == from => Selection::Part(to, m.clone()),
            other => other.clone(),
        };
        Ok(())
    }

    // ---- stocks ---------------------------------------------------------------

    /// Add a stock to layout `layout`, around its parts. Its name.
    pub fn add_stock(&mut self, layout: &str) -> Option<String> {
        let l = self.job.layout_mut(layout)?;
        let name = free("Stock", l.stocks.iter().map(|s| s.name.as_str()));
        l.stocks.push(StockDef {
            expressions: Default::default(),
            name: name.clone(),
            material: None,
            spec: StockSpec::default(),
        });
        self.selection = Selection::Stock(layout.to_string(), name.clone());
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
        self.selection = Selection::Stock(layout.to_string(), new.clone());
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
            self.selection = Selection::Stock(layout.to_string(), to);
        }
        Ok(())
    }

    /// Remove stock `name` of layout `layout`: the parts its sheet laid, if
    /// it is one, stand where their transforms put them
    /// ([`camcraft_core::job::Job::remove_stock`]). One edit, which one undo
    /// puts back whole, said in the log.
    pub fn remove_stock(&mut self, layout: &str, name: &str) {
        let Some(freed) = self.job.remove_stock(layout, name) else {
            return;
        };
        self.selection = Selection::Layout(layout.to_string());
        let mut said = format!("Removed stock '{name}' of layout '{layout}'.");
        if let Some(parts) = edit::listed("part", &freed) {
            said += &format!(" Its {parts} stand where their transforms put them now.");
        }
        self.note(Level::Info, said);
    }
}

/// Part `p` put on sheet `sheet`, which places it: a position would do
/// nothing, and the job refuses one, so its position and its formulas go,
/// with the same edit.
pub fn put_on_sheet(p: &mut LayoutPart, sheet: &str) {
    p.sheet = Some(sheet.to_string());
    p.transform.position = [0.0; 3];
    p.expressions
        .retain(|k, _| !k.starts_with("transform.position."));
}

/// Each entry of `map` whose key `to` gives another key moved to it.
pub(super) fn rekey<V>(
    map: &mut BTreeMap<(String, String), V>,
    to: impl Fn(&(String, String)) -> Option<(String, String)>,
) {
    let moved: Vec<((String, String), (String, String))> = map
        .keys()
        .filter_map(|k| Some((k.clone(), to(k)?)))
        .collect();
    for (from, to) in moved {
        if let Some(v) = map.remove(&from) {
            map.insert(to, v);
        }
    }
}
