//! Stock to leave, and the effective tool it implies.
//!
//! # Leaving stock is a Minkowski sum
//!
//! Machining a part while leaving stock `S` is the same as machining the part
//! *offset* by `S`, and that in turn is the same as machining the original part with
//! the tool *dilated* by `S`. The drop-cutter therefore never sees the raw cutter —
//! it sees an effective one.
//!
//! This is not a matter of shifting a profile. A ball mill of radius `r` leaving
//! isotropic stock `s` behaves as a ball of radius `r + s`, and a *flat* mill leaving
//! stock behaves as a **bullnose**, because a cylinder dilated by a ball has a
//! rounded corner. Treating stock as "the same tool, raised" would quietly cut
//! through the corner it is supposed to protect.
//!
//! # The shape of the stock
//!
//! Radial and axial stock are separate numbers, so the stock solid is not a ball.
//! Here it is a **rounded cylinder** — a disc, a ball and a vertical segment summed
//! together:
//!
//! ```text
//! S(b, a) = disc(b - m) + ball(m) + segment(a - m),   m = min(a, b)
//! ```
//!
//! This is a modelling choice and worth stating plainly. An ellipsoid with semi-axes
//! `(b, b, a)` is the other natural reading. The two agree **exactly** wherever it is
//! unambiguous — pure radial, pure axial, and isotropic stock — and differ only in
//! how the corner blends on a slope when the two amounts differ. The rounded cylinder
//! is chosen because it composes: the bullnose family is closed under it, so the
//! effective tool stays a tool this engine can machine with exactly, rather than
//! requiring a new elliptical-corner cutter and a numerical contact solve.
//!
//! # The result
//!
//! Summing a bullnose `(R, c)` with `S(b, a)` gives
//!
//! ```text
//! effective = bullnose(R + b, c + min(a, b)),   tip offset = a
//! ```
//!
//! which reduces correctly at every limit: zero stock is the tool itself, isotropic
//! `s` gives `(R + s, c + s)` raised by `s`, pure axial leaves the shape alone and
//! only raises it, and pure radial widens it without raising it at all.
//!
//! # Negative stock
//!
//! Negative stock cuts past the part: the same sum with the stock taken away,
//! so the tool shrinks rather than grows and its tip goes below the contact
//! rather than above it. A ball shrunk by `s` is a ball of `r - s`, and a flat
//! mill shrunk stays flat, its corner already as sharp as it goes: the corner
//! stops at zero,
//!
//! ```text
//! effective = bullnose(R + b, max(c + min(a, b), 0)),   tip offset = a
//! ```
//!
//! Past a round end's corner radius, down, the shrunk end is flat where the real
//! one is round, so a slope is cut past by less than asked; the job refuses that
//! in 3D ([`crate::job::Operation::cannot_use`]). Beside, the
//! tool cannot shrink past nothing: `R + b` must stay above zero.
//!
//! # A cone shrunk
//!
//! A cone grown is no cone, but a cone shrunk the same amount all round, by a
//! ball, is one: its flank moves `s` in, which is `s / sin(α)` up, its flat
//! tip `s` up and its side `s` in, and where the moved flank meets the moved
//! tip is the shrunk cone's tip,
//!
//! ```text
//! tip' = tip - s (1 - sin α) / cos α,   raised s,                  where tip' >= 0
//! tip' = 0,                             raised s / sin α - tip / tan α, where not
//! ```
//!
//! its side `R - s`. So a cone takes negative stock the same down as beside,
//! and only that: what a check that the tool keeps out of the part to a
//! tolerance drops.
//!
//! # A cone grown
//!
//! A cone grown by a ball of `m` is no cone, but it is exactly the union of
//! three convex pieces, each a tool the drop-cutter drops exactly
//! (`ball_grown_cone`): its tip grown, a corner-radius tool `m` round and
//! `m` below it; its flank moved `m` out, a cone of the same angle whose flat
//! tip is where the flank meets the rounded tip, `m·sin α` below it, `α` its
//! half angle; and its rim grown, a corner-radius tool `m` round whose
//! corner's middle is the rim. Each lies inside the cone grown, and between
//! them they hold all of it.
//!
//! Grown by the rounded cylinder `S(b, a)` it is the cone widened by `b - m`
//! beside, which is a cone again, its tip and its side `b - m` wider; set
//! `a - m` lower; and grown by the ball of `m` as above, or shrunk by it
//! where `m` is less than nothing ([`Grown`]). The cone's flank moves out
//! along its own slope, so a cone grown beside alone, or down alone, is a
//! cone, and one piece.
//!
//! # The tool that cuts
//!
//! The grown tool is what the drop-cutter contacts, and every path point is where
//! the *real* tip goes. So the material is cut by the real tool, at those points:
//! the simulator sweeps [`EffectiveTool::base`], or the stock left on a wall would
//! be swept away with the grown tool's extra width.

