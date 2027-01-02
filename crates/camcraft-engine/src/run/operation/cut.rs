//! An operation's path linked over the stock and cut into it, as one kept
//! stage ([decision 0131]): where the tool goes, what it meets on the way and
//! the stock it leaves, all of it the same whatever the feeds are.
//!
//! [`Cuts`] is everything that work is made from. Its key is written from
//! every field of it and from the name of the stock, and the work is given
//! nothing else, so a setting the work comes to read has to be put there, and
//! is then in the key.
//!
//! [decision 0131]: ../../../../../docs/decisions/0131-a-cut-kept-by-where-the-tool-goes.md

use camcraft_toolpath::keep::Writer;
use camcraft_toolpath::load::Engagement;
use camcraft_toolpath::load::plunges::Plunges;
use camcraft_toolpath::path::fed::Fed;

use super::link::{Cutting, OnPart};
use super::*;
use crate::run::{SetupTabs, named};

/// All that linking an operation's path and cutting it into the stock is
/// made from, but the stock itself.
pub(super) struct Cuts<'a> {
    /// The operation's name, for a fault to say. What is kept holds no fault.
    pub(super) name: &'a str,
    /// The path, ready to link. Its feeds are not read: it is marked first
    /// ([`Toolpath::marked`]).
    pub(super) path: &'a Toolpath,
    /// The setup as laid out: its part and its fixtures.
    pub(super) world: &'a World<'a>,
    /// The part as the tool meets it.
    pub(super) surfaces: &'a PartSurfaces<'a>,
    /// The tool as it cuts.
    pub(super) tool: &'a EffectiveTool,
    /// How many flutes it has, where the job says.
    pub(super) flutes: Option<u32>,
    /// What reads which moves plunge, for a tool that does not cut at its
    /// centre.
    pub(super) plunges: Option<PlungeWatch>,
    /// The rest of the tool, watched for meeting the stock.
    pub(super) watched: Option<Body>,
    /// The rest of the tool, which links lift over the stock by, where the
    /// operation keeps it clear.
    pub(super) held: Option<Body>,
    /// The setup's fixtures, and the rest of the tool as it is kept off them.
    pub(super) fixtures: (&'a Fixtures, Body),
    /// The setup's tabs, where it leaves them standing.
    pub(super) tabs: Option<&'a SetupTabs>,
    /// The clearance height and the retract height, as they resolve.
    pub(super) heights: (f64, f64),
    /// How the tool goes from one part of the setup to another.
    pub(super) retraction: Retraction,
    /// The setup's blocks, as they are laid.
    pub(super) blocks: &'a [(DVec2, DVec2, f64)],
    /// The box round each group of the setup's blocks machined apart: none
    /// where they all meet.
    pub(super) apart: Vec<(DVec2, DVec2)>,
    /// How it is linked, arriving and leaving at the clearance height; that
    /// is raised over the stock and the fixtures here.
    pub(super) links: LinkParams<Fed>,
    /// The job's tolerance.
    pub(super) tolerance: f64,
    /// Whether what the tool meets is read.
    pub(super) chips: bool,
}

/// What linking an operation's path and cutting it into the stock came to.
#[derive(Debug)]
pub(super) struct Cut {
    /// The linked path, each feed said by where it comes from.
    pub(super) path: Toolpath<Fed>,
    /// What linking did.
    pub(super) links: LinkReport,
    /// What the simulator saw.
    pub(super) sim: SimReport,
    /// Where the rest of the tool met the stock.
    pub(super) contacts: Vec<Contact>,
    /// What the tool met, where it was read.
    pub(super) engagement: Option<Arc<Engagement>>,
    /// Which moves plunged, where they were read.
    pub(super) plunges: Option<Arc<Plunges>>,
    /// The highest the stock stood before it.
    pub(super) stood_z: Option<f64>,
    /// The height the tool arrives and leaves at.
    pub(super) arrive_z: f64,
    /// The stock after it.
    pub(super) after: Arc<PackedStock>,
    /// What that stock is called ([`named`]).
    pub(super) after_named: Key,
}

