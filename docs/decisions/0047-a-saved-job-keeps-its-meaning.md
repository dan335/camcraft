# 0047 — A saved job keeps its meaning

**Status:** decided, 2026-11-22 · **Milestone:** 0.12

## Question

A job file says `version = 1`, and nothing read it as anything but this
build's format. A setting at its default is left out when the app saves a
job, about 250 settings in all, and a job written by hand leaves defaults out
on purpose, which is how a short job stays short. So the day a default
changed, every job saved before would have meant something else and cut
differently, with nothing in the file or the program to say so. And no job
said which camcraft had written it. How does a saved job keep what it meant?

## What was decided

**What a file of format N means never changes.** It means what it says and,
for every setting it leaves out, the default format N gives it. The defaults
are part of the format.

### The defaults of a format are recorded and held

`crates/camcraft-core/job-defaults/version-1.txt` is format 1's defaults: for
each kind of thing a file holds, the least a file may say of it, and what that
reads as, every field of it. `job::defaults::the_defaults_are_the_formats`
builds the same record from the code and fails where they differ. Its message
says what to decide: a change that makes a file already written cut otherwise
(a default changed, a key renamed, a setting added whose default cuts otherwise
than files did without it) takes `JOB_VERSION` up by one, adds the step from
the old format to the new (below) and records the new format's defaults,
leaving the old record as it is; a setting added whose default cuts exactly as
files did without it is recorded again under the same format, and the commit
says why. `CAMCRAFT_RECORD_DEFAULTS=1 cargo test -p camcraft-core --lib
job::defaults` records it.

How the defaults are found matters more than where they are kept: the record
must not quietly miss a setting. Serializing a job with nothing skipped does
not work, since `skip_serializing_if` is decided inside each type's derived
code, before the serializer sees the field, and some 250 attributes would each
have to consult a switch, with nothing to catch the next one written without
it. So the record does not serialize at all. Each probe is a small file, read
by the format's own code, and printed with `{:#?}`. A derived `Debug` prints
every field there is, whatever serde would skip writing, so:

- a setting added anywhere a probe reaches, or a default changed, changes the
  record, and the test fails;
- what a probe cannot reach by itself has one of its own: each table a file
  may give empty (`passes = {}`, `leads = {}`, `finishing = {}`), each variant
  of every enum that carries settings (stock kinds, work zeros, fixed box
  places), each strategy, and `leads = true`;
- the strategies and the variants are listed by serde itself, read from the
  error it gives for a name it does not know, so a strategy added is probed by
  its name alone, without anyone adding it, and any other variant added
  without a probe fails the test, saying so;
- beside each probe are the keys a file may give, listed by serde the same
  way from a key it does not know, and every enum's names: a key or a name
  renamed is a change of format too, which an old file would be refused over;
- a setting added as `None` or empty whose insides have defaults (a new
  optional table) shows as `None` in its section, fails the test, and the
  message asks for a probe of it.

The record holds 61 probes and the names of 34 enums: 274 keys a file may
leave out, each kind of thing counted once and each strategy's own settings
for it. Every operation of whatever
strategy is the same but for its strategy's own settings, which the test also
holds, so the sections are recorded once. A second test holds that a section
given as an empty table means what leaving it out does: they do.

### A file is read by format, a step at a time

Reading a job (`camcraft_session::parse_job_file`) parses its TOML, then
`job::migrate::migrate` reads its version: one newer than this build's is
refused, naming both (`the job is format 2, newer than this build's, format 1:
it was saved by a later camcraft; open it with a newer camcraft`); one older is
taken through every step from its format to this build's, each a function from
the TOML of format N to the same file as N + 1 says it, each setting `version`
to the format it reads the file as; then it is read as a job. A file of this
build's format is read from its own text as before, so an error in it is shown
where it is; one taken through the steps is read from the text they leave, and
an error in it names the format it was read from.

Format 1 is the first, so there are no steps yet, and a constant assertion
holds that there is one for each format before this one. The module says how
a step is written: a default changed, the step writes the old default wherever
the file leaves the setting out (`migrate::keep_default`, which makes the
sections on the way), into every operation or only those of the strategy whose
setting it is, so the file cuts as it did; a key renamed or restructured, it
moves it, only where the file has it; a step that cannot read what it finds
refuses the file, naming the format. The tests drive made-up formats through
made-up steps: in core, formats 1 to 3, a default kept and a key renamed and
only where each applies, a file of the newest left alone, one newer refused, a
failing step refused; in the session, a made-up format 0 read as format 1 and
then saved and read again as the same job.

A file read from an older format is not changed on disk. `camcraft job` and
`compare` warn that it was, and from which format, and the app puts the same
in the job's log; saving it writes it in this build's format.

### A saved job says which build wrote it

On the line after its format:

```toml
version = 1
written_by = "camcraft 0.11.0"
```

`job_text`, which every save goes through, writes this build
(`camcraft_session::BUILD`) whatever the job held. A file only read keeps the
one it has; one written by hand leaves it out, as the examples and fixtures do,
which is why it is a key the app writes and not a header comment: a comment
would not survive reading, and the line had to sit where a hand-written file
can do without it. Nothing reads it for meaning, and no file is refused over
it, whatever it says. In memory it is `Job::written_by`, a `WrittenBy` equal
to every other, so two jobs that differ only in who saved them are the same
job: undo, a document's unsaved changes and what a run is kept for take no
notice of it. The app's log and `camcraft job` say who saved a file where it
says.

