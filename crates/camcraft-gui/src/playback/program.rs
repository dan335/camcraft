//! The dock's *G-code* tab ([decision 0121]): the setup's program as it is
//! posted for the machine the dock shows its run on, read only, each line
//! linked to the move it does.
//!
//! The text is posted off this thread by the worker ([`Rows::of`] from
//! [`camcraft_session::listing`]), once for each run and each job it is
//! posted from, and kept in the setup's [`Program`]. Posting records which
//! move of which operation each line does, and reading the program back
//! checks it (`camcraft_post::readback::check_traced`): so a line clicked
//! puts the playhead at the end of the move it does, and the move under the
//! playhead lights its line, kept in sight while it plays. An operation
//! selected in the tree scrolls the tab to its first line. A search box
//! finds text in it.
//!
//! A program may be millions of lines: only the rows in sight are laid out
//! ([`egui::ScrollArea::show_rows`]), each line found by where it starts in
//! the text, and nothing is worked out again each frame but the row the
//! playhead lights, a search of the text when what is searched for changes.
//!
//! [decision 0121]: ../../../../docs/decisions/0121-the-program-in-the-app.md

use camcraft_job::Job;
use camcraft_session::{Listing, Source};
use eframe::egui;
use glam::DVec3;

use crate::document::{SetupState, next_key};
use camcraft_ui::field;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon};
use camcraft_view::scene::{Playhead, Scene};
use camcraft_view::viewport::{Highlight, Outline, OutlineKind};

/// A setup's programs as posted, a row for each line, and a row naming each
/// file where there is more than one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rows {
    /// What they are posted as, said over them.
    pub said: String,
    /// Each file: its name, its text, and where each of its lines is in it.
    files: Vec<File>,
    /// Each row: its file, and its line there from 0; none for the row that
    /// names the file.
    rows: Vec<(u32, Option<u32>)>,
    /// Each row's source: the moves its line does.
    sources: Vec<Option<Source>>,
    /// The rows whose lines do moves, in order, with what each does. Their
    /// sources come in the order the moves are cut, which posting keeps and
    /// reading back checks, so a move's row is found by halving.
    moving: Vec<(Source, usize)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct File {
    name: String,
    text: String,
    /// Each line's start and end in `text`.
    lines: Vec<(usize, usize)>,
}

impl Rows {
    /// `listing`'s programs in rows.
    pub fn of(listing: Listing) -> Self {
        let said = match &listing.machine {
            Some(machine) => format!(
                "As it is posted for machine '{machine}', with {}. Read only: it is posted again whenever the setup is generated.",
                listing.profile
            ),
            None => format!(
                "No machine cuts this setup, so this is how the default post, {}, writes it. Read only.",
                listing.profile
            ),
        };
        let named = listing.programs.len() > 1;
        let mut out = Self {
            said,
            ..Self::default()
        };
        for (f, listed) in listing.programs.into_iter().enumerate() {
            let f = u32::try_from(f).unwrap_or(u32::MAX);
            if named {
                out.rows.push((f, None));
                out.sources.push(None);
            }
            let mut lines = Vec::new();
            let mut start = 0;
            for line in listed.text.split_inclusive('\n') {
                let end = start + line.trim_end_matches(['\n', '\r']).len();
                lines.push((start, end));
                start += line.len();
            }
            for (i, _) in lines.iter().enumerate() {
                let source = listed.lines.get(i).copied().flatten();
                if let Some(s) = source {
                    out.moving.push((s, out.rows.len()));
                }
                out.rows.push((f, u32::try_from(i).ok()));
                out.sources.push(source);
            }
            out.files.push(File {
                name: listed.file,
                text: listed.text,
                lines,
            });
        }
        out
    }

    /// How many rows there are.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether there are none: nothing is made, so nothing is posted.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Row `row`'s text, and its line's number in its file from one, none
    /// for a row naming a file.
    pub fn text(&self, row: usize) -> Option<(&str, Option<usize>)> {
        let &(f, line) = self.rows.get(row)?;
        let file = self.files.get(f as usize)?;
        match line {
            None => Some((file.name.as_str(), None)),
            Some(l) => {
                let &(a, b) = file.lines.get(l as usize)?;
                Some((file.text.get(a..b)?, Some(l as usize + 1)))
            }
        }
    }

