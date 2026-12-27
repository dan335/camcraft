//! A setup made ready to run: its models merged and turned the way the part sits,
//! its stock laid out, and everything measured from its work zero.
//!
//! Past this point everything is in the setup frame. Strategies, the linker, the
//! simulator and the post never see a rotation or a model coordinate. The one way
//! back is each place's frame ([`Prepared::places`]): a pick is found on its own
//! model, where its point is in model coordinates, and brought into the setup's
//! frame where each copy stands ([`Seat`], [`crate::setup::features`]).
//! [`Prepared::pieces`] names the copies the part was merged from.
//!
//! # Places
//!
//! A setup holds layouts at places on the bed (decision 0091): each turned its
//! own way and moved to where it stands. Each place has its own frame, which
//! takes its layout's coordinates into the setup's; the work zero is one for the
//! setup. A place where it is, the only one of its setup, has the frame a setup
//! had before places, and lays out bit for bit as it did. A model a layout holds
//! stands once at each place that holds the layout, and its copies are numbered
//! place by place.
//!
//! # Copies
//!
//! A model is one body and where each copy of it stands ([`Bodies`]): a model
//! laid on a sheet stands once for each copy, turned about Z and moved
//! ([`Stand`]); any other stands once, where it is. The body is never placed
//! again for a copy. Whatever is read from it, a pick above all, is found once
//! on the body and taken into the frame for each copy, through its stand and
//! then the frame ([`Frame::to_setup_as`]). A copy standing where it is does
//! nothing at all on the way, so a job without sheets is laid out bit for bit
//! as it was before copies.
//!
//! A stand only turns about Z and moves, so it keeps what lies level level and
//! a circle a circle of the same radius: a round edge's or hole's radius is read
//! from the body for every copy, and only its centre and axis are taken where
//! the copy stands.
//!
//! What every operation of the setup reads from the part alone is worked out
//! once, when first asked for, and kept with it: its shadow from above.
//!
//! # Fixtures
//!
//! The setup's fixtures, the clamps and vises on the table, are placed in its
//! frame beside the part, never in it ([`Prepared::fixtures`]): the part, its
//! faces, its bounds, its shadow and its heights are what they are without
//! them.

mod faces;
pub mod features;
mod fixtures;
pub mod frame;
mod memo;
pub mod pins;

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

use camcraft_geom::bvh::MeshBvh;
use camcraft_geom::contour::RegionError;
use camcraft_geom::mesh::{Aabb, MeshError, TriMesh};
use camcraft_geom::shadow::{Shadow, shadow_above};
use camcraft_geom::topology::Body;
use camcraft_sim::stock::{PartSurface, Stock, StockError};
use glam::{DVec2, DVec3};

use crate::arrange::Arrangement;
use crate::run::StartKey;
use camcraft_job::orientation::{BadOrientation, Orientation};
use camcraft_job::stand::{Stand, WHERE_IT_IS};
use camcraft_job::{
    Arranged, BoxOf, HeightContext, Job, JobError, Layout, LayoutPart, Origin, Setup, StockDef,
    StockSpec,
};
use camcraft_toolpath::cutter::dropcutter::DropCutter;
use camcraft_toolpath::cutter::flat_heights::{Flatness, flat_heights_said};
use camcraft_toolpath::fixtures::PlacedFixture;
use camcraft_toolpath::load::Grains;
pub use faces::{PartFace, PartFaces};
use features::FeatureError;
use frame::Frame;
use memo::Memo;

/// A model as the engine takes it: its body, and where each copy of it stands.
#[derive(Debug, Clone)]
pub struct Copies<'a> {
    /// Its triangles and topology, in model coordinates, where its own
    /// transform places it: one body however many copies stand.
    pub body: &'a Body,
    /// Where each copy stands, in order: one, [`Stand::NONE`], for a model off
    /// a sheet; one for each copy of a part repeated in a row or a grid
    /// ([`LayoutPart::stands`](camcraft_job::LayoutPart::stands)); none for one
    /// its sheet had no room for, which has nothing to machine.
    pub stands: Cow<'a, [Stand]>,
}

impl Copies<'_> {
    /// The box around every copy, in model coordinates; `None` when no copy
    /// stands or the body is empty. One copy standing where it is has the
    /// body's own box, bit for bit.
    pub fn bounds(&self) -> Option<Aabb> {
        let mesh = self.body.mesh();
        self.stands
            .iter()
            .filter_map(|s| stood_bounds(mesh, s))
            .reduce(|a, b| a.union(&b))
    }
}

/// The box around `mesh` where the copy standing at `stand` has it.
fn stood_bounds(mesh: &TriMesh, stand: &Stand) -> Option<Aabb> {
    if stand.is_none() {
        return mesh.bounds();
    }
    // Only moved, the box is moved: the same bit for bit, since adding the
    // same number keeps the points' order.
    if stand.turn.is_none() {
        let b = mesh.bounds()?;
        return Some(Aabb {
            min: b.min + stand.offset,
            max: b.max + stand.offset,
        });
    }
    // A turn by a free angle turns the box too, so the box is the stood
    // points', not the body's box stood.
    let mut points = mesh.vertices().iter().map(|&p| stand.point(p));
    let first = points.next()?;
    let (min, max) = points.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)));
    Some(Aabb { min, max })
}

/// A setup's parts as the engine takes them: for each layout it holds, each
/// part, by its place in the layout's list and its model, its body (its model
/// placed where the part puts it, in the layout's coordinates, with its
/// topology) and where each copy of it stands; and the models its fixtures
/// are, as their files have them, for each fixture to place where it says.
///
/// Parts given for no layout in particular ([`Bodies::standing`], or
/// collected from name and body pairs) are the parts of every layout that
/// has the model and was given none of its own: a model's file body is the
/// body of a part of it placed where its file puts it.
#[derive(Debug, Clone, Default)]
pub struct Bodies<'a> {
    layouts: BTreeMap<String, Vec<Given<'a>>>,
    everywhere: BTreeMap<&'a str, Copies<'a>>,
    files: BTreeMap<&'a str, &'a Body>,
}

/// One part of a layout as given: its place in the layout's list, its model,
/// and its copies.
#[derive(Debug, Clone)]
struct Given<'a> {
    part: usize,
    model: &'a str,
    copies: Copies<'a>,
}

