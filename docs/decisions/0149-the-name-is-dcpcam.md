# 0149 — The name is dcpcam

2027-01-02. The owner renamed the program from camcraft to dcpcam: another CAM
program has the name camcraft too, and the two could be taken for each other.

## Decided

- **Everything is dcpcam**: the app, the command line, the crates, the
  variables (`DCPCAM_TOOL_LIBRARY`, `DCPCAM_MACHINE_LIBRARY`), a job's
  extension and the line in a program's head that names the build.
- **What camcraft made is still read.** It is on people's disks and cannot be
  renamed for them:
  - a `.camcraft` job opens, and is saved where it is under its own name; *Save
    As* offers `.dcpcam`;
  - a program whose head names camcraft is dcpcam's own, so posting a job again
    writes over it without asking;
  - the libraries, the themes and what the app remembers are copied from
    camcraft's folder the first time the app starts
    (`dcpcam_session::library::renamed`). Copied and not moved: a version of
    camcraft still in use keeps its own;
  - a shared folder's `camcraft` folder is the one used, where there is none
    called `dcpcam`.
  - a program posted by camcraft still reads as up to date: what its job's
    fingerprint is taken under keeps the old name.
- **Nothing else answers to the old name.** No variable, crate or command has
  two names.
- **What was written under the old name keeps it**: the notes of the releases up
  to 0.29.0, and the tests' files saved by those versions.

## What it changes in a program

One line, the comment naming the build. Every held program's hash is recorded
anew for it, and no other line differs.
