# 0066 — Adaptive clearing without hacks

**Status:** proposed, 2026-11-28 · **Milestone:** 0.14.0

## Question

The owner asked for adaptive clearing to be gone through and redone with no
hacks. A read of it found that its steering and the loop round its passes
lean on guards, caps and thresholds that quietly change the path when they
are hit, and that nobody had measured them on any part but a handful. What
is each of them for, which of them really bite, and on what?

This record is begun by stage 1 of the rework. Stage 1 changes no program.
It makes every such place say when it is hit, and builds the made-up parts
and the measurement every later stage is judged by: a later stage replaces a
guard by what it stands for, and must show, part by part, that it is no
worse anywhere and better where the guard bit.

## What the rework is for

That every number which decides an adaptive path comes from the tool, the
load, the tolerance or a setting; that a level ends because its work is
done, not because a count ran out; that what it leaves, and every link it
lifts where staying down was asked, is told with its reason; and that a pass
never goes round on the spot, so nothing has to catch it doing so.

## Stage 1: every guard, cap and fallback counted and told

Each place is counted as it is hit, in `Guards`
(`crates/camcraft-core/src/strategy/adaptive/guards.rs`), kept in
`AdaptiveReport::guards`, which is what the checks read of an adaptive
operation (`StrategyDetail::Adaptive`). The run's log has a line for each
adaptive operation after its own, naming every count that is not nought,
what it could reach and left, in mm² and now in mm³ too
(`AdaptiveReport::left_mm3`: each level's area left times how far it is
below the next level up), and the most a steered step took on against the
target and against the limit. Counting changes nothing: the held programs
are the same on Windows and on Linux.

Stage 2 makes two notes of them, CC247 and CC248, below.

### The list

Every place in `strategy/adaptive.rs` and `strategy/adaptive/` that changes
the path when it is hit, with what it does today and what counts it. Paths
are under `crates/camcraft-core/src/strategy/`. The last column is the
measured answer to which of them bite: the proof parts (below) and the held
jobs that hit it, and how often in all.

| Place | What it does today | Counted by | Hit on (the 15 proof parts and 3 held jobs) |
|---|---|---|---|
| **1. Going round on the spot** | | | |
| `adaptive/clearing.rs` `Orbit` | ends a pass that turns a full circle within a radius of going without once taking the load; the closing step is dropped | `orbits` | 47: rib comb 14, free ring 14, full pocket 8, ops-3d 3, the chorded pocket, large, dish and slotted 2 each |
| `after_orbit` | a second orbit from the same start makes it dead, the same being within the shortest step of it (a quarter radius, `SAME_START_RADII`, until [decision 0129](0129-adaptive-clearing-on-the-exact-stock.md)); what it turned on, if thin, is taken along | `orbits_again`, `orbit_takes` | again 4 (free ring); takes 5 (rib comb 2, slotted 2, free ring 1) |
| `dead` | a pass that cut nothing makes its start dead: it is not used again, nor one within the shortest step of it that touches the same stock (any within a quarter radius until decision 0129), and no entry is placed in a disc there | `empty_passes`, `empty_entries`, `dead_skipped`, `dead_entry_room` | empty passes **never**; a search's answer changed by a dead start 2 (free ring, from the orbits); an entry's room cut **never** |
| `adaptive.rs` `MAX_FUTILE` 64 | ends the level after 64 passes in a row that cut nothing | `futile_ends` | **never** |
| `pass()`, a radius of air | ends a pass after the tool's radius with engagement under `air` | `air_ends` | 2,897, the end of almost every pass on every job but the rib comb and the free ring |
| `pass()`, a radius idle | ends a pass after the tool's radius engaged by its own measure while taking under a sliver a millimetre, cut back to where it last took | `idle_ends` | 10 (the chorded pocket 8, light pocket 2); since [decision 0129](0129-adaptive-clearing-on-the-exact-stock.md) common, and counted without being told |
| **2. Stay-down route caps** | | | |
| `route`, `ROUTE_CORNERS` 64 | the way round is looked for among the 64 corners nearest to going straight | `route_corners_cut`, `route_corners` | cut 141 times; a link lifted for it 13 (the chorded pocket 10, slotted 2, busy level 1) |
| `route`, `ROUTE_TRIES` 400 | the search gives up after 400 legs and the link lifts | `route_tries` | 59: slope 23, busy level 22, dish 8, the chorded pocket 4, slotted 2 |
| **3. Steering and link thresholds** | | | |
| `steer.rs` `WRONG_WAY` 0.1 rad | refuses a heading whose engagement on the side away from the material is more than its own side's by 0.1 rad, but leniently | `wrong_way` (headings), `overload_wrong_way` | 18,641 headings refused, most on the rib comb (7,952), busy level, full sheet, slotted; a pass ended for it **never** |
| `steer.rs` `HARDER_AWAY` | turns 1.5, 2 and 3 × `MAX_TURN` away where even turned hard away takes too much | `harder_away` | 3,027; busy level 1,992 |
| `steer.rs` `KEPT_WITHIN` (0.2, 0.8) | keeps a regula falsi step off the bracket's ends | not counted: it steers the search only; what is taken is held by `within` all the same, and a search that runs out is `search_spent` | — |
| `steer.rs`, the limit | a step over the limit is not taken, but leniently; over the target and under the limit, taken where even turned hard away takes more | `over_target_taken`, `over_target`, `over_limit` | over the target 155 steps, on every job but the taper, the tiny part and the full pocket; over the limit **never** |
| `clearing.rs` `lenient`, 2 R after an entry | any engagement, either side, taken | `lenient_steps`, `lenient_used`, `lenient_over_limit` | 300 steps lenient; the choice changed by it 36, six on each job with a helix (full pocket, the chorded pocket, narrow channel, large, dish, ops-3d); over the limit **never** |
| `steer.rs`, "not enough even turned hard in: take what there is" (`MAX_TURN` π/4) | takes the step turned the most toward the material, under the target | `under_target_taken` | 4,096 on every job |
| `SEARCH_ITERATIONS` 14 | the heading search stops after 14 tries, the last under the target taken | `search_spent` | 46,144 on every job: busy level 19,771 |
| `clearing.rs` `TURNING` 0.3, `SHORTER` 0.5 | halves the next step after one turned more than 0.3 rad | `turn_shortened`, `at_shortest` | 13,197; held at the shortest 9,189 |
| `STRAIGHT` 0.1, `LONGER` 1.5 | lengthens the next after one turned less than 0.1 rad | `straight_lengthened`, `at_longest` | 132,418; held at the longest 110,763 |
| `LONGEST_RADII` 0.2, `SHORTEST_RADII` 0.02 | the longest and shortest step | `at_longest`, `at_shortest`, `halved_no_way` | as above; a step halved for no way on 125 (gentle circle 111, slotted 14) |
| a step with no way on at the shortest | ends the pass as overloaded (`overloads`) | `overload_left_room`, `_wrong_way`, `_over_limit` | 22, every one with a heading leaving the room (gentle circle 20, slotted 2) |
| `WITHIN_SHARE` 0.03, `WITHIN_LEAST` 2e-3 rad | close enough to the target | not countable: a constant of the operation; the share binds at every load above 0.2% of the radius | — |
| `AIR_SHARE` 0.02, `AIR_LEAST` 1e-3 rad | under this is air | counted where it ends a pass, `air_ends`; the share binds above 0.13% of the radius | — |
| `LIMIT_SHARE` 1.25 | the limit no less than 1.25 × the target | not countable: a constant; **it binds for loads over 90% of the tool**, where twice the load's angle is π and 1.25 × the target is more: the full pocket's limit is 1.25π, which no engagement can reach, so nothing there is ever over it | — |
| `clearing.rs` `GRAZE_RADII` 0.9 | a link may come within 0.9 of the tool's radius of the material anywhere along it | `straight_graze` | 65 straight links refused (gentle circle 26, fin 25), each then routed round or lifted |
| the stay-down clearance between the ends | | `straight_clearance` | 9 |
| a link leaving where the tool may be | | `straight_left_room` | 254 straight links refused |
| `MARGIN` 4 | what is known of a point in a window: a link whose end is too near its edge lifts | `stay_unknown` | 2 (light pocket) |
| `ROUTE_INSET_RADII` 0.05 | the corners a way round turns at, inside where the tool stands clear | not countable: a fixed inset, no event; its effect is in `route_leg_refused` | — |
| `ROUTE_TURN` 0.26 rad | a corner only each quarter radian round a curve | not countable as such; its effect would be ways not found, `route_no_corner`, `route_leg_refused` | leg refused 25 (fin 23); no corner 2 (light pocket); and see the gentle circle below |
| the stay-down distance, or lifting's | a link longer than either lifts | `stay_too_long` | **never** |
| **4. The stand-off** | | | |
| `stand_off`, a third of the radius | starts and ends a lifted pass a third of the tool off the material, skipped where it would leave the room | `stand_offs`, `stand_off_skipped` | made 259; skipped 11 (light pocket 8, slotted 2, ops-3d 1) |
| **5. `OFF_CORNERS` 64** | a ring of where the tool stands clear opened at its point nearest the tool, as none of its first 64 was off the material | `ring_opened_near` (per search) | 207 searches: rib comb 56, slotted 46, busy level 46, free ring 28 |
| **6. Others found** | | | |
| `MAX_PASSES` 50,000 | ends the level | `pass_cap` | **never** |
| `MAX_STEPS` 20,000,000 | ends the pass and the level | `step_cap` | **never** |
| `NEAR_RADII` 8, `FURTHER_RADII` 32 | the next start looked for near, further, then everywhere | `start_further`, `start_everywhere` | further 239, everywhere 71 (everywhere includes each level's last search, which finds nothing) |
| helix halved for room, `HELIX_SIZES` | a helix of half, a quarter … of the radius asked, down to the least | `helix_smaller` | 1 (ops-3d) |
| `helix()` none | the linker goes straight down where a helix was asked | `helix_plunged` | **never** |
| `middle_slot` refused | with slot clearing, a closed area gone down a helix instead | `slot_refused` | **never** (only slotted clears by slot, and every area of it is slotted) |
| `inward`, a thin piece no way along takes | left, its point kept so it is not tried again | `narrow_left` | 14 (ops-3d 9) |
| `take_small`, `SMALL_ROUNDS` 64 | stops taking thin material after 64 rounds | `small_rounds` | **never** |
| `take_small`, `into` halved | the way round looked for nearer the material's edge | `small_halved` | 67 (ops-3d 49) |
| `take_small`, a way touching another piece | refused | `small_touches_other` | 9 (ops-3d) |
| `take_small`, a way taking nothing | refused | `small_takes_none` | 9 |
| `adaptive.rs` `follows` | a link found staying down lifted, as the pass before is not the one it was found after | `stay_demoted` | **never** (no proof job cuts by area) |
| `lifted` | a lifted link lowered for being short | `lift_lowered` | **never** (no job lifts its links) |
| `adaptive/levels.rs` `MOST_SHALLOW` 10,000 | shallow areas stop adding levels | `shallow_capped` | **never** (no job machines shallow areas) |
| passes shorter than the tool is across | not a guard: what the design's P10 asks of | `short_passes`, `short_removed` | 1,684 passes, 4,629 mm²: busy level 998, narrow channel 300, light pocket 252 |

### Not counted, and why

- `adaptive/rest.rs` `MOST_SLICES` 32, and its slice of a twentieth of the
  radius: a move close below a level is swept in at most 32 slices, each at
  its narrowest. Fewer slices claim less cut, so the cap errs toward cutting
  air, never toward leaving material unseen. Only rest machining reaches it
  (the free ring), and counting it means taking a count out of a parallel
  sweep; left for the stage that touches rest machining.
- `adaptive/tiles.rs`, tiles clamped to 4096 a side: past it material would
  be dropped. A tile is 16 tool radii, so it needs a level 65,536 radii
  across, 52 m with a 1/16 in bit: not reachable.
- `adaptive/tiles.rs` `SWEPT_AT_ONCE` 48, and the flush every radius: how
  often the trail is swept out of the material. They set when the idle end
  is looked at, and are counted as part of it (`idle_ends`).
- `WINDOW_STEPS` 3, `WINDOW_RADII` 4: how big the window round a step is.
  Speed only; the window holds everything a step reads.
- `BY_AREA_SAMPLES` 32, `WELL_INSIDE` 0.01 mm: which area a pass is in, cut
  by area. A choice, not an event; no proof job cuts by area.
- `disc`'s 8 to 4096 corners: a helix's disc is drawn within its circle,
  so it never claims more cut than was.
- `ramp_way`'s "middle" where the room is half as deep as its deepest, and
  `middle_slot`'s four refusals (partly cleared by more than half a radius,
  within a radius of an earlier slot, no middle line, too short): counted
  together as `slot_refused`, which no proof job reaches.
