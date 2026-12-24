//! One level cleared: passes steered through what is left, each started
//! where the tool can stand, and linked.

use std::cell::Cell;
use std::collections::VecDeque;
use std::time::Instant;

use camcraft_geom::arc::turn;
use camcraft_geom::contour::{TICK, simplify};
use camcraft_geom::mesh::distance_to_segment;
use camcraft_geom::timer::Clock;

use super::clock;
use super::steer::{Sight, Tried, choose, inside_by};
use super::stock::LevelStock;
use super::way::Lattice;
use super::*;

/// A pass as it was cut: its points, and point by point what was read of the
/// move to each, the chip ahead of the tool where fed from the cut and the
/// width the move takes along itself.
type Read = (Vec<DVec2>, Vec<Option<f64>>, Vec<Option<f64>>);

// The numbers a level's clearing works with. Where no reason is given, the
// value was set by trial when it was written, and none is recorded.

/// How many steps of the lattice a way round is looked for on the tool's
/// radius is across ([`Lattice::way`]): a way the tool's middle has
/// less room than a step and a half across is not found, and the link lifts.
const WAY_STEPS: f64 = 6.0;

/// How far apart, in tool radii, the points are that a line a pass may start
/// along is asked at: no stretch of stock worth a pass is shorter.
const ASKED_RADII: f64 = 0.25;

/// A place is moved up to the stock ([`placed`]) in no more goes than this:
/// straight at it, one does; at a slant, each leaves one less the slant's
/// cosine of what there was, under a third at half a right angle.
const PLACED_MOVES: usize = 8;

/// How many of a ring's first points are looked at for one off the
/// material, to start the ring from where no stretch along it is split.
const OFF_CORNERS: usize = 64;

/// A step turned more than this, in radians, halves the next, down to the
/// shortest; one turned less than [`STRAIGHT`] lengthens it: short steps
/// where it turns, long where it runs straight.
const TURNING: f64 = 0.3;

/// A step turned less than this, in radians, is going straight.
const STRAIGHT: f64 = 0.1;

/// What the step after a turning one is, as a share of it.
const SHORTER: f64 = 0.5;

/// What the step after a straight one is, as a share of it, up to the
/// longest.
const LONGER: f64 = 1.5;

/// A level being cleared.
pub(super) struct Clearing<'a> {
    p: &'a LevelParams,
    /// The level's height.
    z: f64,
    /// The top the material at it stands to, where a ramp down into it
    /// starts.
    top: f64,
    allowed: &'a Region,
    /// A little inside where the tool may be, off its edges: where the edge
    /// of the free region is material's, not a wall's.
    inner: Region,
    /// Where the tool may be, three of the clipper's ticks in from its edge:
    /// what a way is cut to, so that every point of it is where the tool may
    /// be. A point of a cut goes through three roundings to the nearest tick,
    /// each moving it up to half a tick's diagonal, 0.71 of a tick: the room's
    /// edge as it is given to the clipper, that edge moved in, and the cut
    /// itself: 2.12 ticks at the most. (What a round corner's chords fall
    /// short by, [`Region::offset`] adds.) Rounded outward, a way's end would
    /// be where no link may start or end.
    within: Region,
    /// Where the tool may be, indexed: what every step is held inside,
    /// exactly.
    allowed_index: Indexed,
    /// The stock still standing, exactly: cut as each step is taken, and
    /// asked which arcs of the tool's edge stand in it.
    stock: LevelStock,
    /// Fed from the cut, the stock as it may stand, exactly: the stock as
    /// the level began, less only the moves the path is sure to keep, each
    /// pass and the way down to it, not the ways it stays down by, which a
    /// pass cut out of the order it was found in is lifted to instead, nor
    /// the steps a pass took and gave up (decision 0070). What a move is
    /// vouched in air against ([`Clearing::vouched`]). None where it is not
    /// fed from the cut, or what stands as the level starts is not known so
    /// (rest machining).
    sure: Option<LevelStock>,
    /// The lines a pass may start along ([`Curve`]): where the tool stood
    /// clear of the stock as the level began, and every line it has run
    /// along since.
    curves: Vec<Curve>,
    /// The lattice a way round to a start is looked for over, made when one
    /// is first asked for.
    ways: Option<Lattice>,
    passes: Vec<Pass>,
    helixes: Vec<(DVec2, f64)>,
    /// The starts of passes that cut nothing.
    dead: Vec<Dead>,
    /// A point in each piece narrower than the tool with no way in from the
    /// side that no way along took anything of: left, as it stands.
    untaken: Vec<DVec2>,
    steps: usize,
    left: f64,
    no_room: u64,
    /// Whether closed areas were left, as it is not to machine cavities.
    cavities: bool,
    overloads: u64,
    /// Closed areas first cut a slot along their middle.
    slots: u64,
    /// How much stock has been taken out since it was last asked
    /// ([`Clearing::taken`]), in square millimetres.
    taken: f64,
    /// Whether the last pass ended turning round on the spot.
    orbited: bool,
    /// Where the passes that ended so started.
    orbits: Vec<DVec2>,
    /// How often each guard, cap and fallback changed the path, counted as
    /// it is hit, through `&self` too (decision 0066).
    guards: Cell<Guards>,
    /// What the level left that the tool could reach, and why.
    leftover: Option<Leftover>,
    /// Where there was no room to go down, the room the tool's centre had:
    /// its area, widest width and middle line's length.
    no_room_room: (f64, f64, f64),
    /// What its kinds of work took, timed as it goes, through `&self` too,
    /// and given to the run's meters as the level ends (decision 0126).
    clocks: Cell<Clocks>,
}

/// A line the tool's middle can stand anywhere along clear of the stock,
/// gone a way that has stock it may touch on one side: the edge of where it
/// stood clear as the level began, or a line it has run along since, which
/// cut what was within its radius. A pass may start where the stock first
/// touches it, heading along it: its points are the path's own, or the exact
/// regions', never a cell's.
///
/// One that closes on itself has no first point: stock that touches it all
/// round begins nowhere, and a pass may start along it nearest where the tool
/// is; stock that does not begins past a place found clear, and it is a line
/// from there on.
#[derive(Debug, Clone)]
struct Curve {
    points: Vec<DVec2>,
    /// The side of the way it goes that the stock would be on.
    side: Side,
    /// The first point not yet found clear of the stock on that side: stock
    /// only ever goes, so those before it stay clear, but where moves are put
    /// back ([`Curve::ask_again`]).
    next: usize,
    /// How far off the stock its points may stand from where the tool just
    /// touches it, each placed there before it is asked ([`placed`]): nought
    /// for a line the tool ran along, which is exact.
    loose: f64,
    /// Whether it closes on itself and no place along it has been found clear
    /// of the stock yet.
    ring: bool,
    /// What each point was last found to be, until the stock by it changes
    /// ([`Curve::forget`]): nothing once it is asked to its end.
    kept: Vec<Cell<Found>>,
    /// The box its points are in.
    lo: DVec2,
    hi: DVec2,
}

/// What the stock was found to be where the tool stands at a point of a line.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Found {
    /// Not asked, or the stock by it has changed since.
    Unasked,
    /// There is no place there to touch stock from.
    Nowhere,
    /// Stock touches the tool at this place, and a pass from there goes this
    /// way.
    Touching(DVec2, DVec2),
    /// None touches it here to go along, and whether any is by it was not
    /// asked.
    Not(DVec2),
    /// None touches it here to go along, but some is by it.
    By,
    /// It stands clear of all stock.
    Clear,
}

impl Curve {
    /// The line through `points`, none asked yet.
    fn new(points: Vec<DVec2>, side: Side, loose: f64) -> Self {
        let ring = points.len() > 2 && points.first() == points.last();
        let far = DVec2::splat(f64::INFINITY);
        Self {
            kept: vec![Cell::new(Found::Unasked); points.len()],
            lo: points.iter().copied().fold(far, DVec2::min),
            hi: points.iter().copied().fold(-far, DVec2::max),
            points,
            side,
            next: 0,
            loose,
            ring,
        }
    }

    /// Of a ring, start it at its point `clear`, where the stock does not
    /// touch it, for good, as stock only ever goes; where it touches all
    /// round, at the point nearest `from`, for this once.
    fn open(&mut self, clear: Option<usize>, from: Option<DVec2>) {
        let nearest = || {
            let from = from?;
            (0..self.points.len()).min_by(|&a, &b| {
                let d = |k: usize| self.points.get(k).map_or(f64::MAX, |p| p.distance(from));
                d(a).total_cmp(&d(b))
            })
        };
        let first = clear.or_else(nearest).unwrap_or(0);
        // The point it closes on is there twice.
        self.points.pop();
        let around = self.points.len().max(1);
        self.points.rotate_left(first % around);
        self.points.extend(self.points.first().copied());
        // Every point goes on to the same next, but the last, which goes as it
        // is come to.
        self.kept.pop();
        self.kept.rotate_left(first % around);
        self.kept.push(Cell::new(Found::Unasked));
        self.next = 0;
        self.ring = clear.is_none();
    }

    /// Ask it all again, as if never asked: stock is back where it was found
    /// gone.
    fn ask_again(&mut self) {
        self.next = 0;
        self.ring = self.points.len() > 2 && self.points.first() == self.points.last();
        self.kept = vec![Cell::new(Found::Unasked); self.points.len()];
    }

    /// Whether it was asked to its end, and has no start left on it.
    fn done(&self) -> bool {
        self.next >= self.points.len()
    }

    /// Forget what was found at its points that `moves`, each a tool of a
    /// radius from one place to another, may have changed: those from which it
    /// took stock within `reach`. Not at one clear of all stock, as stock only
    /// ever goes, if it is a place and not to be found by the stock.
    fn forget(&self, moves: &[(DVec2, DVec2, f64)], (lo, hi): (DVec2, DVec2), reach: f64) {
        // A point the stock places is moved by as much as the line is loose, and
        // looks for stock twice as far.
        let reach = reach + 3.0 * self.loose;
        let far = DVec2::splat(reach);
        if (self.hi + far).cmplt(lo).any() || (self.lo - far).cmpgt(hi).any() {
            return;
        }
        for (p, kept) in self.points.iter().zip(&self.kept) {
            if kept.get() == Found::Unasked || (kept.get() == Found::Clear && self.loose <= 0.0) {
                continue;
            }
            if moves.iter().any(|&(a, b, r)| {
                let way = b - a;
                let t = (*p - a).dot(way) / way.length_squared().max(f64::MIN_POSITIVE);
                p.distance(a + way * t.clamp(0.0, 1.0)) <= r + reach
            }) {
                kept.set(Found::Unasked);
            }
        }
    }

    /// Which way the line goes at point `k`: on to the next, or for the
    /// last as it came from the one before.
    fn heading(&self, k: usize) -> Option<DVec2> {
        let at = *self.points.get(k)?;
        match self.points.get(k + 1) {
            Some(&next) => (next - at).try_normalize(),
            None => (at - *self.points.get(k.checked_sub(1)?)?).try_normalize(),
        }
    }
}

/// How long the step after one `step` long that turned by `turn` is: short
/// steps where it turns, long where it runs straight.
fn step_after(step: f64, turn: f64, p: &LevelParams) -> f64 {
    if turn.abs() > TURNING {
        (step * SHORTER).max(p.shortest)
    } else if turn.abs() < STRAIGHT {
        (step * LONGER).min(p.longest)
    } else {
        step
    }
}

/// Where a tool `radius` in radius just touches `stock`, on its edge to
/// within `near`, moved from `q` along `toward`, a unit vector, or back from
/// it: never further than `reach`, and `None` where it touches none so near.
/// It goes each time by as much as the stock then stands off its edge, so it
/// comes up to the stock and does not go past.
fn placed(
    stock: &LevelStock,
    q: DVec2,
    toward: DVec2,
    radius: f64,
    (near, reach): (f64, f64),
) -> Option<DVec2> {
    let mut gone = 0.0;
    for _ in 0..PLACED_MOVES {
        let p = q + toward * gone;
        let off = stock.nearest(p, p, radius + 2.0 * reach, 0.0) - radius;
        if off.abs() <= near {
            return Some(p);
        }
        gone += off;
        if gone.abs() > reach {
            return None;
        }
    }
    None
}

/// `line` with points put in so none is further than `apart` from the next.
fn asked_along(line: &[DVec2], apart: f64) -> Vec<DVec2> {
    let mut out = Vec::with_capacity(line.len());
    for (k, &p) in line.iter().enumerate() {
        if let Some(&last) = k.checked_sub(1).and_then(|k| line.get(k)) {
            // No line is so long as to ask for more than a million.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let n = (last.distance(p) / apart.max(1e-9)).ceil().clamp(1.0, 1e6) as usize;
            for i in 1..n {
                #[allow(clippy::cast_precision_loss)]
                out.push(last.lerp(p, i as f64 / n as f64));
            }
        }
        out.push(p);
    }
    out
}

/// What a level looks like as regions, between passes.
struct Situation {
    /// Material still worth a pass.
    remaining: Region,
    /// Where the tool stands clear of it.
    free: Region,
}

/// Where a pass starts, which way it heads, and the side of it its material
/// is on.
#[derive(Debug, Clone, PartialEq)]
struct Start {
    at: DVec2,
    heading: DVec2,
    side: Side,
    /// The line it was found on ([`Curve`]), from there back to where that
    /// begins: what the tool can come to it along. Empty where it was found on
    /// none.
    back: Vec<DVec2>,
}

/// How material with no way in from the side is gone into: where the first
/// pass after starts, and how it is arrived at.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    start: Start,
    arrive: Arrive,
}

/// What was done where what is left has no way in from the side
/// ([`Clearing::inward`]).
enum Inward {
    /// Passes were cut there, the last ending where the tool now is.
    Cut(Option<DVec2>),
    /// It was gone into, and a pass starts as the entry says.
    Entered(Entry),
    /// There is no room to go down into it.
    NoRoom,
    /// It is left: narrower than the tool and taken by no way along it, or,
    /// not to machine cavities, a closed area; as said.
    Left(LeftWhy),
}

impl<'a> Clearing<'a> {
    /// Clear level `z`, where the tool's centre may be `allowed` and the
    /// material `uncut`, held to `p`, starting nearest `from` where it is
    /// known, and coming to it as `approach` allows ([`Arrive::Rise`]).
    pub(super) fn cut_level(
        (z, top): (f64, f64),
        allowed: &Region,
        (sure, stock): (Option<LevelStock>, LevelStock),
        p: &LevelParams,
        from: Option<DVec2>,
        approach: Approach,
    ) -> Result<LevelCut, StrategyError> {
        let began = Instant::now();
        let mut c = Clearing::new(z, allowed, stock, p)?;
        c.sure = sure.filter(|_| p.feed_from_cut);
        c.top = top;
        c.clocked(|c| &mut c.setup, began);
        c.run(from, approach)?;
        p.meters.add(c.clocks.get());
        Ok(LevelCut {
            z,
            passes: c.passes,
            helixes: c.helixes,
            left: c.left,
            no_room: c.no_room,
            cavities: c.cavities,
            overloads: c.overloads,
            slots: c.slots,
            guards: c.guards.get(),
            leftover: c.leftover,
        })
    }

    /// One call of the kind of work `which` picks, begun at `began` and
    /// ending now, timed.
    fn clocked(&self, which: impl FnOnce(&mut Clocks) -> &mut Clock, began: Instant) {
        let mut c = self.clocks.get();
        which(&mut c).since(began);
        self.clocks.set(c);
    }

    /// `work`, one call of the kind of work `which` picks, timed.
    fn timed<R>(
        &mut self,
        which: impl FnOnce(&mut Clocks) -> &mut Clock,
        work: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let began = Instant::now();
        let r = work(self);
        self.clocked(which, began);
        r
    }

    /// Count what `f` counts in the level's guards.
    fn count(&self, f: impl FnOnce(&mut Guards)) {
        let mut g = self.guards.get();
        f(&mut g);
        self.guards.set(g);
    }

    /// `guard` hit `n` times at this level, the first of them at `at` where
    /// that is known.
    fn hit(&self, guard: Guard, n: u64, at: Option<DVec2>) {
        let z = self.z;
        self.count(|g| g.hit(guard, n, at.map(|p| p.extend(z))));
    }

    fn new(
        z: f64,
        allowed: &'a Region,
        stock: LevelStock,
        p: &'a LevelParams,
    ) -> Result<Self, StrategyError> {
        Ok(Self {
            p,
            z,
            top: z,
            allowed,
            inner: allowed.offset(-2.0 * p.sliver, p.coarse),
            within: allowed.offset(-3.0 * TICK, TICK),
            allowed_index: Indexed::of(allowed),
            stock,
            sure: None,
            curves: Vec::new(),
            ways: None,
            passes: Vec::new(),
            helixes: Vec::new(),
            dead: Vec::new(),
            untaken: Vec::new(),
            steps: 0,
            left: 0.0,
            no_room: 0,
            cavities: false,
            overloads: 0,
            slots: 0,
            taken: 0.0,
            orbited: false,
            orbits: Vec::new(),
            guards: Cell::new(Guards::default()),
            leftover: None,
            no_room_room: (0.0, 0.0, 0.0),
            clocks: Cell::new(Clocks::default()),
        })
    }

