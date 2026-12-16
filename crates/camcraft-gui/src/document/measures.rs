//! A model's measures for its panel ([decision 0100]): its tightest corners,
//! its smallest hole, its deepest pocket. Measuring a model can take half a
//! second, so the window never does it: the model selected is measured on
//! the worker's thread, into the model itself ([`Model::measures`]), and its
//! panel says so until it is. They are kept with the model as loaded, so
//! they last until the model, its rotation or its scale changes, which loads
//! it again; turned or scaled again, its panel shows what was measured of it
//! before until it is measured as it now stands, so its rows stay.
//!
//! [decision 0100]: ../../../../docs/decisions/0100-a-models-measures.md

use std::sync::Arc;

use camcraft_session::{MeasureRow, Model};

use super::{Document, ModelKey, ModelSlot, Selection};

/// How far measuring a model has got, where it was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Measuring {
    /// On the worker's thread.
    UnderWay,
    /// The worker stopped without an answer: not asked for again until the
    /// model is loaded again.
    Lost,
}

/// What a model's panel shows of its measures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelMeasures {
    /// Worked out: a row for each thing, in the job's unit.
    Rows(Vec<MeasureRow>),
    /// Being worked out, or about to be.
    Measuring,
    /// The worker stopped while working them out.
    Lost,
}

impl Document {
    /// The model whose panel shows, where its measures are wanted and are
    /// neither worked out nor being worked out: its name, what it was loaded
    /// as, and the model, to measure on another thread.
    pub fn measures_wanted(&self) -> Option<(String, ModelKey, Arc<Model>)> {
        let Selection::Model(name) = &self.selection else {
            return None;
        };
        let ModelSlot::Ready(key, model, _) = self.models.get(name)? else {
            return None;
        };
        // Not one still shown as it was while it is turned again.
        let def = self.job.model(name)?;
        if *key != ModelKey::of(&self.dir(), def, self.job.tolerance) {
            return None;
        }
        let asked = self.measuring.get(name).is_some_and(|(k, _)| k == key);
        (!asked && !model.is_measured()).then(|| (name.clone(), key.clone(), Arc::clone(model)))
    }

    /// Model `name`, loaded as `key`, is being measured.
    pub fn measuring(&mut self, name: &str, key: ModelKey) {
        self.measuring
            .insert(name.to_string(), (key, Measuring::UnderWay));
    }

    /// Measuring model `name`, loaded as `key`, has ended: its measures are
    /// in the model, or, `lost`, the worker stopped without them.
    pub fn measured(&mut self, name: &str, key: &ModelKey, lost: bool) {
        if self.measuring.get(name).is_some_and(|(k, _)| k == key) {
            if lost {
                self.measuring
                    .insert(name.to_string(), (key.clone(), Measuring::Lost));
            } else {
                self.measuring.remove(name);
                // Measured as it stands: what was measured before is let go.
                self.measured_before.remove(name);
            }
        }
    }

    /// What model `name`'s panel shows of its measures, lengths in the
    /// job's unit: `None` where it is not loaded. Never measures it.
    pub fn measures_of(&self, name: &str) -> Option<ModelMeasures> {
        let ModelSlot::Ready(key, model, _) = self.models.get(name)? else {
            return None;
        };
        if let Some(rows) = model.measured_rows(self.job.unit) {
            return Some(ModelMeasures::Rows(rows));
        }
        let lost = self
            .measuring
            .get(name)
            .is_some_and(|(k, m)| k == key && *m == Measuring::Lost);
        if lost {
            return Some(ModelMeasures::Lost);
        }
        // Turned again and not yet measured as it is: what was measured of
        // it before, so the panel keeps its rows while it is measured.
        let before = self.measured_before.get(name);
        Some(match before.and_then(|m| m.measured_rows(self.job.unit)) {
            Some(rows) => ModelMeasures::Rows(rows),
            None => ModelMeasures::Measuring,
        })
    }
}