- `pass()`'s window missing: cannot happen, as the window is made the line
  before.
- The run's warning of what is left, above a bare 1 mm²
  (`run/operation/clearing.rs`): reporting only; the measure is now told
  whole, in mm² and mm³, on the log line.
- Outside the scope of these files but reached from them: the slab and fine
  level clamps of `strategy/levels.rs` (10,000), and `deepest_point`'s stop at
  a million cells (`camcraft-geom`), which says nothing when it stops short.

## The proof parts

Made up, in code (`crates/camcraft-session/src/proof/parts.rs`), each
written as binary STL beside a job that roughs it with 3D adaptive clearing,
and run as a job file runs. A 6 mm flat, 20 mm of flute, at a load of 1.5
mm, a quarter of it, unless said; no stock to leave; tolerance 0.05.

| Part | What it is | What it is built to provoke |
|---|---|---|
| `rib-comb` | a plate 100 × 50 × 5, and on it seven free ribs of stock 40 long and 10 high, 12 mm apart, 0.1, 0.2, 0.4, 0.6, 0.8, 1.0 and 1.5 loads wide, each a block of stock of its own | thin material, the brief's thin ribs and the design's comb: ribs narrower than the load, one narrower than a tenth of it, between gaps the tool stands in |
| `fin` | a floor at Z3 with a wall 5 wide and 12 high along its +X side; the stock 0.6 mm past that wall, 6 mm past the rest | a fin 0.4 loads wide between a wall and the stock's edge, the length of the part |
| `taper` | a block 10 high, its +X side slanted in by two loads over its 40 mm; the stock flush in X | a strip from two loads wide to nothing |
| `free-ring` | a round boss 30 across and 10 high, 1024 chords; two waterline passes round it first, with 0 and 6.06 mm of stock to leave, then the roughing with rest machining | a free ring of stock 0.06 mm thick, 21 mm from the middle |
| `busy-level` | 42 islands 3 mm square on an 11 mm pitch, 7 by 6, standing 7 mm on a floor | a busy level: starts, links and the route caps among 42 islands, corridors of 2 mm for the tool's centre |
| `light-pocket` | a block 50 × 40 × 10 with a closed pocket 30 × 20, 6 deep; a load of 0.15 mm | a very light load, 2.5% of the tool, in a pocket |
| `light-outside` | a boss 30 × 20 × 6 in a block 6 mm bigger; a load of 0.15 mm | the same, round an outside |
| `full-pocket` | the light pocket at a load of the whole tool | the bare radians at the other end; the limit at a full slot |
| `full-sheet` | a sheet 1525 × 3050 × 12, five feet by ten, with two pockets 20 × 12 × 3 at far corners; a 1/16 in bit, a load of 0.3 | the simulator's cell held at its most cells: 0.27 mm, where the bit asks 0.20 and the stand-off of a third of its radius is 0.26 |
| `gentle-circle` | a round boss 80 across, 4096 chords, roughed in a closed channel 8 mm round it; a load of 1.2 | a gentle curve, its radius 13 tool radii, and a finely chorded ring: whether stay-down routes fail along it |
| `chorded-rounded` | a rounded box 80 × 60 with a rounded pocket 50 × 30 and 6 deep in its top, each outline 3000 chords | a rounded shape whose outline is thousands of short chords |
| `narrow-channel` | a block 60 × 30 × 20 with a closed channel 6.6 wide, 40 long, 15 deep; three levels | a deep narrow channel a tool and a little wide |
| `tiny` | a boss 15 × 12 × 5 in a block 2 mm bigger | a part a few tool diameters across |
| `large` | a block 200 × 150 × 8 with a plain pocket 180 × 130, 6 deep; a load of 2 | a large plain one |
| `slope` | a cone 60 across at its foot and 10 at its top, 20 high, roughed 10 mm a level with a fine stepdown of 1 mm | a slope where the fine stepdown comes into play |

Each runs in well under ten seconds (the baseline's 18 jobs in 55 s, built
once), so none needs a slower test of its own; the measurement is one ignored
test because it is a figure, not a pass or a failure. A plain test,
`proof::parts::tests::every_proof_part_is_closed`, holds that every part is
a closed mesh. The design's notched edge, inside corner sharper than the
tool, narrowing channel and hair-apart flats are not among them: stage 1 was
not asked for them.

## The measurement

`cargo test -p camcraft-session --lib -- --ignored --nocapture proof::baseline`
runs the proof parts and the held jobs that use adaptive clearing
(`fixtures/jobs/dish`, `ops-3d` and `slotted`; neither example uses it), and
prints a table, one row a job, and writes it as CSV, with the parts' STL and
jobs and each adaptive path as points, to `CAMCRAFT_PROOF_DIR` (or
`camcraft-proof` in the temporary folder). `CAMCRAFT_PROOF_ONLY=a,b` runs
only those. Its columns:

- the run's passes, links stayed down, entries, passes ended overloaded,
  areas with no room;
- what the tool could reach and left, mm² summed over the levels and mm³;
- the most engagement a steered step took, over the target
  (`acos(1 − load/R)`) and over the limit (that of twice the load, no less
  than 1.25 times the target); and the most the simulator read the tool's
  side take on a cut at a level, over the target;
