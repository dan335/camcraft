//! Picking into the job: which property a click in the view fills, what it takes,
//! and what a click does to the job.
//!
//! A property that takes picks is a *slot*: a setup's work zero, which of its
//! layout's parts it machines, where one of its fixtures stands, an operation's faces or its edges,
//! or the faces of one of its surface groups. Its Select button arms the view for it, so the view offers
//! only what the slot takes; a click then writes straight into the job, where it is
//! one step to undo like any other edit. A work zero takes one point and is done; a
//! list of faces or edges takes any number, a second click on one taking it out, and
//! is done when the person says so.
//!
//! What the view and the panel show of the picks made is worked out in
//! [`super::shown`].

use camcraft_core::job::{BoxOf, FeatureRef, Operation, Origin};
use camcraft_core::setup::features::{self, FeatureError};
use camcraft_geom::topology::Body;
use glam::DVec3;

use crate::document::{Document, Selection};
use crate::picking::ray::{Accept, PickModel, PickScene, Target};
pub use crate::picking::shown::Shown;

/// A property a click in the view can fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slot {
    /// Setup `setup`'s work zero: a point on a model or on the stock's box.
    WorkZero {
        /// The setup, by name.
        setup: String,
    },
    /// The parts of its layout setup `setup` machines. Its layout's others are
    /// shown faintly, to be clicked in.
    Models {
        /// The setup, by name.
        setup: String,
    },
    /// Where box or cylinder fixture `fixture` of setup `setup` stands: its
    /// middle, at a point on the stock or the table round it.
    PlaceFixture {
        /// The setup, by name.
        setup: String,
        /// The fixture, by name.
        fixture: String,
    },
    /// The faces operation `op` of setup `setup` is kept to.
    Faces {
        /// The setup, by name.
        setup: String,
        /// The operation's place in it.
        op: usize,
    },
    /// The edges operation `op` of setup `setup` is kept to.
    Edges {
        /// The setup, by name.
        setup: String,
        /// The operation's place in it.
        op: usize,
    },
    /// The edges operation `op` of setup `setup` follows, open or closed: a
    /// trace's.
    Curves {
        /// The setup, by name.
        setup: String,
        /// The operation's place in it.
        op: usize,
    },
    /// The edges operation `op` of setup `setup` chamfers: a 2D chamfer's.
    Chains {
        /// The setup, by name.
        setup: String,
        /// The operation's place in it.
        op: usize,
    },
    /// The faces of surface group `group` of operation `op` of setup `setup`,
    /// which had `groups` groups when it was armed: any added or taken out
    /// since, by an undo as well as the panel, stops picking into it rather
    /// than leave it filling whichever group has its place now.
    GroupFaces {
        /// The setup, by name.
        setup: String,
        /// The operation's place in it.
        op: usize,
        /// The group's place among the operation's.
        group: usize,
        /// How many groups the operation had.
        groups: usize,
    },
    /// The face of layout `layout`'s part at `index`, of model `model`, to
    /// turn up, or down where `down`: one click on a face of it sets the
    /// part's rotation ([`Document::turn_face_up`]).
    FaceUp {
        /// The layout, by name.
        layout: String,
        /// The part's place in the layout's list.
        index: usize,
        /// The part's model, by name.
        model: String,
        /// Whether the face goes down rather than up.
        down: bool,
    },
    /// Model `model`'s own rotation, set so the face clicked on it points
    /// up, or down where `down` ([`Document::turn_model_face_up`]).
    ModelFaceUp {
        /// The model, by name.
        model: String,
        /// Whether the face goes down rather than up.
        down: bool,
    },
    /// Model `model`'s origin: a corner clicked on it
    /// ([`Document::set_model_origin`]).
    ModelOrigin {
        /// The model, by name.
        model: String,
    },
}

impl Slot {
    /// What a click may land on while this is being filled.
    pub fn accept(&self) -> Accept {
        match self {
            Slot::WorkZero { .. } => Accept::Points,
            Slot::Models { .. } => Accept::Models,
            Slot::PlaceFixture { .. } => Accept::Place,
            Slot::Faces { .. }
            | Slot::GroupFaces { .. }
            | Slot::FaceUp { .. }
            | Slot::ModelFaceUp { .. } => Accept::Faces,
            Slot::ModelOrigin { .. } => Accept::Corners,
            Slot::Edges { .. } | Slot::Curves { .. } | Slot::Chains { .. } => Accept::Edges,
        }
    }

