//! STEP import, through ogeom.
//!
//! The kernel reads the B-rep, converts it to millimetres and tessellates it. None
//! of that is taken on trust, because a STEP importer fails in ways that look fine:
//! a face that did not transfer is a hole the cutter drops into, and a unit read
//! wrongly is a part 25.4 times the wrong size. So the mesh is checked against the
//! file it came from, using facts read from the file's text independently of the
//! kernel (see [`step_check::part21`]):
//!
//! The checks are [`step_check`]'s, kept free of camcraft so any importer can use them:
//!
//! - **Every face arrives, with triangles.** The file's face count against the
//!   kernel's, and then every face the kernel gave must have at least one triangle.
//!   [`ogeom`] refuses a face it cannot triangulate, but a kernel that hands one
//!   back empty would pass the count.
//! - **Nothing lands outside the file's own geometry.** A NURBS surface lies within
//!   the convex hull of its control points, and a circle within its radius of its
//!   centre, so the mesh must fit inside the bounding box of every point in the file,
//!   grown by the largest radius. This is what caught `truck-stepio` putting a
//!   surface 9.5 times outside its hull; see `docs/decisions/0001-step-backend.md`.
//! - **The mesh reaches every vertex.** B-rep vertices lie on the part, so the mesh
//!   must extend at least as far as they do. This is the check that catches a unit
//!   error which makes the part too *small*, which the hull check alone cannot: a
//!   shrunken part still sits inside the hull.
//! - **Every face lies on its surface.** A face on a plane, cylinder, cone, sphere or
//!   torus must lie within the job's tolerance of it (four times the tessellation
//!   tolerance, which is a quarter of the job's), and every such face of the file
//!   must have some of the mesh on it. This sees surface wrong inside the part,
//!   which the boxes cannot. A face on a B-spline is held to its box alone.
//!
//! The two geometric checks are made where the file's assembly puts each component
//! ([`step_check::part21`] follows its placements). Only geometry placed in a way that
//! cannot be followed, such as a mapped item, leaves them reported as skipped rather
//! than passed.
//!
//! Another kernel's mesh can be put through the same checks with
//! [`load_step_with`].
//! A shape that is ogeom's already, and never was a file, is tessellated the same
//! way by [`crate::native`].
//!
//! # Faces
//!
//! Every triangle keeps the B-rep face it was tessellated from, numbered in the
//! order the kernel explores the shape's faces, so the result is a [`Body`] whose
//! faces are the file's own. That order depends only on the file, not on the
//! tessellation, so a face keeps its number when the tolerance changes.
//!
//! Each face also keeps the surface ogeom says it lies on, and each edge the
//! curves ogeom says it runs along ([`camcraft_geom::topology::exact`]), beside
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

use std::ops::Range;
use std::path::Path;

use camcraft_geom::mesh::MeshError;
use camcraft_geom::topology::{Body, TopologyError};
use glam::{DVec3, dvec3};
use ogeom_core::Tolerances;
use ogeom_geom::{Surface, SurfaceKind, project_on_surface, project_on_surface_from};
use ogeom_math::Point;
use ogeom_mesh::{Deflection, face_meshes_for};
use ogeom_topo::{Filter, Model, NodeData, Shape, ShapeType, Triangulation, explore};
use step_check::Problem;
use step_check::part21::{self, LengthUnit, Part21Error};
pub use step_check::{FileCheck, KernelMesh};

use crate::exact::{Brep, Matching, attach};
use crate::weld::Welder;

/// The kernel's tolerances for a model in millimetres, which is what ogeom builds
/// whatever the file's unit.
const MILLIMETRES: Tolerances = Tolerances::millimetres();

