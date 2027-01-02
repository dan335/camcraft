//! The window with no job open: New job, Open job…, the jobs opened lately,
//! and, where opening one failed, why and what to do ([`super::opening`]).

use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use eframe::egui;

use super::App;
use super::opening::{self, Asked};
use crate::document::Level;
use crate::file_dialog::FileRequest;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon, Size, Variant};

/// How wide the start screen's list and what it says are, at the most: a
/// dialog's width, so a long path wraps rather than running across the
/// window.
const COLUMN: f32 = widgets::WINDOW_WIDTH;

/// The person's home folder, asked of the system once.
fn home() -> Option<&'static Path> {
    static HOME: OnceLock<Option<PathBuf>> = OnceLock::new();
    HOME.get_or_init(|| directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()))
        .as_deref()
}

/// Whether `a` and `b` name the same part of a path: on Windows, in either
/// case, as Windows compares names.
fn same_part(a: &Component<'_>, b: &Component<'_>) -> bool {
    if cfg!(windows) {
        let lower = |c: &Component<'_>| c.as_os_str().to_string_lossy().to_lowercase();
        std::mem::discriminant(a) == std::mem::discriminant(b) && lower(a) == lower(b)
    } else {
        a == b
    }
}

/// `path` as a person reads it: whole, and under `home` begun with `~`.
pub(super) fn shown_from(path: &Path, home: Option<&Path>) -> String {
    let tidy = camcraft_session::files::fs::tidy(path);
    if let Some(home) = home {
        let home = camcraft_session::files::fs::tidy(home);
        let mut parts = tidy.components();
        let under = home
            .components()
            .all(|h| parts.next().is_some_and(|p| same_part(&h, &p)));
        if under {
            let rest = parts.as_path();
            return if rest.as_os_str().is_empty() {
                "~".into()
            } else {
                format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display())
            };
        }
    }
    tidy.display().to_string()
}

/// [`shown_from`] the person's own home folder.
pub(super) fn shown(path: &Path) -> String {
    shown_from(path, home())
}

/// A file's name, or the whole path where it has none.
pub(super) fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The folder the file `path` names is in, whole.
pub(super) fn folder_of(path: &Path) -> PathBuf {
    camcraft_session::files::fs::tidy(path)
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf)
}

// ---- the list ---------------------------------------------------------------

/// Put `path` first in the list `recent`, made whole and plain
/// ([`camcraft_session::files::fs::tidy`]), in place of the same file under any
/// other name of it there: written with `/` or `\`, in another case on
/// Windows, relative to the folder the app was started in, with `.` or `..`
/// in it, or with the `\\?\` Windows puts before a path it has resolved
/// ([`camcraft_session::files::fs::named`]). Nothing is asked of the file system,
/// which may be a share asleep: a drive letter and the share it stands for
/// are two names only the file system can tie, and stay two rows, as they
/// would be two tabs.
pub(super) fn remember(recent: &mut Vec<PathBuf>, path: &Path) {
    let path = camcraft_session::files::fs::tidy(path);
    forget(recent, &path);
    recent.insert(0, path);
    recent.truncate(super::RECENT);
}

/// Take the file `path` names off the list `recent`.
pub(super) fn forget(recent: &mut Vec<PathBuf>, path: &Path) {
    let named = camcraft_session::files::fs::named(path);
    recent.retain(|p| camcraft_session::files::fs::named(p) != named);
}

/// The list as an earlier build kept it, which kept a file once for each
/// way it was written: each path made whole and plain, and each file once,
/// where it came first.
pub(super) fn tidied(kept: &[PathBuf]) -> Vec<PathBuf> {
    let mut recent = Vec::new();
    for path in kept.iter().rev() {
        remember(&mut recent, path);
    }
    recent
}

