//! How a control says it is on (decision 0098): one rule for every control
//! that has an on and an off, a row of choices, a box, a button that stays
//! lit, a tab, a row of a list.
//!
//! - **On is the accent, never colour alone.** A piece among others, the
//!   option chosen in a row of choices or a ticked box, is *filled* with it;
//!   a button that stays lit, or a row, is *tinted* with it and edged in it;
//!   a tab is *underlined* in it. With it, the words of what is on are
//!   heavier (semibold).
//! - **The words of what is on are the strongest.** They stand out from
//!   their own fill more than the words of what is off stand out from
//!   theirs, by [`QUIETER`] at least: the eye goes to what is on.
//! - **Off is quiet**: no fill, its words in a quieter colour, made quieter
//!   still where a palette's would outshine the on's.
//!
//! Every colour comes from the palette's tokens, moved only as far as it
//! must be to be seen ([`contrast::SEEN`]) or read ([`contrast::READ`]), so
//! a theme file needs nothing new.

use crate::ui::contrast::{self, READ, SEEN, contrast, mix};
use crate::ui::theme::Palette;

/// How many times more the words of what is on stand out from their fill
/// than the words of what is off stand out from theirs, at least.
pub const QUIETER: f64 = 1.25;

/// The ground a row of choices lies in, its track: the page's, a step below
/// the panel and the card it sits on, so it reads as sunk into them.
pub fn track(p: &Palette) -> [u8; 3] {
    p.bg
}

/// What what is on is filled with: the accent, drawn towards the text where
/// it is too pale to be [`SEEN`] on the track, the panel, a card and a
/// secondary button.
pub fn fill(p: &Palette) -> [u8; 3] {
    let round = [track(p), p.surface_1, p.surface_2, p.surface_3];
    contrast::standing_out(p.accent, p, SEEN, &round)
}

/// The tint behind a button that stays lit, or a row, on `ground`: the
/// system's `--selection`, the accent at a quarter.
pub fn tint(p: &Palette, ground: [u8; 3]) -> [u8; 3] {
    p.selection().over(ground)
}

/// The words of what is on, on `behind`: the page's colour or the text's,
/// whichever reads better on it, or black or white where neither can be
/// [`READ`].
pub fn words_on(p: &Palette, behind: [u8; 3]) -> [u8; 3] {
    let best = |a: [u8; 3], b: [u8; 3]| {
        if contrast(a, behind) >= contrast(b, behind) {
            a
        } else {
            b
        }
    };
    let palette = best(p.bg, p.text_1);
    if contrast(palette, behind) >= READ {
        palette
    } else {
        best([0; 3], [255; 3])
    }
}

/// The words of what is off, on `ground`, beside what is on whose words
/// stand out from their fill by `on`: the second text colour, or as little
/// of the way from it to the ground as makes it [`QUIETER`] than that.
pub fn words_off(p: &Palette, ground: [u8; 3], on: f64) -> [u8; 3] {
    let quiet = |c: [u8; 3]| contrast(c, ground) * QUIETER <= on;
    (0..=40)
        .map(|k| mix(p.text_2, ground, f64::from(k) / 40.0))
        .find(|c| quiet(*c))
        .unwrap_or(ground)
}

/// A piece filled because it is on: its fill and its words.
pub fn filled(p: &Palette) -> ([u8; 3], [u8; 3]) {
    let f = fill(p);
    (f, words_on(p, f))
}

/// A row of choices' option not chosen, on its track: its words.
pub fn option_off(p: &Palette) -> [u8; 3] {
    let (f, words) = filled(p);
    words_off(p, track(p), contrast(words, f))
}

/// A button that stays lit, or a row, on `ground`: its tint and its words.
pub fn lit(p: &Palette, ground: [u8; 3]) -> ([u8; 3], [u8; 3]) {
    let t = tint(p, ground);
    (t, words_on(p, t))
}

/// The same button not lit, on `ground`: its words.
pub fn unlit(p: &Palette, ground: [u8; 3]) -> [u8; 3] {
    let (t, words) = lit(p, ground);
    words_off(p, ground, contrast(words, t))
}

#[cfg(test)]
mod tests;
