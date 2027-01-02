# 0143 — A length is not one over a length

**Status:** decided, 2027-01-01. Amends
[decision 0078](0078-variables-and-the-jobs-unit.md), which refused nothing
new.

## Question

A length unit belongs to the number it is written on, so `1/4in` is one
divided by four inches: 1 / 101.6 mm, or 0.0098. Put into a length, it was
taken as 0.0098 mm. A quarter inch of depth became a hundredth of a
millimetre, with nothing said, typed into a field or kept as a formula. What
should a length do with it?

## Decision

- **A length or a feed refuses what divides by a length,** and says what to
  write instead: `3/4 * 1in`. It takes a length, or a bare number, which is in
  the job's unit as before.
- **Every other odd case stays as decision 0078 has it.** A length put into a
  count, a speed or an angle is its number in millimetres, so a spindle speed
  of `200000 / (Math.PI * tool_diameter)` works as it did.
- A field and a formula answer alike, by one rule
  (`camcraft_job::expr::Amount::for_setting`). A field also reads a bare
  number beside a length as a formula does, in the unit the field shows:
  `1in + 1/2` in inches is an inch and a half.
- How the expression language binds a unit does not change: saved jobs hold
  formulas, and `200in / 4in` must stay 50.

## What it costs

A length or a feed whose formula divides a bare number by a length, as
`6000 / tool_diameter` in a feed, is refused until the number has its unit,
here an area's: `6000mm * 1mm / tool_diameter`. It cannot be told from `1/4in`.

Refusing a length in a count or a speed as well was left out: in a job in
millimetres such a formula gives the number meant, and jobs that run today
would stop.

Reading `1/4in` as a quarter inch in a field alone was not done: the same
text would then be 6.35 mm in a field and refused in a formula.
