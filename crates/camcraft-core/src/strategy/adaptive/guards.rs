//! What adaptive clearing's guards, caps and fallbacks did: each place that
//! changes the path when it is hit, counted as it is hit, with where it was
//! first hit, so a run says which of them bit, how often and where (decision
//! 0066). Counting changes nothing.

use glam::DVec3;

/// Every guard, cap, fallback and threshold of adaptive clearing that is
/// counted, each with its name, whether it is one the checks tell of (CC247:
/// a guard, cap or fallback that changed the path, rather than the method
/// working as decided), and what a count of it is, in words.
macro_rules! guards {
    ($($(#[$doc:meta])* $variant:ident = $name:literal, $tells:literal, $says:literal;)*) => {
        /// A place in adaptive clearing that changes the path when it is hit
        /// (decision 0066).
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Guard {
            $($(#[$doc])* $variant,)*
        }

        impl Guard {
            /// Every one, in order.
            pub const ALL: &'static [Guard] = &[$(Guard::$variant,)*];

            /// Its name, as a table and a log line give it.
            pub fn name(self) -> &'static str {
                match self {
                    $(Guard::$variant => $name,)*
                }
            }

            /// Whether it is a guard, cap or fallback that changed the path,
            /// as the checks tell of one (CC247), rather than a measure of
            /// the method working as it is decided to.
            pub fn tells(self) -> bool {
                match self {
                    $(Guard::$variant => $tells,)*
                }
            }

            /// What one of it is, in words; a count of them is said beside it.
            pub fn says(self) -> &'static str {
                match self {
                    $(Guard::$variant => $says,)*
                }
            }
        }
    };
}

guards! {
    // Going round on the spot.
    /// A pass ended as it turned a full circle on the spot without taking
    /// the load (`Orbit`).
    Orbits = "orbits", true, "a pass ended going round on the spot";
    /// Of them, the second from within `SAME_START_RADII` of the same start,
    /// which is then not started from again.
    OrbitsAgain = "orbits_again", true, "a start was given up after going round on the spot twice";
    /// A pass along material too narrow to load the tool, taken after a pass
    /// went round on the spot.
    OrbitTakes = "orbit_takes", true, "a pass went along thin stock after going round on the spot";
    /// A pass that cut nothing, or no more than the record's tolerance (the
    /// sliver over the length it went engaged), its start not started from
    /// again (`dead`).
    EmptyPasses = "empty_passes", true, "a pass cut nothing";
    /// Of them, a pass from an entry: the helix or ramp is cut alone.
    EmptyEntries = "empty_entries", true, "an entry's pass cut nothing";
    /// A search for the next start whose answer a start not to be started
    /// from again changed: one was nearer than what was found.
    DeadSkipped = "dead_skipped", true, "a start was passed over as given up";
    /// An entry placed in room the discs about given-up starts took some of.
    DeadEntryRoom = "dead_entry_room", true, "an entry was placed away from starts given up";
    /// A level ended after `MAX_FUTILE` passes in a row that cleared nothing.
    FutileEnds = "futile_ends", true, "a level ended after 64 passes in a row that cut nothing";
    /// A pass ended after going the tool's radius through air.
    AirEnds = "air_ends", false, "a pass ended in the air";
    /// A pass ended after going the tool's radius engaged while taking less
    /// than a sliver's width along the way, cut back to where it last took.
    IdleEnds = "idle_ends", true, "a pass ended taking nothing, though the tool was in the stock";

    // Links staying down.
    /// A straight link refused as it would bring the tool into what is left
    /// worth a pass.
    StraightNear = "straight_near", false, "a straight link was refused, as it would cut the stock";
    /// A straight link refused as it would come nearer the material than the
    /// tool and the stay-down clearance, between where it leaves a pass and
    /// comes to the next.
    StraightClearance = "straight_clearance", false, "a straight link was refused for the clearance";
    /// A straight link refused as it would leave where the tool may be.
    StraightLeftRoom = "straight_left_room", false, "a straight link was refused, as it would leave the area";
    /// A link lifted as an end was too near the edge of what was looked at
    /// to be known (`MARGIN`).
    StayUnknown = "stay_unknown", true, "a link was lifted, as an end was not known well enough";
    /// A link lifted as the straight way is longer than the stay-down
    /// distance, or lifting, allows.
    StayTooLong = "stay_too_long", false, "a link was lifted, as it was too long to stay down";
    /// A way round not found as no corner of where the tool stands clear lay
    /// within the length allowed.
    RouteNoCorner = "route_no_corner", false, "a link was lifted, with no corner to go round by";
    /// A way round not found where some leg tried failed the test of keeping
    /// off the material and within where the tool may be.
    RouteLegRefused = "route_leg_refused", false, "a link was lifted, as no way round kept clear";
    /// A way round not found for no reason above: every way by the corners
    /// longer than allowed.
    RouteOther = "route_other", false, "a link was lifted, as every way round was too long";
    /// Of the links lifted for the stock in their way, one that would have
    /// stayed down had only stock at least twice the thin across stood
    /// there, asked again of the stock opened by the thin: told only, and
    /// only under the trial switch `CAMCRAFT_TRIAL_THIN`.
    LiftedForThin = "lifted_for_thin", false, "a link was lifted where only stock thinner than twice the thin was in its way";
    /// A link found staying down lifted instead, as the pass cut before was
    /// not the one it was found after.
    StayDemoted = "stay_demoted", true, "a link that could stay down was lifted instead";
    /// A lifted link staying down made lower than asked, being too short to
    /// rise so far and come down.
    LiftLowered = "lift_lowered", false, "a link was lifted less than asked, being short";

    // Steering.
    /// A heading refused as cutting mostly the wrong way (`WRONG_WAY`).
    WrongWay = "wrong_way", false, "a heading was refused, as it cut the wrong way";
    /// A step turned further away from the material than the most a step
    /// turns (`HARDER_AWAY`).
    HarderAway = "harder_away", false, "a step turned harder away";
    /// A step taken over the target, as even turned hard away it took more,
    /// but no more than the limit.
    OverTargetTaken = "over_target_taken", false, "a step was taken over the target load";
    /// A step taken within two tool radii of an entry, where the steering is
    /// lenient: any engagement, and either side, taken.
    LenientSteps = "lenient_steps", false, "a step was steered leniently after an entry";
    /// Of them, a step whose choice the leniency changed: steered strictly,
    /// another step, or none, would have been taken.
    LenientUsed = "lenient_used", true, "a step after an entry was one strict steering would not take";
    /// A step taken over the limit, leniently, just after an entry.
    LenientOverLimit = "lenient_over_limit", true, "a step after an entry was taken over the load limit";
    /// A step taken under the target, as even turned the most a step turns
    /// toward the material it took less (`MAX_TURN`).
    UnderTargetTaken = "under_target_taken", false, "a step was taken under the target load";
    /// A step whose heading was searched `SEARCH_ITERATIONS` times without
    /// coming close enough to the target, the last under it taken.
    SearchSpent = "search_spent", false, "a step's search for a heading ran out";
    /// A step halved as no way on was found at its length.
    HalvedNoWay = "halved_no_way", false, "a step was halved, with no way on";
    /// A step halved after one turned more than `TURNING`.
    TurnShortened = "turn_shortened", false, "a step was shortened after a turn";
    /// A step lengthened after one turned less than `STRAIGHT`.
    StraightLengthened = "straight_lengthened", false, "a step was lengthened after a straight one";
    /// Of them, held to the longest step.
    AtLongest = "at_longest", false, "a step was held to the longest";
    /// A step that would have been shorter than the shortest, held to it.
    AtShortest = "at_shortest", false, "a step was held to the shortest";
    /// A pass ended as no way on was found at the shortest step, that saw a
    /// heading leave where the tool may be.
    OverloadLeftRoom = "overload_left_room", false, "a pass ended with no way on, a heading leaving the area";
    /// Such a pass that saw a heading cut mostly the wrong way.
    OverloadWrongWay = "overload_wrong_way", false, "a pass ended with no way on, a heading cutting the wrong way";
    /// Such a pass that saw a heading take more than the limit.
    OverloadOverLimit = "overload_over_limit", false, "a pass ended with no way on, a heading over the load limit";
    /// A step taken over the target and what is close enough to it.
    OverTarget = "over_target", false, "a step went over the target load";
    /// A step taken over the limit.
    OverLimit = "over_limit", false, "a step went over the load limit";

    // The stand-off.
    /// A pass started or ended a third of the tool off the material, where
    /// the linker lifts.
    StandOffs = "stand_offs", false, "a stand-off was made";
    /// A stand-off not made, as it would leave where the tool may be or bring
    /// the tool into stock.
    StandOffSkipped = "stand_off_skipped", true, "a lifted pass end was left against the stock, with no room to stand off";
    /// A start left, as lifted to it the tool had nowhere clear of the stock to
    /// come down: neither beside it, nor at it, nor back along the line it was
    /// found on.
    NoWayDown = "no_way_down", true, "a pass was left out, as the tool could not come down to it clear of the stock";

    // Where a ring of where the tool stands clear is opened.
    /// A ring opened at its point nearest the tool, as none of its first
    /// `OFF_CORNERS` points was off the material, though one further on was.
    RingOpenedNear = "ring_opened_near", true, "an edge was searched for a start from a point on the stock, past the first 64 points";

    // Others.
    /// A level ended at `MAX_PASSES` passes.
    PassCap = "pass_cap", true, "a level ended at 50,000 passes";
    /// A level ended at `MAX_STEPS` steps.
    StepCap = "step_cap", true, "a level ended at 20,000,000 steps";
    /// A next start looked for further, `FURTHER_RADII`, as none was within
    /// `NEAR_RADII`.
    StartFurther = "start_further", false, "a start was looked for further off";
    /// A next start looked for over the whole level, as none was within
    /// `FURTHER_RADII`.
    StartEverywhere = "start_everywhere", false, "a start was looked for over the whole level";
    /// A helix made smaller than asked, for room.
    HelixSmaller = "helix_smaller", false, "a helix was made smaller to fit";
    /// An entry with no helix, gone straight down where one was asked for.
    HelixPlunged = "helix_plunged", true, "an entry went straight down where a helix was asked for";
    /// With slot clearing, a closed area gone into down a helix or a ramp,
    /// as no slot along its middle was made.
    SlotRefused = "slot_refused", true, "a closed area was gone into without a slot";
    /// A piece of material narrower than the tool, with no way in from the
    /// side, left as no way along it took any.
    NarrowLeft = "narrow_left", false, "a thin piece was left, as no way along it took any";
    /// A take of material narrower than the tool stopped at `SMALL_ROUNDS`.
    SmallRounds = "small_rounds", true, "a take of thin stock stopped at 64 rounds";
    /// A way round such material looked for nearer its edge, the load in
    /// halved, as none fitted.
    SmallHalved = "small_halved", false, "a way along thin stock was looked for nearer its edge";
    /// A way along such material refused as it would cut into another piece
    /// of material.
    SmallTouchesOther = "small_touches_other", true, "a way along thin stock was refused for touching another piece";
    /// A way along such material refused as it would take none of it.
    SmallTakesNone = "small_takes_none", false, "a way along thin stock was refused, as it took none";
    /// A way along thin stock that would have taken more than the limit
    /// somewhere, counted before it is cut, went no further than there.
    SmallOverLimit = "small_over_limit", true, "a way along thin stock was ended where it would take more than the limit";
    /// A pass, steered or along thin material, shorter than the tool is
    /// across.
    ShortPasses = "short_passes", false, "a pass was shorter than the tool is wide";
}

/// How many there are.
const COUNT: usize = Guard::ALL.len();

/// How often each guard, cap and fallback of adaptive clearing changed the
/// path in a run, and where each was first hit, and the most engagement its
/// steering took on. Every count is of times it was hit, summed over the
/// run's levels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guards {
    counts: [u64; COUNT],
    first: [Option<DVec3>; COUNT],
    /// The most engagement a steered step took, in radians.
    pub largest: f64,
    /// The engagement the load gives, in radians.
    pub target: f64,
    /// The most a pass may take on before it ends, in radians.
    pub limit: f64,
    /// What passes shorter than the tool is across took out of their levels,
    /// in square millimetres, summed.
    pub short_removed: f64,
    /// The least any link staying down passed from the material as it stood
    /// when the link was found, past the tool's edge, in millimetres:
    /// infinite where none stayed down. Negative where it grazes into the
    /// tool's reach, as a link may where it leaves a pass and comes to the
    /// next.
    pub link_least: f64,
    /// The same, but within the tool and the stay-down clearance of where it
    /// leaves a pass and comes to the next: what it keeps between.
    pub link_least_between: f64,
    /// How far the tool crosses, seen from above, from where it is to where
    /// each slot down an area's middle starts its ramp, in millimetres, all
    /// together.
    pub slot_crossing: f64,
}

impl Default for Guards {
    fn default() -> Self {
        Self {
            counts: [0; COUNT],
            first: [None; COUNT],
            largest: 0.0,
            target: 0.0,
            limit: 0.0,
            short_removed: 0.0,
            link_least: f64::INFINITY,
            link_least_between: f64::INFINITY,
            slot_crossing: 0.0,
        }
    }
}

impl Guards {
    /// `guard` hit `n` times, the first of them at `at` where that is known.
    pub(crate) fn hit(&mut self, guard: Guard, n: u64, at: Option<DVec3>) {
        if n == 0 {
            return;
        }
        let k = guard as usize;
        if let Some(c) = self.counts.get_mut(k) {
            *c += n;
        }
        if let Some(f) = self.first.get_mut(k)
            && f.is_none()
        {
            *f = at;
        }
    }

    /// How often `guard` was hit.
    pub fn count(&self, guard: Guard) -> u64 {
        self.counts.get(guard as usize).copied().unwrap_or(0)
    }

    /// Where `guard` was first hit, where that is known.
    pub fn first(&self, guard: Guard) -> Option<DVec3> {
        self.first.get(guard as usize).copied().flatten()
    }

    /// Each guard with its count, in order: what a log line and a table
    /// print.
    pub fn counts(&self) -> impl Iterator<Item = (Guard, u64)> + '_ {
        Guard::ALL.iter().map(|&g| (g, self.count(g)))
    }
}

impl std::ops::AddAssign for Guards {
    /// Another run's guards added in: every count summed, the first place of
    /// each kept where it is known, and the most taken on, the target and the
    /// limit the largest of either.
    fn add_assign(&mut self, o: Self) {
        let Self {
            counts,
            first,
            largest,
            target,
            limit,
            short_removed,
            link_least,
            link_least_between,
            slot_crossing,
        } = o;
        for (k, &g) in Guard::ALL.iter().enumerate() {
            self.hit(
                g,
                counts.get(k).copied().unwrap_or(0),
                first.get(k).copied().flatten(),
            );
        }
        self.largest = self.largest.max(largest);
        self.target = self.target.max(target);
        self.limit = self.limit.max(limit);
        self.short_removed += short_removed;
        self.link_least = self.link_least.min(link_least);
        self.link_least_between = self.link_least_between.min(link_least_between);
        self.slot_crossing += slot_crossing;
    }
}
