//! How an operation is linked: its linking settings as the linker takes them,
//! and the material and part the linker measures its links against.

use camcraft_toolpath::cutter::keep_out::KeepOut;
use camcraft_toolpath::load::Reading;
use camcraft_toolpath::load::plunges::PlungeWatch;

use super::*;
use crate::world::World;

/// How `work`'s operation links, as it is resolved ([`Resolved::linking`]),
/// arriving and leaving at its clearance height, `clearance_z`.
///
/// [`Resolved::linking`]: camcraft_job::Resolved::linking
pub(super) fn link_params(work: &Work<'_>, clearance_z: f64) -> LinkParams {
    let r = work.resolved;
    let linking = &r.linking;
    LinkParams {
        retract_feed: r.feeds.retract,
        plunge_feed: r.feeds.plunge,
        tool_radius: work.tool.cutter_radius(),
        safe_distance: linking.safe_distance,
        stay_down: match r.uses.links {
            // Adaptive clearing stays down itself, at the level, only where
            // it has cleared the way: a link it leaves is one to lift for.
            Links::Own => StayDown::Never,
            Links::OverPart => StayDown::OverPart {
                max: linking.stay_down,
            },
            Links::Level => StayDown::Level {
                max: linking.stay_down,
            },
        },
        lead_radius: linking.lead_in,
        lead_out_radius: Some(linking.lead_out),
        // A ramp moves mostly sideways, so it goes nearer the cutting feed
        // than a straight plunge's.
        ramp: linking.linker_ramps.then(|| Ramp {
            angle: linking.ramp_angle.to_radians(),
            feed: r.feeds.ramp,
        }),
        entry: match linking.linker_entry {
            Entry::Helix => EntryKind::Helix,
            Entry::Plunge => EntryKind::Plunge,
            Entry::Ramp => EntryKind::Ramp,
        },
        helix_radius: linking.helix_diameter / 2.0,
        helix_min_radius: linking.least_helix_diameter / 2.0,
        ramp_where_no_helix: linking.ramp_where_no_helix,
        // A helix climbs as the cut does.
        helix_ccw: r.kept_on_right,
        ramp_stepdown: Some(linking.ramp_stepdown),
        lead_in_material: linking.leads.is_some(),
        leads_off_the_part: linking.leads_off_the_part,
        max_cut_step: r.passes.max_cut_step,
        tolerance: work.job.tolerance,
        end_z: Some(clearance_z),
        start_z: Some(clearance_z),
        // A finish over the part is kept above its Bottom, its leads too.
        floor: super::trimmed_bottom(work),
    }
}

/// The operation's stock, cut as its moves are linked: what every link decision
/// is measured against.
pub(super) struct Cutting<'a> {
    pub(super) stock: &'a mut Stock,
    pub(super) tool: &'a EffectiveTool,
    /// The blocks the stock was laid as, and how near one the tool may come
    /// and only touch it.
    blocks: &'a [(DVec2, DVec2, f64)],
    tolerance: f64,
    pub(super) rapid_contacts: u64,
    pub(super) deepest: f64,
    /// The rest of the tool, watched for meeting the material as it cuts.
    pub(super) guard: Option<Guard<'a, Body>>,
    /// Where the next stretch cut starts in the operation's path: each starts
    /// where the last ended.
    pub(super) next: usize,
    /// Where the rest of the tool met the material: the move, how far in, and
    /// how far from the axis.
    pub(super) contacts: Vec<(usize, f64, f64)>,
    /// What of the tool is in material along each move, read before it cuts.
    pub(super) recorder: Option<Recorder>,
    /// Which moves go straight down into material, where the tool does not
    /// cut at its centre.
    pub(super) plunges: Option<PlungeWatch>,
}

