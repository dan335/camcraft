//! Where a program's work zero is, in words for the operator to read before
//! cutting ([decision 0101]).
//!
//! A program zeroed on the stock's top and touched off on the bed cuts the
//! stock's thickness too deep, and the other way round cuts in the air. So
//! every program says, as comments in its header, where its zero is and on
//! which work offset, and where Z0 is against the stock, in figures the
//! operator can check with the tool. The words are plain and short, the
//! place first, and hold nothing a comment cannot: no brackets, and nothing
//! but the profile's own cleaning between them and the file
//! ([`Profile::comment`](crate::profile::Profile::comment)).
//!
//! [decision 0101]: ../../../docs/decisions/0101-the-program-says-its-work-zero.md

use std::fmt::Write as _;

use camcraft_core::job::{Along, BoxOf, Origin, Snap};
use camcraft_geom::MM_PER_INCH;
use glam::DVec3;

/// What a program says of its work zero: where the setup puts it, and the
/// stock it is cut in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkZero {
    /// Where the zero is, as the setup says.
    pub origin: Origin,
    /// The stock, measured from the zero; none says nothing of it.
    pub stock: Option<StockAround>,
    /// What the setup has to do with dowel pins, where it has anything
    /// (decision 0125).
    pub pins: Option<OnPins>,
}

/// What a setup has to do with dowel pins, as its programs say it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnPins {
    /// It bores the pin holes into the spoilboard for setup `located`, so
    /// the spoilboard must stay where it is until that setup is cut.
    Bores {
        /// The setup set on the pins, by name.
        located: String,
    },
    /// Its block is set on the pins in the holes setup `from` bores. X and Y
    /// stay where that setup zeroed them, on offset `G<offset>` where it is
    /// known; only Z is touched off.
    On {
        /// The setup that bores the holes, by name.
        from: String,
        /// The work offset that setup is cut at, where it is known.
        offset: Option<u8>,
    },
}

/// The stock a setup cuts, measured from its work zero, in millimetres
/// along the program's axes: the zero is at nought.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StockAround {
    /// The box round every block: its front left bottom corner.
    pub min: DVec3,
    /// Its back right top corner.
    pub max: DVec3,
    /// Whether every block's bottom is at the same height, so the lowest is
    /// the bed under them all.
    pub one_bottom: bool,
    /// Whether every block's top is at the same height.
    pub one_top: bool,
    /// How near the zero is to a face to be on it: the tolerance the job
    /// posts at.
    pub tolerance: f64,
    /// For a program that starts after others of its setup have cut, what
    /// they did to the top the setup started with (decision 0108): `None`
    /// for one that starts with the setup.
    pub earlier: Option<Earlier>,
}

/// What a setup's earlier programs did to the top it started with, for a
/// program that starts after them and is zeroed on its own (decision 0108).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Earlier {
    /// The top the setup started with, measured from the zero, in
    /// millimetres.
    pub top: f64,
    /// How much of it still stands.
    pub face: Face,
}

/// How much of the top a setup started with still stands when a program
/// starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// All of it.
    Whole,
    /// Some of it, with an uncut corner of the stock to touch off on, the
    /// one nearest the zero, where one is.
    Part(Option<Corner>),
    /// None of it: it has been cut away.
    Gone,
}

/// A corner of the stock, seen from above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    /// Least X, least Y.
    FrontLeft,
    /// Greatest X, least Y.
    FrontRight,
    /// Least X, greatest Y.
    BackLeft,
    /// Greatest X, greatest Y.
    BackRight,
}

impl Corner {
    /// Its name, as a person at the machine says it.
    fn said(self) -> &'static str {
        match self {
            Corner::FrontLeft => "front left",
            Corner::FrontRight => "front right",
            Corner::BackLeft => "back left",
            Corner::BackRight => "back right",
        }
    }
}

impl StockAround {
    /// The box round `blocks`, each as its least and greatest corner, with
    /// the zero at nought, and whether they share one bottom and one top
    /// within `tolerance`. None for no blocks.
    pub fn of(blocks: &[(DVec3, DVec3)], tolerance: f64) -> Option<Self> {
        let (first, rest) = blocks.split_first()?;
        let (mut min, mut max) = *first;
        let (mut bottoms, mut tops) = ((first.0.z, first.0.z), (first.1.z, first.1.z));
        for &(lo, hi) in rest {
            min = min.min(lo);
            max = max.max(hi);
            bottoms = (bottoms.0.min(lo.z), bottoms.1.max(lo.z));
            tops = (tops.0.min(hi.z), tops.1.max(hi.z));
        }
        Some(Self {
            min,
            max,
            one_bottom: bottoms.1 - bottoms.0 <= tolerance,
            one_top: tops.1 - tops.0 <= tolerance,
            tolerance,
            earlier: None,
        })
    }

    /// The same, for a program that starts after others of its setup have
    /// cut, which did `earlier` to the top it started with.
    #[must_use]
    pub fn after(self, earlier: Earlier) -> Self {
        Self {
            earlier: Some(earlier),
            ..self
        }
    }
}

