//! A setup's panel: what it machines and from what (Parts), how the part sits and
//! where zero is (Position), and what the machine is told (Post): the first NC
//! program that writes the setup, shared with every other setup it writes.

use camcraft_core::job::{DEFAULT_POST, Files, NcProgram, OutputSetup, Setup};
use camcraft_core::setup::frame::{Axis, Orientation};
use eframe::egui;

use super::parts::{Names, names};
use super::{PropAction, ViewPicks, cannot_generate, header, renamed, work_zero};
use crate::document::{Document, Selection};
use crate::help::topics::setup as topics;
use crate::machines::choice::{Libraries, MachineChoice, machine_select};
use crate::machines::editor::motion_card;
use crate::picking::slots::Slot;
use crate::ui::defaults::Defaults;
use crate::ui::measure::Measure;
use crate::ui::theme;
use crate::ui::widgets::{self, Size, Tab, Variant, form, hint};

/// Which tab a setup shows: the same for every setup, so moving between them
/// keeps the place.
const TAB: &str = "setup-tab";

/// The setup's tabs, by their place: what it machines and from what, how the
/// part sits and where zero is, and what the machine is told.
const PARTS: usize = 0;
const POSITION: usize = 1;
const POST: usize = 2;

pub(super) fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    name: &str,
    picks: ViewPicks<'_>,
    libraries: Libraries<'_>,
    actions: &mut Vec<PropAction>,
) {
    if doc.setup(name).is_none() {
        doc.selection = Selection::Setups;
        return;
    }
    let id = ui.id().with(("setup", name));
    if let Some(to) = header(
        ui,
        "Setup",
        id,
        name,
        (doc.id, Selection::Setup(name.into())),
    ) {
        let r = doc.rename_setup(name, &to);
        renamed(doc, r);
        return;
    }
    cannot_generate(ui, doc, name);

    // Picking in the view needs the setup laid out: a model and a stock to lay out.
    let laid_out = doc
        .setups
        .get(name)
        .and_then(|s| s.layout.as_ref())
        .is_some_and(|l| l.prepared.is_ok());
    let why_not = (!laid_out).then_some("give the setup a model and a stock first");
    let model_names: Vec<String> = doc.job.models.iter().map(|x| x.name.clone()).collect();
    let stock_names: Vec<String> = doc.job.stocks.iter().map(|x| x.name.clone()).collect();
    let origin_lost = picks
        .shown
        .and_then(|s| s.origin.as_ref())
        .is_some_and(Result::is_err);
    // The machines it can be cut on: the job's own, and those it can copy in.
    let job_machines: Vec<String> = doc.job.machines.keys().cloned().collect();
    // What each setting shows as changed from, and goes back to.
    let Some(def) = doc.setup_defaults(name) else {
        return;
    };
    let Some(s) = doc.setup_mut(name) else {
        return;
    };
    let mut d = Defaults::of(&*s, &def);

    let tabs = [
        Tab::new("Parts")
            .count(s.models.len())
            .flagged(s.models.is_empty() || s.stocks.is_empty()),
        Tab::new("Position").flagged(origin_lost),
        Tab::new("Post"),
    ];
    let picking = match picks.armed {
        Some(Slot::Models { .. } | Slot::Stocks { .. }) => Some(PARTS),
        Some(Slot::WorkZero { .. }) => Some(POSITION),
        _ => None,
    };
    let page = widgets::remembered_tabs(ui, egui::Id::new(TAB), &tabs, 0, picking);
    // Another tab chosen while picking stops it: what is picked is out of sight.
    if picking.is_some_and(|p| p != page) {
        actions.push(PropAction::Disarm);
    }
    match page {
        PARTS => {
            let out = names(
                ui,
                &Names {
                    id: id.with("models"),
                    title: "Models",
                    topic: None,
                    all: &model_names,
                    empty: "None yet: add some to machine them.",
                    pick: Some((
                        Slot::Models {
                            setup: name.to_string(),
                        },
                        why_not,
                    )),
                    more: Some((
                        "Add model files…",
                        PropAction::AddModels(Some(name.to_string())),
                    )),
                    withheld: None,
                },
                &mut s.models,
                picks,
                actions,
            );
            // Taken out, its picks go with it, as removing it from the job
            // takes them: the setup could not read them, and would not run.
            if let Some(model) = out {
                s.take_model_out(&model);
            }
            ui.add_space(theme::SPACE_4);
            names(
                ui,
                &Names {
                    id: id.with("stocks"),
                    title: "Stock",
                    topic: None,
                    all: &stock_names,
                    empty: "None yet: the setup needs material to cut.",
                    pick: Some((
                        Slot::Stocks {
                            setup: name.to_string(),
                        },
                        why_not,
                    )),
                    more: None,
                    withheld: None,
                },
                &mut s.stocks,
                picks,
                actions,
            );
            ui.add_space(theme::SPACE_3);
            hint(
                ui,
                "Each setup starts from its own stock: what one leaves is not carried to the next.",
            );
        }
        POSITION => {
            orientation(ui, &mut d, &mut s.orientation);
            ui.add_space(theme::SPACE_4);
            work_zero::show(ui, &mut d, m, name, &mut s.origin, picks, actions);
        }
        _ => {}
    }
    d.apply(s);
    if page != POST {
        return;
    }
    let Some(k) = doc.job.outputs.iter().position(|o| o.includes(name)) else {
        hint(ui, "No NC program writes this setup, so it is not posted.");
        if widgets::button(ui, Variant::Secondary, Size::Sm, None, "Post it").clicked() {
            crate::document::write_new_setup(&mut doc.job, name);
        }
        return;
    };
    let Some(output) = doc.job.outputs.get_mut(k) else {
        return;
    };
    let chosen = post(ui, (name, output), (&job_machines, libraries), actions);
    // A machine of the library or the System ones is copied into the job, as
    // a tool is, so the job checks with what it was verified with.
    let machine = match chosen {
        Some(MachineChoice::NotSaid) => Some(None),
        Some(MachineChoice::Job(own)) => Some(Some(own)),
        Some(MachineChoice::Copy(hint, machine)) => Some(Some(doc.adopt_machine(&hint, &machine))),
        None => None,
    };
    if let (Some(machine), Some(o)) = (machine, doc.job.outputs.get_mut(k)) {
        o.machine = machine;
    }
    // How the machine moves: the job's machine itself, whichever setup it is
    // edited from.
    let machine = doc.job.outputs.get(k).and_then(|o| o.machine.clone());
    if let Some(machine) = machine.and_then(|m| doc.job.machines.get_mut(&m)) {
        ui.add_space(theme::SPACE_4);
        motion_card(
            ui,
            m,
            &mut machine.motion,
            "Shared by every setup cut on this machine.",
        );
    }
}

