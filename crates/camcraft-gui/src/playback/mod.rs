//! Looking at a setup, in one of two modes. Setting up: the part, the stock's
//! outline and the selection's toolpaths in full, or in place of the part, the
//! material as the selection leaves it. Playing back: the playhead through its
//! program in machine order, the material cut as far as it and the cutter
//! there. And in both, what its last run did and its steep descents.
//!
//! All of it is per setup, kept in its [`SetupState`], so each setup of each open
//! job keeps its own mode and place.
//!
//! Here is what is kept up each frame and what the viewport is given; the panel on
//! the left is [`show_panel`], and the checks window [`checks_window`].

mod checks_window;
pub(crate) mod readout;
mod show_panel;
pub(crate) mod transport;

use camcraft_core::run::replay::Position;
use camcraft_geom::mesh::Aabb;
use camcraft_session::checks::{Finding, Level};
use eframe::egui;
use glam::DVec3;

use crate::document::{Look, PanelTab, Selection, SetupState, Shown, ViewMode};
use crate::stock::live::{Goal, LiveStock};
use crate::ui::theme;
use crate::view::scene::{Playhead, Scene, Steep};
use crate::view::viewport::{Content, Marker, NO_MODEL, PointerEvent, StockRef, StockShow, View};

pub use checks_window::checks;
pub use readout::info;
pub use show_panel::{controls, result};

/// `12345` as `12,345`, as counts are printed ([`camcraft_session::checks::thousands`]).
pub fn thousands(n: usize) -> String {
    camcraft_session::checks::thousands(u64::try_from(n).unwrap_or(u64::MAX))
}

/// Whether the last run was laid out as the setup is now, so its paths belong on
/// the part as drawn.
pub fn paths_fit(state: &SetupState) -> bool {
    match (&state.ran, &state.ready) {
        (Some(ran), Some(ready)) => ready
            .prepared
            .as_ref()
            .is_ok_and(|p| p.places == ran.ran.result.places && p.stocks == ran.ran.result.stocks),
        (Some(_), None) => true,
        _ => false,
    }
}

/// Whether the setup is being played back: asked for, and its last run laid out
/// as the setup is now. Otherwise it is being set up.
pub fn playing_back(state: &SetupState) -> bool {
    state.view.mode.plays_back() && paths_fit(state)
}

/// Whether the panel on the right has its Info and Properties tabs: playing
/// back, and not analyzing, whose tab the panel is.
pub fn panel_tabs(state: &SetupState) -> bool {
    state.view.mode == ViewMode::Playback && playing_back(state)
}

/// Whether its run is out of date: it has one, laid out as the setup no longer
/// is, so it plays back only once it is generated again.
pub fn out_of_date(state: &SetupState) -> bool {
    state.ran.is_some() && !paths_fit(state)
}

/// Whether the material is shown: playing back, or setting up with it asked
/// for and a run laid out as the setup is now to show it from. Otherwise the
/// part is.
pub fn showing_material(state: &SetupState) -> bool {
    playing_back(state) || (state.view.material && paths_fit(state))
}

/// How the setup is being looked at.
pub fn look(state: &SetupState) -> Look {
    if playing_back(state) {
        Look::Playback
    } else if showing_material(state) {
        Look::CutStock
    } else {
        Look::Part
    }
}

/// The bounds of what the view shows of `state`: its part and its stock,
/// laid out, or as last run. What tells whether what a setup, a layout or a
/// model shows changed while something else was shown.
pub fn bounds(state: &SetupState) -> Option<Aabb> {
    let laid = state.ready.as_ref().and_then(|l| l.prepared.as_ref().ok());
    let part = match (laid, &state.ran) {
        (Some(p), _) => Some(p.model_bounds),
        (None, Some(r)) => r.ran.prepared.part.bounds(),
        (None, None) => None,
    };
    let stock = laid
        .map(|p| p.stock_bounds())
        .or_else(|| Aabb::union_all(&state.ran.as_ref()?.ran.result.stocks));
    Aabb::union_all(part.iter().chain(&stock))
}

