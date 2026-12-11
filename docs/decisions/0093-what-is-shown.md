# 0093 — What the view, the panel and the dock show

**Status:** decided, 2026-12-10, the plan the owner approved that day;
built in five stages. Stages 1 to 4 are built, as their *As built* sections
say, and so are the tree's share and generating in the dock; the dock was
made as wide as the window after stage 3 (*As built, stage 4*). Stage 5,
the documents, went with each stage, and they were gone over together
before 0.23.0. It overturns in part
[decision 0056](0056-what-the-tool-did-in-the-app.md)
(the panel's *Info* and *Properties* tabs while playing back),
[decision 0057](0057-the-analyze-tab.md) (Analyze a mode of each setup, its
tab in the panel on the right) and the rule of
[decision 0091](0091-layouts.md) that a layout or a model shown again is
framed afresh. No program moves: this is the app's window only. ·
**Milestone:** 0.23.0

**The word.** Much of this record was written before
[decision 0094](0094-tree-groups-and-drag-and-drop.md) gave a model laid
in a layout one name. Where it says a *part* of a layout (*a stock or a
part*, *a model added selects its part*), read *a model laid in it*, as the
app now says; *part* elsewhere is the finished shape.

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
  shown; stage 2 and 3 move them into the dock (done: see below).
- A machine chosen under *as run on* whose run is not generated yet shows
  the setup as designed, Playback greyed, as an out-of-date run does; stage
  2's Simulate, never dropped, is the answer (done: it shows the setup as
  designed, Simulate still on, until the run comes).
- *Add box* selects the model, not the part it became (corrected after
  stage 1 was handed back): a box's size is the first thing set, and it is
  on the model's panel. A model from a file selects its part.

## As built, stage 2

**Simulate is the job's.** `Document::simulating` and `Document::simulate`
hold one switch for the open job, not saved with it. Each setup's mode
(`ViewMode`), the panel's *Info* and *Properties* tabs (`PanelTab`) and the
*part / cut stock* choice (`SetupView::material`, its look and its M) are
gone. The playback code takes `on`, the switch, where it took the setup's
mode: a setup is simulated while the switch is on and its last run is laid
out as the setup is now (`playback::playing_back(state, on)`); otherwise it
is drawn as designed. Nothing switches it off but the switch and M: there
is no longer a rule that drops a setup back to setting up. A pick armed
shows the part and not the material, as it did before
(`Picking::decorate`).

**The dock** is `crate::dock`, one function, `dock::show`, fed by the
document, drawn as a panel at the bottom of the middle of the window (since
stage 4, of the whole window: *As built, stage 4*):

- Simulate off: one line, the switch, what the setup shown is (*Generated*,
  *Out of date*, *Generating: 42%*, *Not generated*, *Stopped*, *Generating
  it failed*), *Generate* where it is not generated or out of date and no
  setup of the job is generating, and *as run on* where there is a choice.
- Simulate on, the setup's run fitting: the line, then the transport and
  the timeline.
- On and opened (the arrow at the line's right, or a double click on the
  timeline): *At the playhead* and the analysis, laid out as stage 3 says.
  Its height is dragged at its top edge, egui keeping it per computer with
  the window's layout, and it takes at most two thirds of the view (of the
  window, since stage 4); whether it is opened is kept the same way.
- A model or a layout shown: the line says it has no program of its own and
  to select a setup or one of its operations to see it cut. The note stage 1
  put under the tree is this line now.

The generating banner under the tree went with it: the dock's line says
what it said, its longer words on hover. The panel on the right is always
the selected thing's. Too narrow for the transport's buttons and how it
plays on one row (640 points), the row wraps; the clock is never broken
across lines.

**Selecting an operation while simulating** (`Document::playhead_to`, from
`select`): the playhead stays if it stands in that operation, else it goes
to the operation's end, paused. Standing in an operation is
`Document::playhead_operation`: that of the move part made, or of the last
move made, so an operation's end is in it, and the start of the program is
in the first. That function is also what the tree's mark of the operation
the playhead is in will read; the mark itself is the tree's, left to the
work on the tree. Selecting the setup moves nothing; nothing moves with
Simulate off. A *go there* switches Simulate on, then selects its
operation, the playhead already at its move.

**Keys**: M switches Simulate whatever is shown; Space plays and pauses,
switching Simulate on first. The rest work while the setup shown is
simulated.

