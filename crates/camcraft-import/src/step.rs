//! STEP import, through SolidCraft's kernel, solidcore.
//!
//! The kernel reads the B-rep, converts it to millimetres and meshes it. None of
//! that is taken on trust, because a STEP importer fails in ways that look fine:
//! a face that did not transfer is a hole the cutter drops into, a face filled
//! straight across a notch is a cut where the part should stand, and a unit read
//! wrongly is a part 25.4 times the wrong size. So the mesh is checked against
//! the file it came from, in two ways.
//!
//! First, camcraft's own measures of each face, made whichever kernel meshed it
//! ([`crate::measure`]), against the file's geometry as the kernel evaluates it:
//!
//! - **Every curved face lies on its surface.** Every triangle's middle and the
//!   middle of every side must lie within the tolerance of the file's surface for
//!   the face, whatever it is: a cylinder, a B-spline, a revolution.
//! - **Every face meets its edges.** The face's rim must lie within the
//!   tolerance of the file's edges round it, and every edge within the tolerance
//!   of the rim: a face filled across a notch leaves an edge with no rim near it.
//!
//! Then the checks against facts read from the file's text independently of the
//! kernel (see [`step_check::part21`]), which are [`step_check`]'s, kept free of
//! camcraft so any importer can use them:
//!
//! - **Every face arrives, with triangles.** The file's face count against the
//!   kernel's, and then every face the kernel gave must have at least one triangle.
//!   The kernel refuses a face it cannot mesh, but a kernel that hands one back
//!   empty would pass the count.
//! - **Nothing lands outside the file's own geometry.** A NURBS surface lies within
//!   the convex hull of its control points, and a circle within its radius of its
//!   centre, so the mesh must fit inside the bounding box of every point in the file,
//!   grown by the largest radius. This is what caught `truck-stepio` putting a
//!   surface 9.5 times outside its hull; see `docs/decisions/0001-step-backend.md`.
//! - **The mesh reaches every vertex.** B-rep vertices lie on the part, so the mesh
//!   must extend at least as far as they do. This is the check that catches a unit
//!   error which makes the part too *small*, which the hull check alone cannot: a
//!   shrunken part still sits inside the hull.
//! - **Every face lies on a surface of the file.** A face on a plane, cylinder,
//!   cone, sphere or torus, as the file's text states them, must lie within four
//!   times the tolerance of it, and every such face of the file must have some of
//!   the mesh on it. This sees a surface the kernel misread, which the measures
//!   above, made on the kernel's reading, cannot.
//!
//! The checks against the text are made where the file's assembly puts each
//! component ([`step_check::part21`] follows its placements). Only geometry placed
//! in a way that cannot be followed, such as a mapped item, leaves them reported as
//! skipped rather than passed.
//!
//! Another kernel's mesh can be put through the text's checks with
//! [`load_step_with`].
//!
//! # Faces
//!
//! Every triangle keeps the B-rep face it was meshed from, numbered in the order
//! the file lists each body's faces, so the result is a [`Body`] whose faces are
//! the file's own. That order depends only on the file, not on the mesh, so a face
//! keeps its number when the tolerance changes.
//!
//! Each face also keeps the surface the kernel reads for it, and each edge the
//! curves the kernel reads for it ([`camcraft_geom::topology::exact`]), beside
//! the shapes fitted to the triangles. A mesh from another kernel, through
//! [`load_step_with`], has the fit alone.
//!
//! # Bodies
//!
//! A file may hold several bodies: the parts of a thing drawn together, as it
//! is put together. A body is a solid, or a shell of a surface model, where
//! the file's product tree places it; a part the tree places twice is two
//! bodies. They are in the order the file is meshed in, each part of the tree
//! in turn and then whatever it does not reach, so the whole file's faces are
//! the first body's, then the second's, and so on ([`StepBody`]).
//! [`step_bodies`] lists them without meshing, and [`read_step_body`] reads
//! one: the whole file is meshed and checked against its text as ever, since
//! the checks hold the mesh to the whole file, and the body's faces are kept,
//! where the file puts them, numbered from nought in the file's order.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::path::Path;

use camcraft_geom::mesh::MeshError;
use camcraft_geom::topology::{Body, TopologyError};
use glam::DVec3;
use rayon::prelude::*;
use solidcore_record::brep::{self, Surface};
use solidcore_step::assembly::Solid;
use step_check::Problem;
use step_check::part21::{self, LengthUnit, Part21Error};
pub use step_check::{FileCheck, KernelMesh};

use crate::exact::{self, Brep, Matching, attach};
use crate::face::FaceMesh;
use crate::measure::{Measure, OnSurface, edge_deviation, stand_off};
use crate::solid::{self, KERNEL, Meshed, Piece};
use crate::weld::Welder;

/// The kernel's chord, as a part of the tolerance asked for. The chord bounds
/// how far the kernel aims to keep its triangles and edges from the surfaces and
/// curves, but a face's triangles can stand further off a doubly curved surface
/// than a mesher aims for: step-conformance measured a kernel up to 3.1 times its
/// chord off the freeform panel's exact shape. Meshed at a third, every face is
/// then measured against the tolerance itself ([`crate::measure`]). See
/// `docs/decisions/0001-step-backend.md`.
const CHORD_PER_TOLERANCE: f64 = 1.0 / 3.0;

/// A STEP file that could not be turned into a trustworthy mesh.
#[derive(Debug, thiserror::Error)]
pub enum StepError {
    /// The file could not be read.
    #[error("cannot read {path}: {source}")]
    Io {
        /// Which file.
        path: String,
        /// Why.
        source: std::io::Error,
    },
    /// The file's text could not be understood well enough to check the result.
    #[error("{path}: {source}")]
    Text {
        /// Which file.
        path: String,
        /// Why.
        source: Part21Error,
    },
    /// The kernel could not read the file.
    #[error("{path}: {kernel} could not read it ({detail})")]
    Kernel {
        /// Which file.
        path: String,
        /// Which kernel.
        kernel: &'static str,
        /// What the kernel said.
        detail: String,
    },
    /// The mesh does not match the file it came from.
    #[error("{path}: {source}")]
    Check {
        /// Which file.
        path: String,
        /// How it does not match.
        source: Problem,
    },
    /// The mesh was not usable.
    #[error("{path} is not a usable mesh: {source}")]
    Mesh {
        /// Which file.
        path: String,
        /// Why.
        source: MeshError,
    },
    /// The triangles could not be matched to the faces they came from.
    #[error("{path}: the triangles do not match the file's faces: {detail}")]
    Faces {
        /// Which file.
        path: String,
        /// What did not match.
        detail: String,
    },
    /// A solid's mesh does not close: a side of a triangle no other triangle
    /// shares, or one that more than two share, where a tool could drop
    /// through the part or the part has no one inside.
    #[error("{path}: the mesh of face {face} does not close: {detail}")]
    Open {
        /// Which file.
        path: String,
        /// The face, in the file's order.
        face: usize,
        /// Where, and how.
        detail: String,
    },
    /// Nothing was left to machine.
    #[error("{path} produced no triangles")]
    Empty {
        /// Which file.
        path: String,
    },
    /// The file's own edges round a face lie further off its surface than the
    /// tolerance asked for, though within the accuracy the file states for its
    /// geometry: a modeller fits each face and each edge separately, to that
    /// accuracy, so the file cannot be meshed finer than it.
    #[error(
        "{path}: the file's own edges round face {face} lie {edges:.4} mm off its surface, \
         more than the {tolerance} mm asked for. The file states its geometry only to \
         {accuracy:.4} mm, so it cannot be meshed that finely"
    )]
    FinerThanFile {
        /// Which file.
        path: String,
        /// The face, in the file's order.
        face: usize,
        /// How far the file's edges round it lie off its surface, in millimetres.
        edges: f64,
        /// The accuracy the file states, in millimetres.
        accuracy: f64,
        /// The tessellation tolerance asked for, in millimetres.
        tolerance: f64,
    },
    /// The kernel stopped short of the tolerance asked for on a face, at a limit
    /// of its own on how many points it gives one face, and the face lies
    /// further off its surface than the tolerance: the file reads only at a
    /// coarser one.
    #[error(
        "{path}: {kernel} could mesh face {face} only to {off:.4} mm of its surface, \
         more than the {tolerance} mm asked for: it stops at its own limit on the \
         points one face may have, so the file reads only at a coarser tolerance"
    )]
    KernelLimit {
        /// Which file.
        path: String,
        /// Which kernel.
        kernel: &'static str,
        /// The face, in the file's order.
        face: usize,
        /// How far off its surface the face's triangles lie, as measured, in
        /// millimetres.
        off: f64,
        /// The tessellation tolerance asked for, in millimetres.
        tolerance: f64,
    },
    /// The requested tessellation tolerance was not usable.
    #[error("tessellation tolerance must be finite and greater than zero, got {0}")]
    BadTolerance(f64),
    /// A body was asked for that the file does not have.
    #[error(
        "{path} holds {count} bod{}, so it has no body {}",
        if *count == 1 { "y" } else { "ies" },
        index + 1
    )]
    NoSuchBody {
        /// Which file.
        path: String,
        /// The body asked for, counted from nought.
        index: usize,
        /// How many bodies the file holds.
        count: usize,
    },
}

