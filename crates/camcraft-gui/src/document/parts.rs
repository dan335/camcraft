//! A file of several parts: a model added for each of its bodies, a model
//! that is the whole file split into its parts, and a part of a layout turned
//! so that a face of it is up.

use std::borrow::Cow;
use std::path::Path;

use camcraft_core::job::face_up::{rotation_up, turned_up};
use camcraft_core::job::{ModelDef, OwnOrigin, Part, PointRef};
use camcraft_geom::topology::{FaceKind, FaceSurface};
use camcraft_session::StepBody;
use glam::DVec3;

use super::{Document, Level, ModelSlot, ModelsFor, Selection, free};
use crate::ui::form::take_kept;
use crate::ui::typed::ExpressionEdit;

impl Document {
    /// A name for each of `bodies`, the bodies of `file`, none taken by
    /// another model nor by another of them: a body's own name in its file
    /// where it has one and that is free, or else the file's name and the
    /// body's number, `house 3`.
    pub fn part_names(&self, file: &Path, bodies: &[StepBody]) -> Vec<String> {
        let stem = file
            .file_stem()
            .map_or_else(|| "model".into(), |s| s.to_string_lossy().into_owned());
        self.part_names_but(&stem, bodies, None)
    }

    /// [`part_names`](Self::part_names), from `stem`, as though model
    /// `freed` had no name: it is the model they replace.
    fn part_names_but(&self, stem: &str, bodies: &[StepBody], freed: Option<&str>) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for (k, b) in bodies.iter().enumerate() {
            let taken = |n: &str| {
                self.job
                    .models
                    .iter()
                    .any(|m| m.name == n && Some(n) != freed)
                    || names.iter().any(|x| x == n)
            };
            let own = b
                .name
                .as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty() && !taken(n));
            let name = match own {
                Some(n) => n.to_string(),
                None => {
                    let all: Vec<&str> = self
                        .job
                        .models
                        .iter()
                        .map(|m| m.name.as_str())
                        .filter(|n| Some(*n) != freed)
                        .chain(names.iter().map(String::as_str))
                        .collect();
                    free(&format!("{stem} {}", k + 1), all.into_iter())
                }
            };
            names.push(name);
        }
        names
    }

    /// Add a model for each of `bodies`, the bodies of STEP file `file`, for
    /// `into`, as [`add_models_for`] adds whole files. The names given.
    ///
    /// [`add_models_for`]: Document::add_models_for
    pub fn add_parts_for(
        &mut self,
        file: &Path,
        bodies: &[StepBody],
        into: &ModelsFor,
    ) -> Vec<String> {
        match into {
            ModelsFor::Fixtures(setup) => {
                let names = self.push_parts(file, bodies);
                self.make_fixtures(setup, &names);
                names
            }
            ModelsFor::Job => self.add_parts(file, bodies),
            ModelsFor::Setup(setup) => {
                let names = self.add_parts(file, bodies);
                self.include_models(setup, &names);
                names
            }
        }
    }

    /// Add a model for each of `bodies`, the bodies of STEP file `file`, in
    /// order, each named as [`part_names`](Self::part_names) names it, each a
    /// part of the layout of the setup in hand, as [`add_models`] adds. The
    /// names given.
    ///
    /// [`add_models`]: Document::add_models
    pub fn add_parts(&mut self, file: &Path, bodies: &[StepBody]) -> Vec<String> {
        let names = self.push_parts(file, bodies);
        let taken = self.take_in(&names);
        if let Some(first) = names.first() {
            self.select_taken_in(taken, first);
        }
        names
    }

    /// A model for each of `bodies` of STEP file `file`, added to the job's
    /// models alone, laid in no layout. The names given.
    fn push_parts(&mut self, file: &Path, bodies: &[StepBody]) -> Vec<String> {
        let names = self.part_names(file, bodies);
        let path = self.job_path_for(file);
        for (name, body) in names.iter().zip(1..) {
            self.job.models.push(ModelDef {
                expressions: Default::default(),
                box_size: None,
                shape: None,
                body: Some(body),
                name: name.clone(),
                path: path.clone(),
                units: None,
                rotation: [0.0; 3],
                scale: 1.0,
                origin: None,
            });
        }
        names
    }

    /// Which body of its file model `def` is, as a person reads it, where it
    /// is one: `body 3 of 6, 'Leg'`, with the body's name in the file where
    /// it has one and the model is loaded. `None` for a whole file or a box.
    pub fn body_said(&self, def: &ModelDef) -> Option<String> {
        let body = def.body?;
        let bodies = self
            .models
            .get(&def.name)
            .and_then(ModelSlot::model)
            .map(|m| m.bodies.as_slice())
            .unwrap_or_default();
        let named = (body as usize)
            .checked_sub(1)
            .and_then(|i| bodies.get(i))
            .and_then(|b| b.name.as_deref())
            .map(|n| format!(", '{n}'"))
            .unwrap_or_default();
        Some(match bodies.len() {
            0 => format!("body {body}"),
            n => format!("body {body} of {n}{named}"),
        })
    }

    /// How many parts model `name` would split into: the bodies of its file,
    /// where it is a whole STEP file of more than one and is loaded.
    pub fn splits_into(&self, name: &str) -> usize {
        let whole = self
            .job
            .model(name)
            .is_some_and(|m| m.body.is_none() && !m.is_made());
        match self.models.get(name).and_then(ModelSlot::model) {
            Some(m) if whole && m.bodies.len() > 1 => m.bodies.len(),
            _ => 0,
        }
    }

    /// Split model `name`, a whole file of several bodies, into a model for
    /// each, wherever the job names it
    /// ([`camcraft_core::job::Job::split_model`]), in one edit, and say so in
    /// the log; or say why not, and change nothing. The parts' names, where
    /// it was split.
    pub fn split_into_parts(&mut self, name: &str) -> Option<Vec<String>> {
        let bodies = match self.models.get(name).and_then(ModelSlot::model) {
            Some(m) => m.bodies.clone(),
            None => {
                self.note(
                    Level::Warn,
                    format!("Model '{name}' was not split, because it is not loaded yet."),
                );
                return None;
            }
        };
        let stem = self
            .job
            .model(name)
            .and_then(|m| Path::new(&m.path).file_stem())
            .map_or_else(|| name.to_string(), |s| s.to_string_lossy().into_owned());
        let names = self.part_names_but(&stem, &bodies, Some(name));
        let mut first = 0;
        let parts: Vec<Part> = names
            .iter()
            .zip(&bodies)
            .zip(1..)
            .map(|((n, b), body)| {
                let faces = u32::try_from(b.faces).unwrap_or(u32::MAX);
                let part = Part {
                    name: n.clone(),
                    body,
                    faces: first..first.saturating_add(faces),
                };
                first = first.saturating_add(faces);
                part
            })
            .collect();
        let was = self.job.clone();
        if let Err(why) = self.job.split_model(name, &parts) {
            self.note(Level::Warn, format!("Model '{name}' was not split: {why}."));
            return None;
        }
        self.models.remove(name);
        self.follow_parts(&was);
        if let Some(n) = names.first() {
            self.select(Selection::Model(n.clone()));
        }
        self.note(
            Level::Info,
            format!(
                "Split model '{name}' into its {} parts: {}.",
                names.len(),
                names.join(", ")
            ),
        );
        Some(names)
    }

    /// Turn layout `layout`'s part at `index` in its list so that face `face` of
    /// it, clicked at `at` where the layout places it, points up, or down
    /// where `down`: its rotation set so ([`turned_up`]), and, where it has a
    /// position of its own, moved so that it stays where it was. Each setting
    /// it writes, its rotation and, so placed, its position, is written as a
    /// number typed into it is: its formula ends ([`take_kept`], as a field's
    /// form does). What was taken before it is a step to undo of its own, and
    /// the turn is one. A face that is not flat is refused, said in the log,
    /// and nothing changes. Whether it changed.
    pub fn turn_face_up(
        &mut self,
        (layout, index): (&str, usize),
        face: u32,
        at: DVec3,
        down: bool,
    ) -> bool {
        let Some(loaded) = self.part_model(layout, index).cloned() else {
            return false;
        };
        let Some(model) = self.part_name(layout, index) else {
            return false;
        };
        let file = &loaded.file;
        let own = loaded.body.placement().inverse().transform_point3(at);
        let Some(normal) = outward(file, face, own) else {
            self.note(
                Level::Warn,
                format!(
                    "That face of '{model}' is curved, so it has no one way to turn up: \
                     click a flat face."
                ),
            );
            return false;
        };
        let normal = if down { -normal } else { normal };
        let Some(l) = self.job.layout(layout) else {
            return false;
        };
        let Some(was) = l.parts.get(index).cloned() else {
            return false;
        };
        let placed = was.sheet.is_none();
        // The part's transform turns the model as it reads its file, so the
        // face and the points are taken turned and scaled as the model says.
        let (normal, points) = match loaded.own {
            None => (normal, Cow::Borrowed(file.mesh().vertices())),
            Some(turn) => (
                turn.transform_vector3(normal).normalize(),
                Cow::Owned(
                    file.mesh()
                        .vertices()
                        .iter()
                        .map(|&p| turn.transform_point3(p))
                        .collect(),
                ),
            ),
        };
        let Some(t) = turned_up(&was.transform, normal, &points, placed) else {
            return false;
        };
        let mut turned = was.clone();
        turned.transform = t;
        let written = ["rotation"]
            .into_iter()
            .chain(placed.then_some("position"))
            .flat_map(|s| (0..3).map(move |k| (format!("{s}.{k}"), ExpressionEdit::Dropped)));
        take_kept(&mut turned.expressions, "transform.", written);
        if turned == was {
            return false;
        }
        // What was taken before it, a field's value as the view was clicked,
        // is a step of its own; the turn is one.
        self.checkpoint();
        if let Some(part) = self
            .job
            .layout_mut(layout)
            .and_then(|l| l.parts.get_mut(index))
        {
            *part = turned;
        }
        self.checkpoint();
        true
    }

    /// Set model `model`'s own rotation so that face `face` of it, clicked
    /// at `at` where its file has it, points up, or down where `down`
    /// ([`rotation_up`]): every layout that has the model has it so. Its
    /// rotation is written as numbers typed into it are: a formula of it
    /// ends. A face that is not flat is refused, said in the log, and nothing
    /// changes. What was taken before it is a step to undo of its own, and
    /// the turn is one. Whether it changed.
    pub fn turn_model_face_up(&mut self, model: &str, face: u32, at: DVec3, down: bool) -> bool {
        let Some(loaded) = self.models.get(model).and_then(ModelSlot::model).cloned() else {
            return false;
        };
        let Some(normal) = outward(&loaded.file, face, at) else {
            self.note(
                Level::Warn,
                format!(
                    "That face of '{model}' is curved, so it has no one way to turn up: \
                     click a flat face."
                ),
            );
            return false;
        };
        let Some(rotation) = rotation_up(if down { -normal } else { normal }) else {
            return false;
        };
        let Some(was) = self.job.model(model).cloned() else {
            return false;
        };
        let mut turned = was.clone();
        turned.rotation = rotation;
        let written = (0..3).map(|k| (format!("rotation.{k}"), ExpressionEdit::Dropped));
        take_kept(&mut turned.expressions, "", written);
        self.put_model(was, turned)
    }

    /// Make the corner `point` picked on model `model` its origin
    /// ([`OwnOrigin::Point`]). Whether it changed.
    pub fn set_model_origin(&mut self, model: &str, point: &PointRef) -> bool {
        let Some(was) = self.job.model(model).cloned() else {
            return false;
        };
        let mut moved = was.clone();
        moved.origin = Some(OwnOrigin::Point {
            snap: point.snap,
            index: point.index,
            at: point.at,
        });
        self.put_model(was, moved)
    }

    /// Put `now` in the place of model `was`, as one step to undo, what was
    /// taken before it a step of its own. Whether it changed.
    fn put_model(&mut self, was: ModelDef, now: ModelDef) -> bool {
        if now == was {
            return false;
        }
        self.checkpoint();
        if let Some(m) = self.job.models.iter_mut().find(|m| m.name == was.name) {
            *m = now;
        }
        self.checkpoint();
        true
    }
}