**An edit.** A change to an operation cuts the run back to the operations
before it, as before; their material stays shown, the line says *Out of
date*. Where the playhead stood past what is left, the time it stood at is
kept (`SetupView::resume`); each new run, as it comes, stands the playhead
at that time, as far as the run goes, paused, and lets the time go once the
run reaches it or the playhead is moved. A change that leaves nothing
standing, or that lays the setup out otherwise, shows the setup as designed
until the new run comes, Simulate still on, so the material comes back by
itself.

**The Show box** keeps its place under the tree (until stage 4). Its *part / cut stock* is
gone, and so is each operation's *go to end*: selecting the operation does
that now. The outline, work zero and part toggles are offered whether
simulated or not.

**Tests**, a rule each, in `document/tests_simulate.rs`: as designed or
cut to the playhead; the job's switch, kept whatever is shown and not
saved; the playhead rule for an operation selected; the operation the
playhead is in; an edit keeps Simulate and the new run comes back to the
same time; a finding gone to; another setup's own playhead; M and Space.
The picture test `the_dock` takes each state, and asserts that no label,
button, box or tab in the dock lies over another at the window's size
(1400 by 1250 points) and at a narrow one (1100 by 820). At the app's least
width (820) the panels leave the middle about 120 points, too few for the
transport's buttons, which run past it, clipped: that is pictured
(`dock_least`), not held apart. (Since stage 4 the dock is the window's
width, and every state is held apart at the least width too.)

## As built, stage 3

**The graphs under the timeline.** Opened, the dock draws the transport's
buttons and the move under way, then the timeline, then the graphs
directly under it. The timeline is drawn along what the analysis reads
(`transport::Along`: the analysis's own axis, the operations read end to
end, and its length), inset on the left by the graphs' gutter, where their
scale is written, so a time is at one x on the timeline and on every graph:
the playhead is one line through them all, and a click or a drag on a graph
stands the playhead as one on the timeline does. The graphs are drawn as
they were (`analyze/panel/graphs.rs`), but for the lane that named the
operations over them, which the timeline now does. Closed, the timeline is
the whole program across the dock, as before. The analysis is drawn by
functions of its own (`analyze::prepare`, `reading`, `figures`,
`over_time`, `chips_and_flags`) so the dock lays them out; none draws
anything a second way.

**What is read decides the axis.** The setup selected, the whole setup is
read, and the opened timeline is the whole program. An operation selected,
it alone is read, and the opened timeline is that operation, stretched
across the dock: the graphs are as fine as before, and the timeline over
them says the same time. Where the playhead stands outside what is read,
neither draws it. A reading kept is drawn on its own time from its own
start, as before, the axis as long as the longer of the two, so the
timeline is the reading now on that axis. Two operations side by side are
each drawn over their own whole length, as before; the timeline is the
solid one's.

**Beside the graphs**, a column 300 points wide (since stage 4, a third of
the dock, 340 to 460 points), after a gap with a rule down it: *At the playhead*, the operations read with *keep to compare*, the
figures and whether the path makes sense (set against what is kept in
columns, as before), the time by chip and the flags, scrolled on its own.
Where the dock is narrower than the graphs' least (360 points; 480 since
stage 4), the gap and that column, three tabs over the timeline, *Over time*, *At the playhead*
and *Figures*, the timeline under them in each.

**Pictures.** Every picture the Analyze tab had is still taken, in the dock
opened: the setup, one operation, two, the pointer on a graph, light, the
least width, the lower part and the sense figures (now the column beside
the graphs scrolled), *show me*, inches, two bits, kept against now with
its graphs and its lower part, light and at the least width, side by side,
no flutes, and a metal's power graph. *At the playhead folded* is gone with
the fold. The README's picture is taken with the dock opened, and
`docs/images/app.png` and `app-light.png` were taken anew from it.

**Done otherwise than the plan.**

- In stage 2 the timeline was over the transport's buttons, as Playback had
  it; stage 3 draws it under them, closed too, so that opened the graphs
  lie directly under it and it does not move when the dock is opened.
- *At the playhead* folds no more: it has the top of the column, or a tab,
  of its own.