    /// Whether one pick fills it, so it is done after the first click.
    pub fn single(&self) -> bool {
        matches!(
            self,
            Slot::WorkZero { .. }
                | Slot::PlaceFixture { .. }
                | Slot::FaceUp { .. }
                | Slot::ModelFaceUp { .. }
                | Slot::ModelOrigin { .. }
        )
    }

    /// What the view says while it is armed.
    pub fn hint(&self) -> &'static str {
        match self {
            Slot::WorkZero { .. } => {
                "Click a corner, a round edge for its centre, or a point on the stock · Esc to stop"
            }
            Slot::Models { .. } => {
                "Click models to machine them in the setup or not · Esc or Done to finish"
            }
            Slot::PlaceFixture { .. } => {
                "Click on the stock, or the table beside it, where the fixture's middle goes · Esc to stop"
            }
            Slot::Faces { .. } => "Click faces to add or remove them · Esc or Done to finish",
            Slot::Edges { .. } => {
                "Click an edge to add the loop it goes round, or take it out · Esc or Done to finish"
            }
            Slot::Curves { .. } => {
                "Click an edge to add it and the edges running on smoothly from it, or take them out · Esc or Done to finish"
            }
            Slot::Chains { .. } => {
                "Click an edge to add the loop it goes round, or its chain where it closes none, or take them out · Esc or Done to finish"
            }
            Slot::GroupFaces { .. } => {
                "Click faces to add them to the group, moving them out of any other, or take them out · Esc or Done to finish"
            }
            Slot::FaceUp { down: false, .. } | Slot::ModelFaceUp { down: false, .. } => {
                "Click a flat face of the model to turn it up · Esc to stop"
            }
            Slot::FaceUp { down: true, .. } | Slot::ModelFaceUp { down: true, .. } => {
                "Click a flat face of the model to turn it down · Esc to stop"
            }
            Slot::ModelOrigin { .. } => {
                "Click a corner of the model to make it the model's origin · Esc to stop"
            }
        }
    }

    /// Whether it still makes sense to be filling it: its setup and operation are
    /// still there, and still what the panel shows. Undoing past an operation, or
    /// selecting something else, stops picking into it.
    pub fn still_valid(&self, doc: &Document) -> bool {
        match self {
            Slot::WorkZero { setup } | Slot::Models { setup } => {
                doc.setup(setup).is_some() && doc.selection == Selection::Setup(setup.clone())
            }
            Slot::PlaceFixture { setup, fixture } => {
                doc.setup(setup).is_some_and(|s| {
                    s.fixtures
                        .iter()
                        .any(|f| f.name == *fixture && f.model().is_none())
                }) && match &doc.selection {
                    Selection::Setup(s) | Selection::Fixture(s, _) => s == setup,
                    _ => false,
                }
            }
            Slot::Faces { setup, op }
            | Slot::Edges { setup, op }
            | Slot::Curves { setup, op }
            | Slot::Chains { setup, op } => {
                doc.operation(setup, *op).is_some()
                    && doc.selection == Selection::Operation(setup.clone(), *op)
            }
            Slot::GroupFaces {
                setup,
                op,
                group,
                groups,
            } => {
                doc.operation(setup, *op).is_some_and(|o| {
                    o.strategy.uses().surfaces
                        && o.surfaces.groups.len() == *groups
                        && group < groups
                }) && doc.selection == Selection::Operation(setup.clone(), *op)
            }
            Slot::FaceUp {
                layout,
                index,
                model,
                ..
            } => {
                doc.job
                    .layout(layout)
                    .and_then(|l| l.parts.get(*index))
                    .is_some_and(|p| p.model == *model)
                    && doc.selection == Selection::Part(layout.clone(), *index)
            }
            Slot::ModelFaceUp { model, .. } | Slot::ModelOrigin { model } => {
                doc.job.model(model).is_some() && doc.selection == Selection::Model(model.clone())
            }
        }
    }
}

