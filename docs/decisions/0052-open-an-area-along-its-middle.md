# 0052 — Open an area along its middle

**Status:** decided, 2026-11-25 · **Milestone:** 0.12

## Question

A user roughing a bowl standing in a block, with a 9.525 mm flat tool at an
optimal load of 1.778 mm and levels about 9.8 mm deep, has a program of 11
minutes at its set feed that a model of his machine (500 mm/s² on every
axis) puts at 31, and a simulator fitted to real runs of the same machine at
28. Three quarters of it is one place: the closed channel round the outside
of the bowl, 13 to 20 mm wide, cut entirely in loops 2 to 5 mm across, each
with a lifted move back.

No setting fixes that. On a curve of radius r a machine that accelerates at
a goes no faster than √(a r): at 500 mm/s², loops of radius 1 to 2.5 mm run
at 1.3 to 2.1 m/min whatever the feed, and holding 5.8 m/min round a circle
needs a radius of 18.7 mm, wider than the channel. The loops come from the
front the passes advance on being the channel's short cross-section. Where
the channel had been opened along its length, at its deepest level, the
same engine cut it in long passes along its walls at full feed.

Slot clearing was meant to open an area first, but on that job it was off,
and turned on it changed almost nothing: its slot was straight, along the
area's longest way through where a helix went down, as far as a straight
line fits, so in a curved channel it was a short chord; and it followed only
a helix, so a level too narrow for one, ramped into, got none.

How should a closed area be opened?

## What was measured

On a branch, on the user's job (not in the repository), by both clocks: the
model of the machine (`measure.py`, 500 mm/s², junction tolerance 0.01 mm)
and the fitted simulator (700 mm/s², junction deviation 0.006 mm; it matched
a 2 h 20 min job within 0.1 %). The channel is what lies within 10 mm of the
outermost path; the pocket is the oval inside the bowl.

| | simulator | model | channel | pocket | lifted moves back | moves |
|---|---:|---:|---:|---:|---:|---:|
| before, slot clearing off | 28.1 min | 31.3 min | 24.0 min | 7.0 min | 9.5 min, 16.8 m | 109,145 |
| before, slot clearing on (straight slot) | 27.8 | 31.1 | 24.1 | 6.7 | 9.4 min, 16.4 m | 106,848 |
| a slot along the middle, 3 mm a lap, passes along one side of an open slot | 10.6 | 10.8 | 4.4 | 6.1 | 1.0 min, 3.4 m | 41,361 |
| as decided, the job's own settings (3.175 mm a lap) | 11.1 | 11.3 | 4.4 | 6.3 | 0.7 min, 2.7 m | 45,284 |

