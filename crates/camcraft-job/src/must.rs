//! What a value must be: the test a size must pass, and one wording for each
//! rule, as an error says it, wherever it is checked.

/// A length, feed or tolerance: [`is_positive`].
pub const POSITIVE: &str = "finite and greater than zero";
/// A distance that may be nothing.
pub const AT_LEAST_ZERO: &str = "finite and at least zero";
/// A height or a position.
pub const FINITE: &str = "finite";

/// Whether `v` is a usable size: finite and greater than zero, the test every
/// length, feed and tolerance the engine is given must pass.
pub fn is_positive(v: f64) -> bool {
    v.is_finite() && v > 0.0
}