impl<'a> Cutting<'a> {
    /// Cutting into `stock`, laid as `blocks`, with `tool`, of `flutes`
    /// flutes, watching `body`, the rest of the tool, where it has one, to the
    /// job's `tolerance`, and, where `chips`, reading what the tool meets as it
    /// goes; and, with `plunges`, where it goes straight down into material.
    pub(super) fn new(
        (stock, blocks): (&'a mut Stock, &'a [(DVec2, DVec2, f64)]),
        (tool, flutes, plunges): (&'a EffectiveTool, Option<u32>, Option<PlungeWatch>),
        body: Option<&'a Body>,
        tolerance: f64,
        chips: bool,
    ) -> Self {
        let guard = body.map(|b| Guard::new(stock, b, tolerance));
        let recorder = Recorder::if_read(chips, tool.base(), flutes, stock);
        Self {
            stock,
            tool,
            blocks,
            tolerance,
            rapid_contacts: 0,
            deepest: 0.0,
            guard,
            next: 0,
            contacts: Vec::new(),
            recorder,
            plunges,
        }
    }
}

impl Material for Cutting<'_> {
    fn highest(&self, from: DVec2, to: DVec2, radius: f64) -> Option<f64> {
        // The simulator's own disc, down to its margin, so a rapid stopped above
        // this is one the simulator agrees touches nothing.
        highest_under(self.stock.top(), from, to, radius * (1.0 + 1e-9)).top
    }

    fn beside_the_stock(&self, p: DVec2, radius: f64) -> bool {
        let reach = radius - self.tolerance;
        self.blocks
            .iter()
            .all(|(lo, hi, _)| p.distance(p.clamp(*lo, *hi)) >= reach)
    }

    fn cuts_deeper(&self, from: DVec2, to: DVec2, radius: f64, z: f64, depth: f64) -> bool {
        // The cells `highest` looks at, each against the tool's surface at
        // its distance from the line: the operation's tool, as the simulator
        // cuts with it. Out at its edge it is as high as at its edge.
        let edge = self.tool.max_radius();
        let mut deeper = false;
        cells_under(
            self.stock.top(),
            from,
            to,
            radius * (1.0 + 1e-9),
            |height, d| {
                let surface = self.tool.height_at(d.min(edge)).unwrap_or(0.0);
                deeper |= height.is_some_and(|h| h > z + surface + depth);
            },
        );
        deeper
    }

    fn cut<F: FeedKind>(&mut self, moves: &[Move<F>]) {
        let sim = sim_moves_of(moves);
        let mut watch = Reading::new(self.recorder.as_mut(), moves, self.next)
            .with_plunges(self.plunges.as_mut());
        let swept = match &mut self.guard {
            Some(guard) => {
                let (swept, met) = self.stock.sweep_guarded(&sim, self.tool, guard, &mut watch);
                self.contacts
                    .extend(met.iter().map(|c| (self.next + c.at, c.depth, c.distance)));
                swept
            }
            None => self.stock.sweep_watched(&sim, self.tool, &mut watch),
        };
        self.next += moves.len().saturating_sub(1);
        self.rapid_contacts += swept.rapid_contacts;
        self.deepest = self.deepest.max(swept.deepest_rapid_contact_mm);
    }
}

/// The part, as the operation's tool meets it.
pub(super) struct OnPart<'a> {
    /// The tool held over it.
    seat: Seat<'a>,
    /// The tool a tolerance narrower: where one only grazing the part rests.
    slim: Seat<'a>,
    /// Whether the operation keeps clear of any of the part.
    avoids: bool,
    tolerance: f64,
    /// Whether a move keeps out of the part, as the check of the program asks.
    keep: KeepOut<'a>,
}

impl<'a> OnPart<'a> {
    /// `tool` held over `surfaces`, and the same a `tolerance` narrower, as
    /// `world` answers for each.
    pub(super) fn new(
        world: &World<'_>,
        surfaces: &'a PartSurfaces<'a>,
        tool: &EffectiveTool,
        tolerance: f64,
    ) -> Result<Self, ToolError> {
        let a = tool.allowance();
        let slim = Allowance::new(a.radial() - tolerance, a.axial())
            .ok()
            .and_then(|a| EffectiveTool::of(tool.base(), a).ok())
            .unwrap_or(*tool);
        let seat = world.drop(surfaces, tool)?;
        Ok(Self {
            keep: world.clear(&seat, tolerance),
            seat,
            slim: world.drop(surfaces, &slim)?,
            avoids: surfaces.avoids_any(),
            tolerance,
        })
    }
}

