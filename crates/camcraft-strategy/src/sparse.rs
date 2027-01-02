//! A lattice as coarse as the surface allows: the nodes of the lattice a
//! field's ground is sampled on ([`AreaGrid`](super::field::AreaGrid)) asked
//! their drop only where the surface needs them.
//!
//! The uniform lattice drops the tool at every node, a third of a stepover
//! apart, whatever the surface does there. Here the same lattice is the
//! address of every node, and its cells are gathered into squares, each
//! twice the last across, a quadtree: a square is kept whole, a *leaf*,
//! where the nine nodes of its corners, the middles of its sides and its
//! centre say the surface in it is one smooth piece, and is cut into four
//! where they do not, down to the lattice's own cells, which are what the
//! uniform lattice has everywhere. So nothing the uniform lattice finds
//! along an edge, a wall, a boundary or a bend is lost: there the cells are
//! its own.
//!
//! # The rule
//!
//! A square of level `L`, `2^L` cells across, `L` at least 2, may be a leaf
//! of one of two kinds ([`Tree::judged`]). Either way:
//!
//! - every node of it, its sides included, is inside the area, or the
//!   area's edge runs straight across it, to the error
//!   ([`Tree::edge_straight`]): elsewhere the area's edge is followed on the
//!   lattice's own cells;
//! - the nodes of its nine the tool rests on the part at, above the Bottom,
//!   are held as one class.
//!
//! **Plain**, meshed from drop to drop with no level cut across it:
//!
//! - the tool rests on the part at all nine nodes;
//! - the drops at the middles of its sides and at its centre are within the
//!   error asked, measured square to the surface, of the mean of the corners
//!   either side of them: the surface is flat across it, to that error;
//! - between its nine nodes the ground is nowhere steeper than [`GENTLE`],
//!   or, where it is, the tool moved level along the sides of the eight
//!   triangles the nine nodes make, at the lowest, the middle and the
//!   highest level across it and at each node's own height, finds nothing
//!   standing in it: every move at a level goes in along one straight line,
//!   no move at a node's height runs along a floor to a wall's foot, and
//!   the drop at the middle of every stretch of a side between two of those
//!   places is within the error of the line between them.
//!
//! **A wall**, cut at the levels as the lattice's own cells are, where it is
//! not flat ([`Tree::straight`], [`Tree::between`]):
//!
//! - along the sides of its eight triangles the tool moved level at every
//!   level the surface is cut at goes into the part, held as the nodes are,
//!   and at each level along one straight line seen from above, to the
//!   error: the wall is straight along each level;
//! - its feet, the moves at a node's own height, are at their nodes, or lie
//!   in one line with their node, as on a slope, or all in one line, as
//!   where a floor meets a wall;
//! - the drop at the middle of every stretch of a side longer than a cell's
//!   diagonal, from a node or a move's place to the next, is within the
//!   error of the line between them; but in the last stretch below the
//!   higher node it need only lie between the two heights, a wall's top
//!   being known no better than to a level's spacing in a lattice cell
//!   either;
//! - above the least level, not all four of its quarters are flat by their
//!   own nine nodes: where they are, the square is a bend its quarters
//!   follow plain, with far fewer vertices than a wall cut at every level.
//!
//! The level moves made judging a wall are kept ([`Sampled::moves`]) and
//! the surface's build asks only those it does not find there.
//!
//! And neighbours are kept within one step of each other: across every side,
//! the nodes along the one square's side are no more than twice as far apart
//! as along the other's, a lattice cell's side counting as one, and a cell
//! with no triangle, outside the area, not at all. A leaf that breaks this
//! is cut into four, each asked the rule in its turn.
//!
//! Which squares fail is a fixed thing of the part, the tool, the area and
//! the error: the drops and the level moves are exact and each depends only
//! on its place. The squares are judged from the largest down, each by
//! itself, so the tree is the same on any number of threads and whatever
//! was asked before.
//!
//! # What it can miss, and what is relied on
//!
//! A leaf is judged by nine drops, so a thing standing up from the surface
//! inside a leaf is found only where it raises the tool at one of them. The
//! coarsest leaf's nodes are no further apart than half the tool's radius
//! ([`Coarse::for_tool`]), the bound the uniform lattice's own pitch has
//! always had. What is relied on:
//!
//! - **The tool cannot go into anything narrower than itself**, so a hollow
//!   narrower than four nodes of the coarsest leaf is not there for it, and
//!   one wider has nodes in it.
//! - **Anything standing up raises the tool over a place as wide as the
//!   tool reaches it from.** A thing as high as the tool's radius or more
//!   raises it over the tool's whole width, four nodes of the coarsest leaf.
//!   A low thing raises a ball of radius `R` by more than the error only
//!   within about `sqrt(2 R h)` of it, `h` its height: with nodes `d` apart,
//!   a point standing less than `d² / 4R` high, or a ridge less than
//!   `d² / 8R`, can pass between the nodes unseen. At `d = R / 2` those are
//!   a sixteenth and a thirty-second of the radius.
//!
//! - **A crease is seen by what it does to the middles.** Where two gentle
//!   slopes meet in a line across a plain leaf, as a floor meets a chamfer,
//!   the surface is off the leaf's triangles by up to twice what the middles
//!   show, and a boss bending the other way beside the crease can hide more
//!   of it: at a dome's foot on a part in the tests, 0.2 mm at a 0.05 mm
//!   error, on ground steep enough to be laid by its height. Which is why a
//!   steep square is plain only where the level moves find no foot in it.
//! - **A level move finds the first place the tool goes in.** Along a side
//!   of a wall leaf the surface is taken to cross each level once; a groove
//!   in a wall narrower than the side is long, shallow enough for the nodes
//!   and the drops between not to see, is not followed.
//!
//! A thing missed moves no point of the path off the part: every point cut
//! is placed by an exact drop or level move and passed by the exact check.
//! What it can move is where the field puts the path, by about the missed
//! height.
//!
//! And where the field puts a point is known only to the error. Where a
//! turn goes round a corner on a crease, two of its points nearer each other
//! than that can be laid in the other order, a step back of a few hundredths
//! of a millimetre that the run warns of (CC231): on a part with square
//! bosses, at six stepovers, at three such places against the uniform
//! lattice's one (decision 0128).

use camcraft_geom::timer::Meter;
use camcraft_geom::tool_surface::{Crossing, Moves, edge_levels};
use camcraft_geom::trigrid::TriGrid;
use camcraft_toolpath::control::Watch;
use glam::{DVec2, DVec3};
use rayon::prelude::*;

use crate::StrategyError;
use crate::field::OFF_PART;

/// The level of the smallest square kept whole: four cells across, its nine
/// nodes two cells apart. A square of two cells across has every node of
/// the lattice in it already, and saves nothing.
const LEAST: u32 = 2;

/// The level of the largest square ever kept whole.
const MOST: u32 = 8;

/// The steepest a square may be between its nodes, as a rise over a run, and
/// be plain with no more asked of it: 35°, under the 45° past which a line
/// is laid at its height round the wall ([`guided`](super::ground::guided)),
/// with room for the nodes a finer neighbour has along its sides. A steeper
/// one is plain only where the tool moved level finds nothing in it.
const GENTLE: f64 = 0.7;

/// How coarse the lattice may be, and how flat a square kept whole is to be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Coarse {
    /// The level of the largest square kept whole: `2^top` cells across.
    pub(crate) top: u32,
    /// How far, square to the surface, the middle drops of a square kept
    /// whole may be from the mean of its corners', in millimetres.
    pub(crate) error: f64,
    /// The Bottom: a node whose drop is below it is off the part.
    pub(crate) bottom: f64,
}

impl Coarse {
    /// For a lattice `pitch` apart under a tool `max_radius` wide: the
    /// largest square whose nine nodes are no further apart than half the
    /// tool's radius; `None` where that is under [`LEAST`], and the lattice
    /// is sampled whole.
    pub(crate) fn for_tool(pitch: f64, max_radius: f64, error: f64, bottom: f64) -> Option<Self> {
        let mut top = 1;
        // A square of level `top + 1` has its nodes `2^top` pitches apart.
        while top < MOST && f64::from(1u32 << top) * pitch <= max_radius / 2.0 {
            top += 1;
        }
        (top >= LEAST && error > 0.0).then_some(Self { top, error, bottom })
    }
}

/// A drop anywhere: the tool's height and class at a place seen from above,
/// `None` where nothing is under it.
pub(crate) type DropAt<'a> = &'a (dyn Fn(DVec2, &mut Vec<u32>) -> Option<(f64, u32)> + Sync);

/// What a wall is found by ([`sampled`]): the levels the surface is cut at,
/// and the tool moved level and dropped anywhere.
pub(crate) struct Walls<'a> {
    /// The lowest level, the Bottom, and how far apart they are.
    pub(crate) levels: (f64, f64),
    /// Where the lattice's first node is.
    pub(crate) origin: DVec2,
    /// How near its node a foot is to be that node
    /// ([`Lattice::close`](camcraft_geom::tool_surface::Lattice)).
    pub(crate) close: f64,
    /// A level move from a place to another, as the surface's build makes
    /// it.
    pub(crate) cross: &'a (dyn Fn(DVec3, DVec3) -> Crossing + Sync),
    /// A drop at a place.
    pub(crate) drop_at: DropAt<'a>,
    /// Whether a place is inside the area.
    pub(crate) inside: &'a (dyn Fn(DVec2) -> bool + Sync),
}

/// A level move a wall is judged by: along the lattice edge from node `low`
/// up to node `high` at height `z`; `foot` where that is `low`'s own drop.
#[derive(Debug, Clone, Copy)]
struct Wanted {
    low: usize,
    high: usize,
    z: f64,
    foot: bool,
}

impl Wanted {
    /// What the move is filed by ([`Moves`]).
    fn key(&self) -> (u32, u32, u64) {
        let narrow = |v: usize| u32::try_from(v).unwrap_or(u32::MAX);
        let (a, b) = (narrow(self.low), narrow(self.high));
        (a.min(b), a.max(b), self.z.to_bits())
    }
}

