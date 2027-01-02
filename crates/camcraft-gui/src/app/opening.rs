//! A job that could not be opened, said once, in words a person can act on.
//!
//! Opening a job reads one file, and what to do when that fails depends on
//! why: the file is not there any more; the place it is in cannot be reached,
//! or will not let this computer in until it signs in again (a share or a
//! drive not connected, as after a restart); this account may not read it;
//! or it is there and read, and is not a job this build can read. Which it is
//! is told from the error's kind and the system's own code for it, never from
//! its words, which come in the person's language. The system's words are
//! kept, after camcraft's, for whoever needs them.
//!
//! File › Open, Open Recent, the start screen's list and a job named on the
//! command line all open through [`super::App::open_job`], so a failure says
//! the same whichever way it was asked for. One is said at a time: a new
//! attempt takes the last one away, and opening the job it is about does too.

use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

use camcraft_session::SessionError;
use eframe::egui;

use super::start;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Icon, Size, Variant};

/// Why a job could not be opened, as far as what to do about it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cause {
    /// Not there: moved, renamed or deleted, or a folder on the way to it is.
    Gone,
    /// The place it is in would not let this computer in: a share it is not
    /// signed in to, or whose sign-in has run out.
    SignIn,
    /// The place it is in could not be reached: a server, a share or a drive
    /// not connected.
    Unreachable,
    /// This account may not read it.
    NotAllowed,
    /// It was read, and is not a job this build can read.
    NotAJob,
    /// Anything else that stopped it being read.
    Unreadable,
}

/// Why reading a file failed, from the system's code for it where that says
/// more than the kind Rust gives it, and from the kind otherwise. Windows
/// gives a share that refuses this computer's sign-in no kind of its own, and
/// gives a share that cannot be found the kind of a file that is not there.
pub(crate) fn cause_of(e: &io::Error) -> Cause {
    e.raw_os_error()
        .and_then(by_code)
        .unwrap_or_else(|| by_kind(e.kind()))
}

/// [`cause_of`] from the system's own code, on the system this runs on.
fn by_code(code: i32) -> Option<Cause> {
    if cfg!(windows) {
        windows(code)
    } else if cfg!(target_os = "linux") {
        linux(code)
    } else if cfg!(target_os = "macos") {
        macos(code)
    } else {
        None
    }
}

/// A Windows error code (`winerror.h`) that says more than its kind.
pub(crate) fn windows(code: i32) -> Option<Cause> {
    Some(match code {
        // ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND.
        2 | 3 => Cause::Gone,
        // ERROR_ACCESS_DENIED.
        5 => Cause::NotAllowed,
        // ERROR_INVALID_PASSWORD, ERROR_SESSION_CREDENTIAL_CONFLICT,
        // ERROR_NOT_AUTHENTICATED, ERROR_LOGON_FAILURE,
        // ERROR_ACCOUNT_RESTRICTION, ERROR_INVALID_LOGON_HOURS,
        // ERROR_PASSWORD_EXPIRED, ERROR_ACCOUNT_DISABLED,
        // ERROR_LOGON_TYPE_NOT_GRANTED, ERROR_ACCOUNT_EXPIRED,
        // ERROR_PASSWORD_MUST_CHANGE, ERROR_ACCOUNT_LOCKED_OUT.
        86 | 1219 | 1244 | 1326 | 1327 | 1328 | 1330 | 1331 | 1385 | 1793 | 1907 | 1909 => {
            Cause::SignIn
        }
        // ERROR_INVALID_DRIVE, ERROR_NOT_READY, ERROR_REM_NOT_LIST,
        // ERROR_BAD_NETPATH, ERROR_NETWORK_BUSY, ERROR_DEV_NOT_EXIST,
        // ERROR_UNEXP_NET_ERR, ERROR_NETNAME_DELETED, ERROR_BAD_NET_NAME,
        // ERROR_SEM_TIMEOUT, ERROR_BAD_DEVICE, ERROR_CONNECTION_UNAVAIL,
        // ERROR_NO_NET_OR_BAD_PATH, ERROR_NO_NETWORK,
        // ERROR_NETWORK_UNREACHABLE, ERROR_HOST_UNREACHABLE,
        // ERROR_NO_LOGON_SERVERS, ERROR_NOT_CONNECTED.
        15 | 21 | 51 | 53 | 54 | 55 | 59 | 64 | 67 | 121 | 1200 | 1201 | 1203 | 1222 | 1231
        | 1232 | 1311 | 2250 => Cause::Unreachable,
        _ => return None,
    })
}