- what passes shorter than the tool is across took, mm²;
- lifts, as the chip reading finds them, and how many could have stayed
  down (CC243's measure);
- seconds fed through air, and fed in all, at the feeds asked;
- seconds the whole setup took to run, on ten threads, through the shared
  lock of this machine (an i7-12700KF, its performance cores);
- columns the material check found cut into the part, and failing checks;
- and every count of the list.

### The baseline, on `main`'s behaviour at f1fdce4

| job | passes | stayed_down | entries | overloads | no_room | left_mm2 | left_mm3 | most/target | most/limit | read/target | short_removed_mm2 | lifts | could_stay | air_s | feed_s | run_s | gouged | fails |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| rib-comb | 16 | 14 | 0 | 0 | 0 | 0.0 | 0.0 | 1.045 | 0.697 | 1.241 | 0.0 | 1 | 0 | 5.8 | 30.6 | 0.2 | 0 | 0 |
| fin | 42 | 17 | 0 | 0 | 0 | 0.0 | 0.0 | 1.133 | 0.755 | 1.493 | 3.8 | 24 | 0 | 36.3 | 211.0 | 1.7 | 0 | 0 |
| taper | 7 | 6 | 0 | 0 | 0 | 0.0 | 0.0 | 1.030 | 0.686 | 1.220 | 0.0 | 0 | 0 | 11.5 | 33.8 | 0.2 | 0 | 0 |
| free-ring | 15 | 14 | 0 | 0 | 0 | 0.0 | 0.0 | 1.200 | 0.800 | 1.523 | 0.5 | 0 | 0 | 5.2 | 34.9 | 0.6 | 0 | 0 |
| busy-level | 1294 | 1269 | 0 | 0 | 0 | 0.0 | 0.0 | 1.196 | 0.797 | 1.475 | 3999.1 | 24 | 0 | 180.3 | 648.7 | 8.1 | 0 | 0 |
| light-pocket | 440 | 434 | 2 | 0 | 0 | 0.0 | 0.0 | 1.304 | 0.918 | 2.930 | 86.1 | 5 | 3 | 111.4 | 402.4 | 5.5 | 0 | 0 |
| light-outside | 45 | 43 | 0 | 0 | 0 | 0.0 | 0.0 | 1.111 | 0.782 | 1.460 | 0.0 | 1 | 0 | 15.4 | 178.1 | 2.3 | 0 | 0 |
| full-pocket | 24 | 22 | 2 | 0 | 0 | 0.0 | 0.0 | 1.000 | 0.800 | 1.002 | 6.1 | 1 | 1 | 14.4 | 37.4 | 0.6 | 0 | 0 |
| full-sheet | 107 | 105 | 2 | 0 | 0 | 0.0 | 0.0 | 1.193 | 0.810 | 1.822 | 5.8 | 1 | 0 | 71.5 | 103.2 | 3.0 | 0 | 0 |
| gentle-circle | 288 | 287 | 1 | 20 | 0 | 0.0 | 0.0 | 1.193 | 0.808 | 1.619 | 0.3 | 0 | 0 | 110.2 | 262.8 | 4.1 | 0 | 0 |
| chorded-rounded | 56 | 38 | 2 | 0 | 0 | 0.0 | 0.0 | 1.114 | 0.742 | 1.246 | 3.1 | 17 | 0 | 45.2 | 150.0 | 4.5 | 0 | 0 |
| narrow-channel | 306 | 303 | 3 | 0 | 0 | 0.0 | 0.0 | 1.270 | 0.846 | 1.498 | 332.0 | 2 | 2 | 21.2 | 70.0 | 2.0 | 0 | 0 |
| tiny | 5 | 4 | 0 | 0 | 0 | 0.0 | 0.0 | 1.023 | 0.682 | 1.134 | 0.0 | 0 | 0 | 1.4 | 6.4 | 0.1 | 0 | 0 |
| large | 148 | 146 | 2 | 0 | 0 | 0.0 | 0.0 | 1.076 | 0.693 | 1.091 | 41.8 | 1 | 1 | 272.3 | 1222.6 | 1.7 | 0 | 0 |
| slope | 29 | 4 | 0 | 0 | 0 | 0.0 | 0.0 | 1.133 | 0.755 | 1.232 | 2.1 | 24 | 2 | 15.4 | 192.8 | 1.8 | 0 | 0 |
| dish | 33 | 21 | 2 | 0 | 0 | 0.0 | 0.0 | 1.206 | 0.777 | 1.170 | 1.9 | 11 | 0 | 25.1 | 137.0 | 5.6 | 0 | 0 |
| ops-3d | 88 | 81 | 2 | 0 | 1 | 75.2 | 338.4 | 1.236 | 0.796 | 1.220 | 112.2 | 6 | 2 | 31.2 | 180.2 | 11.0 | 0 | 0 |
| slotted | 44 | 36 | 4 | 2 | 0 | 0.0 | 0.0 | 1.079 | 0.731 | 1.649 | 34.5 | 7 | 0 | 23.9 | 173.3 | 2.2 | 0 | 0 |

And every count, a row a count and a column a job (the command prints it a row a job):

| count | rib-comb | fin | taper | free-ring | busy-level | light-pocket | light-outside | full-pocket | full-sheet | gentle-circle | chorded-rounded | narrow-channel | tiny | large | slope | dish | ops-3d | slotted | all |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `orbits` | 14 | 0 | 0 | 14 | 0 | 0 | 0 | 8 | 0 | 0 | 2 | 0 | 0 | 2 | 0 | 2 | 3 | 2 | 47 |
| `orbits_again` | 0 | 0 | 0 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 |
| `orbit_takes` | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 5 |
| `empty_passes` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `empty_entries` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `dead_skipped` | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `dead_entry_room` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `futile_ends` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `air_ends` | 0 | 42 | 7 | 0 | 1294 | 434 | 45 | 16 | 107 | 268 | 46 | 306 | 5 | 146 | 29 | 31 | 85 | 36 | 2897 |
| `idle_ends` | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 8 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 10 |
| `straight_graze` | 0 | 25 | 0 | 1 | 6 | 0 | 1 | 2 | 0 | 26 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 65 |
| `straight_clearance` | 0 | 0 | 0 | 0 | 1 | 0 | 4 | 0 | 0 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 9 |
| `straight_left_room` | 0 | 15 | 6 | 0 | 102 | 2 | 39 | 0 | 0 | 2 | 14 | 0 | 4 | 0 | 27 | 20 | 19 | 4 | 254 |
| `stay_unknown` | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `stay_too_long` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `route_no_corner` | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 |
| `route_leg_refused` | 0 | 23 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 25 |
| `route_other` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `route_tries` | 0 | 0 | 0 | 0 | 22 | 0 | 0 | 0 | 0 | 0 | 4 | 0 | 0 | 0 | 23 | 8 | 0 | 2 | 59 |
| `route_corners_cut` | 0 | 0 | 0 | 1 | 61 | 0 | 0 | 0 | 0 | 32 | 14 | 0 | 0 | 0 | 26 | 3 | 1 | 3 | 141 |
| `route_corners` | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 10 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 13 |
| `stay_demoted` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `lift_lowered` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `wrong_way` | 7952 | 739 | 0 | 1695 | 2600 | 0 | 0 | 862 | 2341 | 30 | 0 | 66 | 52 | 0 | 82 | 82 | 298 | 1842 | 18641 |
| `harder_away` | 0 | 36 | 6 | 0 | 1992 | 2 | 0 | 26 | 89 | 361 | 38 | 219 | 4 | 94 | 4 | 15 | 99 | 42 | 3027 |
| `over_target_taken` | 4 | 3 | 0 | 3 | 23 | 22 | 1 | 0 | 63 | 1 | 2 | 15 | 0 | 2 | 2 | 4 | 6 | 4 | 155 |
| `lenient_steps` | 0 | 0 | 0 | 0 | 0 | 44 | 0 | 18 | 44 | 23 | 18 | 69 | 0 | 18 | 0 | 18 | 18 | 30 | 300 |
| `lenient_used` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 6 | 0 | 0 | 6 | 6 | 0 | 6 | 0 | 6 | 6 | 0 | 36 |
| `lenient_over_limit` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `under_target_taken` | 168 | 52 | 7 | 172 | 1839 | 328 | 43 | 114 | 217 | 300 | 74 | 309 | 6 | 166 | 31 | 53 | 121 | 96 | 4096 |
| `search_spent` | 840 | 1080 | 310 | 229 | 19771 | 3266 | 326 | 478 | 1487 | 3624 | 1345 | 3636 | 165 | 3390 | 775 | 960 | 2892 | 1570 | 46144 |
| `halved_no_way` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 111 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 14 | 125 |
| `turn_shortened` | 182 | 193 | 24 | 200 | 6614 | 1146 | 113 | 174 | 476 | 1234 | 176 | 1320 | 18 | 480 | 78 | 107 | 426 | 236 | 13197 |
| `straight_lengthened` | 924 | 7243 | 931 | 1049 | 23145 | 10030 | 6886 | 520 | 9867 | 5509 | 3759 | 2811 | 213 | 39958 | 7442 | 3602 | 5401 | 3128 | 132418 |
| `at_longest` | 824 | 6922 | 891 | 929 | 12348 | 7520 | 6637 | 352 | 8987 | 3475 | 3437 | 1041 | 178 | 39038 | 7278 | 3424 | 4724 | 2758 | 110763 |
| `at_shortest` | 124 | 110 | 19 | 121 | 4245 | 922 | 92 | 122 | 270 | 862 | 136 | 1269 | 10 | 332 | 63 | 90 | 266 | 136 | 9189 |
| `overload_left_room` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 20 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 22 |
| `overload_wrong_way` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `overload_over_limit` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `over_target` | 4 | 3 | 0 | 3 | 23 | 22 | 1 | 0 | 63 | 1 | 2 | 15 | 0 | 2 | 2 | 4 | 6 | 4 | 155 |
| `over_limit` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `stand_offs` | 4 | 52 | 2 | 2 | 52 | 2 | 4 | 2 | 2 | 1 | 34 | 3 | 2 | 2 | 50 | 22 | 13 | 10 | 259 |
| `stand_off_skipped` | 0 | 0 | 0 | 0 | 0 | 8 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 2 | 11 |
| `ring_opened_near` | 56 | 10 | 0 | 28 | 46 | 0 | 1 | 2 | 0 | 1 | 2 | 0 | 1 | 2 | 2 | 4 | 6 | 46 | 207 |
| `pass_cap` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `step_cap` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `start_further` | 12 | 28 | 6 | 7 | 8 | 2 | 1 | 0 | 48 | 0 | 32 | 0 | 0 | 72 | 7 | 7 | 1 | 8 | 239 |
| `start_everywhere` | 2 | 3 | 1 | 1 | 3 | 6 | 1 | 2 | 2 | 1 | 4 | 3 | 1 | 24 | 2 | 4 | 7 | 4 | 71 |
| `helix_smaller` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 1 |
| `helix_plunged` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `slot_refused` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `narrow_left` | 0 | 0 | 0 | 1 | 0 | 2 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 9 | 0 | 14 |
| `small_rounds` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `small_halved` | 0 | 0 | 0 | 0 | 0 | 12 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 6 | 49 | 0 | 67 |
| `small_touches_other` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 9 | 0 | 9 |
| `small_takes_none` | 0 | 0 | 0 | 4 | 0 | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 9 |
| `short_passes` | 2 | 2 | 0 | 10 | 998 | 252 | 0 | 14 | 25 | 1 | 4 | 300 | 0 | 22 | 3 | 3 | 32 | 16 | 1684 |
| `shallow_capped` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

## What the baseline shows

Stage 1 replaces nothing. What the parts show, for the stages after:

- **Never hit, on any part or held job:** `MAX_FUTILE`, `MAX_PASSES`,
  `MAX_STEPS`, `SMALL_ROUNDS`, a pass that cut nothing (so the dead starts
  bite only through the orbits), an entry's room cut by dead starts, a
  link too long, a helix asked for and not made, the limit ever exceeded,
  leniency ever taking a step over the limit, an overload for cutting the
  wrong way or over the limit. And, as no proof job asks for them: shallow
  areas' cap, a link lifted or lowered by `lift_height`, by-area demotion,
  a slot refused.
- **Going round on the spot is real and narrow.** 47 orbits, 28 of them on
  the rib comb and the free ring, which are built for it; 8 on the pocket at
  a full slot, and a few on most held jobs. The guards that follow from it
  (`orbits_again` 4, `dead_skipped` 2) bit only on the free ring.
- **Leniency is used.** 300 steps are taken leniently, every job with an
  entry has them, and on six jobs it changed six steps each from what strict
  steering would take; it never took one over the limit. So it is not dead
  code; it lets a step through that strict steering refuses (cutting the
  wrong way, by the counts), and removing it moves programs.
- **The route caps bite.** `ROUTE_TRIES` lifted 59 links (slope 23, busy
  level 22, dish 8); `ROUTE_CORNERS` 13 (the chorded pocket 10). On the
  slope 24 of 28 links lifted. CC243's measure says only 2 of the slope's
  24 lifts could have stayed down straight, so most of those lifts are
  ways round, given up at the cap.
- **The gentle curve does not fail as reasoned.** Round the circle 80
  across, 287 of 288 links stayed down, none lifted, no way round failed;
  26 straight links were refused for grazing and each found a way round.
  The corners there were cut to 64 32 times without harm. The reasoning
  about `ROUTE_TURN` may still hold on a curve that a link must follow far
  round; this part's links are short.
- **Short passes are the method's way through narrow room.** 1,684 passes
  shorter than the tool is across: 998 of the busy level's 1,294, each across
  a 2 mm corridor between islands, and 300 of the narrow channel's 306;
  252 at the light load. They take 4,629 mm² in all. Every one ended in air.
- **The steering's own most is 1.30 of the target at worst** (the light
  pocket), and at most 0.92 of the limit. **The simulator's reading** of the
  side's arc on level cuts is up to 2.93 of the target on the light pocket,
  1.82 on the full sheet, 1.65 on slotted: either engagement between step
  ends (the design's P1), or the reading's cell against a load of 0.15 mm;
  stage 6's raster settles which.
- **The heading search runs out often**: 46,144 steps took the last under the
  target after 14 tries, 19,771 of them on the busy level. It is safe, but
  it is a cap that decides the step.
- **`LIMIT_SHARE` binds at heavy loads**, contrary to the design's reading:
  over 90% of the tool, 1.25 × the target is more than twice the load's
  angle, π. At a full slot the limit is 1.25π, which nothing can reach, so a
  pass there never ends overloaded.
- **The stand-off on the full sheet**: the cell is 0.27 mm, a third of the
  bit's radius 0.26, so the premise of the stand-off fails as reasoned; only
  two lifted passes there, both stood off, and no gouge or failing check.
  Whether any came down at the plunge feed is not measured here.
- **What is left**: only ops-3d leaves reachable material, 75.2 mm² and
  338 mm³, the area with no room for a helix that it already warns of; 9
  thin pieces there are left as no way along took any, and 9 ways were
  refused for touching another piece.
- **Determinism**: the counts, like the programs, come from levels worked
  in parallel and summed in order; the held programs are unchanged on
  Windows and Linux.

## Stage 2: tell, don't hide

No program moves: the held programs are the same on Windows and on Linux.

- **CC247**, a note: each guard, cap or fallback that changed the path, with
  how often and where it was first hit. Each counted place says whether it
  is one (`Guard::tells`): the orbits and what follows them, a pass that cut
  nothing, a futile level, an idle end (until
  [decision 0129](0129-adaptive-clearing-on-the-exact-stock.md): it is an
  ordinary end, as one in air is), a link lifted for an end not known,
  for a cap or for a link found and then not taken, leniency that changed a
  step or took one over the limit, a stand-off skipped, a ring opened past
  `OFF_CORNERS`, the level caps, a helix asked for and not made, a slot
  refused, the thin-material round cap and a way refused for touching
  another piece. Not told: what the method does as decided, a pass ending in
  air or overloaded (decision 0007), the step lengths, the headings refused,
  the straight links refused for the reasons a link is refused, a smaller
  helix (decision 0036). Nor `search_spent`: it fires on every job, and its
  form is the steering's stage's.
- `ring_opened_near` now counts only where the cap changed the answer: a
  point off the material lay past the first 64. In stage 1 it counted every
  ring all of whose first 64 points were on the material (207); so counted,
  it bit 4 times on the fin and twice on a user's bowl, and nowhere else.
- **CC248**, a note: what the tool could reach and left, worth a pass by the
  job's tolerance, as the level judges it (shrunk by the sliver, half the
  tolerance, so wider than the tolerance): in all, mm² and mm³, and each
  level's, its area, how wide at its widest (twice the depth of its deepest
  point and the sliver), that point, and why it was left: narrower than the
  tool and no way along it took any, no room to go down into it, cavities
  not machined, a bound on the level's work reached. The run's warning above
  a bare 1 mm² is gone.
