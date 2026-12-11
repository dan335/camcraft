//! The toolpaths coloured by what the tool did on each move: by the kind of
//! move, as they always have been, or by its chip against the bit's window,
//! the speed the machine reaches against the feed asked, or how deep it cut
//! ([decision 0056]); or, where the stock gives a grain, by how the move
//! meets it ([decision 0097]).
//!
//! Each measure sorts the moves into a few classes; the ones the person
//! should look at first are drawn twice as wide as the rest, so they are told
//! by their width as well as their colour, whatever the eye. A move in air is
//! drawn faint whatever the measure. Pure data, so the rules can be tested
//! without a GPU.
//!
//! [decision 0056]: ../../../../docs/decisions/0056-what-the-tool-did-in-the-app.md
//! [decision 0097]: ../../../../docs/decisions/0097-cut-by-the-grain.md

use camcraft_core::load::{Band, State, Travel, deeper_than};

use crate::ui::theme;
use crate::view::scene::{Contact, Scene, Segment};

/// What the toolpaths are coloured by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorBy {
    /// The kind of move: cut, rapid, plunge and the rest.
    #[default]
    Kind,
    /// The chip against the window its bit wants.
    Chip,
    /// The speed the machine reaches against the feed asked.
    Speed,
    /// How deep the material stood above the tip, against the bit's diameter.
    Depth,
    /// How it meets the stock's grain where it makes a surface: with it,
    /// neither, or against it, climbing or conventional. Offered only where
    /// the stock gives a grain.
    Grain,
}

/// The measures that colour the path by classes of their own, in order: all
/// but the kind of move, which colours it by role.
pub const MEASURES: [ColorBy; 4] = [
    ColorBy::Chip,
    ColorBy::Speed,
    ColorBy::Depth,
    ColorBy::Grain,
];

/// How many classes each measure has room for: four bits of a move's shade.
pub const SHADES: usize = 8;

/// The class of a move in air, under every measure.
pub const IN_AIR: u8 = 0;

/// The class of a move whose measure is not known: its chips could not be
/// worked out, the run did not read what it met, or no machine says how fast
/// it goes.
pub const UNKNOWN: u8 = 1;

/// How many moves of each class there are, measure by measure, in
/// [`MEASURES`] order.
pub type ShadeCounts = [[usize; SHADES]; MEASURES.len()];

/// A move at least this share of its feed counts as at the feed.
pub const AT_FEED: f64 = 0.95;

/// A move under this share of its feed counts as slowed right down: as the
/// run's report counts a pass's length under half its feed.
pub const UNDER: f64 = 0.5;

/// Depths of cut, as shares of the bit's diameter, where the classes of
/// [`ColorBy::Depth`] part: a quarter, half, where a slot's chips pack (the
/// rule CC239 holds to), and one, past which the chart's chip load is cut.
pub const DEPTHS: [f64; 3] = [0.25, 0.5, 1.0];

impl ColorBy {
    /// Every one, in the order the picker lists them.
    pub const ALL: [ColorBy; 5] = [
        ColorBy::Kind,
        ColorBy::Chip,
        ColorBy::Speed,
        ColorBy::Depth,
        ColorBy::Grain,
    ];

    /// Those the picker offers for `scene`: the grain only where the stock
    /// gives one level in the setup, never in a metal.
    pub fn offered(scene: &Scene) -> Vec<ColorBy> {
        Self::ALL
            .into_iter()
            .filter(|c| *c != ColorBy::Grain || scene.grained)
            .collect()
    }

