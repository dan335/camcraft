# 0125 — Locating a block turned over on dowel pins

**Status:** decided by the owner, 2026-12-20, as piece 3 of the shop-floor
plan; built on branch `locate-by-pins`. Locate by the edges, the default,
changes no program.
· **Milestone:** unreleased

## Question

A block cut from both sides is turned over between two setups, and the
second setup has to find it again. Until now the only way was the edges:
touch off on the block after turning it, as for any setup. That works where
the block is square and its edges true, and is as good as the user's touch
off. Shops that cut both sides often do it another way: two holes bored
through the block into the spoilboard before it is turned, two dowel pins
put in them, and the block dropped back onto the pins upside down. Then it
is where it was to the play of a pin in its hole, whatever its edges are
like. The owner approved this:

- the setup that turns the block over gets *Locate by*: the edges as now,
  or dowel pins;
- on pins, the first setup drills two holes through the stock into the
  spoilboard, outside every model, on the line the block turns about; the
  second uses the same two holes, pinned, so it lines up;
- the holes are a drilling operation the setup adds and keeps up to date,
  their diameter from a pin size picked from common sizes, with a margin
  for fit;
- the view draws the pins and the line; a new check warns when a hole would
  hit a model or a fixture.

Where do the holes go, how deep, what bores them, how is setup 2's zero
found, and how is it all kept in the job file?

## Decision

1. **A setup's `locate`.** `[setup.locate]` with `by = "edges"` (the
   default, left out of the file) or `by = "pins"`, and for pins `pin`
   (the pins' diameter, 6 mm left out), `fit` (how much wider the holes
   are, 0.1 mm) and `into_spoilboard` (how far below the block they go,
   6 mm). It is `Setup::locate`, a `Locate` (`job/locate.rs`). Held to 1 to
   50 mm, 0 to 2 mm and 0 to 100 mm (`limits::setup`). The app offers the
   pins as a list of the common sizes, 6, 8 and 10 mm and 1/4, 5/16 and
   3/8 in (`PIN_SIZES`), the job's unit's first, each said in the job's
   unit; a file may give any. Turned on in a job in inches it starts at
   1/4 in, a fit of four thousandths and 1/4 in into the spoilboard
   (`Pins::fresh`). Nothing asks the user to measure anything: a pin is
   bought by its size, and the fit and depth have defaults that suit wood.
2. **The default depth.** Through the block, and 6 mm into the spoilboard:
   enough for a pin to stand in the spoilboard while the block is lifted,
   turned and dropped back on, and, through a common 19 mm board, 25 mm in
   all, the flute length of a common 6 mm or 1/4 in end mill. A spoilboard
   is surfaced again and again and is there to be cut; 6 mm of a common
   12 to 19 mm one is a small share of it.
3. **What is limited, for now.** Pins locate one block, turned once:
   the setup on pins starts from a setup that starts from fresh stock; each
   holds its layout at one place; the layout has one stock; and the turn is
   end over end about the X or the Y of the setup it starts from (the
   orientations `{ z = "-z", x = "+x" }` and `{ z = "-z", x = "-x" }` for a
   setup turned from upright; `turn_about`). Everything else is refused with
   a message saying which (`Job::check_locate`, `JobError::Pins`). These
   cover the two-sided job a router user cuts; several places, a sheet of
   blocks or a block stood on its side are left for when a user asks.
4. **Stored as an operation; worked out when laid out.** The holes are an
   operation of the setup that starts the block, first in its order: a bore,
   named "Pin holes", with a new key `locates` naming the setup located on
   them. The operation is kept in the file as any other, so its tool, feeds
   and speed are seen and changed where every operation's are, it is posted
   by the NC programs as any other and its fingerprint and run are those of
   an operation. What it bores is not stored: where the holes go, how wide
   and how deep are worked out each time the setup is laid out, from the
   pins and the layout (`Prepared::pins`, `setup/pins.rs`), and the run
   bores them as round holes (`run::pin_holes`). So they can never fall
   behind a change to the pins, the stock or the models. Storing the
   positions in the file was the other way (Considered).
