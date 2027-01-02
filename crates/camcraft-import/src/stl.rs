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
//!
//! Its triangles are read by [`faces`].

use camcraft_geom::mesh::{MeshError, TriMesh};
use glam::dvec3;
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
        .map_err(|source| ImportError::Mesh { path: name, source })?;
    Ok((mesh, report))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]
mod tests;
