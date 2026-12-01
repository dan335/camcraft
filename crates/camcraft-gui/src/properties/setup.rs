//! A setup's panel: what it machines and from what (Parts), how the part sits and
//! where zero is (Position), and what the machine is told (Post).

use camcraft_core::job::{Programs, Setup};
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
    let mut chosen = None;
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
        _ => chosen = post(ui, &mut d, (name, s), (&job_machines, libraries), actions),
    }
    d.apply(s);
    // A machine of the library or the System ones is copied into the job, as
    // a tool is, so the job checks with what it was verified with.
    match chosen {
        Some(MachineChoice::NotSaid) => s.machine = None,
        Some(MachineChoice::Job(own)) => s.machine = Some(own),
        Some(MachineChoice::Copy(hint, machine)) => {
            let as_name = doc.adopt_machine(&hint, &machine);
            if let Some(s) = doc.setup_mut(name) {
                s.machine = Some(as_name);
            }
        }
        None => {}
    }
    // How the machine moves: the job's machine itself, whichever setup it is
    // edited from.
    let machine = doc.setup(name).and_then(|s| s.machine.clone());
    if page == POST
        && let Some(machine) = machine.and_then(|m| doc.job.machines.get_mut(&m))
    {
        ui.add_space(theme::SPACE_4);
        motion_card(
            ui,
            m,
            &mut machine.motion,
            "Shared by every setup cut on this machine.",
        );
    }
}

/// Setup `name`'s Post tab, `s`: its work offset, its post and the machine it
/// is cut on, one of the job's, named in `job`, or of `libraries`. Which
/// machine was chosen, if one was.
fn post(
    ui: &mut egui::Ui,
    d: &mut Defaults<Setup>,
    (name, s): (&str, &mut Setup),
    (job, libraries): (&[String], Libraries<'_>),
    actions: &mut Vec<PropAction>,
) -> Option<MachineChoice> {
    let mut chosen = None;
    form(ui, "setup-post", |ui| {
        d.row(ui, &topics::WCS, "wcs", |ui| {
            let offsets: Vec<_> = (54..=59).collect();
            widgets::select(ui, "wcs", &mut s.wcs, &offsets, |w| format!("G{w}"));
        });
        d.row(ui, &topics::POST, "post", |ui| {
            let builtin: Vec<String> = camcraft_session::builtin_posts()
                .map(str::to_string)
                .collect();
            widgets::select(ui, "post", &mut s.post, &builtin, String::clone);
            if widgets::button(ui, Variant::Secondary, Size::Sm, None, "File…")
                .on_hover_text("a machine profile of your own")
                .clicked()
            {
                actions.push(PropAction::ProfileFile(name.to_string()));
            }
        });
        d.row(ui, &topics::PROGRAMS, "programs", |ui| {
            widgets::select(
                ui,
                "programs",
                &mut s.programs,
                &[Programs::PerSetup, Programs::PerOperation],
                |p| programs_label(*p).to_string(),
            );
        });
        d.row(ui, &topics::MACHINE, "machine", |ui| {
            chosen = machine_select(ui, s.machine.as_deref(), job, libraries);
        });
    });
    chosen
}

/// How a setup's programs are written, in plain words.
fn programs_label(p: Programs) -> &'static str {
    match p {
        Programs::PerSetup => "One for the whole setup",
        Programs::PerOperation => "One per operation",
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
