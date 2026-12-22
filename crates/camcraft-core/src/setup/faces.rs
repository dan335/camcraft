//! Which face of which copy each triangle of a setup's part is.
//!
//! A setup's part is its models' copies merged into one mesh
//! ([`Prepared::part`](super::Prepared::part)), each copy's triangles in its
//! model's order. [`PartFaces`] keeps, for every triangle of it, the copy it
//! is of and its face on that copy's model, and for every face of every copy
//! the surface the model exactly says it lies on, where it is: in the setup's
//! frame, as the copy stands. It is worked out once, where the part is laid
//! out, and asked by everything that sorts the part by its faces.
//!
//! Faces of different models, or of different copies of one, are never one
//! face. A copy whose model carries no exact shapes (an STL file, a mesh from
//! another kernel, a model stretched by its placement) still has its faces,
//! found from its triangles; it says it has no exact surface for them.

use camcraft_geom::mesh::TriMesh;
use camcraft_geom::topology::{Body, FaceKind, FaceSurface};
use glam::{DAffine3, DVec3};

/// A face of the part: face `face` of the model's body, on the part's piece
/// `piece` ([`Prepared::pieces`](super::Prepared::pieces)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartFace {
    /// The piece, by its place among the part's pieces.
    pub piece: u32,
    /// The face, by its number on the piece's model.
    pub face: u32,
}

/// One piece's faces, as merged into the part.
#[derive(Debug, Clone, PartialEq)]
struct PieceFaces {
    /// Its first triangle in the part.
    first: u32,
    /// Its face of each of its triangles, in order, as its model numbers them.
    labels: Vec<u32>,
    /// Each of its faces' triangles, ascending, as the part numbers them.
    triangles: Vec<Vec<u32>>,
    /// Each of its faces' exact surface, in the setup's frame; `None` where
    /// the model does not say.
    surfaces: Vec<Option<FaceSurface>>,
    /// Whether each of its faces is fitted as a plane, for a face whose model
    /// does not say what it is.
    planar: Vec<bool>,
}

/// Which face of which piece each of a setup's part's triangles is. See the
/// [module docs](self).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartFaces {
    pieces: Vec<PieceFaces>,
}

impl PartFaces {
    /// The faces of the part merged from `pieces` in order, each a body and
    /// the map that takes a point of it into the setup's frame, as the copy
    /// stands.
    pub(crate) fn new<'b>(pieces: impl IntoIterator<Item = (&'b Body, DAffine3)>) -> Self {
        let mut first = 0u32;
        let mut out = Vec::new();
        for (body, to_setup) in pieces {
            let t = body.topology();
            let labels = t.triangle_faces().to_vec();
            let triangles = t
                .faces()
                .iter()
                .map(|f| f.triangles.iter().map(|&i| first + i).collect())
                .collect();
            let surfaces = t
                .faces()
                .iter()
                .map(|f| f.surface.and_then(|s| s.placed(to_setup)))
                .collect();
            let planar = t
                .faces()
                .iter()
                .map(|f| matches!(f.kind, FaceKind::Plane { .. }))
                .collect();
            out.push(PieceFaces {
                first,
                labels,
                triangles,
                surfaces,
                planar,
            });
            first = first.saturating_add(u32::try_from(body.mesh().len()).unwrap_or(u32::MAX));
        }
        Self { pieces: out }
    }

    /// The face triangle `t` of the part is, `None` past the last.
    pub fn face_of(&self, t: u32) -> Option<PartFace> {
        let piece = self
            .pieces
            .partition_point(|p| p.first <= t)
            .checked_sub(1)?;
        let p = self.pieces.get(piece)?;
        let face = *p.labels.get(usize::try_from(t - p.first).ok()?)?;
        Some(PartFace {
            piece: u32::try_from(piece).ok()?,
            face,
        })
    }

    /// Face `f`'s triangles in the part, ascending; none for a face the part
    /// does not have.
    pub fn triangles_of(&self, f: PartFace) -> &[u32] {
        self.pieces
            .get(f.piece as usize)
            .and_then(|p| p.triangles.get(f.face as usize))
            .map_or(&[], Vec::as_slice)
    }

    /// The surface face `f` exactly lies on, in the setup's frame, where its
    /// model says; `None` where it does not, or the part has no such face.
    pub fn surface(&self, f: PartFace) -> Option<FaceSurface> {
        self.pieces
            .get(f.piece as usize)
            .and_then(|p| p.surfaces.get(f.face as usize).copied().flatten())
    }

    /// What triangle `t`'s face is, as a flat or a top: what its model
    /// exactly says, or where it says nothing, what its face is fitted as.
    pub fn flatness(&self, t: u32) -> Flatness {
        let Some(f) = self.face_of(t) else {
            return Flatness::Planar;
        };
        match self.surface(f) {
            Some(FaceSurface::Plane { origin, normal }) if normal.z >= LEVEL_PLANE => {
                Flatness::Level(origin.z)
            }
            // A plane a hair off level is read from its triangles, as before.
            Some(FaceSurface::Plane { normal, .. }) if normal.z >= level() => Flatness::Planar,
            Some(FaceSurface::Plane { .. }) => Flatness::NotLevel,
            Some(_) => Flatness::Curved,
            None => {
                let planar = self
                    .pieces
                    .get(f.piece as usize)
                    .and_then(|p| p.planar.get(f.face as usize).copied());
                if planar.unwrap_or(true) {
                    Flatness::Planar
                } else {
                    Flatness::Curved
                }
            }
        }
    }

    /// How many faces piece `piece` has.
    pub fn count(&self, piece: u32) -> usize {
        self.pieces
            .get(piece as usize)
            .map_or(0, |p| p.triangles.len())
    }
}

