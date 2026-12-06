# 0079 — Material beneath the top: a stock that carries from one setup to the next

**Status:** stages 4, 5 and 6 together, 2026-12-06, with three fixes: no
wall stands past a block's edge in a carried start, a setup that starts from
one with nothing to generate is refused, and a carried block stands on its
own bottom, not on the simulator's floor a millimetre under it (below,
"Three fixes"). Stage 6 built,
the same day: every reader that asks how much
material there is reads what is beneath the tops, and in a carried setup
pocket clearing and adaptive clear a level only where material stands
between it and the level above it; no held program moves (below, "Stage
6"). Stage 5, the same day: the viewport and playback draw what lies
beneath the tops (below, "Stage 5"). Stage 4 built, 2026-12-05: the app sets `starts_from` on a setup's
panel, generates such a setup after the setups it starts from and again
when one of them changes, and plays it back from what they left (below,
"Stage 4"). Stage 3b, the same day: a run starts a setup that sets
`starts_from` from what the setups before it left, and the session, the
command line and the held programs run setups in the order that needs, with
CC116 failing one whose earlier setups did not pass (below, "Stage 3b");
programs of jobs without the key do not move. Stage 3a, the setting read and
checked, the same day. Stage 2, the simulator building a carried start on a
grid laid on the earlier setup's, and core giving the turn between two
setups' frames. Stage 1, the material holding what lies beneath its tops and the sweep
cutting through it, and stage 0, the measured trial, the same day. The owner
approved (2026-12-05) a stock able to hold what an earlier setup removed from
underneath or from a side, turned on for each setup by a `starts_from`
setting. This record holds the design as tried and every figure the trial
measured. One figure went against the design as first written: carried from
a side, the over-read is not always within one earlier cell **in height**
(below, "What the trial found", 3); the bound was restated, and a carrying
setup's grid laid on the earlier one's ("Stage 2"). · **Milestone:** after
0.16.1

## Question

A job may have a top setup and a flipped bottom setup, but each simulates
from its own uncut block. The material is a height field
(`camcraft_sim::stock::Stock`): one height a column, seen from the setup's
+Z, solid from there down to the floor. A pocket cut from the top is, seen
from underneath, material missing from the bottom of a column; a slot cut
along a side is, seen from the end, a gap in the middle of a column. Neither
can be said in one height. How should the material hold what an earlier
setup removed, so that a later setup starts from what is really there, and
what does it cost?

## The design tried

1. **`Stock` keeps its top height field exactly as it is** and gains what
   lies beneath, `under: Option<Arc<Under>>`. `None` is solid from the top
   to the floor, the material of every stock today. `Under` holds, for each
   column, the material under the top of a carried start: a bottom, and any
   voids between. A cutter whose underside only rises away from its axis
   takes material only from the top of a column, so a run never changes
   `Under`: it is built once and shared. A cut that lowers the top into a
   void leaves the top at the highest material at or under the cut, or at
   the floor when the column has none left, so the field is always the real
   top.
2. **Carrying is by resampling.** A carried start is the later setup's own
   fresh blocks, less the region each earlier setup removed (its final stock
   against its own fresh blocks), turned from the earlier frame into the
   later one (one of the 24 axis-aligned turns and a shift, as
   `setup::frame::Orientation` and `Frame` give them) and resampled once onto
   the later setup's own grid and pitch. Turned upright (the later Z along
   the earlier Z, either way: a flip) heights are carried exactly. Stood on a
   side (the later Z along the earlier X or Y) heights are quantised to the
   earlier grid's cells, always toward more material, never reading less
   than is there, and over by at most one cell of the earlier grid. Removal
   is clipped to the earlier setup's blocks. A chain (C from A and B) takes
   each removal from its own grid.

## What the trial found

1. **Nothing beneath costs nothing.** The row loop made generic over what is
   beneath, given `Solid` (nothing beneath, a type of no size), cuts every
   cell as today's loop does and takes the same time: a median of 0.098 s
   against 0.098 s and 0.099 s for two runs of today's loop (below, 2).
2. **A flip is exact in height**, to the `f32` the material is kept in. On a
   later grid whose nodes are the earlier ones, each carried bottom is the
   earlier top turned over, to the bit when the turn adds nothing to Z, and
   within one unit in the last place of the `f32` when it adds the block's
   thickness. Against the earlier moves cut directly from underneath in the
   later frame, at the cap, only 49 of 64 million columns differ, every one a
   cell exactly on a cutter's rim, which a nanometre's rounding puts in or out.
   On a grid that does not line up, a later column takes only what every
   earlier column round it removed, so a wall stands up to a cell further
   into the void than it is (at most 0.907 of a cell measured across), for
   up to 0.44 % more material.
