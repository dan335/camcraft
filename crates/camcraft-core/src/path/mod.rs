//! The toolpath, and what works on it once a strategy has made it, in the
//! order a run applies them: trimming to heights and to the faces machined,
//! reordering, tabs, smoothing and feed optimisation; feeds eased against
//! the grain ([`grain`]), on the material the operation cuts; then the
//! linker that joins its passes, and the adapters that hand it to the simulator. Last,
//! how a machine makes it: how fast it really goes and how long it takes
//! ([`motion`]), which changes nothing.

pub mod avoid;
pub mod corners;
pub mod fed;
pub mod fit;
pub mod grain;
pub mod held;
pub mod linker;
pub mod motion;
pub mod ordering;
pub mod rate;
pub mod simadapt;
pub mod tabs;
pub mod tangent;
pub mod toolpath;
pub mod trim;
pub mod walls;

/// A stretch shorter than this, a micron, is no cut, in millimetres: trimmed
/// to heights ([`trim`]) or kept clear of the part ([`held`]), a pass with
/// less left between is left out.
pub(crate) const LEAST_CUT: f64 = 1.0e-3;