/// ogeom's chord, as a part of the tolerance asked for. The chord bounds how far
/// an edge's polyline strays from its curve, but a face's triangles can stand
/// further off a doubly curved surface: step-conformance measured ogeom 0.10.0 up
/// to 3.1 times its chord off the freeform panel's exact shape. Meshed at a third,
/// every part there and the private sculpted panel landed within 1.04 times the
/// tolerance, where OpenCascade reaches 1.3 times (3.4 on the bowl). See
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
        /// The face, in the kernel's order.
        face: usize,
        /// How far the file's edges round it lie off its surface, in millimetres.
        edges: f64,
        /// The accuracy the file states, in millimetres.
        accuracy: f64,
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
        kernel: "ogeom",
        detail,
    };
    let text = String::from_utf8_lossy(bytes);
    let read = read_file(&text).map_err(|r| kernel(r.to_string()))?;
    let model = read.import.document.model();
    read.bodies
        .iter()
        .map(|piece| {
            let bounds = ogeom_algo::tight_bounds(model, &piece.shape, MILLIMETRES)
                .map_err(|e| kernel(e.to_string()))?;
            let (Some(lo), Some(hi)) = (bounds.low(), bounds.high()) else {
                return Err(kernel("a body has nothing to bound".into()));
            };
            Ok(StepBody {
                name: piece.name.clone(),
                faces: piece.faces.len(),
                min: dvec3(lo.x, lo.y, lo.z),
                max: dvec3(hi.x, hi.y, hi.z),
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
    let mut finer = None;
    let mut meshed = None;
    let result = checked(name, bytes, tolerance, "ogeom", |text, facts| {
        mesh(text, tolerance)
            .map(|(soup, shapes, pieces)| {
                meshed = Some((shapes, pieces));
                soup
            })
            .map_err(|refusal| {
                if let Refusal::OffSurface { face, edges, .. } = refusal
                    && let Some(accuracy) = facts.accuracy
                    && edges > tolerance
                    && edges <= accuracy
                {
                    finer = Some((face, edges, accuracy));
                }
                refusal.to_string()
            })
    });
    let (soup, mut report, brep, pieces) = match (result, finer, meshed) {
        (Err(StepError::Kernel { path, .. }), Some((face, edges, accuracy)), _) => {
            return Err(StepError::FinerThanFile {
                path,
                face,
                edges,
                accuracy,
                tolerance,
            });
        }
        (Ok((soup, report)), _, Some((brep, pieces))) => (soup, report, brep, pieces),
        (Ok(_), _, None) => {
            return Err(StepError::Faces {
                path: name.to_string(),
                detail: "ogeom gave triangles but no faces".into(),
            });
        }
        (Err(e), _, _) => return Err(e),
    };
    report.bodies = pieces.iter().map(|p| listed(&soup, p)).collect();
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
            (only(&soup, &piece.faces), brep.only(&piece.faces))
        }
    };
    let (body, report) = welded(name, &soup, report)?;
    let (body, matching) = attach(body, &brep).map_err(|e| StepError::Faces {
        path: name.to_string(),
        detail: e.to_string(),
    })?;
    Ok((body, report, matching))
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
        /// The face, in the kernel's order.
        face: usize,
        /// How far off it lies, in millimetres.
        off: f64,
        /// How far the file's own edges round it lie off it, in millimetres.
        edges: f64,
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
            Self::Other(reason) => f.write_str(reason),
        }
    }
}

/// Read a STEP file's `text` with ogeom and tessellate it to within `tolerance`
/// millimetres, face by face in ogeom's order of faces, for [`load_step_with`].
///
/// ogeom converts the file to millimetres as it reads it, and places every part of
/// an assembly where the file's product tree puts it. The faces either side of a
/// B-rep edge are drawn to the same points along it, which the weld relies on.
/// A face ogeom will not mesh is refused with ogeom's reason, since a face missing
/// is a hole. A curved face is measured against its surface (see [`stand_off`])
/// and refused if any of it lies further than `tolerance` off, since that is error
/// the simulator cannot see.
pub fn ogeom(text: &str, tolerance: f64) -> Result<KernelMesh, String> {
    mesh(text, tolerance)
        .map(|(soup, ..)| soup)
        .map_err(|refusal| refusal.to_string())
}

/// [`ogeom()`], saying why it refused, with the exact shapes of the faces and
/// the file's bodies.
fn mesh(text: &str, tolerance: f64) -> Result<(KernelMesh, Brep, Vec<Piece>), Refusal> {
    let read = read_file(text)?;
    let model = read.import.document.model();
    let (soup, brep) = mesh_bodies(model, &read.units, tolerance)?;
    Ok((soup, brep, read.bodies))
}