/// One of an operation's lists of picks, as the panel lists it, a row for
/// each pick: its selection's faces or edges, or a surface group's faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickList {
    /// Its faces or its edges.
    Selection(Kind),
    /// The faces of the surface group in this place.
    Group(usize),
}

impl PickList {
    /// Whether its picks are faces or edges.
    pub fn kind(self) -> Kind {
        match self {
            PickList::Selection(kind) => kind,
            PickList::Group(_) => Kind::Face,
        }
    }

    /// Its picks in `op`, if `op` has it.
    pub fn of(self, op: &Operation) -> Option<&[FeatureRef]> {
        match self {
            PickList::Selection(Kind::Face) => Some(&op.selection.faces),
            PickList::Selection(Kind::Edge) => Some(&op.selection.edges),
            PickList::Group(g) => op.surfaces.groups.get(g).map(|g| g.faces.as_slice()),
        }
    }
}

/// Write a click on `target` into the job, for `slot`. Returns whether anything
/// changed: a click on something the slot does not take changes nothing.
///
/// A face or edge already in the list is taken out instead, as picking works in
/// CAD; `current` says which feature a saved pick finds now, so one saved before
/// the model was renumbered is still recognised as the same.
pub fn apply(
    doc: &mut Document,
    slot: &Slot,
    target: &Target,
    current: impl Fn(&FeatureRef, Kind) -> Option<u32>,
) -> bool {
    match (slot, target) {
        (Slot::WorkZero { setup }, Target::Point { point, .. }) => {
            set_origin(doc, setup, |offset| Origin::Point {
                point: point.clone(),
                offset,
            })
        }
        (Slot::WorkZero { setup }, &Target::StockPoint { x, y, z, .. }) => {
            set_origin(doc, setup, |offset| Origin::BoxPoint {
                of: BoxOf::Stock,
                x,
                y,
                z,
                offset,
            })
        }
        // The last part it machines it keeps ([`Document::set_machined`]).
        (Slot::Models { setup }, Target::Model { model }) => {
            let on = !doc.machines(setup, model);
            doc.set_machined(setup, model, on)
        }
        (Slot::PlaceFixture { setup, fixture }, Target::OnStock { at, stock, .. }) => {
            doc.place_fixture(setup, fixture, at.truncate(), stock)
        }
        (Slot::Faces { setup, op }, Target::Face { model, face, at }) => {
            doc.operation_mut(setup, *op).is_some_and(|o| {
                toggle(&mut o.selection.faces, model, *face, *at, |r| {
                    current(r, Kind::Face)
                })
            })
        }
        (
            Slot::GroupFaces {
                setup, op, group, ..
            },
            Target::Face { model, face, at },
        ) => {
            let at = *at;
            doc.operation_mut(setup, *op).is_some_and(|o| {
                let current = |r: &FeatureRef| current(r, Kind::Face);
                // A face is in one group: picked into this one, it leaves any
                // other, as the job file refuses it in two.
                for (k, g) in o.surfaces.groups.iter_mut().enumerate() {
                    if k != *group {
                        g.faces
                            .retain(|r| !(r.model == *model && current(r) == Some(*face)));
                    }
                }
                o.surfaces
                    .groups
                    .get_mut(*group)
                    .is_some_and(|g| toggle(&mut g.faces, model, *face, at, current))
            })
        }
        (
            Slot::Edges { setup, op } | Slot::Curves { setup, op } | Slot::Chains { setup, op },
            Target::Edge { model, edge, at },
        ) => doc.operation_mut(setup, *op).is_some_and(|o| {
            toggle(&mut o.selection.edges, model, *edge, *at, |r| {
                current(r, Kind::Edge)
            })
        }),
        (
            Slot::Edges { setup, op } | Slot::Curves { setup, op } | Slot::Chains { setup, op },
            Target::Loop { model, edges },
        ) => doc.operation_mut(setup, *op).is_some_and(|o| {
            toggle_loop(&mut o.selection.edges, model, edges, |r| {
                current(r, Kind::Edge)
            })
        }),
        (
            Slot::FaceUp {
                layout,
                index,
                model,
                down,
            },
            Target::Face {
                model: on,
                face,
                at,
            },
        ) => {
            if on == model {
                // Where the layout places the face clicked, which its file
                // has at `at`.
                let placed = doc
                    .part_model(layout, *index)
                    .map_or(*at, |m| m.body.placement().transform_point3(*at));
                doc.turn_face_up((layout, *index), *face, placed, *down)
            } else {
                doc.note(
                    crate::document::Level::Info,
                    format!("That face is of '{on}': click a face of '{model}' to turn it."),
                );
                false
            }
        }
        (
            Slot::ModelFaceUp { model, down },
            Target::Face {
                model: on,
                face,
                at,
            },
        ) if on == model => doc.turn_model_face_up(model, *face, *at, *down),
        (Slot::ModelOrigin { model }, Target::Point { point, .. }) if point.model == *model => {
            doc.set_model_origin(model, point)
        }
        _ => false,
    }
}

