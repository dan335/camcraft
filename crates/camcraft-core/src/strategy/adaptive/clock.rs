//! Trial switches that tell what a level's clearing does as it goes, on
//! standard error; they change nothing that is cut.

/// Whether each start is to be told on standard error
/// (`CAMCRAFT_TRIAL_STARTS`).
pub(super) fn told_starts() -> bool {
    static TOLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TOLD.get_or_init(|| std::env::var_os("CAMCRAFT_TRIAL_STARTS").is_some())
}

/// Whether each step of each pass is told (`CAMCRAFT_TRIAL_WALK`): where it
/// goes, what the ring reads where it would end, and what it newly clears
/// over its length.
pub(super) fn told_walk() -> bool {
    static TOLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TOLD.get_or_init(|| std::env::var_os("CAMCRAFT_TRIAL_WALK").is_some())
}
