//! What a surface cut where the class of its nodes changes is told by: the
//! class of a node nothing is known of ([`UNKNOWN`]), no band ([`NO_BAND`]),
//! and a piece of the edge round a band ([`Chain`]), as a
//! [`SurfaceMesh`](crate::surface::SurfaceMesh) holds them.

/// The class of a node nothing is known of.
pub const UNKNOWN: u32 = u32::MAX;

/// No band.
pub const NO_BAND: u32 = u32::MAX;

/// A piece of the edge round a band
/// ([`SurfaceMesh::edges`](crate::surface::SurfaceMesh::edges)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chain {
    /// Its border nodes in order, with the band on its left.
    pub cuts: Vec<u32>,
    /// One a border node: the band's triangle the edge runs along from it to
    /// the next; at the end of an open piece, the one it came along.
    pub through: Vec<u32>,
    /// Whether it closes on itself.
    pub closed: bool,
}
