//! A stock's Material card ([decision 0061]): what it is made of, picked from
//! lists by family, the wood where it is one, which way its grain runs, and
//! a steel's grade ([decision 0083]). Nothing on it is a measurement a person
//! has to make: the kind alone is enough, and the rest sharpens what a run
//! says.
//!
//! [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md

use camcraft_core::job::LengthUnit;
use camcraft_core::job::limits::material as limits;
use camcraft_core::job::quantity::Quantity;
use camcraft_core::job::{Family, Grade, Grain, GrainAxis, Material, MaterialKind, Species};
use eframe::egui;

use crate::help::topics::stock as topics;
use crate::ui::field;
use crate::ui::theme;
use crate::ui::widgets::{self, Icon, form, hint};

/// The density a density typed in starts at, kg/m³: a middling hardwood's,
/// for the person to change.
const NEW_DENSITY: f64 = 600.0;

/// The angle a grain at an angle starts at, in degrees.
const NEW_ANGLE: f64 = 45.0;

/// What the Wood row says: not said, a species, or a density typed in.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Wood {
    Unsaid,
    Species(Species),
    Density,
}

/// Which way the grain is said to run, as the Grain row offers it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Runs {
    Unsaid,
    X,
    Y,
    Angle,
}

/// The Material card for a stock made of `material`, where it says, its
/// density shown as a job in `unit` shows one.
pub(super) fn card(ui: &mut egui::Ui, material: &mut Option<Material>, unit: LengthUnit) {
    let said = material.is_some();
    let mut clear = false;
    widgets::topic_card(
        ui,
        &topics::MATERIAL,
        |ui| {
            if said {
                clear = widgets::icon_button(ui, Icon::X, "say nothing of what it is made of")
                    .clicked();
            }
        },
        |ui| {
            let Some(given) = material.as_mut() else {
                hint(
                    ui,
                    "Not said: a run's chips are held to hardwood's chart, and the run says so.",
                );
                ui.add_space(theme::SPACE_3);
                form(ui, "material-start", |ui| {
                    widgets::row_as(ui, "Made of", &topics::KIND, |ui| {
                        if let Some(kind) = kind_select(ui, "material-start", None) {
                            *material = Some(Material::of(kind));
                        }
                    });
                });
                return;
            };
            form(ui, "material", |ui| {
                widgets::row(ui, &topics::KIND, |ui| kind_choice(ui, given));
                if given.kind.is_wood() {
                    widgets::row(ui, &topics::WOOD, |ui| wood_choice(ui, given));
                } else if given.kind.is_metal() {
                    if given.kind.grades().next().is_some() {
                        widgets::row(ui, &topics::GRADE, |ui| grade_choice(ui, given));
                    }
                } else {
                    widgets::row(ui, &topics::DENSITY, |ui| density_choice(ui, given));
                }
                if given.density.is_some() {
                    let label = if given.kind.is_wood() {
                        topics::DENSITY.title
                    } else {
                        ""
                    };
                    widgets::row_as(ui, label, &topics::DENSITY, |ui| {
                        if let Some(d) = given.density.as_mut() {
                            ui.add(
                                field::number(d)
                                    .quantity(Quantity::Density, unit)
                                    .within(limits::DENSITY)
                                    .setting("material.density"),
                            );
                        }
                    });
                }
                if !given.kind.is_metal() {
                    widgets::row(ui, &topics::GRAIN_RUNS, |ui| grain_choice(ui, given));
                }
                if let Some(Grain::Angle(a)) = given.grain.as_mut() {
                    widgets::row(ui, &topics::GRAIN_ANGLE, |ui| {
                        ui.add(
                            field::number(a)
                                .quantity(Quantity::Angle, unit)
                                .within(limits::GRAIN)
                                .setting("material.grain"),
                        );
                    });
                }
            });
            ui.add_space(theme::SPACE_3);
            hint(ui, &what_it_does(given));
        },
    );
    if clear {
        *material = None;
    }
}

/// What a run makes of `m`, said under the card.
fn what_it_does(m: &Material) -> String {
    let chips = if m.kind == MaterialKind::SoftPlastic {
        "No chart of the chips a bit wants was found for soft plastic, so a run does not measure \
         its chips."
            .to_string()
    } else if m.kind.is_metal() {
        let taken = if m.grade.is_none() && m.grade_taken().is_some() {
            ", as its grade is not said"
        } else {
            ""
        };
        format!(
            "A run's chips are held to published charts for {}{taken}, for a tool of the \
             material it says, carbide where it does not.",
            m.name()
        )
    } else {
        format!(
            "A run's chips are held to a bit maker's chart for {}.",
            m.kind.name()
        )
    };
    let density = m
        .density()
        .map(|d| format!(" Its density, {d:.0} kg/m³, is kept for the force a cut takes."))
        .unwrap_or_default();
    let grain = if m.grain.is_some() {
        " Walls cut against the grain are noted."
    } else {
        ""
    };
    format!("{chips}{density}{grain}")
}