impl<'a> Bodies<'a> {
    /// The parts named, each with its body and where its copies stand, the
    /// same in every layout that has it.
    pub fn standing(models: impl IntoIterator<Item = (&'a str, &'a Body, &'a [Stand])>) -> Self {
        Self {
            layouts: BTreeMap::new(),
            everywhere: models
                .into_iter()
                .map(|(name, body, stands)| {
                    let stands = Cow::Borrowed(stands);
                    (name, Copies { body, stands })
                })
                .collect(),
            files: BTreeMap::new(),
        }
    }

    /// The bodies `loaded` of layout `layout`'s parts, each by its place in
    /// the layout's list and its model, with the part itself, each standing
    /// where `arrangement` has it: as its sheet laid it, in its row or grid
    /// for a part repeated, or once where it is for any other. A part on a
    /// sheet that was not laid stands nowhere yet, and is left out, as a
    /// part not given is.
    pub fn arranged<'p>(
        loaded: impl IntoIterator<Item = (usize, &'a str, &'a Body, &'p LayoutPart)>,
        arrangement: &'a Arrangement,
        layout: &str,
    ) -> Self {
        Self::default().and_arranged(loaded, arrangement, layout)
    }

    /// The same, with layout `layout`'s parts added: for a setup that holds
    /// several layouts.
    #[must_use]
    pub fn and_arranged<'p>(
        self,
        loaded: impl IntoIterator<Item = (usize, &'a str, &'a Body, &'p LayoutPart)>,
        arrangement: &'a Arrangement,
        layout: &str,
    ) -> Self {
        let parts = loaded.into_iter().filter_map(|(part, name, body, p)| {
            let laid = arrangement.stands(layout, name)?;
            Some((part, name, body, p.stands(|| body.mesh().bounds(), laid)))
        });
        self.and_standing(layout, parts)
    }

    /// The same, with layout `layout`'s parts `parts` added, each by its
    /// place in the layout's list and its model, with its body and where its
    /// copies stand: as [`Bodies::and_arranged`], where what stands them is
    /// known already.
    #[must_use]
    pub fn and_standing(
        mut self,
        layout: &str,
        parts: impl IntoIterator<Item = (usize, &'a str, &'a Body, Cow<'a, [Stand]>)>,
    ) -> Self {
        let given = self.layouts.entry(layout.to_string()).or_default();
        for (part, model, body, stands) in parts {
            let copies = Copies { body, stands };
            match given.iter_mut().find(|g| g.part == part) {
                Some(g) => {
                    *g = Given {
                        part,
                        model,
                        copies,
                    }
                }
                None => given.push(Given {
                    part,
                    model,
                    copies,
                }),
            }
        }
        given.sort_by_key(|g| g.part);
        self
    }

    /// The same, with `files` the models the fixtures are, by name, each as
    /// its file has it, not turned or scaled by the model's own.
    #[must_use]
    pub fn with_files(mut self, files: impl IntoIterator<Item = (&'a str, &'a Body)>) -> Self {
        self.files.extend(files);
        self
    }

    /// Layout `layout`'s parts of model `name` that are loaded, in its
    /// order, each by its place in the layout's list, with its body and where
    /// its copies stand: none where none is.
    pub fn parts_of(&self, layout: &Layout, name: &str) -> Vec<(usize, &Copies<'a>)> {
        layout
            .parts_of(name)
            .filter_map(|(i, _)| Some((i, self.part(&layout.name, i, name)?)))
            .collect()
    }

    /// Layout `layout`'s part at `part` in its list, of model `name`: its
    /// body and where its copies stand, if it is loaded. Where the layout
    /// was given no part of the model, every part of it is the model given
    /// for no layout in particular, if it was.
    pub fn part(&self, layout: &str, part: usize, name: &str) -> Option<&Copies<'a>> {
        let given = self.layouts.get(layout).into_iter().flatten();
        let mine: Vec<&Given<'a>> = given.filter(|g| g.model == name).collect();
        if mine.is_empty() {
            return self.everywhere.get(name);
        }
        mine.into_iter().find(|g| g.part == part).map(|g| &g.copies)
    }

    /// A body of model `name`, as some layout given places it: for finding
    /// a pick's face or edge by its number, which each of the model's
    /// bodies has as its file does, wherever it is placed.
    pub fn any(&self, name: &str) -> Option<&'a Body> {
        self.layouts
            .values()
            .flatten()
            .find(|g| g.model == name)
            .map(|g| &g.copies)
            .or_else(|| self.everywhere.get(name))
            .map(|c| c.body)
    }

    /// Model `name` as its file has it, if it is given: what a fixture of it
    /// is placed from, by the fixture's transform on top of the model's own
    /// turn, scale and origin ([`ModelDef::own`](camcraft_job::ModelDef::own)),
    /// which this body never has.
    pub fn file(&self, name: &str) -> Option<&'a Body> {
        self.files.get(name).copied()
    }

    /// Every copy of model `name` where the setup laid out at `places`
    /// stands one: place by place, at each its layout's parts of the model
    /// in its order, and of each the copies in the order its sheet stands
    /// them, each with its body and its place's frame. `None` where no
    /// place's layout has the model as a loaded part; none where each that
    /// has it stands no copy.
    pub fn seats(&self, places: &[Placed], name: &str) -> Option<Vec<Seat<'a>>> {
        let mut held = false;
        let mut out = Vec::new();
        for (place, p) in places.iter().enumerate() {
            let at = p.parts.iter().enumerate().filter(|(_, m)| *m == name);
            for c in at.filter_map(|(i, _)| self.part(&p.layout, i, name)) {
                held = true;
                out.extend(c.stands.iter().map(|&stand| Seat {
                    place,
                    body: c.body,
                    stand,
                    frame: p.frame,
                }));
            }
        }
        held.then_some(out)
    }

    /// Model `name`'s one copy where the setup laid out at `places` stands
    /// it, for a pick that must mean one place, as the work zero does:
    /// refused where the model stands nowhere or more than once, at one
    /// place or across several, since which copy is first is no reason to
    /// pick it.
    pub fn standing_once(&self, places: &[Placed], name: &str) -> Result<Seat<'a>, PrepareError> {
        let seats = self
            .seats(places, name)
            .ok_or_else(|| FeatureError::NotLoaded(name.to_string()))?;
        match seats.as_slice() {
            [one] => Ok(*one),
            many => Err(PrepareError::NotOnce {
                model: name.to_string(),
                copies: many.len(),
            }),
        }
    }
}

/// One copy of a model where a setup stands it: at one of its places, and
/// there where its sheet stands it, if a sheet does.
#[derive(Debug, Clone, Copy)]
pub struct Seat<'a> {
    /// Which of the setup's places, by its order.
    pub place: usize,
    /// The body the copy is of, in its layout's coordinates.
    pub body: &'a Body,
    /// Where the copy stands in its layout.
    pub stand: Stand,
    /// How its place takes the layout's coordinates into the setup's.
    pub frame: Frame,
}

impl Seat<'_> {
    /// A point of its body in the setup's frame, where this copy has it.
    pub fn to_setup(&self, p: DVec3) -> DVec3 {
        self.frame.to_setup_as(&self.stand, p)
    }

    /// A direction of its body in the setup's frame, as this copy has it:
    /// turned, never moved.
    pub fn direction_to_setup(&self, v: DVec3) -> DVec3 {
        self.frame.direction_to_setup_as(&self.stand, v)
    }

    /// The point of its body this copy has at setup point `q`.
    pub fn to_model(&self, q: DVec3) -> DVec3 {
        self.frame.to_model_as(&self.stand, q)
    }
}

/// One of a setup's places, laid out: the layout it holds, the frame that
/// layout's coordinates are taken into the setup's by, and which of the
/// setup's blocks are its.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The layout, by name.
    pub layout: String,
    /// The model of each of the layout's parts, in its order, a model laid
    /// twice twice: what may stand at the place.
    pub parts: Vec<String>,
    /// The layout's way up at the place, and the setup's work zero as the
    /// layout stands there ([`Frame::origin`] is the work zero less the
    /// place's position).
    pub frame: Frame,
    /// Where on the bed the place stands its layout, turned: its position,
    /// as the job gives it.
    pub position: DVec3,
    /// Its blocks, by their places among the setup's
    /// ([`Prepared::stocks`]).
    pub blocks: Range<usize>,
}

/// How the places of a setup lay a direction of their layouts' XY in the
/// setup's level ([`Prepared::level`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Level {
    /// Every place lays it the same way: there, or nowhere where each looks
    /// at a side of its layout, where the direction stands upright.
    One(Option<DVec2>),
    /// Places lay it different ways, as places turned differently do.
    Differs,
}

