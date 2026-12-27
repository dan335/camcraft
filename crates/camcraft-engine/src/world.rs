//! One world for a setup as laid out: the part, as questions.
//!
//! Everything an operation's work reads of the part it asks of a [`World`],
//! and builds no index, region or field of its own ([decision 0127]):
//!
//! - [`World::part`]: the part as a tool meets it, the faces an operation
//!   machines and those it keeps clear of, each with its offsets. Two
//!   operations that say the same share it, its meshes and their indexes
//!   built once.
//! - [`World::drop`]: how low a tool can go, anywhere over a part: exact, by
//!   the drop-cutter ([`Seat`]).
//! - [`World::level`]: where a tool may not be at a height: exact, from the
//!   part's shadows ([`LevelReach`]). Its regions are kept by the part, the
//!   tool and what was asked before, so two operations with the same tool
//!   on the same part asking for the same levels share them.
//! - [`World::clear`]: whether a move is clear of the part: exact, by the
//!   check a program is held to ([`KeepOut`]).
//!
//! Those three, the drop, the level and the check, are the only questions
//! that read the part's triangles. What they answer is the same bits whoever
//! asks and whatever was asked before, and what is costly of it is kept in
//! the world's [`Keep`] by a key of what it is made from, the setup as laid
//! out ([`World::new`]'s `ground`) and what the question says.
//!
//! The fields a finish measures on the part, its ground, its slopes and the
//! surface its tool rides, are still built by the strategies that read them,
//! from the [`Seat`] the world gives.
//!
//! [decision 0127]: ../../../docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md

use std::collections::BTreeMap;
use std::sync::Arc;

use camcraft_job::tool_shape::ToolError;
use camcraft_job::{Job, SurfaceAction, Surfaces};
use camcraft_toolpath::cutter::allowance::{Allowance, EffectiveTool};
use camcraft_toolpath::cutter::keep_out::KeepOut;
use camcraft_toolpath::cutter::surfaces::{Group, Groups, PartSurfaces, Seat};
use camcraft_toolpath::keep::{Keep, Key, Writer};
use camcraft_toolpath::reach::{LevelReach, ReachError, RestOfTool};

use crate::run::{RunError, in_op};
use crate::setup::features::group_faces;
use crate::setup::{Bodies, Prepared};

/// A setup as laid out, asked what its operations read of the part (see the
/// module).
#[derive(Debug)]
pub struct World<'w> {
    job: &'w Job,
    prepared: &'w Prepared,
    bodies: &'w Bodies<'w>,
    keep: Arc<Keep>,
    /// The key of what shapes every cut of the setup: what `prepared` and
    /// `bodies` are made from, and the job's tolerance.
    ground: Key,
    /// Whether every stage of each operation's work is given all of its
    /// settings, rather than its view of them ([`World::seen_whole`]).
    #[cfg(test)]
    whole: bool,
}

impl<'w> World<'w> {
    /// The setup of `job` laid out as `prepared` from `bodies`, what is
    /// costly of its answers kept in `keep` by `ground`: the key of
    /// everything `prepared` and `bodies` are made from and the job's
    /// tolerance, which only whoever loaded the models can write.
    pub fn new(
        keep: Arc<Keep>,
        ground: Key,
        job: &'w Job,
        prepared: &'w Prepared,
        bodies: &'w Bodies<'w>,
    ) -> Self {
        Self {
            job,
            prepared,
            bodies,
            keep,
            ground,
            #[cfg(test)]
            whole: false,
        }
    }

    /// As [`World::new`], with a keep of its own: what is asked of it twice
    /// is worked out once, and nothing is kept beyond it. For a run given no
    /// keep, and for a test.
    pub fn alone(job: &'w Job, prepared: &'w Prepared, bodies: &'w Bodies<'w>) -> Self {
        Self {
            job,
            prepared,
            bodies,
            keep: Arc::default(),
            ground: Writer::new("camcraft world alone").done(),
            #[cfg(test)]
            whole: false,
        }
    }

    /// This world, for a run that gives every stage of each operation's work
    /// all of the operation's settings, rather than its view of them
    /// ([`Resolved::seen_by`](camcraft_job::Resolved::seen_by)): for a test
    /// that no stage reads what its view leaves out, whose program must then
    /// be the very program the views make.
    #[cfg(test)]
    pub(crate) fn seen_whole(self) -> Self {
        Self {
            whole: true,
            ..self
        }
    }

    /// Whether every stage is given all of each operation's settings
    /// ([`World::seen_whole`]).
    #[cfg(test)]
    pub(crate) fn is_seen_whole(&self) -> bool {
        self.whole
    }

