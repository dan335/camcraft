//! A model's measures on solids whose answers are known: a block with a
//! pocket of rounded or sharp corners, a blind hole, a hole through and
//! nothing at all; exact and estimated from the triangles alone; turned.

use std::f64::consts::{FRAC_PI_2, TAU};

use glam::{DAffine3, DQuat, DVec2, DVec3};

use super::*;
use crate::mesh::TriMesh;
use crate::synthetic::{cuboid, exact_from_fit};
use crate::topology::{FaceKind, FaceSurface, Facing};

/// A block `2 half.x` by `2 half.y` and `thick` high, its bottom at Z0, with
/// a pocket `2 pocket.x` by `2 pocket.y` in its top, corners of `radius`
/// (none: sharp), `depth` deep: through where it is the block's height.
struct Block {
    half: DVec2,
    thick: f64,
    pocket: DVec2,
    radius: f64,
    depth: f64,
}

impl Block {
    /// The pocket's outline, round its middle the right way, each corner's
    /// arc in eight pieces.
    fn outline(&self) -> Vec<DVec2> {
        let mut out: Vec<DVec2> = Vec::new();
        let inner = self.pocket - DVec2::splat(self.radius);
        for (k, sign) in [
            (0.0, DVec2::new(1.0, 1.0)),
            (1.0, DVec2::new(-1.0, 1.0)),
            (2.0, DVec2::new(-1.0, -1.0)),
            (3.0, DVec2::new(1.0, -1.0)),
        ] {
            let centre = inner * sign;
            for s in 0..=8 {
                let a = (k + f64::from(s) / 8.0) * FRAC_PI_2;
                let p = centre + DVec2::new(a.cos(), a.sin()) * self.radius;
                if out.last().is_none_or(|q| q.distance(p) > 1e-9) {
                    out.push(p);
                }
            }
        }
        if out
            .first()
            .zip(out.last())
            .is_some_and(|(a, b)| a.distance(*b) < 1e-9)
        {
            out.pop();
        }
        out
    }

    /// Where the ray from the middle at angle `a` leaves `outline`.
    fn on(outline: &[DVec2], a: f64) -> DVec2 {
        let d = DVec2::new(a.cos(), a.sin());
        let n = outline.len();
        (0..n)
            .filter_map(|i| {
                let (p, q) = (outline[i], outline[(i + 1) % n]);
                let e = q - p;
                let det = d.perp_dot(e);
                if det.abs() < 1e-15 {
                    return None;
                }
                let t = p.perp_dot(e) / det;
                let u = p.perp_dot(d) / det;
                (t > 0.0 && (-1e-12..=1.0 + 1e-12).contains(&u)).then_some(d * t)
            })
            .min_by(|a, b| a.length().total_cmp(&b.length()))
            .unwrap_or(DVec2::ZERO)
    }

    fn mesh(&self) -> TriMesh {
        let inner = self.outline();
        let outer = [
            DVec2::new(self.half.x, self.half.y),
            DVec2::new(-self.half.x, self.half.y),
            DVec2::new(-self.half.x, -self.half.y),
            DVec2::new(self.half.x, -self.half.y),
        ];
        let angle = |p: DVec2| p.y.atan2(p.x).rem_euclid(TAU);
        let mut angles: Vec<f64> = inner.iter().chain(&outer).map(|&p| angle(p)).collect();
        angles.sort_by(f64::total_cmp);
        angles.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let ring_in: Vec<DVec2> = angles.iter().map(|&a| Self::on(&inner, a)).collect();
        let ring_out: Vec<DVec2> = angles.iter().map(|&a| Self::on(&outer, a)).collect();
        let n = angles.len();
        let through = self.depth >= self.thick;
        let floor = self.thick - self.depth;
        let mut v: Vec<DVec3> = Vec::new();
        let ring = |v: &mut Vec<DVec3>, r: &[DVec2], z: f64| {
            let start = v.len() as u32;
            v.extend(r.iter().map(|p| p.extend(z)));
            start
        };
        let it = ring(&mut v, &ring_in, self.thick);
        let ot = ring(&mut v, &ring_out, self.thick);
        let ob = ring(&mut v, &ring_out, 0.0);
        let ib = ring(&mut v, &ring_in, floor);
        let mut t: Vec<[u32; 3]> = Vec::new();
        let n32 = n as u32;
        let next = |i: u32| (i + 1) % n32;
        for i in 0..n32 {
            let j = next(i);
            t.push([it + i, ot + i, ot + j]);
            t.push([it + i, ot + j, it + j]);
            t.push([ob + i, ob + j, ot + j]);
            t.push([ob + i, ot + j, ot + i]);
            t.push([it + i, it + j, ib + j]);
            t.push([it + i, ib + j, ib + i]);
            if through {
                t.push([ib + i, ob + j, ob + i]);
                t.push([ib + i, ib + j, ob + j]);
            }
        }
        if !through {
            let c = v.len() as u32;
            v.push(DVec3::new(0.0, 0.0, floor));
            let cb = v.len() as u32;
            v.push(DVec3::ZERO);
            for i in 0..n32 {
                let j = next(i);
                t.push([c, ib + i, ib + j]);
                t.push([cb, ob + j, ob + i]);
            }
        }
        TriMesh::new(v, t).unwrap()
    }

