//! What a model or a part is drawn as while it is placed again.
//!
//! A model turned or scaled, or a part of a layout moved, turned or scaled,
//! is placed again off the window's thread from what was read of its file,
//! once editing settles. Until it is, the view does not wait: what is loaded
//! of it is drawn moved by the difference between where it was placed and
//! where the job places it now, in the same frame the number changes. The
//! exact one, when it arrives, is the same shape in the same place, and takes
//! the stand-in's place with nothing seen to change. Nothing is run from a
//! stand-in: a setup laid out from one is drawn, never handed to a run.

use std::sync::Arc;

use camcraft_core::job::{LayoutPart, Transform};
use camcraft_geom::mesh::Aabb;
use camcraft_geom::topology::Body;
use camcraft_session::Model;
use glam::DAffine3;

use super::{Document, ModelKey, ModelSlot, SlotOf};

/// A loaded model or part moved to where the job places it now.
#[derive(Debug)]
pub(super) struct StandIn {
    /// What it stands in for: the placing the job wants.
    key: ModelKey,
    /// The loaded body, moved there.
    body: Arc<Body>,
    /// Its bounds.
    bounds: Aabb,
}

impl Document {
    /// What `what` is to be placed as now: its key, and its part's
    /// transform. `None` for one the job does not have.
    fn wanted_key(&self, what: &SlotOf) -> Option<(ModelKey, Transform)> {
        let (name, transform) = match what {
            SlotOf::Model(name) => (name.as_str(), Transform::default()),
            SlotOf::Part(layout, index) => {
                let p = self.job.layout(layout)?.parts.get(*index)?;
                (p.model.as_str(), p.transform)
            }
        };
        let def = self.job.model(name)?;
        let key = ModelKey::of(&self.dir(), def, self.job.tolerance).placed(&transform);
        Some((key, transform))
    }

    /// The matrix from the file's coordinates of `model`, loaded, to where
    /// `what` goes now, placed by `transform`, as [`Model::placed`] and
    /// [`Model::read_again_as`] place it.
    fn wanted_matrix(
        &self,
        what: &SlotOf,
        model: &Model,
        transform: &Transform,
    ) -> Option<DAffine3> {
        let name = match what {
            SlotOf::Model(name) => name.as_str(),
            SlotOf::Part(layout, index) => &self.job.layout(layout)?.parts.get(*index)?.model,
        };
        let def = self.job.model(name)?;
        let own = def
            .own(model.file.mesh().vertices())
            .unwrap_or(DAffine3::IDENTITY);
        Some(transform.matrix() * own)
    }

    /// What `what` is drawn from, loaded, with what it was loaded as: a
    /// part's own where it has been placed, else, for a part placed
    /// elsewhere than its file puts it, its model as its file has it, which
    /// is drawn moved until the part is placed.
    fn drawn_from(&self, what: &SlotOf) -> Option<(&ModelKey, &Arc<Model>)> {
        fn ready(s: &ModelSlot) -> Option<(&ModelKey, &Arc<Model>)> {
            match s {
                ModelSlot::Ready(k, m, _) => Some((k, m)),
                _ => None,
            }
        }
        match what {
            SlotOf::Model(name) => ready(self.models.get(name)?),
            SlotOf::Part(layout, index) => {
                let p = self.job.layout(layout)?.parts.get(*index)?;
                self.part_slot(layout, *index, p)
                    .and_then(ready)
                    .or_else(|| ready(self.models.get(&p.model)?))
            }
        }
    }