impl camcraft_toolpath::keep::Kept for Cut {
    /// All it owns, the stock after it and what the tool met with it. A run
    /// that is kept too shares those two, so they may be counted twice: the
    /// keep then lets go sooner than it must, never later.
    fn bytes(&self) -> usize {
        size_of::<Self>()
            + self.path.bytes()
            + self.contacts.len() * size_of::<Contact>()
            + self.engagement.as_ref().map_or(0, |e| e.bytes())
            + self.plunges.as_ref().map_or(0, |p| p.bytes())
            + self.after.bytes()
    }
}

impl Cuts<'_> {
    /// The key of what it comes to over the stock called `stock`: none where
    /// the part it meets has none.
    pub(super) fn key(&self, stock: &Key) -> Option<Key> {
        let Self {
            name: _,
            path,
            // The part's shadow and the fixtures are the ground's, which the
            // surfaces' key is written from.
            world: _,
            surfaces,
            tool,
            flutes,
            plunges,
            watched,
            held,
            fixtures: (_, by_fixtures),
            tabs,
            heights: (clearance, retract),
            retraction,
            blocks,
            apart,
            links,
            tolerance,
            chips,
        } = self;
        let mut w = Writer::new("camcraft cut");
        w.key(stock)
            .key(&surfaces.key()?)
            .shown(tool)
            .shown(flutes)
            .shown(plunges)
            .shown(watched)
            .shown(held)
            .shown(by_fixtures)
            .shown(&tabs.map(SetupTabs::bars))
            .number(*clearance)
            .number(*retract)
            .shown(retraction)
            .shown(blocks)
            .shown(apart)
            .shown(links)
            .number(*tolerance)
            .flag(*chips);
        path.write_shape(&mut w);
        Some(w.done())
    }

    /// The path linked over `stock`, called `before`, and cut into it as it
    /// is linked, telling `watch` how far it has got; its parts timed on
    /// `timer`.
    pub(super) fn make(
        &self,
        (stock, before): (&mut Stock, &Key),
        watch: &Watch,
        timer: &Timer,
    ) -> Result<Cut, RunError> {
        let (name, tolerance) = (self.name, self.tolerance);
        let given = self.path.marked().map_err(in_op(name))?;

        // Traverses clear the material as it stood before the operation, and
        // go from one part of the setup to another as its retraction says;
        // the tool comes and goes over the highest of it.
        let stood_z = highest(stock);
        let (clearance, parts, arrive_z) = self.traverses(stock, stood_z)?;
        let clearance = BetweenParts {
            inner: &clearance,
            parts: &parts,
            retract: self.heights.1,
        };
        // From one group of blocks apart to another, never staying down and
        // at the clearance height, over whatever stands between them that the
        // job does not know of, as a clamp may.
        let apart = Parts::of_pieces(
            self.apart
                .iter()
                .map(|&(lo, hi)| Region::rectangle(lo, hi))
                .collect(),
        );
        let clearance = BetweenParts {
            inner: &clearance,
            parts: &apart,
            retract: arrive_z,
        };

        // Linked over the material as each pass leaves it, and cut into it as
        // linked.
        let volume = stock.volume();
        let surface = OnPart::new(self.world, self.surfaces, self.tool, tolerance)?;
        // Links lift over the material by the rest of the tool too, where the
        // operation keeps it clear: the material as it stood before it, as
        // the cutter's own clearance is.
        let stood = self.held.as_ref().map(|_| stock.clone());
        let guard = self
            .held
            .as_ref()
            .zip(stood.as_ref())
            .map(|(body, stood)| Guard::new(stood, body, tolerance));
        let clearance = HeldClearance {
            inner: &clearance,
            held: guard.as_ref().zip(stood.as_ref()),
        };
        // And over every fixture, the whole tool kept all of each clearance
        // from it: the cutter and the rest of it.
        let (fixtures, by_fixtures) = &self.fixtures;
        let fixtures_held = (!fixtures.is_empty())
            .then(|| fixtures.held(self.tool.base(), by_fixtures, 0.0, tolerance))
            .transpose()?;
        let clearance = ClearOfFixtures {
            inner: &clearance,
            held: fixtures_held.as_ref(),
        };
        // And off every tab, its cutter alone: its passes are planned round
        // them or lifted over them already, touching them at most, but a
        // helix, a lead or a link is made here.
        let tabs_held = self
            .tabs
            .filter(|tabs| !tabs.is_empty())
            .map(|tabs| {
                tabs.solids()
                    .held(self.tool.base(), &Body::default(), tolerance, tolerance)
            })
            .transpose()?;
        let clearance = ClearOfFixtures {
            inner: &clearance,
            held: tabs_held.as_ref(),
        };
        let mut cutting = Cutting::new(
            (stock, self.blocks),
            (self.tool, self.flutes, self.plunges.clone()),
            self.watched.as_ref(),
            tolerance,
            self.chips,
        );
        let links = LinkParams {
            start_z: Some(arrive_z),
            end_z: Some(arrive_z),
            ..self.links
        };
        let (path, links) = timer
            .time("link and cut", || {
                link_watched(&given, &clearance, &mut cutting, &surface, &links, watch)
            })
            .map_err(in_op(name))?;
        indexed(name, &path)?;
        let sim = SimReport {
            removed_mm3: (volume - cutting.stock.volume()).max(0.0),
            rapid_contacts: cutting.rapid_contacts,
            deepest_rapid_contact_mm: cutting.deepest,
        };
        let engagement = cutting.recorder.take().map(|r| Arc::new(r.finish()));
        let plunges = cutting.plunges.take().map(|w| Arc::new(w.finish()));
        let contacts = self
            .watched
            .as_ref()
            .map_or_else(Vec::new, |b| contacts_of(b, &cutting.contacts));
        Ok(Cut {
            after: Arc::new(timer.time("pack", || PackedStock::pack(stock))),
            after_named: named::cut(before, &path, self.tool),
            path,
            links,
            sim,
            contacts,
            engagement,
            plunges,
            stood_z,
            arrive_z,
        })
    }

    /// What traverses keep clear of over `stock`, the material as it stood
    /// before the operation, the highest of which is `stood`, and the parts
    /// of the setup they go between; and the height the tool arrives and
    /// leaves at.
    ///
    /// Traverses clear the material as it stood before the operation: never
    /// lower than it will stand, so they are safe whatever the operation cuts
    /// first. Between cuts, the safe distance over it, the least it lifts;
    /// with a full one, the retract height or higher. The clearance height is
    /// where the tool arrives and leaves: no lower than the highest of the
    /// stock and the safe distance over it, nor than every fixture's top and
    /// its clearance, where the setup has any, since where the tool comes
    /// from to the first move, goes to after the last and crosses at between
    /// tool changes is not known.
    fn traverses(
        &self,
        stock: &Stock,
        stood: Option<f64>,
    ) -> Result<(ClearanceField, Parts, f64), RunError> {
        let ((clearance_z, retract_z), safe) = (self.heights, self.links.safe_distance);
        let arrive_z = [stood.map(|z| z + safe), self.fixtures.0.above_all()]
            .into_iter()
            .flatten()
            .fold(clearance_z, f64::max);
        let clearance = ClearanceField::new(stock.top().clone(), safe, clearance_z)
            .map_err(in_op(self.name))?;
        // With a minimum retraction, from one part of the setup to another at
        // the retract height or higher, lifting first; a full one is at it
        // everywhere already.
        let (clearance, parts) = match self.retraction {
            Retraction::Minimum => (
                clearance,
                Parts::of(
                    self.world
                        .prepared()
                        .shadow()
                        .map_err(in_op(self.name))?
                        .area(),
                ),
            ),
            Retraction::Full => (clearance.at_least(retract_z), Parts::default()),
        };
        Ok((clearance, parts, arrive_z))
    }
}

impl Cut {
    /// `stock`, the stock it was cut into, made the stock it left.
    pub(super) fn put_back(&self, stock: &mut Stock) -> Result<(), RunError> {
        // In place where it can be. Not where the setup was laid out anew
        // since, as what lies beneath a carried stock is then another copy
        // of the same.
        if self.after.restore(stock).is_none() {
            *stock = self.after.unpack()?;
        }
        Ok(())
    }
}
