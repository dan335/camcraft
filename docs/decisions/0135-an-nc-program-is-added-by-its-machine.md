# 0135 — An NC program is added by its machine

**Status:** superseded the same day by
[decision 0136](0136-machines-and-their-programs.md), 2026-12-29. · **Milestone:** unreleased

Supersedes the part of [decision 0081](0081-the-post-is-the-machines.md) on
what a new job starts with.

## Question

A new job started on a placeholder, *My machine*, which posted `masso` in
millimetres and had no tool table, whatever was in the machine library. So its
tools were numbered from T1 whatever numbers the person's machine had for them,
and nothing said so: a machine without a tool table is never warned about.
How does a job come to be on the machine it is really cut on?

## Decision

**The tree reads NC programs, machine, setups, and an NC program cannot be
added without its machine.**

- **The row is the machine.** An NC program's own name is said beside it only
  where it is another. Choosing a machine that has a row selects that row.
- **Each setup under a machine is a row of its own**, selected and removed as
  any other, with a panel for what that machine alone is told of it: its work
  offset, file name and operations. The machine's panel, which held all of
  that for every setup, only ticks which setups it cuts.
- **A second machine starts with the setups no machine cuts yet**, and is
  given others by its +. Where two machines write one setup into one folder,
  the second's files are named after its NC program too, as one name for both
  is refused.
- **A new job is on the library's machine where there is just one.** With
  several none is taken, as a wrong guess is what this is to end.
- **With no machine chosen, the job has no NC program**, and the tree asks for
  one. The job format already allows that, so it does not change. The job can
  still be generated; it cannot be posted, and its tools show no number.
- **A machine can be made from the same list.** The machine library opens on
  it, and the job takes it when that window closes, not before: a job keeps the
  name a machine had when it was taken.
- **An NC program is named after its machine**, and takes the new machine's
  name with it while it still has the old one's. Its name is in no posted file.

## What stays

A saved job is on the machine it was, *My machine* among them. Moving it unasked
could change its tool numbers and its units.