    /// The first lines a pass of the level may start along: the edges of where
    /// the tool stands clear of the stock as the level stands, where they
    /// touch it. The tool is at `from`, where that is known.
    fn open(&mut self, from: Option<DVec2>) -> Result<Situation, StrategyError> {
        let s = self.situation_everywhere()?;
        let runs = self.runs(&s, from)?;
        let (main, both) = (self.p.side, self.p.both_ways);
        let apart = ASKED_RADII * self.p.radius;
        // The regions are drawn from the stock to within `trace`, then
        // shrunk, simplified and grown, each to within `coarse`, and a corner
        // of the stock stands out from what it is shrunk and grown back to by
        // less than the sliver.
        let loose = self.p.trace + 3.0 * self.p.coarse + self.p.sliver;
        for run in runs {
            // Free is on a ring's left, so the stock is on the right
            // going its way, and on the left going back.
            let fore = asked_along(&run, apart);
            let mut back = fore.clone();
            back.reverse();
            if main == Side::Right || both {
                self.curves.push(Curve::new(fore, Side::Right, loose));
            }
            if main == Side::Left || both {
                self.curves.push(Curve::new(back, Side::Left, loose));
            }
        }
        Ok(s)
    }

    /// Clear the level, its first pass starting nearest `from`, where the
    /// tool is when it comes to it, if that is known. A pass the tool cannot
    /// come to staying down from the last may rise to it from one of the
    /// `approach`'s arrivals, where passes of the levels below in the slab
    /// ended: each once, the nearest it can. Cut by area, the level's passes
    /// in an area other than the one the tool is in are cut after it has left
    /// that area's levels below, so the level comes to the area nearest where
    /// its own last pass below ended, rather than nearest where the tool is
    /// in this one.
    fn run(&mut self, from: Option<DVec2>, approach: Approach) -> Result<(), StrategyError> {
        let Approach {
            mut arrivals,
            areas,
            level,
        } = approach;
        let mut at: Option<DVec2> = None;
        let mut futile = 0;
        let mut rounds = 0;
        // Why the level ended, where it did not end with nothing left.
        let mut ended: Option<LeftWhy> = None;
        let mut ended_at: Option<DVec2> = None;
        // The level as it stands before anything is cut, as regions.
        let mut whole = Some(self.open(from)?);
        loop {
            // The regions drawn before anything was cut serve the first
            // round only.
            if rounds > 0 {
                whole = None;
            }
            if rounds == MAX_PASSES {
                self.hit(Guard::PassCap, 1, at.or(from));
                ended = Some(LeftWhy::Bound);
                ended_at = at.or(from);
                break;
            }
            rounds += 1;
            self.p.watch.check()?;
            if self.steps >= MAX_STEPS {
                self.hit(Guard::StepCap, 1, at.or(from));
                ended = Some(LeftWhy::Bound);
                ended_at = at.or(from);
                break;
            }
            if futile >= MAX_FUTILE {
                self.hit(Guard::FutileEnds, 1, at.or(from));
                ended = Some(LeftWhy::Bound);
                ended_at = at.or(from);
                break;
            }
            // The nearest place a line the tool has stood clear along first
            // touches stock, read from the bits.
            let found = self.timed(
                |c| &mut c.starts,
                |c| {
                    let found = c.next_start(at.or(from), &|_| true);
                    c.start_in_area(areas.as_deref(), &arrivals, at.or(from), found.as_ref())
                        .or(found)
                },
            );
            // Where it was found, for a pass from where it is moved to that
            // cuts nothing.
            let found_at = found
                .as_ref()
                .map(|start| Dead::new(start.at, start.heading, start.side));
            let (start, arrive, entered) = match found {
                Some(found) => {
                    let Some(start) = self.timed(|c| &mut c.starts, |c| c.comes_to(&found)) else {
                        futile += 1;
                        self.dead
                            .push(Dead::new(found.at, found.heading, found.side));
                        self.hit(Guard::EmptyPasses, 1, Some(found.at));
                        continue;
                    };
                    let arrive =
                        self.arrival(at, &start, &mut arrivals, areas.as_deref(), level)?;
                    (start, arrive, false)
                }
                None => {
                    // No line touches stock: nothing is left, or what is left
                    // has no way in from the side. The level as regions says
                    // which, and may still see a start the lines did not.
                    let s = match whole.take() {
                        Some(s) => s,
                        None => self.situation_everywhere()?,
                    };
                    if s.remaining.is_empty() {
                        break;
                    }
                    let by_regions = self.timed(
                        |c| &mut c.everywhere,
                        |c| c.start_by_regions(&s, at.or(from)),
                    )?;
                    match by_regions {
                        Some(start) => {
                            self.hit(Guard::StartEverywhere, 1, Some(start.at));
                            let arrive =
                                self.arrival(at, &start, &mut arrivals, areas.as_deref(), level)?;
                            (start, arrive, false)
                        }
                        None => match self.inward(&s, at.or(from))? {
                            Inward::Cut(end) => {
                                futile = 0;
                                at = end;
                                continue;
                            }
                            Inward::Entered(Entry { start, arrive }) => (start, arrive, true),
                            Inward::NoRoom => {
                                self.no_room += 1;
                                ended = Some(LeftWhy::NoRoom);
                                break;
                            }
                            Inward::Left(why) => {
                                ended = Some(why);
                                break;
                            }
                        },
                    }
                }
            };
            // Where it is lifted to, or may be, the way down is found on the
            // stock as it stands now.
            let mut down = None;
            if matches!(arrive, Arrive::Link | Arrive::Rise { .. }) {
                down = self.come_down(start.at, start.side.away(start.heading));
                if down.is_none() {
                    futile += 1;
                    self.dead
                        .push(Dead::new(start.at, start.heading, start.side));
                    self.dead.extend(found_at);
                    self.hit(Guard::NoWayDown, 1, Some(start.at));
                    continue;
                }
            }
            let Start {
                at: first,
                heading,
                side,
                ..
            } = start;
            let arrive_air = if self.p.feed_from_cut {
                self.vouched(&arrive, at, first)?
            } else {
                Vec::new()
            };
            let way = way_there(&arrive, at, down, first);
            let (points, leads, widths) = self.timed(
                |c| &mut c.passes,
                |c| c.pass(&way, first, heading, side, entered),
            )?;
            // Trial: each start told, with what the pass from it came to.
            if clock::told_starts() {
                let length: f64 = points
                    .iter()
                    .zip(points.iter().skip(1))
                    .map(|(a, b)| a.distance(*b))
                    .sum();
                eprintln!(
                    "start z {:.3} at {:.3} {:.3} heading {:.3} {:.3} side {:?} entered {} from {:?}: {} points, {:.2} mm, ends {:?}",
                    self.z,
                    first.x,
                    first.y,
                    heading.x,
                    heading.y,
                    side,
                    entered,
                    at.map(|a| ((a.x * 1e3).round() / 1e3, (a.y * 1e3).round() / 1e3)),
                    points.len(),
                    length,
                    points
                        .last()
                        .map(|a| ((a.x * 1e3).round() / 1e3, (a.y * 1e3).round() / 1e3)),
                );
            }
            if points.len() < 2 {
                futile += 1;
                self.dead.push(Dead::new(first, heading, side));
                self.dead.extend(found_at);
                self.hit(Guard::EmptyPasses, 1, Some(first));
                self.hit(Guard::EmptyEntries, u64::from(entered), Some(first));
                if entered {
                    // The helix took what was left here, and is cut alone, with
                    // the way to it.
                    self.cut_way(&way);
                    at = self.keep(Pass::unread(arrive, vec![first], side));
                }
                continue;
            }
            futile = 0;
            let up = self.go_up(&points, side);
            at = self.keep(Pass {
                down,
                up,
                arrive,
                points,
                side,
                leads,
                widths,
                arrive_air,
            });
            if self.orbited {
                at = self.after_orbit(first, (heading, side), at)?;
            }
        }
        let ending = Instant::now();
        // What is left worth a pass, as a situation would have it: how much,
        // how wide at its widest, where, and why it was left. A piece no
        // thicker than the stock to leave on the part's sides is the finish's
        // to take, and is told apart.
        let left = self.stock()?.offset(-self.p.sliver, self.p.coarse);
        let (mut widest, mut within): (Option<(DVec2, f64)>, (u64, f64)) = (None, (0, 0.0));
        self.left = 0.0;
        for piece in left.pieces() {
            let Some((at, depth)) = piece.deepest_point(self.p.coarse) else {
                continue;
            };
            let width = 2.0 * (depth + self.p.sliver);
            if width <= self.p.radial_stock {
                within = (within.0 + 1, within.1 + piece.area());
                continue;
            }
            self.left += piece.area();
            if widest.is_none_or(|(_, w)| width > w) {
                widest = Some((at, width));
            }
        }
        if self.left > 0.0 || within.0 > 0 || ended == Some(LeftWhy::Bound) {
            let (at, width) = widest.unwrap_or((ended_at.unwrap_or_default(), 0.0));
            self.leftover = Some(Leftover {
                z: self.z,
                area: self.left,
                volume: 0.0,
                width,
                at,
                why: ended.unwrap_or(LeftWhy::Ended),
                room: if ended == Some(LeftWhy::NoRoom) {
                    self.no_room_room
                } else {
                    (0.0, 0.0, 0.0)
                },
                within,
            });
        }
        self.stand_off();
        self.clocked(|c| &mut c.ending, ending);
        Ok(())
    }

    /// What to do where what is left has no way in from the side, the tool
    /// `near` it, where that is known: each piece, nearest first. One
    /// narrower than the tool ([`Clearing::holds_the_tool`]), as a strip a
    /// pass left beside it or a crumb where a pass went round on the spot, is
    /// taken from outside in, along it, or else left: never gone down into, as
    /// no closed area not yet gone into is so narrow, and a helix or ramp into
    /// it would cut almost nothing. One as wide is gone down into, unless it is
    /// not to machine cavities: with slot clearing along a slot down the
    /// area's middle, which round a band is the passes' way in itself; else
    /// down a helix, or a ramp.
    fn inward(&mut self, s: &Situation, near: Option<DVec2>) -> Result<Inward, StrategyError> {
        let (wide, narrow): (Vec<Region>, Vec<Region>) = nearest_pieces(&s.remaining, near)
            .into_iter()
            .partition(|piece| self.holds_the_tool(piece));
        // Those nearer than the nearest as wide as the tool first.
        let first_wide = wide.first().map(|w| depth_from(w, near));
        for piece in narrow {
            if first_wide.is_some_and(|w| depth_from(&piece, near) < w) {
                break;
            }
            if self.untaken.iter().any(|&u| piece.contains(u)) {
                continue;
            }
            let Some((at, _)) = piece.deepest_point(self.p.coarse) else {
                continue;
            };
            let along = self.take_small(at, near, self.p.side)?;
            if along.is_empty() {
                self.hit(Guard::NarrowLeft, 1, Some(at));
                self.untaken.push(at);
                continue;
            }
            let mut end = None;
            for pass in along {
                end = self.keep(pass);
            }
            return Ok(Inward::Cut(end));
        }
        if wide.is_empty() {
            return Ok(Inward::Left(LeftWhy::NoWayAlong));
        }
        // A closed area: left where it is not to go down into one.
        if !self.p.machine_cavities {
            self.cavities = true;
            return Ok(Inward::Left(LeftWhy::Cavities));
        }
        let wide = Region::union_all(&wide)?;
        // With slot clearing, a slot ramped down along the area's middle
        // line, the whole of it, is the way in, and the first pass starts
        // where it ends, as one does where a helix ends: the slot is the
        // tool's width, so there is nowhere in it clear of the material to
        // start from.
        let slot = if self.p.slot_clearing {
            self.middle_slot(self.allowed, &wide, near)?
        } else {
            None
        };
        if slot.is_some() {
            self.slots += 1;
        } else if self.p.slot_clearing {
            self.hit(Guard::SlotRefused, 1, near);
        }
        // Round a band it has no end to go on round: the passes start from
        // its sides, where the material's edges begin.
        let round =
            |e: &&Entry| matches!(&e.arrive, Arrive::Ramp { way, slot: true } if closes(way));
        if let Some(Entry { start, arrive }) = slot.as_ref().filter(round).cloned() {
            return Ok(Inward::Cut(self.keep(Pass::unread(
                arrive,
                vec![start.at],
                start.side,
            ))));
        }
        let entry = match slot {
            Some(slot) => Some(slot),
            None => self.timed(|c| &mut c.entries, |c| c.enter(c.allowed, &wide))?,
        };
        Ok(entry.map_or(Inward::NoRoom, Inward::Entered))
    }

    /// Whether `piece`, of what is left worth a pass, holds a disc the tool's
    /// size, less what that is shrunk by ([`Clearing::situation`]) and the
    /// precision its depth is found to. The material of a closed area not yet
    /// gone into does: it reaches the tool's radius past every place the tool
    /// may be in it. Narrower, it is what passes left beside where they went,
    /// or material only the edge of the tool's reach crosses, which the tool
    /// can come at from where it may be.
    fn holds_the_tool(&self, piece: &Region) -> bool {
        let shrunk = self.p.sliver + self.p.coarse;
        piece
            .deepest_point(self.p.coarse)
            .is_some_and(|(_, depth)| depth >= self.p.radius - shrunk - self.p.coarse)
    }

    /// After a pass from `first` along `heading`, with its material on `side`, went round on
    /// the spot, the tool at `at`: where the tool is then. Started here again,
    /// a pass may go on from what this one left; one that goes round on the
    /// spot from here a second time is not started here again. What it
    /// turned round on, if narrower than the tool, is taken from outside in.
    fn after_orbit(
        &mut self,
        first: DVec2,
        (heading, side): (DVec2, Side),
        at: Option<DVec2>,
    ) -> Result<Option<DVec2>, StrategyError> {
        let near = |p: &DVec2| p.distance(first) < self.p.shortest;
        if self.orbits.iter().any(near) {
            self.hit(Guard::OrbitsAgain, 1, Some(first));
            self.dead.push(Dead::new(first, heading, side));
        }
        self.orbits.push(first);
        let mut at = at;
        if let Some(end) = at {
            for pass in self.take_small(end, Some(end), side)? {
                self.hit(Guard::OrbitTakes, 1, Some(end));
                at = self.keep(pass);
            }
        }
        Ok(at)
    }

    /// Keep `pass` as the level's next, and say where it ended.
    fn keep(&mut self, pass: Pass) -> Option<DVec2> {
        let end = pass.points.last().copied();
        if let Arrive::Ramp { way, .. } = &pass.arrive {
            self.offer(&way.clone());
        }
        self.offer(&pass.points.clone());
        self.passes.push(pass);
        end
    }

    /// Offer `line`, which the tool ran along, as one a pass may start along
    /// ([`Curve`]): each way it goes, with stock on the side it cuts on, and
    /// cutting both ways on the other too.
    fn offer(&mut self, line: &[DVec2]) {
        if line.len() < 2 {
            return;
        }
        let fore = asked_along(line, ASKED_RADII * self.p.radius);
        let mut back = fore.clone();
        back.reverse();
        let main = self.p.side;
        for side in std::iter::once(main).chain(self.p.both_ways.then(|| main.opposite())) {
            for points in [fore.clone(), back.clone()] {
                self.curves.push(Curve::new(points, side, 0.0));
            }
        }
    }

