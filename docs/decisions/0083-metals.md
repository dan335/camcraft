# 0083 — Metals

**Status:** decided, 2026-12-07, the plan the owner approved that day; its
stages 1 to 7 built: a stock can be steel, aluminium or brass, and
its chips are held to the metal's own figures; a machine says what its spindle
does, and what it cannot do fails; a cut in a metal says the power and
torque it asks and how far it bends its tool, and is noted past the
spindle, past a bend limit of camcraft's own that waits on the owner, or
outside the metal's surface speed; an NC program writes one file for each
tool, and the first mill's own control has a post, not yet run on the
machine; what the app makes in a metal starts as the metal wants, a tool
that cannot plunge fails a plunge into material, and 2D profile and contour
have finishing and spring passes; a preset says its material, a new
operation takes its tool's for the stock's, and where the tool has none for
the stock's metal one is worked out from the metal, the tool and the
machine's spindle; the System library has tools for metal; a drill's
preset is worked out by the revolution and held to the spindle's torque,
holes are pecked by their depth, holes through are drilled through, a hole
can be spotted, and a dwell is posted as a pause. No program moves but one
held to show a Masso dwell, now in milliseconds. · **Milestone:** 0.18.0 for stages 1, 2, 3, 5 and 6; 0.19.0 for stages 4 and 7

## Question

Someone cuts steel with camcraft on a small gantry mill. camcraft was made
for wood on a router and says so: a stock could only be wood, a board or a
plastic; a new tool turns at 18 000 rev/min; nothing knows a spindle's speed
range or its power; the chip reading holds every tool to a router-bit
maker's chart for wood. Steel forgives none of it: the wrong speed burns a
cutter in seconds, a plunge with a tool that cannot plunge breaks it, and a
part is held to hundredths of a millimetre. What does a stock, a tool and a
machine have to say for camcraft to cut metal, what figures does it work
from, and where do they come from?

The owner settled on 2026-12-07 that camcraft serves benchtop and hobby
mills and industrial mills alike, and that the first real machine is a
small gantry mill with its maker's own control.

## What was known

All of it gathered from public pages on 2026-12-07, in camcraft's words,
inch figures turned (1 ft/min = 0.3048 m/min, 0.001 in = 0.0254 mm).
"(calc)" is camcraft's own arithmetic. Makers are not named; public
handbooks, standards, institutes and papers are.

### The sources

| Name here | What it is | Conditions it gives |
|---|---|---|
| **chart** | a tool maker's general machining chart for solid carbide end mills | no width, depth or coating |
| **builder** | a machine builder's speeds-and-feeds sheets for its solid carbide end mills | four flutes in steel: side cutting 0.5 D wide by 1.5 D deep, slotting 1 D by 1 D, the same speed and chip for both, the feed halved where the flutes are longer than 3 D, finishing at most 2% of D wide; two flutes, uncoated, 45° helix, in aluminium: slotting 1 D wide by 0.5 D deep, side cutting 0.25 D wide to 3/8 in and 0.5 D from 1/2 in, 1 D deep; three flutes, uncoated, in aluminium and copper alloys: slotting 1 D by 1 D, side cutting 0.5 D by 1.5 D, the same chip for both |
| **cobalt** | the same builder's sheet for uncoated 8% cobalt HSS end mills, four flutes | side cutting only, 0.1 D wide by 1.5 D deep |
| **catalogue** | a second tool maker's catalogue page for two-flute 45° helix end mills, uncoated | none given |
| **guide** | a university's machine-shop guide to feeds and speeds | none given |
| **lab notes** | another university's lab notes on milling and drilling | none given |
| **DKI** | the German Copper Institute's monograph i.18, *Recommended machining parameters for copper and copper alloys* | tool life to a wide wear land |
| **kc table 1** | a tool maker's table of material groups to ISO 513 and VDI 3323, with kc1 and mc | |
| **kc table 2** | a second tool maker's milling catalogue, with kc1 and mc | |
| **entry guide** | a tool maker's guide to how a tool enters the material | |
| **coolant course** | a tool maker's course on coolant, and its pages on milling each material and on milling dry | |
| **the mill** | the first machine's maker: its brochure, its cutting guide, and a user's list of the codes its control takes, on its forum (2023) | coated carbide, four flutes in steel, two in aluminium |

### Carbide end mills in steel

Surface speed `Vc` in m/min; the chip load a tooth `fz` in mm, at the
diameters each source gives.

| Source | Steel | Vc | 1/8 in or 3 mm | 1/4 in or 6 mm | 3/8 in or 10 mm | 1/2 in or 12 mm |
|---|---|---|---|---|---|---|
| chart | low-carbon and free-machining (it names 1018, 1045, 12L14) | 30–91 | 0.013 | 0.038 | 0.051 | 0.076 |
| chart | tool steel and the tougher alloy steels (it names A2, O1, 4340, H13) | 15–76 | 0.013 | 0.025 | 0.025 | 0.025 |
| builder | non-alloy and low-alloy, to about 275 HB | 152 (3–8 mm), 168 (10–25 mm) | 0.005 | 0.015 | 0.038 | 0.048 |
| builder | low-alloy, 300–350 HB | 107, 117 | 0.005 | 0.015 | 0.038 | 0.048 |
| builder | high-alloy and tool steel | 64, 70 | 0.0025 | 0.010 | 0.028 | 0.033 |
| builder | ferritic and martensitic stainless | 148 | 0.005 | 0.013 | 0.033 | 0.038 |
| builder | austenitic stainless | 107 | 0.005 | 0.018 | 0.048 | 0.056 |
| guide | mild steel | 76 | 0.025 | 0.051 | | 0.076 |
| guide | stainless | 61 | | | | |

The chart also gives austenitic stainless 30–76 m/min (0.0025, 0.013, 0.025,
0.038) and 410/416 stainless the same speed (0.0025, 0.013, 0.013, 0.025).

### HSS end mills in steel

| Source | Steel | Vc | 1/8 in | 6 mm or 1/4 in | 10 mm | 12 mm or 1/2 in |
|---|---|---|---|---|---|---|
| cobalt | about 0.15% carbon, annealed | 34–37 | | 0.025 | 0.046 | 0.064 |
| cobalt | about 0.45% carbon, low-alloy and tool steel, annealed | 27–32 | | 0.023 | 0.043 | 0.056 |
| cobalt | quenched and tempered, 250–275 HB | 24 | | 0.020 | 0.041 | 0.051 |
| cobalt | 300–350 HB | 14–15 | | 0.015 | 0.043 | 0.048 |
| guide | mild steel | 30 | 0.013 | 0.025 | | 0.051 |
| guide | stainless | 24 | | | | |

The cobalt sheet's figures are for a cut a tenth of the diameter wide, where
a tooth's chip is thinner than its chip load (below): 0.6 of it (calc).

### Wrought aluminium (6061, 7075)

| Source | Tool, cut | Vc | 3 mm or 1/8 in | 6 mm or 1/4 in | 10 mm or 3/8 in | 12 mm or 1/2 in |
|---|---|---|---|---|---|---|
| builder | 2 flutes, side | 101, 201, 238, 317, rising with D | 0.046 | 0.076 | 0.132 | 0.163 |
| builder | 2 flutes, slot | the same | 0.036 | 0.061 | 0.107 | 0.132 |
| builder | 3 flutes, side and slot | 610 side, 488 slot | 0.025 | 0.076 | 0.114 | 0.152 |
| chart | carbide | 244–457 | 0.025 | 0.051 | 0.076 | 0.102 |
| catalogue | 2 flutes | 244–701 | 0.038 | 0.076 | 0.127 | 0.152 |
| guide | carbide | 183 or more | 0.025 | 0.051 | | 0.102 |
| cobalt | HSS, 4 flutes, 0.1 D wide | 111 at 1/4 in, 93 at 3/8, 99 at 1/2 | | 0.020 | 0.048 | 0.056 |
| guide | HSS | 91 | 0.025 | 0.038 | | 0.051 |
| lab notes | HSS, with flood | 76 | | | | |

The builder's two-flute side cut, thinned at its 0.25 D width, comes to
0.040 and 0.066 mm at 3 and 6 mm (calc), about its slotting figures (0.036,
0.061); the slotting row, which needs no width, is the one taken. The mill's
maker's chart for aluminium (coated, two flutes, 8 000 rev/min, at most
0.76 mm wide at 1/8 in and 1.27 mm from 1/4 in, 380–760, 760–1 270 and
1 520–2 540 mm/min) comes to a chip of 0.020–0.041, 0.038–0.064,
0.065–0.108 and 0.057–0.095 mm (calc), within the others'; it is kept to
check stage 4's presets against, not taken into the table. On a small mill
aluminium's speed is set by the spindle, not the tool.

### Free-cutting brass

| Source | Tool, cut | Vc | 3 mm or 1/8 in | 6 mm or 1/4 in | 10 mm or 3/8 in | 12 mm or 1/2 in |
|---|---|---|---|---|---|---|
| builder | 3 flutes, copper alloys, slot and side | 268 slot, 351 side | 0.020 | 0.051 | 0.102 | 0.127 |
| chart | carbide, yellow, leaded and red brass | 244–457 | 0.025 | 0.051 | 0.064 | 0.076 |
| catalogue | 2 flutes, brass and bronze | 91–122 | 0.025 | 0.051 | 0.066 | 0.071 |
| guide | carbide and HSS, one row for both | 91 carbide, 46 HSS | 0.025 | 0.051 | | 0.076 |
| DKI | free-cutting brass | HSS 45 uncoated, 80 coated; carbide 140 uncoated, 280 coated | | 0.01–0.02 | | 0.04–0.05 |

The chart gives naval brass and silicon bronze 183–305 m/min and
oxygen-free copper 213–305 at the same chips. DKI's chips are three to five
times under the four others, which give 0.051 mm at 6 mm alike: DKI sets
its figures for a tool life to a wide wear land, another footing, and is
recorded and not taken, as decision 0061 kept a second family of wood charts
out.

### Where the sources disagree

- **Speed.** Carbide in low-carbon steel: 30–91 (chart), 76 (guide),
  152–168 (builder) m/min, the typical figures a factor of two apart, the
  ends more than five. In aluminium 101 to 701, in brass 91 to 457. HSS in
  steel agrees: 30 and 34–37 m/min.
- **Chip, carbide in steel.** Within 1.6 times at 12 mm (0.048 to 0.076),
  3.4 times at 6 mm (0.015 to 0.051), 5 times at 3 mm (0.005 to 0.025): the
  builder's the lowest. In tool steel 2.5 times at 1/4 in (0.010 to 0.025).
