# 0133 — The code in layers that depend one way, held by a gate

**Status:** decided by the owner, 2026-12-27; the gate and the layers inside
`camcraft-core` built on branch `split-core`. No program changes. ·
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

Today job, toolpath, strategy and engine are modules of `camcraft-core`, and
ui and view modules of `camcraft-gui`. Each is to become a crate, by moving
files and no more. No module of `camcraft-core` or `camcraft-post` uses a
layer it may not; the app's `ui` and `view` still do.

**The rule for a dependency.** A layer depends on another only for what that
layer is about. Where all it wants is a constant, a small type or a helper,
that thing moves down to a layer both may use, or is passed in. A new crate
must take a dependency away or hold a real boundary; otherwise it is a folder.
Nothing is re-exported from its old place when it moves: every user names the
new one.

**The gate.** `scripts/layers.txt` says the layers, what each may use, which
layer each module is in, and the links against them still to be cleared.
`scripts/layers.py`, run by both check scripts as the **layers** gate, follows
every crate's `mod` lines and reads each path in the code, grouped `use` lists
and `super::` among them. It fails on a link the list does not allow, on a
module in no layer, and on an allowed link that is gone, so the list only
shrinks. Paths in comments and strings are not links. Test code is not held to
the layers yet: the gate counts what it crosses and `--tests` lists it.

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