/// Setup `name`'s Post tab: NC program `o`, the first that writes it, with
/// its entry for the setup: the work offset it is cut at, and the NC
/// program's post, files and the machine it is cut on, one of the job's,
/// named in `job`, or of `libraries`. Which machine was chosen, if one was.
fn post(
    ui: &mut egui::Ui,
    (name, o): (&str, &mut NcProgram),
    (job, libraries): (&[String], Libraries<'_>),
    actions: &mut Vec<PropAction>,
) -> Option<MachineChoice> {
    let k = o.setups.iter().position(|s| s.name == name)?;
    // What each setting shows as changed from, and goes back to: a new NC
    // program's, and a setup new to it.
    let new = NcProgram {
        files: Files::PerSetup,
        setups: o.setups.clone(),
        ..NcProgram::new(o.name.clone(), DEFAULT_POST)
    };
    let mut d = Defaults::of(&*o, &new);
    let mut entry = o.setups.get(k)?.clone();
    let fresh = OutputSetup {
        file: entry.file.clone(),
        operations: entry.operations.clone(),
        posted: entry.posted.clone(),
        ..OutputSetup::new(name)
    };
    let mut de = Defaults::of(&entry, &fresh);
    let mut chosen = None;
    let others = o.setups.len() - 1;
    hint(
        ui,
        &if others == 0 {
            format!("Posted by NC program '{}'.", o.name)
        } else {
            format!(
                "Posted by NC program '{}', with {others} other setup(s): its post, programs and \
                 machine are theirs too.",
                o.name
            )
        },
    );
    form(ui, "setup-post", |ui| {
        de.row(ui, &topics::WCS, "wcs", |ui| {
            let offsets: Vec<_> = (54..=59).collect();
            widgets::select(ui, "wcs", &mut entry.wcs, &offsets, |w| format!("G{w}"));
        });
        d.row(ui, &topics::POST, "post", |ui| {
            let builtin: Vec<String> = camcraft_session::builtin_posts()
                .map(str::to_string)
                .collect();
            widgets::select(ui, "post", &mut o.post, &builtin, String::clone);
            if widgets::button(ui, Variant::Secondary, Size::Sm, None, "File…")
                .on_hover_text("a machine profile of your own")
                .clicked()
            {
                actions.push(PropAction::ProfileFile(name.to_string()));
            }
        });
        d.row(ui, &topics::PROGRAMS, "files", |ui| {
            widgets::select(
                ui,
                "programs",
                &mut o.files,
                &[Files::PerSetup, Files::PerOperation],
                |p| files_label(*p).to_string(),
            );
        });
        d.row(ui, &topics::MACHINE, "machine", |ui| {
            chosen = machine_select(ui, o.machine.as_deref(), job, libraries);
        });
    });
    de.apply(&mut entry);
    if let Some(e) = o.setups.get_mut(k) {
        *e = entry;
    }
    d.apply(o);
    chosen
}

/// How an NC program's files are written, in plain words.
fn files_label(p: Files) -> &'static str {
    match p {
        Files::PerSetup => "One for the whole setup",
        Files::PerOperation => "One per operation",
    }
}

