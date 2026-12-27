//! The analysis: what the tool does over one operation, several or the
//! whole setup, in the dock under the view opened while the setup is
//! simulated ([decision 0057], and [decision 0093] for where it is now).
//!
//! What it shows is worked out once for each run, selection and width
//! ([`Analysis`]), not each frame: the figures, the time axis, and each
//! measure a pixel column at a time ([`series`]).
//!
//! [decision 0057]: ../../../../docs/decisions/0057-the-analyze-tab.md
//! [decision 0093]: ../../../../docs/decisions/0093-what-is-shown.md

pub mod compare;
mod panel;
pub mod series;
pub mod summary;

use camcraft_session::checks::Level;

use crate::document::SetupState;
use crate::playback::finding_segment;
use camcraft_view::scene::Scene;
pub use compare::Kept;
#[cfg(test)]
pub(crate) use panel::show_flag;
pub use panel::{GUTTER, along, chips_and_flags, figures, over_time, prepare, reading};
use series::{Axis, Columns};
use summary::Summary;

/// Which operations the tab reads, and the selection in the tree it last
/// followed: selecting an operation reads it alone, anything else the whole
/// setup. A press of the tab's own buttons picks others, and what they pick
/// stands until the tree's selection changes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picked {
    /// The operations, by place, in order; `None` for all of them.
    ops: Option<Vec<usize>>,
    /// The tree's operation of this setup it last followed, if any.
    followed: Option<Option<usize>>,
    /// Whether the buttons picked what is read, rather than the tree.
    pressed: bool,
    /// With two read and nothing kept, whether they are side by side, the
    /// first against the second, rather than added up.
    pub side_by_side: bool,
}

impl Picked {
    /// Follow the tree where its selection has changed: `tree` the operation
    /// of this setup selected there, if one is.
    pub fn follow(&mut self, tree: Option<usize>) {
        if self.followed != Some(tree) {
            self.followed = Some(tree);
            self.ops = tree.map(|i| vec![i]);
            self.pressed = false;
        }
    }

    /// What is read, said plainly, of a setup of `count` whose operations are
    /// called `name`: which, and whether the tree or the buttons chose them.
    pub fn says(&self, count: usize, name: impl Fn(usize) -> String) -> String {
        let ops = self.ops(count);
        let which = if ops.len() == count {
            "the whole setup".to_string()
        } else {
            let names: Vec<String> = ops.iter().map(|&i| name(i)).collect();
            match names.as_slice() {
                [one] => one.clone(),
                [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
                [] => String::new(),
            }
        };
        match (self.pressed, self.followed.flatten()) {
            (true, Some(t)) => format!(
                "Reading {which}, as picked here; the tree has {} selected.",
                name(t)
            ),
            (true, None) => format!("Reading {which}, as picked here."),
            (false, Some(_)) => format!("Reading {which}, selected in the tree."),
            (false, None) => {
                format!("Reading {which}, because no operation is selected in the tree.")
            }
        }
    }

    /// The operations read, of a setup of `count`.
    pub fn ops(&self, count: usize) -> Vec<usize> {
        match &self.ops {
            None => (0..count).collect(),
            Some(v) => {
                let ops: Vec<usize> = v.iter().copied().filter(|i| *i < count).collect();
                if ops.is_empty() {
                    (0..count).collect()
                } else {
                    ops
                }
            }
        }
    }

    /// Read operation `i` too, or no longer; never none.
    pub fn toggle(&mut self, i: usize, count: usize) {
        let mut ops = self.ops(count);
        match ops.iter().position(|o| *o == i) {
            Some(at) if ops.len() > 1 => {
                ops.remove(at);
            }
            Some(_) => {}
            None => {
                ops.push(i);
                ops.sort_unstable();
            }
        }
        self.ops = (ops.len() < count).then_some(ops);
        self.pressed = true;
    }

    /// Read them all.
    pub fn all(&mut self) {
        self.ops = None;
        self.pressed = true;
    }
}

/// One of the checks' findings for the operations read.
#[derive(Debug, Clone, PartialEq)]
pub struct Flag {
    pub level: Level,
    pub code: &'static str,
    pub message: String,
    /// The operation's name, or the setup's word for one of the whole setup.
    pub group: String,
    /// The segment it is at, where it is at a move.
    pub segment: Option<usize>,
}

/// One operation read on its own, for two side by side.
#[derive(Debug, Clone)]
pub struct Side {
    pub op: usize,
    pub axis: Axis,
    pub summary: Summary,
    /// Its columns, for the width they were worked out at.
    columns: Option<(usize, Columns)>,
}

impl Side {
    fn of(scene: &Scene, op: usize) -> Self {
        let axis = Axis::of(scene, &[op]);
        Self {
            op,
            summary: Summary::of(scene, &axis),
            axis,
            columns: None,
        }
    }