/// A Linux `errno` that says more than its kind: a share mounted for each
/// user refuses one with no key or a key run out (ENOKEY, EKEYEXPIRED,
/// EKEYREVOKED, EKEYREJECTED); a server gone, or a removable drive's medium,
/// has codes Rust gives no kind of their own (EHOSTDOWN, ENOMEDIUM).
pub(crate) fn linux(code: i32) -> Option<Cause> {
    Some(match code {
        126..=129 => Cause::SignIn,
        112 | 123 => Cause::Unreachable,
        _ => return None,
    })
}

/// A macOS `errno` that says more than its kind: a share's sign-in refused
/// or wanted (EAUTH, ENEEDAUTH), a server gone (EHOSTDOWN).
pub(crate) fn macos(code: i32) -> Option<Cause> {
    Some(match code {
        80 | 81 => Cause::SignIn,
        64 => Cause::Unreachable,
        _ => return None,
    })
}

/// [`cause_of`] from the kind alone.
pub(crate) fn by_kind(kind: io::ErrorKind) -> Cause {
    use io::ErrorKind as K;
    match kind {
        K::NotFound | K::NotADirectory => Cause::Gone,
        K::PermissionDenied => Cause::NotAllowed,
        K::NetworkUnreachable
        | K::HostUnreachable
        | K::NetworkDown
        | K::TimedOut
        | K::StaleNetworkFileHandle
        | K::NotConnected
        | K::ConnectionRefused
        | K::ConnectionReset
        | K::ConnectionAborted => Cause::Unreachable,
        // Read whole, and not text: no job file.
        K::InvalidData => Cause::NotAJob,
        _ => Cause::Unreadable,
    }
}

/// A job that could not be opened: which, why, and what to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenFailed {
    /// The file asked for, as it was asked for.
    pub path: PathBuf,
    pub cause: Cause,
    /// What to do, in a sentence or two.
    pub advice: String,
    /// The system's own words, whole, where it said any: camcraft's own
    /// words about a file that is not a job say all there is.
    pub system: Option<String>,
    /// Whether trying again may work once the person has done what
    /// [`Self::advice`] says.
    pub retry: bool,
    /// Whether it has been drawn, and scrolled into sight, once.
    pub seen: bool,
}

impl OpenFailed {
    /// What opening `path` failing with `e` means to the person.
    pub(crate) fn new(path: PathBuf, e: &SessionError) -> Self {
        let SessionError::JobIo { source, .. } = e else {
            // Read, and not a job, or not one this build can read: those
            // have their own words.
            return Self {
                path,
                cause: Cause::NotAJob,
                advice: sentence(&super::explain(e)),
                system: None,
                retry: false,
                seen: false,
            };
        };
        let cause = cause_of(source);
        let place = place(&path);
        let on_share = share(&path).is_some();
        let advice = match cause {
            Cause::Gone => format!(
                "It is no longer at {}. It may have been moved, renamed or deleted.",
                start::shown(&start::folder_of(&path))
            ),
            Cause::SignIn => format!(
                "This computer is not signed in to {place}. Open it in the file manager, \
                 sign in, then try again."
            ),
            Cause::Unreachable => format!(
                "{place} could not be reached. Open it in the file manager, and sign in if \
                 it asks, then try again."
            ),
            Cause::NotAllowed if on_share => format!(
                "This account is not allowed to read it. If {place} needs another account, \
                 open it in the file manager and sign in with that one, then try again."
            ),
            Cause::NotAllowed => "This account is not allowed to read it.".into(),
            Cause::NotAJob => {
                "It is not a camcraft job. A job file is text, and this file is not.".into()
            }
            Cause::Unreadable => "It could not be read.".into(),
        };
        let retry = matches!(cause, Cause::SignIn | Cause::Unreachable)
            || (cause == Cause::NotAllowed && on_share);
        Self {
            path,
            cause,
            advice,
            system: Some(format!("The reason the system gave: {source}")),
            retry,
            seen: false,
        }
    }

