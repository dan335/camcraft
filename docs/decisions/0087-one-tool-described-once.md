# 0087 — One tool, described once: a profile of lines and arcs

**Status:** decided, 2026-12-08: the owner's list, item 6 (one general tool,
described once), the design and its six stages. Stage 1 built: a V-bit or
chamfer mill keeps clear of faces avoided. No program held before it moves;
one new held job, `fixtures/jobs/v-bit-avoid.camcraft`. · **Milestone:** 0.20.0

## Question

A cutter is a bullnose (a flat, a ball and a corner radius are three of it)
or a cone (a V-bit, a chamfer mill, a drill's point), each with its own exact
mathematics for the drop, the touch, the level work and the gouge check. The
same tool is described four ways: for dropping, for level work, for the
simulator and for the holder. What that costs:

- A V-bit or chamfer mill was refused wherever a face is avoided: grown by a
  clearance it is no longer a cone, and stock to leave grew only the bullnose
  family (`EffectiveTool::of`, `ToolError::ConeStock`).
- A thread mill is modelled as a cone; a tapered ball, a tapered bullnose
  would each need code of their own.

Is there one description of a tool that every reader can take, with the
exact drop kept, and no program moving?

## The design chosen

- **A tool is a profile**: from the axis out, up to about six segments, each
  a line or an arc, ending where the side stands upright. It is **convex**:
  its slope never falls going out. Convexity is what keeps decision 0045's
  argument, that the drop onto one triangle is concave along a straight move,
  and with it the gouge check, the first entry and the bounds that hold
  because a profile only rises. Flat, ball, bullnose, cone, a drill's point,
  a tapered ball, a tapered bullnose, and any of them grown by stock to
  leave, are such profiles.
- **Today's four forms are kept bit for bit**, as tagged cases of the
  profile, each routed to the code that drops it now: a flat and a ball use
  closed forms where a general edge solve is a search, and an extra valid
  candidate can win a level facet by one unit in the last place, so a general
  solve cannot promise the same bits. The numbers are built by today's
  expressions.
- **The general solve serves only a profile that is none of the four**, and
  is the existing code taken segment by segment: a vertex at `pz - h(d)`; an
  edge by the search that already takes any convex `h`; a facet at a crease
  circle for a line (the cone's loop) or at the tangent point for an arc
  (the bullnose's offset), the tangent checked to lie in the arc's span. No
  new mathematics. It is held to the special forms within 1e-9 by the
  cross-checks the drop-cutter's tests already make.
- **Stock to leave grows the profile itself**: lines move out, arcs grow,
  creases become arcs of radius `min(a, b)`, a flat middle widens by
  `b - min(a, b)`, and the tip is set `a` lower. A cone grown is a flat, an
  arc, its flank and an arc.
- **Out: a lollipop, a dovetail and a T-slot cutter.** Seen from above each
  is only its convex underside. Cutting an undercut needs an upper profile
  too, a drop split into convex pieces, and material that may be more than
  one height a spot (the owner's list, item 7); none of that is here.

## Stages

1. **A cone grown, as pieces** (built, below). The convex pieces the
   fixtures already grow a V-bit to, shared, widened for a clearance that
   differs beside and down; the refusal of a V-bit where faces are avoided
   lifted. One new held job.
2. **The profile as data behind `Cutter`**: `height_at`, `radius_at`,
   `slopes` and `surface_at` worked out from it, equal to today's by
   `to_bits`.
3. **The general drop and touch** for a profile that is none of the four;
   stage 1's pieces replaced by it. Stage 1's held job may move by about
   1e-9 mm, recorded and said.
4. **Stock to leave on every profile**: `ConeStock` goes, and with it the
   refusals of stock to leave and overthickness on a cone, the whole part's
   `drop_by` taking a cone's drop higher instead of growing it, and the
   linker's slim tool falling back to the tool.
5. **New kinds** in the job format and the tool library's CSV, and the tool
   drawn from its profile; a thread mill keeps its own outline.
6. **The holder** last, or never: it is stepped cylinders and frusta now,
   and nothing asks more of it.

## Stage 1, as built

- **One construction.** `ball_grown_cone` in
  `crates/camcraft-core/src/cutter/allowance.rs` builds a cone grown by a
  ball of `m` as three convex pieces, each a tool the drop-cutter drops
  exactly: its tip grown, a corner-radius tool `m` round and `m` below it;
  its flank moved `m` out, a cone of the same angle whose flat tip is where
  the flank meets the rounded tip, `m·sin α` below it; and its rim grown, a
  corner-radius tool `m` round whose corner's middle is the rim. It is the
  code the fixtures had (decision 0080, stage 2), moved, and the fixtures'
  `cone_grown` now calls it: their tests and the held fixture job,
  `clamped`, say their answers have not moved by a bit.
- **`Grown`**, beside `EffectiveTool`: a tool grown by stock to leave as the
  convex pieces whose union it is, each an `EffectiveTool` whose drop is
  where the real tip comes to rest, so the whole rests on the highest. For
  everything `EffectiveTool::of` takes, the bullnose family grown or shrunk
  and a cone with no stock or shrunk all round, it is that one tool, made by
  the same call (`Grown::One`). For a cone grown, stock `(b, a)` read as
  allowance.rs reads it, a disc of `b - m` beside, a segment of `a - m` down
  and a ball of `m`, `m = min(a, b)`: the cone widened by `b - m` (a cone
  again, its tip and side wider), set `a - m` lower, then grown by the ball
  as the three pieces, or, where `m` is nothing, that cone alone, or where
  `m` is less than nothing, that cone shrunk as allowance.rs shrinks one.
- **A part in groups holds a group's tool as `Grown`**
  (`crates/camcraft-core/src/cutter/surfaces.rs`). A drop over a group is the
  highest of its pieces' drops; the region at a level takes each piece
  against the group's mesh as its own entry (`LevelReach::grouped`); a seat
  shrunk for a check, or a group's tool grown by the tolerance to ask
  whether it touches a face, is grown again from the real tool and the
  whole stock, so it is exact, not each piece shrunk on its own. What holds
  the tool there, for the contact question (decision 0049), is asked of
  every piece, and a second contact by another piece of the same group
  counts as one by another group did. The sweep that finds a straight
  move's first entry (`keep_out.rs`, `Sweep`) keeps which group each piece
  is of, so it names groups as before.
- **The refusal is lifted** (`Operation::cannot_use`): a V-bit or chamfer
  mill may avoid faces. A group machined with offsets of its own is refused
  there, in plain words, where before only the run refused it with
  `ConeStock`: a V-bit cuts faces machined to size. Its stock to leave stays
  refused, and the whole part's `drop_by` still takes a cone's drop higher
  rather than growing it: stage 4.
- **Nothing else moves.** The whole part's drop is the code it was. Over a
  part in groups, a tool `EffectiveTool::of` takes is one piece, the same
  tool by the same call, dropped once: the loop over pieces runs once, and
  the highest of one drop is that drop. Every program held before posts the
  same bytes (`golden::`). Only a cone over a part in groups, which no held
  program had, takes the new road.

### How it is proved

- **Against an answer worked out apart**
  (`cutter::allowance::tests::a_vbit_grown_is_held_to_one_worked_out_apart`).
  The lowest the grown tool reaches at each distance from its axis is worked
  out from the V-bit's radius, tip and angle alone, the lowest of every ball
  of `m` round a point of its profile drawn `b - m` wider, less `a - m`, by
  golden section; a drop onto a triangle is the highest, over the triangle,
  of a point less that, by golden section across and along it. Nothing of it
  is the code that builds or drops the pieces. Held to it: 90° and 60°
  V-bits, sharp and with a 1 mm flat tip, grown by `(0.5, 0.5)`,
  `(1.0, 0.4)`, `(0.4, 1.0)` and `(0.8, 0)`, dropped on a corner, on an edge
  and on facets sloping 10°, 40°, 55° and 70°, where the rounded tip, the
  flank and the rounded rim each hold it. All 324 drops that reach agree,
  the worst by 1.1e-13 mm, where the fixtures' test allows 1e-5; where the
  one finds nothing under the tool, so does the other.
- **The same pieces as the fixtures'**, bit for bit, and every tool
  `EffectiveTool::of` takes one piece of itself (`allowance::tests`).
- **A run** (`run::tests_surfaces`): a 6 mm 90° V-bit finishing the step
  with its wall and plateau avoided 1 mm beside and 0.5 down stops 4 mm from
  the wall, its widest radius and the clearance, cuts nothing avoided and
  goes into no clearance; a group machined with stock of its own is refused.
- **The held job**, `fixtures/jobs/v-bit-avoid.camcraft`: `ops_3d` roughed
  with an Adaptive, fine levels every half millimetre, then the pocket's
  floor finished by a Parallel at 45°, 1 mm apart, with a 6 mm 90° V-bit,
  its centre kept on the floor, the dome avoided 1 mm beside and 0.5 mm
  down. Every check passes, CC111 and CC112 among them. The finish is 46
  passes, 347 mm fed, 62 mm at rapid and 7 lifts, the dome left in a gap
  about 2 mm wide at the floor, where the V-bit's rim, 3 mm up, comes
  nearest it. Measured apart from the posted program, the sphere the dome
  is and the V-bit's cone and shank, sampled every 0.01 mm along every move
  that feeds, the tool comes no nearer the dome than 0.853 mm, by its rim;
  the clearance asked in that direction, by the stock solid of
  allowance.rs for 1 mm beside and 0.5 mm down (a disc of 0.5 and a ball of
  0.5), is 0.876 mm, so it is kept to
  within 0.023 mm, inside the 0.05 mm tolerance the program follows the
  part to. Before the fine levels the roughing left steps on the dome as
  wide as the V-bit's shank could not pass beside, and CC108 failed: a
  V-bit kept clear of a face still meets what is left on it.

## Not done

- Stages 2 to 6.
- A cone's stock to leave, its overthickness in a pencil, and a group
  machined with offsets of its own: still refused (stage 4).
- The whole part's `drop_by`, which asks whether the tool touches the part
  to a tolerance, still takes a cone's drop that much higher rather than
  growing it; and the linker's slim tool still falls back to the tool itself
  for a cone (stage 4).
- Not measured: where the time goes inside a drop; how much slower a cone
  over a part in groups is, three drops for one.
