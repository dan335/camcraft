//! The part as an operation's tool meets it.
//!
//! Every 3D strategy drops its tool onto the part, and those that cut at
//! levels ask where at a level it may not be. Each asks it of [`PartSurfaces`],
//! not of the part's mesh, so what an operation meets is said in one place,
//! and no strategy needs to know what it is: the whole part, met by the
//! operation's tool, or the part's faces in groups.
//!
//! A tool is held over it once, as a [`Seat`], before anything is dropped:
//! whatever the part asks of the tool is worked out then, and a drop is the
//! drop-cutter's own, exact, with nothing worked out again for it.
//!
//! # Groups
//!
//! An operation's [`Surfaces`](camcraft_job::Surfaces) put the part's faces in
//! groups, each machined or avoided, and each met by the tool grown by the
//! group's own offsets as well as the operation's stock to leave. Each group is
//! a mesh of its faces with an index of its own. The tool rests on whatever is
//! highest: dropped, it comes to rest on the highest of each
//! group's drops, exactly, and at a level it may be only where none of them
//! forbids it. A pass laid on that is kept where it rests on a face machined,
//! and cut out where it rests on one avoided alone ([`Seat::avoids`]); resting
//! on both, to within the tolerance, it is machined, so a ring round the foot
//! of an avoided wall, touching the machined floor, stays.
//!
//! An operation that puts nothing in groups meets the whole part, through the
//! drop-cutter the part's every operation shares, exactly as before there were
//! groups.

use std::sync::{Arc, OnceLock};

use camcraft_geom::bvh::MeshBvh;
use camcraft_geom::contour::{Region, RegionError};
use camcraft_geom::mesh::TriMesh;
use camcraft_geom::shadow::{Shadow, shadow_above};
use camcraft_geom::topology::CREASE_DEGREES;
use camcraft_job::tool_shape::{ToolError, ToolProfile};
use glam::{DVec3, dvec3};

use crate::cutter::allowance::{Allowance, EffectiveTool, Grown};
use crate::cutter::contact::{APART, Holder, Resting};
use crate::cutter::dropcutter::DropCutter;
use crate::cutter::flat_heights::{Flatness, flat_heights_said, merged_highest};
use crate::cutter::placed::Placed;
use crate::keep::{Keep, Kept, Key};
use crate::reach::{LevelReach, ReachError, RestOfTool};

/// The part as an operation's tool meets it: what the tool comes to rest on,
/// dropped anywhere, and what keeps it off at a level.
#[derive(Debug, Clone)]
pub struct PartSurfaces<'a> {
    form: Form<'a>,
    /// Where what is worked out from it alone is kept, and the key of what
    /// it is made from: none for a part that is not the setup's own as laid
    /// out, of which nothing is kept ([`PartSurfaces::kept_in`]).
    kept: Option<(Arc<Keep>, Key)>,
}

/// What the part is, to the operation.
#[derive(Debug, Clone)]
enum Form<'a> {
    /// All of it, as it is, met by the tool itself.
    Whole(DropCutter<'a>),
    /// Its faces in groups, each met by the tool as the group grows it:
    /// shared by every operation that puts the same faces in the same groups.
    Grouped(Arc<Groups>),
}

/// The part's faces in groups, as one or more operations meet them
/// ([`PartSurfaces::sharing`]): each group's mesh and its index, built once.
#[derive(Debug)]
pub struct Groups(Vec<Group>);

impl Groups {
    /// `groups`, between them every face the part has. A group of no
    /// triangles is left out: there is nothing of it to meet.
    pub fn new(groups: Vec<Group>) -> Self {
        Self(groups.into_iter().filter(|g| !g.mesh.is_empty()).collect())
    }
}

impl Kept for Groups {
    fn bytes(&self) -> usize {
        // Each mesh's points and triangles, and about as much again and
        // half for its index.
        self.0
            .iter()
            .map(|g| {
                let mesh = size_of_val(g.mesh.vertices()) + g.mesh.len() * size_of::<[u32; 3]>();
                mesh + g.mesh.len() * 96 + g.said.len()
            })
            .sum()
    }
}