/// What a click on `target` picks into `slot`: for a fixture's place, the
/// point with the fixture's outline standing there; for edges, the whole loop
/// the edge goes round ([`edge_loop`]), as they are only ever cut round in
/// loops; for
/// edges a trace follows, the edges running on smoothly from it
/// ([`smooth_chain`]); for edges a 2D
/// chamfer chamfers, the loop where there is one and the chain where there is
/// not ([`edge_run`]).
pub fn widen(scene: &PickScene, slot: &Slot, target: Target) -> Target {
    match (slot, target) {
        // Where the fixture would stand, drawn there.
        (
            Slot::PlaceFixture { fixture, .. },
            Target::OnStock {
                at,
                stock,
                footprint: _,
            },
        ) => Target::OnStock {
            at,
            stock,
            footprint: scene
                .fixtures
                .iter()
                .find(|(name, _)| name == fixture)
                .map(|(_, outline)| outline.iter().map(|p| *p + at.truncate()).collect())
                .unwrap_or_default(),
        },
        (Slot::Edges { .. }, t) => whole_loop(scene, t),
        (Slot::Curves { .. }, t) => whole_chain(scene, t),
        (Slot::Chains { .. }, t) => whole_run(scene, t),
        (_, t) => t,
    }
}

/// An edge as the edges running on smoothly from it ([`smooth_chain`]);
/// anything else as it is.
pub fn whole_chain(scene: &PickScene, target: Target) -> Target {
    widened(scene, target, smooth_chain)
}

/// An edge as the loop it goes round, or where it closes none the edges
/// running on smoothly from it ([`edge_run`]); anything else as it is.
pub fn whole_run(scene: &PickScene, target: Target) -> Target {
    widened(scene, target, edge_run)
}

/// An edge as the edges `run` says it is part of, each with a point on it;
/// anything else as it is.
fn widened(
    scene: &PickScene,
    target: Target,
    run: fn(&PickScene, &str, u32) -> Vec<u32>,
) -> Target {
    let Target::Edge { model, edge, at } = target else {
        return target;
    };
    let Some(body) = scene.model(&model).map(PickModel::body) else {
        return Target::Edge { model, edge, at };
    };
    let t = body.topology();
    let edges = run(scene, &model, edge)
        .into_iter()
        .map(|e| {
            // Where the file has it, as the edge under the pointer is.
            let on = if e == edge {
                at
            } else {
                t.edge_middle(body.mesh(), e)
                    .map_or(at, |p| DVec3::from_array(features::unplaced(body, p)))
            };
            (e, on)
        })
        .collect();
    Target::Loop { model, edges }
}

/// How far, in radians, a chain of edges may turn where two meet and still run
/// on: a few degrees, more than a tessellated curve's chords turn at a smooth
/// joint, far less than any corner drawn as one.
const SMOOTH: f64 = 0.2;

/// The edges running on smoothly from edge `edge` of `model`, in order along
/// them ([`Topology::smooth_chain`](camcraft_geom::topology::Topology::smooth_chain)):
/// a hole's rim in halves whole, a rounded outline all the way round, a square
/// one a side at a time.
pub fn smooth_chain(scene: &PickScene, model: &str, edge: u32) -> Vec<u32> {
    let Some(pm) = scene.model(model) else {
        return vec![edge];
    };
    let t = pm.body().topology();
    let points = |e: u32| scene.body_edge(pm, e);
    t.smooth_chain(edge, points, SMOOTH)
}

