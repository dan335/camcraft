# 0144 — What a job is told it does not do

**Status:** built on branch `night-contract`, 2027-01-01. No program changes.
· **Milestone:** unreleased

## Question

Two things a job could say went without a word.

- A setup located on dowel pins ([decision 0125](0125-locating-a-block-turned-over.md))
  is planned as if the pins were not there. A clearing in it that opens the
  ground round the part went to the bottom of the stock over both pins, and
  all its checks passed.
- Every operation of a job file has the same passes, linking and holder
  settings, and its strategy reads some of them. A fine stepdown given to a
  contour, or a holder trim given to a profile, changed no cut and
  nothing said so. The guide's table of settings named every strategy for them.

## Decision

1. **CC265 warns of each operation that cuts over a pin**, in the setup
   located on them: how low it goes over each, and how far the lowest is
   above what the stock sits on. It reads every posted move, a link and a
   lift with the cuts, against a circle of the pin's radius and the tool's
   greatest. A move no lower than the stock's top is not said. It is one
   finding an operation, at the first move that goes lowest.
2. **It is a warning, and the toolpaths do not change.** How high a pin
   stands is not in the job, and nobody is asked for it: a pin standing
   lower than the Z named is no trouble at all. So the check says the one
   figure a person needs, and what to do.
3. **Each setting's entry says where it is read** (`Entry::read_where`), from
   the one table of what each strategy uses (`StrategySpec::uses`). The
   guide's table names those strategies under *Read by*, and CC266 warns of
   what an operation was given and does not read (`Operation::unread`). A new
   strategy or setting is covered by its own entry; no list is kept by hand.
   A test gives every strategy all it does not read and holds its
   moves to the same.
4. **A warning, not a refusal.** The program is right without the setting,
   and a file that read yesterday still reads.
5. **Only what a person gave is told.** An operation's file holds values
   nobody chose: those of a new operation, in millimetres and in inches, and
   those a tool's preset wrote. The first are known, so a value equal to one
   is not told. A preset's are not: an operation keeps them after its preset
   is changed or taken away, and nothing in the file says where they came
   from. So a setting a preset can write (the feed, the ramp feed and angle,
   the stepover, the stock to leave) is never told. The guide's table is
   the only place that says who reads those.
6. **A Bottom overrules a drilling's `break_through`**, as it always did.
   CC266 says so, and the app dims the row.
7. **The holder's modes.** A strategy whose cuts do not take a mode is told,
   but its links are lifted by the whole tool with any mode but off. So CC266
   says that only the moves between cuts are kept clear by it, and does not
   say to clear it.

## Considered

- **Planning round the pins as round fixtures.** It is what a person would
  expect, and it moves programs and needs a height, or takes the pins as
  standing through the whole block. It is the owner's to decide.
- **Failing the setup.** Most blocks on pins are faced, over pins that stand
  well below the top. A failure there would be passed with `--force` until
  nobody read it.
- **Recording in the file who wrote each value.** It would tell a preset's
  value from a person's, at the cost of a key beside every setting.
- **Refusing a setting that is not read.** Files that read today would stop
  reading, and one changed from one strategy to another by hand would have to be
  cleaned first.
