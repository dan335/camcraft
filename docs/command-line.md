# The command line for programs: results as JSON, and pictures

[docs/jobs.md](jobs.md#the-command-line) says what each command does and
prints for people. This page is for a program, a script or an agent that
drives camcraft: what `--json` writes, key by key, and how `camcraft picture`
draws a setup with no window and no graphics card
([decision 0082](decisions/0082-results-as-data-and-pictures-without-a-window.md)).

The command line reads no tool library, no machine library and none of the
app's settings: a job file holds every tool and machine it uses, and the
same file gives the same programs on any computer. The app finds the
libraries in its [shared folder](app.md#shared-folder) where one is chosen,
otherwise in this computer's app-data folder, and `CAMCRAFT_TOOL_LIBRARY` and
`CAMCRAFT_MACHINE_LIBRARY`, where set, say where each file is instead; only
the app reads them.

## Results as JSON

```sh
camcraft job examples/rail-jig.camcraft --json > rail-jig.json
camcraft job examples/rail-jig.camcraft --json --chips   # with what each tool met
camcraft job job.camcraft --json --out nc                # and what was written
camcraft post part.step --units mm -o part.nc --json
camcraft compare job.camcraft face=face.nc --json
```

With `--json`, standard output holds one JSON document and nothing else.
What the command logs for people goes to standard error as without it, and
the exit status is the same:

- `0`: clean.
- `2`: the run said something worth reading, a setup's `warnings` (below:
  an operation's or a model's, such as a hole the tool is not the size of),
  or programs were written with `--force` that failed a check. A check's
  finding at `warning` level does not count: a run whose only findings are
  warnings and notes ends `0`.
- `1`: a check failed or something stopped the command.

`compare` ends `0` or `1`, never `2`: `1` where the setup it ran did not
pass its checks, its comparisons printed or written all the same.

A usage error, a flag mistyped, missing or given without the flag it needs,
also ends `2`, as the argument parser ends it, and no document is written.
`picture`, which has no `--json`, ends `0` once it has drawn, whatever the
checks found: it is how a failed run is looked at.

An error that stops a command (a job that does not read, a model not
found, a refusal to write) is a document too, with the sentence the log says,
`passed` false and whatever ran before it. What can be checked before the
run is: a name the job does not have, a folder to write into that is not
there, a picture too low to draw in.

Every length is in millimetres, every time in seconds and every volume in
cubic millimetres, whatever unit the job is written in (only what a finding
or a warning says, in sentences, is in the job's unit), and a key's name says
its unit where it has one (`_mm`, `_s`, `_mm3`). Figures are not rounded:
each is as the run worked it out, to the last digit a 64-bit float holds, so
`238.99999999999991` stands where a person would write 239. Points are
`{"x", "y", "z"}` in the setup's frame, from its work zero, as its programs
are. No key is ever left out: a figure a run does not have is `null`, and a list with nothing in
it is empty. Two computers give the same document for the same job but
for the paths, `threads`, `timings` and the run's `notes`, which are for people, and,
between Windows and Linux, a figure's last digits where the run itself
differs, as its programs can.

A file of the job's own is named from the job file's folder, with `/` between
folders on every system; one outside it (`--out` elsewhere), as the command
was given it. No other path of the computer it ran on is in it.

### The document

| Key | What it is |
|-----|------------|
| `format` | The document's own format: `1`. Raised when a key changes meaning or is taken away; a key added is said in the changelog. |
| `camcraft` | The build of camcraft that wrote it, as its programs' headers name it: its version and the commit it was built from (`0.18.0+a1b2c3d`), with `.dirty` after where tracked files differed from that commit, or the version alone where it was built with no git repository; `0.18.0+dev` for a build that is not a release build. |
| `command` | `job`, `post` or `compare`. |
| `file` | The job file, or for `post` the model, as it was given. |
| `passed` | Whether nothing stopped the command and every setup asked for passed its checks. A program written with `--force` that failed one did not. |
| `error` | What stopped the command, in the sentence the log says; `null` where nothing did. |
| `models` | Each model the command loaded, with what it measures (below). Added in 0.24.0. |
| `setups` | Each setup run, once for each machine it was generated for, in the order they ran (below). |
| `programs` | Each NC program the command kept to (below). `post` gives one, named `post`. |
| `compared` | Each comparison `compare` made (below); empty for the others. |
| `resumed` | The program `job --from-operation` wrote, resuming a setup partway (below); `null` where none was asked for, or none was written. Added in 0.26.0. |

### A model: `models[]`

These are a model's measures for choosing a tool. Each model is measured as
it lies in the job, turned and scaled as the job says, before any layout
places it, and seen from above. The log gives the same measures as lines a
person reads, in the job's unit. [jobs.md](jobs.md#what-a-model-measures)
explains each one, and [decision 0100](decisions/0100-a-models-measures.md)
says how they are found. Points here are in the model's own frame, not a
setup's.

| Key | What it is |
|-----|------------|
| `model` | Its name in the job. For `post`, it is `model`. |
| `measures` | What it measures, below. It is `null` for a model with nothing to measure. |
| `measures.exact` | Whether every corner and hole was read from an exact face, as a STEP file has. It is `false` where any was estimated from triangles, as an STL file has. |
| `measures.wall_corners` | Corners between two walls. `smallest_radius_mm` is the tightest rounded one's radius, and `smallest_at` is a point on it. `smallest_count` is how many have that radius, and `round` how many are rounded. `sharp` is how many are sharp, and `sharp_at` a point on one. Each figure is `null` where there is none. Only corners a tool from above can reach are counted. |
| `measures.foot_corners` | Corners where a wall meets the floor, with the same keys. |
| `measures.hollows` | Hollow curves that are no corner, such as a bowl's side. `smallest_radius_mm` is the tightest one's radius, `smallest_at` a point on it, and `count` how many there are. |
| `measures.holes` | Round bores that go all the way round. `smallest_diameter_mm` is the smallest one's diameter, `smallest_at` the middle of its top, and `smallest_through` whether it goes through the model. `count` is how many holes there are, and `through` how many go through. A hole that stops short is a pocket too. |
| `measures.pockets` | Pockets, where water poured from above would stand. `deepest_mm` is the deepest one's depth, from the lowest point of its rim down to its bottom. `width_mm` is the widest circle that fits in its deeper half, and `deepest_at` is its bottom. `count` is how many pockets there are. `pitch_mm` is the grid they were found on: 0.25, or coarser for a very large model. |
| `measures.below_top_mm` | How far the lowest point seen from above is below the top, open sides and all. |

### A setup's run: `setups[]`

| Key | What it is |
|-----|------------|
| `setup` | Its name. |
| `machine` | The machine it was generated for, by name; `null` for none. |
| `asked` | Whether it was asked for, rather than run only because a setup asked for starts from what it leaves. Only those asked for are written. |
| `passed` | Whether it may be posted: it ran to the end, its stock verified and no check failed. |
| `started_from` | The setups whose leftover stock it started from, in the order they ran. |
| `stock` | The box round all its stock as it stands when the setup starts, `{"min", "max"}`, in its frame: for a setup that starts from another, round what that one left ([decision 0108](decisions/0108-the-stock-as-it-stands.md)). |
| `verified` | How its finished stock compares with the part: `columns` compared, `gouged` (below the part by more than `budget_mm`), `deepest_gouge_mm`, `budget_mm`, `leftover` (columns with stock well above the part, CC206), `tallest_leftover_mm`. |
| `time` | Its operations' times added up: `asked_s`, `machine_s` (see `operations[].time`). |
| `counts` | How many findings of each level: `fail`, `warning`, `note`, `pass`. |
| `checks` | Every finding (below), the setup's own first, then each operation's in order, each group's failures first. |
| `warnings` | What the run said is worth a person's attention, as the log says it. |
| `notes` | What the run said happened, line by line, as the log says it: for people, not for a program to read. |
| `threads` | How many threads the run worked on: the one figure of the computer, not the job. |
| `timings` | Where the run's time went, stage by stage (below). Of the computer, not the job, like `threads`. Added in 0.26.0. |
| `operations` | Each operation, in the order cut (below): as listed, or tool by tool where the setup groups them by tool and that moves any (`group_by_tool`, [decision 0122](decisions/0122-group-operations-by-tool.md)), as its check CC262 then says. |

### Where the time went: `setups[].timings`

A run times its stages as it goes and changes nothing it makes by it
([decision 0126](decisions/0126-a-run-times-its-stages.md)). The log says
the same, a line for the run and one for each operation with its four
largest stages.

| Key | What it is |
|-----|------------|
| `run` | The run's own stages (below), in the order first started: `prepare` (laying the setup out), `stock` (the stock built or carried in), `group by tool` (where the setup asks), `part` (the part's faces put in groups, where an operation machines or avoids picked faces), `start` (the part as the simulator sees it, and what holds it), `verify` with `verify/meant`, `verify/openings`, `verify/opened`, `verify/part`, `verify/columns` and `verify/leftover`, and `read off`, with `read off/chips and timing`, `read off/scorecard`, `read off/checks` and within it the checks that take longest, metered (`read off/checks/CC112` and its like). |
| `operations` | Each operation, in the order cut, as `operations` are: `index` and `name` as its report's, and its `stages` (below): none for one neither worked out nor cut. |

Each operation's own stages are `plan` (working out its passes) with
`plan/pick`, `plan/passes` (its strategy), `plan/fixtures`, `plan/trim`,
`plan/order`, `plan/tabs`, `plan/smooth` and `plan/corners`; `wait` (how
long the run waited for passes worked out at once with the operations before
it, which overlaps `plan`); `keep` (an operation kept from an earlier run);
`cut` (linked over the stock and cut into it) with `cut/hold clear`,
`cut/grain`, `cut/link and cut` and `cut/pack` (the stock after it, kept),
the last two missing where they were kept from an earlier run; `holding` and
`stood`. Its strategy's own stages are within `plan/passes`:
Adaptive, 3D Spiral, Scallop, Parallel, Pocket Clearing and Contour name
theirs, and the decision lists them.

| Key | What it is |
|-----|------------|
| `stage` | Its name, its parts joined by `/`: `plan/passes/solve` is within `plan/passes`, within `plan`. |
| `wall_s` | Its wall time, in seconds, over every time it was started: `null` for a stage only metered, whose calls ran inside another on any thread. |
| `count` | How many times it was started. |
| `thread_s` | Where its work was timed piece by piece on several threads, or call by call, the time those pieces took summed over every thread, in seconds: `thread_s` over `wall_s` is how many threads it kept busy on the average. `null` where none were timed. |
| `pieces` | How many pieces or calls were timed. |

### A check's finding: `setups[].checks[]`

| Key | What it is |
|-----|------------|
| `code` | Its code, `CC101` and so on ([the checks](jobs.md#checks)). |
| `level` | `fail` (the program must not be run), `warning` (look before deciding), `note` (for information) or `pass` (a failure checked for and not found). |
| `message` | What was found: what is wrong and where, in whole sentences. Its lengths, places and feeds are in the job's unit, as a person reads them: in millimetres to three places (`X12.000 Y40.000 Z-3.000`, mm/min, m/min), or in inches to four (`X0.4724 Y1.5748 Z-0.1181`, in/min, ft/min). |
| `detail` | More about it, in whole sentences: its numbers, and what to do about it, in the job's unit as `message` is; `null` where there is nothing more. |
| `line` | The line the log prints for it. |
| `operation` | The operation it is about, by name; `null` for the setup as a whole. |
| `operation_index` | That operation's place in the setup, from 0. |
| `at_move` | The move it is at, by its place in the operation's path, from 0; `null` where it is at none. |
| `at` | Where that move ends. |

### An operation: `setups[].operations[]`

| Key | What it is |
|-----|------------|
| `index` | Its place in the setup, from 0. |
| `name` | Its name. |
| `strategy` | Its strategy, as the job file names it. |
| `made` | How its paths came to be: `generated` (worked out in this run), `replanned` (its strategy's own paths handed back as kept for what they are made from, its feeds written and its passes worked out again from them, and linked: as after a changed feed), `relinked` (its passes handed back as kept, or kept from the last run, and linked again), `kept` (kept from the last run as it was), `skipped` or `disabled` (turned off). |
| `tool` | `name` in the job's tools, `kind`, `diameter_mm`, `number` (the one its programs write on the setup's machine; 0 where it names no tool the job has), `number_from` (where that came from: `typed` for this job, `table`, the machine's tool table, `given` to the tool before and kept in the job file, or `worked-out` now; [jobs.md](jobs.md#tool-numbers-on-each-machine)), `rpm` (the speed its run uses; 0 for an operation left out of the run that names no tool), `comment` (what its programs call it: its description, or its name in the job where it has none). |
| `passes` | Cutting passes. |
| `moves` | Moves in its path. |
| `fed_mm`, `rapid_mm` | How far it feeds, and goes at rapid. |
| `lifts` | How many times it lifts out: each run of retracts. |
| `entries` | How it goes down: `helix`, `ramp` and `straight`, each run of ramps and plunges; where the run read what its tool met, only those that meet the stock. |
| `lowest_z_mm` | The lowest its tool's tip goes. |
| `clearance_z_mm` | Where it arrives and leaves. |
| `time` | `asked_s`: at the feeds the program asks for, each rapid at the most the machine's axes go where the job says how its machine moves, else at 5000 mm/min. `machine_s`: on the machine, getting going and slowing down, from where its path starts ([decision 0053](decisions/0053-how-a-machine-moves.md)); `null` where the job does not say how the machine moves. Both count a drilling's pause at the bottom of each hole. |
| `removed_mm3` | How much stock it removed. |
| `rapid_contacts`, `deepest_rapid_contact_mm` | Rapid moves through the stock (CC106), and the deepest. |
| `steep_cut_descents`, `deepest_cut_descent_mm` | Descents at cutting feed steeper than a plunge, and the deepest. |
| `links` | What linking did: `stayed_down`, `ramps`, `helixes`, `leads_off_the_part`, `leads_without_room`. |
| `warnings` | What the run said of it worth a person's attention. |
| `load` | What its tool met along its path (below); `null` where the run did not read it: give `--chips`. |

### What the tool met: `operations[].load`

What the app's analysis and the checks CC238 to CC246 read
([decision 0057](decisions/0057-the-analyze-tab.md),
[0058](decisions/0058-does-the-path-make-sense.md)).

| Key | What it is |
|-----|------------|
| `in_material_s`, `in_air_s` | How long it is cutting, and how long in air, by the same clock as `time` (the machine's where it says how it moves). |
| `deepest_mm` | How far above the tip the stock it met reached, at most; `null` where it met none. |
| `full_width_mm`, `full_width_deepest_mm` | How far it cut across its whole width, and how deep the stock stood there at most. |
| `chips` | The chip each tooth takes ([decision 0054](decisions/0054-the-chip-a-tooth-takes.md)): `material` and whether it was `assumed`; a steel's `grade` and whether it was `grade_assumed`, and in a metal what the `tool` is made of and whether it was `tool_assumed` (each `null` and `false` in wood, a board or a plastic, [decision 0083](decisions/0083-metals.md)); the window `diameter_mm`, `least_mm` and `most_mm`, `at_machine_speeds`, `seconds` and `length_mm` each `{below, inside, above}` the window, `largest_mm` and `largest_at`; and `power`, below. `null` where it could not be worked out. |
| `chips.power` | In a metal, what it asks of the spindle and the tool ([decision 0083](decisions/0083-metals.md), [jobs.md](jobs.md#what-cutting-a-metal-asks)): the metal's `kc1` (N/mm²) and `mc`; `worked_s`, the cutting time its power is worked out for, and `not_worked_s`, cutting with its end alone not going straight down; `most_kw` and `most_at`, `typical_kw` (half the time asks this or less), `most_torque_nm`; where the machine says its power and a speed to rate it at (`rated_rpm` or `max_rpm`), `spindle_torque_nm` at its speed, the most as its `torque_share` (1 is all of it) and `over_spindle_s` asking more (CC251), else each `null`; `most_bend_mm` and `most_bend_at` at the tool's tip, `bend_limit_mm` it is held to and `over_bend_s` past it (CC252); `over_spindle_s` and `over_bend_s` are 0 where the most does not pass the limit; `stickout_mm` taken and whether `stickout_assumed`. `null` in wood, a board or a plastic, or where the tool does not say its flutes. |
| `no_chips` | Why there are no chips, in words; `null` where there are. |
| `grain` | How a finishing operation meets the stock's grain where it makes a surface ([decision 0097](decisions/0097-cut-by-the-grain.md)), in millimetres of its path: `in_material_mm`, of it `with_mm`, `neutral_mm` and `against_mm`, and of against `against_conventional_mm`, `against_climbing_mm` and `against_across_mm` (going up or down a slope, or down). `null` for an operation that clears stock (its walls are cut again), and where the stock gives no grain level in the setup. A note: nothing in it fails a job. Where *Use grain direction* (`passes.use_grain`) fed it slower against the grain, `eased`, else `null`: `against_mm`, how far its passes cut against the grain, as read before they were linked (the leads and links linking adds are not eased, so it can be a little less than the figure above), of it `eased_mm` cut slower and `held_by_floor_mm` held faster than the percentage asked so that the chip is no thinner than an edge cuts; `floor_known`, `false` where the tool's flutes or the spindle's speed are not given and the percentage alone set every feed; `mean` and `worst`, the feeds along the against length as a mean over it and on the stretch weighed most against the grain, each `asked_mm_min`, `share_mm_min` (by the percentage alone) and `eased_mm_min` (as cut), with `worst_at`; `slowest_mm_min` and `slowest_at`, the slowest feed any of it is cut at and where; and `longer_s`, how much longer it takes at the feeds asked (the machine's predicted time, `time`, already has it). Where *Use grain direction* ordered a contour's, a 2D profile's or a 2D chamfer's passes round walls, `walls`, else `null`: `passes`, the closed passes at the walls read, each started on the side most along the grain, a pass at each level counted at it; `corners`, their outside corners; `weak_corners`, of those where the edge would run out of end grain onto long grain; `cut_first`, the corners cut on their own before their pass went round (none where the pass is cut conventional, which comes to them in that order); and `no_room`, weak corners with no room to be cut so, cut as their pass went round. Where *Use grain direction* turned a finish that cuts both ways so that it climbs against the grain ([decision 0107](decisions/0107-a-finish-cut-both-ways-climbs-against-the-grain.md)), `ways`, else `null` (the switch off, the finish set to one way, or a flat finish, a 3D spiral or a grain finish): `conventional_mm`, how far its passes cut conventional against the grain as laid, read before they were linked; `left_mm`, how much of that is still cut so (conventional either way, a ramp onto a ring, or a pass down a wall, none of which is turned); `rings_turned` and `passes_turned`, closed passes cut the other way round and open ones cut from their other end; `stretches` and `stretches_mm`, stretches cut backwards on their own and how long they are; `links_added`, the links that added, each over the stock; and `air_added_mm`, how much further the tool goes between cuts seen from above, an estimate made before linking. |
| `sense` | Whether its path makes sense, measure by measure: `entries` into the stock down a helix or ramp, of them `starved` (CC241); `air`, for each kind of fed move (`cut`, `lead`, `link`, `ramp`, `helix`, `plunge`, `retract`) `{seconds, mm}` through air; `above_s` and `highest_above_mm` fed down before meeting the stock (CC242); `lifts`, of them `needless_lifts` that could have stayed down, taking `needless_s` (CC243); `sides_s` `{climb, conventional, both}`, read as `sides_read` says: `"surface"`, a finish's, at the surface it makes where its cutter's shaped end makes it and by the side that cuts where only its upright side does, or `"cut"`, from where what the tool takes lies, as an operation's that clears is and a finish's whose tool the job does not have; `passes` that cut, of them those `held` to the way it is asked to cut (none where it is asked no one way, and not a pass laid whichever way the one before left the tool, as lines back and forth are), and of those `against` it, more than half of what they cut the other way (CC244), read the same way; `turns` back while cutting by the kind of the move after, and the `sharpest_turn_deg`; `slowing_s` slowing while cutting, on the machine; a finish's `deeper_than_half` and `deeper_than_bit` `{seconds, mm}` and `deepest_finish_mm` (CC245); `in_material_s`, of it `entry_feed_s` at the ramp or plunge feed (CC246). |

### An NC program: `programs[]`

| Key | What it is |
|-----|------------|
| `name` | Its name. |
| `post` | The post it is written with: a built-in profile's name or a profile file's path, as its machine gives it, or as `--profile` gave it in its place. |
| `machine` | The machine it is for, which an NC program always names ([decision 0081](decisions/0081-the-post-is-the-machines.md)); `null` for `post`'s. |
| `setups` | The setups it writes, of those run. |
| `written` | Whether its files were written. |
| `reason` | Why not, in words; `null` where they were. A setup of several tools asked of one file for a post whose control has no tool change, as `cutcontrol`'s, is one: nothing is written, and the reason says to write one file for each tool or each operation. |
| `files` | Each file written, one for each setup, each operation or each tool's run of operations as the NC program's `files` says ([NC programs](jobs.md#nc-programs)): `path`, `setup`, `operations`, the operations it holds in the order cut, the `profile` rendered with, its `lines` and `motion_blocks`. |
| `removed` | Each file an earlier posting of it wrote that this one did not, removed, by its path as `files` gives one ([A posting removes its own programs it no longer writes](jobs.md#one-program-per-setup-per-operation-or-per-tool)); empty where none was, or nothing was written. Added after 0.19.1. |
| `standing` | Where it stands once the command is done ([Whose a file is](jobs.md#whose-a-file-is)): `"not-posted"`, no setup it writes has been posted by it; `"current"`, every setup is as it was posted and each file the job recorded writing is still as written; `"out-of-date"`, a setup has changed since, or was not posted; `"not-as-posted"`, the job is as posted but a file it wrote is not (see `not_as_posted`): what is in its folder is not this job's program; `"not-known"`, a file it is made from could not be read. `null` for `post`'s, which is no job's. Added after 0.24.0. |
| `not_as_posted` | Each file the job records it writing that is not as it wrote it: its `path`, as `files` gives one, and its `state`, `"missing"`, `"changed"` (it holds something else: another job's program, this job's from changes that were not saved, or the file edited) or `"unreadable"`. Empty where each is as written, or none is recorded, as for a job posted by 0.24.0 or earlier. Added after 0.24.0. |

### A program that resumes a setup: `resumed`

`camcraft job job.camcraft --post --setup top --from-operation 2
--from-move 418` writes one program that starts the setup partway, in place
of the NC programs ([decision 0124](decisions/0124-resuming-a-program.md)).
`--from-operation` takes the operation's name, or its number in the setup
from 1, as listed in the job file. `--from-move` is a move of its path, counted from 0 as the app's
Program tab and its playhead count them, where 0 is the move to the
operation's start; without it the program starts at the operation's start.
Inside a hole, a plunge, a ramp or a helix, it starts where that began. It
needs `--post` (into the NC program's folder) or `--out` (into that
folder), and one setup named with `--setup`. `--output` names the NC
program to resume where more than one writes the setup; without it, the
first that writes it on the machine of its run. A setup that did not pass
its checks is refused unless `--force` is given, as posting refuses it. The
file is named for where it starts, `top-from-02-418.nc`; nothing is
recorded in the job file and no other program is written. A file of that
name there that camcraft did not write stops it, with `--post` or `--out`
alike, unless `--replace` is given.

| Key | What it is |
|-----|------------|
| `setup` | The setup. |
| `output` | The NC program whose program it resumes; `null` where none writes the setup on the machine of its run, and it resumes the one program the default post writes. |
| `operation` | The operation it starts in, by name. |
| `operation_number` | Its place in the order its setup cuts, from 1: its place in the setup, but where the setup groups its operations by tool (`group_by_tool`, [decision 0122](decisions/0122-group-operations-by-tool.md)). |
| `asked_move` | The move it was asked to start at. |
| `from_move` | The move it starts at: `asked_move`, or an earlier one where that was inside a hole, a plunge, a ramp or a helix. |
| `path` | The file written, as `files` gives one. |
| `resumes` | The file it resumes, as posting names it. |
| `then` | The files to run after it, as posting names them, where the NC program writes the setup in more than one file; empty where it writes one. |
| `lines` | How many lines it has. |

### A comparison: `compared[]`

`setup`, `operation`, `tolerance_mm`; `camcraft` and `other`, each a
program's figures as read back (`moves`, `arcs`, `fed_mm`, `rapid_mm`,
`feeding_s`, `plunges`, `lifts`, `lowest_z_mm`) and what it leaves
(`removed_mm3`, `left_on_part_mm3`, `gouged`, `deepest_gouge_mm`,
`rapid_contacts`); and how the stock left differs: `pitch_mm`, `columns_cut`,
of them `alike`, `camcraft_lower` and `other_lower` with the most of each
(`camcraft_lower_most_mm`, `other_lower_most_mm`), `difference_mm` at the
50th, 95th and 99th percentiles and the most, and the `map` the table prints.

### An example

`camcraft job examples/rail-jig.camcraft --json --chips` wrote this, on
Windows, on twelve threads. `camcraft` names the build that made it:
`0.17.0+6ae0624`, version 0.17.0 built from that commit, with no changes
beside it (a build made before 0.18.0, the first release with `--json`); a
build of yours names your own. Its tools do not say how many
flutes they have, so each `chips` is `null` and `no_chips` says why; its NC
program's machine, `router`, does not say how it moves, so the machine's
times are `null` too; and nothing
was written for want of `--post` or `--out`. Its figures are not rounded.
That build wrote no `models` key, no `grain` in an operation's `load` and
no `timings`. They are shown here as a later build writes them for the same
job, the timings as that build took them on one computer. Its
stock does not say which way a grain runs, so each `grain` is `null`. Each
check's `message`, `detail` and `line`, and the run's `warnings`, are shown
as a later build writes them, in whole sentences, with that build's counts
in them.

<details>
<summary>The whole document, 794 lines</summary>

```json
{
  "format": 1,
  "camcraft": "0.17.0+6ae0624",
  "command": "job",
  "file": "examples/rail-jig.camcraft",
  "passed": true,
  "error": null,
  "models": [
    {
      "model": "sled_base",
      "measures": {
        "exact": true,
        "wall_corners": {
          "smallest_radius_mm": 2.5399999999998704,
          "smallest_at": {
            "x": 153.2629878454787,
            "y": 172.56239239769602,
            "z": 12.361333333333333
          },
          "smallest_count": 44,
          "round": 44,
          "sharp": 1,
          "sharp_at": {
            "x": 235.4759999999999,
            "y": 201.60000000000002,
            "z": 42.41799999999999
          }
        },
        "foot_corners": {
          "smallest_radius_mm": 1.27,
          "smallest_at": {
            "x": 14.66649615637808,
            "y": 130.2862311998701,
            "z": 19.054076931417537
          },
          "smallest_count": 2,
          "round": 2,
          "sharp": 2,
          "sharp_at": {
            "x": 37.592,
            "y": 202.10800000000003,
            "z": 20.066
          }
        },
        "hollows": {
          "smallest_radius_mm": null,
          "smallest_at": null,
          "count": 0
        },
        "holes": {
          "smallest_diameter_mm": 3.174999999999954,
          "smallest_at": {
            "x": 205.07219999999992,
            "y": 114.78280000000004,
            "z": 41.91
          },
          "smallest_through": true,
          "count": 12,
          "through": 12
        },
        "pockets": {
          "deepest_mm": null,
          "width_mm": null,
          "deepest_at": null,
          "count": 0,
          "pitch_mm": 0.25
        },
        "below_top_mm": 58.166
      }
    }
  ],
  "setups": [
    {
      "setup": "top",
      "machine": "router",
      "asked": true,
      "passed": true,
      "started_from": [],
      "stock": {
        "min": {
          "x": -2.0,
          "y": -2.0,
          "z": 0.0
        },
        "max": {
          "x": 238.99999999999991,
          "y": 229.00000000000003,
          "z": 79.19999999999999
        }
      },
      "verified": {
        "columns": 920788,
        "gouged": 0,
        "deepest_gouge_mm": 0.0,
        "budget_mm": 0.2168397434665973,
        "leftover": 10242,
        "tallest_leftover_mm": 46.61954307556152
      },
      "time": {
        "asked_s": 16990.147241059607,
        "machine_s": null
      },
      "counts": {
        "fail": 0,
        "warning": 0,
        "note": 11,
        "pass": 17
      },
      "checks": [
        {
          "code": "CC206",
          "level": "note",
          "message": "Stock is left more than 1 mm above the part in 6 places, 285.1 mm² in all and up to 46.62 mm high.",
          "detail": "77.6 mm² from X159.167 Y0.002 to X161.503 Y226.904, up to 24.17 mm high; 73.0 mm² from X0.002 Y200.043 to X39.543 Y226.904, up to 24.35 mm high; 61.0 mm² from X209.052 Y10.179 to X226.737 Y27.864, up to 23.76 mm high; 60.8 mm² from X2.505 Y113.286 to X20.357 Y130.971, up to 46.62 mm high; and 2 smaller. No tool reached there, as a round tool cannot reach into a square inside corner, or an operation was set to leave it.",
          "line": "CC206 setup top: Stock is left more than 1 mm above the part in 6 places, 285.1 mm² in all and up to 46.62 mm high. (77.6 mm² from X159.167 Y0.002 to X161.503 Y226.904, up to 24.17 mm high; 73.0 mm² from X0.002 Y200.043 to X39.543 Y226.904, up to 24.35 mm high; 61.0 mm² from X209.052 Y10.179 to X226.737 Y27.864, up to 23.76 mm high; 60.8 mm² from X2.505 Y113.286 to X20.357 Y130.971, up to 46.62 mm high; and 2 smaller. No tool reached there, as a round tool cannot reach into a square inside corner, or an operation was set to leave it.)",
          "operation": null,
          "operation_index": null,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC107",
          "level": "pass",
          "message": "Nothing cuts into the model.",
          "detail": "The simulated stock was compared with the model at 920,788 points, to within 0.217 mm.",
          "line": "CC107 setup top: Nothing cuts into the model. (The simulated stock was compared with the model at 920,788 points, to within 0.217 mm.)",
          "operation": null,
          "operation_index": null,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC216",
          "level": "note",
          "message": "The tool's shank was checked with a guessed flute length, stickout and shank diameter.",
          "detail": "For a surer check, enter the real sizes in the tool library.",
          "line": "CC216 1. rough: The tool's shank was checked with a guessed flute length, stickout and shank diameter. (For a surer check, enter the real sizes in the tool library.)",
          "operation": "rough",
          "operation_index": 0,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC217",
          "level": "note",
          "message": "Only the tool's shank was checked against the stock, not what holds it.",
          "detail": "To check that too, give the tool a holder in the tool library, or give the machine a spindle nose.",
          "line": "CC217 1. rough: Only the tool's shank was checked against the stock, not what holds it. (To check that too, give the tool a holder in the tool library, or give the machine a spindle nose.)",
          "operation": "rough",
          "operation_index": 0,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC241",
          "level": "note",
          "message": "150 of the 307 helix or ramp entries go down where most of the stock is already cut away. The emptiest took 0 mm³ of the 22 mm³ the tool's own body would, 0.8 mm down, at X168.053 Y65.835 Z44.642.",
          "detail": "An entry is there to open room for the tool. One that finds less stock than the tool itself takes time and opens nothing.",
          "line": "CC241 1. rough: 150 of the 307 helix or ramp entries go down where most of the stock is already cut away. The emptiest took 0 mm³ of the 22 mm³ the tool's own body would, 0.8 mm down, at X168.053 Y65.835 Z44.642. (An entry is there to open room for the tool. One that finds less stock than the tool itself takes time and opens nothing.)",
          "operation": "rough",
          "operation_index": 0,
          "at_move": 235932,
          "at": {
            "x": 168.053157983055,
            "y": 65.83543385525516,
            "z": 44.64200061035156
          }
        },
        {
          "code": "CC242",
          "level": "note",
          "message": "109 of the 307 helix or ramp entries feed down more than the 2.00 mm safe distance before reaching the stock, which takes 5:42 in all. The highest starts 2.38 mm above it, at X240.506 Y220.584 Z20.575.",
          "detail": "The safe distance is how far above the stock the tool stops moving at rapid speed and starts to feed. Feeding through the air above that takes time.",
          "line": "CC242 1. rough: 109 of the 307 helix or ramp entries feed down more than the 2.00 mm safe distance before reaching the stock, which takes 5:42 in all. The highest starts 2.38 mm above it, at X240.506 Y220.584 Z20.575. (The safe distance is how far above the stock the tool stops moving at rapid speed and starts to feed. Feeding through the air above that takes time.)",
          "operation": "rough",
          "operation_index": 0,
          "at_move": 306270,
          "at": {
            "x": 240.50576231690593,
            "y": 220.58408622877707,
            "z": 20.57500066757202
          }
        },
        {
          "code": "CC243",
          "level": "note",
          "message": "107 of the 320 lifts could have stayed down, as nothing in the stock was in the way. Going up, across and down again takes 8:45 for them. The first leaves at X230.552 Y16.332 Z76.200.",
          "detail": "This is checked against the simulated stock as it stood when the tool left. Each lift rose more than the 2.00 mm safe distance above a straight line across, at the higher of where it left the stock and where it came back.",
          "line": "CC243 1. rough: 107 of the 320 lifts could have stayed down, as nothing in the stock was in the way. Going up, across and down again takes 8:45 for them. The first leaves at X230.552 Y16.332 Z76.200. (This is checked against the simulated stock as it stood when the tool left. Each lift rose more than the 2.00 mm safe distance above a straight line across, at the higher of where it left the stock and where it came back.)",
          "operation": "rough",
          "operation_index": 0,
          "at_move": 15702,
          "at": {
            "x": 230.5522,
            "y": 16.3317,
            "z": 76.19999999999999
          }
        },
        {
          "code": "CC244",
          "level": "note",
          "message": "1 of the 1476 passes does more than half its cutting by conventional milling, though climb milling was asked. The worst, 67%, starts at X239.475 Y229.475 Z73.200.",
          "detail": "With the spindle turning clockwise, climbing has the stock on the tool's right as it goes.",
          "line": "CC244 1. rough: 1 of the 1476 passes does more than half its cutting by conventional milling, though climb milling was asked. The worst, 67%, starts at X239.475 Y229.475 Z73.200. (With the spindle turning clockwise, climbing has the stock on the tool's right as it goes.)",
          "operation": "rough",
          "operation_index": 0,
          "at_move": 45315,
          "at": {
            "x": 239.475,
            "y": 229.475,
            "z": 73.19999999999999
          }
        },
        {
          "code": "CC101",
          "level": "pass",
          "message": "Every move between cuts is planned.",
          "detail": null,
          "line": "CC101 1. rough: Every move between cuts is planned.",
          "operation": "rough",
          "operation_index": 0,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC102",
          "level": "pass",
          "message": "No rapid move goes through the model.",
          "detail": "The ⌀6.00 mm tool was checked every 1.10 mm along each rapid move.",
          "line": "CC102 1. rough: No rapid move goes through the model. (The ⌀6.00 mm tool was checked every 1.10 mm along each rapid move.)",
          "operation": "rough",
          "operation_index": 0,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC103",
          "level": "pass",
          "message": "Every plunge goes straight down and every lift straight up.",
          "detail": null,
          "line": "CC103 1. rough: Every plunge goes straight down and every lift straight up.",
          "operation": "rough",
          "operation_index": 0,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC104",
          "level": "pass",
          "message": "Every cutting move has a feed rate, and no rapid move has one.",
          "detail": null,
          "line": "CC104 1. rough: Every cutting move has a feed rate, and no rapid move has one.",
          "operation": "rough",
          "operation_index": 0,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC105",
          "level": "pass",
          "message": "No cutting move plunges deeper than 0.50 mm at once.",
          "detail": null,
          "line": "CC105 1. rough: No cutting move plunges deeper than 0.50 mm at once.",
          "operation": "rough",
          "operation_index": 0,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC106",
          "level": "pass",
          "message": "No rapid move touches the stock.",
          "detail": "The program starts and ends at Z87.200 or higher, above the top of the stock at Z79.200.",
          "line": "CC106 1. rough: No rapid move touches the stock. (The program starts and ends at Z87.200 or higher, above the top of the stock at Z79.200.)",
          "operation": "rough",
          "operation_index": 0,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC108",
          "level": "pass",
          "message": "The tool's shank stays clear of the stock.",
          "detail": null,
          "line": "CC108 1. rough: The tool's shank stays clear of the stock.",
          "operation": "rough",
          "operation_index": 0,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC112",
          "level": "pass",
          "message": "The tool stays out of the model.",
          "detail": "The ⌀6.00 mm tool was checked along each move, to within 0.050 mm.",
          "line": "CC112 1. rough: The tool stays out of the model. (The ⌀6.00 mm tool was checked along each move, to within 0.050 mm.)",
          "operation": "rough",
          "operation_index": 0,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC216",
          "level": "note",
          "message": "The tool's shank was checked with a guessed flute length, stickout and shank diameter.",
          "detail": "For a surer check, enter the real sizes in the tool library.",
          "line": "CC216 2. finish: The tool's shank was checked with a guessed flute length, stickout and shank diameter. (For a surer check, enter the real sizes in the tool library.)",
          "operation": "finish",
          "operation_index": 1,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC217",
          "level": "note",
          "message": "Only the tool's shank was checked against the stock, not what holds it.",
          "detail": "To check that too, give the tool a holder in the tool library, or give the machine a spindle nose.",
          "line": "CC217 2. finish: Only the tool's shank was checked against the stock, not what holds it. (To check that too, give the tool a holder in the tool library, or give the machine a spindle nose.)",
          "operation": "finish",
          "operation_index": 1,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC243",
          "level": "note",
          "message": "16 of the 75 lifts could have stayed down, as nothing in the stock was in the way. Going up, across and down again takes 0:23 for them. The first leaves at X210.466 Y28.000 Z42.510.",
          "detail": "This is checked against the simulated stock as it stood when the tool left. Each lift rose more than the 2.00 mm safe distance above a straight line across, at the higher of where it left the stock and where it came back.",
          "line": "CC243 2. finish: 16 of the 75 lifts could have stayed down, as nothing in the stock was in the way. Going up, across and down again takes 0:23 for them. The first leaves at X210.466 Y28.000 Z42.510. (This is checked against the simulated stock as it stood when the tool left. Each lift rose more than the 2.00 mm safe distance above a straight line across, at the higher of where it left the stock and where it came back.)",
          "operation": "finish",
          "operation_index": 1,
          "at_move": 3814,
          "at": {
            "x": 210.4656714890917,
            "y": 28.0,
            "z": 42.51
          }
        },
        {
          "code": "CC245",
          "level": "note",
          "message": "This finishing operation cuts deeper than its whole bit for 2060 mm (1:02), and deeper than half of it for 13969 mm. The deepest is 11.66 mm, at X15.742 Y107.985 Z7.542.",
          "detail": "A finish is meant to take only what roughing left. This is roughing work: rough it first.",
          "line": "CC245 2. finish: This finishing operation cuts deeper than its whole bit for 2060 mm (1:02), and deeper than half of it for 13969 mm. The deepest is 11.66 mm, at X15.742 Y107.985 Z7.542. (A finish is meant to take only what roughing left. This is roughing work: rough it first.)",
          "operation": "finish",
          "operation_index": 1,
          "at_move": 13229,
          "at": {
            "x": 15.741812305199195,
            "y": 107.98541892152885,
            "z": 7.5424338755107385
          }
        },
        {
          "code": "CC101",
          "level": "pass",
          "message": "Every move between cuts is planned.",
          "detail": null,
          "line": "CC101 2. finish: Every move between cuts is planned.",
          "operation": "finish",
          "operation_index": 1,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC102",
          "level": "pass",
          "message": "No rapid move goes through the model.",
          "detail": "The ⌀6.00 mm tool was checked every 1.10 mm along each rapid move.",
          "line": "CC102 2. finish: No rapid move goes through the model. (The ⌀6.00 mm tool was checked every 1.10 mm along each rapid move.)",
          "operation": "finish",
          "operation_index": 1,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC103",
          "level": "pass",
          "message": "Every plunge goes straight down and every lift straight up.",
          "detail": null,
          "line": "CC103 2. finish: Every plunge goes straight down and every lift straight up.",
          "operation": "finish",
          "operation_index": 1,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC104",
          "level": "pass",
          "message": "Every cutting move has a feed rate, and no rapid move has one.",
          "detail": null,
          "line": "CC104 2. finish: Every cutting move has a feed rate, and no rapid move has one.",
          "operation": "finish",
          "operation_index": 1,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC105",
          "level": "pass",
          "message": "No cutting move plunges deeper than 0.50 mm at once.",
          "detail": null,
          "line": "CC105 2. finish: No cutting move plunges deeper than 0.50 mm at once.",
          "operation": "finish",
          "operation_index": 1,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC106",
          "level": "pass",
          "message": "No rapid move touches the stock.",
          "detail": "The program starts and ends at Z87.200 or higher, above the top of the stock at Z76.700.",
          "line": "CC106 2. finish: No rapid move touches the stock. (The program starts and ends at Z87.200 or higher, above the top of the stock at Z76.700.)",
          "operation": "finish",
          "operation_index": 1,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC108",
          "level": "pass",
          "message": "The tool's shank stays clear of the stock.",
          "detail": null,
          "line": "CC108 2. finish: The tool's shank stays clear of the stock.",
          "operation": "finish",
          "operation_index": 1,
          "at_move": null,
          "at": null
        },
        {
          "code": "CC112",
          "level": "pass",
          "message": "The tool stays out of the model.",
          "detail": "The ⌀6.00 mm tool was checked along each move, to within 0.050 mm.",
          "line": "CC112 2. finish: The tool stays out of the model. (The ⌀6.00 mm tool was checked along each move, to within 0.050 mm.)",
          "operation": "finish",
          "operation_index": 1,
          "at_move": null,
          "at": null
        }
      ],
      "warnings": [
        "finish: The tool's shank or holder would hit the stock, so the cut is left out in 408 places, leaving stock there."
      ],
      "notes": [
        "setup 'top': 2 operation(s), tolerance 0.05 mm",
        "rough: 1484 passes, 1163 links stayed down, 17 ramped, 290 down a helix, removed 3546792 mm3, travel saved 0%, rapid contacts 0",
        "rough: no chips worked out: its tool does not say how many flutes it has",
        "finish: 617 passes, 548 links stayed down, 0 ramped, 0 down a helix, removed 40565 mm3, travel saved 92%, rapid contacts 0, 87 lead(s) off the part, 93 upright for want of room",
        "finish: no chips worked out: its tool does not say how many flutes it has",
        "verified: 920788 column(s) compared, gouges 0, deepest 0.000 mm, budget 0.217 mm",
        "worked on 12 thread(s)"
      ],
      "threads": 12,
      "timings": {
        "run": [
          {"stage": "prepare", "wall_s": 0.0008427, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "stock", "wall_s": 0.0053986, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "start", "wall_s": 0.0775859, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "verify", "wall_s": 0.0859483, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "verify/meant", "wall_s": 5.1e-06, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "verify/openings", "wall_s": 0.0694909, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "verify/opened", "wall_s": 0.0031388, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "verify/part", "wall_s": 2.7e-06, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "verify/columns", "wall_s": 0.0016537, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "verify/leftover", "wall_s": 0.0115588, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "read off", "wall_s": 0.1976617, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "read off/chips and timing", "wall_s": 0.0001666, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "read off/scorecard", "wall_s": 2.93e-05, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "read off/checks", "wall_s": 0.1974234, "count": 1, "thread_s": null, "pieces": 0},
          {"stage": "read off/checks/CC112", "wall_s": null, "count": 0, "thread_s": 0.1178843, "pieces": 2}
        ],
        "operations": [
          {
            "index": 0,
            "name": "rough",
            "stages": [
              {"stage": "plan", "wall_s": 5.4977643, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/pick", "wall_s": 3.33e-05, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/passes", "wall_s": 5.4926871, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/passes/reach", "wall_s": 4.3014371, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/passes/levels", "wall_s": 1.1671681999999999, "count": 1, "thread_s": 3.3937063, "pieces": 32},
              {"stage": "plan/passes/write", "wall_s": 0.0164715, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/trim", "wall_s": 5e-07, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/order", "wall_s": 0.0050054, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/tabs", "wall_s": 5e-07, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/smooth", "wall_s": 2e-07, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/corners", "wall_s": 0.0, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "cut", "wall_s": 5.5399752, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "cut/hold clear", "wall_s": 4e-07, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "cut/grain", "wall_s": 1e-07, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "cut/link and cut", "wall_s": 5.5227269, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "cut/pack", "wall_s": 0.0030929, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "holding", "wall_s": 0.0201557, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "stood", "wall_s": 0.0017173, "count": 1, "thread_s": null, "pieces": 0}
            ]
          },
          {
            "index": 1,
            "name": "finish",
            "stages": [
              {"stage": "plan", "wall_s": 4.7245539, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/pick", "wall_s": 0.0230265, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/passes", "wall_s": 4.6807861, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/passes/drops", "wall_s": 0.0992388, "count": 1, "thread_s": 0.8443537, "pieces": 471},
              {"stage": "plan/passes/lay", "wall_s": 0.0484708, "count": 1, "thread_s": 0.4885783, "pieces": 159},
              {"stage": "plan/passes/write", "wall_s": 0.0023729, "count": 2, "thread_s": null, "pieces": 0},
              {"stage": "plan/passes/reach", "wall_s": 2.8777267, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/passes/levels", "wall_s": 1.4407351, "count": 1, "thread_s": 13.1400658, "pieces": 55},
              {"stage": "plan/trim", "wall_s": 0.0060948, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/order", "wall_s": 0.0146011, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/tabs", "wall_s": 4e-07, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/smooth", "wall_s": 1e-07, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "plan/corners", "wall_s": 0.0, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "wait", "wall_s": 1.5e-06, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "cut", "wall_s": 0.8609232, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "cut/hold clear", "wall_s": 0.0602657, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "cut/grain", "wall_s": 4e-07, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "cut/link and cut", "wall_s": 0.7833079, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "cut/pack", "wall_s": 0.0034228, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "holding", "wall_s": 0.0179976, "count": 1, "thread_s": null, "pieces": 0},
              {"stage": "stood", "wall_s": 0.0017642, "count": 1, "thread_s": null, "pieces": 0}
            ]
          }
        ]
      },
      "operations": [
        {
          "index": 0,
          "name": "rough",
          "strategy": "pocket-clearing",
          "made": "generated",
          "tool": {
            "name": "rough-6-flat",
            "kind": "flat",
            "diameter_mm": 6.0,
            "number": 1,
            "number_from": "worked-out",
            "rpm": 16000,
            "comment": "6mm flat"
          },
          "passes": 1484,
          "moves": 310082,
          "fed_mm": 459659.0863126103,
          "rapid_mm": 57366.28982204959,
          "lifts": 321,
          "entries": {
            "helix": 290,
            "ramp": 17,
            "straight": 0
          },
          "lowest_z_mm": 0.0,
          "clearance_z_mm": 87.19999999999999,
          "time": {
            "asked_s": 15396.54086014158,
            "machine_s": null
          },
          "removed_mm3": 3546792.1776849376,
          "rapid_contacts": 0,
          "deepest_rapid_contact_mm": 0.0,
          "steep_cut_descents": 0,
          "deepest_cut_descent_mm": 0.0,
          "links": {
            "stayed_down": 1163,
            "ramps": 17,
            "helixes": 290,
            "leads_off_the_part": 0,
            "leads_without_room": 0
          },
          "warnings": [],
          "load": {
            "in_material_s": 12652.574276482754,
            "in_air_s": 2743.9665836588265,
            "deepest_mm": 3.0000007152557373,
            "full_width_mm": 75905.31097660206,
            "full_width_deepest_mm": 3.0000007152557373,
            "chips": null,
            "no_chips": "its tool does not say how many flutes it has",
            "sense": {
              "entries": 307,
              "starved": 150,
              "air": {
                "cut": {
                  "seconds": 603.4528216533549,
                  "mm": 20115.0940551125
                },
                "lead": {
                  "seconds": 0.0,
                  "mm": 0.0
                },
                "link": {
                  "seconds": 121.2268165355558,
                  "mm": 4040.8938845185307
                },
                "ramp": {
                  "seconds": 81.95361743519409,
                  "mm": 1639.072348703884
                },
                "helix": {
                  "seconds": 1225.4778475461335,
                  "mm": 24509.55695092262
                },
                "plunge": {
                  "seconds": 4.199999999999999,
                  "mm": 28.0
                },
                "retract": {
                  "seconds": 19.260002624988598,
                  "mm": 642.0000874996194
                }
              },
              "above_s": 942.2430416452687,
              "highest_above_mm": 2.37936082817788,
              "lifts": 320,
              "needless_lifts": 107,
              "needless_s": 524.502460110206,
              "sides_s": {
                "climb": 11037.974303668107,
                "conventional": 22.717544037463576,
                "both": 1545.7891552026126
              },
              "sides_read": "cut",
              "passes": 1471,
              "held": 1471,
              "against": 2,
              "turns": {
                "cut": 1751,
                "lead": 0,
                "link": 6,
                "ramp": 0,
                "helix": 0,
                "plunge": 0,
                "retract": 0
              },
              "sharpest_turn_deg": 167.20124950838857,
              "slowing_s": null,
              "deeper_than_half": {
                "seconds": 0.0,
                "mm": 0.0
              },
              "deeper_than_bit": {
                "seconds": 0.0,
                "mm": 0.0
              },
              "deepest_finish_mm": null,
              "in_material_s": 12652.574276482754,
              "entry_feed_s": 980.1005172665128
            },
            "grain": null
          }
        },
        {
          "index": 1,
          "name": "finish",
          "strategy": "parallel",
          "made": "generated",
          "tool": {
            "name": "finish-6-ball",
            "kind": "ball",
            "diameter_mm": 6.0,
            "number": 2,
            "number_from": "worked-out",
            "rpm": 18000,
            "comment": "6mm ball"
          },
          "passes": 617,
          "moves": 26984,
          "fed_mm": 56775.51941540533,
          "rapid_mm": 9344.111744814103,
          "lifts": 76,
          "entries": {
            "helix": 0,
            "ramp": 0,
            "straight": 55
          },
          "lowest_z_mm": 7.542433875510738,
          "clearance_z_mm": 87.19999999999999,
          "time": {
            "asked_s": 1593.6063809180264,
            "machine_s": null
          },
          "removed_mm3": 40565.45115286892,
          "rapid_contacts": 0,
          "deepest_rapid_contact_mm": 0.0,
          "steep_cut_descents": 0,
          "deepest_cut_descent_mm": 0.0,
          "links": {
            "stayed_down": 548,
            "ramps": 0,
            "helixes": 0,
            "leads_off_the_part": 87,
            "leads_without_room": 93
          },
          "warnings": [
            "the shank or holder would meet the stock: 408 stretch(es) trimmed, leaving stock there"
          ],
          "load": {
            "in_material_s": 1101.731269306556,
            "in_air_s": 491.8751116114704,
            "deepest_mm": 11.657567024230957,
            "full_width_mm": 0.0,
            "full_width_deepest_mm": 0.0,
            "chips": null,
            "no_chips": "its tool does not say how many flutes it has",
            "sense": {
              "entries": 0,
              "starved": 0,
              "air": {
                "cut": {
                  "seconds": 294.73219692548827,
                  "mm": 11789.287877019235
                },
                "lead": {
                  "seconds": 1.4633613621276151,
                  "mm": 58.53445448510465
                },
                "link": {
                  "seconds": 27.364148255245787,
                  "mm": 1094.5659302098295
                },
                "ramp": {
                  "seconds": 0.0,
                  "mm": 0.0
                },
                "helix": {
                  "seconds": 0.0,
                  "mm": 0.0
                },
                "plunge": {
                  "seconds": 47.17486537597982,
                  "mm": 235.8743268798992
                },
                "retract": {
                  "seconds": 9.01119875506786,
                  "mm": 225.2799688766964
                }
              },
              "above_s": -0.0,
              "highest_above_mm": null,
              "lifts": 75,
              "needless_lifts": 16,
              "needless_s": 22.542817964445554,
              "sides_s": {
                "climb": 298.8486138535536,
                "conventional": 3.415490909368096,
                "both": 6.470534709272415
              },
              "sides_read": "surface",
              "passes": 69,
              "held": 0,
              "against": 0,
              "turns": {
                "cut": 42,
                "lead": 0,
                "link": 51,
                "ramp": 0,
                "helix": 0,
                "plunge": 0,
                "retract": 0
              },
              "sharpest_turn_deg": 176.4989172215091,
              "slowing_s": null,
              "deeper_than_half": {
                "seconds": 370.0199531523127,
                "mm": 13969.487537269264
              },
              "deeper_than_bit": {
                "seconds": 62.05182966089237,
                "mm": 2060.4747429719105
              },
              "deepest_finish_mm": 11.657567024230957,
              "in_material_s": 1101.731269306556,
              "entry_feed_s": 19.922111837790524
            },
            "grain": null
          }
        }
      ]
    }
  ],
  "programs": [
    {
      "name": "masso",
      "post": "masso",
      "machine": "router",
      "setups": [
        "top"
      ],
      "written": false,
      "reason": "neither --post nor --out was given: nothing is written",
      "files": []
    }
  ],
  "compared": []
}
```

</details>

## A picture of a setup

```sh
camcraft picture examples/rail-jig.camcraft -o rail-jig.png
camcraft picture fixtures/jobs/two-sides.camcraft --setup bottom --view top --below -o under.png
camcraft picture job.camcraft --setup top --operation rough --view top --show stock,paths,outline -o rough.png
```

`picture` runs a setup as `job` does, the setups it starts from first, and
draws it as a PNG file, in software, with no window and no graphics card. It
writes nothing else.

- `--setup NAME`: the job's first when not given. A name the job does not
  have is refused, naming those it has.
- `--operation NAME`: the stock as that operation leaves it, and the paths
  up to it and its own; the whole setup when not given. A name two of the
  setup's operations share is refused, naming their places. "Up to it" is
  in the order cut, which grouping by tool may change (`group_by_tool`,
  [decision 0122](decisions/0122-group-operations-by-tool.md)).
- `--machine NAME`: the machine the setup is generated for, where the job has
  more than one; the first NC program's that writes it when not given.
- `--view top|front|back|left|right|iso`: from above, +X right and +Y up; from
  the front, back, left or right, square-on, Z up; or `iso` (the default),
  from above the front right corner, square to neither.
- `--below`: from underneath, with `--view top` (+X then runs to the left) or
  `iso`. A setup that starts from another has an underside worth seeing.
- `--show part,stock,paths,outline,fixtures`: any of the part, the stock
  as cut, the paths, each block's box, and the setup's fixtures with their
  clearances, and with them the dowel pins it bores the holes for or is
  located on and the line the block turns about
  ([decision 0125](decisions/0125-locating-a-block-turned-over.md)), drawn
  as the line across the stock's top and each hole as a circle at the top
  and at its bottom; `stock,paths` when not given, and `fixtures` too where
  the setup has fixtures or pins.
- `--size W` or `WxH`: in pixels, 64 to 8192 a side, the legend under the
  drawing included; 1600 wide when not given, and as high as the setup's
  shape asks when no height is. A height that leaves no room to draw in
  above the legend is refused, naming the least there is at that width (254
  at 1600).
- `--fit all|part`: fit everything shown (the default), or the part alone.
- `--color-by kind|grain|order`: the paths coloured by the kind of move (the
  default), by how each stretch of a cutting move meets the stock's grain
  ([decision 0097](decisions/0097-cut-by-the-grain.md)), or by the order
  the cuts are made in, both below. By the grain is refused where the
  setup's stock gives no grain level in it: its material says none, it is a
  metal, or the setup looks at its side.

What it draws:

- **The stock** as the run left it, each column of the simulator's grid
  with every piece of stock in it, so a hollow cut from the other side of
  the block shows from below. Its top is coloured as the checks judge it,
  by the verifier's own rule: **grey** as it should be (on the part, or off
  it), **yellow** where stock is left more than 1 mm above the part, in a
  metal 0.1 mm or two cells of the simulation if that is more
  (CC206), the brighter the more, up to 5 mm, and **magenta** where it is cut
  into the part (CC107). Stock standing in a hole, slot or gap of the part
  that no tool of the setup fits into (CC258) is yellow too, by how far it
  stands above the part's bottom. Shapes read by light from above the eye's right, a
  darkening with distance, and a darker line wherever what is seen steps
  away.
- **The part**, in blue-grey, behind the stock where both are shown, so
  it shows where the stock is under it.
- **The paths**, each move in its own colour: **green** cuts, **blue** leads,
  ramps and links that stay down, **orange** plunges, **brown** retracts,
  **red dashed** rapids, and **black** a link the linker left unresolved,
  which no program may hold: each line a pixel wide for every 800 pixels of
  the picture's width, at least one, so two at the default and still seen
  when the picture is shown at half its size. From above every
  path is seen; from anywhere else a path behind the stock, by more than
  half a millimetre, is hidden.
- **The stock's boxes**, each block's twelve edges in dark grey (a setup
  holding its layouts at several places has a block at each), hidden where the
  stock or the part stands in front of them, as a path is. Each is the block
  as it stands when the setup starts: for a setup that starts from another,
  the box round what that one left of it, which its heights and work zero
  are measured on ([decision 0108](decisions/0108-the-stock-as-it-stands.md)).
- **The fixtures**, the setup's clamps, screws and vises, each solid in
  **violet**, the app's colour for them, and its clearance as a violet line
  at its top round it: its footprint seen from above grown by the clearance,
  as the app draws it (a model fixture's footprint is the outline that wraps
  it). The line is hidden where the stock, the part or a fixture stands
  in front of it, as the stock's box is.
- **A legend** under it: the job file's name, the setup, the machine, what is
  drawn and from where, each colour shown with its name, and a scale bar of a
  round number of millimetres, true across the picture in every view. Its
  words are in a small bitmap font of camcraft's own: lower case, digits and
  a few marks; a capital is drawn as its small letter, anything else as `?`.

A job with many operations, or one long one, is mostly paths in the default
picture. `--show stock` alone shows the shape the run left, and
`--operation` narrows the paths to those up to that operation, drawn over
the stock as it left it:

```sh
camcraft picture examples/rail-jig.camcraft --show stock -o rail-jig-shape.png
camcraft picture examples/rail-jig.camcraft --operation rough --view top -o rail-jig-rough.png
```

**By the grain**, `--color-by grain` draws the paths of the operation
`--operation` names, or of every operation where none is named, each
stretch of a cutting move as the run's chip reading samples it: **blue**
where it makes its surface with the grain, **dark grey** neither (level
ground, a surface the fibres lie nearly in or run nearly square into, or no
surface the operation keeps), **vermilion** against it, drawn twice as wide,
and four times where it cuts conventional, lifting the fibres; moves and
stretches in air in pale grey, under the rest. An arrow marked *grain* shows the grain's line, one in each
block where the blocks' grains differ. The legend gives each operation's
cutting length and how much of it is with, neither and against, and of
against how much conventional, climbing and across. Where *Use grain
direction* fed an operation slower against the grain, its stretches against
the grain on a move fed below the operation's feed have a white line down
their middle, and the legend gives a second line for it: how much was eased,
the slowest feed, and the mean feed asked, by the percentage alone and as
cut. Where *Use grain direction* ordered an operation's walls, a third line
gives how many closed passes it started on the side most along the grain,
how many of their outside corners were weak and how many were cut first,
and how many had no room to be. Where *Use grain direction* turned a finish that
cuts both ways, a line under its figures gives how many rings and lines it
turned, how many stretches it cut backwards and how long they are, and how
much of what it cut conventional against the grain is left so. The three
colours are told apart by every common kind of colour blindness.

```sh
camcraft picture fixtures/jobs/grain.camcraft --operation grain --view top --color-by grain -o grain.png
```

**By the order**, `--color-by order` draws the paths of the operation
`--operation` names, or of every operation where none is named, each move
with the tool down in a colour from **blue**, the first cut, through a
muted purple to **vermilion**, the last, by how far along all of them it
is; the moves with the tool up faint and thin, rapids dashed. Each place
the tool comes down is numbered in turn, every so many'th where there are
more than 80. It shows, for one, the corners *Use grain direction* cuts
first before a contour's rings go round:

```sh
camcraft picture fixtures/jobs/grain-walls.camcraft --operation walls --color-by order -o walls.png
```

The same run gives the same bytes on one thread as on eight: the picture is
drawn on one thread, in a fixed order. Between Windows and Linux two
pictures can differ where the run's own figures do, as its programs can (the
golden tests say which jobs post alike), and where an arc's chords, worked
out with the system's sine and cosine, round differently in the last bit.

For people working on camcraft, this is how to look at a toolpath
([CONTRIBUTING.md](../CONTRIBUTING.md#looking-at-a-toolpath)).