    /// `Could not open part.camcraft`: the file's name alone.
    pub(crate) fn heading(&self) -> String {
        format!("Could not open {}", start::name_of(&self.path))
    }

    /// Whether this is about the file `path` names, however it is written
    /// ([`camcraft_session::files::fs::named`]).
    pub(crate) fn is_of(&self, path: &Path) -> bool {
        camcraft_session::files::fs::named(path) == camcraft_session::files::fs::named(&self.path)
    }
}

/// `text` as a sentence: its first letter capital, a full stop at its end.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let mut out: String = chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}

/// The share `path` is on, `\\server\share`, where it is on one.
fn share(path: &Path) -> Option<String> {
    let tidy = camcraft_session::files::fs::tidy(path);
    let Some(Component::Prefix(prefix)) = tidy.components().next() else {
        return None;
    };
    match prefix.kind() {
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => Some(format!(
            r"\\{}\{}",
            server.to_string_lossy(),
            share.to_string_lossy()
        )),
        _ => None,
    }
}

/// The place that would not let this computer in, or could not be reached,
/// as the person knows it: the share, `\\server\share`, or the drive, `Z:`;
/// elsewhere the job's folder, which is all that is known of it without
/// asking the file system.
pub(crate) fn place(path: &Path) -> String {
    if let Some(share) = share(path) {
        return share;
    }
    let tidy = camcraft_session::files::fs::tidy(path);
    if let Some(Component::Prefix(prefix)) = tidy.components().next()
        && let Prefix::Disk(d) | Prefix::VerbatimDisk(d) = prefix.kind()
    {
        return format!("{}:", char::from(d));
    }
    start::shown(&start::folder_of(path))
}

/// What the person asked of a failure shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asked {
    /// Open the same job again.
    TryAgain,
    /// Take the message away.
    Dismiss,
}

/// What to do and the system's words, wrapped to the width there is: what
/// to do in the body's colour, the path and the system's words quieter
/// under it, the path in mono as paths are.
pub(super) fn body(ui: &mut egui::Ui, failed: &OpenFailed) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(&failed.advice).color(theme::egui_color(theme::text_1())),
        )
        .wrap(),
    );
    ui.add_space(theme::SPACE_2);
    let quiet = theme::egui_color(theme::text_3());
    ui.add(
        egui::Label::new(
            widgets::mono(failed.path.display().to_string(), theme::TEXT_XS).color(quiet),
        )
        .wrap(),
    );
    if let Some(system) = &failed.system {
        ui.add(
            egui::Label::new(
                egui::RichText::new(system)
                    .size(theme::TEXT_SM)
                    .color(quiet),
            )
            .wrap(),
        );
    }
}

/// Mark what `ui` holds as an alert, read out at once by a screen reader:
/// `label` says it whole.
pub(super) fn as_alert(ui: &egui::Ui, label: &str) {
    ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        node.set_role(egui::accesskit::Role::Alert);
        node.set_live(egui::accesskit::Live::Assertive);
        node.set_label(label);
    });
}

/// What an alert of `failed` says: its heading and what to do.
pub(super) fn alert_label(failed: &OpenFailed) -> String {
    format!("{}. {}", failed.heading(), failed.advice)
}

/// Something said on the start screen, as the design system's diagnostic is:
/// a card with an edge in the colour of `level`, `title` at its top and `body`
/// under it. `alert` is what a screen reader says of it. Whether it was
/// taken away, by the × it has where it may be (`dismiss`).
pub(super) fn notice(
    ui: &mut egui::Ui,
    (level, alert): (widgets::Level, &str),
    dismiss: bool,
    title: impl FnOnce(&mut egui::Ui),
    body: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut dismissed = false;
    let frame = egui::Frame::new()
        .fill(theme::egui_color(theme::surface_2()))
        .stroke(egui::Stroke::new(1.0, theme::egui_color(theme::border())))
        .corner_radius(theme::RADIUS_SM)
        .inner_margin(egui::Margin {
            left: 14,
            right: 6,
            top: 6,
            bottom: 10,
        });
    let response = ui
        .scope(|ui| {
            as_alert(ui, alert);
            frame
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if dismiss {
                                dismissed = widgets::icon_button(ui, Icon::X, "Dismiss").clicked();
                            } else {
                                // As tall as one with a ×.
                                ui.add_space(theme::SPACE_2);
                                ui.set_min_height(theme::CONTROL_SM);
                            }
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), title);
                        });
                    });
                    ui.add_space(theme::SPACE_1);
                    ui.spacing_mut().item_spacing.y = theme::SPACE_1;
                    body(ui);
                })
                .response
        })
        .inner;
    let r = response.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_max(r.min, egui::pos2(r.min.x + 2.0, r.max.y)),
        egui::CornerRadius {
            nw: theme::RADIUS_SM,
            sw: theme::RADIUS_SM,
            ne: 0,
            se: 0,
        },
        level.color(),
    );
    dismissed
}

