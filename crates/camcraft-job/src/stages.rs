//! The stages an operation is worked out in, and what each sees of it.
//!
//! An operation is worked out in stages, each kept by a key written from what
//! it is made from ([decision 0127]). A setting that first reaches a later
//! stage must not change an earlier one's key, or changing it would make the
//! earlier stage again for nothing; and the earlier stage must not read it,
//! or what was kept of it would be stale. Both are held by one thing, a view:
//! the operation as a stage sees it ([`Operation::seen_by`]), which its key
//! is written from, and what its settings come to as the stage sees them
//! ([`Resolved::seen_by`]), which is all the stage's work is given.
//!
//! [decision 0127]: ../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md

use std::collections::BTreeMap;

use super::{Entry, Feeds, Heights, Linking, MachineSpeeds, Operation, Own, Passes, Resolved};

/// A stage of an operation's work, kept by what it is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkStage {
    /// What it cuts, and its strategy's own paths, which say how each move
    /// is fed and hold no feed in mm/min ([`Rate`](camcraft_core::path::rate::Rate)).
    Paths,
    /// Those paths with their feeds written, kept to its heights and faces
    /// and clear of the fixtures, put in order, lifted over the tabs,
    /// smoothed and slowed at corners.
    Passes,
    /// The passes linked over the stock as it stands, and cut into it.
    Linked,
}

impl WorkStage {
    /// Every stage, in the order they are worked out.
    pub const ALL: [WorkStage; 3] = [WorkStage::Paths, WorkStage::Passes, WorkStage::Linked];

    /// Whether a setting that first reaches stage `first` is seen by this
    /// one.
    fn sees(self, first: WorkStage) -> bool {
        self >= first
    }
}

/// `given` where the stage sees it, else `blank`.
fn at<T: Clone>(sees: bool, given: &T, blank: T) -> T {
    if sees { given.clone() } else { blank }
}

impl Operation {
    /// The operation as stage `stage` of its work sees it: itself, with every
    /// setting that first reaches a later stage as a new operation has it.
    /// What the stage's key is written from, so that such a setting changed
    /// leaves the key, and what is kept under it, as they were.
    ///
    /// Every setting is named here, so one added to an operation has to be
    /// given the stage it first reaches. Every feed and the spindle's speed
    /// first reach [`WorkStage::Passes`], where the feeds of its strategy's
    /// own paths are written (decision 0130), and so do the preset it was
    /// given its settings from and the expressions they are worked out by,
    /// which reach nothing but through the settings, seen as they come to.
    /// Order, reverse and feed optimization first reach it too; the clearance
    /// and retract heights and the retraction policy first reach
    /// [`WorkStage::Linked`]; smoothing, the leads, how it goes into
    /// material and how the rest of the tool is kept clear first reach
    /// [`WorkStage::Paths`] where its strategy's own paths read them, as
    /// its row says ([`Uses::paths_read`](super::Uses::paths_read)), and
    /// where they do not, smoothing [`WorkStage::Passes`] and the others
    /// [`WorkStage::Linked`]; every other, [`WorkStage::Paths`].
    #[must_use]
    pub fn seen_by(&self, stage: WorkStage) -> Operation {
        let (passes_first, linked) = (stage.sees(WorkStage::Passes), stage.sees(WorkStage::Linked));
        // What its own paths read is seen from them; what they do not, from
        // its passes or its links.
        let read = self.strategy.uses().paths_read;
        let (leads_seen, entry_seen, holder_seen, smoothing_seen) = (
            linked || read.leads,
            linked || read.entry,
            linked || read.holder,
            passes_first || read.smoothing,
        );
        let Operation {
            name,
            strategy,
            tool,
            preset,
            selection,
            surfaces,
            boundary,
            outline,
            heights,
            passes,
            linking,
            enabled,
            locates,
            expressions,
        } = self;
        let Heights {
            clearance,
            retract,
            top,
            bottom,
        } = heights;
        let Passes {
            stepover,
            stepdown,
            fine_stepdown,
            feed,
            stock_to_leave,
            max_cut_step,
            rpm,
            finishing,
            smoothing,
            smoothing_tolerance,
            feed_optimization,
            use_grain,
            against_grain_feed,
            holder,
        } = passes;
        let Linking {
            retract_feed,
            plunge_feed,
            reorder,
            allow_reverse,
            safe_distance,
            stay_down,
            lead_radius,
            ramp_angle,
            ramp_feed,
            leads,
            retraction,
            entry,
            helix_diameter,
            ramp_stepdown,
        } = linking;
        let blank = (Heights::default(), Passes::default(), Linking::default());
        let seen = Operation {
            name: name.clone(),
            strategy: *strategy,
            tool: tool.clone(),
            preset: preset.clone(),
            selection: selection.clone(),
            surfaces: surfaces.clone(),
            boundary: *boundary,
            outline: *outline,
            heights: Heights {
                clearance: at(linked, clearance, blank.0.clearance),
                retract: at(linked, retract, blank.0.retract),
                top: *top,
                bottom: *bottom,
            },
            passes: Passes {
                stepover: *stepover,
                stepdown: *stepdown,
                fine_stepdown: *fine_stepdown,
                feed: *feed,
                stock_to_leave: *stock_to_leave,
                max_cut_step: *max_cut_step,
                rpm: *rpm,
                finishing: *finishing,
                smoothing: at(smoothing_seen, smoothing, blank.1.smoothing),
                smoothing_tolerance: at(
                    smoothing_seen,
                    smoothing_tolerance,
                    blank.1.smoothing_tolerance,
                ),
                feed_optimization: at(passes_first, feed_optimization, blank.1.feed_optimization),
                use_grain: *use_grain,
                against_grain_feed: *against_grain_feed,
                holder: at(holder_seen, holder, blank.1.holder),
            },
            linking: Linking {
                retract_feed: *retract_feed,
                plunge_feed: *plunge_feed,
                reorder: at(passes_first, reorder, blank.2.reorder),
                allow_reverse: at(passes_first, allow_reverse, blank.2.allow_reverse),
                safe_distance: *safe_distance,
                stay_down: *stay_down,
                lead_radius: at(leads_seen, lead_radius, blank.2.lead_radius),
                ramp_angle: at(entry_seen, ramp_angle, blank.2.ramp_angle),
                ramp_feed: *ramp_feed,
                leads: at(leads_seen, leads, blank.2.leads),
                retraction: at(linked, retraction, blank.2.retraction),
                entry: at(entry_seen, entry, blank.2.entry),
                helix_diameter: at(entry_seen, helix_diameter, blank.2.helix_diameter),
                ramp_stepdown: at(entry_seen, ramp_stepdown, blank.2.ramp_stepdown),
            },
            enabled: *enabled,
            locates: locates.clone(),
            expressions: expressions.clone(),
        };
        if passes_first {
            seen
        } else {
            seen.without_feeds()
        }
    }