    /// The block as an STL file of it reads: its triangles alone.
    fn estimated(&self) -> Body {
        Body::derived(self.mesh())
    }

    /// The block as a CAD kernel hands it over: its planes, and each
    /// corner's round a bore about its own axis.
    fn exact(&self) -> Body {
        let inner = self.pocket - DVec2::splat(self.radius);
        let radius = self.radius;
        exact_from_fit(
            self.estimated(),
            |_, face| match face.kind {
                FaceKind::Plane { normal, offset } => Some(FaceSurface::Plane {
                    origin: normal * offset,
                    normal,
                }),
                FaceKind::Curved => {
                    let middle = face.bounds?.center().truncate();
                    let centre = if inner.x < 1e-9 {
                        DVec2::ZERO
                    } else {
                        inner * middle.signum()
                    };
                    Some(FaceSurface::Cylinder {
                        origin: centre.extend(0.0),
                        axis: DVec3::Z,
                        radius,
                        facing: Facing::Toward,
                    })
                }
            },
            |_| None,
        )
        .unwrap()
    }
}

/// A block 60 by 40 and 20 high, a pocket 30 by 20 with corners of R3, 10
/// deep.
fn pocket(radius: f64, depth: f64) -> Block {
    Block {
        half: DVec2::new(30.0, 20.0),
        thick: 20.0,
        pocket: DVec2::new(15.0, 10.0),
        radius,
        depth,
    }
}

/// A round pocket of `diameter`, `depth` deep, in the same block.
fn hole(diameter: f64, depth: f64) -> Block {
    Block {
        half: DVec2::new(30.0, 20.0),
        thick: 20.0,
        pocket: DVec2::splat(diameter * 0.5),
        radius: diameter * 0.5,
        depth,
    }
}

fn close(a: f64, b: f64, within: f64) -> bool {
    (a - b).abs() <= within
}

/// A pocket of R3 corners, 10 deep, read from its exact faces: its four
/// corners R3, no sharp one between walls, sharp all round its floor; one
/// pocket 10 deep, as wide as it is across, 20, within the grid's pitch; no
/// hole; 10 below the top.
#[test]
fn a_pocket_of_r3_corners_10_deep() {
    let m = measure(&pocket(3.0, 10.0).exact(), DVec3::Z, 0.25).unwrap();
    assert!(m.exact);
    let walls = m.walls.smallest.unwrap();
    assert!(close(walls.radius, 3.0, 1e-9), "{walls:?}");
    assert_eq!(
        (m.walls.rounds, m.walls.smallest_count, m.walls.sharp),
        (4, 4, 0)
    );
    assert!(m.feet.smallest.is_none());
    assert!(m.feet.sharp >= 1, "{:?}", m.feet);
    assert_eq!(m.holes.count, 0);
    assert_eq!(m.pockets, 1);
    let p = m.deepest.unwrap();
    assert!(close(p.depth, 10.0, 1e-9), "{p:?}");
    assert!(close(p.width, 20.0, 0.25), "{p:?}");
    assert!(
        close(p.at.z, 10.0, 1e-9) && close(p.rim.z, 20.0, 1e-9),
        "{p:?}"
    );
    assert!(close(m.below_top, 10.0, 1e-9));
    // The corner is on its round, at its axis's distance.
    let at = walls.at.truncate();
    assert!(
        close((at.abs() - DVec2::new(12.0, 7.0)).length(), 3.0, 0.05),
        "{at}"
    );
}

/// The same pocket from its triangles alone: the corners within 1% of R3,
/// said to be estimated; the pocket the same.
#[test]
fn the_same_pocket_from_its_triangles() {
    let m = measure(&pocket(3.0, 10.0).estimated(), DVec3::Z, 0.25).unwrap();
    assert!(!m.exact);
    let walls = m.walls.smallest.unwrap();
    assert!(close(walls.radius, 3.0, 0.03), "{walls:?}");
    assert_eq!((m.walls.rounds, m.walls.sharp), (4, 0));
    assert!(close(m.deepest.unwrap().depth, 10.0, 1e-9));
}

/// A pocket with sharp corners: four sharp corners between walls, no round
/// one.
#[test]
fn a_sharp_cornered_pocket() {
    let m = measure(&pocket(0.0, 10.0).estimated(), DVec3::Z, 0.25).unwrap();
    assert!(m.walls.smallest.is_none(), "{:?}", m.walls);
    assert_eq!(m.walls.sharp, 4, "{:?}", m.places);
    assert!(m.walls.sharp_at.is_some());
    assert!(close(m.deepest.unwrap().depth, 10.0, 1e-9));
}