    /// The moves row `row`'s line does.
    pub fn source(&self, row: usize) -> Option<Source> {
        self.sources.get(row).copied().flatten()
    }

    /// The first row of operation `op`, by its place in the setup: where
    /// selecting it in the tree scrolls to.
    pub fn first_of(&self, op: usize) -> Option<usize> {
        let i = self.moving.partition_point(|(s, _)| (s.op as usize) < op);
        self.moving
            .get(i)
            .filter(|(s, _)| s.op as usize == op)
            .map(|&(_, row)| row)
    }

    /// The row the machine is on at move `k` of operation `op`: of the
    /// rows that do it, the one `along`, a share of the move from 0 up to
    /// but not 1, is in while it moves, or the last once it is done. Where
    /// no line does it, the last line before it, the one the control last
    /// ran.
    pub fn row_at(&self, op: usize, k: usize, along: Option<f64>) -> Option<usize> {
        let key = |s: &Source| (s.op as usize, s.first as usize);
        let i = self.moving.partition_point(|(s, _)| key(s) <= (op, k));
        let (source, _) = *self.moving.get(i.checked_sub(1)?)?;
        // Every row doing that same move, one after another.
        let first = self.moving.partition_point(|(s, _)| key(s) < key(&source));
        let same = self.moving.get(first..i)?;
        let pick = match along {
            Some(t) if source.has(op, k) => {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    clippy::cast_precision_loss
                )]
                let n = (t.clamp(0.0, 1.0) * same.len() as f64) as usize;
                n.min(same.len() - 1)
            }
            _ => same.len() - 1,
        };
        same.get(pick).map(|&(_, row)| row)
    }

    /// The rows whose text holds `query`, letters of either case alike.
    pub fn find(&self, query: &str) -> Vec<usize> {
        let q = query.as_bytes();
        if q.is_empty() {
            return Vec::new();
        }
        (0..self.rows.len())
            .filter(|&row| {
                self.text(row).is_some_and(|(t, _)| {
                    t.as_bytes()
                        .windows(q.len())
                        .any(|w| w.eq_ignore_ascii_case(q))
                })
            })
            .collect()
    }
}

/// Which move of which operation the playhead `p` is at in `scene`, and how
/// far along it, while it is in the middle of one: the move it is making, or,
/// standing at a move's end, that move; at its very start, the first
/// operation's first move.
pub fn playhead_move(scene: &Scene, p: Playhead) -> Option<(usize, usize, Option<f64>)> {
    let last = scene.segments.len().checked_sub(1)?;
    let (segment, along) = if p.shown > last {
        (last, None)
    } else if p.fraction > 0.0 {
        (p.shown, Some(p.fraction))
    } else if p.shown == 0 {
        let op = scene.segments.first()?.op as usize;
        return Some((op, 0, None));
    } else {
        (p.shown - 1, None)
    };
    let op = scene.segments.get(segment)?.op as usize;
    let first = scene.ops.get(op)?.first;
    Some((op, segment - first + 1, along))
}

/// Where a line doing `source` puts the playhead in `scene`: at the end of
/// the last move it does, stopped there; for an operation's first move, which
/// is where its tool starts and ends no segment, at the operation's start.
pub fn target(scene: &Scene, source: Source) -> Option<Playhead> {
    let op = scene.ops.get(source.op as usize)?;
    let k = (source.last as usize).min(op.count);
    Some(Playhead::at(op.first + k))
}