/// What a triangle's face is, as a flat or a top: where flat area detection
/// adds a level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Flatness {
    /// Exactly a plane lying level, at this height in the setup: a flat.
    Level(f64),
    /// A plane its triangles are to say the height of: one its model does not
    /// say, fitted as a plane (an STL file, a mesh from another kernel, a
    /// model stretched by its placement), or one a hair off level. A flat
    /// where a triangle lies within half a degree of level.
    Planar,
    /// Exactly a plane that is not level: no flat, and no top.
    NotLevel,
    /// Not a plane: a cylinder, a cone, a sphere, a torus, a spline, or a face
    /// fitted as curved. A top where a triangle lies within half a degree of
    /// level, as the crown of a dome does; never a flat.
    Curved,
}

/// How close to straight up a triangle faces to be flat: within half a
/// degree of level.
fn level() -> f64 {
    0.5f64.to_radians().cos()
}

/// How close to straight up an exact plane's normal points to be level: to
/// rounding.
const LEVEL_PLANE: f64 = 1.0 - 1e-12;

/// Flats, or tops, nearer one another than this share of the tolerance are
/// one level, the highest ([`merged_highest`]): a rounding error's difference.
pub(crate) const SAME_FLAT_TOLERANCES: f64 = 0.1;

/// The heights of `mesh`'s flats that face up, and with `tops` its tops too,
/// to `tolerance`, each triangle as `said` says of its face
/// ([`Flatness`]): a flat at a level plane's height, or where a plane's
/// triangle lies within half a degree of level, at its middle's height; a
/// top where a curved face's triangle does. One face, or several, within a
/// tenth of the tolerance of one another is one level: the highest, so the
/// floor is never cut into.
///
/// A flat is a face to clear, and a level for a ring to run along; a top is
/// where the part stops rising, which roughing wants a level at or it leaves
/// a slab up to a stepdown thick over a crown. Tops are found, for now, only
/// where the mesh has a triangle that happens to lie nearly level (decision
/// 0044, still open).
pub fn flat_heights_said(
    mesh: &TriMesh,
    said: impl Fn(u32) -> Flatness,
    tolerance: f64,
    tops: bool,
) -> Vec<f64> {
    let level = level();
    let zs: Vec<f64> = (0..mesh.len())
        .filter_map(|i| {
            let [a, b, c] = mesh.triangle(i)?;
            let by_triangle = || {
                let n = (b - a).cross(c - a).try_normalize()?;
                (n.z >= level).then_some((a.z + b.z + c.z) / 3.0)
            };
            match said(u32::try_from(i).ok()?) {
                Flatness::Level(z) => Some(z),
                Flatness::NotLevel => None,
                Flatness::Planar => by_triangle(),
                Flatness::Curved if tops => by_triangle(),
                Flatness::Curved => None,
            }
        })
        .collect();
    merged_highest(zs, tolerance * SAME_FLAT_TOLERANCES)
}

