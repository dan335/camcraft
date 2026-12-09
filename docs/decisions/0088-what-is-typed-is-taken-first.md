# 0088 — What is typed is taken first

**Status:** built, 2026-12-09, on the inputs rework's stage 2 · **Milestone:** unreleased

## Question

A field writes nothing into the job until what is typed is taken: on Enter,
Tab, or a click elsewhere. It is taken where the field is drawn, which alone
holds the text and knows what it is read into. Anything that reads the job
or takes the field away before then loses what is typed or leaves it out:

- Ctrl+S saved the job without it; Generate ran without it.
- Ctrl+W asked nothing about a job whose only change was being typed.
- Another operation chosen in the tree, another tab, another job: the field
  was not drawn again, and what was typed was gone. Names alone had a
  mechanism of their own (`PendingName`) that kept them.

How is what is typed taken before any of these, the same way for every
field?

## The design chosen

- **At most one field is typed into.** The field with the keyboard says so
  each frame it is drawn (`ui::field::pending::typing`), and whether its text
  differs from what it was given.
- **What would read the job or take the field away asks first.** Saving,
  generating, posting, closing a job or the app, undo and redo, the tree, the
  job tabs and Ctrl+Tab go through `App::once_taken`. With an edit under way
  it asks the field to finish (`pending::finish`) and keeps the action until
  the panels are drawn, later in the same frame; with none it acts at once.
  The action is never put off to a later frame.
- **The field, asked, takes what is typed as Enter would.** Where its
  action takes it away (another thing chosen, another job, closing, undo),
  it also lets the keyboard go. Text it refuses then, with no field left to
  say so, is said in the job's log: what was typed, why, and what the
  setting still is.
- **What is chosen shows from the next frame.** A tree selection or a tab
  changed while typing leaves the old one drawn once more, its field asked
  to finish, and the new one shows from the next frame. Whatever reads the
  job does so in the same frame, after the field has taken what is typed.
- **A click elsewhere needs none of it.** The field sees the press as it is
  drawn and takes what is typed there and then, before anything drawn after
  it reads the job: that is how the tool and machine libraries' lists and
  every button keep what is typed.
- **Undo steps** ([decision 0019](0019-undo.md)) are no longer taken when the
  keyboard moves. A field writes only what it takes, so a checkpoint each
  frame where nothing is dragged and no text edit that writes as it is typed
  has the keyboard makes each value taken one step, each drag one step, and
  typing nothing. Ctrl+Z while a field holds text not yet taken is the
  field's own undo; with nothing typed, it is the job's.

## Left as it is

- A change made to the app's state by code that does not go through
  `once_taken` still takes a field away without asking it. Every way a person
  has of doing so goes through it; a new one must too.
- The formula editor and the variables panel's value still write as they are
  typed, until their own stage of the rework; while one has the keyboard no
  undo step is taken, as before.
- Text refused in a field of a job being closed goes into that job's log,
  which closes with it.