3. **Carried from a side, it never reads less than is there, but the
   over-read along a column can pass one cell.** Over every shape, pitch and
   grid measured, not one column had less material than exact. Where the
   later columns lie on the earlier grid's rows, the over-read along a column
   is at most one earlier cell (1.00). Where they lie between two rows, a
   column takes only what both rows removed, and where a surface grazes the
   column (a round pocket's wall near its tangent) one row has cut much less
   than the line between them: there the over-read along the column reached
   31 cells (1.55 mm at 0.05 mm), 23 cells (2.34 mm at 0.1 mm) and 4.7 cells
   (1.41 mm at 0.3 mm); on the slope, 1.11 cells. Measured instead as the
   distance across the earlier frame, at the same earlier height, from a
   point carried as material to material that is there, it never passed one
   cell (0.975 at most). It cannot be less while nothing is read less than it
   is: between two rows the earlier grid knows only the two rows. So point 2
   holds only as a distance across the earlier frame, not as a height. The
   owner decides between saying so (every point carried lies within one
   earlier cell of material that is there) and laying a side setup's grid on
   the earlier rows. This trial changes neither.
4. **The layout to keep is a third one**, measured after the two the brief
   asked for: a bottom for every column, and offsets into one array of void
   ends only when some column has voids (`Hybrid`). It is the smallest for a
   flip (4.00 bytes a cell), within 1 % of the smallest for a side carry, and
   the fastest in the loop. Below, "The layouts".
5. **What it costs at the cap.** A flip of 64 million cells is carried in
   0.14 s and its `Hybrid` holds 256 MB, as much again as the top field. A
   side carry onto 64 million cells is carried in 10.5 s and holds 1720 MB:
   151 million voids, in 92 % of its columns.

## Reading

Before fixing the layouts, published work on column (dexel) and ray
representations of solids and on layered depth images:

- Tim Van Hook, *Real-time shaded NC milling display* (SIGGRAPH 1986), as its
  abstract and later work describe it: a solid kept as an extended depth
  buffer, a near and a far depth for each pixel's ray, so that cutting is
  updating depths along rays. A height field is the one-sided case; `Under`
  holds the rest of such a ray, below the top.
- Jai Menon and Herbert B. Voelcker, *On the completeness and conversion of
  ray representations of arbitrary solids* (ACM Symposium on Solid Modeling
  and Applications, 1995), its abstract: a solid as sets of parallel "in"
  segments, complete only with care where rays graze the boundary, which is
  where the side carry over-reads.
- Jonathan Shade, Steven Gortler, Li-wei He and Richard Szeliski, *Layered
  depth images* (SIGGRAPH 1998), from its project page: several depths for
  each pixel, storage growing with the depth complexity, drawn by warping the
  samples back to front with no depth buffer.
- Charlie C. L. Wang and Yong Chen, *Layered Depth-Normal Images: a Sparse
  Implicit Representation of Solid Models* (arXiv 1009.0794), sections 1 and
  2: each pixel a sorted run of depths, pairs bounding the solid; a gap or a
  wall thinner than a pixel, lying across the rays, may be missed, which is
  why they keep three images along three axes. Their per-pixel runs of depths
  are the `Offsets` layout.
- John C. Miers, Tommy Tucker, Thomas Kurfess and Christopher Saldana,
  *Voxel-based modeling of transient material removal in machining*, its
  introduction: a height map cannot hold an overhang, the limit this decision
  works round.
- Heinrich Müller, Tobias Surmann, Marc Stautner, Frank Albersmann and Klaus
  Weinert, *Online sculpting and visualization of multi-dexel volumes* (ACM
  Symposium on Solid Modeling and Applications, 2003): found by its title and
  citations only; not read.

What was taken: a column of material as a bottom and sorted voids is the
ray's run of depths; a sparse run is cheaper than a dense one when most
columns are simple; and a resampled set of rays loses what lies between rays
across them, which the side carry turns toward more material.

## What was built

The trial, stage 0: all of it test code in `crates/camcraft-sim/src/stock/`,
joined to the crate by `#[cfg(test)]` module lines only. Stage 1 (below) made
`under.rs` real code, kept the `Hybrid` layout alone as `Under`, and replaced
the copy of the loop with the real one.

- `under.rs`: the trait `Beneath`, whose `snap(ix, iy, z, floor)` is where a
  cut to `z` leaves a column's top; `Solid`; `RowBuilder` and `UnderBuilder`,
  whose `remove(ix, iy, lo, hi)` takes an open interval out of a column; and
  three layouts, each with `top_at_or_below`, `material` (a column's pieces
  under its top), `bytes` and `Beneath`:
  - `Dense`, layout (a): a bottom for every column, a bit for each column with
    voids, and the voids row by row (column, low end, high end), sorted;
  - `Offsets`, layout (b): for every column a `u32` offset into one array of
    the column's bottom and its voids' ends, none for a column solid to the
    floor;
  - `Hybrid`: a bottom for every column, and, only when some column has
    voids, a `u32` offset for every column into one array of void ends.
- `carry.rs`: `Turn { axis, sign, shift }` (the later coordinate `i` is
  `sign[i]` times the earlier coordinate `axis[i]`, plus `shift[i]`; mirrors
  refused), `Removed { after, blocks, turn }`, and `carry(fresh, &[Removed])`,
  which gives the carried tops and what is beneath row by row.
  - An earlier column removed `(cut to, block top)` where it was cut below the
    top of the blocks over it as `Stock::from_boxes` lays them; nothing where
    no block is.
  - Upright: each later column is read from the earlier column under it, or,
    between earlier columns, takes only what all of them (two or four)
    removed.
  - Side: for each later line of columns sharing one earlier row, the earlier
    nodes along the row are walked once, each node's removed heights a
    contiguous run of the line's columns, kept up as the walk goes, so the
    work is the nodes plus how far the heights change. A run of removed nodes
    from the first to the last removes from the first's position to the
    last's; a single removed node removes nothing. Between two rows, a node is
    removed only where both rows removed it.
  - Every end is rounded to an `f32` toward more material (a void's low end
    up, its high end down). Only comparisons and exact index arithmetic
    decide anything. Rows are carried in parallel and joined in order.
- `sweep/trial.rs`: `lower_row_beneath`, a copy of `lower_row` generic over
  `Beneath`, and `stamp_level_beneath`, a copy of `stamp_level` through it.
  The real ones are not changed.

The unit tests (not ignored, a tenth of a second in all): every one of the 24
turns of a block with a step, a round pocket and a hole through, against its
exact intervals (upright, equal; on a side, never less and never more than a
cell along the column, the later grid lying on the earlier rows); never less
than exact on grids that do not line up, for each shape carried both ways; a
flip on an aligned grid bit-exact; a chain of three (A cuts a pocket, B turned
over and started from A cuts a slot, C stood on its end from both); one thread
against eight, to the bit; a cut into a void leaving the material under it,
in both layouts and through the trial loop; a column cut through emptying to
the floor; and the trial loop through `Solid` cutting exactly as today's.

## Measured

On the owner's PC (12th Gen Intel Core i7-12700KF, 64 GB, Windows 11), on
2026-12-05, built for release with rustc 1.98.1, through the shared lock: 12
Rayon threads on the performance cores, below normal priority, with other
jobs beside it. By hand:

```sh
cargo test -p camcraft-sim --release --lib -- --ignored --nocapture --test-threads=1 \
  stock::carry::tests::at_the_cap stock::carry::tests::precision_on_analytic_shapes \
  stock::carry::tests::flip_against_the_mirrored_cut stock::sweep::trial::tests::lowering_rows_timed
```

### 1. Bytes and build time at the cap

The part: a block 400 by 400 by 64 mm at 0.05 mm, 8001 by 8001 = 64.02
million cells, cut by the real sweep as a part resembling a real one is cut:
faced 0.5 mm with a 20 mm flat mill; with a 6 mm flat mill a square pocket in
four steps of 6 mm, a round pocket 120 mm across in five steps of 8 mm, three
grooves 10 mm deep, four holes and the outline through to the floor in eight
steps; and a bowl 96 mm across finished ring by ring with a 6 mm ball. Level
moves and plunges only, so the yardstick below can cut the same moves. A
synthetic cut, not a public example job: those are run through
`camcraft-session`'s test support, which the sim crate cannot reach. Cut in
1.5 s; 8.69 million of 10.24 million mm³ left.

| | later grid | columns with a bottom above the floor | voids | carry | Dense | Offsets | Hybrid |
|---|---|---|---|---|---|---|---|
| flip | 8001 × 8001 at 0.05 mm | 94.0 % | none | 0.14 s | 0.05 s, 264 MB, 4.13 B a cell | 0.21 s, 497 MB, 7.76 B | 0.05 s, 256 MB, 4.00 B |
| side | 20001 × 3201 at 0.02 mm | none | 151.0 million in 92.2 % of columns | 10.5 s | 0.63 s, 2077 MB, 32.43 B | 0.91 s, 1701 MB, 26.56 B | 0.87 s, 1720 MB, 26.87 B |

"Carry" is building the rows; each layout's time is laying them out from
those rows. The top field itself is 256 MB in both. The side's carried
material is 0.072 % more than the earlier stock's volume, both summed node by
node, so the figure includes how each grid grows past the block to whole
cells. A first run gave the same to within 0.01 s for the flip and 12.0 s for
the side's carry.

### 2. Lowering rows

A grid 200 mm square at 0.05 mm, 4001 by 4001 = 16.0 million cells, 20 mm
high: a 6 mm flat mill 2 mm and then 4 mm deep, passes 4 mm apart (102), then
a 6 mm ball 4.5 mm deep, passes 1.5 mm apart (134); every pass level, the
whole grid cut. Seven rounds, each case once a round in turn, so whatever
else the PC did fell on all alike. Times include a copy of the grid (0.009 s).

| | best | median | worst |
|---|---|---|---|
| today's loop | 0.096 s | 0.098 s | 0.104 s |
| today's loop again | 0.097 s | 0.099 s | 0.100 s |
| trial loop, `Solid` | 0.097 s | 0.098 s | 0.103 s |
| `Dense`, a bottom only | 0.119 s | 0.120 s | 0.121 s |
| `Offsets`, a bottom only | 0.107 s | 0.108 s | 0.109 s |
| `Hybrid`, a bottom only | 0.102 s | 0.103 s | 0.108 s |
| `Dense`, a void under every cut | 0.338 s | 0.342 s | 0.344 s |
| `Offsets`, a void under every cut | 0.113 s | 0.115 s | 0.119 s |
| `Hybrid`, a void under every cut | 0.114 s | 0.117 s | 0.126 s |
| `Dense`, a void cut into | 0.222 s | 0.224 s | 0.228 s |
| `Offsets`, a void cut into | 0.094 s | 0.096 s | 0.102 s |
| `Hybrid`, a void cut into | 0.095 s | 0.095 s | 0.103 s |

The noise is what two runs of the same loop show: medians 1 % apart, and 8 %
between the best and the worst round of one. `Solid` is today's loop within
it, and cuts every cell the same (asserted). "A void under every cut" does
the same work as a bottom only, each lookup walking past one void; "a void
cut into" drops the top through it, so the passes after it find less to cut
and the figure is not a like-for-like cost. A first run gave the same to
within 0.003 s.

### 3. Precision on analytic shapes

A block 60 by 40 by 20 mm, cut to a round pocket 12.3 mm in radius and 12 mm
deep, to a face sloping from 3 mm up across X and Y, or with a slot 6.25 mm
wide along Y through to the floor; each earlier node set to the shape's top
over it, rounded up. Carried turned over about X ("flip") and stood on its −X
end, the later Z along the earlier X ("side"), onto a later grid of the same
pitch either lying on the earlier nodes or shifted 0.37 and 0.61 of a cell.
At 0.3 mm, 40 mm is not a whole number of cells, so the "lined up" flip lines
up in X only. Every later column over the block was compared with the exact
material there; columns past the block's own edge, where its grid grows it to
whole cells, were left out.

No column of any case had less material than exact. (The slope's lined-up
flips showed 1.8 × 10⁻¹⁵ mm short in 16 and 76 columns: where the test
worked out the exact shape, a femtometre from the node it was carried from.)
Over-read: the most along a column and across the earlier frame, in earlier
cells, then the volume more than exact.

| shape, pitch | flip lined up | flip shifted | side lined up | side shifted |
|---|---|---|---|---|
| pocket, 0.05 | 0, 0, +0 % | 240, 0.625, +0.070 % | 1.00, 0.927, +0.034 % | **31.04**, 0.968, +0.070 % |
| pocket, 0.1 | 0, 0, +0 % | 120, 0.615, +0.140 % | 1.00, 0.938, +0.072 % | **23.45**, 0.963, +0.145 % |
| pocket, 0.3 | 40, 0.479, +0.210 % | 40, 0.907, +0.435 % | 1.00, 0.938, +0.213 % | **4.69**, 0.944, +0.410 % |
| slope, 0.05 | 0, 0, +0.000 % | 0.21, 0.376, +0.038 % | 1.00, 1.000, +0.041 % | **1.11**, 0.975, +0.050 % |
| slope, 0.1 | 0, 0, +0.000 % | 0.21, 0.375, +0.076 % | 1.00, 1.000, +0.083 % | **1.11**, 0.975, +0.099 % |
| slope, 0.3 | 0.10, 0.250, +0.110 % | 0.16, 0.285, +0.172 % | 1.00, 0.727, +0.245 % | **1.11**, 0.810, +0.298 % |
| slot, 0.05 | 0, 0, +0 % | 400, 0.030, +0.093 % | 0.60, 0.600, +0.093 % | 0.60, 0.600, +0.093 % |
| slot, 0.1 | 0, 0, +0 % | 200, 0.330, +0.372 % | 0.80, 0.800, +0.278 % | 0.80, 0.800, +0.279 % |
| slot, 0.3 | 0, 0, +0 % | 0, 0, +0 % | 0.60, 0.600, +0.457 % | 0.60, 0.600, +0.465 % |

For a flip, "along a column" is the height error: 0 where the later column
lies on an earlier node; where it does not, the whole height of a wall
(12 mm at the pocket, 20 mm at the slot) at the columns next to it, standing
at most 0.907 of a cell into the void, and on the slope its rise across the
part of a cell. In bold, the side over-reads that pass one cell along a
column (above, "What the trial found", 3).

### 4. The flip against the mirrored cut

The yardstick: the earlier setup's moves, turned into the later frame, cut
the later block from underneath by the mirrored rule, `bottom <- max(bottom,
the tool's underside turned over)`, at every later node over the earlier
block; and the same with every distance from the tool's axis a nanometre
longer and shorter, so that a cell on a cutter's rim is out of the one and in
the other. Compared column by column with the carried flip, a difference over
0.0001 mm counted.

| | columns differing | carried has more material, at most | less, at most | outside the rim either way | volume, carried less yardstick |
|---|---|---|---|---|---|
| the cap (400 mm, 0.05 mm, lined up) | 49 of 64.0 million | 63.5 mm | 63.5 mm | 0 | −0.060 mm³ of 8.69 million |
| 100 mm by 25 mm at 0.1 mm, lined up | 14 of 1.0 million | 24.0 mm | 24.0 mm | 0 | −0.29 mm³ of 139107 |
| the same, shifted 0.37 and 0.61 of a cell | 38314 of 1.0 million | 24.5 mm | 0.0042 mm | 38314 | +619 mm³ of 140137 (+0.44 %) |
| the same onto a grid at 0.13 mm | 22177 of 594441 | 24.5 mm | 0.0043 mm | 22177 | +546 mm³ of 140068 (+0.39 %) |

Lined up, every difference is a cell on a cutter's rim, where the earlier
sweep and the yardstick, working the same distance out from points turned
over, round it to either side of the radius. Not lined up, the walls stand
into the void as in 3. The carried bottom also stands up to 4.3 µm above the
yardstick's (less material): where a ball's scallop peaks between two earlier
nodes, which the earlier grid never held. Against the earlier simulation, the
carry reads no less than it holds; against the real cut, it inherits that
simulation's own sampling, a few micrometres here.

## The layouts

`Hybrid` is the one to keep:

- **Smallest where it matters most.** A top setup and a flipped bottom one is
  the common job, and a flip has no voids: `Hybrid` is then its bottoms alone,
  4.00 bytes a cell, where `Dense` adds a bit a column and `Offsets` an offset
  and a bottom (7.76). For a side carry full of voids, `Offsets` is the
  smallest (26.56 bytes a cell), `Hybrid` 1 % more, `Dense` 22 % more, its
  12-byte voids each naming their column.
- **Fastest in the loop**, the one place it is read millions of times: 5 %
  over today with a bottom only, 19 % with a void under every cut. `Dense`
  must find a column's voids by searching its row, which made it three and a
  half times today's loop with voids everywhere.
- **Simple**: a bottom read directly, its voids by two offsets, no search.

Its `u32` offsets bound it to 4 billion ends, 33 voids a column on average at
the cap; past that a carry would have to be refused.

## Considered

- **Interval columns replacing the height field everywhere**, every stock a
  set of material intervals for each column. Every stock would pay for the
  rare one: a single setup's cut from the top never makes a void, and the
  sweep, the verifier, the packed snapshots, playback and the live view all
  read one height a column. Kept apart, the top field is untouched and a run
  with nothing beneath runs today's loop at today's speed (measured, 2).
- **Three sets of columns, along X, Y and Z**, as solid modelling with
  depth images does to keep thin walls in every direction. Exact in every
  direction to the grid and needed for a machine that tilts the tool, but a
  three-axis cut lowers only the Z columns: the X and Y sets would each have
  to be cut by every move, three times the work in the hottest loop and three
  times the memory, to serve only the moment one setup hands over to the
  next. Resampling once at that moment serves it.
- **Recutting the earlier programs with the tool turned**, the yardstick of
  4 done for real. Exact for a flip on any later grid (it removes the 0.4 %
  that regridding leaves and the few micrometres between nodes), but it needs
  every earlier setup's moves and tools at hand and replayed each time the
  later setup starts, and from a side the tool cuts sideways through the
  later columns, which the erosion of a column from above cannot do: it would
  serve flips only. Resampling treats all 24 turns one way, from the earlier
  stock alone.

## Stage 1

What the material is, and the sweep through it, built for real; nothing
builds a carried start in any run, so every stock a run makes has nothing
beneath, and the sweep cuts it as before, which the held programs show
unchanged on Windows and on Linux.

- **`Stock { field, floor, under: Option<Arc<Under>> }`.** `None` is solid
  from each top down to the floor. `Under` is the trial's `Hybrid`, the one
  layout kept; `Dense` and `Offsets` and their tests are gone, their figures
  kept above. It is built by `UnderBuilder` (begun from a stock, material
  taken out of a column by `remove(ix, iy, lo, hi)`, made a stock again by
  `build`, which leaves `under` at `None` where every column is still solid
  to the floor) and only read after. `Stock::field()` is `Stock::top()`.
- **What a column holds.** `Stock::intervals` (its pieces of material,
  rising), `standing` (how much stands between two heights), `stands_at` (at
  a height, its ends included), `has_material` (at a point, in the nearest
  column) and `under`. `volume` adds each column's pieces in the same fixed
  parts as before; with nothing beneath it is the same sum, to the bit.
- **The sweep.** The loop that lowers rows takes what lies beneath
  (`Beneath`: `Solid`, a type of no size, or `&Under`), chosen once a sweep
  from `stock.under()`. Through `Solid` it is the loop as it was, the same
  arithmetic in the same order. Through `Under` a cell cut to a depth is left
  at the highest material at or under it, or at the floor; the move's
  `deepest`, and so a rapid's contact depth, is the material standing between
  the depth and the top it found, and `removed` the material between the new
  top and the old, so a sweep's moves still add up to what the volume falls
  by. `sweep/trial.rs` is gone; its timing,
  `stock::sweep::tests::lowering_rows_timed`, runs the real loop.
- **Kept and put back.** A `PackedStock` holds the same `Arc<Under>` as the
  stock it was packed from, not a copy, and does not count it in its bytes;
  `unpack` gives it back. `restore` puts heights back only into a stock with
  that very `Arc` beneath it, and otherwise answers as for another grid, so
  playback unpacks a whole stock instead. Within a run every keyframe and
  every checkpoint shares the run's one `Under`, so playback restores as
  before; the replay's tests (`Live` against `Replay::stock_at`, bit for bit)
  are run again on a start with a void the roughing cuts into and a raised
  bottom it cuts through, built by hand in the test. An operation kept from
  another run (`Plan::Keep`, [decision 0017](0017-what-a-run-keeps.md)) is
  put back only where its keyframe shares the same `Under`: a carried start
  built again for each run would never be, so stage 2 should build it once
  and keep it with the layout, as the part's surface is.

Measured by hand on the owner's PC, as above, on 2026-12-05 (measurement 2's
grid and passes, seven rounds,
`cargo test -p camcraft-sim --release --lib stock::sweep::tests::lowering_rows_timed -- --ignored --nocapture`):