- **Chip, HSS in mild steel.** The cobalt sheet's chip, thinned, against
  the guide's: 0.015 to 0.025 mm at 6 mm, 1.7 times.
- **Chip in aluminium.** 1.5 to 1.7 times: the chart and the guide lowest
  (0.025, 0.051, 0.076, 0.102 mm at 1/8 to 1/2 in), the builder's three
  flutes and the catalogue highest (to 0.152 at 12 mm). HSS: the cobalt
  sheet thinned 0.012 against the guide's 0.038 at 1/4 in, 3.2 times.
- **Chip in brass.** At 6 mm four sources give 0.051; at 12 mm 0.071 to
  0.127, 1.8 times.

### The cutting force, power and torque

- **The law.** The force a unit of edge takes rises as the chip thins:
  `kc = kc1 · h^(−mc)`, kc1 the specific cutting force for a chip 1 mm thick
  and `h` the mean chip; the tangential force on a tooth `Ft = ap · h · kc`,
  the chip's cross-section by the force a unit of it takes (a tool maker's
  milling guide; DKI §3.2 gives the same law as `Fc = kc1.1 · b · h^(1−mc)`,
  `b` the width of chip). This line first read `Ft = ae · ap · kc` over the
  arc, which is not a force (in the worked case below it would be 124 kN):
  corrected when stage 3 was built. Over the teeth in the cut, the mean
  tangential force at the edge is `2 Mc / D`, `Mc` the torque below.
- **The mean chip in milling** is the mean over the arc a tooth is in
  material, `hm = fz (1 − cos φs) / φs`, `cos φs = 1 − 2 ae / D` (DKI
  eqs. 25–26, as `(114.6° / φs°) · fz · ae / D`, which is the same (calc)).
  A tool maker's guide uses `fz · sin(φs / 2)`, and `fz` in a slot: the two
  agree at a tenth of the diameter wide (0.31 fz) and part at half (0.64
  against 0.71 fz) and in a slot (0.64 against 1.0 fz). kc1 and mc are
  fitted with the mean over the arc in DKI's form: **stage 3 uses it.**