/// The map a point of a body takes into the setup, `to`, as an affine map:
/// read off where it takes the origin and the three axes. Every map a setup
/// `heights`, lowest first, each run of them no more than `within` above the
/// one before made one: the highest of the run, so what is at it is never cut
/// into.
pub(crate) fn merged_highest(mut heights: Vec<f64>, within: f64) -> Vec<f64> {
    heights.sort_by(f64::total_cmp);
    let mut out: Vec<f64> = Vec::new();
    for z in heights {
        match out.last_mut() {
            Some(last) if z - *last <= within => *last = z,
            _ => out.push(z),
        }
    }
    out
}

/// lays a copy out by is a turn and a move, which this gives exactly.
pub(crate) fn affine_of(to: impl Fn(DVec3) -> DVec3) -> DAffine3 {
    let o = to(DVec3::ZERO);
    DAffine3::from_cols(to(DVec3::X) - o, to(DVec3::Y) - o, to(DVec3::Z) - o, o)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]
mod tests {
    use super::*;
    use camcraft_geom::synthetic;
    use camcraft_geom::topology::{FaceKind, Facing};
    use glam::dvec3;

    /// The plate with its hole as a file gives it, its wall a bore.
    fn plate() -> Body {
        let derived = Body::derived(synthetic::plate_with_hole(20.0, 5.0, 4.0, 32));
        let t = derived.topology();
        let count = u32::try_from(t.faces().len()).unwrap();
        let body =
            Body::with_faces(derived.mesh().clone(), t.triangle_faces().to_vec(), count).unwrap();
        synthetic::exact_from_fit(
            body,
            |_, f| match f.kind {
                FaceKind::Plane { normal, offset } => Some(FaceSurface::Plane {
                    origin: normal * offset,
                    normal,
                }),
                FaceKind::Curved => Some(FaceSurface::Cylinder {
                    origin: DVec3::ZERO,
                    axis: DVec3::Z,
                    radius: 4.0,
                    facing: Facing::Toward,
                }),
            },
            |_| None,
        )
        .unwrap()
    }

    /// Two copies of the plate, the second moved 100 along X, and an STL of
    /// it: every triangle is the face it is on its copy, the copies' faces are
    /// not one another's, the surfaces stand where each copy does, and the
    /// STL's faces have none.
    #[test]
    fn each_triangle_is_its_copys_face() {
        let body = plate();
        let stl = Body::derived(body.mesh().clone());
        let moved = DAffine3::from_translation(dvec3(100.0, 0.0, 0.0));
        let faces = PartFaces::new([
            (&body, DAffine3::IDENTITY),
            (&body, moved),
            (&stl, DAffine3::IDENTITY),
        ]);
        let n = u32::try_from(body.mesh().len()).unwrap();
        let labels = body.topology().triangle_faces();
        for t in 0..3 * n {
            let f = faces.face_of(t).unwrap();
            assert_eq!(f.piece, t / n);
            let on_its_own = t % n;
            let own = match f.piece {
                2 => stl.topology().triangle_faces()[on_its_own as usize],
                _ => labels[on_its_own as usize],
            };
            assert_eq!(f.face, own);
            assert!(faces.triangles_of(f).contains(&t));
        }
        assert_eq!(faces.face_of(3 * n), None);
        let wall = body
            .topology()
            .faces()
            .iter()
            .position(|f| f.kind == FaceKind::Curved)
            .unwrap() as u32;
        let first = PartFace {
            piece: 0,
            face: wall,
        };
        let second = PartFace { piece: 1, ..first };
        assert_ne!(faces.triangles_of(first), faces.triangles_of(second));
        let Some(FaceSurface::Cylinder { origin, .. }) = faces.surface(second) else {
            unreachable!()
        };
        assert_eq!(origin, dvec3(100.0, 0.0, 0.0));
        assert!(
            (0..faces.count(2) as u32)
                .all(|face| faces.surface(PartFace { piece: 2, face }).is_none())
        );
    }

