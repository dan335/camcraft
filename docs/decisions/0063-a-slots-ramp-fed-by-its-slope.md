# 0063 — A slot's ramp fed by its slope, steep through the air

**Status:** decided, 2026-11-27: the owner chose it over never feeding a slot
above the ramp feed, and over the cutting feed for the lap at the level alone
(it changes the feed of posted programs) · **Milestone:** 0.14.0

## Question

On a user's bowl, roughed by adaptive clearing with slot clearing
([decision 0052](0052-open-an-area-along-its-middle.md)), 67% of the time fed
is at the plunge feed. The job asks a cutting feed three times its plunge
feed and has its ramp feed follow the plunge feed. Most of that time is the
slots down the areas' middles, going down a little a lap, each lap a long way
round. Why so slow, and should it be?

## What was found

Every slot ramp of the posted program was read back, each move's slope, feed
and height over the material, on the bowl and on the held slotted job
(`fixtures/jobs/slotted.camcraft`).

- **What decides the slope.** A slot goes down no more a lap, or a way along,
  than the slot's stepdown: the job's ramp stepdown where it gives one, a
  third of the tool's diameter where not (`Operation::slot_ramp_stepdown`,
  decision 0052), so that a full-width cut is never deeper than that. Its
  slope is the ramp angle, or that stepdown over a lap's length, whichever is
  shallower. Round a channel, under 0.3° on the bowl, 0.5° to 0.7° on the
  slotted job.
- **What decides the feed.** All of it, the ramp and the lap at the level that
  ends it, at the ramp feed (`linking.ramp_feed`, or 60% of the cutting feed),
  whatever its slope, as decision 0052 said. On the bowl the ramp feed is the
  plunge feed, by the job's own expression.
- **And the air.** A slot starts the safe distance over the material the
  level stands under, the level above, cut flat, and spread the whole drop,
  air and material, evenly over its laps: on the bowl a quarter of every
  slot's descent, on the slotted job between a quarter and a half, is
  through the air at its shallow slope.

On the bowl, 16 slot ramps: 8 round its channel, under 0.3° and 4 laps each;
7 in its pocket at 2° to 2.4°; 1 straight down. Of the time fed, the slots
going down are 54%, their laps at the level 13%, and of the slots' own time,
a fifth is through the air. On the slotted job, its 4 slots are 63% of its
time fed.

## What a plunge feed is for, and a ramp's

- **The plunge feed** is for the tool's end cutting: going straight down, the
  end teeth cut, the middle of the end barely, and the chips have nowhere to go
  but up the flutes. Tool makers' published guidance is to avoid going
  straight in where a ramp or helix can be used, and to slow the feed where
  the tool does.
- **A ramp** goes in at an angle so that the end takes only a little depth a
  revolution and the side does most of the cutting; the steeper, the more it
  is a plunge. Published starting angles are a few degrees. Reasoned from its
  slope, a ramp's descent is its feed times the sine of its angle: at 0.3° a
  feed goes down at half a percent of itself, a small part of any plunge feed.
- **A full-width slot** has no chip thinning: each tooth's chip is the whole
  feed per tooth, where a pass at a load less than half the tool takes less.
  Its edge is in the cut half way round, where a pass's is less; its depth a
  lap is the slot's stepdown, where a pass's is the level's whole depth.

## What the slot asks of the tool

At the cutting feed, beside a pass of the same operation at its load:

| | slotted job (6 mm tool, 1.2 mm load, 5 mm levels, 2 mm a lap) | the bowl |
|---|---:|---:|
| chip, against the feed per tooth | the whole of it, where a pass's is 80% | the whole of it, where a pass's is 98% |
| material a minute, against a pass's | 200% | 85% |
| edge in the cut, its arc times its depth, against a pass's | 136% | 78% |

The chip is never more than the feed per tooth the job asks: the most each
tooth takes is what the feed already means. Beside the passes, the slot is a
lighter cut on the bowl and a heavier one on the slotted job: which it is
depends on the load and the level's depth, and on nothing the slot decides.
The bowl's chip reading puts its whole roughing below the window for its bit
in hardwood, rubbing rather than cutting (CC238); at the plunge feed the
slot's chip was a third of the passes'.

## Decision

- **A. A slot's moves are fed by their slope**: the cutting feed, as the
  tool's side cuts them, but no faster than takes the tool down at the plunge
  feed, as its end cuts as it goes down (`slot_feed`). A shallow ramp and the
  lap at the level go at the cutting feed; a steep one, where the plunge feed
  over the sine of its angle is less than the cutting feed, goes down at the
  plunge feed. No new setting.
- **Whether the full-width cut needs a slower feed for its own sake** is
  argued apart from that, and left open: its chip is the feed per tooth the
  job asks, its depth is held to the slot's stepdown, and whether its longer
  edge in the cut asks for less depends on the job (the table above). Nothing
  here measures force or the tool's deflection; cutting it is what would say.