/// A place between two vertices of a wall square's side where the surface
/// is asked: where, the height the straight line between them has there, how
/// far from it the surface may be, and, in a side's last stretch below its
/// higher node, the two heights the surface may lie anywhere between.
#[derive(Debug, Clone, Copy)]
struct Between {
    at: DVec2,
    z: f64,
    allowed: f64,
    top: Option<(f64, f64)>,
}

/// How many times a side is halved for where the area's edge crosses it:
/// to a four-thousandth of the side.
const EDGE_HALVINGS: u32 = 12;

/// The nine nodes' places in a fan round the middle one: the eight round it,
/// anticlockwise.
const RING: [usize; 8] = [0, 1, 2, 5, 8, 7, 6, 3];

/// The line through the two of `points` furthest apart, seen from above: a
/// point of it and the way it runs. `None` where they are all in one place,
/// or there are none.
fn line_through(points: &[DVec2]) -> Option<(DVec2, DVec2)> {
    let mut ends = None;
    let mut far = 0.0;
    for (i, &p) in points.iter().enumerate() {
        for &q in points.iter().skip(i + 1) {
            let d = p.distance_squared(q);
            if d > far {
                (far, ends) = (d, Some((p, q)));
            }
        }
    }
    let (a, b): (DVec2, DVec2) = ends?;
    Some((a, (b - a).try_normalize()?))
}

/// Whether `points`, seen from above, lie on one straight line to `within`:
/// each no further than that from the line through the two furthest apart.
fn in_line(points: &[DVec2], within: f64) -> bool {
    line_through(points).is_none_or(|(a, along)| {
        points
            .iter()
            .all(|&p| (p - a).perp_dot(along).abs() <= within)
    })
}

/// Of the moves `wanted` of a square, the few it is judged by first: its
/// feet, and those at its lowest, middle and highest level.
fn probes(wanted: &[Wanted]) -> Vec<Wanted> {
    let mut levels: Vec<f64> = wanted.iter().filter(|w| !w.foot).map(|w| w.z).collect();
    levels.sort_unstable_by(f64::total_cmp);
    levels.dedup_by(|a, b| a.to_bits() == b.to_bits());
    let picked =
        [0, levels.len() / 2, levels.len().saturating_sub(1)].map(|i| levels.get(i).copied());
    wanted
        .iter()
        .filter(|w| {
            w.foot
                || picked
                    .iter()
                    .flatten()
                    .any(|z| z.to_bits() == w.z.to_bits())
        })
        .copied()
        .collect()
}

/// What lies along a side of a wall's triangles, from its lower end: how far
/// along each place is, how high, and whether it is a level move's.
type Along = Vec<(f64, f64, bool)>;

/// A side of a square: the node it starts at, its step from node to node,
/// and the cell across its `j`th lattice cell's side from the start, where
/// there is one.
type Side<'a> = (
    (usize, usize),
    (isize, isize),
    &'a dyn Fn(usize) -> Option<(usize, usize)>,
);

/// A lattice triangle to mesh: a slot of the lattice that names it, and its
/// nodes, anticlockwise seen from above.
pub(crate) type Slot = (u32, [u32; 3]);

/// What sampling a lattice coarsely did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    /// Nodes the tool was dropped at.
    pub(crate) sampled: u64,
    /// Squares kept whole, by level from [`LEAST`] up.
    pub(crate) leaves: Vec<u64>,
    /// Lattice cells left as they are.
    pub(crate) cells: u64,
    /// Squares cut to keep neighbours within a step of each other.
    pub(crate) evened: u64,
    /// Squares kept whole as walls, cut at the levels.
    pub(crate) walls: u64,
    /// Squares kept whole and plain though steep, their level moves
    /// finding nothing in them.
    pub(crate) steep: u64,
    /// Level moves made to judge them.
    pub(crate) moves: u64,
    /// Drops between the nodes made to judge them.
    pub(crate) between: u64,
}

/// A lattice sampled coarsely ([`sampled`]).
pub(crate) struct Sampled {
    /// Each node's drop: NaN where it was not asked or has none.
    pub(crate) heights: Vec<f64>,
    /// Each node's class: as `sample` gave it where it was asked,
    /// [`OFF_PART`] where it has no drop, the class of the square round it
    /// where it lies in one kept whole and was not asked, and the class
    /// given for one nothing is known of otherwise.
    pub(crate) classes: Vec<u32>,
    /// The level of the square each lattice cell lies in: nought where the
    /// cell is its own.
    level: Vec<u8>,
    /// Whether each lattice cell lies in a square kept whole as a wall, to
    /// be cut at the levels.
    wall: Vec<bool>,
    /// Whether each lattice cell left as it is has no triangle.
    void: Vec<bool>,
    /// Nodes across.
    nx: usize,
    /// What it did.
    pub(crate) counts: Counts,
    /// The level moves made judging walls, for the surface's build.
    pub(crate) moves: Moves,
}