/// Some of the part's faces, as an operation meets them: their triangles,
/// with an index of their own, how much more the tool is grown to meet them
/// than by the operation's stock to leave, and whether they are machined.
#[derive(Debug)]
pub struct Group {
    mesh: TriMesh,
    bvh: Arc<MeshBvh>,
    offset: Allowance,
    machined: bool,
    /// Its faces' shadow from above, cast the first time it is asked for.
    shadow: OnceLock<Shadow>,
    /// What each of its triangles' faces is, as a flat or a top; a plane for
    /// each to its triangles, where empty.
    said: Vec<Flatness>,
}

impl Group {
    /// The faces `mesh`, met by the tool grown by `offset` as well as by the
    /// operation's stock to leave: machined, or avoided.
    pub fn new(mesh: TriMesh, offset: Allowance, machined: bool) -> Self {
        let bvh = Arc::new(MeshBvh::new(&mesh));
        Self {
            mesh,
            bvh,
            offset,
            machined,
            shadow: OnceLock::new(),
            said: Vec::new(),
        }
    }

    /// The group, with what the part's model says of each of its triangles'
    /// faces as a flat, in their order ([`Prepared::by_face_saying`]).
    ///
    /// [`Prepared::by_face_saying`]: camcraft_core::setup::Prepared::by_face_saying
    pub fn saying(self, said: Vec<Flatness>) -> Self {
        Self { said, ..self }
    }

    /// The shadow its faces cast from above, from below all of them.
    fn shadow(&self) -> Result<&Shadow, RegionError> {
        if let Some(cast) = self.shadow.get() {
            return Ok(cast);
        }
        let below = self.mesh.bounds().map_or(0.0, |b| b.min.z) - 1.0;
        let cast = shadow_above(&self.mesh, below)?;
        Ok(self.shadow.get_or_init(|| cast))
    }
}

impl<'a> PartSurfaces<'a> {
    /// The whole part, as `cutter` drops onto it: the part's own drop-cutter,
    /// sharing its index with every other.
    pub fn whole(cutter: DropCutter<'a>) -> Self {
        Self {
            form: Form::Whole(cutter),
            kept: None,
        }
    }

    /// The part as `groups` of its faces, between them every face it has.
    /// A group of no triangles is left out: there is nothing of it to meet.
    pub fn grouped(groups: Vec<Group>) -> Self {
        Self::sharing(Arc::new(Groups::new(groups)))
    }

    /// The part as `groups` of its faces, built already and shared.
    pub fn sharing(groups: Arc<Groups>) -> Self {
        Self {
            form: Form::Grouped(groups),
            kept: None,
        }
    }

    /// The same part, with what is worked out from it and a tool alone, the
    /// regions a tool may not be in at a level, kept in `keep` by `key`, the
    /// key of what the part is made from: the setup as laid out and the
    /// groups its faces are in. Only a part that is all `key` says may be
    /// given one.
    pub fn kept_in(self, keep: Arc<Keep>, key: Key) -> Self {
        Self {
            kept: Some((keep, key)),
            ..self
        }
    }

    /// The key of what it is made from, where it has one
    /// ([`PartSurfaces::kept_in`]).
    pub fn key(&self) -> Option<Key> {
        self.kept.as_ref().map(|(_, key)| *key)
    }