/// A STEP file as ogeom read it: what is meshed, and the bodies that is.
struct Read {
    /// What ogeom read.
    import: ogeom_io::StepImport,
    /// What is meshed, in order: each part where the product tree places it,
    /// then each body the tree does not reach, as the file states it.
    units: Vec<Shape>,
    /// The bodies `units` hold, in the same order.
    bodies: Vec<Piece>,
}

/// One body of a file as it is read: see [`StepBody`].
struct Piece {
    /// Its shape, where the file puts it.
    shape: Shape,
    /// Its name, as [`StepBody::name`].
    name: Option<String>,
    /// Its faces, by their numbers in the whole file.
    faces: Range<usize>,
}

/// Read a STEP file's `text` with ogeom, and find its bodies.
fn read_file(text: &str) -> Result<Read, Refusal> {
    let import = ogeom_io::read_step(text, MILLIMETRES).map_err(|e| e.to_string())?;
    let document = &import.document;
    let model = document.model();

    // Every part where the product tree places it, then any body the tree does not
    // reach, as the file states it; each with the name of the product it places.
    let mut units: Vec<(Shape, Option<String>)> = Vec::new();
    for root in document.roots() {
        for occurrence in document.occurrences_of(root).map_err(|e| e.to_string())? {
            let product = occurrence.path.rsplit('/').next().map(str::to_string);
            units.push((occurrence.shape, product));
        }
    }
    let mut reached = std::collections::BTreeSet::new();
    for (unit, _) in &units {
        reached.extend(faces_of(model, unit)?.iter().map(Shape::node));
    }
    for body in import.solids.iter().chain(&import.shells) {
        if faces_of(model, body)?
            .iter()
            .any(|f| !reached.contains(&f.node()))
        {
            units.push((body.clone(), None));
        }
    }

    // A body's own name, from the file's text: the solids and the surface
    // models are read in the order of their numbers, and so named. Where the
    // count is not the kernel's, no name is given rather than a wrong one.
    let names = part21::body_names(text).map_err(|e| e.to_string())?;
    let own = |list: &[Shape], said: &[String]| -> Vec<(Shape, String)> {
        if list.len() != said.len() {
            return Vec::new();
        }
        list.iter().cloned().zip(said.iter().cloned()).collect()
    };
    let mut own_names = own(&import.solids, &names.solids);
    own_names.extend(own(&import.shells, &names.shells));
    let named = |shape: &Shape| {
        own_names
            .iter()
            .find(|(s, _)| s.node() == shape.node())
            .map(|(_, n)| n.trim().to_string())
            .filter(|n| !n.is_empty())
    };

    let mut bodies = Vec::new();
    let mut face = 0;
    for (unit, product) in &units {
        let whole = faces_of(model, unit)?.len();
        let mut pieces = Vec::new();
        for shape in leaves(model, unit)? {
            let faces = faces_of(model, &shape)?.len();
            if faces > 0 {
                pieces.push((shape, faces));
            }
        }
        if pieces.iter().map(|(_, n)| n).sum::<usize>() != whole {
            return Err(Refusal::Other(
                "the file's bodies do not hold all its faces".into(),
            ));
        }
        // A product's name is the body's where it is all the product holds,
        // and where the file has products to name: without them, ogeom names
        // its own.
        let alone = (pieces.len() == 1 && names.products)
            .then(|| product.clone())
            .flatten()
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty());
        for (shape, n) in pieces {
            bodies.push(Piece {
                name: named(&shape).or_else(|| alone.clone()),
                faces: face..face + n,
                shape,
            });
            face += n;
        }
    }
    Ok(Read {
        import,
        units: units.into_iter().map(|(u, _)| u).collect(),
        bodies,
    })
}

/// The bodies `shape` holds, in the order its faces are explored: itself, or
/// for a compound, each thing in it that is not a compound itself.
fn leaves(model: &Model, shape: &Shape) -> Result<Vec<Shape>, String> {
    let mut out = Vec::new();
    let mut stack = vec![shape.clone()];
    while let Some(s) = stack.pop() {
        if model.kind_of(&s).map_err(|e| e.to_string())? == ShapeType::Compound {
            let children = model.children_of(&s).map_err(|e| e.to_string())?;
            stack.extend(children.into_iter().rev());
        } else {
            out.push(s);
        }
    }
    Ok(out)
}

