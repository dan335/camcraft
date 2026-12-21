//! One level cleared: passes steered through what is left, each started
//! where the tool can stand, and linked.

use std::cell::Cell;
use std::collections::VecDeque;
use std::time::Instant;

use camcraft_geom::arc::turn;
use camcraft_geom::contour::simplify;
use camcraft_geom::mesh::distance_to_segment;
use camcraft_geom::timer::Clock;

use super::steer::{Tried, choose, clear_of, inside_by};
use super::tiles::{Tiles, Window};
use super::*;

/// A pass as it was cut: its points, and point by point what was read of the
/// move to each, the chip ahead of the tool where fed from the cut and the
/// width the move takes along itself.
type Read = (Vec<DVec2>, Vec<Option<f64>>, Vec<Option<f64>>);

// The numbers a level's clearing works with. Where no reason is given, the
// value was set by trial when it was written, and none is recorded.

/// A place a pass starts nearer than this to one where an earlier started,
/// in tool radii, is the same start: one that cut nothing, or went round on
/// the spot there twice, is not started again (decision 0036).
const SAME_START_RADII: f64 = 0.25;

/// How far each way of the tool, in tool radii, the next pass is looked for
/// first, and then [`FURTHER_RADII`], before the whole level: every
/// question between passes is asked near the tool first (decision 0007).
const NEAR_RADII: f64 = 8.0;

/// How far each way of the tool, in tool radii, the next pass is looked for
/// where it is not within [`NEAR_RADII`].
const FURTHER_RADII: f64 = 32.0;

/// How many of a ring's first points are looked at for one off the
/// material, to start the ring from where no stretch along it is split.
const OFF_CORNERS: usize = 64;

/// How many slivers, and arc tolerances, past the tool a region read about a
/// point is taken for a margin: what is said of a point within the tool and
/// it, and how far a tile's growth reads the material round it.
const MARGIN: f64 = 4.0;

/// How many of the longest steps past the tool's reach the window holds
/// round where a step starts.
const WINDOW_STEPS: f64 = 3.0;

/// How much bigger each way the window is made than it must be, in tool
/// radii, so it serves many steps before it is made again.
const WINDOW_RADII: f64 = 4.0;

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
    /// Where the tool may be, in tiles.
    room: Tiles,
    /// A little inside it, off its edges, in tiles: where the edge of the free
    /// region is material's, not a wall's.
    inner: Tiles,
    /// All of `inner`, which never changes, put together once.
    whole_inner: Region,
    /// Material still standing, less what `trail` has swept.
    uncut: Tiles,
    /// Fed from the cut, the material as it may stand: what has been swept
    /// taken out drawn never past what was, so more than `uncut`, never less
    /// than stands; what a move is vouched in air against ([`Clearing::vouched`]). None where it is not fed from the cut, or what stands as
    /// the level starts is not known so (rest machining).
    may_stand: Option<Tiles>,
    /// The material worth a pass grown by the tool's radius, where the tool
    /// may not stand ([`Clearing::situation`]), tile by tile of `uncut`, each
    /// once worked out and until a cut comes within reach of it: growing the
    /// whole level's every time it is asked for is most of a large level's
    /// work.
    grown: Vec<Option<Region>>,
    /// Swept since the material was last brought up to date, the last point
    /// where the tool is.
    trail: Vec<DVec2>,
    trail_length: f64,
    /// Room for the trail and the step being tried, kept from step to step.
    trying: Vec<DVec2>,
    window: Option<Window>,
    passes: Vec<Pass>,
    helixes: Vec<(DVec2, f64)>,
    /// Where passes have started that cut nothing.
    dead: Vec<DVec2>,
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
    /// How much of the material the window holds every flush has taken out
    /// since it was last asked ([`Clearing::taken`]).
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
    /// What its kinds of work took, timed as it goes, through `&self` too,
    /// and given to the run's meters as the level ends (decision 0126).
    clocks: Cell<Clocks>,
    /// Where there was no room to go down, the room the tool's centre had:
    /// its area, widest width and middle line's length.
    no_room_room: (f64, f64, f64),
    /// Where steps the path does not keep swept the material, a pass's end in
    /// air or taking nothing cut off it, drawn erring outward: what they swept
    /// is out of the material as it may stand ([`Clearing::may_stand`]) but may
    /// still stand, so no move is vouched in air whose tool meets one
    /// (decision 0070). Each with its box, lower and upper corner.
    ghosts: Vec<(DVec2, DVec2, Indexed)>,
}

/// What a part of a level looks like, between passes.
struct Situation {
    /// The box it covers, and within which it is exact: what is further in than
    /// the tool and a margin from its edges.
    lo: DVec2,
    hi: DVec2,
    exact: f64,
    /// Where the tool may be.
    allowed: Region,
    /// A little inside it.
    inner: Region,
    /// Material still worth a pass.
    remaining: Region,
    /// Where the tool stands clear of it.
    free: Region,
    /// `allowed` and `remaining`, indexed when first asked, for the legs of
    /// a link staying down: the same answers as the regions give.
    allowed_index: std::cell::OnceCell<Indexed>,
    remaining_index: std::cell::OnceCell<Indexed>,
}

/// Where a pass starts, which way it heads, and the side of it its material
/// is on.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Start {
    at: DVec2,
    heading: DVec2,
    side: Side,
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

impl Situation {
    /// Where the tool may be, indexed.
    fn allowed_index(&self) -> &Indexed {
        self.allowed_index
            .get_or_init(|| Indexed::of(&self.allowed))
    }

    /// Material still worth a pass, indexed.
    fn remaining_index(&self) -> &Indexed {
        self.remaining_index
            .get_or_init(|| Indexed::of(&self.remaining))
    }

    /// Whether `p` is far enough inside for what is said of it to be so.
    fn knows(&self, p: DVec2) -> bool {
        p.cmpge(self.lo + DVec2::splat(self.exact)).all()
            && p.cmple(self.hi - DVec2::splat(self.exact)).all()
    }
}