    /// What the picker calls it.
    pub fn name(self) -> &'static str {
        match self {
            ColorBy::Kind => "kind of move",
            ColorBy::Chip => "chip",
            ColorBy::Speed => "speed reached",
            ColorBy::Depth => "depth of cut",
            ColorBy::Grain => "grain",
        }
    }

    /// As the shader knows it: 0 for the kind of move, else one more than
    /// its place in [`MEASURES`].
    pub fn index(self) -> u32 {
        match self {
            ColorBy::Kind => 0,
            ColorBy::Chip => 1,
            ColorBy::Speed => 2,
            ColorBy::Depth => 3,
            ColorBy::Grain => 4,
        }
    }

    /// Its place in [`MEASURES`], for one that is there.
    fn measure(self) -> Option<usize> {
        (self.index() as usize).checked_sub(1)
    }

    /// The class `s`, a move of an operation whose bit is `diameter` across,
    /// falls in; [`IN_AIR`] for every move under the kind of move, which
    /// colours by role.
    pub fn shade(self, s: &Segment, diameter: f64) -> u8 {
        let cut = &s.cut;
        if self == ColorBy::Kind || cut.contact == Contact::Air {
            return IN_AIR;
        }
        match self {
            ColorBy::Kind => IN_AIR,
            ColorBy::Chip => match cut.state().filter(|_| cut.in_material()) {
                None => UNKNOWN,
                Some(State::Below) => 2,
                Some(State::Inside) => 3,
                Some(State::Above) => 4,
            },
            ColorBy::Speed => {
                // A run that did not read what the tool met still knows a
                // rapid is in air.
                let Some(feed) = s.feed.filter(|f| *f > 0.0) else {
                    return IN_AIR;
                };
                let Some(reached) = cut.reached else {
                    return UNKNOWN;
                };
                let share = f64::from(reached) / feed;
                if share >= AT_FEED {
                    2
                } else if share >= UNDER {
                    3
                } else {
                    4
                }
            }
            ColorBy::Depth => {
                if !cut.in_material() || diameter <= 0.0 {
                    return UNKNOWN;
                }
                let deep = f64::from(cut.depth);
                // Past a line only by more than the reading can tell.
                let past = DEPTHS
                    .iter()
                    .filter(|d| deeper_than(deep, **d * diameter))
                    .count();
                // Past none to past all three: 2 to 5.
                2 + u8::try_from(past).unwrap_or(3)
            }
            ColorBy::Grain => match cut.grain.filter(|_| cut.in_material()) {
                None => UNKNOWN,
                Some(m) => match (m.band, m.travel) {
                    (Band::Neutral, _) => 2,
                    (Band::With, _) => 3,
                    (Band::Against, Travel::Conventional) => 5,
                    (Band::Against, _) => 4,
                },
            },
        }
    }

    /// What its class `shade` is called, where it has one.
    pub fn shade_name(self, shade: u8) -> Option<&'static str> {
        let names: &[&str] = match self {
            ColorBy::Kind => return None,
            ColorBy::Chip => &[
                "in air",
                "no chip worked out",
                "thin: under the window",
                "in the window",
                "thick: over the window",
            ],
            ColorBy::Speed => &[
                "in air",
                "speed not known",
                "at the feed asked",
                "slowed, over half the feed",
                "under half the feed",
            ],
            ColorBy::Depth => &[
                "in air",
                "not read",
                "up to a quarter of the bit",
                "a quarter to half the bit",
                "half the bit to one bit",
                "over one bit deep",
            ],
            ColorBy::Grain => &[
                "in air",
                "not read",
                "neither with nor against",
                "with the grain",
                "against, climbing or across",
                "against, conventional",
            ],
        };
        names.get(usize::from(shade)).copied()
    }

    /// The colour its class `shade` is drawn in, in the palette now: the
    /// path's blue, green and amber and the error's red; deepened on a light
    /// palette, so they read on its background as on a dark one. In air,
    /// faint; not known, the quiet text.
    pub fn shade_srgb(self, shade: u8) -> [u8; 3] {
        self.shade_srgb_in(shade, &theme::palette())
    }

    /// [`ColorBy::shade_srgb`], in palette `p`.
    pub fn shade_srgb_in(self, shade: u8, p: &theme::Palette) -> [u8; 3] {
        let strong = |c: [u8; 3]| {
            if p.dark {
                c
            } else {
                theme::mix(c, [0; 3], 0.35)
            }
        };
        // No measure puts the cut's green next to the error's red: an eye
        // that does not tell red from green tells each of these from its
        // neighbours (decision 0056). Thin, and slowed right down, are the
        // path's blue alike: both are where an edge rubs.
        //
        // By the grain: neither in the quiet text, a grey on either palette;
        // with in the path's blue; against in amber, conventional full and
        // drawn wide, climbing or across a third of the way to the
        // background. Blue and amber are told apart by every eye.
        if self == ColorBy::Grain && shade > UNKNOWN {
            return match shade {
                2 => p.text_2,
                3 => strong(theme::PATH_LEAD),
                4 => strong(theme::mix(theme::AMBER_5, p.bg, 0.35)),
                _ => strong(theme::AMBER_5),
            };
        }
        let ramp: &[[u8; 3]] = match self {
            ColorBy::Kind | ColorBy::Grain => &[],
            ColorBy::Chip => &[theme::PATH_LEAD, theme::PATH_CUT, theme::AMBER_5],
            ColorBy::Speed => &[theme::PATH_CUT, theme::AMBER_5, theme::PATH_LEAD],
            ColorBy::Depth => &[
                theme::PATH_LEAD,
                theme::PATH_CUT,
                theme::AMBER_5,
                theme::ERR,
            ],
        };
        match shade {
            IN_AIR => theme::mix(p.bg, p.text_4, 0.7),
            UNKNOWN => p.text_3,
            s => usize::from(s)
                .checked_sub(2)
                .and_then(|i| ramp.get(i))
                .map_or(p.text_3, |c| strong(*c)),
        }
    }

    /// Whether its class `shade` is drawn twice as wide: the one to look at
    /// first, a chip out of the window either way, a move under half its
    /// feed, a cut deeper than the bit is wide, a conventional cut against
    /// the grain.
    pub fn wide(self, shade: u8) -> bool {
        matches!(
            (self, shade),
            (ColorBy::Chip, 2 | 4)
                | (ColorBy::Speed, 4)
                | (ColorBy::Depth | ColorBy::Grain, 5)
        )
    }

    /// How many moves of `scene` fall in each of its classes: nothing for the
    /// kind of move, whose counts are by role.
    pub fn counts(self, scene: &Scene) -> [usize; SHADES] {
        self.measure()
            .and_then(|m| scene.shade_counts.get(m))
            .copied()
            .unwrap_or_default()
    }
}

/// The class `s` falls in under each measure, four bits each, in
/// [`MEASURES`] order from the lowest: what the shader picks a move's colour
/// from.
pub fn packed(s: &Segment, diameter: f64) -> u32 {
    MEASURES.iter().enumerate().fold(0, |p, (i, m)| {
        p | (u32::from(m.shade(s, diameter)) << (4 * i))
    })
}

/// How many moves of `scene` fall in each class of each measure.
pub fn counts(scene: &Scene) -> ShadeCounts {
    let mut out = ShadeCounts::default();
    for op in &scene.ops {
        let span = scene
            .segments
            .get(op.first..op.first + op.count)
            .unwrap_or_default();
        for s in span {
            for (m, by) in MEASURES.iter().enumerate() {
                let shade = usize::from(by.shade(s, op.diameter));
                if let Some(n) = out.get_mut(m).and_then(|c| c.get_mut(shade)) {
                    *n += 1;
                }
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
