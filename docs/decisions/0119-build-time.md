# 0119 — The build: dependencies without debug info, the kernel at opt-level 1, one build of each dependency

**Status:** decided by the owner, 2026-12-18; built on branch `build-time`.
No program changes. · **Milestone:** unreleased

## Question

Since STEP import moved to SolidCraft's kernel ([decision 0118](0118-step-through-solidcraft.md)),
a build from nothing took over half an hour, and a worktree's `target` folder
grew past 20 GB, one to 84 GB. Is every dependency needed, and how can the
build be made faster without slowing the tests or changing a program?

## What was measured

On the owner's PC (its eight performance cores, twelve build jobs, as `.claude/heavy.ps1` runs them),
on 2026-12-18, a build of every test target, `cargo test --workspace
--all-targets --no-run`:

- **Every dependency is used.** Each crate's declared dependencies were
  searched for in its code; none is unused.
- **SolidCraft's kernel is most of the build.** `solidcore-kernel` is 1.19
  million lines. It took 35 minutes on its own, 6 of them reading and checking
  the code and 29 generating it, and the kernel's crates took 78 of the
  build's 127 CPU-minutes. camcraft cannot build less of it: the crates it
  reads STEP with (`solidcore-step`, `-convert`, `-ops`, `-tess`) use the
  kernel's blends and sweeps themselves, and the facade crate `solidcore` has
  no features to leave parts out.
- **The kernel was built again and again.** Cargo works out a dependency's
  features from the crates being built, so `cargo test -p camcraft-import`,
  `cargo test -p camcraft-session` and the whole workspace each built
  `serde_core`, `syn`, `smallvec` and `hashbrown` with different features,
  and so each built its own copy of everything above them, the kernel
  included: three copies of it in one `target` that day, 30 minutes each. The
  everyday gate's `-p` list, which follows what changed, did the same. Cargo's
  own answer, `resolver.feature-unification = "workspace"`, is unstable in
  cargo 1.98.

| | before | dependencies without debug info | and the kernel at opt-level 1 |
|---|---|---|---|
| `solidcore-kernel` | 35 min | 11.6 min | 7.8 min |
| the kernel's crates, CPU time | 78 min | 30 min | 20 min |
| every test target from nothing, no cache | over 38 min | 14 min | about 10 min |
| a worktree's `target` | 21 GB and more | 10.8 GB | about 11 GB |
| STEP import's tests | 22 s | 23 s | 34 s |
| the 22 held programs | 269 s | 268 s | 265 s |

The "before" build already had part of the workspace built, so a build from
nothing took longer than 38 minutes. The last column's build from nothing is
worked out from its crates' times, as that build rebuilt only the kernel's
crates and what uses them.

## Decision

1. **Dependencies are built without debug info** (`[profile.dev.package."*"]
   debug = false`), as SolidCraft's own workspace builds them. Generating the
   debug info was most of the kernel's code generation and most of a
   `target` folder. Our own crates keep theirs, so a failing test still
   names its file and line; a backtrace through a dependency names none in it.
2. **SolidCraft's four largest crates** (`solidcore-kernel`, `-ops`, `-blend`,
   `-offset`) **are built at opt-level 1 in development**, as SolidCraft
   builds them itself. It takes another four minutes off a build from nothing,
   which every new worktree makes, against ten seconds more for STEP import's
   tests. Release builds are as they were.
3. **A workspace-hack crate**, `crates/camcraft-workspace-hack`, kept by
   [cargo-hakari](https://docs.rs/cargo-hakari) (MIT or Apache-2.0), which
   every crate depends on. It asks for each dependency the crates share with
   every feature any of them asks of it, on Windows and on Linux, so whatever
   crates a command builds, each dependency is built the one way and its
   compiled copy is used again. The `hakari` gate holds that it is current
   (`cargo hakari generate --diff`) and that every crate depends on it
   (`cargo hakari manage-deps --dry-run`). It is a crate of dependencies and
   no code; it is not published, and no camcraft crate is.

Where `sccache` is installed, `.claude/heavy.ps1` has had it cache the
compiled dependencies every checkout shares since 2026-11-25, so a new
worktree takes them, the kernel among them, from it instead of building them.
On the owner's PC it is now used by every build (`RUSTC_WRAPPER=sccache` set
for the user) and keeps up to 30 GB (`SCCACHE_CACHE_SIZE`); its 10 GB default
was full. It is a setting of each machine, not of the repository, and nothing
here depends on it. With the workspace-hack crate every selection of crates
asks it for the same build of a dependency: after these changes, a build of
every test target in a new worktree took 5 minutes 16 seconds, the kernel's
crates 40 seconds, all from the cache, and `cargo test -p` of camcraft-import,
camcraft-session and camcraft-post then compiled nothing.

## Why not

- **Remove dependencies:** none is unused (above).
- **Build less of SolidCraft:** not possible from camcraft's side (above). A
  split of the facade crate would be SolidCraft's to make, and the crates
  camcraft uses would still need the kernel's blends and sweeps.
- **The kernel at opt-level 0:** geometry code runs many times slower
  unoptimised (the reason every dependency is at opt-level 2), and the held
  programs import STEP parts in every run.
- **Cargo's workspace feature unification:** unstable. When it is stable it
  replaces the workspace-hack crate, and this record is revisited.
- **One `target` shared by every worktree:** worktrees build at the same time
  and would wait on each other's lock or undo each other's builds; sccache
  shares the compiled dependencies without that.

## Programs

None changes: opt-level and debug info change neither what the code computes
nor the order it computes it in, and the golden gate holds every program to
its recorded hash on Windows and on Linux.

## Revisit

When cargo's `feature-unification` is stable; when SolidCraft splits its
facade crate or gives it features; when a pin of SolidCraft changes these
times much.