/// Which way the part sits: the model directions that become the machine's Z and X.
fn orientation(ui: &mut egui::Ui, d: &mut Defaults<Setup>, o: &mut Orientation) {
    let mut turned = None;
    let flipped = o.flipped();
    widgets::card(
        ui,
        Some("Orientation"),
        |ui| {
            if widgets::button(ui, Variant::Ghost, Size::Sm, None, "As modelled").clicked() {
                turned = Some(Orientation::default());
            }
            if widgets::button(ui, Variant::Ghost, Size::Sm, None, "Turn over")
                .on_hover_text("machine the other side: turn the part over about X")
                .clicked()
            {
                turned = Some(flipped);
            }
        },
        |ui| {
            form(ui, "orientation", |ui| {
                d.row(ui, &topics::UP_Z, "orientation.z", |ui| {
                    axis_combo(ui, "orient-z", &mut o.z, None);
                });
                let z = o.z;
                d.row(ui, &topics::ALONG_X, "orientation.x", |ui| {
                    axis_combo(ui, "orient-x", &mut o.x, Some(z));
                });
            });
        },
    );
    if let Some(t) = turned {
        *o = t;
    }
    if o.check().is_err() {
        // The Z choice took X's axis: move X to the next square one.
        if let Some(x) = Axis::ALL
            .into_iter()
            .find(|a| Orientation { z: o.z, x: *a }.check().is_ok())
        {
            o.x = x;
        }
    }
}

fn axis_combo(ui: &mut egui::Ui, id: &str, value: &mut Axis, square_to: Option<Axis>) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(value.label())
        .show_ui(ui, |ui| {
            for a in Axis::ALL {
                let ok = square_to.is_none_or(|z| Orientation { z, x: a }.check().is_ok());
                ui.add_enabled_ui(ok, |ui| {
                    ui.selectable_value(value, a, a.label());
                });
            }
        });
}