/// The lines saying where the work zero on offset `G<wcs>` is, `zero` as the
/// setup gives it, every figure in inches where `inches` and in millimetres
/// otherwise: first where it is, then, where the stock is known, where Z0 is
/// against the bed and the stock's top, and what to touch Z off on where it
/// is on either.
///
/// `Work zero G54: stock, front left corner, bottom`, then
/// `Z0 is on the bed, under the stock. Touch off Z on the bed.`
///
/// A setup set on dowel pins says instead that X and Y stay as the setup
/// that bored the holes zeroed them, and that only Z is touched off; one
/// that bores them says that the spoilboard must stay where it is
/// (decision 0125).
pub fn lines(wcs: u8, zero: &WorkZero, inches: bool) -> Vec<String> {
    if let Some(OnPins::On { from, offset }) = &zero.pins {
        return pinned_lines(wcs, zero, from, *offset, inches);
    }
    let unit = if inches { "in" } else { "mm" };
    let origin = &zero.origin;
    let [dx, dy, dz] = origin.offset().map(|mm| amount(mm, inches));
    let mut place = match origin {
        Origin::ModelOrigin { .. } => "the model's own zero".to_string(),
        Origin::BoxPoint { of, x, y, z, .. } => {
            let of = match of {
                BoxOf::Stock => "stock",
                BoxOf::Model => "models' box",
            };
            format!("{of}, {}, {}", across(*x, *y), height(*z))
        }
        Origin::Point { point, .. } => {
            let what = match point.snap {
                Snap::Vertex => "a corner",
                Snap::CircleCenter => "the centre of a round edge",
                Snap::EdgeMiddle => "the middle of an edge",
            };
            format!("{what} of model {}", unbracketed(&point.model))
        }
    };
    if [&dx, &dy, &dz].iter().any(|d| *d != "0") {
        let _ = write!(place, ", moved X{dx} Y{dy} Z{dz} {unit}");
    }
    // Where no box names X and Y, how far the zero is from the stock's
    // front left corner, which the operator can find.
    if let (Origin::ModelOrigin { .. } | Origin::Point { .. }, Some(s)) = (origin, &zero.stock) {
        let (x, y) = (amount(-s.min.x, inches), amount(-s.min.y, inches));
        let _ = write!(
            place,
            ", X{x} Y{y} {unit} from the stock's front left corner"
        );
    }
    let mut out = vec![format!("Work zero G{wcs}: {place}")];
    if let Some(s) = &zero.stock {
        out.push(z_line(s, inches));
    }
    if let Some(OnPins::Bores { located }) = &zero.pins {
        let located = unbracketed(located);
        out.push(format!(
            "The pin holes go into the spoilboard. Leave the spoilboard in place until setup \
             {located} is cut."
        ));
    }
    out
}

/// The lines for a setup whose block is set on dowel pins in the holes
/// setup `from` bores, cut at offset `G<wcs>`: X and Y stay as that setup
/// zeroed them, on its offset `G<offset>` where it is known, copied to this
/// one where the two differ; only Z is touched off, where the setup's
/// origin puts it.
fn pinned_lines(
    wcs: u8,
    zero: &WorkZero,
    from: &str,
    offset: Option<u8>,
    inches: bool,
) -> Vec<String> {
    let from = unbracketed(from);
    let mut out = vec![
        format!("Work zero G{wcs}: X and Y as setup {from} left them, the block on the two pins"),
        "Set the block on the two pins. Do not touch off X or Y.".to_string(),
    ];
    if let Some(o) = offset.filter(|&o| o != wcs) {
        out.push(format!("Copy X and Y from G{o} to G{wcs}."));
    }
    match &zero.stock {
        Some(s) => out.push(z_line(s, inches)),
        None => out.push(match &zero.origin {
            Origin::BoxPoint { of, z, .. } => {
                let of = match of {
                    BoxOf::Stock => "stock",
                    BoxOf::Model => "models' box",
                };
                let at = match z {
                    Along::Max => format!("on the top of the {of}"),
                    Along::Center => format!("halfway up the {of}"),
                    Along::Min => format!("at the bottom of the {of}"),
                };
                format!("Touch off only Z, {at}.")
            }
            Origin::ModelOrigin { .. } => "Touch off only Z, at the model's own zero.".into(),
            Origin::Point { point, .. } => format!(
                "Touch off only Z, at the point picked on model {}.",
                unbracketed(&point.model)
            ),
        }),
    }
    out
}

