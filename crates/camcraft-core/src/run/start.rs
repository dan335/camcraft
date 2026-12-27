//! Where a setup's material starts: fresh blocks of its layout's stocks, or
//! what the setups it starts from, which hold the same layout, left of them,
//! carried into its frame ([decision 0079], [decision 0091]). A stock is one
//! block whichever setup holds its layout, so the blocks are the same in
//! each by what they are.
//!
//! A carried start is the setup's own fresh blocks, standing on their own
//! bottoms and not on the floor a run lays a millimetre under them, less
//! what every setup it starts from ([`Job::starts`]) removed, each read from
//! its own last keyframe and taken place by place: what an earlier setup
//! removed within the blocks of one of its places, turned from that place's
//! frame into the frame of the place here that holds the same layout, as
//! many of that layout before it ([`Stock::carried`], [`matching`]). The
//! grid lies on the grid of the setup it names, the last of them, as its
//! first place is turned here, at the pitch it would have on its own or
//! finer ([`lined_up`]), so that a flip of one place is carried exactly in
//! height; the other places are read between that grid's columns, the
//! material kept wherever any of them still had it. A setup keeps its own
//! grid where none lines up.
//!
//! It is built once for what it was built from and kept with the setup as
//! made ready ([`Prepared::carried_start`]): every run of the setup from the
//! same setup made ready and the same material starts from the very same stock, what
//! lies beneath it shared, so an operation kept from an earlier run
//! ([`Plan::Keep`](super::Plan::Keep)) puts its material back rather than
//! cutting it again.
//!
//! [decision 0079]: ../../../../docs/decisions/0079-material-beneath-the-top.md
//! [decision 0091]: ../../../../docs/decisions/0091-layouts.md

use std::sync::Arc;

use camcraft_geom::mesh::Aabb;
use camcraft_job::{Job, JobError};
use camcraft_sim::stock::{PackedStock, Removed, Stock, lined_up};
use glam::DVec2;

use super::pitch::{FINEST_PITCH, MAX_SIM_CELLS};
use super::{Left, RunError};
use crate::setup::frame::between;
use crate::setup::{Bodies, Placed, Prepared};