/// Tessellate `bodies` of `model` to within `tolerance` millimetres, face by
/// face in ogeom's order of faces, each face measured against its surface: what
/// [`mesh`] does with a STEP file's bodies, and [`crate::native`] with shapes
/// that never were a file. The faces' exact shapes come with it, in the same
/// order.
pub(crate) fn mesh_bodies(
    model: &Model,
    bodies: &[Shape],
    tolerance: f64,
) -> Result<(KernelMesh, Brep), Refusal> {
    let deflection = Deflection {
        chord: tolerance * CHORD_PER_TOLERANCE,
        ..Deflection::default()
    };
    let mut out = KernelMesh::default();
    let mut brep = Brep::new(tolerance);
    let mut faces_from = Vec::new();
    for body in bodies {
        let (faces, _) = face_meshes_for(model, body, deflection, None, MILLIMETRES)
            .map_err(|e| e.to_string())?;
        for (shape, piece) in faces {
            let face = out.face_triangles.len();
            let mut mesh = piece.map_err(|e| format!("face {face} would not mesh: {e}"))?;
            let measured = |mesh: &Triangulation| {
                stand_off(model, &shape, mesh, tolerance, Measure::Triangles)
                    .map_err(|e| format!("face {face} could not be measured: {e}"))
            };
            // A ruled face in fewer triangles, where they hold to the surface.
            let fewer = is_ruled(model, &shape)
                .then(|| crate::ruled::from_boundary(&mesh))
                .flatten()
                .map(|triangles| Triangulation {
                    triangles,
                    ..mesh.clone()
                });
            let off = match fewer {
                Some(fewer) => match measured(&fewer)? {
                    off if off <= tolerance => {
                        mesh = fewer;
                        off
                    }
                    _ => measured(&mesh)?,
                },
                None => measured(&mesh)?,
            };
            if off > tolerance {
                // Whether the file's own edges stand off too, which no mesh can mend.
                let edges = stand_off(model, &shape, &mesh, tolerance, Measure::Rim)
                    .map_err(|e| format!("face {face} could not be measured: {e}"))?;
                return Err(Refusal::OffSurface {
                    face,
                    off,
                    edges,
                    tolerance,
                });
            }
            let base = out.vertices.len();
            out.vertices
                .extend(mesh.positions.iter().map(|p| dvec3(p.x, p.y, p.z)));
            out.indices
                .extend(mesh.triangles.iter().flatten().map(|&i| base + i as usize));
            out.face_triangles.push(mesh.triangles.len());
            faces_from.push(base);
            brep.add_face(model, &shape, &mesh);
        }
    }
    snap_shared_points(&mut out.vertices, &faces_from);
    Ok((out, brep))
}

/// How far apart two faces' copies of one point can be, in millimetres, and still
/// be taken for the same point. See [`snap_shared_points`].
const SAME_POINT: f64 = 1e-9;