5. **Kept by the job.** `Job::keep_pin_holes` adds the operation where a
   setup on pins has none, deletes it where its setup is no longer on pins,
   no longer starts from that one, or is gone, and puts an operation added
   in every NC program listing that setup's operations, taking one deleted
   out. The app calls it each frame, as it works out expressions. Deleting
   the operation in the app locates the setup by the edges, or it would be
   added again. A file written by hand must carry the operation; a setup on
   pins without one is refused, saying what to add. Renaming a setup
   renames its `locates`.
6. **The tool is the setup's own.** No tool is made up. The operation keeps
   its tool while it can bore the holes; otherwise it takes the widest that
   can of the tools its setup's other operations name. A tool can bore a
   hole where it is a flat or bull-nose end mill wider than half the hole
   (so a helix leaves no core) and narrower than it by more than a helix
   needs to turn (`cannot_bore`). With none, the job is refused, saying
   which width of tool would do and to add one or choose another pin. The
   feed and speed are those of the first operation of the setup with that
   tool. It bores down a helix 1 mm a turn (1/25 in in inches), with no
   leads: an arc lead swings out by the tool's radius, and in a hole that
   leaves the tool a few hundredths round it, it would cut the wall wider
   as the tool lifts out, which the first trial showed in the simulated
   stock.
7. **Where the holes go.** On the line the block turns about: through the
   middle of the block, along the setup's X for a turn about X, its Y for
   one about Y. Turned about that line, the block covers the same ground,
   and every point of the line comes down where it was, so the holes are
   over the same two holes after the turn. On it, each hole's centre is at
   least its radius and 3 mm (`PIN_WALL`) inside the block's ends, so
   pushing the block onto its pins does not break the end out; and clear of
   every model of the layout, seen from above, by its radius, the radius of
   the widest tool either setup cuts with (`Job::pin_reach`) and 2 mm
   (`PIN_CLEARANCE`), so a pass round a model in either setup comes nowhere
   near a pin. The models are kept out exactly: each triangle's shadow,
   grown by that clearance, is cut from the line. Of what is left, the two
   points nearest the block's ends, as far apart as can be, so a pin's play
   turns the block as little as it can. They must be four holes' widths
   apart at the least (`LEAST_APART`), or a pin's play turns the block more
   than it locates it.
8. **When nothing fits, CC122 fails.** Where fewer than two places are left,
   or they are too close, the operation cuts nothing, and CC122 fails it,
   saying how far apart the holes must be and which stretches of the line
   are free, and to make the stock longer along the line, choose a smaller
   pin or locate by the edges. A hole is never put on a model, so the
   owner's "a hole would hit a model" is this failure, stronger than a
   warning: nothing is bored there. CC122 also fails holes deeper than the
   tool's flutes reach, where the tool says its `flute_length`. There is no
   check of the machine's Z travel, as a machine says none; the holder and
   the nose are kept clear of the stock by CC108 as for any operation.
9. **CC263 warns of a fixture.** A hole, in the setup that bores it, coming
   within a fixture's clearance of it seen from above is warned of, said
   of the operation boring it; a pin standing where a fixture of the setup
   located on it is, of that setup. A warning, as the owner asked: moving
   a clamp is the user's to do, and CC117 fails any move that would hit
   one.
10. **Setup 2's zero follows the pins.** The setup located on pins has its
    work zero's X and Y set where the pins put the block: the block is laid
    out as the setup it starts from has it, the zero its own `origin` names
    is found on it there, and that is turned about the line
    (`setup::pins::pinned_zero`). Along the line the zero stays; across it,
    it is mirrored about the line. Its Z is its own `origin`'s. So the
    holes are the same two points in both setups' frames, and in the
    machine's: a test runs both and finds each hole the first bored at the
    same place in the stock the second starts from, open through it, and
    the second's work zero where the block turned puts it
    (`run::tests_pins`). Only Z is touched off; the panel says so.
    What the operator is told at the machine follows from it, in the work
    zero card and in the header of every program of the setup
    (`Job::pin_role`). The setup on pins says to set the block on the two
    pins, to keep the X and Y zero the setup that bored them left, naming
    that setup and its work offset, to copy X and Y across where the two
    setups are cut on different offsets (G54 to G55), and to touch off only
    Z, where its own origin puts it; nothing in either says where X or Y
    is on the block, as the card's top view and the header's place do for
    any other setup, since touching off X or Y there would undo the pins.
    The setup that bores the holes says that they go into the spoilboard,
    so the spoilboard must stay where it is until the turned setup is cut.
