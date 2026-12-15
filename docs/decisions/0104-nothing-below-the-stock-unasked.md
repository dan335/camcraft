# 0104 — A finish stays above its Bottom, and going below the stock is warned of

**Status:** accepted, 2026-12-15, from the coordinator's brief for branch
`stock-bottom`. A safety fix: a posted program cut about 2 mm into the
machine's bed and no check said so. One held program moves, a lead that
dipped below its Bottom (see *Programs*).
Amends what [0046](0046-passes-that-know-what-they-are.md) and the job guide
said of a finish's Top and Bottom.

## Question

A model standing on the stock's bottom, with no floor round it, is the
usual way a part is cut from a board. Finished by parallel lines, the
program went 1.985 mm below the stock's bottom, which is the bed: 317 mm of
fed moves below Z0, its first cut a plunge to Z-1.608. Spiral went to
-1.985 and radial to -1.860, round a cone the job makes, a cone read from a
STEP file and a wedge read from an STL file alike. No check said anything,
and the setup passed. Scallop, 3D spiral and contour stopped at Z0. Why,
and what keeps every program from it?

## What was wrong

- **A line finish was trimmed to its Bottom only where the job gave one.**
  `within_top_and_bottom` (`run/operation.rs`) cut the passes of a finish
  laid over the part at its Top and Bottom only where the operation gave
  them; without them it kept every pass whole (`Uses::bottom`'s comment
  said so). The strategy's own Bottom, the models' bottom, was what its
  fields started from and nothing more. A tool dropped onto the part beside
  a foot that stands on nothing comes to rest on its side against the
  foot's edge, its tip below the foot by up to its radius: 3 mm for a 6 mm
  ball. Every line finish laid by dropping the tool went through that one
  trim: parallel, spiral, radial, morphed spiral, pencil, project and morph.
  Scallop, 3D spiral and the grain finish stopped at their Bottom by
  themselves.
- **A lead knew nothing of the Bottom.** With the Bottom given, the lines
  stopped at Z0, but three leads still dipped 0.10 to 0.14 mm below it. A
  pass trimmed where it crosses its Bottom going down ends heading down. Its
  lead out, an arc tangent to it that turns up, first goes on down: below
  the Bottom by `r (1 - cos a)` for a lead of radius `r` off a slope of
  angle `a`, as a lead into a pass that starts climbing from its Bottom
  does. The linker checked a lead against the part and the fixtures only,
  and there is no part below the foot to stop it.
- **No check looked at the stock's bottom.** Drilling says how far a hole
  broken through goes below it, as a warning of its run. Nothing else did.

## Decision

- **A finish over the part is trimmed to its Bottom always**: as given, or
  its strategy's own where it is not. Its Top is still trimmed to only where
  it is given: the models' top is where the fields start from, and a finish
  leaving stock rides above it. A pass nothing is taken from is kept as it
  was, arcs and all (before, its moves were rebuilt from chords). A finish
  that would go lower on purpose, by a negative axial stock to leave or a
  project's negative offset on a face at the models' bottom, is held to its
  Bottom as well, as it was with a Bottom given: give it a lower Bottom to
  go there. A point of a pass under the Bottom by no more than the job's
  tolerance is on it, as near as the strategy was asked to be, and is
  raised onto it; the pass is cut only where it goes lower. Trimmed
  exactly, a pencil along a crease at a floor that is the models' bottom,
  laid 0.008 mm under the floor with a tolerance of 0.1 mm, lost its pass
  along the crease and left the stock there. Scallop, the 3D spiral and the grain finish already stopped at
  the same Bottom by themselves, so the trim takes nothing from them.
- **No lead of such a finish goes below its Bottom.** The linker is given
  it as `LinkParams::floor`, and a lead, the vertical one or the one off the
  part, whose lowest point is below it is left out, for the plain move, as
  a lead that does not fit the part is. The lowest point of the arc is
  worked out exactly (`Arc::lowest`), not from its chords, which miss the
  dip between them. The links between passes go no lower than their two
  ends already.
- **CC256, a warning**: an operation that goes below the stock's bottom
  where the job does not ask it to. It is asked to by a Bottom given below
  the stock's bottom, as a cut-out's that goes through, and by a drilling's
  `break_through`, which takes a hole through past its far face; down to
  there it says nothing. Read from the path itself, every move of it, an
  arc by its lowest point, as the tool's tip goes, past the job's tolerance
  or a hundredth, as drilling's warning is. It says how deep, about how much
  of the path, and where the first such move goes, in plain words: "the
  tool goes up to 1.99 mm below the stock's bottom, into what the stock
  stands on". A warning, as drilling's is, and not a failure: the stock may
  stand on a spoilboard or on parallels, which the job does not know.

## What the finish leaves at the foot

A ball whose tip stops at the foot leaves what it cannot reach above it: a
fillet round the foot, the ball's own corner, as high as where the ball
touches the wall with its tip on the Bottom. Round an upright wall that is
the ball's radius, 3 mm for a 6 mm ball, 1.93 mm² in section; round a slope
less. It is not a ring of uncut wall: above the fillet the wall is finished
down to it, as the pictures show. On the trial jobs the finish now removes
563 mm³ less round the STEP cone and the STL wedge, and 877 mm³ less round
the six shapes, which is that fillet; the stock left more than 1 mm over
the part (CC206) is the same before and after. To cut the foot sharp, a
flat or bull-nosed tool, or a contour, finishes the wall's foot.

## Programs

No held line finish's cuts went below its Bottom, so trimming to the
strategy's own Bottom moves none. One held lead did dip below a Bottom: in
`fixtures/jobs/passes.camcraft`, the parallel finish `parallel-band`, given
a Bottom at Z12, came onto one pass along a lead down to Z11.910, 0.09 mm
below it. It now comes straight down onto that pass at Z12. One of its
passes ended on a point 0.05 mm or less under Z12; raised onto Z12, it
ends 0.015 mm further on, and the link from it moves by as much. Its
program, `pocket-05-parallel-band.nc`, whose lowest fed move is now at Z12,
is recorded anew on Windows and on Linux.
Every other held program is as it was. A job whose line finish did go below
its Bottom, as the trial jobs did, gets a different program: that is the
fix.

## Not done here

The order parallel cuts its wall rings in, the lowest first, is a second
fault the same trial found, kept for its own branch.