/// Give the faces' copies of a point they share the very same coordinates.
///
/// The weld joins faces only where their points are bit-for-bit equal, and ogeom
/// sometimes works out a B-rep vertex once for each face it bounds: on `sled_base`
/// one face's corners come out 1e-14 mm from its neighbours', which leaves the
/// solid open along that face. So a point within [`SAME_POINT`] of a point of an
/// earlier face takes that point's coordinates. The finest tolerance camcraft
/// meshes to is millions of times that, so no two points of the part that are
/// really distinct are joined; points within one face are left as ogeom gave them.
///
/// `faces_from` is the index of each face's first vertex, in order.
fn snap_shared_points(vertices: &mut [DVec3], faces_from: &[usize]) {
    let cell = |p: DVec3| (p / SAME_POINT).floor().as_i64vec3().to_array();
    let mut seen: std::collections::BTreeMap<[i64; 3], Vec<(DVec3, usize)>> =
        std::collections::BTreeMap::new();
    let mut face = 0;
    for (i, v) in vertices.iter_mut().enumerate() {
        while faces_from.get(face + 1).is_some_and(|&next| next <= i) {
            face += 1;
        }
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

/// How far, at most, `mesh` lies off the surface of `face`, in millimetres: the
/// distance to the surface from every triangle's middle and every side's
/// midpoint, each projected onto the surface from the parameters ogeom gives the
/// triangle's corners. A plane's triangles lie on it exactly. Distances up to
/// `tolerance` are taken from the nearest foot to that guess; one beyond it is
/// looked for over the whole surface before it counts.
///
/// ogeom says whether a face met the chord it was asked for, but measures only the
/// middles, and holds them to that chord rather than to camcraft's tolerance, which
/// is three times it (see [`CHORD_PER_TOLERANCE`]). The sides are measured too, so
/// that a stretch ogeom drew coarser than asked, at a cap on its steps, is seen.
///
/// With [`Measure::Rim`], only the vertices round the mesh's rim are measured
/// instead. They lie on the file's edges, so this is how far the file's own
/// edges stand off the face's surface, which no mesh can do better than.
fn stand_off(
    model: &Model,
    face: &Shape,
    mesh: &Triangulation,
    tolerance: f64,
    measure: Measure,
) -> Result<f64, String> {
    let Some(NodeData::Face(data)) = model.node(face).map(|n| n.data()) else {
        return Err("it is not a face of the model".into());
    };
    let Some(surface) = model.geometry().surface(data.surface) else {
        return Err("its surface is not in the model".into());
    };
    if matches!(surface.kind(), SurfaceKind::Plane) {
        return Ok(0.0);
    }
    if mesh.parameters.len() != mesh.positions.len() {
        return Err("its vertices carry no surface parameters".into());
    }
    let placement = face.transform(model.datums()).map_err(|e| e.to_string())?;
    let to_surface = placement.inverse().map_err(|e| e.to_string())?;
    let at = |i: u32| -> Result<(DVec3, (f64, f64)), String> {
        let i = i as usize;
        match (mesh.positions.get(i), mesh.parameters.get(i)) {
            (Some(p), Some(&uv)) => Ok((dvec3(p.x, p.y, p.z), uv)),
            _ => Err(format!(
                "a triangle names vertex {i}, which it does not have"
            )),
        }
    };
    // How far `p` is from the surface, starting from parameters near its foot.
    // From a poor guess, such as beside a cone's apex, where a vertex's `u` is
    // any at all, Newton can stop short of the nearest foot; so a distance over
    // the tolerance is looked for again over the whole surface before it counts.
    let off = |p: DVec3, guess: (f64, f64)| -> Result<f64, String> {
        let target = to_surface.apply(Point::new(p.x, p.y, p.z));
        let distance = |foot: Point| {
            let foot = placement.apply(foot);
            dvec3(foot.x, foot.y, foot.z).distance(p)
        };
        let near = project_on_surface_from(surface, target, guess, MILLIMETRES)
            .map_err(|e| e.to_string())?;
        let d = distance(near.point);
        if d <= tolerance {
            return Ok(d);
        }
        let anywhere =
            project_on_surface(surface, target, 16, MILLIMETRES).map_err(|e| e.to_string())?;
        Ok(d.min(distance(anywhere.point)))
    };
    let mid = |a: (f64, f64), b: (f64, f64)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);

    let mut worst: f64 = 0.0;
    if measure == Measure::Rim {
        // A side of one triangle alone runs along the rim.
        let mut sides: std::collections::BTreeMap<(u32, u32), usize> =
            std::collections::BTreeMap::new();
        for t in &mesh.triangles {
            for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *sides.entry((p.min(q), p.max(q))).or_default() += 1;
            }
        }
        let rim: std::collections::BTreeSet<u32> = sides
            .into_iter()
            .filter(|&(_, n)| n == 1)
            .flat_map(|((p, q), _)| [p, q])
            .collect();
        for i in rim {
            let (p, uv) = at(i)?;
            worst = worst.max(off(p, uv)?);
        }
        return Ok(worst);
    }
    for t in &mesh.triangles {
        let [(a, ua), (b, ub), (c, uc)] = [at(t[0])?, at(t[1])?, at(t[2])?];
        for ((p, up), (q, uq)) in [((a, ua), (b, ub)), ((b, ub), (c, uc)), ((c, uc), (a, ua))] {
            worst = worst.max(off((p + q) / 2.0, mid(up, uq))?);
        }
        let middle = ((ua.0 + ub.0 + uc.0) / 3.0, (ua.1 + ub.1 + uc.1) / 3.0);
        worst = worst.max(off((a + b + c) / 3.0, middle)?);
    }
    Ok(worst)
}

