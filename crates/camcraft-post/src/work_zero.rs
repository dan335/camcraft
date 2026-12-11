//! Where a program's work zero is, in words for the operator to read before
//! cutting ([decision 0101]).
//!
//! A program zeroed on the stock's top and touched off on the bed cuts the
//! stock's thickness too deep, and the other way round cuts in the air. So
//! every program says, as comments in its header, where its zero is and on
//! which work offset, and where Z is zeroed on the stock's top or its bottom,
//! what to touch off on. The words are plain and short, the place first, and
//! hold nothing a comment cannot: no brackets, and nothing but the profile's
//! own cleaning between them and the file
//! ([`Profile::comment`](crate::profile::Profile::comment)).
//!
//! [decision 0101]: ../../../docs/decisions/0101-the-program-says-its-work-zero.md

use std::fmt::Write as _;

use camcraft_core::job::{Along, BoxOf, Origin, Snap};
use camcraft_geom::MM_PER_INCH;

/// The lines saying where the work zero on offset `G<wcs>` is, `origin` as
/// the setup gives it, any move of it in inches where `inches` and in
/// millimetres otherwise: first where it is, then, where Z is zeroed on the
/// stock's top or bottom, what to touch Z off on.
///
/// `Work zero G54: stock, front left corner, bottom`, then
/// `Touch off Z on the bed.`
pub fn lines(wcs: u8, origin: &Origin, inches: bool) -> Vec<String> {
    let unit = if inches { "in" } else { "mm" };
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
    let mut out = vec![format!("Work zero G{wcs}: {place}")];
    if let Origin::BoxPoint {
        of: BoxOf::Stock,
        z: z @ (Along::Min | Along::Max),
        ..
    } = origin
    {
        let on = if *z == Along::Min {
            "the bed"
        } else {
            "the top of the stock"
        };
        let mut touch = format!("Touch off Z on {on}");
        let rise = origin.offset()[2];
        if dz != "0" {
            let way = if rise > 0.0 { "above" } else { "below" };
            let by = amount(rise.abs(), inches);
            let _ = write!(touch, " and set Z0 {by} {unit} {way} it");
        }
        touch.push('.');
        out.push(touch);
    }
    out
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
/// ten-thousandth of an inch, with no trailing zeros: `1.5`, `-2`, `0`.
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
