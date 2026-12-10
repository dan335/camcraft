//! The window with no job open: New job, Open job…, the jobs opened lately,
//! and, where opening one failed, why and what to do ([`super::opening`]).

use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use eframe::egui;

use super::App;
use super::opening::{self, Asked};
use crate::file_dialog::FileRequest;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon, Size, Variant};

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
    let tidy = camcraft_session::fs::tidy(path);
    if let Some(home) = home {
        let home = camcraft_session::fs::tidy(home);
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
                        },
                    );
                    for (level, text) in &self.log {
                        ui.colored_label(super::log_color(*level), text);
                    }
                    ui.add_space(theme::SPACE_5);
                })
            });
        if let Some(asked) = asked {
            self.answer_failure(&ctx, asked);
        }
    }

    /// The jobs opened lately, each a link that opens it, and what opening
    /// one failed of under its row; a failure of a job not in the list under
    /// the list. What was asked of the failure.
    fn recent_list(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let ctx = ui.ctx().clone();
        let mut asked = None;
        let mut failure_shown = false;
        if !self.recent.is_empty() {
            ui.add_space(theme::SPACE_5);
            ui.label(widgets::section_label("Recent"));
            for path in self.recent.clone() {
                if ui
                    .link(name_of(&path))
                    .on_hover_text(path.display().to_string())
                    .clicked()
                {
                    self.open_job(&ctx, path.clone());
                }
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