    /// `tool` held over the part, to be dropped onto it anywhere: over each
    /// group grown by its offsets too, a cone grown as the pieces it is
    /// ([`Grown`]).
    pub fn under(&self, tool: &EffectiveTool) -> Result<Seat<'_>, ToolError> {
        let on = match &self.form {
            Form::Whole(cutter) => On::Whole(cutter),
            Form::Grouped(groups) => On::Grouped(
                groups
                    .0
                    .iter()
                    .map(|g| {
                        Ok(Held {
                            cutter: DropCutter::sharing(&g.mesh, Arc::clone(&g.bvh)),
                            tool: grown(tool, g.offset)?,
                            machined: g.machined,
                        })
                    })
                    .collect::<Result<_, ToolError>>()?,
            ),
        };
        Ok(Seat { tool: *tool, on })
    }

    /// Where at a level `tool` may not be, against the part, to `tolerance`,
    /// kept off it by the rest of the tool too where `rest` gives it
    /// ([`LevelReach::grouped`]): against each group, grown by its offsets
    /// too, wherever any of them forbids it; a tool grown as pieces, against
    /// the group by each of them.
    pub fn reach(
        &self,
        tool: &EffectiveTool,
        tolerance: f64,
        rest: Option<RestOfTool<'_>>,
    ) -> Result<LevelReach<'_>, ReachError> {
        let reach = match &self.form {
            Form::Whole(cutter) => LevelReach::grouped([(cutter.mesh(), *tool)], tolerance, rest),
            Form::Grouped(groups) => {
                let meshes = groups
                    .0
                    .iter()
                    .map(|g| Ok((&g.mesh, grown(tool, g.offset)?)))
                    .collect::<Result<Vec<_>, ToolError>>()?;
                LevelReach::grouped(
                    meshes
                        .iter()
                        .flat_map(|(mesh, tool)| tool.pieces().iter().map(|piece| (*mesh, *piece))),
                    tolerance,
                    rest,
                )
            }
        }?;
        // Its answers kept by the part, the tool as its bands and what was
        // asked of it before, where the part is kept.
        Ok(match &self.kept {
            Some((keep, key)) => reach.kept_in(Arc::clone(keep), *key),
            None => reach,
        })
    }

    /// The widest `tool` is grown to meet any of the part: where it touches
    /// the part, seen from above, is within this of the part's shadow.
    pub fn widest(&self, tool: &EffectiveTool) -> f64 {
        match &self.form {
            Form::Whole(_) => tool.max_radius(),
            Form::Grouped(groups) => groups
                .0
                .iter()
                .map(|g| tool.max_radius() + g.offset.radial())
                .fold(tool.max_radius(), f64::max),
        }
    }

    /// Where `tool` touches the part, seen from above, to `tolerance`
    /// (`contact_region`): within its widest radius of `shadow`, the whole
    /// part's; and, where a group grows it wider, within that radius of the
    /// group's own faces. Grown as wide as the widest group all round, the
    /// part would be touched where the tool meets nothing, and a pattern laid
    /// from where it stops touching, as scallop's is, would move.
    pub fn contact(
        &self,
        shadow: &Shadow,
        tool: &EffectiveTool,
        tolerance: f64,
    ) -> Result<Region, RegionError> {
        self.touched(shadow, tool, tolerance, contact_region)
    }

    /// As [`contact`](Self::contact), a tolerance past where `tool` stops
    /// touching the part rather than short of it (`past_contact`): for a
    /// pattern that finds that line itself, as scallop's does.
    pub fn past_contact(
        &self,
        shadow: &Shadow,
        tool: &EffectiveTool,
        tolerance: f64,
    ) -> Result<Region, RegionError> {
        self.touched(shadow, tool, tolerance, past_contact)
    }

    /// `region` round the part's shadow and each group's grown wider.
    fn touched(
        &self,
        shadow: &Shadow,
        tool: &EffectiveTool,
        tolerance: f64,
        region: impl Fn(&Shadow, f64, f64) -> Result<Region, RegionError>,
    ) -> Result<Region, RegionError> {
        let radius = tool.max_radius();
        let mut touched = region(shadow, radius, tolerance)?;
        if let Form::Grouped(groups) = &self.form {
            for g in groups.0.iter().filter(|g| g.offset.radial() > 0.0) {
                let wider = region(g.shadow()?, radius + g.offset.radial(), tolerance)?;
                touched = touched.union(&wider)?;
            }
        }
        Ok(touched)
    }

    /// The heights of each group's flat faces that face up, found to
    /// `tolerance` as [`flat_heights_said`] finds them, each raised by the group's
    /// own axial offset: a level at a flat is raised by that as well as by the
    /// operation's stock to leave. The groups avoided too, where `avoided`: a
    /// wall machined standing on a flat avoided has its foot that flat's
    /// clearance above it. Heights within a tenth of the tolerance of each
    /// other are one, the highest. `None` for the whole part, whose flats are
    /// its own ([`Prepared::flat_heights`]).
    ///
    /// [`Prepared::flat_heights`]: camcraft_core::setup::Prepared::flat_heights
    pub fn flat_heights(&self, tolerance: f64, avoided: bool, tops: bool) -> Option<Vec<f64>> {
        let Form::Grouped(groups) = &self.form else {
            return None;
        };
        let raised = groups
            .0
            .iter()
            .filter(|g| g.machined || avoided)
            .flat_map(|g| {
                let axial = g.offset.axial();
                let said = |t: u32| g.said.get(t as usize).copied().unwrap_or(Flatness::Planar);
                flat_heights_said(&g.mesh, said, tolerance, tops)
                    .into_iter()
                    .map(move |z| z + axial)
            })
            .collect();
        Some(merged_highest(raised, tolerance * 0.1))
    }

    /// Whether any of the part is avoided.
    pub fn avoids_any(&self) -> bool {
        match &self.form {
            Form::Whole(_) => false,
            Form::Grouped(groups) => groups.0.iter().any(|g| !g.machined),
        }
    }
}