    /// A copy stretched in one direction keeps its faces and says it has no
    /// exact surface for them.
    #[test]
    fn a_stretched_copy_has_faces_and_no_surfaces() {
        let body = plate();
        let stretched = DAffine3::from_scale(dvec3(1.0, 1.0, 2.0));
        let faces = PartFaces::new([(&body, stretched)]);
        assert_eq!(faces.count(0), body.topology().faces().len());
        for face in 0..faces.count(0) as u32 {
            let f = PartFace { piece: 0, face };
            assert!(!faces.triangles_of(f).is_empty());
            assert_eq!(faces.surface(f), None);
        }
    }

    #[test]
    fn the_map_a_copy_is_laid_out_by_is_read_off_it() {
        let turn = |p: DVec3| dvec3(-p.y, p.x, p.z) + dvec3(5.0, 6.0, 7.0);
        let a = affine_of(turn);
        let p = dvec3(1.0, 2.0, 3.0);
        assert_eq!(a.transform_point3(p), turn(p));
    }

    /// The plate's top, exactly a plane lying level, is a flat at its own
    /// height; its bottom faces down and its hole's wall is a cylinder, so
    /// neither is one. Turned over, its bottom is the flat.
    #[test]
    fn a_level_plane_is_a_flat_by_the_files_word() {
        let body = plate();
        let faces = PartFaces::new([(&body, DAffine3::IDENTITY)]);
        let flats = flat_heights_said(body.mesh(), |t| faces.flatness(t), 0.01, true);
        assert!(
            matches!(flats.as_slice(), [z] if (z - 5.0).abs() < 1e-9),
            "{flats:?}"
        );
        let over = DAffine3::from_cols(DVec3::X, -DVec3::Y, -DVec3::Z, DVec3::ZERO);
        let turned = body.mesh().mapped(|p| over.transform_point3(p)).unwrap();
        let faces = PartFaces::new([(&body, over)]);
        let flats = flat_heights_said(&turned, |t| faces.flatness(t), 0.01, true);
        assert!(
            matches!(flats.as_slice(), [z] if z.abs() < 1e-9),
            "{flats:?}"
        );
    }

    /// A dome's top, drawn fine enough that its top triangles lie within half
    /// a degree of level, is a top and never a flat, where the model says it
    /// is a sphere and where its face is fitted as curved alike; found from
    /// the triangles alone, as a mesh that says nothing of its faces, it is
    /// both, as before.
    #[test]
    fn a_domes_top_is_a_top_and_no_flat() {
        let mesh = synthetic::uv_sphere(10.0, 400, 64);
        let fitted = Body::with_faces(mesh.clone(), vec![0; mesh.len()], 1).unwrap();
        let sphere = FaceSurface::Sphere {
            center: DVec3::ZERO,
            radius: 10.0,
            facing: Facing::Away,
        };
        let exact = synthetic::exact_from_fit(fitted, |_, _| Some(sphere), |_| None).unwrap();
        let alone = flat_heights_said(&mesh, |_| Flatness::Planar, 0.01, false);
        assert!(alone.iter().any(|z| (z - 10.0).abs() < 0.01), "{alone:?}");
        let curved = Body::derived(mesh.clone());
        for body in [&exact, &curved] {
            let faces = PartFaces::new([(body, DAffine3::IDENTITY)]);
            let said = |t| faces.flatness(t);
            assert_eq!(flat_heights_said(&mesh, said, 0.01, false), [0.0; 0]);
            assert_eq!(flat_heights_said(&mesh, said, 0.01, true), alone);
        }
    }
}