use crate::cutter::dropcutter::{BallOver, DropTest, Touched};
use crate::cutter::tool::{Bullnose, BullnoseFamily, Cone, Cutter, ToolError, ToolProfile};
use glam::DVec3;

/// How much material to leave behind, measured perpendicular to the tool axis
/// (`radial`) and along it (`axial`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Allowance {
    radial: f64,
    axial: f64,
}

/// Stock to leave that was not usable.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum AllowanceError {
    /// Stock to leave must be a number.
    #[error("stock to leave must be a number, got radial {radial}, axial {axial}")]
    NotANumber {
        /// The radial amount given.
        radial: f64,
        /// The axial amount given.
        axial: f64,
    },
}

impl Allowance {
    /// Leave `radial` perpendicular to the axis and `axial` along it; either
    /// negative to cut past the part.
    pub fn new(radial: f64, axial: f64) -> Result<Self, AllowanceError> {
        if !radial.is_finite() || !axial.is_finite() {
            return Err(AllowanceError::NotANumber { radial, axial });
        }
        Ok(Self { radial, axial })
    }

    /// Leave the same amount in both directions.
    pub fn isotropic(amount: f64) -> Result<Self, AllowanceError> {
        Self::new(amount, amount)
    }

    /// Leave nothing — a finishing pass.
    pub fn none() -> Self {
        Self {
            radial: 0.0,
            axial: 0.0,
        }
    }

    /// The radial amount.
    pub fn radial(&self) -> f64 {
        self.radial
    }

    /// The axial amount.
    pub fn axial(&self) -> f64 {
        self.axial
    }

    /// Whether this leaves nothing at all.
    pub fn is_none(&self) -> bool {
        self.radial == 0.0 && self.axial == 0.0
    }
}

/// Both left: an operation's stock to leave and a group of faces' own offsets,
/// say. A sum too large to be a number grows a tool that cannot be built.
impl std::ops::Add for Allowance {
    type Output = Allowance;

    fn add(self, other: Allowance) -> Allowance {
        Allowance {
            radial: self.radial + other.radial,
            axial: self.axial + other.axial,
        }
    }
}

/// A cutter dilated by its stock to leave, together with the offset back to the real
/// tool tip.
///
/// The drop-cutter always works with one of these, never a raw cutter. Contact is
/// computed for the dilated shape and then raised by the axial stock, which puts the
/// *real* tool tip exactly the requested distance clear of the part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectiveTool {
    shape: Cutter,
    base: Cutter,
    allowance: Allowance,
    /// How far the real tool's tip is above the shape's: the axial stock, or
    /// less than nothing where the shape is shrunk and its tip raised.
    offset: f64,
}

impl EffectiveTool {
    /// Dilate `tool` by `stock`, or shrink it by negative stock.
    ///
    /// Takes anything convertible into the bullnose family: every cutter but a
    /// cone, which [`EffectiveTool::of`] takes as it is, or shrunk.
    pub fn new(tool: &(impl BullnoseFamily + ?Sized), stock: Allowance) -> Result<Self, ToolError> {
        let base = tool.as_bullnose();
        let m = stock.radial.min(stock.axial);
        let shape = Bullnose::new(
            base.max_radius() + stock.radial,
            (base.corner() + m).max(0.0),
        )?;
        Ok(Self {
            shape: Cutter::Bullnose(shape),
            base: Cutter::Bullnose(base),
            allowance: stock,
            offset: stock.axial,
        })
    }