- Each `Leftover`'s volume is its area times how far its level is below the
  next level up, or the top: near enough, as what a level leaves stands at
  least to that level and the next level up cuts what it can of the rest.
- **Refused, not cut short:** more than 10,000 levels (slabs, or fine levels
  between two levels), more than 10,000 levels in shallow areas, and more
  than 4,096 tiles a side are now each an error saying so
  (`StrategyError::TooMany`), where the levels stopped short of the bottom
  and the tiles dropped material. No held job or proof part comes near any:
  the most tiles a side is the full sheet's, about 240 (3,050 mm over tiles
  16 radii of its 1/16 in bit across), and no job has more than a few dozen
  levels. `shallow_capped` goes with its cap. The bound itself, 10,000,
  decides no path: it says how much work is refused.
- A link staying down now says how near the material it passes
  (`Guards::link_least`, `link_least_between`), for stage 4 to be held to.

**What the notes say.** On the held jobs and proof parts:

- **ops-3d** is told 75.2 mm² (338 mm³) on one level, Z10.5, 6.46 mm wide at
  its widest, at X−16.959 Y−5.718: no room to go down into it. Z10.5 is the
  level on a flat face at Z10, raised by the 0.5 of stock to leave on it;
  the level below, Z10, may not stand over the face, so what is over it is
  closed at Z10.5. It is 6.46 mm wide at its widest, so only 0.46 mm of it is
  room for the 6 mm tool's centre: no helix fits (the least is half the tool,
  1.5 mm in radius), and a ramp must be as long as the least helix is across,
  3 mm (decision 0036), which that room does not give. So it is **right by
  the rules as decided**: it is left, and said (CC208 and now CC248). Whether
  a ramp so long is needed to go down into what stands only up to the next
  level is a question for the entries' stage. Not verified: the room's
  length, which was not drawn.
- **A leftover known by construction**, `cavity-left` (the plain pocket, not
  to machine cavities): 587.5 mm² at each of Z5 and Z4, 19.95 mm wide at its
  widest, at X0.000 Y0.000, cavities not machined; 1174.9 mm² and 3,525 mm³
  in all. By construction the pocket is 30 × 20, its corners rounded by the
  tool's radius, 592 mm², less the sliver round it, and 20 wide less two
  slivers, about its middle: as told. (Z5 is the slab's own level, the even
  half of the block's 10 mm; Z4 the pocket's floor.)
- **Nothing left and no guard hit, nothing said:** the taper, the light
  outside, the full sheet, the gentle circle and the tiny part get neither
  note.
- **Dust is told:** the free ring, the light pocket, the dish and a user's
  bowl are told of leftovers 0.05 to 0.07 mm wide and 0.0 to 0.1 mm² in all,
  narrower than the tool, with no way along them. They are wider than the
  tolerance, 0.05, so worth a pass by the job's own measure; they are what
  it is.
