# Contributing to camcraft

camcraft turns a model into G-code for a 3-axis router or mill, and that G-code drives a
machine that can destroy a part, a cutter or itself. A change is welcome when it
keeps to the rules on this page.

## Build it and run the gates

You need [rustup](https://rustup.rs). The repository pins the Rust version in
`rust-toolchain.toml`, and rustup fetches it on the first build. The gates also
need `cargo install cargo-hakari --locked`.

```sh
cargo run --release -- examples/rail-jig.camcraft   # the app, with the example job
cargo test --workspace                              # every crate's tests
```

There is no CI, so `scripts/check.sh` is the only thing between a mistake and
`main`. Run it while you work, and the full run, `--all`, before every push:

```sh
bash scripts/check.sh               # the everyday run: the crates your changes can affect
bash scripts/check.sh --since main  # the same, for everything since main
bash scripts/check.sh --all         # the full run: every crate, every test
bash scripts/check.sh --full        # the full run, plus benchmarks
```

On Windows, `.\scripts\check.ps1` (and `-Full`) is the full run.

**The everyday run leaves the slow tests to the full run.** A test that takes
ten seconds or more on its own is `#[ignore = "slow: the full run runs it
(scripts/check.sh --all)"]`; the golden tests are ignored the same way. Most of
them run a whole job: 49 of the 1,309 tests of the core, the session
and the app took three quarters of those tests' time (measured on 2026-11-29,
one at a time, each on twelve threads). The full run runs
every ignored test but those named in `scripts/by-hand.txt`, measurements and
pictures that no gate has ever run: so a test you mark `#[ignore]` is run by
the full run unless you name it there
([decision 0068](docs/decisions/0068-an-everyday-run-and-a-full-run.md)).

**A test of a whole job runs on a small part.** The parts are in
`crates/camcraft-geom/src/parts.rs`, each with a few features off centre and
of unequal sizes, and the jobs beside
`crates/camcraft-session/src/runs/store/tests_parts.rs`. Keep each operation
to the feature it is about: one that clears all round the part takes longer
than all the others. A run held to another is simulated coarsely
(`Control::simulate_coarsely`); one asked how well it cuts is not, as on a
grid even three times as coarse a cut a tenth of a millimetre too deep goes
unseen by many tests that find it on the job's own. Eleven
large jobs these stand in for are run before a release, and when what a run
is kept by (`runs/stage.rs`) or its store changes:

```sh
cargo test -p camcraft-session --lib -- --ignored edits_hold_on
```

