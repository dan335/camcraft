# camcraft

Open-source CAM for 3-axis CNC routers, written in Rust. It turns a STEP or STL
model into G-code, and simulates every program against the material before it
will write it.

> [!WARNING]
> **Use at your own risk.** camcraft is pre-alpha. Its programs are known to
> have been cut on one machine only, a hobby router with a Masso controller,
> and that says nothing about how they will run on yours. Its G-code can be
> wrong in ways that crash the machine, break tools, ruin the part or hurt
> someone. Check every program yourself before it cuts: in a
> simulator you trust, then as an air cut above the stock, with a hand near the
> e-stop. The software comes with no warranty (see the licences and
> [DISCLAIMER.md](DISCLAIMER.md)), and its authors
> are not responsible for crashed machines, broken tools, ruined parts or any other
> damage.

![camcraft playing back a lego brick half-way through roughing](docs/images/playback.png)

*A lego brick half-way through roughing, played back against the simulated
material.*

## What it does

You give it a model and describe the job: the stock, the tools, how the part is
held, and the operations to run. camcraft works out the toolpaths, simulates them
cutting the stock, and writes the G-code: one program for each setup, the
tool changed inside it, or one for each operation or each tool. There is a
desktop app for doing this by hand and a command line for scripting it. Both run
the same engine, so they always produce the same program.

- **Models:** STEP and STL, or a plain box made in the job. STEP files are
  read in the units they declare, and every import is checked against the
  file it came from.
- **Roughing:** adaptive clearing and pocket clearing.
- **Finishing:** parallel, scallop, 3D spiral, grain finish, contour, ramp, flat, pencil,
  project, morph, spiral, radial and morphed spiral.
- **Faces:** a 3D finish machines the faces picked for it and keeps clear of
  others, each group with its own offsets.
- **2D:** profiles, pockets, 2D adaptive clearing, facing, slot, trace, 2D
  chamfer, engraving, bore, circular, thread milling and drilling.
- **Reviewed so far:** adaptive clearing, the 3D spiral, the grain finish,
  contour and facing. The operations
  are being gone over closely one at a time; until one has been, it is
  *untested*: the app offers it under the Add menu's *Untested* group and
  marks it so in the tree and on its panel. Every operation runs and posts
  alike, and the command line runs them all.
- **Tools:** flat, ball, bullnose, V-bit and chamfer cutters, drills and
  single-profile thread mills, with speed and feed
  presets. There is a built-in library of twenty-three common router bits
  and seventy-one tools for metal, and tool
  libraries exported as CSV, as tool makers publish them, import into it.
- **Setups:** several per job, each with its own orientation and work zero.
  A setup can be cut on any machine, and can start from the material another
  setup left, as a part turned over does.
- **Fixtures:** a setup lists the clamps, screws and vises standing on the
  table; its toolpaths go round them or stop short, and a program that comes
  within a fixture's clearance is refused.
- **Machines:** a library of your own beside the built-in ones. A machine
  says its post processor, the spindle nose and holders that are checked
  against the part, how it moves, for run times, and what its spindle can
  do: a program asking a speed it does not turn at is refused.
- **NC programs:** one for each machine a job is cut on, each with its
  machine, the work offset each setup is cut at there and the folder its
  programs go into. Each says whether its programs are still what the job
  makes.
- **Stock:** a box around the models, a box of a fixed size, or a sheet that
  lays its parts out on itself, copies of a part too, by their true shape.
  Its material is a wood, a board, a plastic or, newly, a metal (steel,
  aluminium or brass: see Status), and the chip each tooth takes is held to
  what that material wants.
- **Checking:** every program is simulated against the stock. camcraft refuses
  to write one that gouges the part or fails another check, and says why.
- **Playback:** watch the material come off, move by move, before posting.
- **Posts:** Masso, Centroid CNC12 on an Avid CNC router (each in millimetres
  or inches) and GRBL built in, with CutControl for the Langmuir MR-1 mill,
  not yet run on the machine; or your own profile written in TOML.

## Status