/// `tool` grown by `offset` as well, as the pieces it then is.
fn grown(tool: &EffectiveTool, offset: Allowance) -> Result<Grown, ToolError> {
    Grown::of(tool.base(), *tool.allowance() + offset)
}

/// A tool held over the part as an operation meets it
/// ([`PartSurfaces::under`]): where it comes to rest, dropped at any point.
#[derive(Debug, Clone)]
pub struct Seat<'s> {
    tool: EffectiveTool,
    on: On<'s>,
}

/// What a held tool is dropped onto.
#[derive(Debug, Clone)]
enum On<'s> {
    /// The whole part, by its drop-cutter.
    Whole(&'s DropCutter<'s>),
    /// Each group, by a drop-cutter of its own, with the tool as it meets it.
    Grouped(Vec<Held<'s>>),
}

/// The tool as it meets one group of the part's faces: one tool, or a cone
/// grown, as pieces, each dropped onto the group, the highest holding it.
#[derive(Debug, Clone)]
struct Held<'s> {
    cutter: DropCutter<'s>,
    tool: Grown,
    machined: bool,
}

/// Where a tool dropped onto the part comes to rest, and whether a face it
/// machines holds it there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rest {
    /// The tool's tip.
    pub z: f64,
    /// Whether a face machined holds it there, to within the tolerance asked:
    /// not where it rests on faces avoided alone.
    pub machined: bool,
}

impl<'s> Seat<'s> {
    /// The tool held, as it was given: over a part in groups, the narrowest
    /// any of them grows it to, since their offsets are never negative.
    pub fn tool(&self) -> &EffectiveTool {
        &self.tool
    }

    /// Whether any of the part is avoided: never, on the whole part.
    pub fn avoids_any(&self) -> bool {
        match &self.on {
            On::Whole(_) => false,
            On::Grouped(held) => held.iter().any(|h| !h.machined),
        }
    }

    /// Where the tool's tip comes to rest dropped at `(x, y)`, or `None` where
    /// nothing is under it ([`DropCutter::drop_at`]): over a part in groups,
    /// the highest any of them holds it, by any piece of the tool.
    #[inline]
    pub fn drop_at(&self, x: f64, y: f64) -> Option<f64> {
        match &self.on {
            On::Whole(cutter) => cutter.drop_at(&self.tool, x, y),
            On::Grouped(held) => highest(held.iter().flat_map(|h| {
                h.tool
                    .pieces()
                    .iter()
                    .map(|piece| h.cutter.drop_at(piece, x, y))
            })),
        }
    }

    /// Where the tool dropped at `(x, y)` comes to rest, at the height
    /// [`Seat::drop_at`] gives, and what holds it there: which group, whether
    /// machined, the triangle and how it touches, and another touched somewhere
    /// else, of any group, where it is held twice
    /// ([`crate::cutter::contact`]).
    pub fn contact_at(&self, x: f64, y: f64) -> Option<Resting> {
        // Each group's answer, by each piece of the tool: which, and it.
        let each: Vec<(usize, Resting)> = match &self.on {
            On::Whole(cutter) => cutter
                .contact_at(&self.tool, x, y)
                .into_iter()
                .map(|r| (0, r))
                .collect(),
            On::Grouped(held) => held
                .iter()
                .enumerate()
                .flat_map(|(group, h)| {
                    let tag = move |o: Holder| Holder {
                        group,
                        machined: h.machined,
                        ..o
                    };
                    h.tool.pieces().iter().filter_map(move |piece| {
                        h.cutter.contact_at(piece, x, y).map(|r| Resting {
                            z: r.z,
                            by: tag(r.by),
                            crease: r.crease.map(tag),
                        })
                    })
                })
                .enumerate()
                .collect(),
        };
        let z = highest(each.iter().map(|(_, h)| Some(h.z)))?;
        let (which, first) = each.iter().find(|(_, h)| h.z.total_cmp(&z).is_eq())?;
        // Held twice by one answer, or by another somewhere else: another
        // group, or another piece of the tool on the same group.
        let crease = first.crease.or_else(|| {
            let near = 1e-9 * (1.0 + z.abs());
            each.iter()
                .filter(|(k, h)| k != which && h.z >= z - near)
                .flat_map(|(_, h)| std::iter::once(h.by).chain(h.crease))
                .find(|o| o.contact.at.distance(first.by.contact.at) > APART)
        });
        Some(Resting {
            z,
            by: first.by,
            crease,
        })
    }

