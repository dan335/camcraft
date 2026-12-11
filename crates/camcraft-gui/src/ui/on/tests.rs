use super::*;
use crate::ui::{desktop, theme, themes};

/// The design system's palette and every theme camcraft ships.
#[allow(clippy::expect_used)]
fn palettes() -> Vec<(String, Palette)> {
    let mut all = vec![("camcraft".to_string(), Palette::CAMCRAFT)];
    for (name, text) in themes::BUNDLED {
        let p = desktop::palette_of(text, false).expect("a bundled theme reads");
        all.push(((*name).to_string(), p));
    }
    all
}

/// On every palette, a row of choices says which is chosen by its fill:
/// the chosen piece stands out from the track it lies in, from the panel
/// and from a card, and from a secondary button at rest, which is never
/// taken for it.
#[test]
fn the_chosen_piece_stands_out_from_what_is_round_it() {
    let mut wrong = Vec::new();
    for (name, p) in palettes() {
        let (f, _) = filled(&p);
        for (what, behind) in [
            ("track", track(&p)),
            ("panel", p.surface_1),
            ("card", p.surface_2),
            ("a secondary button", p.surface_3),
        ] {
            let got = contrast(f, behind);
            if got < SEEN {
                wrong.push(format!("{name}: chosen on {what} {got:.2} < {SEEN}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// On every palette, the words of what is on are read on their fill, and
/// stand out from it more than the words of what is off stand out from
/// theirs: a row of choices, and a button that stays lit on the panel and
/// on a card. What is off is still read. Printed, the figures before this
/// rule, egui's own (the accent's words on the accent's quarter tint,
/// beside the first text colour on the panel), and after.
#[test]
fn the_words_of_what_is_on_are_the_strongest() {
    let mut wrong = Vec::new();
    println!(
        "{:18} {:>13} {:>13} | {:>13} {:>13} | {:>13} {:>13}",
        "palette", "before: on", "off", "choice: on", "off", "lit: on", "off"
    );
    for (name, p) in palettes() {
        // As egui drew a selected button: its words in the accent on the
        // accent's tint; the others in the first text colour on the panel.
        let before_on = contrast(p.accent, tint(&p, p.surface_1));
        let before_off = contrast(p.text_1, p.surface_1);
        let (f, words) = filled(&p);
        let choice_on = contrast(words, f);
        let choice_off = contrast(option_off(&p), track(&p));
        let mut lit_figures = (0.0, 0.0);
        for (ground_name, ground) in [("panel", p.surface_1), ("card", p.surface_2)] {
            let (t, w) = lit(&p, ground);
            let on = contrast(w, t);
            let off = contrast(unlit(&p, ground), ground);
            if ground_name == "panel" {
                lit_figures = (on, off);
            }
            if on < READ {
                wrong.push(format!(
                    "{name}: lit words on the {ground_name} {on:.2} < {READ}"
                ));
            }
            if on < off * QUIETER {
                wrong.push(format!(
                    "{name}: lit words on the {ground_name} {on:.2}, unlit {off:.2}"
                ));
            }
            if off < SEEN {
                wrong.push(format!(
                    "{name}: unlit words on the {ground_name} {off:.2} < {SEEN}"
                ));
            }
        }
        println!(
            "{name:18} {before_on:>13.2} {before_off:>13.2} | {choice_on:>13.2} {choice_off:>13.2} | {:>13.2} {:>13.2}",
            lit_figures.0, lit_figures.1
        );
        if choice_on < READ {
            wrong.push(format!("{name}: chosen words {choice_on:.2} < {READ}"));
        }
        if choice_on < choice_off * QUIETER {
            wrong.push(format!(
                "{name}: chosen words {choice_on:.2}, the others' {choice_off:.2}"
            ));
        }
        if choice_off < SEEN {
            wrong.push(format!(
                "{name}: the others' words {choice_off:.2} < {SEEN}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// On every palette, a button that stays lit is told from a secondary
/// button at rest by its edge: the accent's, standing out from the
/// secondary's hairline.
#[test]
fn a_lit_button_is_not_a_secondary_one() {
    let mut wrong = Vec::new();
    for (name, p) in palettes() {
        let got = contrast(fill(&p), p.border_strong);
        if got < 2.0 {
            wrong.push(format!(
                "{name}: lit edge against a secondary's {got:.2} < 2"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The design system's palette needs nothing moved: its amber is seen on
/// its graphite, and its graphite read on its amber.
#[test]
fn the_design_systems_amber_is_used_as_it_is() {
    let p = Palette::CAMCRAFT;
    assert_eq!(fill(&p), theme::AMBER_5);
    assert_eq!(words_on(&p, fill(&p)), theme::BG);
}