/// The lattice of `nx` by `ny` nodes, `pitch` apart, sampled as coarsely as
/// `coarse` allows: `inside` and `asked` whether each node is inside the
/// area, and whether it may be asked at all; `sample` the drop and class at
/// node `(ix, iy)`, `None` where nothing is under the tool; `unknown` the
/// class of a node never asked; `walls` what walls are found by, `None`
/// where no square is kept as one. The drops and the level moves of each
/// round are asked in parallel, in their order, and `watch` is asked between
/// rounds whether to stop. Its rounds are timed on `watch`'s timer as the
/// stages `squares`, `even` and `cells`, and its drops at nodes, its level
/// moves and its drops between nodes metered as `node`, `move` and
/// `between` (decision 0126).
///
/// `most` is the most nodes the tool may be dropped at: `None` where the
/// lattice needs more, found before the round that would pass it is asked.
pub(crate) fn sampled(
    (nx, ny, pitch): (u32, u32, f64),
    (inside, asked): (&[bool], &[bool]),
    (coarse, walls, most): (Coarse, Option<Walls<'_>>, u64),
    unknown: u32,
    watch: &Watch,
    sample: impl Fn(u32, u32, &mut Vec<u32>) -> Option<(f64, u32)> + Sync,
) -> Result<Option<Sampled>, StrategyError> {
    let (wide, high) = (nx as usize, ny as usize);
    let nodes = wide * high;
    let timer = watch.timer();
    // A lattice cell with fewer than three corners that may be asked has
    // no triangle: nothing is there for a neighbour to meet.
    let may = |x: usize, y: usize| asked.get(y * wide + x).copied().unwrap_or(false);
    let void: Vec<bool> = (0..high.saturating_sub(1))
        .flat_map(|y| (0..wide.saturating_sub(1)).map(move |x| (x, y)))
        .map(|(x, y)| {
            [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                .into_iter()
                .filter(|&(x, y)| may(x, y))
                .count()
                < 3
        })
        .collect();
    let mut tree = Tree {
        nx: wide,
        ny: high,
        pitch,
        coarse,
        inside_sums: sums(inside, wide, high),
        asked,
        sample,
        heights: vec![f64::NAN; nodes],
        classes: vec![unknown; nodes],
        done: vec![false; nodes],
        level: vec![0; wide.saturating_sub(1) * high.saturating_sub(1)],
        wall: vec![false; wide.saturating_sub(1) * high.saturating_sub(1)],
        void,
        counts: Counts::default(),
        walls,
        moves: Moves::new(),
        most,
        dropped: 0,
        over: false,
        watch,
        timed: Timed {
            node: timer.meter("node"),
            level_move: timer.meter("move"),
            between: timer.meter("between"),
        },
    };
    // The squares, and the evening out of them, are half the work as it is
    // told; the lattice's own cells the other half.
    timer.time("squares", || tree.grown(watch))?;
    timer.time("even", || tree.evened(watch))?;
    watch.check()?;
    watch.add(0.1);
    timer.time("cells", || tree.cells_asked());
    watch.check()?;
    if tree.over {
        return Ok(None);
    }
    watch.add(0.5);
    tree.filled();
    tree.counted();
    Ok(Some(Sampled {
        heights: tree.heights,
        classes: tree.classes,
        level: tree.level,
        wall: tree.wall,
        void: tree.void,
        nx: wide,
        counts: tree.counts,
        moves: tree.moves,
    }))
}

/// How many of `flags`, one a node of a lattice `nx` by `ny`, are set in
/// the nodes below and to the left of each: a table one wider and one
/// higher, for counting any box of nodes at once.
fn sums(flags: &[bool], nx: usize, ny: usize) -> Vec<u32> {
    let wide = nx + 1;
    let mut out = vec![0u32; wide * (ny + 1)];
    for iy in 0..ny {
        let mut row = 0u32;
        for ix in 0..nx {
            row += u32::from(flags.get(iy * nx + ix).copied().unwrap_or(false));
            let above = out.get(iy * wide + ix + 1).copied().unwrap_or(0);
            if let Some(s) = out.get_mut((iy + 1) * wide + ix + 1) {
                *s = above + row;
            }
        }
    }
    out
}

/// How far apart the nodes along a side of a square of level `level` are,
/// as a power of two of lattice cells: a lattice cell's nought, a leaf's
/// one less than its level.
fn spacing(level: u8) -> u8 {
    level.saturating_sub(1)
}

/// The tree as it is grown.
struct Tree<'a, S> {
    nx: usize,
    ny: usize,
    pitch: f64,
    coarse: Coarse,
    /// [`sums`] of the nodes inside the area.
    inside_sums: Vec<u32>,
    asked: &'a [bool],
    sample: S,
    heights: Vec<f64>,
    classes: Vec<u32>,
    /// Whether each node has been asked its drop.
    done: Vec<bool>,
    /// Each lattice cell's square's level.
    level: Vec<u8>,
    /// Whether each lattice cell's square is kept as a wall.
    wall: Vec<bool>,
    /// Whether each lattice cell has no triangle, too few of its corners
    /// being ones that may be asked.
    void: Vec<bool>,
    counts: Counts,
    /// What walls are found by.
    walls: Option<Walls<'a>>,
    /// The level moves made.
    moves: Moves,
    /// The most nodes that may be dropped at, how many have been, and
    /// whether a round asked for more: it was then not asked, and what the
    /// tree goes on to hold is for nothing.
    most: u64,
    dropped: u64,
    over: bool,
    /// Asked at every drop and level move whether to stop: what a round
    /// stopped holds is for nothing, and the round's end says so.
    watch: &'a Watch,
    timed: Timed,
}

/// What the tree's work is metered on, each call timed where it is made.
struct Timed {
    /// The drops at nodes.
    node: Meter,
    /// The level moves made judging walls.
    level_move: Meter,
    /// The drops between nodes, each square's a call.
    between: Meter,
}

impl<S: Fn(u32, u32, &mut Vec<u32>) -> Option<(f64, u32)> + Sync> Tree<'_, S> {
    /// Cells across.
    fn cells_wide(&self) -> usize {
        self.nx.saturating_sub(1)
    }

    /// Cells up.
    fn cells_high(&self) -> usize {
        self.ny.saturating_sub(1)
    }

    /// How many nodes of the box from node `(x0, y0)`, `size` cells across,
    /// its sides included, are inside the area; `None` where the box is not
    /// all on the lattice.
    fn inside(&self, (x0, y0): (usize, usize), size: usize) -> Option<usize> {
        let (x1, y1) = (x0 + size, y0 + size);
        if x1 >= self.nx || y1 >= self.ny {
            return None;
        }
        let wide = self.nx + 1;
        let at = |x: usize, y: usize| self.inside_sums.get(y * wide + x).copied().unwrap_or(0);
        let count = at(x1 + 1, y1 + 1) + at(x0, y0) - at(x0, y1 + 1) - at(x1 + 1, y0);
        Some(count as usize)
    }

    /// Whether every node of the box from node `(x0, y0)`, `size` cells
    /// across, its sides included, is on the lattice and inside the area.
    fn all_inside(&self, at: (usize, usize), size: usize) -> bool {
        self.inside(at, size) == Some((size + 1) * (size + 1))
    }

    /// Whether the area's edge runs straight across the square at cell `at`
    /// of level `level`, some of its nodes inside the area: where the sides
    /// of the eight triangles its nine nodes make go from inside to outside,
    /// found by halving, lies on one straight line to the error, and every
    /// lattice node of it is on the side of that line it should be. The nodes
    /// are asked as well because the sides alone do not meet a strip of the
    /// area, or of what is not it, that runs between the nine. Such a square
    /// is judged as one wholly inside: the ground is cut at the area's edge
    /// along its triangles' sides, straight between them.
    fn edge_straight(&self, at: (usize, usize), level: u32) -> bool {
        let Some(walls) = self.walls.as_ref() else {
            return false;
        };
        if self.inside(at, 1 << level).is_none_or(|n| n == 0) {
            return false;
        }
        let nodes = self.nine(at, level);
        let node = |k: usize| nodes.get(k).copied().unwrap_or(usize::MAX);
        let is_inside = |n: usize| self.inside((n % self.nx, n / self.nx), 0) == Some(1);
        let mut crossings = Vec::new();
        for (k, &r) in RING.iter().enumerate() {
            let next = RING.get((k + 1) % RING.len()).copied().unwrap_or(r);
            for (a, b) in [(node(4), node(r)), (node(r), node(next))] {
                let (within, beyond) = match (is_inside(a), is_inside(b)) {
                    (true, false) => (a, b),
                    (false, true) => (b, a),
                    _ => continue,
                };
                let (mut within, mut beyond) = (
                    self.place(within, walls.origin),
                    self.place(beyond, walls.origin),
                );
                for _ in 0..EDGE_HALVINGS {
                    let mid = 0.5 * (within + beyond);
                    if (walls.inside)(mid) {
                        within = mid;
                    } else {
                        beyond = mid;
                    }
                }
                crossings.push(0.5 * (within + beyond));
            }
        }
        let error = self.coarse.error;
        let Some((on, along)) = line_through(&crossings) else {
            return false;
        };
        if !in_line(&crossings, error) {
            return false;
        }
        // The side of the line the area is on is the one the first node clear
        // of it says, and every other must say the same.
        let (x0, y0) = at;
        let mut side = None;
        (y0..=y0 + (1 << level)).all(|y| {
            (x0..=x0 + (1 << level)).all(|x| {
                let n = y * self.nx + x;
                let off = (self.place(n, walls.origin) - on).perp_dot(along);
                let says = (off > 0.0) == is_inside(n);
                off.abs() <= error || *side.get_or_insert(says) == says
            })
        })
    }

    /// The nine nodes of the square at cell `(x0, y0)` of level `level`:
    /// its corners, the middles of its sides and its centre, row by row.
    fn nine(&self, (x0, y0): (usize, usize), level: u32) -> [usize; 9] {
        let half = 1usize << (level - 1);
        let mut out = [0; 9];
        for (k, slot) in out.iter_mut().enumerate() {
            *slot = (y0 + (k / 3) * half) * self.nx + x0 + (k % 3) * half;
        }
        out
    }

    /// `nodes` asked their drops, those not asked yet, in parallel, in
    /// their order; where `beside` is asked, only those inside the area or
    /// beside a node that is, as a lattice cell's are.
    fn ask(&mut self, mut nodes: Vec<usize>, beside: bool) {
        nodes.sort_unstable();
        nodes.dedup();
        let (asked, done) = (self.asked, &self.done);
        let may = |n: usize| !beside || asked.get(n).copied().unwrap_or(false);
        nodes.retain(|&n| may(n) && !done.get(n).copied().unwrap_or(true));
        self.dropped += nodes.len() as u64;
        if self.over || self.dropped > self.most {
            self.over = true;
            return;
        }
        let (nx, sample, watch) = (self.nx, &self.sample, self.watch);
        let narrow = |v: usize| u32::try_from(v).unwrap_or(u32::MAX);
        let timed = &self.timed.node;
        let got: Vec<Option<(f64, u32)>> = nodes
            .par_iter()
            .map_init(
                || (Vec::new(), timed.pieces()),
                |(scratch, pieces), &n| {
                    if watch.stopped() {
                        return None;
                    }
                    pieces.time(|| sample(narrow(n % nx), narrow(n / nx), scratch))
                },
            )
            .collect();
        for (&n, found) in nodes.iter().zip(got) {
            if let Some(d) = self.done.get_mut(n) {
                *d = true;
            }
            let (height, class) = found.unwrap_or((f64::NAN, OFF_PART));
            if let Some(h) = self.heights.get_mut(n) {
                *h = height;
            }
            if let Some(c) = self.classes.get_mut(n) {
                *c = class;
            }
        }
    }

    /// Whether the square at cell `at` of level `level`, its nine nodes
    /// asked, is flat by them, on the part and of one class at all nine;
    /// and, where it is, whether it is gentle between them too.
    fn flat(&self, at: (usize, usize), level: u32) -> Option<bool> {
        let across = f64::from(1u32 << level) * self.pitch;
        let nodes = self.nine(at, level);
        let mut z = [0.0; 9];
        for (slot, &n) in z.iter_mut().zip(&nodes) {
            let h = self.heights.get(n).copied().unwrap_or(f64::NAN);
            if !(h.is_finite() && h >= self.coarse.bottom) {
                return None;
            }
            *slot = h;
        }
        let class = |n: usize| self.classes.get(n).copied();
        let first = nodes.first().and_then(|&n| class(n));
        if nodes.iter().any(|&n| class(n) != first) {
            return None;
        }
        // The square's own slope, from its corners, and what it allows
        // straight up for the error square to the surface.
        let [z00, z10, z20, z01, z11, z21, z02, z12, z22] = z;
        let gx = ((z20 + z22) - (z00 + z02)) / (2.0 * across);
        let gy = ((z02 + z22) - (z00 + z20)) / (2.0 * across);
        let allowed = self.coarse.error * (1.0 + gx * gx + gy * gy).sqrt();
        let off = [
            z10 - 0.5 * (z00 + z20),
            z01 - 0.5 * (z00 + z02),
            z21 - 0.5 * (z20 + z22),
            z12 - 0.5 * (z02 + z22),
            z11 - 0.25 * (z00 + z20 + z02 + z22),
        ];
        if off.iter().any(|d| d.abs() > allowed) {
            return None;
        }
        // Each quarter's steepest triangle: the steeper of its two sides
        // each way.
        let half = 0.5 * across;
        let steepest = |[a, b, c, d]: [f64; 4]| {
            let gx = (b - a).abs().max((d - c).abs()) / half;
            let gy = (c - a).abs().max((d - b).abs()) / half;
            gx.hypot(gy)
        };
        [
            [z00, z10, z01, z11],
            [z10, z20, z11, z21],
            [z01, z11, z02, z12],
            [z11, z21, z12, z22],
        ]
        .into_iter()
        .all(|quarter| steepest(quarter) <= GENTLE)
        .into()
    }

    /// Node `n`'s drop where the tool rests on the part there, above the
    /// Bottom.
    fn on_part(&self, n: usize) -> Option<f64> {
        let bottom = self.coarse.bottom;
        self.heights
            .get(n)
            .copied()
            .filter(|h| h.is_finite() && *h >= bottom)
    }

    /// Where node `n` is, seen from above, from the lattice's first at
    /// `origin`: as the lattice's own grid places it.
    fn place(&self, n: usize, origin: DVec2) -> DVec2 {
        let whole = |v: usize| f64::from(u32::try_from(v).unwrap_or(u32::MAX));
        origin + DVec2::new(whole(n % self.nx), whole(n / self.nx)) * self.pitch
    }

    /// The level moves the square at cell `at` of level `level` is judged a
    /// wall by, with the class of its nodes on the part: along each side of
    /// the eight triangles its nine nodes make round its middle, at every
    /// height the surface's build cuts that side at. `None` where it cannot
    /// be a wall: no walls are asked for, none of the nine is on the part,
    /// or those that are are of several classes.
    fn wall_wanted(&self, at: (usize, usize), level: u32) -> Option<(u32, Vec<Wanted>)> {
        let walls = self.walls.as_ref()?;
        let nodes = self.nine(at, level);
        let class = |n: usize| self.classes.get(n).copied();
        let mut held = nodes.iter().filter(|&&n| self.on_part(n).is_some());
        let first = class(*held.next()?)?;
        if held.any(|&n| class(n) != Some(first)) {
            return None;
        }
        let node = |k: usize| nodes.get(k).copied().unwrap_or(usize::MAX);
        let mut wanted = Vec::new();
        for (k, &r) in RING.iter().enumerate() {
            let next = RING.get((k + 1) % RING.len()).copied().unwrap_or(r);
            for (a, b) in [(node(4), node(r)), (node(r), node(next))] {
                let (low, high, from, to) = match (self.on_part(a), self.on_part(b)) {
                    (None, None) => continue,
                    (Some(x), Some(y)) if x.to_bits() == y.to_bits() => continue,
                    (Some(x), Some(y)) if x < y => (a, b, Some(x), y),
                    (Some(x), Some(y)) => (b, a, Some(y), x),
                    (None, Some(y)) => (a, b, None, y),
                    (Some(x), None) => (b, a, None, x),
                };
                for (i, z) in edge_levels(from, to, walls.levels).into_iter().enumerate() {
                    wanted.push(Wanted {
                        low,
                        high,
                        z,
                        foot: from.is_some() && i == 0,
                    });
                }
            }
        }
        Some((first, wanted))
    }

    /// The level moves `wanted` made, those not made yet, in parallel, in
    /// their order.
    fn moved(&mut self, mut wanted: Vec<Wanted>) {
        let Some(walls) = self.walls.as_ref() else {
            return;
        };
        wanted.sort_unstable_by_key(Wanted::key);
        wanted.dedup_by_key(|w| w.key());
        wanted.retain(|w| !self.moves.contains_key(&w.key()));
        let watch = self.watch;
        let timed = &self.timed.level_move;
        let found: Vec<Crossing> = wanted
            .par_iter()
            .map_init(
                || timed.pieces(),
                |pieces, w| {
                    if watch.stopped() {
                        return Crossing::Never;
                    }
                    let (from, to) = (
                        self.place(w.low, walls.origin).extend(w.z),
                        self.place(w.high, walls.origin).extend(w.z),
                    );
                    pieces.time(|| (walls.cross)(from, to))
                },
            )
            .collect();
        self.counts.moves += wanted.len() as u64;
        for (w, found) in wanted.iter().zip(found) {
            self.moves.insert(w.key(), found);
        }
    }

    /// Whether the level moves `wanted` of a square, all made, say it is one
    /// straight wall held as `class`: every move at a level goes into the
    /// part, the tool held so there, and those at one level do so along one
    /// straight line seen from above, to the error; every foot is at its
    /// node, or those of each node lie in one line with it, as on a slope,
    /// or all of them in one line, as where a floor meets a wall. Where
    /// `no_foot` is asked, every foot is at its node: nothing stands on a
    /// floor in it.
    fn straight(&self, class: u32, wanted: &[Wanted], no_foot: bool) -> bool {
        let Some(walls) = self.walls.as_ref() else {
            return false;
        };
        let error = self.coarse.error;
        let mut lines: Vec<(u64, DVec2)> = Vec::new();
        let mut feet: Vec<(usize, DVec2)> = Vec::new();
        for w in wanted {
            let (from, to) = (
                self.place(w.low, walls.origin),
                self.place(w.high, walls.origin),
            );
            match (self.moves.get(&w.key()), w.foot) {
                (Some(&Crossing::At { t, class: held }), false) if held == class => {
                    lines.push((w.z.to_bits(), from.lerp(to, t)));
                }
                (Some(&Crossing::At { t, class: held }), true) => {
                    let at = from.lerp(to, t);
                    if at.distance(from) > walls.close {
                        if held != class || no_foot {
                            return false;
                        }
                        feet.push((w.low, at));
                    }
                }
                (Some(Crossing::StartsIn), true) => {}
                _ => return false,
            }
        }
        lines.sort_unstable_by_key(|&(z, _)| z);
        let places = |group: &[(u64, DVec2)]| group.iter().map(|g| g.1).collect::<Vec<_>>();
        if !lines
            .chunk_by(|a, b| a.0 == b.0)
            .all(|group| in_line(&places(group), error))
        {
            return false;
        }
        feet.sort_unstable_by_key(|&(n, _)| n);
        let with_node = |group: &[(usize, DVec2)]| {
            let node = group.first().map(|g| self.place(g.0, walls.origin));
            node.into_iter()
                .chain(group.iter().map(|g| g.1))
                .collect::<Vec<_>>()
        };
        feet.chunk_by(|a, b| a.0 == b.0)
            .all(|group| in_line(&with_node(group), error))
            || in_line(&feet.iter().map(|f| f.1).collect::<Vec<_>>(), error)
    }

    /// The places between the vertices of a wall square's sides, its moves
    /// `wanted` all made, where the surface is still to be asked: the middle
    /// of every stretch of a side, from a node or a move's place to the
    /// next, longer than a lattice cell's diagonal, with the height the
    /// straight line between its ends has there and how far from it the
    /// surface may be, by the error square to the surface. With the last
    /// stretch of a side, from a move's place to the higher node, the two
    /// heights it runs between: there the surface need only lie between
    /// them, a wall's top being known no better than to a level's spacing
    /// in a lattice cell either.
    fn between(&self, wanted: &[Wanted]) -> Vec<Between> {
        let Some(walls) = self.walls.as_ref() else {
            return Vec::new();
        };
        let longest = (1.0 + 1e-9) * std::f64::consts::SQRT_2 * self.pitch;
        // Each side by its ends, the lower first, with what lies along it:
        // how far along, how high, and whether a move's place.
        let mut sides: Vec<((usize, usize), Along)> = Vec::new();
        for w in wanted {
            let Some(&Crossing::At { t, .. }) = self.moves.get(&w.key()) else {
                continue;
            };
            match sides.iter_mut().find(|(ends, _)| *ends == (w.low, w.high)) {
                Some((_, on)) => on.push((t, w.z, true)),
                None => sides.push(((w.low, w.high), vec![(t, w.z, true)])),
            }
        }
        let mut out = Vec::new();
        for ((low, high), mut on) in sides {
            let (from, to) = (
                self.place(low, walls.origin),
                self.place(high, walls.origin),
            );
            if let Some(z) = self.on_part(low) {
                on.push((0.0, z, false));
            }
            on.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            // The higher node last: the highest thing along the side.
            if let Some(z) = self.on_part(high) {
                on.push((1.0, z, false));
            }
            let length = from.distance(to);
            let last = on.len().saturating_sub(2);
            for (i, pair) in on.windows(2).enumerate() {
                let [(t0, z0, moved), (t1, z1, _)] = *pair else {
                    continue;
                };
                let run = (t1 - t0) * length;
                if run > longest {
                    let slope = (z1 - z0) / run;
                    out.push(Between {
                        at: from.lerp(to, 0.5 * (t0 + t1)),
                        z: 0.5 * (z0 + z1),
                        allowed: self.coarse.error * slope.hypot(1.0),
                        top: (i == last && moved).then_some((z0.min(z1), z0.max(z1))),
                    });
                }
            }
        }
        out
    }

    /// Whether the surface is where each square's places between ask it to
    /// be, each square with its class, the drops made in parallel; `strict`
    /// gives a side's last stretch no more room than any other.
    fn flat_between(&mut self, asked: &[(usize, u32, Vec<Between>)], strict: bool) -> Vec<bool> {
        self.counts.between += asked.iter().map(|a| a.2.len()).sum::<usize>() as u64;
        let Some(walls) = self.walls.as_ref() else {
            return vec![false; asked.len()];
        };
        let watch = self.watch;
        let timed = &self.timed.between;
        asked
            .par_iter()
            .map_init(
                || (Vec::new(), timed.pieces()),
                |(scratch, pieces), (_, class, places)| {
                    !watch.stopped()
                        && pieces.time(|| {
                            places.iter().all(|b| {
                                (walls.drop_at)(b.at, scratch).is_some_and(|(h, held)| {
                                    let between = !strict
                                        && b.top.is_some_and(|(lo, hi)| {
                                            h >= lo - b.allowed && h <= hi + b.allowed
                                        });
                                    held == *class && ((h - b.z).abs() <= b.allowed || between)
                                })
                            })
                        })
                },
            )
            .collect()
    }

    /// The squares `squares` of level `level` judged: each kept whole where
    /// the rule lets it be, plain or as a wall, its cells marked; the rest,
    /// to be cut into four.
    fn judged(&mut self, level: u32, squares: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let size = 1usize << level;
        // Wholly inside the area, or the area's edge straight across it.
        let within: Vec<bool> = squares
            .par_iter()
            .map(|&at| self.all_inside(at, size) || self.edge_straight(at, level))
            .collect();
        let to_ask = squares
            .iter()
            .zip(&within)
            .filter(|&(_, &w)| w)
            .flat_map(|(&at, _)| self.nine(at, level))
            .collect();
        self.ask(to_ask, false);
        if self.over {
            return Vec::new();
        }
        let as_level = u8::try_from(level).unwrap_or(u8::MAX);
        // What each square is kept as: plain, a wall, or neither. One flat
        // by its nodes and gentle is plain at once; one flat and steep is
        // plain where its level moves find nothing in it; the rest may be
        // walls.
        let mut kept: Vec<Option<bool>> = vec![None; squares.len()];
        let flat: Vec<Option<bool>> = squares
            .iter()
            .zip(&within)
            .map(|(&at, &w)| if w { self.flat(at, level) } else { None })
            .collect();
        // A square not flat by its nodes whose four quarters all are, by
        // theirs, is a bend the quarters follow plain: it is cut, not kept
        // as a wall, which would be cut at every level across it.
        let bent: Vec<bool> = if level > LEAST {
            let quarters = |at: (usize, usize)| self.quarters(level, &[at]);
            let bends = |i: usize| within.get(i) == Some(&true) && flat.get(i) == Some(&None);
            let to_ask = squares
                .iter()
                .enumerate()
                .filter(|&(i, _)| bends(i))
                .flat_map(|(_, &at)| quarters(at))
                .flat_map(|q| self.nine(q, level - 1))
                .collect();
            self.ask(to_ask, false);
            squares
                .iter()
                .enumerate()
                .map(|(i, &at)| {
                    let quarters = self.quarters(level, &[at]);
                    bends(i)
                        && quarters.len() == 4
                        && quarters.iter().all(|&q| self.flat(q, level - 1).is_some())
                })
                .collect()
        } else {
            vec![false; squares.len()]
        };
        let mut walls: Vec<(usize, u32, Vec<Wanted>)> = Vec::new();
        let mut steep: Vec<usize> = Vec::new();
        for (i, ((&at, &w), flat)) in squares.iter().zip(&within).zip(&flat).enumerate() {
            if !w || bent.get(i) == Some(&true) {
                continue;
            }
            if *flat == Some(true) {
                if let Some(k) = kept.get_mut(i) {
                    *k = Some(false);
                }
            } else if let Some((class, wanted)) = self.wall_wanted(at, level) {
                if flat.is_some() {
                    steep.push(walls.len());
                }
                walls.push((i, class, wanted));
            }
        }
        // Each round asked together, in parallel: a few of each square's
        // moves first, by which a steep square flat by its nodes is plain
        // or not; then all of them, for a wall; then the drops between.
        let few: Vec<Vec<Wanted>> = walls.iter().map(|(_, _, w)| probes(w)).collect();
        self.moved(few.iter().flatten().copied().collect());
        let plain: Vec<(usize, u32, Vec<Between>)> = steep
            .iter()
            .filter_map(|&k| Some((k, walls.get(k)?, few.get(k)?)))
            .filter(|(_, (_, class, _), few)| self.straight(*class, few, true))
            .map(|(k, (_, class, _), few)| (k, *class, self.between(few)))
            .collect();
        let plain: Vec<usize> = plain
            .iter()
            .zip(self.flat_between(&plain, true))
            .filter(|&(_, flat)| flat)
            .map(|((k, ..), _)| *k)
            .collect();
        for &k in &plain {
            if let Some(slot) = walls.get(k).and_then(|(i, ..)| kept.get_mut(*i)) {
                *slot = Some(false);
                self.counts.steep += 1;
            }
        }
        let walls: Vec<(usize, u32, Vec<Wanted>)> = walls
            .into_iter()
            .zip(&few)
            .enumerate()
            .filter(|(k, ((_, class, _), few))| {
                plain.binary_search(k).is_err() && self.straight(*class, few, false)
            })
            .map(|(_, (wall, _))| wall)
            .collect();
        self.moved(
            walls
                .iter()
                .flat_map(|(_, _, w)| w.iter().copied())
                .collect(),
        );
        let walls: Vec<(usize, u32, Vec<Between>)> = walls
            .iter()
            .filter(|(_, class, wanted)| self.straight(*class, wanted, false))
            .map(|(i, class, wanted)| (*i, *class, self.between(wanted)))
            .collect();
        for ((i, ..), _) in walls
            .iter()
            .zip(self.flat_between(&walls, false))
            .filter(|&(_, flat)| flat)
        {
            if let Some(k) = kept.get_mut(*i) {
                *k = Some(true);
            }
        }
        let mut cut = Vec::new();
        for (&at, kept) in squares.iter().zip(kept) {
            match kept {
                Some(wall) => {
                    self.mark(at, size, as_level, wall);
                    self.counts.walls += u64::from(wall);
                }
                None => cut.push(at),
            }
        }
        cut
    }

    /// The cells of the square at cell `(x0, y0)`, `size` across, marked as
    /// of level `level`, a wall's or not.
    fn mark(&mut self, (x0, y0): (usize, usize), size: usize, level: u8, wall: bool) {
        let wide = self.cells_wide();
        for y in y0..(y0 + size).min(self.cells_high()) {
            let row = y * wide;
            let cells = row + x0..row + (x0 + size).min(wide);
            if let Some(cells) = self.level.get_mut(cells.clone()) {
                cells.fill(level);
            }
            if let Some(cells) = self.wall.get_mut(cells) {
                cells.fill(wall);
            }
        }
    }

    /// The four squares the squares `cut`, of level `level`, are cut into,
    /// those that begin on the lattice.
    fn quarters(&self, level: u32, cut: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let half = 1usize << (level - 1);
        let (wide, high) = (self.cells_wide(), self.cells_high());
        cut.iter()
            .flat_map(|&(x, y)| [(x, y), (x + half, y), (x, y + half), (x + half, y + half)])
            .filter(|&(x, y)| x < wide && y < high)
            .collect()
    }

    /// The squares `squares`, of level `level`, judged, and what is cut
    /// judged in its turn, level by level down to the lattice's cells.
    fn judged_down(
        &mut self,
        mut level: u32,
        mut squares: Vec<(usize, usize)>,
        watch: &Watch,
    ) -> Result<(), StrategyError> {
        while level >= LEAST && !squares.is_empty() && !self.over {
            watch.check()?;
            let cut = self.judged(level, &squares);
            squares = self.quarters(level, &cut);
            level -= 1;
        }
        watch.check()?;
        Ok(())
    }

    /// The tree grown from its largest squares down.
    fn grown(&mut self, watch: &Watch) -> Result<(), StrategyError> {
        let top = self.coarse.top.clamp(LEAST, MOST);
        let size = 1usize << top;
        let (wide, high) = (self.cells_wide(), self.cells_high());
        let squares: Vec<(usize, usize)> = (0..high)
            .step_by(size)
            .flat_map(|y| (0..wide).step_by(size).map(move |x| (x, y)))
            .collect();
        self.judged_down(top, squares, watch)?;
        watch.add(0.4);
        Ok(())
    }

    /// Where the square a cell lies in begins, and its level.
    fn leaf_at(&self, x: usize, y: usize) -> ((usize, usize), u8) {
        let level = self
            .level
            .get(y * self.cells_wide() + x)
            .copied()
            .unwrap_or(0);
        let mask = !((1usize << level) - 1);
        ((x & mask, y & mask), level)
    }

    /// Neighbours kept within a step of each other: every leaf whose side's
    /// nodes are more than twice as far apart as a neighbour's across it is
    /// cut into four, each judged in its turn, until none is.
    fn evened(&mut self, watch: &Watch) -> Result<(), StrategyError> {
        let (wide, high) = (self.cells_wide(), self.cells_high());
        loop {
            watch.check()?;
            let (level, void) = (&self.level, &self.void);
            let at = |x: usize, y: usize| level.get(y * wide + x).copied().unwrap_or(0);
            // A cell left as it is with no triangle is no neighbour.
            let none = |x: usize, y: usize| {
                at(x, y) == 0 && void.get(y * wide + x).copied().unwrap_or(true)
            };
            let mut uneven: Vec<(u8, usize, usize)> = (0..high)
                .into_par_iter()
                .flat_map_iter(|y| {
                    let mut found = Vec::new();
                    for x in 0..wide {
                        let here = at(x, y);
                        for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                            if nx >= wide || ny >= high || none(x, y) || none(nx, ny) {
                                continue;
                            }
                            let there = at(nx, ny);
                            if spacing(here) > spacing(there) + 1 {
                                found.push((here, x, y));
                            } else if spacing(there) > spacing(here) + 1 {
                                found.push((there, nx, ny));
                            }
                        }
                    }
                    found
                })
                .collect();
            // Each as the square it is of, once.
            for (l, x, y) in &mut uneven {
                let mask = !((1usize << *l) - 1);
                (*x, *y) = (*x & mask, *y & mask);
            }
            uneven.sort_unstable();
            uneven.dedup();
            if uneven.is_empty() || self.over {
                return Ok(());
            }
            self.counts.evened += uneven.len() as u64;
            for &(l, x, y) in &uneven {
                self.mark((x, y), 1usize << l, 0, false);
            }
            // Their quarters judged, the coarsest first, and what fails cut
            // and judged with the level below's; a quarter under the least
            // level is lattice cells, as marked.
            let top = uneven
                .iter()
                .map(|&(l, ..)| u32::from(l))
                .max()
                .unwrap_or(0);
            let mut squares: Vec<(usize, usize)> = Vec::new();
            let mut level = top.saturating_sub(1);
            while level >= LEAST {
                let cut: Vec<(usize, usize)> = uneven
                    .iter()
                    .filter(|&&(l, ..)| u32::from(l) == level + 1)
                    .map(|&(_, x, y)| (x, y))
                    .collect();
                squares.extend(self.quarters(level + 1, &cut));
                squares.sort_unstable_by_key(|&(x, y)| (y, x));
                let failed = self.judged(level, &squares);
                squares = self.quarters(level, &failed);
                level -= 1;
            }
        }
    }

    /// Every node of a lattice cell left as it is asked its drop.
    fn cells_asked(&mut self) {
        let (wide, high, nx) = (self.cells_wide(), self.cells_high(), self.nx);
        let level = &self.level;
        let own = |x: usize, y: usize| level.get(y * wide + x).copied() == Some(0);
        let nodes: Vec<usize> = (0..self.ny)
            .into_par_iter()
            .flat_map_iter(|iy| {
                (0..nx).filter_map(move |ix| {
                    // A corner of a lattice cell left as it is.
                    let beside = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .into_iter()
                        .any(|(dx, dy)| {
                            let (Some(x), Some(y)) = (ix.checked_sub(dx), iy.checked_sub(dy))
                            else {
                                return false;
                            };
                            x < wide && y < high && own(x, y)
                        });
                    beside.then_some(iy * nx + ix)
                })
            })
            .collect();
        self.ask(nodes, true);
    }

    /// The class of every node in a leaf that was not asked: the leaf's.
    fn filled(&mut self) {
        let (wide, high, nx) = (self.cells_wide(), self.cells_high(), self.nx);
        for y in 0..high {
            for x in 0..wide {
                let ((x0, y0), level) = self.leaf_at(x, y);
                if level == 0 || (x0, y0) != (x, y) {
                    continue;
                }
                let size = 1usize << level;
                // The class of its nodes on the part: one, by the rule.
                let class = self
                    .nine((x0, y0), u32::from(level))
                    .into_iter()
                    .find(|&n| self.on_part(n).is_some())
                    .and_then(|n| self.classes.get(n).copied())
                    .unwrap_or(OFF_PART);
                for iy in y0..=y0 + size {
                    for ix in x0..=x0 + size {
                        let n = iy * nx + ix;
                        if !self.done.get(n).copied().unwrap_or(true)
                            && let Some(c) = self.classes.get_mut(n)
                        {
                            *c = class;
                        }
                    }
                }
            }
        }
    }

    /// What was done, counted.
    fn counted(&mut self) {
        self.counts.sampled = self.done.iter().filter(|&&d| d).count() as u64;
        let (wide, high) = (self.cells_wide(), self.cells_high());
        let mut leaves = vec![0u64; (MOST - LEAST + 1) as usize];
        let mut cells = 0u64;
        for y in 0..high {
            for x in 0..wide {
                let ((x0, y0), level) = self.leaf_at(x, y);
                if level == 0 {
                    cells += 1;
                } else if (x0, y0) == (x, y)
                    && let Some(s) = leaves.get_mut((u32::from(level) - LEAST) as usize)
                {
                    *s += 1;
                }
            }
        }
        while leaves.last() == Some(&0) {
            leaves.pop();
        }
        self.counts.leaves = leaves;
        self.counts.cells = cells;
    }
}