    /// The same seat with its tool, as it meets the whole part and each group,
    /// shrunk or grown by `by` as well: shrunk all round, the tool the checks
    /// drop to a tolerance ([`crate::cutter::keep_out`]).
    pub fn shrunk(&self, by: Allowance) -> Result<Self, ToolError> {
        let tool = EffectiveTool::of(self.tool.base(), *self.tool.allowance() + by)?;
        let on = match &self.on {
            On::Whole(cutter) => On::Whole(cutter),
            On::Grouped(held) => On::Grouped(
                held.iter()
                    .map(|h| {
                        Ok(Held {
                            cutter: h.cutter.clone(),
                            tool: h.tool.grown(by)?,
                            machined: h.machined,
                        })
                    })
                    .collect::<Result<_, ToolError>>()?,
            ),
        };
        Ok(Seat { tool, on })
    }

    /// What it is dropped onto, each with the tool as it meets it: the whole
    /// part, or each group of its faces, whether it is machined and which
    /// group it is, once for each piece of the tool grown.
    pub(crate) fn faces(&self) -> Vec<(DropCutter<'s>, EffectiveTool, bool, usize)> {
        match &self.on {
            On::Whole(cutter) => vec![((*cutter).clone(), self.tool, true, 0)],
            On::Grouped(held) => held
                .iter()
                .enumerate()
                .flat_map(|(group, h)| {
                    h.tool
                        .pieces()
                        .iter()
                        .map(move |piece| (h.cutter.clone(), *piece, h.machined, group))
                })
                .collect(),
        }
    }

    /// As [`drop_at`](Self::drop_at), with `scratch` for the triangles it
    /// looks at: for a caller making many drops, which then allocates once.
    #[inline]
    pub fn drop_at_in(&self, x: f64, y: f64, scratch: &mut Vec<u32>) -> Option<f64> {
        match &self.on {
            On::Whole(cutter) => cutter.drop_at_in(&self.tool, x, y, scratch),
            On::Grouped(held) => {
                let mut best: Option<f64> = None;
                for h in held {
                    for piece in h.tool.pieces() {
                        if let Some(z) = h.cutter.drop_at_in(piece, x, y, scratch) {
                            best = Some(best.map_or(z, |b| b.max(z)));
                        }
                    }
                }
                best
            }
        }
    }

    /// The tool's tip placed where it comes to rest dropped at `(x, y)`
    /// ([`drop_at_in`](Self::drop_at_in)): `None` where nothing is under it.
    #[inline]
    pub fn place_in(&self, x: f64, y: f64, scratch: &mut Vec<u32>) -> Option<Placed> {
        self.drop_at_in(x, y, scratch)
            .map(|z| Placed::by_a_question(dvec3(x, y, z)))
    }

    /// The tool's tip placed at height `z` over `(x, y)`, where dropped
    /// there it comes to rest no higher, or nothing is under it: `None`
    /// where it would rest above `z`, and so be in the part at it.
    #[inline]
    pub fn place_over(&self, x: f64, y: f64, z: f64, scratch: &mut Vec<u32>) -> Option<Placed> {
        self.drop_at_in(x, y, scratch)
            .is_none_or(|rest| rest <= z)
            .then(|| Placed::by_a_question(dvec3(x, y, z)))
    }

