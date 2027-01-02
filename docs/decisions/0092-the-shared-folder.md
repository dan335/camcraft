# 0092 — The shared folder

> **Amended 2026-12-30.** Two things were hard to see: which files were
> camcraft's in a folder that held others, and that the arrow beside the setting
> went back to this computer's old tools.
>
> - **Stop sharing…** takes the arrow's place. It copies what the folder has to
>   this computer first (`shared::take_home`), so the tools stay the ones last
>   seen. This computer's own file, where it differs, is kept beside as
>   `tools.old.toml`. If a copy fails, the folder is still used.
> - **Settings lists camcraft's files** in the folder, with **Show in folder**.
> - **Move to a folder of its own…**, offered where the folder has other files,
>   moves camcraft's into `camcraft` inside it (`shared::move_to_own`). Each is
>   renamed, not copied: two copies would drift apart. A chosen folder with
>   neither library in it, whose `camcraft` has one, is read as that folder
>   (`Reach::of`), so the other computers follow without being told. An older
>   camcraft does not, and fills the first folder again from its own copies,
>   which the question says to avoid by updating first.

**Status:** decided, 2026-12-10, the design the owner approved that day;
built, with what was left to the worker settled as its section says. No
program moves: this is the app's settings only. · **Milestone:** 0.23.0

## Question

Settings had one place to choose: the folder the tool library is kept in, so
that several computers could share one. The machine library, the themes and
the settings themselves had none: a person with two computers kept two sets
of machines and set the units twice. What should be shared, how, and by what
rules?

## What was so

- **The tool library** was `tools.toml` in the app-data folder, or in the
  folder chosen under *Tool library*, or where `CAMCRAFT_TOOL_LIBRARY` said.
  A folder chosen that held a library was used as it was; one without got
  this computer's. The manager kept the text it last read or wrote and
  refused to write over a file that differed from it, saying so, with
  **Read again** to take the other computer's. It read the file again, where
  nothing was unsaved, as its window or a tool picker opened.
- **The machine library** was `machines.toml` beside `tools.toml` in the
  app-data folder, or where `CAMCRAFT_MACHINE_LIBRARY` said. It wrote over
  whatever was there, and never read the file again while the app ran.
  Profile files its machines name by a relative path are found from its
  folder.
- **Themes** were palette files in the config folder's `themes`.
- **The settings** (units, decimals, dragging, generating, theme, the tool
  library's folder) were in eframe's storage with the window's layout.
- **The command line** reads no library and no app setting: a job file holds
  every tool and machine it uses.

## The design chosen

One setting, **Shared folder**, takes the place of *Tool library*. The folder
holds:

- `tools.toml`, the tool library;
- `machines.toml`, the machine library, with the profile files it names by a
  relative path beside it, so they are found from it as before;
- `themes/`, the palette files and theme folders;
- `settings.toml`, the preferences that are the same on every computer:
  units, decimals, dragging, generating and the theme.

Where the folder is, and the window's size and layout, stay each computer's
own, in eframe's storage.

**One set of rules for every file** (`camcraft_session::shared`):

- *A folder that holds the file uses it.*
- *A folder without it gets this computer's copy* (`shared::fill`): the file
  from where it was kept until then; for the machines, their relative profile
  files with it; for the themes, every file, where the folder has no
  `themes`. Nothing is copied over a file that is there.
- *Nothing is written over a file changed elsewhere since it was read here*
  (`shared::Kept`): each holder keeps the text it last read or wrote, and
  writes only where the file still holds it; a file it never read, only
  where there is still none.

The tool library's rule is the model, and it is now one mechanism, `Kept`,
the four use: the tool and machine managers save through it, the
preferences are written through it, and `fill` copies only where nothing is.
The machine library gains what the tool library had: it is not written over
another computer's change, it is read again where nothing is unsaved as its
window opens (and, with a shared folder, as the app comes to the front),
and **Read again** is on its status line when a save was refused.

`CAMCRAFT_TOOL_LIBRARY` and `CAMCRAFT_MACHINE_LIBRARY` still win: the library
one names stays where it says, the rest go to the folder. With no folder
chosen, everything is where it always was.

**The old setting becomes the new one, with no question**: the folder a tool
library was kept in already holds `tools.toml`, which is where the shared
folder keeps it, so it is read as the shared folder (a serde alias on the
setting) and the rest is copied in beside it as the app starts.

## Amended 2027-01-02: what the start screen says

The owner saw two lines on the start screen at once, the folder "cannot be
reached" and "can be reached again", each the width of the window. The start
screen drew the app's log, where a state that had passed stayed for good.

- **Missing is a state, not a line in the Log.** The start screen has one card
  while the folder is not there, with Try again, and none once it is. With a
  job open, the job's Log says it once: the app's own Log cannot be seen then,
  and used to open without it.
- **Back is said only where something was changed here meanwhile**, naming the
  tools or the machines and their file. A network folder that is connected a
  little after the app starts is back with nothing changed, and that is not
  news. Changed settings are said to be back to the folder's, as they are.

This replaces what is said of the Log under *A folder that cannot be reached*
below.

## Settled by the worker, as the brief asked

- **A folder that cannot be reached** (a drive not there, a network folder
  not mounted, as `is_dir` tells): the Log says so as the app starts or as the
  folder is found gone, and opens, and Settings says so in the warning colour
  under the folder. This computer's own copies are used meanwhile, edited and
  saved there. When the folder is back, its files are used again and the Log
  says that what was changed meanwhile is in this computer's copies only:
  nothing of this computer's is written over the shared files, as the tool
  library never wrote over another computer's change. Copying the changes
  across, or offering to, was weighed and left out: it is the same write over
  a file another computer may have changed, and a person who wants a tool
  from the local copy can open it from there.
- **When the folder is looked at again**: as the app's window comes to the
  front, and as Settings opens, not every frame, since a network folder can
  be slow to answer. Then a folder gone or back is placed anew, and, where it
  is there, a library another computer changed is read again where nothing
  here is unsaved, as the tool library was, and so are the preferences.
- **A preference changed here** is written to `settings.toml` once editing
  has settled, through `Kept`. Where another computer changed the file since,
  its preferences are read and this computer's changes since its last read go
  on top, one setting at a time, so neither computer's change is lost; then
  it is written again.
- **A move refused**: choosing another folder first saves each library where
  it is. A library with an edit that cannot be saved there (another computer
  changed the file) is not moved, the Log says why, and the setting goes back
  to where everything still is.
- **The command line** stays as it was: it reads no library and no app
  setting. docs/command-line.md says so, and how the app finds the libraries
  (the folder, or the two variables).
- **The words**: the row is *Shared folder*, **Choose folder…**, and under it
  the folder (or *None chosen: each is kept on this computer only.*, or the
  warning) and then one line: *Your tools, machines, themes and these
  settings: the same on every computer that uses this folder.* A library a
  variable keeps elsewhere is named under it.
- **Themes** keep one process-wide folder (`themes::keep_in`), so the menus
  that list them ask nothing new; the theme shown is found again when the
  folder changes.

## What was weighed and not chosen

- **A folder per library**, as before for the tools: more to choose and to
  get wrong, and the owner asked for one place.
- **Watching the files every frame**: a network folder can block; the
  moments the person comes back to the app are when another computer's
  changes matter.
- **The window's layout shared too**: screens differ between computers.

## Not done

- Nothing tells a computer, while its window stays in front, that another
  wrote the folder; it is seen the next time the app comes to the front or
  Settings opens.
- What was edited here while the folder was away is not offered for copying
  across.