/// The setup's program in the tab, and how it is looked at.
#[derive(Debug, Default)]
pub struct Program {
    /// What it was last asked to be posted from.
    asked: Option<PostedFrom>,
    /// Its rows, once posted, or why it could not be.
    posted: Option<Result<Rows, String>>,
    /// What is searched for.
    search: String,
    /// What was last searched for, and the rows found.
    found: (String, Vec<usize>),
    /// Which of those was last gone to.
    at_found: Option<usize>,
    /// The row clicked last, and where it put the playhead: lit while the
    /// playhead is still there, whichever of a move's rows it is.
    clicked: Option<(usize, Playhead)>,
    /// The row lit last frame, to keep in sight when it changes.
    lit_was: Option<usize>,
    /// The operation the tree had selected last frame.
    tree_was: Option<usize>,
    /// A row to scroll to next.
    scroll_to: Option<usize>,
    /// The rows in sight last frame.
    seen: std::ops::Range<usize>,
    /// Where the scroll area was drawn last frame, by the id of the ui
    /// holding it, and how far down it was scrolled:
    /// the narrow dock draws the tab elsewhere, in an area of its own,
    /// which takes it up where the other left it.
    area: Option<(egui::Id, f32)>,
    /// The move the lit row does, drawn lit in the view, by its row.
    lit: Option<(usize, u64, Highlight)>,
    /// Whether the tab is shown in the dock: only then is its line's move
    /// lit in the view.
    shown: bool,
    /// Where *Resume from here…* asked a program to resume, until the dock
    /// takes it ([`Program::take_resume`]).
    resume: Option<camcraft_session::ResumeAt>,
}

/// What a program is posted from.
#[derive(Debug)]
struct PostedFrom {
    /// Which asking it is, to tell its answer from that of one before it.
    asking: u64,
    /// The run, by its scene's key.
    run: u64,
    job: Job,
}

impl Program {
    /// Whether the setup's run is to be posted from `job`: it has a run, and
    /// its program was not asked of that run and that job.
    pub fn wanted(state: &SetupState, job: &Job) -> bool {
        let Some(ran) = &state.ran else {
            return false;
        };
        state
            .program
            .asked
            .as_ref()
            .is_none_or(|from| from.run != ran.scene_key || from.job != *job)
    }

    /// The setup's run is being posted from `job`: what was shown of
    /// another goes.
    pub fn ask(state: &mut SetupState, job: Job) {
        let Some(run) = state.ran.as_ref().map(|r| r.scene_key) else {
            return;
        };
        let p = &mut state.program;
        p.asked = Some(PostedFrom {
            asking: crate::document::next_key(),
            run,
            job,
        });
        p.posted = None;
        p.found = (String::new(), Vec::new());
        p.at_found = None;
        p.clicked = None;
        p.lit_was = None;
        p.lit = None;
    }

    /// The answer to asking `asking`: kept where nothing was asked for since.
    pub fn posted(state: &mut SetupState, asking: u64, posted: Result<Rows, String>) {
        let p = &mut state.program;
        if p.asked.as_ref().is_some_and(|from| from.asking == asking) {
            p.posted = Some(posted);
            // Shown again from the tree's selection, as it stands.
            p.tree_was = None;
        }
    }

    /// Which asking is the last, and the job it is to be posted from.
    pub fn asked(&self) -> Option<(u64, &Job)> {
        self.asked.as_ref().map(|from| (from.asking, &from.job))
    }

    /// Say whether the tab is shown in the dock.
    pub fn set_shown(&mut self, shown: bool) {
        self.shown = shown;
    }

    /// Where *Resume from here…* asked a program to resume, once: the move
    /// under the playhead when it was pressed ([decision 0124]).
    ///
    /// [decision 0124]: ../../../../docs/decisions/0124-resuming-a-program.md
    pub fn take_resume(&mut self) -> Option<camcraft_session::ResumeAt> {
        self.resume.take()
    }

    /// Its rows, once posted.
    pub fn rows(&self) -> Option<&Rows> {
        self.posted.as_ref()?.as_ref().ok()
    }

    /// The row lit: the one clicked, while the playhead is where it put it;
    /// else the one the machine is on at the playhead.
    pub fn lit_row(state: &SetupState) -> Option<usize> {
        let rows = state.program.rows()?;
        let at = state.view.at;
        if let Some((row, p)) = state.program.clicked
            && p == at
        {
            return Some(row);
        }
        let scene = &state.ran.as_ref()?.scene;
        let (op, k, along) = playhead_move(scene, at)?;
        rows.row_at(op, k, along)
    }

