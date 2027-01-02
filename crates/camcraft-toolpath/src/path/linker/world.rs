//! What linking plans against: the material, as it is cut, and the part.

use camcraft_geom::heightmap::HeightMap;
use glam::{DVec2, DVec3};

use super::clearance::highest_under;
use crate::path::toolpath::{FeedKind, Move};

/// The material an operation cuts, as it stands while its moves are linked.
pub trait Material {
    /// The top of the material anywhere under the tool's disc swept from `from` to
    /// `to`, or `None` where there is none: the cells the tool covers, as the
    /// simulator counts them, not the material standing beside it.
    fn highest(&self, from: DVec2, to: DVec2, radius: f64) -> Option<f64>;

    /// Whether the tool, of `radius`, at `p` is beside the stock as it was
    /// laid, outside all its blocks or touching their sides at most, whatever
    /// the grid the material is held on has there: its outermost columns may
    /// stand up to a cell past the blocks. Never, unless the material knows
    /// its blocks.
    fn beside_the_stock(&self, _p: DVec2, _radius: f64) -> bool {
        false
    }

    /// Whether the tool, of `radius`, going level from `from` to `to` with its
    /// tip at `z`, would cut more than `depth` into the material anywhere: the
    /// material standing that far into the tool's own shape, as it is above
    /// its tip, so a ball going across beside a steep wall cuts only what its
    /// rising side reaches. As a flat tool's, unless the material knows the
    /// tool: [`highest`](Self::highest) more than `depth` above the tip.
    fn cuts_deeper(&self, from: DVec2, to: DVec2, radius: f64, z: f64, depth: f64) -> bool {
        self.highest(from, to, radius)
            .is_some_and(|h| h > z + depth)
    }

    /// Cut `moves` into the material. The first is where the tool already is:
    /// the last move of the previous call, or the program's start.
    /// How they are fed is not its to read.
    fn cut<F: FeedKind>(&mut self, moves: &[Move<F>]);
}

/// No material anywhere: every entry is into air.
#[derive(Debug, Clone, Copy, Default)]
pub struct Air;

impl Material for Air {
    fn highest(&self, _from: DVec2, _to: DVec2, _radius: f64) -> Option<f64> {
        None
    }

    fn cut<F: FeedKind>(&mut self, _moves: &[Move<F>]) {}
}

/// Material that stays as a height field says, whatever is cut: for tests.
#[derive(Debug, Clone)]
pub struct Unchanging(pub HeightMap);

impl Material for Unchanging {
    fn highest(&self, from: DVec2, to: DVec2, radius: f64) -> Option<f64> {
        highest_under(&self.0, from, to, radius).top
    }

    fn cut<F: FeedKind>(&mut self, _moves: &[Move<F>]) {}
}

/// The part, as the tool meets it: where its tip rests without gouging.
pub trait Surface {
    /// The tool's tip on the part at `p`, or `None` where nothing is under it.
    fn at(&self, p: DVec2) -> Option<f64>;

    /// The tool's tip on the part along the line from `from` to `to`, sampled
    /// finely enough to follow the part within the tolerance. Only points with
    /// part under them; ends included where there is.
    fn along(&self, from: DVec2, to: DVec2) -> Vec<DVec3>;

    /// [`at`](Self::at), for a tool that may graze the part: one running beside
    /// a finished wall, as a 2D cut's ring does, touches it without cutting it,
    /// so contact within the tolerance is not contact. For moves at feed; a rapid
    /// keeps clear by `at`.
    fn grazing_at(&self, p: DVec2) -> Option<f64> {
        self.at(p)
    }

    /// [`along`](Self::along), for a tool that may graze the part.
    fn grazing_along(&self, from: DVec2, to: DVec2) -> Vec<DVec3> {
        self.along(from, to)
    }

    /// Whether the tool with its tip at `p` rests there on faces of the part
    /// it is kept clear of alone: a link that stays down there would rub
    /// them. None, unless the operation avoids some.
    fn rests_avoided(&self, _p: DVec3) -> bool {
        false
    }

    /// Whether the tool going straight from `from` to `to` comes anywhere
    /// within the tolerance of faces of the part it is kept clear of, and of
    /// none it machines: beside them, as a link at a level runs past a wall,
    /// as well as on them. A link that stays down so would rub them. Never,
    /// unless the operation avoids some.
    fn rubs_avoided(&self, _from: DVec3, _to: DVec3) -> bool {
        false
    }

    /// Whether the tool moved from `from` along `m` is shown to keep out of
    /// the part to the tolerance: the question the check of the program asks
    /// of every move ([`crate::cutter::keep_out`]). `None` where the surface
    /// cannot tell, being a stand-in for the part and not the part itself.
    fn keeps_out<F: FeedKind>(&self, _from: DVec3, _m: &Move<F>) -> Option<bool> {
        None
    }
}

/// No part anywhere.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoPart;

impl Surface for NoPart {
    fn at(&self, _p: DVec2) -> Option<f64> {
        None
    }

    fn along(&self, _from: DVec2, _to: DVec2) -> Vec<DVec3> {
        Vec::new()
    }
}
