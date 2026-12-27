# Simulation, verification and playback

The simulator verifies every run against the stock, and the gate refuses a program
it has not verified. The same simulated stock is what the app plays back. Whether the
program cuts into the part is asked of the part itself as well, with no grid
between (CC112, [What each check can see](#what-each-check-can-see)).

## The stock

The stock (`camcraft_sim::stock::Stock`) is the top of every column, a height
field seen from above, and what lies beneath the tops (`Under`): for each column a
bottom, and any voids between it and the top. A cutter from above takes stock
only from the top of a column, so a run never changes what lies beneath: it is
built once and shared by every copy of the stock, every keyframe and every
checkpoint. A cut that lowers a top into a void leaves it at the highest stock
under the cut, or at the floor where the column has none left, so the height field
is always the real top; and how deep a cut went (a rapid's contact too), what it
removed, and the volume count the stock, not the voids
([decision 0079](decisions/0079-material-beneath-the-top.md)).

What lies beneath is how a later setup is to start from what earlier ones left: a
pocket cut from the top is, seen from underneath, a bottom above the floor; a slot
along a side, seen from its end, a void. The simulator builds such a start
(`Stock::carried`): the later setup's own fresh blocks, less what each earlier
setup removed at each of its places, from its own grid, turned from that
place's frame into the frame of the place here that continues it
(`camcraft_engine::setup::frame::between`), and only where the earlier blocks truly are.
The blocks stand on their own bottoms: the floor, a millimetre under them so
that a cut through reads as through, holds no stock in a carried start, and
is only the height a column's top falls to when nothing is left in it, so from
beneath the stock shows all the earlier setups cut. It
never reads less stock than is there, and every point it carries as stock
lies within one earlier cell, across the earlier frame, of stock that is there.
Turned over, heights carry exactly; stood on a side, each later column reads a
line across the earlier grid, over by at most one earlier cell along it where it
lies on an earlier row. So a carrying setup's grid is laid on the earlier one's
(`lined_up`): its nodes the earlier nodes turned, at the earlier pitch or a whole
division of it no coarser than the setup's own, within the cell cap and no finer
than 0.02 mm, or its own grid when none is. It is laid as the earlier setup's
first place is turned here; with several places, the others are read between
its columns, the stock kept wherever any column had it.

A run builds one for a setup that starts from what others left (`starts_from`,
`camcraft_engine::run::run_prepared_from`), from the last keyframe each of them ended with,
its places and its blocks (`SetupResult::left`), the grid laid on that of the
setup it names. It is built once for the same stock left and kept with the
setup as made ready (`Prepared`), so a run again from it as made ready starts from the
very same stock, shares what lies beneath it, and puts back an operation it
keeps instead of cutting it again. It is the run's first keyframe, so playback
starts from it, and the part's surface the verifier holds the stock to is
laid on its grid. A setup that starts from fresh blocks makes a stock solid from
its tops down to the floor, as it always did, on its own grid, cut by the same
loop, cell for cell.

The stock also says what of a block still stands (`stock::stands`): the box
round what is left of it, and how many of its columns still reach a level.
A setup that starts from what others left is laid out on that: its heights,
its work zero and each program's line about Z0 are measured on the stock as
it stands, not on the block as bought
([decision 0108](decisions/0108-the-stock-as-it-stands.md)). And it finds
where the part has an opening, seen from above, that no tool of a given
radius fits into, a hole, a slot or a gap, and the stock left standing
there (`stock::openings`). No column of the part is under that stock, so
the verifier cannot judge it; CC258 reports it
([decision 0110](decisions/0110-stock-in-openings-and-tabs-that-hold.md)).

What reads the stock reads what is beneath where it must. Whether a tool from
above meets the stock, and how high the stock stands, the tops answer exactly,
as the tops are the highest stock: the verifier, leftover, the guard, rapid
contact and the reading's question of where the tool is cutting read them
alone. How much stands between a top and a lower height they cannot answer once
something lies beneath, so those questions are asked of the columns' pieces
(`Stock::above`, `Stock::tops_within`): the depth the reading takes the chip from,
the skin left on the part, the stock a pocket clearing level and an adaptive
level clear in a setup that starts from what others left, and the volumes
`camcraft compare` and the held programs' figures count. Each asks once, outside
its loops, whether anything lies beneath, and where nothing does it is the code it
always was ([decision 0079](decisions/0079-material-beneath-the-top.md), stage 6).

### Resolution

The grid follows the job (`camcraft_engine::run::sim_pitch`): fine enough that the setup's
narrowest tool cuts a slot 8 cells wide, never coarser than tolerance × 8, finer
still to spend 2 million cells on a small stock, and never more than 64 million
cells (`MAX_SIM_CELLS`), never finer than 0.02 mm. So:

- the lego brick at 0.053 mm;
- a 300 mm stock with a 1/32" cutter at 0.1 mm;
- a full 5' × 12' × 8" sheet at 0.4 mm with a 1/4" cutter, and at 0.3 mm (the cap)
  with a 1/16".

The verifier runs on the same grid, its budget the tolerance, the smoothing
tolerance and the pitch.

### Sweeps

Sweeps are exact where they can be. A level move is swept in closed form (every
cell to the tool's underside at its distance from the move's line, in parallel
rows for a long pass), a move straight up or down is the tool at its lowest end,
and only climbing moves are sampled every half cell. A climbing move's samples
are taken a row of cells at a time, each row by every sample over it in order,
and a cell already at or under the lowest the tool comes on its row is passed
over, as the tool's profile only rises away from its axis: the same stock,
bit for bit, as stamping each sample in turn over every cell it reaches, about
ten times faster on a 3D finish. The part surface is rasterised triangle by
triangle, over the part's own footprint only.

### Walls

Beside a vertical wall a column's height cannot tell a hair past the wall from a
gouge the wall's height deep. `PartSurface::reaching` judges the stock against the
lowest the part comes within the budget across (none beside no part, or past the
grid), looked for only where the stock is already that far below its own
column. So walls are judged across as well as down.

Leftover (CC206) is judged across within the same reach, the other way up. A
cell straddling the sharp top of a steep wall holds the top's height, though the
stock in it is less than a cell wide, while its own part height is a point
down the face, millimetres lower. Where the part within the reach stands more
than the leftover limit above a column, the stock there is measured from the
highest the part comes within the reach; elsewhere, on a flat or a slope that
rises less than the limit within the reach, from the column's own height, as
before. Stock above the wall's top, or wider than the reach beside it, is
still counted. The app colours leftover by the same lookup, cell for cell.

### What each check can see

**The stock on its grid (CC107)** is judged column by column against the
part sampled on the same grid. Its budget is a whole cell more than the
tolerance, and its reach across, the budget over the pitch, is a little over one
cell, so a column is judged against its four neighbours. That makes it blind to:

- a rib or pin narrower than two cells: every cell of it is within the reach of
  the part beside it, so cut away it is judged against the plate. From three
  cells across it is always seen;
- a cut up to a cell into the part's outline, or into a through hole's wall, at
  any depth: beside a column with no part the part is judged against nothing;
- a cut into a face shallower than the budget, though the grid holds a level
  cut's height exactly.

How much that is grows with the stock, as its pitch does. Measured with a
quarter-inch flat at a tolerance of 0.02 mm (`run::tests_gouge`):

| Cut, through the whole run                   | 100 mm block (pitch 0.071, budget 0.091) | Full sheet (pitch 0.295, budget 0.315) |
|----------------------------------------------|-----------------|-----------------|
| rib cut away, half the budget wide           | CC107 passes it | CC107 passes it |
| rib cut away, the budget wide                | CC107 passes it | CC107 passes it |
| rib cut away, 4 budgets wide                 | CC107 fails     | CC107 fails     |
| rib 0.5 mm wide cut away                     | CC107 fails     | CC107 passes it |
| pin the budget across cut away               | CC107 passes it | CC107 passes it |
| pin 4 budgets across cut away                | CC107 fails     | CC107 fails     |
| pin 0.5 mm across cut away                   | CC107 fails     | CC107 passes it |
| outer wall cut 0.9 budget in, 1 or 10 mm down | CC107 passes it | CC107 passes it |
| top cut 0.1 mm into                          | CC107 fails     | CC107 passes it |
| top cut 2 mm into                            | CC107 fails     | CC107 fails     |

On the small block a feature is always seen from 0.21 mm across and never below
0.14 mm; on the sheet, from 0.89 mm and never below 0.59 mm. Smoothing widens
the budget, and with it the reach.

**The part itself (CC112)** has no grid: it fails every case in the table, on
both, at the move that makes the cut. Along every move the program feeds on, as
posted, the job's cutter, shrunk all round by the tolerance and the smoothing
tolerance, is dropped onto the part as the setup means to leave it, its declared
cuts taken away (`run::meant`), and must rest no higher than the move
(`run::gouge`). The answer is exact, with nothing sampled: the drop onto one
triangle is a concave function of where a convex tool is, so along a straight
move each triangle's depth into the tool is bounded from three points of it and
searched only where that does not decide, to rounding, and nothing is left
undecided ([decision 0045](decisions/0045-a-gouge-check-on-the-part-itself.md)).
An arc is asked as chords, with the tool shrunk that much less. A property test
holds it to an answer worked out apart, triangle by triangle, on random moves
over a dome, a wall and a plate with a hole, with a flat, a ball and a V-bit. A cone is shrunk exactly, the same cone
with its tip raised by the slack over the sine of its half-angle, so drills and
V-bits are held to it too. The moves are the engine's, before the post rounds
them to its decimals.

**What lays moves on the part asks the same question** (`cutter::keep_out`), to
the job's tolerance, as it lays them: a span of a finish, of a link over the
part, of a half turn between zigzag passes, or a helix beside a pass, is kept
only where the tool along it, shrunk by the tolerance, is shown to keep out of
the part, and split where it is not. A span short enough is shown so from the
tool resting at its ends alone; the linker asks it of the way it chose. So a program follows the part within the
tolerance, into it as well as above it: above it, by the chord's middle, as
before; into it, along the whole of every span.

CC107 is still run, as a second opinion from the stock, and every test that
runs both holds that a gouge it finds CC112 finds too. The grid is still what
the stock is: what plays back, what is left (CC206), what rest machining and
the regression figures read.

### Memory

The stock after each operation is kept packed (`camcraft_sim::stock::PackedStock`: runs of equal
heights, and machined stock is mostly flat, and what lies beneath them, when
anything does, shared rather than copied) and shared by the run and its
playback; the part surface is shared too. A full sheet at the 64 million cell cap:
the run peaks at 1.1 GB, the app at about 2.4 GB with the sheet playing
(`sheet_playback` snapshot, measured with `/usr/bin/time -l`).

## Playback

**One position.** The app's playhead is whole segments made plus a fraction of the
next. The clock, the paths drawn, the cutter (part-way along its move) and the
stock all come from it, turned into a replay position.

**The UI thread never sweeps.** Each setup being played has a thread that owns a
`camcraft_engine::run::replay::Live` stock. The UI sends the playhead when it moves; the
thread works only on the newest, 12 ms at a time, and sends back the cells that
changed, recoloured. The viewport uploads only that rectangle. "cutting…" beside
the clock means the stock is still catching up.

**Exact.** `Live` advances by whole moves and sweeps a part-way move onto the
stock, putting those cells back before the next step. Tests hold any walk,
forward, back and part-way, to `Replay::stock_at` bit for bit, and every changed
cell inside the rectangle reported.

**Rewind is bounded.** `Live` drops a packed checkpoint every 1/64th of the
program, within 256 MB a setup. The thread's idle sweep drops them all; the stock
that seeks does not pack any, so a seek someone waits on never pauses to. A
restore unpacks in place and redraws only the cells that differ, where the
stock beneath is the one the checkpoint was packed with; otherwise it unpacks
a whole stock and redraws it all. The end of an
operation is the run's own stock after it, so going there, or to the end of the
program, restores at once with no sweeping.

**Only what the cutter touched moves.** Changes are kept in 32 × 32-cell tiles:
only those are classified (in parallel, and only cells whose height changed), and
a frame uploads at most 4 million cells of them, the rest following over the next
frames, so a long seek never stalls the window. The playback thread and the UI
share one image of the stock behind a lock, taken only to classify a batch or
upload one. The same thread keeps the stock's ambient occlusion up to date:
the cells cut are shaded with the cut, so a fresh cut never shows the shade of
the surface taken away; the cells round them, whose horizon the cut changed, in
short slices when there is time.

Measured (`cargo test --release -p camcraft-gui -- --ignored keeps_up --nocapture`,
with `CAMCRAFT_SHEET_JOB` naming a sheet job for the third), the thread's work a
frame at 1,000×, and the worst rewind after the idle sweep:

| Job         | Work a frame | Worst rewind |
|-------------|--------------|--------------|
| router jig  | 2 ms         | 60 ms        |
| lego brick  | 8.5 ms       | 15 ms        |
| full sheet  | 9 ms         | 0.3 s        |

## Drawing the stock

**Walls are drawn vertical.** The stock shader traces each pixel's ray down a
pyramid of maxima (the height texture's mips) to the first column it meets: a
column's top, or its side as a vertical wall, lit by which way the stock around
it falls away so round walls read round. Rays start where they enter the box, so a
sheet seen from metres off draws as cleanly as a brick up close. Colour is one
byte a cell, mapped on the GPU, so switching stock and compare colours redraws
nothing.

**Big stock is drawn as tiles**: 2040 cells square, each its own box, textures and
pyramid, with a 4-cell apron of its neighbours so seams do not show; eframe gives
textures 8192 across at most, and a sheet at 0.3 mm is 12,000. The view frames the
part and its stock together and can always zoom out to all the stock.

**What lies beneath the tops is drawn too.** A stock carried from an earlier
setup (decision 0079) has, under the top of a column, a bottom above the floor
and voids. It never changes during a run, so it is laid out once
(`camcraft_view::stock::beneath`), in the same tiles, beside each tile's tops: the bottoms
with a pyramid of their minima, and each column's two lowest voids with a
pyramid of the voids every column of a square holds. A ray passes a square in
one step where, across it, it stays over the highest top, under the lowest
bottom, or inside a void common to all its columns; otherwise it looks closer,
down to one column, whose stock is its bottom up to its top less its voids.
So a ray stops on the first stock it meets from any side: a top, a side, a
bottom, either end of a void, a cavity's wall; and it goes on through a void,
under a raised bottom and through a hole. Faces beneath the tops are drawn in
the plain stock colour, lit; a top keeps its class colour. A bottom is
shaded by how much of the room below it it sees, as a top is by how much sky:
the same occlusion, worked out on the bottoms turned upside down. The side of
a pocket cut from the other side is shaded as a wall above is, upside down, so
a pocket seen from below reads as a pocket. The ends and sides of voids are not
shaded. A column with more than two voids is drawn with those above them
filled; the view's Display panel says how many there are, under the
stock's legend. A stock with nothing beneath is traced as it always was. The same ray is written in Rust (`beneath/trace.rs`)
and held to rays worked out by hand; without the voids' pyramid a ray along a
slot 2040 cells long runs out of its 1024 steps, with it it takes 262.

**Shaders are checked by the tests** (naga, as wgpu builds it), not first by a GPU
when the app draws.