/// The operation of setup `name` that `selection` is, if it is one of its.
pub fn selected_operation(selection: &Selection, name: &str) -> Option<usize> {
    match selection {
        Selection::Operation(s, i) if s == name => Some(*i),
        _ => None,
    }
}

/// Where the material should stand. Playing back, at the playhead; setting
/// up, at the end of operation `only`, or of the setup. An end is a keyframe of
/// the run, so it is put back rather than cut.
fn goal(state: &SetupState, scene: &Scene, only: Option<usize>) -> Goal {
    let (at, fraction) = if playing_back(state) {
        scene.target(state.view.at)
    } else {
        // Past the run's last operation, as one edited and not yet generated
        // again is, is the end of the last it has.
        let end = Position {
            op: only.unwrap_or(usize::MAX),
            moves: usize::MAX,
        };
        (end, 0.0)
    };
    Goal { at, fraction }
}

/// Back to setting up, once there is nothing that fits to play back: a run
/// forgotten, or the setup laid out otherwise since.
pub fn settle_mode(state: &mut SetupState) {
    if state.view.mode.plays_back() && !playing_back(state) {
        set_mode(state, ViewMode::Setup);
    }
}

/// Set it up, or play it back; setting up pauses playing.
pub fn set_mode(state: &mut SetupState, mode: ViewMode) {
    // Played back from setting up, the panel says what the tool does first.
    if mode.plays_back() && !state.view.mode.plays_back() {
        state.view.panel = PanelTab::Info;
    }
    state.view.mode = mode;
    if mode == ViewMode::Setup {
        state.view.transport.playing = false;
    }
}

/// Keep the material where it should stand ([`goal`]), while it is shown,
/// with `only` the operation selected. Not shown, it is kept for showing again
/// while it is of the last run, and let go once it is not.
pub fn follow_stock(ctx: &egui::Context, state: &mut SetupState, only: Option<usize>) {
    let current = |s: &SetupState| {
        s.live
            .as_ref()
            .zip(s.ran.as_ref())
            .is_some_and(|(l, r)| l.scene_key == r.scene_key)
    };
    if !showing_material(state) {
        if !current(state) {
            state.live = None;
            state.outgoing = None;
        }
        return;
    }
    if !current(state) {
        // The last run's material is drawn until the new one's is filled.
        if let Some(mut last) = state.live.take().filter(LiveStock::filled) {
            last.halt();
            state.outgoing = Some(last);
        }
        state.live = state
            .ran
            .as_ref()
            .and_then(|ran| LiveStock::start(ctx, ran));
    }
    let Some(ran) = &state.ran else {
        return;
    };
    let goal = goal(state, &ran.scene, only);
    if let Some(live) = &mut state.live {
        live.seek(goal);
        live.poll();
        if live.filled() {
            state.outgoing = None;
        }
    }
}

/// The segment a finding in operation `op` is at, if it is at a move: the
/// segment ending there, since move `k` of an operation ends segment `k - 1` of
/// its span.
pub fn finding_segment(scene: &Scene, op: Option<usize>, f: &Finding) -> Option<usize> {
    op.zip(f.at_move)
        .and_then(|(op, k)| Some(scene.ops.get(op)?.first + k.saturating_sub(1)))
        .filter(|&i| i < scene.segments.len())
}

/// How far round a move's place the view shows when it is gone to, in tool
/// diameters: the cutter small in it, with what it cuts round it to know the
/// place by.
const AROUND: f64 = 8.0;

/// The least the view shows round a move's place, in millimetres.
const LEAST_AROUND: f64 = 25.0;

/// How far round the end of `segment` of `scene` the view shows when it is
/// gone to: some of its tool's diameters, so the place is seen in its
/// surroundings rather than the cutter filling the view.
pub fn around(scene: &Scene, segment: usize) -> f32 {
    let diameter = scene
        .segments
        .get(segment)
        .and_then(|s| scene.ops.get(s.op as usize))
        .map_or(0.0, |o| o.diameter);
    camcraft_geom::heightmap::narrow((diameter * AROUND).max(LEAST_AROUND))
}