    /// Row `row` clicked: the playhead stops at the end of the move it does
    /// ([`target`]), and the row is lit. A row that moves nothing is only
    /// lit.
    pub fn click(state: &mut SetupState, row: usize) {
        let source = state.program.rows().and_then(|r| r.source(row));
        let to = state
            .ran
            .as_ref()
            .zip(source)
            .and_then(|(ran, s)| target(&ran.scene, s));
        if let Some(to) = to {
            crate::playback::go_to(state, to.shown);
        }
        state.program.clicked = Some((row, state.view.at));
    }

    /// The move the lit row does, to draw lit in the view while the setup is
    /// simulated: its lines and its end.
    pub fn lit_move(state: &SetupState) -> Option<(u64, &Highlight)> {
        let p = &state.program;
        p.lit
            .as_ref()
            .filter(|_| p.shown)
            .map(|(_, key, h)| (*key, h))
    }

    /// Keep what the view lights with the lit row, `row`.
    fn light(state: &mut SetupState, row: Option<usize>) {
        if state.program.lit.as_ref().map(|(r, ..)| *r) == row {
            return;
        }
        let highlight = row.and_then(|row| {
            let source = state.program.rows()?.source(row)?;
            Some((row, next_key(), drawn(&state.ran.as_ref()?.scene, source)?))
        });
        state.program.lit = highlight;
    }
}

/// How finely an arc is drawn lit, in pieces.
const ARC_PIECES: u32 = 24;

/// The moves `source` does in `scene`, as lines lit in the view, and where
/// they end; an operation's first move, which ends no segment, as where it
/// starts.
fn drawn(scene: &Scene, source: Source) -> Option<Highlight> {
    let op = scene.ops.get(source.op as usize)?;
    let mut lines = Vec::new();
    let mut end: Option<DVec3> = None;
    for k in (source.first as usize).max(1)..=(source.last as usize).min(op.count) {
        let s = scene.segments.get(op.first + k - 1)?;
        let pieces = match s.kind {
            camcraft_toolpath::path::toolpath::MoveKind::Linear => 1,
            camcraft_toolpath::path::toolpath::MoveKind::Arc(_) => ARC_PIECES,
        };
        let mut a = s.a;
        for i in 1..=pieces {
            let b = s.point_at(f64::from(i) / f64::from(pieces));
            lines.push(Outline {
                a,
                b,
                kind: OutlineKind::Selected,
            });
            a = b;
        }
        end = Some(s.b);
    }
    let end = end.or_else(|| Some(scene.segments.get(op.first)?.a))?;
    Some(Highlight {
        faces: Vec::new(),
        lines,
        markers: vec![end],
    })
}

/// The program tab: the search over it, what it is posted as, and its lines,
/// for setup `state`, with `tree` the operation of it the tree has selected.
pub fn show(ui: &mut egui::Ui, state: &mut SetupState, tree: Option<usize>) {
    let lit = Program::lit_row(state);
    Program::light(state, lit);
    // The move the playhead is on, or has just made: where a program
    // resumed from here starts, so nothing of that move is left uncut.
    let here = state
        .ran
        .as_ref()
        .and_then(|r| playhead_move(&r.scene, state.view.at))
        .map(|(op, at, _)| camcraft_session::ResumeAt { op, at });
    let p = &mut state.program;
    // The lit row changed, by playing or anything else that moves the
    // playhead: kept in sight.
    if lit != p.lit_was {
        p.lit_was = lit;
        if let Some(row) = lit
            && !p.seen.contains(&row)
        {
            p.scroll_to = Some(row);
        }
    }
    // The tree's selection changed to an operation: its first line, though
    // selecting it moved the playhead to its end in the same frame.
    if tree != p.tree_was {
        p.tree_was = tree;
        if let Some(row) = tree.and_then(|op| p.rows()?.first_of(op)) {
            p.scroll_to = Some(row);
        }
    }
    search_bar(ui, p, here);
    ui.add_space(theme::SPACE_2);
    let said = match &p.posted {
        None => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(widgets::hint_text("Posting the program."));
            });
            return;
        }
        Some(Err(why)) => {
            ui.colored_label(
                widgets::Level::Err.color(),
                format!("The program could not be posted: {why}"),
            );
            return;
        }
        Some(Ok(rows)) if rows.is_empty() => {
            ui.label(widgets::hint_text(
                "Nothing is made in this setup, so there is no program.",
            ));
            return;
        }
        Some(Ok(rows)) => rows.said.clone(),
    };
    ui.label(widgets::hint_text(said));
    ui.add_space(theme::SPACE_2);
    if let Some(row) = lines(ui, p, lit) {
        Program::click(state, row);
    }
}