/// A round pocket 8 across and 12 deep is a blind hole: a hole 8 across that
/// does not go through, and a pocket 12 deep; one through the block is a
/// hole that goes through, and no pocket.
#[test]
fn a_blind_hole_and_one_through() {
    for (body, exact) in [
        (hole(8.0, 12.0).exact(), true),
        (hole(8.0, 12.0).estimated(), false),
    ] {
        let m = measure(&body, DVec3::Z, 0.25).unwrap();
        assert_eq!(m.exact, exact);
        let h = m
            .holes
            .smallest
            .unwrap_or_else(|| panic!("exact {exact}: {:?}", m.places));
        assert!(
            close(h.diameter, 8.0, if exact { 1e-9 } else { 0.01 }),
            "{h:?}"
        );
        assert_eq!((m.holes.count, m.holes.through), (1, 0));
        assert!(!h.through);
        assert!(
            close(h.at.z, 20.0, 1e-9) && close(h.at.truncate().length(), 0.0, 0.01),
            "{h:?}"
        );
        assert!(
            m.walls.smallest.is_none(),
            "a hole is not a corner: {:?}",
            m.walls
        );
        assert!(close(m.deepest.unwrap().depth, 12.0, 1e-9));
    }
    for body in [hole(8.0, 20.0).exact(), hole(8.0, 20.0).estimated()] {
        let m = measure(&body, DVec3::Z, 0.25).unwrap();
        assert_eq!((m.holes.count, m.holes.through), (1, 1));
        assert!(m.holes.smallest.unwrap().through);
        assert_eq!(m.pockets, 0);
        assert!(m.deepest.is_none());
    }
}

/// A plain block has none of anything.
#[test]
fn a_block_has_none() {
    let body = Body::derived(cuboid(DVec3::ZERO, DVec3::new(50.0, 30.0, 10.0)));
    let m = measure(&body, DVec3::Z, 0.25).unwrap();
    assert!(m.walls.smallest.is_none() && m.feet.smallest.is_none());
    assert_eq!(
        (m.walls.sharp, m.feet.sharp, m.holes.count, m.pockets),
        (0, 0, 0, 0)
    );
    assert!(m.deepest.is_none());
    assert!(close(m.below_top, 0.0, 1e-12));
}

/// The pocket turned a quarter about X and seen from the side it now faces
/// up from is the pocket seen from above, its places turned with it; seen
/// from above now, its pocket opens sideways and holds no water.
#[test]
fn turned_it_gives_the_turned_answer() {
    let turn = DAffine3::from_quat(DQuat::from_rotation_x(FRAC_PI_2));
    let block = pocket(3.0, 10.0);
    let (body, turned) = (block.exact(), block.exact().placed(turn).unwrap());
    let m = measure(&body, DVec3::Z, 0.25).unwrap();
    let t = measure(&turned, turn.transform_vector3(DVec3::Z), 0.25).unwrap();
    assert!(close(t.walls.smallest.unwrap().radius, 3.0, 1e-9));
    assert_eq!(
        (t.walls.rounds, t.walls.sharp),
        (m.walls.rounds, m.walls.sharp)
    );
    let (p, q) = (m.deepest.unwrap(), t.deepest.unwrap());
    assert!(
        close(q.depth, p.depth, 1e-9) && close(q.width, p.width, 1e-9),
        "{p:?} {q:?}"
    );
    // Its floor is flat, so its deepest point is anywhere on it: on the
    // turned floor, inside the pocket.
    let back = turn.inverse().transform_point3(q.at);
    assert!(close(back.z, p.at.z, 1e-9), "{p:?} {q:?}");
    assert!(back.x.abs() < 15.0 && back.y.abs() < 10.0, "{back}");
    let side = measure(&turned, DVec3::Z, 0.25).unwrap();
    assert_eq!(side.pockets, 0);
}

/// The same body measured twice is measured the same.
#[test]
fn it_is_deterministic() {
    let body = pocket(3.0, 10.0).estimated();
    assert_eq!(
        measure(&body, DVec3::Z, 0.25),
        measure(&body, DVec3::Z, 0.25)
    );
}

/// A flat floor and a flat rim give the depth exactly at any pitch; the
/// width is within one pitch.
#[test]
fn the_depth_does_not_hang_on_the_pitch() {
    let body = pocket(3.0, 10.0).exact();
    for pitch in [0.1, 0.25, 0.5, 1.0] {
        let p = measure(&body, DVec3::Z, pitch).unwrap().deepest.unwrap();
        assert!(close(p.depth, 10.0, 1e-9), "{pitch}: {p:?}");
        assert!(close(p.width, 20.0, pitch), "{pitch}: {p:?}");
    }
}

/// Nothing is measured from no direction, nor on no grid.
#[test]
fn no_direction_or_pitch_is_nothing() {
    let body = pocket(3.0, 10.0).estimated();
    assert!(measure(&body, DVec3::ZERO, 0.25).is_none());
    assert!(measure(&body, DVec3::Z, 0.0).is_none());
    assert!(measure(&body, DVec3::NAN, 0.25).is_none());
}