- CC247 is on 14 of the 20 runs (a user's bowl among them); its most common causes are the orbits and
  the route caps.

### Stage 2's table

The same measurement, on stage 2's build. Paths are stage 1's; the new
columns are how near a link staying down passed the material, past the
tool's edge (negative into its reach), on the whole of it and between its
ends, and the notes it got. A user's bowl is left out here: 114 passes, 83
links stayed down, 30 lifts (3 that could have stayed down), CC247 and
CC248.

| job | passes | stayed_down | entries | overloads | no_room | left_mm2 | left_mm3 | most/target | most/limit | read/target | short_removed_mm2 | lifts | could_stay | air_s | feed_s | run_s | gouged | fails | link_least | link_least_between | notes | threads |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| rib-comb | 16 | 14 | 0 | 0 | 0 | 0.0 | 0.0 | 1.045 | 0.697 | 1.241 | 0.0 | 1 | 0 | 5.8 | 30.6 | 0.2 | 0 | 0 | -0.002 | 2.889 | CC247 | 10 |
| fin | 42 | 17 | 0 | 0 | 0 | 0.0 | 0.0 | 1.133 | 0.755 | 1.493 | 3.8 | 24 | 0 | 36.3 | 211.0 | 1.7 | 0 | 0 | 0.001 | 0.001 | CC247 | 10 |
| taper | 7 | 6 | 0 | 0 | 0 | 0.0 | 0.0 | 1.030 | 0.686 | 1.220 | 0.0 | 0 | 0 | 11.5 | 33.8 | 0.2 | 0 | 0 | 0.058 | 0.237 |  | 10 |
| free-ring | 15 | 14 | 0 | 0 | 0 | 0.0 | 0.0 | 1.200 | 0.800 | 1.523 | 0.5 | 0 | 0 | 5.2 | 34.9 | 0.6 | 0 | 0 | -0.167 | 0.013 | CC247 CC248 | 10 |
| busy-level | 1294 | 1269 | 0 | 0 | 0 | 0.0 | 0.0 | 1.196 | 0.797 | 1.475 | 3999.1 | 24 | 0 | 180.3 | 648.7 | 8.0 | 0 | 0 | -0.272 | 0.013 | CC247 | 10 |
| light-pocket | 440 | 434 | 2 | 0 | 0 | 0.0 | 0.0 | 1.304 | 0.918 | 2.930 | 86.1 | 5 | 3 | 111.4 | 402.4 | 5.3 | 0 | 0 | 0.050 | 0.796 | CC247 CC248 | 10 |
| light-outside | 45 | 43 | 0 | 0 | 0 | 0.0 | 0.0 | 1.111 | 0.782 | 1.460 | 0.0 | 1 | 0 | 15.4 | 178.1 | 2.2 | 0 | 0 | 0.017 | 0.018 |  | 10 |
| full-pocket | 24 | 22 | 2 | 0 | 0 | 0.0 | 0.0 | 1.000 | 0.800 | 1.002 | 6.1 | 1 | 1 | 14.4 | 37.4 | 0.6 | 0 | 0 | -0.207 | 0.178 | CC247 | 10 |
| cavity-left | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.0 | 0.000 | 0.000 | 0.000 | 0.0 | 0 | 0 | 0.0 | -0.0 | 0.0 | 0 | 0 | - | - | CC248 | 10 |
| full-sheet | 107 | 105 | 2 | 0 | 0 | 0.0 | 0.0 | 1.193 | 0.810 | 1.822 | 5.8 | 1 | 0 | 71.5 | 103.2 | 3.0 | 0 | 0 | 0.050 | 0.234 |  | 10 |
| gentle-circle | 288 | 287 | 1 | 20 | 0 | 0.0 | 0.0 | 1.193 | 0.808 | 1.619 | 0.3 | 0 | 0 | 110.2 | 262.8 | 4.1 | 0 | 0 | -0.260 | 0.009 |  | 10 |
| chorded-rounded | 56 | 38 | 2 | 0 | 0 | 0.0 | 0.0 | 1.114 | 0.742 | 1.246 | 3.1 | 17 | 0 | 45.2 | 150.0 | 4.6 | 0 | 0 | 0.050 | 0.997 | CC247 | 10 |
| narrow-channel | 306 | 303 | 3 | 0 | 0 | 0.0 | 0.0 | 1.270 | 0.846 | 1.498 | 332.0 | 2 | 2 | 21.2 | 70.0 | 2.0 | 0 | 0 | 0.050 | 1.655 | CC247 | 10 |
| tiny | 5 | 4 | 0 | 0 | 0 | 0.0 | 0.0 | 1.023 | 0.682 | 1.134 | 0.0 | 0 | 0 | 1.4 | 6.4 | 0.1 | 0 | 0 | 0.060 | - |  | 10 |
| large | 148 | 146 | 2 | 0 | 0 | 0.0 | 0.0 | 1.076 | 0.693 | 1.091 | 41.8 | 1 | 1 | 272.3 | 1222.6 | 1.7 | 0 | 0 | 0.050 | 1.052 | CC247 | 10 |
| slope | 29 | 4 | 0 | 0 | 0 | 0.0 | 0.0 | 1.133 | 0.755 | 1.232 | 2.1 | 24 | 2 | 15.4 | 192.8 | 1.8 | 0 | 0 | 0.058 | 1.489 | CC247 | 10 |
| dish | 33 | 21 | 2 | 0 | 0 | 0.0 | 0.0 | 1.206 | 0.777 | 1.170 | 1.9 | 11 | 0 | 25.1 | 137.0 | 5.6 | 0 | 0 | 0.005 | 0.005 | CC247 CC248 | 10 |
| ops-3d | 88 | 81 | 2 | 0 | 1 | 75.2 | 338.4 | 1.236 | 0.796 | 1.220 | 112.2 | 6 | 2 | 31.2 | 180.2 | 10.3 | 0 | 0 | -0.133 | 0.186 | CC247 CC248 | 10 |
| slotted | 44 | 36 | 4 | 2 | 0 | 0.0 | 0.0 | 1.079 | 0.731 | 1.649 | 34.5 | 7 | 0 | 23.9 | 173.3 | 2.2 | 0 | 0 | -0.022 | 0.053 | CC247 | 10 |

## Stage 3: fine levels evenly up to the level above

Fine levels up a slab came up from its level a fine stepdown apart, the
last wherever it fell below the level above, as close as a hair: a user's
bowl had one 0.133 mm below the level above, a whole level of passes over
the terrace that took nothing worth one. Toward a flat they were already
spaced evenly (decision 0036). Now they are up to the level above too: as
many as keep each step within the fine stepdown, `ceil(gap / fine)` steps,
evenly, the same rule as toward a flat. No number is added.

- **No level within a sliver of another**, on any job: the nearest two levels
  of any run (`closest_levels`, the top among them) are at least 0.5 mm apart
  (ops-3d, a flat raised by its 0.5 of stock to leave over a level), and a
  user's bowl's nearest went from 0.133 to 0.631 mm. The sliver is half the
  tolerance, 0.025 mm.
- **A fault in stage 1's measurement, found here:** the `slope` part never
  asked for its fine stepdown, its job's numbers being written as `10`
  where the part looked for `10.0`; its rows in the tables above are a plain
  cone at 10 mm a level. It asks now, and a test holds that it does. It is
  also given a twin, `slope-hair`, its fine stepdown 1.664 mm, so six steps
  up from a level 10 mm below the next fell 0.016 mm short of it, under the
  sliver: the case this stage is for.
- **Before and after**, on stage 2's build and this one:

| job | | passes | links stayed down | lifts | fed, s | nearest two levels, mm |
|---|---|---|---|---|---|---|
| slope (fine 1) | before | 47 | 22 | 24 | 290.2 | 1.000 |
| | after | 47 | 22 | 24 | 290.2 | 1.000 |
| slope-hair (fine 1.664) | before | 41 | 16 | 24 | 310.9 | 0.016 |
| | after | 40 | 16 | 23 | 301.7 | 1.429 |
| a user's bowl | before | 114 | 83 | 30 | 1,819 | 0.133 |
| | after | 116 | 84 | 31 | 1,808 | 0.631 |

  On the slope with a fine stepdown of 1 the steps are whole, and nothing
  changes. No held job has a fine stepdown, so no held program moves: the
  hashes hold on Windows (the Linux run is stage 4's).
- **Peak tolerances** (`peak_heights`, `q` and `rise`) are another piece of
  code, the peaks' own, and are left.

### Stage 3's table

| job | passes | stayed_down | entries | overloads | no_room | left_mm2 | left_mm3 | most/target | most/limit | read/target | short_removed_mm2 | lifts | could_stay | air_s | feed_s | run_s | gouged | fails | link_least | link_least_between | closest_levels | notes | threads |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| rib-comb | 16 | 14 | 0 | 0 | 0 | 0.0 | 0.0 | 1.045 | 0.697 | 1.241 | 0.0 | 1 | 0 | 5.8 | 30.6 | 0.2 | 0 | 0 | -0.002 | 2.889 | 2.500 | CC247 | 10 |
| fin | 42 | 17 | 0 | 0 | 0 | 0.0 | 0.0 | 1.133 | 0.755 | 1.493 | 3.8 | 24 | 0 | 36.3 | 211.0 | 1.7 | 0 | 0 | 0.001 | 0.001 | 3.000 | CC247 | 10 |
| taper | 7 | 6 | 0 | 0 | 0 | 0.0 | 0.0 | 1.030 | 0.686 | 1.220 | 0.0 | 0 | 0 | 11.5 | 33.8 | 0.2 | 0 | 0 | 0.058 | 0.237 | 10.000 |  | 10 |
| free-ring | 15 | 14 | 0 | 0 | 0 | 0.0 | 0.0 | 1.200 | 0.800 | 1.523 | 0.5 | 0 | 0 | 5.2 | 34.9 | 0.6 | 0 | 0 | -0.167 | 0.013 | 10.000 | CC247 CC248 | 10 |
| busy-level | 1294 | 1269 | 0 | 0 | 0 | 0.0 | 0.0 | 1.196 | 0.797 | 1.475 | 3999.1 | 24 | 0 | 180.3 | 648.7 | 8.1 | 0 | 0 | -0.272 | 0.013 | 1.000 | CC247 | 10 |
| light-pocket | 440 | 434 | 2 | 0 | 0 | 0.0 | 0.0 | 1.304 | 0.918 | 2.930 | 86.1 | 5 | 3 | 111.4 | 402.4 | 5.4 | 0 | 0 | 0.050 | 0.796 | 1.000 | CC247 CC248 | 10 |
| light-outside | 45 | 43 | 0 | 0 | 0 | 0.0 | 0.0 | 1.111 | 0.782 | 1.460 | 0.0 | 1 | 0 | 15.4 | 178.1 | 2.2 | 0 | 0 | 0.017 | 0.018 | 6.000 |  | 10 |
| full-pocket | 24 | 22 | 2 | 0 | 0 | 0.0 | 0.0 | 1.000 | 0.800 | 1.002 | 6.1 | 1 | 1 | 14.4 | 37.4 | 0.6 | 0 | 0 | -0.207 | 0.178 | 1.000 | CC247 | 10 |
| cavity-left | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.0 | 0.000 | 0.000 | 0.000 | 0.0 | 0 | 0 | 0.0 | -0.0 | 0.0 | 0 | 0 | - | - | 1.000 | CC248 | 10 |
| full-sheet | 107 | 105 | 2 | 0 | 0 | 0.0 | 0.0 | 1.193 | 0.810 | 1.822 | 5.8 | 1 | 0 | 71.5 | 103.2 | 3.0 | 0 | 0 | 0.050 | 0.234 | 3.000 |  | 10 |
| gentle-circle | 288 | 287 | 1 | 20 | 0 | 0.0 | 0.0 | 1.193 | 0.808 | 1.619 | 0.3 | 0 | 0 | 110.2 | 262.8 | 4.1 | 0 | 0 | -0.260 | 0.009 | 10.000 |  | 10 |
| chorded-rounded | 56 | 38 | 2 | 0 | 0 | 0.0 | 0.0 | 1.114 | 0.742 | 1.246 | 3.1 | 17 | 0 | 45.2 | 150.0 | 4.6 | 0 | 0 | 0.050 | 0.997 | 1.000 | CC247 | 10 |
| narrow-channel | 306 | 303 | 3 | 0 | 0 | 0.0 | 0.0 | 1.270 | 0.846 | 1.498 | 332.0 | 2 | 2 | 21.2 | 70.0 | 2.0 | 0 | 0 | 0.050 | 1.655 | 5.000 | CC247 | 10 |
| tiny | 5 | 4 | 0 | 0 | 0 | 0.0 | 0.0 | 1.023 | 0.682 | 1.134 | 0.0 | 0 | 0 | 1.4 | 6.4 | 0.1 | 0 | 0 | 0.060 | - | 5.000 |  | 10 |
| large | 148 | 146 | 2 | 0 | 0 | 0.0 | 0.0 | 1.076 | 0.693 | 1.091 | 41.8 | 1 | 1 | 272.3 | 1222.6 | 1.7 | 0 | 0 | 0.050 | 1.052 | 2.000 | CC247 | 10 |
| slope | 47 | 22 | 0 | 0 | 0 | 0.0 | 0.0 | 1.217 | 0.812 | 1.232 | 2.1 | 24 | 2 | 18.7 | 290.2 | 5.5 | 0 | 0 | 0.058 | 1.489 | 1.000 | CC247 | 10 |
| slope-hair | 40 | 16 | 0 | 0 | 0 | 0.0 | 0.0 | 1.133 | 0.755 | 1.232 | 2.1 | 23 | 2 | 18.1 | 301.7 | 4.7 | 0 | 0 | 0.053 | 1.482 | 1.429 | CC247 | 10 |
| dish | 33 | 21 | 2 | 0 | 0 | 0.0 | 0.0 | 1.206 | 0.777 | 1.170 | 1.9 | 11 | 0 | 25.1 | 137.0 | 5.6 | 0 | 0 | 0.005 | 0.005 | 1.500 | CC247 CC248 | 10 |
| ops-3d | 88 | 81 | 2 | 0 | 1 | 75.2 | 338.4 | 1.236 | 0.796 | 1.220 | 112.2 | 6 | 2 | 31.2 | 180.2 | 10.0 | 0 | 0 | -0.133 | 0.186 | 0.500 | CC247 CC248 | 10 |
| slotted | 44 | 36 | 4 | 2 | 0 | 0.0 | 0.0 | 1.079 | 0.731 | 1.649 | 34.5 | 7 | 0 | 23.9 | 173.3 | 2.2 | 0 | 0 | -0.022 | 0.053 | 2.500 | CC247 | 10 |

## Stage 4: stay-down routes without caps

Stage 1 measured it: `ROUTE_TRIES` lifted 59 links (the slope 23, the busy
level 22, the dish 8) and `ROUTE_CORNERS` 13 (the chorded pocket 10): lifts
decided by 400 and 64, not by the part. Now no count decides one, and every
number a way round is held to is derived:

- **The candidates are bounded by geometry.** Every corner `v` of where the
  tool stands clear with `|from − v| + |v − to|` no more than the longest the
  stay-down level allows (of the stay-down distance, or of lifting's way, as
  decided in 0036) is a candidate: an ellipse the part fills with as many as
  it has. `ROUTE_CORNERS` is gone.
- **The search is exact and ends because the set is finite.** It is the
  shortest way over them, best first by the way so far and straight on to
  the end (which never overstates what is left, so the first way found is
  the shortest), each leg asked only where it could make a way short enough
  and asked by the same keep-out test a straight link is; each corner is
  settled once. `ROUTE_TRIES` is gone.
- **Which corners of a curve, by chord, not by angle.** Where the region
  turns away from itself, a curve round what stands, its corners are kept at
  the two ends of each such run, where a way round meets and leaves it, and
  between them at as few as keep the chord from one kept to the next within
  the margin of every point of the ring between, measured on the ring's own
  points (`taut_corners`): on a curve of radius `r`, one each `√(8 r m)` or
  so. A way round along the curve by them then falls short of it by no more
  than the margin, which is what the corners are inset by, so it stays
  inside where the tool stands clear. `ROUTE_TURN` is gone. (Its 0.26 rad
  fell short of a curve by `0.0084 r`, inside its inset only below 5.9
  radii; stage 1's gentle circle, 13 radii, did not fail by it, and nothing
  here rests on that.)
- **The margin is the precision the region is drawn to.** Where the tool
  stands clear (`Situation::free`) is the material grown by the tool and the
  sliver, its outline simplified to `coarse` and its arcs drawn to it
  (`grown_loosely`); a corner `coarse` inside it is inside it for certain,
  and the chord between two is kept to the same. So `m = coarse`, the same
  precision the level already finds starts to, written once. (`coarse` is
  itself half the tolerance and no less than 0.005 radii: those two shares
  are the error budget the steering's stage is to write down, and are left
  for it.) `ROUTE_INSET_RADII`, 0.05 radii, is gone.
- **What a link keeps off.** `GRAZE_RADII` let a link come to 0.9 of the
  tool's radius of what was left, anywhere along it. Now it keeps the tool
  the radius and the sliver off it: the sliver is what was shrunk off the
  material to judge what is worth a pass, so this is the tool off the
  material itself, as near as the level knows it. Both ends of most links
  stand exactly so far: a pass's end has swept the tool's disc there, and a
  pass's start stands where the tool is clear, the same distance. Within the
  tool and the clearance of an end, the link comes no nearer than that end
  itself is: a way along thin material can start in it, where the tool
  cannot stand so far out, and a link to it comes no deeper than it starts.
  Between, the stay-down clearance as before. `GRAZE_RADII` is gone.
- **Faster, the same answers:** the legs are asked of where the tool may be
  and of the material through their edges indexed (`Indexed`), which answers
  as every edge does. Every count of the measurement was the same with it and
  without it on all twenty runs (the programs were not compared byte for
  byte).

Measured, on stage 3's build and this one, ten threads but where said:

| job | links stayed down | lifts | could have stayed down (CC243) | ways round not found: no corner / a leg refused / too long | least a link passes the material, mm past the tool's edge, all / between | fed, s | generation, s (10 threads) |
|---|---|---|---|---|---|---|---|
| rib-comb | 14 | 1 | 0 | 0 / 0 / 0 | -0.002 / 2.889 → 2.912 | 30.6 | 0.2 |
| fin | 17 | 24 | 0 | 0 / 23 / 0 | 0.001 → 0.025 / 0.001 → 0.025 | 211.0 → 210.9 | 1.7 |
| taper | 6 | 0 | 0 | 0 / 0 / 0 | 0.058 / 0.237 → 0.185 | 33.8 | 0.2 |
| free-ring | 14 | 0 | 0 | 0 / 0 / 0 | -0.167 → 0.005 / 0.013 → 0.087 | 34.9 | 0.6 |
| busy-level | 1269 → 1298 | 24 → 1 | 0 | 0 / 0 / 0 | -0.272 → 0.025 / 0.013 → 0.028 | 648.7 → 656.3 | 8.1 → 8.3 |
| light-pocket | 434 | 5 | 3 | 2 / 0 / 0 | 0.050 / 0.796 | 402.4 | 5.4 |
| light-outside | 43 | 1 | 0 | 0 / 1 / 0 | 0.017 → 0.029 / 0.018 → 0.029 | 178.1 → 177.9 | 2.2 → 2.3 |
| full-pocket | 22 → 20 | 1 → 3 | 1 | 0 / 0 → 2 / 0 | -0.207 → 0.042 / 0.178 → 0.101 | 37.4 → 37.1 | 0.6 |
| cavity-left | 0 | 0 | 0 | 0 / 0 / 0 | - / - | -0.0 | 0.0 |
| full-sheet | 105 | 1 | 0 | 0 / 0 / 0 | 0.050 / 0.234 → 0.239 | 103.2 | 3.0 |
| gentle-circle | 287 | 0 | 0 | 0 / 0 / 0 | -0.260 → 0.025 / 0.009 → 0.026 | 262.8 → 262.7 | 4.1 → 4.4 |
| chorded-rounded | 38 → 52 | 17 → 3 | 0 | 0 / 0 / 0 | 0.050 → 0.032 / 0.997 → 0.032 | 150.0 → 162.6 | 4.6 → 7.5 |
| narrow-channel | 303 | 2 | 2 | 0 / 0 / 0 | 0.050 / 1.655 → 1.674 | 70.0 | 2.0 |
| tiny | 4 | 0 | 0 | 0 / 0 / 0 | 0.060 / - | 6.4 | 0.1 |
| large | 146 | 1 | 1 | 0 / 0 / 0 | 0.050 / 1.052 → 1.057 | 1222.6 | 1.7 |
| slope | 22 → 45 | 24 → 1 | 2 → 1 | 0 / 0 / 0 | 0.058 → 0.027 / 1.489 → 0.028 | 290.2 → 296.7 | 5.5 → 6.5 |
| slope-hair | 16 → 38 | 23 → 1 | 2 → 1 | 0 / 0 / 0 | 0.053 → 0.025 / 1.482 → 0.025 | 301.7 → 307.8 | 4.7 → 5.8 |
| dish | 21 → 28 | 11 → 4 | 0 | 0 / 0 → 1 / 0 | 0.005 → 0.033 / 0.005 → 0.033 | 137.0 → 139.6 | 5.6 → 5.7 |
| ops-3d | 81 | 6 | 2 | 0 / 1 / 0 | -0.133 → 0.050 / 0.186 → 0.292 | 180.2 → 180.1 | 10.0 → 10.3 |
| slotted | 36 → 38 | 7 → 5 | 0 | 0 / 0 → 2 / 0 | -0.022 → 0.001 / 0.053 → 0.058 | 173.3 → 175.8 | 2.2 |

- **Lifts:** the slope 24 → 1, its twin 23 → 1, the busy level 24 → 1, the
  chorded pocket 17 → 3, the dish 11 → 4, slotted 7 → 5, a user's bowl
  30 → 30 (its route failures for a leg refused 3 → 16, each straight links
  it now refuses for coming near the material, most then routed round). The
  full pocket 1 → 3: two more ways round are not found, a leg refused (its
  links had come 0.207 mm into the tool's reach), and lift. The caps' counters are gone: no way round is given
  up but for the part.
- **How near a link passes the material:** on every run but where an end
  is itself nearer, no link comes within the tool and the sliver of what is
  left (the least, 0.025 mm past the tool's edge, is the sliver); before,
  links came as far as 0.272 mm into the tool's reach (the busy level),
  0.260 round the gentle circle, 0.207 in the full pocket. **Not met as
  asked:** on the chorded pocket (0.050 → 0.032 mm), the slope (0.058 →
  0.027) and its twin (0.053 → 0.025) the least is smaller than before,
  though outside the tool's reach and the sliver: the old corners stood 0.05
  of the tool's radius, 0.15 mm, inside where the tool stands clear, and
  ways round by them stood that much off; by the region's own precision
  they stand 0.025. The rib comb (−0.002), slotted (0.001) and the free ring
  (0.005) are where a pass starts in thin material, as before.
- **Worse by count, right by rule.** Two results are worse by their count
  and right by the rule, and the rule stands:
  - *How near a link passes.* On the chorded pocket (0.050 → 0.032 mm past
    the tool's edge), the slope (0.058 → 0.027) and its twin (0.053 →
    0.025) links now pass nearer the material than before. The rule is
    derived: a link keeps the tool half the tolerance off what is left, the
    material itself as near as the level knows it. The larger figures before
    came from corners inset 0.05 of the tool's radius, a number with no
    derivation, and that inset is not to come back.
  - *The full pocket's lifts,* 1 → 3. Its two extra lifts are links that
    passed 0.207 mm inside the tool's reach of the material: that was the
    fault, and they now lift.
- **Fed time** goes up where links that lifted now stay down at the feed:
  the slope 290.2 → 296.7 s, the chorded pocket 150.0 → 162.6, the busy
  level 648.7 → 656.3, the dish 137.0 → 139.6. What the lifts took at rapid
  is not measured here; whether staying down at the feed is quicker than
  lifting is the machine's, and the rule that decides it (no longer than
  lifting would go, decision 0036) is unchanged.
- **Time on the machine.** Every adaptive program, posted before and after
  this stage, timed by the owner's run-time simulator for his router (a
  lookahead planner fitted to its real runs: 700 mm/s² each axis, 0.006 mm
  junction deviation, rapids 15,240 mm/min across and 7,620 down), seconds:

| job | before | after | |
|---|---:|---:|---:|
| slope | 337.6 | 323.1 | −4.3% |
| slope-hair | 347.1 | 333.1 | −4.0% |
| dish | 167.7 | 165.2 | −1.5% |
| busy-level | 775.7 | 766.9 | −1.1% |
| light-outside | 202.2 | 201.0 | −0.6% |
| taper | 55.6 | 55.3 | −0.5% |
| tiny | 27.6 | 27.5 | −0.4% |
| ops-3d | 212.6 | 212.1 | −0.2% |
| fin | 255.9 | 255.3 | −0.2% |
| chorded-rounded | 189.4 | 189.0 | −0.2% |
| gentle-circle | 302.6 | 302.4 | −0.1% |
| slotted | 204.7 | 205.2 | **+0.2%** |
| full-pocket | 60.4 | 61.3 | **+1.5%** |
| the rest | | | the same |

  A user's bowl: **+0.1%**. The lifts saved outweigh the feed where the
  stage took many away; the full pocket is slower by its two lifts, slotted
  and a user's bowl by a few tenths of a percent, where links now stay down
  at the feed where a lift was quicker on this machine. The rule that
  decides between them, staying down where it is no longer than lifting
  would go, is unchanged: deciding by the machine's own time is the owner's.
- **Generation time**, on one thread and on ten: the busy level 10.8 → 11.0
  s and 8.1 → 8.3 s; the slope 7.4 → 8.7 s and 5.5 → 6.5 s; the chorded pocket
  8.7 → 12.2 s and 4.6 → 7.5 s; a user's bowl, ten threads, 81 → 79 s. The
  exact search over every corner costs seconds, not minutes; without the
  index the chorded pocket took 31.6 s on one thread.
- **Pictures**, the slope's and the busy level's links seen from above,
  looked at: on the slope, before, two dozen lifts crossed the cone from one
  side of a fine level's ring to the other; after, the links go round the
  cone along the ring and one lift is left, the slab's first. On the busy
  level, before, 22 lifts crossed the field; after, one, and the links run
  along the cleared corridors between the islands, some of them long.

### Stage 4's table

| job | passes | stayed_down | entries | overloads | no_room | left_mm2 | left_mm3 | most/target | most/limit | read/target | short_removed_mm2 | lifts | could_stay | air_s | feed_s | run_s | gouged | fails | link_least | link_least_between | closest_levels | notes | threads |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| rib-comb | 16 | 14 | 0 | 0 | 0 | 0.0 | 0.0 | 1.045 | 0.697 | 1.241 | 0.0 | 1 | 0 | 5.8 | 30.6 | 0.2 | 0 | 0 | -0.002 | 2.912 | 2.500 | CC247 | 10 |
| fin | 42 | 17 | 0 | 0 | 0 | 0.0 | 0.0 | 1.133 | 0.755 | 1.533 | 3.8 | 24 | 0 | 36.2 | 210.9 | 1.7 | 0 | 0 | 0.025 | 0.025 | 3.000 | CC247 | 10 |
| taper | 7 | 6 | 0 | 0 | 0 | 0.0 | 0.0 | 1.030 | 0.686 | 1.220 | 0.0 | 0 | 0 | 11.4 | 33.8 | 0.2 | 0 | 0 | 0.058 | 0.185 | 10.000 |  | 10 |
| free-ring | 15 | 14 | 0 | 0 | 0 | 0.0 | 0.0 | 1.200 | 0.800 | 1.523 | 0.5 | 0 | 0 | 5.2 | 34.9 | 0.6 | 0 | 0 | 0.005 | 0.087 | 10.000 | CC247 CC248 | 10 |
| busy-level | 1300 | 1298 | 0 | 0 | 0 | 0.0 | 0.0 | 1.196 | 0.797 | 1.495 | 4013.2 | 1 | 0 | 190.0 | 656.3 | 8.3 | 0 | 0 | 0.025 | 0.028 | 1.000 | CC248 | 10 |
| light-pocket | 440 | 434 | 2 | 0 | 0 | 0.0 | 0.0 | 1.304 | 0.918 | 2.930 | 86.1 | 5 | 3 | 111.4 | 402.4 | 5.4 | 0 | 0 | 0.050 | 0.796 | 1.000 | CC247 CC248 | 10 |
| light-outside | 45 | 43 | 0 | 0 | 0 | 0.0 | 0.0 | 1.111 | 0.782 | 1.460 | 0.0 | 1 | 0 | 14.9 | 177.9 | 2.3 | 0 | 0 | 0.029 | 0.029 | 6.000 |  | 10 |
| full-pocket | 24 | 20 | 2 | 0 | 0 | 0.0 | 0.0 | 1.000 | 0.800 | 1.002 | 6.1 | 3 | 1 | 14.1 | 37.1 | 0.6 | 0 | 0 | 0.042 | 0.101 | 1.000 | CC247 | 10 |
| cavity-left | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.0 | 0.000 | 0.000 | 0.000 | 0.0 | 0 | 0 | 0.0 | -0.0 | 0.0 | 0 | 0 | - | - | 1.000 | CC248 | 10 |
| full-sheet | 107 | 105 | 2 | 0 | 0 | 0.0 | 0.0 | 1.193 | 0.810 | 1.822 | 5.8 | 1 | 0 | 71.5 | 103.2 | 3.0 | 0 | 0 | 0.050 | 0.239 | 3.000 |  | 10 |
| gentle-circle | 288 | 287 | 1 | 20 | 0 | 0.0 | 0.0 | 1.193 | 0.808 | 1.619 | 0.3 | 0 | 0 | 111.0 | 262.7 | 4.4 | 0 | 0 | 0.025 | 0.026 | 10.000 |  | 10 |
| chorded-rounded | 56 | 52 | 2 | 0 | 0 | 0.0 | 0.0 | 1.114 | 0.742 | 1.246 | 3.1 | 3 | 0 | 56.1 | 162.6 | 7.5 | 0 | 0 | 0.032 | 0.032 | 1.000 | CC247 | 10 |
| narrow-channel | 306 | 303 | 3 | 0 | 0 | 0.0 | 0.0 | 1.270 | 0.846 | 1.498 | 332.0 | 2 | 2 | 21.2 | 70.0 | 2.0 | 0 | 0 | 0.050 | 1.674 | 5.000 | CC247 | 10 |
| tiny | 5 | 4 | 0 | 0 | 0 | 0.0 | 0.0 | 1.023 | 0.682 | 1.134 | 0.0 | 0 | 0 | 1.4 | 6.4 | 0.1 | 0 | 0 | 0.060 | - | 5.000 |  | 10 |
| large | 148 | 146 | 2 | 0 | 0 | 0.0 | 0.0 | 1.076 | 0.693 | 1.091 | 41.8 | 1 | 1 | 272.3 | 1222.6 | 1.7 | 0 | 0 | 0.050 | 1.057 | 2.000 | CC247 | 10 |
| slope | 47 | 45 | 0 | 0 | 0 | 0.0 | 0.0 | 1.217 | 0.812 | 1.232 | 2.1 | 1 | 1 | 24.3 | 296.7 | 6.5 | 0 | 0 | 0.027 | 0.028 | 1.000 |  | 10 |
| slope-hair | 40 | 38 | 0 | 0 | 0 | 0.0 | 0.0 | 1.133 | 0.755 | 1.232 | 2.1 | 1 | 1 | 23.5 | 307.8 | 5.8 | 0 | 0 | 0.025 | 0.025 | 1.429 | CC247 | 10 |
| dish | 33 | 28 | 2 | 0 | 0 | 0.0 | 0.0 | 1.206 | 0.777 | 1.170 | 1.9 | 4 | 0 | 27.4 | 139.6 | 5.7 | 0 | 0 | 0.033 | 0.033 | 1.500 | CC247 CC248 | 10 |
| ops-3d | 88 | 81 | 2 | 0 | 1 | 75.2 | 338.4 | 1.236 | 0.796 | 1.220 | 112.2 | 6 | 2 | 31.2 | 180.1 | 10.3 | 0 | 0 | 0.050 | 0.292 | 0.500 | CC247 CC248 | 10 |
| slotted | 44 | 38 | 4 | 2 | 0 | 0.0 | 0.0 | 1.079 | 0.731 | 1.649 | 34.5 | 5 | 0 | 26.8 | 175.8 | 2.2 | 0 | 0 | 0.001 | 0.058 | 2.500 | CC247 | 10 |

## Stage 5: getting in

- **The largest helix that fits**, in place of halving: the one asked for
  where it fits, else, between the least and it, the largest that does,
  found by halving the gap between one that fits and one that does not to
  the arc tolerance, `ceil(log2((asked − least) / arc))` halvings; room
  only shrinks as a helix grows, so that is the largest. `HELIX_SIZES` is
  gone. (Decision 0036 is amended.) It moved one helix, on ops-3d.
- **A ramp on the true middle line: not done.** `Region::middle_line`, the
  line slots run along, traces only 0.60 mm of the narrow channel's room for
  the tool's centre, a strip 0.59 mm wide and 34 mm long; on it the channel
  had no ramp and was left whole, 755 mm² on its three levels. The ramp
  keeps the half-depth ring it had. The middle line's trace of a thin strip
  is a fault of its own, in the geometry, to be mended before this can land.
- **Slot eligibility, exact.** Two shares are gone:
  - *Within a radius of an earlier slot's line:* a slot whose sweep takes
    nothing worth a pass is none, which is what a slot along one already cut
    is.
  - *Partly cleared by more than half a radius:* the reason written was that
    a clearing makes a hole the middle line goes round as round an island.
    So the test is that: an area whose room has a hole that where the tool
    may be does not is not slotted. (First tried, and wrong: an area counts
    as partly cleared wherever what is left fails to cover where the tool
    may be by more than the tolerance. The held slotted job then lost two of
    its four slots and passes ended overloaded 56 times instead of 2.)
- **A slot's ramp starts at the end of its line nearest the tool**, or round
  a closed line at its point nearest, wherever the tool's place is known:
  along an open line by which end the ramp starts from, its ways down being
  odd or even, counted as the ramp counts them; the line and its sweep are
  the same. A slab's own first slot is placed as before: knowing where the
  tool is would need the slab above finished first, the slabs worked one
  after another, and its comment now says so. Crossings to slot starts: the
  held slotted job 114.6 → 55.8 mm; a user's bowl 902 → 710 mm.
- **The helix's heading is left +X**, and its comment says why: the bore is
  round and the material stands its radius off all round it, so every point
  of its circle is as good a start as any other by the rule every start is
  found by. No rule picks one.
- **ops-3d's 75 mm² left for no room**, drawn and measured: the tool's
  centre has 0.82 mm² over it, 0.50 mm wide and 0.53 mm along its middle. It
  is a pocket 6.46 mm wide at its widest for a 6 mm tool. No ramp of any
  length fits in 0.53 mm, so decision 0036's least ramp length is not what
  leaves it, and a least length worked out from the depth to go down would
  leave it too. Only a plunge reaches it, which is the entry setting. No
  change is proposed.
- **What may not change still holds**: the slot's line and sweep, its feed
  (`slot_feed`), its steep descent through air, a lap's depth and the lap
  there and back are held by their tests, and they pass.

Measured, on stage 4's build and this one (machine time by the owner's
simulator; generation on ten threads, and on one where given):

| job | passes | stayed_down | lifts | entries | starved | removed_mm3 | left_mm2 | slot_crossing | feed_s | run_s | overloads | machine s | gen s (1 thread) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| rib-comb | 16 | 14 | 1 | 0 | 0 | 2903 | 0.0 | 0.0 | 30.6 | 0.2 | 0 | 54.2 |  |
| fin | 42 | 17 | 24 | 0 | 0 | 32632 | 0.0 | 0.0 | 210.9 | 1.8 → 1.7 | 0 | 255.3 |  |
| taper | 7 | 6 | 0 | 0 | 0 | 7856 | 0.0 | 0.0 | 33.8 | 0.2 | 0 | 55.3 |  |
| free-ring | 15 | 14 | 0 | 0 | 0 | 10744 | 0.0 | 0.0 | 34.9 | 0.6 | 0 | 57.5 |  |
| busy-level | 1300 | 1298 | 1 | 0 | 0 | 66144 | 0.0 | 0.0 | 656.3 | 8.8 → 8.2 | 0 | 766.9 | 11.0 → 11.1 |
| light-pocket | 440 | 434 | 5 | 2 | 0 | 3540 | 0.0 | 0.0 | 402.4 | 5.5 → 5.4 | 0 | 444.7 |  |
| light-outside | 45 | 43 | 1 | 0 | 0 | 4463 | 0.0 | 0.0 | 177.9 | 2.3 | 0 | 201.0 |  |
| full-pocket | 24 | 20 | 3 | 2 | 0 | 3547 | 0.0 | 0.0 | 37.1 | 0.6 | 0 | 61.3 |  |
| cavity-left | 0 | 0 | 0 | 0 | 0 | 0 | 0.0 | 0.0 | -0.0 | 0.0 | 0 | 20.0 |  |
| full-sheet | 107 | 105 | 1 | 2 | 0 | 1431 | 0.0 | 0.0 | 103.2 | 3.1 → 3.0 | 0 | 142.5 |  |
| gentle-circle | 288 | 287 | 0 | 1 | 0 | 37083 | 0.0 | 0.0 | 262.7 | 4.5 → 4.4 | 20 | 302.4 |  |
| chorded-rounded | 56 | 52 | 3 | 2 | 0 | 10111 | 0.0 | 0.0 | 162.6 | 7.4 → 7.6 | 0 | 189.0 | 12.2 → 12.3 |
| narrow-channel | 306 | 303 | 2 | 3 | 0 | 3810 | 0.0 | 0.0 | 70.0 | 2.1 → 2.0 | 0 | 110.9 |  |
| tiny | 5 | 4 | 0 | 0 | 0 | 621 | 0.0 | 0.0 | 6.4 | 0.1 | 0 | 27.5 |  |
| large | 148 | 146 | 1 | 2 | 0 | 140436 | 0.0 | 0.0 | 1222.6 | 1.7 | 0 | 1252.5 |  |
| slope | 47 | 45 | 1 | 0 | 0 | 80022 | 0.0 | 0.0 | 296.7 | 6.6 | 0 | 323.1 | 8.7 → 8.8 |
| slope-hair | 40 | 38 | 1 | 0 | 0 | 79410 | 0.0 | 0.0 | 307.8 | 5.8 → 5.9 | 0 | 333.1 |  |
| dish | 33 | 28 | 4 | 2 | 0 | 23375 | 0.0 | 0.0 | 139.6 | 5.6 → 5.5 | 0 | 165.2 | 19.6 → 19.5 |
| ops-3d | 88 → 89 | 81 → 82 | 6 | 2 | 0 | 25454 → 25455 | 75.2 | 0.0 | 180.1 → 180.2 | 10.2 → 11.0 | 0 | 212.1 |  |
| slotted | 44 → 41 | 38 → 35 | 5 | 4 | 0 | 22323 → 22325 | 0.0 | 114.6 → 55.8 | 175.8 → 174.8 | 2.2 → 2.3 | 2 → 1 | 205.2 → 203.4 (-0.9%) | 6.3 → 6.4 |

- **Material removed** is the same to a few mm³ (ops-3d +1, slotted +2, a
  user's bowl +12), what is left is not up anywhere (a user's bowl 0.1 →
  0.0 mm²), and no entry went into less room than before: no helix or ramp
  took less than the tool's own body (CC241, none before or after).
- A user's bowl: 116 → 114 passes, 30 → 27 lifts, machine time −0.3%.

## Stage 6: the steering's numbers — not landed but for the limit

Each was tried on every job and proof part and measured; the derived
forms made programs worse by the measures they had to hold, so only the
limit lands, and it moves no program.

- **The limit, derived.** Decision 0007's limit is the engagement of twice
  the load's width. Twice the load is never less than 1.25 times the target
  (the least ratio of the two angles is √2, as the load goes to nothing) but
  past a load of the tool's radius, where twice the load is more than the
  tool is across and the limit is a full slot, π. `LIMIT_SHARE` bound only
  there, above a load of 90% of the tool, raising the limit past π, where no
  step's engagement can reach it. It is gone; the code says the limit is
  twice the load's engagement, a full slot past a load of the radius. No
  count of the measurement moved.
- **Step length from the chord and the load, tried and not landed.** The
  step after one turned by `θ` over a length `s`, `√(8 ε s/θ)`, its chord
  within the tolerance of the curve, no longer than the load, nor shorter
  than the tolerance, in place of the seven step constants. Against stage
  5, on the four-load pockets and every job: passes ended going round on
  the spot no more (the steps are too long for the guard to see a turn
  within a radius) and ended in air instead, and the passes shorter than the
  tool rose sharply: machine time +34% on the busy level, +49% on the narrow
  channel, +12% round the gentle circle, +11% on a user's bowl (574 passes
  where it had 114), better only on the light pocket (−23%), the slopes and
  the dish. With the air threshold kept as it was, the same. The step's
  bound by the load is what holds the engagement between step ends (below);
  it cannot be had without what bounds how a pass turns and ends, Group B's.