/// The search box, how many rows it finds, and going from one to the next;
/// at its right, *Resume from here…*, at `here`, the move under the
/// playhead, once the program is posted.
fn search_bar(ui: &mut egui::Ui, p: &mut Program, here: Option<camcraft_session::ResumeAt>) {
    let posted = p.rows().is_some_and(|r| !r.is_empty());
    ui.horizontal(|ui| {
        resume_button(ui, p, here.filter(|_| posted));
        ui.label(
            Icon::Search
                .text(16.0)
                .color(theme::egui_color(theme::text_3())),
        );
        let typed = ui.add(
            field::filter(&mut p.search)
                .hint("Search the program")
                .width(220.0),
        );
        let enter = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        // Looked for once there is a program to look in, as while it is being
        // posted again there is none.
        let Some(rows) = p.rows() else {
            return;
        };
        if p.found.0 != p.search {
            p.found = (p.search.clone(), rows.find(&p.search));
            p.at_found = None;
            // The first found at or after what is in sight.
            let from = p.seen.start;
            let next = p
                .found
                .1
                .iter()
                .position(|&r| r >= from)
                .or((!p.found.1.is_empty()).then_some(0));
            go_found(p, next);
        }
        if p.search.is_empty() {
            return;
        }
        let n = p.found.1.len();
        let said = match (n, p.at_found) {
            (0, _) => "Not found".to_string(),
            (n, Some(i)) => format!("{} of {n}", i + 1),
            (n, None) => format!("{n} found"),
        };
        ui.label(widgets::hint_text(said));
        ui.add_enabled_ui(n > 0, |ui| {
            if widgets::icon_button(ui, Icon::ChevronUp, "the line found before").clicked() {
                let i = p.at_found.map_or(n - 1, |i| (i + n - 1) % n);
                go_found(p, Some(i));
            }
            if widgets::icon_button(ui, Icon::ChevronDown, "the next line found").clicked() || enter
            {
                let i = p.at_found.map_or(0, |i| (i + 1) % n);
                go_found(p, Some(i));
            }
        });
        if widgets::icon_button(ui, Icon::X, "clear the search").clicked() {
            p.search.clear();
        }
    });
}

/// *Resume from here…*, at the right of the line it is drawn in: asks a
/// program that resumes the setup at `here`, the move under the playhead,
/// where there is one.
fn resume_button(ui: &mut egui::Ui, p: &mut Program, here: Option<camcraft_session::ResumeAt>) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let hover = match here {
            Some(at) => format!(
                "Write a program that starts at move {} of operation {}, the move under the \
                 playhead, and does the rest of this program. Where that move is partway into \
                 a hole, a plunge, a ramp or a helix, it starts where that began.",
                at.at,
                at.op + 1
            ),
            None => "Generate the setup and post its program first.".to_string(),
        };
        let pressed = ui
            .add_enabled(
                here.is_some(),
                egui::Button::new(egui::RichText::new("Resume from here…").size(theme::TEXT_SM)),
            )
            .on_hover_text(&hover)
            .on_disabled_hover_text(&hover)
            .clicked();
        if pressed {
            p.resume = here;
        }
    });
}

/// Go to the `i`th row found.
fn go_found(p: &mut Program, i: Option<usize>) {
    p.at_found = i;
    if let Some(&row) = i.and_then(|i| p.found.1.get(i)) {
        p.scroll_to = Some(row);
    }
}