- The opened timeline follows what is read rather than the whole program.
  The plan says the graphs lie on the timeline's own axis; the analysis's
  axis is what is read, and a whole program's axis under one operation read
  would draw its graphs a few pixels wide. So the timeline takes the
  analysis's axis while the dock is opened.
- What is read and *keep to compare* sit in the column beside the graphs,
  under *At the playhead*, as the plan's order has it; in a short dock they
  are scrolled to.

## As built, stage 4

**The dock spans the window.** Looking at stage 3 opened, the owner found
the analysis cramped: the dock was only as wide as the view, about 700 of a
1400-point window, so the graphs had some 320 points, a note in them
wrapped a word a line, and *At the playhead* was cut off while the panel on
the right stood half empty. The dock is now drawn first, across the foot of
the whole window, and the tree and the panel on the right end above it, in
every state, as a timeline does in any program that has one. Opened, the
column beside the graphs is a third of the dock, 340 to 460 points, so
*At the playhead* is whole at the window's size; the graphs take the rest.
The tabs are for a window that leaves the graphs under 480 points, not for
the default one. Its height is still dragged at its top edge, at most two
thirds of the window now. At the app's least width the transport's buttons
fit on one row, and the picture test holds every state of the dock apart
at the default size, a narrow window (1100 points) and the least (820).

**The Show box becomes the view's Display panel** (`crate::display`). It
left the place under the tree, and the tree has the whole left column,
scrolling where its rows need more; the divider between them went with it.
A quiet *Display* button stands under the view's caption, in its top left
corner, clear of the house and the cube; it opens a panel laid over the
view at that corner, taking no room from it, and shuts it; open or shut is
kept per computer. Where the view is narrower than the panel (some 120
points at the least window), the panel lies over the properties beside it
rather than being cut off. It holds what is drawn and how, for what the view shows,
and only that:

- a setup as designed: the part, the stock's outline, the work zero, the
  fixtures where it has some, the toolpaths, what they are coloured by with
  its legend, and the kinds of move with their counts;
- simulated, also the cutter, each operation's toolpaths with its count,
  and the cut stock's colours (*stock* or *compare*) with their legend;
- a layout shown alone, its blocks' outline and its axes, and a model alone
  its axes, which could not be changed at all before.

What was under the tree and is not about drawing went where it belongs: the
run's result (*Verified: no gouges.*, or what is wrong, and the rapid moves
through the stock) to the dock's line beside *Generated*; the note on the
marks on the path and the list of steep descents to the dock's flags, each
descent with *show me*, for the operations read, as the flags are. The list
gives the fifty deepest and says how many more.

**The legend with the panel shut.** While the toolpaths are coloured by a
measure, or the cut stock is compared with the part, a small legend, the
panel's own rows without their boxes, stays under the button in the view's
corner, so the colours can be read without opening it. Coloured by the kind
of move the colours are the moves' own, and nothing stays.

**Three faults seen in the pictures.**

- *chip: in air* on a cutting move at 2,000 mm/min in the rough of the
  example, a tool that does not say its flutes. It was not about the
  flutes: the move under the playhead was 1 µm long (the program's
  `X75.696 Y132.781` then `X75.695`), and the scene holds moves of no
  length at all, which the post leaves out. The run reads what is ahead of
  the tool along a move; a move of almost nothing has nothing ahead, so it
  was read as meeting nothing, and the panel called that *in air* though the
  tool stood 3 mm deep in the material, as the moves either side say. A fed
  move shorter than a hundredth of a millimetre now says *none: it moves
  0.001 mm, too little to cut*, or *it does not move*. Of the example
  rough's 309,127 fed moves, 33,013 are read as meeting nothing; those of
  real length are in air or cut nothing new. Why the path holds moves of a
  micron or none is the path's to answer, not the app's: no program changes
  here.
- *no chips: the tool does not say its flutes* was written in every
  operation's stretch of the chip graph, a word a line in a narrow one. It
  is said once for each run of operations with the same reason, over that
  stretch, and where the stretch is under 150 points, in a line under the
  graph naming the operations.
- The transport's buttons ran past a dock as wide as the view at the least
  window. With the dock the window's width they keep one row there (the row
  still wraps under 640 points), and the picture test holds them apart.

**Pictures.** `the_display_panel` takes the panel shut and open for the
setup as designed, coloured by depth with the legend left when shut,
simulated with the cut stock compared, a layout alone and a model alone,
dark and light, and at the least window, holding its text apart;
`the_dock` takes each state of the dock at the three sizes. Every picture
of the window was taken again, the layout having moved.

