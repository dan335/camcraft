# Working on camcraft with Claude Code

camcraft turns a STEP or STL model into G-code for a 3-axis router or mill. Its
G-code drives a machine that can destroy a part, a cutter or itself, so
correctness comes before everything else.

[CONTRIBUTING.md](CONTRIBUTING.md) holds the rules and they bind every agent.
This page adds only what an agent needs that a person would not be told.

## Where things are

- [README.md](README.md): the pipeline (job → setup → strategy → path → run →
  checks → post), the crates and how they depend on each other, the
  correctness rules.
- [PROGRESS.md](PROGRESS.md): what exists and what is next.
  [TODO.md](TODO.md): the owner's list and the state of work in hand.
- [docs/decisions/](docs/decisions/): why things are as they are. Read the
  record before changing what it decided; write one for a decision worth
  keeping.
- [docs/jobs.md](docs/jobs.md): the job file and every check code (CCnnn).
  [docs/command-line.md](docs/command-line.md): the command line's JSON
  report, key by key, and `camcraft picture`.
- Tests sit beside their module in `tests.rs`. Jobs held to recorded hashes
  are in `fixtures/jobs/` and `examples/`.

## How the owner wants work done

- Fix the cause, in the simplest correct way. No hacks, no patches over a
  symptom, no aliases left behind to dodge a rename.
- Research before designing. Judge a toolpath by a rendered picture of it on a
  real part, not only by counts.
- Every operation is offered; those the owner has not reviewed (not in
  `camcraft_job::REVIEWED`) are under *Untested* and marked so. They
  are gone over one at a time.
- Everything must be usable by an ordinary user: nothing may depend on a
  measurement a hobbyist cannot or will not make.
- Write for a reader who was not there: plain words, what changed and why.

## Hard rules

- **Commit or push only when the owner asks.** An agent working for another
  agent commits to its own branch in its own worktree, never to `main`, and
  never pushes.
- **Never launch the app** (`camcraft-gui`, or `cargo run` of it), not even
  with `--version`: it opens a window on the owner's desk. Its tests and UI
  snapshots run headless and are fine.
- **Name no commercial CAD or CAM product** anywhere: code, comments, tests,
  docs, commit messages, agent briefs. The names gate knows some; the rule
  covers all.
- **Read no GPL, LGPL or AGPL code** for this project, and copy no text from
  anywhere.
- **Private parts stay private**: nothing matching `production_*`, nothing
  from `CAMCRAFT_FIXTURES`, nothing from outside the repository goes into a
  commit, a doc or a commit message. Written about, such a part is "a user's
  part", with counts and percentages only.
- **A change that is not meant to move a posted program must not move one.**
  The golden hashes say so on Windows and on Linux. A change that is meant to
  records them anew and says why in its commit.
- Never commit anything under `.claude/` but what `.gitignore` lets through.

## Commands

```sh
bash scripts/check.sh --since main   # while working, the everyday run: the crates your changes can affect, the slow tests left out
bash scripts/check.sh --all          # before reporting, the full run: every crate, every test (Windows: .\scripts\check.ps1)
cargo test -p camcraft-strategy --lib adaptive   # one module's tests; `-- --include-ignored` adds its slow ones
cargo test -p camcraft-session --lib -- --include-ignored golden::   # the held programs
```

A test that takes ten seconds or more on its own is
`#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]`: the
everyday run leaves it out and the full run runs it. The full run runs every
ignored test but those named in `scripts/by-hand.txt` (measurements run by
hand), so a new measurement marked `#[ignore]` goes in that file.

On Windows, `.\scripts\golden-linux.ps1` checks Linux's hashes in WSL
(`-Record` records them).

## Working fast

Most of an agent's time is spent waiting on these runs. How long they take
depends on what else the PC is doing: the full run has taken from about 20
minutes to over two and a half hours (2026-12-24). A long run is not by
itself a stuck one.

- While working, run `cargo check` and the tests of the module you changed.
  Run every gate once, at the end.
- `cargo test -p <crate>` builds what the scripts' runs build, as the
  workspace-hack crate keeps every crate's dependencies one build
  (decision 0119). After changing a crate's dependencies, run
  `cargo hakari generate`, or the gates fail.
- Send a long command's output to a file and read its last lines. Do not put
  a build log or a test run into the conversation.
- Start a long command in the background and wait to be told it has
  finished. Do not poll it.
- Heavy commands (a build, a test run, a job) run one at a time. Where this
  machine has `.claude/heavy.ps1`, run them through it:
  `.claude\heavy.ps1 { <command> } -Owner <who>`. In WSL use `nice -n 19`.
- In a new worktree, before the first build, run
  `.\scripts\warm-target.ps1 -From <a checkout that is built>`: it copies the
  compiled dependencies, and the first build takes a third of the time
  (decision 0134).
- Each worktree builds into its own `target`. Delete it when the branch has
  landed: one is 10 GB or more.
- Read the part of a file you need, not the whole of a long one.

## Commits and documents

A commit message is one plain sentence saying what changed and, where it
matters, that no program changes. A change brings CHANGELOG.md's unreleased
notes and PROGRESS.md up to date in the same branch. Report what was checked
and what was not; a failing gate is quoted, not summarised.
