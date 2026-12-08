//! A setup's fixtures: the clamps, screws, fences, vises and jigs that stand
//! on the table while it is cut, neither part nor material
//! ([`Setup::fixtures`]).
//!
//! A fixture is the setup's own, placed in the setup's frame as it stands on
//! the machine: moving the clamps is another setup, which may start from what
//! the first left ([`Setup::starts_from`]). It is a box or a cylinder
//! standing from the table up to its top, entered by its size and where it
//! stands, or one of the job's models, where its own transform puts it
//! ([decision 0080]).
//!
//! The job reads a fixture, checks it, and the setup places it
//! ([`crate::setup::Prepared::fixtures`]). The moves between cuts keep clear
//! of it ([`crate::fixtures`]), and CC117 fails a program any move of which
//! comes within its clearance; the cuts themselves are planned round it,
//! trimmed clear of it, or, a feature that cannot be cut whole clear of it,
//! left uncut (decision 0080).
//!
//! [decision 0080]: ../../../../docs/decisions/0080-fixtures.md

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{Height, HeightRef, Job, JobError, Setup, is_default};

/// How far every move keeps from a fixture whose file does not say, in
/// millimetres, sideways and above: a clamp is never placed to the
/// millimetre.
pub const FIXTURE_CLEARANCE: f64 = 5.0;

/// One fixture of a setup.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct FixtureDef {
    /// Its name, unique among the setup's fixtures: what a check or a note
    /// says of it.
    pub name: String,
    /// Its shape, and where it stands.
    #[serde(flatten)]
    pub shape: FixtureShape,
    /// How near any move may come to it, in millimetres, sideways and above:
    /// [`FIXTURE_CLEARANCE`] where the file does not say.
    #[serde(
        default = "default_clearance",
        skip_serializing_if = "is_default_clearance"
    )]
    pub clearance: f64,
}

default_number!(default_clearance, is_default_clearance = FIXTURE_CLEARANCE);

impl FixtureDef {
    /// The model it is, for a fixture made of one.
    pub fn model(&self) -> Option<&str> {
        match &self.shape {
            FixtureShape::Model { model } => Some(model),
            FixtureShape::Box { .. } | FixtureShape::Cylinder { .. } => None,
        }
    }
}

/// What shape a fixture is, and where it stands.
///
/// A box or a cylinder is a column: it stands from the table, the bottom of
/// the setup's stock, up to its top, so a clamp's arm reaching over the stock
/// is entered as the ground it covers. A model keeps its own shape, so a part
/// held between a vise's jaws can be reached between them.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[serde(tag = "shape", rename_all = "kebab-case")]
pub enum FixtureShape {
    /// A block standing on the table.
    Box {
        /// How long it is along X and along Y, before it is turned, in
        /// millimetres.
        size: [f64; 2],
        /// How far it is turned about Z, about its middle, in degrees,
        /// counter-clockwise seen from above.
        #[serde(default, skip_serializing_if = "is_default")]
        angle: f64,
        /// Where its middle is along X.
        x: FixturePlace,
        /// Where its middle is along Y.
        y: FixturePlace,
        /// How high it stands.
        top: Height,
    },
    /// A round post standing on the table: a screw, a dog, a pin.
    Cylinder {
        /// How wide it is across, in millimetres.
        diameter: f64,
        /// Where its middle is along X.
        x: FixturePlace,
        /// Where its middle is along Y.
        y: FixturePlace,
        /// How high it stands.
        top: Height,
    },
    /// One of the job's models, where its transform puts it, taken into the
    /// setup's frame as its parts are.
    Model {
        /// The model, by name.
        model: String,
    },
}

/// Where the middle of a box's or a cylinder's footprint is along the
/// setup's X or Y: against the box round the setup's stock blocks, as a
/// fixed box is placed against its models, or at a coordinate of the work
/// zero, what the controller reads.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[serde(tag = "from", rename_all = "kebab-case")]
pub enum FixturePlace {
    /// Halfway along the stock.
    Center {},
    /// `offset` beyond the stock's low side (left or front).
    Min {
        /// How far beyond; less than zero is inside.
        offset: f64,
    },
    /// `offset` beyond the stock's high side (right or back).
    Max {
        /// How far beyond; less than zero is inside.
        offset: f64,
    },
    /// At a coordinate from the work zero, wherever the stock is.
    At {
        /// The work coordinate, in millimetres.
        coordinate: f64,
    },
}

impl FixturePlace {
    /// Where the middle goes, against the stock's `lo..hi` along the same
    /// axis, in the setup's frame.
    pub fn middle(self, lo: f64, hi: f64) -> f64 {
        match self {
            FixturePlace::Center {} => (lo + hi) * 0.5,
            FixturePlace::Min { offset } => lo - offset,
            FixturePlace::Max { offset } => hi + offset,
            FixturePlace::At { coordinate } => coordinate,
        }
    }