/// What [`stand_off`] measures.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Measure {
    /// The middles of the triangles and of their sides.
    Triangles,
    /// The vertices round the mesh's rim, on the file's edges.
    Rim,
}

/// Whether `face` lies on a cylinder or a cone, ruled by straight lines: see
/// [`crate::ruled`].
fn is_ruled(model: &Model, face: &Shape) -> bool {
    let Some(NodeData::Face(data)) = model.node(face).map(|n| n.data()) else {
        return false;
    };
    model
        .geometry()
        .surface(data.surface)
        .is_some_and(|s| matches!(s.kind(), SurfaceKind::Cylinder | SurfaceKind::Cone))
}

fn faces_of(model: &Model, shape: &Shape) -> Result<Vec<Shape>, String> {
    explore(model, shape, Filter::OfType(ShapeType::Face)).map_err(|e| e.to_string())
}

/// [`load_step`] with the kernel's half supplied: `kernel` reads the file's
/// text and tessellates it to within `tolerance` millimetres, given what the
/// file says independently (its unit, for a kernel that ignores units). The result
/// faces the same checks ogeom's does, and comes back as camcraft uses it.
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
    welded(name, &soup, report)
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
) -> Result<(Body, StepReport), StepError> {
    let name = name.to_string();
    let Welded {
        body,
        triangles,
        degenerate,
        vertices,
    } = weld_faces(soup).map_err(|e| match e {
        WeldError::Faces(detail) => StepError::Faces {
            path: name.clone(),
            detail,
        },
        WeldError::Empty => StepError::Empty { path: name.clone() },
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
pub(crate) struct Welded {
    /// The body, its faces the kernel's.
    pub(crate) body: Body,
    /// Triangles the kernel produced.
    pub(crate) triangles: u64,
    /// Triangles dropped because corners coincided.
    pub(crate) degenerate: u64,
    /// Vertices after welding.
    pub(crate) vertices: u64,
}

/// Why [`weld_faces`] made no body.
#[derive(Debug)]
pub(crate) enum WeldError {
    /// The triangles could not be matched to their faces.
    Faces(String),
    /// No triangle was left.
    Empty,
    /// The welded mesh was not usable.
    Mesh(MeshError),
}

/// Weld a kernel's triangles into one [`Body`] whose faces are the kernel's, in
/// its order: what [`load_step_with`] does once the mesh has passed its file's
/// checks, and [`crate::native`] with a shape that has no file.
pub(crate) fn weld_faces(soup: &KernelMesh) -> Result<Welded, WeldError> {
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

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests {
    use super::*;

    const HINGE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/step/hinge_jig.step"
    );

    /// ogeom's mesh of the hinge jig, handed back as another kernel would.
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

    /// One face's copy of a point a hair from another face's takes its coordinates;
    /// points of one face, and points of two faces further apart, stay as they are.
    #[test]
    fn faces_copies_of_a_point_are_joined() {
        let p = dvec3(1.016, 220.65, 50.8);
        let hair = p + DVec3::X * 1.3e-14;
        let apart = p + DVec3::X * 1e-6;
        // Face 0 is vertices 0 and 1, face 1 is 2 and 3.
        let mut v = vec![p, p + DVec3::Z, hair, apart];
        snap_shared_points(&mut v, &[0, 2]);
        assert_eq!(v, [p, p + DVec3::Z, p, apart]);
        // One face's own points are its own.
        let mut v = vec![p, hair];
        snap_shared_points(&mut v, &[0]);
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
}