A drop of the cutter onto a part and a move along it are held at random places
to an exact answer. When how either is worked out changes
(camcraft-toolpath's `cutter/dropcutter` and `cutter/keep_out`), hold them at
ten times as many:

```sh
cargo test -p camcraft-toolpath --lib -- --ignored exhaustively
```

To run one module's tests with its slow
ones, `cargo test -p <crate> --lib <module> -- --include-ignored`.

The gates are:

- **fmt**: `cargo fmt --check`.
- **clippy**: no warnings, on every target.
- **test**: every test of the crates checked, with `--no-fail-fast`, so a
  failure in one crate does not keep the others' tests from running; in the
  full run the ignored ones too, but for `scripts/by-hand.txt`'s.
- **doctest**: the examples in the API documentation run, in the full run
  only (`cargo test --doc`; the test gate's `--all-targets` leaves them out).
- **doc**: the API documentation builds.
- **determinism**: the tests named in `scripts/determinism.txt`, which both
  scripts read, the golden ones among them. Each works on one thread and on
  eight, holds that it was given as many as it asked for, and compares the two;
  the golden ones post whole jobs on eight and hold every program, but for its
  line naming the build, and what the tools met, to the SHA-256 recorded in
  `crates/camcraft-session/golden/` where one thread and eight agreed, a folder
  for each platform ([decision 0043](docs/decisions/0043-same-programs-on-any-core-count.md)).
  On a platform with no folder (macOS today) they say so and pass on one
  thread agreeing with eight. The test gate runs them with the rest; this gate
  reads what it printed and fails unless every one named is among the tests
  it ran and passed. In the everyday run a slow one is left to the full run
  and said so. A change meant to move a program records the hashes anew with
  `bash scripts/golden.sh --record` and says why in its commit. On Windows,
  `.\scripts\golden-linux.ps1` runs the golden test in WSL's Linux against
  Linux's hashes (`-Record` records them), and says which programs the two
  platforms post alike. A change that moves a built-in profile's held
  program in `crates/camcraft-post/tests/golden/` raises the `revision` in
  its file and records it with the program's hash in that test, so a
  program posted by an older build reads as out of date.
- **names**: no tracked file carries a product name the rules below keep out.
- **words**: no text a person reads calls the stock material, as the rules
  below say.
- **markers**: no tracked text file holds a line a merge left, seven `<`,
  `=` or `>` at its start.
- **layers**: no module uses one of a layer its own may not use. The code is
  in layers that depend one way, said in `scripts/layers.txt` with the links
  still to be cleared ([decision 0133](docs/decisions/0133-layers-that-depend-one-way.md)).
  A new module of a crate gets its layer there. `python scripts/layers.py`
  runs it alone, in seconds, and `--tests` lists the links tests make across
  layers, which are not held to them. It needs Python 3.8 or later.
- **hakari**: `crates/camcraft-workspace-hack` is current and every crate
  depends on it. That crate asks for each dependency the crates share with
  every feature any of them asks of it, so building one crate or a few builds
  each dependency as the whole workspace does, and SolidCraft's kernel, which
  takes minutes, is built once ([decision 0119](docs/decisions/0119-build-time.md)).
  After adding, removing or changing a dependency, run `cargo hakari generate`;
  a new crate gets its line with `cargo hakari manage-deps`.
- **bench**: the benchmarks, with `--full` only.

Each gate is reported on its own exit status in a summary at the end, with the
seconds it took. Run the script unpiped: piping it through `tail` hides
progress on a suite that takes minutes.

A run not told how many threads to work on (`camcraft --threads N`) works on as
many as `RAYON_NUM_THREADS` says, where it is set, and otherwise on one for every
core; on Windows the count of cores does not see a process's affinity mask. The
programs are the same either way.

## Looking at a toolpath

Judge a toolpath by a picture of it on a real part, not by counts alone.
`camcraft picture` draws one, with no window and no graphics card: the
stock as the run left it, coloured where it is left over or cut into the
part, and the paths over it, each kind of move in its own colour, from above,
a side, the front right corner or underneath. Use it rather than a script of
your own; [docs/command-line.md](docs/command-line.md#a-picture-of-a-setup)
says what it draws. A dense job's picture is mostly paths: `--show stock`
alone shows the shape the run left, and `--operation` narrows the paths to
those up to that operation.

```sh
cargo run --release -p camcraft-cli -- picture examples/rail-jig.camcraft -o rail-jig.png
cargo run --release -p camcraft-cli -- picture examples/rail-jig.camcraft --show stock -o rail-jig-shape.png
cargo run --release -p camcraft-cli -- picture examples/rail-jig.camcraft --operation rough --view top -o rail-jig-rough.png
```

`camcraft job --json` gives what a run found as data, for a script to read
rather than the log ([docs/command-line.md](docs/command-line.md#results-as-json)).

## Rules that are not negotiable

**camcraft is its own work.** Do not copy another product's code, help text,
tooltips, icons, artwork, formulas or templates, and do not paraphrase them closely
either. Design behaviour from general machining practice, public documentation,
the geometry of the problem and what users report.

**No commercial CAD or CAM software in the loop.** Do not drive, script or
automate commercial CAD or CAM software for this project, and do not take data
from it: no programs, measurements, screenshots, settings or files made with it
go into the repository or into a test. Tests check camcraft's own results: that
every check passes and nothing gouges, figures recorded from camcraft's own runs
(lifts, feed length, the simulated stock left), and values worked out by hand or
from the geometry.

**Commercial products are not named.** Not in code, comments, documentation,
commit messages, issues or release notes. Say what camcraft does in its own
terms. The **names** gate fails if a tracked file names the ones it knows. An
open-source project may be named to say what camcraft uses from it, or that it
takes nothing from it. File formats keep their own names (STEP, STL, G-code),
and identifiers already in job files stay as they are.

**Stock is the block, material is what it is made of.** The block on the
machine, and what is left of it, is the *stock* in every text a person
reads: the app, the checks, the command line and the guides. *Material* is
only what a stock or a tool is made of. The time the tool cuts is *cutting*,
beside *in air*. The **words** gate fails if a string in the code, or a
guide, calls the stock material in the ways it knows. Decision records,
docs/history.md and the notes of released versions stay as written.

**Delete or Remove.** The app says *Delete* where a thing goes from the job
entirely, and *Remove* only where it leaves one place and stays in another,
as a model taken out of a layout stays in the job.

**What the checks say is in the job's unit.** A check's or a warning's
lengths, places, feeds and speeds are written by one helper,
`camcraft_job::say::Lengths`, so a job in inches reads inches and a job in
millimetres reads what it always did.

**No copyleft code.** Do not copy, port or read GPL, LGPL or AGPL code for this
project, and do not add a dependency under any of them. Every dependency must be
under a licence that `scripts/release/about.toml` accepts, and each release ships
the `cargo about` list of them (`scripts/release/README.md`). STEP import is
SolidCraft's kernel with its `backend-occt` feature off, since that feature
builds an LGPL library
([decision 0118](docs/decisions/0118-step-through-solidcraft.md)). An asset (a font, an icon,
a theme, a test part) is original or openly licensed, and [NOTICE](NOTICE) says
where it came from.

**Private parts stay private.** A part that cannot be published never goes in a
commit, not even one that is later reverted, because it stays in the history.
Tests read such parts from `CAMCRAFT_FIXTURES` ([fixtures/step](fixtures/step/README.md)).
In anything written about one, it is "a user's part".

**The correctness rules in the [README](README.md#correctness-rules) hold.**
Identical inputs give byte-identical G-code on any core count. Library crates do
not panic. Every iterative algorithm is bounded and says when it hits its bound.
A problem is reported, never swallowed. No program is written from a toolpath the
simulator has not checked.

**Fix the cause.** A test that fails is a finding. Do not loosen its expectation or
edit its input to make it pass; find why it fails and fix that, and say in the
commit why any figure a test holds has moved.

## Commits and documents

A commit message is one plain sentence saying what changed. A change that lands
on `main` brings [PROGRESS.md](PROGRESS.md) up to date: its row, its counts and
*What is next*. A decision worth keeping goes in [docs/decisions/](docs/decisions/).
camcraft comes with no warranty: see [DISCLAIMER.md](DISCLAIMER.md).
