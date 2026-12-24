//! What STEP import makes of folders of files, written down, so that two pins
//! of the kernel can be laid side by side. Run by hand, by
//! `scripts/kernel-compare.sh`, when the pin moves (decision 0118).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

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
/// names, parted by `;`, a name once, into the file `CAMCRAFT_PIN_OUT`: one line a fact, its
/// kind, file and tolerance first, parted by tabs.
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
                let _ = writeln!(
                    out,
                    "face\t{key}\t{i}\t{:.9}\t{},{}\t{}\t{:?}\t{:?}",
                    f.area,
                    p(b.min),
                    p(b.max),
                    f.triangles.len(),
                    f.kind,
                    f.surface
                );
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

fn facts_of(path: &str) -> Facts {
    let mut out = Facts::new();
    for line in std::fs::read_to_string(path).unwrap().lines() {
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

/// How face or edge `i` of the old import and of the new differ, if they are
/// not plainly the same one: `kinds` are the fields that must read the same,
/// field 0 its size and field 1 its box.
fn moved(old: &[String], new: &[String], kinds: &[usize], tolerance: f64) -> Option<String> {
    for &k in kinds {
        let (a, b) = (numbers(&old[k]).0, numbers(&new[k]).0);
        if a != b {
            return Some(format!("{} became {}", old[k], new[k]));
        }
    }
    // Both lie within the tolerance of the same shape, on either side of it.
    let box_ = apart(&old[1], &new[1]).unwrap_or(f64::INFINITY);
    if box_ > 2.0 * tolerance {
        return Some(format!("its box is {box_:.4} mm apart"));
    }
    let (a, b): (f64, f64) = (old[0].parse().unwrap(), new[0].parse().unwrap());
    ((a - b).abs() > 0.01 * a.max(b) && (a - b).abs() > tolerance)
        .then(|| format!("its size was {a:.4} and is {b:.4}"))
}

/// Two files [`import_written_down`] wrote (`CAMCRAFT_PIN_OLD`,
/// `CAMCRAFT_PIN_NEW`) laid side by side, as a table of the files and a list
/// of every face and edge whose number, kind, size or box moved, in
/// `CAMCRAFT_PIN_TABLE`.
#[test]
#[ignore = "a measurement, run by hand: scripts/kernel-compare.sh"]
fn imports_compared() {
    let old = facts_of(&std::env::var("CAMCRAFT_PIN_OLD").unwrap());
    let new = facts_of(&std::env::var("CAMCRAFT_PIN_NEW").unwrap());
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
            let (a, b) = (at(&old, kind, i), at(&new, kind, i));
            if a == b { a } else { format!("{a} -> {b}") }
        };
        let limit: f64 = tolerance.parse().unwrap();
        let mut count = [String::from("-"), String::from("-")];
        let mut alike = 0;
        for (slot, kind, kinds) in [(0, "face", &[3_usize, 4][..]), (1, "edge", &[2, 3][..])] {
            let (a, b) = (of(&old, kind), of(&new, kind));
            if a.is_empty() || b.is_empty() {
                continue;
            }
            let mut n = a.len().abs_diff(b.len());
            for (i, (x, y)) in a.iter().zip(&b).enumerate() {
                // An edge must run along the same faces, by number.
                let why = if kind == "edge" && x[2] != y[2] {
                    Some(format!("ran along faces {} and runs along {}", x[2], y[2]))
                } else {
                    moved(x, y, kinds, limit)
                };
                if let Some(why) = why {
                    n += 1;
                    let _ = writeln!(notes, "{file} at {tolerance}: {kind} {i}: {why}");
                }
                // The exact shape the kernel gives it.
                if let Some(d) = apart(&x[4], &y[4])
                    && d > 1e-6
                {
                    let _ = writeln!(
                        notes,
                        "{file} at {tolerance}: {kind} {i}: its exact shape's numbers are \
                         {d:.3e} apart: {} became {}",
                        x[4], y[4]
                    );
                }
                // A face another number would fit as well: its place in the
                // list is not proved by its own figures.
                if kind == "face" {
                    alike += usize::from(
                        b.iter()
                            .enumerate()
                            .any(|(j, z)| j != i && moved(x, z, kinds, limit).is_none()),
                    );
                }
            }
            count[slot] = n.to_string();
        }
        let mesh = match (at(&old, "read", 5), at(&new, "read", 5)) {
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
            let (a, b) = (at(&old, kind, 0), at(&new, kind, 0));
            if a != b || (kind == "refused" && a != "-") {
                let _ = writeln!(notes, "{file} at {tolerance}: {kind}: {a} => {b}");
            }
        }
        if of(&old, "body") != of(&new, "body") {
            let _ = writeln!(notes, "{file} at {tolerance}: its bodies differ");
        }
    }
    std::fs::write(
        std::env::var("CAMCRAFT_PIN_TABLE").unwrap(),
        format!("{table}\n{notes}"),
    )
    .unwrap();
}