impl Sampled {
    /// The level of the square lattice cell `(x, y)` lies in.
    fn level_at(&self, x: usize, y: usize) -> Option<u8> {
        let wide = self.nx.saturating_sub(1);
        (x < wide)
            .then(|| self.level.get(y * wide + x).copied())
            .flatten()
    }

    /// The lattice triangles to mesh, in the order of the cells they begin
    /// at: a lattice cell left as it is, its own two of `grid`, each where
    /// all three of its nodes were `asked`; a leaf, a fan from its centre
    /// through the nodes round it, those of a finer neighbour's side
    /// included, so that every side is two triangles'. With each, whether it
    /// is plain: a leaf's, across which the surface is flat to the error
    /// asked, as a lattice cell's is not known to be.
    pub(crate) fn triangles(&self, grid: &TriGrid, asked: &[bool]) -> (Vec<Slot>, Vec<bool>) {
        let nx = self.nx;
        let wide = nx.saturating_sub(1);
        let high = self.level.len().checked_div(wide).unwrap_or(0);
        let narrow = |v: usize| u32::try_from(v).unwrap_or(u32::MAX);
        let may = |n: u32| asked.get(n as usize).copied().unwrap_or(false);
        let mut out: Vec<Slot> = Vec::new();
        let mut plain: Vec<bool> = Vec::new();
        for y in 0..high {
            for x in 0..wide {
                let cell = narrow(y * wide + x);
                let level = self.level_at(x, y).unwrap_or(0);
                if level == 0 {
                    for t in [2 * cell, 2 * cell + 1] {
                        if let Some(c) = grid.slot(t).filter(|c| c.iter().all(|&n| may(n))) {
                            out.push((t, c));
                            plain.push(false);
                        }
                    }
                    continue;
                }
                let size = 1usize << level;
                if x % size != 0 || y % size != 0 {
                    continue;
                }
                let round = self.round(x, y, level);
                let centre = narrow((y + size / 2) * nx + x + size / 2);
                for (k, &a) in round.iter().enumerate() {
                    let b = round.get((k + 1) % round.len()).copied().unwrap_or(a);
                    out.push((2 * cell, [centre, narrow(a), narrow(b)]));
                    plain.push(!self.wall.get(y * wide + x).copied().unwrap_or(false));
                }
            }
        }
        (out, plain)
    }