- **Power and torque**: `Pc = ae · ap · vf · kc / (60 · 10⁶)` kW, with
  `ae`, `ap` in mm and `vf` in mm/min, and `Mc = Pc · 30 000 / (π n)` N·m
  (a tool maker's page of milling formulas).
- **kc1 and mc**, and kc at a 0.1 mm chip (calc):

| Material | kc table 1 | kc table 2 | quoted on an encyclopaedia page | Taken |
|---|---|---|---|---|
| mild steel | 1350 / 0.21 → 2190 | 1600 / 0.23 → 2720 | 1500 / 0.25 → 2670 | 1600 / 0.23 |
| steel of 0.25% carbon and over, annealed | 1500 / 0.22 | | | |
| low-alloy, annealed | 1775 / 0.24 → 3085 | 2000 / 0.15 → 2830; 2020 / 0.18 → 3060 | 1700 / 0.25 → 3020 | 1775 / 0.24 |
| low-alloy, quenched and tempered | 1675–1800 / 0.24 | | | 1800 / 0.24 |
| high-alloy and tool steel, annealed | 2450 / 0.23 → 4160 | 2400 / 0.20 → 3800 | 2900 / 0.25 → 5160 | 2450 / 0.23 |
| ferritic and martensitic stainless | 1875 / 0.21 | | | |
| austenitic stainless | 2150 / 0.20 | | | |
| grey cast iron | 1150–1350 / 0.20–0.28 | | | |
| wrought aluminium, not hardenable / hardenable | 700 / 800, 0.25 → 1245–1420 | none | pure aluminium only, 350 / 0.25 | 800 / 0.25 |
| brass | 700 / 0.27 → 1300 | 740 / 0.26 → 1350 | DKI, leaded brass, turning: 450–500 / 0.32 | 740 / 0.26 |
| titanium | 1700–2110 / 0.22–0.23 | | | |

  The cautious figure is the one that asks more of the spindle. Mild steel's
  first table is 10 to 20% under the others, and the second's is taken. The
  low-alloy steels agree within 2%. Tool steel spreads 3800 to 5160 at
  0.1 mm; the higher of the two tool makers' tables is taken, the
  encyclopaedia's higher still. Aluminium alloys rest on one table.
- **A worked case** (calc): a 6 mm four-flute carbide tool in mild steel,
  3 mm wide, 9 mm deep, 516 mm/min at 8 064 rev/min: `fz` 0.016 mm, the
  mean chip 0.0102 mm; with table 1's figures kc about 3 540 N/mm², 0.82 kW
  and 0.97 N·m; with table 2's, taken, about 4 590 N/mm², 1.07 kW and
  1.26 N·m.

### The thinnest chip an edge cuts

No tool maker gives a figure. Micro-milling studies find an edge begins to
cut, rather than plough, at a chip of 5% to 38% of its rounding across
materials: 0.20 (pearlite) to 0.35 (ferrite) in steel, about 0.3 in 6061,
0.17 in copper (Ducobu and colleagues, a CIRP conference paper on the
minimum chip thickness; and a 2020 open study of micro end milling). A
coated two-flute micro end mill's edge measured 4.4 µm (the same study);
12 mm end mills after edge preparation and coating, 18 to 25 µm (a study
of edge preparation, *J. Manuf. Mater. Process.* 5(3), 77, 2021). So
(calc) an edge of about 20 µm in steel cuts from a chip of 4 to 7 µm. Weak
evidence, and none of it a tool maker's. One page puts the rubbing chip in
304 stainless near 0.013 mm: kept for stainless, a later group.

### Entry, coolant, bending

- **Entry** (the entry guide): a pre-drilled hole is safest; ramp at 1° to
  3° in ferrous metals, 3° to 10° in non-ferrous; a plunge needs a
  centre-cutting tool and is the least liked. No second maker gives an
  angle. The mill's chart enters every material by a helix at 1.8°.
- **Coolant** (the coolant course): water-based coolant in interrupted
  milling cracks carbide by heat cycling; carbon, alloy and hardened steel
  are roughed dry or with an air blast; stainless and titanium want coolant;
  finishing stainless and aluminium are the exceptions to milling dry.
  Aluminium always wants a fluid, to stop it smearing on the edge. Copper
  alloys run dry, with mist or flood alike (DKI §7). The lab notes cut
  aluminium with HSS under flood. Never let an edge rub in stainless: it
  hardens the surface (a stainless trade body's guide).
- **Bending.** A tool bends as a cantilever, `δ = F · L³ / (3 E I)`,
  `I = π d⁴ / 64`, the fluted part taken as a rod 0.7 to 0.8 D across (a
  tool maker's course, with an example of 25 µm and no limit); carbide
  about 600 GPa, HSS about 207 GPa. **No tool maker's or handbook's limit
  was found**, for roughing or finishing, nor a share of a tool's breaking
  load; one feeds-and-speeds publisher, not a tool maker, takes 0.025 mm
  roughing and about 0.005 mm finishing as its own judgement. Twice the
  stick-out bends about eight times as far; twice the diameter a sixteenth.
  Stage 3 builds on it ([below](#stage-3-as-built)).

### Chip thinning

A tooth cutting `ae` wide with a tool `D` across takes at its thickest
`h = 2 fz √(r (1 − r))`, `r = ae / D`, under half the diameter, and `fz`
from half on (the same factor decision 0054 reads from the material and
decision 0070 feeds by). A source that gives its chip load for a narrow cut
gives a thinner chip than its figure: the cobalt sheet's, at a tenth of the
diameter, 0.6 of it.

### Small machines and the first one

- **The mill** (its maker's brochure and cutting guide): spindle 0 to
  8 000 rev/min under program control, 2.5 kW, 4.7 N·m at 500 rev/min and
  3.0 N·m at 8 000; it cannot reverse; ER20. X and Y feed to 2 540 mm/min, Z
  to 1 016; ball screws on X and Y with at most 0.025 mm of backlash, an Acme
  screw on Z, 0.05 mm. Flood coolant on M8 and M9. Manual tool change with
  no tool table and no length offsets: T is ignored and M6 does nothing, so
  users post one file a tool and zero each tool.
- **Its control** (a user's list, 2023): a modified GRBL. Takes G0 to G3
  with I J K, G4 (P in seconds), G17 to G21, G28, G30, G53 to G59, G90/G91,
  G94, M0, M3, M5, M8, M9, S. Refuses or stalls on arcs by R, G40 to G42,
  every canned cycle, M1, M4 and L; M2 and M30 were listed as not working.
  Not found: comment style, line length, extension, helical arcs, header.
- **Its chart** (coated carbide): mild steel roughing, climbing, 1/8 in at
  8 000 rev/min 0.51 mm wide, 1.9 deep, 380–760 mm/min; 1/4 in at 8 000,
  0.76 wide, 3.8 deep, 510–1 270; 3/8 in at 7 200, 1.27 wide, 5.1 deep,
  760–1 780; 1/2 in at 5 300, 1.27 wide, 6.35 deep, 635–1 270. Stainless,
  alloy and titanium: 1/4 in at 5 000, 0.76 wide, 1.8 deep, 250–510; 3/8 in
  at 3 700, 1.0 wide, 2.5 deep, 250–760. Entry by a 1.8° helix at 1 016
  mm/min in aluminium, 508 in mild steel, 254 in hard materials. Finishing
  climbs, at most 0.13 mm left. Its 1/4 in in mild steel runs at 160 m/min
  (calc), within the builder's figure.
- **Others**: a 2.2 kW router spindle has about 0.88 N·m, constant below
  its rated 24 000 rev/min (calc), and is not run below 6 000 to 10 000.
  Benchtop mills run about 80 to 5 000 rev/min; small machining centres to
  10 000, about 30 N·m. Climb milling pulls the table into the cutter, and
  with play in the screws it jumps by the play: hobbyists are told to rough
  conventional and climb only on light finishing passes. First-hand: a
  converted benchtop mill, a 1/4 in coated carbide rougher at 5 000 rev/min
  and 610 mm/min, 2 mm wide by 3.2 deep, about 0.6 kW.

## Decision

One rule runs through it: **the stock's material, the tool and the machine
between them say how fast and how hard to cut, and the user picks all three
from lists.** No hardness to measure, no rigidity to test. Every change is
keyed on a metal stock or a field a job does not have today: a job that
says wood or nothing runs as before.

### Which figure where the sources disagree

- **What camcraft will set** (a speed and a chip for a preset worked out,
  stage 4) starts at the cautious end, the low one, and says so.
- **The chip window**, what a run's chips are held to, runs from the least
  any source gives at the tool's diameter, the cautious rows, to the most
  any gives: a chip inside it is one some source cuts at. Each source's
  chip is its chip load, thinned where it cuts narrower than half the
  diameter, straight between its own rows and along its first two or last
  two past them, as decision 0054 reads a chart. The least is never under
  the thinnest chip an edge cuts, below. Where **one source alone** gives a
  tool's chips in a metal (HSS in the alloy and tool steels, HSS in brass),
  it gives one figure and no second says how much lighter a tool cuts well:
  the window runs from the thinnest an edge cuts to that figure, rather than
  closing on it.
- **The speed band** likewise runs from the least any source gives to the
  most; stage 4 starts from its least.
- **A single figure** takes the cautious end: kc1 and mc the pair that asks
  more of the spindle, the slot depth and the depth the chip holds to the
  shallower.

### The design, in brief

1. **A stock can be a metal.** Steel, of a grade picked from a list (mild;
   alloy, annealed; alloy, pre-hardened; tool steel, annealed), wrought
   aluminium and brass. A metal takes no species, density or grain; grain
   finish refuses one. Each kind and grade carries, in one table in core,
   the surface speed a carbide and an HSS tool want, their chip window by
   diameter, the thinnest chip, kc1 and mc, the steepest ramp, and the
   coolant it wants.
2. **A machine has a spindle**: speed least and most, power and the speed
   above which it has all of it, whether it reverses, its coolant, whether
   it roughs conventional. Optional; checks only what the program cannot
   run as written (a speed outside the range, M4 on a spindle that cannot
   reverse); built-in, the first mill by its figures, and two starting
   points, a benchtop mill and a machining centre.
3. **Power, torque and bending**, the load model's unbuilt stage, from kc
   and the mean chip over the arc; notes (never failures) where a cut asks
   more torque than the spindle has, a tool bends more than a limit, or the
   speed is outside what the tool wants.
4. **Speeds and feeds from the material**: a preset has a material; where a
   tool has none for the stock's metal, one is worked out, held to the
   spindle's range, torque and bending, shown as worked out. Tools gain a
   coating and whether they cut at the centre; the system library gains
   metal-cutting tools.
5. **Paths and defaults for metal**: a plunge with a tool that cannot
   plunge fails; new operations enter by helix or ramp at the material's
   angle, rough conventional where the machine says so; tolerance 0.01 mm,
   roughing leaves 0.2 mm, no tabs; finishing and spring passes.
6. **Holes**: a drill's feed a revolution, pecks by depth, through holes
   past the point, spot drills, dwell as a move.
7. **One file a tool** and a profile for the mill's control.
8. **The app**: the Material card, the machine's Spindle tab, the tool
   editor's coating and presets by material.

| # | Stage | Depends on |
|---|---|---|
| 0 | This record | |
| 1 | Metals as stock kinds and grades; validation; the window; the Material card | 0 |
| 2 | The machine's spindle, its checks, the built-in mills, the Spindle tab | |
| 3 | Power, torque and bending in the load model; the new notes | 1, 2 |
| 4 | Presets by material; presets worked out; coating, centre-cutting; the metal tools in the library | 3 |
| 5 | Paths and defaults for metal; the plunge check; finishing passes | 1 |
| 6 | One file a tool and the mill's profile | |
| 7 | Holes | 4 |
| 8 | A held steel job, a vise as its fixture; hashes on Windows and Linux | 4, 5 |

Not in this plan: a post for a machining centre's canned cycles, rigid
tapping and wear compensation; round bar as a stock; entering at a drilled
hole; reaming, tapping, external threads, face mills; a machine's travel;
stainless, cast iron, copper and bronze, cast aluminium, titanium, the
plastics and boards still missing, which follow as rows of sourced figures
once the first version has cut metal.

## Stage 1, as built

### A stock's material

`MaterialKind` gains `steel`, `aluminium` (wrought) and `brass`;
`MaterialKind::is_metal`, and `Family` (wood, boards, plastics, metals) for
the lists. `Material` gains `grade`, a `Grade` of steel (`mild`,
`alloy-annealed`, `alloy-pre-hardened`, `tool-annealed`), written only where
given. A steel that does not say its grade is taken as mild
(`Material::grade_taken`), and every line that reads it says so, as
hardwood is said for a stock that does not say its kind.

A metal giving a species, a density or a grain, or a grade given to any but
a steel, fails validation with a sentence saying what to leave out. A
setup's stocks must agree in grade too (`MixedMaterials`, which compares the
whole material). The typed density's range stays 50 to 2 000 kg/m³, for
woods and boards. Grain finish on a metal is refused as on a stock without a
grain (CC113), its sentence now saying a metal has none and to finish it
with 3D spiral.

### The table

`camcraft_core::load::metal`: `Metal::of(kind, grade)` for each kind and
grade, its carbide and HSS `ForTool` (speed band, each source's chip rows as
given, coolant), kc1, mc and the steepest ramp; `THINNEST`; `deeper` and
`slot_depth` by kind. Unit tests hold each figure to this record
(`load::tests::the_metal_table_is_the_decisions`).

| Kind, grade | Carbide Vc | Carbide chip sources | HSS Vc | HSS chip sources | kc1 / mc | Ramp | Coolant, carbide / HSS |
|---|---|---|---|---|---|---|---|
| mild steel | 30–168 | chart (low-carbon), builder, guide | 30–37 | cobalt (0.15% C), guide | 1600 / 0.23 | 3° | dry or air / none found |
| alloy steel, annealed | 15–168 | chart (tough), builder (to 275 HB) | 27–32 | cobalt (0.45% C) **one source** | 1775 / 0.24 | 3° | dry or air / none found |
| alloy steel, pre-hardened | 15–117 | chart (tough), builder (300–350 HB) | 14–15 | cobalt (300–350 HB) **one source** | 1800 / 0.24 | 3° | dry or air / none found |
| tool steel, annealed | 15–76 | chart (tough), builder (tool) | 27–32 | cobalt (0.45% C) **one source** | 2450 / 0.23 | 3° | dry or air / none found |
| aluminium | 101–701 | builder 2 flutes (slot), builder 3 flutes, chart, catalogue, guide | 76–111 | cobalt, guide | 800 / 0.25 **one table** | 10° | mist or flood / flood (**lab notes, one source**) |
| brass | 91–457 | builder 3 flutes, chart, catalogue, guide | 45–80 | guide **one source** | 740 / 0.26 | 10° | any / any (**DKI, one source**) |

Grades and sources. Medium-carbon and low-alloy steel, annealed, takes the
chart's row for the tougher steels, the lower of the two rows that name
such steels (its first names 1045, its second 4340), and the builder's row
to 275 HB. Pre-hardened, about 28 to 32 HRC, reaches 300 HB at its top, and
takes the builder's and the cobalt sheet's rows for 300 to 350 HB, the
harder. The ramp rests on the entry guide alone, every row.

**The thinnest chip** an edge cuts in any metal, `THINNEST`, is 0.007 mm:
the top of the 4 to 7 µm the studies give for steel, so that no chip is
taken to cut where any of them says it may not, and above aluminium's
(about 6 µm) and copper's. It is not wood's 0.03 mm, three times a wood bit's
edge, which would put the builder's own figures for small tools in steel
under the window. It binds only past a source's smallest row and where one
source alone gives the chips; the builder's 0.005 mm at 3 mm in mild steel
and 0.0025 mm in tool steel are under it, and its least there is 0.007.

**Deeper cuts.** The builder gives its chip side cutting 1.5 D deep in steel
and in copper alloys, and halves the feed for flutes longer than 3 D, which a
cut that deep needs: a metal's most holds to 1.5 D deep and is half at 3 D,
straight between (wood's: one diameter, and three quarters at two). In
aluminium its two-flute sheet side cuts 1 D deep, and that, the shallower,
holds there. One source, read so by camcraft.

**Slots** (CC239): the builder slots steel and copper alloys 1 D deep at its
chip, aluminium 1 D with three flutes and 0.5 D with two; the shallower is
taken. So a full-width cut is noted deeper than one diameter in steel and
brass and half of one in aluminium (wood's half a diameter, a downcut bit's
rule, as before).

**The windows** this gives, in mm, least to most, at the charts' diameters
(`load::tests::metal_windows_at_the_charts_diameters`):

| Kind, grade, tool | 1/8 in | 1/4 in | 3/8 in | 1/2 in |
|---|---|---|---|---|
| mild steel, carbide | 0.007–0.025 | 0.017–0.051 | 0.035–0.064 | 0.052–0.076 |
| mild steel, HSS | 0.007–0.013 | 0.016–0.025 | 0.026–0.038 | 0.042–0.051 |
| alloy steel, annealed or pre-hardened, carbide | 0.007–0.013 | 0.017–0.025 | 0.025–0.035 | 0.025–0.052 |
| alloy steel annealed, or tool steel, HSS | 0.007 | 0.007–0.015 | 0.007–0.024 | 0.007–0.036 |
| alloy steel pre-hardened, HSS | 0.007 | 0.007–0.010 | 0.007–0.024 | 0.007–0.030 |
| tool steel, carbide | 0.007–0.013 | 0.012–0.025 | 0.025–0.026 | 0.025–0.035 |
| aluminium, carbide | 0.025–0.038 | 0.051–0.079 | 0.076–0.127 | 0.102–0.165 |
| aluminium, HSS | 0.007–0.025 | 0.012–0.038 | 0.029–0.045 | 0.034–0.051 |
| brass, carbide | 0.022–0.025 | 0.051–0.055 | 0.064–0.096 | 0.071–0.136 |
| brass, HSS | 0.007–0.025 | 0.007–0.051 | 0.007–0.064 | 0.007–0.076 |

At 1/8 in the cobalt sheet, which starts at 6 mm, is carried down along its
first two rows under the thinnest, so the HSS windows in the alloy and tool
steels close there at 0.007 mm: extrapolated, as decision 0054 says of a
chart's ends. Brass's least at 1/8 in is the builder's 0.020 at 3 mm,
carried; the chart, the catalogue and the guide give 0.025.

### The chip reading

`Window::for_bit(kind, grade, tool, diameter)`: a wood's, a board's and a
plastic's charts read neither the grade nor the tool's material and return
exactly what they did; a metal's reads the grade (mild where not said,
`load::taken`) and what the tool is made of (`ToolSpec::material`; carbide
where not said). `Chips::of` takes the stock's material and the tool's, and
says what it took: `assumed` (hardwood), `grade_assumed` (mild),
`tool_assumed` (carbide). The window's rules are the material's own:
`THINNEST` and the cut deeper for wood, `metal::THINNEST` and
`metal::deeper` for a metal; `slot_depth(kind)`.

Every metal has a window for both tools, so a metal's chips are always
measured.

**What a run says.** The chips line names the tool and the metal, and what
was taken:

```text
finish: chips at the feeds asked: in material …, of that time …% below, …% inside and …% above the 0.015 to 0.048 mm window for a 6.00 mm carbide tool, taken as the tool does not say what it is made of, in mild steel, taken as the stock does not say its grade, of that length …
```

and for wood exactly as before (`for a 6.00 mm bit in hardwood`). CC238
names the tool and the steel in the same words; CC239 says a metal's depth
as the tool's diameter, or half of it in aluminium, from the builder's
sheets, with no word of a bit's flutes; CC240 is never raised for a metal,
which has no grain (the chip reading takes none from one even if a job file
were to give it). The JSON report's chips gain `grade`, `grade_assumed`,
`tool` and `tool_assumed`.

### In the app

The Material card offers the kinds in a list under four headings, wood,
boards, plastics, metals; a steel has a Grade row (not said: mild); a metal
no wood, density or grain row, and changing to a metal drops them; its line
says the run holds the chips to published charts for the metal and grade,
for a tool of the material it says, carbide where it does not. The readout's
material says the steel's grade, that mild was taken where not said, and
that the tool was taken as carbide. A material changed reads the run again
as decision 0061 says; the tool's material is the tool's, and a tool
changed runs its operations again as before.

### What it changes

Nothing a run makes: the material and the tool's material are read by the
chip reading, after the paths are made. A job that says wood or nothing
reads and runs as before, and the held programs post as recorded.

## Stage 2, as built

A machine may say what its spindle does, each key optional and one left out
not checked: `min_rpm` and `max_rpm`; `power` in kW and `rated_rpm`, the
speed from which it has all of it (left out, its fastest, as a router is
rated at its top speed); `reverses`; `coolant`, a list of the kinds it has,
an empty list for none; and `rough_conventional`. Up to the rated speed the
torque is constant, `P · 30 000 / (π · rated)`, and the power `P · n /
rated`; above it the power is `P` and the torque `P · 30 000 / (π · n)`. Two
figures off a nameplate, and they fit the first mill's published points: 2.5
kW from 5 030 rev/min gives 4.7 N·m at 500 and 3.0 at 8 000.

Three checks read what an operation is posted with, its speed, its direction
and its coolant, wherever the machine says the figure, with or without
motion:

- **CC118** fails a spindle speed outside the machine's;
- **CC119** fails a tool turning counter-clockwise on a spindle that cannot
  reverse;
- **CC250** notes coolant the machine does not have.

The built-in machines gain the first mill, the MR-1, with its maker's
figures, and two starting points said to be such, a benchtop mill (80 to
5 000 rev/min, roughing conventional) and a machining centre (to 10 000
rev/min, tools in holders). The machine library has a Spindle tab, where
what the spindle takes a tool in now sits too, and its Motion tab edits the
fastest feed.

What it leaves:

- Nothing read the torque or `rough_conventional`: stage 3 now reads the
  torque, and stage 5 `rough_conventional`.
- The two starting points have no power: the kinds' figures were found
  without a speed to go with a torque, and none is made up. Neither has a
  source of its own.
- The MR-1 says nothing of how it moves, no acceleration being published,
  so its fastest feed is recorded and read by nothing, and its Z's slower
  top feed has nowhere to go.
- A spindle figure changed in the machine library runs the setup again.

## Stage 3, as built

**What each move asks.** The load model's `power` module works out, for
each move of an operation cutting a metal, from what the chip reading
already holds (the side's arc of engagement, how deep the material stands
over the tip, the speed along the move, the machine's where the job says
how it moves):

- the mean chip over the arc, `hm = fz (1 − cos φs) / φs`, and the cutting
  force there, `kc = kc1 · hm^(−mc)`, from the metal's kc1 and mc (the table
  above; a micron is the thinnest chip the law is read at);
- the power `Pc = ae · ap · vf · kc / (60 · 10⁶)` kW, `ae = D (1 − cos φs) / 2`
  the width the arc gives and `ap` the depth read, each the most over the
  move, which is the cautious side; the torque `Pc · 30 000 / (π n)`;
- the force on the tool's side, the mean tangential force at its edge,
  `2 Mc / D`. The radial force is left out: no source here gives a ratio of
  it to the tangential for end milling. The rise and fall about the mean as
  each tooth comes in and goes out is left out too. Both make the bend
  below an underestimate, and the note says the force it was worked from;
- the bend at the tip, that force taken at the tip, as a stepped
  cantilever: `δ = F / (3 E) · (Lf³ / I(0.7 D) + (L³ − Lf³) / I(ds))`,
  `I(d) = π d⁴ / 64`, `L` the stick-out and `Lf` the thin part, the longer of
  the flutes and the shoulder, no longer than the stick-out; `ds` the shank.
  0.7 D is the cautious end of the course's 0.7 to 0.8. E is 600 000 N/mm²
  for carbide and 207 000 for HSS; a tool that does not say its `material`
  is taken as carbide, and the note says so, as it says a stick-out taken
  (three diameters, or the flutes where longer) where the tool gives none.

A move whose side meets no material cuts with its end alone. Straight
down, a plunge, its power is that of the end, at the speed down, the chip
the feed along the end's normal, as the reading has it, and nothing bends
the tool sideways. A point's chip is `fz · sin(point / 2)`, the drilling
torque's `h` below: its apex is where its flank meets the axis, not a flat
of its own. Until the cleanup after 0.19.1 the reading took the apex as
level, and where the axis fell exactly on a cell's centre, as a hole at
round figures on a stock laid out from round figures does, read the whole
feed there: `kc` some 3.5% low for a 118° drill and 8% low for a 90° spot
drill, and the power and torque with it. A flat end's chip is the whole
feed, and so is a ball's at its bottom and a bull nose's on its flat: the
largest either takes, and the chip `kc` is read at. For a bull nose most of
its end is the flat; a ball's chip thins towards its equator, so a ball
sunk deep asks more than that reading gives, by some 13% in steel sunk to
its equator (`kc` taken over each ring's chip, `mc` 0.23). A ball is seldom
sunk straight down into a metal, and the reading is left so. A flat end cuts with all of it, `π D² / 4`; a point or a
ball only with as much as the material reaches up it, read from how high
the tool's underside stands at each ring of it (`Engagement::end_in_cut`):
a 12.7 mm 90° spot drill spotting 6.5 mm wide asks what a 6.5 mm drill
asks, not the (12.7 / 6.5)², 3.8, times as much of its whole end, as it did
until the cleanup after 0.19.0. Any other, a ball or a corner taking a skin
off a gentle slope, is not worked out: the report counts its time
(`not_worked_s`).

The power is worked from the geometry, `ae · ap · vf`, not from what the
simulator took on the move. The two agree over a long cut, but a move of a
few microseconds, as a corner makes, takes a cell or two of the simulator
whole and reads as hundreds of cubic centimetres a minute (the app averages
its removal rate over a quarter of a second for the same reason).

**The worked case**, by hand in `load::tests::the_worked_case_by_hand`: the
6 mm four-flute carbide tool in mild steel, 3 mm wide, 9 mm deep, 516 mm/min
at 8 064 rev/min. `fz` = 516 / (4 · 8064) = 0.015997 mm; 3 mm of 6 is half
the diameter, `φs` = π/2; `hm` = 0.015997 · 1 / (π/2) = 0.010184 mm; `kc` =
1600 · 0.010184^(−0.23) = 4 595 N/mm²; `Pc` = 3 · 9 · 516 · 4595 / 6·10⁷ =
1.067 kW; `Mc` = 1.067 · 30 000 / (π · 8064) = 1.2635 N·m; the mean force
2000 · 1.2635 / 6 = 421.2 N. 18 mm out of its holder (three diameters), its
flutes 12 mm (two), the bend is 0.0416 mm. This is the record's own worked
case with table 2's figures. The figures first given for the plan, 0.8 kW
and 0.96 N·m, were table 1's (1350 / 0.21) with the mean chip taken as
`fz √(ae / D)`, 0.0113 mm: table 1 with the exact mean gives 0.821 kW and
0.973 N·m. The 30% between is table 2's kc, taken as the cautious figure
(4 595 against 3 537 N/mm²); the mean chip's form adds about 2%.

A second check by hand (`the_mills_own_chart_is_inside_the_limits`): the
first mill's maker's heaviest roughing of mild steel with a 1/4 in
four-flute tool, 0.76 mm wide, 3.8 mm deep, 1 270 mm/min at 8 000 rev/min,
asks 0.26 kW and 0.31 N·m against the 3.0 N·m the spindle has there, and
bends the tool 0.009 mm: well inside each limit, as a maker's own chart
should be.

**The notes**, which never fail a job:

- **CC251**, where the machine says its `power`: the most torque asked,
  what the spindle has at the operation's speed (`Machine::torque_at`), how
  long of the time in material it asks more, and the most power and where.
- **CC252**: the tool bends at its tip more than a limit, `bend_limit`, one
  function in core: **0.025 mm in an operation that leaves stock** (radial
  or axial) for a later one, **the job's tolerance in one that cuts to the
  part**. No tool maker's or handbook's limit was found; the 0.025 mm is
  the one figure found, a feeds-and-speeds publisher's own judgement, and
  the tolerance is the job's own word for what the part may be off by.
  **Both are camcraft's choice and wait on the owner.** The note says how
  the tool was taken and what bends it less: less stick-out, a shallower or
  narrower cut, a slower feed.
- **CC253**: the surface speed, `π D n / 1000` m/min, outside the band for
  a tool of its material in the metal (the band runs from the least any
  source gives to the most, as the table above has it): the speed, the
  band, and the spindle speeds inside it, those the machine turns at where
  it says; where the machine cannot reach the band at that diameter, it
  says so rather than advise a speed; with no machine named and no whole
  speed inside the band, it still notes the speed and the band. A drill is
  not held to a milling cutter's band. Read on every run of a job in metal, as it needs no
  reading of the material; CC251 and CC252 where the run read what the tool
  met (the app's runs, and `--chips`).

**Wood has no power.** `load::cutting_figure`, the one figure camcraft had
for wood (taken out on 2026-12-07, nothing having read it), spans three times from along the grain to across it, a half
again between species, has no law for how the force rises as the chip
thins, and needs a density most stocks do not give: a power from it would
not be one a person could act on. So a job in wood, a board or a plastic
reads and reports as before: its JSON's `chips.power` is `null`, and the
app shows no power row and no power graph.

**Where it shows.** The run's log, after each operation's chips: the most
power and where, its torque and its share of the spindle's, the typical
power (half the time asks this or less, to a hundredth of itself), and the
most bend. The JSON report's `load.chips.power`. In the app, the readout
under the playhead gains a *power* row (kW, N·m and the share of the
spindle) and a *bend* row, and the Analyze tab a *power* figure and a
*power* graph under the chip's, with what the spindle has at each
operation's speed dashed across it, a column past it in the colour of a
chip too thick: each only in a metal.

What it leaves:

- The radial force, and the swing about the mean as teeth come and go:
  the bend is an underestimate by both, how much unknown without a source.
- The holder's own give, and the machine's, are not in the bend.
- A ball's or a bull nose's side is taken as a flat's: its arc and depth
  are read from the material as for any tool, but its edge is shorter low
  down.
- The bend limit, both figures, waits on the owner.
- No check holds a preset's or a worked-out feed to the spindle or the bend
  yet: stage 4 works one out within them
  ([below](#stage-4-as-built)).

## Stage 6, as built

**One file for each tool** (`files = "per-tool"` on an NC program): a file
for each run of a setup's operations, one after another, that share a tool,
named `<file>-NN-T<tool>` in the order cut, each a whole program that ends
with the spindle stopped and the tool raised. Operations are never put in
another order to gather a tool's: a tool used again later has a file of its
own again. The name has the tool's number, not its name, which often holds
characters a file name cannot; the file's comment says what the tool is.

**A post for the first mill's own control**, `cutcontrol` and
`cutcontrol-inch`, which the built-in MR-1 posts with (the one built-in
machine that is a whole mill sold with one control; decision 0081's rule
stands for the rest). It is written from the maker's published material and
one user's 2023 list of the codes that work, and **has not been run on the
machine**:

- no tool change (`tool_change = "none"`): the control takes no `T` and does
  nothing at `M6`, so a program says in a comment which tool to fit and
  zero, and a program of more than one tool is refused before anything is
  written, saying to write one file for each tool or each operation;
- arcs by `I J K`; a helix as straight moves within 0.002 mm of it
  (`helical_arcs = false`) until someone has seen the control cut one;
- no canned cycles, no length offsets, flood on `M8` and off on `M9`;
- no `M2` or `M30`, listed as not working: a program ends at its file's end
  (`ends_at_file_end`), and is read back so;
- in inches, a feed to a hundredth of an inch a minute, as the other inch
  profiles since the cleanup after 0.19.0: to a tenth, a step was 2.54
  mm/min, so the 16 mm drill's 3 mm/min (Stage 7) was written `F0.1`, 2.54, and
  a feed under 1.27 mm/min `F0`, which no control moves at. A post now
  refuses any cutting feed it would write as `F0`, in any profile.

To ask of someone with the machine before the profile is called tested:
whether a file with no `M2` or `M30` runs to its end and stops cleanly, and
what an `M30` does; whether helical arcs cut, and arcs in an upright plane;
whether comments in round brackets are taken, with a colon inside, and how
long a line may be; the file extensions it opens (`nc` is written); whether
`G53 G0 Z0` raises the tool to the top of Z once homed, and what it does
unhomed; whether `M7` does anything; whether the control waits for the
spindle to reach speed after `M3` (no program pauses for it); whether the
work offset's X and Y are kept from one file to the next; whether a number
may have no decimal point; and the machine's accelerations, for its times.

What it leaves: the panel's list of the files an NC program writes counts
an operation that turns out to cut nothing, as it did for one file an
operation, so it can show a file more than is written; and nothing in the
profile refuses `M4` or `M7`, which the machine's spindle checks (CC119,
CC250) answer for a machine that says.

## Stage 5, as built

**Defaults in a metal.** Each is written into the job by the app when it
makes the thing, as every default it gives is; what a file leaves out means
what it always did, and reads the same with the stock changed to wood.
`Operation::fresh_for` takes `MadeFor` (the setup's metal, if any, and
whether its first machine says `rough_conventional`), and in a metal
(`Operation::fit_metal`), before the tool's preset:

- **Entry**: a helix where the strategy offers one, else a ramp where it
  offers one, else as it was; the ramp angle the lesser of its own (2°) and
  the metal's (3° steel, 10° aluminium and brass), so no new operation's
  angle changes today.
- **Stock to leave**: 0.2 mm each way on an operation that leaves any by
  default (the roughing ones); a preset's own still wins.
- **Conventional roughing**, on a machine that says to rough so, for an
  operation that clears (`Uses::clears`): adaptive and 2D adaptive's
  direction conventional, pocket clearing's and a 2D pocket's `conventional`,
  and facing's direction conventional. Facing is past what the plan said: it
  clears, and climbing it pulls the table by the screws' play as roughing
  does. The owner's to overrule.
- **Tabs**: off, as every new operation's are already.

A finish is made as in wood. A new job made with a metal stock, or a job
with no operations whose stock is made a metal in the app, takes a tolerance
of 0.01 mm (`METAL_TOLERANCE`), unless it is finer: `Job::fit_tolerance_to_metal`.
The app says so where it happens, the tolerance's hint says the default is
the metal's, and a new operation's panel says its defaults are the metal's.

**Entries of the offered operations**, as they are and what was done:

- *3D adaptive*: helix, shrinking where it does not fit, then a ramp along
  its pass; in the rare place none fits it goes straight down (its guard,
  CC247). Helix chosen in a metal.
- *Contour*: no entry of its own to choose; it comes down beside the wall
  onto each level's lead, and ramps down the wall from level to level where
  it stays down. Nothing changed.
- *3D spiral* and *grain finish*: no entry choice; they come down onto their
  first point along a vertical lead, on the surface left by roughing. Nothing
  changed.
- *Face*: starts outside the stock and goes in from the side. Its direction
  is made conventional, as above.
- *2D profile*, not yet offered: helix in a metal; where no helix fits
  beside the ring it goes straight down, which CC120 catches for a tool
  that says it cannot.

No entry was added to an operation: where a path goes straight down into
material, CC120 says so, for a tool that cannot take it.

**CC120**, a failure. A tool may say `centre_cutting = false`. As the run
cuts each move steeper than ten down to one across (`PLUNGE_RATIO`), not a
rapid, it reads the material standing within the inner half of the tool's
diameter (`load::plunges::CORE`, or a simulation cell's half-diagonal where
that is wider) above the tool's end there (`load::plunges`). A move that
meets more than the job's tolerance of material fails; one into air, into a
hole an earlier operation cut, or onto the floor it cleared passes. The
finding says where the first was, how deep the deepest went, and what to
change: enter by helix or ramp; where the operation already does and none
had room, clear room first with a smaller tool; where it has no such entry,
clear the material first with one that has; or cut with a tool that cuts at
its centre. It never says to drill first: entering at a drilled hole is not
in this plan. A recheck without a run has no material to read and takes
every move straight down to be into it, saying so. A tool that does not say
is not checked; the check is not a metal's alone. *The inner half* is
camcraft's own figure for where a tool with no centre edge has nothing
cutting; the owner's to overrule.

**Material left** (CC206) in a metal is counted from two simulation cells or
0.1 mm, whichever is more (`run::leftover_limit`); wood and a stock that
does not say, from 1 mm as before. The finding says the figure it counted
from, and `SetupResult::leftover_limit` carries it to the picture, the app's
stock colours and the regression reports.

**Finishing passes on 2D profile and contour** (`passes.finishing`, as a
pocket's: how many, the stepover, the last's feed, `repeat` for a spring
pass; left out, nothing changes). A profile beside its outline (not on it)
cuts its ring at each level all the stepovers out into the waste, then each
pass nearer the wall, the outermost first, the last at it at the finishing
feed, twice where repeated with the lead on only the first time and off only
the last. The rings out in the waste are the area's region grown or shrunk
by the distance, as the pocket's are, each given to the wall ring it lies
nearest. Ramped into, the outermost ring spirals down as a profile's ring
does, and the finishing passes follow at each level. Contour's are, at each
level, where the tool grown by each distance meets the part, found and
pulled as the walls' own rings are, then the rings at the walls at the
finishing feed and, repeated, twice. Each wall's are cut together, the
nearest wall's first, each pass off a wall given to the wall it starts
nearest, so the tool goes from one wall to the next once a level, as it
does without them: on the test part, rendered (`camcraft picture`), two
finishing passes 0.4 mm apart and a spring pass took the contour from 18
passes to 72 with 17 lifts in both, where cutting all the passes off the
walls first and then all at them had lifted 32 times. A pass further out
than the operation's boundary is cut only within it.

**CC254**, a note: in a metal, a tool asking for coolant other than the
metal wants for a tool of its material (carbide where the tool does not say,
and the note says so), with the reason: on carbide in steel, flood or mist
cracks a hot edge cutting on and off; aluminium without a fluid, or without
flood with HSS, smears on the edge. HSS in steel, for which no source was
found, is not checked; brass takes anything.

**Air blast** is not added as a coolant. It would need: a `Coolant` kind a
tool asks for; each post's controller code for it, which differs from
control to control and is published for few (no built-in post knows one);
the machine's `coolant` list taking it, so CC250 can say a machine without
it; and CC254 asking for it where the metal wants dry or air. Until then
"dry or air" asks for none, and the note says to blow chips clear where the
machine can.

What it changes: nothing a job already makes. The held programs post as
recorded, and format 3's defaults are recorded again for the one key added,
`centre_cutting`, which left out is not checked.

## Stage 4, as built

**A preset says its material.** `Preset::material`, one of a stock's kinds,
and for steel `grade`, left out meaning mild, as a stock's is. The System
library's own list of materials is gone: its bits' presets say the job's
kinds, under the names they had (*MDF / plywood* is MDF, *Acrylic* hard
plastic, *HDPE* soft plastic, *Aluminum* aluminium); *Sign foam / HDU* is no
kind of the job's and says none. No bit's id, number or figure changed.

**Which preset a new operation takes** (`camcraft_session::presets::choose`),
in the app's Add, the tool picker, and what an operation's settings show as
changed from:

1. the tool's preset for the stock's material, a steel's grade as taken on
   both sides;
2. in a metal it has none for, one worked out (below);
3. otherwise the first, as before; but in a metal, only a preset that says
   no material: one that says it is for another is never taken for a metal.

The stock is the setup's first, the machine the first NC program's that
writes the setup. A plywood stock does not take *MDF / plywood*: a preset
says one kind. The Tool tab says under the preset which it took and why
(the tool's for the stock's material; its first, none being for it, or the
stock not saying; one for another material; one the tool no longer has; or
worked out, and from what).

**A preset worked out** (`presets::work_out`), for an end mill, a bull nose,
a ball or a chamfer mill, from the metal's table (stage 1), the tool and the
machine:

- **speed**: the least the sources give a tool of its material (carbide
  where it does not say, and said) in the metal, held to the machine's
  fastest and slowest where it says them, rounded down to a whole rev/min;
  where the slowest turns the tool past the most any source gives, as a
  router's 6 000 rev/min turns a 6 mm HSS end mill at 113 m/min in mild
  steel against 37 at most, the preset says the tool will not last there;
- **width**: a tenth of the tool (`SIDE_SHARE`), the narrowest side cut a
  source gives its chip at, the cobalt sheet's; camcraft's own choice;
- **feed**: the least chip any source gives at the tool's diameter, never
  under the thinnest an edge cuts, as the chip a tooth is to take; at a
  tenth of the tool wide that is 0.6 of the chip load, so the chip load is
  the chip over 0.6; times the flutes (one where the tool does not say, the
  cautious end, and said) and the speed, rounded down to a whole mm/min, and
  held to the machine's fastest feed (its `fastest_feed`, or the slower of
  its X and Y top speeds), which the comment says. Where one source alone
  gives a tool's chips in the metal, its figure is the least; where the
  sources give less than an edge cuts, the comment says the chip is the
  thinnest;
- **depth**, how deep a full-width cut may go (what a preset's stepdown is
  to camcraft's operations): the metal's slot depth, no deeper than the
  flutes, then cut back until a full-width cut that deep at that feed asks
  no more than half (`TORQUE_SHARE`) the torque the spindle has at that
  speed, where the machine says its power, and until it bends the tool no
  more than the roughing limit, 0.025 mm (`bend_limit`, as stage 3 has it),
  at its stick-out; rounded down to a hundredth. A tool that could not take
  a hundredth, held far out, is given no preset: the reason is said;
- **ramp feed** the feed at which a full-width cut takes the same chip, the
  feed times 0.6; **plunge feed** a third of the feed, as a new operation's
  is; **ramp angle** the metal's steepest (`Preset::ramp_angle`, which a
  preset may now say and an operation takes as its `linking.ramp_angle`).

A chamfer mill gets a speed at its full diameter and a feed at the chip,
with no width, depth or ramp angle. Thread mills are not worked out; drills
were not at this stage and are since (Stage 7, below). A machine that says
nothing of its spindle bounds nothing, one that says its speeds and not its
power bounds the speed alone, and one that says its power but neither its
`rated_rpm` nor its `max_rpm` has no speed to rate it at, so bounds the
speed where it says one and nothing by its torque; the preset says which.

Its comment says what it was worked out from: the metal, what the tool is
made of and its flutes, as said or as taken, the machine or none, the speed
and what held it, the chip, the width and the depth and what cut it back.

**Where it lives.** A preset worked out for a new operation is not kept in
the job's tool: a job's tool follows its library's whole
([decision 0077](0077-jobs-follow-their-libraries.md)), presets and all, so
one written into it would be taken out at the next follow. The operation is
given its values and names it `<Metal>, worked out` ("Mild steel, worked
out"); a preset of that name is worked out again from the job where the app
needs it (the picker, the Tool tab's list, the defaults an operation's
settings show against), so it follows the job's machine. The tool library's
editor has **Work out for &lt;metal&gt;** on a tool's Presets tab while a job in
a metal is open: it keeps a preset worked out for the job's stock and
machine in the tool, `worked_out = true`, tagged *worked out*, which a later
one for the same metal replaces; changed by hand, it is no longer marked.
A tool made new in the library while such a job is open takes the speed
worked out for it, not 18 000 rev/min, so a default tool on the MR-1 in
steel turns at 1 591 rev/min and no longer fails CC118.

**What stands in where there is no preset.** A new operation with no preset
took a full-width cut a quarter of the tool deep (hardwood's), roughing
stepdowns of 2.5 tools and pocket stepdowns of a tenth; those are now the
stock's material's own (`StandIn::of`): unchanged for wood, boards, plastics
and a stock that does not say; in a metal, its slot depth for the full-width
cut and the pocket's stepdown, and its first deeper cut's depth for
roughing (1.5 tools in steel and brass, one in aluminium). The pocket's
taking the slot depth is camcraft's own reading; the owner's to overrule.

**Coating.** A tool may say its coating from a short list (uncoated, TiN,
TiCN, TiAlN or AlTiN, AlCrN, ZrN, DLC). It is recorded and read by nothing
that sets a speed or a feed: the sources' coated figures are higher ones,
and a preset worked out starts at the least; and CC254 does not read it, no
source found tying the coolant a metal wants to a tool's coating (the
coolant course's reason, heat cycling cracking carbide, is the carbide's).

**The System library's metal tools**, after the bits, T24 to T86: solid
carbide end mills, centre cutting, 2, 3 and 4 flutes, metric 3 to 12 mm
(short series, DIN 6527: 6 mm shanks to 6 mm, flutes 8 to 26 mm) and inch
1/8 to 1/2 in (shanks their own size, flutes 1/2 to 1 in); bull nose, four
flutes, 6 to 12 mm and 1/4 to 1/2 in; HSS twist drills, jobber length, 118°
(DIN 338 metric 3 to 12 mm, inch 1/8 to 1/2 in); 90° chamfer mills, four
flutes, not centre cutting, 6 and 12 mm, 1/4 and 1/2 in; each out of its
holder 5 mm beyond its flutes. They carry **no presets**: a preset made at
no machine would name speeds a machine cannot turn (10 126 rev/min for a
1/8 in carbide tool in aluminium, past the MR-1's 8 000), and one made for
one machine would be wrong on another, so each is worked out in the job for
its stock's metal and machine. A tool's own speed is the least the sources
give its material in mild steel. Spot drills came with stage 7.

**Checked against the first mill's chart** (built-in MR-1, coated carbide,
the chart's flutes: four in mild steel, two in aluminium), by hand in the
tests (`presets::tests`):

| Tool | Chart: rev/min, wide, deep, mm/min | Worked out: rev/min, wide, deep, mm/min | Depth set by |
|---|---|---|---|
| 1/8 in, mild steel | 8 000, 0.51, 1.9, 380–760 | 3 007, 0.31, 1.82, 140 | bend |
| 1/4 in, mild steel | 8 000, 0.76, 3.8, 510–1 270 | 1 503, 0.63, 1.84, 170 | bend |
| 3/8 in, mild steel | 7 200, 1.27, 5.1, 760–1 780 | 1 002, 0.95, 1.58, 235 | bend |
| 1/2 in, mild steel | 5 300, 1.27, 6.35, 635–1 270 | 751, 1.27, 1.09, 257 | torque |
| 1/8 in, aluminium | 8 000, 0.76, 3.2, 380–760 | 8 000 (held), 0.31, 1.58, 666 | slot |
| 1/4 in, aluminium | 8 000, 1.27, 6.35, 760–1 270 | 5 062, 0.63, 2.98, 860 | bend |
| 3/8 in, aluminium | 8 000, 1.27, 9.5, 1 520–2 540 | 3 375, 0.95, 3.32, 855 | bend |
| 1/2 in, aluminium | 8 000, 1.27, 12.7, 1 520–2 540 | 2 531, 1.27, 2.47, 860 | torque |

Every figure is as cautious as the chart's or more, none bolder. In mild
steel the speed is 2.7 to 7.2 times slower: the chart runs 160 m/min at
1/4 in, the builder's figure, and camcraft starts at the least any source
gives, 30 m/min, the tool maker's chart's; so its feed is 2.5 to 3.2 times
under the chart's least. In aluminium the 1/8 in turns as the chart's and
feeds within its range, the 1/4 in feeds within it, and the 3/8 and 1/2 in,
at 0.42 and 0.32 of the chart's speed, feed at 0.56 and 0.57 of its least.
The width is the chart's at 1/2 in and 0.41 to 0.83 of it below. The depth
is of a full-width cut, the chart's of its narrow one, so it is 0.96 of the
chart's at 1/8 in in steel down to 0.17 at 1/2 in, mostly held by the bend
of a tool three diameters out.

Against the first-hand cut on a converted benchtop mill (a 1/4 in coated
carbide rougher, its metal not recorded), worked out on the built-in
benchtop mill (80 to 5 000 rev/min, no power said) for a 1/4 in carbide
tool:

| | rev/min | mm/min | wide | deep | mm³/min |
|---|---|---|---|---|---|
| first-hand | 5 000 | 610 | 2 | 3.2 | 3 904 |
| mild steel, 4 flutes | 1 503 | 170 | 0.63 | 1.84 | 197 |
| aluminium, 2 flutes | 5 000 (held) | 850 | 0.63 | 2.98 | 1 596 |

The aluminium preset feeds faster than that cut but a third as wide, its
chip 0.051 mm against about 0.028 (calc, four flutes taken), and takes 0.41
of its material a minute; the steel one, a twentieth.

**Owner's to overrule**: half the spindle's torque (`TORQUE_SHARE`), the
bend limit as stage 3 has it (0.025 mm roughing), a tenth of the tool as
the width, one flute where a tool does not say, and the pocket's stepdown
in a metal.

What it changes: no program a job makes; a new operation in the app takes
the preset for its stock's material where its tool has one, so in a wood
job with the System library's bits a new operation in hardwood takes the
*Hardwood* preset where it took *Softwood*, the first. Format 3's defaults
are recorded again for the keys added (`coating`, a preset's `material`,
`grade`, `worked_out` and `ramp_angle`), all left out by default.

### What a program's fingerprint leaves out

A job whose tool follows a System library bit takes the bit's presets with
their materials the next time it follows. An NC program's fingerprint covers
the tools its operations name, presets and all, so every program posted on
such a bit would have read as out of date once, though not a byte of it
changed. What a preset is for (its material, grade and ramp angle, and
whether camcraft worked it out) and a tool's coating decide no move, so the
fingerprint, and the app's own record of what a setup was generated from,
leave them out, as they leave out which library tool a tool is
(`ToolSpec::as_cut`). A preset's speeds, feeds and depths decide no move
either, but they were always in the fingerprint and stay: taking them out
would put every posted program out of date, which is what this avoids.

## Stage 7, as built

### A drill's preset in a metal

A drill with no preset for the stock's metal gets one worked out
(`camcraft_session::presets::work_out`), as an end mill does in stage 4:

- **speed**: the least surface speed any source gives a drill of its
  material, HSS or carbide (carbide where it does not say), in the metal and
  grade, held to the spindle's range;
- **feed a revolution**: the least any source gives a drill of its diameter,
  each source read straight between its rows and along its end two past
  them (decision 0054's reading), no thinner than an edge cuts: each of the
  drill's two lips takes half the feed, at the sine of half its point, so
  the feed is at least `2 · 0.007 / sin(point / 2)`, 0.0163 mm at 118°;
- **cut back for torque**, where the machine says its power: until drilling
  asks no more than half (`TORQUE_SHARE`, stage 4's) of what the spindle has
  at that speed; never thinner than an edge cuts, and where it would have to
  be, the feed is held there and the preset's comment says what drilling
  then asks and that a smaller drill first is kinder to the spindle;
- the **feed down**, the feed a drilling drills at, that feed a revolution
  times the speed, rounded down to a whole mm/min but never under the
  thinnest chip, and held to the machine's fastest feed; the preset's feed
  the same; no stepdown (a hole's pecks are by its depth, below) and no
  ramp. A feed cut back for the torque that rounding down would take under
  the thinnest chip is taken up to it instead, and then asks a little more
  than half: the comment says so, as for a feed held at the thinnest (on
  the MR-1, 44 of the drills from 1 to 25 mm by tenths, among them 15 mm
  HSS in mild steel, now 6 mm/min where 5 gave a chip of 0.0067 mm).

Its comment says what it was worked out from: the drill's material and
point, the machine, the speed and what held it, the feed a revolution and
what set it, and the torque drilling asks.

**Drilling torque.** Each lip cuts a chip `f / 2` thick along the feed and
`d / 2` long, at a mean radius of `d / 4`; with the specific cutting force
`kc` that is `2 · kc · (f / 2) · (d / 2) · (d / 4) = kc · f · d² / 8`
N·mm, so

`M = kc · f · d² / 8000` N·m, with `kc = kc1 · h^(−mc)` and
`h = (f / 2) · sin(point / 2)`,

the chisel edge at the point left out, as it pushes rather than cuts. It is
the same as a tool maker's drilling power, `P = f · vc · d · kc / 240 000`
kW, over the speed (`M = 30 000 · P / (π · n)`); the tests hold the two
equal. As `kc` goes as `f^(−mc)`, the torque goes as `f^(1 − mc)`, so the
feed that asks a share `s` of what the spindle has, `T`, where the source's
feed asks `M`, is `f · (s · T / M)^(1 / (1 − mc))`.

**The drill figures**, each source the low end of the feed it gives at each
diameter it lists, in mm a revolution; a source that gives one feed for a
band of diameters is read at the band's largest, which under-reads it inside
the band. Speeds in m/min, least and most, for drills 3 mm and up.

| Metal | HSS speed | HSS sources | Carbide speed | Carbide sources |
|---|---|---|---|---|
| Mild steel | 15.2–44 | builder (cobalt, standard), maker N (carbon steels), maker O (low carbon) | 80–120 | builder (carbide, first), maker I (steels) |
| Alloy, annealed | 12.2–35 | builder (cobalt, standard), maker N (alloy and hardened) | 70–110 | builder (carbide, first), maker I |
| Alloy, pre-hardened | 9.1–30 | builder (cobalt, reduced), maker N (alloy and hardened), maker Y (alloy, 23–34 HRC) | 45.7–100 | builder (carbide, second), maker I, maker HV (miniature, 29–37 HRC) |
| Tool steel, annealed | 9.1–20 | builder (cobalt, standard), maker N (mould steels) | 60–80 | builder (carbide, second), maker I |
| Aluminium | 25.3–93 | builder (cobalt, aluminium), maker N (non-ferrous), maker O (aluminium) | 70–300 | maker I, a maker's aluminium drill, a supplier's carbide drills, builder (coated carbide), maker HV (miniature) |
| Brass | 24.4–80 | maker N (non-ferrous), maker O (copper alloys), DKI | 70–300 | maker I (copper alloys), maker HV (miniature), DKI |

The rows, low ends, mm a revolution at the diameter in mm:

- **builder, cobalt HSS**, standard 0.06 at 3, 0.12 at 6, 0.16 at 10, 0.18
  at 13; reduced 0.02, 0.04, 0.08, 0.12; aluminium 0.07, 0.12, 0.16, 0.22.
  Speeds: 0.15% carbon 40, 0.45% carbon and low alloy annealed 35, low alloy
  at 300 HB 30, tool steel annealed 20, aluminium 65.
- **builder, carbide**: first 0.06 at 3, 0.08 at 4, 0.14 at 5, 0.16 at 6,
  0.18 at 8, 0.19 at 10, 0.21 at 12, 0.25 at 16, 0.30 at 20; second 0.04,
  0.07, 0.10, 0.12, 0.14, 0.15, 0.17, 0.19, 0.22. Speeds from 3 mm: 100 for
  non-alloy and low alloy steel to 275 HB, 80 at 300 HB, 70 for tool steel.
- **builder, coated carbide, coolant through the spindle**, wrought
  aluminium: 0.119 at 3, 0.17 at 6, 0.239 at 10 and 12; 160.6 to 200.6.
- **maker N**, uncoated HSS jobbers: carbon steels 0.071 at 3, 0.119 at
  1/4 in, 0.173 at 10, 0.188 at 12, 15.2 to 19.8; alloy and hardened 0.058,
  0.112, 0.145, 0.163, 12.2 to 15.8; mould steels 0.053, 0.097, 0.127,
  0.145, 9.1 to 12.2; aluminium and non-ferrous 0.061, 0.112, 0.145, 0.168,
  25.3 to 35.1.
- **maker O**, HSS jobbers: low carbon 0.102 at 3, 0.127 at 6, 0.203 at 10,
  0.229 at 12, 30.5 to 39.6; aluminium and copper alloys 0.051, 0.127,
  0.203, 0.229, aluminium 32 to 62.5, copper alloys 24.4 to 48.8.
- **maker Y**, HSS: alloy steel 23–34 HRC 0.079 at 3, 0.119 at 6, 0.180 at
  10, 0.201 at 12, about 24; carbon steel about 44; aluminium about 93.
- **maker I**, solid carbide, by bands 3–5, 5–8, 8–12, 12–16, 16–20 mm:
  steels, low carbon to tool steel annealed and low alloy to 350 HB, 0.10,
  0.15, 0.20, 0.20, 0.25, at 80–120 (mild), 70–90 (low alloy annealed),
  60–80 (300 HB, tool steel annealed); aluminium 0.10, 0.15, 0.25, 0.30,
  0.35, and copper alloys 0.07, 0.12, 0.20, 0.25, 0.30, both 70 to 300.
- **maker HV**, miniature carbide drills: pre-hardened steel 0.079 at 1/8
  in, 0.119 at 3/16, 0.158 at 1/4, 45.7; aluminium 0.168, 0.335, 0.503,
  0.671 at 1/8 to 1/2 in, 182.9; brass 0.134, 0.268, 0.402, 0.536, 114.3.
- **a maker's carbide drill for aluminium**: 0.07 at 3, 0.12 at 6.5, 0.16 at
  9.5, 0.20 at 14, 160. **A supplier's carbide drills** in aluminium: 0.08
  at 3, 0.12 at 6, 0.20 at 10, 0.24 at 12, 90 to 270.
- **DKI**, free-cutting brass, by bands 3–5, 5–8, 8–12, 12–16 mm: HSS 0.10,
  0.16, 0.25, 0.32 at 80; carbide 0.08, 0.12, 0.18, 0.24 at 250.

Left out: a university lab's HSS feeds, the same for every material and
given for hand-fed machines; its rule that carbide runs 2.5 times HSS's
speed, a rule rather than a figure; and the builder's third carbide feeds,
for low alloy steel at 350 HB, harder than any grade here.

**Checked by hand on the MR-1** (`presets::tests`, and again by an
arithmetic of its own from the tool maker's power formula):

| Drill | Metal | rev/min | mm a rev | mm/min | Asks, of 4.75 N·m | Held by |
|---|---|---|---|---|---|---|
| 6 mm HSS | mild steel | 806 | 0.113 | 91 | 1.63 | the sources (maker N) |
| 1/4 in carbide | aluminium | 3 508 | 0.118 | 413 | 1.00 | the sources (aluminium drill) |
| 10 mm HSS | mild steel | 483 | 0.048 | 23 | 2.33 | torque: 0.16 would ask 5.93 |
| 3 mm carbide | mild steel | 8 000 (8 488 wanted) | 0.060 | 480 | 0.25 of 2.98 | the spindle's fastest |
| 12 mm HSS | tool steel | 241 | 0.017 | 4 | 2.28 | torque: 0.145 would ask 12.1 |
| 16 mm HSS | tool steel | 181 | 0.017 | 3 | 4.05, over half | the thinnest chip |

A router spindle has little torque at a drill's slow speed: the MR-1's 2.5
kW is 4.75 N·m at most, all it has below 5 030 rev/min, so in steel an HSS
drill of 10 mm or more feeds far under its sources. That is what the
spindle can do, and the comment says so.

**Spot drills and the System library.** A spot drill is a drill (`kind =
"drill"`) with its point: no new kind, as spotting is a drilling setting
(below) and a spot drill cuts as a drill does. The System library gains a
folder of eight, T87 to T94, after the metal tools, none renumbered: HSS
90° at 6 and 10 mm and 1/4 and 1/2 in, HSS 120° at 6 mm and 1/4 in, and
carbide 90° at 6 mm and 1/4 in, as long as two makers' (6 mm: 20 mm of
flute, 66 long; 10 mm: 25 and 89; 1/4 in: 17 and 70.1; 1/2 in: 25 and
102.1); both makers sell 90° and 120° points in HSS, and carbide ones are as
common. A spot drill's preset is worked out as a drill's of its size; one
maker runs its spot drills at about half its drills' speed and feed, and the
tool's comment says so. The library's drills, the jobbers too, now start at
a drill's least speed in mild steel rather than an end mill's: the 6 mm HSS
jobber at 806 rev/min where it started at 1 591.

### Holes

**Pecks by depth** (`peck_by_depth`, off; on in a new drilling in a metal
stock). Each hole as its depth needs, in drill diameters:

- to **3**, in one go: a machining trade association says to start pulling
  out at 3 to 4, a university lab's speeds are for holes under 3, and a tool
  maker sells jobbers for 4 deep in steel without pecking;
- to **5**, **pecks that break the chip**: down a peck, back 0.5 mm at the
  retract feed, and on down from there, staying in the hole. Controls'
  chip-breaking cycles back off between 0.25 and 2.5 mm; only stopping the
  feed breaks the chip, so a short one;
- deeper, **pecks out of the hole**: out to the retract plane, back down at
  rapid to 0.5 mm over the last peck (below), and on at the feed.

Each peck `peck` deep where the operation gives one, else **one diameter**:
the least the trade association gives after its first peck (1 to 1.5), a
university lab's with flood coolant, and a tool maker's least for carbide in
pre-hardened steel (1 to 2). The lab halves it with hand oil; a hobby
machine is often run so, and the owner may want half a diameter.

A job whose drilling says nothing new cuts as it did: `peck` given pecks
out of the hole at that depth, left out drills in one go.

**Through holes go through** (`break_through`, millimetres; left out, a hole
through is drilled to its far face as before; 1 mm in a new drilling). A hole
is through where its round wall ends at a plane face whose outward normal
looks down in the setup: the part's underside. It is drilled past that face
by the drill's point, `(d / 2) / tan(point / 2)` (0.3 d at 118°, as a machine
builder gives it), and `break_through` more, so the full diameter comes out
with something to spare. No handbook was found with a figure for the margin:
a spot drill maker says 1 mm, a tap-drill note half a diameter; 1 mm is
camcraft's.

The simulator's floor is the stock's bottom less a millimetre, so a drill
past it cuts air; no check fails a tool going below the stock's bottom, and
none is loosened. Where a drilling's holes go below the stock's bottom, the
run warns with how far, saying to stand the stock on a spoilboard or on
parallels clear of the holes. CC117 still checks the fixtures.

**Spotting** (`spot`, millimetres; left out, the hole is drilled): down
until the point is that wide at the hole's top, `(spot / 2) /
tan(point / 2)`, 3.25 mm for 6.5 mm with a 90° spot drill. Its tool must be
a drill with a point no narrower than the spot, and the hole's size is not
held against the drill's. Sources disagree on the spot drill's angle against
the drill's: a tool maker says a spot as flat as the drill's point or
flatter starts the drill on its centre; another, quoted by a trade
magazine, wants the lips to start first with HSS; a trade association
follows a 90° spot with a 118° drill. Both are offered.

**Dwell kept.** `dwell` was posted only by a `G82` cycle; posted as moves it
was dropped. Now a drilling posted as its moves pauses `dwell` seconds after
the move to each hole's bottom (`G4`), and one that pecks and dwells, which
no cycle does, is posted as moves even where cycles are on. A profile says
how its control reads a dwell's `P` (`dwell_in_milliseconds`): Masso's
reference reads milliseconds in `G04` and `G82` (`G04 P2000` is two
seconds), so its two profiles write whole milliseconds; GRBL, CutControl
(its user list: `G4`, `P` in seconds) and Centroid's CNC12 write seconds.
Centroid's unit is unconfirmed: it rests on one user's `G4 P45` spindle
wait, and its own manual was not found. Read back, each bottom must have
its pause and nothing else may pause. A run's times count the pauses, a
drilling's `dwell` at each hole it drills (`Planned::paused`), in the
report and in the app alike (`camcraft_session::chips::paused`); the app's
playback spends them at the end of the drilling's last move, not at each
hole's bottom.

**Pecks out of the hole come back at rapid** where pecks are chosen by depth.
A peck that backs out of the hole to its R plane comes back down the hole
already drilled, to `PECK_GAP` (0.5 mm) above where it had got to, then
feeds on. Pecks asked by their depth alone have always come back down at
the drilling's feed, and still do, so no program held moves; chosen by
depth, in a metal, that fed return was minutes of air in a deep hole. They
come back at rapid, as a peck cycle (`G83`) does. In a trial job's 3.5 mm
pilot drilled 22 mm deep through a 20 mm plate at 96 mm/min, measured from its
program, the air fed down holes already drilled went from 85.5 mm (53 s) to
3.0 mm, the six 0.5 mm gaps; its feeds from 247.1 to 164.6 mm; its time at
the feeds asked from 81.4 to 30.8 s. One control's peck
cycle leaves 0.25 mm unless set; 0.5 mm, camcraft's gap since its first
pecks, is kept, a little more room for chips fallen back into the hole. A
hole of such pecks matches a `G83` as before, where cycles are on.

**What it changes.** No held program moves but the post crate's own
`masso-dwell` program, a `G82` posted with cycles turned on, whose `P0.5`
becomes `P500`, recorded anew: a Masso read `P0.5` as half a millisecond. Format 3's
defaults are recorded again for `peck_by_depth`, `break_through` and
`spot`, all left out by default. A new drilling breaks through, and in a
metal pecks by depth.

**Owner's to overrule**: the least speed and feed of any source; the band
read at its largest diameter; the lab's generic feeds left out; half the
spindle's torque; the thinnest chip as the floor; 3 and 5 diameters; one
diameter a peck; a 0.5 mm back-off; 1 mm past the point; the spot drills
chosen; Centroid's dwell in seconds, unconfirmed; 0.5 mm over the last
peck to come back down to.

## Left at 0.19.0, as built after 0.19.1

**A spot drill from a maker's file is a drill.** A tool library's `spot
drill` row comes in as a drill (`kind = "drill"`) with its tip angle as its
point, as the System library's spot drills are, so a drilling spots with it
as it is. It came in as a cone before, from before a drilling could spot, so
that it could chamfer; a chamfer is a chamfer mill's, which still comes in
as a cone.

**CC253 holds a drill to a drill's band.** Stage 3 left drills out, as a
drill's speed is not a milling cutter's; stage 7 gave each metal a drill's
band for HSS and carbide (`Metal::drill`), and CC253 now holds a drill, a
spot drill among them, to it: the same note, saying the band is a drill's.
A drill under 3 mm is held to the band given for 3 mm and up, as its preset
is worked out from it.

**A built-in post has a revision.** A program's fingerprint took a built-in
post by its name alone, so a build whose post wrote otherwise (0.19.0's
dwell; the inch profiles' feed words in 0.19.1) left an NC program posted by
the last build reading as current. Each built-in profile now says its
`revision`, raised whenever what it writes for the same path changes, and a
test of the post crate holds each to the SHA-256 of its golden file, failing
with "raise the revision" where the file moved and the revision did not. The
fingerprint takes the revision only above 1, so a setup posted before
revisions by a post still at 1 reads exactly as it did. The three inch
profiles start at 2, so a setup posted with one by 0.19.1 or a build before
it reads as out of date, as one posted before 0.19.1's feed words is; every
other starts at 1. 0.19.0's dwell came before, and is not told. A profile
file has none: its content is fingerprinted already.

**A posting removes its own programs it no longer writes** (decided with the
owner). After a tool or an order changes, a file for each tool's run of
operations is named anew (`top-02-T3.nc`), and the old one (`top-02-T2.nc`)
was left beside it, which on a machine taking one file a tool could be run
by mistake. Once every new file is in place, each folder written into is
looked through, and a file is removed only where it is not this posting's,
is named as the NC program names that setup's files (and as no other
entry's in the folder), and begins as a program camcraft wrote: its first
lines name it and camcraft in the post's comment style. Only the head is
read. A file named alike that does not begin so is left with a warning, and
a removal that fails is a warning, not a failure. The log and the command
line's report say what was removed.

**Which operation changed is told after the job is opened again** (left by
[0075](0075-nc-programs.md)). The setup's fingerprint says that something
changed, not what, and the app named the operation only by comparing with
the job as it was when posted in the same session. Now, when a setup is
posted, each operation written is fingerprinted by itself as well, the
operation and the tool it names as the setup's fingerprint takes it, and
recorded by name beside the setup's (`posted_operation`). Where the setup's
differs later, these tell which operations changed, were added, taken out or
put in another order, or that none did and something else changed (the
stock, a model, the machine). They are only for saying what changed: whether
the program is current is still the setup's fingerprint alone. The field is
optional, so the job format stays 3; a job posted before has none and says
only that the setup changed. The command line reports no standing, so it is
not told.

## What is not done

- Stage 8.
- **Drills**: no drill preset has been cut. The thinnest chip, which floors a
  drill's feed, is an end mill's. Drills under 3 mm take the 3 mm-and-up
  speed and a feed read along the sources' first two rows. A spot drill's
  preset is a drill's of its size, not the half one maker runs them at.
- No drilling slows its feed as the drill comes out of a hole through, as a
  tool maker advises for the burr.
- Pecks by depth are by a hole's depth to its bottom as drilled; a hole
  already piloted is pecked as if it were not.
- Centroid CNC12's dwell unit rests on one user's program; its manual was
  not found.
- No check holds an operation's feed and depth to the spindle or the bend
  as stage 3's notes read them: a preset worked out is, the operation's
  own values after it are not.
- A preset worked out is checked against one machine's chart and one
  first-hand cut; none has been cut. Its depth is of a full-width cut;
  adaptive's own width at that depth is decision 0064's.
- A plywood stock takes no *MDF / plywood* preset: a preset says one kind.
- A finishing pass on a held job: profile's and contour's are tested on
  shapes, and contour's was looked at once rendered, not cut.
- A profile with finishing passes on the line (`side = "on"`) has none: it
  has no wall to step in to.
- A job file of format 3 written by a build before this stage, whose
  profile or contour kept a `passes.finishing` from a strategy it was
  switched from, which was not read then, now cuts those passes. Format 3
  was first released with this stage, in 0.18.0, so such a file is the
  owner's own; none of the held jobs has one. A file of format 2 or 1 cuts as it did: the step to format 3
  takes the table out of a contour and a profile, where no released build
  read it.
- **Brass's HSS chips** rest on the guide's one row, given for carbide and
  HSS alike; **HSS in the alloy and tool steels** on the cobalt sheet
  alone; **aluminium's kc1** on one table; **every ramp** on one guide;
  **the coolant** for aluminium with HSS and for brass on one source each;
  **HSS coolant in steel** on none. A second source for each is wanted.
- **The thinnest chip** rests on micro-milling studies, not on a tool
  maker's figure.
- The mill's chart is not in the table: stage 4's presets are checked
  against it.
- Stainless, cast iron, copper, bronze, cast aluminium and titanium are
  recorded above where found and not offered.