impl Surface for OnPart<'_> {
    fn at(&self, p: DVec2) -> Option<f64> {
        self.seat.drop_at(p.x, p.y)
    }

    fn along(&self, from: DVec2, to: DVec2) -> Vec<DVec3> {
        // Seeded at a quarter of the tool's width: nothing that narrow is passed over.
        let seed = (self.seat.tool().max_radius() * 0.5).max(self.tolerance);
        follow(&self.seat, from, to, self.tolerance, seed)
    }

    fn grazing_at(&self, p: DVec2) -> Option<f64> {
        self.slim.drop_at(p.x, p.y)
    }

    fn grazing_along(&self, from: DVec2, to: DVec2) -> Vec<DVec3> {
        let seed = (self.slim.tool().max_radius() * 0.5).max(self.tolerance);
        follow(&self.slim, from, to, self.tolerance, seed)
    }

    fn rests_avoided(&self, p: DVec3) -> bool {
        // Resting there, to within the tolerance, and on nothing machined.
        self.avoids
            && self
                .seat
                .rest_at(p.x, p.y, self.tolerance)
                .is_some_and(|rest| !rest.machined && rest.z >= p.z - self.tolerance)
    }

    fn rubs_avoided(&self, from: DVec3, to: DVec3) -> bool {
        if !self.avoids {
            return false;
        }
        // Looked at as the passes were cut out where they rub them
        // (`machined_only`): nothing narrower than a quarter of the tool is
        // passed over.
        let step = (self.seat.tool().max_radius() * 0.5).max(self.tolerance);
        let n = camcraft_geom::steps::bounded_count((from.distance(to) / step).ceil());
        (0..=n).any(|k| {
            let p = from.lerp(to, f64::from(k) / f64::from(n));
            self.seat.avoids(p, self.tolerance)
        })
    }

    fn keeps_out<F: FeedKind>(&self, from: DVec3, m: &Move<F>) -> Option<bool> {
        Some(self.keep.keeps_out(from, m))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use camcraft_job::tool_shape::Flat;
    use camcraft_toolpath::cutter::allowance::Allowance;
    use glam::dvec2;

    use super::*;

    /// Beside the stock is clear of its blocks' own sides, not of the grid's
    /// outermost columns, and not by a film on a wall within them.
    #[test]
    fn a_tool_beside_the_stock_is_outside_its_blocks() {
        let blocks = [
            (dvec2(0.0, 0.0), dvec2(20.0, 10.0), 5.0),
            (dvec2(40.0, 0.0), dvec2(60.0, 10.0), 5.0),
        ];
        let mut stock = Stock::from_boxes(&blocks, 0.0, 0.7).unwrap();
        let tool = EffectiveTool::new(&Flat::new(3.0).unwrap(), Allowance::none()).unwrap();
        let cutting = Cutting::new(
            (&mut stock, &blocks),
            (&tool, None, None),
            None,
            0.05,
            false,
        );
        let at = |x: f64, y: f64| cutting.beside_the_stock(dvec2(x, y), 3.0);
        // Touching the far side, past which the grid has a column.
        assert!(
            cutting
                .highest(dvec2(10.0, 13.0), dvec2(10.0, 13.0), 3.0)
                .is_some()
        );
        assert!(at(10.0, 13.0) && at(30.0, 5.0) && at(-2.2, 12.2));
        // In it by 0.2 mm, less than a cell; and well in.
        assert!(!at(10.0, 12.8) && !at(42.0, -2.8) && !at(10.0, 5.0));
    }
}