The roughing is 60 % shorter by the simulator, the channel 82 % by the
model. At 4.2 and 6.35 mm a lap the slot's laps alone change: 10.1 and 9.6
minutes on the simulator. Smoothing at 0.01 mm takes the program as decided
to 10,370 moves, 5,071 of them arcs (15,336 before), and leaves its time as
it is. Every run verified with no gouge, no contact on a rapid, and the same
checks as before; the passes went from 3,401 to 156. The engagement outside
the slot, measured from each program on a 0.05 mm raster of each level, was
at most 49° (63° before; the engine's limit at this load is 75.3°).

What the slot asks of the tool, beside what the operation already asks, from
the job's settings (9.525 mm, 18,000 rpm), for a two-flute tool:

| | width × depth | feed | removed | feed per tooth |
|---|---:|---:|---:|---:|
| the slot, going down | 9.525 × 3.175 = 30.2 mm² | 3,810 mm/min (ramp feed) | 115 cm³/min | 0.106 mm, the chip's full thickness |
| an ordinary pass | 1.778 × 9.842 = 17.5 mm² | 5,842 mm/min | 102 cm³/min | 0.162 mm, its chip at most 0.126 mm thick at this width |

The slot takes a cross-section 1.7 times the pass's, its whole width
engaged, at two thirds of the feed: about as much material a minute, in a
heavier and differently shaped cut.

## What was decided

- **With slot clearing, a closed area is gone into along a slot down its
  middle**, the tool's width, ramped down it a lap at a time, then once along
  it at the level, and the passes clear out from it. It takes the place of
  the helix, or the ramp where no helix fits, and of the old straight slot,
  which is gone.
- **The middle line** (`Region::middle_line`, `camcraft-geom`) is the line
  as far from one side of the room the tool's centre has as from the other,
  traced a step at a time and each point found exactly, by bisection between
  where the difference of the two distances changes sign. A band round an
  island, a channel round a part, has two sides, its outer edge and the
  island, and its middle is closed: the slot goes round. An area with no
  island is split into two sides at its two points furthest along its long
  axis (the axis of its area's least second moment), and its middle is the
  trunk of its medial axis: it ends where the two sides' nearest points come
  closer than 120° apart, seen from it. On the trunk they are across the area
  from each other; at a round end they close up at its centre, so the slot
  ends there, as far from the end as from the sides; at an oval end they
  close up gradually and it ends a little short; a branch into a corner, at
  90°, is left. It never runs to the wall. Split at its two points furthest
  apart instead, an egg's broad end split on its flank and the line bent
  toward it.
- **No slot** where the area's middle is no longer than the helix is across
  (a nearly round area: a helix's disc takes all such a slot would), where
  the area has more than one island (there is no one middle), or where the
  area has been partly cut into at this level already (its clearing would
  read as an island). It is then gone into as without slot clearing.
- **The depth a lap** is the operation's ramp stepdown (Linking, Max ramp
  stepdown, `linking.ramp_stepdown`) where the job gives one, and a third of
  the tool's diameter where it does not, never the stepdown: a long ring at
  the ramp angle would otherwise take a whole level in one lap, the tool's
  whole width engaged. The ramp stepdown is already the most a helix or a
  ramp round a ring goes down in one lap, and a slot's ramp is one; a
  setting of its own would be a second for the same thing. A slot's ramp is
  also no steeper than the ramp angle, at the ramp feed. (Since
  [decision 0063](0063-a-slots-ramp-fed-by-its-slope.md): fed by its slope,
  the cutting feed but going down no faster than the plunge feed, and down
  through the air above the material at the ramp angle.)
  A lap is how far the tool goes before it is back over the same place: once
  round a slot that closes, there and back along one that does not. The
  depth a lap is the deepest the tool meets fresh material across its width
  anywhere along the slot. (Amended 2026-11-27: along a slot that does not
  close it was taken a way along, there or back, so that the tool met twice
  it where it came to each end; see the amendment to
  [decision 0063](0063-a-slots-ramp-fed-by-its-slope.md).)
- **The first pass** after an open slot starts where the slot ends, as one
  does where a helix ends, and goes on round it, the material on the same
  side all the way, out until it meets the walls. After a slot round an
  island, the passes start from its sides, where the material's edges begin.
- **`slot_width` is read and kept, and does nothing.** A slot along a curved
  middle wider than the tool would be rings round it, the passes' own work at
  the load. A saved job with it reads as before; the app no longer shows it,
  and a new operation no longer gets an expression for it.
- **The setting keeps its name and its default, off**, in the format and for
  a new operation. A job that has it on now cuts the new slot: a change of
  what the setting cuts, said in the changelog.
- The run's summary says how many slots were cut.

## Result

A held job, `fixtures/jobs/slotted.camcraft`, roughs a made-up boss with an
oval pocket in its top, the tool kept to a band round it: four slots, the
channel round it at both levels and the pocket at its level and at the level
on its floor, in under half the passes it takes without. Its program is
held by checksum on Windows and Linux.

In the user's channel, the slot round its middle and then long passes along
both walls at full feed; at the deepest level, the slot and one pass each
side. In the pocket, the pass goes round the slot, but its rings are
stadiums, offsets of a line, not the pocket's oval: they meet the long sides
first, and the two ends are cleared by passes across them, each with a move
back, as before. The pocket gains little: 7.0 minutes to 6.3 by the model.

## What is not known

- **Nothing has been cut.** The numbers are times and engagements from the
  programs. There is no model here of cutting force or the tool's deflection:
  in the slot the tool cuts its full width, a heavier cut than the rest of
  the operation, and the depth a lap is what limits it. Try it on scrap
  first. The default, a third of the tool, is a common starting point for
  full-width cuts in wood, not a measured one.

## What is not done

- A spiral of the pocket's own shape, its turns taking the oval's form, so
  its ends need no passes across and moves back. The engine's steering holds
  the load from a line; it cannot make that shape.
- Where a pass round a band comes back to where it started, it turns across
  the slot toward the next material and runs a short way before it finds
  none: a hook. Its end is decided by the same rule that lets any pass cross
  a little air; nothing narrower was found that ends only these.
- Lead-ins on the fine levels.
- A middle for an area with more than one island: the medial axis as a graph
  with a loop round each.
- A width for the slot beyond the tool's, if one turns out to mean something.