/// The outward normal of face `face` of `file`, where it is flat, in the
/// file's coordinates: its plane's, from the file's own surface where the
/// file has one, or else from its triangles; for a model with no faces of
/// its own, such as an STL, the normal of its triangle nearest `at`. `None`
/// for a curved face.
fn outward(file: &camcraft_geom::topology::Body, face: u32, at: DVec3) -> Option<DVec3> {
    let t = file.topology();
    let f = t.faces().get(face as usize)?;
    match (&f.surface, &f.kind) {
        (Some(FaceSurface::Plane { normal, .. }), _) => Some(*normal),
        (Some(_), _) => None,
        (None, _) if t.source() == camcraft_geom::topology::FaceSource::Derived => {
            // An STL's faces are found from its triangles; the one clicked
            // says which way is out.
            let mesh = file.mesh();
            f.triangles
                .iter()
                .filter_map(|&i| mesh.triangle(i as usize))
                .min_by(|a, b| {
                    let d = |tri: &[DVec3; 3]| {
                        camcraft_geom::mesh::closest_point_on_triangle(at, *tri).distance(at)
                    };
                    d(a).total_cmp(&d(b))
                })
                .and_then(|[a, b, c]| (b - a).cross(c - a).try_normalize())
        }
        (None, FaceKind::Plane { normal, .. }) => Some(*normal),
        (None, FaceKind::Curved) => None,
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::cast_possible_truncation
)]
mod tests;
