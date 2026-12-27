//! What is read from disk and written to it: job files, the models they name,
//! where each is, and writing so that nothing is ever left half written.

pub mod fs;
pub(crate) mod job_file;
pub(crate) mod model;
#[cfg(test)]
mod saved_picks;
