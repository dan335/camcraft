# The desktop app

`camcraft-gui`, on eframe/egui 0.36 with wgpu. Run it with
`bash scripts/run.sh [JOB]...` (`scripts\run.bat` on Windows). Built and looked
at on Windows and macOS; releases carry builds for Windows and Linux.

It goes through `camcraft-session` for everything that is not drawing: loading,
running, checking and posting are the command line's code, so the two cannot
disagree about what runs.

## Documents

Jobs are documents: File › New, Open (several at once), Open Recent,
Save, Save As and Close, each job in its own tab at the top (⌃Tab switches), with a
prompt before unsaved work is lost, and undo and redo (⌘Z; ⌘⇧Z or ⌘Y) of whole
edits ([decision 0019](decisions/0019-undo.md)): a field typed into is one step,
what its expressions work out from it is part of it, the Edit menu names the
step (*Undo stepover of rough*), and undoing selects where it was, the tab of
the setting showing. Every number field takes arithmetic as well as a number:
`11+15/16`, `(3/8)/2`, or a whole number and a fraction as said, `11 15/16`,
is worked out when Enter is pressed or the field is left, and the field shows
what it comes to. A number may be typed with its unit, converted to the
field's: any length unit in a length's field (`2in`, `50mm`, `1ft`, `2cm`,
`1in + 5mm`), `mm/min` or `in/min` in a feed's, `°` or `deg` in an angle's,
`%` in a percentage's; a unit of another kind is refused with why. A plain
number may have a decimal comma, `0,5`. A length shows at most Settings'
places, three in millimetres and four in inches unless changed, the zeros
after the last that counts left off. What is typed is taken on Enter, which
keeps the keyboard in the field, or on Tab, Shift+Tab or clicking away;
Escape puts back what the field had, and a field left as it was changes
nothing. Text that is no number, or a number outside what the setting takes,
is not taken: it stays in the field, framed red with a notch in its corner,
and a line under the row says why and what the setting still is. What a
field takes is what the job's checks take for its setting, from the one
place both read, and where a check holds a setting against another (a fine
stepdown less than the stepdown, a tool's flute length no longer than its
shoulder) the field does too
([decision 0089](decisions/0089-one-field-for-every-input.md)). Nothing is
clamped: a value already outside what the field takes is shown marked and
left as it is. Typed into, a field shows its value in full, all of it
selected by the first click; a second click places the cursor. Up and Down
step from the exact value, Shift ten steps and Alt a tenth, and stop at the
ends of what it takes; the mouse wheel does not change a field. A field can
be dragged, right or up for more and left or down for less, once the pointer
has plainly moved: the value is written as it is dragged, so the view and
everything else that shows the job follow the drag, the whole drag is one
change to undo, and Escape while dragging puts it back; a field keeping a
formula does not drag. A whole number's field, a count of copies or of
flutes, has a pair of small arrows at its right that step it by a click, ten
with Shift. Tab goes through the fields
in reading order, past the ↺ and × buttons beside them, and whatever the keyboard was moved to is ringed in the
accent colour. A list that drops opens with Space or Enter; Up and Down go
through it, Space or Enter takes one and Escape closes it, the keyboard
going back to what it dropped from. In a row of choices side by side, Tab comes to the
one chosen and Left and Right choose the one beside it. Space ticks a box.
What is typed and not yet taken is taken before anything reads the job or takes the field away: saving, generating, posting, closing
a job or the app, undo and redo, another thing chosen in the tree, another
tab, Ctrl+Tab, another tool or machine chosen in a library. Text refused in
a field taken away is said in the job's log, with what the setting still
is. Each value taken is a step to undo, and Ctrl+Z while typing undoes only
the typing. A name, a description, a program's file name and a filter are
fields of the same kind: taken on Enter, Tab or clicking away, put back by
Escape, a name that cannot be used refused with why; a filter acts as it is
typed, and Escape clears it. The tool library has its own undo, with Undo and Redo in
its window and the same keys while it is open, so a tool or folder deleted
there comes back. A job's models load in the background; a model not where the job says is asked
about, and can be found elsewhere. Save As keeps relative model paths pointing at
the same files.

