//! How the app looks and writes values: the design system's tokens and
//! components, the fields and forms a job is edited in, lengths in
//! millimetres or inches, and the help on every input.
//!
//! Position in the dependency DAG: depends on `camcraft-job` alone, so it knows
//! what a job says and nothing of a run, a session or the 3D view. What it
//! needs of those, a folder or a list of faults, it is given.

pub mod contrast;
pub mod desktop;
#[cfg(any(test, feature = "testing"))]
pub mod drawn;
pub mod field;
pub mod file_manager;
pub mod form;
pub mod formulas;
pub mod help;
pub mod measure;
pub mod on;
pub mod plane;
pub mod theme;
pub mod themes;
pub mod tool_profile;
pub mod typed;
pub mod widgets;