/// One body of a STEP file: a solid, or a shell of a surface model, where the
/// file's product tree places it. See the module's *Bodies*.
#[derive(Debug, Clone, PartialEq)]
pub struct StepBody {
    /// Its name in the file, where it has one: the solid's or shell's own,
    /// or else, where it is all a product holds, the product's.
    pub name: Option<String>,
    /// How many faces it has.
    pub faces: usize,
    /// The corner of its box of least X, Y and Z, millimetres, where the file
    /// puts it.
    pub min: DVec3,
    /// The corner of its box of most X, Y and Z.
    pub max: DVec3,
}

/// What loading found, beyond the mesh itself.
#[derive(Debug, Clone)]
pub struct StepReport {
    /// The length unit the file declared.
    pub unit: LengthUnit,
    /// Faces the file defines; for one body of it, the body's.
    pub faces: u64,
    /// The file's bodies, in order, each with its box as meshed. Empty from
    /// another kernel ([`load_step_with`]), which says nothing of bodies.
    pub bodies: Vec<StepBody>,
    /// Triangles the kernel produced.
    pub triangles: u64,
    /// Triangles dropped because corners coincided.
    pub degenerate: u64,
    /// Vertices after welding.
    pub vertices: u64,
    /// The tessellation tolerance used, in millimetres.
    pub tolerance: f64,
    /// Whether the geometric checks ran.
    pub check: FileCheck,
}

/// Read a STEP file and tessellate it to within `tolerance` millimetres, keeping
/// the face each triangle came from.
///
/// The tolerance is the largest distance between a triangle and the true surface.
/// It is error the simulator cannot see, because the simulator checks against this
/// mesh, so it should be a small part of the machining tolerance.
///
/// A face refused because the file's own edges round it lie off its surface, by
/// more than `tolerance` but within the accuracy the file states, is refused as
/// [`StepError::FinerThanFile`]: no mesher can do better than the file.
pub fn load_step(path: impl AsRef<Path>, tolerance: f64) -> Result<(Body, StepReport), StepError> {
    let (name, bytes) = read(path.as_ref(), tolerance)?;
    read_step(&name, &bytes, tolerance)
}

/// [`load_step`] of a file already read: `bytes` are what it holds, `name`
/// what it is called in a message. So a caller that wants the bytes too, as
/// the fingerprint of what was loaded does, reads the file once.
pub fn read_step(
    name: &str,
    bytes: &[u8],
    tolerance: f64,
) -> Result<(Body, StepReport), StepError> {
    read_step_body(name, bytes, tolerance, None)
}

/// [`read_step`] of one body of the file, `body`, counted from nought in the
/// file's order of bodies, or of the whole file for `None`.
///
/// The whole file is meshed and checked as [`read_step`] checks it, and the
/// body's faces are kept as they are there: where the file puts them, and
/// numbered from nought in the file's order, so the whole file's faces are its
/// bodies' in turn. A body the file does not have is
/// [`StepError::NoSuchBody`].
pub fn read_step_body(
    name: &str,
    bytes: &[u8],
    tolerance: f64,
    body: Option<usize>,
) -> Result<(Body, StepReport), StepError> {
    read_step_matched(name, bytes, tolerance, body).map(|(body, report, _)| (body, report))
}

/// The bodies of the STEP file at `path`, in order, each with its box where
/// the file puts it, found from the file's exact shapes without meshing it.
pub fn step_bodies(path: impl AsRef<Path>) -> Result<Vec<StepBody>, StepError> {
    let name = path.as_ref().display().to_string();
    let bytes = std::fs::read(path.as_ref()).map_err(|source| StepError::Io {
        path: name.clone(),
        source,
    })?;
    read_step_bodies(&name, &bytes)
}

/// [`step_bodies`] of a file already read, as [`read_step`] is.
pub fn read_step_bodies(name: &str, bytes: &[u8]) -> Result<Vec<StepBody>, StepError> {
    let kernel = |detail: String| StepError::Kernel {
        path: name.to_string(),
        kernel: KERNEL,
        detail,
    };
    let text = String::from_utf8_lossy(bytes);
    let read = solid::read(&text).map_err(kernel)?;
    read.bodies
        .iter()
        .map(|piece| {
            let solid = read
                .solids
                .get(piece.solid)
                .ok_or_else(|| kernel("a body was lost".into()))?;
            let (min, max) = solid::bounds(solid, piece.place).map_err(kernel)?;
            Ok(StepBody {
                name: piece.name.clone(),
                faces: piece.faces.len(),
                min,
                max,
            })
        })
        .collect()
}

/// The file at `path`, read whole, with its name for a message; a tolerance
/// that cannot be used is refused before it is read.
fn read(path: &Path, tolerance: f64) -> Result<(String, Vec<u8>), StepError> {
    usable(tolerance)?;
    let name = path.display().to_string();
    let bytes = std::fs::read(path).map_err(|source| StepError::Io {
        path: name.clone(),
        source,
    })?;
    Ok((name, bytes))
}

/// `tolerance`, refused unless it is finite and above nought.
fn usable(tolerance: f64) -> Result<(), StepError> {
    if tolerance.is_finite() && tolerance > 0.0 {
        Ok(())
    } else {
        Err(StepError::BadTolerance(tolerance))
    }
}

/// [`load_step`], saying how the topology's edges were matched to the file's.
#[cfg(test)]
pub(crate) fn load_step_matched(
    path: impl AsRef<Path>,
    tolerance: f64,
) -> Result<(Body, StepReport, Matching), StepError> {
    let (name, bytes) = read(path.as_ref(), tolerance)?;
    read_step_matched(&name, &bytes, tolerance, None)
}