/// Where a "go there" went: the playhead stands at the end of a move of
/// operation `op`, which is selected, so the view shows its setup and the
/// panel it ([decision 0093]); and the view is brought in on `at`, `around`
/// round it.
///
/// [decision 0093]: ../../../../docs/decisions/0093-what-is-shown.md
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GoneTo {
    /// The operation the move is in.
    pub op: usize,
    /// Where it ends.
    pub at: DVec3,
    /// How far round it the view shows ([`around`]).
    pub around: f32,
}

/// Go to the end of `segment`, a move a finding or a mark is at: the
/// playhead there; and the operation it is in, to select, and where to bring
/// the view in on and how far round it to show ([`around`]). The one way
/// every "go there" goes to a move.
pub(crate) fn go_to_move(state: &mut SetupState, segment: usize) -> Option<GoneTo> {
    let scene = &state.ran.as_ref()?.scene;
    let s = scene.segments.get(segment)?;
    let gone = GoneTo {
        op: s.op as usize,
        at: s.b,
        around: around(scene, segment),
    };
    go_to(state, segment + 1);
    Some(gone)
}

/// Stop and stand after `shown` segments, playing back: under Analyze, it
/// stays there.
pub(crate) fn go_to(state: &mut SetupState, shown: usize) {
    transport::stand(state, Playhead::at(shown));
    if !state.view.mode.plays_back() {
        set_mode(state, ViewMode::Playback);
    }
}

/// What the checks found at a move of the setup's last run, as marks on the
/// path, each where the move it is at ends, while it is played back: failures
/// in the error's colour, warnings in the warning's, notes in the text's.
pub fn pins(state: &SetupState) -> Vec<Marker> {
    let Some(ran) = state.ran.as_ref().filter(|_| playing_back(state)) else {
        return Vec::new();
    };
    let scene = &ran.scene;
    ran.ran
        .checks
        .groups
        .iter()
        .flat_map(|g| g.findings.iter().map(move |f| (g, f)))
        .filter(|(_, f)| f.level != Level::Pass)
        .filter_map(|(g, f)| {
            let segment = finding_segment(scene, g.op, f)?;
            let color = match f.level {
                Level::Fail => theme::err(),
                Level::Warn => theme::warn(),
                Level::Note | Level::Pass => theme::text_1(),
            };
            Some(Marker {
                at: scene.segments.get(segment)?.b,
                color,
                text: format!("{}  {}", f.code, f.message),
                goes_to: segment + 1,
            })
        })
        .collect()
}

/// The mark on the path the pointer clicked, while the setup is played
/// back: the playhead goes to the end of its move. Where it went, where one
/// was clicked.
pub fn click_pin(state: &mut SetupState, event: Option<&PointerEvent>) -> Option<GoneTo> {
    let event = event.filter(|e| e.clicked)?;
    let pins = pins(state);
    let pin = Marker::under(&pins, &event.projector, event.pos)?;
    go_to_move(state, pin.goes_to.checked_sub(1)?)
}

/// Move the playhead to a steep descent, following the stock; where it went.
pub fn jump_to(state: &mut SetupState, steep: Steep) -> Option<GoneTo> {
    go_to_move(state, steep.index)
}