/// How `places` lay direction `v` of their layouts' XY in the setup's level
/// ([`Frame::level`]): one way where every place lays it alike, as one
/// place does.
pub fn level(places: &[Placed], v: DVec2) -> Level {
    let mut each = places.iter().map(|p| p.frame.level(v));
    let Some(first) = each.next() else {
        return Level::One(None);
    };
    if each.all(|l| l == first) {
        Level::One(first)
    } else {
        Level::Differs
    }
}

/// How `places`, whose blocks are `blocks` ([`Prepared::stocks`]), lay a
/// stock's grain along `grain`, in the stock's XY, where it gives one: one
/// way where every place lays it alike, else block by block, each the way
/// its place lays it.
pub fn grains(places: &[Placed], blocks: &[Aabb], grain: Option<DVec2>) -> Grains {
    let Some(grain) = grain else {
        return Grains::One(None);
    };
    match level(places, grain) {
        Level::One(g) => Grains::One(g),
        Level::Differs => Grains::ByBlock(
            places
                .iter()
                .flat_map(|p| {
                    let g = p.frame.level(grain);
                    blocks
                        .get(p.blocks.clone())
                        .unwrap_or_default()
                        .iter()
                        .map(move |b| (b.min.truncate(), b.max.truncate(), g))
                })
                .collect(),
        ),
    }
}

impl<'a> FromIterator<(&'a str, &'a Body)> for Bodies<'a> {
    /// Each model a part standing once, where it is, its body its file's.
    fn from_iter<I: IntoIterator<Item = (&'a str, &'a Body)>>(models: I) -> Self {
        let models: Vec<(&'a str, &'a Body)> = models.into_iter().collect();
        Self::standing(models.iter().map(|&(name, body)| (name, body, WHERE_IT_IS)))
            .with_files(models)
    }
}

/// A setup that could not be prepared.
#[derive(Debug, thiserror::Error)]
pub enum PrepareError {
    /// The job did not describe it fully.
    #[error(transparent)]
    Job(#[from] JobError),
    /// A model it needs was not given.
    #[error("model '{0}' is not loaded")]
    NotLoaded(String),
    /// A model it needs has no geometry.
    #[error("model '{0}' has no geometry")]
    EmptyModel(String),
    /// Its orientation is not square.
    #[error(transparent)]
    Orientation(#[from] BadOrientation),
    /// The models could not be merged.
    #[error(transparent)]
    Mesh(#[from] MeshError),
    /// The work zero was picked on something that is no longer there.
    #[error("work zero: {0}")]
    Feature(#[from] FeatureError),
    /// The work zero was picked on a model that does not stand exactly once,
    /// so the pick is no one place.
    #[error(
        "the work zero is picked on '{model}', which {}: pick it on the stock, or on a model \
         that stands once",
        standing(.copies)
    )]
    NotOnce {
        /// The model.
        model: String,
        /// How many copies of it stand.
        copies: usize,
    },
    /// No copy of any of the models stands anywhere, so there is nothing to
    /// machine or to be around.
    #[error("no copy of {0} stands anywhere")]
    NoCopies(String),
    /// Blocks of two of the setup's places overlap seen from above: the
    /// material of one would be the other's too.
    #[error(
        "setup '{setup}' stands {first} and {second} where their blocks overlap, seen from \
         above: move one of them, by its place's position, until its blocks are clear of the \
         other's"
    )]
    PlacesOverlap {
        /// The setup.
        setup: String,
        /// The first place, said as `place 1 (layout 'board')`.
        first: String,
        /// The second.
        second: String,
    },
    /// Two parts of one model in a layout overlap seen from above, as a
    /// place has the layout ([decision 0114]).
    ///
    /// [decision 0114]: ../../../../docs/decisions/0114-a-model-in-a-layout-more-than-once.md
    #[error(
        "layout '{layout}' has model '{model}' {} and {} where they overlap, seen from above: \
         move one of them clear of the other",
        said_part(.model, *.first),
        said_part(.model, *.second)
    )]
    PartsOverlap {
        /// The layout.
        layout: String,
        /// The model.
        model: String,
        /// The first part, counted from 1 among the layout's parts of the
        /// model.
        first: usize,
        /// The second.
        second: usize,
    },
    /// A box or cylinder fixture's top is not above the table it stands on.
    #[error(
        "fixture '{fixture}' stands no higher than the table, the stock's bottom: its top is \
         {above:.3} mm above it; give it a top above the table"
    )]
    FixtureUnderTable {
        /// The fixture.
        fixture: String,
        /// How far its top is above the table, the bottom of the setup's
        /// stock: none or less.
        above: f64,
    },
}

/// The `k`-th part of model `model` in a layout, counted from 1, as the app
/// names it: the first by the model's name, the others with their number,
/// `'bowl'`, `'bowl (2)'`.
fn said_part(model: &str, k: usize) -> String {
    if k <= 1 {
        format!("'{model}'")
    } else {
        format!("'{model} ({k})'")
    }
}

/// How many copies of a model stand, as a sentence goes on.
fn standing(copies: &usize) -> String {
    match *copies {
        0 => "has no copy placed".into(),
        n => format!("stands {n} times"),
    }
}

/// One copy of one of the models merged into the part.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// The model, by name.
    pub model: String,
    /// Which part of its place's layout it is a copy of, by its place in the
    /// layout's list.
    pub part: usize,
    /// Which copy of it, by its place among the model's copies in the
    /// setup, place by place ([`Bodies::seats`]).
    pub copy: usize,
    /// Where the copy stands in its layout.
    pub stand: Stand,
    /// Which of the setup's places it stands at ([`Prepared::places`]).
    pub place: usize,
}

/// A setup in its own frame.
///
/// Its part is not to be changed once laid out: what is worked out from it
/// alone is kept with it, for every run that uses it to share: its shadow,
/// the index drops onto it search, the surface the simulator judges against,
/// and the heights of its flats.
#[derive(Debug, Clone)]
pub struct Prepared {
    /// Every model the setup machines, as one mesh.
    pub part: TriMesh,
    /// The copies it was merged from: each of the setup's models in its
    /// order, and each model's copies in theirs.
    pub pieces: Vec<Piece>,
    /// Which face of which of them each of its triangles is, and what each
    /// face exactly is, where its model says.
    faces: PartFaces,
    /// Its bounds.
    pub model_bounds: Aabb,
    /// Each stock block, place by place, as it was bought: what the
    /// simulator lays, and carries what earlier setups removed from.
    pub stocks: Vec<Aabb>,
    /// Each block as it stands when the setup starts, in the order of
    /// [`Prepared::stocks`] (decision 0108): in a setup that starts from
    /// others, the box round what they left of it, `None` where they left
    /// nothing of it ([`prepare_standing`]); otherwise the block itself. Its
    /// heights, its work zero where that is on the stock, and its fixtures'
    /// table are measured on it.
    pub standing: Vec<Option<Aabb>>,
    /// What it was laid out standing on, as [`prepare_standing`] was given
    /// it: `None` for blocks as bought.
    stood_on: Option<Vec<Option<Aabb>>>,
    /// Its places, in order: each the layout it holds and how that
    /// layout's coordinates became these.
    pub places: Vec<Placed>,
    /// The work zero on the bed: where the setup's origin is in the
    /// coordinates its places' layouts stand in, turned, each moved by its
    /// place's position. Fixtures stand on the bed, and are measured from
    /// it.
    pub origin: DVec3,
    /// The setup's fixtures, each where it stands in this frame, in the
    /// setup's order: apart from the part, which is as it would be without
    /// them. A run keeps every move clear of them
    /// ([`Fixtures`](camcraft_toolpath::fixtures::Fixtures), decision 0080).
    pub fixtures: Vec<PlacedFixture>,
    /// The dowel pins it bores the holes for, or is located on, in its frame
    /// ([`pins::Pinning`], decision 0125): `None` for a setup that does
    /// neither.
    pub pins: Option<pins::Pinning>,
    /// The part's shadow, once cast ([`Prepared::shadow`]).
    shadow: OnceLock<Shadow>,
    /// The part's spatial index, once built ([`Prepared::drop_cutter`]).
    bvh: OnceLock<Arc<MeshBvh>>,
    /// The part as the simulator sees it, for the grid it was laid out on,
    /// its first cell and its pitch ([`Prepared::part_surface_on`]).
    surface: Memo<(u64, u64, u64), PartSurface>,
    /// The heights of the part's flats, for the tolerance they were found to
    /// ([`Prepared::flat_heights`]).
    flats: Memo<(u64, bool), Vec<f64>>,
    /// The material it starts from, carried from what the setups it starts
    /// from left, for what it was carried from
    /// ([`crate::run::run_prepared_from`]): built once, so that a run kept
    /// from another puts its material back rather than cut it again.
    start: Memo<StartKey, Stock>,
}

