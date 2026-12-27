//! A setup's tabs: where the tabs its layouts ask for stand in its frame,
//! and what they still hold when it is cut ([decision 0120]).
//!
//! Each place's layout that asks for tabs has them round the outline of the
//! setup's part, seen from above, wherever that outline is on one of the
//! place's blocks: round each outer outline, and round each opening where
//! the layout asks. Each stands on the lowest stock left where it is when
//! the setup starts: the block's bottom as bought, the side an earlier
//! setup faced and the block was turned over to rest on (decision 0108),
//! or the web an earlier setup left where it cut round the part part way
//! from the other side. So the cut that frees the part, which goes through
//! that stock, leaves the tab its whole height.
//!
//! [decision 0120]: ../../../../docs/decisions/0120-tabs-on-the-layout.md

use camcraft_geom::contour::Contour;
use camcraft_geom::mesh::{Aabb, TriMesh};
use camcraft_sim::stock::Stock;
use glam::DVec2;

use super::{RunError, TabHeld, TabsHeld};
use crate::setup::Prepared;
use camcraft_geom::heightmap::cell_index;
use camcraft_job::Job;
use camcraft_toolpath::path::tabs::{TabBar, place_on_ring, ray_out_of_box, ray_to_rings};

/// Where a setup's tabs stand, each as a bar and as the solid a clearing
/// plans round.
#[derive(Debug, Default)]
pub struct SetupTabs {
    /// Each tab, outline by outline round the part.
    bars: Vec<TabBar>,
    /// Each tab's solid, in the order of `bars`.
    meshes: Vec<TriMesh>,
    /// How many of the outlines that were to have tabs were too short for
    /// any.
    too_short: u64,
}

impl SetupTabs {
    /// The tabs the layouts setup `index` of `job` holds ask for, as
    /// `prepared` lays them out, standing on `stock`, the stock as the setup
    /// starts.
    pub fn of(
        job: &Job,
        index: usize,
        prepared: &Prepared,
        stock: &Stock,
    ) -> Result<Self, RunError> {
        Self::placed(job, index, prepared)?.on(stock, job, index)
    }

    /// The same tabs before the setup's starting stock is known, as the view
    /// draws them while nothing is generated: each standing on the block
    /// under it as the setup starts, as it stands ([`Prepared::standing`]).
    /// Where an earlier setup cut round the part part way from the other
    /// side, the run stands it higher, on the web that cut left
    /// ([`Self::of`]). Without the solids a clearing plans round.
    pub fn placed(job: &Job, index: usize, prepared: &Prepared) -> Result<Self, RunError> {
        let setup_name = || {
            job.setups
                .get(index)
                .map(|s| s.name.clone())
                .unwrap_or_default()
        };
        let fail = |why: String| RunError::Tabs {
            setup: setup_name(),
            why,
        };
        // Each place's tabs, if its layout asks for any, and its blocks.
        let asked: Vec<_> = prepared
            .places
            .iter()
            .filter_map(|place| {
                let tabs = job.layout(&place.layout)?.tabs?;
                // As each stands, leaving out a block earlier setups left
                // nothing of.
                let blocks: Vec<Aabb> = prepared
                    .standing
                    .get(place.blocks.clone())?
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                Some((tabs, blocks))
            })
            .collect();
        if asked.is_empty() {
            return Ok(Self::default());
        }
        let shadow = prepared.shadow().map_err(|e| fail(e.to_string()))?;
        let rings: Vec<&Contour> = shadow.area().rings().iter().collect();
        let points: Vec<&[DVec2]> = rings.iter().map(|r| r.points()).collect();
        let mut out = Self::default();
        for ring in &rings {
            let Some(&first) = ring.points().first() else {
                continue;
            };
            // The place, and the block, the outline is on.
            let Some((tabs, block)) = asked.iter().find_map(|(tabs, blocks)| {
                blocks
                    .iter()
                    .find(|b| on_footprint(b, first))
                    .map(|b| (tabs, *b))
            }) else {
                continue;
            };
            // An opening, wound the other way, only where asked.
            if ring.signed_area() < 0.0 && !tabs.openings {
                continue;
            }
            let footprint = (block.min.truncate(), block.max.truncate());
            let reach = |foot: DVec2, out: DVec2| {
                ray_to_rings(foot, out, points.iter().copied())
                    .min(ray_out_of_box(foot, out, footprint))
            };
            let Some(bars) = place_on_ring(ring.points(), tabs, block.min.z, reach) else {
                out.too_short += 1;
                continue;
            };
            out.bars.extend(bars);
        }
        Ok(out)
    }

    /// These tabs standing on `stock`, the stock as setup `index` of `job`
    /// starts, with the solid a clearing plans round. Each stands on the
    /// lowest stock left at its middle, never under the block it was placed
    /// on: the grid's columns reach a millimetre under it.
    fn on(mut self, stock: &Stock, job: &Job, index: usize) -> Result<Self, RunError> {
        for bar in &mut self.bars {
            let lowest = column(stock, bar.middle())
                .and_then(|(ix, iy)| stock.intervals(ix, iy).next())
                .map(|(bottom, _)| bottom);
            let bottom = lowest.map_or(bar.bottom, |z| z.max(bar.bottom));
            bar.top = bottom + bar.height();
            bar.bottom = bottom;
        }
        self.meshes = self
            .bars
            .iter()
            .map(TabBar::mesh)
            .collect::<Result<_, _>>()
            .map_err(|e| RunError::Tabs {
                setup: job
                    .setups
                    .get(index)
                    .map(|s| s.name.clone())
                    .unwrap_or_default(),
                why: e.to_string(),
            })?;
        Ok(self)
    }

    /// Each tab.
    pub fn bars(&self) -> &[TabBar] {
        &self.bars
    }

    /// Each tab's solid, for a clearing to plan round.
    pub fn meshes(&self) -> &[TriMesh] {
        &self.meshes
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.bars.is_empty()
    }

    /// What they hold in `stock`, the stock as the setup leaves it: at each
    /// one's middle, the stock standing above its bottom and under its top.
    /// `None` where the setup has no tabs, and none were asked for.
    pub fn held(&self, stock: &Stock) -> Option<TabsHeld> {
        if self.bars.is_empty() && self.too_short == 0 {
            return None;
        }
        let tabs = self
            .bars
            .iter()
            .map(|bar| {
                let c = bar.middle();
                let held = column(stock, c)
                    .map_or(0.0, |(ix, iy)| stock.standing(ix, iy, bar.bottom, bar.top));
                TabHeld {
                    at: [c.x, c.y],
                    asked: bar.height(),
                    held,
                }
            })
            .collect();
        Some(TabsHeld {
            tabs,
            too_short: self.too_short,
        })
    }
}

/// The column of `stock`'s grid `p` is in, seen from above: `None` off it.
fn column(stock: &Stock, p: DVec2) -> Option<(u32, u32)> {
    let field = stock.top();
    let (origin, pitch) = (field.origin(), field.pitch());
    let cell = |v: f64, o: f64, n: u32| {
        let i = ((v - o) / pitch).round();
        (i >= 0.0 && i < f64::from(n)).then(|| cell_index(i, n))
    };
    cell(p.x, origin.x, field.nx()).zip(cell(p.y, origin.y, field.ny()))
}

/// Whether `p` is on block `b`'s footprint, seen from above.
fn on_footprint(b: &Aabb, p: DVec2) -> bool {
    let (lo, hi) = (b.min.truncate(), b.max.truncate());
    p.cmpge(lo - DVec2::splat(1e-6)).all() && p.cmple(hi + DVec2::splat(1e-6)).all()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