    /// Dilate any cutter by `stock`. A cone grown by a ball is no longer a cone,
    /// so a cone is taken as it is, with no stock to leave, or shrunk the same
    /// down as beside ([`EffectiveTool::shrunk_cone`]); any other stock on a
    /// cone is refused here, and [`Grown`] holds it as pieces.
    pub fn of(tool: &Cutter, stock: Allowance) -> Result<Self, ToolError> {
        match tool {
            Cutter::Bullnose(b) => Self::new(b, stock),
            Cutter::Cone(_) if stock.is_none() => Ok(Self {
                shape: *tool,
                base: *tool,
                allowance: stock,
                offset: 0.0,
            }),
            Cutter::Cone(c)
                if stock.radial.to_bits() == stock.axial.to_bits() && stock.radial < 0.0 =>
            {
                Self::shrunk_cone(c, -stock.radial)
            }
            Cutter::Cone(_) => Err(ToolError::ConeStock),
        }
    }

    /// `cone` shrunk by `by` all round (see the module's docs): a cone again,
    /// its tip raised.
    fn shrunk_cone(cone: &Cone, by: f64) -> Result<Self, ToolError> {
        let rise = cone.rise();
        let half_angle = (1.0 / rise).atan();
        let (sin, cos) = half_angle.sin_cos();
        let tip = cone.tip() - by * (1.0 - sin) / cos;
        let (tip, raised) = if tip >= 0.0 {
            (tip, by)
        } else {
            (0.0, by / sin - cone.tip() * rise)
        };
        let shape = Cone::new(cone.max_radius() - by, tip, half_angle)?;
        Ok(Self {
            shape: Cutter::Cone(shape),
            base: Cutter::Cone(*cone),
            allowance: Allowance {
                radial: -by,
                axial: -by,
            },
            offset: -raised,
        })
    }

    /// The dilated shape the drop-cutter actually contacts with.
    #[cfg(test)]
    pub(crate) fn shape(&self) -> &Cutter {
        &self.shape
    }

    /// The real tool, which cuts the material at the points the grown one finds.
    pub fn base(&self) -> &Cutter {
        &self.base
    }

    /// The stock to leave this was built for.
    pub fn allowance(&self) -> &Allowance {
        &self.allowance
    }

    /// The real tool's widest radius, without the stock to leave: what a
    /// machining boundary's containment keeps in or out, since stock is left on
    /// the part, not on the boundary; and what the material is cut with.
    pub fn cutter_radius(&self) -> f64 {
        self.base.max_radius()
    }

    /// How far the real tool tip sits above the dilated shape's contact: the
    /// axial stock, but for a cone shrunk, whose tip is raised further.
    pub fn tip_offset(&self) -> f64 {
        self.offset
    }
}

/// The geometry of an effective tool is the *dilated* shape, because that is what
/// determines the footprint the drop-cutter must search and the contact it computes.
/// The offset back to the real tip is applied by [`DropTest::drop_triangle`].
impl ToolProfile for EffectiveTool {
    fn radius_at(&self, z: f64) -> f64 {
        self.shape.radius_at(z)
    }

    fn max_radius(&self) -> f64 {
        self.shape.max_radius()
    }

    fn height_at(&self, d: f64) -> Option<f64> {
        self.shape.height_at(d)
    }
}

/// A tool grown by stock to leave, or shrunk, as the convex pieces whose
/// union it is, each an effective tool of its own: dropped onto anything,
/// each comes to rest where the real tool's tip would be were that piece
/// all of it, so the whole comes to rest on the highest of them. One piece,
/// the tool [`EffectiveTool::of`] makes, for every tool and stock that takes;
/// three for a cone grown, which is no cone (the module's docs, "A cone
/// grown"). Each piece cuts with the real tool
/// ([`EffectiveTool::base`]) and was built for the whole stock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grown {
    /// One tool: the bullnose family, grown or shrunk; and a cone with no
    /// stock, shrunk, or grown beside alone or down alone.
    One(EffectiveTool),
    /// A cone grown all round: its tip, its flank and its rim.
    Cone([EffectiveTool; 3]),
}

impl Grown {
    /// `tool` grown by `stock`, or shrunk by negative stock.
    pub fn of(tool: &Cutter, stock: Allowance) -> Result<Self, ToolError> {
        match (tool, EffectiveTool::of(tool, stock)) {
            (Cutter::Cone(cone), Err(ToolError::ConeStock)) => Self::cone(cone, stock),
            (_, made) => made.map(Self::One),
        }
    }

    /// The same tool grown by `more` as well, or shrunk by it.
    pub fn grown(&self, more: Allowance) -> Result<Self, ToolError> {
        Self::of(self.base(), self.allowance() + more)
    }