/// [`read_step_body`], saying how the topology's edges were matched to the
/// file's.
fn read_step_matched(
    name: &str,
    bytes: &[u8],
    tolerance: f64,
    body: Option<usize>,
) -> Result<(Body, StepReport, Matching), StepError> {
    let mut special = None;
    let mut meshed = None;
    let result = checked(name, bytes, tolerance, KERNEL, |text, facts| {
        mesh(text, tolerance)
            .map(|(soup, shapes, pieces)| {
                meshed = Some((shapes, pieces));
                soup
            })
            .map_err(|refusal| {
                special = Special::of(&refusal, facts.accuracy, tolerance);
                refusal.to_string()
            })
    });
    let (soup, mut report, brep, pieces) = match (result, special, meshed) {
        (Err(StepError::Kernel { path, .. }), Some(special), _) => {
            return Err(special.error(path, tolerance));
        }
        (Ok((soup, report)), _, Some((brep, pieces))) => (soup, report, brep, pieces),
        (Ok(_), _, None) => {
            return Err(StepError::Faces {
                path: name.to_string(),
                detail: format!("{KERNEL} gave triangles but no faces"),
            });
        }
        (Err(e), _, _) => return Err(e),
    };
    report.bodies = pieces.iter().map(|p| listed(&soup, p)).collect();
    // Each face's body where it is a solid, which must close.
    let mut closing = Closing {
        body: pieces
            .iter()
            .enumerate()
            .flat_map(|(b, p)| std::iter::repeat_n((!p.sheet).then_some(b), p.faces.len()))
            .collect(),
        first: 0,
    };
    let (soup, brep) = match body {
        None => (soup, brep),
        Some(index) => {
            let Some(piece) = pieces.get(index) else {
                return Err(StepError::NoSuchBody {
                    path: name.to_string(),
                    index,
                    count: pieces.len(),
                });
            };
            report.faces = piece.faces.len() as u64;
            closing.body = vec![(!piece.sheet).then_some(0); piece.faces.len()];
            closing.first = piece.faces.start;
            (only(&soup, &piece.faces), brep.only(&piece.faces))
        }
    };
    let (body, report) = welded(name, &soup, report, Some(&closing))?;
    let (body, matching) = attach(body, &brep).map_err(|e| StepError::Faces {
        path: name.to_string(),
        detail: e.to_string(),
    })?;
    Ok((body, report, matching))
}

/// Why a face lying off its surface is no failing of the kernel's reading of
/// the file, but of asking for a finer mesh than can be had.
#[derive(Debug, Clone, Copy)]
enum Special {
    /// The file's own edges round the face lie off its surface by more than
    /// the tolerance, within the accuracy the file states: no mesh can do
    /// better than the file. See [`StepError::FinerThanFile`].
    FinerThanFile {
        face: usize,
        edges: f64,
        accuracy: f64,
    },
    /// The kernel stopped short of the tolerance on the face at a limit of its
    /// own. See [`StepError::KernelLimit`].
    KernelLimit { face: usize, off: f64 },
}

impl Special {
    /// What `refusal` is, for a file that states its geometry to `accuracy`
    /// meshed to `tolerance`, if it is either.
    fn of(refusal: &Refusal, accuracy: Option<f64>, tolerance: f64) -> Option<Self> {
        let Refusal::OffSurface {
            face,
            off,
            edges,
            capped,
            ..
        } = *refusal
        else {
            return None;
        };
        match accuracy {
            Some(accuracy) if edges > tolerance && edges <= accuracy => Some(Self::FinerThanFile {
                face,
                edges,
                accuracy,
            }),
            // Where the file's own edges stand off, no mesh would do: the
            // file is at fault, whatever the kernel stopped at.
            _ => (capped && edges <= tolerance).then_some(Self::KernelLimit { face, off }),
        }
    }

    /// The error it is, for the file at `path`.
    fn error(self, path: String, tolerance: f64) -> StepError {
        match self {
            Self::FinerThanFile {
                face,
                edges,
                accuracy,
            } => StepError::FinerThanFile {
                path,
                face,
                edges,
                accuracy,
                tolerance,
            },
            Self::KernelLimit { face, off } => StepError::KernelLimit {
                path,
                kernel: KERNEL,
                face,
                off,
                tolerance,
            },
        }
    }
}

/// `piece` as a body of the file, its box that of its triangles in `soup`.
fn listed(soup: &KernelMesh, piece: &Piece) -> StepBody {
    let triangles = |faces: Range<usize>| -> usize {
        soup.face_triangles
            .iter()
            .skip(faces.start)
            .take(faces.len())
            .sum()
    };
    let before = triangles(0..piece.faces.start);
    let (min, max) = soup
        .indices
        .iter()
        .skip(before * 3)
        .take(triangles(piece.faces.clone()) * 3)
        .filter_map(|&i| soup.vertices.get(i))
        .fold(
            (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
            |(lo, hi), &p| (lo.min(p), hi.max(p)),
        );
    StepBody {
        name: piece.name.clone(),
        faces: piece.faces.len(),
        min,
        max,
    }
}

/// `soup`'s faces `faces` alone: their triangles, numbered from nought in the
/// same order. Its points are all kept; those of other faces are named by no
/// triangle, and the weld takes only those named.
fn only(soup: &KernelMesh, faces: &Range<usize>) -> KernelMesh {
    let before: usize = soup.face_triangles.iter().take(faces.start).sum();
    let face_triangles: Vec<usize> = soup
        .face_triangles
        .iter()
        .skip(faces.start)
        .take(faces.len())
        .copied()
        .collect();
    let count: usize = face_triangles.iter().sum();
    KernelMesh {
        vertices: soup.vertices.clone(),
        indices: soup
            .indices
            .iter()
            .skip(before * 3)
            .take(count * 3)
            .copied()
            .collect(),
        face_triangles,
    }
}

/// Why [`mesh`] refused, kept apart so that [`load_step`] can tell a file that
/// cannot be meshed as finely as asked from a kernel that did not.
#[derive(Debug)]
pub(crate) enum Refusal {
    /// A face lies further off its surface than the tolerance.
    OffSurface {
        /// The face, in the file's order.
        face: usize,
        /// How far off it lies, in millimetres.
        off: f64,
        /// How far the file's own edges round it lie off it, in millimetres.
        edges: f64,
        /// Whether the kernel says it stopped short of the tolerance on the
        /// face at a limit of its own.
        capped: bool,
        /// The tolerance, in millimetres.
        tolerance: f64,
    },
    /// A face's mesh strays further from its edges than the tolerance.
    OffEdges {
        /// The face, in the file's order.
        face: usize,
        /// How far it strays, in millimetres.
        by: f64,
        /// The tolerance, in millimetres.
        tolerance: f64,
    },
    /// Anything else, as the kernel or the measuring said it.
    Other(String),
}

impl From<String> for Refusal {
    fn from(reason: String) -> Self {
        Self::Other(reason)
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OffSurface {
                face,
                off,
                edges,
                tolerance,
                ..
            } => {
                write!(
                    f,
                    "face {face} lies {off:.4} mm off its surface, more than {tolerance} mm"
                )?;
                if edges > tolerance {
                    write!(
                        f,
                        ", and the file's own edges round it lie {edges:.4} mm off it"
                    )?;
                }
                Ok(())
            }
            Self::OffEdges {
                face,
                by,
                tolerance,
            } => write!(
                f,
                "the mesh of face {face} strays {by:.4} mm from the face's own edges, \
                 more than {tolerance} mm"
            ),
            Self::Other(reason) => f.write_str(reason),
        }
    }
}

/// Read a STEP file's `text` with SolidCraft's kernel and mesh it to within
/// `tolerance` millimetres, face by face in the file's order, for
/// [`load_step_with`].
///
/// The kernel converts the file to millimetres as it reads it, and places every
/// part of an assembly where the file's product tree puts it. The faces either
/// side of a B-rep edge are drawn to the same points along it, which the weld
/// relies on. A face the kernel will not mesh is refused with its reason, since
/// a face missing is a hole; and every face is measured against the file's
/// surface and edges for it ([`crate::measure`]) and refused if it strays
/// further than `tolerance`, since that is error the simulator cannot see.
pub fn solidcore(text: &str, tolerance: f64) -> Result<KernelMesh, String> {
    mesh(text, tolerance)
        .map(|(soup, ..)| soup)
        .map_err(|refusal| refusal.to_string())
}

