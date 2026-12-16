//! A model that is a whole file of several bodies, split into a model for each.
//!
//! Each part is a model of the same file naming its body
//! ([`ModelDef::body`]); in each layout the whole was a part of, each is a
//! part placed as the whole was, so it stays where it was; and wherever the
//! job named the whole, it names the parts. A face picked on
//! the whole is carried to the part that holds it: the whole file's faces are
//! its bodies' in turn, each body's numbered from nought in the same order, so
//! face `n` of the whole is face `n - first` of the body whose faces start at
//! `first`, at the same point, since a part's points are the file's. An edge
//! or a point picked on it has a number its part's own edges and corners give
//! it only once the part is read, so the split is refused while one is, as it
//! is while the whole is a fixture or a setup's work zero, which name one
//! model.

use std::ops::Range;

use super::{FeatureRef, Job, Layout, ModelDef, Origin, StockSpec};

/// One body a model is split into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The model it becomes, by name.
    pub name: String,
    /// Which body of the file, counted from one.
    pub body: u32,
    /// Its faces, by their numbers in the whole file.
    pub faces: Range<u32>,
}

impl Job {
    /// Split model `name`, a whole file, into `parts`, one model for each of
    /// its bodies: see the module. Why not, where it cannot be, and nothing
    /// changed.
    pub fn split_model(&mut self, name: &str, parts: &[Part]) -> Result<(), String> {
        let i = self
            .models
            .iter()
            .position(|m| m.name == name)
            .ok_or_else(|| format!("there is no model '{name}'"))?;
        let whole = self.models.get(i).cloned().ok_or("no such model")?;
        if whole.is_made() {
            let kind = whole.shape.map_or("box", |s| s.kind());
            return Err(format!("it is a {kind}, which has no parts"));
        }
        if whole.body.is_some() {
            return Err("it is one part of its file already".into());
        }
        if parts.len() < 2 {
            return Err("its file holds one body".into());
        }
        // Each part would find the point on a box of its own, and the parts
        // would no longer sit together. A point picked on it is the same
        // point for each part (decision 0117).
        if matches!(whole.origin, Some(super::OwnOrigin::BoxPoint { .. })) {
            return Err(
                "its origin is set on its box, and each part has a box of its own: \
                 set its origin back to its file's first"
                    .into(),
            );
        }
        for (k, p) in parts.iter().enumerate() {
            let taken = self
                .models
                .iter()
                .any(|m| m.name == p.name && m.name != name)
                || parts.iter().take(k).any(|q| q.name == p.name);
            if taken {
                return Err(format!("the name '{}' is taken", p.name));
            }
        }
        self.refusals(name, parts)?;

        let names: Vec<String> = parts.iter().map(|p| p.name.clone()).collect();
        let defs = parts.iter().map(|p| ModelDef {
            name: p.name.clone(),
            body: Some(p.body),
            ..whole.clone()
        });
        self.models.splice(i..=i, defs);
        for layout in &mut self.layouts {
            layout.split_model(name, &names);
        }
        for setup in &mut self.setups {
            if let Some(at) = setup.models.iter().position(|m| m == name) {
                setup.models.remove(at);
                let new: Vec<String> = names
                    .iter()
                    .filter(|n| !setup.models.contains(n))
                    .cloned()
                    .collect();
                setup.models.splice(at..at, new);
            }
            for op in &mut setup.operations {
                let groups = op.surfaces.groups.iter_mut().flat_map(|g| &mut g.faces);
                for r in op.selection.faces.iter_mut().chain(groups) {
                    if r.model == name
                        && let Some((part, index)) = carried(r, parts)
                    {
                        r.model.clone_from(&part.name);
                        r.index = index;
                    }
                }
            }
        }
        Ok(())
    }

    /// Why model `name` cannot be split into `parts`, if it cannot.
    fn refusals(&self, name: &str, parts: &[Part]) -> Result<(), String> {
        for s in &self.setups {
            if let Some(f) = s.fixtures.iter().find(|f| f.model() == Some(name)) {
                return Err(format!(
                    "it is fixture '{}' of setup '{}', which is one model",
                    f.name, s.name
                ));
            }
            if matches!(&s.origin, Origin::Point { point, .. } if point.model == name) {
                return Err(format!(
                    "setup '{}' has its work zero at a point picked on it, whose number in \
                     its part is not known until the part is read: give the setup another \
                     work zero, split it, and pick the point again",
                    s.name
                ));
            }
            for op in &s.operations {
                if op.selection.edges.iter().any(|r| r.model == name) {
                    return Err(format!(
                        "operation '{}' of setup '{}' is kept to edges picked on it, whose \
                         numbers in their parts are not known until the parts are read: take \
                         those edges out, split it, and pick them again",
                        op.name, s.name
                    ));
                }
                let groups = op.surfaces.groups.iter().flat_map(|g| &g.faces);
                for r in op.selection.faces.iter().chain(groups) {
                    if r.model == name && carried(r, parts).is_none() {
                        return Err(format!(
                            "operation '{}' of setup '{}' picks face {} of it, which none of \
                             its parts holds",
                            op.name, s.name, r.index
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

/// The part that holds the face `r` picks, and the face's number in it.
fn carried<'a>(r: &FeatureRef, parts: &'a [Part]) -> Option<(&'a Part, u32)> {
    let part = parts.iter().find(|p| p.faces.contains(&r.index))?;
    Some((part, r.index - part.faces.start))
}

impl Layout {
    /// Hold models `parts` wherever it holds model `whole`, in its place,
    /// at each part of it: for a model split into its parts. Each part is
    /// placed as the whole was, with its formulas, and on a sheet laid as the whole was, as many
    /// copies with the same grain; each stock names the parts where it named
    /// the whole.
    pub fn split_model(&mut self, whole: &str, parts: &[String]) {
        let was = std::mem::take(&mut self.parts);
        for p in was {
            if p.model == whole {
                self.parts
                    .extend(parts.iter().map(|name| super::LayoutPart {
                        model: name.clone(),
                        ..p.clone()
                    }));
            } else {
                self.parts.push(p);
            }
        }
        for s in &mut self.stocks {
            s.spec.split_model(whole, parts);
        }
    }
}

impl StockSpec {
    /// Name models `parts` wherever it names model `whole`, in its place:
    /// for a model split into its parts.
    pub fn split_model(&mut self, whole: &str, parts: &[String]) {
        if let Some(models) = self.models_mut()
            && let Some(at) = models.iter().position(|m| m == whole)
        {
            models.splice(at..=at, parts.iter().cloned());
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]
mod tests;
