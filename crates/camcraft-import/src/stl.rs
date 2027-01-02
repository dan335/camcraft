//! STL import.
//!
//! STL is a bag of loose triangles with no shared vertices and no units. Both are
//! handled explicitly here rather than assumed:
//!
//! - **Vertices are welded** on an exact bit-pattern key. A drop-cutter does not
//!   need a manifold mesh, but an unwelded one triples the BVH leaf count for no
//!   benefit, and welding is nearly free during load.
//! - **Units are not in the file.** STL carries no unit context at all, so the
//!   caller must say what the numbers mean. Defaulting to millimetres would be the
//!   failure that destroys a part: the same part exported from a design in
//!   inches is 25.4 times too small, and nothing in the data would say so.
//! - **A part written inside out is turned out.** Which way a triangle faces is
//!   the order of its corners, and a part mirrored before it was exported often
//!   has every one facing into it. Read so, its level tops are the undersides
//!   of something and are left uncut ([`outward`]).
//!
//! Its triangles are read by [`faces`].

use camcraft_geom::mesh::{MeshError, TriMesh};
use glam::{DVec3, dvec3};
use std::path::Path;

use crate::weld::Welder;

mod faces;

/// What the numbers in a unit-less file mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    /// Values are millimetres.
    Millimetres,
    /// Values are inches, and will be scaled by 25.4.
    Inches,
}

impl Units {
    /// Scale factor to millimetres.
    pub fn to_mm(self) -> f64 {
        match self {
            Self::Millimetres => 1.0,
            Self::Inches => camcraft_geom::MM_PER_INCH,
        }
    }
}

/// A file that could not be read.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The file could not be opened or read.
    #[error("cannot read {path}: {source}")]
    Io {
        /// Which file.
        path: String,
        /// Why.
        source: std::io::Error,
    },
    /// The contents were not usable as a mesh.
    #[error("{path} is not a usable mesh: {source}")]
    Mesh {
        /// Which file.
        path: String,
        /// Why.
        source: MeshError,
    },
    /// The file parsed but contained no triangles.
    #[error("{path} contains no triangles")]
    Empty {
        /// Which file.
        path: String,
    },
}

/// What loading found, beyond the mesh itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Triangles in the file.
    pub triangles: u64,
    /// Triangles dropped because two or more corners coincided exactly.
    ///
    /// Reported rather than hidden: a file that is mostly degenerate is a sign the
    /// export went wrong, even though the drop-cutter tolerates them.
    pub degenerate: u64,
    /// Vertices after welding.
    pub vertices: u64,
}

/// Read an STL file, scaling by `units`.
///
/// Both ASCII and binary STL are accepted; the format is detected by content.
pub fn load_stl(
    path: impl AsRef<Path>,
    units: Units,
) -> Result<(TriMesh, ImportReport), ImportError> {
    let path = path.as_ref();
    let name = path.display().to_string();
    let bytes = std::fs::read(path).map_err(|source| ImportError::Io {
        path: name.clone(),
        source,
    })?;
    read_stl(&name, &bytes, units)
}

/// [`load_stl`] of a file already read: `bytes` are what it holds, `name`
/// what it is called in a message. So a caller that wants the bytes too, as
/// the fingerprint of what was loaded does, reads the file once.
pub fn read_stl(
    name: &str,
    bytes: &[u8],
    units: Units,
) -> Result<(TriMesh, ImportReport), ImportError> {
    let name = name.to_string();
    let scale = units.to_mm();
    let mut report = ImportReport::default();
    let mut weld = Welder::default();
    faces::read(bytes, |corners| {
        report.triangles += 1;
        // A non-finite corner is dropped and counted by the welder.
        weld.push(corners.map(|[x, y, z]| {
            dvec3(
                f64::from(x) * scale,
                f64::from(y) * scale,
                f64::from(z) * scale,
            )
        }));
    })
    .map_err(|source| ImportError::Io {
        path: name.clone(),
        source,
    })?;

    report.degenerate = weld.degenerate;
    report.vertices = weld.vertex_count() as u64;
    if weld.triangle_count() == 0 {
        return Err(ImportError::Empty { path: name });
    }

    let mesh = weld
        .finish()
        .and_then(outward)
        .map_err(|source| ImportError::Mesh { path: name, source })?;
    Ok((mesh, report))
}

/// `mesh` with its triangles turned round where it is inside out: where the
/// volume they enclose, taken with its sign, is less than nothing.
///
/// Where the mesh does not close, that volume depends on the point it is
/// measured from, so it is taken from the point of the mesh's box that makes
/// the most of it. A part missing a few triangles, or its underside, is then
/// told as a whole one is, and an open surface, which encloses nothing, is
/// left as it is.
fn outward(mesh: TriMesh) -> Result<TriMesh, MeshError> {
    let Some(bounds) = mesh.bounds() else {
        return Ok(mesh);
    };
    let middle = bounds.center();
    // Six times the volume measured from the middle, and twice the area the
    // triangles leave open, as a vector: nothing where the mesh closes.
    let (mut volume, mut open) = (0.0, DVec3::ZERO);
    for [a, b, c] in (0..mesh.len()).filter_map(|i| mesh.triangle(i)) {
        let facing = (b - a).cross(c - a);
        volume += (a - middle).dot(facing);
        open += facing;
    }
    if volume + open.abs().dot(bounds.extent() * 0.5) >= 0.0 {
        return Ok(mesh);
    }
    let turned = mesh.triangles().iter().map(|&[a, b, c]| [a, c, b]);
    TriMesh::new(mesh.vertices().to_vec(), turned.collect())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]
mod tests;