impl Prepared {
    /// Whether the part was merged from a copy of model `model`.
    pub fn machines(&self, model: &str) -> bool {
        self.pieces.iter().any(|p| p.model == model)
    }

    /// Every copy of model `model` where this setup stands one, with
    /// `bodies`, place by place ([`Bodies::seats`]).
    pub fn seats<'a>(&self, bodies: &Bodies<'a>, model: &str) -> Option<Vec<Seat<'a>>> {
        bodies.seats(&self.places, model)
    }

    /// Copy `copy` of model `model`, as [`Prepared::seats`] numbers them.
    pub fn seat<'a>(&self, bodies: &Bodies<'a>, model: &str, copy: usize) -> Option<Seat<'a>> {
        self.seats(bodies, model)?.get(copy).copied()
    }

    /// Where `piece` stands: its body from `bodies`, with its stand and its
    /// place's frame.
    pub fn seat_of<'a>(&self, bodies: &Bodies<'a>, piece: &Piece) -> Option<Seat<'a>> {
        let place = self.places.get(piece.place)?;
        Some(Seat {
            place: piece.place,
            body: bodies.part(&place.layout, piece.part, &piece.model)?.body,
            stand: piece.stand,
            frame: place.frame,
        })
    }

    /// How its places lay direction `v` of their layouts' XY in the
    /// setup's level ([`Frame::level`]): one way where every place lays it
    /// alike, as one place does.
    pub fn level(&self, v: DVec2) -> Level {
        level(&self.places, v)
    }

    /// Which place block `block` ([`Prepared::stocks`]) is of.
    pub fn place_of_block(&self, block: usize) -> Option<usize> {
        self.places.iter().position(|p| p.blocks.contains(&block))
    }

    /// The box around the stock as it stands when the setup starts: every
    /// block that has material ([`Prepared::standing`]). Where none has, or
    /// there are none, the box round the blocks as bought, or the models'.
    pub fn stock_bounds(&self) -> Aabb {
        self.standing
            .iter()
            .flatten()
            .copied()
            .reduce(|a, b| a.union(&b))
            .unwrap_or_else(|| self.block_bounds())
    }

    /// The box around every stock block as it was bought
    /// ([`Prepared::stocks`]): what the simulator's grid covers.
    pub fn block_bounds(&self) -> Aabb {
        Aabb::union_all(&self.stocks).unwrap_or(self.model_bounds)
    }

    /// Each block as it stands when the setup starts, leaving out any with
    /// nothing left ([`Prepared::standing`]).
    pub fn standing_blocks(&self) -> Vec<Aabb> {
        self.standing.iter().flatten().copied().collect()
    }

    /// Each block as an operation reads it: its footprint as bought, its
    /// least corner and its greatest, and its top as it stands when the
    /// setup starts, or as bought where nothing of it is left.
    pub fn blocks_read(&self) -> Vec<(DVec2, DVec2, f64)> {
        self.stocks
            .iter()
            .zip(&self.standing)
            .map(|(b, s)| {
                let top = s.map_or(b.max.z, |s| s.max.z);
                (b.min.truncate(), b.max.truncate(), top)
            })
            .collect()
    }

    /// Whether it was laid out standing on `standing`, as
    /// [`prepare_standing`] takes it: `None` for blocks as bought.
    pub fn stands_on(&self, standing: Option<&[Option<Aabb>]>) -> bool {
        self.stood_on.as_deref() == standing
    }

    /// What a height resolves against in this setup: its stock's top and
    /// bottom as it stands when the setup starts ([`Prepared::stock_bounds`]),
    /// and its models'. No picks: an operation's are its own.
    pub fn heights(&self) -> HeightContext {
        let all = self.stock_bounds();
        HeightContext {
            stock_top: all.max.z,
            stock_bottom: all.min.z,
            model_top: self.model_bounds.max.z,
            model_bottom: self.model_bounds.min.z,
            picked: None,
        }
    }

    /// The part's shadow from straight above, cast onto a level below it:
    /// everything it covers, seen from the top. Its silhouette, and where a
    /// tool can touch it, are grown from this.
    ///
    /// Cast once, when first asked for, and kept for every operation after. A
    /// shadow that cannot be cast is not kept, since its error cannot be: it
    /// is cast again, and fails again, each time it is asked for.
    pub fn shadow(&self) -> Result<&Shadow, RegionError> {
        if let Some(cast) = self.shadow.get() {
            return Ok(cast);
        }
        let cast = shadow_above(&self.part, self.model_bounds.min.z - 1.0)?;
        Ok(self.shadow.get_or_init(|| cast))
    }

    /// Drops onto the part, its index built the first time one is asked for.
    pub fn drop_cutter(&self) -> DropCutter<'_> {
        let bvh = self.bvh.get_or_init(|| Arc::new(MeshBvh::new(&self.part)));
        DropCutter::sharing(&self.part, Arc::clone(bvh))
    }

    /// The part as the simulator sees it, over the stock's footprint on a grid
    /// of `pitch`: laid out the first time it is asked for at that pitch.
    pub fn part_surface(&self, pitch: f64) -> Result<Arc<PartSurface>, StockError> {
        self.part_surface_on(self.block_bounds().min.truncate(), pitch)
    }

    /// As [`part_surface`](Self::part_surface), on the grid whose first cell
    /// is at `origin`, at or before the stock's least X and Y: the grid a
    /// carried start is laid on ([`camcraft_sim::stock::lined_up`]).
    pub fn part_surface_on(
        &self,
        origin: DVec2,
        pitch: f64,
    ) -> Result<Arc<PartSurface>, StockError> {
        let key = (origin.x.to_bits(), origin.y.to_bits(), pitch.to_bits());
        self.surface.get_or_try(key, || {
            let all = self.block_bounds();
            PartSurface::from_mesh(&self.part, origin, all.max.truncate(), pitch)
        })
    }

    /// The material this setup starts from, carried, for `key`: the one kept
    /// where it was carried from the same, or else `make`'s, kept in its
    /// place. One is kept at a time.
    pub(crate) fn carried_start(
        &self,
        key: StartKey,
        make: impl FnOnce() -> Result<Stock, StockError>,
    ) -> Result<Arc<Stock>, StockError> {
        self.start.get_or_try(key, make)
    }

    /// The heights of the part's flats that face up, and with `tops` its
    /// tops too, found to `tolerance` ([`flat_heights_said`]): found the first
    /// time they are asked for so.
    pub fn flat_heights(&self, tolerance: f64, tops: bool) -> Arc<Vec<f64>> {
        let key = (tolerance.to_bits(), tops);
        self.flats.get_or(key, || {
            flat_heights_said(&self.part, |t| self.faces.flatness(t), tolerance, tops)
        })
    }

    /// Which face of which piece each of the part's triangles is.
    pub fn faces(&self) -> &PartFaces {
        &self.faces
    }

    /// The part's triangles, sorted into `count` meshes by `into`, which says
    /// of each, by the copy it is of and its face on that copy's model, which
    /// mesh it goes in, if any: each a mesh of the part's own points, so a
    /// triangle is exactly where it is in the part. Each triangle's face is
    /// the part's own word ([`Prepared::faces`]).
    pub fn by_face(
        &self,
        count: usize,
        into: impl Fn(&Piece, Option<u32>) -> Option<usize>,
    ) -> Result<Vec<TriMesh>, PrepareError> {
        Ok(self
            .by_face_saying(count, into)?
            .into_iter()
            .map(|(mesh, _)| mesh)
            .collect())
    }

    /// As [`by_face`](Self::by_face), each mesh with what the part's model
    /// says of each of its triangles' faces as a flat ([`PartFaces::flatness`]).
    pub fn by_face_saying(
        &self,
        count: usize,
        into: impl Fn(&Piece, Option<u32>) -> Option<usize>,
    ) -> Result<Vec<(TriMesh, Vec<Flatness>)>, PrepareError> {
        let mut sorted: Vec<(Vec<[u32; 3]>, Vec<Flatness>)> = vec![(Vec::new(), Vec::new()); count];
        for (t, tri) in self.part.triangles().iter().enumerate() {
            let Ok(t) = u32::try_from(t) else { break };
            let Some(face) = self.faces.face_of(t) else {
                continue;
            };
            let Some(piece) = self.pieces.get(face.piece as usize) else {
                continue;
            };
            if let Some((mesh, said)) = into(piece, Some(face.face)).and_then(|k| sorted.get_mut(k))
            {
                mesh.push(*tri);
                said.push(self.faces.flatness(t));
            }
        }
        let points = self.part.vertices();
        sorted
            .into_iter()
            .map(|(t, said)| Ok((TriMesh::new(points.to_vec(), t)?, said)))
            .collect()
    }

    /// The part's shadow, if [`Prepared::shadow`] has cast it already: never
    /// casts it, so a window can ask without waiting while another thread
    /// casts it.
    pub fn cast_shadow(&self) -> Option<&Shadow> {
        self.shadow.get()
    }

    /// Its shadow as cast, if it has been, in the setup's turned frame: before
    /// the work zero is taken off. It is the same for every work zero and every
    /// stock, so it is kept for whatever setup lays out the same models turned
    /// the same way ([`Prepared::adopt_shadow`]), rather than cast again.
    pub fn turned_shadow(&self) -> Option<Shadow> {
        let origin = self.origin.truncate();
        self.shadow.get().map(|s| s.translated(origin))
    }

    /// Take `turned`, the shadow of this setup's part in its turned frame, as
    /// [`Prepared::turned_shadow`] gave it for the same models, placed and
    /// tessellated the same, turned the same way: moved to its work zero, as
    /// its own, instead of casting one. Whether it was taken: not if it has one
    /// already.
    ///
    /// The work zero only moves the part, and the shadow is cast from below
    /// all of it, so moved by as much it is the shadow the part casts.
    pub fn adopt_shadow(&self, turned: &Shadow) -> bool {
        let origin = self.origin.truncate();
        self.shadow.set(turned.translated(-origin)).is_ok()
    }
}

