//! Setups run: each generated, simulated and checked, what of a run stands
//! after an edit and is kept, and the report of one.

pub(crate) mod finish;
#[cfg(test)]
mod finish_sides;
#[cfg(test)]
mod fixtures_clamped;
#[cfg(test)]
mod fixtures_round;
#[cfg(test)]
mod flat_rings;
#[cfg(test)]
mod grain_ways;
pub mod report;
pub(crate) mod run;
pub mod stage;
pub mod store;