| | best | median | worst |
|---|---|---|---|
| the real loop, `Solid` | 0.095 s | 0.098 s | 0.102 s |
| the real loop, `Solid` again | 0.096 s | 0.097 s | 0.099 s |
| `Under`, a bottom only | 0.130 s | 0.131 s | 0.135 s |
| `Under`, a void under every cut | 0.174 s | 0.180 s | 0.183 s |
| `Under`, a void cut into | 0.125 s | 0.127 s | 0.132 s |

With nothing beneath, the loop takes what today's took in the trial (0.098 s).
With something beneath it costs more than the trial's `Hybrid` (0.103 s, 0.117 s
and 0.095 s) because it now counts material: how deep a cut went and what it
took are worked out from the column's pieces, where the trial counted the air
of a void as cut. A first version, finding the column three times and walking
its pieces twice, took 0.158 s, 0.215 s and 0.148 s. Only a carried stock pays it.

## Stage 2

The carry built for real in the simulator, with the grid a carrying setup
should use; still called by no run, so no posted program moves.

- **The bound, restated.** Nothing is ever read as less material than is
  there, the block's rim included. Every point carried as material lies
  within one earlier cell, measured across the earlier frame, of material
  that is there. Where the later columns lie on the earlier grid's rows, the
  over-read along a column is at most one earlier cell too, and a flip is
  exact in height. Why: between two earlier rows the earlier grid knows only
  the two rows, so a column there can take only what both removed, and where
  a surface grazes it that is far less than the line between them (finding 3).
  No bound in height can hold there; one across the frame does, and lining
  the grids up gives the one in height wherever it can be had.