### A build is named, and its programs say so

Added after the rest, on the owner's word. A build is named once, as it is
compiled, by `camcraft-session`'s build script (`build.rs`, its naming in
`src/build_name.rs`, tested there without git): the version and the first seven
hex digits of the commit built, `0.11.1+a1b2c3d`, with `.dirty` after them
where tracked files differ from that commit, `0.11.1+a1b2c3d.dirty`; the
version alone, `0.11.1`, where git or the repository is not there, as in a
source archive. A release is named the same way, by its commit. The script
runs again when `HEAD` moves (a commit, a checkout, a reset), when the index
changes and when a tracked file does, and never fails the build.

`camcraft_session::BUILD` is `camcraft <that name>`, so a saved job's
`written_by` carries it, and `camcraft --version` says it. Every built-in
post's header names it on its second line, `(camcraft 0.11.1+a1b2c3d)`, from
`{build}` in the profile's `header`, which `camcraft_post::render` fills from
the name its caller gives, as it fills `{name}`: the post crate knows nothing of
how a build is named. The Centroid profiles' comments hold no `+`, so there the
line reads `(CAMCRAFT 0.11.1 A1B2C3D)`. A job and its programs name the same
build. The line replaced `(generated by camcraft -- verify before running)`.

The checksums leave the name out. The golden tests
([0043](0043-same-programs-on-any-core-count.md)) hash each program with the
header's build line put as it reads for the build `BUILD`, so a hash stays the
same from one commit to the next; every other byte is held as before. Beside
them, a test holds that the real line is in each program, where its profile
puts it, naming this build, and that two build names hash alike. The post
crate's own golden programs are rendered with a fixed build name.

### Hand-written files stay as they are

Leaving a default out is still allowed, and still means the default of the
file's format. The app still writes a setting only when it is not its default.

## What did not change

No job's meaning and no program. The four jobs kept in the repository (the
two examples, `fixtures/jobs/ops-3d.camcraft` and `fixtures/jobs/passes.camcraft`)
were read and saved with the build before this and with this one: each reads
as the same job, every setting printed the same, and each saves to the same
text but for the one new line. A test holds it from now on
(`job_file::tests::every_kept_job_saves_as_before_but_for_who_saved_it`). The
golden programs did not move.

## What is still open

- **Defaults worked out as the job runs are not recorded.** The record holds
  what a file reads as. Some settings left out read as `None`, and the number
  they stand for is worked out later from the tool, the strategy or another
  setting, by code the record does not see:
  - linking: `ramp_feed` (60% of the cutting feed), `stay_down` (the
    strategy's reach times the tool's diameter), `lead_radius` (a tenth of the
    tool, for a strategy that has them), the leads' `radius`, `straight` and
    `vertical` (a tenth of the tool), `entry` (the strategy's first),
    `helix_diameter` (the strategy's size for the tool and its corner),
    `ramp_stepdown` (the stepdown, else the tool's diameter, or for a slot
    `min(0.75 flute, 0.1 diameter)`, or for adaptive's slot clearing a third
    of the diameter, [0052](0052-open-an-area-along-its-middle.md));
  - passes: `smoothing_tolerance` (the job's tolerance), `rpm` (the tool's),
    the finishing passes' `passes`, `stepover` and `feed` (one, a tenth of
    the tool, the cutting feed), feed optimisation's radius, distance and feed
    (a twentieth and a fifth of the tool, half the feed);
  - heights: `top` and `bottom` (the strategy's own, `Uses::top`);
  - strategies: a spiral's or radial's `centre` and `outer_radius` of zero
    (the boundary's), an adaptive's `slot_width` of zero (the tool's; since
    0052 read by nothing), an engraving's `depth` (0.95 of the flank);
  - tools: `angle` (60° for a thread mill, 118° for a drill), and the flute
    length, stickout and shank diameter the holder check assumes;
  - and which settings a strategy reads at all (`StrategySpec::uses`), which
    decides whether a setting a file gives counts.

  Changing any of these changes what a saved job cuts, and the test does not
  fail. Proposed: the rules gathered into one function that resolves an
  operation against its tool and job (`Operation::resolve`, every value the
  run uses, no `Option` left), which every reader in the engine goes through,
  and a second record of what it gives for each strategy with a few
  reference tools (a flat, a ball, a bullnose, a V-bit, a drill, a thread
  mill), held the same way; `uses()` for each strategy recorded beside it.
  Gathering them is the work of one description a setting (item 11 of the
  list), and is left for it rather than recorded from a list kept by hand,
  which would miss the next rule as surely as the defaults would have.
  (2026-12-08: built, [0085](0085-an-operation-resolved.md); `Resolved`
  keeps the options that mean off, and holds the rules that need the part
  by name. The list above lacked the drilling rules, the facing pass
  extension and the linker's lead rules, which 0085 lists.)
- **What an expression means is code.** An operation's expressions are in
  the file, so they are kept; the language they are written in, and the
  names they read, are not part of the record.
- **The records of older formats are kept, not tested.** When format 2
  comes, `version-1.txt` stays as it is, a record; nothing yet reads format 1's
  probes through the steps and holds them to it.
- **Tool libraries and post profiles** have formats of their own, read with
  the same refusal of unknown keys, but no version, record or steps.