- **B. The most a lap goes down is for the material.** The slot comes down
  through the air above the material the level stands under as steeply as
  the ramp angle allows, and from the material's top at its own slope, as
  many laps as the material needs, each no deeper than the slot's stepdown.
  It stays as safe as before where the real stock is a little higher than the
  job's: through the air it goes no steeper than the ramp angle every helix
  and ramp goes down at, and the material's top it changes slope at is the
  same height the safe distance was measured from before, the level above,
  cut flat, or the stock's top.
- Helixes, and ramps into areas without slot clearing, keep the ramp feed:
  they go down at the ramp angle, where the tool's end does cut, and are out
  of this change; whether they too should be fed by their slope is the
  owner's to say.

## The cautious alternative

Keep the ramp feed as the most a slot is fed: the feed by slope, but never
more than the ramp feed. On a job whose ramp feed is its plunge feed, as the
bowl's, only B changes anything, about 13% of the slots' time. A middle way:
the cutting feed only for the lap at the level, which goes down not at all.

## Measured

Programs read back and timed at their feeds; each run's chip reading
(`camcraft job --chips`); the bowl's roughing also cut in a height map of
0.2 mm cells by a simulator written apart from camcraft.

| | slotted, before | slotted, after | bowl, after against before |
|---|---:|---:|---:|
| fed, time at the feeds | 4.1 min | 2.9 min | −49% |
| of it at the plunge feed | 0% | 0% | 67% to 0% |
| slots going down, time | 2.1 min | 1.0 min | −74% |
| slots at the level, time | 0.5 min | 0.3 min | −66% |
| slots through the air, time | 0.6 min | 0.2 min | −93% |
| laps round a channel | 4 | 3 | 4 to 3 |
| time in material (chips) | (no flutes given) | | −43% |
| CC246, time at the ramp or plunge feed | 57%, noted | not noted | 63% noted, then not |
| CC238, chip of the longest slow move | | | three times as thick |
| CC239, full-width cuts deeper than half the bit | 3 | 3 | the same |
| removed | 22,323 mm³ | 22,323 mm³ | the same |
| CC206, columns left over 1 mm | 22,031 | 22,031 | the same |

CC206 has read leftover across beside a steep wall since 2026-12-03
([decision 0045](0045-a-gouge-check-on-the-part-itself.md#leftover-read-across-too-2026-12-03));
its counts here are as measured then, by the rule before.

The bowl's simulated stock after the roughing is the same height in every
cell, before and after, with no gouge and no rapid into material. The air the
program still feeds through is the linker's straight 2 mm down to where the
ramp starts, and the ramp's own safe distance at the ramp angle.

## Consequences

- A job with slot clearing is fed much faster in its slots, at its cutting
  feed where it went at its ramp feed: a change to what a posted program asks
  of a real machine, which the owner approved before it landed.
- The held slotted job's roughing moves, on Windows and on Linux; no other
  held program does.
- The slot's stepdown is now all that stands between the slot and a heavier
  cut; a slower feed for it, if one turns out to be needed in use, is a
  separate question.

## Amended 2026-11-27: a lap along a slot that does not close

A slot whose middle line does not close is ramped there and back along it,
and its slope was held to the slot's stepdown over one way along, as if a way
along were a lap. It is not: the tool comes back over a place on the line only
after it has gone on to the end and back. On a way along, the fresh material
under the tool at a distance u from where it set out is what it has gone down
over the 2u since it last passed there: nothing where it sets out, two ways'
drop where it comes to the end and turns, one way's at the middle. So at each
end the tool met twice the slot's stepdown across its whole width, the layer
the stepdown is there to bound; and, since this decision, at the cutting feed.

- **A lap is how far the tool goes before it is back over the same place**:
  once round a slot that closes, there and back along one that does not. The
  slot's stepdown, and a ramp's, is the most a lap goes down, so the deepest
  the tool meets anywhere along the way, ends included, is no more than it.
  Along a line the slope is held to the stepdown over twice the line's
  length. Away from the ends the tool then meets less than the stepdown, half
  of it at the middle: the ends set the slope, as the deepest layer must.
- **A helix and a ramp round a ring were right**: each comes back over the
  same place once a turn or a lap, so a turn's or a lap's descent is the
  deepest layer. A ramp back and forth into an area without slot clearing is
  the same back and forth as an open slot and is held the same way; it goes
  down by the ramp stepdown, the tool's diameter unless the job says, over a
  way at least the largest helix round, so its slope is the ramp angle in
  every job held here and it does not change.

On a made-up open slot 45 mm long, 2 mm a lap, the deepest layer was 3.28 mm
and is 1.90. On a user's bowl, four of its seven open slots met 1.15 to 1.44
times the stepdown, two about it and one less (the eight closed ones round
its channel 0.94); now none meets more than 0.99 of it, and the roughing's
time at its feeds is 0.5% longer. Its simulated stock after the roughing is
the same in every cell, with no gouge. The held slotted job's two
open slots are short enough that the ramp angle holds them, at half the
stepdown; no held program moves.