    /// Where the next pass starts, which way, and with the stock on which
    /// side: the nearest to `from`, among the lines the tool can stand clear
    /// along ([`Curve`]), of the places where a stretch of stock worth a pass
    /// on its side begins to touch each, heading along the stock's edge there
    /// ([`LevelStock::touching`]); only where `only` says. A point of a line
    /// the regions gave is moved up to the stock before it is asked
    /// ([`placed`]). Each line is asked point by point from where it was last
    /// found touching to its end, and what was found at a point is kept until a move
    /// takes stock within what it was asked of. `None` where no line touches any.
    ///
    /// Beginnings, not just anywhere along an edge: a pass started part way
    /// along runs into whatever ends the edge behind it, a wall or the part,
    /// and has nowhere to go.
    fn next_start(&mut self, from: Option<DVec2>, only: &dyn Fn(DVec2) -> bool) -> Option<Start> {
        let from = from.or_else(|| self.allowed.bounds().map(|b| b.0));
        // Stock worth a pass: thicker than twice the sliver, so standing
        // both one sliver and three outside the tool's edge, over at least
        // as much of its length.
        let thin = self.p.sliver;
        let (reach, least) = ((thin, 3.0 * thin), 2.0 * thin);
        let (radius, target) = (self.p.radius, self.p.target);
        let step = self.p.shortest;
        let dead = &self.dead;
        let (near, allowed) = (self.p.arc, self.allowed);
        // What the moves since the lines were last asked may have changed there:
        // all a point asks of the stock is within so far of it, a little over for
        // the rounding.
        let within = radius + 2.0 * reach.1;
        if let Some((lo, hi, moves)) = self.stock.new_moves() {
            for curve in self
                .curves
                .iter()
                .filter(|c| !c.done() && !moves.is_empty())
            {
                curve.forget(&moves, (lo, hi), within);
            }
        } else {
            self.curves.iter_mut().for_each(Curve::ask_again);
        }
        let stock = &self.stock;
        let mut best: Option<(f64, Start)> = None;
        // The nearest start passed over as a dead one's, to count where it
        // changed the answer: it changes nothing found.
        let mut nearest_dead: Option<(f64, DVec2)> = None;
        // Where the tool touches a line at its point `k`, and which way a pass
        // goes from there, where stock touches it.
        let ask = |curve: &Curve, k: usize| {
            let q = *curve.points.get(k)?;
            let heading = curve.heading(k);
            // A line of the regions says only where a place may be: the
            // place is where the tool touches the stock itself.
            let q = match heading {
                Some(t) if curve.loose > 0.0 => {
                    let toward = -curve.side.away(t);
                    placed(stock, q, toward, radius, (near, curve.loose))
                        .filter(|p| allowed.contains(*p))?
                }
                _ => q,
            };
            // The way a pass goes from here: along the edge of the
            // stock that touches the tool, the stock on its side, with
            // as much of what touches ahead of it as a cut at the load
            // has in it; and the line's way more than back along it,
            // so the first place found along a line is where a stretch
            // of stock begins, not where it ends.
            let touching = heading.and_then(|t| {
                stock
                    .touching(q, radius, reach, least)
                    .into_iter()
                    .filter_map(|(start, sweep)| {
                        let h = match curve.side {
                            Side::Right => {
                                DVec2::from_angle(start + (sweep - target).max(0.0)).perp()
                            }
                            Side::Left => -DVec2::from_angle(start + sweep.min(target)).perp(),
                        };
                        let along = h.dot(t);
                        (along > 0.0).then_some((along, h))
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, h)| h)
            });
            Some((q, touching))
        };
        // It is kept until a move changes the stock it was asked of.
        let kept = |curve: &Curve, k: usize| curve.kept.get(k).map_or(Found::Unasked, Cell::get);
        let keep = |curve: &Curve, k: usize, found: Found| {
            if let Some(kept) = curve.kept.get(k) {
                kept.set(found);
            }
        };
        let touching = |curve: &Curve, k: usize| {
            if kept(curve, k) == Found::Unasked {
                keep(
                    curve,
                    k,
                    match ask(curve, k) {
                        None => Found::Nowhere,
                        Some((q, None)) => Found::Not(q),
                        Some((q, Some(t))) => Found::Touching(q, t),
                    },
                );
            }
            match kept(curve, k) {
                Found::Touching(q, t) => Some((q, t)),
                _ => None,
            }
        };
        // Clear is with no stock thicker than a film by it: a corner of the
        // stock, which the tool goes round touching a point, has too little of
        // it near the tool's edge to head along, and is no place where the
        // stock ends.
        let far = radius + reach.1;
        let clear_of = |curve: &Curve, k: usize| {
            if touching(curve, k).is_some() {
                return false;
            }
            if let Found::Not(q) = kept(curve, k) {
                let off = stock.arcs(q, far, None).angle() * radius < least;
                keep(curve, k, if off { Found::Clear } else { Found::By });
            }
            kept(curve, k) != Found::By
        };
        for curve in self.curves.iter_mut().filter(|c| !c.done()) {
            if curve.ring {
                let clear = (0..curve.points.len()).find(|&k| clear_of(curve, k));
                curve.open(clear, from);
            }
            let mut found = None;
            while curve.next < curve.points.len() {
                match touching(curve, curve.next) {
                    Some((q, t)) if dead.iter().any(|d| d.is(q, t, curve.side, radius, step)) => {
                        let d = from.map_or(0.0, |f| f.distance(q));
                        if nearest_dead.is_none_or(|n| d < n.0) {
                            nearest_dead = Some((d, q));
                        }
                    }
                    Some(start) => {
                        found = Some(start);
                        break;
                    }
                    None => {}
                }
                curve.next += 1;
            }
            let Some((q, t)) = found else {
                // Asked to its end, it is not asked again but from the start
                // ([`Curve::ask_again`]).
                curve.kept = Vec::new();
                continue;
            };
            // Where the line first touches stock, and past each place it is
            // then clear, where the next stretch begins: with the first point
            // the tool has stood clear at before it, and its own.
            let mut begins = vec![(q, t, 0, curve.next)];
            let mut clear = None;
            for k in curve.next + 1..curve.points.len() {
                match touching(curve, k) {
                    Some((q, t)) => {
                        let Some(since) = clear.take() else {
                            continue;
                        };
                        if dead.iter().any(|d| d.is(q, t, curve.side, radius, step)) {
                            let d = from.map_or(0.0, |f| f.distance(q));
                            if nearest_dead.is_none_or(|n| d < n.0) {
                                nearest_dead = Some((d, q));
                            }
                        } else {
                            begins.push((q, t, since, k));
                        }
                    }
                    None if clear.is_none() && !clear_of(curve, k) => {}
                    None => clear = clear.or(Some(k)),
                }
            }
            for (q, t, since, k) in begins {
                let d = from.map_or(0.0, |f| f.distance(q));
                if only(q) && best.as_ref().is_none_or(|b| d < b.0 - 1e-9) {
                    let back = curve.points.get(since..k).unwrap_or(&[]);
                    best = Some((
                        d,
                        Start {
                            at: q,
                            heading: t,
                            side: curve.side,
                            back: back.iter().rev().copied().collect(),
                        },
                    ));
                }
            }
        }
        if let Some((n, p)) = nearest_dead
            && best.as_ref().is_none_or(|b| n < b.0 - 1e-9)
        {
            self.hit(Guard::DeadSkipped, 1, Some(p));
        }
        best.map(|b| b.1)
    }

    /// How the tool comes to `start`, the first way it can: staying down from
    /// where it is, `at`, through what is cleared; cut by area, back
    /// from where the level's last pass in `start`'s area ended
    /// ([`Clearing::back_in_area`]), this level being the slab's `level`th;
    /// rising from where a pass of a level below in the slab ended, the
    /// nearest of `arrivals` it can ([`Clearing::rise`]); otherwise however
    /// the linker sees fit.
    fn arrival(
        &mut self,
        at: Option<DVec2>,
        start: &Start,
        arrivals: &mut Vec<Arrival>,
        areas: Option<&[Indexed]>,
        level: usize,
    ) -> Result<Arrive, StrategyError> {
        if let Some(from) = at
            && let Some(via) = {
                let pass = self.passes.last().map_or_else(Vec::new, been_along);
                self.timed(
                    |c| &mut c.routes,
                    |c| c.stay_route(from, start.at, (&pass, &start.back)),
                )?
            }
        {
            return Ok(Arrive::Stay { via });
        }
        if let Some(back) = self.back_in_area(areas, level, at, start)? {
            return Ok(back);
        }
        if arrivals.is_empty() {
            return Ok(Arrive::Link);
        }
        self.rise(arrivals, start)
    }

    /// What of the way `arrive` stays down by to `first`, the tool at `at`,
    /// the steering's books vouch is in air, leg by leg from where it starts:
    /// the stretch of each, where there is one, along which the tool's whole
    /// circle, grown by how far the steering's books may be out (the swept
    /// region's arc tolerance), meets no material at the level: none of the
    /// material as it may stand ([`Clearing::sure`]), which steps the
    /// path does not keep take nothing out of, and none of the part, which stands beyond where the tool may be, known to the job's
    /// tolerance, so no nearer the edge of that than the tolerance and the
    /// slack. A way starts where a pass left the material
    /// and ends where the next meets it, so its ends are not in air; its
    /// middle may be. Empty for any other arrival, and where the material as
    /// it may stand is not known. Fed from the cut, each such stretch goes at
    /// the machine's fastest (decision 0070).
    fn vouched(
        &mut self,
        arrive: &Arrive,
        at: Option<DVec2>,
        first: DVec2,
    ) -> Result<Vec<AirStretch>, StrategyError> {
        let (from, via) = match (arrive, at) {
            (Arrive::Stay { via }, Some(at)) => (at, via),
            (Arrive::Rise { at, via, .. }, _) => (*at, via),
            _ => return Ok(Vec::new()),
        };
        if self.sure.is_none() {
            return Ok(Vec::new());
        }
        let way: Vec<DVec2> = std::iter::once(from)
            .chain(via.iter().copied())
            .chain(std::iter::once(first))
            .collect();
        let mut out = Vec::with_capacity(way.len().saturating_sub(1));
        for leg in way.windows(2) {
            let &[a, b] = leg else { continue };
            out.push(self.air_along(a, b)?);
        }
        Ok(out)
    }

    /// The stretch of the leg `a`–`b` at the level the books vouch is in air
    /// ([`Clearing::vouched`]), if there is one: from where the tool's grown
    /// circle last meets something on the way from `a` to the middle, to
    /// where it first meets something on the way on to `b`, found by halving
    /// from the middle, which must itself be clear, and the whole stretch
    /// then held to it exactly.
    ///
    /// Such a stretch is fed at up to the machine's fastest, so it is held
    /// off the stock by all that the stock as written may stand nearer it
    /// than the books say, term by term:
    /// - the books, the stock as it may stand (`sure`), hold no
    ///   less than stands but within the level's reach, drawn two ticks
    ///   short at a tick's tolerance: 3e-4 mm. The stock the level starts
    ///   from is the blocks, exact rectangles, or carried stock grown by a
    ///   cell, never less; each kept move is taken out as the exact stadium
    ///   it sweeps, and a helix's last turn as its exact disc, or as legs
    ///   that keep the core it leaves ([`LevelStock::sweep_round`]);
    /// - smoothing, where the passes are smoothed: a pass fitted after it is
    ///   made strays up to the smoothing tolerance from the moves the books
    ///   took out, so stock may stand that far nearer; and the stretch,
    ///   fitted alone (smoothing never joins moves of different feeds), may
    ///   stray as far toward it: twice the smoothing tolerance;
    /// - posting: the pass and the stretch are each rounded as written,
    ///   [`POSTED`] each: twice that.
    ///
    /// Together with the slack the steering's books may be out by, half the
    /// tolerance, the stretch keeps the tool's circle that much clear of the
    /// stock: R + slack + 2 smoothing + 2 [`POSTED`]. Off the part, whose
    /// wall does not move, the room's edge is known to the tolerance, and the
    /// stretch alone strays: the tolerance + slack + smoothing + [`POSTED`].
    fn air_along(&mut self, a: DVec2, b: DVec2) -> Result<AirStretch, StrategyError> {
        // Halvings that find where a leg comes clear: to a millionth of it.
        const HALVINGS: u32 = 20;
        let Some(may) = &self.sure else {
            return Ok(None);
        };
        let slack = self.p.swept_arc;
        let reach = self.p.radius + slack + 2.0 * (self.p.smoothing + POSTED);
        let off_wall = self.p.tolerance + slack + self.p.smoothing + POSTED;
        let clear = |p: DVec2, q: DVec2| {
            may.nearest(p, q, reach, reach) >= reach
                && inside_by(&self.allowed_index, p, q, off_wall)
        };
        let at = |t: f64| a.lerp(b, t);
        if !clear(at(0.5), at(0.5)) {
            return Ok(None);
        }
        // From each end toward the middle: the first place clear.
        let edge = |end: f64| {
            if clear(at(end), at(end)) {
                return end;
            }
            let (mut met, mut free) = (end, 0.5);
            for _ in 0..HALVINGS {
                let t = 0.5 * (met + free);
                if clear(at(t), at(t)) {
                    free = t;
                } else {
                    met = t;
                }
            }
            free
        };
        let (t0, t1) = (edge(0.0), edge(1.0));
        let (p, q) = (at(t0), at(t1));
        Ok((p.distance(q) > 1e-9 && clear(p, q)).then_some([p, q]))
    }

    /// Where to start instead of `found`, the start nearest where the tool
    /// is, `tool`, where that is in another of `areas` than the tool: nearest
    /// where the last pass below in that area ended, among `arrivals`, if
    /// there is a start in it so. `None` to start at `found`.
    fn start_in_area(
        &mut self,
        areas: Option<&[Indexed]>,
        arrivals: &[Arrival],
        tool: Option<DVec2>,
        found: Option<&Start>,
    ) -> Option<Start> {
        let (Some(areas), Some(tool), Some(start)) = (areas, tool, found) else {
            return None;
        };
        let there = piece_at(areas, start.at);
        if piece_at(areas, tool) == there {
            return None;
        }
        let last = arrivals.iter().find(|a| piece_at(areas, a.at) == there)?;
        self.next_start(Some(last.at), &|p| piece_at(areas, p) == there)
    }