/// What a carried start was built from: each setup it starts from, by the
/// very material it left (not a copy of it), its places and its blocks, and
/// the pitch the setup would have on its own. Two keys are the same only
/// where every material is the same one.
#[derive(Debug, Clone)]
pub(crate) struct StartKey {
    from: Vec<(Arc<PackedStock>, Vec<Placed>, Vec<Aabb>)>,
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

/// The place among `earlier`'s that place `k` among `later`'s continues:
/// the one that holds the same layout, with as many places of that layout
/// before it. A setup starts only from one that holds the same layouts as
/// many times ([`Job::check_starts`]), so each place has one.
pub(crate) fn matching(earlier: &[Placed], later: &[Placed], k: usize) -> Option<usize> {
    let layouts =
        |places: &[Placed]| -> Vec<String> { places.iter().map(|p| p.layout.clone()).collect() };
    matching_layouts(&layouts(earlier), &layouts(later), k)
}

/// As [`matching`], each setup's places by the layouts they hold, in order.
fn matching_layouts(earlier: &[String], later: &[String], k: usize) -> Option<usize> {
    let layout = later.get(k)?;
    let nth = later.iter().take(k).filter(|l| *l == layout).count();
    earlier
        .iter()
        .enumerate()
        .filter(|(_, l)| *l == layout)
        .nth(nth)
        .map(|(i, _)| i)
}

/// How each block of setup `index` of `job` stands when it starts, from what
/// the setups it starts from left, found among `from` by name (decision
/// 0108): for each block, place by place and at each place in its layout's
/// order, the box round its material in its layout's coordinates, `None`
/// where nothing is left of it; as [`crate::setup::prepare_standing`] takes
/// it. `None` for a setup that starts from fresh blocks, whatever `from`
/// holds.
///
/// The setup it names, the last it starts from, left the material as every
/// one before it did too, so its blocks are read: the place there that each
/// place here continues ([`matching`]), each block of it taken from that
/// setup's frame into its layout's coordinates.
///
/// A setup it starts from that is not among `from` is
/// [`RunError::StartNotMade`].
pub fn standing_of(
    job: &Job,
    index: usize,
    from: &[Left],
) -> Result<Option<Vec<Option<Aabb>>>, RunError> {
    let setup = job.setups.get(index).ok_or(JobError::NoSetups)?;
    let starts = job.starts(index)?;
    let Some(named) = starts.last().and_then(|&i| job.setups.get(i)) else {
        return Ok(None);
    };
    let left =
        from.iter()
            .find(|l| l.setup == named.name)
            .ok_or_else(|| RunError::StartNotMade {
                setup: setup.name.clone(),
                from: named.name.clone(),
            })?;
    let theirs: Vec<String> = left.places.iter().map(|p| p.layout.clone()).collect();
    let ours: Vec<String> = setup.places.iter().map(|p| p.layout.clone()).collect();
    let mut out = Vec::new();
    for (k, place) in setup.places.iter().enumerate() {
        let blocks = job.layout(&place.layout).map_or(0, |l| l.stocks.len());
        let there = matching_layouts(&theirs, &ours, k).and_then(|i| left.places.get(i));
        for b in 0..blocks {
            let stood = there.and_then(|p| {
                let j = p.blocks.start + b;
                // What it left of the block, or the block itself where it
                // says nothing of it.
                let stood = match left.stood.get(j) {
                    Some(s) => *s,
                    None => Some(*left.blocks.get(j)?),
                };
                Some(stood.map(|s| {
                    let (a, c) = (p.frame.to_model(s.min), p.frame.to_model(s.max));
                    Aabb {
                        min: a.min(c),
                        max: a.max(c),
                    }
                }))
            });
            // A place nothing there continues is refused before any run
            // ([`Job::check_starts`]); its blocks are said to hold nothing.
            out.push(stood.unwrap_or(None));
        }
    }
    Ok(Some(out))
}

/// Setup `index` of `job` laid out ([`crate::setup::prepare_standing`]) on
/// its stock as it stands when it starts, from what the setups it starts
/// from left, found among `from` by name ([`standing_of`]); one that starts
/// from fresh blocks as [`crate::setup::prepare`] lays it out.
pub fn prepare_from(
    job: &Job,
    index: usize,
    bodies: &Bodies<'_>,
    from: &[Left],
) -> Result<Prepared, RunError> {
    let standing = standing_of(job, index, from)?;
    Ok(crate::setup::prepare_standing(
        job,
        index,
        bodies,
        standing.as_deref(),
    )?)
}

/// The material setup `index` of `job` starts from, laid out as `prepared`,
/// its blocks `blocks` on `floor`, at `own`, the pitch it would have on its
/// own: carried from what each setup it starts from left, found among `from`
/// by name. `None` for a setup that starts from fresh blocks, whatever
/// `from` holds.
///
/// A setup it starts from that is not among `from` is
/// [`RunError::StartNotMade`].
pub(super) fn carried(
    job: &Job,
    index: usize,
    prepared: &Prepared,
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
    let key = StartKey {
        from: lefts
            .iter()
            .map(|l| (Arc::clone(&l.material), l.places.clone(), l.blocks.clone()))
            .collect(),
        own: own.to_bits(),
    };
    let start = prepared.carried_start(key, || {
        let afters = lefts
            .iter()
            .map(|l| l.material.unpack())
            .collect::<Result<Vec<Stock>, _>>()?;
        // Each earlier setup's blocks, place by place, each with the place
        // here that continues it.
        /// A place there, the place here that continues it, and its blocks
        /// as laid.
        type Continued = (usize, usize, Vec<(DVec2, DVec2, f64)>);
        let theirs: Vec<Vec<Continued>> = lefts
            .iter()
            .map(|l| {
                (0..prepared.places.len())
                    .filter_map(|k| {
                        let i = matching(&l.places, &prepared.places, k)?;
                        let blocks = l.places.get(i)?.blocks.clone();
                        Some((i, k, l.blocks.get(blocks)?.iter().map(laid).collect()))
                    })
                    .collect()
            })
            .collect();
        let mut removed: Vec<Removed<'_>> = Vec::new();
        // The named setup's first place's, which the grid lines up with.
        let mut named = None;
        for ((after, places), l) in afters.iter().zip(&theirs).zip(&lefts) {
            for (n, (i, k, blocks)) in places.iter().enumerate() {
                let (Some(from), Some(to)) = (l.places.get(*i), prepared.places.get(*k)) else {
                    continue;
                };
                if n == 0 {
                    named = Some(removed.len());
                }
                removed.push(Removed {
                    after,
                    blocks,
                    turn: between(&from.frame, &to.frame),
                });
            }
        }
        // On the grid of the setup it names, where one lines up.
        let fresh = match named.and_then(|n| removed.get(n)).and_then(|named| {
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
