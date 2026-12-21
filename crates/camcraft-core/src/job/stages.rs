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
//! [decision 0127]: ../../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md

use super::{Heights, Linking, Operation, Passes, Resolved};

/// A stage of an operation's work, kept by what it is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkStage {
    /// What it cuts, and its strategy's own paths.
    Paths,
    /// The paths kept to its heights and faces and clear of the fixtures,
    /// put in order, lifted over the tabs, smoothed and slowed at corners.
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
    /// given the stage it first reaches. Order, reverse, smoothing and feed
    /// optimization first reach [`WorkStage::Passes`]; the clearance and
    /// retract heights and the retraction policy first reach
    /// [`WorkStage::Linked`]; every other, [`WorkStage::Paths`].
    #[must_use]
    pub fn seen_by(&self, stage: WorkStage) -> Operation {
        let (passes_first, linked) = (stage.sees(WorkStage::Passes), stage.sees(WorkStage::Linked));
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
        Operation {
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
                smoothing: at(passes_first, smoothing, blank.1.smoothing),
                smoothing_tolerance: at(
                    passes_first,
                    smoothing_tolerance,
                    blank.1.smoothing_tolerance,
                ),
                feed_optimization: at(passes_first, feed_optimization, blank.1.feed_optimization),
                use_grain: *use_grain,
                against_grain_feed: *against_grain_feed,
                holder: *holder,
            },
            linking: Linking {
                retract_feed: *retract_feed,
                plunge_feed: *plunge_feed,
                reorder: at(passes_first, reorder, blank.2.reorder),
                allow_reverse: at(passes_first, allow_reverse, blank.2.allow_reverse),
                safe_distance: *safe_distance,
                stay_down: *stay_down,
                lead_radius: *lead_radius,
                ramp_angle: *ramp_angle,
                ramp_feed: *ramp_feed,
                leads: *leads,
                retraction: at(linked, retraction, blank.2.retraction),
                entry: *entry,
                helix_diameter: *helix_diameter,
                ramp_stepdown: *ramp_stepdown,
            },
            enabled: *enabled,
            locates: locates.clone(),
            expressions: expressions.clone(),
        }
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
            seen.passes.smoothing = None;
            seen.passes.feed_optimization = None;
            seen.linking.reorders = false;
            seen.linking.reverses = false;
        }
        if !stage.sees(WorkStage::Linked) {
            let blank = Heights::default();
            seen.heights.clearance = blank.clearance;
            seen.heights.retract = blank.retract;
            seen.linking.retraction = Linking::default().retraction;
        }
        seen
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
