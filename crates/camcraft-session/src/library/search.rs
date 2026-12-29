//! Finding a tool among many: the words typed to find one by, and the size a
//! cutter is sold as.
//!
//! A tool is often named by its maker's product code, which says nothing of
//! what it is, so the words are looked for in all that says it: its name, its
//! description, its maker, its type, its size, its folder and its presets.

use std::fmt;

use camcraft_job::{ToolKind, ToolSpec};

/// A millimetre's inches, in the 64ths cutters are sold in.
const SIXTY_FOURTHS: f64 = 64.0 / 25.4;

/// How far a diameter written in millimetres is from the fraction of an inch
/// it means, at most: 1/8 in is written 3.175, 3.17 and 3.18.
const ROUNDED: f64 = 0.0055;

/// A cutter's diameter as it is sold: a fraction of an inch, or millimetres.
/// Two tools of one size are equal, however each maker rounded it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Size {
    /// This many 64ths of an inch.
    Inch(u32),
    /// This many hundredths of a millimetre.
    Metric(u32),
}

impl Size {
    /// The size of a cutter `mm` across. A whole number of tenths of a
    /// millimetre is metric, unless it is a fraction of an inch exactly, as
    /// 12.7 mm is.
    pub fn of(mm: f64) -> Self {
        // A cutter's size is a small positive number; anything else is
        // clamped by the cast, and is only a size to list it under.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = |v: f64| v.round() as u32;
        let parts = whole(mm * SIXTY_FOURTHS);
        let off = (f64::from(parts) / SIXTY_FOURTHS - mm).abs();
        let tenths = ((mm * 10.0).round() / 10.0 - mm).abs() < 1e-6;
        if parts > 0 && off < if tenths { 1e-6 } else { ROUNDED } {
            Self::Inch(parts)
        } else {
            Self::Metric(whole(mm * 100.0))
        }
    }

    /// The size `text` says, as a person types one: `1/4`, `1-1/2"`, `6mm`,
    /// `0.25in`. A plain number says no unit and is no size.
    fn typed(text: &str) -> Option<Self> {
        let (number, unit) = ["mm", "inch", "in", "\"", "”"]
            .iter()
            .find_map(|u| Some((text.strip_suffix(u)?, *u)))
            .unwrap_or((text, ""));
        if unit == "mm" {
            return Some(Self::of(number.parse().ok()?));
        }
        let (whole, fraction) = number.split_once('-').unwrap_or(("0", number));
        let inches = match fraction.split_once('/') {
            Some((over, under)) => {
                let (over, under): (u32, u32) = (over.parse().ok()?, under.parse().ok()?);
                let whole: u32 = whole.parse().ok()?;
                if under == 0 {
                    return None;
                }
                f64::from(whole) + f64::from(over) / f64::from(under)
            }
            None if unit.is_empty() => return None,
            None => number.parse().ok()?,
        };
        Some(Self::of(inches * 25.4))
    }
}

/// As it is sold: `1/4 in`, `1-1/2 in`, `6 mm`.
impl fmt::Display for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Inch(parts) => {
                let (whole, mut over, mut under) = (parts / 64, parts % 64, 64);
                while over > 0 && over % 2 == 0 {
                    over /= 2;
                    under /= 2;
                }
                match (whole, over) {
                    (w, 0) => write!(f, "{w} in"),
                    (0, o) => write!(f, "{o}/{under} in"),
                    (w, o) => write!(f, "{w}-{o}/{under} in"),
                }
            }
            Self::Metric(hundredths) => write!(f, "{} mm", f64::from(hundredths) / 100.0),
        }
    }
}

/// `text` in lower case, with no hyphen between two letters: `Up-Cut` and
/// `upcut` are one word, and `1-1/2` is left as it is.
fn plain(text: &str) -> String {
    let letters: Vec<char> = text.to_lowercase().chars().collect();
    let letter = |i: Option<usize>| {
        i.and_then(|i| letters.get(i))
            .is_some_and(|c| c.is_alphabetic())
    };
    letters
        .iter()
        .enumerate()
        .filter(|(i, c)| **c != '-' || !letter(i.checked_sub(1)) || !letter(Some(i + 1)))
        .map(|(_, c)| *c)
        .collect()
}

/// Whether a tool called `name`, in `folder`, is one a person looking for
/// `words` wants: each word is in something that says what the tool is, or is
/// its size, ignoring case and in any order. No words want every tool. A size
/// typed is the cutter's, or in its name: a description says a shank's too.
pub fn tool_matches(folder: &[String], name: &str, tool: &ToolSpec, words: &str) -> bool {
    let words = plain(words);
    if words.trim().is_empty() {
        return true;
    }
    let mut said = vec![name, &tool.comment, tool.kind.type_name()];
    said.extend(match tool.kind {
        ToolKind::Cone => Some("v-bit"),
        ToolKind::Bullnose => Some("bullnose"),
        _ => None,
    });
    said.extend(tool.vendor.as_deref());
    said.extend(tool.product.as_deref());
    said.extend(folder.iter().map(String::as_str));
    for preset in &tool.presets {
        said.push(&preset.name);
        said.extend(preset.material.map(camcraft_job::MaterialKind::name));
    }
    // A line each, so that no word is found across two of them.
    let said = plain(&said.join("\n"));
    let size = Size::of(tool.diameter);
    let name = plain(name);
    words
        .split_whitespace()
        .all(|word| match Size::typed(word) {
            Some(typed) => typed == size || name.contains(word),
            None => said.contains(word),
        })
}