    /// Cut by area, the way to `start` from where the level's last pass in
    /// `start`'s area ended, where the tool is in another, `at`: by area, the
    /// passes between, in the other, are cut after, so it comes from that
    /// one, this level being the slab's `level`th. `None` where there is no
    /// such pass, or no way from it staying down.
    fn back_in_area(
        &mut self,
        areas: Option<&[Indexed]>,
        level: usize,
        at: Option<DVec2>,
        start: &Start,
    ) -> Result<Option<Arrive>, StrategyError> {
        let (Some(areas), Some(at)) = (areas, at) else {
            return Ok(None);
        };
        let there = piece_at(areas, start.at);
        if piece_at(areas, at) == there {
            return Ok(None);
        }
        let last = self
            .passes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, p)| area_of(areas, &p.points) == there)
            .and_then(|(k, p)| Some((k, *p.points.last()?, been_along(p))));
        let Some((pass, end, points)) = last else {
            return Ok(None);
        };
        Ok(self
            .timed(
                |c| &mut c.routes,
                |c| c.stay_route(end, start.at, (&points, &start.back)),
            )?
            .map(|via| Arrive::Rise {
                after: (level, pass),
                at: end,
                via,
            }))
    }

    /// How the tool comes to `start` from the nearest of `arrivals` it can
    /// rise from and cross to staying down, that one taken out of them; or
    /// however the linker sees fit.
    fn rise(
        &mut self,
        arrivals: &mut Vec<Arrival>,
        start: &Start,
    ) -> Result<Arrive, StrategyError> {
        let mut near: Vec<(usize, f64)> = arrivals
            .iter()
            .enumerate()
            .map(|(k, a)| (k, a.at.distance(start.at)))
            .collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        for (k, _) in near {
            let Some(&a) = arrivals.get(k) else {
                continue;
            };
            if let Some(via) = self.timed(
                |c| &mut c.routes,
                |c| c.stay_route(a.at, start.at, (&[], &start.back)),
            )? {
                arrivals.remove(k);
                return Ok(Arrive::Rise {
                    after: a.after,
                    at: a.at,
                    via,
                });
            }
        }
        Ok(Arrive::Link)
    }

    /// A third of the tool from `at` to the side, `away`, where the tool may
    /// be there and stands and goes clear of the stock as it is: there, with
    /// none of it under the tool, and on the way between no nearer than at `at`
    /// itself. A third of the tool is clear of any cell the simulator has, whose
    /// pitch is at most a quarter of it, so the linker comes down there, and
    /// goes up, at rapid.
    fn beside(&self, at: DVec2, away: DVec2) -> Option<DVec2> {
        let p = at + away * (self.p.radius / 3.0);
        (self.allowed_index.contains_segment(p, at)
            && self.nothing_under(p)
            && self.clear_as_ends(p, at))
        .then_some(p)
    }

    /// Whether none of the stock stands under the tool at `p`, to a rounding
    /// error.
    fn nothing_under(&self, p: DVec2) -> bool {
        self.stands_in(p) <= 0.0
    }

    /// How far into the tool at `p` stock stands, but for a rounding error.
    fn stands_in(&self, p: DVec2) -> f64 {
        let r = self.p.radius;
        let near = self.stock.nearest(p, p, r, 0.0);
        if near < self.clear() { r - near } else { 0.0 }
    }

    /// How near the middle of the tool stock may stand with none of it told to
    /// be under the tool: its radius, but for a rounding error.
    fn clear(&self) -> f64 {
        self.p.radius - 1e-6
    }

    /// Whether going from `a` to `b` the tool comes no nearer the stock than it
    /// is at one of them.
    fn clear_as_ends(&self, a: DVec2, b: DVec2) -> bool {
        let r = self.p.radius;
        let own = |e: DVec2| self.stock.nearest(e, e, r, 0.0);
        let least = own(a).min(own(b)) - 1e-9;
        self.stock.nearest(a, b, r, least) >= least
    }

    /// Where the tool comes down to go to `start`, lifted, the stock as it
    /// stands now to the other side of `away`: beside it
    /// ([`Clearing::beside`]); or at it, the last place clear of the stock on
    /// the way to it from that side, as a place found by the stock may stand in
    /// it by as much as it was found to. `None` where it would come down into
    /// stock.
    fn come_down(&self, start: DVec2, away: DVec2) -> Option<DVec2> {
        self.beside(start, away).or_else(|| {
            let deep = self.stands_in(start);
            if deep <= 0.0 {
                return Some(start);
            }
            // As far again as it stands in it, as the side may not be straight
            // away from the stock.
            let clear = start + away * (2.0 * deep);
            (self.allowed_index.contains_segment(clear, start) && self.nothing_under(clear))
                .then(|| self.last_clear(clear, start))
        })
    }

    /// Where a pass that `found` begins starts: where its first move to take
    /// more than a sliver's width over its length does ([`Clearing::bites`]). A
    /// place found ([`Clearing::next_start`], [`Clearing::start_by_regions`]) is
    /// beside stock, which the pass may only come to further on, turning as it
    /// goes; the tool goes straight to there. So it goes on from there as the
    /// pass would ([`choose`]): a move that takes any is asked again half as
    /// long, down to the shortest, and the first of those that bites is the one
    /// the pass then begins with. `None` where it goes a radius and none does.
    ///
    /// The tool so stands in stock where a pass starts, but with no more of it
    /// under it than what the moves gone over took: a sliver's width over the
    /// tool's radius, at the most. It never comes down there
    /// ([`Clearing::come_down`]).
    fn comes_to(&self, found: &Start) -> Option<Start> {
        let mut start = found.clone();
        let tries = Cell::new(Clock::default());
        let w = Sight {
            stock: &self.stock,
            allowed: &self.allowed_index,
            tries: &tries,
        };
        let mut tried = Tried::default();
        let (mut step, mut gone) = (self.p.shortest, 0.0);
        while gone <= self.p.radius {
            let (at, heading, side) = (start.at, start.heading, start.side);
            let next = choose(&w, at, heading, side, step, false, self.p, &mut tried);
            let area = next.as_ref().map_or(0.0, |n| self.area_along(at, n.at));
            let shortest = step <= self.p.shortest;
            match next {
                Some(_) if shortest && self.bites(area, step) => return Some(start),
                Some(next) if shortest || area <= self.p.air_width() * step => {
                    start.back.insert(0, at);
                    (start.at, start.heading) = (next.at, next.heading);
                    gone += step;
                    if area <= self.p.air_width() * step {
                        step = step_after(step, next.turn, self.p);
                    }
                }
                None if shortest => return None,
                _ => step = (step * SHORTER).max(self.p.shortest),
            }
        }
        None
    }

    /// Whether a move `length` long that takes `area` cuts stock worth a pass:
    /// more than a sliver's width over its length. A pass is from its first
    /// move that does to its last.
    fn bites(&self, area: f64, length: f64) -> bool {
        area > self.p.sliver * length
    }

    /// The last place from `clear` straight to `meets` where the stock stands
    /// no nearer the middle of the tool than it does at `clear`, by halving:
    /// the last with nothing of it under the tool, where nothing is at `clear`.
    fn last_clear(&self, clear: DVec2, meets: DVec2) -> DVec2 {
        let r = self.p.radius;
        let near = self.stock.nearest(clear, clear, r, 0.0).min(self.clear());
        // To a millionth of the way.
        const HALVINGS: u32 = 20;
        let (mut stays, mut goes) = (0.0, 1.0);
        for _ in 0..HALVINGS {
            let share = 0.5 * (stays + goes);
            if self.stock.nearest(clear, clear.lerp(meets, share), r, near) >= near {
                stays = share;
            } else {
                goes = share;
            }
        }
        clear.lerp(meets, stays)
    }

    /// Where the tool steps to from the end of a pass along `points` with the
    /// stock on `side`, as it stands with the pass cut, to be lifted.
    fn go_up(&self, points: &[DVec2], side: Side) -> Option<DVec2> {
        let &[.., a, b] = points else { return None };
        self.beside(b, side.away((b - a).try_normalize()?))
    }

    /// Where the tool lifts to link to a pass, start it where it can come down
    /// clear of the stock, and where it lifts after one, end it so: found as
    /// the pass was made, on the stock as it stood then
    /// ([`Clearing::come_down`], [`Clearing::go_up`]).
    fn stand_off(&mut self) {
        let n = self.passes.len();
        let (mut made, mut skipped) = (0, 0);
        let (mut made_at, mut skipped_at) = (None, None);
        for k in 0..n {
            let lifts_after = self
                .passes
                .get(k + 1)
                .is_none_or(|p| !matches!(p.arrive, Arrive::Stay { .. }));
            let Some(pass) = self.passes.get_mut(k) else {
                continue;
            };
            // Neither a step off nor the move after it was read.
            let steps = pass.points.len() >= 2;
            // A pass risen to may be lifted to instead, where it does not
            // follow the pass it rises from.
            if matches!(pass.arrive, Arrive::Link | Arrive::Rise { .. }) && steps {
                let first = pass.points.first().copied();
                if let Some(down) = pass.down.filter(|&down| Some(down) != first) {
                    pass.points.insert(0, down);
                    pass.leads.insert(0, None);
                    pass.widths.insert(0, None);
                    // Its way was vouched to where the pass started, not to
                    // here.
                    pass.arrive_air.clear();
                    made += 1;
                    made_at = made_at.or(first);
                } else {
                    skipped += 1;
                    skipped_at = skipped_at.or(first);
                }
            }
            if lifts_after && steps {
                let last = pass.points.last().copied();
                if let Some(up) = pass.up {
                    pass.points.push(up);
                    pass.leads.push(None);
                    pass.widths.push(None);
                    made += 1;
                    made_at = made_at.or(last);
                } else {
                    skipped += 1;
                    skipped_at = skipped_at.or(last);
                }
            }
        }
        self.hit(Guard::StandOffs, made, made_at);
        self.hit(Guard::StandOffSkipped, skipped, skipped_at);
    }

    /// The level as it stands, as regions: the stock itself,
    /// what of it is worth a pass, and where the tool stands clear of that.
    /// Whole-level work, asked as the level begins and where no line the
    /// tool has stood clear along touches stock any more.
    fn situation_everywhere(&mut self) -> Result<Situation, StrategyError> {
        let began = Instant::now();
        let uncut = self.stock()?;
        // Shrunk, so slivers a rounding error wide are not passes.
        let remaining = uncut.offset(-self.p.sliver, self.p.coarse);
        // A radius clear of the material, grown back by what it was shrunk:
        // to where passes start, which need only be near, so loosely, its
        // outline simplified first.
        let grown =
            remaining.grown_loosely(self.p.radius + self.p.sliver, self.p.coarse, self.p.coarse);
        let free = self.allowed.difference(&grown)?;
        self.clocked(|c| &mut c.everywhere, began);
        Ok(Situation { remaining, free })
    }

    /// Take what the tool sweeps along `way` out of the stock, exactly.
    fn cut_way(&mut self, way: &[DVec2]) {
        if let &[only] = way {
            self.stock.sweep(only, only, self.p.radius);
        }
        for leg in way.windows(2) {
            if let &[a, b] = leg {
                self.stock.sweep(a, b, self.p.radius);
            }
        }
    }

    /// Take what the tool sweeps from `a` to `b` out of the stock: the area
    /// it newly takes, in square millimetres.
    fn cut_swept(&mut self, a: DVec2, b: DVec2) -> f64 {
        let area = self.area_along(a, b);
        let began = Instant::now();
        self.stock.sweep(a, b, self.p.radius);
        self.clocked(|c| &mut c.sweep, began);
        self.taken += area;
        area
    }

    /// The area of stock the tool newly takes going straight from `a` to
    /// `b`, in square millimetres ([`LevelStock::area_along`]).
    fn area_along(&self, a: DVec2, b: DVec2) -> f64 {
        let began = Instant::now();
        let area = self.stock.area_along(a, b, self.p.radius, self.p.longest);
        self.clocked(|c| &mut c.width, began);
        area
    }

    /// The stock still standing, as a region ([`LevelStock::region`]): for
    /// what asks regions of it between passes.
    fn stock(&self) -> Result<Region, StrategyError> {
        Ok(self.stock.region(self.p.trace)?)
    }

    /// The stock still standing about `at`, as a region, in a window grown
    /// until the piece of it that `keep` picks, and the margin about that
    /// piece, are inside it, or the window holds the whole of the stock: the
    /// window as a box, and what of the stock is in it. `keep` is told the
    /// stock in the window and gives the box of what it wants.
    fn stock_about(
        &self,
        at: DVec2,
        margin: f64,
        keep: impl Fn(&Region) -> Result<Option<(DVec2, DVec2)>, StrategyError>,
    ) -> Result<Region, StrategyError> {
        let (lo, hi) = self.stock.bounds();
        let mut half = 2.0 * margin;
        loop {
            let (a, b) = (at - DVec2::splat(half), at + DVec2::splat(half));
            let whole = a.x <= lo.x && a.y <= lo.y && b.x >= hi.x && b.y >= hi.y;
            let here = self.stock.region_in(a.max(lo), b.min(hi), self.p.arc)?;
            if whole {
                return Ok(here);
            }
            match keep(&here)? {
                Some((p, q))
                    if p.x - margin >= a.x.max(lo.x)
                        && p.y - margin >= a.y.max(lo.y)
                        && q.x + margin <= b.x.min(hi.x)
                        && q.y + margin <= b.y.min(hi.y) =>
                {
                    return Ok(here);
                }
                _ => half *= 2.0,
            }
        }
    }

    /// Take what the tool sweeps along `line`, moves the path is sure to
    /// keep, out of the stock as it may stand ([`Clearing::sure`]).
    fn sure_cut(&mut self, line: &[DVec2]) {
        if let Some(sure) = &mut self.sure {
            let r = self.p.radius;
            if let &[only] = line {
                sure.sweep(only, only, r);
            }
            for leg in line.windows(2) {
                if let &[a, b] = leg {
                    sure.sweep(a, b, r);
                }
            }
        }
    }

    /// The stretches of the edge of where the tool stands clear of the stock
    /// in `s` that touch it: each going with the stock on its right, opened
    /// off the stock, or nearest `from`.
    fn runs(&self, s: &Situation, from: Option<DVec2>) -> Result<Vec<Vec<DVec2>>, StrategyError> {
        // The free region's edge is where the tool may go no further, or where
        // it touches material: off the edge of where it may be, it is the
        // material's.
        let touching = &self.inner;
        // Where the tool is not known to be, its room's corner, as where the
        // next pass starts has it.
        let from = from.or_else(|| self.allowed.bounds().map(|b| b.0));
        // Each ring as a closed polyline, from a corner off the material where
        // it has one, so no stretch along it is split where it starts.
        let loops: Vec<Vec<DVec2>> = s
            .free
            .rings()
            .iter()
            .map(|ring| {
                let pts = ring.points();
                let k = pts
                    .iter()
                    .take(OFF_CORNERS)
                    .position(|p| !touching.contains(*p))
                    .unwrap_or_else(|| {
                        // Counted where the cap changed the answer: a point
                        // off the material lies past the first so many.
                        if let Some(&off) = pts
                            .iter()
                            .skip(OFF_CORNERS)
                            .find(|p| !touching.contains(**p))
                        {
                            self.hit(Guard::RingOpenedNear, 1, Some(off));
                        }
                        nearest_to(pts, from)
                    });
                let mut l: Vec<DVec2> = pts
                    .iter()
                    .skip(k)
                    .chain(pts.iter().take(k))
                    .copied()
                    .collect();
                if let Some(&first) = l.first() {
                    l.push(first);
                }
                l
            })
            .collect();
        Ok(touching.clip_polylines(&loops)?)
    }

    /// Where the next pass starts as the regions of `s` have it, which way,
    /// and with the material on which side: the nearest place the tool
    /// stands clear of the material and touching it, where a stretch of the
    /// material's edge begins, heading along it with the material on the
    /// cutting side. `None` where there is nowhere so in what `s` knows of,
    /// and nearer `from` than it knows all round. Asked only where no line
    /// the tool has stood clear along touches stock
    /// ([`Clearing::next_start`]).
    fn start_by_regions(
        &self,
        s: &Situation,
        from: Option<DVec2>,
    ) -> Result<Option<Start>, StrategyError> {
        let runs = self.runs(s, from)?;
        let from = from.or_else(|| self.allowed.bounds().map(|b| b.0));
        let main = self.p.side;
        let other = main.opposite();
        let mut best: Option<(f64, DVec2, DVec2, Side)> = None;
        // The nearest start passed over as a dead one's, to count where it
        // changed the answer: it changes nothing found.
        let mut nearest_dead: Option<(f64, DVec2)> = None;
        let mut consider = |p: DVec2, towards: DVec2, side: Side| {
            let Some(dir) = (towards - p).try_normalize() else {
                return;
            };
            let dead = self
                .dead
                .iter()
                .any(|d| d.is(p, dir, side, self.p.radius, self.p.shortest));
            let d = from.map_or(0.0, |f| f.distance(p));
            if dead {
                if nearest_dead.is_none_or(|n| d < n.0) {
                    nearest_dead = Some((d, p));
                }
                return;
            }
            if best.as_ref().is_none_or(|b| d < b.0 - 1e-9) {
                best = Some((d, p, dir, side));
            }
        };
        // Free is on a ring's left, so the material is on the right going its
        // way: a run begins at its first point going its way, and, cutting the
        // other way, at its last going back.
        for run in &runs {
            let (Some(&a), Some(&b)) = (run.first(), run.get(1)) else {
                continue;
            };
            let (Some(&z), Some(&y)) = (
                run.last(),
                run.len().checked_sub(2).and_then(|k| run.get(k)),
            ) else {
                continue;
            };
            let (fore, back) = if main == Side::Right {
                ((a, b), (z, y))
            } else {
                ((z, y), (a, b))
            };
            consider(fore.0, fore.1, main);
            if self.p.both_ways {
                consider(back.0, back.1, other);
            }
        }
        if let Some((n, p)) = nearest_dead
            && best.as_ref().is_none_or(|b| n < b.0 - 1e-9)
        {
            self.hit(Guard::DeadSkipped, 1, Some(p));
        }
        Ok(best.map(|(_, at, heading, side)| Start {
            at,
            heading,
            side,
            back: Vec::new(),
        }))
    }

    /// The way from `from` to `to` at the level without lifting, through what
    /// is cleared, as the corners it turns at between: straight where it can
    /// be, and otherwise round what stands between, the shortest way by the
    /// corners of where the tool stands clear of the material. `None` where
    /// there is none so short, clear of the part.
    ///
    /// So short is the stay-down distance, or, where that is shorter, no
    /// longer than lifting would go: up to where a lifted link crosses,
    /// across and down again. Staying down through what is cleared is then
    /// no further than lifting, and nothing about it is odd; how much faster a
    /// rapid is than the feed is the machine's, not known here.
    ///
    /// `pass` is the last pass at this level, if any, with the way it was come
    /// to by ([`been_along`]), and `back` the line the
    /// next pass's start, `to`, was found on ([`Start::back`]). An end of
    /// either can be in a channel as wide as the tool, with no way round to go
    /// from there: the tool can go back along the pass, which it has been along
    /// and stock has not come back to, and come to the start along its line, no
    /// deeper in stock than it starts,
    /// and leaves the one and comes to the other where that makes the shortest
    /// way.
    fn stay_route(
        &mut self,
        from: DVec2,
        to: DVec2,
        (pass, back): (&[DVec2], &[DVec2]),
    ) -> Result<Option<Vec<DVec2>>, StrategyError> {
        // None asked for, it always lifts.
        if self.p.stay_down <= 0.0 {
            return Ok(None);
        }
        let straight = from.distance(to);
        let most = self
            .p
            .stay_down
            .max(straight + 2.0 * (self.p.lift_to - self.z).max(0.0));
        if straight > most {
            self.hit(Guard::StayTooLong, 1, Some(from));
            return Ok(None);
        }
        // It keeps the tool off the stock, asked exactly: but for half the
        // tolerance, which it may rub, as a film a cut leaves along a wall
        // that thin is not worth a pass, and a line a pass ran along stands
        // off what the pass left by nothing at all. A pass's end stands so
        // far off the stock, having swept the tool's disc there, and most
        // starts, where the tool stands clear of it. Within the tool and the
        // clearance of where it leaves a pass and comes to the next it comes
        // no nearer than that end itself is: a way along thin material can
        // start in it, where the tool cannot stand so far out, and a link to
        // it comes no deeper than it starts. Between, it keeps the clearance
        // off it too (decision 0066). Why a leg is refused, the first test it
        // fails.
        let off = self.p.radius - self.p.sliver;
        let keep = off + self.p.stay_down_clearance;
        let reach = 2.0 * keep;
        let own = |e: DVec2| self.stock.nearest(e, e, reach, 0.0);
        let ends = [(from, off.min(own(from))), (to, off.min(own(to)))];
        let refused_by = |c: &Self, leg: (DVec2, DVec2), ends: &[(DVec2, f64)]| {
            c.refused(&c.stock, leg, ends, (off, keep))
        };
        let refused = |c: &Self, a: DVec2, b: DVec2| refused_by(c, (a, b), &ends);
        // How near the material it comes, told: it changes nothing.
        let told = |c: &Self, via: &[DVec2]| {
            let way: Vec<DVec2> = std::iter::once(from)
                .chain(via.iter().copied())
                .chain(std::iter::once(to))
                .collect();
            let (whole, between) = link_clearance(&c.stock, &way, (from, to), keep);
            let r = c.p.radius;
            c.count(|g| {
                g.link_least = g.link_least.min(whole - r);
                g.link_least_between = g.link_least_between.min(between - r);
            });
        };
        let why = refused(self, from, to);
        match why {
            None => {
                told(self, &[]);
                return Ok(Some(Vec::new()));
            }
            Some(Refused::LeftRoom) => self.hit(Guard::StraightLeftRoom, 1, Some(from)),
            Some(Refused::Near) => self.hit(Guard::StraightNear, 1, Some(from)),
            Some(Refused::Clearance) => self.hit(Guard::StraightClearance, 1, Some(from)),
        }
        // Round what stands between, as much longer as the level allows.
        let longest = straight + self.p.stay_down_level * (most - straight);
        if longest <= straight + 1e-9 {
            if why != Some(Refused::LeftRoom)
                && clock::counted_thin()
                && self.thin_only((from, to), longest, (off, keep))?
            {
                self.hit(Guard::LiftedForThin, 1, Some(from));
            }
            return Ok(None);
        }
        let mut lattice = match self.ways.take() {
            Some(lattice) => lattice,
            None => Lattice::new(self.allowed, self.p.radius / WAY_STEPS),
        };
        let clear = |a: DVec2, b: DVec2| refused(self, a, b).is_none();
        // Back along the line the tool has been along at an end, at its own
        // points from there, each leg of it in the tool's room and off the
        // stock as far as a pass's end is, or as that end itself where it is
        // nearer, no further than a way may go.
        let along = |on: DVec2, line: Vec<DVec2>| {
            let off = line.first().map_or(off, |&end| off.min(own(end)));
            let mut gone = 0.0;
            let stops = line
                .iter()
                .zip(line.iter().skip(1))
                .position(|(&a, &b)| {
                    gone += a.distance(b);
                    gone + b.distance(on) > longest
                        || !self.allowed_index.contains_segment(a, b)
                        || self.stock.nearest(a, b, off, off) < off - 1e-9
                })
                .map_or(line.len(), |k| k + 1);
            line.into_iter().take(stops).collect::<Vec<_>>()
        };
        let out = if pass.last() == Some(&from) {
            along(to, pass.iter().rev().copied().collect())
        } else {
            vec![from]
        };
        let back = along(from, std::iter::once(&to).chain(back).copied().collect());
        // It leaves a line as it would from the end itself.
        let beside = |p: DVec2, place: DVec2| {
            let ends = [ends[0], ends[1], (p, off.min(own(p)))];
            refused_by(self, (p, place), &ends).is_none()
        };
        let found = lattice.way(
            &self.stock,
            (&out, &back),
            longest,
            &ends,
            keep,
            (&clear, &beside),
        );
        self.ways = Some(lattice);
        Ok(match found {
            Ok(via) => {
                told(self, &via);
                Some(via)
            }
            Err(why) => {
                let guard = match why {
                    NoRoute::NoCorner | NoRoute::NoPlace => Guard::RouteNoCorner,
                    NoRoute::LegRefused => Guard::RouteLegRefused,
                    NoRoute::Other => Guard::RouteOther,
                };
                self.hit(guard, 1, Some(from));
                if clock::counted_thin() && self.thin_only((from, to), longest, (off, keep))? {
                    self.hit(Guard::LiftedForThin, 1, Some(from));
                }
                None
            }
        })
    }

    /// Why a leg from `a` to `b` of a link is refused, kept `keep` off
    /// `stock` but within that of an end of `ends` what that end stands
    /// off it, and never nearer than `off` where the leg is not by an end:
    /// the first test it fails.
    fn refused(
        &self,
        stock: &LevelStock,
        (a, b): (DVec2, DVec2),
        ends: &[(DVec2, f64)],
        (off, keep): (f64, f64),
    ) -> Option<Refused> {
        if !self.allowed_index.contains_segment(a, b) {
            return Some(Refused::LeftRoom);
        }
        for (p, q, near) in zones(a, b, ends, keep) {
            // What its own end stands, less a rounding error: an end is
            // as near as itself.
            let least = near.map_or(keep, |n| n - 1e-9);
            if stock.nearest(p, q, least, least) < least {
                return Some(if near.is_some() || least <= off {
                    Refused::Near
                } else {
                    Refused::Clearance
                });
            }
        }
        None
    }

    /// Whether a link lifted, from `from` to `to` and no longer than
    /// `longest`, would have stayed down had only stock at least twice the
    /// thin across stood in its way: asked again the same way, of the stock
    /// about it drawn as a region and opened by the thin, so that what is
    /// thinner is gone, on a lattice of its own. Told only: it changes
    /// nothing, and is asked only under the trial switch
    /// ([`clock::counted_thin`]).
    fn thin_only(
        &self,
        (from, to): (DVec2, DVec2),
        longest: f64,
        (off, keep): (f64, f64),
    ) -> Result<bool, StrategyError> {
        let thin = self.p.sliver;
        // All a way may come to, and as far past as a link looks.
        let half = 0.5 * longest.max(from.distance(to)) + 2.0 * keep + 4.0 * thin;
        let mid = 0.5 * (from + to);
        let here = self.stock.region_in(
            mid - DVec2::splat(half),
            mid + DVec2::splat(half),
            self.p.arc,
        )?;
        let opened = here.offset(-thin, self.p.arc).offset(thin, self.p.arc);
        let stock = LevelStock::of(&opened, self.stock.pitch());
        let reach = 2.0 * keep;
        let own = |e: DVec2| stock.nearest(e, e, reach, 0.0);
        let ends = [(from, off.min(own(from))), (to, off.min(own(to)))];
        let clear = |a: DVec2, b: DVec2| self.refused(&stock, (a, b), &ends, (off, keep)).is_none();
        if clear(from, to) {
            return Ok(true);
        }
        if longest <= from.distance(to) + 1e-9 {
            return Ok(false);
        }
        let mut lattice = Lattice::new(self.allowed, self.p.radius / WAY_STEPS);
        Ok(lattice
            .way(
                &stock,
                (&[from], &[to]),
                longest,
                &ends,
                keep,
                (&clear, &clear),
            )
            .is_ok())
    }

    /// Go down into material there is no way into from the side: a helix, or a
    /// plunge, at the widest place there is room for one, cleared as it goes
    /// down. The helix is the one asked for where it fits, and otherwise the
    /// largest that does, found to the arc tolerance, but never below the
    /// least asked for: a smaller one goes round so many more times for its
    /// depth that it is mostly a plunge. Where none fits, a ramp along the
    /// area's middle ([`Clearing::ramp_way`]). `allowed` is where the tool
    /// may be and `remaining` the material to go down into. `None` where
    /// there is room for nothing.
    fn enter(
        &mut self,
        allowed: &Region,
        remaining: &Region,
    ) -> Result<Option<Entry>, StrategyError> {
        let side = self.p.side;
        let dead: Vec<Contour> = self
            .dead
            .iter()
            .filter_map(|d| disc(d.at, self.p.shortest, self.p.arc))
            .collect();
        let dead = Region::union_of(&dead)?;
        // Where a helix `r` across in radius has room, its centre, and the
        // room it was found in before and after the given-up starts.
        let fits = |r: f64| -> Result<Option<(DVec2, Region, Region)>, StrategyError> {
            let open = allowed.offset(-r, self.p.arc).intersection(remaining)?;
            let room = open.difference(&dead)?;
            Ok(room.deepest_point(self.p.arc).map(|(c, _)| (c, open, room)))
        };
        let found = if self.p.helix_radius > 0.0 {
            let least = self
                .p
                .least_helix_radius
                .clamp(self.p.sliver, self.p.helix_radius);
            match fits(self.p.helix_radius)? {
                Some(f) => Some((self.p.helix_radius, f)),
                None => match fits(least)? {
                    // The largest between that fits: room only shrinks as
                    // the helix grows, so halving the gap between one that
                    // fits and one that does not finds it, to the arc
                    // tolerance, in as many halvings as that takes.
                    Some(f) => {
                        let (mut lo, mut hi, mut at) = (least, self.p.helix_radius, f);
                        let halvings = bounded_count(
                            ((hi - lo) / self.p.arc.max(1e-9)).log2().ceil().max(0.0),
                        );
                        for _ in 0..halvings {
                            let mid = 0.5 * (lo + hi);
                            match fits(mid)? {
                                Some(f) => (lo, at) = (mid, f),
                                None => hi = mid,
                            }
                        }
                        Some((lo, at))
                    }
                    None => None,
                },
            }
        } else {
            fits(0.0)?.map(|f| (0.0, f))
        };
        if let Some((r, (centre, open, room))) = found {
            let smaller = r < self.p.helix_radius - 1e-9;
            let dead_took = !dead.is_empty() && open.area() > room.area() + 1e-9;
            self.hit(Guard::HelixSmaller, u64::from(smaller), Some(centre));
            self.hit(Guard::DeadEntryRoom, u64::from(dead_took), Some(centre));
            // The helix ends where the pass begins, and turns the way it climbs,
            // with the tool's centre on its circle: counter-clockwise for material
            // on the right. Which way it leaves the bore no rule decides: the
            // bore is round and the material stands its radius off all round
            // it, so every point of its circle is a start as good as any other
            // by the rule every start is found by (decision 0066); +X, the
            // same on any machine.
            let heading = DVec2::X;
            let start = centre - side.away(heading) * r;
            // What its last turn, level at the depth, sweeps: the disc, or the
            // ring round a core where it is wider than the tool.
            self.stock.sweep_round(centre, r, self.p.radius, self.p.arc);
            if let Some(sure) = &mut self.sure {
                sure.sweep_round(centre, r, self.p.radius, self.p.arc);
            }
            self.helixes.push((centre, r));
            // The circle the tool's middle goes down round is a line it has
            // stood clear along too.
            if r > 0.0
                && let Some(circle) = disc(centre, r, self.p.arc)
            {
                let mut round = circle.points().to_vec();
                if let Some(&first) = round.first() {
                    round.push(first);
                }
                self.offer(&round);
            }
            return Ok(Some(Entry {
                start: Start {
                    at: start,
                    heading,
                    side,
                    back: Vec::new(),
                },
                arrive: Arrive::Enter { centre },
            }));
        }
        if self.p.helix_radius <= 0.0 {
            return Ok(None);
        }
        let open = allowed.intersection(remaining)?;
        let room = open.difference(&dead)?;
        let Some(way) = self.ramp_way(&room) else {
            // What room there was, told with what is left.
            let width = room.deepest_point(self.p.arc).map_or(0.0, |(_, d)| 2.0 * d);
            let length = room
                .pieces()
                .iter()
                .filter_map(|piece| piece.middle_line(self.p.longest * 0.5))
                .map(|m| polyline_length(&m.points))
                .fold(0.0, f64::max);
            self.no_room_room = (room.area(), width, length);
            return Ok(None);
        };
        if !dead.is_empty() && open.area() > room.area() + 1e-9 {
            self.hit(Guard::DeadEntryRoom, 1, way.first().copied());
        }
        let (Some(&start), Some(&next)) = (way.first(), way.get(1)) else {
            return Ok(None);
        };
        let heading = (next - start).try_normalize().unwrap_or(DVec2::X);
        self.cut_way(&way);
        self.sure_cut(&way);
        Ok(Some(Entry {
            start: Start {
                at: start,
                heading,
                side,
                back: Vec::new(),
            },
            arrive: Arrive::Ramp { way, slot: false },
        }))
    }

    /// Where to ramp down into `room`, the material where the tool may be, too
    /// narrow anywhere for the least helix: back and forth along a stretch of
    /// its middle, from a point as deep in it as any, as long as the largest
    /// helix goes round in one turn, or as long as the middle goes if it is
    /// shorter, but no shorter than the least helix is across. The middle is
    /// where the room is half as deep as it is at its deepest, or more: along
    /// a channel of about even width, a line down it. `None` where there is
    /// no such stretch. (Not the middle line a slot runs along: on a strip
    /// a tool and a little wide it traces 0.6 mm of a 34 mm room, decision
    /// 0066.)
    fn ramp_way(&self, room: &Region) -> Option<Vec<DVec2>> {
        let (deep, depth) = room.deepest_point(self.p.arc)?;
        if depth <= self.p.sliver {
            return None;
        }
        let middle = room.offset(-0.5 * depth, self.p.arc);
        let shortest = 2.0 * self.p.least_helix_radius.max(self.p.sliver);
        let longest = (TAU * self.p.helix_radius).max(shortest);
        // The ring of the middle nearest the deepest point, from its point
        // nearest it, round either way as far as the stretch goes.
        let ring = middle.rings().iter().min_by(|a, b| {
            let d = |r: &Contour| {
                r.points()
                    .iter()
                    .map(|p| p.distance(deep))
                    .fold(f64::INFINITY, f64::min)
            };
            d(a).total_cmp(&d(b))
        })?;
        let pts = ring.points();
        let n = pts.len();
        let from = nearest_to(pts, Some(deep));
        let mut way = vec![*pts.get(from)?];
        let mut length = 0.0;
        for i in 1..n {
            let p = *pts.get((from + i) % n)?;
            let last = *way.last()?;
            let leg = last.distance(p);
            if length + leg >= longest {
                way.push(last + (p - last) * ((longest - length) / leg.max(1e-12)));
                length = longest;
                break;
            }
            length += leg;
            way.push(p);
        }
        (length >= shortest - 1e-9).then_some(way)
    }

    /// A slot along the middle line of the closed area to go down into, the
    /// tool's width, as the way into it: the piece of where the tool may be
    /// over the material ([`Region::middle_line`]) about its deepest point,
    /// round it where it is a band round an island, from end to end where it
    /// has no island. It is ramped down along, a lap at a time, and cut once
    /// along at the level ([`super::ramped`]); what it sweeps is cut out of the
    /// material. Where the first pass starts, where the slot ends, which way,
    /// the side it keeps the material on, and how it is arrived at, as
    /// [`Clearing::enter`] gives them. `None` where the area is partly cleared
    /// already, has no middle line, an open one no longer than the helix is
    /// across (a closed one, the least helix), or one that runs where a slot
    /// has been cut at this level already: it is gone down into as without
    /// slot clearing. `allowed` is where the tool may be and `remaining` the
    /// material to go down into. The slot's ramp starts at the end of its
    /// line nearest the tool, `near`, or round a closed one at its point
    /// nearest, where that is known; its line and sweep are the same either
    /// way.
    fn middle_slot(
        &mut self,
        allowed: &Region,
        remaining: &Region,
        near: Option<DVec2>,
    ) -> Result<Option<Entry>, StrategyError> {
        let room = allowed.intersection(remaining)?;
        let Some((deep, _)) = room.deepest_point(self.p.arc) else {
            return Ok(None);
        };
        let r = self.p.radius;
        let Some(piece) = room.pieces().into_iter().find(|p| p.contains(deep)) else {
            return Ok(None);
        };
        // Not where clearing has made a hole in it: its middle line would go
        // round the hole as round an island. A hole the area has that where
        // the tool may be does not is such a one; what is left counts only
        // what is worth a pass, so a hole is wider than the tolerance
        // (decision 0066).
        let holes = |r: &Region| r.rings().len();
        let whole = allowed.pieces().into_iter().find(|p| p.contains(deep));
        if whole.is_some_and(|w| holes(&piece) > holes(&w)) {
            return Ok(None);
        }
        let Some(middle) = piece.middle_line(self.p.longest * 0.5) else {
            return Ok(None);
        };
        let mut way = simplify(&middle.points, middle.closed, self.p.arc);
        // Round, it ends where it starts, as a closed way is ramped round.
        if middle.closed
            && let Some(&first) = way.first()
        {
            way.push(first);
        }
        // A middle no longer than the helix is across, as a nearly round
        // area's, is gone down a helix: its disc takes all the slot would,
        // and more.
        let shortest = 2.0
            * if middle.closed {
                self.p.least_helix_radius
            } else {
                self.p.helix_radius.max(self.p.least_helix_radius)
            }
            .max(self.p.sliver);
        if polyline_length(&way) < shortest {
            return Ok(None);
        }
        let sweep = Region::around_polylines(std::slice::from_ref(&way), r, self.p.swept_arc);
        // A slot whose sweep takes nothing worth a pass, as one along where a
        // slot has been cut, is none (decision 0066).
        if remaining
            .intersection(&sweep)?
            .offset(-self.p.sliver, self.p.coarse)
            .is_empty()
        {
            return Ok(None);
        }
        // Its ramp from where the tool is, where that is known: round a closed
        // way from its point nearest, along an open one from the end nearest
        // as the ramp goes down it, an odd or even number of ways.
        if let Some(near) = near {
            way = from_nearest(
                way,
                middle.closed,
                near,
                |length| {
                    let ways = super::ramp_ways(
                        length,
                        middle.closed,
                        self.z,
                        (self.top, self.p.safe_distance),
                        self.p.ramp_angle,
                        Some(self.p.slot_stepdown),
                    );
                    super::starts_at_first(middle.closed, ways.n)
                },
                self.p.ramps,
            );
        }
        let Some(&start) = way.first() else {
            return Ok(None);
        };
        self.cut_way(&way);
        self.sure_cut(&way);
        // Along it from where the ramp ends, its first point.
        let heading = way
            .get(1)
            .and_then(|&next| (next - start).try_normalize())
            .unwrap_or(DVec2::X);
        Ok(Some(Entry {
            start: Start {
                at: start,
                heading,
                side: self.p.side,
                back: Vec::new(),
            },
            arrive: Arrive::Ramp { way, slot: true },
        }))
    }

    /// Material nowhere as wide as the tool, about `at`, taken from outside
    /// in, with it on `side`, in passes along it rather than steered for the
    /// load: a ridge or a sliver narrower than the load, which a pass turns
    /// hard toward at every step, never taking enough, and so goes round on
    /// the spot by; or a crumb such a pass left with no way in from the side,
    /// smaller than the helix that would go down into it. The tool's centre
    /// goes round what is left as far out as leaves the load to cut, within
    /// where it may be, until all of it is in reach of where it has been:
    /// along one side of a strip, round one edge of a ring; again, the load
    /// further in, until none is left worth a pass. Where the tool may not be
    /// so far in, it goes round further out, taking less. Each way along is a
    /// pass, started where the tool just touches the material, as a pass is,
    /// and come to from where the tool is, `tool`, where that is known; none
    /// that would cut into other material, which is left to the passes
    /// after, and none where what is there is as wide as the tool somewhere.
    ///
    /// Where the tool's room leaves no place clear of the stock beside the
    /// way, the tool comes at it through what it is there to take: from the first
    /// move of the way there that bites ([`Clearing::bites`]), that is part of the
    /// pass, held to the limit as the rest is. So no move of the way to a pass
    /// here takes more than a sliver's width over its length, as to any, and the
    /// tool starts with no more stock under it than that over so much of the way
    /// there as it still covers.
    ///
    /// What is worth a pass is judged as the level judges it
    /// ([`Clearing::situation`]), on the material as it stands, shrunk once:
    /// shrunk again, a strip the level counts worth a pass was nothing here,
    /// and was gone down into instead.
    fn take_small(
        &mut self,
        at: DVec2,
        tool: Option<DVec2>,
        side: Side,
    ) -> Result<Vec<Pass>, StrategyError> {
        let (r, load) = (self.p.radius, self.p.load);
        // The piece about `at`: the one it is in, or nearest, within the
        // tool's reach.
        let piece_about = |remaining: &Region| {
            remaining
                .pieces()
                .into_iter()
                .map(|piece| (piece.depth_at(at), piece))
                .filter(|(d, _)| *d > -2.0 * r)
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, piece)| piece)
        };
        // Asked of a window about it, as all a way round it comes to, and
        // what it may touch of other pieces, is within two radii of it.
        let shrunk = |uncut: &Region| uncut.offset(-self.p.sliver, self.p.coarse);
        let uncut = self.stock_about(at, 4.0 * r, |here| {
            Ok(piece_about(&shrunk(here)).and_then(|piece| piece.bounds()))
        })?;
        let remaining = shrunk(&uncut);
        let Some(piece) = piece_about(&remaining) else {
            return Ok(Vec::new());
        };
        if self.holds_the_tool(&piece) {
            return Ok(Vec::new());
        }
        let others = remaining.difference(&piece)?;
        // Its material as it stands, grown back by what it was shrunk.
        let mut material = uncut.intersection(&piece.offset(self.p.sliver, self.p.coarse))?;
        let mut out = Vec::new();
        let mut from = tool;
        // Bounded: each round takes some of it, or ends.
        let mut rounds = 0;
        loop {
            if rounds == SMALL_ROUNDS {
                self.hit(Guard::SmallRounds, 1, Some(at));
                break;
            }
            rounds += 1;
            self.p.watch.check()?;
            // What is not worth a pass is left, as the level leaves it.
            if all_in(&material, &Region::default(), self.p)? {
                break;
            }
            let left = material.offset(-self.p.sliver, self.p.coarse);
            // The load in from where the tool just touches it, or less where
            // only further out is where the tool may be.
            let mut into = load.min(r - self.p.sliver);
            let mut ways = self.ways_round(&left, r - into, side)?;
            while ways.is_empty() && into > 2.0 * self.p.sliver {
                into *= 0.5;
                self.hit(Guard::SmallHalved, 1, Some(at));
                ways = self.ways_round(&left, r - into, side)?;
            }
            let off = r - into;
            // In steps no longer than half what is left is thick: gone over by
            // longer ones, a crumb is too little for the whole of a step to have
            // bitten, and would be left where it stands. So long, a step over
            // the middle of the thickest of it takes over half of that thickness
            // along itself, more than the sliver it is thicker than twice.
            let half = left
                .deepest_point(self.p.coarse)
                .map_or(0.0, |(_, deep)| deep.max(0.0) + self.p.sliver);
            let step = half.clamp(self.p.sliver, self.p.longest);
            let mut took = false;
            for way in nearest_first(ways, from.unwrap_or(at)) {
                let mut taken = self.until_in_reach(&material, way)?;
                // Come at it from where the tool just touches it, square to
                // the way.
                if let (Some(&a), Some(&b)) = (taken.first(), taken.get(1))
                    && let Some(d) = (b - a).try_normalize()
                {
                    let touch = a + side.away(d) * (r - off);
                    if self.allowed.contains_segment(touch, a) {
                        taken.insert(0, touch);
                    }
                }
                if taken.len() < 2 {
                    continue;
                }
                // A way is a move like any other: what it would take along
                // itself is counted before it is cut, and it goes no further
                // than where that is over the limit. The room's edge can lie
                // nearer the material than the way was asked to (the way
                // then runs along that edge), and what a slot left beside
                // itself can be a strip on its sides and millimetres wide at
                // its corners.
                let within = self.within_limit_along(&taken);
                if within < taken.len() {
                    self.hit(Guard::SmallOverLimit, 1, taken.get(within).copied());
                    taken.truncate(within);
                    if taken.len() < 2 {
                        continue;
                    }
                }
                // From its first bite to its last, as any pass is.
                let mut taken = asked_along(&taken, step);
                let bites = self.bites_along(&taken);
                let back: Vec<DVec2> = taken.drain(..bites.start).rev().collect();
                taken.truncate(bites.len());
                if taken.len() < 2 {
                    self.hit(Guard::SmallTakesNone, 1, back.last().copied());
                    continue;
                }
                let swept =
                    Region::around_polylines(std::slice::from_ref(&taken), r, self.p.swept_arc);
                let length = polyline_length(&taken);
                if others.intersection(&swept)?.area() > self.p.sliver * length {
                    self.hit(Guard::SmallTouchesOther, 1, taken.first().copied());
                    continue;
                }
                let gain = left.intersection(&swept)?.area();
                if gain <= self.p.sliver * length {
                    self.hit(Guard::SmallTakesNone, 1, taken.first().copied());
                    continue;
                }
                if length < 2.0 * r {
                    self.hit(Guard::ShortPasses, 1, taken.first().copied());
                    self.count(|g| g.short_removed += gain);
                }
                let pass = out.last().or_else(|| self.passes.last());
                let pass = pass.map_or_else(Vec::new, been_along);
                let mut arrive = match (from, taken.first()) {
                    (Some(from), Some(&b)) => self
                        .stay_route(from, b, (&pass, &back))?
                        .map_or(Arrive::Link, |via| Arrive::Stay { via }),
                    _ => Arrive::Link,
                };
                let mut down = None;
                if arrive == Arrive::Link
                    && let &[a, b, ..] = taken.as_slice()
                {
                    let away = side.away((b - a).normalize_or_zero());
                    down = self.come_down(a, away);
                    if down.is_none() {
                        self.hit(Guard::NoWayDown, 1, Some(a));
                        continue;
                    }
                }
                // What of the way there bites is cut as the pass is, not gone
                // through: where no place beside the way is clear of the stock,
                // it is come to through what it is there to take.
                if let Some(&first) = taken.first() {
                    let there = way_there(&arrive, from, down, first);
                    let there = asked_along(&there, self.p.longest);
                    let bites = self.bites_along(&there);
                    if !bites.is_empty() {
                        let mut whole = there.get(bites.start..).unwrap_or(&[]).to_vec();
                        whole.extend(taken.iter().skip(1));
                        if self.within_limit_along(&whole) < whole.len() {
                            self.hit(Guard::SmallOverLimit, 1, Some(first));
                            continue;
                        }
                        taken = whole;
                        if let Arrive::Stay { via } = &mut arrive {
                            let gone = polyline_length(there.get(..=bites.start).unwrap_or(&[]));
                            let mut along = 0.0;
                            let mut last = from;
                            via.retain(|&v| {
                                along += last.replace(v).map_or(0.0, |l| l.distance(v));
                                along < gone - 1e-9
                            });
                        }
                    }
                }
                if let Some(&first) = taken.first() {
                    self.cut_way(&way_there(&arrive, from, down, first));
                }
                let widths = self.widths_along(&taken);
                self.sure_cut(&taken);
                material = material.difference(&swept)?;
                from = taken.last().copied().or(from);
                let up = self.go_up(&taken, side);
                out.push(Pass {
                    down,
                    up,
                    ..Pass::read(arrive, taken, side, widths)
                });
                took = true;
                break;
            }
            if !took {
                break;
            }
        }
        Ok(out)
    }

    /// Along `way` until everything of `left` is in reach of where the tool
    /// has been, asked each tool's radius along it.
    fn until_in_reach(&self, left: &Region, way: Vec<DVec2>) -> Result<Vec<DVec2>, StrategyError> {
        let r = self.p.radius;
        let mut taken: Vec<DVec2> = Vec::new();
        let mut since = 0.0;
        for p in way {
            if let Some(&q) = taken.last() {
                since += q.distance(p);
            }
            taken.push(p);
            if since >= r {
                since = 0.0;
                let so_far =
                    Region::around_polylines(std::slice::from_ref(&taken), r, self.p.swept_arc);
                if all_in(left, &so_far, self.p)? {
                    break;
                }
            }
        }
        Ok(taken)
    }

    /// The ways round `material` `off` out from it, within where the tool
    /// may be, each with the material on `side`: the rings of where the tool
    /// may be within `off` of it, which run along the edge of that room where
    /// the tool may not stand so far out. Not the rings of the material grown
    /// by `off` cut to the room: where one lies along the room's edge, as round
    /// a strip a slot left that only that edge reaches, it crosses the edge at
    /// every chord and is cut into pieces a few millimetres long, each a pass
    /// of its own with a link to it (decision 0062). Cut to the room a few
    /// ticks in from its edge ([`Clearing::within`]).
    fn ways_round(
        &self,
        material: &Region,
        off: f64,
        side: Side,
    ) -> Result<Vec<Vec<DVec2>>, StrategyError> {
        // The material on the left of each ring round it.
        let room = material
            .offset(off, self.p.arc)
            .intersection(&self.within)?;
        Ok(room
            .rings()
            .iter()
            .map(|ring| {
                let mut way = ring.points().to_vec();
                if let Some(&first) = way.first() {
                    way.push(first);
                }
                if side == Side::Right {
                    way.reverse();
                }
                way
            })
            .filter(|way| way.len() >= 2)
            .collect())
    }

    /// How many points of `way` the tool may go along before it would take
    /// more than the limit: all of them where it never would. Asked as a
    /// step is, the width of the cut where the tool's edge stands in stock
    /// ahead of it, at each point of the way and between them no further
    /// apart than the shortest step, the way as far as there swept first.
    fn within_limit_along(&self, way: &[DVec2]) -> usize {
        let limit = self.p.wide(self.p.limit);
        let r = self.p.radius;
        for (k, m) in way.windows(2).enumerate() {
            let &[a, b] = m else { continue };
            let Some(h) = (b - a).try_normalize() else {
                continue;
            };
            let trail = way.get(..=k).unwrap_or(way);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let n = ((a.distance(b) / self.p.shortest).ceil() as usize).clamp(1, 64);
            for i in 1..=n {
                #[allow(clippy::cast_precision_loss)]
                let at = a.lerp(b, i as f64 / n as f64);
                let wide = self.stock.arcs_after(at, r, Some(h), trail, r).width(h, r);
                if wide > limit {
                    return k + 1;
                }
            }
        }
        way.len()
    }

    /// Which points of `way` are the pass along it: from where its first move
    /// that bites starts to where its last ends ([`Clearing::bites`]), each asked
    /// of the stock with those before it swept, which is then put back. None
    /// where none bites.
    fn bites_along(&mut self, way: &[DVec2]) -> std::ops::Range<usize> {
        let before = self.stock.hold();
        let mut pass: Option<(usize, usize)> = None;
        for (k, m) in way.windows(2).enumerate() {
            let &[a, b] = m else { continue };
            if self.bites(self.area_along(a, b), a.distance(b)) {
                pass = Some((pass.map_or(k, |p| p.0), k + 2));
            }
            self.stock.sweep(a, b, self.p.radius);
        }
        self.stock.rewind(before);
        pass.map_or(0..0, |(first, end)| first..end)
    }

    /// The width along itself of each move of `way`, a way along material
    /// narrower than the tool: the area each newly takes out of the stock,
    /// the cells it clears counted, the moves before it taken out first,
    /// over its length, short moves read together ([`stretched`]). Nothing
    /// for the first point, where the tool comes to it. The way is cut as it
    /// is read.
    fn widths_along(&mut self, way: &[DVec2]) -> Vec<Option<f64>> {
        let mut reads = vec![None];
        let Some(&first) = way.first() else {
            return Vec::new();
        };
        self.cut_swept(first, first);
        for m in way.windows(2) {
            let &[a, b] = m else { continue };
            let length = a.distance(b);
            if length <= 0.0 {
                reads.push(Some((0.0, 0.0)));
                continue;
            }
            reads.push(Some((self.cut_swept(a, b), length)));
        }
        stretched(&reads, self.p.joined)
    }

    /// How much stock has been taken out since this was last asked, by
    /// whatever cut it.
    fn taken(&mut self) -> f64 {
        std::mem::take(&mut self.taken)
    }

    /// Cut one pass, come to by `way` at the level ([`way_there`]; none where it
    /// is empty), from `start` heading along `dir`, with the material on
    /// `side`: step after step, each turned to hold the width of cut, until the
    /// material runs out or the next step would overload the tool. `entered`
    /// for a pass that begins where the tool went down, which may start
    /// heavily loaded. Empty where it cut nothing, or took no more than the
    /// record's tolerance: the sliver over its length. A pass
    /// that keeps points but takes nothing gives as little as one that keeps
    /// none, and its start, given up as one, is not found again. Fed from the
    /// cut, beside each point the largest share of the chip load a tooth
    /// takes on the move to it, the most of what is ahead of the tool going
    /// that way at its two ends and half way: none for the first, nor for the
    /// first move, as nothing was read where the pass starts; none at all
    /// where it is not fed from the cut.
    ///
    /// Each step is cut out of the bits as it is taken, so the next reads the
    /// stock as it then stands, and what a move takes along itself is the
    /// cells it cleared. So is the way there, which takes what thin stock it
    /// touches: put back with the pass where it is empty.
    fn pass(
        &mut self,
        way: &[DVec2],
        start: DVec2,
        dir: DVec2,
        side: Side,
        entered: bool,
    ) -> Result<Read, StrategyError> {
        if clock::told_walk() {
            eprintln!(
                "walk z {:.3} pass from {:.4} {:.4} heading {:.1} side {side:?} entered {entered}",
                self.z,
                start.x,
                start.y,
                dir.y.atan2(dir.x).to_degrees()
            );
        }
        // How the stock stood before, and as each point was come to, to go back
        // to. Where the tool stands as the pass starts is cut.
        let before = self.stock.hold();
        self.cut_way(way);
        self.taken = 0.0;
        self.cut_swept(start, start);
        let mut stood = vec![self.stock.swept_so_far()];
        let mut points = vec![start];
        let mut leads: Vec<Option<f64>> = vec![None];
        let mut reads: Vec<Option<(f64, f64)>> = vec![None];
        // Whether a step before found where this one starts: nothing is read
        // where the pass starts.
        let mut behind = false;
        let mut at = start;
        let mut heading = dir;
        let mut step = self.p.shortest;
        let mut air = 0.0;
        let mut lenient = if entered { 2.0 * self.p.radius } else { 0.0 };
        // How far it has gone engaged, as it measures, since the material
        // last went down by more than a sliver's width along the way, and
        // where that was: what it touches can be a sliver no sweep takes, and
        // a pass that takes nothing is over, however engaged it says it is.
        // Going through air is the air's to end, above.
        let (mut idle, mut last_taken) = (0.0, 0);
        // How far it has gone engaged since that was last looked at, and how far
        // it has gone at all since then.
        let mut since = 0.0;
        let mut gone = 0.0;
        let mut orbit = Orbit::default();
        self.orbited = false;
        // What it ran into, counted as it goes and told at its end: it does not
        // change the pass.
        let mut g = Guards::default();
        let mut tried = Tried::default();
        let (band, limit, air_width) =
            (self.p.band(), self.p.wide(self.p.limit), self.p.air_width());
        while self.steps < MAX_STEPS {
            self.steps += 1;
            let tries = Cell::new(Clock::default());
            let w = Sight {
                stock: &self.stock,
                allowed: &self.allowed_index,
                tries: &tries,
            };
            let steering = Instant::now();
            // A step that finds no way on is halved and tried again, down to
            // the shortest, before the pass ends, as a step is halved where it
            // turns. Lengthened where it ran straight, a step from the edge of
            // where the tool may be can reach across all the room beside it,
            // so that every heading tried leaves the room: a strip narrower
            // than the load, which a pass turns hard toward onto that edge,
            // was taken a couple of millimetres a pass (decision 0062).
            let asked = step;
            let mut found = choose(
                &w,
                at,
                heading,
                side,
                step,
                lenient > 0.0,
                self.p,
                &mut tried,
            );
            g.hit(Guard::WrongWay, tried.wrong_way, Some(at.extend(self.z)));
            while found.is_none() && step > self.p.shortest {
                g.hit(Guard::HalvedNoWay, 1, Some(at.extend(self.z)));
                g.hit(
                    Guard::AtShortest,
                    u64::from(step * SHORTER < self.p.shortest),
                    Some(at.extend(self.z)),
                );
                step = (step * SHORTER).max(self.p.shortest);
                found = choose(
                    &w,
                    at,
                    heading,
                    side,
                    step,
                    lenient > 0.0,
                    self.p,
                    &mut tried,
                );
                g.hit(Guard::WrongWay, tried.wrong_way, Some(at.extend(self.z)));
            }
            // Leniently, what would have been chosen steered strictly, to
            // count whether the leniency changed it.
            if lenient > 0.0 {
                g.hit(Guard::LenientSteps, 1, Some(at.extend(self.z)));
                let mut strict_step = asked;
                let mut strict_tried = Tried::default();
                let mut strict = choose(
                    &w,
                    at,
                    heading,
                    side,
                    strict_step,
                    false,
                    self.p,
                    &mut strict_tried,
                );
                while strict.is_none() && strict_step > self.p.shortest {
                    strict_step = (strict_step * SHORTER).max(self.p.shortest);
                    strict = choose(
                        &w,
                        at,
                        heading,
                        side,
                        strict_step,
                        false,
                        self.p,
                        &mut strict_tried,
                    );
                }
                let same = match (&found, &strict) {
                    (Some(a), Some(b)) => a.at == b.at,
                    (None, None) => true,
                    _ => false,
                };
                g.hit(
                    Guard::LenientUsed,
                    u64::from(!same),
                    Some(at.extend(self.z)),
                );
            }
            self.clocked(|c| &mut c.steer, steering);
            {
                let mut c = self.clocks.get();
                c.tries += tries.get();
                self.clocks.set(c);
            }
            let Some(chosen) = found else {
                self.overloads += 1;
                g.hit(
                    Guard::OverloadLeftRoom,
                    u64::from(tried.left_room),
                    Some(at.extend(self.z)),
                );
                g.hit(
                    Guard::OverloadWrongWay,
                    u64::from(tried.wrong_way > 0),
                    Some(at.extend(self.z)),
                );
                g.hit(
                    Guard::OverloadOverLimit,
                    u64::from(tried.over_limit),
                    Some(at.extend(self.z)),
                );
                break;
            };
            g.hit(
                Guard::HarderAway,
                u64::from(tried.harder_away),
                Some(at.extend(self.z)),
            );
            g.hit(
                Guard::UnderTargetTaken,
                u64::from(tried.turned_most),
                Some(at.extend(self.z)),
            );
            g.hit(
                Guard::OverTargetTaken,
                u64::from(tried.over_target),
                Some(at.extend(self.z)),
            );
            g.hit(
                Guard::SearchSpent,
                u64::from(tried.spent),
                Some(at.extend(self.z)),
            );
            g.hit(
                Guard::OverTarget,
                u64::from(chosen.load > band.2),
                Some(at.extend(self.z)),
            );
            g.hit(
                Guard::OverLimit,
                u64::from(chosen.most > limit),
                Some(at.extend(self.z)),
            );
            g.hit(
                Guard::LenientOverLimit,
                u64::from(lenient > 0.0 && chosen.most > limit),
                Some(at.extend(self.z)),
            );
            if clock::told_walk() {
                let length = at.distance(chosen.at);
                let swept = self.area_along(at, chosen.at) / length.max(1e-12);
                let parted = (swept - chosen.load).abs() > 0.25 * band.0;
                eprintln!(
                    "walk z {:.3} step {} at {:.4} {:.4} heading {:.1} turn {:.1} length {:.4} width {:.4} most {:.4} along {:.4} target {:.4} limit {:.4} arc {:.3} right {:.3} left {:.3} lead {:.2} flags{}{}{}{}{}{}",
                    self.z,
                    points.len(),
                    at.x,
                    at.y,
                    chosen.heading.y.atan2(chosen.heading.x).to_degrees(),
                    chosen.turn.to_degrees(),
                    length,
                    chosen.load,
                    chosen.most,
                    swept,
                    band.0,
                    limit,
                    chosen.engagement,
                    chosen.engaged.sides(chosen.heading).0,
                    chosen.engaged.sides(chosen.heading).1,
                    chosen.engaged.lead(chosen.heading),
                    if tried.turned_most {
                        " turned_most"
                    } else {
                        ""
                    },
                    if tried.harder_away {
                        " harder_away"
                    } else {
                        ""
                    },
                    if tried.over_target {
                        " over_target"
                    } else {
                        ""
                    },
                    if tried.spent { " spent" } else { "" },
                    if tried.left_room { " left_room" } else { "" },
                    if parted { " PARTED" } else { "" },
                );
            }
            g.largest = g.largest.max(chosen.engagement);
            // Fed from the cut, the chip along the move: the most of what is
            // ahead of the tool going its way where it starts, half way, and
            // where it ends. Half way matters where the move is a chord of a
            // way round: between its ends it bites deeper than at them.
            let lead = (behind && self.p.feed_from_cut).then(|| {
                let h = chosen.heading;
                let lead = |p: DVec2| w.stock.arcs(p, self.p.radius, Some(h)).lead(h);
                lead(at)
                    .max(lead((at + chosen.at) * 0.5))
                    .max(chosen.engaged.lead(h))
            });
            orbit.step(heading, chosen.heading, step);
            if chosen.load >= band.1 {
                orbit.fed();
            }
            // The step that closes the circle is neither cut nor kept.
            if orbit.closes(chosen.at, self.p.radius, self.p.shortest) {
                self.orbited = true;
                g.hit(Guard::Orbits, 1, Some(chosen.at.extend(self.z)));
                if clock::told_walk() {
                    eprintln!(
                        "walk z {:.3} orbit closed at {:.4} {:.4}",
                        self.z, chosen.at.x, chosen.at.y,
                    );
                }
                break;
            }
            // What the move takes along itself, as it is cut: what its feed
            // is held to where it is wider than the load.
            let length = at.distance(chosen.at);
            let area = self.cut_swept(at, chosen.at);
            at = chosen.at;
            heading = chosen.heading;
            points.push(at);
            leads.push(lead);
            reads.push(Some((area, length)));
            stood.push(self.stock.swept_so_far());
            behind = true;
            orbit.mark(at);
            gone += step;
            lenient -= step;
            // Where it last took more than a sliver's width: not where the
            // stretch it was asked over ended, which can take less than that in
            // all and yet hold the move that takes the last of a pass's stock.
            if self.bites(area, length) {
                last_taken = points.len() - 1;
            }
            // Air is a move that takes nothing at its points or between them: a
            // piece shorter than the move can stand clear of both.
            if chosen.most < air_width && area <= air_width * length {
                air += step;
                if air > self.p.radius {
                    g.hit(Guard::AirEnds, 1, Some(at.extend(self.z)));
                    break;
                }
            } else {
                air = 0.0;
                since += step;
            }
            if chosen.turn.abs() > TURNING {
                g.hit(Guard::TurnShortened, 1, Some(at.extend(self.z)));
                g.hit(
                    Guard::AtShortest,
                    u64::from(step * SHORTER < self.p.shortest),
                    Some(at.extend(self.z)),
                );
            } else if chosen.turn.abs() < STRAIGHT {
                g.hit(Guard::StraightLengthened, 1, Some(at.extend(self.z)));
                g.hit(
                    Guard::AtLongest,
                    u64::from(step * LONGER > self.p.longest),
                    Some(at.extend(self.z)),
                );
            }
            step = step_after(step, chosen.turn, self.p);
            // Every radius gone, whether it is still taking anything.
            if gone > self.p.radius {
                gone = 0.0;
                let taken = self.taken();
                if taken > self.p.sliver * since {
                    idle = 0.0;
                } else {
                    idle += since;
                    if idle > self.p.radius {
                        g.hit(Guard::IdleEnds, 1, Some(at.extend(self.z)));
                        break;
                    }
                }
                since = 0.0;
            }
        }
        points.truncate(last_taken + 1);
        leads.truncate(last_taken + 1);
        reads.truncate(last_taken + 1);
        // A pass that took no more than the tolerance is given up whole: the
        // sliver over its length, or over a tool radius where it is shorter. Of
        // what it keeps, both: not how far it went on rubbing past its last
        // bite, which would weigh against a pass that took the last of a corner.
        let took: f64 = reads.iter().flatten().map(|&(area, _)| area).sum();
        if took <= self.p.sliver * polyline_length(&points).max(self.p.radius) {
            points.clear();
            leads.clear();
            reads.clear();
        }
        // What the path does not keep is not cut: the stock goes back to how it
        // stood where the pass now ends, or, given up whole, as it began.
        let kept = stood.get(last_taken).filter(|_| points.len() >= 2);
        self.stock.rewind(kept.copied().unwrap_or(before));
        if points.len() >= 2 {
            self.sure_cut(&points);
        }
        let widths = stretched(&reads, self.p.joined);
        if points.len() >= 2 && polyline_length(&points) < 2.0 * self.p.radius {
            g.hit(Guard::ShortPasses, 1, Some(at.extend(self.z)));
            g.short_removed += took;
        }
        self.count(|all| *all += g);
        Ok(if points.len() >= 2 {
            (points, leads, widths)
        } else {
            (Vec::new(), Vec::new(), Vec::new())
        })
    }
}