    /// Where its answers are kept.
    pub fn keep(&self) -> &Arc<Keep> {
        &self.keep
    }

    /// The key of what shapes every cut of the setup.
    pub fn ground(&self) -> Key {
        self.ground
    }

    /// The job.
    pub fn job(&self) -> &'w Job {
        self.job
    }

    /// The setup, laid out.
    pub fn prepared(&self) -> &'w Prepared {
        self.prepared
    }

    /// The models it was laid out from, where picked faces and edges are
    /// found.
    pub fn bodies(&self) -> &'w Bodies<'w> {
        self.bodies
    }

    /// The part as an operation that says `meets` of it meets it, for the
    /// operation called `op`, which a fault names.
    ///
    /// To an operation that puts no faces in groups, it is the whole part,
    /// dropped onto with the index it shares with every other operation. To
    /// one that does, it is each group's faces, found once on their model's
    /// body and so on every copy of it, and every face in no group as the
    /// model's; a face in two groups is refused. Two operations that put the
    /// same faces in the same groups, with the same offsets, share one.
    pub fn part(&self, meets: &Surfaces, op: &str) -> Result<PartSurfaces<'w>, RunError> {
        let keep = Arc::clone(&self.keep);
        let whole = meets.is_whole();
        let mut key = Writer::new("camcraft part");
        key.key(&self.ground).flag(whole);
        if whole {
            let key = key.done();
            return Ok(PartSurfaces::whole(self.prepared.drop_cutter()).kept_in(keep, key));
        }
        let key = key.text(meets).done();
        let groups = keep.get_or_make("part", key, || self.groups(meets, op))?;
        Ok(PartSurfaces::sharing(groups).kept_in(keep, key))
    }

    /// The part's faces in the groups `meets` puts them in, each a mesh
    /// with its index.
    fn groups(&self, meets: &Surfaces, op: &str) -> Result<Groups, RunError> {
        let found = group_faces(meets, self.bodies, self.job.tolerance).map_err(in_op(op))?;
        let group_of: BTreeMap<(&str, u32), usize> = found
            .iter()
            .enumerate()
            .flat_map(|(k, faces)| faces.iter().map(move |(m, f)| ((m.as_str(), *f), k)))
            .collect();
        // The groups in order, then the model: every face in none of them.
        let model = meets.groups.len();
        let meshes = self.prepared.by_face_saying(model + 1, |piece, face| {
            let group: Option<&usize> = face.and_then(|f| group_of.get(&(piece.model.as_str(), f)));
            Some(group.copied().unwrap_or(model))
        })?;
        let actions = meets
            .groups
            .iter()
            .map(|g| (g.action, Allowance::new(g.radial, g.axial)))
            .chain([(meets.model.action, Ok(Allowance::none()))]);
        let groups = meshes
            .into_iter()
            .zip(actions)
            .map(|((mesh, said), (action, offset))| {
                Ok(Group::new(mesh, offset?, action == SurfaceAction::Machine).saying(said))
            })
            .collect::<Result<Vec<Group>, RunError>>()?;
        Ok(Groups::new(groups))
    }

    /// `tool` held over `part`, to be asked how low it can go anywhere: the
    /// exact drop.
    pub fn drop<'s>(
        &self,
        part: &'s PartSurfaces<'_>,
        tool: &EffectiveTool,
    ) -> Result<Seat<'s>, ToolError> {
        part.under(tool)
    }

    /// Where at a level `tool` may not be, against `part`, to `tolerance`,
    /// kept off it by the rest of the tool too where `rest` gives it
    /// ([`RestOfTool`]): exact, from the part's shadows, each region asked for
    /// kept.
    pub fn level<'s>(
        &self,
        part: &'s PartSurfaces<'_>,
        tool: &EffectiveTool,
        tolerance: f64,
        rest: Option<RestOfTool<'_>>,
    ) -> Result<LevelReach<'s>, ReachError> {
        part.reach(tool, tolerance, rest)
    }

    /// `seat`'s tool asked whether moves keep out of the part it is held
    /// over, to `slack`: the exact check a program is held to.
    pub fn clear<'s>(&self, seat: &Seat<'s>, slack: f64) -> KeepOut<'s> {
        KeepOut::new(seat, slack)
    }

    /// As [`World::clear`], out of only the faces `seat` machines.
    pub fn clear_of_machined<'s>(&self, seat: &Seat<'s>, slack: f64) -> KeepOut<'s> {
        KeepOut::machined(seat, slack)
    }
}

#[cfg(test)]
mod tests;
