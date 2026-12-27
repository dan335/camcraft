//! The 3D view: the camera, what a run looks like as lines and meshes, and the
//! wgpu widget that draws it; and in [`stock`] the stock as it is drawn, cut.
//!
//! Position in the dependency DAG: depends on `camcraft-ui`,
//! `camcraft-toolpath`, `camcraft-job`, `camcraft-sim` and `camcraft-geom`. It
//! draws plain data and knows nothing of a run: the app reads one for it.

pub mod camera;
pub mod fixtures;
pub mod part_ao;
pub mod roles;
pub mod scene;
pub mod shading;
pub mod stock;
pub mod viewcube;
pub mod viewport;