- **The steering's tolerances, tried and not landed.** Close enough to the
  target: a bite within the tolerance of the load's, `target − acos(1 −
  (L − ε)/R)`, in place of 3% of the target and 2e-3 rad; the wrong way by
  as much; air at the engagement of a bite a sliver deep. The first two
  alone: most jobs within half a percent, but the held slotted job +5.6% on
  the machine (56 passes where it had 41), the large pocket +1.7%, the light
  pocket +1.5%. The air threshold with them is above (no better). Each is
  left as it was, `WITHIN_SHARE`, `WITHIN_LEAST`, `AIR_SHARE`, `AIR_LEAST`
  and `WRONG_WAY` among them, with these figures against them.
- **Not tried, for want of a derivation in hand:** the stand-off asked of
  the material the linker reads (the simulator's pitch reaches the
  operation, but which of the linker's tests a stand-off must clear was not
  worked out), and one error budget for `BY_AREA_SAMPLES`, `WELL_INSIDE`,
  `MARGIN` and `coarse`'s two shares.
- **`search_spent`.** With stage 5's steps it fired 46,144 times on stage 1's
  jobs; with steps by the chord it fell to less than half (the busy level
  19,685 → 11,533), as fewer, longer steps search fewer headings. Whether a
  step taken under the target after 14 tries is the method working or the
  search too short was not settled: its bound is not derived, and it stays.
- **The engagement on a fine raster.** Each program's path read on a 0.05 mm
  raster of its stock above its part (the part read from the setup's own
  mesh, so a wall the tool runs along is not material), every feed move
  lowering it under the tool's disc, every pass's level move read every
  0.05 mm for the arc of its leading half in material, a cell's half-diagonal
  inside the tool so a cell its edge only touches is not read. On stage 5's
  build, at the four loads:

| part | load, % of the tool | target | limit | most read | over the limit |
|---|---:|---:|---:|---:|---|
| light-pocket | 2.5 | 18.2° | 25.8° | 55.5° | 1 of 146,932 samples, at the pocket's inside corner (X−11.995 Y−6.995) |
| pocket-10 | 10 | 36.9° | 53.1° | 26.0° | none of 38,974 |
| tiny (a quarter) | 25 | 60.0° | 90.0° | 60.5° | none of 2,645 |
| pocket-40 | 40 | 78.5° | 126.9° | 65.0° | none of 10,966 |
| full-pocket | 100 | 180° | 180° | 131.5° | none of 4,950 |

  **The light pocket's 2.93 times the target is real**, not the reading's
  cell: the simulator's reading said 53°; read on this raster with the part,
  the most is 55.5°, 3.05 times the target, at one sample of 147 thousand, in
  the pocket's inside corner, where, as reasoned and not traced, a step
  0.6 mm long, four times the load, crosses the corner and takes its material
  between the step's ends (read
  without the part, the walls gave 95°, which is why the part is read). It
  is what the step's bound by the load is for; with the
  steps by the chord and the load tried above it fell to 42.5°, still over
  the limit at that one sample. Not read: the other jobs and proof parts on
  the raster (the five pockets above only), the full sheet, a user's bowl.

## Group A: baseline against now

The measurement on stage 1's build (the baseline, `main`'s behaviour)
against now, on stage 6's build. Machine time is the owner's simulator; for
stage 1 it is stage 3's build, the same paths but where a fine stepdown
moved them (*). The slope's baseline row has no fine stepdown: stage 1's part
did not ask for it.

| job | passes | links stayed down | lifts | could stay (CC243) | left mm² | fed s | generation s | machine s | removed mm³ (now) |
|---|---|---|---|---|---|---|---|---|---|
| rib-comb | 16 | 14 | 1 | 0 | 0.0 | 30.6 | 0.2 | 54.2 | 2903 |
| fin | 42 | 17 | 24 | 0 | 0.0 | 211.0 → 210.9 | 1.7 | 255.9 → 255.3 (-0.2%) | 32632 |
| taper | 7 | 6 | 0 | 0 | 0.0 | 33.8 | 0.2 | 55.6 → 55.3 (-0.5%) | 7856 |
| free-ring | 15 | 14 | 0 | 0 | 0.0 | 34.9 | 0.6 | 57.5 | 10744 |
| busy-level | 1294 → 1300 | 1269 → 1298 | 24 → 1 | 0 | 0.0 | 648.7 → 656.3 | 8.1 → 8.3 | 775.7 → 766.9 (-1.1%) | 66144 |
| light-pocket | 440 | 434 | 5 | 3 | 0.0 | 402.4 | 5.5 | 444.7 | 3540 |
| light-outside | 45 | 43 | 1 | 0 | 0.0 | 178.1 → 177.9 | 2.3 | 202.2 → 201.0 (-0.6%) | 4463 |
| pocket-10 | – → 124 | – → 122 | – → 1 | – → 1 | – → 0.0 | – → 123.4 | – → 1.7 | 151.1 | 3541 |
| pocket-40 | – → 34 | – → 32 | – → 1 | – → 1 | – → 0.0 | – → 51.1 | – → 0.8 | 74.7 | 3545 |
| full-pocket | 24 | 22 → 20 | 1 → 3 | 1 | 0.0 | 37.4 → 37.1 | 0.6 | 60.4 → 61.3 (+1.5%) | 3547 |
| cavity-left | – → 0 | – → 0 | – → 0 | – → 0 | – → 0.0 | – → -0.0 | – → 0.0 | 20.0 | 0 |
| full-sheet | 107 | 105 | 1 | 0 | 0.0 | 103.2 | 3.0 | 142.5 | 1431 |
| gentle-circle | 288 | 287 | 0 | 0 | 0.0 | 262.8 → 262.7 | 4.1 → 4.4 | 302.6 → 302.4 (-0.1%) | 37083 |
| chorded-rounded | 56 | 38 → 52 | 17 → 3 | 0 | 0.0 | 150.0 → 162.6 | 4.5 → 7.5 | 189.4 → 189.0 (-0.2%) | 10111 |
| narrow-channel | 306 | 303 | 2 | 2 | 0.0 | 70.0 | 2.0 | 110.9 | 3810 |
| tiny | 5 | 4 | 0 | 0 | 0.0 | 6.4 | 0.1 | 27.6 → 27.5 (-0.4%) | 621 |
| large | 148 | 146 | 1 | 1 | 0.0 | 1222.6 | 1.7 | 1252.5 | 140436 |
| slope | 29 → 47 | 4 → 45 | 24 → 1 | 2 → 1 | 0.0 | 192.8 → 296.7 | 1.8 → 6.6 | 323.1 | 80022 |
| slope-hair | – → 40 | – → 38 | – → 1 | – → 1 | – → 0.0 | – → 307.8 | – → 5.9 | 347.1 → 333.1 (-4.0%)* | 79410 |
| dish | 33 | 21 → 28 | 11 → 4 | 0 | 0.0 | 137.0 → 139.6 | 5.6 | 167.7 → 165.2 (-1.5%) | 23375 |
| ops-3d | 88 → 89 | 81 → 82 | 6 | 2 | 75.2 | 180.2 | 11.0 | 212.6 → 212.1 (-0.2%) | 25455 |
| slotted | 44 → 41 | 36 → 35 | 7 → 5 | 0 | 0.0 | 173.3 → 174.8 | 2.2 → 2.3 | 204.7 → 203.4 (-0.6%) | 22325 |

## Stages after this one

The rework's design is the coordinator's; each stage is a branch of its own
on this record, shown to the owner before it lands. Stage 1 does not replace
or retune anything.

## Amended: what is left, said honestly (2026-11-30)

Found on the owner's own job: 0.14.0 ran one level of a user's part to the
pass cap, left a band 12 mm wide, and the run said all checks passed, as
CC248 is a note. Main's loop fix cures that part (3,396 passes, no bound).
Two changes, neither moving a path or a feed:

- **A piece left counts as left only where it is thicker than the radial
  stock the operation is asked to leave, and never less than the record's
  own tolerance** (what was counted before). The finish is already asked to
  take that much off the part's surface. Each piece of what a level left is
  measured at its widest; those no thicker are counted apart, how many and
  how much, CC248 says so and that they are within the stock to leave, and
  the scorecard's "complete" follows the same line. With no stock to leave
  nothing changes. On the proof measurement: a user's bowl, a user's part
  and the full sheet now read complete (each left only pieces within its
  stock), and the 3D test part tells 8 pieces, 0.04 mm², apart from its
  75.2 mm² it had no room to go down into. (A piece within the stock but
  away from the part's surface is not one a finish passes over; none was
  found here, and it is counted as within all the same, as decided.)
- **A level that ends on a bound fails the job's checks**: CC115, with how
  much it left and where. A bound is its passes (50,000), its steps
  (20,000,000) or passes in a row that cut nothing (64). No proof part, held
  job or user's part measured ends a level on one now.