    /// Its pieces, each dropped as a tool of its own.
    pub fn pieces(&self) -> &[EffectiveTool] {
        match self {
            Self::One(tool) => std::slice::from_ref(tool),
            Self::Cone(pieces) => pieces,
        }
    }

    /// The real tool, which cuts.
    pub fn base(&self) -> &Cutter {
        match self {
            Self::One(tool) | Self::Cone([tool, ..]) => tool.base(),
        }
    }

    /// The stock to leave it was grown by.
    pub fn allowance(&self) -> Allowance {
        match self {
            Self::One(tool) | Self::Cone([tool, ..]) => *tool.allowance(),
        }
    }

    /// `cone` grown by `stock` where [`EffectiveTool::of`] takes it as no
    /// cone: widened, lowered, and grown or shrunk by a ball (the module's
    /// docs, "A cone grown").
    fn cone(cone: &Cone, stock: Allowance) -> Result<Self, ToolError> {
        let m = stock.radial.min(stock.axial);
        let (wider, lower) = (stock.radial - m, stock.axial - m);
        let widened = if wider == 0.0 {
            *cone
        } else {
            let half_angle = (1.0 / cone.rise()).atan();
            Cone::new(cone.max_radius() + wider, cone.tip() + wider, half_angle)?
        };
        // A piece whose shape's tip is `offset` below the real tool's.
        let piece = |shape: Cutter, offset: f64| EffectiveTool {
            shape,
            base: Cutter::Cone(*cone),
            allowance: stock,
            offset,
        };
        if m > 0.0 {
            let pieces = ball_grown_cone(&widened, m)?;
            Ok(Self::Cone(
                pieces.map(|(shape, above)| piece(shape, lower - above)),
            ))
        } else if m == 0.0 {
            Ok(Self::One(piece(Cutter::Cone(widened), lower)))
        } else {
            let shrunk = EffectiveTool::shrunk_cone(&widened, -m)?;
            Ok(Self::One(piece(shrunk.shape, lower + shrunk.offset)))
        }
    }
}

/// `cone` grown by a ball of `by`, more than nothing, as its three convex
/// pieces, each a shape and how far its tip is above the cone's: its rounded
/// tip, its flank moved out and its rounded rim (the module's docs, "A cone
/// grown"). The one construction of it: [`Grown`] grows a cutter by stock to
/// leave and a face's clearance with it, and a setup's fixtures grow the tool
/// by theirs ([`crate::fixtures`]).
pub(crate) fn ball_grown_cone(cone: &Cone, by: f64) -> Result<[(Cutter, f64); 3], ToolError> {
    let (radius, tip, rise) = (cone.max_radius(), cone.tip(), cone.rise());
    // `rise` is 1 / tan α.
    let half_angle = (1.0 / rise).atan();
    let (sin, cos) = half_angle.sin_cos();
    let flank = (radius - tip) * rise;
    Ok([
        (Bullnose::new(tip + by, by)?.into(), -by),
        (
            Cone::new(radius + by * cos, tip + by * cos, half_angle)?.into(),
            -by * sin,
        ),
        (Bullnose::new(radius + by, by)?.into(), flank - by),
    ])
}

impl DropTest for EffectiveTool {
    /// Contact the dilated shape, then raise by the axial stock so the answer is the
    /// position of the *real* tool tip.
    fn drop_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<f64> {
        self.shape.drop_triangle(x, y, tri).map(|z| z + self.offset)
    }

    fn touch_triangle(&self, x: f64, y: f64, tri: &[DVec3; 3]) -> Option<Touched> {
        self.shape
            .touch_triangle(x, y, tri)
            .map(|(z, at, feature)| (z + self.offset, at, feature))
    }

    /// The dilated shape's: it is what touches the part.
    fn slopes(&self, d: f64) -> (f64, f64) {
        self.shape.slopes(d)
    }

    fn above_contact(&self) -> f64 {
        self.shape.above_contact() + self.offset
    }

    fn drops_concave(&self) -> bool {
        self.shape.drops_concave()
    }

    fn ball_over(&self, tri: &[DVec3; 3]) -> Option<BallOver> {
        self.shape.ball_over(tri).map(|b| b.raised(self.offset))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]
mod tests;