    /// Its columns `width` wide, worked out again only where the width has
    /// changed.
    pub fn columns(&mut self, scene: &Scene, width: usize) -> &Columns {
        if self.columns.as_ref().is_none_or(|(w, _)| *w != width) {
            self.columns = Some((width, Columns::of(scene, &self.axis, width)));
        }
        &self.columns.get_or_insert_with(Default::default).1
    }
}

/// What the tab shows, worked out once for a run and the operations read.
#[derive(Debug, Clone)]
pub struct Analysis {
    /// The run's scene and the operations read it was worked out for.
    key: (u64, Vec<usize>),
    pub axis: Axis,
    pub summary: Summary,
    pub flags: Vec<Flag>,
    /// The columns, for the width they were worked out at.
    columns: Option<(usize, Columns)>,
    /// With two read, each on its own, the first and the second.
    pub pair: Option<(Side, Side)>,
    /// What the tab draws, worked out for a width, a reading kept and the
    /// units ([`panel::Prepared`]).
    view: Option<panel::Prepared>,
}

impl Analysis {
    /// What `ops` of the run of `state` come to.
    fn of(state: &SetupState, ops: &[usize]) -> Option<Self> {
        let ran = state.ran.as_ref()?;
        let scene = &ran.scene;
        let axis = Axis::of(scene, ops);
        let summary = Summary::of(scene, &axis);
        let whole = ops.len() == scene.ops.len();
        let flags = ran
            .ran
            .checks
            .groups
            .iter()
            .filter(|g| g.op.map_or(whole, |op| ops.contains(&op)))
            .flat_map(|g| g.findings.iter().map(move |f| (g, f)))
            .filter(|(_, f)| f.level != Level::Pass)
            .map(|(g, f)| Flag {
                level: f.level,
                code: f.code,
                message: f.message.clone(),
                group: g.title.clone(),
                segment: finding_segment(scene, g.op, f),
            })
            .collect();
        let pair = match ops {
            [a, b] => Some((Side::of(scene, *a), Side::of(scene, *b))),
            _ => None,
        };
        Some(Self {
            key: (ran.scene_key, ops.to_vec()),
            axis,
            summary,
            flags,
            columns: None,
            pair,
            view: None,
        })
    }

    /// The columns `width` wide, worked out again only where the width has
    /// changed.
    pub fn columns(&mut self, scene: &Scene, width: usize) -> &Columns {
        if self.columns.as_ref().is_none_or(|(w, _)| *w != width) {
            self.columns = Some((width, Columns::of(scene, &self.axis, width)));
        }
        &self.columns.get_or_insert_with(Default::default).1
    }
}

/// The analysis of `state`'s last run for the operations it has picked,
/// worked out again only where the run or the operations have changed.
pub fn analysis(state: &mut SetupState) -> Option<&mut Analysis> {
    let ran = state.ran.as_ref()?;
    let ops = state.view.picked.ops(ran.scene.ops.len());
    let key = (ran.scene_key, ops);
    if state.analysis.as_ref().is_none_or(|a| a.key != key) {
        state.analysis = Analysis::of(state, &key.1);
    }
    state.analysis.as_mut()
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::float_cmp
)]
mod tests;