/// Where Z0 is against the bed and the stock's top, and where it is on
/// either, what to touch Z off on.
///
/// For a program that starts after others of its setup have cut, it is
/// said against the stock as it stands then (decision 0108). Where the zero
/// was on the setup's top and that has been cut away, it says what to set Z
/// to touched off on the top as it now stands, or on the bed; where only
/// some of it has, to touch off where it is still uncut.
fn z_line(s: &StockAround, inches: bool) -> String {
    let unit = if inches { "in" } else { "mm" };
    let near = |mm: f64| mm.abs() <= s.tolerance;
    if !near(s.min.z)
        && let Some(e) = s.earlier
        && near(e.top)
        && let Some(line) = cut_top_line(s, e.face, inches)
    {
        return line;
    }
    let (bed, under) = if s.one_bottom {
        ("the bed", "on the bed, under the stock")
    } else {
        (
            "the bottom of the lowest stock",
            "on the bottom of the lowest stock",
        )
    };
    let lowered = s.earlier.is_some_and(|e| e.top - s.max.z > s.tolerance);
    let top = match (s.one_top, lowered) {
        (true, false) => "the top of the stock",
        (false, false) => "the top of the highest stock",
        (true, true) => "the top of the stock as it now stands",
        (false, true) => "the top of the highest stock as it now stands",
    };
    // The zero is at nought: how far above the bottom, how far below the top.
    let (up, down) = (-s.min.z, s.max.z);
    let far = |mm: f64, over: &str, under: &str, of: &str| {
        let way = if mm >= 0.0 { over } else { under };
        format!("{} {unit} {way} {of}", amount(mm.abs(), inches))
    };
    if up.abs() <= s.tolerance {
        format!("Z0 is {under}. Touch off Z on {bed}.")
    } else if down.abs() <= s.tolerance {
        format!(
            "Z0 is {top}, {}. Touch off Z on {top}.",
            far(up, "above", "below", bed)
        )
    } else if down < 0.0 {
        format!(
            "Z0 is {} and {}.",
            far(-down, "above", "below", top),
            far(up, "above", "below", bed)
        )
    } else {
        format!(
            "Z0 is {} and {}.",
            far(up, "above", "below", bed),
            far(down, "below", "above", top)
        )
    }
}

/// The line for a program zeroed on the top its setup started with, of
/// which earlier programs have cut `face` away: `None` where all of it
/// stands, and the line is as for the setup's first.
fn cut_top_line(s: &StockAround, face: Face, inches: bool) -> Option<String> {
    let unit = if inches { "in" } else { "mm" };
    let bed = if s.one_bottom {
        "the bed"
    } else {
        "the bottom of the lowest stock"
    };
    let top = if s.one_top {
        "the top of the stock"
    } else {
        "the top of the highest stock"
    };
    let above_bed = amount(-s.min.z, inches);
    match face {
        Face::Whole => None,
        Face::Part(corner) => {
            let touch = match corner {
                Some(c) => format!(
                    "Touch off Z on {top} at its {} corner, which is still uncut.",
                    c.said()
                ),
                None => format!("Touch off Z only where {top} is still uncut."),
            };
            Some(format!(
                "Z0 is {top}, {above_bed} {unit} above {bed}. Earlier programs cut away part \
                 of it. {touch}"
            ))
        }
        Face::Gone => {
            let (now, under) = (amount(s.max.z, inches), amount(s.min.z, inches));
            let above_now = amount(-s.max.z, inches);
            Some(format!(
                "Z0 is {above_now} {unit} above {top} as it now stands, and {above_bed} {unit} \
                 above {bed}. Earlier programs cut away the top that Z0 was on. Touch off Z on \
                 {top} and set Z to {now}, or touch off on {bed} and set Z to {under}."
            ))
        }
    }
}

/// Where across the box, seen from above: a corner, the middle of an edge,
/// or its centre.
fn across(x: Along, y: Along) -> String {
    let side = |a: Along, low: &'static str, high: &'static str| match a {
        Along::Min => Some(low),
        Along::Max => Some(high),
        Along::Center => None,
    };
    match (side(y, "front", "back"), side(x, "left", "right")) {
        (Some(y), Some(x)) => format!("{y} {x} corner"),
        (Some(edge), None) | (None, Some(edge)) => format!("middle of the {edge} edge"),
        (None, None) => "centre".to_string(),
    }
}

/// A model's name with no bracket of any kind in it, the words around one
/// a space apart: a bracket in the line would read as the comment ending, or
/// as a stand-in for one, at the machine. `jig (left)` is `jig left`.
fn unbracketed(name: &str) -> String {
    name.split(|c: char| "()[]{}<>".contains(c) || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Where up the box.
fn height(z: Along) -> &'static str {
    match z {
        Along::Min => "bottom",
        Along::Center => "halfway up",
        Along::Max => "top",
    }
}

/// `mm` in the program's unit, to a thousandth of a millimetre or a
/// ten-thousandth of an inch, as the programs' coordinates are, with no
/// trailing zeros: `1.5`, `-2`, `0`.
fn amount(mm: f64, inches: bool) -> String {
    let (value, places) = if inches {
        (mm / MM_PER_INCH, 4)
    } else {
        (mm, 3)
    };
    let text = format!("{value:.places$}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" || text.is_empty() {
        "0".to_string()
    } else {
        text.to_string()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests;