/// The box around every copy of layout `layout`'s named parts, in its
/// coordinates. A part with no copy standing adds nothing, but some copy
/// must stand.
pub fn bounds_of(
    layout: &Layout,
    names: &[String],
    bodies: &Bodies<'_>,
) -> Result<Aabb, PrepareError> {
    if names.is_empty() {
        return Err(JobError::NoModels(String::new()).into());
    }
    let mut out: Option<Aabb> = None;
    for n in names {
        let parts = bodies.parts_of(layout, n.as_str());
        if parts.is_empty() {
            return Err(PrepareError::NotLoaded(n.clone()));
        }
        for (_, copies) in parts {
            // What has no box has no geometry, however many copies of it stand.
            if copies.body.mesh().vertices().is_empty() {
                return Err(PrepareError::EmptyModel(n.clone()));
            }
            if let Some(b) = copies.bounds() {
                out = Some(out.map_or(b, |o| o.union(&b)));
            }
        }
    }
    out.ok_or_else(|| PrepareError::NoCopies(quoted(names)))
}

/// `names`, each in quotes, as a list in a sentence: 'a', 'b' or 'c'.
fn quoted(names: &[String]) -> String {
    let all: Vec<String> = names.iter().map(|n| format!("'{n}'")).collect();
    match all.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => all.concat(),
    }
}

/// A stock block in layout `layout`'s coordinates. One around no named
/// parts is around what `all` gives, the box of every part of the layout.
fn block(
    layout: &Layout,
    spec: &StockSpec,
    all: &dyn Fn() -> Result<Aabb, PrepareError>,
    bodies: &Bodies<'_>,
) -> Result<Aabb, PrepareError> {
    Ok(match spec {
        StockSpec::AroundModels {
            models,
            margin,
            below,
        } => {
            let around = if models.is_empty() {
                all()?
            } else {
                bounds_of(layout, models, bodies)?
            };
            Aabb {
                min: DVec3::new(
                    around.min.x - margin[0],
                    around.min.y - margin[1],
                    around.min.z - below,
                ),
                max: DVec3::new(
                    around.max.x + margin[0],
                    around.max.y + margin[1],
                    around.max.z + margin[2],
                ),
            }
        }
        StockSpec::FixedBox(b) => {
            let against = if b.models.is_empty() {
                all()?
            } else {
                bounds_of(layout, &b.models, bodies)?
            };
            let ([px, py, pz], [sx, sy, sz]) = (b.place, b.size);
            let (lo, hi) = (against.min, against.max);
            let min = DVec3::new(
                px.low(lo.x, hi.x, sx),
                py.low(lo.y, hi.y, sy),
                pz.low(lo.z, hi.z, sz),
            );
            Aabb {
                min,
                max: min + DVec3::from_array(b.size),
            }
        }
        StockSpec::Arranged(a) => sheet_block(a),
    })
}

/// A sheet's block: where it is, wherever its parts stand on it.
fn sheet_block(a: &Arranged) -> Aabb {
    let min = DVec3::from_array(a.corner);
    Aabb {
        min,
        max: min + DVec3::from_array(a.size),
    }
}

/// Stock `stock` of `layout`, a block in the layout's coordinates: one block,
/// whichever setup holds the layout, at whichever place. `bodies` are the
/// layout's parts.
pub fn stock_block(
    layout: &Layout,
    stock: &StockDef,
    bodies: &Bodies<'_>,
) -> Result<Aabb, PrepareError> {
    match &stock.spec {
        StockSpec::Arranged(a) => Ok(sheet_block(a)),
        spec @ (StockSpec::AroundModels { .. } | StockSpec::FixedBox(_)) => block(
            layout,
            spec,
            &|| bounds_of(layout, &parts_of(layout), bodies),
            bodies,
        ),
    }
}

/// The models of `layout`'s parts, each once, in its order.
fn parts_of(layout: &Layout) -> Vec<String> {
    layout.models().map(str::to_string).collect()
}