/// The way the tool goes at the level to where a pass starts, `first`, come to
/// as `arrive` says: across from where it is, `at`, or from where it rises, or
/// from where it comes `down` beside it. Empty where it goes none.
fn way_there(arrive: &Arrive, at: Option<DVec2>, down: Option<DVec2>, first: DVec2) -> Vec<DVec2> {
    match (arrive, at, down) {
        (Arrive::Stay { via }, Some(from), _) => [&[from], via.as_slice(), &[first]].concat(),
        (Arrive::Rise { at, via, .. }, ..) => [&[*at], via.as_slice(), &[first]].concat(),
        (Arrive::Link, _, Some(down)) => vec![down, first],
        _ => Vec::new(),
    }
}

/// Where the tool has been along at the level to the end of `pass`: the way it
/// came to it by, where it stayed down, and the pass.
fn been_along(pass: &Pass) -> Vec<DVec2> {
    match &pass.arrive {
        Arrive::Stay { via } | Arrive::Rise { via, .. } => [via.as_slice(), &pass.points].concat(),
        _ => pass.points.clone(),
    }
}

/// The start of a pass that cut nothing: where the tool stood, and which way
/// from there the stock it touched was.
#[derive(Debug, Clone, Copy)]
struct Dead {
    at: DVec2,
    toward: DVec2,
}

