//! What STEP import makes of folders of files, written down, so that two pins
//! of the kernel can be laid side by side. Run by hand, by
//! `scripts/kernel-compare.sh`, when the pin moves (decision 0118).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

use camcraft_geom::topology::{Face, FaceKind};

use super::*;

/// What the jobs mesh at (a machining tolerance of 0.05), what the fixtures'
/// tests mesh at, and a fine one.
const TOLERANCES: [f64; 3] = [0.0125, 0.01, 0.0025];

/// FNV-1a over the bits, which is enough to say two meshes differ.
struct Bits(u64);

impl Bits {
    fn take(&mut self, x: u64) {
        for b in x.to_le_bytes() {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// The mesh of `body`, to the bit: its points, triangles and their faces.
fn bits(body: &Body) -> u64 {
    let mut h = Bits(0xcbf2_9ce4_8422_2325);
    for v in body.mesh().vertices() {
        for x in v.to_array() {
            h.take(x.to_bits());
        }
    }
    for t in body.mesh().triangles() {
        for &i in t {
            h.take(u64::from(i));
        }
    }
    for &f in body.topology().triangle_faces() {
        h.take(u64::from(f));
    }
    h.0
}

fn p(v: DVec3) -> String {
    format!("{:.9},{:.9},{:.9}", v.x, v.y, v.z)
}

/// What is written of face `i`, whose box is `bounds`: its number, then the
/// fields [`SIZE`] and the rest name.
fn face_line(key: &str, i: usize, f: &Face, [lo, hi]: [DVec3; 2]) -> String {
    format!(
        "face\t{key}\t{i}\t{:.9}\t{},{}\t{}\t{:?}\t{:?}\n",
        f.area,
        p(lo),
        p(hi),
        f.triangles.len(),
        f.kind,
        f.surface
    )
}

/// The furthest any face stands off its surface and the furthest any strays
/// from its edges, with the face of each, of the meshes camcraft keeps
/// (`kept`) or of the kernel's own.
fn figures(text: &str, tolerance: f64, kept: bool) -> Result<[(f64, usize); 2], String> {
    let read = solid::read(text)?;
    let mut worst = [(0.0_f64, 0_usize); 2];
    let mut done = vec![false; read.solids.len()];
    for piece in &read.bodies {
        if std::mem::replace(&mut done[piece.solid], true) {
            continue;
        }
        let solid = &read.solids[piece.solid];
        let first = piece.faces.start;
        let m = if kept {
            measured(solid, tolerance, first).map_err(|e| e.to_string())?
        } else {
            solid::mesh(solid, tolerance * CHORD_PER_TOLERANCE, tolerance, first)?
        };
        // A plane's points are put onto it once measured, so a plane is
        // measured as the kernel gave it.
        let raw = solid::mesh(solid, tolerance * CHORD_PER_TOLERANCE, tolerance, first)?;
        let each: Vec<Result<[f64; 2], String>> = solid
            .brep
            .faces
            .par_iter()
            .zip(&m.faces)
            .zip(&raw.faces)
            .map(|((face, mesh), raw)| {
                let off = if let Some((o, n)) = solid::plane(&face.surface) {
                    raw.positions
                        .iter()
                        .map(|&q| (q - o).dot(n).abs())
                        .fold(0.0, f64::max)
                } else {
                    let own = match (&face.surface, &face.nurbs) {
                        (
                            Surface::BallPatch { .. }
                            | Surface::Blend { .. }
                            | Surface::Sweep { .. },
                            Some(n),
                        ) => n,
                        (s, _) => s,
                    };
                    stand_off(&OnSurface::new(own)?, mesh, tolerance, Measure::Triangles)?
                };
                let mut lines = Vec::new();
                let mut seams = Vec::new();
                for (e, seam) in solid::edges_of(face) {
                    lines.push(m.edges[e].as_deref().ok_or("an edge does not draw")?);
                    seams.push(seam);
                }
                Ok([off, edge_deviation(mesh, &lines, &seams, tolerance)?])
            })
            .collect();
        for (f, got) in each.into_iter().enumerate() {
            let got = got.map_err(|e| format!("face {}: {e}", first + f))?;
            for (w, d) in worst.iter_mut().zip(got) {
                if d > w.0 {
                    *w = (d, first + f);
                }
            }
        }
    }
    Ok(worst)
}

/// What the kernel says of its own plan: faces unmeshed, lenient and over the
/// chord.
fn said(text: &str, tolerance: f64) -> Result<String, String> {
    let read = solid::read(text)?;
    let mut out = String::new();
    for (s, solid) in read.solids.iter().enumerate() {
        let size = solid::bounds(solid, glam::DAffine3::IDENTITY)
            .map(|(a, b)| a.distance(b))
            .unwrap_or(1.0);
        let chord = tolerance * CHORD_PER_TOLERANCE;
        let (_, stats) = solidcore_tess::plan(
            &solid.brep,
            &solidcore_tess::MeshTolerance::chord(chord),
            size,
        )
        .map_err(|e| e.to_string())?;
        for r in &stats.unmeshed {
            let _ = write!(out, "solid {s} face {} unmeshed: {}; ", r.face, r.reason);
        }
        for r in &stats.lenient {
            let _ = write!(out, "solid {s} face {} lenient: {}; ", r.face, r.reason);
        }
        for o in &stats.over_tolerance {
            let _ = write!(
                out,
                "solid {s} face {} over: {:.6} caps {:?}; ",
                o.face, o.sag, o.caps
            );
        }
    }
    Ok(out.replace(['\n', '\t'], " "))
}

/// What import makes of every STEP file in the folders `CAMCRAFT_PIN_FILES`
/// names, parted by `;`, a name once, into the file `CAMCRAFT_PIN_OUT`: one
/// line a fact, its kind, file and tolerance first, parted by tabs.
#[test]
#[ignore = "a measurement, run by hand: scripts/kernel-compare.sh"]
fn import_written_down() {
    let folders = std::env::var("CAMCRAFT_PIN_FILES").unwrap();
    // By name: a file in two of the folders is read from the first.
    let mut files: BTreeMap<String, PathBuf> = BTreeMap::new();
    for file in folders
        .split(';')
        .flat_map(|d| std::fs::read_dir(d).unwrap())
        .map(|e| e.unwrap().path())
    {
        if file
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("step"))
        {
            let name = file.file_name().unwrap().to_string_lossy().to_string();
            files.entry(name).or_insert(file);
        }
    }
    let mut out = String::new();
    for (name, file) in &files {
        let bytes = std::fs::read(file).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        for tolerance in TOLERANCES {
            let key = format!("{name}\t{tolerance}");
            // The best of three, on a PC with other work on it.
            let mut best = f64::INFINITY;
            let mut last = None;
            for _ in 0..3 {
                let from = Instant::now();
                last = Some(read_step(name, &bytes, tolerance));
                best = best.min(from.elapsed().as_secs_f64());
            }
            let _ = writeln!(out, "seconds\t{key}\t{best:.3}");
            let _ = writeln!(
                out,
                "said\t{key}\t{}",
                said(&text, tolerance).unwrap_or_else(|e| format!("error: {e}"))
            );
            for (what, kept) in [("kept", true), ("kernel", false)] {
                let line = match figures(&text, tolerance, kept) {
                    Ok([(off, f), (edge, g)]) => format!("{off:.3e}\t{f}\t{edge:.3e}\t{g}"),
                    Err(e) => format!("error: {e}"),
                };
                let _ = writeln!(out, "{what}\t{key}\t{line}");
            }
            let (body, report) = match last.unwrap() {
                Ok(read) => read,
                Err(e) => {
                    let _ = writeln!(out, "refused\t{key}\t{}", e.to_string().replace('\n', " "));
                    continue;
                }
            };
            let t = body.topology();
            let _ = writeln!(
                out,
                "read\t{key}\t{}\t{}\t{}\t{}\t{:?}\t{:016x}",
                report.faces,
                report.triangles,
                report.degenerate,
                t.edges().len(),
                report.check,
                bits(&body)
            );
            for (b, piece) in report.bodies.iter().enumerate() {
                let _ = writeln!(out, "body\t{key}\t{b}\t{:?}\t{}", piece.name, piece.faces);
            }
            for (i, f) in t.faces().iter().enumerate() {
                let b = f.bounds.unwrap();
                out.push_str(&face_line(&key, i, f, [b.min, b.max]));
            }
            for (i, e) in t.edges().iter().enumerate() {
                let (lo, hi) = e
                    .points
                    .iter()
                    .map(|&v| body.mesh().vertices()[v as usize])
                    .fold(
                        (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
                        |(lo, hi), q| (lo.min(q), hi.max(q)),
                    );
                let _ = writeln!(
                    out,
                    "edge\t{key}\t{i}\t{:.9}\t{},{}\t{:?}\t{}\t{:?}",
                    e.length,
                    p(lo),
                    p(hi),
                    e.faces,
                    e.closed,
                    e.curves
                );
            }
        }
    }
    std::fs::write(std::env::var("CAMCRAFT_PIN_OUT").unwrap(), out).unwrap();
}

/// The lines of a file [`import_written_down`] wrote, by kind, file and
/// tolerance, in order.
type Facts = BTreeMap<(String, String, String), Vec<Vec<String>>>;

fn facts_of(text: &str) -> Facts {
    let mut out = Facts::new();
    for line in text.lines() {
        let mut fields = line.split('\t').map(str::to_string);
        let mut next = || fields.next().unwrap();
        let (kind, file, tolerance) = (next(), next(), next());
        out.entry((file, tolerance, kind))
            .or_default()
            .push(fields.collect());
    }
    out
}

/// The numbers in `text`, and `text` without them, so that two shapes can be
/// told to be of one kind and laid number against number.
fn numbers(text: &str) -> (String, Vec<f64>) {
    let mut words = String::new();
    let mut found = Vec::new();
    for part in text.split_inclusive([' ', ',', '(', ')', '[', ']', '{', '}']) {
        let bare = part.trim_end_matches([' ', ',', '(', ')', '[', ']', '{', '}']);
        match bare.parse::<f64>() {
            Ok(x) => found.push(x),
            Err(_) => words.push_str(bare),
        }
        words.push_str(&part[bare.len()..]);
    }
    (words, found)
}

/// The most any number of `a` and `b` differ by, or `None` where they are not
/// numbers of the same thing.
fn apart(a: &str, b: &str) -> Option<f64> {
    let ((wa, a), (wb, b)) = (numbers(a), numbers(b));
    (wa == wb && a.len() == b.len()).then(|| {
        a.iter()
            .zip(&b)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f64::max)
    })
}

/// A face's or edge's fields, as [`import_written_down`] writes them after its
/// number: its size, its box, and what is its own (a face's triangles, kind and
/// exact surface; an edge's faces, whether it closes and its exact curves).
const SIZE: usize = 0;
const BOX: usize = 1;
const FACES: usize = 2;
const EXACT: usize = 4;

/// How the old import's face or edge and the new one's differ, if they are not
/// plainly the same one: `kinds` are the fields that must be of one kind.
fn moved(old: &[String], new: &[String], kinds: &[usize], tolerance: f64) -> Option<String> {
    let (a, b): (f64, f64) = (old[SIZE].parse().unwrap(), new[SIZE].parse().unwrap());
    if (a - b).abs() > 0.01 * a.max(b) && (a - b).abs() > tolerance {
        return Some(format!("its size was {a:.4} and is {b:.4}"));
    }
    for &k in kinds {
        if numbers(&old[k]).0 != numbers(&new[k]).0 {
            return Some(format!("{} became {}", old[k], new[k]));
        }
    }
    // Both lie within the tolerance of the same shape, on either side of it.
    let by = apart(&old[BOX], &new[BOX]).unwrap_or(f64::INFINITY);
    (by > 2.0 * tolerance).then(|| format!("its box is {by:.4} mm apart"))
}

/// The faces or edges among `lines`, in the order of their numbers, each
/// without its number.
fn numbered(lines: Vec<Vec<String>>) -> Vec<Vec<String>> {
    lines
        .into_iter()
        .enumerate()
        .map(|(i, mut fields)| {
            assert_eq!(fields.remove(0), i.to_string());
            fields
        })
        .collect()
}

/// Two files [`import_written_down`] wrote (`CAMCRAFT_PIN_OLD`,
/// `CAMCRAFT_PIN_NEW`) laid side by side ([`compared`]), into
/// `CAMCRAFT_PIN_TABLE`.
#[test]
#[ignore = "a measurement, run by hand: scripts/kernel-compare.sh"]
fn imports_compared() {
    let named = |name: &str| std::env::var(name).unwrap();
    let read = |name: &str| facts_of(&std::fs::read_to_string(named(name)).unwrap());
    let (old, new) = (read("CAMCRAFT_PIN_OLD"), read("CAMCRAFT_PIN_NEW"));
    std::fs::write(named("CAMCRAFT_PIN_TABLE"), compared(&old, &new)).unwrap();
}

/// Two imports of the same files as a table, a row a file and tolerance, then
/// a line for every face and edge whose number, kind, size or box moved, or
/// whose exact shape did, and for what was refused or said otherwise.
fn compared(old: &Facts, new: &Facts) -> String {
    let mut table = String::from(
        "| file | mm | faces | triangles | off surface, mm | off edges, mm | read, s \
         | mesh | faces moved | alike | edges | edges moved |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    let mut notes = String::new();
    let keys: std::collections::BTreeSet<(String, String)> = old
        .keys()
        .chain(new.keys())
        .map(|(file, tolerance, _)| (file.clone(), tolerance.clone()))
        .collect();
    for (file, tolerance) in keys {
        let of = |facts: &Facts, kind: &str| -> Vec<Vec<String>> {
            facts
                .get(&(file.clone(), tolerance.clone(), kind.to_string()))
                .cloned()
                .unwrap_or_default()
        };
        let at = |facts: &Facts, kind: &str, i: usize| -> String {
            of(facts, kind)
                .first()
                .and_then(|l| l.get(i).cloned())
                .unwrap_or_else(|| "-".into())
        };
        let both = |kind: &str, i: usize| {
            // Why a face could not be measured is with the refusals, below.
            let figure = |facts| {
                let x = at(facts, kind, i);
                if x.starts_with("error") {
                    "-".into()
                } else {
                    x
                }
            };
            let (a, b): (String, String) = (figure(old), figure(new));
            if a == b { a } else { format!("{a} -> {b}") }
        };
        let limit: f64 = tolerance.parse().unwrap();
        let mut count = [String::from("-"), String::from("-")];
        let mut alike = 0;
        for (slot, kind, kinds) in [(0, "face", &[3, EXACT][..]), (1, "edge", &[3][..])] {
            let (a, b) = (numbered(of(old, kind)), numbered(of(new, kind)));
            if a.is_empty() || b.is_empty() {
                continue;
            }
            let boxes: Vec<Vec<f64>> = b.iter().map(|z| numbers(&z[BOX]).1).collect();
            let mut n = a.len().abs_diff(b.len());
            for (i, (x, y)) in a.iter().zip(&b).enumerate() {
                // An edge must run along the same faces, by number.
                let why = if kind == "edge" && x[FACES] != y[FACES] {
                    Some(format!(
                        "ran along faces {} and runs along {}",
                        x[FACES], y[FACES]
                    ))
                } else {
                    moved(x, y, kinds, limit)
                };
                if let Some(why) = why {
                    n += 1;
                    let _ = writeln!(notes, "{file} at {tolerance}: {kind} {i}: {why}");
                }
                // The exact shape the kernel gives it.
                if let Some(d) = apart(&x[EXACT], &y[EXACT])
                    && d > 1e-6
                {
                    let _ = writeln!(
                        notes,
                        "{file} at {tolerance}: {kind} {i}: its exact shape's numbers are \
                         {d:.3e} apart: {} became {}",
                        x[EXACT], y[EXACT]
                    );
                }
                // A face another number would fit as well: its place in the
                // list is not proved by its own figures. By the boxes first,
                // read once, as every face is laid against every other.
                if kind == "face" {
                    let here = numbers(&x[BOX]).1;
                    alike +=
                        usize::from(b.iter().zip(&boxes).enumerate().any(|(j, (z, there))| {
                            j != i
                                && here
                                    .iter()
                                    .zip(there)
                                    .all(|(p, q)| (p - q).abs() <= 2.0 * limit)
                                && moved(x, z, kinds, limit).is_none()
                        }));
                }
            }
            count[slot] = n.to_string();
        }
        let mesh = match (at(old, "read", 5), at(new, "read", 5)) {
            (a, b) if a == "-" || b == "-" => {
                let say = |x: &str| if x == "-" { "refused" } else { "reads" };
                format!("{} -> {}", say(&a), say(&b))
            }
            (a, b) if a == b => "same to the bit".into(),
            _ => "moved".into(),
        };
        let _ = writeln!(
            table,
            "| {file} | {tolerance} | {} | {} | {} | {} | {} | {mesh} | {} | {alike} | {} | {} |",
            both("read", 0),
            both("read", 1),
            both("kept", 0),
            both("kept", 2),
            both("seconds", 0),
            count[0],
            both("read", 3),
            count[1],
        );
        for kind in ["refused", "said"] {
            let (a, b) = (at(old, kind, 0), at(new, kind, 0));
            if a != b || (kind == "refused" && a != "-") {
                let _ = writeln!(notes, "{file} at {tolerance}: {kind}: {a} => {b}");
            }
        }
        // Triangles dropped for want of area, and the checks against the text.
        for (i, what) in [(2, "triangles of no area"), (4, "checks")] {
            let (a, b) = (at(old, "read", i), at(new, "read", i));
            if a != b {
                let _ = writeln!(notes, "{file} at {tolerance}: {what}: {a} => {b}");
            }
        }
        if of(old, "body") != of(new, "body") {
            let _ = writeln!(notes, "{file} at {tolerance}: its bodies differ");
        }
    }
    format!("{table}\n{notes}")
}

/// Two faces that swap their numbers are both found, through the very lines
/// the import is written down in; and faces that keep them are not, each moved
/// by less than the tolerance.
#[test]
fn a_swap_of_numbers_is_seen() {
    let facts = |faces: [(f64, f64); 2]| {
        let lines = faces.iter().enumerate().map(|(i, &(at, area))| {
            let face = Face {
                triangles: vec![0, 1],
                kind: FaceKind::Curved,
                area,
                bounds: None,
                edges: Vec::new(),
                surface: None,
            };
            let lo = DVec3::new(at, 0.0, 0.0);
            face_line("part.step\t0.01", i, &face, [lo, lo + DVec3::ONE])
        });
        facts_of(&lines.collect::<String>())
    };
    let here = facts([(0.0, 10.0), (5.0, 10.0)]);
    let swapped = compared(&here, &facts([(5.0, 10.0), (0.0, 10.0)]));
    assert!(
        swapped.contains("face 0: its box") && swapped.contains("face 1: its box"),
        "{swapped}"
    );
    // Either face could stand for the other only where both lie in one box.
    let one_place = facts([(0.0, 10.0), (0.0, 10.0)]);
    assert!(compared(&here, &here).contains("| 0 | 0 |"));
    assert!(compared(&one_place, &one_place).contains("| 0 | 2 |"));
    let near = compared(&here, &facts([(0.005, 10.01), (5.005, 9.99)]));
    assert!(
        !near.contains("face 0") && !near.contains("face 1"),
        "{near}"
    );
}
