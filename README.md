# camcraft

Open-source CAM for 3-axis CNC routers and small mills, written in Rust. It
turns a STEP or STL model into G-code, and simulates every program against
the stock before it will write it.

![The camcraft app playing a job back: a clamped block part-way through its finishing, the cutter in it, and under it the cut's graphs on the timeline and what it asks of the tool](docs/images/app.png)

> [!WARNING]
> **Use at your own risk.** camcraft is in very early development. Its G-code
> can be wrong in ways that crash a machine, break tools, ruin a part or hurt
> someone. Check every program yourself before it cuts. It comes with no
> warranty: see [DISCLAIMER.md](DISCLAIMER.md).

## What it does

You give it a model and describe the job: the stock, the tools, how the part
is held and the operations to run. camcraft works out the toolpaths, simulates
them cutting the stock and writes the G-code. A desktop app does this by hand
and a command line scripts it. Both run the same engine, so they write the
same program.

- **Models in:** STEP and STL files, or a box, cylinder, tube, cone,
  sphere, dome or wedge made in the job.
- **Roughing and finishing:** adaptive clearing, finishes for steep walls,
  gentle ground and whole surfaces, and the 2D work: profiles, pockets,
  facing, engraving, chamfers, bores, threads and drilling.
- **Checked before it is written:** every program is simulated against the
  stock. One that gouges the part, comes too near a fixture or fails another
  check is refused, and camcraft says why.
- **Simulate:** watch the stock cut away move by move, and read what each
  cut asks of the tool.
- **Layouts, setups and fixtures:** a layout places models in their
  stock, each its own way, a model as many times as you like or repeated
  in a row or a grid; several setups to a job, a layout turned over
  among them, a setup holding layouts at several places on the bed, and the
  clamps, screws and vises the toolpaths go round.
- **Sheets:** a sheet lays its models out on itself, copies of a model too,
  and cuts them out.
- **Tools and materials:** a built-in library of router bits and tools for
  metal beside your own, and the chip each tooth takes read against what the
  wood, plastic or metal wants.
- **Machines and posts:** Masso, Centroid CNC12, GRBL and CutControl built
  in, or a post of your own written in TOML.

## Status

camcraft is in very early development.

- Its programs have cut wood on a real machine. Nothing it writes has cut
  metal yet.
- Every operation runs and posts, and they are being reviewed closely one at
  a time. Until one has been, the app marks it *untested*.
- The job file's format still changes. A newer camcraft reads a job saved by
  an older one, and an older one refuses a job saved in a newer format.

[PROGRESS.md](PROGRESS.md) says what is done and what is left, and
[CHANGELOG.md](CHANGELOG.md) what each release brought.

## Get it

**Download it.** [Releases](https://github.com/dan335/camcraft/releases) have
builds for Windows and Linux. Unpack one and run `camcraft-gui`, the app, or
`camcraft`, the command line: nothing needs installing. On Linux the app's
file dialogs need a file chooser portal (`xdg-desktop-portal` with a backend)
or `zenity`.

**Or build it**, on Windows, Linux or macOS. You need only Rust, from
[rustup](https://rustup.rs): the repository pins the version it needs, and
rustup fetches it on the first build.

```sh
git clone https://github.com/dan335/camcraft
cd camcraft
cargo run --release -- examples/rail-jig.camcraft
```

That opens the example job in the app. It generates the toolpaths by itself
as soon as the models load. Read the checks, play the program back, then post
it from its row under its machine in the tree's NC programs group.

The command line does the same without a window. From a download it is
`camcraft`; from source, `cargo run --release -p camcraft-cli --` in its
place:

```sh
camcraft job examples/rail-jig.camcraft              # run and check, write nothing
camcraft job examples/rail-jig.camcraft --out out    # also write the G-code into out
camcraft job examples/rail-jig.camcraft --json       # what it found, as JSON
camcraft picture examples/rail-jig.camcraft -o rail-jig.png   # a picture of it
```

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

[CONTRIBUTING.md](CONTRIBUTING.md) has the gates and the rules every change
keeps to. There is no CI yet, so `bash scripts/check.sh` (on Windows,
`.\scripts\check.ps1`) is the only thing between a mistake and `main`.

### How it fits together

The crates depend on each other in one direction only:

```
step-check        a STEP import checked against its own file       (leaf, no camcraft)
camcraft-geom     BVH, height maps, contours, shadows, topology     (leaf)
camcraft-import   STL and STEP to meshes, checked against the file -> geom, step-check
camcraft-sim      stock removal: stock updater + gouge oracle      -> geom
camcraft-job      what a job file names, and how it is said        -> geom
camcraft-toolpath the cutter, the path, linking, feeds, load       -> job, sim, geom
camcraft-strategy the pattern each operation cuts                  -> toolpath, job, sim, geom
camcraft-engine   setups, arranging models, the run                -> strategy, toolpath, job, sim, geom
camcraft-post     Op IR, TOML-driven dialect renderers             -> toolpath, job
camcraft-session  load, run, check, gate, post: both front ends    -> all libraries
camcraft-cli      post, job, compare, picture: the command line     -> session, engine, toolpath, job, sim, geom
camcraft-ui       the app's look, fields, forms and help             -> job
camcraft-view     the 3D view and the stock as it is drawn (wgpu)  -> ui, toolpath, job, sim, geom
camcraft-gui      desktop app (egui)                               -> session, view, ui, and what is under them
```

Every crate also depends on `camcraft-workspace-hack`, which holds no code:
kept by `cargo hakari`, it makes each shared dependency build one way whichever
crates are built ([decision 0119](docs/decisions/0119-build-time.md)).

The crates are layers; the **layers** gate holds each to those it may use
([decision 0133](docs/decisions/0133-layers-that-depend-one-way.md)).

`engine` and all under it cannot see `post`, so they *cannot* reference a
G-code concept.
That is what enforces the pipeline:

```
Strategy -> Toolpath -> transforms -> Linker -> IR -> Post
```

Trimming to heights, ordering, tabs, arc fitting and feed optimisation are
each a `Toolpath -> Toolpath` transform, so no strategy ever emits
instructions directly. STEP import is
[SolidCraft](https://github.com/tangency-labs/solidcraft)'s kernel, solidcore,
pure Rust, and only the two binaries reach it.

Millimetres, Z-up, right-handed. The controlled point is the **tool tip**.
`tolerance` is a job parameter, never a constant: it drives sampling density,
grid resolution and the gouge threshold alike.

### Correctness rules

This drives a machine that can destroy a part, a cutter, or itself. These are
not style preferences:

- **Deterministic output.** Identical inputs produce byte-identical G-code on
  any core count. The golden tests post whole jobs on eight threads and hold
  every program to its SHA-256, recorded where one thread and eight agreed,
  for Windows and for Linux each on their own
  ([decision 0043](docs/decisions/0043-same-programs-on-any-core-count.md)).
- **No panics in library crates.** Geometry code meets degenerate meshes,
  zero-area triangles, NaNs and open shells. Fallible paths return `Result`;
  `unwrap` and `expect` are denied by lint outside tests.
- **Every iterative algorithm is explicitly bounded** and reports when it hits
  the cap. A bounded algorithm that reports "incomplete" beats one that spins.
- **Structured diagnostics, never silence.** Silently emitting bad G-code is
  the worst available failure mode.
- **The simulator gates release.** No cut from a toolpath it has not verified.

### Using the engine in another program

Everything but the two binaries is a library, and another Rust program can
build on it. The crates are not on crates.io yet, so depend on a release by
its tag, each crate you use:

```toml
camcraft-engine  = { git = "https://github.com/dan335/camcraft", tag = "v0.29.0" }
camcraft-session = { git = "https://github.com/dan335/camcraft", tag = "v0.29.0" }
```

Their interfaces still change from release to release, so move from tag to
tag when it suits you.

## Independence

camcraft is an independent project. Its behaviour is designed from general
machining practice, public documentation and what its users report, and its
tests check its own results. It is not affiliated with, sponsored by or
endorsed by any CAD or CAM vendor. [CONTRIBUTING.md](CONTRIBUTING.md) sets out
the rules that keep it so.

## License

Dual licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your
option. Third-party code and assets keep their own licences, which
[NOTICE](NOTICE) lists. Nothing in the repository or in a `camcraft` binary is
LGPL ([decision 0001](docs/decisions/0001-step-backend.md)).
