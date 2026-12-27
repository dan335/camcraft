//! The heights a part's flats and tops lie at, where clearing wants a level.

use camcraft_geom::mesh::TriMesh;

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
pub(crate) fn level() -> f64 {
    0.5f64.to_radians().cos()
}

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
