//! What a drilling takes where the job does not say, and how deep a drill's
//! point goes.

/// How deep each peck goes where pecks are chosen by a hole's depth and the
/// operation gives no depth: one diameter, the least a trade association
/// gives after the first peck, a university lab's with flood coolant and a
/// tool maker's for carbide in pre-hardened steel.
pub const PECK_DIAMETERS: f64 = 1.0;

/// How far past its point a new drilling operation takes a drill out of a
/// hole through, in millimetres, so the whole of its diameter is out:
/// camcraft's own figure, no handbook giving one (decision 0083, stage 7).
pub const BREAK_THROUGH: f64 = 1.0;

/// The height at which a point `angle` degrees across, its tip at the
/// bottom, is `across` wide: how deep below the surface a drill goes to make
/// a spot that wide, `(across / 2) / tan(angle / 2)`. `None` for an angle not
/// strictly between nought and 180°.
pub fn point_depth(across: f64, angle: f64) -> Option<f64> {
    let half = angle.to_radians() / 2.0;
    (half > 0.0 && half < std::f64::consts::FRAC_PI_2 && across.is_finite() && across >= 0.0)
        .then(|| across / 2.0 / half.tan())
}

/// How far below a hole's far face a drill `diameter` across with a point of
/// `angle` degrees goes to bring its whole diameter out, and `margin` past
/// that: its point's length ([`point_depth`] of its diameter), none for a
/// flat end (no angle), and the margin.
pub fn break_through_depth(diameter: f64, angle: Option<f64>, margin: f64) -> f64 {
    angle.and_then(|a| point_depth(diameter, a)).unwrap_or(0.0) + margin
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A spot 6 mm across with a 90° point is 3 mm deep, with a 118° one 1.80
    /// mm; a 6 mm 118° drill's point is 1.80 mm long, so it breaks through a
    /// millimetre past it 2.80 mm under the far face, and a flat end the
    /// margin alone.
    #[test]
    fn a_point_is_as_deep_as_its_angle_says() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(close(point_depth(6.0, 90.0).unwrap(), 3.0));
        let p118 = 3.0 / 59f64.to_radians().tan();
        assert!(close(point_depth(6.0, 118.0).unwrap(), p118));
        assert!((p118 - 1.8026).abs() < 1e-4);
        assert!(close(
            break_through_depth(6.0, Some(118.0), 1.0),
            p118 + 1.0
        ));
        assert!(close(break_through_depth(6.0, None, 1.0), 1.0));
        assert_eq!(point_depth(6.0, 180.0), None);
        assert_eq!(point_depth(6.0, 0.0), None);
    }
}
