# 0099 — How a model reads its file: a rotation and a scale of its own

**Status:** decided, 2026-12-11, the owner's approval of the design that
day. Built in the job file and wherever a model is loaded and placed, and
on the model's panel: Rotation, quarter-turn buttons about X, Y and Z as
the model stands, and Scale; a layout's model says when its model is
already turned or scaled. No program moves. · **Milestone:** unreleased

## Question

The owner opened a model that faced the wrong way. He could turn it in its
layout, but then he would have to turn it again in every layout that uses
it. He asked whether a model should have a rotation and a scale of its own,
and no position.

[Decision 0091](0091-layouts.md) had put the whole transform on the layout.
It weighed a scale kept on the model and set it aside, so that one place
holds everything that moves a model's points.

## What was known

- A model already says one thing about how its file is read: an STL's units.
  Every layout that uses the model gets them.
- A file drawn the wrong way up, or at the wrong size, is the same kind of
  fact. It is true of the file wherever the model is used.
- A layout places a model from the file's body, by one matrix: scaled, then
  turned about the file's origin, then moved. A pick holds its point in the
  file's own coordinates, and is found through the body's placement, so it
  follows wherever the body is put.
- Placing a body that is already placed goes back through an inverse, which
  moves points in their last bits. Placing from the file's own body does not.
- Stocks follow the models they are around, placed against, or nest on a
  sheet. Work zero is found on the stock.

## The decision

- **A model may have a `rotation` and a `scale`.** The rotation is three
  angles in degrees, about X, then Y, then Z. The scale is one number, the
  same every way, more than zero. Both turn and scale about the file's
  origin. Both come after the units and before any layout. Both may be
  formulas. Left out, the model is read as drawn, and the job file is
  written as before. So no format step is needed: a file of an older format
  reads as it did.
- **They apply in every layout that uses the model.** A layout's own
  position, rotation and scale are added on top, in that layout only.
- **Every placing starts from the file's own body.** The whole matrix is the
  layout's times the model's, worked out once. A model read as drawn is not
  multiplied by anything, so every job that does not use the keys is placed
  exactly as before.
- **Picks keep the file's own coordinates.** They follow the turn with
  nothing rewritten.
- **The scale is one number.** A scale along each axis stays the layout's.
  A stretch on the model, then a turn, then another stretch would shear the
  part. A mirror is refused, as a layout's is: a mirrored part is the other
  hand.
- **No position.** The owner asked for none. A model turned about its file's
  origin can move in a layout. Where the layout has one model, its stock and
  work zero follow it. Where it has several, a turned model can come to
  stand on a neighbour, and the owner was told so.

## Why the owner changed 0091

A file drawn the wrong way up is a fact about the file, as its unit is.
Turning it in each layout repeats one fact in many places, and a layout made
later starts wrong. 0091's reason for one place still holds for where a
model stands. How the file is read is the model's.

## Set aside

- **Turning about the middle of the model's box, keeping its lowest point**,
  as a layout's *Face up* does. The model would stay put in the view. But the
  matrix would depend on the meshed model's bounds, so it could only be known
  after loading and would shift with the tolerance.
- **Moving a layout's turn onto the model for a job that has one.** It fits
  only where every layout holds the same turn, and it would have to rewrite
  each layout's position as well. A model read the wrong way is set right on
  the model, once.
- **Laying a model in a new layout as it lies in another.** It would answer
  the complaint for new layouts only, and leave the fact about the file in
  each layout.

## Tests

- The job file reads and writes the keys, leaves them out when they are
  nothing, and refuses a scale of nothing, a mirror and an angle that is no
  number.
- A model turned in the job loads to the same points as its file placed by
  that turn. A layout's turn on top of it is the same as the two as one.
- A model fixture of a turned model stands turned.
- The dish job with its layout's turn moved to its model posts the same
  program, byte for byte.
- In the app, a change of the model's turn loads it again, and Split keeps
  the turn on each part.