    /// Where the tool comes to rest dropped at `(x, y)`, and whether a face
    /// it machines holds it there: over a part in groups, whether the group
    /// that holds it highest is one machined, a machined one winning a tie
    /// to rounding; always on the whole part. `None` where nothing is under
    /// it. Exact, where [`rest_at`](Self::rest_at) asks to a tolerance: the
    /// change from one to the other along a line is found where it is, and
    /// not a tolerance's height either side of it, which across a face
    /// running smoothly into one avoided is far along it.
    ///
    /// And whether it rests there by a sharp convex edge alone, rolling over
    /// it ([`by_an_edge`]), asked of the triangles of the group that holds it.
    pub fn rest_in(&self, x: f64, y: f64, scratch: &mut Vec<u32>) -> Option<(Rest, bool)> {
        let mut holding = Vec::new();
        match &self.on {
            On::Whole(cutter) => {
                let z = cutter.rest_on_in(&self.tool, (x, y), scratch, &mut holding)?;
                Some((
                    Rest { z, machined: true },
                    by_an_edge(cutter.mesh(), &holding),
                ))
            }
            On::Grouped(held) => {
                let mut best: Option<(Rest, bool)> = None;
                for h in held {
                    for piece in h.tool.pieces() {
                        let Some(z) = h.cutter.rest_on_in(piece, (x, y), scratch, &mut holding)
                        else {
                            continue;
                        };
                        // As high to rounding is a tie, which the machined win.
                        let noise = 1e-9 * (1.0 + z.abs());
                        let higher = best.is_none_or(|(b, _)| {
                            z > b.z + noise || (z >= b.z - noise && h.machined && !b.machined)
                        });
                        if higher {
                            best = Some((
                                Rest {
                                    z,
                                    machined: h.machined,
                                },
                                by_an_edge(h.cutter.mesh(), &holding),
                            ));
                        }
                    }
                }
                best
            }
        }
    }

    /// Where the tool comes to rest dropped at `(x, y)`, and whether a face it
    /// machines holds it there, to within `tolerance`; `None` where nothing
    /// is under it. On the whole part it is always machined, and resting on a
    /// face machined and one avoided at once, it is machined.
    pub fn rest_at(&self, x: f64, y: f64, tolerance: f64) -> Option<Rest> {
        let z = self.drop_at(x, y)?;
        let machined = match &self.on {
            On::Whole(_) => true,
            On::Grouped(held) => held
                .iter()
                .any(|h| h.machined && h.meets(dvec3(x, y, z), tolerance)),
        };
        Some(Rest { z, machined })
    }

    /// Whether the tool with its tip at `p` comes within `tolerance` of faces
    /// it avoids, grown by their clearance, and of none it machines: there it
    /// would only rub what it is kept clear of. Never, on the whole part.
    ///
    /// Asked of the tool where it is, not where it would rest dropped: a ring
    /// beside a wall avoided touches it only from the side.
    pub fn avoids(&self, p: DVec3, tolerance: f64) -> bool {
        let On::Grouped(held) = &self.on else {
            return false;
        };
        let mut avoided = false;
        for h in held.iter().filter(|h| h.meets(p, tolerance)) {
            if h.machined {
                return false;
            }
            avoided = true;
        }
        avoided
    }

    /// Whether the tool with its tip at `p` comes within `tolerance` of a face
    /// it machines: on the whole part, of any of it. In the air, touching
    /// nothing, it does not.
    pub fn machines(&self, p: DVec3, tolerance: f64) -> bool {
        match &self.on {
            On::Whole(cutter) => {
                drop_by(cutter, &self.tool, (p.x, p.y), tolerance).is_some_and(|z| z >= p.z)
            }
            On::Grouped(held) => held.iter().any(|h| h.machined && h.meets(p, tolerance)),
        }
    }

    /// How far the tool with its tip at `p` is inside the clearance of a face
    /// it avoids, past `slack`: how much higher than `p` it would come to rest
    /// dropped onto the faces avoided, their clearance less `slack`. Nothing
    /// where it is clear of them, and on the whole part.
    pub fn into_avoided(&self, p: DVec3, slack: f64) -> f64 {
        let On::Grouped(held) = &self.on else {
            return 0.0;
        };
        held.iter()
            .filter(|h| !h.machined)
            .filter_map(|h| h.drop_by(p.x, p.y, -slack))
            .map(|z| z - p.z)
            .fold(0.0, f64::max)
    }
}

impl Held<'_> {
    /// Whether the tool with its tip at `p` comes within `by` of these faces:
    /// grown by `by` all round, it would come to rest no lower than `p`.
    fn meets(&self, p: DVec3, by: f64) -> bool {
        self.drop_by(p.x, p.y, by).is_some_and(|z| z >= p.z)
    }

    /// Where the tool, grown by `by` all round, comes to rest dropped at
    /// `(x, y)` onto these faces; shrunk, where `by` is less than nothing.
    /// Grown, it is the tool with a ball of `by` round it, so it rests at or
    /// above a point just where the tool there is within `by` of the faces:
    /// a cone too, grown as the pieces it then is. A tool that cannot be
    /// shrunk so, past nothing, has its drop taken `by` higher instead, as if
    /// lowered that far.
    fn drop_by(&self, x: f64, y: f64, by: f64) -> Option<f64> {
        let drop = |tool: &Grown| {
            highest(
                tool.pieces()
                    .iter()
                    .map(|piece| self.cutter.drop_at(piece, x, y)),
            )
        };
        match Allowance::isotropic(by)
            .ok()
            .and_then(|by| self.tool.grown(by).ok())
        {
            Some(grown) => drop(&grown),
            None => drop(&self.tool).map(|z| z + by),
        }
    }
}

