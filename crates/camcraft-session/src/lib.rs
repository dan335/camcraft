//! A job: its models loaded, its setups run, checked and posted.
//!
//! Everything between files on disk and G-code that is not engine work. Both the
//! command line and the desktop app go through here, so they cannot drift apart
//! about what a file means, what runs, or what is allowed to be posted:
//!
//! - which reader a file gets, and what its numbers mean ([`load_model`]),
//! - where a job's model files are ([`fs::resolve`]), and how a job is read and
//!   written ([`read_job`], [`write_job`]),
//! - the one engine path ([`run_setup`]),
//! - the one set of checks ([`checks`]) and the one verification policy
//!   ([`gate`]): no program from a setup with a failure among them,
//! - and how an NC program's files are named, rendered and written
//!   ([`plan_posting`], [`program_name`], [`setup_program_name`],
//!   [`tool_program_name`]), and whether
//!   they are still what the job makes ([`fingerprint`]).
//!
//! Position in the dependency DAG: depends on every library crate, and only the two
//! binaries depend on it. It says nothing about how anything is shown. It returns
//! what happened as data (`notes` and `warnings`), and each front end presents it
//! in its own way.

mod below_stock;
#[cfg(test)]
mod build_name;
mod by_tool;
pub mod checks;
pub mod chips;
pub mod compare;
mod coolant;
mod error;
pub mod fingerprint;
mod finish;
#[cfg(test)]
mod finish_sides;
mod fixtures;
#[cfg(test)]
mod fixtures_clamped;
#[cfg(test)]
mod fixtures_round;
#[cfg(test)]
mod flat_rings;
pub mod fs;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod grain_ways;
mod job_file;
pub mod library;
mod machines;
mod model;
pub mod on_disk;
mod pins;
mod plunge;
mod post;
pub mod power;
pub mod presets;
#[cfg(test)]
mod proof;
#[cfg(test)]
mod regression;
pub mod report;
mod resume;
mod run;
#[cfg(test)]
mod saved_picks;
mod say;
pub mod scorecard;
pub mod sense;
pub mod shared;
mod spindle;
pub mod stage;
pub mod store;
#[cfg(test)]
mod test_support;
pub mod timing;
mod tool_table;
mod workholding;

pub use camcraft_import::step::StepBody;
/// Which moves of which operation a line of a posted program does ([`listing`]).
pub use camcraft_post::op::Source;
pub use error::SessionError;
pub use finish::{FinishSpec, single_operation};
pub use job_file::{
    BUILD, BUILD_NAME, JobFile, job_text, open_job, parse_job, parse_job_file, read_job, write_job,
};
pub use machines::{MotionKind, builtin_holders, builtin_machine, builtin_machines, motion_kinds};
pub use model::{
    Loaded, MEASURE_PITCH, MeasureKind, MeasureRow, Measured, Model, Models, file_bodies,
    load_job_model, load_model, load_models, measure_lines, measure_rows, models_of, sheet_notes,
    units_of,
};
pub use post::{
    InTheWay, Listed, Listing, Made, Naming, NotOurs, Numbered, Posted, Posting, ProfileRead,
    Program, Written, Wrote, builtin_posts, changes_tools, expected_in_the_way, is_builtin_post,
    listing, load_profile, operation_program_name, output_folder, output_profile, plan_posting,
    plan_posting_with, program, program_extension, program_name, program_names, program_spec,
    program_traced, setup_post, setup_program, setup_program_name, setup_program_traced,
    tool_program_name, uses_tool_numbers, work_zero, work_zero_at, write_posting,
};
pub use resume::{ResumeAt, ResumedProgram, resume, resumed_name, write_resumed};
pub use run::{
    LaidOut, Passed, Ran, SetupRun, ToLookAt, Underway, Warned, check_runnable, gate, read_again,
    reads_alone, run_setup, run_setup_from, run_setup_on, run_setup_planned, run_setup_watched,
    run_setups, start_machine,
};
pub use store::{SetupStore, Store};
pub use tool_table::check_programs;
