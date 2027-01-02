use super::*;
use std::io::Write;

/// A unit cube, written as ASCII STL, with every face split into two triangles.
fn cube_ascii(size: f32) -> String {
    let s = size;
    let quads: [[[f32; 3]; 4]; 6] = [
        [[0.0, 0.0, 0.0], [s, 0.0, 0.0], [s, s, 0.0], [0.0, s, 0.0]],
        [[0.0, 0.0, s], [s, 0.0, s], [s, s, s], [0.0, s, s]],
        [[0.0, 0.0, 0.0], [s, 0.0, 0.0], [s, 0.0, s], [0.0, 0.0, s]],
        [[0.0, s, 0.0], [s, s, 0.0], [s, s, s], [0.0, s, s]],
        [[0.0, 0.0, 0.0], [0.0, s, 0.0], [0.0, s, s], [0.0, 0.0, s]],
        [[s, 0.0, 0.0], [s, s, 0.0], [s, s, s], [s, 0.0, s]],
    ];
    let mut out = String::from("solid test\n");
    for q in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            out.push_str("facet normal 0 0 0\n  outer loop\n");
            for v in tri {
                out.push_str(&format!("    vertex {} {} {}\n", v[0], v[1], v[2]));
            }
            out.push_str("  endloop\nendfacet\n");
        }
    }
    out.push_str("endsolid test\n");
    out
}

fn write_temp(name: &str, contents: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(name);
    let mut f = std::fs::File::create(&p).unwrap();
    f.write_all(contents.as_bytes()).unwrap();
    p
}

#[test]
fn loads_an_ascii_cube() {
    let p = write_temp("camcraft_cube.stl", &cube_ascii(10.0));
    let (mesh, report) = load_stl(&p, Units::Millimetres).unwrap();
    assert_eq!(report.triangles, 12);
    assert_eq!(report.degenerate, 0);
    assert_eq!(mesh.len(), 12);
    let b = mesh.bounds().unwrap();
    assert_eq!(b.min, dvec3(0.0, 0.0, 0.0));
    assert_eq!(b.max, dvec3(10.0, 10.0, 10.0));
}

/// Welding must collapse the 36 loose corners of a cube to its 8 real ones.
#[test]
fn welds_shared_vertices() {
    let p = write_temp("camcraft_weld.stl", &cube_ascii(4.0));
    let (mesh, report) = load_stl(&p, Units::Millimetres).unwrap();
    assert_eq!(report.triangles * 3, 36);
    assert_eq!(report.vertices, 8, "a cube has eight distinct corners");
    assert_eq!(mesh.vertices().len(), 8);
}

/// The failure this signature exists to prevent: an inch file silently read as
/// millimetres is 25.4 times too small, and nothing in an STL would say so.
#[test]
fn units_are_applied_not_assumed() {
    let p = write_temp("camcraft_units.stl", &cube_ascii(1.0));
    let (mm, _) = load_stl(&p, Units::Millimetres).unwrap();
    let (inch, _) = load_stl(&p, Units::Inches).unwrap();
    assert_eq!(mm.bounds().unwrap().max.x, 1.0);
    assert_eq!(inch.bounds().unwrap().max.x, 25.4);
}

#[test]
fn reports_degenerate_triangles_rather_than_hiding_them() {
    let mut s = String::from("solid t\n");
    // One real triangle and one with two identical corners.
    for tri in [
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
    ] {
        s.push_str("facet normal 0 0 0\n  outer loop\n");
        for v in tri {
            s.push_str(&format!("    vertex {} {} {}\n", v[0], v[1], v[2]));
        }
        s.push_str("  endloop\nendfacet\n");
    }
    s.push_str("endsolid t\n");
    let p = write_temp("camcraft_degenerate.stl", &s);
    let (mesh, report) = load_stl(&p, Units::Millimetres).unwrap();
    assert_eq!(report.triangles, 2);
    assert_eq!(report.degenerate, 1);
    assert_eq!(mesh.len(), 1, "the degenerate triangle is dropped");
}

#[test]
fn a_missing_file_is_an_error_not_a_panic() {
    let err = load_stl("this-file-does-not-exist.stl", Units::Millimetres);
    assert!(matches!(err, Err(ImportError::Io { .. })));
}

/// The reported failure: `solid` and a newline, no name, as most of opencamlib's
/// samples begin. With Windows line endings, a byte-order mark and capitals too.
#[test]
fn an_ascii_file_without_a_name_is_read() {
    let body = cube_ascii(2.0).replacen("solid test\n", "", 1);
    for (i, head) in [
        "solid\n",
        "solid\r\n",
        "\u{feff}solid\n",
        "SOLID\n",
        "  solid  \n",
    ]
    .iter()
    .enumerate()
    {
        let p = write_temp(
            &format!("camcraft_nameless_{i}.stl"),
            &format!("{head}{body}"),
        );
        let (mesh, report) =
            load_stl(&p, Units::Millimetres).unwrap_or_else(|e| panic!("{head:?}: {e}"));
        assert_eq!(report.triangles, 12, "{head:?}");
        assert_eq!(mesh.bounds().unwrap().max.x, 2.0, "{head:?}");
    }
}

/// A binary STL of one triangle, its header beginning with `header`.
fn triangle_binary(header: &[u8]) -> Vec<u8> {
    let mut bytes = header.to_vec();
    bytes.resize(80, b' ');
    bytes.extend(1u32.to_le_bytes());
    bytes.extend([0u8; 12]);
    for v in [[0.0f32, 0.0, 0.0], [3.0, 0.0, 0.0], [0.0, 3.0, 0.0]] {
        for c in v {
            bytes.extend(c.to_le_bytes());
        }
    }
    bytes.extend([0u8; 2]);
    bytes
}