/// [`solidcore()`], saying why it refused, with the exact shapes of the faces
/// and the file's bodies.
fn mesh(text: &str, tolerance: f64) -> Result<(KernelMesh, Brep, Vec<Piece>), Refusal> {
    let read = solid::read(text)?;
    let mut out = KernelMesh::default();
    let mut brep = Brep::new(tolerance);
    let mut faces_from = Vec::new();
    let mut planes = Vec::new();
    // Each solid meshed and measured once, where the file states it, however
    // many times the product tree places it.
    let mut meshed: Vec<Option<Meshed>> = read.solids.iter().map(|_| None).collect();
    for piece in &read.bodies {
        let (Some(solid), Some(slot)) = (read.solids.get(piece.solid), meshed.get_mut(piece.solid))
        else {
            continue;
        };
        if slot.is_none() {
            *slot = Some(measured(solid, tolerance, piece.faces.start)?);
        }
        let Some(m) = slot.as_ref() else {
            continue;
        };
        let place = piece.place;
        // A placement that mirrors the part turns its triangles inside out.
        let mirrors = place.matrix3.determinant() < 0.0;
        let edges: Vec<Option<usize>> = solid
            .brep
            .edges
            .iter()
            .zip(&m.edges)
            .map(|(edge, drawn)| {
                let drawn = drawn.as_ref()?;
                brep.add_edge(
                    exact::curve_of(edge, place),
                    drawn.iter().map(|&p| place.transform_point3(p)).collect(),
                )
            })
            .collect();
        let forward = solid::forward(&solid.brep);
        for (f, (face, mesh)) in solid.brep.faces.iter().zip(&m.faces).enumerate() {
            let base = out.vertices.len();
            out.vertices
                .extend(mesh.positions.iter().map(|&p| place.transform_point3(p)));
            out.indices
                .extend(mesh.triangles.iter().flat_map(|&[a, b, c]| {
                    let t = if mirrors { [a, c, b] } else { [a, b, c] };
                    t.map(|i| base + i as usize)
                }));
            out.face_triangles.push(mesh.triangles.len());
            faces_from.push(base);
            planes.push(matches!(
                face.surface,
                Surface::Plane { .. } | Surface::PlaneThrough { .. }
            ));
            let forward = forward.get(f).copied().unwrap_or(true);
            let bounding = solid::edges_of(face)
                .into_iter()
                .filter(|&(_, seam)| !seam)
                .filter_map(|(e, _)| edges.get(e).copied().flatten())
                .collect();
            brep.add_face(exact::surface_of(face, forward, mesh, place), bounding);
        }
    }
    snap_shared_points(&mut out.vertices, &faces_from, &planes);
    Ok((out, brep, read.bodies))
}

/// `solid` meshed by the kernel to within `tolerance` millimetres, every face
/// measured against the file's surface and edges for it, its faces numbered in
/// the file from `first`; a face that strays further than `tolerance` is
/// refused. A cylinder or cone is meshed again from its rim alone where that
/// keeps to the tolerance ([`crate::ruled`]).
fn measured(solid: &Solid, tolerance: f64, first: usize) -> Result<Meshed, Refusal> {
    let Meshed {
        faces,
        edges,
        capped,
    } = solid::mesh(solid, tolerance * CHORD_PER_TOLERANCE, tolerance, first)?;
    // Each face on its own, many at once; the first refusal in the file's
    // order is the one given, whichever face was measured first.
    let measured: Vec<Result<FaceMesh, Refusal>> = solid
        .brep
        .faces
        .par_iter()
        .zip(faces)
        .enumerate()
        .map(|(f, (face, mesh))| {
            let on = Measuring {
                number: first + f,
                tolerance,
                capped: capped.contains_key(&f),
                edges: &edges,
            };
            on.face(face, mesh)
        })
        .collect();
    Ok(Meshed {
        faces: measured.into_iter().collect::<Result<_, _>>()?,
        edges,
        capped,
    })
}

/// What [`measured`] measures one face with.
struct Measuring<'a> {
    /// The face's number in the file.
    number: usize,
    /// The tolerance, in millimetres.
    tolerance: f64,
    /// Whether the kernel says it stopped short of the tolerance on the face
    /// at a limit of its own.
    capped: bool,
    /// The solid's edges, drawn.
    edges: &'a [Option<Vec<DVec3>>],
}

impl Measuring<'_> {
    /// `mesh` of `face`, measured: in fewer triangles where it is a cylinder
    /// or cone and they hold to the tolerance, or refused.
    fn face(&self, face: &brep::Face, mut mesh: FaceMesh) -> Result<FaceMesh, Refusal> {
        let (number, tolerance) = (self.number, self.tolerance);
        let unmeasured =
            |e: String| Refusal::Other(format!("face {number} could not be measured: {e}"));
        if let Some((origin, normal)) = solid::plane(&face.surface) {
            mesh = self.on_plane(mesh, origin, normal)?;
        } else {
            // A surface with no parameters of its own is its NURBS form.
            let own = match (&face.surface, &face.nurbs) {
                (
                    Surface::BallPatch { .. } | Surface::Blend { .. } | Surface::Sweep { .. },
                    Some(n),
                ) => n,
                (s, _) => s,
            };
            let surface = OnSurface::new(own).map_err(unmeasured)?;
            let off = |mesh: &FaceMesh| {
                stand_off(&surface, mesh, tolerance, Measure::Triangles).map_err(unmeasured)
            };
            // A ruled face in fewer triangles, where they hold to the surface.
            let fewer = match &face.surface {
                Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } => {
                    let (origin, x, y) = (
                        DVec3::from_array(frame.origin),
                        DVec3::from_array(frame.x_axis),
                        DVec3::from_array(frame.y_axis),
                    );
                    crate::ruled::unrolled(&mesh, origin, x.cross(y).normalize())
                        .and_then(|flat| crate::ruled::from_boundary(&flat))
                        .map(|triangles| FaceMesh {
                            triangles,
                            ..mesh.clone()
                        })
                }
                _ => None,
            };
            let worst = match fewer {
                Some(fewer) => match off(&fewer)? {
                    within if within <= tolerance => {
                        mesh = fewer;
                        within
                    }
                    _ => off(&mesh)?,
                },
                None => off(&mesh)?,
            };
            if worst > tolerance {
                // Whether the file's own edges stand off too, which no mesh can mend.
                let edges =
                    stand_off(&surface, &mesh, tolerance, Measure::Rim).map_err(unmeasured)?;
                return Err(Refusal::OffSurface {
                    face: number,
                    off: worst,
                    edges,
                    capped: self.capped,
                    tolerance,
                });
            }
        }
        let mut lines = Vec::new();
        let mut seams = Vec::new();
        for (e, seam) in solid::edges_of(face) {
            let line = self
                .edges
                .get(e)
                .and_then(Option::as_deref)
                .ok_or_else(|| unmeasured(format!("its edge {e} could not be drawn")))?;
            lines.push(line);
            seams.push(seam);
        }
        let by = edge_deviation(&mesh, &lines, &seams, tolerance).map_err(unmeasured)?;
        if by > tolerance {
            return Err(Refusal::OffEdges {
                face: number,
                by,
                tolerance,
            });
        }
        Ok(mesh)
    }

    /// `mesh` of a face on the plane through `origin` square to `normal` (a
    /// unit vector), every point measured against the plane, refused if any
    /// lies further off than the tolerance, and then each point within
    /// [`SAME_POINT`] of the plane put onto it. A plane's triangles are flat,
    /// so its points are as far off as any part of them.
    ///
    /// The planner works a plane's points out to rounding, a few 1e-15 mm off
    /// it, and a point of a level plane put back onto it has exactly the
    /// plane's height. That matters beyond tidiness: an operation that slices
    /// the part at a flat's height, as contour does at a pocket's floor, finds
    /// crossings wherever the floor's points lie a rounding above or below it,
    /// and drew a ring wandering over a pocket's floor of `ops_block` before
    /// this. A point further off, on a rim the file draws off its plane, stays
    /// where the kernel put it, on the rim.
    fn on_plane(
        &self,
        mut mesh: FaceMesh,
        origin: DVec3,
        normal: DVec3,
    ) -> Result<FaceMesh, Refusal> {
        let (number, tolerance) = (self.number, self.tolerance);
        let off = |p: DVec3| (p - origin).dot(normal);
        let mut worst: f64 = 0.0;
        for &p in &mesh.positions {
            let d = off(p).abs();
            if !d.is_finite() {
                return Err(Refusal::Other(format!(
                    "face {number} could not be measured: its point ({:.4}, {:.4}, {:.4}) \
                     measures as no number",
                    p.x, p.y, p.z
                )));
            }
            worst = worst.max(d);
        }
        if worst > tolerance {
            // How far the rim's points, which lie on the file's edges, stand off.
            let edges = crate::measure::rim_sides(&mesh)
                .into_iter()
                .flat_map(|(a, b)| [a, b])
                .filter_map(|i| mesh.positions.get(i as usize))
                .map(|&p| off(p).abs())
                .fold(0.0, f64::max);
            return Err(Refusal::OffSurface {
                face: number,
                off: worst,
                edges,
                capped: self.capped,
                tolerance,
            });
        }
        for p in &mut mesh.positions {
            let d = off(*p);
            if d.abs() <= SAME_POINT {
                *p -= normal * d;
            }
        }
        Ok(mesh)
    }
}

