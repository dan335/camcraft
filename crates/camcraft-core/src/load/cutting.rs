//! The force a chip takes in wood, from the wood's density
//! ([decision 0061]). Nothing reads it: a metal's power is worked out from
//! its own cutting force ([`super::power`]), and wood is given none, this
//! figure spanning three times between along the grain and across it, with
//! no law for how it rises as the chip thins (decision 0083).
//!
//! [decision 0061]: ../../../../docs/decisions/0061-what-the-stock-is-made-of.md

/// The specific cutting force, `Ks`, a wood takes for each kg/m³ of its
/// density, least and most, in N/mm² (the force on a unit width of edge for
/// each millimetre of chip): from a dynamometer study of peripheral milling
/// in five species from 287 to 1080 kg/m³ (Curti et al., *Eur. J. Wood Wood
/// Prod.* 79, 2021, 667–678), whose density-normalised fits give about 0.02
/// along the grain with a 30° helix and 0.06 across it with 15°. Good to
/// about a factor of 1.5 on a species it was not fitted to; the grain's angle
/// to the edge alone moves it by 1.3 to 3.7 times.
pub const PER_DENSITY: (f64, f64) = (0.02, 0.06);

/// The cutting figure `Ks` of a wood `density` kg/m³, least and most, in
/// N/mm²: [`PER_DENSITY`] times the density. Hard maple, 706 kg/m³, comes
/// to 14 to 42.
pub fn cutting_figure(density: f64) -> (f64, f64) {
    (PER_DENSITY.0 * density, PER_DENSITY.1 * density)
}