## As built, the tree

The three things of the plan that are the tree's, left by stages 1 to 3:

- **A right-click selects its row**, as a click does, through
  `Document::select`, and then opens its menu: a command on another setup's
  operation shows that setup and that operation's panel first. The + at a
  row's end, which adds to it, selects nothing.
- **The setup shown is the one in bold**, `Document::shown_setup`, not the
  setup in hand: while a model or a layout is shown no setup's row is bold,
  though one stays in hand for the menus and the checks; the view's caption
  says what is shown.
- **The operation the playhead is in is marked** on its row
  (`Document::playhead_operation`), while Simulate is on and its setup is
  shown and simulated: a small triangle, the timeline's playhead in small,
  in the gap before the operation's dot, which says what it is on hovering.
  It is in the text's colour, not the accent: the accent is the warning
  dot's colour, and in a picture the mark beside a warned operation's dot
  read as one orange shape with it. It follows the playhead; the selection
  does not.

## As built: generating in the dock

The plan's *Being generated: the progress bars*, in the dock, which the
table above gives "its progress while it is generated". It is not a
decision of its own: where it is shown was decided here; how is below.

- **The strip** (`progress::strip`, fed by `Document::bars`) is the dock's
  content while anything of the job generates, under the line: above the
  transport with Simulate on, in place of the line's *Generating: 42%* with
  it off. First a bar for all, its percent and how long it has gone on;
  then a row for each run in flight or waiting its turn: the setup's name
  and its percent, its bar split into its operations, and what it is doing,
  the operation in work named with its own percent and whether it is
  working out its passes or cutting them. A run for one of several
  machines names the machine.
- **Each operation an equal share**, as the percent always counted: one
  made or kept from the run before full, one under way as far as it has
  said, one not begun empty, one turned off no part of it. A kept one is
  drawn quiet, so it does not read as work done now. While a run lays out
  its models and stock nothing measures it: its bar is empty and says so,
  rather than show a number it does not have. A run waiting its turn (for
  the setup it starts from, or for its run on another machine) shows none
  of its own, says for which, and why on hovering; it shows only beside one
  that runs.
- **Readable at any width**: an operation's name is in its segment where it
  fits, and on hovering where not; the one in work is named in words at the
  row's right whatever the width. The strip takes the window's width, never
  more than half of the dock's most, and scrolls past four runs.
- **Stop**: the line's right end has *Stop*, or *Stop all* where more than
  one run shows, which stops those waiting too; each row has its own where
  there is more than one. Each is a button the keyboard reaches; Stop is
  also in the setup row's menu.
- **Its moments**: the strip appears once generating has gone on half a
  second, so a run over at once does not flash, and stays 0.8 s at full once
  what it showed is generated, so its end is seen; a run stopped or failed
  goes at once, and the line says so. A run stopped is still in flight
  while its work winds down, which can take a moment: its bar goes the
  moment Stop is pressed, not when the work ends, and the line says
  *Stopping* until it has.
- **The tree** shows the same: the setup's row and the row of each
  operation under way have a thin bar with the percent beside it
  (`browser::worked_on`, the one place a row shows generating), the setup's
  saying *verifying* or *checking* after its operations; the operation's dot
  is hollow green while it is worked on, and its time follows once made.
  The dot that filled as it went is gone: the bar says it.
- **The card at the foot of an operation's panel is gone.** What it said
  that nothing else did moved to the dock's line: why a run failed (in the
  line, and whole on hovering), why a setup cannot be generated, beside the
  greyed Generate. *Try again* is Generate; *Stop* is in the strip and the
  row's menu.

**Pictures.** `generating_in_the_dock` takes generate all on a job whose
second setup starts from its first, at the size the app opens at and at
the least, and generating with Simulate on over the last run's material
kept, dark and light, holding the dock's text apart; `generating_as_it_goes`
takes the example generating by itself.

**2026-12-11: the bars moved over the view.** Generating made the dock grow
and shrink. [Decision 0101](0101-generating-over-the-view.md) lays the bars
over the foot of the 3D view instead, keeps the dock's size and arrangement
still, and gives Generate and Stop one fixed place at the line's right end.
`generating_in_the_dock` is now `generating_over_the_view`.
