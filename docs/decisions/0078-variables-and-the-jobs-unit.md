# 0078 — Variables, and the job's unit for a formula's bare numbers

**Status:** decided, 2026-12-02: the owner asked for variables and settled
that a bare number is in the job's own unit, chosen for each job, and that a
formula is typed straight into a number field. Done: the job format, how
formulas are worked out and checked, the command line, and the app (amended
2026-12-03, below). No program a job already posts moves. · **Milestone:**
after 0.15.0

> **Amended 2026-12-09.** Changing the job's unit no longer changes what a
> formula's bare numbers come to: the old unit is written into them, and
> every formula is checked to come to what it did
> ([Expressions](../jobs.md#expressions), `Job::change_unit`).
> Why, and the job's unit as the unit its fields show and read:
> [decision 0089](0089-one-field-for-every-input.md).

> **Amended 2027-01-01.** A formula put into a setting that does not measure
> what it comes to is refused, where the odd cases below took its number:
> [decision 0143](0143-a-setting-takes-what-it-measures.md).

## Question

The owner wants to name values once, `x`, `y`, `stock_height`,
`target_height`, and use them in any number field, in formulas such as
`(stock_height - 1.2) / 2`. Until now a formula could be kept only on an
operation, read only the operation's tool and its own settings, and took a
number without a unit as millimetres. Someone who works in inches writes
`stock_height = 1.5` meaning an inch and a half. Where may formulas be kept,
what may they read, and what is a number written without a unit?

## What is decided

**Variables.** A job keeps them under `[variables]`, each a name and a number
or a formula:

```toml
unit = "inch"

[variables]
stock_height = 1.5
target_height = 0.75
depth = "(stock_height - 1.2) / 2"
```

A name starts with a letter or `_` and has only letters, digits and `_`. It
may not be one of the names an operation's formula reads (`tool_diameter`,
`stepover` and the rest), a word of the language (`true`, `false`, `PI`,
`Math`) or a unit (`mm`, `cm`, `m`, `in`, `ft`), since a formula would read
it as that. A variable belongs to no operation, so its formula reads other
variables and the job's tolerance, never a tool's or an operation's value.
The variables are worked out first, in the order their reading of each other
needs, whatever order the file lists them in. A loop is refused: each
variable in it says which variables are in it. A variable that cannot be
worked out is a fault of its own, and every formula that reads it is a fault
that says it reads a variable that cannot be, and why. One that nothing reads
stops nothing.

**Formulas everywhere a number is a stock's, a model's, a setup's or an
operation's.** Each keeps its formulas in `expressions`, a setting named by
its place in the file, as an operation's always have: a stock's size, margin
and placing (a sheet's too, its parts' copies among them), a model's box and
where it is put, a setup's work zero, an operation's every number, its
heights and its strategy's own included. Not a tool's, a machine's or a
material's: their formats are the libraries' too, which have no variables.
Not the job's tolerance, which formulas read. Every formula reads the job's
variables by name; an operation's reads its tool and its own settings as
before. One piece of code works all of them out
(`job/expressions/mod.rs`), the same for each kind of thing; the setting
still holds its number, so whatever reads a job reads it as before.

**An operation's formulas that read nothing of the tool are worked out with
no tool chosen.** Those that read the tool wait for one, and say nothing.
Before, none of an operation's formulas were worked out until it had a tool.
An operation without a tool cannot be run, so nothing it cuts changes.

**The job's unit.** `unit = "mm"` or `"inch"`, millimetres where the file
does not say, so every formula already written means what it meant. It is
only how a formula's bare numbers are read: every number the file holds is in
millimetres (mm/min, degrees) whatever it says.

**The rule, as built.** Every value a formula works with is a number and the
power of length it is ([`Amount`](../../crates/camcraft-core/src/job/expr.rs)):
0 for a bare number, 1 for a length, 2 for an area, -1 for one over a length.

- A number written with a unit (`2mm`, `0.75in`) is a length, in millimetres.
  So are the tool's sizes, the tolerance, the operation's lengths a formula
  reads (`stepover`, `maximumStepdown`, `safeDistance` and the rest), and the
  feeds it reads (`tool_feedCutting`, mm/min: a minute is a minute in every
  unit). A count, a speed or an angle read (`tool_numberOfFlutes`,
  `tool_spindleSpeed`, `tool_taperAngle`) is bare. A variable is whatever its
  number or formula came to: a number written alone is bare.
- **Added, taken away, compared**, or brought together by `Math.min`,
  `Math.max`, or by the step of `Math.roundto`, `Math.floorto` and
  `Math.ceilto`: two values of the same power as they are; a bare number
  beside a length is taken in the job's unit (to the length's power). Two
  lengths of different powers are taken as they are, with the first's power:
  nonsense, but worked out as it always was, not refused.
