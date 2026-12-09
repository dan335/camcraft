//! Where a setup's material starts: fresh blocks of its stocks, or what the
//! setups it starts from left of them, carried into its frame ([decision
//! 0079]).
//!
//! A carried start is the setup's own fresh blocks, standing on their own
//! bottoms and not on the floor a run lays a millimetre under them, less
//! what every setup it starts from ([`Job::starts`]) removed, each read from
//! its own last keyframe, blocks and frame, turned into this setup's frame
//! and laid on this setup's grid ([`Stock::carried`]). The grid lies on the
//! grid of the setup it names, the last of them, at the pitch it would have
//! on its own or finer ([`lined_up`]), so that a flip is carried exactly in
//! height; it keeps its own grid where none lines up.
//!
//! It is built once for what it was built from and kept with the setup as
//! made ready ([`Prepared::carried_start`]): every run of the setup from the
//! same setup made ready and the same material starts from the very same stock, what
//! lies beneath it shared, so an operation kept from an earlier run
//! ([`Plan::Keep`](super::Plan::Keep)) puts its material back rather than
//! cutting it again.
//!
//! [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md

use std::sync::Arc;

use camcraft_geom::mesh::Aabb;
use camcraft_sim::stock::{PackedStock, Removed, Stock, lined_up};
use glam::DVec2;

use super::pitch::{FINEST_PITCH, MAX_SIM_CELLS};
use super::{Left, RunError};
use crate::job::{Job, JobError};
use crate::setup::frame::{Frame, between};
use crate::setup::{Bodies, Prepared, other_blocks};

/// What a carried start was built from: each setup it starts from, by the
/// very material it left (not a copy of it), its frame and its blocks, and
/// the pitch the setup would have on its own. Two keys are the same only
/// where every material is the same one.
#[derive(Debug, Clone)]
pub(crate) struct StartKey {
    from: Vec<(Arc<PackedStock>, Frame, Vec<Aabb>)>,
    own: u64,
}

impl PartialEq for StartKey {
    fn eq(&self, other: &Self) -> bool {
        self.own == other.own
            && self.from.len() == other.from.len()
            && self
                .from
                .iter()
                .zip(&other.from)
                .all(|(a, b)| Arc::ptr_eq(&a.0, &b.0) && a.1 == b.1 && a.2 == b.2)
    }
}

/// A block of stock as the simulator takes it: `(min, max, top)` in its
/// setup's XY.
pub(super) fn laid(b: &Aabb) -> (DVec2, DVec2, f64) {
    (b.min.truncate(), b.max.truncate(), b.max.z)
}

/// The material setup `index` of `job` starts from, laid out as `prepared`
/// from `bodies`, its blocks `blocks` on `floor`, at `own`, the pitch it
/// would have on its own: carried from what each setup it starts from left,
/// found among `from` by name. `None` for a setup that starts from fresh
/// blocks, whatever `from` holds.
///
/// A setup it starts from that is not among `from` is
/// [`RunError::StartNotMade`]; a stock that is another block in the two,
/// [`RunError::StartOtherBlocks`].
pub(super) fn carried(
    job: &Job,
    index: usize,
    (prepared, bodies): (&Prepared, &Bodies<'_>),
    from: &[Left],
    (blocks, floor, own): (&[(DVec2, DVec2, f64)], f64, f64),
) -> Result<Option<Arc<Stock>>, RunError> {
    let setup = job.setups.get(index).ok_or(JobError::NoSetups)?;
    let starts = job.starts(index)?;
    if starts.is_empty() {
        return Ok(None);
    }
    // Each, the nearest said first where several are not given.
    let mut lefts: Vec<&Left> = Vec::with_capacity(starts.len());
    for earlier in starts.iter().rev().filter_map(|&i| job.setups.get(i)) {
        let left = from.iter().find(|l| l.setup == earlier.name);
        lefts.push(left.ok_or_else(|| RunError::StartNotMade {
            setup: setup.name.clone(),
            from: earlier.name.clone(),
        })?);
    }
    lefts.reverse();
    if let Some((earlier, stock)) = other_blocks(job, index, bodies)? {
        return Err(RunError::StartOtherBlocks {
            setup: setup.name.clone(),
            from: earlier,
            stock,
        });
    }
    let key = StartKey {
        from: lefts
            .iter()
            .map(|l| (Arc::clone(&l.material), l.frame, l.blocks.clone()))
            .collect(),
        own: own.to_bits(),
    };
    let start = prepared.carried_start(key, || {
        let afters = lefts
            .iter()
            .map(|l| l.material.unpack())
            .collect::<Result<Vec<Stock>, _>>()?;
        let theirs: Vec<Vec<(DVec2, DVec2, f64)>> = lefts
            .iter()
            .map(|l| l.blocks.iter().map(laid).collect())
            .collect();
        let removed: Vec<Removed<'_>> = afters
            .iter()
            .zip(&theirs)
            .zip(&lefts)
            .map(|((after, blocks), l)| Removed {
                after,
                blocks,
                turn: between(&l.frame, &prepared.frame),
            })
            .collect();
        // On the grid of the setup it names, where one lines up.
        let fresh = match removed.last().and_then(|named| {
            lined_up(
                named.after.top(),
                &named.turn,
                blocks,
                own,
                MAX_SIM_CELLS,
                FINEST_PITCH,
            )
        }) {
            Some((origin, pitch)) => Stock::from_boxes_on(blocks, floor, origin, pitch)?,
            None => Stock::from_boxes(blocks, floor, own)?,
        };
        // Nothing stands under the blocks: the floor a millimetre under them
        // is only where a column's top falls to when nothing is left in it.
        let bottoms: Vec<(DVec2, DVec2, f64)> = prepared
            .stocks
            .iter()
            .map(|b| (b.min.truncate(), b.max.truncate(), b.min.z))
            .collect();
        Stock::carried(fresh, &bottoms, &removed)
    })?;
    Ok(Some(start))
}