/// The model of each of `layout`'s parts, in its order, a model laid twice
/// twice ([`Placed::parts`]).
fn each_part(layout: &Layout) -> Vec<String> {
    layout.parts.iter().map(|p| p.model.clone()).collect()
}

/// `b` turned the way the part sits. The turn only swaps and negates, so a box
/// stays a box: its corners' low and high ends are the new box.
fn turn(o: Orientation, b: &Aabb) -> Aabb {
    let (a, c) = (o.apply(b.min), o.apply(b.max));
    Aabb {
        min: a.min(c),
        max: a.max(c),
    }
}

/// `stands`, a block's material, kept within `bought`, the block, and each
/// of its faces within `tolerance` of the block's taken to be the block's,
/// bit for bit: a face nothing cut is where the block has it, whatever
/// rounding reading it from the simulator's grid and turning it brought.
pub fn on_faces_of(stands: &Aabb, bought: &Aabb, tolerance: f64) -> Aabb {
    let near = |a: f64, b: f64| if (a - b).abs() <= tolerance { b } else { a };
    let face = |s: DVec3, b: DVec3, keep: fn(f64, f64) -> f64| {
        DVec3::new(
            near(keep(s.x, b.x), b.x),
            near(keep(s.y, b.y), b.y),
            near(keep(s.z, b.z), b.z),
        )
    };
    Aabb {
        min: face(stands.min, bought.min, f64::max),
        max: face(stands.max, bought.max, f64::min),
    }
}

/// `v` moved by `by`: left as it is, bit for bit and its zeros' signs too,
/// where `by` is nought, as a place at no position moves nothing.
fn moved(v: DVec3, by: DVec3) -> DVec3 {
    let shift = |a: f64, b: f64| if b == 0.0 { a } else { a + b };
    DVec3::new(shift(v.x, by.x), shift(v.y, by.y), shift(v.z, by.z))
}

/// `b` moved by `by`, as [`moved`].
fn moved_box(b: &Aabb, by: DVec3) -> Aabb {
    Aabb {
        min: moved(b.min, by),
        max: moved(b.max, by),
    }
}

/// Where stock `stock` of `layout` is in a setup at a place whose frame is
/// `frame`: for showing a stock in a setup that holds its layout, as it
/// stands there.
pub fn stock_in_frame(
    layout: &Layout,
    stock: &StockDef,
    frame: &Frame,
    bodies: &Bodies<'_>,
) -> Result<Aabb, PrepareError> {
    let b = turn(frame.orientation, &stock_block(layout, stock, bodies)?);
    Ok(b.translated(-frame.origin))
}

/// One of a setup's places as it is being laid out: its layout, the parts
/// of it the setup machines, and its blocks, in the layout's coordinates.
struct At<'j> {
    place: &'j camcraft_job::LayoutPlace,
    layout: &'j Layout,
    machined: Vec<String>,
    blocks: Vec<Aabb>,
}

impl At<'_> {
    /// Its layout's way up.
    fn turned(&self) -> Orientation {
        self.place.orientation
    }

    /// Its position on the bed.
    fn position(&self) -> DVec3 {
        DVec3::from_array(self.place.position)
    }

    /// The place with its frame `frame`, its blocks `blocks` among the
    /// setup's.
    fn placed(&self, frame: Frame, blocks: Range<usize>) -> Placed {
        Placed {
            layout: self.layout.name.clone(),
            parts: each_part(self.layout),
            frame,
            position: self.position(),
            blocks,
        }
    }
}

/// Where setup `index`'s part and stock are, in its own frame: at each of
/// its places, the parts of its layout the setup machines merged, and each
/// of the layout's stocks a block, all turned the way the place has the
/// layout and moved to where it stands, and measured from the setup's work
/// zero. `bodies` are its layouts' parts, and its fixtures' models.
///
/// A setup with one place where it is lays out exactly as a setup did
/// before places: the place's frame is the setup's.
///
/// Its blocks stand as bought. A setup that starts from others is laid out
/// on what they left ([`prepare_standing`], [`crate::run::prepare_from`]).
pub fn prepare(job: &Job, index: usize, bodies: &Bodies<'_>) -> Result<Prepared, PrepareError> {
    prepare_standing(job, index, bodies, None)
}

/// As [`prepare`], its blocks standing as `standing` has them, where it is
/// given (decision 0108): for each block, place by place and at each place
/// in its layout's order, the box round its material in its layout's
/// coordinates, or `None` where nothing is left of it, as the setups it
/// starts from left it ([`crate::run::standing_of`]). The block as it stands
/// is the box round its material: its lowest rests on the bed and its
/// highest is its top, in this setup's way up. Its heights, its work zero
/// where that is a point of the stock's box, and its fixtures' table are
/// measured on it; the simulator still lays the blocks as bought
/// ([`Prepared::stocks`]) and carries what was removed from them.
///
/// A face of a block within the job's tolerance of where it was bought is
/// taken to be there, so a block nothing cut is laid out exactly as
/// [`prepare`] lays it. A list that does not give every block is taken as
/// none.
pub fn prepare_standing(
    job: &Job,
    index: usize,
    bodies: &Bodies<'_>,
    standing: Option<&[Option<Aabb>]>,
) -> Result<Prepared, PrepareError> {
    let Laid {
        setup,
        at,
        given,
        origin,
        places,
        stocks,
        standing,
    } = laid(job, index, bodies, standing)?;

    // Each copy of each part it machines, place by place, in the setup's
    // order, each model's copies numbered across its parts, in its layout's
    // order, and across the places.
    let mut pieces: Vec<(Piece, &Body)> = Vec::new();
    let mut counted: BTreeMap<&str, usize> = BTreeMap::new();
    for (place, a) in at.iter().enumerate() {
        apart_parts(a.layout, a.turned(), bodies)?;
        for n in &a.machined {
            let parts = bodies.parts_of(a.layout, n.as_str());
            if parts.is_empty() {
                return Err(PrepareError::NotLoaded(n.clone()));
            }
            for (part, copies) in parts {
                let first = counted.entry(n.as_str()).or_insert(0);
                let from = *first;
                *first += copies.stands.len();
                pieces.extend(copies.stands.iter().enumerate().map(|(copy, &stand)| {
                    let piece = Piece {
                        model: n.clone(),
                        part,
                        copy: from + copy,
                        stand,
                        place,
                    };
                    (piece, copies.body)
                }));
            }
        }
    }

    // Each copy is taken into the frame alone, then they are merged: each point
    // is moved the same either way, so a model standing once where it is lays
    // out exactly as it would merged first and moved after.
    let frame_of = |piece: &Piece| places.get(piece.place).map(|p| p.frame).unwrap_or_default();
    let laid: Vec<TriMesh> = pieces
        .iter()
        .map(|(piece, body)| {
            let frame = frame_of(piece);
            body.mesh().mapped(|p| frame.to_setup_as(&piece.stand, p))
        })
        .collect::<Result<_, _>>()?;
    let faces = PartFaces::new(pieces.iter().map(|(piece, body)| {
        let frame = frame_of(piece);
        (
            *body,
            faces::affine_of(|p| frame.to_setup_as(&piece.stand, p)),
        )
    }));
    let part = match <[TriMesh; 1]>::try_from(laid) {
        Ok([one]) => one,
        Err(laid) => TriMesh::merged(&laid.iter().collect::<Vec<_>>())?,
    };
    let pieces = pieces.into_iter().map(|(piece, _)| piece).collect();
    let model_bounds = part
        .bounds()
        .ok_or_else(|| PrepareError::EmptyModel(setup.name.clone()))?;
    let pins = pinning_of(job, index, (&places, &stocks, &standing), bodies)?;
    let mut prepared = Prepared {
        part,
        pieces,
        faces,
        model_bounds,
        stocks,
        standing,
        stood_on: given.map(<[Option<Aabb>]>::to_vec),
        places,
        origin,
        fixtures: Vec::new(),
        pins,
        shadow: OnceLock::new(),
        bvh: OnceLock::new(),
        surface: Memo::new(),
        flats: Memo::new(),
        start: Memo::new(),
    };
    // Placed against the stock and heights laid out without them.
    prepared.fixtures = fixtures::place(job, setup, &prepared, bodies)?;
    Ok(prepared)
}

