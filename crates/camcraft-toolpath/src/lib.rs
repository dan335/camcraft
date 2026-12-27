//! Toolpaths: the cutter, where it reaches, the path it follows and the load
//! each move puts on it.
//!
//! Position in the dependency DAG: depends on `camcraft-job`, `camcraft-sim`
//! and `camcraft-geom`. It holds no operation's pattern: the strategies, in a
//! crate above, make their paths of what is here.
//!
//! Trimming to heights, ordering, tabs, arc fitting and feed optimisation are
//! every one of them a `Toolpath -> Toolpath` transform ([`path`]), so a
//! strategy writes a path and never an instruction, and a post reads one.
//!
//! - **Grids are only for stock.** Every point a toolpath follows, and every
//!   boundary it is offset from, comes from the model's geometry — exact
//!   drop-cutter queries, or shadows of the mesh ([`reach`]).
//! - The effective tool profile derives from `(tool, radial_stock, axial_stock)`
//!   ([`cutter::allowance`]). The raw tool is never used directly.
//! - All of a run's work is on the threads it is given ([`threads::Threads`]),
//!   so a test can show that its answer is the same on any number.

pub mod control;
pub mod cutter;
pub mod fixtures;
pub mod keep;
pub mod load;
pub mod path;
pub mod reach;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod threads;