    /// Whether how fast it goes can change where it goes, and so the material
    /// it leaves: where its moves are fitted, moves that go at one feed being
    /// fitted together, and where its feeds are eased against the grain,
    /// moves being cut where the feed changes. No other operation's moves are
    /// (decision 0130).
    pub fn feeds_place_it(&self) -> bool {
        self.passes.smoothing || self.passes.use_grain
    }

    /// It as what meets the material it leaves sees it: a clearing after it of
    /// what was left, and a setup that starts from what its setup leaves. Its
    /// feeds are left out but where they can change that material
    /// ([`Operation::feeds_place_it`]), where it is seen whole.
    #[must_use]
    pub fn seen_after(&self) -> Operation {
        if self.feeds_place_it() {
            self.clone()
        } else {
            self.clone().without_feeds()
        }
    }

    /// It with every feed, and what only feeds are worked out from, as a new
    /// operation has it; and with neither the preset it was given its
    /// settings from nor the expressions they are worked out by, which reach
    /// nothing but through the settings, seen as they come to.
    fn without_feeds(mut self) -> Self {
        let (passes, linking) = (Passes::default(), Linking::default());
        self.preset = None;
        self.expressions = BTreeMap::new();
        self.passes.feed = passes.feed;
        self.passes.rpm = passes.rpm;
        self.passes.against_grain_feed = passes.against_grain_feed;
        if let Some(finishing) = &mut self.passes.finishing {
            finishing.feed = None;
        }
        if let Some(corners) = &mut self.passes.feed_optimization {
            corners.reduced_feed = None;
        }
        self.linking.plunge_feed = linking.plunge_feed;
        self.linking.ramp_feed = linking.ramp_feed;
        self.linking.retract_feed = linking.retract_feed;
        self
    }
}

impl Resolved {
    /// What an operation's settings come to as stage `stage` of its work
    /// sees them: these, with what first reaches a later stage
    /// ([`Operation::seen_by`]) blank. All a stage's work is given, so it
    /// cannot read what its key leaves out.
    #[must_use]
    pub fn seen_by(&self, stage: WorkStage) -> Resolved {
        let mut seen = self.clone();
        if !stage.sees(WorkStage::Passes) {
            if !self.uses.paths_read.smoothing {
                seen.passes.smoothing = None;
            }
            seen.passes.feed_optimization = None;
            seen.linking.reorders = false;
            seen.linking.reverses = false;
            seen.feeds = Feeds {
                feed: 0.0,
                plunge: 0.0,
                retract: 0.0,
                ramp: 0.0,
                rpm: 0,
            };
            if let Some(finishing) = &mut seen.passes.finishing {
                finishing.feed = 0.0;
            }
            // Whether its feeds are eased, and whether its machine says how
            // it moves, are left: only by how much, and how fast, are feeds.
            seen.passes.against_grain = seen.passes.against_grain.map(|_| 1.0);
            if let Own::Adaptive { machine, .. } | Own::Adaptive2d { machine, .. } = &mut seen.own {
                *machine = machine.map(|_| MachineSpeeds {
                    top: [0.0; 3],
                    limit: 0.0,
                });
            }
        }
        if !stage.sees(WorkStage::Linked) {
            let blank = Heights::default();
            seen.heights.clearance = blank.clearance;
            seen.heights.retract = blank.retract;
            seen.linking.retraction = Linking::default().retraction;
            // What its own paths do not read of these, each as it comes to
            // from its setting, and nothing else: what the strategy alone
            // decides is left for them to read.
            let read = self.uses.paths_read;
            let linking = &mut seen.linking;
            if !read.leads {
                linking.lead_in = 0.0;
                linking.lead_out = 0.0;
                linking.leads = None;
            }
            if !read.entry {
                linking.entry = None;
                linking.linker_entry = Entry::Plunge;
                linking.ramp_angle = 0.0;
                linking.helix_diameter = 0.0;
                linking.least_helix_diameter = 0.0;
                linking.ramp_stepdown = 0.0;
                linking.slot_ramp_stepdown = 0.0;
            }
            if !read.holder {
                seen.passes.holder = Passes::default().holder;
            }
        }
        seen
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