    /// Keep what each model and part is drawn as: where what is loaded of it
    /// was read from its file alike but placed otherwise than the job places
    /// it now, it is drawn moved by the difference, made once for each
    /// placing wanted; else as it was loaded. Asked each frame before the
    /// view is laid out, and again after the panels, so a number changed
    /// shows in the frame it changed in.
    pub fn keep_stand_ins(&mut self) {
        let mut wanted: Vec<SlotOf> = self
            .job
            .models
            .iter()
            .map(|m| SlotOf::Model(m.name.clone()))
            .collect();
        for l in &self.job.layouts {
            for (i, p) in l.parts.iter().enumerate() {
                if p.transform != Transform::default() {
                    wanted.push(SlotOf::Part(l.name.clone(), i));
                }
            }
        }
        let mut kept = std::mem::take(&mut self.stand_ins);
        for what in wanted {
            let Some((key, transform)) = self.wanted_key(&what) else {
                continue;
            };
            let Some((loaded, model)) = self.drawn_from(&what) else {
                continue;
            };
            if *loaded == key || !loaded.same_read(&key) {
                continue;
            }
            let stand_in = match kept.remove(&what) {
                Some(s) if s.key == key => s,
                _ => {
                    let Some(matrix) = self.wanted_matrix(&what, model, &transform) else {
                        continue;
                    };
                    // The difference: from where it was placed to where it
                    // goes, as placing a body from its file is.
                    let Ok(body) = model.body.placed(matrix) else {
                        continue;
                    };
                    let Some(bounds) = body.mesh().bounds() else {
                        continue;
                    };
                    StandIn {
                        key,
                        body: Arc::new(body),
                        bounds,
                    }
                }
            };
            self.stand_ins.insert(what, stand_in);
        }
    }

    /// What part `p` of layout `layout`, at `index` in its list, is held as:
    /// its model's slot where it stands where its file puts it, else its own.
    pub(super) fn slot_of(layout: &str, index: usize, p: &LayoutPart) -> SlotOf {
        if p.transform == Transform::default() {
            SlotOf::Model(p.model.clone())
        } else {
            SlotOf::Part(layout.to_string(), index)
        }
    }

    /// Part `p` of layout `layout`, at `index` in its list, as it is drawn
    /// now: the model it is loaded as, the body drawn, and its bounds. Its
    /// stand-in's body while it has one for where the job places it now
    /// ([`Document::keep_stand_ins`]), else its own.
    pub fn drawn_part(
        &self,
        layout: &str,
        index: usize,
        p: &LayoutPart,
    ) -> Option<(&Arc<Model>, &Body, Aabb)> {
        let what = Self::slot_of(layout, index, p);
        if let Some(s) = self.stand_in(&what) {
            let (_, model) = self.drawn_from(&what)?;
            return Some((model, &s.body, s.bounds));
        }
        let model = self.part_slot(layout, index, p)?.model()?;
        Some((model, &model.body, model.bounds))
    }

    /// Model `name` as it is drawn alone: its stand-in's body while it has
    /// one, else as loaded.
    pub fn drawn_model(&self, name: &str) -> Option<(&Arc<Model>, &Body, Aabb)> {
        let what = SlotOf::Model(name.to_string());
        let model = self.models.get(name)?.model()?;
        Some(match self.stand_in(&what) {
            Some(s) => (model, &s.body, s.bounds),
            None => (model, &model.body, model.bounds),
        })
    }

    /// The stand-in drawn for `what`, where it has one for where the job
    /// places it now.
    fn stand_in(&self, what: &SlotOf) -> Option<&StandIn> {
        let s = self.stand_ins.get(what)?;
        let (key, _) = self.wanted_key(what)?;
        (s.key == key).then_some(s)
    }

    /// Whether anything is drawn from a stand-in: drawn moved, it stands
    /// where nothing could be picked of it yet, so picking waits.
    pub fn stand_in_drawn(&self) -> bool {
        self.stand_ins.keys().any(|w| self.stand_in(w).is_some())
    }

    /// Whether setup `index` is drawn from any stand-in: laid out so, it is
    /// drawn, and never run.
    pub(super) fn setup_stood_in(&self, index: usize) -> bool {
        let Some(setup) = self.job.setups.get(index) else {
            return false;
        };
        self.job.layouts_of(setup).iter().any(|l| {
            l.parts
                .iter()
                .enumerate()
                .any(|(i, p)| self.stand_in(&Self::slot_of(&l.name, i, p)).is_some())
        })
    }

    /// The stand-ins drawn, each with what it stands in for: a setup laid out
    /// from any is drawn, and never run ([`Document::refresh_ready`]).
    pub(super) fn stand_in_keys(&self) -> impl Iterator<Item = (SlotOf, &ModelKey)> {
        self.stand_ins.iter().map(|(w, s)| (w.clone(), &s.key))
    }
}