With no job open the window shows the start screen: New job, Open job…, and
under Recent the ten jobs opened or saved last, the latest first, as Open
Recent lists them. Each row is the job's name, which opens it, and under it,
quieter, the folder it is in: the home folder as `~`, a long folder
shortened in the middle to its start (the share, the drive or `~`), `…` and
its last folders, and the whole path on hovering. Where two rows of one name
would show the same shortened folder, both show their folders whole, so jobs
of one name in different folders can always be told apart. A file is one
row however its path was written (`/` or `\`, another case on Windows,
relative, with `..`, or with the `\\?\` Windows puts before a path it has
resolved); a drive letter and the share it stands for are two names only the
file system can tie, and the list asks it nothing, so they stay two rows,
as they would be two tabs. Nothing leaves the list by itself: a job that
could not be reached stays, since the share may be back tomorrow, and the ×
on a row takes it off. Tab goes through the names and the ×s in turn, and
Enter does what the one the keyboard is on does.

Warnings and failures that are of no job are cards under the list, each with
a × that takes it away; the Log keeps them.

A job that cannot be opened, from the start screen, File › Open, Open Recent
or the command line, is said once, in plain words: on the start screen under
its row in the list (or under the list), with jobs open in a dialog over
them. It names the file, says what to do, and then, quieter, gives the whole
path and the system's own words for whoever needs them. What to do is chosen
by why it failed, told from the system's code for the failure and not from
its words: a file no longer there may have been moved, renamed or deleted; a
share or a drive that will not let this computer in, or cannot be reached
(as after a restart, before signing in to the file server again), is named,
`\\server\share` or `Z:`, with what to do: open it in the file manager, sign
in, then try again, which Try again beside the message does; this account
not allowed to read it says so; a file that is not a job keeps the words that
say what is wrong with it. The next attempt to open a job takes the message
away, and so does its ×: a failure tried again does not add a second one.

Files are chosen in the operating system's own dialog: Explorer's on Windows,
the desktop's file chooser on Linux, the open and save panels on macOS
([decision 0032](decisions/0032-native-file-dialogs.md)). It sorts, searches and
lists recent files, and is modal to the window, which keeps drawing behind it.
Each kind of file starts in the folder that kind was last picked from,
remembered between runs: jobs, models, machine profiles, imported tool
libraries, the folder last chosen for a setup's programs, and the tool
library's folder. Save As starts at the
job's own file, and finding a missing model starts where it was. Models,
profiles and tool libraries can be picked from *All files* too, and `.STEP` is
a model as `.step` is. A job saved under a name without `.camcraft` is given
it; if a file already has that name, the dialog did not ask about it, so the
app asks before replacing it. A job opened from a file named otherwise is saved
back to that file. On Linux the dialog needs a file chooser portal
(`xdg-desktop-portal` with `xdg-desktop-portal-gtk`, `-gnome` or `-kde`) or
`zenity`. With neither, no dialog appears, and the app cannot tell that from
Cancel: rfd, which shows the dialog, answers both alike.

The window is the job's tree on the left, the view in the middle with its
Display panel, the properties panel on the right, and the dock across the
foot of the window under all three. The menu bar is File and Edit; things
are added from the tree, with the + at the end of each row that can have
something added ([The tree](#the-tree)). At the right end of the line of
job tabs, **Tools**,
**Machines** and **Settings** open the tool library, the machine library
and Settings in their own windows, each lit while its window is open and
closing it when pressed again; they are there with no job open too, and in
a narrow window the job tabs give way to them, scrolling sideways. Their
windows open under that line, so the buttons stay in reach, and above the
dock, so its line stays in sight. Settings
chooses the theme. The job's log opens from the Job row's right-click menu
or the **Log** button on the Job panel, under its settings; with no job open, a
**Log** button beside **Tools** opens the app's own, where it has anything
in it. A setup's checks open from its right-click menu, from the
**Checks** button on its panel beside where it stands (*passed its checks,
with warnings*), or by clicking its dot in the tree where they warned or
were refused, or an operation's mark where it has warnings, each of which
selects that row; the Checks window shows the setup in hand. A setup is generated again, or
stopped, from its right-click menu in the tree, and every setup from the
Setups row's (*Generate all again*). Programs are written from the tree's NC programs group
([Posting](#posting)). Operations are in three groups, in a setup's
Operations + and its right-click menu alike: 2D (face, 2D adaptive clearing, pocket,
profile, slot, trace, thread, bore, circular, engrave, 2D chamfer), 3D
(adaptive clearing, pocket clearing, then parallel, scallop, 3D spiral,
grain finish, contour, ramp, flat, pencil, project, morph, spiral, radial and morphed
spiral) and drilling.
The operations are being gone over closely one at a time
([decision 0084](decisions/0084-untested-operations.md)). Those reviewed so
far, facing, adaptive clearing, the 3D spiral, the grain finish and contour,
are in their groups as listed; every other is *untested* and is in the last
submenu, *Untested*, by its plain name, under a small heading naming the
group it comes from (2D, 3D, Drilling), in that group's order with a line
between 3D's roughing and its finishing. A group with no reviewed operation,
Drilling today, is only there. An untested operation shows a dim *untested*
after its name in the tree, and its panel says under its strategy that it has
not been gone over closely yet, so its program wants checking with extra
care. It opens, shows, edits, runs and posts as any other; nothing is refused
and no check fails for it. Which are reviewed is one list in the engine,
`camcraft_job::REVIEWED`.
Every operation that was planned is built.

## The tree

At the top, *Job*, the job itself, is the tree's title, in larger type,
with its unit at its right in quiet figures (*mm* or *in*) and no twisty;
choosing it shows the job's panel, where the unit is changed, and
right-clicking it offers *Save*, *Show in folder* (its file, once saved)
and *Log*. It is the tree's first row, so the arrow keys reach it from
Variables, and Enter or Space chooses it. As anything chosen does, it shows
its panel whether Simulate is on or not, and leaves the view as it was
([decision 0093](decisions/0093-what-is-shown.md)).

How the tree is drawn is [decision 0095](decisions/0095-how-the-tree-is-drawn.md)'s.
Below the title, five sections, each a heading in small spaced capitals
(folded, with how many it holds beside it), a hairline and some room above it, as the
panels' own sections are. A heading folds and opens its section by the
chevron at its left, is chosen and right-clicked as a row is, and takes
what is dropped on it. Each thing in a section is a row: its chevron where
it holds anything, a small picture of what kind of thing it is, its name;
then, at the right end of the tree, in columns, its second-rank words (a
time, a machine, *untested*, *no tool*), its status, and its +. The
pictures are in the text's own colour, colour being kept for status: a
variable's sliders, a named number to change; a box for a model, wherever it stands; a wall of blocks for a
stock; panels for a layout; three axes with arrowheads for a setup; for an operation its
family's, layers for clearing, a mountain for a finish over the surface, a
curve for one along an outline in 2D, a drill for holes; and a page
of code for a program, and a factory for its machine; and a pin for a fixture, a thing holding the
work down. An operation's place stands quiet before its
name.

A row that can have something added has a + at the right end of the
tree, the +'s in one column: Variables, Models, Layouts and each layout's
Stocks and Models, Setups and each setup's Operations and Fixtures, and NC
programs. Every row's + always shows, so what can be added is in sight
without hunting for it with the pointer, and Tab reaches it. Where the row
adds one thing, the + adds
it at once and says which on hovering (*Add variable*, *New layout*, *New
stock*, *New setup*); otherwise it opens a menu of what it adds, in the
same words as the row's right-click menu: Models' *Add models…*, *Add
box*, *Add cylinder*, *Add tube*, *Add cone*, *Add sphere*, *Add dome* and
*Add wedge*, a layout's Models' the job's models it does not lay and *Add model
files…*, a setup's Operations the groups of operations, its Fixtures'
*Box*, *Cylinder*, the models that can be a fixture and *Model from a
file…*, as the Fixtures tab's **Add** offers, and NC programs' your
machines, with *New machine…*, and each machine's the setups it does not
cut yet, with *New setup*.
In a narrow tree the name wins: the second-rank words give way, the
leftmost first, and what gave way is said on hovering the row; only then is
a long name shortened, and never under the +. From the keyboard, Space or
Enter presses a + that has the keyboard, and the **+** key (or **=**, on the
same key on many keyboards) presses the + of the row that has the keyboard,
or of the row chosen while nothing has it; on a setup, which has no + of its
own, it opens its Operations' menu, the setup opened first where it is
folded; a menu it opens is gone through
with the arrow keys, and Enter picks. Generating every setup again stays in
the Setups heading's right-click menu: no small picture says it without
meaning something else in the app.

The five sections: Variables, first, since everything below can read them;
Models, the shapes the job's files hold and the shapes it makes; Layouts,
each layout with two groups under it, Stocks, what its models are cut
from, and Models, each where it sits on its stocks
([decision 0091](decisions/0091-layouts.md),
[decision 0094](decisions/0094-tree-groups-and-drag-and-drop.md)); Setups, each setup with two
groups under it, Operations, in the order they cut, and Fixtures, the
clamps, screws, vises and jigs on the table, a row each; and
NC programs, the machines the job is cut on (`[[machine]]` in the job file),
each with its programs under it, one for each setup it cuts, and the work offset
of each ([decision 0136](decisions/0136-machines-and-their-programs.md)). A
layout's and a setup's two groups are small quiet lines, lighter than a
heading and with no picture; one holding nothing says *none*, keeps its +, and still takes
what is dropped on it. Each is a heading that only folds: a click anywhere
on it folds or opens it, as its chevron does, and selects nothing, there
being nothing of the group's own to show; under the pointer only its
chevron lights, not the row. One holding nothing has nothing to fold and
does not answer the pointer, apart from its + and its right-click menu, and
the keyboard passes it by; one holding something takes the keyboard, and
Enter or Space folds it. To a screen reader each is a heading that expands,
saying whether it is open. A model laid on a sheet says beside it *on* and the sheet's
name, with how many copies before it where there are more than one (*4 on
plywood*), and turns while it is placed. Right-click Layouts for *New
layout*; a layout for *New stock*, *Add model* (any of the job's models, or
model files, which go into it), *Duplicate*, *Place in*
a setup, *Move up*, *Move down* and *Delete*;
its Stocks for *New stock* and its Models for what its + offers; a stock to
duplicate it, move or copy it to another layout (*Move to*, *Copy to*) or
delete it; a layout's model to move or copy it to another layout, for
*Duplicate* or for *Take out of layout*; one of the job's models for *Lay in* a layout, *Move
up* and *Move down*; a setup's Operations for what its + offers, its
Fixtures for the same, and a fixture to duplicate or delete it, as its card
does.
Selecting a fixture shows its setup's panel on the Fixtures tab, its card
brought into sight and its fixture lit in the view. Selecting a model under Models
shows it alone in the view, as its file has it; selecting a layout, one of
its stocks or one of its models shows that layout alone, in its own
coordinates, its blocks and every model; selecting a setup, or one of its operations or fixtures, shows the setup
with every place ([The view](#the-view)). Each variable
shows what it comes to beside its name, and is red, with why on hovering,
where it cannot be worked out; right-click Variables to add one, a variable
to rename or delete it. A model, stock, setup or operation with a formula
that cannot be worked out is red too, with which setting and why on
hovering. A click on the tree's empty space, below its last row, selects
the job too.
The tree has the whole left column, down to the dock, and scrolls where its
rows need more.
Each setup and each operation has its status in one place, a dot in the
status column at the right end of its row, just before the +: hollow and
grey not generated, a spinner while generating, filled green generated and
passing its checks, filled amber with warnings, filled red refused, hollow
amber out of date, hollow red failed, a dash turned off; a program's
says whether it has been posted and is still what the job makes. What a
dot means is said on hovering it. Where it is red or amber because of what
the checks found, the hover says the first thing found, in its own words,
and how many more there are; a click selects the row and opens the Checks
window. Where it is amber because something changed since it was generated,
the hover says so and that generating it again brings it up to date. While a setup or an operation is generated, its
second rank has a thin bar with its percent, or what it is doing where
nothing yet measures it. Where the job has more than one layout, a setup's
second rank says which it cuts, with the layout's picture (*board*, or
*board ×2, lid* for several places); it is the first word to give way in a
narrow tree. A setup cut on
more than one machine is generated for
each, one machine at a time, the one shown first: what a machine cannot change
is worked out once, and each other machine's run keeps it and reads it anew,
the rest of the tool against the stock, the times and the chips on that
machine. Only an operation that keeps the shank and holder clear (its Shaft
and Holder not off) or feeds from the cut, and those after it, is worked out
for each. Its dot is whichever of its runs asks most to be looked at, and in its
second rank the tree says which machine's run the view shows (*on router*). A right-click
selects its row, as a click does, then opens its menu, so the panel and the
view are what the menu's command is about; the menu adds, duplicates, moves
up or down, deletes, and turns an operation off or on; a model not found can
be found elsewhere. A + selects nothing. The row chosen is lit across the whole tree, with the
accent down its left edge; a row under the pointer is shaded, more quietly.

With **Group by tool** on in a setup's panel, its Operations are listed
in the order they are cut once it has been generated: tool by tool where
the order does not matter, each numbered by its place in that order
([decision 0122](decisions/0122-group-operations-by-tool.md)). A row is
still the operation it names: selecting, editing, turning off, moving up or
down and dragging it change the order the operations are listed in, which
each tool's operations keep and which the next run groups again. Until the
setup is generated, or with an operation added or taken away since, they
are listed as listed. The group's hover says which order it shows.

Several rows are selected at once with Ctrl+click (Cmd on a Mac), which adds
a row or takes it out, and Shift+click, which selects every row from the one
last clicked to this one
([decision 0116](decisions/0116-several-rows-selected.md)). Only rows of one
kind under one parent go together: the job's models, one layout's models,
one layout's stocks, one setup's operations, one setup's fixtures, setups,
layouts, variables or NC programs. A Ctrl or Shift click on a row of another
kind or under another parent selects it alone. Each row selected is lit; the
panel shows the row last clicked, under one quiet line that says how many
are selected (*3 models selected*). A right-click on one of them keeps them
all, and its menu's *Delete*, *Take out of layout*, *Duplicate* and *Turn
off* or *Turn on* act on them all, as does the Delete key, each as one step
to undo named for how many (*delete 6 models*). One that cannot be done,
such as a layout a setup holds and nothing else, is said once in the log,
and the rest are done. The menu's other commands act on the row
right-clicked alone, and a drag carries the row grabbed alone. Escape, a
plain click or a click on the tree's empty space leaves one row selected.
The Delete key works on one row too, as its menu's *Delete* does, but not
while a field has the keyboard.
The setup the view shows has its name in SemiBold and its picture in the
text's full colour, and is not lit for being shown, so it is told from the
row chosen at a glance; while a model or a layout is shown, none is, and the view's caption
says what is shown. While Simulate is on, the operation the playhead is in
has a small mark at the left end of its row, in the chevron's room, far
from its status: the timeline's playhead in small, a head on a line in the
accent (*the playhead is in
this operation* on hovering): it follows the
playhead as it plays or is moved, and playing never changes what is
selected. Selecting a setup shows all its toolpaths, an operation only its
own.

Rows are dragged to where they go
([decision 0094](decisions/0094-tree-groups-and-drag-and-drop.md)):

| Drag | Onto | Does |
|---|---|---|
| a stock | another layout, its Stocks, or between its stocks | moves it there |
| a layout's model | another layout, or its Models | moves it, where it stands |
| one of the job's models | a layout, or its Models | lays it there, as *Add model* does |
| a layout | a setup | places it clear of the others, as *Add place* does |
| an operation | between its setup's rows | puts it there |
| an operation | another setup, or between its rows | moves it there |
| a setup | between setups | puts it there |
| a layout, or one of the job's models | between its own kind | puts it there |

With Ctrl held, a stock, a layout's model or an operation is copied rather
than moved, and the label that follows the pointer has a small + on it.
The label stands below the row the pointer is over, so that row stays
readable. A
name the target has already is given the next one free, as *Duplicate*
does: a stock moved takes *Stock 2* where there is a *Stock 1*, a copy
*Stock 1 copy*. A drag starts only once the pointer has plainly moved, so a
click still selects (a thing is renamed in the name at the top of its
panel, not in the tree); nothing is selected
until it is dropped, and then what was dropped is. A line between rows
shows where it would go between them, a row or group lit that it would go
into; a folded group opens when the pointer rests on it, and the tree
scrolls when the pointer is near its top or foot. Where nothing would take
it, nothing lights and the pointer says not here; where something will not,
the reason is under the label (*layout 'block' has model 'sled_base'
already*), and said in the log if it is let go there. Escape, or letting go
anywhere else, puts it down where it was. A layout's own stocks and models
keep their order, which counts: the first stock says the material, and a
sheet lays its models in it. Each drop is one step to undo, named for what
it did (*Undo move stock block to layout Layout 2*). Every drag has its way
by the keyboard: Shift+F10 opens the menu of the row that has the keyboard,
and its *Move to*, *Copy to*, *Lay in*, *Place in*, *Move up* and *Move
down* do the same; the arrows and Enter go through it.

NC programs holds machines, and each machine its programs. A machine is what
you cut on, and its post processor decides what language its programs are written
in. A program is one setup cut on that machine, and is what you post. A job can
have several machines, each with several setups, and one setup can be cut on
several machines ([decision 0136](decisions/0136-machines-and-their-programs.md)).

A job has a machine once: choosing one that is there already selects it. A second
machine starts with the setups no other machine cuts yet; its + adds more. A
program is a row like any other: clicked, its panel says where it stands and how
the machine cuts the setup (work offset, folder, file name, operations), and its
menu posts it, shows its folder, goes to the setup itself or takes it off the
machine, which leaves the setup in the job. The row is called by the file it
writes, `bowl-Setup-1.nc`, or, where it writes several, by what they all start
with, `bowl-Setup-1`; hovering says which setup it is and lists them. Two
machines cutting one setup into one folder write it under two file names. A
program added to a machine whose others all go into one folder goes there too.

A machine's row says its name, which is changed in the machine library and not
here: renamed there, it is renamed in the job. Where the job has no machine, a
row says **Choose a machine…**. It opens the list the + opens: your machines, and
**New machine…**, which asks for a name and a post processor and puts the job on
the machine made ([Machine library](#machine-library)). Until a machine is chosen
the job can be designed, generated and simulated, but nothing can be posted and
its tools show no T number, as a number is a machine's.

Each program has a dot of its own: filled in the Ok colour when it has
been posted, the job still makes what was written and the files in its
folder are the ones it wrote; hollow in the Warn colour when the job has
changed since; hollow in the error colour when the job has not changed but a
file it wrote is missing or is no longer the file it wrote; hollow in the
border's colour when it has not been posted yet; hollow in a faint grey while
whether it is current is not known yet; and a spinner while its files are
written. Under the pointer it says which in the words its panel uses (*Up to
date*, *Out of date*, *Not on disk*, *Changed on disk*, *Not posted yet*,
*Not known yet*), and, out of date, what changed where that can be
told (*Operation 'finish' of 'top' has changed since it was posted.*), after
the job is opened again too, from what was recorded of each operation when it
was posted. It is about
the job as it is loaded and the programs it wrote, and is kept in the job
file, so it is still green when the job is opened again if nothing changed
and its programs are still the ones it wrote ([Posting](#posting)). Each
model counts as its file was when it was loaded, and a machine profile file
as it was read when it was first named or last posted with: the app reads no
model or profile to work the dot out, and does not watch them. The programs
it wrote are looked at off the window's thread, so a slow or sleeping
network drive never holds the window up. A model file replaced on disk while
its job is open changes no dot until the job is opened again, when the model
is loaded again and its toolpaths follow it. Until a model it is made from
has loaded, or where one failed to load, the dot is grey: not known.
Right-click a program to post it or show its folder; right-click a machine to
add a setup, change it for another machine, move it up or down, or remove it from
the job, which leaves it in the machine library; right-click NC programs to add a
machine or post them all. Renaming or deleting a setup or an operation carries
through the programs that cut it, as part of the same edit.

Which machine's run of a setup the view, the checks and the dock show
is a choice of its own, kept with the setup's view
([decision 0093](decisions/0093-what-is-shown.md)): where the setup
is cut on more than one machine, *as run on*, at the right of the dock under the
view, chooses which, and it starts on the first. Selecting a machine or a program
changes nothing of it; the panel of each program has *See it run on …*, which
selects the setup and chooses that machine. A machine chosen that no longer cuts
the setup gives way to the first again. Changing one machine for another leaves
the other machines' results as they were.

A model added is laid in a layout. In a job with no layout it makes one,
*Layout 1* (or the next number free), holding it, with a block around its
models, *Stock 1*, held by the setup in hand where that holds no layout, or
else by a new setup. Otherwise it is laid in the layout in hand, where its
file puts it: the layout selected, or whose stock or model is; else the
layout at the first place of the setup in hand (the one selected, or one of
whose operations is, else the active one, else the first), even where that
setup stands several layouts, since the first place is the one it is drawn
from first; else the job's first layout. Where the setup in hand holds that
layout and names the models it machines, it names the new one too. The
model, as its layout lays it, is then selected, so the view shows it in its layout, or, where a
setup was made for it, that setup; a box added selects the model, whose
panel has its size. *Add model files…* in a setup's panel
adds to the layout at its first place, unless one of its layouts has the
model already, and the setup stays selected. A new job is *Layout 1* with
*Stock 1* round its models, and *Setup 1* holding it, so the first model
added is laid in it and machined. A new job opens with Models selected,
whose panel offers *Add models*, and the view shows nothing until a model
is added.

A model already in the job is laid in another layout with *Add model*
in that layout's panel or menu: it is not read again, stands where its file
puts it, and has its own transform there, so one model may stand one way in
one layout and another way in the next. A layout may lay one model more than
once ([decision 0114](decisions/0114-a-model-in-a-layout-more-than-once.md)):
*Duplicate*, in the menu or panel of a layout's model, and *Add model* of a
model the layout lays already, add another, turned and scaled as the last
one is and moved along X 10 mm clear of every model in the layout, at a
whole millimetre. The tree shows the first by the model's name and the
others numbered, *bowl*, *bowl (2)*, *bowl (3)*, each with its own panel
and transform. A face picked on the model is cut on each. One a sheet lays
is not laid again: Duplicate gives the sheet one more copy of it. A model off
a sheet may also be repeated in a row or a grid from its panel's *Repeat*
rows; the tree shows it once, with its count beside it, *6 copies*. *Take out
of layout*, in the panel
or menu of a layout's model, takes that one out of its layout and leaves the model in the
job, in any other layout and wherever else this layout lays it; a setup that holds the layout stops naming the
model, and its picks on it go, where none of its places holds it any more.
*New layout* makes *Layout n* (the next number free) with one stock, *Stock
1*. *Duplicate* copies a layout with its stocks and its models, each where it
places it, as *name copy*, after it. *Delete* deletes a layout with its
stocks, its models staying in the job; each setup that holds it
beside other layouts loses the places that hold it, and the log names them.
A layout that some setup holds and nothing else is not deleted: its Delete
is greyed, and the menu and its panel say which setups hold no other, since
a setup must stand something.

Deleting a model deletes it however it is used: it is taken out of every
layout that places it (the log names each layout that loses it) and
every setup that names it among the models it
machines, with every pick on it (faces, edges and surface groups'
faces its operations picked, and a work zero picked on it, which goes back to
the design's own zero), and out of every stock that names it (a box placed
against it is placed against the rest it names, or, naming none, around the
layout's models; a sheet no longer lays it, nor its copies). Deleting a stock
takes it out of its layout; the models its sheet laid stand where their
transforms put them, one copy each, and the log names them. Either is one
edit, which one undo puts back whole, and the log says what was deleted and
what it was taken out of. A setup left with no model, or no stock, says so and
generates nothing until it has one again.

Renaming a model renames it in its layouts, the setups' lists of what they machine,
the stocks that name it and the fixtures that are it. Renaming a layout
renames every setup's place that holds it; a stock is renamed within its
layout, and the models its sheet lays follow it. Duplicating a model lays
the copy beside the original in each layout that lays it, along X by its
width and 10 mm (to the next whole millimetre), or on the same sheet with the
same copies and turns, and every setup that names the original among what it
machines names the copy too.

A result goes out of date when anything it was made from changes (the operation,
its tool, or where the part and stock sit), and says so. A changed operation
takes its toolpath with it, and every operation after it, since each cuts what
the ones before left: the run is cut back to the operations before it, still
drawn and ready to be kept, and the playhead comes back to their end. A change
to the part, stock or tolerance takes the whole run. A new setup name, or
another post for the machine that cuts it, changes no path, so the paths
stay; the setup is out of date until it is generated again, since its checks
depend on those. Another machine in its place, or the machine changed, is
generated again, since the checks and times depend on it: what the machine
cannot change is kept and read anew, and an operation it can change (one that
keeps the shank and holder clear, or feeds from the cut), and every one after
it, is worked out again. A machine renamed keeps every path. Its work offset and
how its programs are made into files change nothing it cut and leave it up to
date: Post writes them as the machine and the program say now.

An arranged sheet is laid out again, off the window's thread, whenever one of
its settings or models changes, or one of its models loads or is turned or scaled;
a newer change stops the one in flight. A change to a sheet is a change to the
stock, and where its models stand is where the part sits, so every setup that
uses that sheet is out of date and its whole run goes; setups holding other
layouts, and other sheets, keep theirs. Until the sheet is laid again, nothing that uses
it is generated or laid out again: the setup says *'sheet' is being arranged*,
and the view keeps the models where they were last laid. The last few
arrangements are kept by what they were laid from, so an edit undone or redone
finds how the sheet was laid at once.

## Properties

The properties panel only edits; what the tree and its menus do is not repeated in
it. With the Job row selected it is the job's: at its top the job's unit,
millimetres or inches, then its file and its tolerance, the **Log**
button under them, edged so that it reads as a button, and the tools in
it. In a job whose stock is a metal the tolerance's hint says its
default, 0.01 mm, is the metal's: a stock made a metal before the job has an
operation takes it, unless the tolerance is finer, and the panel says so.

- **Model**: a shape, as its file has it: its file, with a **Browse…**
  button under its name that chooses another file for it, as *Find it
  elsewhere* does for a file that is missing; units for an STL, the body
  of the file it is, and its size; which layouts it is laid in. Where it
  stands is each layout's, not its own.

  How its file is read is the model's, in every layout that uses it:
  **Rotation**, turns about X, then Y, then Z, about the file's zero, for a
  file drawn the wrong way up; **Quarter turn**, buttons *X +90°*, *Y +90°*
  and *Z +90°*, which turn the model 90° more about that axis as it now
  stands, so four bring it back (greyed while a formula sets the rotation);
  and **Scale**, the same every way, for a file drawn at the wrong size. The
  panel says under them that they apply in every layout that uses the
  model. They are `rotation` and `scale` under `[[model]]` in the job file.

  **Origin** is the point of the model a layout places: a layout's position
  puts it where it says, and a layout's rotation turns the model about it
  ([decision 0117](decisions/0117-a-models-origin.md)). It reads *As in its
  file*, with where the file's zero is on the model, until it is set. **On
  its box**, the work zero's small top view of nine points and its *Top*,
  *Middle* and *Bottom*, sets it to a point of the box round the model as
  it stands turned and scaled; **On the model**, *Pick a corner…*, waits
  for a click on the model in the view and takes the corner nearest it,
  a second click on the button stopping it. ↺ beside the row goes back to
  the file's zero. While the model is selected its origin is marked in the
  view with a dot. Faces and points picked on the model keep their place on
  it when the origin is set or changed. It is `origin` under `[[model]]`.

  **Face up…** and **Face down…** under them wait for a click on a flat face
  of the model in the view, and set its rotation so that face points up, or
  down, in every layout that uses it, a formula in the rotation replaced as
  typing a number would. A layout's model has its own *Face up…*, below,
  which turns it in that layout only.

  Under them, *Measured from above* gives what the model measures for
  choosing a tool, a row for each: *Tightest wall corner*, *Sharp wall
  corners*, *Floor corners*, *Tightest hollow curve* where there is one,
  *Smallest hole*, *Deepest pocket* and *Lowest point*, in the job's unit
  ([decision 0100](decisions/0100-a-models-measures.md)). They are the lines
  `camcraft job` logs, and [docs/jobs.md](jobs.md#what-a-model-measures)
  says what each means. They are of the model as its rotation and scale
  turn it, seen from above. A figure estimated from an STL's triangles says
  *about*. The model is measured in the background the first time its
  panel shows, which takes up to half a second for a large one. Until then
  the panel says *Measuring the model…*. The figures are kept until the
  model, its rotation or its scale changes.

  Right-click a model in the tree to
  duplicate it (see [The tree](#the-tree)). *Show in
  folder*, in the same menu, shows the model's file in the system's file
  manager: picked out in its folder on Windows and macOS, its folder opened
  on Linux, where no one command picks a file out in every file manager. A
  file that is gone has the folder it was in opened. **Add box**, in the
  Models row's + and its right-click menu, adds a box as a
  model with no file: its panel has *Size X*, *Size Y* and *Size Z* in place
  of a file, and the same transform. It is saved in the job (`box`), and is
  picked from and cut as a model from a file is: a board to flatten is a box
  the board's size, in a stock a little thicker.

  The same menu adds a cylinder, a tube, a cone, a sphere, a dome or a
  wedge as a model with no file. Its panel has its sizes in place of a
  file: *Diameter* and *Height* for a cylinder, *Outer diameter*, *Inner
  diameter* and *Height* for a tube, *Bottom diameter*, *Top diameter* and
  *Height* for a cone, *Diameter* for a sphere or a dome, and *Length*,
  *Width* and *Height* for a wedge. It has the same transform as any model.
  It is saved in the job as `shape`
  ([decision 0102](decisions/0102-shapes-a-job-makes.md)).

  A STEP file of more than one body, the parts of a thing drawn together,
  asks as it is added how to add it: a window names the file and how many
  parts it holds, lists each with the name it would be given and its size,
  and offers *A model for each part*, *One model* or *Cancel* (Esc and a
  click outside it cancel too, adding nothing). Each part is named by its
  body's name in the file where it has one that no model has, or else by
  the file's name and its number (*stool 2*), and is that body alone
  (`body` in the job file), where the file puts it. A file of one body asks
  nothing. Several files chosen at once ask one question each, in turn, each
  about its own parts: a cabinet and its drawer may want different answers.
  A model of one body says which it is (*Part: body 3 of 6, 'Leg'*), and the
  tree says so under the pointer. A whole-file model whose file holds
  several parts has **Split into its *n* parts** in its panel: a model for
  each, in its place in every layout, setup and stock that names it (a sheet
  gives each the copies and turns the whole had), as one edit. A face picked on
  it goes to the part that holds that face, the same face of it; a pick
  that cannot go exactly to one part refuses the split, with why in the
  log, and nothing changes: an edge pick (an edge may lie on two parts), a
  work zero picked on the model, the model used as a fixture, and a face
  that no part holds.

- **A layout's model**: a model where one layout places it, under a
  heading *Model*. Its name is its model's, and
  renaming it renames the model. Its transform: position, rotation and
  scale, uniform unless unticked, with a reset back to where the file puts
  it. One moved is placed again from its model loaded, not read again,
  and shown where it was until it is; a setup waits for it before
  generating. One on an arranged sheet has no position to give: its
  panel says *placed by sheet 'sheet'* in its place, its rotation and scale
  say which way up it stands, and its copies and the turns it may take (as
  the sheet, or its own) are on it, as they are on the sheet's panel. One
  off a sheet has *Repeat* under its transform: *Copies across* (along X),
  *Copies down* (rows along Y), and, where there is more than one copy,
  *Gap*, the space between one copy and the next, starting at 10 mm (0.5 in
  in a job in inches);
  each copy stands its size and the gap from the one before, and a stock
  round the models is round every copy. Under them, *Duplicate*, *Take out
  of layout*, and which setups machine it. Where the model
  itself is turned or scaled, the panel says so under its heading, for
  example *This model is already turned 90° about X and scaled 2×. What you
  set here is added to that, in this layout only.*

  **Face up…** and **Face down…**, in a layout's model's panel, wait for a click on a
  flat face of that model in the view, and turn the model so that face
  points up, or down onto the table: its rotation set to whole angles where
  the face is square to the file's axes, with no turn about Z beyond what is
  needed, a formula in it replaced as typing a number would. The model then
  sits where it did: its middle keeps its X and Y and its lowest point its
  height (a model on a sheet has no position, and the sheet lays it again).
  The face's own plane says which way is out in a STEP file; in an STL, the
  triangle clicked does. A curved face of a STEP file is refused in the log,
  and the view keeps waiting for a flat one. It is one edit to undo; what
  was typed into a field before the click is taken first, an edit of its
  own. While
  it waits its button is lit and the view says what it waits for; Esc, or
  the button again, stops it. Both are buttons, so Tab reaches them and
  Enter or Space presses them.
- **Layout**: its name, how many stocks and models it has, **Add model**, a
  choice of the job's models it does not hold, and *New stock*,
  *Duplicate* and *Delete* (greyed, with why under it, while a setup holds
  it and no other layout), and which setups hold it. Under *Tabs*, ticking
  *Leave tabs to hold the models* gives the layout tabs, which every
  operation of every setup holding it leaves
  ([jobs](jobs.md#a-job-file)): shape, width, height (from the lowest
  stock left where each stands), spacing round each outline, and whether
  holes and windows get them too. The view draws each tab's edges, wide
  and in the stock's grey, in every setup holding the layout and with the
  layout shown alone. The *tabs* box in the Display panel hides them,
  apart from the stock's outline. They appear once the model's
  outline seen from above is worked out, off the window, as they are placed
  round it. Each is drawn standing on the block as the setup starts; where
  an earlier setup cut round the model part way from the other side, the
  run stands it on the web that cut left, and the stock simulated shows
  it there. **Layouts**, the group, has *New layout*.
- **Stock**: one of its layout's, laid out as the tool library lays out a
  tool. Its shape is around models, a fixed box or an arranged sheet, and it
  is around, or placed against, its layout's models, or those of them it
  names. For a box, at the top is a
  drawing of the block (amber) around the models, from the top and the front,
  with its size under each view; below, the block's size, the size of the
  models it is around or placed against, and its corners in model coordinates.
  Then its fields: for a fixed box, one row per axis with the size, where it
  sits against the models and the offset; around models, one row per margin.
  A new fixed box is centred on the models along X and Y, and its bottom is
  level with theirs, so the models sit on the bed and the spare stock is
  above them.

  An arranged sheet ([jobs](jobs.md#a-job-file)) starts as a whole board,
  2440 by 1220 and 18 thick, or 96 by 48 and 0.75 thick in a job in inches,
  holding the models of its layout that no other
  sheet holds. At the top is a drawing of it from above, to
  scale: the sheet in amber with its border dashed inside it, the corner packing
  starts from marked, every copy's outline where it stands, holes too, in its
  model's colour, and a bar beside the sheet as far along it as the models reach.
  Under it, *14 of 16 placed · 1830 of 2440 mm used*, in the panel's units, and
  each model with copies left out, in red, worded as the checks word it (*'side':
  no room for 2 of 6*), the reason on hover; a click on one chooses that model.
  While the sheet is arranged again it is drawn faint, as it was last laid,
  with a spinner in the corner, and *Being arranged: drawn as it was last laid*
  under it; one never laid says *Arranging…*. A sheet waiting for its models to
  load says which in the drawing's place, and one that cannot be arranged says
  why, in red. Then the sheet's settings, a row each: size, corner, spacing,
  border, rotation (with its step), pack from, along and seat. Then its models,
  a card with a row for each: its colour, its model, how many of its copies are
  placed (red when not all are), a way to take it out; under them its model's
  size, X by Y by Z, one copy's, which is what the sheet's size is chosen
  against; and under that its copies and its grain, the turns it may take (as
  the sheet, or its own).
  Pointing at a copy in the drawing lights its model's row; pointing at a row,
  or choosing it, lights the model's copies in the drawing and in the view. Add
  offers no model another sheet holds, and says why when that leaves none to
  add. A model put on the sheet loses its position with the same edit, so an
  undo puts both back; one taken off it, or the stock made another shape,
  stands where its transform puts it. Spacing and border, and pack from and
  along, have sketches in their help.

  Every stock has a *Material* card under its fields
  ([decision 0061](decisions/0061-what-the-stock-is-made-of.md)). Not set,
  it says a run checks the chips against hardwood's chart, and offers the types to
  start from. The types, under *Type*, drop down under four headings: wood, boards,
  plastics and metals. Said, it has the type; for softwood and hardwood the
  wood, a species from the list with its density beside it, or a density
  typed in; for a steel its grade, *not set, using mild*, or one from the
  list ([decision 0083](decisions/0083-metals.md)); for aluminium or brass
  nothing more, a change to any metal dropping its species, density and
  grain; for the rest a density
  typed in or not; and for solid wood alone the grain, not set, along
  X, along Y or at an angle, with the angle's row when it is one. Plywood,
  MDF, plastics and metals have no grain to cut by: choosing one clears the
  grain, and a grain a job file gives one of them still shows, so that it
  can be taken out. A line under
  them says what a run makes of it, and an ✕ in its header says nothing of
  the material again. A grain given is drawn on the stock's underside in the
  view, faint lines along it, with the stock's outline, under the part and
  the paths where it is in nothing's way: a model's floor over it hides it,
  however thin. Only a grain finish's path depends on any of it, on the
  grain, which it lays its lines along: a change works out again a grain
  finish where the grain turned, and every operation after it, and nothing
  else. The setup is out of date, and made again it keeps every other
  operation's path and reads it anew, so *At the playhead*, *Colour by
  chip*, the analysis and the checks, CC238 and the walls against the
  grain, CC240, follow the new material.
- **Setup**: above its tabs, its **Layout**, the layout it cuts, so it is
  found where a person looks first. Holding one place, it is that place's
  own chooser, the same setting as the **Layout** on the place's card under
  Position: changed here, the place holds the new layout, one step to undo.
  Holding several, it says what they hold (*3 places: board ×2, lid*), a
  link that opens the Position tab, where each place's is chosen. Holding
  none, it says *none* and chooses the layout that stands at its first
  place, as Position does. Then, on tabs:
  - *Models*: **Models machined**, a card of the models of every layout it
    holds, each once, that it machines, each with a remove button but
    the last, since a setup machines something; a model taken out takes its
    picks in the setup with it, as deleting it from the job does. It holds
    at every place: a model machined is machined at each place whose layout
    has it, and with more than one place a line under the card says so. Add
    lists its layouts' others; **Select in view…** picks them in the view,
    where the other models show faintly. Under it, a line naming the stocks
    it is cut from (*Cut from Stock 1*), each layout's where it holds more
    than one. Then **Starts from**: *A fresh block*, or
    what one of the job's other setups left
    ([decision 0079](decisions/0079-material-beneath-the-top.md)). It offers
    only the setups the job takes: not the setup itself, not one that starts
    from it, however far back, and not one that does not hold the same
    layouts, each as many times. Set, a line under it says the setup is
    simulated, checked and played back from what that setup left of each
    block, and generated after it; where the job refuses the start, as after
    a place is added to one of the two, the reason is said there instead. A copy of a setup starts
    where its original does; a new setup, and the setting put back, starts
    from a fresh block.
    Then **Group by tool**, off by default: on, the operations are cut tool
    by tool where the order does not matter, so a tool that comes back
    later in the list is changed to once
    ([decision 0122](decisions/0122-group-operations-by-tool.md)). Each
    tool's operations keep their order, and an operation stays after any
    whose stock it reads or that cuts where it cuts. On, a line under it
    says the tree lists the operations in the order they are cut once the
    setup is generated; the run's note CC262 names what moved.
  - *Fixtures*, its count the number of fixtures
    ([decision 0080](decisions/0080-fixtures.md)). Its first line says what
    they are: *Fixtures are the clamps, screws, vises and jigs on the table
    during this setup. camcraft keeps the tool clear of them and fails a
    program that would hit one.* Then a card each: its name, which can be changed,
    and its shape. A box has its size along X and Y and its angle, a
    cylinder its diameter, a model fixture which of the job's models it is,
    any of them, the setup's own too, since it has its own position
    and rotation on the bed, from where its file puts it. A box or a
    cylinder has **X** and **Y**, each from the stock's left or right (front
    or back) side by an offset, at the stock's middle, or at a coordinate
    from the work zero; under an offset, in words, where it puts the
    fixture's middle (*its middle outside the stock*, *over the stock*, or
    *on the stock's side*), since a positive offset is out beyond the side
    and a negative one in over the stock; **Pick on the stock**, which stands its middle where
    the stock, or the table beside it, is next clicked in the view, its
    outline shown under the pointer, kept from the stock's nearer side and
    rounded to a millimetre (a sixteenth of an inch in a job in inches), so
    it stays on the stock when the work zero moves; and its **Top**, a height
    as an operation's are, 25 mm above the stock's top for a new one. Each
    has its **Clearance**, 5 mm unless changed. The angle, the top and the
    clearance are marked when changed and put back with ↺; the size and
    where it stands have no default, as in the job file. **Add** offers
    *Box* (a hold-down clamp, 50 by 25 mm, or 2 by 1 in in a job in inches),
    *Cylinder* (25 mm or 1 in across), the
    models the job takes, and *Model from a file…*, which opens the dialog
    that adds models and makes each file chosen a model of the job and a
    fixture of this setup, standing where its file puts it, laid in no
    layout and not machined; a STEP file of several parts asks first, as
    adding models does, and each part it makes is a fixture. The last one
    added is selected, and undo takes them away as it does models added. A new box or
    cylinder stands with its middle on the
    stock's left side halfway along it, so it is seen at once. Each card has
    **Duplicate**, the copy put after it and, where it stands against one
    side, against the other, as clamps come in pairs; and **Delete**. Each of
    these is one step to undo, named for the fixture and the setup (*add
    fixture clamp to setup top*), and a changed fixture puts the setup out
    of date. The card under the pointer, or holding the field being edited,
    is lit in the view, its fixture drawn in the amber of picked faces; else
    the fixture selected in the tree, whose card is brought into sight when
    it is selected. A fixture added, here or in the tree, is selected, so its
    card shows on this tab; picking one on the stock opens this tab too.
    Another tab chosen while a fixture is selected selects its setup. A
    model renamed or deleted says in the log which fixtures went with it.
  - *Position*, its count the number of places: its **places**, a card
    each, *Place 1*, *Place 2* and on ([decision 0091](decisions/0091-layouts.md)).
    A place is one spot on the bed where the setup stands a layout, one way
    up. Its card has the **Layout** it holds, chosen from the job's (another
    chosen, the place holds it the same way up where it was, and the setup
    stops naming models no place holds now); **As drawn** and **Turn over**;
    **Up (Z)**, which of the layout's faces is on top, and **Along X**,
    which quarter turn it then stands at; and its **Position**, X, Y and Z,
    how far its blocks are moved on the bed, in the job's unit. A position
    takes a number only: the job keeps no formula for it. The card's
    **Delete** deletes the place, never the last one (greyed, saying
    why); its **Duplicate**, and **Add place** under the cards (which copies
    the last place), add a place holding the same layout the same way up,
    moved along X so that its blocks stand 10 mm clear of the rightmost
    block of the setup, at a whole millimetre, put last (the order of the
    places is the order its copies are numbered in, and what a setup that
    starts from this one continues place by place). Both wait, greyed, until
    the setup's models have loaded, since the blocks must be measured. Where
    two places' blocks overlap seen from above, the setup is not laid out,
    the tab is flagged and the reason, naming both places, is said under the
    cards. Each change is one step to undo. A setup that starts from
    another has **Locate by** next
    ([decision 0125](decisions/0125-locating-a-block-turned-over.md)):
    *Edges*, touched off as any setup, or *Dowel pins*. On pins it asks
    **Pin**, the pins' diameter from the common sizes, those of the job's
    unit first, each said in the job's unit (*1/4 in (6.35 mm)* in a job
    in millimetres); **Fit**, how much wider the holes are; and **Into the
    spoilboard**, how far below the block they go. A line under them says
    which setup bores the holes, in which operation and how wide, and to
    touch off only Z, as the pins set X and Y; where the job refuses the
    pins, why, and where there is no room for the holes, how far apart they
    must be. The setup it starts from gets the operation boring them, first
    in its order, tagged *pins* in the tree; its panel says what it is for
    and that deleting it locates the turned setup by the edges. Both
    setups' views draw the line the block turns about and each hole, with
    the fixtures. Then work zero, chosen from a
    small top view of the box with a height, or picked on a model, with its
    offset folded away: one for the setup, on the bed; a point picked on a
    model that stands at more than one place is refused, and says so.

    **Where to touch off.** A new setup's work zero is at the bottom,
    front-left corner of the stock. The stock sits on the bed there, so you
    touch the tool off on the bed. The work zero goes back to that corner
    too when you change it from a picked point or the model's zero to the
    stock. Under the small top view, a line says where the zero is and where
    to touch off. For a setup set on dowel pins, the line says instead to
    set the block on the two pins, to keep the X and Y zero the setup that
    bored the holes left (and to copy it to this setup's work offset where
    the two differ), and to touch off only Z; the setup that bores the holes
    adds that they go into the spoilboard, so leave it in place until the
    turned setup is cut. Check the Height before you touch off, because the
    two mistakes are not alike:
    - A program zeroed on the bottom but touched off on the stock's top
      cuts in the air, a stock's thickness too high. Nothing is harmed.
    - A program zeroed on the top but touched off on the bed cuts a stock's
      thickness too deep, through the stock and into the bed.

    A job file that leaves the work zero out uses the model's zero, as
    before.

    Every program posted says, under its header, where its work zero is and
    where Z0 is against the bed and the top of the stock, the same words the
    command line's post writes, for example `(Z0 is on the bed, under the
    stock. Touch off Z on the bed.)`. A setup set on dowel pins says
    instead that X and Y stay as the setup that bored the holes left them,
    and to touch off only Z; the setup that bores them says to leave the
    spoilboard in place.

  Above the tabs, a line names the machines it is cut on, each a link to its
  panel, or says that there is none, with a link to NC programs; and, where it is
  cut on more than one machine, which machine's run the view shows,
  chosen with *as run on* at the right of the dock's line. Above that line,
  at the panel's top, is where the setup stands, as its dot says it
  (*passed its checks, with warnings*), with **Checks** beside it.
- **Machine**, a row under NC programs: what holds for every program on one
  machine. Its name, which the machine library changes, and under it four cards:
  - *Machine*: its *Post processor*, which its programs are written with
    ([decision 0081](decisions/0081-the-post-is-the-machines.md)), shown
    read-only, as it is set on the machine in the machine library. Under it a
    line says whether the machine follows the library's, with **Show in machine
    library**, where it is edited; or, for a machine of the job's own or one no
    longer in the library, **Open machine library**. **Change machine…** cuts the
    same setups on another of your machines, or a new one, in its place, keeping
    what the programs say; not one the job has already
    ([decision 0077](decisions/0077-jobs-follow-their-libraries.md)).
  - *Tools*: each tool its programs cut with,
    in the order of their numbers, with the operations that use it. Its number
    is the machine's tool table's where the machine has the tool loaded, and
    otherwise one the job gives it and keeps. A number typed here, or
    set by **Replace…**, is for this job only, in every program on the
    machine: a line under it says so, *T5 is set for this job only*, and ↺ takes
    it back. The number is typed, not dragged or stepped, as one passed on the
    way may be another tool's. Nothing here changes the machine library. Something other
    than a whole number from 1 is kept in the field, said so, and not taken.
    Two tools under one number are an error, said under both. Where the
    machine has a tool table and its controller uses tool numbers, a line says
    how the tool stands on the machine: loaded under that number, loaded under
    another, not in the tool table, or that the number is now another tool's.
    Saving drops a number for a tool the job no longer uses
    ([jobs.md](jobs.md#tool-numbers-on-each-machine)).

    **Replace…** puts another tool in the job instead of that one
    ([Replacing a tool](#replacing-a-tool)). Where the machine now has another
    tool under the number, and that tool is in the tool library, **Replace with
    it…** does so with that tool. camcraft never changes a tool by itself.
  - *Files*: its *Programs*, one file for each setup
    (every operation in one file with the tool changed inside it), one for
    each operation, or one for each tool (a file for each run of operations
    with one tool, in the setup's order, `top-01-T1`, `top-02-T2`, for a
    machine whose tools are changed and zeroed by hand between files);
    and *Post automatically*. Where the machine's post cannot change tools
    inside a program (`grbl`, whose control takes no jog while stopped for a
    tool, and `cutcontrol`, which has no tool change) and one file for each
    setup would hold more than one tool, Post is greyed and the program's panel
    says *You cannot post yet* and why: write one file for each tool. Such a
    machine starts with one file for each tool; changed for another, its
    *Programs* follow that machine's start while you have not changed them.
  - *Setups*: each setup of the job, ticked where the machine cuts it. Each ticked
    one is a program under the machine in the tree.

  A job made new in the app starts on your machine where the machine library
  has one and no more. With none or several it has no machine until you choose
  one. A setup added is cut on every machine that cuts every other setup, and on
  none else.
- **NC program**, a row under a machine, headed by the file it writes.
  First where it stands, a dot and a sentence saying why where the
  app knows (not posted yet; up to date; out of date, and what changed;
  not on disk or changed on disk, and which file; not known yet, and what it
  waits for), with **Post**, which writes it into its folder, **View G-code**,
  which shows it in the dock ([The program](#the-program)), and **Show in
  folder**; where Post cannot write it, it is greyed, with the reason under the
  pointer, and, where there is something to write (it is not up to date), said
  under it too (the setup not generated for the machine, or out of date; a job
  not saved, whose folder is found from it). Then the *Work offset* the setup
  is cut at on this machine, the *Folder* its files go into, beside the job
  file unless **Choose…** puts it elsewhere, shown cut in the middle where it
  is long, whole on hover, with **Beside the job** to put it back; its *File name* (letters, digits, `-` and `_`;
  a new one is the job's name and the setup's, `bowl-Setup-1`, from when the job
  is first saved, and follows either as it is renamed until you type another or
  post it; left empty, the setup's own name); *Writes*, the names of the files
  Post writes, named as posting names them, the first four and how many more; and
  its *Operations*: *All*, those added later too, with **Choose…** to tick them
  one by one, the list shown wherever not all are written. **Go to …** selects the
  setup itself, and **See it run on …** also shows its run on this machine.
- **Operation**, on tabs: *Tool* (the tool and its feeds and speeds), *Geometry*
  (the machining boundary: the stock, the part's bounding box or silhouette,
  or picked faces and edges; *Tool position* against it; an additional
  offset. For a 2D profile or pocket, the outline it cuts round or clears (the
  part's silhouette or picked faces and edges) and whether a profile cuts
  outside, inside or on it. A facing's is the *Stock offset*, how far past the
  stock it faces all round, and under it *Left*, *Right*, *Front* and *Back
  padding*, each how much more past that side (−X, +X, −Y, +Y); negative
  leaves that much of the side standing, the cutter going to it and no
  further, and a corner between two such sides keeps a fillet of the tool's
  radius, which the checks' CC206 shows where it is if it stands over the
  part; the view draws what is faced, or says which padding leaves nothing. Choosing picked faces and edges with none picked
  starts picking in the view at once: click faces, then **Done** or Esc; their
  cards' **Select in view…** picks more later. New operations start on the
  part's silhouette: the finishes laid over the part with the tool's centre
  on the boundary; adaptive, pocket clearing, contour, ramp and flat with the
  tool outside it, offset by the tool's diameter, a channel two tools wide. Under it, a 3D
  finish has its *Surfaces*: *Model*, machine or
  avoid, for every face in no group, then a card for each group of faces
  picked in the view, machined or avoided, with its offsets: *Extra on walls*
  and *Extra on floors* on a group machined, *Clearance beside* and *Clearance
  above* on one avoided, each on top of the operation's stock to leave. **Add
  group** starts one doing the other of what the model does, and starts
  picking its faces at once, as a boundary set to picked faces does: a group
  with none is refused until it has some. While the tab shows, the view tints
  every face by what the operation does to it, and the group being picked
  into as picked; with no group and the model machined, nothing is tinted.
  Roughing and 2D operations take no groups; flat gives an avoided flat no
  passes at all; a V-bit or chamfer mill keeps clear of faces avoided, but
  cannot cut a machined group given stock to leave of its own), *Heights* (clearance, top and bottom,
  drawn in the view as planes), *Passes* and *Entry & travel*, in three
  sections, *Entry*, *Leads* and *Between cuts*
  ([decision 0137](decisions/0137-what-each-operation-tab-holds.md)): *Lift to*,
  just clear of the stock or the Retract height, the first going from one part
  to another at the Retract height all the same; *Rapid clearance*;
  *Stay-down distance*; and the vertical lead radius or the ramp angle;
  how a pass is entered, where the strategy offers a choice (flat's ramp along
  the ring or plunge, a new one plunging); a
  profile's level lead arcs on and off each ring, their radius, sweep and
  straight run. *Passes* has *Reorder passes*, the nearest next, and *Allow
  reversing*, greyed where the operation cuts both ways and so takes each pass from its
  nearer end anyway ([decision 0034](decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)),
  neither on scallop, which keeps its field's order
  ([decision 0035](decisions/0035-scallop-over-every-slope.md));
  one left out says what the strategy's default comes to for the tool). A new
  operation starts with its defaults, as expressions where they follow
  the tool ([decision 0020](decisions/0020-defaults.md)): its stepover (the
  tolerance's cusp with a round end, a quarter of the diameter with a square
  one; 0.6 of it for pockets, 0.3 for flat, 3D adaptive's *Width of cut*
  the width at which its stepdown takes the cross-section of a full-width cut
  a quarter of the tool deep, no more than 0.4, and 2D adaptive's 0.4,
  facing's 0.7 of the flat of the end), its stepdown (adaptive's
  `Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)`, a pocket's
  `Math.min(tool_fluteLength * 0.75; tool_diameter * 0.1)`, a profile's three
  quarters of the flutes), its plunge feed a third of the cutting feed and its
  ramp feed the plunge feed; a tool with no flute length is taken to have two
  diameters of flutes. In a stock of metal it starts as the metal wants
  ([decision 0083](decisions/0083-metals.md)), and a line under the
  strategy says so: into the stock down a helix, or a ramp where it has no
  helix, no steeper than the metal's ramp; 0.2 mm left by roughing; and
  roughing conventional where the setup's machine says to rough so. These
  are written into the job, as every default the app gives. A number typed over one, or
  a preset's, takes the expression's place; ↺ brings it back. A preset's
  stepdown is how deep its bit may cut full width: for adaptive it does not
  set the depth, which stays as deep as the flutes allow, but how deep a
  lap of its slots and helixes goes, 3D adaptive's load, the width at
  which its stepdown takes that full-width cut's cross-section, and its fine
  stepdown, on for a new 3D adaptive, so what it leaves over a slope for a
  finish is no taller than that cut
  ([decision 0064](decisions/0064-how-deep-and-how-wide-adaptive-cuts.md)). Scallop's stepover starts as parallel's, and its *Passes* has climb
  (a new one's), conventional or both ways, outside in or inside out (from the edge of a
  hole or a face avoided, where there is one), and its *Geometry* the *Slopes* it finishes
  between, walls included, as every finish with slopes has. A 3D spiral's, one continuous spiral over the
  part whose turns follow its edges and are ovals round the middle of a
  floor (one for each separate part, or piece of a part, above the Bottom), has a *Maximum stepover* in place of the stepover (parallel's to
  start: no two neighbouring turns are farther apart, and where two edges
  come close together they are closer, as its sketch shows), a *Direction*
  that is its way round seen from above, *clockwise* or *counter-clockwise*
  (with the usual clockwise spindle, counter-clockwise climbs walls round a
  hollow and cuts walls round a boss conventionally, clockwise the reverse,
  and a counter-clockwise spindle swaps them; each choice says which on
  hover), since it goes round one way only, and middle out or outside in; no slopes,
  its *Geometry* the boundary with no surfaces, and no
  reordering, since each spiral is one pass, cut in a fixed order. The grain
  finish's *Passes* has the 3D spiral's direction, a *Maximum stepover*, and
  its *Lines on slopes under*, the slope below which it cuts lines along the grain and above
  which spiral turns; it has no surfaces, and is refused where the stock
  gives no grain (CC113). Contour's has the same directions, by depth or by area, and
  the slopes, and it has *Levels*, Top and Bottom but no stepover,
  and *Finishing passes* (how many, their stepover, the last one's feed, and
  *Repeat last pass* for a spring pass);
  ramp's climb or conventional, *Levels at flats* and the slopes, with
  *Levels* (how far down each time round) and the ramp angle on *Entry & travel*;
  pencil's both ways, one way or other way, its *Bitangency angle*,
  *Overthickness* and *Passes each side*, with the stepover between those
  passes;
  project's both ways, one way or other way, its *Axial offset* and the
  slopes, and no stepover, its *Geometry* the boundary and the edges it
  follows, which cannot be its boundary too;
  morph's both ways, one way or other way and the slopes, with its stepover
  (parallel's, the most a pass is from the next), its *Geometry* the boundary
  and the two curves its passes are laid between;
  flat's climb or conventional and outside in or inside out, with Top and Bottom
  keeping it to the flats between. Spiral's and radial's have a *Center* (the
  boundary's middle unless given), inner and outer radii and the slopes; a
  spiral goes both ways, as a new one starts, climbs or cuts conventional,
  outside in or inside out, and spokes have their angles and go both ways,
  outward or inward. A morphed spiral's has a *Center* (the point furthest
  inside unless given), both ways, climb or conventional, its order and the
  slopes. Adaptive's *Passes* has a *Minimum corner radius*, climb,
  conventional or both ways, by depth or by area, and *Levels at flats* with its
  *Smallest step to a flat*, and no *Largest drop while cutting*; under *Levels*,
  *Extra levels on shallow slopes*, ticked, with its *Closest extra levels* and
  *Widest terrace*, and *Minimum depth of cut*; its levels are spaced evenly, and by area each
  area gets each slab's level and then its fine levels up the wall before the
  next slab down. Its *Entry & travel* has *Enter closed pockets* and, ticked,
  *Slot clearing*, and the *Stay-down detour*,
  *Stay-down clearance* and *Stay-down lift*; its *Geometry* has *Rest machining*
  and, ticked, *Ignore stock less than*; pocket clearing's climb or conventional, *Levels at flats* and the
  shortest ring worth cutting. A 2D operation's *Passes* has climb
  or conventional; a profile has no stepover. A 2D pocket and a profile
  beside its outline have *Finishing passes*, as contour has. *Levels*
  is ticked to step down in levels, then the stepdown: unticked cuts the bottom
  in one pass. Profiles and pockets start ticked at 2 mm, facing unticked, and
  pocket and adaptive clearing always cut in levels, so cannot be unticked; parallel,
  bore and drilling have none (a drill has its pecks, a bore its helix), and
  drilling has no *Largest drop while cutting*: a drill's feed down is its own. A bore's
  *Passes* has *Use ramp angle*, ticked, and the helix's *Angle* or, unticked,
  its *Pitch*; a bore's and a circular's have climb or conventional, *Multiple
  passes*, ticked, with the *Number of passes* and their stepover, and
  *Repeat last pass*. A circular starts with *Levels* ticked at a
  millimetre, with *Even stepdowns* under it; a bore's *Finishing passes* has
  only its stepover. Their *Entry & travel* has the leads, with *Lead to center* under
  them, and neither a ramp nor a stay-down distance: each pass comes down its
  lead and lifts out after. A thread's *Passes* has its
  *Pitch*, the thread mill's to start, *Pitch diameter offset*, *Threading
  hand*, climb or conventional, and *Multiple passes*, ticked, with the *Number
  of passes* and their stepover; no stock to leave, levels,
  smoothing or shaft and holder. Its *Entry & travel* has the leads without their
  vertical arc, with *Helical leads* under them, and *Lead to center*; it lifts
  to the Retract height between holes. A slot's *Passes* has *Backoff distance*, *Repeat last pass* and
  *Preserve order*; it has *Levels* (a millimetre when ticked) and only a floor's stock to leave; its *Entry & travel* has
  the ramp angle, the *Maximum ramp depth*, how far its ramp back
  and forth along the slot goes down there and back (half each leg; a tenth of
  the tool without levels), and how far over the Top it starts, *Ramp
  starts above Top*. A tool narrower than the slot leaves its walls.
  A trace's *Geometry* has *Sideways
  compensation* (on the curve, left or right), and its *Passes* *Axial offset*, *Pass extension*,
  *Maximum angle*, *Repeat last pass* and *Preserve order*; under *Levels*,
  the *Number of stepdowns*, by depth or by curve, and *Both ways*. Its
  *Entry & travel* has *Keep tool down*, with the stay-down distance under it, and
  *Lead-in* and *Lead-out*, with the vertical lead radius under them; its *Heights*
  only the clearance and retract heights. A 2D chamfer's *Passes* has *Chamfer
  width*, *Chamfer tip offset*, *Chamfer clearance*, *Finishing overlap* and
  *Preserve order*, and no stock to leave or levels; its *Heights* only
  the clearance and retract heights, and its *Entry & travel* nothing of its own. An
  engraving's *Passes* has *Depth*, unset to start, 0.95 of how deep the
  tool's flank reaches, and *Sharp corner angle*, then *Levels*
  (a millimetre when ticked) and *Smoothing*; no stock to leave, slowing in
  corners or shaft and holder. Its *Heights* are only the clearance and
  retract heights, and its *Entry & travel* nothing of its own: it lifts between
  shapes. 2D
  adaptive's *Passes* is 3D adaptive's less what a 2D pocket has no use for:
  *Minimum corner radius*, climb, conventional
  or both ways, by depth or by area, the *Width of cut*, and *Levels*,
  unticked to start, with *Even stepdowns* under it; its *Entry & travel* has *Slot
  clearing*, the *Stay-down detour*, *Stay-down clearance* and *Stay-down lift*, and its *Geometry*
  a 2D pocket's outline. *Stock to
  leave* is ticked to leave any (starting at 0.5 mm, 0.2 mm in a metal), then its
  wall and floor amounts, negative to cut past the part; the floor follows the
  wall until it is given its own. A drill has none, and a profile on the
  boundary only a floor. Every strategy but drilling, bore, circular and thread,
  whose moves are arcs already, has *Smoothing* at the
  foot of *Passes*, ticked to fit arcs and longer lines, then its tolerance,
  the job's unless given. All of those but adaptive clearing (3D and 2D),
  the 3D spiral, the grain finish and engraving have *Slow down in corners* on
  *Tool*: ticked, then the turn and the arc it slows at (*Slow at turns over*,
  *Slow on arcs under*), the *Slow-down distance* and the *Corner feed*, each
  saying its default, and whether only
  inner corners are slowed. Below *Smoothing*, where the setup's stock gives a
  grain and is not a metal, every strategy that finishes a surface has
  *Grain*: *Use grain direction*, *for less tear-out*. Ticked, it feeds the
  finish slower where it cuts against the grain. On a contour, a 2D profile
  or a 2D chamfer, it starts each pass round a wall on long grain and cuts
  first the corners where the edge would leave end grain. On a finish set
  to cut both ways, it turns the passes so they climb where they cut
  against the grain: a ring goes the way round that climbs more of it, and
  a stretch still cut conventional there is cut on its own, backwards
  ([decision 0107](decisions/0107-a-finish-cut-both-ways-climbs-against-the-grain.md)).
  Under it, *Feed against the grain* is the feed
  on the worst stretch as a percentage of the cutting feed, 50 unless given
  ([job guide](jobs.md), decision 0097). On a stock with no grain the
  section is not shown; a job that has the switch on there is warned
  (CC255). The Analyze tab's grain row then says
  how much of the length against the grain was eased, its mean set feed,
  by the percentage alone and as cut, and how much the chip's floor held
  faster; and where the walls were ordered, how many passes were started on
  the side most along the grain, how many of their outside corners were
  weak and how many of those were cut first. Where a finish that cuts both
  ways was turned, it says how many rings and passes were turned, how far
  was cut backwards and in how many stretches, and how much of what was cut
  conventional against the grain is still cut so. On *Tool*, every 3D strategy, the 2D
  chamfer and drilling have *Shaft and holder*: off, pull away (finishes over the part only), trim
  (*skip holes* for drilling) or fail, then the shaft and holder clearances.
  Tabs are the layout's, on its panel. A setting that only counts while another is on
  hangs under it, indented with a guide down its left. Any number of an
  operation's can be worked out from a formula instead, as any number of a
  stock's, a model's or a setup's can ([Formulas in fields](#formulas-in-fields)).
  Which rows a
  strategy shows is the job's to say (`StrategySpec::uses`), as is which
  settings it reads. Where generating it stands is the dock's to say, and
  the tree's ([Running and checking](#running-and-checking)). The strategy is fixed once the
  operation is made.

## Variables

A job's variables ([jobs](jobs.md#variables)) are names given a number or a
formula, `stock_height` 1.5, `depth` `(stock_height - 1.2) / 2`, that any
number field of the job can read. Selecting the Variables root, or one
variable, shows them all as a table to edit in place: each one's name, its
value in all the room the panel has beside it, × to delete it, and under the
value what it comes to (a length in the job's unit, a plain number plainly)
and how many formulas read it, which are listed on hovering. The one
selected is lit; the keyboard in a row selects it. Tab goes from a name to
its value to the next name, past the ×, and after the last to *Add
variable*, which puts the keyboard in the new one's name.

The name and the value are fields as every other is: what is typed is taken
on Enter, which keeps the keyboard in the field, or when the field is left,
and Escape puts back what it held. A name that cannot be used is refused
with why; renamed, every formula that reads it reads the new name. A value
that is plain arithmetic (`2 * 5.125`) is taken as its number. One that reads
a name opens wide, as a formula in any field does
([Formulas in fields](#formulas-in-fields)), with the names it may read
listed under it and what it comes to now; one that reads a name no variable
has, reads itself, or cannot be worked out is refused, and says why. One
that cannot be worked out after all, as a loop of variables reading each
other, says why in red under its row, naming those in the loop.
Deleting a variable that formulas read asks first, listing each (*stock
'block', margin.2*); they then cannot be worked out, and keep the numbers
they last came to. Each of these is one step to undo, named for the variable.

The job's unit is the unit the job is shown and read in: its panels' fields,
the view's readouts, the dock, and a number without a unit in a
formula. It is chosen at the top of the Job panel, millimetres or inches,
and said beside the Job row at the top of the tree.
The file and the programs stay in millimetres, so the choice changes nothing
in the job: changed, the old unit is written into each formula and variable
that read a number in it (`stock_height - 6` becomes `stock_height - 6mm`,
the variable `6` becomes `6mm`), every formula is worked out before and
after, and the log says how many now carry their unit, with one. Where any
would come to something else, the unit is not changed, and a line under the
choice names each such formula and what it would come to. A new job starts
in Settings' *Units for new jobs*; a job opened keeps its own. Changing it is
one step to undo.

## Formulas in fields

Every number field of a stock, a sheet, a model (and of it in a layout), a setup's work zero
and an operation can keep a formula for the setting it edits; each number of
a row of several (a position's X, Y and Z, a height's offset) keeps its own.
A place's position and a fixture's fields keep none.

- **At rest**, a field keeping a formula shows what it comes to, in the unit
  the app shows, with an *ƒ* before it. Hovering it shows the formula and
  what each name it reads comes to. It does not drag.
- **Typed into**, it holds the formula's text. While a formula is typed into
  a field, one it had or one begun by typing a name, the field opens over the
  form as wide as the panel has room for, the rows around it staying where
  they are. Under it are listed the names it may read, narrowed as letters are
  typed: the job's variables first, each with what it comes to, then what the
  field may read (an operation's tool and settings, the tolerance), then the
  functions. Up and Down move in the list, and Tab or Enter put the name in;
  after that Tab and Enter do what they always do. Escape closes the list,
  and pressed again puts back what the field held. With the list closed, Up
  and Down step a plain number and do nothing to a formula. Under the list is
  what the text comes to now, in the job's unit, or why it cannot be worked
  out, and which unit a number without one is in: the job's.
- **Nothing reaches the job until it is taken**, on Enter or as the field is
  left. Plain arithmetic (`11+15/16`) is taken as its number, in the job's
  unit. A formula that reads a name is kept where it can be worked out. One
  that cannot be read, reads a name no variable has, or comes to a value the
  field does not take is refused: the text stays, the reason shows (*there is
  no variable 'stock_hieght'*), and the setting keeps its value. Where the
  only trouble is one name no variable has, *Make it…* makes that variable,
  asking its value. A field that can keep no formula refuses one with why: a
  tool in the library, which has no variables; a setup's place, a fixture or
  a surface group, each one of a list, whose number in it changes when one
  before it goes.
- **A formula kept that cannot be worked out** (a variable it reads deleted)
  leaves its field showing the number it last came to, marked as refused text
  is, with why under it, and the thing it belongs to red in the tree; a setup
  that starts from it says why it cannot be generated.
- **The field's menu**, by a right-click, Shift+F10, or a click on its *ƒ*:
  *Make a variable from this…* (a name asked for, checked as it is typed; a
  length is written with its unit, `38mm` or `1.5in`, anything else as the
  number it is) makes the variable and the field reads it; *Insert variable*
  puts one in at the cursor; *Remove the formula* ends it, keeping its value;
  *Back to the default* where the setting differs from it; and *Leave it out*
  where it may be left out.

A number typed over a formula ends it, keeping the number.

## Help on hover

Hovering any field, its label or the field itself, pops up its
name, a sentence or two on what it does, and for many a small sketch with the
dimension it sets in amber: stepover between two passes, the four heights through
the stock, a tool's stickout. It covers every panel, the tool library, settings,
the Display panel, and the dock: Simulate's stops, *At the playhead* and the
analysis. The text lives in `crates/camcraft-ui/src/help/topics/`, one file per panel,
with the rules for writing it; the sketches are painted, not pictures, in
`crates/camcraft-ui/src/help/figures/`. Every form row goes through `widgets::row` or
`widgets::field_label`, which take a topic, so a field cannot be added without
its help. Tests hold each topic to 160 characters and each sketch inside its
frame; the `help_popups` snapshot lays them all out to look over.

## Picking in the view

Every model has faces, edges and corners: the file's own B-rep faces for STEP,
faces found from the triangles for STL (`camcraft_geom::topology`). The view
picks only while a slot is armed by its button in the panel (**Select in
view…**); otherwise a click does nothing. Hovering lights what a click would pick,
and a slot being picked into brings its tab forward. Choosing another tab stops
picking. Legends under the picks name what the view draws. On an arranged
sheet, or where a setup stands a layout at several places, a click on any
copy of a model picks the model's own face, edge or corner: one pick, the same
whichever copy was clicked, drawn on every copy and cut on every copy. A work
zero picked on a model that stands more than once is no one place, and is
refused.

- The work zero takes a corner, a round edge's centre or an edge's middle on a
  model, or a corner, edge or side of the stock.
- An operation whose boundary is a selection takes faces and edges, which keep
  parallel finishing and pocket clearing to their outline seen from above.
  Edges are only ever cut round in loops, so a click takes the whole loop the
  edge goes round: the edges joined to it end to end at its height, taking at
  each corner the one that turns least. An edge of a pocket's floor or of the
  part's outline takes all of it, however its faces are split (a chamfer in
  strips still gives the outline), and a hole's rim is its own loop. An edge
  that is not level is taken alone. A click on a loop all picked takes it out.
  The panel lists each loop once. Picks and boundaries the part hides are drawn
  faintly through it.

Any boundary but the stock's is drawn in the view at the stock's top. It shows
the boundary as chosen (wide), where the tool's centre may go against it (thin),
and, hatched, what the tool cuts outside the part. The tool goes against it in
one of three positions, *Tool position*: *centre on boundary*, *inside
boundary* (the whole tool inside it) or *outside boundary* (the whole tool
outside it, its edge on it). A positive offset moves the boundary out, or in
with the tool inside the boundary. Choosing the part's bounding box or
silhouette with the tool outside the boundary, when the offset is 0, sets
the offset to the tool's diameter. That clears a channel two tools wide round
the part, where an offset of 0 would only touch its walls.
- A drilling operation takes holes by their round top rims, and optionally their
  bottom rims. Each hole is drilled down to its own bottom, where its round wall
  ends: a blind hole to its
  floor, a through hole to the part's far side. A picked bottom rim takes its
  hole there instead, and a Bottom height set takes every hole there. Its
  Passes tab has *Pecks by depth* (each hole as its depth needs: in one go
  to 3 diameters, chip-breaking pecks to 5, out of the hole past that),
  *Peck* (how deep each goes; one diameter where pecks are by depth),
  *Break through* (a hole through drilled past its far face by the drill's
  point and this much more; 1 mm in a new drilling), *Spot* (only spot each
  hole, to this width at its top) and *Dwell* (a pause at each bottom). A
  new drilling in a metal pecks by depth, and the panel says so under its
  defaults ([decision 0083](decisions/0083-metals.md#stage-7-as-built)).
- A bore or a circular takes faces: the round wall of each hole or
  boss, which it cuts from the wall's top down to its bottom, inside a hole and
  round the outside of a boss. The faces of one wall, as a file often splits a
  cylinder into halves, are taken together: one is enough where it runs the
  wall's whole height. Its *Geometry* has no edges to pick. A thread takes the
  same, a hole's wall alone, and threads it from the wall's bottom to its top.
- A slot takes the edges round each slot's floor, a click taking the whole
  loop as for a boundary, or its floor as a face. Each slot is cut from the Top
  down to its own floor.
- A trace takes edges, open or closed, in chains: a click
  takes the edge and the edges running on from it without a corner, either way,
  so a hole's rim in halves, or an outline rounded all the way round, comes
  whole, and a square outline a side at a time. The panel lists each chain once.
  Picked edges that meet end to end are followed as one curve.
- A 2D chamfer takes edges or faces. A click on an edge takes the loop it lies
  in, as for a boundary, or where it closes none the edges running on smoothly
  from it, as for a trace; a face's every edge is chamfered, its outline and the
  rim of every hole in it, and is drawn so.
- An engraving takes the shapes it engraves: the edges round each one's rim, a
  click taking the whole loop as for a boundary, or its floor as a face, whose
  edges are its outline and are drawn so. A loop inside another, an island's
  rim, is part of the shape's outline.
- A surface group takes faces. A face is in one group of an operation: a
  click on one in another group moves it into this one, and a click on one in
  this group takes it out. A row under the pointer lights its face.
- A 2D profile, pocket or 2D adaptive takes faces and edges as what it cuts
  round or clears.
  The view draws that boundary (wide), each piece of it at the height of what is
  picked in it so it lies on the picks, or at the stock's top with nothing
  picked, and, hatched, what the tool cuts away: a band beside it for a profile,
  outside, inside or on it, all of it for a pocket.

## Running and checking

A setup is generated by itself, off the window's thread, exactly as `camcraft
job` runs it, from the job as it is on screen, saved or not: as soon as its
models load, and again as soon as editing it settles, a moment after the last
change, or longer while a field is still being typed in. What still stands is
kept: every operation made before and unchanged since, up to the first changed
one, with the stock it left. That one and every one after it are made
again, since each cuts what the ones before left; but one unchanged itself
only links again, over the stock as it now stands, the passes it found from the part,
kept by what they were found from, so an edit undone or an operation moved
finds them too ([decision 0017](decisions/0017-what-a-run-keeps.md)). Every
open job's setups are generated at once.

Within a setup, every operation's passes that are worked out from the part alone
are worked out at once, each on a thread of its own; pocket clearing, and
adaptive clearing with rest machining, which clear what the operations before
them left, wait for them. Each is then linked
over the stock and cut into it in order, so the result is the same as one
after another. Generating takes every core but one, which keeps the window
drawing.

While it runs, half a second in, it fades in over the foot of the 3D view
([Simulate and the dock](#simulate-and-the-dock)), on a dark band so it
reads over whatever the view shows: a thin bar for everything generating,
its percent and for how long, and a line saying what is being done (*Setup
'top': 2. finish 25% · cutting. 1 more is waiting its turn.*). Under them,
where more than one setup is generating or waiting, or while the pointer is
over the band, or after its arrow was clicked, there is a row for each
setup, up to four (fewer where the view is low), split into its operations,
each an equal share; the rest are counted under them. An operation made, or kept from the run before (drawn quiet), is
full; the one in work fills as it goes and is named at the row's right with
its percent and whether it is working out its passes or cutting them; the
others' names are in their segments where they fit, and on hovering where
not. While a setup lays out its models and stock nothing yet measures it,
and its bar says so rather than show a number. A setup waiting its turn
says for which. Once all is generated the band stays a moment at full,
then fades out; a run stopped or failed goes at once, the dock's line
saying *Stopping* while its work winds down, or why it failed. **Stop**, at
the dock line's right end where *Generate* is when nothing generates, stops
it, or **Stop all** where more than one shows, which stops those waiting
too; each setup's row has its own Stop where there is more than one. A
row's Stop is always wholly in sight at its right end. Where the view is
narrow, the row's bar gets shorter first. Then the setup's name is
shortened, and hovering it shows it whole. Then the words saying what it
is doing go. The band takes the pointer only on its arrow and its Stops: a drag that starts
on it turns the view, and a click on it reaches the view under it. The
dock itself never changes its size or what is where while generating. The tree says
the same on each row being worked on, the setup's and each operation's, a
thin bar with the percent, or *verifying* and *checking* once its
operations are made; an operation waiting for those before it has a hollow
dot that says so. Each operation's passes are drawn as they are found, in a
quieter green than a cut, and the operation itself as soon as it is made,
before the rest are; the playhead stays where it was.

A setup that starts from what another left is generated after it: while the
setup it starts from is generating, not generated, out of date, stopped or
failed, it waits, and the tree says what for (*waits for 'top'*), as the
dock does beside the setup it waits for. Asked for with **Generate again**, it generates that setup first,
where it needs it, and follows. A change to that setup puts it out of date
too, and stops it if it is generating; it stays drawn, out of date, until
it is made again from what that setup leaves now. A change to it alone
leaves the setup it starts from as it is. Where that setup did not pass its
checks, it still runs and plays back from what it left, but fails CC116
and is not posted ([docs/jobs.md](jobs.md)). Deleting that setup starts it
from a fresh block, and the log says so; renaming it is followed. Where that
setup has none of its operations turned on, it has nothing to generate, so
there is nothing to start from: the setup does not wait for it, but cannot
be generated, the tree saying *'top' has nothing to generate* and the dock's
line and the panel why, until one of them is turned on or the setup starts from a
fresh block.

A change to a setup that is being generated stops its run from the first
operation the change touches: the ones before it go on and are kept, and the
rest are generated again once editing settles. **Stop** (in the dock, or the
setup's menu in the tree) stops it outright; what it made
stands, and it is generated again once it changes, or with **Generate again**.
A run that fails marks the operation it failed at and is not tried again until
the setup changes. Generating by itself can be turned off in Settings; then a
setup is generated only when asked: **Generate** on the dock's line, or
*Generate again* in its menu.

A run that a strategy refuses says why in the log and on the operation's
panel: a 3D spiral over a floor with two deep places, for one, *the floor has
2 peaks, at (…), (…): one spiral goes round one; cut each with a boundary of
its own*.

The checks window lists what the checks found for the setup in hand, the
failures first under a red banner and then the warnings, each as its
sentence after the operation it is in, what to do under it in quieter text,
and its code small at the end of the line. After them come the warnings
each operation gave as it was made, such as a cut left out where the tool's
holder would hit the stock: they have no code, as no check made them, but
they turn the setup's mark amber too. The notes and the checks passed
are folded under one line, and where nothing fails or warns the window says
*No problems found.* The window opens 560 points wide and as tall as what
it lists, up to most of the view's height, scrolling past that, and keeps
the size it is dragged to. *Show me* on a finding at a move selects the
operation the move is in, so the view shows its setup, switches Simulate on,
takes the playhead there and flies the camera there. **Steep descents** are listed deepest first
under the flags in the dock opened, each with *show me*, and work the same way.

## Posting

Each program is posted by itself: **Post** on its panel
or its right-click menu, or **Post all** on NC programs for every one. One that
cannot be posted says why, in the log, and does not stop the others; where
several need your word, you are asked about each in turn.
Each writes the same files, under the same names, into its own folder, as
`camcraft job --post` does, from its setup's run for its machine, which must be
generated and up to date. A
setup that failed a check is posted
only after ticking "I know why" and pressing Post anyway. What was written is
recorded in the job (each program's `posted`, and each file it wrote), which
turns its dot green: the job
then wants saving, but recording is no edit to undo, and no result goes out of
date. An edit undone back to what was posted is green again. What is recorded
is of what the programs were made from: each model as it was loaded, not its
file read again, and the machine profile as it was read to write them.

**A job knows the files it wrote**
([decision 0112](decisions/0112-a-job-knows-the-files-it-wrote.md),
[Whose a file is](jobs.md#whose-a-file-is)). A program replaces its own
files without asking, and deletes those of its own it no longer writes, as
after a tool or an order changed, each said in the log. A file is its own
where the job recorded writing it and it is still as written. Where a
program would replace any other file, Post asks first. It names each file
and says what it is: a program this job has no record of writing (another
job's, most likely), a file that has changed since this job wrote it, or a
file camcraft did not write. *Replace and post* writes over them; *Cancel*
writes nothing, and you can give the program another folder or file name.
Two older jobs in one folder can meet this, as both may write `Setup-1.nc`. A
new setup's files are named after the job as well. A file another program of the
same job is to write is never taken: give one of the two another name.

The dot follows the files too. *Not on disk* says a program this job wrote
is no longer in its folder. *Changed on disk* says the file there is not the
one this job wrote: another job wrote over it, this job did from changes
that were not saved, or someone edited it. Either way the job itself has not
changed, and posting again puts it right. The files are looked at when the
job is opened, after a posting, and when the window comes back to the front,
never while the window is drawn; until they have been, the dot is *Not known
yet*.

A job saved under another name (*Save as*) is another job, which has posted
nothing: its programs show *Not posted yet*, and the job it was copied
from keeps its record. Closing a job that has posted since it was last saved
says so in the question it asks: closed without saving, it will show its
programs as changed on disk when it is opened again. A job saved by 0.24.0
or earlier is asked nothing about its own programs: its next posting takes
the programs camcraft wrote under its names as its own, and records them.

On a machine with *Post automatically* ticked, each program writes itself as soon
as its setup has been generated for the machine and passed its checks, and
the job has changed since it was last written, or it never was; the log says
so. It never writes where a check failed, nor while whether it is current is
not known, and never asks: one that would need asking, or whose writing
failed, waits until the job changes. It never replaces a file that is not the
job's own: that program stops, the log and its panel say which file is in
the way, and it is not tried again by itself until you post it by hand or
change its folder or file names. One whose files are missing or changed,
while the job is as it was posted, is not written by itself either.

## The view

What the view shows is the thing selected in the tree, or the last thing
selected that has a shape ([decision 0093](decisions/0093-what-is-shown.md)).
A model, a layout and a setup have one: selecting one shows it, a stock or a
model of a layout shows the layout, and an operation its setup, that operation's
toolpaths alone. Selecting anything else, the job, a variable, a group's
heading, a machine or a program, changes the panel on the right and leaves the
view as it was, its toolpaths too. A caption in the view's top left corner
names what is shown, *Setup top › 2. finish*, *Layout block*, *Model
sled_base*; a click on it selects that again. A setup, or one of its
operations, is shown with every place ([decision 0091](decisions/0091-layouts.md)): each block where its place stands it,
each copy of a model in it, turned its place's way. A layout, or one of its
stocks or models, is shown alone in the layout's own coordinates, as the
layout is drawn: its blocks and every
model, with no setup's toolpaths and no transport bar. A model under Models is shown alone
as its file has it, with no block. Neither has a work zero, so neither
draws the coloured axes a setup's work zero has. A layout that places a
model by position marks its zero, where those positions are measured from,
with a small grey cross, which says so under the pointer (*Layout zero:
positions in this layout are measured from here.*); one whose models a sheet
arranges has no positions, and no cross. A model alone marks its own zero,
which its file sets, the same way (*This model's zero, from its file.*). The cross has no coloured arms of its own: the view cube says which
way X, Y and Z run. It shows with the work zero under Display. Hovering lights what is under the pointer
in each, and *Face up…* and *Face down…* pick on the layout shown; the
setup's picks (work zero, faces, edges) are made with the setup shown. Each
keeps its own camera while something else is shown, and is shown again as it
was left, a setup fitted again where what it shows changed meanwhile (a block
larger, a place added, the work zero moved). Framed, what is shown (the part, the blocks and the fixtures
drawn) is fitted whole in the view, across it and up and down both, from
the front right and above, whether the window is tall and narrow or wide and
low; the house and R fit it so again. Until the view is orbited, panned or
zoomed, it fits again whenever its own shape changes, as when the window is
resized or the panel beside it widens. *Add place* and a place's *Duplicate*
fit the setup again, from the angle it is seen at, since the app chose where
the new block stands; a position typed, or a model added, leaves the view
where it is, the person having chosen what moved (a model is not yet loaded
when it is added), though zooming out and panning always reach it all.
A model, or a layout's model, turned, moved or scaled is shown so in the
same frame the number changes, while it is dragged and on Enter, and the
view stays where it is: what is loaded of it is drawn moved to where it now
goes until the exact model, worked out in the background from what was read
of its file, takes its place with nothing seen to change. Nothing
vanishes meanwhile: not the model, nor the stock round it, nor the rows of
its panel, which give its size as drawn and what was measured of it before
until it is measured again as it now stands; so the panel keeps its width
and the view its shape. Picking waits while a model is drawn moved, and the
view says so, as what a click would pick is still where the model was. The model
selected, under Models or in a layout, has its faces tinted in the
selection's amber on every copy shown (each a repeat or a sheet stands); a
model under Models also has a dot at its origin. A model fixture selected
is drawn in the same amber, as the fixture whose card is in hand always
was. None of this shows while Simulate is on. A setup that cannot be laid out draws nothing, and the view
says why in a line: *Two of its places overlap: move one under Position*, or
*It cannot be laid out: its panel says why*; with nothing laid out yet, *Add
a model with the + beside Models to see it here*.

**Simulate**, the switch at the left of the dock (or M),
shows a setup cut ([Simulate and the dock](#simulate-and-the-dock)). It is
the job's, one switch for every setup, kept while the job is open and not
saved in it. Each setup keeps its own camera and playhead. While a model or
a layout is shown, nothing of a setup is: the panel on the right is the
selected thing's, the dock says that a model or a layout has no program of
its own and to select a setup, or one of its operations, to see it cut, and
the setup left is paused, not playing unseen. Selecting it, or one of its
operations, again shows it where it was left. Another setup selected leaves
the first paused too, and shows its own playhead, paused.

**The view cube**, in its top right corner, turns the view. Click
the middle of a face to look straight at it (Top, Bottom, Front, Back, Left,
Right), a side of one for the edge between two faces, or a corner for the
corner's isometric view; the view turns there in a fifth of a second. Drag the
cube to orbit. The house beside it, or R, turns back to the first view. Looking
straight at a face the view is **orthographic**, a true drawing with nothing
foreshortened; from anywhere else, **perspective**. Orbiting away from a
straight view is perspective again at once. Straight down, +Y is up the screen
and the front at the bottom. Picking works the same in both.

**Display**, a quiet button under the caption, opens a panel laid over the
view at that corner, taking no room from it; it is shut again by the same
button, and whether it is open is kept on this computer
([decision 0093](decisions/0093-what-is-shown.md)). It holds what is drawn
in the view and how, for what the view shows, and nothing else. For a setup:
the part, the stock's outline, the tabs where its layout has some, the work
zero, the fixtures where the setup has some, the toolpaths, what they are coloured by with its legend, and the
kinds of move, each with its count and a box to hide it; simulating, also
the cutter, each operation's toolpaths with its count, and how the cut stock
is coloured, *stock* or *compare*, with its legend. For a layout shown
alone, its stocks' outline and its zero; for a model, its zero. Shut, while
the toolpaths are coloured by a measure or the cut stock is compared with
the part, the legend stays under the button, so the colours can still be
read; coloured by the kind of move, the colours are the moves' own and
nothing stays. What the run found is on the dock's line, and the marks on
the path and the steep descents are under its flags.

**Simulate off**, the view shows the setup as designed: the part, the
stock's outline, and the selection's toolpaths in full, coloured by move
role or by what the tool does on each move (an operation's alone, or the
whole setup's), as screen-space lines that stay readable on Retina. There is
no cutter. An operation's picked geometry shows only on its Geometry tab, and
its height planes only on its Heights tab.

**Simulate on**, the view shows the stock as it stands at the playhead,
and the job's own cutter there, hidden by the stock and part in front of
it. The toolpaths (as far as the playhead) and the part are off until asked
for, with the toolpaths button on the dock or the Display panel, which also
has toggles by kind of move and by operation. Selecting an operation takes the playhead
to its end, unless it already stands in it, so what an operation leaves is
seen by selecting it. Simulating needs a run laid out as the setup is now:
until there is one, the view shows the setup as designed and the dock says
why, Simulate staying on. While Simulate is off, the switch can't be
pressed until the setup shown has such a run, as it would change nothing
in the view. M and Space don't switch it on then either. A model or a
layout shown has no run, so the switch can't be pressed while one is
shown with Simulate off.

**An edit never switches Simulate off.** A change to an operation cuts the
run back to the operations before it: what they cut stays in view and the
dock says *Out of date*. As the setup is generated again, the playhead
stands at the time it stood at before, as far as the new run goes, paused,
so a change is seen in what it cuts, not only in its toolpaths. Each end of
an operation is kept from the run, so it is put back, not cut again. A
change to the part, the stock or the layout shows the setup as designed
until the new run comes.

**Fixtures**, the setup's clamps, screws and vises, are drawn solid in a
violet of their own, neither part nor stock, as designed and simulated,
each with an outline round it at its top as far out as its clearance: its
footprint seen from above grown by the clearance (a model fixture's
footprint is the outline that wraps it). The *fixtures* box in the Display
panel, there only for a setup with some, hides them. They cannot be picked
and do not stop a pick of the part or the stock; while something else is
being picked they are not drawn. The moves between cuts go over them, and
every move of every program is checked against them: a move that comes
within a fixture's clearance fails CC117, listed in the Checks with the
fixture's name and where, and the setup's program is not posted. Every
operation is planned round them: adaptive clearing, pocket clearing,
contour, ramp, flat, a 2D pocket and 2D adaptive clearing plan their cuts
round a fixture; the other operations leave out what of their passes would
come within a clearance; and drilling, bore, circular, thread, slot,
engraving and a chamfer round a hole leave out a feature they cannot cut
whole. The Checks say, as a note under each operation a fixture changed
(CC249), what it left and where. A lift a fixture
forced is not counted in the analysis among the lifts that could have
stayed down ([jobs.md](jobs.md#fixtures)).

Part and stock are lit by one rig, dcpwood's viewers' turned to Z up: a warm
sky-to-ground hemisphere, a warm key from high above the front left of where the
camera starts (so tops read lighter than walls), a faint cool fill and rim, and
the room's even light, tone mapped as three.js's Neutral
(`view/viewport/shaders/common.wgsl`). Surfaces are shaded as three.js's standard
material, with no textures: GGX highlights off the three lights, and Karis's
analytic fit for what the room reflects. Each has a finish, a roughness and a
metalness (`theme::Finish`): the part satin (0.62), the stock a little smoother
(0.5), and what is drawn to point something out matte. The part is shaded with half-resolution
GTAO, the stock with horizon ambient occlusion on its own heights, shaded as it
is cut. *Compare* colours the stock
by the verifier's own rule: red below the part, amber left above it by more
than the run's limit, as CC206 counts it (1 mm; in a metal two cells of the
simulation or 0.1 mm, whichever is more), deeper amber for more up to 5 mm,
grey finished, dark where there is no part. The legend's counts are the
verifier's counts, and a test holds them equal. The checks' CC206 says how much is
left above it, and where the largest places are, each by the X and Y it lies
between, to find them by.

## Simulate and the dock

The dock is one strip across the foot of the window, under the tree, the
view and the properties panel, as wide as the window
([decision 0093](decisions/0093-what-is-shown.md)). Simulate off, it is one
line: the Simulate button, lit while it is on; what the setup shown is, *Generated*, *Out of date*,
*Generating*, *Not generated* (and why, where it cannot be), *Stopped* or
*Generating it failed* and why, each saying more on hover; beside *Generated*, what its run found,
*No problems found.*, or in red how many problems there are and *Do not run
this program*, or in amber how many warnings, with a *Show* button that
opens Checks, where each is said and can be gone to; at the right *as run on*, where the setup is written
for more than one machine; and at the right end one place, the same width
whatever it holds, for *Generate*, where the setup is not generated or out
of date and no setup of the job is generating, and for *Stop* while
anything generates. A model or a layout shown, the line says it has no
program, as programs belong to setups. Generating never changes the dock:
it shows over the foot of the view instead
([Running and checking](#running-and-checking),
[decision 0103](decisions/0103-generating-over-the-view.md)), at most 212
points tall, with Simulate on or off.

Simulate on, under the line: start, previous operation, step back, play
backwards, play, step on, next operation and end, the estimated machining
clock, and at the right the toolpaths button, where playing stops by itself
(at problems, on by default; at the end of each operation) and the speed
(¼× to 10,000×), all on one row, or wrapped where the dock is narrow; under
them, the operation and the move under way; and under that the timeline,
one span per operation, as long as it takes to run, failed checks marked
red, warnings and steep descents amber: click or drag to go anywhere. Going
to the end of an operation, or of the program, is immediate: the stock
there is kept from the run.

**Opened**, by the arrow at the line's right or a double click on the
timeline, the dock holds also what the tool does at the playhead, the
analysis ([The analysis](#the-analysis)) and the program as posted
([The program](#the-program)), the last two by the tabs *Over time* and
*G-code* over the timeline. Its height is dragged at its top
edge, at most two thirds of the window; that height, and whether the dock
is opened, are kept on this computer. A double click on the timeline, or the
arrow, closes it again.

**Selecting an operation** while simulating takes the playhead to it: where
the playhead already stands in that operation it stays, otherwise it goes
to the operation's end, paused. Selecting the setup moves nothing, and
playing never changes what is selected.

Keys, when no field has the keyboard: M switches Simulate; Space plays and
pauses, switching Simulate on first. While simulating, J, K and L shuttle
backwards, pause and forwards, and J or L again goes faster; Left and Right
step a move (Shift: a hundred); Up and Down go to the previous and next
operation; Home and End; `[` and `]` change the speed.

Machining time is length over feed, rapids at an assumed 5000 mm/min, unless
the machine its run is generated for says how it moves
([jobs.md](jobs.md#how-a-machine-moves)): then every time shown, in the
tree and on the clock, is the machine's, speeding up and slowing down as it
does, and its hover gives the time at the set feeds beside it. A
drilling's *Dwell* is in its time where it happens: the tool stands at the
bottom of each hole for it, the clock running, and the graphs read
nothing there, as nothing moves. How the simulated stock keeps up is in
[simulation.md](simulation.md).

Every run in the app reads what each tool meets as it cuts, as `camcraft job
--chips` does ([jobs.md](jobs.md#the-chip-each-tooth-takes)), and each move
keeps what the tool did on it
([decision 0056](decisions/0056-what-the-tool-did-in-the-app.md)). The
dock opened, *At the playhead* says what the tool does on the move under
way, a row each: the operation, and its tool by its name in the job and how wide it
is; the kind of move, in its colour, and which move it is of how many; the
fastest the
machine gets to on it of the set feed (*2,690 of 5,842 mm/min*), or only
the set feed where the machine does not say how it moves; its largest
chip against the window its bit wants (*0.071 mm, under 0.150 to 0.200*), with
three small boxes, thin, in the window and thick, the one where most of its
cutting time falls filled; how deep the stock it cuts stood over the tip and
how wide a share of the bit cut (*9.8 mm deep, 19% of the bit wide*, or *full
width*), the width from the arc of the bit's side in the stock, `cos arc = 1 −
2w`; what the simulation took on it a minute, its volume over its time; and
what the stock is made of, whose window the chip is held to, *hardwood, as
the stock does not say* where it does not; in a metal, and only there, the
power the move asks of the spindle, its torque and that torque's share of
what the spindle has at its speed where the machine says its power (*1.07
kW, 1.26 N·m, 43% of the spindle*), and how far it bends the tool at its tip
(*0.042 mm at the tip*), or why not: a move cutting with its end alone, not
straight down, is *not worked out*, and one going straight down bends
nothing ([jobs.md](jobs.md#what-cutting-a-metal-asks)); the time, *12:40 of 28:06*, on
the machine or at the set feeds; where the tool's tip is, *X12.40 Y-3.00 Z-6.20 mm*; and how many things the checks
found at the move, each then shown under the rows as the checks window
shows it. In air the cutting rows are a dash and the chip says *in air*. A
fed move shorter than a hundredth of a millimetre, as a path has where it
turns, says *it moves 0.001 mm, too little to cut*, or *it does not move*,
not *in air*: the run reads what is ahead of the tool along a move, and
such a move has nothing ahead though the tool stands in the stock. A
tool that does not say its flutes, or an operation with no spindle speed,
says so where its chip would be. Every row keeps its place whatever the
move, so they do not jump as it plays, and each explains itself on hover.
The panel on the right stays the selected thing's. Nothing of it is drawn
over the view, where it hid the path it spoke of; the marks on the path, the
legend and the line on how to move the view stay there.

*Colour by*, in the Display panel over the toolpaths, colours them by the kind
of move, as they always were; by the chip, thin, in the window or thick; by
the speed reached against the set feed, at it, slowed, or under half of
it; or by the depth of cut against the bit's diameter, up to a quarter, half,
one, or more. A legend under it gives each class's colour and how many moves
fall in it, and why where a measure cannot be worked out. Moves in air are
faint whatever the measure, and the classes to look at first are drawn
twice as wide, so they are told by their width as well as their colour. The
colours are the path's blue, green and amber and the error's red, no measure
putting the green beside the red, deepened on a light theme.

What the checks found at a move is marked on the path while simulated,
a diamond where the move ends, red, amber, or for a note as CC238 and CC239
are, the text's colour. Hovered, it says what was found; clicked, the
playhead goes there.

### The analysis

The dock opened lays out what the operations read do
([decision 0057](decisions/0057-the-analyze-tab.md), and
[decision 0093](decisions/0093-what-is-shown.md) for where). An operation
selected in the tree is read alone; anything else, the whole setup. The
timeline is drawn along what is read, starting where the graphs' scale
ends, and the graphs over time lie directly under it on the same time axis,
so a time is at one place across the timeline and every graph: the playhead
is one line through them all, and a click or a drag on a graph moves it as
one on the timeline does. Closed, the timeline is the whole program again.
Beside the graphs a column scrolls of its own, a third of the dock's width
(340 to 460 points), so what is at the playhead is whole at the window's
size: *At the playhead*, the operations read, the figures, the time by chip
and the flags. Where the window is too narrow to leave the graphs 480
points beside it, four tabs over the timeline, *Over time*, *At the
playhead*, *Figures* and *G-code*, show one at a time.

A button for each operation reads it too or leaves it out, and *all* reads
the setup again; what the buttons pick stands until the tree's selection
changes. A line under them says plainly what is read and what chose it:
*Reading 1. rough and 2. finish, as picked here; the tree has 1. rough
selected.* What it holds:

- **Figures**: the time, on the machine and at the set feeds; how far the
  tool goes at a feed; how long cutting and how long in air; how the time cutting
  splits between a chip thin, in the window and thick, and the largest, the
  row naming the operations it covers where some have no chips; the
  deepest cut and how far it cuts full width; how it goes down into the
  stock, down a helix, a ramp or straight down, and how many times it
  lifts; and what the simulation took. Several operations add up; one with
  no chips says why, by name. In a metal a *power* row too: the most power
  asked, its torque and its share of the spindle's, and in which operation;
  the typical power where one operation is read; how long it asks more
  torque than the spindle has; and the most a tool bends, against its limit
  and for how long past it.
- **Does the path make sense**: what each helix or ramp entry took against
  the tool's own body sunk as deep; how long and how far each kind of move
  is fed through air; how far entries are fed down before they meet
  the stock; lifts, and those that could have stayed down; the time with the
  stock on the tool's right (climb), its left (conventional) or both;
  turning back while cutting, and the time spent slowing; a finish cutting
  deeper than half its bit or all of it; and the share of the cutting
  time at the entry feeds ([decision 0058](decisions/0058-does-the-path-make-sense.md),
  and [the job guide](jobs.md#does-the-path-make-sense) for the notes).
- **Over time**, on the timeline's time axis, the operations end to end,
  named on the timeline over them: the chip per tooth, its bit's window shaded and
  named; in a metal, the power each move asks, what the spindle has at each
  operation's speed dashed and named across it, a column past it drawn as a
  chip too thick is; the speed the machine reaches, and the set feed, dashed above it;
  the depth of cut, half the bit dashed and named; the width of cut, a share
  of the bit; the removal a minute, over a quarter of a second of cutting at
  least; and the height of the tip. In each pixel the least to the most of
  the moves in it is drawn faint, so one move's peak is never lost, and
  their mean over the time in it as a line, so the level reads. In air the
  cutting graphs leave a gap, and the speed leaves out rapids; where an
  operation has no chips, the chip graph says why once over each run of
  operations with the same reason, or, where that stretch is too narrow to
  be read, in a line under the graph naming them. The
  playhead is a line through them all, edged so it stands out on either
  palette. Click or drag on a graph to move it; hover to read the time and
  the figure there.
- **Time by chip**: the share of the time cutting with the chip at each
  thickness, the window marked.
- **Flags**: what the checks found in the operations read, each at a move
  with *show me*, which takes the playhead there; how many marks they put on
  the path in the view, each clicked to go there; and the steep descents of
  the operations read, cutting moves that drop further than the run allows
  while barely moving across, a line for each operation with how many and
  the deepest against what it allowed, then each, deepest first (the fifty
  deepest), with *show me*.

Each label and graph explains itself on hover. Nothing in the analysis
fails a job.

**Two cuts side by side** ([decision 0059](decisions/0059-two-cuts-side-by-side.md)).
*Keep to compare* holds what is read now: change the job, make it again,
and the analysis sets the reading now against the kept one. The figures
and the sense figures sit in three columns, kept, now and the difference,
now less kept, with that as a share of the kept where the figure is a
quantity; a share's difference is in points. Each graph draws both, each
cut on its own time from its own start: now as before, and the kept as its
mean line, dotted in violet, with a legend; the time by chip draws the
kept's bars as outlines. Hovering reads both. The kept reading is the open
job's alone: it outlives runs and edits, is never saved, and goes when the
job closes or *drop* is pressed. With two operations read and nothing kept,
a switch sets them *added up* or *side by side*, the first against the
second, drawn the same way but each over its own whole length, the axis a
share of each one's time, as two operations do not correspond in time; a
hover gives each its own time. A row that applies to nothing read is left
out, and set against another, one that applies to one side shows a dash on
the other. No colour says which is better: a difference
is a number with its sign.

Every way of going to a move, *show me* in the dock, *Show me* in the
checks window, a mark clicked on the path, a steep descent under the flags,
switches Simulate on and selects the operation the move is in, so
the view shows its setup cut to the move and the panel that operation (the
analysis reading it alone), and frames the move
the same way: some of its tool's diameters round it, so the place is seen
with what is round it.

### The program

**View G-code** on an NC program's panel, or in its menu in the tree, shows the
G-code of that program in the dock: its setup run on its machine, simulated,
and the dock opened on its *G-code* tab. It is greyed, saying why, until the
setup is generated for that machine; a program whose setup failed its checks
can be read so, though not posted.

The dock opened, its *G-code* tab shows the setup's program as posting
writes it for the machine the dock shows the run of (*as run on*), read
only ([decision 0121](decisions/0121-the-program-in-the-app.md)): the
every file the setup's program there writes, each under its name where there
are several, with the same text as the files posted; or, where no machine cuts
the setup, one program for the default post at `G54`. A line over the text says
which. It is posted again whenever the setup is generated, and never
edited here. Posting it takes a moment for a long program, and the tab
says *Posting the program* meanwhile; where it cannot be posted, it says
why. It is posted from the job as it stands, or, while the setup is out of
date, from the job its run shown was made from.

Each line knows the move it does. **Clicking a line** stops the playhead at
the end of that move (a drilling cycle's line, at the end of its hole; the
line that brings the tool to an operation's start, at that start), lights
the line, and lights the move in the view with a dot at its end. Lines
that move nothing (a tool change, the spindle, a comment) are only lit.
The other way, **the move under the playhead** lights the line the machine
is on, and while the cut plays, or the playhead is moved any other way,
that line is kept scrolled into sight. **Selecting an operation** in the
tree scrolls the tab to its first line.

The **search box** over the text finds the lines holding what is typed,
capitals or not, marks them, says how many (*3 of 12*), and goes to the
next with the down arrow or Enter, and to the one before with the up
arrow. A program of millions of lines scrolls as quickly as a short one.

### Resuming a program partway

When a job stops partway, a program that starts where it stopped saves
cutting the rest of it in the air
([decision 0124](decisions/0124-resuming-a-program.md)). **Resume from
here…** is in two places: in an operation's menu in the tree, to start at
that operation, and on the G-code tab, beside its search box, to start
at the move under the playhead (the move the machine is on, or has just
finished). Either is for the program the G-code tab shows: the one for the
machine the dock shows the run of. The setup must have been generated and
must have passed its checks.

The program starts as every program does: the units, the work offset, the
tool and its length offset, the spindle and the coolant, the tool raised
to the top of its travel. It goes across to above where the cut resumes,
comes down to the operation's clearance height, and feeds down at the
plunge feed to the cut. Started inside a hole, a plunge, a ramp or a
helix, it goes back to where that began, so the tool never plunges where
the path ramped. After that it is the full program, line for line. Before
anything is written it is read back as every program is, and the way down
is checked against the stock as the setup leaves it at that point and
against the setup's fixtures; a way down that would cut, or come within a
fixture's clearance, is refused, saying so.

The app then says what it will write and where, where it starts, and,
where the program is a file for each tool or each operation, which
of the files to run after it. **Write the program** writes it into the
program's folder, named for where it starts: `top-from-02-418.nc` is setup
`top`'s program from move 418 of its second operation. It is not recorded
in the job, and posting leaves it alone. A file of that name that camcraft
did not write is not written over.

## Tool library

**Tools**, at the right end of the line of job tabs, opens the per-user library, which is saved automatically. It is
one file, `tools.toml`, in the person's app-data folder
(`%APPDATA%\camcraft\data` on Windows, `~/.local/share/camcraft` on Linux,
`~/Library/Application Support/camcraft` on macOS), or in the
[shared folder](#shared-folder) where one is chosen, or wherever
`CAMCRAFT_TOOL_LIBRARY` points, which is over both. Each computer writes the
whole file, so the library is never written over a file changed since it was
read here: the edit stays unsaved, the status line says so, and **Read
again** takes what the other computer wrote (losing what was not saved). The
library is also read again, when nothing here is unsaved, as its window or a
tool picker opens, and, with a shared folder, as the app comes to the front.
Tools are grouped in
folders that nest (a folder per machine, say); drag a tool onto a folder, or use
Move to. Tools carry the detail a cut needs: flutes, lengths, shank, stickout,
holder, material, whether it cuts at its centre (*Centre cutting*: answered No, a
run that plunges it into the stock fails, CC120; *Not sure* leaves it unchecked) and vendor, with a scale
drawing and per-field checks. A value
left out reads "not set". A holder is sections from its face up, each a
cylinder or a taper (*Ø* to *to Ø*); **Standard…** puts one of the built-in
holders on the tool, to change there. The drawing is the whole tool as it is
held, and so is playback's. The Holder, Presets and Post tabs each say first,
in a line, what a holder, a preset and that tab's settings are.

Tools are listed the same way here, in the tool picker and in a machine's tool
table: the cutter's shape drawn small, its name with its description under it,
its type, diameter, flutes and folder, and its number where a machine has it
loaded. In a narrow window some columns are left out.

- *Search* finds a tool by its name, description, maker, product code, type,
  folder or presets, ignoring case and hyphens inside words. With several words,
  each must be found. A size (`1/4`, `1-1/2"`, `6mm`, `0.25in`) finds the cutters
  of that diameter, however their maker rounded it, and names that have it.
