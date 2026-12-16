//! A setup's fixtures as the panel and the view edit them: a new clamp, a
//! copy, a rename, a removal, the models a fixture may be, and a fixture
//! stood where the stock is clicked ([decision 0080]).
//!
//! Each is an edit of the job like any other: the setup it changes is laid
//! out again and its run goes out of date, and one undo puts it back.
//!
//! [decision 0080]: ../../../../docs/decisions/0080-fixtures.md

use camcraft_core::job::{
    FixtureDef, FixturePlace, FixtureShape, Height, HeightRef, LengthUnit, Transform, starting,
};
use camcraft_geom::mesh::Aabb;
use glam::DVec2;

use super::{Document, Selection, checked_name, free};

/// What kind of fixture to add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewFixture {
    /// A box clamp, [`starting::CLAMP_BOX`]: the footprint of a hold-down
    /// clamp on a router's table, its strap and the bolt through it.
    Box,
    /// A round clamp, [`starting::CLAMP_ROUND`] across: a cam clamp or the
    /// knob of a hold-down.
    Cylinder,
    /// One of the job's models, by name.
    Model(String),
}

/// Where a new box or cylinder stands: its middle on the stock's left side,
/// halfway along it, so half of it is over the stock and it is seen at once.
const NEW_X: FixturePlace = FixturePlace::Min { offset: 0.0 };
const NEW_Y: FixturePlace = FixturePlace::Center {};

/// How high a new box or cylinder stands in a job in `unit`:
/// [`starting::CLAMP_ABOVE`] over the stock's top, a clamp's strap, nut and
/// the end of its bolt.
fn new_top(unit: LengthUnit) -> Height {
    Height {
        reference: HeightRef::StockTop,
        offset: starting::CLAMP_ABOVE.of(unit),
    }
}

/// A new fixture of kind `new`, called `name`, as [`NewFixture`] says, its
/// sizes and clearance as the app starts them in a job in `unit`
/// ([`starting`]).
pub fn new_fixture(new: &NewFixture, name: String, unit: LengthUnit) -> FixtureDef {
    let shape = match new {
        NewFixture::Box => FixtureShape::Box {
            size: starting::CLAMP_BOX.of(unit),
            angle: 0.0,
            x: NEW_X,
            y: NEW_Y,
            top: new_top(unit),
        },
        NewFixture::Cylinder => FixtureShape::Cylinder {
            diameter: starting::CLAMP_ROUND.of(unit),
            x: NEW_X,
            y: NEW_Y,
            top: new_top(unit),
        },
        NewFixture::Model(model) => FixtureShape::Model {
            model: model.clone(),
            transform: Transform::default(),
        },
    };
    FixtureDef {
        name,
        shape,
        clearance: starting::FIXTURE_CLEARANCE.of(unit),
    }
}

/// What each of `f`'s settings shows as changed from, and goes back to, in a
/// job in `unit`: its angle none, its height above the stock's top and its
/// clearance a new one's. Its size and where it stands are its own, which
/// nothing defaults, as a job file must give them.
pub fn fixture_default(f: &FixtureDef, unit: LengthUnit) -> FixtureDef {
    let shape = match &f.shape {
        FixtureShape::Box { size, x, y, .. } => FixtureShape::Box {
            size: *size,
            angle: 0.0,
            x: *x,
            y: *y,
            top: new_top(unit),
        },
        FixtureShape::Cylinder { diameter, x, y, .. } => FixtureShape::Cylinder {
            diameter: *diameter,
            x: *x,
            y: *y,
            top: new_top(unit),
        },
        FixtureShape::Model { model, transform } => FixtureShape::Model {
            model: model.clone(),
            transform: *transform,
        },
    };
    FixtureDef {
        name: f.name.clone(),
        shape,
        clearance: starting::FIXTURE_CLEARANCE.of(unit),
    }
}

/// The step a place picked on the stock is rounded to, in millimetres: a
/// whole millimetre in a job in millimetres, a sixteenth of an inch in one in
/// inches, as a clamp is set by a rule ([`starting::ROUNDED_TO`]).
fn pick_step(unit: LengthUnit) -> f64 {
    starting::ROUNDED_TO.of(unit)
}

