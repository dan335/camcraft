# 0090 — A model may be one body of its file, and a face of it turned up

**Status:** decided, 2026-12-09: the owner asked for it to cut a real job, a
STEP file of six flat parts drawn together. No program held before it moves. ·
**Milestone:** 0.21.0

## Question

A thing designed in parts (a box, a cabinet, a jig) is often sent as one STEP
file holding each part as a body of its own, each where it stands in the
assembly. To cut it the parts must be laid flat, each with its largest face
up, often on one sheet. A model was the whole file: every part came in
standing where the assembly has it, and could be neither turned nor laid on
a sheet alone.

## The design chosen

- **A model may be one body of its file**: `body = n` in the job file, `n`
  counted from 1 in the file's order. That order is the order of the bodies'
  numbers in the file (its `#` entities), the order the reader gives them;
  a file written again by the same program keeps it. A body's name is not
  the key: a file need not name its bodies, two may share a name, and a name
  may be changed in the drawing without the part changing. The name is shown
  wherever the app lists parts, read from the file each time it is loaded.
- **Its points stay where the file puts them**, so a part's transform moves
  it as any model's does, and a part split off a whole keeps its place and
  every pick's point.
- **Its faces are numbered within it**, from 0, in the order the whole file
  numbers them. A pick on a part names a face of the part.
- **The whole file is read and checked, and the part is its piece of it.**
  The file's checks (decision 0001's, its face count, its hull, how far its
  vertices reach) are of what the file says of itself as a whole; there is
  nothing written in the file for one body. So the loader meshes the whole
  file once, checks it as before, and keeps the body's faces, its triangles
  and points and its edges' curves, numbered again from 0. A part is then
  exactly its piece of the whole, face for face, triangle for triangle,
  which a test holds on a public file of five bodies. It costs a whole file's
  meshing for each part loaded; a part meshed alone would be cheaper, but
  could not be checked.
- **A body the file does not have is a load error**, as a missing file is:
  "*file* holds 2 bodies, so it has no body 3". The brief asked for a check
  code; a check code is a finding of a run, and a model that cannot be loaded
  stops a job before any run, so it is one of the load errors, in the
  report's `error`, as every other is. `body` on a box or an STL, and
  `body = 0`, are refused when the job file is read.
- **The fingerprint covers it**: it is a setting of the model, and a job
  without it writes, and fingerprints, as before.
- **The bodies are listed without meshing**: each's name, face count and
  bounding box, from the kernel's topology and its tight bounds, so the app
  can ask about a file before loading it.

## In the app

- **Adding a STEP file of several bodies asks**: one model, a model for each
  part, or cancel; one question for each such file, in turn, since files
  chosen together may want different answers. A file of one body asks
  nothing. Parts are named by their body's name where it has one that is
  free, else by the file's name and the body's number.
- **Split into its parts** makes a whole-file model its parts wherever the
  job names it, as one edit: in every setup's models and every stock's, a
  sheet giving each part the whole's copies and grain. **A pick is carried
  only where it goes exactly to one face of one part**: a face pick (an
  operation's faces, a surface group's faces) goes to the part whose range
  of faces holds it, as the same face counted within the part, its point
  unchanged. Anything that cannot be carried so refuses the split, with the
  reason, and nothing changes: an edge pick (an edge between two parts'
  faces has no one part, and the edges are numbered across the whole file),
  a work zero picked on the model, the model used as a fixture, and a face
  pick that no part holds. A pick never ends up naming another face.
- **Face up… and Face down…** wait for a click on a flat face of the model
  and set its rotation so that face's outward normal points up, or down.
  The normal is the face's exact plane in a STEP file and the clicked
  triangle's in an STL; a curved STEP face has no one normal and is refused.
  The rotation is about X and then Y only, never Z, each angle a whole
  degree where it is within 1e-9 of one, so a face square to the file's axes
  gives 0, 90, 180 or -90. The model is then moved so the middle of its box
  keeps its X and Y and its lowest point keeps its height: it turns where it
  stands rather than about the file's origin, which may be far off. On a
  sheet it has no position, and only the rotation is set. A formula in what
  it sets is replaced, as typing a number would replace it.

## Not done

- A part's name from the file is not kept in the job: the job keys it by
  number, and a file whose bodies are reordered moves its parts. The load
  note says which body, by number and name, so a change shows.
- Edge picks are not carried by a split.
- Picking which body to add from a list, rather than all or one, is not
  offered: the parts not wanted are removed after.
