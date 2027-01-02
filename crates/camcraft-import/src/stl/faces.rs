//! The triangles of an STL file, as its text or its bytes give them.
//!
//! - **Binary is told by its count of triangles, not by the file's first
//!   word.** Some exporters write binary files whose free-text header begins
//!   `solid`. Text holds no zero byte, and the count after that header has one
//!   in any file of fewer than sixteen million triangles.
//! - **Every solid of an ASCII file is read.** An assembly is often written as
//!   one `solid` ... `endsolid` after another.
//! - **Normals are not read.** What is cut is the triangles, and exporters write
//!   every kind of normal, `nan` among them.

use std::io::{Error, ErrorKind, Result};

/// A triangle's corners.
pub(super) type Face = [[f32; 3]; 3];

/// The free text a binary STL begins with, before its count of triangles.
const HEADER: usize = 80;
/// Where the triangles of a binary STL begin.
const BODY: usize = HEADER + 4;
/// A binary triangle: its normal, its three corners and two bytes more.
const RECORD: usize = 50;
/// Where a binary triangle's corners begin, after its normal.
const CORNERS: usize = 12;

/// Give each triangle of `bytes`, an STL file, to `push`, in the file's order.
pub(super) fn read(bytes: &[u8], push: impl FnMut(Face)) -> Result<()> {
    let count = bytes
        .get(HEADER..)
        .and_then(|b| b.first_chunk::<4>())
        .copied();
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let solid = lines(text)
        .next()
        .is_some_and(|(_, first)| first.keyword("solid"));
    match count {
        Some(count) if !solid || count.contains(&0) => {
            binary(bytes, u32::from_le_bytes(count), push)
        }
        _ if solid => ascii(text, push),
        _ => Err(unusable("it is not an STL file".to_string())),
    }
}

fn unusable(why: String) -> Error {
    Error::new(ErrorKind::InvalidData, why)
}

/// The `count` triangles of a binary STL. What is after them is left unread.
fn binary(bytes: &[u8], count: u32, mut push: impl FnMut(Face)) -> Result<()> {
    let (records, _) = bytes.get(BODY..).unwrap_or_default().as_chunks::<RECORD>();
    if (records.len() as u64) < u64::from(count) {
        return Err(unusable(format!(
            "it is cut short, or is not an STL file: it should hold {count} triangles and holds {}",
            records.len()
        )));
    }
    for record in records.iter().take(count as usize) {
        let number = |i: usize| {
            record
                .get(CORNERS + 4 * i..)
                .and_then(|b| b.first_chunk())
                .map_or(f32::NAN, |b| f32::from_le_bytes(*b))
        };
        push([0, 3, 6].map(|corner| [0, 1, 2].map(|axis| number(corner + axis))));
    }
    Ok(())
}

/// A line of an ASCII STL, in words.
struct Line<'a>(Vec<&'a [u8]>);

impl Line<'_> {
    /// Whether its first word is `keyword`, in any case.
    fn keyword(&self, keyword: &str) -> bool {
        self.0
            .first()
            .is_some_and(|w| w.eq_ignore_ascii_case(keyword.as_bytes()))
    }

    /// The point a `vertex` line gives: three numbers, each finite.
    fn point(&self) -> Option<[f32; 3]> {
        let &[_, x, y, z] = self.0.as_slice() else {
            return None;
        };
        let number = |w: &[u8]| {
            let n: f32 = std::str::from_utf8(w).ok()?.parse().ok()?;
            n.is_finite().then_some(n)
        };
        Some([number(x)?, number(y)?, number(z)?])
    }
}

/// The lines of an ASCII STL that hold anything, each with its number.
fn lines(text: &[u8]) -> impl Iterator<Item = (usize, Line<'_>)> {
    text.split(|&b| b == b'\n')
        .zip(1..)
        .map(|(line, number)| {
            let words = line.split(u8::is_ascii_whitespace);
            (number, Line(words.filter(|w| !w.is_empty()).collect()))
        })
        .filter(|(_, line)| !line.0.is_empty())
}

/// The triangles of every solid of an ASCII STL. What is between one solid's
/// end and the next one's beginning is left unread.
fn ascii(text: &[u8], mut push: impl FnMut(Face)) -> Result<()> {
    /// The lines of a triangle, after its `facet`.
    const TRIANGLE: [&str; 6] = ["outer", "vertex", "vertex", "vertex", "endloop", "endfacet"];

    let mut lines = lines(text);
    let mut in_solid = false;
    while let Some((number, line)) = lines.next() {
        if !in_solid {
            in_solid = line.keyword("solid");
        } else if line.keyword("endsolid") {
            in_solid = false;
        } else if line.keyword("facet") {
            let mut corners = Vec::with_capacity(3);
            for expected in TRIANGLE {
                let Some((number, line)) = lines.next() else {
                    return Err(unusable("it ends part way through a triangle".to_string()));
                };
                if !line.keyword(expected) {
                    return Err(unusable(format!("line {number} should be `{expected}`")));
                }
                if expected == "vertex" {
                    corners.push(line.point().ok_or_else(|| {
                        unusable(format!("line {number} should give a point's X, Y and Z"))
                    })?);
                }
            }
            if let &[a, b, c] = corners.as_slice() {
                push([a, b, c]);
            }
        } else {
            return Err(unusable(format!(
                "line {number} should be `facet` or `endsolid`"
            )));
        }
    }
    if in_solid {
        return Err(unusable("it ends before its solid does".to_string()));
    }
    Ok(())
}
