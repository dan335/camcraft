//! The camcraft CAM engine: a job's setups laid out ([`setup`]), its models
//! arranged on their stock ([`arrange`]), and its operations run in order on it
//! ([`run`]), what is costly of the part asked of one place ([`world`]).
//!
//! Position in the dependency DAG: depends on `camcraft-strategy`,
//! `camcraft-toolpath`, `camcraft-job`, `camcraft-sim` and `camcraft-geom`.
//! It does **not** depend on `camcraft-post`, and that direction is the point:
//! this crate cannot reference a G-code concept because it cannot see one.
//!
//! # Pipeline stages
//!
//! These stay distinct. Trimming to heights, ordering, tabs, arc fitting and
//! feed optimisation are every one of them a `Toolpath -> Toolpath` transform,
//! and they would have nowhere to live if a strategy emitted instructions
//! directly:
//!
//! ```text
//! Strategy -> Toolpath -> transforms -> Linker -> IR -> Post
//! ```
//!
//! # Invariants
//!
//! - Strategies are **pure functions** of `(&Model, &Stock, &Params)`: they read
//!   the stock and never change it. A run threads one stock explicitly through its
//!   operations, simulating each into it in turn, and keeps a packed copy after
//!   each: the keyframes a replay starts from.
//! - **Grids are only for stock.** Height fields represent material: the
//!   simulation, rest machining, clearance. Every point a toolpath follows, and
//!   every boundary it is offset from, comes from the model's geometry — exact
//!   drop-cutter queries, or shadows of the mesh ([`camcraft_toolpath::reach`]). A stock grid may
//!   decide *whether* a path cuts somewhere, never *where* it runs. Nothing
//!   smooths a path to hide a grid.
//! - The effective tool profile derives from `(tool, radial_stock, axial_stock)`.
//!   The raw tool is never used directly.
//! - Output is **deterministic**: identical inputs produce identical results on any
//!   core count. Parallel map-and-collect preserves order and is fine;
//!   order-dependent floating point reductions are not. A run works on the
//!   threads it is given ([`Threads`](camcraft_toolpath::threads::Threads)), all its work on them, so a test
//!   can show it.

pub mod arrange;
pub mod run;
pub mod setup;
pub mod world;