impl Dead {
    fn new(at: DVec2, heading: DVec2, side: Side) -> Self {
        Self {
            at,
            toward: -side.away(heading),
        }
    }

    /// Whether a pass of a tool of `radius` from `p`, heading along `heading`
    /// with the stock on `side`, is the one that cut nothing from here: it
    /// begins no further from here than `step`, the shortest step a pass
    /// takes, and touches stock no further than that from what this touched.
    /// Both: in a channel little wider than the tool, starts on its two walls
    /// stand nearly at one place, and a thin ridge is touched at nearly one
    /// place from its two sides. One further off is a pass of its own, though it
    /// touches the same stretch of stock: begun where the stretch does, it can
    /// take all of it, where one begun part way along took too little to keep.
    fn is(&self, p: DVec2, heading: DVec2, side: Side, radius: f64, step: f64) -> bool {
        let there = Self::new(p, heading, side);
        let touched = |d: &Self| d.at + d.toward * radius;
        self.at.distance(p) < step && touched(self).distance(touched(&there)) < step
    }
}

/// `way`, a slot's line, turned so its ramp starts nearest `near`: round,
/// where it `closes` (its last point its first), from its point nearest,
/// put in where that falls between two; along it, from the end nearest as
/// the ramp, `first(length)` says, starts from its first point or its last.
/// As it is where nothing ramps.
fn from_nearest(
    way: Vec<DVec2>,
    closes: bool,
    near: DVec2,
    first: impl Fn(f64) -> bool,
    ramps: bool,
) -> Vec<DVec2> {
    if !ramps || way.len() < 2 {
        return way;
    }
    if closes {
        // Its ring without the repeated first point, and where along it is
        // nearest.
        let ring: Vec<DVec2> = way.get(..way.len() - 1).unwrap_or(&[]).to_vec();
        let n = ring.len();
        let mut best: Option<(f64, usize, DVec2)> = None;
        for k in 0..n {
            let (Some(&a), Some(&b)) = (ring.get(k), ring.get((k + 1) % n)) else {
                continue;
            };
            let p = closest_on_segment(near, a, b);
            let d = p.distance(near);
            if best.is_none_or(|(e, ..)| d < e - 1e-12) {
                best = Some((d, k, p));
            }
        }
        let Some((_, k, p)) = best else {
            return way;
        };
        let mut out = vec![p];
        out.extend((1..=n).filter_map(|i| ring.get((k + i) % n).copied()));
        out.push(p);
        out.dedup_by(|a, b| a.distance(*b) < 1e-9);
        if out.first() != out.last()
            && let Some(&f) = out.first()
        {
            out.push(f);
        }
        return out;
    }
    let (Some(&a), Some(&b)) = (way.first(), way.last()) else {
        return way;
    };
    let starts_first = first(polyline_length(&way));
    // Where the ramp starts: the first point, or the last.
    let start_near_first = a.distance(near) <= b.distance(near);
    if start_near_first == starts_first {
        way
    } else {
        way.into_iter().rev().collect()
    }
}