- **The lined-up grid** (`camcraft_sim::stock::lined_up`). A carrying setup's
  grid is laid on the grid of the setup it starts from: the same nodes turned
  into its frame, at the earlier pitch divided by the fewest whole number that
  makes it no coarser than the pitch the setup would have on its own. It is
  refused, and the setup keeps its own grid under the restated bound, when
  that pitch is finer than the finest (0.02 mm) or the grid would pass the
  cell cap (64 million), counted as a run's own pitch counts it, the blocks'
  area over a cell's: counted by nodes, a 400 mm block at 0.05 mm has 8001 by
  8001 and is over it, and a part at the cap could never be turned over onto
  its own grid. On a mirrored axis the grid starts at the earlier
  node past the far side of the block, turned, not at the block's corner, so
  it reaches up to a cell before the blocks as well as up to a cell past them
  (`Stock::from_boxes_on`, which lays blocks as `Stock::from_boxes` does on a
  grid given; the fresh path is the same code, bit for bit). Turned upright,
  both axes line up; stood on a side, only the one along an earlier grid axis
  can, the other lying along the earlier Z, which has no nodes, and it starts
  where the blocks do. On a grid finer by a division, the later columns
  between earlier nodes (upright) take what every earlier column round them
  removed, and those between earlier rows (side) keep the bound across only.
- **The rim.** Removal is clipped to the earlier setup's blocks as they are,
  and to its floor, not to the cells its grid grows them to: a later column
  over a point outside every earlier block keeps all its material, and a side
  run is cut at the block's own side. (Changed since: a later column the
  later grid grows past the block takes what was left at the block's nearest
  point; below, "Three fixes".) Every precision test now takes every
  column, those past the block's sides included, and none has less material
  than exact.
- **A chain.** A setup started from another names every setup before it,
  each with its final stock, its blocks and its own turn into the later frame:
  C, started from B, which started from A, takes A's removal from A's grid
  and B's from B's. Only an earlier stock's tops are read; what lies beneath
  B is A's removal, which C takes from A itself, so nothing is resampled
  twice. Tested: A cuts a pocket, B is carried from A on the lined-up grid
  and sweeps a slot through what lies beneath it, C stands on its end and
  starts from both.
- **The turn** (`camcraft_core::setup::frame::between`): from two setups'
  frames, each later coordinate an earlier one swapped and perhaps negated,
  plus one add; held to `to.to_setup(from.to_model(p))` for all 24 × 24 pairs
  of orientations, to the bit where the sums are exact.
- **Building the rows.** Each band of 16 later rows gathers every cut from
  every earlier setup, column by column, and carves each row in one pass
  (`RowBuilder::carve`, the same as removing the cuts one at a time,
  tested; a column with no voids and one cut is cut directly), where the
  trial removed each cut by itself. A side carry's lines are put in column
  order by counting rather than sorted, and where its lines run across the
  later rows each band finds where its part of every line begins once and
  then walks them row by row, where the trial searched every line for every
  row. A row's cuts and voids, and a line's runs, are worked out in buffers
  kept from one to the next, so each allocates only what it keeps. Bands run in
  parallel and are joined in order: one thread and eight give the same stock
  to the bit (`stock::carry::tests::one_thread_equals_eight`, now in the
  determinism gate).

Measured by hand on the owner's PC, as above, on 2026-12-05, through the
shared lock with other jobs beside it: measurements 1, 3 and 4, by the
command above.

**1. At the cap.** The same part, cut in 2.6 s. "Rows" is building the rows;
"as a stock" is laying them out and putting the tops into a stock, which the
trial's figures did not count, freeing the rows' buffers among it.

| | later grid | voids | rows | as a stock | in all | beneath |
|---|---|---|---|---|---|---|
| flip, lined up | 8001 × 8001 at 0.05 mm | none | 0.28 s | 0.38 s | 0.66 s | 256 MB, 4.00 B a cell |
| side, its own grid | 20001 × 3201 at 0.02 mm | 151.0 million in 92.2 % of columns | 3.13 s | 1.73 s | 4.86 s | 1720 MB, 26.87 B |
| side, lined up | 8001 × 1281 at 0.05 mm | 24.2 million in 92.2 % | 0.60 s | 0.27 s | 0.87 s | 275 MB, 26.87 B |