    /// Its offset or coordinate; none when halfway.
    pub fn value(self) -> Option<f64> {
        match self {
            FixturePlace::Center {} => None,
            FixturePlace::Min { offset } | FixturePlace::Max { offset } => Some(offset),
            FixturePlace::At { coordinate } => Some(coordinate),
        }
    }
}

impl Job {
    /// Check setup `index`'s fixtures can be placed: each named, and once in
    /// the setup; each box and cylinder a size, a place and a top that are
    /// numbers, its size above zero, its top measured from something a
    /// fixture has; each model one of the job's, which the setup does not
    /// machine, none of its stocks is built around, and no sheet lays; and
    /// every clearance at least zero.
    pub fn check_fixtures(&self, index: usize) -> Result<(), JobError> {
        let setup = self.setups.get(index).ok_or(JobError::NoSetups)?;
        let mut seen = BTreeSet::new();
        for f in &setup.fixtures {
            if f.name.trim().is_empty() {
                return Err(JobError::FixtureNoName {
                    setup: setup.name.clone(),
                });
            }
            if !seen.insert(f.name.as_str()) {
                return Err(JobError::DuplicateFixture {
                    setup: setup.name.clone(),
                    name: f.name.clone(),
                });
            }
            self.check_fixture(setup, f)?;
        }
        Ok(())
    }

    /// Check fixture `f` of `setup` ([`Job::check_fixtures`]).
    fn check_fixture(&self, setup: &Setup, f: &FixtureDef) -> Result<(), JobError> {
        let field = |k: &str| format!("setup '{}' fixture '{}'.{k}", setup.name, f.name);
        let bad = |k: &str, value: f64, range: &'static str| JobError::BadValue {
            field: field(k),
            value,
            range,
        };
        use crate::must::{AT_LEAST_ZERO, FINITE, POSITIVE};
        let finite = |k: &str, v: f64| v.is_finite().then_some(()).ok_or_else(|| bad(k, v, FINITE));
        let positive = |k: &str, v: f64| {
            crate::is_positive(v)
                .then_some(())
                .ok_or_else(|| bad(k, v, POSITIVE))
        };
        if !(f.clearance.is_finite() && f.clearance >= 0.0) {
            return Err(bad("clearance", f.clearance, AT_LEAST_ZERO));
        }
        let (x, y, top) = match &f.shape {
            FixtureShape::Model { model } => return self.check_fixture_model(setup, f, model),
            FixtureShape::Box {
                size,
                angle,
                x,
                y,
                top,
            } => {
                for v in size {
                    positive("size", *v)?;
                }
                finite("angle", *angle)?;
                (x, y, top)
            }
            FixtureShape::Cylinder {
                diameter,
                x,
                y,
                top,
            } => {
                positive("diameter", *diameter)?;
                (x, y, top)
            }
        };
        for (k, place) in [("x", x), ("y", y)] {
            if let Some(v) = place.value() {
                finite(k, v)?;
            }
        }
        finite("top.offset", top.offset)?;
        if top.reference == HeightRef::Selection {
            return Err(JobError::FixtureTopFromSelection {
                setup: setup.name.clone(),
                fixture: f.name.clone(),
            });
        }
        Ok(())
    }

    /// Check fixture `f` of `setup`, of model `model`, names a model it may
    /// be: one of the job's, which the setup does not machine, none of its
    /// stocks is built around, and no sheet lays.
    fn check_fixture_model(
        &self,
        setup: &Setup,
        f: &FixtureDef,
        model: &str,
    ) -> Result<(), JobError> {
        let (name, fixture) = (setup.name.clone(), f.name.clone());
        if self.model(model).is_none() {
            return Err(JobError::UnknownModel {
                owner: format!("fixture '{fixture}' of setup '{name}'"),
                model: model.to_string(),
            });
        }
        if setup.models.iter().any(|m| m == model) {
            return Err(JobError::FixtureIsPart {
                setup: name,
                fixture,
                model: model.to_string(),
            });
        }
        if let Some((sheet, _)) = self.sheet_of(model) {
            return Err(JobError::FixtureOnSheet {
                setup: name,
                fixture,
                stock: sheet.name.clone(),
            });
        }
        let around = setup
            .stocks
            .iter()
            .filter_map(|s| self.stock(s))
            .find(|s| s.spec.models().contains(&model));
        if let Some(stock) = around {
            return Err(JobError::FixtureInStock {
                setup: name,
                fixture,
                stock: stock.name.clone(),
            });
        }
        Ok(())
    }
}