Version 0.19, pre-alpha. The app runs, checks, plays back and posts jobs.
Since 2026-12-01 the owner has cut wood with its programs on his own hobby
router, which has a Masso controller; no other machine or controller is
known to have run one. Cutting metal has begun and is not finished: a stock
can be a metal, a machine says what its spindle can do, and a cut in a metal
says the power, torque and tool bend it asks; a tool's speeds and feeds in
a metal, a drill's too, are worked out from the metal, the tool and the
machine, and holes are pecked by their depth, drilled through and spotted.
But no steel job is yet held to recorded programs, and nothing camcraft
writes has cut metal
([decision 0083](docs/decisions/0083-metals.md)). The job file's format still changes: a newer
camcraft reads a job saved by an older one, and an older one refuses a job
saved in a newer format. [Releases](https://github.com/dan335/camcraft/releases)
carry builds for Windows and Linux, with no installer; on macOS, build it from
source. [PROGRESS.md](PROGRESS.md) lists, feature by feature, what is done and
how it is tested, what is left, and what the simulator cannot check for you.

## Try it

You need:

- **Rust**, installed with [rustup](https://rustup.rs). The repository pins the
  version it needs, and rustup fetches it on the first build.

That is all: STEP import is [ogeom](https://github.com/gilbertorconde/ogeom-rs),
pure Rust. It is developed on Windows and macOS, and releases are built for
Windows and Linux. On Linux the app's file dialogs need a file chooser portal
(`xdg-desktop-portal` with a backend) or `zenity`.

Open the example job in the app:

```sh
git clone https://github.com/dan335/camcraft
cd camcraft
cargo run --release -- examples/rail-jig.camcraft
```

It generates the toolpaths by itself as soon as the models load, showing each
operation as it is made; read the checks, play the program back, then post it
from its NC program in the tree's Outputs group. A
plain `cargo run` opens the app too, but a debug build is slower.

Or use the command line:

```sh
cargo run --release -p camcraft-cli -- job examples/rail-jig.camcraft            # run and check, write nothing
cargo run --release -p camcraft-cli -- job examples/rail-jig.camcraft --out out  # also write the G-code into out
cargo run --release -p camcraft-cli -- job examples/rail-jig.camcraft --json     # what it found, as JSON
cargo run --release -p camcraft-cli -- picture examples/rail-jig.camcraft -o rail-jig.png  # a picture of it
```

On a job of your own, `--post` writes each NC program into its own folder and
records in the job file what it wrote, as the app's Post does.

## Documentation

| For                                                    | Read                                         |
|--------------------------------------------------------|----------------------------------------------|
| The desktop app                                        | [docs/app.md](docs/app.md)                   |
| Job files, the checks, the command line and the posts  | [docs/jobs.md](docs/jobs.md)                 |
| The command line's JSON and pictures, for programs     | [docs/command-line.md](docs/command-line.md) |
| How simulation and verification work                   | [docs/simulation.md](docs/simulation.md)     |
| Why things are the way they are                        | [docs/decisions/](docs/decisions/)           |
| What is done, what is left, and open questions         | [PROGRESS.md](PROGRESS.md)                   |
| The gates and the rules for a change                   | [CONTRIBUTING.md](CONTRIBUTING.md)           |

## Development

### How it fits together

The crates depend on each other in one direction only:

```
step-check        a STEP import checked against its own file       (leaf, no camcraft)
camcraft-geom     BVH, height maps, contours, shadows, topology     (leaf)
camcraft-import   STL and STEP to meshes, checked against the file -> geom, step-check
camcraft-sim      material removal: stock updater + gouge oracle   -> geom
camcraft-core     tools, jobs, strategies, toolpaths, linking, run -> geom, sim
camcraft-post     Op IR, TOML-driven dialect renderers             -> core, geom
camcraft-session  load, run, check, gate, post: both front ends    -> all libraries
camcraft-cli      post, job, compare, picture: the command line     -> session, core, sim, geom
camcraft-gui      desktop app (egui, wgpu)                         -> session
```

`core` does not depend on `post`, so it *cannot* reference a G-code concept. That
is what enforces the pipeline:

```
Strategy -> Toolpath -> transforms -> Linker -> IR -> Post
```

Trimming to heights, ordering, tabs, arc fitting and feed optimisation are each
a `Toolpath -> Toolpath` transform, so no strategy ever emits instructions
directly.

Only the two binaries reach `import`, through `session`, so work on `geom`, `sim`,
`core` and `post` never waits for a STEP kernel to build. `step-check` depends on
nothing of camcraft's, so any STEP importer can check its own output with it.

### Using the engine in another program

Everything but the two binaries is a library, and another Rust program can
build on it. The crates are not on crates.io yet, so depend on a release by
its tag, each crate you use:

```toml
camcraft-core    = { git = "https://github.com/dan335/camcraft", tag = "v0.19.0" }
camcraft-session = { git = "https://github.com/dan335/camcraft", tag = "v0.19.0" }
```

Their interfaces still change from release to release, so move from tag to tag
when it suits you. A program built on ogeom hands its solids over as they are,
without writing a STEP file (`camcraft_import::native`, from 0.8.1).

### Conventions

Millimetres, Z-up, right-handed. The controlled point is the **tool tip**. `f64`
for computation, `f32` only for grid storage. `tolerance` is a job parameter,
never a constant: it drives sampling density, grid resolution and the gouge
threshold alike.

### Correctness rules

This drives a machine that can destroy a part, a cutter, or itself. These are
not style preferences:

- **Deterministic output.** Identical inputs produce byte-identical G-code on any
  core count. No order-dependent floating point reductions. A run works on the
  threads it is given, and the golden tests post whole jobs on one and on eight
  and hold every program to its recorded SHA-256. Across platforms the programs
  are recorded each on their own: Windows's and Linux's maths libraries round
  differently in the last bit, and some programs move by it
  ([decision 0043](docs/decisions/0043-same-programs-on-any-core-count.md)).
- **No panics in library crates.** Geometry code meets degenerate meshes,
  zero-area triangles, NaNs and open shells. Fallible paths return `Result`;
  `unwrap` and `expect` are denied by lint outside tests.
- **Every iterative algorithm is explicitly bounded** and reports when it hits
  the cap. A bounded algorithm that reports "incomplete" beats one that spins.
- **Structured diagnostics, never silence.** Silently emitting bad G-code is the
  worst available failure mode.
- **The simulator gates release.** No cut from a toolpath it has not verified.

### Checking a change

There is no CI yet, so one script is the only thing between a mistake and
`main`. Run it before every push:

```sh
bash scripts/check.sh               # the crates your changes can affect: before committing
bash scripts/check.sh --since main  # the same, for everything since main
bash scripts/check.sh --dry-run     # which crates that is, without running anything
bash scripts/check.sh --all         # every crate: before pushing
bash scripts/check.sh --full        # every crate, plus benchmarks
```

By default the script checks the crates your uncommitted changes touch and every
crate that depends on them. A change outside `crates/` that is not documentation (a
manifest, the lockfile, an example, a fixture) checks everything. Run it
unpiped: piping through `tail` hides progress on a suite that takes minutes. On
Windows, `.\scripts\check.ps1` (and `-Full`) checks every crate.

Plain `cargo build` and `cargo test` cover only the app, so that `cargo run`
opens it. Add `--workspace` to build or test everything.

[CONTRIBUTING.md](CONTRIBUTING.md) lists the gates and the rules every change
keeps to.

## Independence

camcraft is an independent project. Its behaviour is designed from general
machining practice, public documentation and what its users report, and its
tests check its own results: that every check passes and nothing gouges, figures
recorded from its own runs, and values worked out from the geometry. It is not
affiliated with, sponsored by or endorsed by any CAD or CAM vendor.
[CONTRIBUTING.md](CONTRIBUTING.md) sets out the rules that keep it so, and
[DISCLAIMER.md](DISCLAIMER.md) what camcraft does not promise.

## License

Dual licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your
option. Third-party code and assets keep their own licences, which
[NOTICE](NOTICE) lists. [DISCLAIMER.md](DISCLAIMER.md) adds to the licences'
warranty and liability terms.

Nothing in the repository or in a `camcraft` binary is LGPL: STEP import is
ogeom, MIT or Apache-2.0. See
[docs/decisions/0001-step-backend.md](docs/decisions/0001-step-backend.md).