The side carry cannot line up at the cap: its own pitch is 0.02 mm, half of
0.05 mm is coarser and a third finer than the finest, so it keeps its own
grid. Its carried volume is 0.072 % over the earlier stock's, as in the
trial; lined up at 0.05 mm, 0.110 %. Run beside the trial's code in the same
process, on the same input, the first version of this stage built the flip's
rows in 2.27 s against the trial's 0.33 s, and the side's in 22.4 s against
14.7 s: every row and every line allocated its lists as they grew, on twelve
threads at once. Kept from row to row and from line to line, the flip's rows
took 0.19 s against the trial's 0.20 s and the side's 4.07 s against 11.8 s.
Freeing the row buffers in parallel was tried and was no faster (0.37 s
against 0.28 s for the flip's), and taken out.

**3. Precision on the analytic shapes**, every column now, on the grid
`lined_up` gives in place of the trial's "aligned" one; the shifted grids as
before. Not one column of any case has less material than exact (the slope's
lined-up flips show 1.8 × 10⁻¹⁵ mm short in 76 and 16 columns, the test's
own arithmetic, as in the trial). Over-read along a column, across the
earlier frame, in earlier cells, then the volume over exact:

| shape, pitch | flip lined up | side lined up | side shifted |
|---|---|---|---|
| pocket, 0.05 | 0, 0, +0 % | 1.00, 0.927, +0.034 % | 31.04, 0.968, +0.070 % |
| pocket, 0.1 | 0, 0, +0 % | 1.00, 0.938, +0.072 % | 23.45, 0.963, +0.143 % |
| pocket, 0.3 | 0, 0, +0 % | 1.00, 0.938, +0.214 % | 4.69, 0.944, +0.396 % |
| slope, 0.05 | 0, 0, +0.000 % | 1.00, 1.000, +0.041 % | 1.11, 0.975, +0.050 % |
| slope, 0.1 | 0, 0, +0.000 % | 1.00, 1.000, +0.083 % | 1.11, 0.975, +0.099 % |
| slope, 0.3 | 0.10, 0.250, +0.001 % | 1.00, 1.000, +0.248 % | 1.11, 0.975, +0.292 % |
| slot, 0.05 | 0, 0, +0 % | 0.60, 0.600, +0.093 % | 0.60, 0.600, +0.093 % |
| slot, 0.1 | 0, 0, +0 % | 0.80, 0.800, +0.278 % | 0.80, 0.800, +0.278 % |
| slot, 0.3 | 0, 0, +0 % | 0.60, 0.600, +0.458 % | 0.60, 0.600, +0.458 % |

Run again on 2026-12-06 after the three fixes (below), release, the machine
otherwise idle, and the table updated: still no column less than exact. What
moved is past the block's edge, where a grid grows the block to whole cells,
mostly at 0.3 mm: such a column now takes what was removed at the block's
nearest point, the least of the nodes round it, and the exact material it is
held to is the material at that point. Against the figures first recorded:
the slope's lined-up flip at 0.3 mm went from exact to 0.10 of a cell over
along a column (its rise across the part of a cell between those nodes) and
0.250 across, +0.001 %; four of the six side carries at 0.3 mm read 0.005
to 0.012 % more volume, and the slope's across from 0.727 and 0.810 of a cell to
1.000 and 0.975, still within one cell; the slope's and the slot's shifted
side carries at 0.1 mm by 0.001 %. Nothing else moved.

The pocket at 0.3 mm now flips exactly: its 40 mm is not a whole number of
cells, and the trial's grid lined up in X only, where `lined_up` starts the
mirrored Y at a turned node. The flips onto shifted grids are as the trial
measured them. Along a column the lined-up side carry never passes one cell;
across the frame no case passes one cell.

**4. The flip against the mirrored cut**, as the trial's table: at the cap,
lined up, 49 of 64.0 million columns differ, every one on a cutter's rim
(volume −0.060 mm³ of 8.69 million); the 100 mm block lined up, 14 of 1.0
million (−0.29 mm³); shifted, 38314 columns, +619 mm³ of 140137 (+0.44 %);
at 0.13 mm, 22177, +546 mm³ (+0.39 %). The same as the trial to the figure.

## Stage 3a

The setting, read, checked and kept; no run honoured it yet, and no posted
program moved.

- **`starts_from`** on a setup (`Setup::starts_from`), the name of another
  setup of the job; left out, the setup starts from fresh blocks, as every
  file without the key did, so format 2's defaults were recorded again with
  it absent (decision 0047).
- **Refused**, each with its own error: a name the job has no setup of
  (`JobError::UnknownStart`), a setup that starts from itself or a chain that
  comes back round, naming the setups round it (`StartLoop`), and two setups,
  one starting from the other, that do not use the same stocks
  (`StartOtherStocks`): a setup can start only from what was cut out of its
  own blocks.
- **The order setups run in** (`job/starts.rs`): `Job::starts(index)` gives
  the chain a setup starts from, the first to run first and the setup it
  names last; `Job::run_order(wanted)` gives the setups asked for and every
  setup they start from, each after those it starts from, otherwise in the
  file's order.
- **Kept when the job changes**: renaming a setup renames it wherever a setup
  starts from it; removing it (`Job::remove_setup`) starts those setups from
  fresh blocks and says which. The app counts a change of the key as a change
  of the setup's layout, not only of its operations.
- **A run refused such a setup** (`RunError::StartNotMade`), rather than cut
  it from fresh blocks.

## Stage 3b

The run that honours the setting, headless: core, the session, the command
line and the held programs. The app is stage 4.

- **What a run is given.** A finished run says what it left
  (`SetupResult::left`, a `Left`): the setup's name, its frame, its blocks and
  its last keyframe. `run_prepared_from` takes, beside the layout, what the
  setups before it left; `run_prepared_planned` keeps its meaning and gives
  none. A setup without the key runs the code it always ran, bit for bit: the
  held programs say so on Windows and Linux. One with the key is given every
  setup of `Job::starts`, found by name, or it is `StartNotMade`, naming the
  nearest missing.
- **The carried start** is the setup's own fresh blocks less what every one
  of those setups removed, each from its own last keyframe, blocks and frame
  (stage 2's `Stock::carried`), on a grid `lined_up` on that of the setup it
  names, with the pitch it would have on its own; where none lines up, on its
  own grid. It is built once for the same material left and kept on the
  layout (`Prepared`, a `Memo` keyed by the very material each earlier run
  left), so a run again from that layout starts from the same stock, shares
  what lies beneath it, and an operation it keeps (`Plan::Keep`) is put back,
  not cut again. It is the first keyframe, so playback starts from it; the
  part's surface the verifier holds the material to is laid on its grid.
  `SetupResult::started_from` names the setups it started from, in the order
  they ran.
- **The blocks must be the same.** Each stock a setup shares with a setup it
  starts from must be the same block in model coordinates, to the bit, or the
  run is refused (`RunError::StartOtherBlocks`), naming the stock and saying
  what to do: a block around no models named is around each setup's own
  models, so two setups that machine other models get other blocks; name the
  models it is around in the stock. A block's margins are in the model's
  heights, so turning a setup over never makes another block.
- **Which run.** A setup's earlier setups are run for the same machine where
  they are cut on it, else for their own first machine
  (`camcraft_session::start_machine`).
- **The session's runs** (`run_setups`) run the setups asked for, each for
  every machine it is asked for, after every setup they start from, each
  once; a setup only started from runs but is not among those asked for, and
  the command line writes only what was asked for. A setup run for a second
  machine shares the first machine's layout, and with it the carried start,
  so what it keeps is put back. The app's and a test's one-setup runs
  (`run_setup_on`, `run_setup_planned`) run the setups it starts from first.
- **CC116** fails a setup whose earlier setups did not all pass their checks.
  It still runs and plays back, but is not posted. Its other checks keep their
  own rules, on the material it really starts from.
- **The fingerprint** of a setup that starts from others takes in each of
  them whole, with their tools, stocks, models and machine; none is added for
  one that starts from fresh blocks, so every fingerprint recorded before is
  as it was.
- **The toolpaths are not changed.** Strategies plan over the tops; where
  an earlier setup cut part way in from the other side, what lies beneath
  the later setup's tops, its operations go through as through material, and
  the simulator counts it air.
- **Measured** on `fixtures/jobs/two-sides.camcraft`, the lego brick: from
  above, faced, roughed and its walls finished in a band down to 15 mm over
  its bottom; turned over, faced, its hollow roughed and finished, and cut
  out to 0.5 mm into the top's band, leaving tabs. Release build, 12
  threads, by `run::tests::two_sides_measured` (by hand), each move of the
  bottom's operations swept alone into the material it meets and counted in
  material where it lowered any cell. With the setting on, against off: the
  carried start on the top's own grid (0.0649 mm, lined up, the grid shifted
  0.010 mm in Y from the bottom's own); removed 74,097 mm³ against 74,939,
  the 842 mm³ less all in the cut-out's last half millimetre, which the top
  had taken; fed moves 18,753 mm in material and 8,641 in air against
  18,829 and 8,678, no whole move of the cut-out in air (its last level
  still cuts 2.5 mm of material under the half millimetre of air); 70
  rapids both ways (855 mm against 853, the facing's first) and 51 lifts; every check passed both ways,
  34 against 33, the one more CC116; CC206's note 70 places and 2.0 mm²
  against 76 and 0.3 mm², the difference one row of cells along a step of
  the underside, 1.00 mm high, where the shifted grid samples the step on
  its other side. The bottom's run took 5.4 s against 4.9 s in the test;
  on the command line, asked for the bottom alone, the top and the bottom
  ran in 16.3 s, peak working set 181 MB, against 11.0 s and 104 MB for the
  top alone and 5.1 s and 91 MB for the bottom from a fresh block. Each
  tab is 1.5 mm thick, not the 2 mm asked: the top took the half
  millimetre of it above its band's floor.

## Stage 4

The app's side: the setting on the setup's panel, the order runs are made
in, and when a setup is out of date. Nothing a run makes changes, and no
program moves.

- **The setting.** The setup's *Parts* tab has **Starts from**: *A fresh
  block* or what another setup left. It offers only the setups the job takes:
  `Document::starts_offered` sets each candidate on a copy of the job and asks
  `Job::check_starts`, the very check a run makes, now public, so there is no
  second rule. A file that names one the job refuses opens, as any other
  refused setup does, and says why where it cannot be generated. Saved
  defaults never hold it: a new setup starts from a fresh block, and the
  setting put back goes to one. A copy keeps its original's where the job
  takes it. Undo and redo treat it as any other setup field.
- **When it is out of date.** A setup's inputs hold those of every setup of
  `Job::starts`, each for its `start_machine`. A change to one of them puts
  it out of date and stops its run in flight from its first operation; it
  stays drawn, out of date, until it is made again, and keeps nothing: its
  layout is the same, but what it starts from is not. A change to the later
  setup alone keeps what it kept before, and its kept operations are put
  back on the carried start kept with the layout, not cut again. Operations
  that clear what earlier ones left (`uses().rest`) are looked up again only
  where what the setup starts from is the same.
- **The order.** A setup is not started while a setup it starts from is
  generating, not generated, out of date, stopped or failed
  (`Document::waits_for_start`); the tree says *waits for 'top'* and the
  footer what it waits for. One that did not pass its checks is not waited
  for. Started, the worker is given the runs of the setups it starts from,
  for the machine `start_machine` names, and runs it with `run_setup_from`.
  With generating by itself off, *Generate again* on it generates first the
  setups it starts from that need it, then it.
- **Removing and renaming.** Removing a setup clears `starts_from` where it
  was named (`Job::remove_setup`) and the log says which; those setups are
  out of date and made again from fresh blocks. A rename is followed.
- **CC116** in the app: a later setup whose earlier one did not pass runs,
  plays back and is refused like any setup that fails a check, so it is
  not posted by itself nor without asking.
- **Playback** is unchanged: it starts from the run's first keyframe, the
  carried start.
- **Tests.** `document::tests_starts`: what the choice offers; a job file
  with a loop; the later setup waiting while the earlier one runs; an edit
  to the earlier one remaking both, one to the later remaking it alone;
  CC116; removing and renaming; and the two-sided fixture played back by
  the app's own playback thread, forward and back, against the keyframe
  with the moves up to it swept in. `ui_snapshots::setup_starts_from` draws
  the panel and the choice open.

## Stage 5: drawing

The app draws what lies beneath a stock's tops (`camcraft-gui`,
`stock/beneath.rs`, the stock shader). What is beneath never changes during a
run, so it is laid out once for the run, in the viewport's tiles (2040 cells
and an apron of 4), beside the tops: each column's bottom, with a pyramid of
the bottoms' minima, and its two lowest voids, with a pyramid of the voids
every column of a square holds (the two longest that all its columns share).
It is laid out again only when the run's `Under` is another one; the steps of
playback move the tops alone, as before. A ray passes a square in one step
where, across the square, it stays above the highest top, below the lowest
bottom or inside a void every column holds, and looks closer otherwise; a
column's material is its bottom up to its top, less its voids, clipped at the
top as it falls. So a ray stops on the first material from any side and goes
on through voids, under raised bottoms and through holes. A column with more
than two voids is drawn with the ones above filled, and the image counts such
columns. Faces beneath are the plain material colour, lit; a top keeps its
class colour. A stock with nothing beneath takes the old path in the shader
unchanged, and every UI picture was the same.

Measured at the cap, 8001 by 8001 cells at 0.05 mm, release build, on the
shared PC: laid out in 0.23 s for a flip, 341 MB, 5.6 bytes a cell; in 0.83 to
0.92 s for a side carry with voids in every column, 1706 MB, 28 bytes a cell,
held once on the CPU and once on the GPU. The first frame with it, the upload,
took 0.83 s for the flip and 9.0 s for the side carry; a frame after took
0.21 to 0.23 s beside 0.09 to 0.10 s with nothing beneath, in a test window
that reads back every frame. Without the voids' pyramid a ray along a slot
2040 cells long ran out of its 1024 steps; with it, it took 262.

### Looked at, and what changed

What is laid out is kept by the `Under` itself (`Stock::under_shared`,
compared with `Arc::ptr_eq`) and the grid's size and floor, and `Kept` holds
that `Under` while it keeps what was laid out from it, so no other can come to
stand at its address. Played back, two-sides' bottom setup is laid out once
across 40 stops forward, a seek back, the start and the end; again only when
the occlusion is worked out whole, which lays out the tops and what is beneath
together.

The first pictures showed a pocket seen from below only by its far wall: its
raised floor was the underside's colour and light. A bottom is now shaded by
the tops' occlusion (`stock_ao`) worked out on the bottoms turned upside down,
one byte a cell more, at one level; and the side of a pocket cut from the other
side as a wall above is, at its deep end by what the raised bottom beside it
sees, at its mouth by what its own bottom sees. The pocket's floor now darkens
along its walls. The reach is the tops': 4 % of the stock's longer side, 2 to
40 mm, so on the 60 mm hand-built stock it reaches about 2.4 mm from a wall.
Walls beneath stripe up and down as walls above do, lit by the same staircase
normal; they were left as they are.

A ray beneath had leaned a thousandth of a cell along both axes past every side
it crossed, so one that crossed a side within that of a corner was put into the
cell across both and met the wall from within material: a bright speck on a
hole's wall, seen from above at the rim, 21 of some 74,000 side hits on a
hand-built hole. The old path in the shader does the same and shows the same
specks; it was left as it is. A ray beneath now leans along an axis only while
it is within that hair past the side it crossed on that axis, kept by where
along the ray it crossed. Taken instead from the face it last came onto, the
lean was lost when the ray went down onto a top a hair past a side, and on the
GPU such a ray went back and forth between two levels until its 1024 steps ran
out: single black pixels, 16 in a close picture of two-sides. The Rust trace,
whose arithmetic rounds otherwise, never did it in a million rays aimed at the
same stock. No picture has one now. Through a corner exactly, the ray is taken
to have come in by the side with no material beside it.

The shading costs time where it is laid out, on the playback thread. At the
cap, as above, laying out took 3.6 s for a flip whose bottoms are pockets 400
cells across, 2.7 s of it the shading; 6.3 and 2.2 s for the two side carries,
4.1 and 1.0 s of it the shading; and 44 s for the flip above, whose bottoms
change height at every cell, 42 s of it the shading. The occlusion works out
alone every cell within a sample of a wall, and there every cell is: a worst
case no cut surface comes near, the same the tops' occlusion has. What is laid
out is now 6.6 bytes a cell for a flip, 405 MB, and 29 for a side carry,
1770 MB.

Where columns are drawn filled, the playback panel says how many, in words,
under the material's legend.

Pictures of two-sides' bottom setup, run through the session so its start is
the carried one (`material_beneath_two_sides`): from above, the start is the
uncut face, and the end shows the hollow, its three tubes, the stepped band and
the tab's notch. From straight beneath, both showed a flat face when this
stage was drawn: the millimetre under the block, since taken out of a carried
start (below, *The millimetre under a carried block*). With it taken out by
hand then, the start already showed what the top setup cut, the eight studs,
the brick's top round them and the post, and the close view the brick's top
darkening where it meets each stud. A ledge a cell or two wide round each
stud's rim shows as a thin broken line, seen nearly edge on.

## Stage 6

Everything that asks how much material there is reads what is beneath a
column's top. A tool comes from above, so whether it meets material, and how
high the material stands, the top answers exactly: the top is always the
highest material in its column. What it cannot answer is how much material
stands between the top and some lower height, nor where material is between
the two, once something lies beneath. Every reader of the material, found
from every caller of `Stock::top`, `Stock::height_at` and the setup's blocks,
judged by that:

| Reader | Asks | Verdict |
|---|---|---|
| `Stock::verify`, CC107 | is the top below the part (a gouge), or more than the limit above it (leftover) | left: both are questions of the highest material |
| `Stock::leftover_places`, CC206 | where leftover is, and how high it stands above the part | left: as `verify`; the height of the highest material above the part, which a void under it does not lower |
| `Stock::height_at`, `PartSurface::lookup` | the top at a point; the part near a column, judged against its top | left: the top is what they ask for |
| the run's `cut_past`, skin's `Worked` and `lowered` | which columns an operation lowered | left: a cut changes only the tops |
| the guard, the holder, clearance, the linker's `highest_under`, rapid contact | does a tool from above meet material | left: decided by the highest material |
| the reading (`load::engagement`): whether an element, the profile or a flat end is in material; where a plunge meets material; a lift's line; the highest top | does the tool meet material | left: the tool takes everything above its underside, so any material above it, which the top says |
| the reading's depth: the side's, the profile's and a flat end's, and the least across | how deep the material the tool cuts stands above its tip | **changed**: what stands above the tip, not the top less the tip |
| the sense measures (`load::sense`: air, entries, lifts) | read from the reading | follow the reading: air and lifts were exact; an entry's own body volume follows its depth |
| the grain's walls (`load::grain`) | does a wall still stand beside the tool above its tip | left: any material above the tip, which the top says |
| the skin left (`load::skin`) | how far out along a face's normal the material goes | **changed**: a point under a top may be in a void or under a raised bottom; and how much stands above a point of a face that faces up |
| pocket clearing, its material at a level | where there is material for a level to clear | **changed**: in a carried setup, material standing between the level and the level above it |
| adaptive clearing, its material at each level, its shallow areas, its rest | worked out from the setup's blocks | **changed** in a carried setup: the blocks, only where the carried start has material between the level and the level above |
| `run::read_finely`, the scorecard's finer reading | rebuilds the setup's material from its fresh blocks | **changed**: a carried setup is not read again finer; its reading is the run's own |
| `compare::difference` | the material each program removed, and left above the part | **changed**: what stands, not the top less a height |
| the held programs' figures (`regression::left_on`) | the material left above the part | **changed**, as `compare` |
| `regression::ops_2d::gouged_outside` | gouges | left: a gouge is a top below the part |
| grids only: the run's grid and pitch, the replay's chords, the scorecard's spacing, the carry's `lined_up` | the grid | left: nothing about material |
| the app's drawing of the material (`stock/`, `view/viewport/`) | | stage 5, above |

Two choices among them were weighed:

- **Pocket clearing's level asks about the slab, not the level.** Whether
  material stands *at* a level (`Stock::stands_at`) is not the question: over
  a raised bottom, the last level above it cuts down to itself and leaves the
  material between the bottom and that level, up to a stepdown thick, and
  the level under the bottom, finding nothing at its own height, would leave
  it standing. A level clears what stands between it and the level above it,
  or anywhere above it for the first; so that is what is asked. With nothing
  beneath the two are the same, and the code is today's.
- **Adaptive reads the carried start, not the material as it stands.**
  Adaptive clears the setup's blocks, or with rest machining what the
  operations before it left of them, worked out from their moves. In a
  carried setup, the blocks are taken only where the carried start, the
  run's first keyframe, has material in the slab each level cuts: its
  outline traced on the grid and grown by a cell, so it errs toward more
  material, never less, and clipped to the blocks. Reading the grid as it
  stands before each operation in every job is a different change, which
  would move every adaptive program; it is not this stage.

Each changed reader asks once, outside its loops, whether anything lies
beneath (`Stock::under`), and where nothing does runs the code it ran before:
the reading's depth is chosen once a sample (`Top` or `Beneath`), the skin's
rays once a call, pocket clearing's and compare's question once a level or a
call, and adaptive's only when the run hands it a carried start. Two
measures were added to the stock for them: `Stock::above`, how much stands
above a height in a column (the top less the height where nothing is
beneath), and `Stock::tops_within`, the tops of the columns holding some
material between two heights.

### Stage 6 measured

No held program moved, on Windows (the golden tests, two-sides' included)
and, at the gates, on Linux. Two-sides' bottom has nothing that clears over
what its top cut: its hollow is inside the brick's outline, where material
stands at every level, and the cut out is a profile. Its figures, from the
measures the checks and the app read (`crate::sense::sense_of`), are the same
before and after to the last move: per operation the material removed (face
16 866, hollow 27 290, hollow walls 1 200, cut out 28 741 mm³), fed length in
material and in air (hollow 8 932 and 8 812 mm, cut out 2 443 and 81 mm),
rapids, lifts, entries, and every check; the moves written out, each marked
in material or not, are byte for byte the same files.

Where the change does move a path, the plate of `run::tests_carry` with its
bottom's band cleared to 8, below the 4 the top cleared it to
(`carried_band_drawn`, by hand), before and after, from what the top left:

| | removed | fed | levels cut |
|---|---|---|---|
| pocket clearing, before | 4 750 mm³ | 1 680 mm | 2, 5 and 8, each the whole band |
| pocket clearing, after | 4 750 mm³ | 1 354 mm | 2 and 5; at 8 only the outer ring |
| adaptive, before | 4 750 mm³ | 2 426 mm | 0, 2, 5, 8, the hole at each |
| adaptive, after | 4 741 mm³ | 1 583 mm | 0, 2 and 5, not the hole |

From a fresh block both are the same before and after. The 9 mm³ adaptive no
longer takes is a sliver outside the block (below). Its level at 0, over the
plate's face, is cut in air both ways: adaptive reads the start, not what the
face before it took, as from a fresh block.

The reading's time on the top setup, which carries nothing, each operation's
path cut seven times into the same material with and without the reading
(`two_sides_reading_timed`, by hand, release, best and median of seven, on a
machine with other jobs running): rough 8.07 and 10.34 s before, 6.68 and
7.80 s after; walls 1.00 and 1.50 s, 1.00 and 1.22 s; the sweep alone moved
as much between the two runs (rough 4.41 and 6.71 s, 4.64 and 4.77 s), so no
change is seen beyond the machine's own.

Two things found on the way, neither changed here:

- **A sliver outside the block.** Laid on the top's grid, the plate's
  bottom grid has a row of cells 0.026 mm past the block's edge. The
  bottom's fresh block reaches it, and what the top removed is carried only
  within the block, so the row stands the block's whole height. Pocket
  clearing, which reads the stock, runs its outer ring at every level to it;
  adaptive keeps to the block's own outline. The carry's rule and the fresh
  block's reach should agree, one way or the other. (Fixed since: below,
  "Three fixes".)
- **Pocket clearing with nothing to leave takes the part for material**: it
  runs a ring along a wall that stands though nothing is left beside it,
  carried or not, as a rest pass after another does today.

## Three fixes

Stages 4, 5 and 6, built side by side from stage 3b, were brought together,
and three things their reports found were fixed. No posted program moves: the
held programs, two-sides' included, are the same on Windows.

### No wall past the block's edge

**The cause.** A stock lays a block on its grid from the node at or before
the block's low edge to the node at or past its high edge
(`Stock::from_boxes`, `Stock::from_boxes_on`), so a fresh block holds
material up to a cell past the block wherever its size is not a whole number
of cells. On a setup's own grid, which starts on the block's corner, that is
its last row and column; on a grid lined up on an earlier one turned over,
whose first node is the earlier node past the block's far side, its first
row too: on the plate, model y 23.026 against the block's 23.0. Stage 2
skipped every later column over a point outside the earlier blocks, so such a
row kept the fresh block's whole height wherever the earlier setup had cut
the edge away: a wall a cell thick. Playback showed it, pocket clearing ran a
ring round it at every level, and a link would have gone over it.

**The fix.** Such a column takes what was removed at the nearest point of the
blocks (`Earlier::removed_past`): upright, at each block within one later
cell of it along both axes, what every earlier column round that point
removed, the least of them; on a side, a line past the blocks is read at the
nearest block's end, and a column past the floor or the top at the floor or
the top. Where the earlier setup cut the edge away, the column past it is cut
as the edge is; where it did not, it keeps its material; nothing is removed
where the earlier setup cut nothing.

The earlier node past the edge, which the earlier setup's own grid holds, is
not read alone: it is grown material too, and a tool passing just outside
the block cuts it without touching the block, so read alone it could say
less than is there. The point at the edge lies between it and the last node
inside, and takes only what both removed. So past the edge a flip's carried
column equals the earlier node turned over wherever the last node inside
holds no more than it, as wherever an edge was cut away; where it holds more,
the carried column holds more, never less. Within the blocks every column is
as before, and a setup that carries nothing is untouched.

**Tests.** The exact material the carry tests hold columns to is, past the
block, the material at its nearest point. The 24 turns lined up (upright
exactly, on a side within a cell), every shape never less than exact on
grids lined up and not, the lined-up flip's columns past the edge taking
what the nodes round the edge removed, and a new test, every upright turn of
the asymmetric part onto a grid 1.3 times as coarse and shifted, where no
column past its cut-away side stands above what was left there. Run on the
old carry, the new tests fail (four of them); the chain of three and one
thread against eight pass unchanged. The plate band of stage 6 is now judged
right up to the block's edge: no cut at the deepest level anywhere.

**The plate band** (`carried_band_drawn`, debug build, the moves summed from
what it writes; pictures before and after looked at):

| from what the top left | removed | levels cut | cutting moves | fed, all | rapids |
|---|---|---|---|---|---|
| pocket clearing, stage 6 | 4 750 mm³ | 2, 5, and at 8 the outer ring | 1 209 mm | 1 372 mm | 473 mm |
| pocket clearing, now | 4 738 mm³ | 2 and 5 | 1 018 mm | 1 142 mm | 342 mm |
| adaptive, stage 6 | 4 741 mm³ | 0, 2, 5 | 1 520 mm | 1 587 mm | 57 mm |
| adaptive, now | 4 738 mm³ | 0, 2, 5 | 1 520 mm | 1 587 mm | 57 mm |

From a fresh block both are as before. Adaptive's path is the same; the
3 mm³ it no longer removes is the wall that is gone. Pocket clearing's rings
at 2 and 5 still reach outside the block on two sides, as from a fresh block:
material stands there at those levels.

### A setup that starts from one with nothing to generate

Stage 4 found that in the app a setup starting from one with no operation
turned on waited for it without end, saying it had not been generated, and
took the run to refuse it. It did not: the command line and the session ran
the earlier setup, which cut nothing, and started the later one from what it
left, a fresh block, without a word.

Now `Job::check_starts_generate` refuses such a setup
(`JobError::StartHasNothing`), naming the nearest setup in its chain with
nothing turned on, saying there is nothing to start from and what to do. It
is not part of `Job::validate`: the job opens and runs, and every other setup
of it, the empty one included, can be generated. The session asks it in
`check_runnable`, so every run, the app's and the worker's included, and
before anything runs in `run_setups` and a run of one setup with those it
starts from. In the app the setup no longer waits: it cannot be generated,
the tree saying *'top' has nothing to generate* and the footer and the panel
the refusal itself. Held by tests in core, the session (asked for alone,
with the whole job, run as the app runs one setup, and given a run of the
top all the same) and the app's document.

### The millimetre under a carried block

The simulator lays every block on a floor a millimetre under its bottom
(`run::run_prepared_from`, the stock's bottom less 1 mm), so that a cut right
through the block reads as through: the tool's tip at the block's bottom
leaves the column's top at the floor, not on material. A fresh block is solid
from its top down to that floor. A carried start was too, less what the
earlier setups removed: it kept that millimetre under every column, where the
block never was. Seen from straight beneath it hid all the earlier setup cut
(stage 5's pictures), and after two-sides' cut-out the ring round the brick
still held it.

**Decided** (the owner's lead, 2026-12-06): in a carried start nothing stands
below the block's own bottom. Every column of a block has its bottom at the
block's bottom in the later setup's frame, less what the earlier setups
removed, as before; the floor stays where it is, the height a column's top
falls to when nothing is left in it. A setup that does not carry is untouched:
its stock has nothing beneath and its floor is as it was, bit for bit.

**Where.** `Stock::carried` is given the later setup's blocks with their
bottoms (`(min, max, bottom)`, from the setup's laid-out stocks), and each row
is stood on them (`RowBuilder::stand_on`) before the earlier setups' cuts are
carved from it: each column a block covers, by the same cells
`Stock::from_boxes` lays it on (`laid_span`), has its bottom raised to the
lowest bottom of the blocks over it. It is one place for every carry,
upright, on a side and in a chain, since all of them carve the same rows.

The bottom is rounded to the stored `f32` as a carried cut's low end is, up.
Rounded down first, the pictures showed a flat sheet under the whole block
from beneath, hiding the studs: two-sides' block stands on −40.1, which no
`f32` is, and the top's facing, turned over, reaches exactly that face, so
its cut began one `f32` step above the bottom and left a sheet that thin
under every column. The two numbers are the same face, and now round the
same way; a test (`no_sheet_under_a_cut_to_the_bottom`) holds it, failing
with the bottom rounded down. The other way, removing
floor-to-bottom afterwards through `UnderBuilder`, would have built every row
twice.

**What reads it.** Every reader of how much material there is reads a
column's pieces (stage 6): `Stock::standing`, `Stock::above`,
`Stock::tops_within`, the volume, `camcraft compare` from the stock's floor,
the held programs' figures and the sense measures. None counted the floor
itself; each counted the millimetre only as a piece of the column, and now
does not. The reading's question of whether a lift stays clear (above the
floor and a little more) is about what holds the stock, and is unchanged.

**Measured** on two-sides (`run::tests::two_sides_measured`, by hand, release,
before and after): every figure is the same to the last digit, for the top,
the carried bottom and the bottom from a fresh block: removed 74,097 mm³ in
the carried bottom (face 16,866, hollow 27,290, hollow walls 1,200, cut out
28,741), fed 18,133 mm in material and 9,263 in air, 34 checks passed, CC206
70 places and 2.0 mm², and every move file it writes byte for byte the same.
No tool of the bottom goes under the block's bottom: the cut-out ends half a
millimetre into the top's band. Only the carried material differs: the start
and the end each hold 8,442 mm³ less, the block's footprint a millimetre
deep, and of the end's columns as written (every one at 0.195 mm), 44,422 of
222,939 hold nothing, where before every one held the millimetre: the ring the
cut-out went through, and the top's hole. No held program moved.

**Tests.** The carry tests lay each later block a millimetre under its bottom,
as a run does, and stand it on its bottom: the 24 turns, every shape never
less than exact, the side carries, the chain of three (B and C each standing
on its own bottom) and one thread against eight hold the same exact intervals
as before, so nothing stands under a block in any of them. A new test,
`a_carried_block_stands_on_its_bottom`, turned over and stood on its end:
nothing under the block's bottom, the volume the block's less what was
removed (exact upright, within one later cell along a column on a side), a
slot right through it taking its columns empty with their tops at the floor,
and the moves' `MoveCut::removed` adding up to what the volume fell by. The
plate's carried start in core holds nothing above the block turned over, and
through the hole nothing at all.

**Pictures** (`material_beneath_two_sides`, the hand removal and its
`_block` pictures gone): from beneath, the start shows the eight studs, the
post, the brick's top round them, the top's band and the frame of waste round
it, with the four corners the top's roughing left at the block's full height;
the end shows besides the hollow's tubes through the cut-out's ring and the
tab's notch. The test now holds that nothing stands under the block's bottom
in either. `setup_starts_from_nothing` draws two-sides with the top's
operations turned off: the tree says *'top' has nothing to generate* beside
the bottom, and the bottom's panel gives the refusal as a warning.

**Left.** The side carry clamps a height past the earlier blocks to the
earlier stock's floor (fix 1). Where the earlier stock is itself carried, as
B in a chain, its floor is now air, so a later column up to one cell past
that block's face reads air there rather than what the face holds. It is a
grown cell past the block either way; no chain is run yet, and the chain test
passes.

## What is still open

- **A side carry's size at the cap**: 1.72 GB beneath, as in the trial; the
  rows are built in 3.1 s and laid out in 1.7 s. Keeping its void ends as
  earlier node indices, which the trial suggested, was not tried: an end may
  now be cut at a block's own side rather than at a node, a chain mixes ends
  from several grids, and the sweep's hottest loop would have to turn each
  index back into a height.
- **Colouring the faces beneath by comparison with the part.** They are
  drawn in the plain material colour, where a top is coloured by how far it
  stands from the part. It needs the part's lower surface (its height field
  seen from below) and the verifier's rule applied to bottoms and voids,
  which the verifier does not yet read (above).
- **A side carry's size on the GPU at the cap.** What is beneath is held
  once on the CPU and once on the GPU: 1.77 GB each for a side carry with
  voids in every column at 8001 by 8001 cells, and its first frame took 9 s
  to upload. A flip is less than a quarter of that. Nothing yet keeps the GPU's copy
  smaller, by a coarser grid beneath or by uploading only the tiles in view.
- **Thin walls.** Walls thinner than an earlier cell, lying across the later
  column, are invisible to the earlier grid itself and are not carried.
- **The other strategies plan over the tops.** Contour, profile, the
  finishes and facing do not know what lies beneath, so in a setup that
  starts from another they can cut air where the earlier setup already cut
  (two-sides' cut out: 842 mm³). Pocket clearing and adaptive no longer do
  (stage 6).
- **Adaptive's rest from the grid.** Adaptive works out what operations
  before it left from their moves, not from the material as it stands.
  Reading it from the grid in every job is a choice for the owner, as it
  would move every adaptive program.
- **Two machines.** A setup cut on two machines that starts from another is
  untested.
- **Undercut tools.** A tool that reaches under an overhang meets material a
  top does not show; nothing here reads for one.
- **Pocket clearing with nothing to leave** takes the part for material
  (stage 6, above).
