//! A model's measures for choosing a tool before anything is cut: the
//! smallest inside corner a tool from above must get into, the fillet at the
//! foot of its walls, its smallest hole and its deepest pocket.
//!
//! Each depends on which way is up, so [`measure`] takes the body and an up
//! direction. Where the model came with exact faces, the corners and holes
//! are read from them; otherwise they are estimated from the triangles and
//! said to be so ([`Measures::exact`]). The pockets come from the model's
//! height seen from above on a grid, filled as water fills it.

mod corners;
mod pockets;
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::panic
)]
mod tests;

use glam::{DQuat, DVec3};

use crate::bvh::MeshBvh;
use crate::mesh::TriMesh;
use crate::topology::Body;

pub use corners::{Found, Kind};
pub use pockets::Pocket;

/// A round inside corner: the radius of the fillet or bore there, and where.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Round {
    /// Its radius, in millimetres.
    pub radius: f64,
    /// A point on it, in the body's coordinates.
    pub at: DVec3,
    /// Whether it was read from an exact surface, not estimated.
    pub exact: bool,
}

/// The inside corners of one kind a tool from above can reach.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Corners {
    /// The smallest round one, if any.
    pub smallest: Option<Round>,
    /// How many round ones there are.
    pub rounds: u32,
    /// How many have the smallest radius, within a hundredth of a millimetre.
    pub smallest_count: u32,
    /// How many are sharp: two faces meeting at an angle with no round between.
    pub sharp: u32,
    /// A point on one sharp corner, in the body's coordinates.
    pub sharp_at: Option<DVec3>,
}

/// A hole: a bore that goes all the way round, its axis up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hole {
    /// Its diameter, in millimetres.
    pub diameter: f64,
    /// The middle of its top, in the body's coordinates.
    pub at: DVec3,
    /// Whether it goes through the model.
    pub through: bool,
    /// Whether it was read from an exact surface, not estimated.
    pub exact: bool,
}

/// The holes of a model, seen from above.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Holes {
    /// The smallest.
    pub smallest: Option<Hole>,
    /// How many there are.
    pub count: u32,
    /// How many go through.
    pub through: u32,
}

/// A model's measures, seen from one side.
#[derive(Debug, Clone, PartialEq)]
pub struct Measures {
    /// The way up they are seen from, a unit vector in the body's coordinates.
    pub up: DVec3,
    /// Whether the corners and holes were read from exact faces; `false` where
    /// they are estimated from the triangles.
    pub exact: bool,
    /// Inside corners between walls, round the tool's axis: what bounds the
    /// tool's diameter.
    pub walls: Corners,
    /// Inside corners at the foot of a wall, between it and the floor: what
    /// says flat, bullnose or ball.
    pub feet: Corners,
    /// Hollow curves that are no wall's foot, as a bowl's side: how large a
    /// round end fits. None are sharp.
    pub hollows: Corners,
    /// The holes.
    pub holes: Holes,
    /// The deepest pocket, if any.
    pub deepest: Option<Pocket>,
    /// How many pockets there are.
    pub pockets: u32,
    /// How far the lowest point seen from above is below the highest.
    pub below_top: f64,
    /// The grid's pitch the pockets were found on, in millimetres.
    pub pitch: f64,
    /// Every corner and hole found, for marking them.
    pub places: Vec<Found>,
    /// Every pocket, deepest first.
    pub all_pockets: Vec<Pocket>,
}

/// The body's triangles turned so that `up` is +Z, and back.
pub(crate) struct Frame {
    turn: DQuat,
    pub mesh: TriMesh,
    pub bvh: MeshBvh,
}

impl Frame {
    fn new(body: &Body, up: DVec3) -> Option<Self> {
        let turn = DQuat::from_rotation_arc(up.normalize(), DVec3::Z);
        let mesh = body.mesh().mapped(|p| turn * p).ok()?;
        let bvh = MeshBvh::new(&mesh);
        Some(Self { turn, mesh, bvh })
    }

    /// `p`, in the frame, back in the body's coordinates.
    pub fn back(&self, p: DVec3) -> DVec3 {
        self.turn.inverse() * p
    }

    /// `p`, in the body's coordinates, in the frame.
    pub fn to_frame(&self, p: DVec3) -> DVec3 {
        self.turn * p
    }

    /// The same for a direction.
    pub fn turned(&self) -> DQuat {
        self.turn
    }

    /// Whether a tool coming straight down could reach `p`, a point in the
    /// frame just off the surface into the air: nothing of the model above it.
    pub fn open_above(&self, p: DVec3) -> bool {
        self.bvh
            .cast_ray(&self.mesh, p, DVec3::Z, f64::MAX)
            .is_none()
    }
}

/// `body`'s measures seen with `up` up, its pockets found on a grid of
/// `pitch` millimetres. `None` for a body with no triangles or an up that is
/// no direction.
pub fn measure(body: &Body, up: DVec3, pitch: f64) -> Option<Measures> {
    if !up.is_finite() || up.length_squared() < 1e-12 || pitch.is_nan() || pitch <= 0.0 {
        return None;
    }
    let frame = Frame::new(body, up)?;
    let places = corners::found(body, &frame);
    let exact = body.exact().is_some() && places.iter().all(|f| f.exact);
    let found = pockets::pockets(&frame, pitch)?;
    let mut holes: Vec<Hole> = places
        .iter()
        .filter(|f| f.kind == Kind::Hole)
        .map(|f| Hole {
            diameter: 2.0 * f.radius,
            at: f.at,
            // A hole's column holds nothing of the model where it goes
            // through; its top is a little above its axis's column.
            through: found.empty_at(frame.to_frame(f.at)),
            exact: f.exact,
        })
        .collect();
    holes.sort_by(|a, b| a.diameter.total_cmp(&b.diameter));
    let holes = Holes {
        smallest: holes.first().copied(),
        count: count(holes.len()),
        through: count(holes.iter().filter(|h| h.through).count()),
    };
    Some(Measures {
        up: up.normalize(),
        exact,
        walls: corners_of(&places, Kind::Wall, Some(Kind::SharpWall)),
        feet: corners_of(&places, Kind::Foot, Some(Kind::SharpFoot)),
        hollows: corners_of(&places, Kind::Hollow, None),
        holes,
        deepest: found.deepest,
        pockets: found.count,
        below_top: found.below_top,
        pitch: found.pitch,
        places,
        all_pockets: found.all,
    })
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The corners of `round` and `sharp` kind among `places`.
fn corners_of(places: &[Found], round: Kind, sharp: Option<Kind>) -> Corners {
    let rounds: Vec<&Found> = places.iter().filter(|f| f.kind == round).collect();
    let smallest = rounds
        .iter()
        .min_by(|a, b| a.radius.total_cmp(&b.radius))
        .map(|f| Round {
            radius: f.radius,
            at: f.at,
            exact: f.exact,
        });
    let sharps: Vec<&Found> = places.iter().filter(|f| Some(f.kind) == sharp).collect();
    Corners {
        smallest,
        rounds: count(rounds.len()),
        smallest_count: smallest.map_or(0, |s| {
            count(
                rounds
                    .iter()
                    .filter(|f| f.radius - s.radius <= 0.01)
                    .count(),
            )
        }),
        sharp: count(sharps.len()),
        sharp_at: sharps.first().map(|f| f.at),
    }
}