impl<'a> Clearing<'a> {
    /// Clear level `z`, where the tool's centre may be `allowed` and the
    /// material `uncut`, held to `p`, starting nearest `from` where it is
    /// known, and coming to it as `approach` allows ([`Arrive::Rise`]).
    pub(super) fn cut_level(
        (z, top): (f64, f64),
        allowed: &Region,
        (uncut, inner): (&Region, Option<&Region>),
        p: &LevelParams,
        from: Option<DVec2>,
        approach: Approach,
    ) -> Result<LevelCut, StrategyError> {
        let began = Instant::now();
        let mut c = Clearing::new(z, allowed, uncut, p)?;
        c.clocked(|c| &mut c.tiles, began);
        if p.feed_from_cut
            && let Some(inner) = inner
        {
            let reach = allowed.offset(p.radius, p.arc);
            c.may_stand = Some(Tiles::new(
                &inner.intersection(&reach)?,
                TILE_RADII * p.radius,
            )?);
        }
        c.top = top;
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
        uncut: &Region,
        p: &'a LevelParams,
    ) -> Result<Self, StrategyError> {
        // What the tool cannot reach from where it may be, it never touches.
        let reach = allowed.offset(p.radius, p.arc);
        let uncut = uncut.intersection(&reach)?;
        let size = TILE_RADII * p.radius;
        // Each in tiles on its own, in parallel.
        let (room, (inner, uncut)) = rayon::join(
            || Tiles::new(allowed, size),
            || {
                rayon::join(
                    || {
                        let inner = Tiles::new(&allowed.offset(-2.0 * p.sliver, p.coarse), size)?;
                        let whole = inner.whole()?;
                        Ok::<_, StrategyError>((inner, whole))
                    },
                    || Tiles::new(&uncut, size),
                )
            },
        );
        let (inner, whole_inner) = inner?;
        let uncut = uncut?;
        Ok(Self {
            p,
            z,
            top: z,
            allowed,
            room: room?,
            inner,
            whole_inner,
            grown: vec![None; uncut.cells.len()],
            uncut,
            may_stand: None,
            trail: Vec::new(),
            trail_length: 0.0,
            trying: Vec::new(),
            window: None,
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
            clocks: Cell::new(Clocks::default()),
            no_room_room: (0.0, 0.0, 0.0),
            ghosts: Vec::new(),
        })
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
        loop {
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
            // Near where the tool is, first, further, and only where nothing is
            // near, everywhere.
            let mut near = None;
            if let Some(from) = at {
                for (k, half) in [NEAR_RADII * self.p.radius, FURTHER_RADII * self.p.radius]
                    .into_iter()
                    .enumerate()
                {
                    let s = self.situation_near(from, half)?;
                    if let Some(found) = self.next_start(&s, Some(from))? {
                        if k > 0 {
                            self.hit(Guard::StartFurther, 1, Some(from));
                        }
                        near = Some((s, found));
                        break;
                    }
                }
            }
            let (s, found) = match near {
                Some((s, found)) => (s, Some(found)),
                None => {
                    if at.is_some() {
                        self.hit(Guard::StartEverywhere, 1, at);
                    }
                    let s = self.situation_everywhere()?;
                    if s.remaining.is_empty() {
                        break;
                    }
                    let found = self.next_start(&s, at.or(from))?;
                    (s, found)
                }
            };
            let (s, found) =
                match self.start_in_area(areas.as_deref(), &arrivals, at.or(from), found)? {
                    Some(there) => (self.situation_everywhere()?, Some(there)),
                    None => (s, found),
                };
            let (start, arrive, entered) = match found {
                Some(start) => {
                    let arrive =
                        self.arrival(&s, at, start.at, &mut arrivals, areas.as_deref(), level)?;
                    (start, arrive, false)
                }
                // What is left has no way in from the side.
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
            };
            let Start {
                at: first,
                heading,
                side,
            } = start;
            let arrive_air = if self.p.feed_from_cut {
                self.vouched(&arrive, at, first)?
            } else {
                Vec::new()
            };
            let (points, leads, widths) = self.pass(first, heading, side, entered)?;
            if points.len() < 2 {
                futile += 1;
                self.dead.push(first);
                self.hit(Guard::EmptyPasses, 1, Some(first));
                self.hit(Guard::EmptyEntries, u64::from(entered), Some(first));
                if entered {
                    // The helix took what was left here, and is cut alone.
                    at = self.keep(Pass::unread(arrive, vec![first], side));
                }
                continue;
            }
            futile = 0;
            at = self.keep(Pass {
                arrive,
                points,
                side,
                leads,
                widths,
                arrive_air,
            });
            if self.orbited {
                at = self.after_orbit(first, side, at)?;
            }
        }
        // What is left worth a pass, as a situation would have it: how much,
        // how wide at its widest, where, and why it was left. A piece no
        // thicker than the stock to leave on the part's sides is the finish's
        // to take, and is told apart.
        self.flush()?;
        let left = self.uncut.whole()?.offset(-self.p.sliver, self.p.coarse);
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
            self.middle_slot(&s.allowed, &wide, near)?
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
            None => self.enter(&s.allowed, &wide)?,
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

    /// After a pass from `first`, with its material on `side`, went round on
    /// the spot, the tool at `at`: where the tool is then. Started here again,
    /// a pass may go on from what this one left; one that goes round on the
    /// spot from here a second time is not started here again. What it
    /// turned round on, if narrower than the tool, is taken from outside in.
    fn after_orbit(
        &mut self,
        first: DVec2,
        side: Side,
        at: Option<DVec2>,
    ) -> Result<Option<DVec2>, StrategyError> {
        let near = |p: &DVec2| p.distance(first) < self.p.radius * SAME_START_RADII;
        if self.orbits.iter().any(near) {
            self.hit(Guard::OrbitsAgain, 1, Some(first));
            self.dead.push(first);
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
        self.passes.push(pass);
        end
    }

    /// How the tool comes to `start`, the first way it can: staying down from
    /// where it is, `at`, through what `s` shows cleared; cut by area, back
    /// from where the level's last pass in `start`'s area ended
    /// ([`Clearing::back_in_area`]), this level being the slab's `level`th;
    /// rising from where a pass of a level below in the slab ended, the
    /// nearest of `arrivals` it can ([`Clearing::rise`]); otherwise however
    /// the linker sees fit.
    fn arrival(
        &mut self,
        s: &Situation,
        at: Option<DVec2>,
        start: DVec2,
        arrivals: &mut Vec<Arrival>,
        areas: Option<&[Indexed]>,
        level: usize,
    ) -> Result<Arrive, StrategyError> {
        if let Some(via) = at.and_then(|from| self.stay_route(s, from, start)) {
            return Ok(Arrive::Stay { via });
        }
        if let Some(back) = self.back_in_area(areas, level, at, start)? {
            return Ok(back);
        }
        if arrivals.is_empty() {
            return Ok(Arrive::Link);
        }
        // Where they ended may be far from where it is.
        let all = self.situation_everywhere()?;
        Ok(self.rise(&all, arrivals, start))
    }

    /// What of the way `arrive` stays down by to `first`, the tool at `at`,
    /// the steering's books vouch is in air, leg by leg from where it starts:
    /// the stretch of each, where there is one, along which the tool's whole
    /// circle, grown by how far the steering's books may be out (the swept
    /// region's arc tolerance), meets no material at the level: none of the
    /// material as it may stand ([`Clearing::may_stand`]), none of what steps
    /// the path does not keep swept ([`Clearing::ghosts`]), and none of the
    /// part, which stands beyond where the tool may be, known to the job's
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
        if self.may_stand.is_none() {
            return Ok(Vec::new());
        }
        self.flush()?;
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
    fn air_along(&mut self, a: DVec2, b: DVec2) -> Result<AirStretch, StrategyError> {
        // Halvings that find where a leg comes clear: to a millionth of it.
        const HALVINGS: u32 = 20;
        let Some(inner) = &self.may_stand else {
            return Ok(None);
        };
        // The tool's circle grown by the slack, what the steering's books may
        // be out by: off the material as it may stand by that, and off the
        // room's edge by that and the tolerance the room is known to.
        let slack = self.p.swept_arc;
        let reach = self.p.radius + slack;
        // Everything within reach of the leg, and as far again, so the
        // windows' own edges are out of reach.
        let grow = DVec2::splat(2.0 * reach + self.p.tolerance);
        let (lo, hi) = (a.min(b) - grow, a.max(b) + grow);
        let material = Indexed::of(&inner.window(lo, hi)?);
        let room = Indexed::of(&self.room.window(lo, hi)?);
        let clear = |p: DVec2, q: DVec2| {
            clear_of(&material, p, q, reach)
                && inside_by(&room, p, q, self.p.tolerance + slack)
                && !self.near_ghost(p, q)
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
    /// Whether the tool's circle along `a`–`b`, grown by the slack, could
    /// meet what a step the path does not keep swept ([`Clearing::ghosts`]).
    fn near_ghost(&self, a: DVec2, b: DVec2) -> bool {
        let reach = self.p.radius + self.p.swept_arc;
        let (lo, hi) = (
            a.min(b) - DVec2::splat(reach),
            a.max(b) + DVec2::splat(reach),
        );
        self.ghosts.iter().any(|(glo, ghi, g)| {
            glo.cmple(hi).all() && ghi.cmpge(lo).all() && !clear_of(g, a, b, reach)
        })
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
        found: Option<Start>,
    ) -> Result<Option<Start>, StrategyError> {
        let (Some(areas), Some(tool), Some(start)) = (areas, tool, found) else {
            return Ok(None);
        };
        let there = piece_at(areas, start.at);
        if piece_at(areas, tool) == there {
            return Ok(None);
        }
        let Some(last) = arrivals.iter().find(|a| piece_at(areas, a.at) == there) else {
            return Ok(None);
        };
        let all = self.situation_everywhere()?;
        Ok(self
            .next_start(&all, Some(last.at))?
            .filter(|s| piece_at(areas, s.at) == there))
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
        start: DVec2,
    ) -> Result<Option<Arrive>, StrategyError> {
        let (Some(areas), Some(at)) = (areas, at) else {
            return Ok(None);
        };
        let there = piece_at(areas, start);
        if piece_at(areas, at) == there {
            return Ok(None);
        }
        let last = self
            .passes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, p)| area_of(areas, &p.points) == there)
            .and_then(|(k, p)| Some((k, *p.points.last()?)));
        let Some((pass, end)) = last else {
            return Ok(None);
        };
        let all = self.situation_everywhere()?;
        Ok(self.stay_route(&all, end, start).map(|via| Arrive::Rise {
            after: (level, pass),
            at: end,
            via,
        }))
    }

    /// How the tool comes to `start` from the nearest of `arrivals` it can
    /// rise from and cross to staying down, that one taken out of them; or
    /// however the linker sees fit.
    fn rise(&self, s: &Situation, arrivals: &mut Vec<Arrival>, start: DVec2) -> Arrive {
        let mut near: Vec<(usize, f64)> = arrivals
            .iter()
            .enumerate()
            .map(|(k, a)| (k, a.at.distance(start)))
            .collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        for (k, _) in near {
            let Some(&a) = arrivals.get(k) else {
                continue;
            };
            if let Some(via) = self.stay_route(s, a.at, start) {
                arrivals.remove(k);
                return Arrive::Rise {
                    after: a.after,
                    at: a.at,
                    via,
                };
            }
        }
        Arrive::Link
    }

    /// Where the tool lifts to link to a pass, start it a little off the
    /// material, and where it lifts after one, end it so: the linker comes down
    /// at rapid, and goes up, only where the tool is clear of material, and a
    /// pass starts and ends against it. A third of the tool is clear of any
    /// cell the simulator has, whose pitch is at most a quarter of it.
    fn stand_off(&mut self) {
        let off = self.p.radius / 3.0;
        let n = self.passes.len();
        let (mut made, mut skipped) = (0, 0);
        let (mut made_at, mut skipped_at) = (None, None);
        for k in 0..n {
            let lifts_after = self
                .passes
                .get(k + 1)
                .is_none_or(|p| !matches!(p.arrive, Arrive::Stay { .. }));
            let Some(Pass {
                arrive,
                points,
                side,
                leads,
                widths,
                arrive_air,
            }) = self.passes.get_mut(k)
            else {
                continue;
            };
            let side = *side;
            // A pass risen to may be lifted to instead, where it does not
            // follow the pass it rises from.
            if matches!(arrive, Arrive::Link | Arrive::Rise { .. })
                && let (Some(&a), Some(&b)) = (points.first(), points.get(1))
                && let Some(d) = (b - a).try_normalize()
            {
                let before = a + side.away(d) * off;
                if self.allowed.contains_segment(before, a) {
                    // Neither the step onto the material nor the move after
                    // it, the pass's first, was read.
                    points.insert(0, before);
                    leads.insert(0, None);
                    widths.insert(0, None);
                    // Its way was vouched to where the pass started, not to
                    // here.
                    arrive_air.clear();
                    made += 1;
                    made_at = made_at.or(Some(a));
                } else {
                    skipped += 1;
                    skipped_at = skipped_at.or(Some(a));
                }
            }
            if lifts_after
                && let (Some(&b), Some(&a)) = (
                    points.last(),
                    points.len().checked_sub(2).and_then(|i| points.get(i)),
                )
                && let Some(d) = (b - a).try_normalize()
            {
                let after = b + side.away(d) * off;
                if self.allowed.contains_segment(b, after) {
                    points.push(after);
                    leads.push(None);
                    widths.push(None);
                    made += 1;
                    made_at = made_at.or(Some(b));
                } else {
                    skipped += 1;
                    skipped_at = skipped_at.or(Some(b));
                }
            }
        }
        self.hit(Guard::StandOffs, made, made_at);
        self.hit(Guard::StandOffSkipped, skipped, skipped_at);
    }

    /// The level as it stands everywhere.
    fn situation_everywhere(&mut self) -> Result<Situation, StrategyError> {
        let began = Instant::now();
        let r = (|| -> Result<Situation, StrategyError> {
            self.flush()?;
            let uncut = self.uncut.whole()?;
            let (lo, hi) = self
                .allowed
                .bounds()
                .map_or((DVec2::ZERO, DVec2::ZERO), |(lo, hi)| {
                    let grow = DVec2::splat(self.p.radius + 1.0);
                    (lo - grow, hi + grow)
                });
            let inner = self.whole_inner.clone();
            let grown = self.grown_whole()?;
            self.situation(
                (lo, hi),
                self.allowed.clone(),
                inner,
                &uncut,
                0.0,
                Some(grown),
            )
        })();
        self.clocked(|c| &mut c.everywhere, began);
        r
    }

    /// How far a tile's growth reads the material round it: the tool, the
    /// sliver it is shrunk by and grown back, and the slack it is grown loosely
    /// by, each to its arcs, and a margin.
    fn grown_reach(&self) -> f64 {
        self.p.radius + MARGIN * (self.p.sliver + self.p.coarse)
    }

    /// The material worth a pass grown by the tool's radius, over the whole
    /// level: each tile's as kept, those since cut within its reach worked
    /// out again, in parallel.
    fn grown_whole(&mut self) -> Result<Region, StrategyError> {
        let reach = self.grown_reach();
        let missing: Vec<usize> = (0..self.grown.len())
            .filter(|&k| self.grown.get(k).is_some_and(Option::is_none))
            .collect();
        let (uncut, p) = (&self.uncut, self.p);
        let made: Vec<(usize, Region)> = missing
            .par_iter()
            .map(|&k| {
                let (lo, hi) = uncut.square(k);
                let around = uncut.window(lo - DVec2::splat(reach), hi + DVec2::splat(reach))?;
                // Its own, and past the tiles where it is on their edge: the
                // material grows beyond them by the tool.
                let (own_lo, own_hi) = uncut.square_beyond(k, reach);
                let piece = around
                    .offset(-p.sliver, p.coarse)
                    .grown_loosely(p.radius + p.sliver, p.coarse, p.coarse)
                    .intersection(&Region::rectangle(own_lo, own_hi))?;
                Ok((k, piece))
            })
            .collect::<Result<_, StrategyError>>()?;
        for (k, piece) in made {
            if let Some(slot) = self.grown.get_mut(k) {
                *slot = Some(piece);
            }
        }
        let pieces: Vec<Region> = self
            .grown
            .iter()
            .flatten()
            .filter(|r| !r.is_empty())
            .cloned()
            .collect();
        Ok(Region::union_all(&pieces)?)
    }

    /// Take `cut` out of the material, and forget the growth of every tile
    /// within reach of it.
    fn cut_material(&mut self, cut: &Region) -> Result<(), StrategyError> {
        if let Some((lo, hi)) = cut.bounds() {
            let reach = DVec2::splat(self.grown_reach());
            for k in self.uncut.within(lo - reach, hi + reach) {
                if let Some(slot) = self.grown.get_mut(k) {
                    *slot = None;
                }
            }
        }
        self.uncut.subtract(cut)
    }

    /// Take what a tool sweeps along `line` out of the material as it may
    /// stand ([`Clearing::may_stand`]), drawn never past what it sweeps: a disc a
    /// hair narrower than the tool, erring outward by no more than that hair.
    fn inner_cut(&mut self, line: &[DVec2]) -> Result<(), StrategyError> {
        let e = self.p.swept_arc;
        let r = self.p.radius - e;
        if let Some(inner) = &mut self.may_stand
            && line.len() >= 2
            && r > 0.0
        {
            inner.subtract(&Region::around_polylines(&[line.to_vec()], r, e))?;
        }
        Ok(())
    }

    /// Take `cut`, made outside a pass, out of the material, and drop the
    /// window, which no longer holds what stands.
    fn cut_out(&mut self, cut: &Region) -> Result<(), StrategyError> {
        self.cut_material(cut)?;
        self.window = None;
        Ok(())
    }

    /// The level as it stands in a box `half` each way of `at`.
    fn situation_near(&mut self, at: DVec2, half: f64) -> Result<Situation, StrategyError> {
        let began = Instant::now();
        let r = (|| -> Result<Situation, StrategyError> {
            self.flush()?;
            let (lo, hi) = (at - DVec2::splat(half), at + DVec2::splat(half));
            let uncut = self.uncut.window(lo, hi)?;
            let allowed = self.room.window(lo, hi)?;
            let inner = self.inner.window(lo, hi)?;
            // What lies within the tool and a margin of a point is all that is said
            // of it.
            let exact = self.p.radius + MARGIN * self.p.sliver + self.p.coarse;
            self.situation((lo, hi), allowed, inner, &uncut, exact, None)
        })();
        self.clocked(|c| &mut c.near, began);
        r
    }

    /// The level as it stands in the box from `lo` to `hi`, exact `exact`
    /// in from its edges: where the tool may be there, `allowed`, a little
    /// inside it, `inner`, and the material, `uncut`, `grown` by the tool's
    /// radius where that is already known.
    fn situation(
        &self,
        (lo, hi): (DVec2, DVec2),
        allowed: Region,
        inner: Region,
        uncut: &Region,
        exact: f64,
        grown: Option<Region>,
    ) -> Result<Situation, StrategyError> {
        // Shrunk, so slivers a rounding error wide are not passes.
        let remaining = uncut.offset(-self.p.sliver, self.p.coarse);
        // A radius clear of the material, grown back by what it was shrunk:
        // to where passes start, which need only be near, so loosely, its
        // outline simplified first.
        let grown = match grown {
            Some(grown) => grown,
            None => {
                remaining.grown_loosely(self.p.radius + self.p.sliver, self.p.coarse, self.p.coarse)
            }
        };
        let free = allowed.difference(&grown)?;
        Ok(Situation {
            lo,
            hi,
            exact,
            allowed,
            inner,
            remaining,
            free,
            allowed_index: std::cell::OnceCell::new(),
            remaining_index: std::cell::OnceCell::new(),
        })
    }

    /// Where the next pass starts, which way, and with the material on which
    /// side: the nearest place the tool stands clear of the material and
    /// touching it, where a stretch of the material's edge begins, heading along
    /// it with the material on the cutting side. `None` where there is nowhere
    /// so in what `s` knows of, and nearer `from` than it knows all round.
    ///
    /// Beginnings, not just anywhere along an edge: a pass started part way along
    /// runs into whatever ends the edge behind it, a wall or the part, and has
    /// nowhere to go.
    fn next_start(
        &self,
        s: &Situation,
        from: Option<DVec2>,
    ) -> Result<Option<Start>, StrategyError> {
        // The free region's edge is where the tool may go no further, or where
        // it touches material: off the edge of where it may be, it is the
        // material's.
        let touching = &s.inner;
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
        let runs = touching.clip_polylines(&loops)?;
        // Nearer than the edge of what it knows, the nearest it knows is the
        // nearest there is.
        let within = match from {
            Some(f) if s.exact > 0.0 => {
                let edge = (f - s.lo).min(s.hi - f).min_element();
                Some(edge - s.exact)
            }
            _ => None,
        };
        let from = from.or_else(|| self.allowed.bounds().map(|b| b.0));
        let main = self.p.side;
        let other = main.opposite();
        let mut best: Option<(f64, DVec2, DVec2, Side)> = None;
        // The nearest start passed over as a dead one's, to count where it
        // changed the answer: it changes nothing found.
        let mut nearest_dead: Option<(f64, DVec2)> = None;
        let mut consider = |p: DVec2, towards: DVec2, side: Side| {
            if !s.knows(p) {
                return;
            }
            let dead = self
                .dead
                .iter()
                .any(|d| d.distance(p) < self.p.radius * SAME_START_RADII);
            let Some(dir) = (towards - p).try_normalize() else {
                return;
            };
            let d = from.map_or(0.0, |f| f.distance(p));
            if within.is_some_and(|w| d > w) {
                return;
            }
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
        Ok(best.map(|(_, at, heading, side)| Start { at, heading, side }))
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
    fn stay_route(&self, s: &Situation, from: DVec2, to: DVec2) -> Option<Vec<DVec2>> {
        let began = Instant::now();
        let r = (|| -> Option<Vec<DVec2>> {
            // None asked for, it always lifts.
            if self.p.stay_down <= 0.0 {
                return None;
            }
            let straight = from.distance(to);
            let most = self
                .p
                .stay_down
                .max(straight + 2.0 * (self.p.lift_to - self.z).max(0.0));
            if straight > most {
                self.hit(Guard::StayTooLong, 1, Some(from));
                return None;
            }
            if !s.knows(from) || !s.knows(to) {
                self.hit(Guard::StayUnknown, 1, Some(from));
                return None;
            }
            // It keeps the tool off the material: off what is left worth a pass
            // by the tool's radius and the sliver that was shrunk off it to judge
            // what is worth a pass, the material itself as near as the level
            // knows it. A pass's end stands so far off it, having swept the
            // tool's disc there, and most starts, where the tool stands clear of
            // it (`Situation::free`, the same distance). Within the tool and the
            // clearance of where it leaves a pass and comes to the next it comes
            // no nearer than that end itself is: a way along thin material can
            // start in it, where the tool cannot stand so far out, and a link to
            // it comes no deeper than it starts. Between, it keeps the clearance
            // off it too (decision 0066). Why a leg is refused, the first test it
            // fails.
            let off = self.p.radius + self.p.sliver;
            let keep = off + self.p.stay_down_clearance;
            let reach = 2.0 * keep;
            let own = |e: DVec2| segment_to_region(s.remaining_index(), e, e, reach);
            let ends = [(from, off.min(own(from))), (to, off.min(own(to)))];
            let refused = |a: DVec2, b: DVec2| {
                if !s.allowed_index().contains_segment(a, b) {
                    return Some(Refused::LeftRoom);
                }
                for (p, q, near) in zones(a, b, &ends, keep) {
                    // What its own end stands, less a rounding error: an end is
                    // as near as itself.
                    let least = near.map_or(keep, |n| n - 1e-9);
                    if !clear_of(s.remaining_index(), p, q, least) {
                        return Some(if near.is_some() || least <= off {
                            Refused::Near
                        } else {
                            Refused::Clearance
                        });
                    }
                }
                None
            };
            // How near the material it comes, told: it changes nothing.
            let told = |via: &[DVec2]| {
                let way: Vec<DVec2> = std::iter::once(from)
                    .chain(via.iter().copied())
                    .chain(std::iter::once(to))
                    .collect();
                let (whole, between) = link_clearance(s.remaining_index(), &way, (from, to), keep);
                let r = self.p.radius;
                self.count(|g| {
                    g.link_least = g.link_least.min(whole - r);
                    g.link_least_between = g.link_least_between.min(between - r);
                });
            };
            match refused(from, to) {
                None => {
                    told(&[]);
                    return Some(Vec::new());
                }
                Some(Refused::LeftRoom) => self.hit(Guard::StraightLeftRoom, 1, Some(from)),
                Some(Refused::Near) => self.hit(Guard::StraightNear, 1, Some(from)),
                Some(Refused::Clearance) => self.hit(Guard::StraightClearance, 1, Some(from)),
            }
            // Round what stands between, as much longer as the level allows.
            let longest = straight + self.p.stay_down_level * (most - straight);
            if longest <= straight + 1e-9 {
                return None;
            }
            let clear = |a: DVec2, b: DVec2| refused(a, b).is_none();
            match route(&s.free, from, to, longest, self.p, |p| s.knows(p), clear) {
                Ok(via) => {
                    told(&via);
                    Some(via)
                }
                Err(why) => {
                    let guard = match why {
                        NoRoute::NoCorner => Guard::RouteNoCorner,
                        NoRoute::LegRefused => Guard::RouteLegRefused,
                        NoRoute::Other => Guard::RouteOther,
                    };
                    self.hit(guard, 1, Some(from));
                    None
                }
            }
        })();
        self.clocked(|c| &mut c.routes, began);
        r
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
        let began = Instant::now();
        let r = (|| -> Result<Option<Entry>, StrategyError> {
            let side = self.p.side;
            let dead: Vec<Contour> = self
                .dead
                .iter()
                .filter_map(|&d| disc(d, self.p.radius * SAME_START_RADII, self.p.arc))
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
                if let Some(d) = disc(centre, r + self.p.radius, self.p.arc) {
                    // Its corners on the circle: within what is swept, so the
                    // material as it may stand loses it too.
                    let d = Region::union_of(&[d])?;
                    if let Some(inner) = &mut self.may_stand {
                        inner.subtract(&d)?;
                    }
                    self.cut_out(&d)?;
                }
                self.helixes.push((centre, r));
                return Ok(Some(Entry {
                    start: Start {
                        at: start,
                        heading,
                        side,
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
            self.cut_out(&Region::around_polylines(
                std::slice::from_ref(&way),
                self.p.radius,
                self.p.swept_arc,
            ))?;
            self.inner_cut(&way)?;
            Ok(Some(Entry {
                start: Start {
                    at: start,
                    heading,
                    side,
                },
                arrive: Arrive::Ramp { way, slot: false },
            }))
        })();
        self.clocked(|c| &mut c.entries, began);
        r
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
        self.cut_out(&sweep)?;
        self.inner_cut(&way)?;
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
        self.flush()?;
        let (r, load) = (self.p.radius, self.p.load);
        let uncut = self.uncut.whole()?;
        let remaining = uncut.offset(-self.p.sliver, self.p.coarse);
        // The piece about `at`: the one it is in, or nearest, within the
        // tool's reach.
        let Some(piece) = remaining
            .pieces()
            .into_iter()
            .map(|piece| (piece.depth_at(at), piece))
            .filter(|(d, _)| *d > -2.0 * r)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, piece)| piece)
        else {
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
                let arrive = match (from, taken.first()) {
                    (Some(from), Some(&b)) => {
                        let s = self.situation_near(from, NEAR_RADII * r)?;
                        self.stay_route(&s, from, b)
                            .map_or(Arrive::Link, |via| Arrive::Stay { via })
                    }
                    _ => Arrive::Link,
                };
                let widths = self.widths_along(&taken)?;
                self.cut_out(&swept)?;
                self.inner_cut(&taken)?;
                material = material.difference(&swept)?;
                from = taken.last().copied().or(from);
                out.push(Pass::read(arrive, taken, side, widths));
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
    /// of its own with a link to it (decision 0062).
    fn ways_round(
        &self,
        material: &Region,
        off: f64,
        side: Side,
    ) -> Result<Vec<Vec<DVec2>>, StrategyError> {
        // The material on the left of each ring round it.
        let room = material
            .offset(off, self.p.arc)
            .intersection(self.allowed)?;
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

    /// What a step from `at` to `to` takes along itself: the area it newly
    /// takes out of the level's record, and its length, whose ratio is the
    /// width of its cut ([`stretched`]). The record is the window's material
    /// less what the trail has swept since it was last folded in, ending at
    /// `at`, and the step's own sweep is drawn as the record draws a sweep, so
    /// what it reads is what the record will lose to it.
    fn width_along(&self, w: &Window, at: DVec2, to: DVec2) -> Result<(f64, f64), StrategyError> {
        let began = Instant::now();
        let r = (|| -> Result<(f64, f64), StrategyError> {
            let length = at.distance(to);
            let (r, arc) = (self.p.radius, self.p.swept_arc);
            let reach = DVec2::splat(r + 2.0 * arc);
            let near = w
                .uncut
                .intersection(&Region::rectangle(at.min(to) - reach, at.max(to) + reach))?;
            if near.is_empty() || length <= 0.0 {
                return Ok((0.0, length));
            }
            // What the tool stands in at `at` it has already taken.
            let behind: Vec<DVec2> = if self.trail.len() >= 2 {
                self.trail.clone()
            } else {
                vec![at, at]
            };
            let fresh = near.difference(&Region::around_polylines(&[behind], r, arc))?;
            let swept = Region::around_polylines(&[vec![at, to]], r, arc);
            Ok((fresh.intersection(&swept)?.area(), length))
        })();
        self.clocked(|c| &mut c.width, began);
        r
    }

    /// The width along itself of each move of `way`, a way along material
    /// narrower than the tool, as [`Clearing::width_along`] reads a step's:
    /// the area each newly takes out of the level's record as it stands, the
    /// moves before it taken out first, over its length, short moves read
    /// together ([`stretched`]). Nothing for the first point, where the tool
    /// comes to it.
    fn widths_along(&mut self, way: &[DVec2]) -> Result<Vec<Option<f64>>, StrategyError> {
        let began = Instant::now();
        let r = (|| -> Result<Vec<Option<f64>>, StrategyError> {
            self.flush()?;
            let (r, arc) = (self.p.radius, self.p.swept_arc);
            let mut reads = vec![None];
            let Some(&first) = way.first() else {
                return Ok(Vec::new());
            };
            let (lo, hi) = way
                .iter()
                .fold((first, first), |(lo, hi), &p| (lo.min(p), hi.max(p)));
            let reach = DVec2::splat(r + 2.0 * arc);
            let mut rest = self.uncut.window(lo - reach, hi + reach)?;
            rest = rest.difference(&Region::around_polylines(&[vec![first, first]], r, arc))?;
            for m in way.windows(2) {
                let &[a, b] = m else { continue };
                let length = a.distance(b);
                if length <= 0.0 {
                    reads.push(Some((0.0, 0.0)));
                    continue;
                }
                let swept = Region::around_polylines(&[vec![a, b]], r, arc);
                reads.push(Some((rest.intersection(&swept)?.area(), length)));
                rest = rest.difference(&swept)?;
            }
            Ok(stretched(&reads, arc))
        })();
        self.clocked(|c| &mut c.width, began);
        r
    }

    /// Take what the trail has swept out of the material.
    fn flush(&mut self) -> Result<(), StrategyError> {
        let began = Instant::now();
        let r = (|| -> Result<(), StrategyError> {
            if self.trail.len() >= 2 {
                let last = self.trail.last().copied();
                let lines = vec![std::mem::take(&mut self.trail)];
                let swept = Region::around_polylines(&lines, self.p.radius, self.p.swept_arc);
                if let Some(w) = &mut self.window {
                    let before = w.uncut.area();
                    w.uncut = w.uncut.difference(&swept)?;
                    w.uncut_index = Indexed::of(&w.uncut);
                    self.taken += (before - w.uncut.area()).max(0.0);
                }
                self.cut_material(&swept)?;
                if let Some(line) = lines.first() {
                    self.inner_cut(line)?;
                }
                self.trail = last.into_iter().collect();
            }
            self.trail_length = 0.0;
            Ok(())
        })();
        self.clocked(|c| &mut c.flush, began);
        r
    }

    /// How much of the material the window holds has been taken out since
    /// this was last asked, by every flush, whatever asked for it.
    fn taken(&mut self) -> f64 {
        std::mem::take(&mut self.taken)
    }

    /// Make sure the window holds everything a step from `at` reads.
    fn window_at(&mut self, at: DVec2) -> Result<(), StrategyError> {
        let margin = self.p.radius + WINDOW_STEPS * self.p.longest;
        let fits = self.window.as_ref().is_some_and(|w| {
            at.cmpge(w.lo + DVec2::splat(margin)).all()
                && at.cmple(w.hi - DVec2::splat(margin)).all()
        });
        if fits {
            return Ok(());
        }
        let began = Instant::now();
        self.flush()?;
        let half = DVec2::splat(margin + WINDOW_RADII * self.p.radius);
        let (lo, hi) = (at - half, at + half);
        let uncut = self.uncut.window(lo, hi)?;
        self.window = Some(Window {
            lo,
            hi,
            uncut_index: Indexed::of(&uncut),
            allowed_index: Indexed::of(&self.room.window(lo, hi)?),
            uncut,
        });
        self.clocked(|c| &mut c.windows, began);
        Ok(())
    }

    /// Cut one pass, from `start` heading along `dir`, with the material on
    /// `side`: step after step, each turned to hold the width of cut, until the
    /// material runs out or the next step would overload the tool. `entered`
    /// for a pass that begins where the tool went down, which may start
    /// heavily loaded. Empty where it cut nothing, or took no more than the
    /// record's tolerance: the sliver over the length it went engaged, as the
    /// flushes along it are judged. A pass that keeps points but takes
    /// nothing gives as little as one that keeps none, and its start, given
    /// up as one, is not found again. Fed from the cut, beside each point the
    /// largest share of the chip load a tooth takes on the move to it, the
    /// most of what is ahead of the tool going that way at its two ends and
    /// half way: none for the first, nor for the first move, as nothing was
    /// read where the pass starts; none at all where it is not fed from the
    /// cut.
    fn pass(
        &mut self,
        start: DVec2,
        dir: DVec2,
        side: Side,
        entered: bool,
    ) -> Result<Read, StrategyError> {
        self.flush()?;
        self.trail = vec![start];
        self.trail_length = 0.0;
        let mut points = vec![start];
        let mut leads: Vec<Option<f64>> = vec![None];
        let mut reads: Vec<Option<(f64, f64)>> = vec![None];
        // What the step before found where it ended: where this one starts.
        let mut behind: Option<camcraft_geom::engagement::Engaged> = None;
        let mut at = start;
        let mut heading = dir;
        let mut step = self.p.shortest;
        let mut air = 0.0;
        let mut last_cut = 0;
        let mut lenient = if entered { 2.0 * self.p.radius } else { 0.0 };
        // How far it has gone engaged, as it measures, since the material
        // last went down by more than a sliver's width along the way, and
        // where that was: what it touches can be a sliver no sweep takes, and
        // a pass that takes nothing is over, however engaged it says it is.
        // Going through air is the air's to end, above.
        let (mut idle, mut last_taken) = (0.0, 0);
        // How far it has gone engaged since that was last looked at, and in
        // all.
        let mut since = 0.0;
        let mut went_engaged = 0.0;
        let mut orbit = Orbit::default();
        self.orbited = false;
        self.taken = 0.0;
        // What it ran into, counted as it goes and told at its end; and what
        // it took out of the level, in square millimetres. Neither changes
        // the pass.
        let mut g = Guards::default();
        let mut tried = Tried::default();
        let mut took = 0.0;
        while self.steps < MAX_STEPS {
            self.steps += 1;
            self.window_at(at)?;
            let Some(w) = self.window.as_ref() else {
                break;
            };
            // A step that finds no way on is halved and tried again, down to
            // the shortest, before the pass ends, as a step is halved where it
            // turns. Lengthened where it ran straight, a step from the edge of
            // where the tool may be can reach across all the room beside it,
            // so that every heading tried leaves the room: a strip narrower
            // than the load, which a pass turns hard toward onto that edge,
            // was taken a couple of millimetres a pass (decision 0062).
            let asked = step;
            let steering = Instant::now();
            let mut found = choose(
                w,
                (&self.trail, &mut self.trying),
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
                    w,
                    (&self.trail, &mut self.trying),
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
                    w,
                    (&self.trail, &mut self.trying),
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
                        w,
                        (&self.trail, &mut self.trying),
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
                u64::from(chosen.load > self.p.band().2),
                Some(at.extend(self.z)),
            );
            g.hit(
                Guard::OverLimit,
                u64::from(chosen.load > self.p.wide(self.p.limit)),
                Some(at.extend(self.z)),
            );
            g.hit(
                Guard::LenientOverLimit,
                u64::from(lenient > 0.0 && chosen.load > self.p.wide(self.p.limit)),
                Some(at.extend(self.z)),
            );
            g.largest = g.largest.max(chosen.engagement);
            // What the move takes along itself, read once for the move taken:
            // what its feed is held to where it is wider than the load.
            let read = self.width_along(w, at, chosen.at)?;
            // Fed from the cut, the chip along the move: the most of what is
            // ahead of the tool going its way where it starts, half way, and
            // where it ends. Half way matters where the move is a chord of a
            // way round: between its ends it bites deeper than at them.
            let lead = match (&behind, self.p.feed_from_cut) {
                (Some(b), true) => {
                    let mid = (at + chosen.at) * 0.5;
                    self.trying.clear();
                    self.trying.extend_from_slice(&self.trail);
                    self.trying.push(mid);
                    let half = engaged(
                        mid,
                        self.p.radius,
                        &w.uncut_index,
                        self.trying.as_slice(),
                        self.p.radius,
                    );
                    let h = chosen.heading;
                    Some(b.lead(h).max(half.lead(h)).max(chosen.engaged.lead(h)))
                }
                _ => None,
            };
            orbit.step(heading, chosen.heading, step);
            at = chosen.at;
            heading = chosen.heading;
            points.push(at);
            leads.push(lead);
            reads.push(Some(read));
            if chosen.load >= self.p.band().1 {
                orbit.fed();
            }
            // The step that closes the circle is neither cut nor kept.
            if orbit.closes(at, self.p.radius, self.p.shortest) {
                self.orbited = true;
                g.hit(Guard::Orbits, 1, Some(at.extend(self.z)));
                points.pop();
                leads.pop();
                reads.pop();
                break;
            }
            behind = Some(chosen.engaged);
            self.trail.push(at);
            orbit.mark(at);
            self.trail_length += step;
            lenient -= step;
            if chosen.load < self.p.wide(self.p.air) {
                air += step;
                if air > self.p.radius {
                    g.hit(Guard::AirEnds, 1, Some(at.extend(self.z)));
                    break;
                }
            } else {
                air = 0.0;
                last_cut = points.len() - 1;
                since += step;
                went_engaged += step;
            }
            // Short steps where it turns, long where it runs straight.
            step = if chosen.turn.abs() > TURNING {
                g.hit(Guard::TurnShortened, 1, Some(at.extend(self.z)));
                g.hit(
                    Guard::AtShortest,
                    u64::from(step * SHORTER < self.p.shortest),
                    Some(at.extend(self.z)),
                );
                (step * SHORTER).max(self.p.shortest)
            } else if chosen.turn.abs() < STRAIGHT {
                g.hit(Guard::StraightLengthened, 1, Some(at.extend(self.z)));
                g.hit(
                    Guard::AtLongest,
                    u64::from(step * LONGER > self.p.longest),
                    Some(at.extend(self.z)),
                );
                (step * LONGER).min(self.p.longest)
            } else {
                step
            };
            if self.trail_length > self.p.radius || self.trail.len() > SWEPT_AT_ONCE {
                self.flush()?;
                let taken = self.taken();
                took += taken;
                if taken > self.p.sliver * since {
                    idle = 0.0;
                    last_taken = points.len() - 1;
                } else {
                    idle += since;
                    if idle > self.p.radius {
                        g.hit(Guard::IdleEnds, 1, Some(at.extend(self.z)));
                        last_cut = last_cut.min(last_taken);
                        break;
                    }
                }
                since = 0.0;
            }
        }
        self.flush()?;
        took += self.taken();
        // A pass that took no more than the tolerance is given up whole.
        let dropped = took <= self.p.sliver * went_engaged;
        // The steps cut off swept the material all the same, and it may
        // still stand anywhere they swept.
        if self.may_stand.is_some()
            && let Some(tail) = points
                .get(if dropped { 0 } else { last_cut }..)
                .filter(|t| t.len() >= 2)
        {
            let ghost = Region::around_polylines(&[tail.to_vec()], self.p.radius, self.p.swept_arc);
            if let Some((lo, hi)) = ghost.bounds() {
                self.ghosts.push((lo, hi, Indexed::of(&ghost)));
            }
        }
        if dropped {
            points.clear();
            leads.clear();
            reads.clear();
        }
        points.truncate(last_cut + 1);
        leads.truncate(last_cut + 1);
        reads.truncate(last_cut + 1);
        let widths = stretched(&reads, self.p.swept_arc);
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
    material: &Indexed,
    way: &[DVec2],
    (from, to): (DVec2, DVec2),
    keep: f64,
) -> (f64, f64) {
    let (mut whole, mut between) = (f64::INFINITY, f64::INFINITY);
    for w in way.windows(2) {
        let [a, b] = w else { continue };
        whole = whole.min(segment_to_region(material, *a, *b, 2.0 * keep));
        for (p, q) in away_from(*a, *b, &[from, to], keep) {
            between = between.min(segment_to_region(material, p, q, 2.0 * keep));
        }
    }
    (whole, between)
}

/// How near `region` the segment `a`–`b` comes, up to `reach`: nought where
/// it crosses its edge or lies inside it, `reach` where nothing is nearer.
fn segment_to_region(region: &Indexed, a: DVec2, b: DVec2, reach: f64) -> f64 {
    use camcraft_geom::engagement::segment_distance2;
    if region.contains(a) || region.contains(b) {
        return 0.0;
    }
    let cross = |o: DVec2, p: DVec2, q: DVec2| (p - o).perp_dot(q - o);
    let mut least = reach * reach;
    let grow = DVec2::splat(reach);
    let (lo, hi) = (a.min(b) - grow, a.max(b) + grow);
    region.edges_in(lo, hi, &mut |c, d| {
        if least <= 0.0 || c.max(d).cmplt(lo).any() || c.min(d).cmpgt(hi).any() {
            return;
        }
        if (cross(a, b, c) > 0.0) != (cross(a, b, d) > 0.0)
            && (cross(c, d, a) > 0.0) != (cross(c, d, b) > 0.0)
        {
            least = 0.0;
            return;
        }
        least = least
            .min(segment_distance2(c, a, b))
            .min(segment_distance2(d, a, b))
            .min(segment_distance2(a, c, d))
            .min(segment_distance2(b, c, d));
    });
    least.sqrt()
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