    /// The nodes round the leaf at cell `(x0, y0)` of level `level`,
    /// anticlockwise from its least corner: its corners and the middles of
    /// its sides, and on each half of a side a finer neighbour lies across,
    /// the node at its middle too, a node of that neighbour's side.
    fn round(&self, x0: usize, y0: usize, level: u8) -> Vec<usize> {
        let nx = self.nx;
        let size = 1usize << level;
        let (half, quarter) = (size / 2, size / 4);
        let mine = spacing(level);
        let wide = nx.saturating_sub(1);
        let none = |x: usize, y: usize, l: u8| {
            l == 0 && self.void.get(y * wide + x).copied().unwrap_or(true)
        };
        let finer = |cell: Option<(usize, usize)>| {
            cell.and_then(|(x, y)| Some((x, y, self.level_at(x, y)?)))
                .is_some_and(|(x, y, l)| spacing(l) < mine && !none(x, y, l))
        };
        // Each side as its start, its step, and the cell across its `j`th
        // lattice cell's side from the start.
        let (x1, y1) = (x0 + size, y0 + size);
        let below = |j: usize| y0.checked_sub(1).map(|y| (x0 + j, y));
        let right = |j: usize| Some((x1, y0 + j));
        let above = |j: usize| Some((x1 - j - 1, y1));
        let left = |j: usize| x0.checked_sub(1).map(|x| (x, y1 - j - 1));
        let sides: [Side<'_>; 4] = [
            ((x0, y0), (1, 0), &below),
            ((x1, y0), (0, 1), &right),
            ((x1, y1), (-1, 0), &above),
            ((x0, y1), (0, -1), &left),
        ];
        let mut out = Vec::with_capacity(16);
        for ((sx, sy), (dx, dy), across) in sides {
            let at = |k: usize| {
                let x = sx.wrapping_add_signed(dx * isize::try_from(k).unwrap_or(0));
                let y = sy.wrapping_add_signed(dy * isize::try_from(k).unwrap_or(0));
                y * nx + x
            };
            for h in 0..2 {
                out.push(at(h * half));
                // Every cell across the half asked, not only its first:
                // lattice cells across a leaf of the least level, two to a
                // half, can be one with a triangle and one with none, and
                // the one with a triangle has the middle node on its side.
                if quarter > 0 && (h * half..(h + 1) * half).any(|j| finer(across(j))) {
                    out.push(at(h * half + quarter));
                }
            }
        }
        out
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
mod tests {
    use super::*;
    use camcraft_geom::cut::UNKNOWN;
    use camcraft_geom::heightmap::narrow;
    use std::collections::{HashMap, HashSet};

    const PITCH: f64 = 0.2;

    /// A lattice of `n` by `n` nodes, every one inside, over the height
    /// `f`, sampled coarsely to level `top` and `error`: what was sampled,
    /// its triangles and its grid.
    fn over(
        n: u32,
        top: u32,
        error: f64,
        f: impl Fn(f64, f64) -> Option<f64> + Sync,
    ) -> (Sampled, Vec<Slot>, TriGrid) {
        let nodes = (n * n) as usize;
        let all = vec![true; nodes];
        let coarse = Coarse {
            top,
            error,
            bottom: f64::NEG_INFINITY,
        };
        let found = sampled(
            (n, n, PITCH),
            (&all, &all),
            (coarse, None, u64::MAX),
            UNKNOWN,
            &Watch::default(),
            |ix, iy, _| f(f64::from(ix) * PITCH, f64::from(iy) * PITCH).map(|z| (z, 0)),
        )
        .unwrap()
        .unwrap();
        let z = found.heights.iter().map(|&v| narrow(v)).collect();
        let grid = TriGrid::new(DVec2::ZERO, PITCH, n, n, z).unwrap();
        let (triangles, _) = found.triangles(&grid, &all);
        (found, triangles, grid)
    }

    /// The triangles cover the lattice once: each anticlockwise with area,
    /// every side two triangles' or one's on the lattice's border, their
    /// areas the lattice's, and every corner a node the tool was dropped at.
    fn covers(found: &Sampled, triangles: &[Slot], grid: &TriGrid, n: u32) {
        let mut sides: HashMap<(u32, u32), u32> = HashMap::new();
        let mut area = 0.0;
        for (_, c) in triangles {
            let p = c.map(|v| grid.xy(v).unwrap());
            let twice = (p[1] - p[0]).perp_dot(p[2] - p[0]);
            assert!(twice > 1e-12, "{c:?} turns the wrong way or has no area");
            area += 0.5 * twice;
            for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
                *sides.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
            for v in c {
                assert!(
                    found.heights[*v as usize].is_finite(),
                    "node {v} was not asked"
                );
            }
        }
        let on_border = |v: u32| {
            let (x, y) = (v % n, v / n);
            x == 0 || y == 0 || x == n - 1 || y == n - 1
        };
        for (&(a, b), &count) in &sides {
            assert!(
                count == 2 || (count == 1 && on_border(a) && on_border(b)),
                "the side {a} to {b} is {count} triangles'"
            );
        }
        let whole = (f64::from(n - 1) * PITCH).powi(2);
        assert!((area - whole).abs() < 1e-9, "{area} of {whole}");
    }

    /// Across every side two squares share, the nodes along the one's side
    /// are no more than twice as far apart as along the other's.
    fn even(found: &Sampled, n: u32) {
        let wide = (n - 1) as usize;
        for y in 0..wide {
            for x in 0..wide {
                let here = found.level_at(x, y).unwrap();
                for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                    if nx < wide && ny < wide {
                        let there = found.level_at(nx, ny).unwrap();
                        assert!(
                            spacing(here).abs_diff(spacing(there)) <= 1,
                            "levels {here} and {there} meet at cell ({x}, {y})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_flat_floor_is_its_largest_squares() {
        let n = 65;
        let (found, triangles, grid) = over(n, 3, 0.01, |x, y| Some(0.1 * x + 0.05 * y));
        covers(&found, &triangles, &grid, n);
        assert_eq!(found.counts.leaves, vec![0, 64]);
        assert_eq!(found.counts.cells, 0);
        // Nine nodes a square, shared: every fourth node each way.
        assert_eq!(found.counts.sampled, 17 * 17);
        assert_eq!(triangles.len(), 64 * 8);
    }

    /// Allowed as many drops as a floor needs, the lattice is sampled as it
    /// was; allowed one fewer, it is not sampled at all.
    #[test]
    fn it_is_not_sampled_where_it_needs_more_drops_than_it_may_have() {
        let n = 65;
        let (found, ..) = over(n, 4, 0.05, |x, y| Some(0.2 * (x - 6.0).hypot(y - 6.0)));
        let needs = found.counts.sampled;
        assert!(needs > 0 && needs < u64::from(n * n), "{needs}");
        let all = vec![true; (n * n) as usize];
        let coarse = Coarse {
            top: 4,
            error: 0.05,
            bottom: f64::NEG_INFINITY,
        };
        let allowed = |most: u64| {
            sampled(
                (n, n, PITCH),
                (&all, &all),
                (coarse, None, most),
                UNKNOWN,
                &Watch::default(),
                |ix, iy, _| {
                    let (x, y) = (f64::from(ix) * PITCH, f64::from(iy) * PITCH);
                    Some((0.2 * (x - 6.0).hypot(y - 6.0), 0))
                },
            )
            .unwrap()
        };
        let same = allowed(needs).unwrap();
        assert_eq!(same.counts, found.counts);
        assert!(allowed(needs - 1).is_none());
    }

    #[test]
    fn a_step_is_followed_on_the_lattices_own_cells() {
        let n = 65;
        let wall = 5.3;
        let (found, triangles, grid) =
            over(n, 3, 0.01, |x, _| Some(if x < wall { 0.0 } else { 4.0 }));
        covers(&found, &triangles, &grid, n);
        even(&found, n);
        // Every cell the wall crosses is the lattice's own, and far from it
        // the squares are the largest.
        let cell = (wall / PITCH).floor() as usize;
        for y in 0..(n - 1) as usize {
            assert_eq!(found.level_at(cell, y), Some(0), "row {y}");
        }
        assert_eq!(found.level_at(0, 0), Some(3));
        assert_eq!(found.level_at(63, 63), Some(3));
        assert!(found.counts.sampled < u64::from(n * n) / 2);
    }

    #[test]
    fn a_bend_sharper_than_the_error_is_cut_finer() {
        let n = 65;
        // A bowl of radius 20: the middle of a square of eight cells is 0.032
        // under the mean of its corners, that of a square of four 0.008.
        let bowl = |x: f64, y: f64| {
            let r2 = (x - 6.4).powi(2) + (y - 6.4).powi(2);
            Some(20.0 - (400.0 - r2).sqrt())
        };
        let (coarse, t, g) = over(n, 3, 0.04, bowl);
        covers(&coarse, &t, &g, n);
        assert_eq!(coarse.counts.cells, 0);
        assert!(coarse.counts.leaves[1] > 0, "{:?}", coarse.counts);
        let (fine, t, g) = over(n, 3, 0.012, bowl);
        covers(&fine, &t, &g, n);
        even(&fine, n);
        assert!(fine.counts.leaves[0] > 0, "{:?}", fine.counts);
        assert!(fine.counts.sampled > coarse.counts.sampled);
    }

    #[test]
    fn steep_ground_is_left_to_the_cells_however_flat() {
        let n = 33;
        let cells = u64::from(n - 1).pow(2);
        // A plane at 45°, flat to any error, and one at 27°.
        let (steep, t, g) = over(n, 3, 0.04, |x, _| Some(x));
        covers(&steep, &t, &g, n);
        assert_eq!(steep.counts.cells, cells, "{:?}", steep.counts);
        assert_eq!(steep.counts.leaves.iter().sum::<u64>(), 0);
        let (gentle, t, g) = over(n, 3, 0.04, |x, y| Some(0.4 * x + 0.3 * y));
        covers(&gentle, &t, &g, n);
        assert_eq!(gentle.counts.cells, 0, "{:?}", gentle.counts);
        // A floor meeting a ramp of 60° along a line a hair inside the
        // squares' sides, where the middles show little of it: the squares
        // the ramp is in are cut down to cells.
        let crease = |x: f64, _: f64| Some((1.75 * (3.25 - x)).max(0.0));
        let (found, t, g) = over(n, 3, 0.04, crease);
        covers(&found, &t, &g, n);
        even(&found, n);
        for iy in 0..n as usize - 1 {
            for ix in 0..16 {
                assert_eq!(found.level_at(ix, iy), Some(0), "cell ({ix}, {iy})");
            }
        }
        assert!(
            found.counts.leaves.iter().sum::<u64>() > 0,
            "{:?}",
            found.counts
        );
    }

    /// As [`over`], with walls: the Bottom at -1, levels a pitch apart, a
    /// level move found by halving `f` along it. And whether each triangle
    /// is plain.
    fn over_walls(
        n: u32,
        top: u32,
        error: f64,
        f: impl Fn(f64, f64) -> f64 + Sync,
    ) -> (Sampled, Vec<Slot>, Vec<bool>, TriGrid) {
        let all = vec![true; (n * n) as usize];
        let coarse = Coarse {
            top,
            error,
            bottom: -1.0,
        };
        let cross = |a: DVec3, b: DVec3| {
            let blocked = |t: f64| {
                let p = a.lerp(b, t);
                f(p.x, p.y) > a.z
            };
            if blocked(0.0) {
                return Crossing::StartsIn;
            }
            if !blocked(1.0) {
                return Crossing::Never;
            }
            let (mut clear, mut inside) = (0.0, 1.0);
            for _ in 0..60 {
                let mid = 0.5 * (clear + inside);
                if blocked(mid) {
                    inside = mid;
                } else {
                    clear = mid;
                }
            }
            Crossing::At { t: clear, class: 0 }
        };
        let drop_at = |at: DVec2, _: &mut Vec<u32>| Some((f(at.x, at.y), 0));
        let walls = Walls {
            levels: (-1.0, PITCH),
            origin: DVec2::ZERO,
            close: 1e-4,
            cross: &cross,
            drop_at: &drop_at,
            inside: &|_| true,
        };
        let found = sampled(
            (n, n, PITCH),
            (&all, &all),
            (coarse, Some(walls), u64::MAX),
            UNKNOWN,
            &Watch::default(),
            |ix, iy, _| Some((f(f64::from(ix) * PITCH, f64::from(iy) * PITCH), 0)),
        )
        .unwrap()
        .unwrap();
        let z = found.heights.iter().map(|&v| narrow(v)).collect();
        let grid = TriGrid::new(DVec2::ZERO, PITCH, n, n, z).unwrap();
        let (triangles, plain) = found.triangles(&grid, &all);
        (found, triangles, plain, grid)
    }

    #[test]
    fn a_straight_wall_is_kept_whole_and_cut_at_the_levels() {
        let n = 65;
        // A step 5 high along a slanted line, and a slope of 60° along it.
        let step = |x: f64, y: f64| if 0.3 * x + y > 7.03 { 5.0 } else { 0.0 };
        let slope = |x: f64, y: f64| (1.7 * (0.3 * x + y - 5.03)).clamp(0.0, 4.0);
        for wall in [&step as &(dyn Fn(f64, f64) -> f64 + Sync), &slope] {
            let (found, triangles, plain, grid) = over_walls(n, 3, 0.04, wall);
            covers(&found, &triangles, &grid, n);
            even(&found, n);
            assert!(found.counts.walls > 0, "{:?}", found.counts);
            assert_eq!(found.counts.cells, 0, "{:?}", found.counts);
            // A wall's triangles are cut at the levels, by moves made already.
            assert!(plain.iter().any(|&p| !p));
            assert!(!found.moves.is_empty());
            assert_eq!(found.counts.moves, found.moves.len() as u64);
        }
        // Without walls asked for, the step is followed on the lattice's cells.
        let (found, ..) = over(n, 3, 0.04, |x, y| Some(step(x, y)));
        assert!(found.counts.cells > 0);
        assert_eq!(found.counts.walls, 0);
    }

    #[test]
    fn a_steep_slope_is_plain_where_nothing_stands_in_it() {
        let n = 65;
        // A plane at 56°: plain squares, by a few level moves each.
        let (found, triangles, plain, grid) = over_walls(n, 3, 0.04, |x, _| 1.5 * x);
        covers(&found, &triangles, &grid, n);
        assert_eq!(found.counts.cells, 0, "{:?}", found.counts);
        assert_eq!(found.counts.walls, 0, "{:?}", found.counts);
        assert!(found.counts.steep > 0, "{:?}", found.counts);
        assert!(plain.iter().all(|&p| p));
        // A dome on a floor, 49° at its foot: where the foot crosses a
        // square its bend and the floor's corner can cancel at the nine
        // nodes. No plain triangle is far from the surface at its middle.
        let dome = |x: f64, y: f64| {
            let r2 = (x - 6.43).powi(2) + (y - 6.37).powi(2);
            (16.0 - r2).max(0.0).sqrt().max(7.0f64.sqrt()) - 7.0f64.sqrt()
        };
        let (found, triangles, plain, grid) = over_walls(n, 3, 0.04, dome);
        covers(&found, &triangles, &grid, n);
        even(&found, n);
        let mut worst = 0.0f64;
        for ((_, c), _) in triangles.iter().zip(&plain).filter(|&(_, &p)| p) {
            let at = c.map(|n| grid.xy(n).unwrap());
            let mid = (at[0] + at[1] + at[2]) / 3.0;
            let mean = at.iter().map(|p| dome(p.x, p.y)).sum::<f64>() / 3.0;
            worst = worst.max((dome(mid.x, mid.y) - mean).abs());
        }
        assert!(worst <= 0.08, "{worst}");
    }

    /// A flat floor over a lattice of `n` by `n` nodes inside the area
    /// `inside`, each node asked that is inside or beside one that is, with
    /// walls: what was sampled, its triangles, and which nodes are inside.
    fn over_area(n: u32, inside: impl Fn(DVec2) -> bool + Sync) -> (Sampled, Vec<Slot>, Vec<bool>) {
        let at = |i: u32| DVec2::new(f64::from(i % n), f64::from(i / n)) * PITCH;
        let within: Vec<bool> = (0..n * n).map(|i| inside(at(i))).collect();
        let is = |x: i64, y: i64| {
            (0..i64::from(n)).contains(&x)
                && (0..i64::from(n)).contains(&y)
                && within[usize::try_from(y * i64::from(n) + x).unwrap()]
        };
        let asked: Vec<bool> = (0..i64::from(n * n))
            .map(|i| {
                let (x, y) = (i % i64::from(n), i / i64::from(n));
                (-1..=1).any(|dy| (-1..=1).any(|dx| is(x + dx, y + dy)))
            })
            .collect();
        let coarse = Coarse {
            top: 3,
            error: 0.04,
            bottom: -1.0,
        };
        let walls = Walls {
            levels: (-1.0, PITCH),
            origin: DVec2::ZERO,
            close: 1e-4,
            cross: &|_, _| Crossing::Never,
            drop_at: &|_, _| Some((0.0, 0)),
            inside: &inside,
        };
        let found = sampled(
            (n, n, PITCH),
            (&within, &asked),
            (coarse, Some(walls), u64::MAX),
            UNKNOWN,
            &Watch::default(),
            |_, _, _| Some((0.0, 0)),
        )
        .unwrap()
        .unwrap();
        let z = found.heights.iter().map(|&v| narrow(v)).collect();
        let grid = TriGrid::new(DVec2::ZERO, PITCH, n, n, z).unwrap();
        let (triangles, _) = found.triangles(&grid, &asked);
        (found, triangles, within)
    }

    #[test]
    fn a_square_lies_across_the_areas_edge_where_it_is_straight() {
        let n = 65;
        // Every triangle's nodes were asked, and no side is more than two
        // triangles'.
        let sound = |found: &Sampled, triangles: &[Slot]| {
            let mut sides: HashMap<(u32, u32), u32> = HashMap::new();
            for (_, c) in triangles {
                for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
                    *sides.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
                assert!(c.iter().all(|&v| found.heights[v as usize].is_finite()));
            }
            assert!(sides.values().all(|&count| count <= 2));
        };
        // A straight edge, slanted: squares lie across it, and every node
        // inside the area is a triangle's.
        let (found, triangles, within) = over_area(n, |p| 0.3 * p.x + p.y < 7.03);
        sound(&found, &triangles);
        // No cell with a triangle is left as it is.
        let left = (0..found.void.len())
            .filter(|&c| found.level[c] == 0 && !found.void[c])
            .count();
        assert_eq!(left, 0);
        // The cell the edge crosses at x = 4: 7.03 - 0.3 * 4 = 5.83 up.
        assert!(found.level_at(20, 29).is_some_and(|l| l >= 2));
        let mut meshed = vec![false; within.len()];
        for (_, c) in &triangles {
            for &v in c {
                meshed[v as usize] = true;
            }
        }
        let grid_xy =
            |i: usize| DVec2::new((i % n as usize) as f64, (i / n as usize) as f64) * PITCH;
        for (i, &w) in within.iter().enumerate() {
            let p = grid_xy(i);
            // A node inside lies in or on a triangle: the ones round it
            // reach it, whatever the square.
            if w && p.x > 1.0 && p.y > 1.0 && p.x < 11.0 {
                let covered = triangles.iter().any(|(_, c)| {
                    let q = c.map(|v| grid_xy(v as usize));
                    let side = |a: DVec2, b: DVec2| (b - a).perp_dot(p - a) >= -1e-9;
                    side(q[0], q[1]) && side(q[1], q[2]) && side(q[2], q[0])
                });
                assert!(covered || meshed[i], "node {i} at {p} is in no triangle");
            }
        }
        // A corner of the area: the square it is in is cut down to cells.
        let (found, triangles, _) = over_area(n, |p| p.x < 7.03 && p.y < 7.03);
        sound(&found, &triangles);
        assert_eq!(found.level_at(35, 35), Some(0));
        assert!(found.counts.leaves.iter().sum::<u64>() > 0);
    }

    /// A strip of the area narrower than a square's nine nodes are apart,
    /// between them, is meshed on the lattice's own cells, where its squares
    /// were kept whole, no node of them inside, and the strip was lost; and a
    /// slot through the area as narrow is not meshed over.
    #[test]
    fn a_strip_or_a_slot_between_a_squares_nodes_is_followed() {
        let n = 65;
        // Columns 10 and 11, between the nodes at 8, 12 and 16.
        let between = |p: DVec2| p.x > 1.9 && p.x < 2.3;
        let (found, triangles, within) = over_area(n, between);
        let meshed: HashSet<u32> = triangles.iter().flat_map(|(_, c)| *c).collect();
        let lost = (0..n * n).filter(|&i| within[i as usize] && !meshed.contains(&i));
        assert_eq!(lost.count(), 0);
        assert_eq!(found.level_at(10, 20), Some(0));
        let (found, _, _) = over_area(n, |p| !between(p));
        assert_eq!(found.level_at(10, 20), Some(0));
        // Beside a straight edge, which the nine nodes do meet.
        let (found, _, _) = over_area(n, |p| between(p) || p.x > 2.9);
        assert_eq!(found.level_at(10, 20), Some(0));
    }

    /// Where the area's edge is round, a square of the least level can lie
    /// beside two lattice cells across half its side, one with a triangle
    /// and one with none. The middle node on that half is a corner of the
    /// cell's triangle, so it is the square's too: no node of a triangle
    /// lies inside another's side. Were it not, the mesh would be split
    /// along that half, the ground's border would run in to the node and
    /// out again, and a turn along the border with it (a sharp turn 0.1 mm
    /// deep on a dish's steep ring once).
    #[test]
    fn no_node_lies_inside_a_side_where_the_areas_edge_is_round() {
        let n = 65;
        let at = |v: u32| (i64::from(v % n), i64::from(v / n));
        let gcd = |mut a: i64, mut b: i64| {
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a
        };
        for k in 0..16 {
            let k = f64::from(k);
            let (centre, radius) = (DVec2::new(6.4 + 0.037 * k, 6.4 - 0.023 * k), 3.5 + 0.13 * k);
            let (_, triangles, _) = over_area(n, |p| p.distance(centre) < radius);
            let used: HashSet<u32> = triangles.iter().flat_map(|(_, c)| *c).collect();
            for (_, c) in &triangles {
                for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
                    let ((ax, ay), (bx, by)) = (at(a), at(b));
                    let (dx, dy) = (bx - ax, by - ay);
                    let g = gcd(dx.abs(), dy.abs());
                    // The nodes of the lattice strictly between its ends.
                    for i in 1..g {
                        let (x, y) = (ax + i * dx / g, ay + i * dy / g);
                        let v = u32::try_from(y * i64::from(n) + x).unwrap();
                        assert!(
                            !used.contains(&v),
                            "circle {k}: node ({x}, {y}) lies inside the side {a} to {b}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_wall_that_bends_more_than_the_error_is_cut_finer() {
        let n = 65;
        let round = |radius: f64| {
            move |x: f64, y: f64| {
                let r = (x - 6.43).hypot(y - 6.37);
                if r < radius { 5.0 } else { 0.0 }
            }
        };
        // Round a boss of radius 4 a square 0.8 across bends 0.02, one 1.6
        // across 0.08: with 0.04 allowed the wall is squares of 0.8.
        let (found, triangles, _, grid) = over_walls(n, 3, 0.04, round(4.0));
        covers(&found, &triangles, &grid, n);
        even(&found, n);
        assert!(found.counts.walls > 0, "{:?}", found.counts);
        let at_wall = |found: &Sampled| found.level_at(52, 32);
        assert_eq!(at_wall(&found), Some(2));
        // Round one of radius 1 a square 0.8 across bends 0.08: cells where
        // the wall crosses a square from side to side, squares still where
        // it only clips a corner.
        let (found, triangles, _, grid) = over_walls(n, 3, 0.04, round(1.0));
        covers(&found, &triangles, &grid, n);
        assert_eq!(found.level_at(37, 32), Some(0));
        assert!(found.counts.cells > 0, "{:?}", found.counts);
    }

    #[test]
    fn walls_are_the_same_on_one_thread_and_on_eight() {
        let n = 65;
        let ground = |x: f64, y: f64| {
            let r = (x - 6.43).hypot(y - 6.37);
            if r < 4.0 {
                3.0 + 0.2 * (x * 2.0).sin()
            } else {
                (0.9 * (6.0 - r)).max(0.0)
            }
        };
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap()
                .install(|| {
                    let (found, triangles, plain, _) = over_walls(n, 3, 0.02, ground);
                    let bits: Vec<u64> = found.heights.iter().map(|h| h.to_bits()).collect();
                    let mut moves: Vec<_> = found
                        .moves
                        .iter()
                        .map(|(k, v)| (*k, format!("{v:?}")))
                        .collect();
                    moves.sort();
                    (bits, found.classes, triangles, plain, found.counts, moves)
                })
        };
        assert_eq!(run(1), run(8));
    }

    #[test]
    fn a_node_off_the_part_or_of_another_class_cuts_its_square() {
        let n = 33;
        let hole = |x: f64, y: f64| {
            let off = (x - 3.2).abs() < 0.1 && (y - 3.2).abs() < 0.1;
            (!off).then_some(1.0)
        };
        let (found, triangles, grid) = over(n, 3, 0.01, hole);
        even(&found, n);
        // The four lattice cells round the node are the lattice's own; the
        // triangles with the node are left to the surface's build, which
        // meshes down beside the part there.
        for (x, y) in [(15, 15), (16, 15), (15, 16), (16, 16)] {
            assert_eq!(found.level_at(x, y), Some(0));
        }
        assert!(!triangles.is_empty());
        let _ = grid;
    }
}
