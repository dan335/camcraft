//! How an operation is linked: its linking settings as the linker takes them,
//! and the material and part the linker measures its links against.

use super::*;
use crate::cutter::keep_out::KeepOut;
use crate::job::Uses;
use crate::load::Reading;
use crate::load::plunges::PlungeWatch;

/// How `work`'s operation links: its own settings, with the strategy's defaults
/// where it gives none.
pub(super) fn link_params(work: &Work<'_>, clearance_z: f64) -> LinkParams {
    let (op, linking) = (work.op, &work.op.linking);
    let diameter = work.spec.diameter;
    let uses = op.strategy.uses();
    let (lead_radius, lead_out_radius) = vertical_leads(op, uses, diameter);
    // A profile's ramp is its own path, a spiral down each ring
    // (`planar_paths`): the linker only brings the tool onto its lead.
    let profile = matches!(op.strategy, StrategySpec::Profile { .. });
    let entry = match op.entry() {
        Some(Entry::Helix) => EntryKind::Helix,
        Some(Entry::Plunge) => EntryKind::Plunge,
        Some(Entry::Ramp) if profile => EntryKind::Plunge,
        Some(Entry::Ramp) | None => EntryKind::Ramp,
    };
    let corner = work.spec.corner_radius();
    LinkParams {
        retract_feed: linking.retract_feed,
        plunge_feed: linking.plunge_feed,
        tool_radius: work.tool.cutter_radius(),
        safe_distance: linking.safe_distance,
        stay_down: stay_down(op, uses.links, diameter),
        lead_radius,
        lead_out_radius,
        ramp: ramp(op, uses),
        entry,
        helix_radius: op.helix_diameter(diameter, corner) / 2.0,
        helix_min_radius: op.least_helix_diameter(diameter, corner) / 2.0,
        // A pocket with no room for a helix ramps along its ring; a profile
        // goes straight down beside its lead.
        ramp_where_no_helix: !profile,
        // A helix climbs as the cut does.
        helix_ccw: work.kept_on_right(),
        ramp_stepdown: Some(op.ramp_stepdown(diameter)),
        lead_in_material: op.leads(diameter).is_some(),
        // A finish over the part leaves its passes, and comes onto them,
        // along the part's normal. A trace follows its curve at the curve's
        // own height, as a 2D operation does, and keeps the upright lead.
        leads_off_the_part: uses.lead_radius && !matches!(op.strategy, StrategySpec::Trace { .. }),
        max_cut_step: op.max_cut_step(),
        tolerance: work.job.tolerance,
        end_z: Some(clearance_z),
        start_z: Some(clearance_z),
    }
}

/// When `op`'s links stay down, as its strategy's passes are linked
/// (`links`), with a tool `diameter` across.
fn stay_down(op: &Operation, links: Links, diameter: f64) -> StayDown {
    match links {
        // Adaptive clearing stays down itself, at the level, only where it has
        // cleared the way: a link it leaves is one to lift for.
        Links::Own => StayDown::Never,
        Links::OverPart => StayDown::OverPart {
            max: op.stay_down(diameter),
        },
        Links::Level => StayDown::Level {
            max: op.stay_down(diameter),
        },
    }
}

/// The ramp the linker goes down into a pass that starts in material along,
/// where `op`'s strategy has one, as it `uses` its settings, and does not make
/// it itself.
fn ramp(op: &Operation, uses: Uses) -> Option<Ramp> {
    // Adaptive clearing goes down its own helixes: a link it leaves is into
    // what it has cleared, straight down. Contour's ramp is its own, down the
    // wall between levels: its leads come down beside the wall, where the
    // linker's test for material, under the tool's whole width, would see the
    // wall's stock and go down a helix for nothing. A ramp's is its own, down
    // each wall; a slot's too, back and forth along it.
    let own = uses.links == Links::Own
        || matches!(
            op.strategy,
            StrategySpec::Contour { .. } | StrategySpec::Ramp { .. } | StrategySpec::Slot { .. }
        );
    (uses.ramp && !own).then(|| Ramp {
        angle: op.linking.ramp_angle.to_radians(),
        // A ramp moves mostly sideways, so it goes nearer the cutting feed
        // than a straight plunge's.
        feed: op.ramp_feed(),
    })
}

/// The radii of the vertical arcs `op`'s passes are entered and left along,
/// as its strategy `uses` its settings, with a tool `diameter` across: the
/// lead-in's, and the lead-out's where it is not the same.
fn vertical_leads(op: &Operation, uses: Uses, diameter: f64) -> (f64, Option<f64>) {
    // Adaptive clearing's links go straight down into what it has cleared. A
    // profile's vertical lead is part of its leads; a finishing pass's is its
    // own setting. A thread has none: it comes straight down its hole's centre
    // onto its own leads, and goes straight up from it.
    let radius = if uses.links == Links::Own {
        0.0
    } else if uses.lead_radius {
        op.lead_radius(diameter)
    } else if matches!(op.strategy, StrategySpec::Thread { .. }) {
        0.0
    } else {
        op.leads(diameter).map_or(0.0, |l| l.vertical)
    };
    match op.strategy {
        // A trace's vertical leads, in and out, are each on or off, the radius
        // the same.
        StrategySpec::Trace {
            lead_in, lead_out, ..
        } => (
            if lead_in { radius } else { 0.0 },
            Some(if lead_out { radius } else { 0.0 }),
        ),
        _ => (radius, None),
    }
}

/// The operation's stock, cut as its moves are linked: what every link decision
/// is measured against.
pub(super) struct Cutting<'a> {
    pub(super) stock: &'a mut Stock,
    pub(super) tool: &'a EffectiveTool,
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
    /// Cutting into `stock` with `tool`, as `spec` describes it, watching
    /// `body`, the rest of the tool, where it has one, to the job's
    /// `tolerance`, and, where `chips`, reading what the tool meets as it
    /// goes; and, where `spec` says it does not cut at its centre, where it
    /// goes straight down into material.
    pub(super) fn new(
        stock: &'a mut Stock,
        (tool, spec): (&'a EffectiveTool, &ToolSpec),
        body: Option<&'a Body>,
        tolerance: f64,
        chips: bool,
    ) -> Self {
        let guard = body.map(|b| Guard::new(stock, b, tolerance));
        let recorder = Recorder::if_read(chips, tool.base(), spec.flutes, stock);
        let plunges = PlungeWatch::if_watched(spec, tool);
        Self {
            stock,
            tool,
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

    fn cut(&mut self, moves: &[Move]) {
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
    /// `tool` held over `surfaces`, and the same a `tolerance` narrower.
    pub(super) fn new(
        surfaces: &'a PartSurfaces<'a>,
        tool: &EffectiveTool,
        tolerance: f64,
    ) -> Result<Self, ToolError> {
        let a = tool.allowance();
        let slim = Allowance::new(a.radial() - tolerance, a.axial())
            .ok()
            .and_then(|a| EffectiveTool::of(tool.base(), a).ok())
            .unwrap_or(*tool);
        let seat = surfaces.under(tool)?;
        Ok(Self {
            keep: KeepOut::new(&seat, tolerance),
            seat,
            slim: surfaces.under(&slim)?,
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

    fn keeps_out(&self, from: DVec3, m: &Move) -> Option<bool> {
        Some(self.keep.keeps_out(from, m))
    }
}
