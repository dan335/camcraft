# 0137 — What each of an operation's tabs holds

**Status:** decided by the owner, 2026-12-31. No program changes, and no job
file's keys. · **Milestone:** unreleased

## Question

An operation's panel had five tabs, Tool, Geometry, Heights, Passes and
Linking. Passes and Linking had each become the place for whatever had no
other: Passes held feeds at corners and the shaft's clearance, Linking held
two feeds and the order of the passes. Are these the right tabs, is each
setting on the right one, and do the names say what the settings do?

## Decision

**Five tabs, each the answer to one question.**

| Tab | Question |
|---|---|
| Tool | What cuts, and how fast? |
| Geometry | Where, seen from above? |
| Heights | Where, up and down? |
| Passes | How is the stock cut away? |
| Entry & travel | How does the tool get in, out and between cuts? |

**Linking is called Entry & travel**, in three sections: Entry, Leads and
Between cuts. "Linking" is a word of the trade that a new user does not know.

**A setting is on the tab whose question it answers.**

- To *Tool*: the ramp and retract feeds, slowing down in corners, and the
  shaft and holder. A preset sets the ramp feed, so choosing one on *Tool*
  changed a number on another tab.
- To *Passes*: *Reorder passes* and *Allow reversing*, beside *Order* and
  *Direction*. They change the order and which way a pass cuts, and where
  passes are reordered, *Order* may not be kept.
- To *Entry & travel*: whether adaptive enters closed pockets, and its slot
  clearing, which is a way in.
- To *Geometry*: the slopes a finish keeps to, and which side of its curve a
  trace runs on.

The finishing feed stays with the finishing passes, which it is nothing
without, and the grain's settings stay on *Passes*, as they change the order
and the direction as well as the feed. Clearance and Retract are heights the
tool travels at, but stay on *Heights*: the four are set against each other
and drawn together.

**A name says what the setting does, in everyday words.** *Width of cut*, not
*Optimal load*; *Slow down in corners*, not *Feed optimization*; one name,
*Repeat last pass*, where there were three. "Level" is only ever a depth, so
the stay-down level is the *Stay-down detour*. The app's text spells it
"center".

**The job file's keys stay as they were** (`linking`, `safe_distance`,
`machine_cavities` and the rest), so no saved job changes. The reference table
in [jobs.md](../jobs.md) says each key's name in the app and its tab.

**A program's G-code is opened from the program.** An NC program's panel, and
its menu in the tree, have *View G-code*, which opens the dock on the setup's
program ([decision 0121](0121-the-program-in-the-app.md)). That tab is called
*G-code*, as "program" is the row in the tree.

## Considered

- **A sixth tab**, for smoothing and the like. Once the feeds and the holder
  are on *Tool*, only smoothing is left over, which is no tab's worth.
- **The G-code in a window of its own.** It would cover the view, where the
  cut each line makes is shown.

## Left

- *Keep tool down* on a trace says what a stay-down distance of 0 already
  does, and *Preserve order* asks what *Reorder passes* does, the other way
  about. Joining each pair changes what a job file holds.
- The names of settings on operations not yet reviewed are settled as each is.

## Where it is

- `camcraft_job::entries`: each setting's label, help and tab, and `Tab::name`.
- `crates/camcraft-gui/src/properties/operation/`: the tabs.
- `crates/camcraft-gui/src/app/shown.rs`: `show_gcode`.