/// A setup's places laid out on the bed, before its part is: what
/// [`prepare_standing`] lays its part out in, and all that a setup located
/// on pins needs of the setup it starts from.
struct Laid<'j, 's> {
    setup: &'j Setup,
    at: Vec<At<'j>>,
    /// What it stands on, where every block was given.
    given: Option<&'s [Option<Aabb>]>,
    /// The work zero on the bed.
    origin: DVec3,
    places: Vec<Placed>,
    stocks: Vec<Aabb>,
    standing: Vec<Option<Aabb>>,
}

/// Setup `index` of `job` laid out on the bed, its blocks standing as
/// `standing` has them where it is given ([`prepare_standing`]): each
/// place's layout, blocks and parts turned its way and moved to where it
/// stands, the work zero found among them, and each place's frame. A setup
/// located on pins ([`Job::pinned_from`]) has its work zero's X and Y where
/// the setup it starts from, laid out from fresh blocks as it is, has the
/// holes ([`pins::pinned_zero`]).
fn laid<'j, 's>(
    job: &'j Job,
    index: usize,
    bodies: &Bodies<'_>,
    standing: Option<&'s [Option<Aabb>]>,
) -> Result<Laid<'j, 's>, PrepareError> {
    let setup: &Setup = job.setups.get(index).ok_or(JobError::NoSetups)?;
    if setup.places.is_empty() {
        return Err(JobError::NoLayout(setup.name.clone()).into());
    }
    let mut at: Vec<At<'_>> = Vec::with_capacity(setup.places.len());
    for place in &setup.places {
        let layout = job
            .layout(&place.layout)
            .ok_or_else(|| JobError::UnknownLayout {
                setup: setup.name.clone(),
                layout: place.layout.clone(),
            })?;
        place.orientation.check()?;
        let machined: Vec<String> = setup
            .machined(layout)
            .into_iter()
            .map(str::to_string)
            .collect();
        let blocks = blocks_of(layout, setup, bodies)?;
        at.push(At {
            place,
            layout,
            machined,
            blocks,
        });
    }
    if at.iter().all(|a| a.machined.is_empty()) {
        return Err(JobError::NoModels(setup.name.clone()).into());
    }
    // Each block as it stands, turned its place's way: where it was bought
    // wherever a face is within the tolerance of it.
    let count: usize = at.iter().map(|a| a.blocks.len()).sum();
    let given = standing.filter(|s| s.len() == count);
    let mut given_each = given.map(|s| s.iter());
    let mut stands_turned: Vec<Vec<Option<Aabb>>> = Vec::with_capacity(at.len());
    for a in &at {
        stands_turned.push(
            a.blocks
                .iter()
                .map(|b| {
                    let bought = turn(a.turned(), b);
                    match given_each.as_mut().and_then(Iterator::next) {
                        None => Some(bought),
                        Some(None) => None,
                        Some(Some(s)) => {
                            Some(on_faces_of(&turn(a.turned(), s), &bought, job.tolerance))
                        }
                    }
                })
                .collect(),
        );
    }

    // On the bed: each place's blocks and parts turned its way and moved to
    // where it stands.
    let mut on_bed: Vec<Aabb> = Vec::new();
    let mut standing_on_bed: Vec<Aabb> = Vec::new();
    let mut model_on_bed: Option<Aabb> = None;
    for (a, stands) in at.iter().zip(&stands_turned) {
        on_bed.extend(
            a.blocks
                .iter()
                .map(|b| moved_box(&turn(a.turned(), b), a.position())),
        );
        standing_on_bed.extend(stands.iter().flatten().map(|s| moved_box(s, a.position())));
        if !a.machined.is_empty() {
            let b = moved_box(
                &turn(a.turned(), &bounds_of(a.layout, &a.machined, bodies)?),
                a.position(),
            );
            model_on_bed = Some(model_on_bed.map_or(b, |m| m.union(&b)));
        }
    }
    let model_on_bed = model_on_bed.ok_or_else(|| JobError::NoModels(setup.name.clone()))?;
    // The places as the bed has them, measured from no work zero: where a
    // pick for the work zero is found.
    let on_bed_places: Vec<Placed> = at
        .iter()
        .map(|a| {
            a.placed(
                Frame {
                    orientation: a.turned(),
                    origin: DVec3::ZERO,
                },
                0..0,
            )
        })
        .collect();
    // The stock's box is the stock as it stands; where nothing at all is
    // left of it, as bought.
    let stock_on_bed = if standing_on_bed.is_empty() {
        &on_bed
    } else {
        &standing_on_bed
    };
    let mut origin = work_zero(
        job,
        setup,
        (&at, &on_bed_places),
        bodies,
        stock_on_bed,
        model_on_bed,
    )?;
    // Located on pins: X and Y where the setup it starts from has the holes.
    if let Some([x, y]) = pinned_zero(job, index, &at, bodies)? {
        origin.x = x;
        origin.y = y;
    }

    // Each place's frame: the work zero less where the place stands.
    let mut places: Vec<Placed> = Vec::with_capacity(at.len());
    let mut stocks: Vec<Aabb> = Vec::new();
    let mut standing: Vec<Option<Aabb>> = Vec::new();
    for (a, stands) in at.iter().zip(&stands_turned) {
        let frame = Frame {
            orientation: a.turned(),
            origin: origin - a.position(),
        };
        let first = stocks.len();
        stocks.extend(
            a.blocks
                .iter()
                .map(|b| turn(a.turned(), b).translated(-frame.origin)),
        );
        standing.extend(
            stands
                .iter()
                .map(|s| s.map(|s| s.translated(-frame.origin))),
        );
        places.push(a.placed(frame, first..stocks.len()));
    }
    apart(setup, &places, &stocks)?;
    Ok(Laid {
        setup,
        at,
        given,
        origin,
        places,
        stocks,
        standing,
    })
}

