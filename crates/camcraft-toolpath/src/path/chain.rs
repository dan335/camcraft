//! A picked edge as a curve a tool can follow.

use glam::DVec3;

/// A picked edge, found, in the setup's frame, on one copy of its model.
#[derive(Debug, Clone, PartialEq)]
pub struct Chain {
    /// The model it is on.
    pub model: String,
    /// Which copy of the model, by its place among its copies in the setup
    /// ([`Prepared::seats`](camcraft_core::setup::Prepared::seats)).
    pub copy: usize,
    /// Its number there.
    pub edge: u32,
    /// Its points, in order, in the setup's frame.
    pub points: Vec<DVec3>,
    /// Whether it closes on itself.
    pub closed: bool,
    /// The vertices it ends at, in its model's topology; `None` when closed.
    pub ends: Option<[u32; 2]>,
}
