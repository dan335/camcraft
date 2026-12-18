//! One face's triangles as a kernel gives them, before the faces are welded.

use glam::DVec3;

/// A face's mesh: its points, each with the parameters on its surface the
/// mesher placed it at, and its triangles, wound so that they face out of the
/// part. Points are the face's own: no other face's triangles name them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct FaceMesh {
    /// Each point, in millimetres.
    pub(crate) positions: Vec<DVec3>,
    /// Each point's parameters on the surface the mesher meshed the face on, or
    /// none at all where the mesher did not say.
    pub(crate) parameters: Vec<[f64; 2]>,
    /// The triangles, by point.
    pub(crate) triangles: Vec<[u32; 3]>,
}

impl FaceMesh {
    /// The point `i` and its parameters, where it has both and they are
    /// numbers: a point the mesher gave no parameters is given NaN for them.
    pub(crate) fn at(&self, i: u32) -> Option<(DVec3, [f64; 2])> {
        let i = i as usize;
        let uv = *self.parameters.get(i)?;
        uv.iter()
            .all(|x| x.is_finite())
            .then(|| Some((*self.positions.get(i)?, uv)))
            .flatten()
    }
}