/// `failed` on the start screen: its heading in the error colour, and what
/// to do and the system's words in the ordinary and quiet colours, so it
/// reads as something to do rather than an alarm. A × takes it away, and Try
/// again opens the job again where that may now work.
pub(super) fn card(ui: &mut egui::Ui, failed: &OpenFailed) -> Option<Asked> {
    let level = widgets::Level::Err;
    let mut again = false;
    let dismissed = notice(
        ui,
        (level, &alert_label(failed)),
        true,
        |ui| {
            heading(ui, level, &failed.heading()).on_hover_text(failed.path.display().to_string());
        },
        |ui| {
            body(ui, failed);
            again = failed.retry && try_again(ui);
        },
    );
    if again {
        Some(Asked::TryAgain)
    } else {
        dismissed.then_some(Asked::Dismiss)
    }
}

/// A card's heading, in the colour of `level`.
fn heading(ui: &mut egui::Ui, level: widgets::Level, text: &str) -> egui::Response {
    ui.add(
        egui::Label::new(widgets::medium(text, theme::TEXT_BASE).color(level.color())).truncate(),
    )
}

/// A card's Try again button, at its foot: whether it was pressed.
fn try_again(ui: &mut egui::Ui) -> bool {
    ui.add_space(theme::SPACE_3);
    widgets::button(ui, Variant::Secondary, Size::Sm, None, "Try again").clicked()
}

/// The heading of a shared folder that is not there.
pub(super) const FOLDER_MISSING: &str = "Shared folder not found";

/// What a shared folder not there means, `still` where it was looked for
/// again and was not.
pub(super) fn folder_advice(still: bool) -> String {
    let what = "camcraft is using the tools, machines, themes and settings on this computer \
                until it is back. Nothing you change will overwrite the shared files.";
    let todo = if still {
        "It is still not there. Connect the drive or network folder, then try again. If it has \
         moved, choose it again in Settings."
    } else {
        "Connect the drive or network folder, then try again."
    };
    format!("{what} {todo}")
}

/// The shared folder `folder`, which is not there: shown for as long as it
/// is not, so with no ×. Whether to look again.
pub(super) fn folder_card(ui: &mut egui::Ui, folder: &Path, still: bool) -> bool {
    let level = widgets::Level::Warn;
    let advice = folder_advice(still);
    let mut again = false;
    notice(
        ui,
        (level, &format!("{FOLDER_MISSING}. {advice}")),
        false,
        |ui| {
            heading(ui, level, FOLDER_MISSING);
        },
        |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&advice).color(theme::egui_color(theme::text_1())),
                )
                .wrap(),
            );
            ui.add_space(theme::SPACE_2);
            ui.add(
                egui::Label::new(
                    widgets::mono(folder.display().to_string(), theme::TEXT_XS)
                        .color(theme::egui_color(theme::text_3())),
                )
                .wrap(),
            );
            again = try_again(ui);
        },
    );
    again
}

/// A line of the app's log on the start screen, whole and wrapped, as a
/// sentence: whether it was taken away.
pub(super) fn said_card(ui: &mut egui::Ui, level: widgets::Level, text: &str) -> bool {
    let text = sentence(text);
    let title = match level {
        widgets::Level::Err => "Something went wrong",
        _ => "Please note",
    };
    notice(
        ui,
        (level, &format!("{title}. {text}")),
        true,
        |ui| {
            heading(ui, level, title);
        },
        |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&text).color(theme::egui_color(theme::text_1())),
                )
                .wrap(),
            );
        },
    )
}

#[cfg(test)]
mod tests;
