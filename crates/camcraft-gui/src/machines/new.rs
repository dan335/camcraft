//! Making a machine: the one dialog that asks what it is called and what post
//! processor writes its programs, and nothing else ([decision 0136]). Both are
//! asked for: no post processor is taken for granted, as a program written for
//! another controller can move the machine otherwise than it was checked. The
//! rest is filled in later, or never, in the machine library.
//!
//! [decision 0136]: ../../../../docs/decisions/0136-machines-and-their-programs.md

use camcraft_job::Machine;
use camcraft_session::library::new_id;
use eframe::egui;

use super::{MachineManager, Said};
use camcraft_ui::field;
use camcraft_ui::field::choice;
use camcraft_ui::help::topics::machine as topics;
use camcraft_ui::theme;
use camcraft_ui::widgets::{self, Size, Variant, form, hint};

/// The job a machine is made for, to be put into it once made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadeFor {
    /// The job.
    pub doc: crate::worker::DocId,
    /// The machine of the job it takes the place of, or, for none, it is one
    /// more.
    pub instead: Option<String>,
}

/// A machine being made: what has been said of it.
#[derive(Debug, Clone, Default)]
pub struct NewMachine {
    pub(super) name: String,
    /// Its post processor: a built-in one's name, or a file.
    pub(super) post: Option<String>,
    pub(super) made_for: Option<MadeFor>,
    /// The name field has been given the keyboard.
    pub(super) focused: bool,
}

/// What a post processor's programs are like on the machine, in a sentence:
/// whether its tools are changed inside a program. None for a file's, not read
/// here.
fn about_post(post: &str) -> Option<&'static str> {
    camcraft_session::is_builtin_post(post)
        .then(|| camcraft_session::changes_tools(post, None))
        .flatten()
        .map(|changes| {
            if changes {
                "Tool changes are written inside each program."
            } else {
                "This controller can't change tools inside a program, so you get one file for \
                 each tool. Fit and zero each tool before you start its file."
            }
        })
}

impl MachineManager {
    /// Ask for a new machine, for job `made_for` to use once it is made, or for
    /// the library alone.
    pub fn ask_for_new(&mut self, made_for: Option<MadeFor>) {
        self.making = Some(NewMachine {
            made_for,
            ..NewMachine::default()
        });
    }

    /// Why the machine being made cannot be made as it stands: none where it
    /// can be.
    pub(super) fn not_made_yet(&self, new: &NewMachine) -> Option<String> {
        let name = new.name.trim();
        if self.library_error.is_some() {
            Some("The machine library could not be read.".into())
        } else if name.is_empty() {
            Some("Give the machine a name.".into())
        } else if self.library.edited.contains_key(name) {
            Some(format!("You already have a machine called '{name}'."))
        } else if new.post.is_none() {
            Some("Choose a post processor.".into())
        } else {
            None
        }
    }

    /// Make the machine `new` says, save it and select it; and leave it for the
    /// job it is for to use ([`MachineManager::made`]).
    pub(super) fn make(&mut self, new: NewMachine) {
        let Some(post) = new
            .post
            .clone()
            .filter(|_| self.not_made_yet(&new).is_none())
        else {
            return;
        };
        let name = new.name.trim().to_string();
        let machine = Machine {
            id: Some(new_id()),
            post,
            ..Machine::default()
        };
        // What is being edited in the window is a step of its own.
        self.library.checkpoint();
        self.library.edit().insert(name.clone(), machine);
        self.library.checkpoint();
        self.save_library();
        self.message = Some(Said::ok(format!("made '{name}'")));
        self.select(Some(name.clone()));
        if let Some(made_for) = new.made_for {
            self.made = Some((name, made_for));
        }
    }

    /// The dialog that asks for a new machine, over everything, while one is
    /// being made.
    pub(super) fn show_new(&mut self, ctx: &egui::Context) {
        let Some(mut new) = self.making.take() else {
            return;
        };
        let why_not = self.not_made_yet(&new);
        let taken = self.library.edited.contains_key(new.name.trim());
        let (mut make, mut cancel, mut file) = (false, false, false);
        let modal = egui::Modal::new(egui::Id::new("new machine")).show(ctx, |ui| {
            ui.set_width(420.0);
            widgets::dialog(
                ui,
                "New machine",
                |ui| {
                    form(ui, "new-machine", |ui| {
                        widgets::row(ui, &topics::NAME, |ui| {
                            let r = ui.add(
                                field::text(&mut new.name)
                                    .hint("e.g. Shop router")
                                    .width(240.0),
                            );
                            if !std::mem::replace(&mut new.focused, true) {
                                r.request_focus();
                            }
                        });
                        widgets::row(ui, &topics::POST, |ui| {
                            let shown = new.post.as_deref().map(super::post_label);
                            let shown = shown.unwrap_or_else(|| "Choose…".into());
                            choice::Select::new("new machine post", shown)
                                .width(180.0)
                                .truncate()
                                .show(ui, |list| {
                                    for post in camcraft_session::builtin_posts() {
                                        if list.option(new.post.as_deref() == Some(post), post) {
                                            new.post = Some(post.to_string());
                                        }
                                    }
                                });
                            file = widgets::button(ui, Variant::Secondary, Size::Sm, None, "File…")
                                .on_hover_text("use a machine profile you made")
                                .clicked();
                        });
                    });
                    ui.add_space(theme::SPACE_4);
                    if taken {
                        widgets::error(ui, why_not.as_deref().unwrap_or_default());
                    } else if let Some(about) = new.post.as_deref().and_then(about_post) {
                        hint(ui, about);
                    } else {
                        hint(
                            ui,
                            "The post processor writes programs in your controller's language. \
                             Choose the one for the controller on this machine.",
                        );
                    }
                },
                |ui| {
                    let create = ui
                        .add_enabled_ui(why_not.is_none(), |ui| {
                            widgets::button(ui, Variant::Primary, Size::Md, None, "Create")
                        })
                        .inner
                        .on_disabled_hover_text(why_not.clone().unwrap_or_default());
                    make = create.clicked();
                    cancel =
                        widgets::button(ui, Variant::Ghost, Size::Md, None, "Cancel").clicked();
                },
            );
        });
        if file {
            self.profile_requested = Some(None);
        }
        if make {
            self.make(new);
        } else if !cancel && !modal.should_close() {
            self.making = Some(new);
        }
    }
}
