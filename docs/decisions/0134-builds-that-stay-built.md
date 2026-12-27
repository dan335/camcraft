# 0134 — Builds that stay built: a commit named by release builds only, and the tests' helpers always built

**Status:** decided by the owner, 2026-12-27. No program's motion changes; a
program posted by a development build names it `+dev`. · **Milestone:**
unreleased

## Question

After an edit, much was built that the edit did not change. What builds it, and
what can be done at the cause?

## What was measured

On the owner's PC, building every test program (`cargo test --workspace
--all-targets --no-run`) or one crate's (`-p`), before, and in a trial of each
change:

| | before | after |
|---|---|---|
| all, after an edit to README.md | 39 s | 0.7 s |
| all, after an edit to one of camcraft-strategy's test files | 19 s | 7 s |
| the strategies' own, the first time after all were built | 113 s | 0.6 s |
| the session's own, the first time after all were built | 99 s | 0.6 s |
| the app's own, the first time after all were built | 55 s | 0.7 s |
| all, the first time in a new worktree | 18 min 16 s | 5 min 24 s |

- **The build's name.** Each program and saved job names the build of camcraft
  that wrote it, with its commit and whether tracked files differed from it. To
  know, camcraft-session's build script watched every tracked file, so any edit
  ran it again, and cargo then builds the crate and all above it again: the
  session, the app and the command line.
- **The feature `testing`.** camcraft-job and camcraft-toolpath built what the
  tests share under a feature only tests asked for. Cargo gives a crate the
  features the crates being built ask of it, so `-p` of one crate and a build
  of them all wanted those two built differently, and everything above them.

- **A new worktree.** It compiled every dependency again: the compiler's cache
  misses those whose build scripts write into the worktree's own folder, and
  every crate that stands on one of them.

## Decision

1. **Only a release build names its commit.** Any other is named
   `<version>+dev`; its build script asks git nothing and watches only its own
   two files. A release build is as it was: `0.27.0+a1b2c3d`, with `.dirty`
   where it applies. Every package is made of release builds.
2. **What the tests share in camcraft-job and camcraft-toolpath is always
   built.** It is small. The layers gate puts the two `testing` modules in a
   layer of their own that no other may use, so code that is not a test cannot
   come to depend on them. camcraft-ui and camcraft-view keep the feature: there
   it puts code in the middle of what draws each control, which the app must
   not run.
3. **A new worktree is given the dependencies another has compiled**, by
   `scripts/warm-target.ps1`: 2.4 GB in a few seconds, with their times, which
   cargo tells a built one by. It copies none of camcraft's own crates, and
   cargo still judges each: in the trial it compiled camcraft's crates alone.

## Why not

- **The name worked out by the two programs, not by the session:** the app is
  the largest crate, and would still be built at every edit.
- **The feature on by default:** the same build, and a feature that does
  nothing left to explain.

## The cost

A program cut from a development build says `+dev` and not which commit. Post
from a release build where that must be known later.
