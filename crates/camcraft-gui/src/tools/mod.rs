//! Tools: the manager window over the tool library, the editor for one tool, the
//! picker that chooses an operation's tool, and the drawing, list and table they
//! share.

pub mod drawing;
pub mod editor;
pub mod list;
pub mod manager;
pub mod picker;
pub mod replace;
pub mod table;
#[cfg(all(test, feature = "ui-snapshots"))]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::expect_used)]
mod tests_picker;