/// Where `tool`, grown by `by` all round, comes to rest dropped at `(x, y)`
/// by `cutter` onto the whole part; shrunk, where `by` is less than nothing.
/// Grown, it is the tool with a ball of `by` round it, so it rests at or
/// above a point just where the tool there is within `by` of the faces. A
/// tool that cannot be so, shrunk past nothing, or a cone, which grown is no
/// cone, has its drop taken `by` higher instead, as if lowered that far: as
/// much nearer the faces from above, if not from the side. A part in groups
/// grows a cone as its pieces ([`Held::drop_by`]).
fn drop_by(
    cutter: &DropCutter<'_>,
    tool: &EffectiveTool,
    (x, y): (f64, f64),
    by: f64,
) -> Option<f64> {
    let reshaped = Allowance::isotropic(by)
        .ok()
        .and_then(|by| EffectiveTool::of(tool.base(), *tool.allowance() + by).ok());
    match reshaped {
        Some(grown) => cutter.drop_at(&grown, x, y),
        None => cutter.drop_at(tool, x, y).map(|z| z + by),
    }
}

/// How far, in millimetres, a triangle's corner may stand above another's
/// plane and the two still be convex to one another: the rounding of a mesh's
/// coordinates.
const CONVEX_SLACK: f64 = 1e-6;

/// Whether the triangles of `mesh` `holding` a tool hold it by a sharp convex
/// edge alone: two of them fold further apart than a crease
/// ([`CREASE_DEGREES`]) and lie each on or under the other's plane. A convex
/// tool cannot touch a convex pair in two places, so that is one contact, on
/// their shared edge or corner: the tool is rolling over it. Asks nothing of
/// which triangles are neighbours, or of the tool's shape.
pub(crate) fn by_an_edge(mesh: &TriMesh, holding: &[u32]) -> bool {
    let crease = CREASE_DEGREES.to_radians().cos();
    let faces: Vec<([DVec3; 3], DVec3)> = holding
        .iter()
        .filter_map(|&i| {
            let t = mesh.triangle(usize::try_from(i).ok()?)?;
            let n = (t[1] - t[0]).cross(t[2] - t[0]).try_normalize()?;
            Some((t, n))
        })
        .collect();
    let under = |t: &[DVec3; 3], (on, n): (DVec3, DVec3)| {
        t.iter().all(|&v| (v - on).dot(n) <= CONVEX_SLACK)
    };
    faces.iter().enumerate().any(|(i, (a, na))| {
        faces
            .iter()
            .skip(i + 1)
            .any(|(b, nb)| na.dot(*nb) < crease && under(b, (a[0], *na)) && under(a, (b[0], *nb)))
    })
}

/// The highest of `drops`, `None` where none has anything under it.
fn highest(drops: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    drops.flatten().reduce(f64::max)
}

/// Where the tool touches the part: within its widest radius of the part's
/// shadow seen from above, a tolerance short so as never to reach past it.
fn contact_region(shadow: &Shadow, max_radius: f64, tolerance: f64) -> Result<Region, RegionError> {
    shadow.grown((max_radius - tolerance).max(tolerance), tolerance * 0.5)
}

/// Up to a tolerance past where the tool touches the part: within its widest
/// radius of the part's shadow seen from above, and a tolerance more. For
/// a pattern that finds where the tool leaves the part itself, exactly, as
/// scallop's field does: drawn short of it, the area's edge would be a
/// tolerance short, down a wall's vertical fall to where the tool leaves the
/// part a millimetre or more of height.
fn past_contact(shadow: &Shadow, max_radius: f64, tolerance: f64) -> Result<Region, RegionError> {
    shadow.grown(max_radius + tolerance, tolerance * 0.5)
}
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp, clippy::indexing_slicing)]
mod tests;