/// What the viewport should draw for a setup, its operation `only` the one
/// the view shows, if it shows one ([`crate::document::Document::shown_operation`]).
pub fn content(state: &SetupState, only: Option<usize>) -> Content<'_> {
    let view = &state.view;
    let back = playing_back(state);
    let material = showing_material(state);
    let scene = state.ran.as_ref().filter(|_| paths_fit(state));
    let cutter = scene
        .filter(|_| back && view.show_cutter)
        .and_then(|r| r.scene.cutter_at(view.at));
    let stock = scene.filter(|_| material).and_then(|_| {
        let (key, image, changed) = state.drawn_stock()?.shown()?;
        Some(StockShow {
            key,
            image: StockRef(image),
            changed,
            mode: view.transport.color,
        })
    });
    let laid = state.ready.as_ref().and_then(|l| {
        Some((
            l.key,
            l.prepared.as_ref().ok()?,
            (l.outline_key, &l.outline),
        ))
    });
    // Laid out, the part's bounds are known; otherwise, rarely, measured.
    let (part, part_bounds) = match (laid, &state.ran) {
        (Some((key, p, _)), _) => (Some((key, &p.part)), Some(p.model_bounds)),
        (None, Some(r)) => (
            Some((r.scene_key, &r.ran.prepared.part)),
            r.ran.prepared.part.bounds(),
        ),
        (None, None) => (None, None),
    };
    // The fixtures from the same setup made ready as the part.
    let fixtures = match (laid, &state.ran) {
        (Some((key, p, _)), _) => Some((key, p.fixtures.as_slice())),
        (None, Some(r)) => Some((r.scene_key, r.ran.prepared.fixtures.as_slice())),
        (None, None) => None,
    }
    .filter(|(_, f)| !f.is_empty());
    let Shown {
        part: show_part,
        toolpaths: show_paths,
    } = view.looks.of(look(state));
    let (shown, ops, only) = if back {
        (view.at.shown, view.view.ops, None)
    } else {
        // Setting up: the toolpaths of the operation shown alone, or of the
        // whole setup.
        let ops = only.map_or(u32::MAX, |i| {
            u32::try_from(i)
                .ok()
                .and_then(|i| 1u32.checked_shl(i))
                .unwrap_or(0)
        });
        let all = scene.map_or(0, |r| r.scene.segments.len());
        (all, ops, only)
    };
    // Setting up, the material stands for the stock: its outline and work zero
    // go with the part. Playing back, they are as ticked.
    let outlined = back || !material;
    // Nothing laid out: why, where the setup cannot be.
    let empty = match &state.ready {
        Some(r) if r.overlap => "Two of its places overlap: move one under Position",
        Some(r) if r.prepared.is_err() => "It cannot be laid out: its panel says why",
        _ => NO_MODEL,
    };
    Content {
        part,
        empty,
        fixtures,
        fixture_lit: None,
        part_bounds,
        framing: view.framing,
        scene: scene.map(|r| (r.scene_key, &r.scene)),
        outline: laid.map(|(_, _, (key, o))| (key, o.as_slice())),
        stock_box: laid
            .map(|(_, p, _)| p.stock_bounds())
            .or_else(|| Aabb::union_all(&state.ran.as_ref()?.ran.result.stocks)),
        stock,
        view: View {
            part: show_part,
            stock: view.view.stock && outlined,
            origin: view.view.origin && outlined,
            // Standing on the table whatever is shown of the stock.
            fixtures: view.view.fixtures,
            roles: if show_paths { view.view.roles } else { 0 },
            ops,
            only,
            shown,
            cutter,
            color_by: view.view.color_by,
        },
        marks: pins(state),
        tint: None,
        selection: None,
        hover: None,
        ghost: None,
        // Setting up, what is being worked out shows as it is found.
        preview: state
            .running
            .as_ref()
            .filter(|r| !back && show_paths && !r.preview.lines.is_empty())
            .map(|r| (r.preview_key, &r.preview)),
        hint: None,
        planes: &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Setting up with an operation shown, its toolpaths alone, however far
    /// down the setup it is: past the 32 operations the mask holds too; with
    /// none, the setup's. Which operation is shown is the document's to say
    /// ([`crate::document::Document::shown_operation`]), not the selection's.
    #[test]
    fn a_shown_operation_shows_alone_wherever_it_is() {
        let state = SetupState::default();
        for i in [0, 31, 32, 40] {
            assert_eq!(content(&state, Some(i)).view.only, Some(i));
        }
        assert_eq!(content(&state, None).view.only, None);
        assert_eq!(content(&state, None).view.ops, u32::MAX);
    }

    /// Setting up, the material stands at the end of the operation selected,
    /// or with none, of the setup: past the last there is, which the replay
    /// takes as the end of the last.
    #[test]
    fn the_material_stands_where_the_selection_ends() {
        let state = SetupState::default();
        let scene = Scene::default();
        let end = |op| Goal {
            at: Position {
                op,
                moves: usize::MAX,
            },
            fraction: 0.0,
        };
        assert_eq!(goal(&state, &scene, Some(1)), end(1));
        assert_eq!(goal(&state, &scene, None), end(usize::MAX));
    }
}