/// An edge as the loop it goes round; anything else as it is.
pub fn whole_loop(scene: &PickScene, target: Target) -> Target {
    widened(scene, target, edge_loop)
}

/// The edges a 2D chamfer takes for a click on edge `edge` of `model`: the
/// loop it goes round ([`edge_loop`]) where it closes one, else the edges
/// running on smoothly from it ([`smooth_chain`]); and whether it was a loop.
pub fn chamfer_run(scene: &PickScene, model: &str, edge: u32) -> (Vec<u32>, bool) {
    let Some(pm) = scene.model(model) else {
        return (vec![edge], false);
    };
    let t = pm.body().topology();
    let points = |e: u32| scene.body_edge(pm, e);
    match t.level_loop(edge, points, t.tolerance()) {
        Some(round) => (round, true),
        None => (t.smooth_chain(edge, points, SMOOTH), false),
    }
}

/// [`chamfer_run`]'s edges.
pub fn edge_run(scene: &PickScene, model: &str, edge: u32) -> Vec<u32> {
    chamfer_run(scene, model, edge).0
}

/// The loop edge `edge` of `model` goes round, in order from it: the edges joined
/// to it end to end at its height in the setup, turning least at each corner
/// ([`Topology::level_loop`](camcraft_geom::topology::Topology::level_loop)). So
/// an edge of a pocket's floor or of the part's outline takes the whole of it,
/// however its faces are split, and a hole's rim is its own loop. An edge that is
/// not level, or whose loop does not close, is taken alone.
pub fn edge_loop(scene: &PickScene, model: &str, edge: u32) -> Vec<u32> {
    let Some(pm) = scene.model(model) else {
        return vec![edge];
    };
    let t = pm.body().topology();
    let points = |e: u32| scene.body_edge(pm, e);
    t.level_loop(edge, points, t.tolerance())
        .unwrap_or_else(|| vec![edge])
}

/// Take a loop out of `list` if all of it is there, or else add what is missing.
fn toggle_loop(
    list: &mut Vec<FeatureRef>,
    model: &str,
    edges: &[(u32, DVec3)],
    current: impl Fn(&FeatureRef) -> Option<u32>,
) -> bool {
    let has = |list: &[FeatureRef], e: u32| {
        list.iter()
            .any(|r| r.model == model && current(r) == Some(e))
    };
    if edges.iter().all(|&(e, _)| has(list, e)) {
        list.retain(|r| !(r.model == model && edges.iter().any(|&(e, _)| current(r) == Some(e))));
    } else {
        for &(e, at) in edges {
            if !has(list, e) {
                list.push(FeatureRef {
                    model: model.to_string(),
                    index: e,
                    at: at.to_array(),
                });
            }
        }
    }
    true
}

/// Whether a saved pick is a face or an edge, for finding it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A face.
    Face,
    /// An edge.
    Edge,
}

impl Kind {
    /// Which of `body`'s faces or edges saved pick `r` is now, found as the engine
    /// finds it, in a job machined to `tolerance`.
    pub fn find(self, body: &Body, r: &FeatureRef, tolerance: f64) -> Result<u32, FeatureError> {
        let tol = features::tolerance(tolerance, body);
        match self {
            Kind::Face => features::find_face(body, r, tol),
            Kind::Edge => features::find_edge(body, r, tol),
        }
        .map(|found| found.index)
    }
}

fn set_origin(doc: &mut Document, setup: &str, make: impl FnOnce([f64; 3]) -> Origin) -> bool {
    let Some(s) = doc.setup_mut(setup) else {
        return false;
    };
    // The offset stays: it is the person's, measured from wherever zero is.
    let origin = make(s.origin.offset());
    let changed = s.origin != origin;
    s.origin = origin;
    changed
}

fn toggle(
    list: &mut Vec<FeatureRef>,
    model: &str,
    index: u32,
    at: DVec3,
    current: impl Fn(&FeatureRef) -> Option<u32>,
) -> bool {
    let same = |r: &FeatureRef| r.model == model && current(r) == Some(index);
    if list.iter().any(same) {
        list.retain(|r| !same(r));
    } else {
        list.push(FeatureRef {
            model: model.to_string(),
            index,
            at: at.to_array(),
        });
    }
    true
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests;