/// `folder`, as shown ([`shown_from`]), shortened in the middle until
/// `fits` takes it: its start (the share, the drive, the root or `~`), `…`,
/// and as many of its last folders as fit, the last one at least.
pub(super) fn shorten(folder: &str, fits: &dyn Fn(&str) -> bool) -> String {
    if fits(folder) {
        return folder.to_string();
    }
    let sep = std::path::MAIN_SEPARATOR;
    let parts: Vec<Component<'_>> = Path::new(folder).components().collect();
    let mut start = PathBuf::new();
    let mut from = 0;
    while let Some(c @ (Component::Prefix(_) | Component::RootDir)) = parts.get(from) {
        start.push(c);
        from += 1;
    }
    if from == 0 && parts.first().is_some_and(|c| c.as_os_str() == "~") {
        start.push("~");
        from = 1;
    }
    let folders: Vec<String> = parts
        .iter()
        .skip(from)
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let mut lead = start.display().to_string();
    if !lead.ends_with(sep) {
        lead.push(sep);
    }
    for keep in (1..folders.len()).rev() {
        let tail = folders
            .get(folders.len() - keep..)
            .unwrap_or_default()
            .join(&sep.to_string());
        let short = format!("{lead}…{sep}{tail}");
        if fits(&short) {
            return short;
        }
    }
    match folders.last() {
        Some(last) if folders.len() > 1 => format!("…{sep}{last}"),
        _ => folder.to_string(),
    }
}

/// Where each job of `recent` is, as its row says it: its folder, `~` for
/// the home folder `home`, shortened to what `fits`; and whether it is
/// whole, to be wrapped. Two rows of one name whose shortened folders would
/// read the same, as two folders differing only in their middle do, show
/// their folders whole, so the two can always be told apart.
pub(super) fn folders_of(
    recent: &[PathBuf],
    home: Option<&Path>,
    fits: &dyn Fn(&str) -> bool,
) -> Vec<(String, bool)> {
    // Each row: its name as Windows or the system compares names, its
    // folder whole, and shortened.
    let rows: Vec<(String, String, String)> = recent
        .iter()
        .map(|p| {
            let whole = shown_from(&folder_of(p), home);
            let short = shorten(&whole, fits);
            let name = name_of(p);
            let name = if cfg!(windows) {
                name.to_lowercase()
            } else {
                name
            };
            (name, whole, short)
        })
        .collect();
    rows.iter()
        .map(|(name, whole, short)| {
            let alike = rows
                .iter()
                .any(|(n, w, s)| n == name && s == short && w != whole);
            if alike {
                (whole.clone(), true)
            } else {
                (short.clone(), short == whole)
            }
        })
        .collect()
}