/// The point of the segment `a`–`b` nearest `p`.
fn closest_on_segment(p: DVec2, a: DVec2, b: DVec2) -> DVec2 {
    let d = b - a;
    let l = d.length_squared();
    if l <= 1e-18 {
        return a;
    }
    a + d * ((p - a).dot(d) / l).clamp(0.0, 1.0)
}

/// The most times round material narrower than the tool is gone, each the
/// load further in: far more than such material needs.
const SMALL_ROUNDS: usize = 64;

/// Whether a pass is going round on the spot, from how far it has gone, how
/// far its heading has turned and where it was, at each step within the
/// tool's radius back. A pass that turns a full circle in less than that
/// without once taking the load, and comes back to within a step of where
/// the circle began, is going round on the spot: in material too narrow to
/// load the tool, turning as hard as it may toward it at every step at the
/// shortest step, it goes round a polygon a fraction of a millimetre across,
/// again and again. A loop in a narrow slot turns as tightly, and may take
/// less than the load all the way round, but moves on.
#[derive(Debug, Default)]
struct Orbit {
    /// How far it had gone and turned, and where it was, at each step kept.
    turns: VecDeque<(f64, f64, DVec2)>,
    /// How far it has gone.
    gone: f64,
    /// How far its heading has turned, counter-clockwise positive.
    turned: f64,
    /// How far it had gone when it last took the load.
    fed: f64,
}

