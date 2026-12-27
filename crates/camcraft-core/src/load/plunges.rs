//! Where a tool goes straight down into material, read from the material as
//! the run cuts the path into it: what a tool whose end does not cut at its
//! centre cannot do ([`ToolSpec::centre_cutting`], CC120, [decision 0083]).
//!
//! A run reads it only for an operation whose tool says it does not cut at
//! its centre ([`PlungeWatch::if_watched`]). Each move but a rapid that goes
//! down more steeply than a plunge ([`PLUNGE_RATIO`]) is read before it cuts:
//! whether material stands, between where it starts and where it ends, under
//! the middle of the tool's end, where such a tool has no edge. Material a
//! setup's earlier operations, or an earlier setup, took away is not there to
//! meet, so a plunge into what they cleared, or into the air, is not one into
//! material. Nothing here changes what the run makes.
//!
//! [decision 0083]: ../../../../docs/decisions/0083-metals.md
//! [`ToolSpec::centre_cutting`]: camcraft_job::ToolSpec::centre_cutting

use camcraft_job::ToolSpec;
use camcraft_job::tool_shape::ToolProfile;
use camcraft_sim::stock::Stock;
use glam::{DVec2, DVec3};

use super::engagement::IN_MATERIAL;
use crate::cutter::allowance::EffectiveTool;
use crate::path::toolpath::{FeedKind, Move, MoveRole, PLUNGE_RATIO, steep};

/// How much of the tool's end, across, is read for material under its
/// middle: the inner half of its diameter. A tool that does not cut at its
/// centre has no edge in a small core round its axis, and no maker's figure
/// for how wide it is was found ([decision 0083]); half the diameter is
/// camcraft's own, wide enough that a plunge into a pilot hole narrower than
/// that is still taken to meet material.
///
/// [decision 0083]: ../../../../docs/decisions/0083-metals.md
pub const CORE: f64 = 0.5;

/// One move that went straight down into material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plunged {
    /// The move, by its place in the operation's path.
    pub at: usize,
    /// Where it ended: the tool's tip at the bottom.
    pub to: DVec3,
    /// How much material it went down through under the middle of the
    /// tool's end, at most, in millimetres.
    pub depth: f64,
}

/// What a run read of an operation's moves straight down.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plunges {
    /// How many moves went straight down, into material or not.
    pub straight_down: u64,
    /// Those that went into material, in order.
    pub into: Vec<Plunged>,
}

impl Plunges {
    /// About how many bytes it holds, itself and all it owns.
    pub(crate) fn bytes(&self) -> usize {
        size_of::<Self>() + self.into.len() * size_of::<Plunged>()
    }
}

/// What reads, as a run cuts an operation's path, which of its moves go
/// straight down into material ([`Plunges`]).
#[derive(Debug, Clone)]
pub struct PlungeWatch {
    /// The tool as it cuts.
    tool: EffectiveTool,
    /// How far from its axis material is read, in millimetres.
    core: f64,
    /// What it has read so far.
    read: Plunges,
}

/// Where move `i` of `moves` starts, and the move, where it goes straight down
/// other than at a rapid.
fn straight_down<F: FeedKind>(moves: &[Move<F>], i: usize) -> Option<(DVec3, &Move<F>)> {
    let (m, from) = (moves.get(i)?, moves.get(i.checked_sub(1)?)?.to);
    (m.role != MoveRole::Rapid && steep(from.z - m.to.z, m.flat_length(from), PLUNGE_RATIO))
        .then_some((from, m))
}

impl PlungeWatch {
    /// A watch for an operation cutting with `spec`, as `tool`, where `spec`
    /// says it does not cut at its centre: none for a tool that cuts there,
    /// or does not say.
    pub fn if_watched(spec: &ToolSpec, tool: &EffectiveTool) -> Option<Self> {
        (spec.centre_cutting == Some(false)).then(|| Self {
            tool: *tool,
            core: CORE * spec.diameter / 2.0,
            read: Plunges::default(),
        })
    }

    /// Whether it looks at the stock before move `i` of `moves`: only where
    /// it goes straight down.
    pub(crate) fn looks<F: FeedKind>(&self, moves: &[Move<F>], i: usize) -> bool {
        straight_down(moves, i).is_some()
    }

    /// Move `i` of `moves`, the first of them move `first` of the path, read
    /// against `stock` as it stands before the move cuts, where it goes
    /// straight down.
    pub(crate) fn read<F: FeedKind>(
        &mut self,
        stock: &Stock,
        moves: &[Move<F>],
        first: usize,
        i: usize,
    ) {
        let Some((from, m)) = straight_down(moves, i) else {
            return;
        };
        self.read.straight_down += 1;
        let depth = self.through(stock, m.to.truncate(), (m.to.z, from.z));
        if depth > IN_MATERIAL {
            self.read.into.push(Plunged {
                at: first + i,
                to: m.to,
                depth,
            });
        }
    }

    /// How much material stands under the middle of the tool's end, at
    /// `centre`, going down from its tip at `top` to `bottom`: at each cell
    /// within the core, the material between where the tool's surface is
    /// there at the two heights, the most of them.
    fn through(&self, stock: &Stock, centre: DVec2, (bottom, top): (f64, f64)) -> f64 {
        let field = stock.top();
        let (origin, pitch) = (field.origin(), field.pitch());
        if pitch.is_nan() || pitch <= 0.0 {
            return 0.0;
        }
        // The cells within the core, by their indices along an axis, from
        // the nearest to the axis out: the one under it always, however
        // narrow the core.
        let cells = |v: f64, o: f64, n: u32| -> std::ops::Range<u32> {
            let last = f64::from(n) - 1.0;
            let near = ((v - o) / pitch).round();
            let lo = ((v - self.core - o) / pitch).ceil().min(near).max(0.0);
            let hi = ((v + self.core - o) / pitch).floor().max(near).min(last);
            if n == 0 || hi < lo {
                return 0..0;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let range = (lo as u32)..(hi as u32).saturating_add(1);
            range
        };
        let reach = self.core.max(pitch * std::f64::consts::FRAC_1_SQRT_2);
        let mut most = 0.0_f64;
        for iy in cells(centre.y, origin.y, field.ny()) {
            for ix in cells(centre.x, origin.x, field.nx()) {
                let at = origin + DVec2::new(f64::from(ix), f64::from(iy)) * pitch;
                let d = at.distance(centre);
                if d > reach {
                    continue;
                }
                // The tool's end there, as far up as its surface is from its
                // tip: a flat end's is level.
                let lift = self.tool.base().height_at(d).unwrap_or(0.0);
                most = most.max(stock.standing(ix, iy, bottom + lift + IN_MATERIAL, top + lift));
            }
        }
        most
    }

    /// What it read.
    pub fn finish(self) -> Plunges {
        self.read
    }
}
