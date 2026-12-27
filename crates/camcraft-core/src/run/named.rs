//! What a run's stock is called: a name for the material at each point of a
//! run, by what made it, so that two stocks of one name are the same bit for
//! bit without either being read ([decision 0131]).
//!
//! A stock's heights can be a quarter of a gigabyte. What made them is small:
//! fresh blocks, or what the setups before it left, and then each path cut
//! into it with its tool. A name is a key over that, each operation's written
//! from the name before it. Nothing else is in it, so an operation changed in
//! a way that leaves its tool going where it went, as by a feed, leaves the
//! same name, and what is cut after it still stands.
//!
//! [decision 0131]: ../../../../docs/decisions/0131-a-cut-kept-by-where-the-tool-goes.md

use camcraft_toolpath::cutter::allowance::EffectiveTool;
use camcraft_toolpath::keep::{Key, Writer};
use camcraft_toolpath::path::toolpath::{FeedKind, Toolpath};
use glam::DVec2;

use super::Left;
use crate::setup::Prepared;

/// The name of the stock a setup laid out as `prepared` starts from: its
/// blocks as laid, `blocks` on `floor`, on a grid of pitch `own`; or, where
/// it starts from what others left, `from`, in the order they ran, those
/// carried into its places ([`super::start::carried`]).
pub(super) fn start(
    prepared: &Prepared,
    from: &[&Left],
    (blocks, floor, own): (&[(DVec2, DVec2, f64)], f64, f64),
) -> Key {
    let mut w = Writer::new("camcraft stock, as it starts");
    w.shown(&blocks).number(floor).number(own);
    w.count(from.len());
    for Left {
        // Which setup it was says nothing of what it left.
        setup: _,
        places,
        blocks,
        // The box round what is left of each block: read off the material.
        stood: _,
        material: _,
        named,
    } in from
    {
        w.shown(places).shown(blocks).key(named);
    }
    if !from.is_empty() {
        w.shown(&prepared.places).shown(&prepared.stocks);
    }
    w.done()
}

/// The name of the stock called `before` once `path` is cut into it with
/// `tool`.
pub(super) fn cut<F: FeedKind>(before: &Key, path: &Toolpath<F>, tool: &EffectiveTool) -> Key {
    let mut w = Writer::new("camcraft stock, cut");
    w.key(before).shown(tool);
    path.write_shape(&mut w);
    w.done()
}