/// Where setup `index` of `job`, located on pins, has its work zero's X and
/// Y on the bed, its places `at`: where the setup it starts from, laid out
/// from fresh blocks, has the holes ([`pins::pinned_zero`]). `None` for a
/// setup located by its edges, or one that is not the one block of the
/// setup it starts from turned end over end about X or Y, which the job's
/// check refuses ([`Job::check_locate`]).
fn pinned_zero(
    job: &Job,
    index: usize,
    at: &[At<'_>],
    bodies: &Bodies<'_>,
) -> Result<Option<[f64; 2]>, PrepareError> {
    let Some(from) = job.pinned_from(index) else {
        return Ok(None);
    };
    // The setup it starts from starts from fresh blocks (`check_locate`),
    // and is never itself located on pins, so this goes one setup deep.
    if job.pinned_from(from).is_some() {
        return Ok(None);
    }
    let earlier = laid(job, from, bodies, None)?;
    let (Some(e), [here], Some(ea)) = (earlier.places.first(), at, earlier.at.first()) else {
        return Ok(None);
    };
    let (Some(block), 1, 1) = (ea.blocks.first(), ea.blocks.len(), here.blocks.len()) else {
        return Ok(None);
    };
    Ok(pins::pinned_zero(
        &e.frame,
        block,
        here.turned(),
        here.position(),
    ))
}

/// The pins setup `index` of `job` bores the holes for, or is located on,
/// in its frame, laid out at `places` with its blocks as bought `stocks` and
/// as they stand `standing` ([`pins::Pinning`]). The holes are found where
/// the setup that bores them has them, laid out from fresh blocks: for the
/// setup located on them, they are at the same X and Y in its own frame
/// ([`pins::pinned_zero`]), the top and bottom its own.
fn pinning_of(
    job: &Job,
    index: usize,
    (places, stocks, standing): (&[Placed], &[Aabb], &[Option<Aabb>]),
    bodies: &Bodies<'_>,
) -> Result<Option<pins::Pinning>, PrepareError> {
    let top_of = |stocks: &[Aabb], standing: &[Option<Aabb>]| {
        standing
            .first()
            .copied()
            .flatten()
            .or_else(|| stocks.first().copied())
            .map(|b| b.max.z)
    };
    // The holes it bores.
    if let Some((_, located)) = job.pin_holes_of(index)
        && job.pinned_from(located) == Some(index)
    {
        let (Some(&block), Some(top)) = (stocks.first(), top_of(stocks, standing)) else {
            return Ok(None);
        };
        return Ok(pins::pinning(
            job,
            (index, located),
            places,
            (block, top),
            bodies,
        ));
    }
    // The pins it is located on, as the setup that bores them has them.
    let Some(from) = job.pinned_from(index) else {
        return Ok(None);
    };
    if job.pinned_from(from).is_some() {
        return Ok(None);
    }
    let earlier = laid(job, from, bodies, None)?;
    let (Some(&block), Some(&own), Some(top)) = (
        earlier.stocks.first(),
        stocks.first(),
        top_of(stocks, standing),
    ) else {
        return Ok(None);
    };
    let Some(mut found) = pins::pinning(
        job,
        (from, index),
        &earlier.places,
        (block, block.max.z),
        bodies,
    ) else {
        return Ok(None);
    };
    let into = found.stock_bottom - found.bottom;
    found.top = top;
    found.stock_bottom = own.min.z;
    found.bottom = own.min.z - into;
    Ok(Some(found))
}

/// How far two blocks of two places may reach into each other, seen from
/// above, and still be apart: a touch, not an overlap.
const TOUCH: f64 = 1.0e-9;

/// Refused where blocks of two of `setup`'s `places` overlap seen from
/// above. The simulator's blocks are columns down to its floor, and what a
/// setup carries from another is taken block by block, so two places'
/// blocks over one spot would be one material.
fn apart(setup: &Setup, places: &[Placed], stocks: &[Aabb]) -> Result<(), PrepareError> {
    let said = |k: usize| {
        let layout = places.get(k).map_or("", |p| p.layout.as_str());
        format!("place {} (layout '{layout}')", k + 1)
    };
    for (i, a) in places.iter().enumerate() {
        for (j, b) in places.iter().enumerate().skip(i + 1) {
            let meet = a.blocks.clone().filter_map(|x| stocks.get(x)).any(|p| {
                b.blocks.clone().filter_map(|y| stocks.get(y)).any(|q| {
                    p.min.x < q.max.x - TOUCH
                        && q.min.x < p.max.x - TOUCH
                        && p.min.y < q.max.y - TOUCH
                        && q.min.y < p.max.y - TOUCH
                })
            });
            if meet {
                return Err(PrepareError::PlacesOverlap {
                    setup: setup.name.clone(),
                    first: said(i),
                    second: said(j),
                });
            }
        }
    }
    Ok(())
}

/// Refused where two parts of one model in `layout`, turned `turned` as a
/// place has it, overlap seen from above: some copy of one with some copy
/// of the other, by the boxes round them. A pick on the model is cut on
/// every copy, so the faces of one copy inside another would be cut through
/// the other; and a copy under another could not be reached. A model a
/// sheet arranges is one part, whose copies the sheet keeps apart.
fn apart_parts(
    layout: &Layout,
    turned: Orientation,
    bodies: &Bodies<'_>,
) -> Result<(), PrepareError> {
    for model in layout.models() {
        let parts = bodies.parts_of(layout, model);
        if parts.len() < 2 {
            continue;
        }
        let boxes: Vec<Vec<Aabb>> = parts
            .iter()
            .map(|(_, c)| {
                let mesh = c.body.mesh();
                c.stands
                    .iter()
                    .filter_map(|s| stood_bounds(mesh, s))
                    .map(|b| turn(turned, &b))
                    .collect()
            })
            .collect();
        for (i, a) in boxes.iter().enumerate() {
            for (j, b) in boxes.iter().enumerate().skip(i + 1) {
                let meet = a.iter().any(|p| {
                    b.iter().any(|q| {
                        p.min.x < q.max.x - TOUCH
                            && q.min.x < p.max.x - TOUCH
                            && p.min.y < q.max.y - TOUCH
                            && q.min.y < p.max.y - TOUCH
                    })
                });
                if meet {
                    return Err(PrepareError::PartsOverlap {
                        layout: layout.name.clone(),
                        model: model.to_string(),
                        first: i + 1,
                        second: j + 1,
                    });
                }
            }
        }
    }
    Ok(())
}

/// Each of `layout`'s stock blocks, in its coordinates, for `setup`, which
/// holds it. A block around no named models is around every part of it,
/// whichever of them the setup machines.
fn blocks_of(
    layout: &Layout,
    setup: &Setup,
    bodies: &Bodies<'_>,
) -> Result<Vec<Aabb>, PrepareError> {
    if layout.stocks.is_empty() {
        return Err(JobError::NoStock(setup.name.clone()).into());
    }
    let all = || bounds_of(layout, &parts_of(layout), bodies);
    layout
        .stocks
        .iter()
        .map(|s| block(layout, &s.spec, &all, bodies))
        .collect()
}

/// Where `setup`'s work zero is on the bed, with each place's layout turned
/// its way and moved to where it stands: its blocks there are `on_bed`, and
/// the box round the parts it machines there `model_on_bed`. A point picked
/// on a model is found where its one copy stands, `places` as the bed has
/// them, each `at` its position.
fn work_zero(
    job: &Job,
    setup: &Setup,
    (at, places): (&[At<'_>], &[Placed]),
    bodies: &Bodies<'_>,
    on_bed: &[Aabb],
    model_on_bed: Aabb,
) -> Result<DVec3, PrepareError> {
    Ok(match &setup.origin {
        Origin::ModelOrigin { offset } => DVec3::from_array(*offset),
        Origin::Point { point, offset } => {
            let seat = bodies.standing_once(places, &point.model)?;
            let tol = features::tolerance(job.tolerance, seat.body);
            let (p, _) = features::find_point(seat.body, point, tol)?;
            let position = at.get(seat.place).map_or(DVec3::ZERO, At::position);
            moved(seat.to_setup(p), position) + DVec3::from_array(*offset)
        }
        &Origin::BoxPoint {
            of,
            x,
            y,
            z,
            offset,
        } => {
            let b = match of {
                BoxOf::Stock => Aabb::union_all(on_bed).unwrap_or(model_on_bed),
                BoxOf::Model => model_on_bed,
            };
            DVec3::new(
                x.pick(b.min.x, b.max.x),
                y.pick(b.min.y, b.max.y),
                z.pick(b.min.z, b.max.z),
            ) + DVec3::from_array(offset)
        }
    })
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests_places;