/// The kinds of material in a list that drops, by family under a heading
/// each, `current` chosen where there is one, or else a word asking for
/// one: the kind picked, where another is.
fn kind_select(ui: &mut egui::Ui, id: &str, current: Option<MaterialKind>) -> Option<MaterialKind> {
    let mut picked = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(current.map_or("a kind of material…", MaterialKind::name))
        .height(480.0)
        .show_ui(ui, |ui| {
            for family in Family::ALL {
                ui.add_space(theme::SPACE_1);
                ui.label(widgets::section_label(family.name()));
                for kind in family.kinds() {
                    if ui
                        .selectable_label(current == Some(kind), kind.name())
                        .clicked()
                    {
                        picked = Some(kind);
                    }
                }
            }
        });
    picked.filter(|&k| Some(k) != current)
}

/// The kind of material. What does not fit the new kind goes with a change:
/// a species of another kind, a grade of another, and for a metal a density
/// and a grain.
fn kind_choice(ui: &mut egui::Ui, m: &mut Material) {
    let Some(kind) = kind_select(ui, "material-kind", Some(m.kind)) else {
        return;
    };
    m.kind = kind;
    if m.species.is_some_and(|s| s.kind() != kind) {
        m.species = None;
    }
    if m.grade.is_some_and(|g| g.kind() != kind) {
        m.grade = None;
    }
    if kind.is_metal() {
        (m.density, m.grain) = (None, None);
    }
}

/// A steel's grade from its list, or not said: mild is then taken.
fn grade_choice(ui: &mut egui::Ui, m: &mut Material) {
    let options: Vec<Option<Grade>> = std::iter::once(None)
        .chain(m.kind.grades().map(Some))
        .collect();
    let mut picked = m.grade;
    widgets::select(ui, "material-grade", &mut picked, &options, |g| match g {
        None => "not said: mild".to_string(),
        Some(g) => g.name().to_string(),
    });
    m.grade = picked;
}

/// A wood's species from the list of its kind's, or its density typed in.
fn wood_choice(ui: &mut egui::Ui, m: &mut Material) {
    let now = match (m.species, m.density) {
        (Some(s), _) => Wood::Species(s),
        (None, Some(_)) => Wood::Density,
        (None, None) => Wood::Unsaid,
    };
    let options: Vec<Wood> = std::iter::once(Wood::Unsaid)
        .chain(m.kind.species().map(Wood::Species))
        .chain(std::iter::once(Wood::Density))
        .collect();
    let mut picked = now;
    widgets::select(ui, "material-wood", &mut picked, &options, |w| match w {
        Wood::Unsaid => "not said".to_string(),
        Wood::Species(s) => format!("{} ({:.0} kg/m³)", s.name(), s.density()),
        Wood::Density => "density typed in…".to_string(),
    });
    if picked != now {
        match picked {
            Wood::Unsaid => (m.species, m.density) = (None, None),
            Wood::Species(s) => (m.species, m.density) = (Some(s), None),
            Wood::Density => {
                let start = m.species.map_or(NEW_DENSITY, |s| s.density().round());
                (m.species, m.density) = (None, Some(start));
            }
        }
    }
}

/// A board's or plastic's density: not said, or typed in.
fn density_choice(ui: &mut egui::Ui, m: &mut Material) {
    let mut typed = m.density.is_some();
    widgets::select(ui, "material-density", &mut typed, &[false, true], |t| {
        if *t { "typed in…" } else { "not said" }
    });
    if typed != m.density.is_some() {
        m.density = typed.then_some(NEW_DENSITY);
    }
}

/// Which way the grain runs: not said, along X or Y, or at an angle.
fn grain_choice(ui: &mut egui::Ui, m: &mut Material) {
    let now = match m.grain {
        None => Runs::Unsaid,
        Some(Grain::Along(GrainAxis::X)) => Runs::X,
        Some(Grain::Along(GrainAxis::Y)) => Runs::Y,
        Some(Grain::Angle(_)) => Runs::Angle,
    };
    let mut picked = now;
    let options = [Runs::Unsaid, Runs::X, Runs::Y, Runs::Angle];
    widgets::select(ui, "material-grain", &mut picked, &options, |r| match r {
        Runs::Unsaid => "not said",
        Runs::X => "along X",
        Runs::Y => "along Y",
        Runs::Angle => "at an angle…",
    });
    if picked != now {
        m.grain = match picked {
            Runs::Unsaid => None,
            Runs::X => Some(Grain::Along(GrainAxis::X)),
            Runs::Y => Some(Grain::Along(GrainAxis::Y)),
            Runs::Angle => Some(Grain::Angle(NEW_ANGLE)),
        };
    }
}
