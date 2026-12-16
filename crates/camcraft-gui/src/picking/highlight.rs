//! What is drawn over the part for what is under the pointer, and for what could
//! be picked into the setup: faces, edges, points and boxes, in the setup's frame.

use camcraft_core::job::Snap;
use camcraft_geom::topology::Body;
use glam::{DVec3, Vec3};

use crate::document::Selection;
use crate::picking::ray::{PickModel, PickScene, Target};
use crate::picking::slots::Slot;
use crate::view::viewport::{Highlight, Outline, OutlineKind};

/// What is under the pointer, drawn over the part: on every copy of its model,
/// as a pick of it means it on every copy.
pub fn hovered(scene: &PickScene, target: &Target) -> Highlight {
    let mut h = Highlight::default();
    match target {
        Target::Face { model, face, .. } => {
            for pm in scene.named(model) {
                for c in &pm.copies {
                    let to_setup = |p: DVec3| c.to_setup(p);
                    h.faces.extend(face_triangles(pm.body(), *face, &to_setup));
                }
            }
        }
        Target::Edge { model, edge, .. } => {
            for pm in scene.named(model) {
                h.lines
                    .extend(model_edge_lines(pm, *edge, OutlineKind::Hover));
            }
        }
        Target::Loop { model, edges } => {
            for pm in scene.named(model) {
                for &(e, _) in edges {
                    h.lines.extend(model_edge_lines(pm, e, OutlineKind::Hover));
                }
            }
        }
        Target::Point { setup, point } => {
            h.markers.push(*setup);
            // A circle's centre is shown with its circle, so it is clear which.
            if point.snap == Snap::CircleCenter {
                for c in scene.named(&point.model).flat_map(|pm| &pm.copies) {
                    h.lines.extend(edge_lines(
                        c.edges.get(point.index as usize),
                        true,
                        OutlineKind::Hover,
                    ));
                }
            }
        }
        Target::StockPoint { setup, .. } => h.markers.push(*setup),
        // The fixture's middle, and its outline standing there.
        Target::OnStock { at, footprint, .. } => {
            h.markers.push(*at);
            h.lines = crate::view::fixtures::closed(footprint, at.z)
                .map(|(a, b)| Outline {
                    a,
                    b,
                    kind: OutlineKind::Hover,
                })
                .collect();
        }
        Target::Model { model } => {
            for pm in scene.named(model) {
                h.faces.extend(every_copy(pm));
            }
        }
    }
    h
}

/// What could be picked into the setup for `slot` but is not in it: its
/// layout's parts it does not machine, drawn faintly where the layout puts
/// them.
pub fn ghosts(scene: &PickScene, slot: &Slot) -> Highlight {
    let mut h = Highlight::default();
    match slot {
        Slot::Models { .. } => {
            for m in scene.models.iter().filter(|m| !m.in_setup) {
                h.faces.extend(every_copy(m));
            }
        }

        Slot::WorkZero { .. }
        | Slot::PlaceFixture { .. }
        | Slot::Faces { .. }
        | Slot::Edges { .. }
        | Slot::Curves { .. }
        | Slot::Chains { .. }
        | Slot::GroupFaces { .. }
        | Slot::FaceUp { .. }
        | Slot::ModelFaceUp { .. }
        | Slot::ModelOrigin { .. } => {}
    }
    h
}

/// What `selection` shows of itself in the view, where it is a model under
/// Models or a layout's model: every edge of it, on every copy of it shown
/// (each a repeat or a sheet stands), drawn wide in the selection's colour,
/// so it stands out from what is round it; and a model under Models marks
/// its origin, the point a layout places, with a dot on each copy.
pub fn chosen(scene: &PickScene, selection: &Selection) -> Highlight {
    let mut h = Highlight::default();
    let (models, origin): (Vec<&PickModel>, bool) = match selection {
        Selection::Model(name) => (scene.named(name).collect(), true),
        Selection::Part(layout, index) => (
            scene
                .models
                .iter()
                .filter(|m| m.layout() == layout && m.part() == *index)
                .collect(),
            false,
        ),
        _ => return h,
    };
    for m in models {
        let body = m.body();
        let (mesh, t) = (body.mesh(), body.topology());
        let edges = 0..u32::try_from(t.edges().len()).unwrap_or(u32::MAX);
        for c in &m.copies {
            for (e, edge) in edges.clone().zip(t.edges()) {
                let points: Vec<DVec3> = t.edge_points(mesh, e).map(|p| c.to_setup(p)).collect();
                h.lines.extend(edge_lines(
                    Some(&points),
                    edge.closed,
                    OutlineKind::Selected,
                ));
            }
            if origin {
                h.markers.push(c.to_setup(DVec3::ZERO));
            }
        }
    }
    h
}

/// Every triangle of every copy of `pm`, in the setup's frame.
fn every_copy(pm: &PickModel) -> impl Iterator<Item = [Vec3; 3]> + '_ {
    let mesh = pm.body().mesh();
    pm.copies.iter().flat_map(move |c| {
        (0..mesh.len())
            .filter_map(|t| mesh.triangle(t))
            .map(move |t| t.map(|p| c.to_setup(p).as_vec3()))
    })
}

/// The triangles of face `face` of `body`, in the setup's frame.
pub(super) fn face_triangles<'a>(
    body: &'a Body,
    face: u32,
    to_setup: &'a impl Fn(DVec3) -> DVec3,
) -> impl Iterator<Item = [Vec3; 3]> + 'a {
    body.topology()
        .face(face)
        .map_or(&[][..], |f| f.triangles.as_slice())
        .iter()
        .filter_map(|&t| body.mesh().triangle(t as usize))
        .map(move |t| t.map(|p| to_setup(p).as_vec3()))
}

/// Edge `edge` of every copy of `pm` as lines, closed where it closes on itself.
pub(super) fn model_edge_lines(pm: &PickModel, edge: u32, kind: OutlineKind) -> Vec<Outline> {
    let closed = pm.body().topology().edge(edge).is_some_and(|e| e.closed);
    pm.copies
        .iter()
        .flat_map(|c| edge_lines(c.edges.get(edge as usize), closed, kind))
        .collect()
}

/// An edge's `points` as lines, joined back to the first when `closed`.
fn edge_lines(points: Option<&Vec<DVec3>>, closed: bool, kind: OutlineKind) -> Vec<Outline> {
    let Some(points) = points else {
        return Vec::new();
    };
    let mut out: Vec<Outline> = points
        .windows(2)
        .filter_map(|w| match w {
            [a, b] => Some(Outline { a: *a, b: *b, kind }),
            _ => None,
        })
        .collect();
    if closed
        && points.len() > 2
        && let (Some(&a), Some(&b)) = (points.last(), points.first())
    {
        out.push(Outline { a, b, kind });
    }
    out
}