/// Where `v` is along an axis of the stock, `lo..hi`, as a fixture's middle
/// is placed: from the nearer side, the offset rounded to `step`, or at the
/// stock's middle where it is within half a step of it. Against the stock,
/// not the work zero, so it stays on the stock when the work zero moves.
fn place_along(v: f64, (lo, hi): (f64, f64), step: f64) -> FixturePlace {
    let round = |x: f64| (x / step).round() * step + 0.0;
    let middle = (lo + hi) * 0.5;
    if (v - middle).abs() < step * 0.5 {
        FixturePlace::Center {}
    } else if v < middle {
        FixturePlace::Min {
            offset: round(lo - v),
        }
    } else {
        FixturePlace::Max {
            offset: round(v - hi),
        }
    }
}

/// `place` on the other side of the stock: from the left becomes from the
/// right by as much, and the other way about; the middle and a work
/// coordinate stay.
fn other_side(place: FixturePlace) -> FixturePlace {
    match place {
        FixturePlace::Min { offset } => FixturePlace::Max { offset },
        FixturePlace::Max { offset } => FixturePlace::Min { offset },
        p @ (FixturePlace::Center {} | FixturePlace::At { .. }) => p,
    }
}

impl Document {
    /// Add a fixture of kind `new` to setup `setup`, after its others, and
    /// select it, which shows its setup on the Fixtures tab: a box or a cylinder called "clamp", standing half on
    /// the stock's left side; a model called as it is, standing where the
    /// first of the setup's layouts to have it as a part places it, else
    /// where its file does.
    /// Its name, if the setup is there.
    pub fn add_fixture(&mut self, setup: &str, new: &NewFixture) -> Option<String> {
        let placed = match new {
            // A fixture stands once: where the first of the setup's layouts
            // to have it as a part, in the order of its places, places it.
            NewFixture::Model(model) => self.setup(setup).and_then(|s| {
                self.job
                    .layouts_of(s)
                    .into_iter()
                    .find_map(|l| l.parts_of(model).next().map(|(_, p)| p))
                    .map(|p| p.transform)
            }),
            NewFixture::Box | NewFixture::Cylinder => None,
        };
        let unit = self.job.unit;
        let s = self.setup_mut(setup)?;
        let base = match new {
            NewFixture::Box | NewFixture::Cylinder => "clamp",
            NewFixture::Model(model) => model.as_str(),
        };
        let name = free(base, s.fixtures.iter().map(|f| f.name.as_str()));
        let mut fixture = new_fixture(new, name.clone(), unit);
        if let (FixtureShape::Model { transform, .. }, Some(t)) = (&mut fixture.shape, placed) {
            *transform = t;
        }
        s.fixtures.push(fixture);
        self.select(Selection::Fixture(setup.to_string(), name.clone()));
        Some(name)
    }

    /// A copy of fixture `name` of setup `setup`, after it: placed against
    /// the stock's left side, it stands as far against its right, and the
    /// other way about, as clamps come in pairs; otherwise where it is. Its
    /// name, if there was one to copy.
    pub fn duplicate_fixture(&mut self, setup: &str, name: &str) -> Option<String> {
        let s = self.setup_mut(setup)?;
        let i = s.fixtures.iter().position(|f| f.name == name)?;
        let mut copy = s.fixtures.get(i)?.clone();
        copy.name = free(
            &format!("{name} copy"),
            s.fixtures.iter().map(|f| f.name.as_str()),
        );
        if let FixtureShape::Box { x, .. } | FixtureShape::Cylinder { x, .. } = &mut copy.shape {
            *x = other_side(*x);
        }
        let new = copy.name.clone();
        s.fixtures.insert(i + 1, copy);
        Some(new)
    }

