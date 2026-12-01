# 0064 — How deep and how wide adaptive cuts

**Status:** decided, 2026-11-27: the owner chose it over a cut one tool deep
at the same cross-section and over leaving the defaults as they were. It
changes what a new adaptive operation cuts, and the feeds and depths it asks
of a machine.
No saved job reads differently and no held program moves · **Milestone:**
0.14.0

## Question

The owner asked: should adaptive clearing's stepdown not be larger by
default? Using more of the bit each pass is the whole point of it.

## What a new operation got

A test made new operations as the app makes them (`Operation::fresh`, which
the app's Add, its ↺ and the Defaults layer all go through) with the System
library's 1/4" up-cut, its flutes 3/4" long, and each of its presets.

- **With no preset**, adaptive's stepdown is its expression, three quarters
  of the flutes, no more than 2.5 tools: 14.29 mm. Its optimal load is 0.4 of
  the tool, 2.54 mm.
- **With a preset**, the stepdown was the preset's: hardwood 1.59 mm, a
  quarter of the tool; softwood, MDF, acrylic and HDPE 3.18 mm, a half;
  foam 6.35 mm, the whole tool; aluminium a tenth. The load stayed 0.4 of
  the tool. The app gives a new operation its tool's first preset, so the
  ordinary new adaptive operation cut 1.59 mm deep at 40% of the tool.

A preset's stepdown is how deep its bit may cut full width in its material:
a slot, a profile, a pocket's first pass. Copied into adaptive, it made
adaptive cut a slot's depth at nearly half a slot's width, the opposite of
what adaptive is for.

## What was found

- **Chip thinning.** At a radial engagement `ae` under half the tool `D`, the
  thickest chip a tooth takes is less than its feed per tooth `fz`:
  `fz × 2√(ae/D × (1 − ae/D))`. At 11% of the tool it is 0.63 of `fz`, at 22%
  0.83. Tool makers publish this and the feed that answers it, raised by the
  inverse ([Machining Doctor](https://www.machiningdoctor.com/calculators/chip-thinning-calculator/),
  [Dapra](https://www.dapra.com/articles/radial-chip-thinning)).
- **Force.** The force on the tool is the chip's cross-section times the
  material's specific cutting force; the cross-section by the feed is the
  material removed a minute. A deep narrow cut and a shallow wide one that
  take the same cross-section at the same feed take about the same force.
  The specific force rises somewhat as the chip thins, so the deep narrow cut
  takes a little more.
- **Bending.** A tool is a beam held at the collet: its tip moves with the
  force and with the cube of the force's distance from the collet. A shallow
  cut puts the whole force at the tip; a deep one spreads it up the flutes,
  nearer the collet, so the same force bends the tool less.
- **Wear and heat.** A cut at the bottom 1.6 mm wears and heats those 1.6 mm;
  a cut down the flutes spreads both along them, and each tooth is out of the
  cut, cooling, most of its turn.
- **Chips.** A narrow cut has open room beside the tool for its chips; a deep
  full-width slot has none but up the flutes, which camcraft's CC239 notes
  past half a tool for a down-cut bit and a whole tool for an up-cut.
- **What tool makers publish for wood.** A maker's chart for 2-flute solid
  carbide spiral bits in solid wood gives a 1/4" bit 180 to 250 in/min at
  18,000 rpm, 0.005" to 0.007" a tooth, one tool deep, and says to slow 25%
  at two tools deep and 50% at three
  ([Amana Tool, spiral plunge bits for solid wood](https://cdn.shopify.com/s/files/1/1558/5651/files/Solid-Carbide-Spiral-Plunge-Solid-Wood-v5.pdf)).
  Another maker's advice is half the tool a pass
  ([Infinity Tools](https://infinitytools.com/products/upcut-spiral-router-bit-85-905)).
  The System library's hardwood preset is far gentler than either: a quarter
  of the tool deep at 0.002" a tooth, a tenth of the material a minute of the
  first chart's slowest full-width cut, chosen for a hobby router's frame and
  spindle, which are the weak part, not the bit.

## Options weighed

The 1/4" up-cut's hardwood preset: 18,000 rpm, 1,829 mm/min, two flutes,
0.0508 mm a tooth; its full-width depth 1.59 mm. Softwood's: 2,286 mm/min,
0.0635 mm a tooth, 3.18 mm. The chip window is the one decision 0061 gives a
1/4" bit: hardwood 0.13 to 0.18 mm, softwood 0.18 to 0.23 mm.

| | depth | load | material a minute | chip |
| --- | ---: | ---: | ---: | ---: |
| **today, hardwood** | 1.59 mm | 2.54 mm, 40% | 7.4 cm³ | 0.050 mm |
| **today, softwood** | 3.18 mm | 2.54 mm, 40% | 18.4 cm³ | 0.062 mm |
| **proposed, hardwood** | 14.29 mm | 0.71 mm, 11% | 18.4 cm³ | 0.032 mm |
| **proposed, softwood** | 14.29 mm | 1.41 mm, 22% | 46.1 cm³ | 0.053 mm |
| cautious, hardwood | 6.35 mm | 1.59 mm, 25% | 18.4 cm³ | 0.044 mm |
| cautious, softwood | 6.35 mm | 2.54 mm, 40% | 36.9 cm³ | 0.062 mm |
| the preset's own full-width cut, hardwood | 1.59 mm | 6.35 mm, 100% | 18.4 cm³ | 0.051 mm |
| the preset's own full-width cut, softwood | 3.18 mm | 6.35 mm, 100% | 46.1 cm³ | 0.064 mm |

Material a minute is depth × load × feed; the chip the thickest a tooth
takes, at the preset's feed.

- **Today** cuts a slot's depth at 40% of the tool: four times shallower than
  the flutes allow for a cross-section 40% of the one the preset was chosen
  for, so 40% of the material a minute, the bottom 1.6 mm of the bit doing
  all the work.
- **Proposed: cut as deep as the flutes allow, as narrow as takes the
  preset's own cross-section.** Depth stays the flute rule. The load is the
  width at which that depth takes the cross-section of the preset's
  full-width cut, `D × depth / stepdown`, and no more than adaptive's own 0.4
  of the tool. At the preset's own feed it removes what the preset's
  full-width cut removes a minute, with about the force the preset was
  chosen for, spread down the flutes, where it bends the tool less; two and
  a half times today's material a minute, in both woods.
- **Proposed, its feed raised against thinning** to bring the chip back to
  the preset's: hardwood ×1.59, softwood ×1.20, so 59% and 20% more than the
  preset's full-width cut's material and force. Not proposed: the preset's
  feed is what its maker chose the machine could push, and the chip reading
  (CC238) tells the user where it rubs; raising it is the user's to choose.
- **Cautious: a tool deep**, the load at the same cross-section, what the
  first chart calls a normal depth: the same material a minute as the
  proposal in hardwood, less in softwood (its load would be half the tool,
  over adaptive's 0.4), its slots and helixes no different.

## Decision

As the owner chose:

1. **Depth.** A new 3D adaptive operation's stepdown is the flute rule,
   `Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)`, with a preset or
   without: a preset no longer sets the stepdown of an operation held to its
   tool's load (3D and 2D adaptive). A pocket's, a profile's and every other
   strategy's stepdown is still the preset's.
2. **Load.** A new 3D adaptive's optimal load is the width at which its
   stepdown takes the cross-section of a full-width cut as deep as its
   preset's stepdown: `Math.min(tool_diameter * <preset's stepdown>mm /
   maximumStepdown; tool_diameter * 0.4)`, an expression, so it follows the
   stepdown as it is changed. With no preset, or a preset with no stepdown,
   the full-width depth is hardwood's quarter of the tool, as the chip
   reading takes a stock that does not say what it is made of to be
   hardwood (decision 0061). With no flute length the tool's is taken as two
   diameters, as every expression does. 2D adaptive keeps 0.4 of the tool:
   its depth is not known until Multiple Depths is ticked.
3. **Slots and helixes.** A preset's stepdown is the most a lap of an
   adaptive operation's slots and helixes goes down (`linking.ramp_stepdown`),
   as they cut full width. Without a preset they go down a third of the tool,
   as decision 0052 has it.
4. **What is left for a finish.** A new 3D adaptive's fine stepdown is on:
   the preset's stepdown, a quarter of the tool without one, no more than
   half its stepdown so that there is room for it. Fourteen-millimetre levels
   on a slope leave steps fourteen millimetres tall for the finish (CC245
   below); with the fine stepdown the roughing goes back up each level and
   leaves steps no taller than a full-width cut may go.
5. **The feed** stays the preset's. The chip is thinner, and CC238 says so
   where it is under the window.
6. **Saved jobs** read as they did: an operation saved with its settings
   keeps them whatever its preset, as decision 0020 has it. Only a new
   operation, a preset chosen again, or ↺ gives the new defaults.
   The roughing the held 3D operations' tests start from
   (`camcraft-session`'s `regression::ops_3d`) is held at its old load and
   no fine stepdown: it is the finishes' stock there, not what is tested.

## Result

Each roughing was run, checked with the chip reading, posted, and its
program's time worked out at its feeds (each move's length over its feed,
rapids at 5,000 mm/min). Pictures of each program, plan and side, were
looked at.

**The held dish** (`fixtures/jobs/dish.camcraft`, its 6 mm roughing and 4 mm
ball given two flutes, no preset, its feed 1,500 mm/min): today a new
operation there would cut 15 mm deep at 2.4 mm, four times the
cross-section of a hardwood full-width cut; the proposal cuts hardwood's.

| | today | proposed | deep and narrow, no fine stepdown | a tool deep |
| --- | ---: | ---: | ---: | ---: |
| stepdown, load, fine | 15, 2.4, none | 15, 0.6, 1.5 | 15, 0.6, none | 6, 1.5, none |
| roughing's time at its feeds | 1.2 min | 4.2 min | 3.0 min | 2.9 min |
| passes | 15 | 58 | 41 | 39 |
| left for the finish, taken by it | 4,677 mm³ | 1,962 mm³ | 4,681 mm³ | 3,212 mm³ |
| CC245, the finish deeper than its bit | 739 mm | 372 mm | 739 mm | 672 mm |
| CC239, full-width cuts past half the bit (as read before decision 0054's amendment) | 12, 209 mm, 9.5 deep | the same | the same | 8, 142 mm, 5.5 deep |

**A user's bowl**, roughed with the 1/4" up-cut and its hardwood preset, as
a new operation is made, against today's (its own saved settings, a tool deep
at 40%, are given for comparison):

| | today | proposed | no fine stepdown | a tool deep | its own |
| --- | ---: | ---: | ---: | ---: | ---: |
| roughing's time at its feeds | 100% | 62% | 48% | 46% | 32% |
| passes | 290 | 243 | 131 | 122 | 79 |
| material the roughing takes | 100% | 100% | 90% | 95% | 95% |
| left for the finish, taken by it | 100% | 100% | 202% | 148% | 148% |
| CC245, the finish deeper than its bit | 100% | 99% | 271% | 166% | 166% |
| CC239, full-width cuts past half the bit (as read before decision 0054's amendment) | none | 106 | 102 | 92 | 86 |
| CC238, time with a chip under the window | 100% | 100% | 100% | 100% | 100% |

No variant was noted for its ramp or plunge feed (CC246). Every chip in
every roughing is under the window at these presets' feeds, as it was: the
presets' chip loads are the cause, not the depth.

What the pictures show: today's roughing on the bowl is 1.6 mm levels with
slots ramping down each area's middle level after level; the proposal's is a
few deep levels, its passes close together, and its fine levels stepping up
the bowl's slope at 1.6 mm, the finish given what today's leaves. On the dish
the outer pocket is many close rings at the floor where today's were a few
wide ones, and the dish's own slope is stepped by fine levels. On the bowl a
few passes on the top fine level start with a half circle about 5 mm
across, each after a long stay-down link at the lift height and a hook of
two 0.2 mm hops under a millimetre long; they are left for the review of
adaptive's entries.

The full-width cuts CC239 noted on the bowl were the reading, not the cut
(decision 0054, amended 2026-11-27): each lap of a slot took its own layer,
at most about the slot's lap depth, while the walls beside it, which the
passes widening it take next, were read as its depth. Read as amended,
the bowl as saved and as proposed, and the held dish as saved, have none;
the other variants were not read again.

## What is not modelled

- The machine. The force is held to the preset's, not to what the frame,
  gantry or spindle can take; a preset chosen too strong for a machine is as
  strong in a deep cut.
- How the specific cutting force rises as the chip thins, by how much in
  each wood, and the heat of the thinner chip, which is likelier to rub.
- The chips clearing from a cut 14 mm deep and 0.7 mm wide: an up-cut bit
  lifts them; a down-cut one packs them down into the cut. CC239 reads only
  full-width cuts.
- Spindle power, the tool's wear and its life.
- Where a tool's flutes are not given, two diameters are taken; a bit with
  shorter flutes than it is said to have would be buried.
