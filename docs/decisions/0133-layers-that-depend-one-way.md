# 0133 — The code in layers that depend one way, held by a gate

**Status:** decided by the owner, 2026-12-27; the gate built,
`camcraft-core` split into a crate for each of its layers, and the app's `ui`
and `view` made crates. No program changes. ·
**Milestone:** unreleased

## Question

camcraft-core held the job file's types, the cutter, the toolpaths, the
strategies and the run, each reaching into the others: reading a job file used
the run, and a cutter used the setup. Nothing could be built, read or changed
without the whole. What should the pieces be, and what keeps them apart?

## Decision

**Layers.** Each layer may use only those named after it:

| layer | what it is for | may use |
|---|---|---|
| geom | shapes and geometry, with no machining in them | nothing |
| step-check | a STEP import checked against its own file | nothing |
| sim | the stock as cut | geom |
| import | STEP and STL into meshes | geom, step-check |
| job | what a job file names, and how it is said | geom |
| toolpath | the cutter, the path, its load, and where a tool reaches | job, sim, geom |
| strategy | the operations' patterns | toolpath, job, sim, geom |
| engine | setups, arranging parts, the run | strategy, toolpath, job, sim, geom |
| post | a path into G-code | toolpath, job |
| session | loading, running, checking and posting a job, for both front ends | engine, post, import, and what is under them |
| ui | the app's controls and theme | job |
| view | the 3D view | ui, toolpath, job, sim, geom |
| gui, cli | the front ends | all but each other |

Each layer is a crate of its own. `camcraft-job`, `camcraft-toolpath`,
`camcraft-strategy` and `camcraft-engine` were one, `camcraft-core`, until its
modules used no layer they may not; then their files moved and no more. The
crate of the job and that of the strategies are the module each was, so
`camcraft_core::job::Job` is `camcraft_job::Job`. `camcraft-ui` and
`camcraft-view` were modules of `camcraft-gui` and moved the same way: ui with
the help on every input, as each uses the other, and with the fonts, themes and
design system it reads; view with the stock as it is drawn. The view is given
plain data: what reads a run for it is the app's (`from_run`).

**What the tests share.** A test above a crate may need what its own tests use:
the job most tests run, tools and paths made in a line, the slower drops the
quicker ones are held to. camcraft-job and camcraft-toolpath hold theirs in a
module `testing`, built only for their own tests and under a feature `testing`,
which only `[dev-dependencies]` ask for. In camcraft-ui and camcraft-view the
same feature builds what the app's tests read of what was drawn, each beside
the code that draws it. So `cargo test -p` of a crate above that asks for none
builds those two without it, once more than a run of the whole workspace does.
The tests of camcraft-ui that click and type in real fields need its feature
`ui-snapshots`, as the app's pictures need the app's. A test that needs a crate
above its own moves up instead: a crate that its own test depends on through
another is built twice, and the two copies' types are not one another's.

**The rule for a dependency.** A layer depends on another only for what that
layer is about. Where all it wants is a constant, a small type or a helper,
that thing moves down to a layer both may use, or is passed in. A new crate
must take a dependency away or hold a real boundary; otherwise it is a folder.
Nothing is re-exported from its old place when it moves: every user names the
new one.

**The gate.** `scripts/layers.txt` says the layers, what each may use, which
layer each module is in, and any link against them still to be cleared: none is
left. `scripts/layers.py`, run by both check scripts as the **layers** gate,
follows every crate's `mod` lines and reads each path in the code, grouped
`use` lists and `super::` among them. It fails on a link the list does not
allow, on a module in no layer, and on an allowed link that is gone, so the
list only shrinks. Paths in comments and strings are not links. Test code is
not held to the layers yet: the gate counts what it crosses and `--tests` lists
it.

## What it does not see

A method called on a value names no path, so a layer can use a type it never
names; `impl` blocks and visibility are not read either. The compiler holds
all of that once a layer is a crate.

## Why not

- **Only the crates, no gate:** the pieces are cleared one at a time inside
  today's crates, and until each is a crate nothing else would keep a cleared
  link from coming back.
- **A lint in the compiler or a test in Rust:** needs a build; this takes
  three seconds and can run before anything compiles.
- **Re-exports that keep the old paths:** a reader would still find each
  thing in two places, and the gate would see only one.