- **Multiplied**, the powers add; **divided**, they subtract. So a length times
  or over a bare number is a length, a length over a length is bare, and
  `tool_diameter * tool_diameter * 0.25 / maximumStepdown` (adaptive's
  default load) is a length.
- **A power** (`^`, `Math.pow`): a length to a whole power is that power of
  length (`(l * l)^0.5` is a length again); to any other, bare. `Math.sqrt`
  halves an even power; of a length, it is bare. `Math.abs` and a minus sign
  keep the power. `Math.floor`, `Math.ceil` and `Math.round` of a length
  round it in the job's unit. The trigonometric functions are bare. `a ? b :
  c` is whichever it comes to.
- **Put into a setting**: what each setting measures is known
  ([`job/quantity.rs`](../../crates/camcraft-core/src/job/quantity.rs)): a
  length, a feed, an angle, a count, a speed, a time or a ratio. A bare number
  put into a length is in the job's unit, into a feed the job's unit a
  minute; a length is what it is; into anything else a number is what it is.

In a job in inches with `stock_height = 1.5` and `target_height = 0.75`:
`(stock_height - 1.2) / 2` put into a length is 0.15 in, 3.81 mm stored;
`stock_height - 6mm` is an inch and a half less 6 mm; `stock_height /
target_height` put into a count is 2; `tool_diameter * 0.4` is 0.4 of the tool
in either unit.

**The odd cases**, chosen so that a job in millimetres works out exactly as
before and nothing new is refused: a length put into an angle or a count is
its number in millimetres; an area put into a length is its number in square
millimetres; a bare number divided by a length (`100 / tool_diameter`) is not
taken in the job's unit, since whether it was meant as a length cannot be
told; and lengths of different powers added are added as numbers.

**In millimetres nothing changes.** The job's unit there is 1 millimetre, and
every place the unit enters multiplies or divides by it, which leaves every
number exactly as it was. The tests hold it: the evaluator as it was is kept
beside the tests (`job/expr/reference.rs`), and twenty thousand formulas made
at random from every part of the language, with units, names, text and
functions right and wrong, come to the same number bit for bit or fail with
the same message; every new operation of every strategy, with each kind of
tool, with and without a preset, at two tolerances, has its settings worked
out exactly as the old code did. None of the held jobs keeps a formula; their
programs are held by the golden hashes on Windows and Linux.

**The defaults' formulas in a job in inches** read the same but for one: the
stepover of the finishes that start at a cusp's width rounds it with
`Math.roundto(…; 0.001)`, which in a job in inches is to a thousandth of an
inch, where in millimetres it is to a micron. The rest are unit-free, or say
their units (`15mm`, `2mm`).

**What each setting measures is a table, held complete.** A test reads the
record of the format's keys (`job-defaults/version-N.txt`): every key of a
stock, a model, a setup or an operation that holds a number must be in the
table, and the table may hold nothing else. A setting added later and left
out of it fails the test, so one cannot be forgotten and stay in
millimetres in a job in inches. A second test keeps a formula on each,
in a job in inches, and works it out.

**Faults say whose.** `ExpressionFault` says whether a formula is a
variable's, a model's, a stock's, a setup's or an operation's, and which, and
the setting. A setup is not run while a formula of a model it machines, a
stock it starts from, its own, or an operation of it that runs cannot be
worked out, as an operation's always stopped it.

**Renaming and removing.** `Job::rename_variable` renames a variable and every
place a formula reads it, the name alone and nothing else in the text: not
text in quotes, not a longer name it begins, not a function. A formula that
cannot be read is left as it is. A name that cannot be a variable's, or is one
already, is refused. Removing a variable that formulas read leaves them
faulting and their settings holding the numbers they last came to.

**The format is 2, recorded again.** The new keys, `unit`, `[variables]` and
`expressions` on stocks, models and setups, each mean where a file leaves
them out what files meant without them: millimetres, no variables, no
formulas. By the rules of `job/migrate.rs` that is a setting added whose
default cuts as files did, so the defaults of format 2 are recorded again and
no step is written. A build before this one refuses a file that uses them, as
a key it does not know, as it would any key added to the format.

**The command line** works every formula out when it reads a job
(`camcraft_session::parse_job_file`), as it did an operation's, so a
variable changed by hand in the file takes effect, and a setup whose formula
cannot be worked out is not run.

## Considered

- **A bare number always millimetres.** The simplest, and nothing to choose:
  but an inch user writes every number with `in` after it or gets
  millimetres, the slip a variable is meant to save. The owner chose the
  job's unit.
- **A unit for each formula**, said with it. More to write and to read, and
  the same formula would mean two things in two places of one job.
- **Variables with units of their own.** The unit only says how a bare number
  reads; a variable written `1.5in` is a length already, and one written
  `1.5` takes the job's. Nothing more is needed.
- **A value that is only a length or bare**, with a length times a length a
  length again, as first set out. Then adaptive's default load, a length
  times a length over a length, came out bare and was taken as inches. Keeping
  the power of length works every default out as it reads.
- **Refusing a sum of a length and an area.** No formula in a job in
  millimetres was ever refused for it, and none should start to be.

## Amended 2026-12-03: the app

**The tree's first root is Variables**: each variable with what it comes to
beside it, red with why on hovering where it cannot be worked out; add from
the root's menu, rename or delete from a variable's. **Their panel** is one
table of all of them, edited in place: name, number or formula, what it
comes to (a length in the units the app shows, a bare number plainly) and a
way to delete it. A name is checked as it is typed and applied when its
field is left, through `Job::rename_variable`, so every formula reading it
follows; deleting one that formulas read asks first, naming each reader and
its setting. Each is one undo step, named for the variable.

**Every number field of a stock, a sheet, a model, a setup and an operation
can keep a formula**, one way for all of them: the operation's way, extended.
What is typed into a field and reads a name is kept as the setting's formula
(the field's parser hands it to the row it is drawn in, which knows the
setting: `ui/typed.rs`, `ui/form.rs`); plain arithmetic is still worked
out to a number in the field's unit; a number typed over a formula ends it. A
row of one number keeps its ƒx. A formula of a row of several numbers (X, Y,
Z) shows on a line of its own under the row. A formula's hover lists the
variables first, with what each comes to, and says which unit its bare numbers
are in: the job's, which may differ from the one the app shows. Formula text
is never converted. A test draws every panel of a stock, a model, a setup and
every strategy's operation and holds that no number field is drawn outside a
row that names its setting, and none in one that cannot keep a formula for
it, but the places in a list of things below.

**Faults are shown wherever they arise**: on the variable's row, on the model,
stock, setup or operation in the tree, on the field, and as the reason a setup
will not generate (`Job::setup_expression_faults`).

**The job's unit** is a row of the job's panel. A new job takes the unit the
app shows; a job opened keeps its own; a change is an edit like any other, the
log saying how many bare numbers now mean the new unit.

**What the app compares with** works out as one of the job's: a fresh
operation's defaults through `Job::work_out_operation`, and the undo history
leaves out every setting a formula worked out, a stock's, a model's and a
setup's as an operation's.

## What is not solved

- **A part of a sheet and a surface group** are places in a list, which move
  when one before them goes: their numbers keep no formulas, since the formula
  would follow the place, not the part.
- **In a row of several numbers** a formula is started by typing it into the
  field; only a row of one number has an ƒx.
- **Renaming a variable** changes formula text, which a setup's run and an NC
  program's fingerprint are both made from, so the setups whose formulas read
  it go out of date and their NC programs amber, though every number is as it
  was. Leaving formulas out of both would need the fingerprint's `WHAT`
  changed, which the owner has not been asked.
- **The cusp's rounding** to a thousandth of an inch in a job in inches, above.
- **Variables are listed by name** in the file, not in the order they were
  made.
- **A bare number over a length** is not read in the job's unit.
- **A formula reads a variable that cannot be worked out** in a branch it does
  not take, `a ? x : 1`, and is a fault all the same.
- **Tools, machines, materials and the tolerance** keep no formulas.