/// A binary file is binary whatever its header says, even `solid`, and
/// whatever an exporter wrote after its triangles.
#[test]
fn a_binary_file_whose_header_says_solid_is_read_as_binary() {
    for after in ["", "made by a program"] {
        let mut bytes = triangle_binary(b"solid exported by a CAD system");
        bytes.extend(after.as_bytes());
        let (mesh, report) = read_stl("solid", &bytes, Units::Millimetres).unwrap();
        assert_eq!(report.triangles, 1);
        assert_eq!(mesh.bounds().unwrap().max, dvec3(3.0, 3.0, 0.0));
    }
}

/// A file cut short is refused, not read as the part it still holds.
#[test]
fn a_file_cut_short_is_refused() {
    let binary = triangle_binary(b"one");
    let cut = binary.get(..130).unwrap();
    assert!(read_stl("binary", cut, Units::Millimetres).is_err());
    let ascii = cube_ascii(2.0);
    // Within a triangle, and with its last line gone.
    let cut = ascii.as_bytes().get(..ascii.len() * 9 / 10).unwrap();
    assert!(read_stl("ascii", cut, Units::Millimetres).is_err());
    let unended = ascii.replace("endsolid test\n", "");
    assert!(read_stl("ascii", unended.as_bytes(), Units::Millimetres).is_err());
}

/// An assembly is often written as one solid after another in one file: each
/// is part of what is cut.
#[test]
fn every_solid_of_an_ascii_file_is_read() {
    let one = cube_ascii(2.0);
    let other = cube_ascii(5.0).replace("solid test", "solid lid");
    let (mesh, report) = read_stl(
        "two",
        format!("{one}\n{other}").as_bytes(),
        Units::Millimetres,
    )
    .unwrap();
    assert_eq!(report.triangles, 24);
    assert_eq!(mesh.bounds().unwrap().max, dvec3(5.0, 5.0, 5.0));
}

/// What does not change a triangle does not stop the file being read:
/// capitals, a name in an old encoding, and a normal that is no number.
#[test]
fn an_ascii_file_is_read_however_it_is_dressed() {
    let plain = cube_ascii(2.0);
    let mut named = b"solid K\xf6rper\n".to_vec();
    named.extend(plain.split_once('\n').unwrap().1.as_bytes());
    for bytes in [
        plain.to_uppercase().into_bytes(),
        plain
            .replace("normal 0 0 0", "normal nan nan nan")
            .into_bytes(),
        named,
    ] {
        let (_, report) = read_stl("dressed", &bytes, Units::Millimetres).unwrap();
        assert_eq!(report.triangles, 12);
    }
}

/// A word that merely begins with `solid` is not the ASCII keyword, and a file
/// of something else says it is no STL.
#[test]
fn only_the_keyword_counts_as_ascii() {
    let body = cube_ascii(2.0).replacen("solid", "solidity", 1);
    assert!(read_stl("solidity", body.as_bytes(), Units::Millimetres).is_err());
    let err = read_stl("text", b"hello", Units::Millimetres).unwrap_err();
    assert!(err.to_string().contains("not an STL"), "{err}");
}

#[test]
fn an_empty_solid_is_rejected() {
    let p = write_temp("camcraft_empty.stl", "solid t\nendsolid t\n");
    assert!(matches!(
        load_stl(&p, Units::Millimetres),
        Err(ImportError::Empty { .. })
    ));
}

/// A part written inside out, as one mirrored before it was exported often is,
/// is read facing out, whole or without its underside; one that faces out
/// already is read as written, and so is an open surface facing either way,
/// which has no inside.
#[test]
fn a_part_written_inside_out_is_turned_out() {
    // A plate's corners, and its sides, each seen from outside: top first,
    // underside last.
    let corner = |i: usize| [i & 1, i >> 1 & 1, i >> 2].map(|on| if on == 1 { 20.0 } else { 0.0 });
    let sides = [
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [1, 3, 7, 5],
        [3, 2, 6, 7],
        [2, 0, 4, 6],
        [0, 2, 3, 1],
    ];
    let read = |sides: &[[usize; 4]], inside_out: bool| {
        let mut text = String::from("solid\n");
        for &[a, b, c, d] in sides {
            for [a, b, c] in [[a, b, c], [a, c, d]] {
                text.push_str("facet normal 0 0 0\nouter loop\n");
                for i in if inside_out { [a, c, b] } else { [a, b, c] } {
                    let [x, y, z] = corner(i);
                    text.push_str(&format!("vertex {x} {y} {z}\n"));
                }
                text.push_str("endloop\nendfacet\n");
            }
        }
        text.push_str("endsolid\n");
        let (mesh, _) = read_stl("plate", text.as_bytes(), Units::Millimetres).unwrap();
        // Which way its top faces.
        let [a, b, c] = mesh.triangle(0).unwrap();
        (b - a).cross(c - a).z.signum()
    };
    for (sides, what) in [(&sides[..], "whole"), (&sides[..5], "no underside")] {
        assert_eq!(read(sides, false), 1.0, "{what}");
        assert_eq!(read(sides, true), 1.0, "{what}, inside out");
    }
    assert_eq!(read(&sides[..1], false), 1.0, "its top alone");
    assert_eq!(read(&sides[..1], true), -1.0, "its top alone, facing down");
}
