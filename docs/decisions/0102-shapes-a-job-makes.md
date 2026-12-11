# 0102 — Shapes a job makes: a cylinder, a tube, a cone, a sphere, a dome and a wedge

**Status:** decided, 2026-12-11. Built in the job file, the session, the
tree's Models menu and the model's panel. No program moves. ·
**Milestone:** unreleased

## Question

A job can make a box in place of a model file. A user who wants to cut a
round post, a ring, a cone, a ball or a ramp must draw one in a CAD program
first. Which other shapes should a job make, how are they written in the job
file, and where do they stand?

## What was known

- A box is written `box = [x, y, z]`, in millimetres, with no `path`. Its
  corner of least X, Y and Z is at the origin. Its sizes may be formulas, at
  `box.0` and so on. It is in saved jobs.
- A model's body carries, beside its triangles, the exact surface of each
  face and the exact curve of each edge, where the model came with them. A
  STEP file's importer fills them. Nothing about them is tied to STEP: a
  body takes its own mesh, its face numbers and the exact shapes.
- What reads the exact shapes, and what it does with a cone and a sphere:
  - slicing, the drop cutter and the simulator read only the triangles;
  - a setup's faces read a cone or a sphere as curved;
  - picking names every face;
  - the measures ([0100](0100-a-models-measures.md)) read a cylinder,
    cone, sphere or torus that faces in;
  - the Round operation cuts an upright exact cylinder. It refuses an exact
    cone as tapered and an exact sphere as not a round wall. A STEP file's
    cone and sphere are refused the same way, so no job read before changes.
- Overhangs seen from above: the drop cutter and the simulator work in
  heights from above, and level roughing keeps clear of the shadow of
  everything above each level. So a part that is wider higher up, such as a
  ball's lower half or an undercut in a STEP file, is not cut under.
- `ModelDef` refuses keys it does not know, so a shape's sizes cannot be
  laid flat among the model's own keys.

## The decision

- **Six shapes beside the box.** A cylinder (`diameter`, `height`); a tube
  (`outer`, `inner`, `height`); a cone (`bottom`, `top`, `height`, a top of
  0 making a point); a sphere (`diameter`); a dome, half a sphere on its flat
  side (`diameter`); a wedge (`length`, `width`, `height`), its top sloping
  from `height` at X 0 down to nothing at X `length`.
- **One `shape` key.** A model is written
  `shape = { kind = "cylinder", diameter = 40.0, height = 20.0 }`. Each kind
  has its own sizes and no others. Formulas set them at `shape.diameter`,
  `shape.height` and so on. One key keeps `ModelDef` to one new field and
  the job file to one new word. A key for each shape would need six fields
  and six more things to refuse in pairs.
- **`box` stays as it is.** It is a file key that reads well and is in saved
  jobs. Folding it under `shape` would cost a format step and buy the user
  nothing. A later step may fold it in. The app does not show the difference:
  the Models menu lists every shape together, Box first, and a model made as
  any of them shows its sizes the same way on its panel.
- **Where they stand.** A round shape stands on Z 0 with its axis on the Z
  axis, so a turn of the model keeps it in the middle. The wedge stands as
  the box does, its corner of least X, Y and Z at the origin, because it is a
  box cut on a slant.
- **Exact faces.** Each shape is built with its faces numbered and each
  face's exact surface: planes, cylinders, a cone, a sphere. Each edge is its
  exact line or circle. A round face is meshed to the job's tolerance as a
  STEP file's is: its points on the true surface, its triangles no more than
  the tolerance inside it, and four points of every ring on X and Y, so its
  size from above is exactly its own.
- **Checks on reading.** Every size is more than zero, but a cone's top may
  be 0. A tube's inner diameter is less than its outer. A model is a file, a
  box or a shape, only one of them, and a shape takes no `units` and no
  `body`. Each refusal names the model and says what is wrong in words.
- **A cone is no wider at its top than at its foot.** Nothing found reads an
  overhang wrongly. But a cone wider at the top is the same solid as a cone
  turned over with the model's `rotation`, so the job keeps one way to write
  it, and the refusal says how to get it.
- **Fixtures stay as they are.** A fixture is a box, a cylinder or a model
  file. A tube's hole does not change what a tool must keep clear of, and a
  wedge's slope needs a top that is not level, which a fixture does not
  have. A wedge fixture can be made as a model and named by the fixture.

## Considered and not done

- **Each shape a key of its own** (`cylinder = { ... }`). Six fields, and
  each would be refused beside every other.
- **The box under `shape` now.** A format step for every saved job, for
  nothing the user would see.
- **Shapes as triangles only.** The measures, the Round operation and the
  setup's faces read exact faces, so a made cylinder would be read less well
  than a drawn one.

## Consequences

- `Shape` in `camcraft_core::job`, `ModelDef::shape` and
  `ModelDef::is_made`. `camcraft_geom::shapes` builds the bodies, and
  `camcraft_session::model::shape_model` loads them.
- The app's Models + menu has *Add cylinder*, *Add tube*, *Add cone*, *Add
  sphere*, *Add dome* and *Add wedge* after *Add box*. A shape's panel shows
  its sizes as fields that take formulas.
- No job read before changes, and no program moves.