- The buttons under it narrow the list to one or more types, and *Any size* to
  one diameter. One that would leave nothing is faded. The folders count the
  tools that match, and **Clear filters** shows every tool again. Where the
  folder shown has no match and others do, a button shows those.
- Clicking a column's header sorts by it, and clicking again reverses it. The
  library starts by type and then size.
- Up and Down go through the list while the keyboard is in the search.

A machine's tool table has the search and the filters once it holds eight tools.

The tool picker opens on the tools loaded in the machine the operation is cut
on, *On My router*, where its tool table holds one the operation can use, each
under its T number. The operation's own tool is chosen there if it is loaded, and
otherwise in *In this job*, where the picker opens then. A loaded tool that is no
longer in the tool library is not listed, and a line says how many are not. Below
the machine are the job's tools and the tool library's folders.

The tool picker opens with the keyboard in its search. Enter or a double-click
uses the tool, and Escape empties the search, then closes the picker. Tools with
a number on the machine come first until another order is chosen, which is kept
until the app closes. For an operation, *Hide tools this operation can't use* is
ticked to begin with and says how many those are; unticked, they are listed
faded, each saying why under the pointer. A stepover wider than the tool hides
none, as it changes with the tool's preset.

A tool picked from the library for an operation is put into the job, and
the job's copy follows the library's tool from then on
([What a job follows](#what-a-job-follows)); a tool made here, new,
duplicated, imported or copied out of the System library, is a tool of its
own with an id of its own. Two tools of a `tools.toml` edited by hand with
one id: the later is read as having none, and the status line says which.

The **System library** is always there, above the person's own folders:
twenty-three common inch router bits (up-cut, down-cut and compression spirals,
O-flutes, ball noses, V-bits and surfacing bits), built into the app
(`camcraft_session::library::system`). It is read-only and never written to
`tools.toml`. **Copy to my library**, or dragging a bit onto a folder, copies it
into the person's last folder, to change there.
Up-cut, down-cut and compression are flat end mills, whose cutting geometry is the
same; the flute direction is in the name and description. Each bit has a preset for each material
it suits (softwood, hardwood, MDF / plywood, and acrylic, HDPE, aluminum or sign
foam where they fit), each saying the stock material it is for (sign foam
none), its feed from a conservative chip load at 18,000 rev/min
(16,000 for 1/2" shanks and surfacing): a start for a hobby router, not a maker's
chart. After the bits come tools for metal, as real tools of
their sizes are made: solid carbide end mills with 2, 3 and 4 flutes, 3 to
12 mm and 1/8 to 1/2 in (*Metal end mills*), bull nose end mills (*Metal
bull nose*), HSS jobber drills (*Metal drills*), 90° chamfer mills, which
do not cut at the centre (*Metal chamfer mills*), and 90° and
120° HSS and carbide spot drills (*Metal spot drills*). They have no
presets: one is worked out in each job for its stock's metal and machine. A
drill's starts at a drill's speed in mild steel.

Cutters: flat, ball and bullnose end mills; **V-bits and chamfer mills** (a cone:
an included angle and an optional flat tip), which finish but are refused for
pocket and adaptive clearing and for stock to leave; **drills** (a cone point, 118° unless
given), which only drill; and **thread mills** (one tooth: a V of its profile
angle, 60° unless given, one pitch tall, on a neck as narrow as its root), which
only mill threads. A thread mill's *Cutter* page has its *Thread pitch* and
*Profile angle*, and its drawing is its tooth on its neck.

**Presets** are named sets of speeds and feeds on a tool ("Roughing", "MDF",
whatever the person calls them), each with any of spindle speed, cutting, plunge
and ramp feed, ramp angle, stepdown, stepover and stock to leave, and
optionally the material it is for (*For*, and a steel's *Grade*). Choosing a
tool for an operation chooses one of its presets too and copies its values in:
the tool's preset for the stock's material; in a metal it has none for, one
worked out, *Mild steel, worked out* say; otherwise its first, and in a metal
where none can be worked out (a thread mill), its first that says no
material. One worked out comes from the metal's figures, the tool and the
machine the setup is cut on: speed held to the spindle's range, depth to half its torque
and to the tool's bend ([decision 0083](decisions/0083-metals.md#stage-4-as-built));
for a drill, its feed a revolution, held to half the spindle's torque
([stage 7](decisions/0083-metals.md#stage-7-as-built)). A drill's feed down
shows its *Feed a revolution* beside it, on the Tool tab and in the editor's
presets, and typing it sets the feed.
The Tool tab says under the preset which one the operation took and why, and
for one worked out, from what. The operation then says what has changed
since, and can be reset to the preset. While a job in a metal is open, a
tool's Presets tab has **Work out for** the metal: it keeps such a preset in
the tool, tagged *worked out* until it is changed by hand, and a new tool
made then turns at the metal's speed, not a router's. A tool's *General*
tab says its *Coating*, for the person's records. The
operation's Tool tab names its tool with its number on the machine beside it,
and says whether it follows the library ([What a job follows](#what-a-job-follows)). Beside each speed and feed the editor
shows surface speed and chip load, and typing either sets the spindle speed or
feed. Helixes and ramps go down at the ramp feed.

A tool says which way its spindle turns (M3, or M4 for a left-hand cutter) and its
coolant (off, flood M8 or mist M7), and the program says so.

**Import…** reads tool libraries exported as CSV, as tool makers such as
Bits & Bits publish theirs (`fixtures/tools/` holds two), into the folder
showing; the file dialog starts where the last was imported from.
Each tool's rows become one tool with a preset per row, in millimetres; columns
are found by their key, not their place. A tool the folder already has (same
product and diameter) gets the file's presets beside its own instead of a twin.
Chamfer mills come in as cones, drills and spot drills as drills with their
point angle (a spot drill spots as the System library's do), thread mills
as thread mills with their pitch and profile angle; types this build cannot cut
with are skipped, and the manager says which and why.

Not yet: tool libraries in JSON, which carry holders; a library of
the person's own holders; tapered ball mills;
the work offset manager.

## Machine library

**Machines**, at the right end of the line of job tabs, opens the person's
machines (`machines.toml` beside `tools.toml`, in the app-data folder or the
[shared folder](#shared-folder), or wherever `CAMCRAFT_MACHINE_LIBRARY`
points), which is saved automatically, by the tool
library's rule: once an edit is finished and every machine checks clean, with
undo and redo ([decision 0055](decisions/0055-a-library-of-machines.md)).
As the tool library is, it is never written over a file another computer
changed since it was read here (**Read again** on its status line takes
theirs), and it is read again, where nothing is unsaved, as its window opens
and, with a shared folder, as the app comes to the front.
Your machines are listed on the left; a right-click on one renames, duplicates or
deletes it. A job that has a machine follows its new name, and one whose machine
is deleted here keeps its copy. **New machine** asks for a name and a *Post
processor*, both, and nothing more: *Create* is greyed until they are given, and
none is taken for granted, as a program written for another controller can move a
machine otherwise than it was checked. The same dialog opens from **New
machine…** wherever a job's machine is chosen, and the job then has the machine
made. Everything else can be filled in later, or never. *Tool holding*,
*Spindle* and *Motion* each have a **Start from…**, which copies in what camcraft
knows of common spindles and machines, for you to change
([decision 0136](decisions/0136-machines-and-their-programs.md)). The one
selected is edited on the right, on tabs:

- *General*: its *Post processor*, for the controller that drives it, which every
  program on it is written with: a built-in one, or **File…** for a profile of
  your own, best kept in the library's folder, where it is found from wherever
  the library is moved.
- *Tools*: the machine's tool table, which says which tool is loaded in it
  under each T number. Jobs cut on the machine use those numbers. Fill it once
  with **Add tool…**, which takes a tool from the tool library and puts it one
  above the highest number, and type the number the machine has it under. It
  changes on Enter or on leaving the field, and is not dragged or stepped. A
  number another tool has swaps the two, and the status bar says so.
  **Change…** puts another tool under the same number, and ✕ removes the tool
  from this machine only. One library tool is loaded under one number. A tool
  since deleted from the tool library stays, marked *Not in the tool library*,
  as the cutter may still be in the machine. The table may be left empty: each
  job then numbers its own tools. Each change is one edit to undo. The tool
  library shows where a tool is loaded, *T3 on My router*
  ([decision 0132](decisions/0132-tool-numbers-are-the-machines.md)).
- *Tool holding*: whether each tool sits in its own holder, as on a tool changer. **Start from…** puts a common
  spindle's in place of all this tab says, the collet spindles listed first,
  then the tool changers, each saying on hover what it is
  and where its figures are from. Then a line saying what the nose is (the end of the spindle that
  reaches down around the tool, and the body above it) and that camcraft
  checks it never hits the stock or a fixture; then its *Nose sections*.
  For a bit held in the spindle's own collet they run from the face of the
  collet nut up, each a cylinder or a taper, as a tool's holder's sections
  are; on a tool changer, the spindle's nose and body from where a tool's
  holder meets the spindle (its gauge line) up, checked above each tool's
  holder. With none entered, a line under them says what alone is checked
  and how to start. Beside them, or above them where the window
  is too narrow for both, it is drawn with a bit (6 mm,
  sticking out 25 mm; 1/4 in, sticking out 1 in, in inches), for scale.
- *Spindle*: what it does, each
  figure left *not set* until given and unchecked while it is: its
  *Slowest speed* and *Fastest speed*, its *Power* and the speed it has
  *Full power from* (left out, its fastest), with a line saying the torque
  they give, whether it *Reverses* (*Not sure* leaves it unchecked), the *Coolant* the machine has (flood,
  mist, or neither), and whether it should *Rough conventional*, its screws
  having play. **Start from…** puts a mill's figures in their place:
  the Langmuir MR-1's, or a benchtop mill's or a machining centre's, which
  are starting points. A program asking a speed it does not turn at, or to
  turn backwards where it cannot, fails its checks (CC118, CC119); coolant it
  does not have is noted (CC250) ([jobs.md](jobs.md#what-its-spindle-does)).
- *Motion*: first a line saying that these numbers make the run times shown
  close to the machine's, and that without them times come out too short; then how it moves, in rows laid out as the Spindle tab's: each axis's
  *Top speed* and *Acceleration*, the *Junction deviation*, and the *Fastest
  feed*. The first seven are given all together or not at all: until they
  are, each row says *not set* and has no field, and a run's time is its
  length over its feeds. **Start from…** opens a menu of kinds of machine,
  lightest built first: a light router driven by belts, a router driven by
  lead screws, a fast gantry router with ball screws, and a heavy cast-iron
  router with ball screws, each line its top speed and acceleration across
  and in Z in the app's units, to compare, and on hover the machines of the
  kind and where its figures come from. One chosen fills every row, to be
  replaced with the machine's own from its controller's axis settings
  ([jobs.md](jobs.md#how-a-machine-moves)); while they are still the kind's,
  the hint under the rows says whose they are. Start from… stays, to start
  again from another kind, and the × ending the first row takes them all out
  again; each is one step to undo. The *Fastest feed* is the fastest a
  program may ask outside rapids, left out the slower of its X and Y top
  speeds. Adaptive clearing reads it only where the machine says how it
  moves; a preset worked out for a metal holds its feed to it too.

Choosing a machine puts a copy of it into the job, and the job's copy
follows the library's from then on, its name and every field, as a tool's does (see
[What a job follows](#what-a-job-follows)): this window is the one place a
machine is edited. Machines are few, so they are in no folders.

## What a job follows

A job keeps its own copy of each tool and machine, so its file is complete in
itself and `camcraft job` runs it with no library. In the app, the copy
follows the library item it came from
([decision 0077](decisions/0077-jobs-follow-their-libraries.md)): whenever
the item changes in the tool or machine library, once the edit is finished,
or a library is read again or kept in another folder, every open job's copy is
made the same, every field, a tool's presets and a machine's tool table too, and a job opened
later takes the item as it is then. The operations that use a tool changed so
are out of date and generated again as any change makes them, and the
programs that cut them go amber. Following is no edit to undo, and no undo
brings back an older copy; the job wants saving, and its log says, item by
item, what changed. Each library item has an `id` the copy keeps, so a tool
renamed or moved to another folder is still followed; the job keeps its own
name for a tool, and calls a machine what the library calls it. A copy whose item is no longer in the library stays as it is, and
its panel says so; while a library cannot be read, nothing follows it, and the
log says so once.

A job made before ids has each tool and machine linked as it is opened to the
library item of its name; of
several of the person's tools of that name, to the one with the same cutting
geometry where exactly one has it, and otherwise to none, the log saying why.
Linking changes nothing cut or posted: no operation goes out of date, and a
program posted before stays green.

An operation's Tool tab and a machine's panel say what their tool or
machine follows, with **Show in tool library** or **Show in machine library**.
A job's copy never changes the library: the numbers typed for a job's tools stay
in the job. What an operation copied from a tool's preset stays the operation's.

## Replacing a tool

An operation's Tool tab has **Select tool…**, which changes the tool of that
operation alone, and **Replace tool…**, which changes it wherever the job uses
it, as **Replace…** does in a machine's *Tools*. Choose the new tool, from
the job or the tool library, then **Continue…**. A window then shows what will
happen, and nothing has changed until **Replace** is pressed:

- *What is different*: type, diameter, corner radius, angle, tip diameter,
  pitch, flutes, cutting length and stickout, only those that differ. Where the
  cutter's type or size differs, it says the toolpaths will change.
- *Operations*: every operation of the job that uses the old tool, ticked.
  Untick one to leave it as it is. One the new tool cannot cut says why, and
  starts unticked. An operation that bores holes for pins keeps its tool where
  the new one cannot bore them.
- Each operation's speeds and feeds: those of the new tool's preset for the
  stock's material where it has one, or worked out for a metal, as a new
  operation's are; otherwise the operation keeps its own, its spindle speed too.
  Values you set yourself are kept either way, and listed.
- *Tool number*, for each machine that cuts with the new tool. A tool the
  machine has loaded has the machine's number. Otherwise the new tool takes the
  old one's number, for this job only, where no program on that machine uses
  the old tool any more. Where one still does, the new tool gets a number of its
  own.

It is one edit, and one undo puts back the tools, the numbers and the feeds. A
tool nothing uses any more is dropped from the job when it is saved, as any is.
Neither library is changed, but for the `id` a library tool is given the first
time a job uses it.

## Shared folder

Settings' **Shared folder** is one folder for what should be the same on
every computer you use camcraft on: a folder on a shared drive or one a sync
service keeps alike, chosen on each computer
([decision 0092](decisions/0092-the-shared-folder.md)). It holds:

- `tools.toml`, the tool library;
- `machines.toml`, the machine library, with the profile files its machines
  name by a relative path beside it;
- `themes`, your own themes;
- `settings.toml`: units, decimals, dragging, generating and the theme.

Where the folder is, and the window's size and layout, stay each computer's
own. With none chosen, everything is kept on this computer, as before.

- **A folder that holds a file uses it**, so a second computer pointed at it
  has the first one's tools, machines, themes and settings.
- **A folder without one gets this computer's copy**, and the Log lists what
  was copied. This computer's own copies stay where they were.
- **Show in folder** opens it, and Settings says which files camcraft keeps
  there.
- **Stop sharing…** gives this computer its own copy of the folder's tools,
  machines and themes, as they are then, and uses that from then on. A file of
  this computer's own that differs is kept beside it, as `tools.old.toml`. The
  folder is left as it is. While the folder cannot be reached, this computer
  keeps the copies it is using.
- **Move to a folder of its own…** is there where the folder has other files
  too. It moves camcraft's files, and nothing else, to a folder `camcraft` in
  it. A computer still pointed at the first folder finds them there, if its
  camcraft is new enough to look, so update the others first.
- **Nothing is written over a file another computer changed** since it was
  read here. The libraries say so and keep the edit unsaved until **Read
  again**; a setting changed on both computers keeps both changes, this
  computer's on top where the same one was changed.
- **Changes made elsewhere are taken up** as the app comes to the front and
  as Settings opens, where nothing here is unsaved.
- **A folder that is not there** (a drive not plugged in, a network folder not
  connected) has a card on the start screen for as long as it is missing, and
  Settings says so too. **Try again** on the card looks for it again, as coming
  back to the app does. With a job open, the job's Log says it once, and
  opens. This computer's own copies are used meanwhile. When the folder is
  back its files are used again; what was changed here meanwhile stays in
  this computer's copies, never written over the folder's, and a message
  says what was changed and which file it is in. Where nothing was, nothing is
  said.
- **Choosing another folder** first saves each library where it is; one with
  an edit that cannot be saved there is not moved, and the Log says why.

`CAMCRAFT_TOOL_LIBRARY` and `CAMCRAFT_MACHINE_LIBRARY` are over the folder:
the library one names stays where it points, and Settings says so. A tool
library folder chosen in an earlier camcraft becomes the shared folder, and
the rest is copied into it as the app starts. The command line reads neither
library nor these settings ([command line](command-line.md)).

## Themes

Settings' **Theme** chooses the window's colours. *System*, the default,
follows the desktop's theme on Omarchy: its `colors.toml` is read as the app
starts and watched, and the window changes with it as soon as the theme is
switched, a light theme light. Elsewhere *System* is the design system's,
dark, as *camcraft* is everywhere. Then come the 23 themes Omarchy ships,
bundled in the app (`assets/themes/`, as Omarchy has them). Last are your
own: palette files in Omarchy's `colors.toml` format, kept in camcraft's
themes folder (**Themes folder** opens it; it is the shared folder's
`themes` where one is chosen), a `name.toml`, or an Omarchy
theme's folder dropped in as it is. The one chosen is watched too.
The surfaces, hairlines, text and accent are
the theme's; what says something keeps the design system's colours: the
moves by role, the axes, picks and boundaries in the view, the stock, and
ok, warning and error. A light variant of the design system, for *System* to
follow the OS's light or dark, is planned
([decision 0018](decisions/0018-themes.md)).

## Design system

The claude.ai/design project "CamCraft Design System" is copied whole into
`crates/camcraft-ui/design/system/`. `theme.rs`, in that crate, mirrors its tokens, and tests hold
them to the CSS; `theme::apply` gives every window its graphite surfaces,
hairlines, 2 px corners, amber selection, and IBM Plex Sans and Fira Code, bundled
with a cut of Lucide for icons (`assets/fonts/`). `widgets.rs` has the components
egui lacks: buttons by role, tabs, cards, tags, diagnostics, status dots, empty
states.

A control with an on and an off says which it is by three things at once,
never by colour alone: the accent (a fill, an edge or an underline),
SemiBold words, and words that are the strongest in it, the off ones
quiet ([decision 0098](decisions/0098-how-a-control-says-it-is-on.md)). A
row of choices (millimetres or inches, climb or conventional) is one sunken
track with the options flat in it, the chosen one a piece filled with the
accent. A box ticked is filled with the accent and ticked in the words that
read on it. A button that stays lit while what it opens is open (the top
line's Tools, Machines, Settings, Checks and Log, a job's tab, the Display
button, an option in a drop-down list) has the accent's tint and an edge in
it. A tab showing is underlined in the accent. Every theme is held to it by
tests; the UI picture `control_states` draws each shared control in each
state side by side.

## Seeing the real UI without a screen

```sh
cargo test --release -p camcraft-gui --features ui-snapshots -- --ignored
```

writes PNGs of the real UI to `target/ui-snapshots/`: the main window after a run,
setups in tabs, the setup panel, the tool manager, the machine library, an
operation's surface groups, the lego brick and a full sheet playing, and what
the tool does under the playhead with the path coloured by each measure
(`cut_analysis`). `docs/images/app.png`, the README's picture, is its
`readme_block_finish.png`, drawn sixteen by nine by `readme_picture`, and
`docs/images/app-light.png` is the same picture on the Catppuccin Latte
theme, its `readme_block_finish_light.png`, for a light page.

The tests that click and type in the shared fields are `camcraft-ui`'s and need the
same feature: `cargo test -p camcraft-ui --features ui-snapshots`.

The harness draws on the computer's graphics card, as the app's window does,
and in software only where it has none: the pictures are for looking at, not
for comparing pixel for pixel. In software a frame of a full sheet, or of
anything while a heavy build runs, can take longer than the ten seconds the
harness waits for it, and that picture is skipped, said so in the test's
output; where nothing can draw at all, every picture is.