impl Orbit {
    /// A step `length` long, its heading turned from `from` to `to`.
    fn step(&mut self, from: DVec2, to: DVec2, length: f64) {
        self.turned += from.perp_dot(to).atan2(from.dot(to));
        self.gone += length;
    }

    /// The step just made took the load.
    fn fed(&mut self) {
        self.fed = self.gone;
    }

    /// Whether the step just made, to `at`, closes a circle: one turned in
    /// less than `radius` along the pass since it last took the load, coming
    /// back to within `near` of where it began. Steps further back than
    /// `radius` are forgotten.
    fn closes(&mut self, at: DVec2, radius: f64, near: f64) -> bool {
        let gone = self.gone;
        while self.turns.front().is_some_and(|&(g, ..)| gone - g > radius) {
            self.turns.pop_front();
        }
        self.turns.iter().any(|&(g, t, p)| {
            g >= self.fed && (self.turned - t).abs() >= TAU && p.distance(at) < near
        })
    }

    /// The step just made, to `at`, kept.
    fn mark(&mut self, at: DVec2) {
        self.turns.push_back((self.gone, self.turned, at));
    }
}

/// `ways` nearest `from` first, by where each starts, one that goes all the
/// way round turned to start at its point nearest `from`.
fn nearest_first(ways: Vec<Vec<DVec2>>, from: DVec2) -> Vec<Vec<DVec2>> {
    let mut ways: Vec<(f64, Vec<DVec2>)> = ways
        .into_iter()
        .map(|way| {
            let way: Vec<DVec2> = if closes(&way) {
                let start = nearest_to(&way, Some(from));
                let ring = way.get(..way.len() - 1).unwrap_or(&[]);
                ring.iter()
                    .skip(start)
                    .chain(ring.iter().take(start + 1))
                    .copied()
                    .collect()
            } else {
                way
            };
            let d = way.first().map_or(f64::INFINITY, |p| p.distance(from));
            (d, way)
        })
        .collect();
    ways.sort_by(|a, b| a.0.total_cmp(&b.0));
    ways.into_iter().map(|(_, way)| way).collect()
}

/// Whether all of `material` worth a pass is within `swept`.
fn all_in(material: &Region, swept: &Region, p: &LevelParams) -> Result<bool, StrategyError> {
    Ok(material
        .difference(swept)?
        .offset(-p.sliver, p.coarse)
        .is_empty())
}

/// The pieces of `region`, nearest `from` first, or in their own order
/// without a `from`.
fn nearest_pieces(region: &Region, from: Option<DVec2>) -> Vec<Region> {
    let mut pieces = region.pieces();
    if from.is_some() {
        pieces.sort_by(|a, b| depth_from(b, from).total_cmp(&depth_from(a, from)));
    }
    pieces
}

/// How deep in `piece` `from` is, negative outside it: the nearer, the
/// greater. Nought without a `from`.
fn depth_from(piece: &Region, from: Option<DVec2>) -> f64 {
    from.map_or(0.0, |f| piece.depth_at(f))
}

/// The point of `points` nearest `from`, by its place: the first without a
/// `from`.
fn nearest_to(points: &[DVec2], from: Option<DVec2>) -> usize {
    let Some(from) = from else {
        return 0;
    };
    points
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.distance(from).total_cmp(&b.1.distance(from)))
        .map_or(0, |(k, _)| k)
}

/// How near `material` the way `way` comes, its tool's centre: anywhere
/// along it, and along its pieces further than `keep` from both of `ends`,
/// where it leaves one pass and comes to the next. No more than twice `keep`
/// is looked for: further is said as that.
fn link_clearance(
    material: &LevelStock,
    way: &[DVec2],
    (from, to): (DVec2, DVec2),
    keep: f64,
) -> (f64, f64) {
    let (mut whole, mut between) = (f64::INFINITY, f64::INFINITY);
    for w in way.windows(2) {
        let [a, b] = w else { continue };
        whole = whole.min(material.nearest(*a, *b, 2.0 * keep, 0.0));
        for (p, q) in away_from(*a, *b, &[from, to], keep) {
            between = between.min(material.nearest(p, q, 2.0 * keep, 0.0));
        }
    }
    (whole, between)
}

/// The pieces of the segment `a`–`b`, each with how near the material it
/// may come there: within `keep` of one of `ends`, each with how near that
/// end may be, the least of those it is within (`Some`), and elsewhere as
/// far as `keep` (`None`).
fn zones(a: DVec2, b: DVec2, ends: &[(DVec2, f64)], keep: f64) -> Vec<(DVec2, DVec2, Option<f64>)> {
    let d = b - a;
    // Where along it each end's zone begins and ends.
    let spans: Vec<(f64, f64, f64)> = ends
        .iter()
        .filter_map(|&(c, near)| {
            let f = a - c;
            let (qa, qb, qc) = (
                d.length_squared(),
                2.0 * f.dot(d),
                f.length_squared() - keep * keep,
            );
            if qa <= 1e-18 {
                return (qc < 0.0).then_some((0.0, 1.0, near));
            }
            let disc = qb * qb - 4.0 * qa * qc;
            if disc <= 0.0 {
                return None;
            }
            let root = disc.sqrt();
            let (t0, t1) = ((-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa));
            (t1 > 0.0 && t0 < 1.0).then_some((t0.max(0.0), t1.min(1.0), near))
        })
        .collect();
    let mut cuts: Vec<f64> = vec![0.0, 1.0];
    for &(s, e, _) in &spans {
        cuts.extend([s, e]);
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
    cuts.windows(2)
        .filter_map(|w| match w {
            [s, e] if e - s > 1e-12 => Some((*s, *e)),
            _ => None,
        })
        .map(|(s, e)| {
            let mid = 0.5 * (s + e);
            let near = spans
                .iter()
                .filter(|&&(s0, e0, _)| mid > s0 && mid < e0)
                .map(|&(_, _, n)| n)
                .reduce(f64::min);
            (a + d * s, a + d * e, near)
        })
        .collect()
}

/// The pieces of the segment `a`–`b` further than `distance` from every one of
/// `ends`.
fn away_from(a: DVec2, b: DVec2, ends: &[DVec2], distance: f64) -> Vec<(DVec2, DVec2)> {
    let d = b - a;
    let dd = d.length_squared();
    let mut keep: Vec<(f64, f64)> = vec![(0.0, 1.0)];
    for &c in ends {
        // Where along it it is within the distance of `c`: |a + t d - c| < r.
        let f = a - c;
        let (qa, qb, qc) = (dd, 2.0 * f.dot(d), f.length_squared() - distance * distance);
        let (t0, t1) = if qa <= 1e-18 {
            if qc < 0.0 { (0.0, 1.0) } else { continue }
        } else {
            let disc = qb * qb - 4.0 * qa * qc;
            if disc <= 0.0 {
                continue;
            }
            let root = disc.sqrt();
            ((-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa))
        };
        keep = keep
            .into_iter()
            .flat_map(|(s, e)| {
                [(s, e.min(t0)), (s.max(t1), e)]
                    .into_iter()
                    .filter(|(s, e)| e - s > 1e-9)
            })
            .collect();
    }
    keep.into_iter()
        .map(|(s, e)| (a + d * s, a + d * e))
        .collect()
}

/// Why a leg of a link staying down was refused: the first test it failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refused {
    /// It would leave where the tool may be.
    LeftRoom,
    /// It would bring the tool into what is left worth a pass.
    Near,
    /// Between the passes it joins, it would come nearer the material than
    /// the tool and the clearance.
    Clearance,
}

/// Why no way round was found ([`route`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoRoute {
    /// No corner lay within the length allowed.
    NoCorner,
    /// No place beside where it starts, or beside the pass back from there, was
    /// one the tool may go to, or none it could go on to from there led out,
    /// however long ([`Lattice::way`]).
    NoPlace,
    /// None was found, and some leg tried, but the straight one, was refused.
    LegRefused,
    /// None was found for another reason: every way by the corners too long.
    Other,
}

/// The shortest way from `from` to `to` no longer than `most`, by corners of
/// `free` that `known` says are so, each leg `clear`; the corners it turns
/// at, or why there is none.
///
/// The shortest way round what stands between bends only where the region it
/// keeps to turns away from itself, so those are its corners, a little inside
/// it ([`taut_corners`]). Every corner is a candidate whose way through it,
/// `|from − v| + |v − to|`, is no longer than `most`: as many as the stay-down
/// distance and the part make, and no more. The search is a shortest path
/// over them, each leg asked only when it could make a way short enough, and
/// ends because they are finitely many: each is settled once.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn route(
    free: &Region,
    from: DVec2,
    to: DVec2,
    most: f64,
    p: &LevelParams,
    known: impl Fn(DVec2) -> bool,
    clear: impl Fn(DVec2, DVec2) -> bool,
) -> Result<Vec<DVec2>, NoRoute> {
    // Off the edge by the precision free is drawn to, its outline simplified
    // and its arcs drawn to `coarse`: a corner so far inside it is inside it,
    // and a chord between two of a curve's falling short of it by no more
    // stays inside it. And the clearance the link keeps off the material.
    let margin = p.coarse;
    let inside = free.offset(-(margin + p.stay_down_clearance), p.coarse);
    let mut corners: Vec<(f64, DVec2)> = inside
        .rings()
        .iter()
        .flat_map(|ring| taut_corners(ring.points(), margin))
        .map(|v| (from.distance(v) + v.distance(to), v))
        .filter(|&(via, v)| via <= most && known(v))
        .collect();
    corners.sort_by(|a, b| a.0.total_cmp(&b.0));
    let no_corner = corners.is_empty();
    // From, to, then the corners; the shortest way, best first, each leg asked
    // only when it could make a way short enough.
    let nodes: Vec<DVec2> = [from, to]
        .into_iter()
        .chain(corners.into_iter().map(|(_, v)| v))
        .collect();
    let n = nodes.len();
    let mut best = vec![f64::INFINITY; n];
    let mut came: Vec<Option<usize>> = vec![None; n];
    let mut done = vec![false; n];
    if let Some(b) = best.first_mut() {
        *b = 0.0;
    }
    // Why there is none, where there is none: no corner, a leg other than
    // the straight one refused, or else every way too long.
    let mut leg_refused = false;
    let none = |leg_refused: bool| {
        Err(if no_corner {
            NoRoute::NoCorner
        } else if leg_refused {
            NoRoute::LegRefused
        } else {
            NoRoute::Other
        })
    };
    loop {
        // The nearest not done, by the way so far and straight on from it.
        let next = (0..n)
            .filter(|&k| !done.get(k).copied().unwrap_or(true))
            .filter_map(|k| {
                let g = *best.get(k)?;
                let v = *nodes.get(k)?;
                g.is_finite().then_some((k, g + v.distance(to)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((u, _)) = next else {
            return none(leg_refused);
        };
        if u == 1 {
            break;
        }
        if let Some(d) = done.get_mut(u) {
            *d = true;
        }
        let (Some(&at), Some(&g)) = (nodes.get(u), best.get(u)) else {
            return none(leg_refused);
        };
        for w in 1..n {
            let (Some(&v), Some(&was), Some(&finished)) = (nodes.get(w), best.get(w), done.get(w))
            else {
                continue;
            };
            let through = g + at.distance(v);
            if finished || through >= was || through + v.distance(to) > most {
                continue;
            }
            if !clear(at, v) {
                leg_refused |= (u, w) != (0, 1);
            } else {
                if let Some(b) = best.get_mut(w) {
                    *b = through;
                }
                if let Some(c) = came.get_mut(w) {
                    *c = Some(u);
                }
            }
        }
    }
    // Back from `to`, the corners on the way.
    let mut via = Vec::new();
    let mut k = came.get(1).copied().flatten();
    while let Some(c) = k {
        if c == 0 {
            break;
        }
        let Some(&corner) = nodes.get(c) else {
            return none(leg_refused);
        };
        via.push(corner);
        k = came.get(c).copied().flatten();
    }
    via.reverse();
    Ok(via)
}

/// The corners of the ring `pts`, its region on its left, that a shortest
/// way round what stands outside it may bend at: where it turns right, away
/// from itself. A run of such turns, a curve round what stands, is kept at
/// its two ends, where a way round meets it and leaves it, and between them
/// at as few as keep the chord from one kept to the next within `margin` of
/// every point of the ring between: a way round along the curve by them
/// falls short of the curve by no more (decision 0066). On a curve of radius
/// `r` that is one each `√(8 r margin)` or so along it.
fn taut_corners(pts: &[DVec2], margin: f64) -> Vec<DVec2> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let at = |i: usize| pts.get(i % n).copied().unwrap_or(DVec2::ZERO);
    let right = |i: usize| turn(at(i + n) - at(i + n - 1), at(i + 1) - at(i + n)) < 0.0;
    // From a vertex that does not turn right, so no run is split where the
    // ring starts; a ring that turns right all round is one run of its own.
    let start = (0..n).find(|&i| !right(i));
    let order: Vec<usize> = match start {
        Some(s) => (1..=n).map(|k| (s + k) % n).collect(),
        None => (0..n).collect(),
    };
    let mut out = Vec::new();
    let mut run: Vec<usize> = Vec::new();
    let close = |run: &mut Vec<usize>, out: &mut Vec<DVec2>| {
        let (Some(&first), Some(&last)) = (run.first(), run.last()) else {
            return;
        };
        out.push(at(first));
        let mut kept = 0;
        for k in 2..run.len() {
            // Whether the chord from the last kept to the `k`th keeps within
            // the margin of every point between.
            let (Some(&a), Some(&b)) = (run.get(kept), run.get(k)) else {
                continue;
            };
            let (pa, pb) = (at(a), at(b));
            let within = run
                .get(kept + 1..k)
                .unwrap_or(&[])
                .iter()
                .all(|&m| distance_to_segment(at(m), pa, pb) <= margin);
            if !within {
                kept = k - 1;
                if let Some(&c) = run.get(kept) {
                    out.push(at(c));
                }
            }
        }
        if last != first && run.get(kept) != Some(&last) {
            out.push(at(last));
        }
        run.clear();
    };
    for i in order {
        if right(i) {
            run.push(i);
        } else {
            close(&mut run, &mut out);
        }
    }
    close(&mut run, &mut out);
    out
}

/// The width along itself of each move whose area newly taken and length are
/// `reads`: its area over its length. A move no longer than `resolution`, the
/// arc tolerance the record is drawn to, cannot be read alone, as the record
/// cannot tell so short a move from the disc the tool stands in: it is read
/// together with the moves after it, until their stretch is longer than
/// that or the moves end, and every move of the stretch takes the stretch's
/// width, its area over its length. A move not read ends a stretch. Nothing
/// where nothing was read, or the stretch went nowhere.
pub(super) fn stretched(reads: &[Option<(f64, f64)>], resolution: f64) -> Vec<Option<f64>> {
    let mut widths = vec![None; reads.len()];
    let mut stretch: Vec<usize> = Vec::new();
    let (mut area, mut length) = (0.0, 0.0);
    let mut close = |stretch: &mut Vec<usize>, area: &mut f64, length: &mut f64| {
        if *length > 0.0 {
            for &k in stretch.iter() {
                if let Some(w) = widths.get_mut(k) {
                    *w = Some(*area / *length);
                }
            }
        }
        stretch.clear();
        (*area, *length) = (0.0, 0.0);
    };
    for (k, read) in reads.iter().enumerate() {
        let Some((a, l)) = *read else {
            close(&mut stretch, &mut area, &mut length);
            continue;
        };
        stretch.push(k);
        (area, length) = (area + a, length + l);
        if length > resolution {
            close(&mut stretch, &mut area, &mut length);
        }
    }
    close(&mut stretch, &mut area, &mut length);
    widths
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]
mod tests;
