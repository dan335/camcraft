# 0103 — Generating shows over the view, and the dock keeps still

**Status:** proposed, 2026-12-11, from the coordinator's brief for branch
`quiet-dock`; built there, waiting on the owner seeing the pictures. No
program moves: this is the app's window only. Amends
[0093](0093-what-is-shown.md), which put the generating bars in the dock.
· **Milestone:** 0.24.0

## Question

With the bars in the dock, the dock grew while anything generated and
shrank after. The transport, the timeline and everything above them moved
up and back, and the view lost height, every time a setup was generated,
which happens by itself after every edit. How should generating be shown so
that nothing else moves?

## Decision

- **The dock never changes its size or arrangement because of generating.**
  It holds what it held at rest: the line (the switch, what the setup is,
  *as run on*, the button opening it), and with Simulate on the transport and
  the timeline, or the opened dock.
- **One fixed place for Generate and Stop.** The line's right end has one
  place, the same width whatever it holds: *Generate* where the setup shown
  wants it and nothing generates, *Stop* or *Stop all* while anything
  generates, else nothing. Why a run failed stays in the line, in red.
- **Generating shows over the foot of the 3D view**, a margin from its
  edges, no wider than 820 points, on a scrim that reads over any picture:
  - a thin bar for all runs, its percent and time, and a line saying what
    is being done;
  - a row for each run, as before; four at the most, and no more than
    half the view holds; the rest counted under them. (At first a single
    run's row showed only while the pointer was over the overlay or after
    its arrow was clicked. The owner found that odd and slow to answer, so
    since 2026-12-16 the rows always show and there is no arrow.)
  - at most 212 points tall.
  - each row's Stop wholly in sight at its right end, at every window size
    the app allows, keeping its size. Where the row is short of room, its
    bar gives way first, down to 48 points; then the setup's name, shortened
    with an ellipsis and whole on hovering it; then the words saying what it
    does; the bar last. Nothing overlaps and nothing wraps. Added
    2026-12-15, on branch `stop-fits`.
- **It fades.** In over 0.2 s once generating has gone on half a second (as
  before, so a run over at once shows nothing); it lingers 0.8 s at full
  once all is generated, then fades out over 0.2 s. A run stopped or failed
  goes at once. Where animations are off (egui's animation time zero) the
  fades are cuts. The app has no reduced-motion setting of its own yet.
- **It takes no pointer but its own controls.** It is drawn in the view's
  own area, after the view, its words not selectable: a drag that starts on
  it turns the view, and a click on it reaches the view. Only its arrow and
  its Stops take a click. The bar keeps its accessible role (a progress
  indicator) and value.
- **The tree's thin bars stay** as they were.

## Why

The dock is where the person's hand and eye rest while they cut: the
transport, the playhead, the timeline. A strip of chrome that jumps on
every edit makes it hard to use, and moving the view's foot moves the part
on screen. The view has room at its foot, and a scrim there costs a band of
picture for a few seconds, not a jump. One fixed place for Generate and
Stop means the button to stop is where the button to start was.

## Pictures

`generating_over_the_view`: at rest, one setup generating, both with the
second waiting, the linger, a failure, a stop, and Simulate on with the
last run's material kept; each at the opening and the least window, dark
and light. It also checks that the dock's rectangle and Generate's place are
the same before, during and after, with Simulate off and on.