/// How far apart two faces' copies of one point can be, in millimetres, and still
/// be taken for the same point. See [`snap_shared_points`].
pub(crate) const SAME_POINT: f64 = 1e-9;

/// Give the faces' copies of a point they share the very same coordinates.
///
/// The weld joins faces only where their points are bit-for-bit equal, and a
/// kernel may work out a B-rep vertex once for each face it bounds: ogeom, the
/// kernel camcraft read STEP with before, put one face's corners on `sled_base`
/// 1e-14 mm from its neighbours', and SolidCraft's kernel works a point of an
/// edge out on each face's surface, a rounding apart. So a point within
/// [`SAME_POINT`] of a point of a face taken before it takes that point's
/// coordinates. The finest tolerance camcraft meshes to is millions of times
/// that, so no two points of the part that are really distinct are joined;
/// points within one face are left as the kernel gave them.
///
/// The faces `first` says are taken first, in order, then the rest: a plane's
/// points lie on it exactly (`Measuring::on_plane`), and its neighbours'
/// copies of its rim take them, so that a level face's points all have its
/// very height.
///
/// `faces_from` is the index of each face's first vertex, in order.
fn snap_shared_points(vertices: &mut [DVec3], faces_from: &[usize], first: &[bool]) {
    let cell = |p: DVec3| (p / SAME_POINT).floor().as_i64vec3().to_array();
    let mut seen: BTreeMap<[i64; 3], Vec<(DVec3, usize)>> = BTreeMap::new();
    let count = vertices.len();
    let span = |face: usize| {
        let from = faces_from.get(face).copied().unwrap_or(count);
        let to = faces_from.get(face + 1).copied().unwrap_or(count);
        from..to.max(from)
    };
    let early = |face: usize| first.get(face).copied().unwrap_or(false);
    let order = (0..faces_from.len())
        .filter(|&f| early(f))
        .chain((0..faces_from.len()).filter(|&f| !early(f)));
    for face in order {
        for v in vertices.get_mut(span(face)).unwrap_or_default() {
            let [x, y, z] = cell(*v);
            let earlier = (-1..=1)
                .flat_map(|dx| {
                    (-1..=1).flat_map(move |dy| (-1..=1).map(move |dz| [x + dx, y + dy, z + dz]))
                })
                .filter_map(|key| seen.get(&key))
                .flatten()
                .find(|&&(p, f)| f != face && p.distance(*v) <= SAME_POINT);
            match earlier {
                Some(&(p, _)) => *v = p,
                None => seen.entry([x, y, z]).or_default().push((*v, face)),
            }
        }
    }
}

/// [`load_step`] with the kernel's half supplied: `kernel` reads the file's
/// text and tessellates it to within `tolerance` millimetres, given what the
/// file says independently (its unit, for a kernel that ignores units). The result
/// faces the same checks against the file's text as SolidCraft's kernel's does, and
/// comes back as camcraft uses it.
pub fn load_step_with(
    path: impl AsRef<Path>,
    tolerance: f64,
    kernel_name: &'static str,
    kernel: impl FnOnce(&str, &part21::StepFacts) -> Result<KernelMesh, String>,
) -> Result<(Body, StepReport), StepError> {
    let (name, bytes) = read(path.as_ref(), tolerance)?;
    read_step_with(&name, &bytes, tolerance, kernel_name, kernel)
}

/// [`load_step_with`] of a file already read, as [`read_step`] is.
fn read_step_with(
    name: &str,
    bytes: &[u8],
    tolerance: f64,
    kernel_name: &'static str,
    kernel: impl FnOnce(&str, &part21::StepFacts) -> Result<KernelMesh, String>,
) -> Result<(Body, StepReport), StepError> {
    let (soup, report) = checked(name, bytes, tolerance, kernel_name, kernel)?;
    // Another kernel says nothing of which faces are a solid's.
    welded(name, &soup, report, None)
}

/// The kernel's mesh of a file already read, checked against the file's own
/// text, with what was found so far: the first half of [`read_step_with`],
/// before the weld.
fn checked(
    name: &str,
    bytes: &[u8],
    tolerance: f64,
    kernel_name: &'static str,
    kernel: impl FnOnce(&str, &part21::StepFacts) -> Result<KernelMesh, String>,
) -> Result<(KernelMesh, StepReport), StepError> {
    usable(tolerance)?;
    let name = name.to_string();
    // STEP is ASCII by the standard; anything else is in strings, which are only
    // ever skipped here.
    let text = String::from_utf8_lossy(bytes);
    let facts = part21::facts(&text).map_err(|source| StepError::Text {
        path: name.clone(),
        source,
    })?;

    let soup = kernel(&text, &facts).map_err(|detail| StepError::Kernel {
        path: name.clone(),
        kernel: kernel_name,
        detail,
    })?;
    let check = step_check::check(&facts, &soup, tolerance).map_err(|source| StepError::Check {
        path: name.clone(),
        source,
    })?;
    Ok((
        soup,
        StepReport {
            unit: facts.unit,
            faces: facts.faces,
            bodies: Vec::new(),
            triangles: 0,
            degenerate: 0,
            vertices: 0,
            tolerance,
            check,
        },
    ))
}

/// `soup`, checked, welded into one body, with what the weld counted added to
/// `report`: the second half of [`read_step_with`].
fn welded(
    name: &str,
    soup: &KernelMesh,
    report: StepReport,
    closing: Option<&Closing>,
) -> Result<(Body, StepReport), StepError> {
    let name = name.to_string();
    let Welded {
        body,
        triangles,
        degenerate,
        vertices,
    } = weld_faces(soup, closing).map_err(|e| match e {
        WeldError::Faces(detail) => StepError::Faces {
            path: name.clone(),
            detail,
        },
        WeldError::Empty => StepError::Empty { path: name.clone() },
        WeldError::Open { face, detail } => StepError::Open {
            path: name.clone(),
            face,
            detail,
        },
        WeldError::Mesh(source) => StepError::Mesh {
            path: name.clone(),
            source,
        },
    })?;
    Ok((
        body,
        StepReport {
            triangles,
            degenerate,
            vertices,
            ..report
        },
    ))
}

/// A kernel's triangles as one body, and what the weld counted. See
/// [`weld_faces`].
struct Welded {
    /// The body, its faces the kernel's.
    body: Body,
    /// Triangles the kernel produced.
    triangles: u64,
    /// Triangles dropped because corners coincided.
    degenerate: u64,
    /// Vertices after welding.
    vertices: u64,
}

/// Why [`weld_faces`] made no body.
#[derive(Debug)]
enum WeldError {
    /// The triangles could not be matched to their faces.
    Faces(String),
    /// No triangle was left.
    Empty,
    /// The welded mesh was not usable.
    Mesh(MeshError),
    /// A solid's mesh does not close.
    Open {
        /// The face, in the file's order.
        face: usize,
        /// Where, and how.
        detail: String,
    },
}