    /// Rename fixture `from` of setup `setup` to `to`: no two of a setup's
    /// fixtures share a name. Selected, it stays selected.
    pub fn rename_fixture(&mut self, setup: &str, from: &str, to: &str) -> Result<(), String> {
        let Some(s) = self.setup_mut(setup) else {
            return Err(format!("there is no setup '{setup}'"));
        };
        let to = checked_name(to, "fixture", s.fixtures.iter().map(|f| &*f.name), from)?;
        let Some(f) = s.fixtures.iter_mut().find(|f| f.name == from) else {
            return Err(format!("setup '{setup}' has no fixture '{from}'"));
        };
        f.name.clone_from(&to);
        if self.selection == Selection::Fixture(setup.to_string(), from.to_string()) {
            self.selection = Selection::Fixture(setup.to_string(), to);
        }
        Ok(())
    }

    /// Remove fixture `name` of setup `setup`: selected, its setup is
    /// selected instead.
    pub fn remove_fixture(&mut self, setup: &str, name: &str) {
        if let Some(s) = self.setup_mut(setup) {
            s.fixtures.retain(|f| f.name != name);
        }
        if self.selection == Selection::Fixture(setup.to_string(), name.to_string()) {
            self.selection = Selection::Setup(setup.to_string());
        }
    }

    /// The job's models setup `setup` may stand as a fixture, in the job's
    /// order: each the job takes as one
    /// ([`Job::check_fixtures`](camcraft_core::job::Job::check_fixtures)),
    /// asked of the job with it the setup's only fixture.
    pub fn fixture_models(&self, setup: &str) -> Vec<String> {
        let Some(index) = self.setup_index(setup) else {
            return Vec::new();
        };
        let mut job = self.job.clone();
        let names: Vec<String> = job.models.iter().map(|m| m.name.clone()).collect();
        names
            .into_iter()
            .filter(|model| {
                let Some(s) = job.setups.get_mut(index) else {
                    return false;
                };
                let model = NewFixture::Model(model.clone());
                s.fixtures = vec![new_fixture(&model, "x".into(), LengthUnit::Mm)];
                job.check_fixtures(index).is_ok()
            })
            .collect()
    }

    /// Stand box or cylinder fixture `name` of setup `setup` with its middle
    /// at `at`, a point of the setup's frame seen from above, kept against
    /// `stock`, the box round the setup's stock there ([`place_along`]).
    /// Whether it moved.
    pub fn place_fixture(&mut self, setup: &str, name: &str, at: DVec2, stock: &Aabb) -> bool {
        let step = pick_step(self.job.unit);
        let Some(f) = self
            .setup_mut(setup)
            .and_then(|s| s.fixtures.iter_mut().find(|f| f.name == name))
        else {
            return false;
        };
        let (FixtureShape::Box { x, y, .. } | FixtureShape::Cylinder { x, y, .. }) = &mut f.shape
        else {
            return false;
        };
        let now = (
            place_along(at.x, (stock.min.x, stock.max.x), step),
            place_along(at.y, (stock.min.y, stock.max.y), step),
        );
        let moved = (*x, *y) != now;
        (*x, *y) = now;
        moved
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    /// A place picked is kept from the nearer side, rounded to the step, or
    /// at the middle when within half a step of it.
    #[test]
    fn a_pick_is_kept_from_the_nearer_side() {
        let stock = (0.0, 100.0);
        assert_eq!(
            place_along(-12.3, stock, 1.0),
            FixturePlace::Min { offset: 12.0 }
        );
        assert_eq!(
            place_along(7.6, stock, 1.0),
            FixturePlace::Min { offset: -8.0 }
        );
        assert_eq!(
            place_along(96.0, stock, 1.0),
            FixturePlace::Max { offset: -4.0 }
        );
        assert_eq!(place_along(50.2, stock, 1.0), FixturePlace::Center {});
        // On the side itself, no less than nothing.
        assert!(matches!(
            place_along(0.2, stock, 1.0),
            FixturePlace::Min { offset } if offset == 0.0 && offset.is_sign_positive()
        ));
        // A sixteenth of an inch in a job in inches.
        assert_eq!(
            place_along(-10.0, stock, pick_step(LengthUnit::Inch)),
            FixturePlace::Min {
                offset: 6.0 * camcraft_geom::MM_PER_INCH / 16.0
            }
        );
    }
}
