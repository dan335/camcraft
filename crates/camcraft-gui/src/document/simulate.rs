//! Simulate, one switch for the job ([decision 0093], stage 2): off, the
//! view shows what it shows as designed; on, a setup shown is its material
//! cut as far as its playhead, with the cutter, and the dock under the view
//! has the timeline. It is the job's, not each setup's, and is not saved.
//!
//! [decision 0093]: ../../../../docs/decisions/0093-what-is-shown.md

use super::{Document, Selection};
use crate::playback::{playing_back, transport};
use crate::view::scene::Playhead;

impl Document {
    /// Whether the job is simulated.
    pub fn simulating(&self) -> bool {
        self.simulate
    }

    /// Whether switching Simulate does anything now: it is on, so it can be
    /// switched off, or the setup shown has a run laid out as the setup is
    /// now, so there is a cut to show. With nothing generated, or a model or
    /// a layout shown, switching it on would change nothing in the view.
    pub fn can_simulate(&self) -> bool {
        self.simulate
            || self
                .shown_setup()
                .and_then(|name| self.setups.get(name))
                .is_some_and(|state| playing_back(state, true))
    }

    /// Simulate the job, or no longer: off, the setup shown stops playing,
    /// standing where it is.
    pub fn simulate(&mut self, on: bool) {
        self.simulate = on;
        if !on && let Some(state) = self.shown_setup_state_mut() {
            state.view.transport.playing = false;
        }
    }

    /// The setup shown's state, where a setup is shown.
    fn shown_setup_state_mut(&mut self) -> Option<&mut super::SetupState> {
        let name = self.shown_setup()?.to_string();
        self.setups.get_mut(&name)
    }

    /// The operation of setup `name` its playhead stands in, where it has a
    /// run: that of the move part made, or else of the last move made, so
    /// that standing at an operation's end is standing in it; at the very
    /// start, the first. What the tree marks.
    pub fn playhead_operation(&self, name: &str) -> Option<usize> {
        let state = self.setups.get(name)?;
        let scene = &state.ran.as_ref()?.scene;
        let at = state.view.at;
        let index = if at.fraction > 0.0 {
            at.shown
        } else {
            at.shown.saturating_sub(1)
        };
        // By its place as listed, where it was cut tool by tool.
        Some(state.listed_at(scene.segments.get(index)?.op as usize))
    }

    /// Simulating, operation `op` of setup `name` selected: the playhead
    /// stays where it is if it stands in that operation, so a place found in
    /// the cut is not lost by clicking its operation to read its settings;
    /// otherwise it goes to the operation's end, paused.
    pub(super) fn playhead_to(&mut self, selection: &Selection) {
        let Selection::Operation(name, op) = selection else {
            return;
        };
        if !self.simulate || self.playhead_operation(name) == Some(*op) {
            return;
        }
        let Some(state) = self.setups.get_mut(name) else {
            return;
        };
        let place = state.place_of(*op);
        let Some(end) = state
            .ran
            .as_ref()
            .and_then(|r| r.scene.ops.get(place))
            .map(|o| o.first + o.count)
        else {
            return;
        };
        transport::stand(state, Playhead::at(end));
    }
}
