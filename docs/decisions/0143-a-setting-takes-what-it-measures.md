# 0143 — A setting takes only what it measures

**Status:** decided, 2027-01-01. Amends
[decision 0078](0078-variables-and-the-jobs-unit.md), which refused nothing
new.

## Question

A length unit belongs to the number it is written on, so `1/4in` is one
divided by four inches: 1 / 101.6 mm, or 0.0098. Put into a length, it was
taken as 0.0098 mm. A quarter inch of depth became a hundredth of a
millimetre, with nothing said, typed into a field or kept as a formula. What
should a setting do with a value that does not measure what it does?

## Decision

- **A setting that is a length, or a feed,** takes a length, or a bare number,
  which is in the job's unit as before. An area, or anything over a length, is
  refused.
- **Any other setting** (a count, a speed, an angle, a time, a ratio) takes a
  bare number. A length, or a power of one, is refused: its number would be
  how many millimetres it is, which changes what it means with no sign of it.
- Each refusal says what to write instead: `3/4 * 1in`, `tool_diameter / 1mm`,
  `10mm / tool_diameter`.
- A field and a formula answer alike, by one rule
  (`camcraft_job::expr::Amount::for_setting`). A field also reads a bare
  number beside a length as a formula does, in the unit the field shows:
  `1in + 1/2` in inches is an inch and a half.
- How the expression language binds a unit does not change: saved jobs hold
  formulas, and `200in / 4in` must stay 50.

## What it costs

A job whose formula relied on a length's number in a count or a speed is
refused until it says so: `200000 / (Math.PI * tool_diameter)` in a spindle
speed needs `200000mm` on top, `stock_height / 5` in a count, where the
height is a length, `stock_height / 5mm`. The check says which setting of
which operation, and what to write. Such a formula gives the same number once
mended, and only a job in millimetres gave a sensible one before.

Reading `1/4in` as a quarter inch in a field alone was not done: the same
text would then be 6.35 mm in a field and refused in a formula.