/// Which of a kernel's faces are a solid's, whose mesh must close, and how
/// they are numbered. See [`weld_faces`].
struct Closing {
    /// For each face of the kernel's mesh, in order, the body it is of where
    /// that is a solid; none for a sheet's.
    body: Vec<Option<usize>>,
    /// The file's number of the mesh's first face.
    first: usize,
}

/// Weld a kernel's triangles into one [`Body`] whose faces are the kernel's, in
/// its order: what [`load_step_with`] does once the mesh has passed its file's
/// checks. With `closing`, each solid's mesh is then held to close
/// ([`close`]).
fn weld_faces(soup: &KernelMesh, closing: Option<&Closing>) -> Result<Welded, WeldError> {
    let face_count = u32::try_from(soup.face_triangles.len()).map_err(|_| {
        WeldError::Faces(format!("{} faces is too many", soup.face_triangles.len()))
    })?;
    // The face of each triangle, in the kernel's order.
    let face_of = soup
        .face_triangles
        .iter()
        .zip(0u32..)
        .flat_map(|(&n, face)| std::iter::repeat_n(face, n));

    let mut weld = Welder::default();
    let mut labels = Vec::new();
    let mut triangles = 0;
    for (tri, face) in soup.indices.as_chunks::<3>().0.iter().zip(face_of) {
        triangles += 1;
        let mut corners = [DVec3::NAN; 3];
        for (slot, &i) in corners.iter_mut().zip(tri) {
            if let Some(v) = soup.vertices.get(i) {
                *slot = *v;
            }
        }
        // A triangle the weld drops takes its label with it.
        if weld.push(corners) {
            labels.push(face);
        }
    }
    let degenerate = weld.degenerate;
    let vertices = weld.vertex_count() as u64;
    if weld.triangle_count() == 0 {
        return Err(WeldError::Empty);
    }
    if let Some(closing) = closing {
        close(&weld, &labels, closing)?;
    }
    let mesh = weld.finish().map_err(WeldError::Mesh)?;
    let body = Body::with_faces(mesh, labels, face_count)
        .map_err(|e: TopologyError| WeldError::Faces(e.to_string()))?;
    Ok(Welded {
        body,
        triangles,
        degenerate,
        vertices,
    })
}

/// Hold each solid's welded mesh to close: every side of its triangles shared
/// by exactly two of them, as the weld joins points, so that no tool drops
/// through a gap and the part has an inside. `labels` is each triangle's face.
/// A side only one triangle has, the rim of a hole, or one more than two
/// share, is refused, with its face.
///
/// The faces' meshes are each measured against their edges, and a rim side
/// that leaves the edges is taken there for a mesher's cut along a seam
/// (`measure::edge_deviation`): this is what makes that safe, as such a cut
/// closes in the weld or is refused here.
fn close(weld: &Welder, labels: &[u32], closing: &Closing) -> Result<(), WeldError> {
    // Each side, by body and its two points: how many triangles have it, and
    // the first's face.
    let mut sides: HashMap<(usize, u32, u32), (u32, u32)> = HashMap::new();
    for (tri, &face) in weld.triangles().iter().zip(labels) {
        let Some(&Some(body)) = closing.body.get(face as usize) else {
            continue;
        };
        for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
            sides
                .entry((body, a.min(b), a.max(b)))
                .or_insert((0, face))
                .0 += 1;
        }
    }
    // The first in the file's order, so the same face is named every time.
    let Some((&(_, a, b), &(n, face))) = sides
        .iter()
        .filter(|(_, side)| side.0 != 2)
        .min_by_key(|(key, side)| (side.1, key.0, key.1, key.2))
    else {
        return Ok(());
    };
    let at = |i: u32| {
        let p = weld
            .vertices()
            .get(i as usize)
            .copied()
            .unwrap_or(DVec3::NAN);
        format!("({:.4}, {:.4}, {:.4})", p.x, p.y, p.z)
    };
    let side = format!("the side from {} to {}", at(a), at(b));
    Err(WeldError::Open {
        face: closing.first + face as usize,
        detail: if n == 1 {
            format!("only one triangle has {side}, the edge of a hole")
        } else {
            format!("{n} triangles share {side}")
        },
    })
}

#[cfg(test)]
mod pin;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests {
    use super::*;
    use glam::dvec3;