/// The lines, only those in sight laid out, `lit` marked, the rows found
/// marked fainter: the row clicked, if one was.
fn lines(ui: &mut egui::Ui, p: &mut Program, lit: Option<usize>) -> Option<usize> {
    let scroll = p.scroll_to.take();
    let rows = p.rows()?;
    let font = egui::FontId::monospace(theme::TEXT_SM);
    let height = ui.fonts_mut(|f| f.row_height(&font)) + 2.0;
    let count = rows.len();
    // The line numbers' column, as wide as the longest.
    let digits = count.to_string().len();
    #[allow(clippy::cast_precision_loss)]
    let gutter = ui.fonts_mut(|f| f.glyph_width(&font, '0')) * digits as f32 + theme::SPACE_4;
    #[allow(unused_mut)]
    let mut area = egui::ScrollArea::vertical()
        .id_salt("dock-program")
        .auto_shrink([false, false]);
    let id = ui.id();
    if let Some((was, offset)) = p.area
        && was != id
    {
        area = area.vertical_scroll_offset(offset);
    }
    if let Some(row) = scroll
        && !p.seen.contains(&row)
    {
        // A few rows above it in sight, so it is not at the very edge.
        #[allow(clippy::cast_precision_loss)]
        let above = row.saturating_sub(3) as f32;
        area = area.vertical_scroll_offset(above * height);
    }
    let found = &p.found.1;
    let at_found = p.at_found.and_then(|i| found.get(i)).copied();
    let mut clicked = None;
    // Each row drawn and where, for a picture to click one.
    #[cfg(all(test, feature = "ui-snapshots"))]
    let mut drawn: Vec<(usize, egui::Rect)> = Vec::new();
    // Rows one under the other with no gap, so the row at an offset is
    // where show_rows takes it to be.
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    let output = area.show_rows(ui, height, count, |ui, range| {
        let width = ui.available_width();
        for row in range.clone() {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
            let Some((text, number)) = rows.text(row) else {
                continue;
            };
            #[cfg(all(test, feature = "ui-snapshots"))]
            drawn.push((row, rect));
            let painter = ui.painter();
            let ground = if lit == Some(row) {
                Some(theme::selection().color())
            } else if at_found == Some(row) || found.binary_search(&row).is_ok() {
                Some(theme::accent_subtle().color())
            } else if response.hovered() {
                Some(theme::hover_overlay().color())
            } else {
                None
            };
            if let Some(ground) = ground {
                painter.rect_filled(rect, 0.0, ground);
            }
            let y = rect.center().y;
            match number {
                Some(n) => {
                    painter.text(
                        egui::pos2(rect.left() + gutter - theme::SPACE_3, y),
                        egui::Align2::RIGHT_CENTER,
                        n.to_string(),
                        font.clone(),
                        theme::egui_color(theme::text_4()),
                    );
                    painter.text(
                        egui::pos2(rect.left() + gutter, y),
                        egui::Align2::LEFT_CENTER,
                        text,
                        font.clone(),
                        theme::egui_color(theme::text_1()),
                    );
                }
                None => {
                    painter.text(
                        egui::pos2(rect.left() + theme::SPACE_2, y),
                        egui::Align2::LEFT_CENTER,
                        text,
                        egui::FontId::new(
                            theme::TEXT_SM,
                            egui::FontFamily::Name(theme::SEMIBOLD.into()),
                        ),
                        theme::egui_color(theme::text_2()),
                    );
                }
            }
            if response.clicked() {
                clicked = Some(row);
            }
        }
        range
    });
    ui.spacing_mut().item_spacing.y = spacing;
    // Where it is, which rows are in sight, and where each is drawn, for a
    // picture to click one.
    #[cfg(all(test, feature = "ui-snapshots"))]
    ui.data_mut(|d| {
        d.insert_temp(
            egui::Id::new("program-rows"),
            (output.inner_rect, output.inner.clone(), drawn),
        );
    });
    p.seen = output.inner;
    p.area = Some((id, output.state.offset.y));
    clicked
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
