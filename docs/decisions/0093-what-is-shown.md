# 0093 — What the view, the panel and the dock show

**Status:** decided, 2026-12-10, the plan the owner approved that day; to be
built in five stages. Stage 1 is built, as *As built, stage 1* says. It
overturns in part [decision 0056](0056-what-the-tool-did-in-the-app.md)
(the panel's *Info* and *Properties* tabs while playing back),
[decision 0057](0057-the-analyze-tab.md) (Analyze a mode of each setup, its
tab in the panel on the right) and the rule of
[decision 0091](0091-layouts.md) that a layout or a model shown again is
framed afresh. No program moves: this is the app's window only. ·
**Milestone:** 0.23.0

## Question

The owner, 2026-12-10, found what the 3D view and the panel on the right
show sometimes confusing. A model selected should show that model. An
operation selected should show its settings, but Playback or Analyze being
on got in the way, and Analyze might be in the wrong place. Playback upset
other things: should the settings be hidden while it plays, and should some
things take a person out of it? He asked for everything that can be
selected to be gone through, for what a person wants to see of each, past
decisions set aside where they must be.

## What was so

Three things decided what was on screen, and they did not agree:

1. **The selection** in the tree decided the panel on the right, and, since
   layouts, the view for a model, a layout, a stock or a part, each shown
   alone.
2. **The setup in view** (`Document::active`) was shown whenever the
   selection was none of those four. The Show box under the tree and the
   bar under the view were always its, even while something else was shown.
3. **That setup's mode**, Setup, Playback or Analyze, kept by each setup.
   It decided how the view was drawn and what the Show box offered, and it
   reached into the panel: Analyze replaced it whole, Playback put *Info*
   before *Properties*.

What followed, each found in the code:

- In Analyze the panel showed the analysis whatever was selected: the job,
  a variable, an NC program, a model. Their panels could not be reached.
- With a model or a layout shown alone, the bar under the view was hidden,
  but the panel and the Show box still followed the hidden setup's mode,
  and its playback went on running unseen. From there Analyze could not be
  left.
- The mode jumped when another setup was selected, each having its own.
- Playing back, the view ignored the selection; setting up, an operation
  selected showed its own paths. *Part / cut stock* was a third way to see
  material, tied to the selection.
- Selecting an NC program quietly changed which machine's run each of its
  setups showed, paused playback, and could drop a setup out of Playback.
- An edit while playing back could drop the mode to Setup, and after
  generating again Playback had to be chosen again.
- *Go there*, from the checks, a steep descent or Analyze, moved the
  playhead and the camera of the setup even while a model or a layout was
  shown.
- A right-click acted on a row without selecting it, so a command on another
  setup's operation left the panel on one setup and the view on another.
- Adding a model selected the bare model, so the view jumped to it alone,
  away from the setup it was added for.
- The selection was written directly in some forty places, six kinds of edit
  among them, and what was shown was worked out each frame from it and from
  `active`, so the two could come apart.

## The design chosen

### Each part of the window has one job

| Part | Its job |
|---|---|
| The tree, on the left | What the job is made of. A click selects. |
| The view, in the middle | The thing selected, or the last thing selected that has a shape. |
| The panel, on the right | The settings of the thing selected, always, whatever else is on. |
| The dock, under the view | What the program generated does: its progress while it is generated, the simulation, what the tool does at the playhead, the analysis. Nowhere else. |

None takes over another's job. That is the answer to "the settings or the
playback": both, each in its own place. An operation selected always shows
its settings on the right, and its simulation, where that is on, in the
view and the dock.

### What the view shows

A model, a layout (with its blocks and parts) and a setup (with its
operations) have a shape. Selecting one shows it; a stock or a part shows
its layout, an operation its setup. Selecting anything else, the job, a
variable, a group's heading, an NC program, changes the panel and leaves
the view on what it showed.

| Selected | The view | The panel | The simulation |
|---|---|---|---|
| The job | as it was | the job | as it was |
| Variables, a variable | as it was | the variables | as it was |
| A group's heading | as it was | what the group holds, and its actions | as it was |
| A model | the model alone, as its file has it | the model | none: a model has no program, and the dock says so |
| A layout | the layout alone, in its own coordinates | the layout | none |
| A stock, a part | its layout alone | the stock, the part | none |
| A setup | the setup, every place, all its toolpaths | the setup | of the whole setup |
| An operation | its setup, that operation's toolpaths alone | the operation | of its setup; the playhead goes to the end of this operation, and the analysis reads it |
| An NC program | as it was | the NC program | as it was |

A caption in the view's top left corner names what is shown (*Setup top ›
2. finish*, *Layout board*, *Model bracket*), and a click on it selects that
thing again, so the view never shows something the screen does not name.