impl App {
    /// With no job open: what can be done. It scrolls where a long list and
    /// a failure said under it are taller than the window.
    pub(super) fn start_screen(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut asked = None;
        let above = ui.available_height() * 0.25;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(above);
                    // The wordmark: Fira Code at 500, as the design system sets it where a
                    // logo would go.
                    ui.label(
                        egui::RichText::new("camcraft")
                            .family(egui::FontFamily::Name(theme::MONO_MEDIUM.into()))
                            .size(theme::TEXT_LG)
                            .color(theme::egui_color(theme::text_1())),
                    );
                    ui.add_space(theme::SPACE_4);
                    if widgets::button(ui, Variant::Primary, Size::Md, Some(Icon::Plus), "New job")
                        .clicked()
                    {
                        self.new_job();
                    }
                    ui.add_space(theme::SPACE_3);
                    if widgets::button(ui, Variant::Secondary, Size::Md, None, "Open job…")
                        .clicked()
                    {
                        self.dialog.open(FileRequest::OpenJobs);
                    }
                    if !self.worker.idle() {
                        ui.add_space(theme::SPACE_3);
                        ui.spinner();
                    }
                    let width = ui.available_width().min(COLUMN);
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(width);
                            asked = self.recent_list(ui);
                            self.said_cards(ui);
                        },
                    );
                    ui.add_space(theme::SPACE_5);
                })
            });
        if let Some(asked) = asked {
            self.answer_failure(&ctx, asked);
        }
    }

    /// The shared folder, while it is not there, and each warning and failure
    /// in the app's log not yet taken away. What is only for the record is in
    /// the Log.
    fn said_cards(&mut self, ui: &mut egui::Ui) {
        if let Some(folder) = self.shared.missing() {
            ui.add_space(theme::SPACE_5);
            if opening::folder_card(ui, folder, self.shared.still_missing()) {
                self.shared.try_again();
            }
            // Seen here, so not said again over a job opened from here. One
            // still being read, as from the command line, hides this screen.
            self.folder_told |= self.worker.idle();
        }
        for (i, (level, text)) in self.log.iter().enumerate() {
            let level = match level {
                Level::Info => continue,
                Level::Warn => widgets::Level::Warn,
                Level::Error => widgets::Level::Err,
            };
            if self.dismissed.contains(&i) {
                continue;
            }
            ui.add_space(theme::SPACE_3);
            if ui
                .push_id(i, |ui| opening::said_card(ui, level, text))
                .inner
            {
                self.dismissed.insert(i);
            }
        }
    }

    /// The jobs opened lately: on each row a link of its name that opens it,
    /// a × that takes it off the list, and under them, quieter, the folder it
    /// is in, whole on hovering; and what opening one failed of under its
    /// row, or under the list for a job not in it. Tab goes through the
    /// names and the ×s in turn, and Enter opens the name it is on. What was
    /// asked of the failure.
    fn recent_list(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let ctx = ui.ctx().clone();
        let mut asked = None;
        let mut failure_shown = false;
        let mut forgotten = None;
        if !self.recent.is_empty() {
            ui.add_space(theme::SPACE_5);
            ui.label(widgets::section_label("Recent"));
            ui.add_space(theme::SPACE_2);
            let font = egui::FontId::proportional(theme::TEXT_SM);
            let room = ui.available_width();
            let fits = |s: &str| widgets::text_width(ui, s, &font) <= room;
            let folders = folders_of(&self.recent, home(), &fits);
            let quiet = theme::egui_color(theme::text_3());
            // A row's folder close under its name, the rows apart.
            ui.spacing_mut().item_spacing.y = theme::SPACE_1;
            for (path, (folder, whole)) in self.recent.clone().into_iter().zip(folders) {
                let full = path.display().to_string();
                // Its own id, from its file, so the keyboard stays on its
                // name or × while what is drawn above it changes, as the
                // spinner does once it is opened.
                let row = egui::Id::new(("recent job", camcraft_session::files::fs::named(&path)));
                ui.scope_builder(egui::UiBuilder::new().id(row), |ui| {
                    ui.horizontal(|ui| {
                        let cross = theme::CONTROL_SM + ui.spacing().item_spacing.x;
                        let name_room = (ui.available_width() - cross).max(0.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(name_room, theme::CONTROL_SM),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_width(name_room);
                                if ui.link(name_of(&path)).on_hover_text(&full).clicked() {
                                    self.open_job(&ctx, path.clone());
                                }
                            },
                        );
                        if widgets::icon_button(ui, Icon::X, "Remove from the list").clicked() {
                            forgotten = Some(path.clone());
                        }
                    });
                });
                let folder = egui::Label::new(
                    egui::RichText::new(folder)
                        .size(theme::TEXT_SM)
                        .color(quiet),
                );
                let folder = if whole {
                    folder.wrap()
                } else {
                    folder.truncate()
                };
                ui.add(folder).on_hover_text(&full);
                ui.add_space(theme::SPACE_3);
                if self.opening.as_ref().is_some_and(|f| f.is_of(&path)) {
                    ui.add_space(theme::SPACE_2);
                    asked = asked.or(self.failure_card(ui));
                    ui.add_space(theme::SPACE_3);
                    failure_shown = true;
                }
            }
        }
        if !failure_shown && self.opening.is_some() {
            ui.add_space(theme::SPACE_5);
            asked = asked.or(self.failure_card(ui));
        }
        // Only as asked: a job that could not be reached stays, since the
        // place it is in may be back tomorrow, and the file system is not
        // asked from here whether one is still there.
        if let Some(path) = forgotten {
            forget(&mut self.recent, &path);
        }
        asked
    }

    /// The failure said, scrolled into sight the first time it is drawn.
    fn failure_card(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let failed = self.opening.as_mut()?;
        let drawn = ui.scope(|ui| opening::card(ui, failed));
        if !failed.seen {
            ui.scroll_to_rect(drawn.response.rect, None);
            failed.seen = true;
        }
        drawn.inner
    }

    /// Do what was asked of the failure shown: open its job again, or take
    /// it away.
    pub(super) fn answer_failure(&mut self, ctx: &egui::Context, asked: Asked) {
        let Some(failed) = self.opening.take() else {
            return;
        };
        if asked == Asked::TryAgain {
            self.open_job(ctx, failed.path);
        }
    }
}

#[cfg(test)]
mod tests;