11. **What the view draws.** The line across the stock's top, and each hole
    as a circle at the top and at its bottom joined at four points, in the
    fixtures' colour, wide, shown with the fixtures (`OutlineKind::Pin`).
12. **Cut tool by tool.** Where the setup boring the holes groups its
    operations by tool (`group_by_tool`, decision 0122), the pin holes are
    an operation worked out from the pins alone, before anything is cut, so
    they are marked where they cut as any other: the two holes, grown by
    the tool's reach. Listed first, and depending on nothing, they are cut
    first in any order grouping takes, as its first choice is the first
    listed that may come next; an operation that cuts over them, as a
    facing does, keeps its place after them. Moved down the list by hand,
    they are grouped as any other operation, and may be cut later than
    listed where that changes tools fewer times: they cut nowhere near the
    models, so nothing that reads the stock round a model depends on them.
    A test runs the job as kept, grouped, and finds it cut as listed; then
    the holes listed between two 4 mm contours, round the plate and round
    its hole, and finds them cut after both, the holes where they are in
    either order (`run::tests_pins`).
13. **What the gates see.** A setup located by the edges has no `locate`
    written and no operation with `locates`; its stage keys, fingerprint
    and program are as before, and every held program is unchanged. Its
    programs' header lines are as before too: only a setup that bores pin
    holes or is set on pins says more. The
    setup that bores holes has the located setup's settings in its `ground`
    stage key and its NC programs' fingerprint (`located`), as they decide
    where its holes go. CC256 does not warn of the holes going into the
    spoilboard, as the pins ask for it.

## Considered

- **Store the holes' positions in the file.** A copy has to be kept in step
  with the stock, the models, the tools and the pins, and a file edited by
  hand or an old copy goes out of step without a word. Worked out each time,
  they cannot.
- **Holes made at run time, with no operation in the file.** Nothing would
  show what bores them, with what tool and at what speed, or let the user
  change it; NC programs list operations by name. An operation the job
  keeps is seen, set and posted as every other.
- **A drilling operation.** A drill bit makes the hole its own size, and a
  router user seldom has a 6.1 mm bit; an end mill on a helix makes any
  hole wider than itself, with what the job already has.
- **Holes outside the block, in the spoilboard alone.** The block would be
  located by its edges against pins beside it, which asks the edges to be
  true, the thing pins are used to avoid.
- **A tool made for the holes.** The owner's rule is that a job names only
  tools the user has; one invented could be one the user does not have.
- **Fail where a hole meets a fixture.** The owner asked for a warning;
  CC117 fails the moves that would hit it.

## Cost

A pass over the layout's triangles once each time a pinned setup or the
one boring for it is laid out, cheap beside the run. The setup located on
pins lays out the setup it starts from again to find its zero.

## Where it is

`camcraft-core`: `job/locate.rs` (`Locate`, `Pins`, `PIN_SIZES`,
`TurnAbout`, `turn_about`, `cannot_bore`, `Job::check_locate`,
`Job::keep_pin_holes`, `Job::pin_reach`), `Operation::locates`,
`limits::setup`, `setup/pins.rs` (`Pinning`, `pinned_zero`),
`Prepared::pins`, `run::pin_holes`. `camcraft-session`: `pins` (CC122,
CC263), `stage` (`PinsGiven`), `fingerprint` (`located`), CC256's floor
in `checks`. The app: Locate by on the setup's Position tab, the
operation's note and the tree's "pins" tag, `OutlineKind::Pin`.

## Revisit

When a user asks for pins on a sheet of blocks, several places, or a block
stood on its side; if a user's pins bind or rattle at the default fit; if
a machine comes to say its Z travel.