### The dock, and one switch: Simulate

The Setup, Playback and Analyze tabs go. In their place the dock has one
switch, **Simulate**, kept for the job, not for each setup.

- **Off**: the view shows the thing as designed, the part, the block's
  outline, the toolpaths as lines. The dock is one line: the switch, and
  whether the setup is generated, out of date or being generated.
- **On**: the view shows the material cut as far as the playhead, with the
  cutter, and the dock the timeline and its transport.
- **On and opened up**: under the timeline, what is in the panel today, *At
  the playhead* and the analysis's sections, the graphs on the timeline's
  own time axis, so the playhead is one line through them all; side by side,
  or tabs where the dock is narrow.
- **Being generated**: the progress bars.

*Part / cut stock* and its key go: seeing the material is Simulate, and
"after this operation" is selecting the operation. M switches Simulate;
Space plays and pauses, switching it on.

### What takes a person into the simulation, and out

Into it: the switch, M, Space; and a *go there* (a check's finding, a steep
descent, a flag's *show me*, a mark on the path), which selects the
operation the move is in, so the view shows its setup and the panel that
operation, switches Simulate on, and moves the playhead and the camera
there.

Out of it, or paused:

- the switch, or M: off;
- a model, a layout, a stock or a part selected: the view shows it, the
  simulation pauses, nothing plays unseen, and the dock says the simulation
  is a setup's; selecting the setup or one of its operations again shows it
  where it was left;
- another setup, or one of its operations, selected: the simulation is that
  setup's, at its own playhead, paused;
- a pick begun in the view: the part as designed until the pick is done or
  dropped;
- an edit switches nothing off: the dock says the program is out of date,
  the view keeps the last program's material until the new one comes, then
  goes on at the same time, paused;
- nothing else: the job, a variable, a heading or an NC program selected
  changes the panel only.

### Which machine's run

Where NC programs write a setup for more than one machine, its runs differ.
Which one is shown is a choice of its own, *as run on: router*, under the
view, offered only where there is more than one, and starting on the first
NC program's machine. Selecting an NC program no longer changes it; in an
NC program's panel each of its setups has a link that selects the setup and
chooses that machine.

### Smaller rules

- **One way to select**: every change of selection goes through one function
  of the document, which also settles what is shown, so the two cannot come
  apart.
- **A right-click selects the row** it is on, then opens its menu.
- **A model added** selects the part it became, in its layout, or the setup
  made for it where the job had none; not the bare model.
- **The Show box** follows what the view shows, not a hidden setup, and
  moves from under the tree onto the view, as a Display panel opened from
  its corner.
- **The operation the playhead is in** is marked on its row in the tree.
  Playing never changes the selection.
- **Cameras**: each setup keeps its camera, and is fitted again if what it
  shows changed while something else was shown. A model or a layout keeps
  its camera too.

## What was weighed and not chosen

- **Playback as a mode that hides the settings**, the owner's own thought.
  It is the simplest rule to say, and it frees the tall panel for the
  readout and the analysis. Not chosen because the usual loop is to see
  something wrong in the cut, read that operation's settings beside it,
  change one and look again; a mode makes each look a leave, an edit and a
  return, and still needs rules for the tree meanwhile. One job for each
  part of the window is as clear without the wall.
- **Keeping the three tabs and mending each fault.** The faults come from
  the tabs being a mode of each setup that reaches into the panel and the
  tree's column; mending each leaves the cause.
- **The analysis in a window of its own.** It would float over the view it
  speaks of, and its graphs would lose the timeline they share.
- **What the tool does at the playhead drawn over the view.** Eleven lines
  over the part; in the dock it is beside the timeline it reads.
- **One field for the setup in hand and what is shown.** The menus, the
  checks window, a model added and the run in hand need "the setup last
  worked on" while a model or a layout is shown; dropping it would leave
  them nothing to act on. So both are kept, and the record says how they
  relate (*As built, stage 1*).

## Stages

Each leaves the app working, with its tests and pictures.

1. **One rule for what is shown**, the window laid out as it is: selection
   through one function; the view keeps what it showed for a thing with no
   shape; the caption; a right-click selects; a *go there* selects its
   operation; nothing plays unseen; a model added selects its part;
   selecting an NC program has no side effect and the machine is a choice of
   its own.
2. **Simulate, for the job**: one switch in place of each setup's mode; an
   edit no longer drops it; *part / cut stock* goes into it; the playhead
   goes to an operation selected; the panel is always the selection's, and
   *At the playhead* moves into the dock.
3. **The analysis in the dock**: its sections under the timeline, its graphs
   on the timeline's axis; the Analyze tab goes; the reading kept to compare
   stays.
4. **Display on the view**: the Show box becomes the view's Display panel
   and follows what is shown.
5. **The documents** brought up to date with each.

Not in this plan, for the owner to say: selecting by a click in the view (a
part, a block, a fixture, a toolpath), and the checks in the dock beside the
analysis, in place of their window.

## As built, stage 1

**What is shown is kept.** `Document::select` is the one way to select: it
sets the selection and, for a thing with a shape, what the view shows
(`Showing`: a setup, a layout or a model, and the operation of the setup
shown alone where one was selected). For anything else it leaves the view
as it was. What is shown is no longer worked out each frame from the
selection: the view, the Show box, the bar under the view and the panel all
read `Document::showing`, `shown_setup` and `shown_operation`. So with the
job selected after an operation, the view still shows that operation's
toolpaths alone, and the caption says *Setup top › 2. finish*. Every writer
of the selection in the app's code goes through `select`, the six kinds of
edit too: an operation duplicated, moved or removed from another setup's
menu, models added from a setup's panel, a setup added or duplicated. The
choice in the tree put off while a field is typed in
([decision 0088](0088-what-is-typed-is-taken-first.md)) is put back whole,
the view with the selection, and made after through `select`.

**The setup in hand and what is shown.** `active` stays, as the setup in
hand: the one the view shows, or the one it showed last while a layout or a
model is shown. Whenever the view shows a setup, it is that setup. The Setup
and Add menus, the checks window, a model added and the work handed to the
run read it, as they act on the setup last worked on. Whatever draws or
plays, the view, the Show box, the bar under the view, the transport's keys
and clock, the material following the playhead, the panel's Info and
Analyze, and the heights drawn for an operation's Heights tab, reads what is
shown, so a hidden setup draws nothing and runs nothing.

**Nothing of a hidden setup is on screen.** While a model or a layout is
shown, the panel is the selected thing's, the box under the tree says that a
model or a layout has no program of its own and to select a setup or one of
its operations to see it cut, and the setup left is paused when it is left,
for anything with a shape. Its mode, its playhead and its camera are kept;
selected again, it is where it was left.

**Go there selects.** Each way of going to a move, a check's finding, a
steep descent, an Analyze flag's *show me* and a mark on the path, returns
the operation the move is in with where to look (`playback::GoneTo`). The
app selects the operation and brings the camera in on the move once the
view shows its setup with its own camera, so a *go there* with a layout
shown lands in the setup's coordinates. On the Analyze tab, *show me*
selecting its operation narrows the reading to that operation, as the tree
selecting it does.

**A model added** from a file selects the part it became in its layout,
or the setup made for it where the job had none; added from a setup's
panel, the setup stays selected. A box added selects the model, whose panel
has its size.

**Which machine's run** is kept with the setup's view (`SetupView::run_on`),
chosen under the view beside *as run on*, offered only where the setup is
written for more than one machine, and the first NC program's machine until
one is chosen or where the one chosen no longer writes it. The setup panel's
line says which is shown and where to choose; in an NC program's panel each
setup it writes has *Show it as run on …*, which selects the setup and
chooses the machine.

**Cameras.** Each setup keeps its camera with the box round what it showed
when it was left (`SetupView::left_bounds`); shown again with that box
changed, a block made larger, a place added, a work zero moved, it is fitted
again from the angle it was left at. A layout or a model keeps its camera
while something else is shown, and is looked at as it was left when shown
again.

**Not done in stage 1:**

- **A right-click selects its row.** The tree is being changed by other
  work; it is left to that.
- The selection is not yet private to the document: the tree and the menus
  read it, and one menu button (the job's unit) still writes `Selection::Job`
  directly, which shows nothing and so needs nothing settled.
- The tree marks in bold the setup in hand, not the setup shown; while a
  model is shown the setup last worked on stays bold.
- The *go to the end* of an operation in the Show box moves the playhead
  without selecting the operation: the view already shows its setup.
- The panel's *Info* and *Properties* tabs while playing back, and Analyze
  in the panel, are as decisions 0056 and 0057 have them while a setup is
  shown; stage 2 and 3 move them into the dock.
- A machine chosen under *as run on* whose run is not generated yet shows
  the setup as designed, Playback greyed, as an out-of-date run does; stage
  2's Simulate, never dropped, is the answer.
- *Add box* selects the model, not the part it became (corrected after
  stage 1 was handed back): a box's size is the first thing set, and it is
  on the model's panel. A model from a file selects its part.
