# 0084 — Untested operations, offered and marked

**Status:** decided, 2026-12-07: the owner asked for the operations not yet
reviewed to be shown, marked untested, perhaps gathered in one group; built
that way. No program moves. · **Milestone:** 0.19.0

## Question

From 0.12.0 the operations were gone over closely one at a time, and only
those the owner had reviewed were offered where an operation is added:
adaptive clearing, the 3D spiral, the grain finish, contour and facing by
0.18.0 (`camcraft_core::job::REVIEWED`). The other 22 were in the menus only
with a setting, *Show operations not yet reviewed*, turned on, each with
*(not yet reviewed)* after its name in its usual place. A job that already had
one opened, ran and posted as before; the command line ran them all.

That hid most of what camcraft can do behind a setting few people would find,
and once it was on, the mark was all that told a reviewed operation from one
that was not. The owner asked for them to be visible, marked untested, and
perhaps all in one group.

## What is decided

- **Every operation is offered, always.** The setting is gone. A settings file
  kept by an older camcraft that still has it (`unreviewed`) reads as before,
  the key ignored, as every key the settings do not know is.
- **The reviewed ones stay where they were**, in their groups and sections:
  facing in 2D; adaptive clearing in 3D's roughing; the 3D spiral, the grain
  finish and contour in its finishing.
- **The rest are in one last group, *Untested*,** after the others in the Add
  menu and a setup's menu alike. Inside it each keeps the group it comes from
  as a small heading (2D, 3D, Drilling) and that group's order and sections,
  with a line between them, so 3D's roughing is still above its finishing.
  Their names are plain: the group says what they are. A group with no
  reviewed operation, Drilling today, is shown only under Untested. A planned
  operation would still be listed greyed in its own group; none is planned.
  (2026-12-07: none being planned, what listed one was taken out of the
  code.)
- **The word is *untested*, everywhere a person reads it.** In the tree, an
  untested operation's row has a dim *untested* after its name, as a setup's
  machine is shown beside it; on its panel, under its strategy, one sentence
  says it has not been gone over closely yet, so its program wants checking
  with extra care. `camcraft post --strategy`'s help marks each such strategy
  *(untested)* (`camcraft_core::job::UNTESTED`).
- **Reviewed is still the code's word** for what the owner has gone over:
  `REVIEWED` and `StrategySpec::reviewed` keep their names. An operation is
  untested until it is named in `REVIEWED`.
- **Nothing else changes.** An untested operation opens, edits, runs, is
  checked and posts as any other; no check fails for it and no program moves.

## Why one group

Marking each untested operation where it stood, as the setting did, mixed the
two kinds in every group: a person choosing a 3D finish had to read every
name's mark. One group puts what the owner has gone over first, in the places
people already know, and everything else a click further, where the group's
name says what it is before any operation is picked. Keeping the old groups as
headings inside it means a person who knows an operation is 2D still finds it
in the same order.

## Not done

- An untested operation's program is not refused or held back, and no check
  is added for it: it goes through the same checks as any other's; what it
  lacks is the owner's review of whether its path makes sense.
- Nothing about untested operations is written into a job file or a program.

## Amended 2026-12-10

The Add menu is gone from the menu bar: operations are added from a setup's
+ in the tree and from its right-click menu, which offer the same groups and
the same *Untested* group as above.
