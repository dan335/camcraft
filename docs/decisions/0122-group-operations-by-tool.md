# 0122 — Group operations by tool

**Status:** approved by the owner as piece 6 of the shop-floor plan,
2026-12-20; built on branch `group-by-tool`. No program changes where it
is off. · **Milestone:** unreleased

## Question

A setup's operations are cut in the order they are listed. Listed as they
were thought of, a tool can come back: a pocket with the 6 mm end mill, the
holes with a drill, another pocket with the 6 mm end mill, and the tool is
changed three times where once would do. Each change is a stop, and on a
machine without a tool changer a touch-off by hand. Should camcraft cut a
setup's operations tool by tool where the order does not matter, and how
does it know where it does not?

## What depends on what

One operation depends on another, and must stay after it, where:

- it reads the stock the other leaves. Rest machining (pocket clearing,
  adaptive clearing with rest machining on) plans from the stock the
  operations before it left (`Uses::rest`). A finish plans from the part
  alone, but it is meant to take only what is left after the roughing
  before it, and run first it would take the roughing's load; so a finish
  depends on a roughing too wherever they cut the same ground;
- either frees what the other still cuts: a cut-out or a clearing to the
  bottom of the stock frees a part, and nothing that cuts the part may move
  after it;
- its order is fixed for some other reason, which camcraft cannot see from
  the job: drilling into a pocket floor or clearing over drilled holes, for
  the burr or the drill's walk.

The last cannot be read from the operations' kinds: a drilling far from a
pocket does not depend on it, one in its floor does. What all three share
is that the two operations cut in the same place. Two that never cut in the
same place, seen from above, cannot meet each other's cuts, so either
order leaves the same stock, neither frees the other's part, and neither
takes the other's load.

## Decision

1. **The setup's setting.** `group_by_tool` on a setup, off by default; in
   the app, *Group by tool* in the setup's panel. It is the setup's
   because the order is: operations never move across setups, and each
   setup is a program of its own. A job-wide switch would turn it on for
   setups the user has ordered by hand; one per operation (a "fixed"
   flag) would be a control the plan did not ask for, and with the rule
   below nothing needs one.
2. **Where each operation cuts.** Before any operation is cut, every one
   whose passes are worked out from the part alone is worked out (it would
   be anyway, at once with the others), and where its tool goes below the
   top of the stock as it stands is marked on a grid over the stock seen
   from above: the cells its passes cross, grown by the tool's radius and
   as much again and a millimetre for the leads, ramps, helixes and links
   linking adds as it is cut, and every place they close round, as a part
   cut free is (`run::by_tool`). The grid is about 400 cells along the
   stock's longer side and never finer than 0.5 mm; a coarser cell only
   marks more. An operation kept from an earlier run is marked from its
   moves as made.
3. **Dependent unless proven apart.** Two operations depend on each other
   where their marks meet. One that reads the stock the others leave
   cannot be marked before it is cut, nor one whose passes could not be
   worked out: each depends on every operation that cuts. One that cuts
   nothing, turned off or left out of the run, depends on nothing. One
   tool's operations always keep their order between them.
4. **The order.** Taken in turn: the first listed that may come next of
   the tool in the spindle; where none may, the first listed that may come
   next of any (a stable list schedule, which never puts an operation
   before one it depends on). It is taken only where it changes tools
   fewer times than the order listed; otherwise the setup is cut as listed
   and nothing is said. Grouping an order already grouped gives it back.
5. **The run says so.** Where the order moved anything, the run's note
   CC262 names each operation cut before one listed before it, with the
   one it now comes after, and how many fewer tool changes there are; its
   detail gives the whole order. The run's log says the order too.
6. **Everything downstream is in the order cut.** The run cuts the
   operations in that order, and its result says the order
   (`SetupResult::order`, each by its place as listed); its operations,
   keyframes and what stood are in the order cut. Whatever reads the run
   with the setup reads the setup in that order
   (`SetupResult::cut_setup`, `as_cut`): the checks, the report, the
   programs, the Program tab and the picture. Progress and stopping are
   told by each operation's place as listed, so the tree's marks are on the
   right rows.
7. **The tree lists the order cut.** With the setting on and a run for the
   operations as they are, the tree lists them in the order they are cut,
   numbered so. A row is still the operation it names: selecting it,
   editing it, and dragging it change the order they are listed in, which
   each tool's operations keep and which the next run groups again. Until
   the setup is generated, or with an operation added or taken away since,
   it lists them as listed. Showing the order listed in the tree and the
   order cut elsewhere was considered: the tree is where the order is read,
   and the owner asked for it there.
8. **No keeping between runs while grouped.** The app keeps an earlier
   run's operations where nothing they read has changed. A grouped run's
   order came from every operation's passes, so a change anywhere runs the
   whole setup again; its passes are not kept for the next run either.
9. **No new job format.** The key is added with a default that cuts as
   files did without it; the defaults of format 6 are recorded again.

## Considered

- **By kind, without looking where they cut.** Let a clearing move up past
  a finish of another tool, and nothing else. It needs no planning first,
  and the tree could show the order before a run. But most clearings go to
  the model's bottom and may free a part, which by kind alone is any of
  them; so nothing would move on most jobs, and two pockets far apart could
  never group.
- **Compare the stock after.** Run the order listed and the order grouped
  and keep the grouped one where they leave the same stock. It proves the
  stock alike, but not that no part was freed early or a finish took a
  roughing's load, and it runs the setup twice.
- **Rewrite the list.** Sort the stored operations when the setting is
  turned on. The order the user gave would be lost, and the order depends
  on where operations cut, which changes when a model moves.

## Programs

Off, nothing changes: no key is written, no operation is worked out
earlier, and every held program's hash is as it was, on Windows and on
Linux. On, a program changes where the order moves: the operations in their
new order, each linked over the stock as it stands when it is cut. The
tests hold that the stock left is the same as the order listed leaves
(`camcraft-session` `by_tool::tests`).

## Where it is

`camcraft-core`: `Setup::group_by_tool`, `Setup::in_order`
(`job/setup.rs`); `run::by_tool` (the marks, `tool_by_tool`, `moved_up`);
`run_prepared_from` cuts in the order; `SetupResult::order`, `cut_setup`,
`as_cut`, `place_of`, `listed_at`. `camcraft-session`: `by_tool` (CC262),
`run_setup_from` and `read_off` read the result in the order cut; the
programs, the listing, the report; `SetupStore::keep`; the stage keys.
`camcraft-gui`: *Group by tool* in the setup's panel, the tree's order
(`Document::cut_order`), the operations' marks and times, the view and the
dock. `camcraft-cli`: `camcraft picture`.

## Revisit

When a user's job groups where it should not, or does not where it should;
when the check before posting (`expected_in_the_way`, which has no run)
should name per-tool files in the order cut; if the app should keep
operations between runs of a grouped setup.