    const HINGE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/step/hinge_jig.step"
    );

    /// SolidCraft's kernel's mesh of the hinge jig, handed back as another kernel would.
    fn hinge_from_another_kernel() -> KernelMesh {
        let (body, _) = load_step(HINGE, 0.01).unwrap();
        let mesh = body.mesh();
        let mut out = KernelMesh {
            vertices: mesh.vertices().to_vec(),
            ..KernelMesh::default()
        };
        for face in body.topology().faces() {
            out.face_triangles.push(face.triangles.len());
            for &t in &face.triangles {
                out.indices
                    .extend(mesh.triangles()[t as usize].map(|i| i as usize));
            }
        }
        out
    }

    #[test]
    fn another_kernel_faces_the_same_checks() {
        let soup = hinge_from_another_kernel();
        let (_, report) = load_step_with(HINGE, 0.01, "test", |_, _| Ok(soup)).unwrap();
        assert_eq!(report.check, FileCheck::Passed);
    }

    /// Both unit-error directions, against a real part: a mesh 25.4 times too small
    /// falls short of the file's vertices, and one 25.4 times too large leaves the
    /// file's geometry. Neither may pass.
    #[test]
    fn a_mesh_at_the_wrong_scale_is_refused_either_way() {
        let scaled = |k: f64| {
            let mut soup = hinge_from_another_kernel();
            soup.vertices.iter_mut().for_each(|v| *v *= k);
            load_step_with(HINGE, 0.01, "test", |_, _| Ok(soup))
        };
        assert!(matches!(
            scaled(1.0 / 25.4),
            Err(StepError::Check {
                source: Problem::ShortOfVertices { .. },
                ..
            })
        ));
        assert!(matches!(
            scaled(25.4),
            Err(StepError::Check {
                source: Problem::OutsideFile { .. },
                ..
            })
        ));
    }

    /// A kernel that gives up on a face but still counts it is refused, which
    /// the kernel's own refusal makes unnecessary to check otherwise.
    #[test]
    fn a_face_handed_back_empty_is_refused() {
        let mut soup = hinge_from_another_kernel();
        let dropped = soup.face_triangles[3];
        let start: usize = soup.face_triangles[..3].iter().sum();
        soup.indices.drain(start * 3..(start + dropped) * 3);
        soup.face_triangles[3] = 0;
        assert!(matches!(
            load_step_with(HINGE, 0.01, "test", |_, _| Ok(soup)),
            Err(StepError::Check {
                source: Problem::EmptyFace { face: 3 },
                ..
            })
        ));
    }

    #[test]
    fn a_face_left_out_is_refused() {
        let mut soup = hinge_from_another_kernel();
        let last = soup.face_triangles.pop().unwrap();
        soup.indices.truncate(soup.indices.len() - last * 3);
        assert!(matches!(
            load_step_with(HINGE, 0.01, "test", |_, _| Ok(soup)),
            Err(StepError::Check {
                source: Problem::DroppedFaces { .. },
                ..
            })
        ));
    }

    #[test]
    fn a_kernel_that_fails_is_named() {
        let err = load_step_with(HINGE, 0.01, "truck", |_, _| Err("no".into())).unwrap_err();
        assert!(
            err.to_string().contains("truck could not read it (no)"),
            "{err}"
        );
    }

    /// A face off its surface is the file's fault where the file's own edges
    /// stand off it within the accuracy it states, the kernel's limit where the
    /// kernel says it stopped short and the edges do not stand off, and
    /// neither otherwise.
    #[test]
    fn a_refusal_says_whose_it_is() {
        let off = |edges: f64, capped: bool| Refusal::OffSurface {
            face: 3,
            off: 0.015,
            edges,
            capped,
            tolerance: 0.0025,
        };
        let of = |r: &Refusal, accuracy| Special::of(r, accuracy, 0.0025);
        assert!(matches!(
            of(&off(0.006, true), Some(0.01)),
            Some(Special::FinerThanFile { face: 3, .. })
        ));
        assert!(matches!(
            of(&off(0.001, true), Some(0.01)),
            Some(Special::KernelLimit { face: 3, .. })
        ));
        assert!(matches!(
            of(&off(0.001, true), None),
            Some(Special::KernelLimit { face: 3, .. })
        ));
        assert!(of(&off(0.001, false), Some(0.01)).is_none());
        // Edges off further than the file claims: the file is at fault, and
        // nothing excuses it.
        assert!(of(&off(0.02, true), Some(0.01)).is_none());
        assert!(of(&Refusal::Other("no".into()), Some(0.01)).is_none());
    }

    /// One face's copy of a point a hair from another face's takes its coordinates,
    /// the coordinates of the face taken first; points of one face, and points of
    /// two faces further apart, stay as they are.
    #[test]
    fn faces_copies_of_a_point_are_joined() {
        let p = dvec3(1.016, 220.65, 50.8);
        let hair = p + DVec3::X * 1.3e-14;
        let apart = p + DVec3::X * 1e-6;
        // Face 0 is vertices 0 and 1, face 1 is 2 and 3.
        let mut v = vec![p, p + DVec3::Z, hair, apart];
        snap_shared_points(&mut v, &[0, 2], &[]);
        assert_eq!(v, [p, p + DVec3::Z, p, apart]);
        // A face taken first gives its coordinates to the faces before it.
        let mut v = vec![p, p + DVec3::Z, hair, apart];
        snap_shared_points(&mut v, &[0, 2], &[false, true]);
        assert_eq!(v, [hair, p + DVec3::Z, hair, apart]);
        // One face's own points are its own.
        let mut v = vec![p, hair];
        snap_shared_points(&mut v, &[0], &[]);
        assert_eq!(v, [p, hair]);
    }

    const PINS: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/step/lego_3_pins.step"
    );

    /// Each triangle of face `face` of `body`, as its corners' bits, sorted.
    fn triangles_of(body: &Body, face: usize) -> Vec<[[u64; 3]; 3]> {
        let mesh = body.mesh();
        let mut out: Vec<[[u64; 3]; 3]> = body.topology().faces()[face]
            .triangles
            .iter()
            .map(|&t| {
                mesh.triangles()[t as usize]
                    .map(|v| mesh.vertices()[v as usize].to_array().map(f64::to_bits))
            })
            .collect();
        out.sort_unstable();
        out
    }

    /// A file of five solids: listed without meshing, each named as the file
    /// names it, and each read alone is the whole file's faces in its place in
    /// the file's order, triangle for triangle, where the file puts them. A
    /// sixth is refused.
    #[test]
    fn a_files_bodies_together_are_the_whole_file_face_for_face() {
        let bytes = std::fs::read(PINS).unwrap();
        let tolerance = 0.02;
        let (whole, report) = read_step(PINS, &bytes, tolerance).unwrap();
        let listed = read_step_bodies(PINS, &bytes).unwrap();
        let names: Vec<_> = listed.iter().map(|b| b.name.as_deref()).collect();
        assert_eq!(
            names,
            ["Body1", "Body2", "Body3", "Body4", "Body5"].map(Some)
        );
        let faces: Vec<usize> = listed.iter().map(|b| b.faces).collect();
        assert_eq!(faces.iter().sum::<usize>(), whole.topology().faces().len());
        // Loading lists them too, with the boxes of their triangles.
        let meshed: Vec<(Option<&str>, usize)> = report
            .bodies
            .iter()
            .map(|b| (b.name.as_deref(), b.faces))
            .collect();
        let said: Vec<(Option<&str>, usize)> = names.iter().copied().zip(faces).collect();
        assert_eq!(meshed, said);

        let mut first = 0;
        for (i, b) in listed.iter().enumerate() {
            let (part, r) = read_step_body(PINS, &bytes, tolerance, Some(i)).unwrap();
            assert_eq!(r.faces, b.faces as u64);
            assert_eq!(part.topology().faces().len(), b.faces, "body {i}");
            for f in 0..b.faces {
                assert_eq!(
                    triangles_of(&part, f),
                    triangles_of(&whole, first + f),
                    "face {f} of body {i}"
                );
            }
            first += b.faces;
            // The box found from the exact shapes holds the mesh's, to within
            // the tolerance, and the mesh's reaches it.
            let mesh = part.mesh().bounds().unwrap();
            let exact = report.bodies[i].min.min(b.min).distance(b.min)
                + report.bodies[i].max.max(b.max).distance(b.max);
            assert!(exact <= 2.0 * tolerance, "body {i}: {exact}");
            assert!(mesh.min.distance(b.min) <= tolerance, "body {i}");
            assert!(mesh.max.distance(b.max) <= tolerance, "body {i}");
        }
        match read_step_body(PINS, &bytes, tolerance, Some(5)) {
            Err(
                e @ StepError::NoSuchBody {
                    index: 5, count: 5, ..
                },
            ) => {
                assert!(
                    e.to_string()
                        .ends_with("holds 5 bodies, so it has no body 6"),
                    "{e}"
                );
            }
            other => panic!("expected no sixth body, got {:?}", other.map(|(_, r)| r)),
        }
    }

    /// A file of one body lists it, by its solid's name; a solid the file
    /// leaves unnamed, alone in its product, is named by the product.
    #[test]
    fn a_file_of_one_body_lists_one() {
        let listed = step_bodies(HINGE).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].faces, 39);
        assert_eq!(listed[0].name.as_deref(), Some("Body1"));
        let text = std::fs::read_to_string(HINGE)
            .unwrap()
            .replace("MANIFOLD_SOLID_BREP('Body1'", "MANIFOLD_SOLID_BREP(''");
        let listed = read_step_bodies("hinge", text.as_bytes()).unwrap();
        assert_eq!(listed[0].name.as_deref(), Some("hinge_jig v1"));
    }

    #[test]
    fn an_unusable_tolerance_is_refused_before_reading() {
        assert!(matches!(
            load_step("does-not-matter.step", 0.0),
            Err(StepError::BadTolerance(_))
        ));
        assert!(matches!(
            load_step("does-not-matter.step", f64::NAN),
            Err(StepError::BadTolerance(_))
        ));
    }

    /// A frustum's six faces as a kernel's mesh, two triangles each, wound
    /// out: its foot a square 20 mm across at z = 0, its top a square `top` mm
    /// across at z = 10, face 5, left out unless `topped`.
    fn frustum(top: f64, topped: bool) -> KernelMesh {
        let h = top / 2.0;
        let b = [
            dvec3(-10.0, -10.0, 0.0),
            dvec3(10.0, -10.0, 0.0),
            dvec3(10.0, 10.0, 0.0),
            dvec3(-10.0, 10.0, 0.0),
        ];
        let t = [
            dvec3(-h, -h, 10.0),
            dvec3(h, -h, 10.0),
            dvec3(h, h, 10.0),
            dvec3(-h, h, 10.0),
        ];
        let mut faces: Vec<Vec<[DVec3; 3]>> = vec![vec![[b[0], b[2], b[1]], [b[0], b[3], b[2]]]];
        for i in 0..4 {
            let j = (i + 1) % 4;
            faces.push(vec![[b[i], b[j], t[j]], [b[i], t[j], t[i]]]);
        }
        if topped {
            faces.push(vec![[t[0], t[1], t[2]], [t[0], t[2], t[3]]]);
        }
        let mut soup = KernelMesh::default();
        for face in &faces {
            for tri in face {
                for &p in tri {
                    soup.indices.push(soup.vertices.len());
                    soup.vertices.push(p);
                }
            }
            soup.face_triangles.push(face.len());
        }
        soup
    }

    /// Every face of `soup` a solid's, numbered in the file from 0.
    fn solid(soup: &KernelMesh) -> Closing {
        Closing {
            body: vec![Some(0); soup.face_triangles.len()],
            first: 0,
        }
    }

    /// How many sides of `body`'s triangles are not shared by exactly two.
    fn open_sides(body: &Body) -> usize {
        let mut sides: HashMap<(u32, u32), usize> = HashMap::new();
        for t in body.mesh().triangles() {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *sides.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        sides.values().filter(|&&n| n != 2).count()
    }

    /// A solid's mesh must close. Closed, it is taken as it is. With its top
    /// left out, the hole there is refused, with a face round it, however
    /// small. A sheet may be open. A side three triangles share is refused.
    #[test]
    fn a_solids_mesh_must_close() {
        let closed = frustum(10.0, true);
        let welded = weld_faces(&closed, Some(&solid(&closed))).unwrap();
        assert_eq!(open_sides(&welded.body), 0);

        for top in [10.0, 0.002] {
            let open = frustum(top, false);
            let Err(WeldError::Open { face, detail }) = weld_faces(&open, Some(&solid(&open)))
            else {
                panic!("an open solid was taken");
            };
            assert!((1..=4).contains(&face), "{face}");
            assert!(detail.contains("only one triangle has"), "{detail}");
        }

        let open = frustum(10.0, false);
        let sheet = Closing {
            body: vec![None; 5],
            first: 0,
        };
        let welded = weld_faces(&open, Some(&sheet)).unwrap();
        assert_eq!(open_sides(&welded.body), 4);

        let mut fin = frustum(10.0, true);
        for p in [
            dvec3(-10.0, -10.0, 0.0),
            dvec3(10.0, -10.0, 0.0),
            dvec3(0.0, -20.0, 5.0),
        ] {
            fin.indices.push(fin.vertices.len());
            fin.vertices.push(p);
        }
        fin.face_triangles[1] += 1;
        let Err(WeldError::Open { face, detail }) = weld_faces(&fin, Some(&solid(&fin))) else {
            panic!("a side three triangles share was taken");
        };
        // The side three share is first met on the foot, face 0, which is
        // named before the fin's own open sides, on face 1.
        assert_eq!(face, 0, "{detail}");
        assert!(detail.contains("3 triangles share"), "{detail}");
    }

    /// What [`Measuring::face`] measures with, for face 7 at 0.01 mm.
    fn measuring(edges: &[Option<Vec<DVec3>>]) -> Measuring<'_> {
        Measuring {
            number: 7,
            tolerance: 0.01,
            capped: false,
            edges,
        }
    }

    /// Every point of a plane's face is measured against it: one 0.05 mm off
    /// is refused, one that is no number is refused, and only then is each
    /// point within [`SAME_POINT`] put onto the plane, one further off but
    /// within the tolerance left where it is.
    #[test]
    fn a_planes_points_are_measured_before_they_are_put_on_it() {
        let flat = |z: [f64; 3]| FaceMesh {
            positions: vec![
                dvec3(0.0, 0.0, z[0]),
                dvec3(10.0, 0.0, z[1]),
                dvec3(0.0, 10.0, z[2]),
            ],
            parameters: Vec::new(),
            triangles: vec![[0, 1, 2]],
        };
        let on = measuring(&[]);
        let (origin, up) = (dvec3(0.0, 0.0, 5.0), DVec3::Z);
        let got = on
            .on_plane(flat([5.0 + 1e-15, 5.0 - 1e-12, 5.004]), origin, up)
            .unwrap();
        let heights: Vec<f64> = got.positions.iter().map(|p| p.z).collect();
        assert_eq!(heights, [5.0, 5.0, 5.004]);

        let Err(Refusal::OffSurface {
            face, off, edges, ..
        }) = on.on_plane(flat([5.0, 5.05, 5.0]), origin, up)
        else {
            panic!("a point 0.05 mm off its plane was taken");
        };
        assert_eq!(face, 7);
        assert!(
            (off - 0.05).abs() < 1e-12 && (edges - 0.05).abs() < 1e-12,
            "{off} {edges}"
        );

        let Err(Refusal::Other(why)) = on.on_plane(flat([5.0, f64::NAN, 5.0]), origin, up) else {
            panic!("a point that is no number was taken");
        };
        assert!(why.contains("no number"), "{why}");
    }

    /// `ops_2d`'s single solid, read and meshed by the kernel at 0.01 mm, as
    /// [`measured`] meshes it, its faces not yet measured.
    fn ops_2d() -> (Solid, Meshed) {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/step/ops_2d.step"
        ))
        .unwrap();
        let mut read = solid::read(&text).unwrap();
        let solid = read.solids.remove(0);
        let meshed = solid::mesh(&solid, 0.01 * CHORD_PER_TOLERANCE, 0.01, 0).unwrap();
        (solid, meshed)
    }

    /// A face edge that cannot be drawn refuses the face rather than drop out
    /// of the measuring.
    #[test]
    fn a_face_whose_edge_cannot_be_drawn_is_refused() {
        let (solid, meshed) = ops_2d();
        let (f, face) = solid
            .brep
            .faces
            .iter()
            .enumerate()
            .find(|(_, face)| !solid::edges_of(face).is_empty())
            .unwrap();
        let mut edges = meshed.edges.clone();
        let (e, _) = solid::edges_of(face)[0];
        edges[e] = None;
        let Err(Refusal::Other(why)) = measuring(&edges).face(face, meshed.faces[f].clone()) else {
            panic!("a face with an edge not drawn was taken");
        };
        assert!(
            why.contains(&format!("its edge {e} could not be drawn")),
            "{why}"
        );
    }

    /// A cylinder laid again in fewer triangles, on its rim alone, is still
    /// held to its edges: kept in fewer triangles, it passes; given an edge
    /// with a notch its rim does not follow, as a fill straight across a notch
    /// would leave, it is refused, though its triangles lie on the cylinder.
    #[test]
    fn a_ruled_face_in_fewer_triangles_is_held_to_its_edges() {
        let (solid, meshed) = ops_2d();
        let (f, face, fewer) = solid
            .brep
            .faces
            .iter()
            .enumerate()
            .find_map(|(f, face)| {
                let Surface::Cylinder { frame, .. } = &face.surface else {
                    return None;
                };
                let mesh = &meshed.faces[f];
                let axis = DVec3::from_array(frame.x_axis)
                    .cross(DVec3::from_array(frame.y_axis))
                    .normalize();
                let fewer = crate::ruled::unrolled(mesh, DVec3::from_array(frame.origin), axis)
                    .and_then(|flat| crate::ruled::from_boundary(&flat))?;
                (fewer.len() < mesh.triangles.len()).then_some((f, face, fewer.len()))
            })
            .unwrap();
        let kept = measuring(&meshed.edges)
            .face(face, meshed.faces[f].clone())
            .unwrap();
        assert_eq!(kept.triangles.len(), fewer);

        // One of its edges given a detour to the middle of its largest
        // triangle, which no side of its rim comes near.
        let middle = kept
            .triangles
            .iter()
            .map(|t| t.map(|i| kept.positions[i as usize]))
            .max_by(|a, b| {
                let area = |t: &[DVec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]).length();
                area(a).total_cmp(&area(b))
            })
            .map(|t| (t[0] + t[1] + t[2]) / 3.0)
            .unwrap();
        let (e, _) = solid::edges_of(face)
            .into_iter()
            .find(|&(_, seam)| !seam)
            .unwrap();
        let mut edges = meshed.edges.clone();
        let line = edges[e].as_mut().unwrap();
        let half = line.len() / 2;
        let back = line[half];
        line.splice(half..half, [middle, back]);
        let Err(Refusal::OffEdges {
            face: number, by, ..
        }) = measuring(&edges).face(face, meshed.faces[f].clone())
        else {
            panic!("a face whose rim misses a notch in its edge was taken");
        };
        assert_eq!(number, 7);
        assert!(by > 0.01, "{by}");
    }
}
