//! The stock shader's ray through a tile with something beneath its tops, in
//! Rust: the reference its tests hold the rule to.
//!
//! The same steps as `trace_beneath` in `view/viewport/shaders/stock.wgsl`,
//! in the same order and in `f32`, each part named as the shader names it:
//! where the ray comes into the tile's box, then down the three pyramids
//! (the tops' maxima, the bottoms' minima, the voids every column of a square
//! holds), skipping each square the ray crosses without meeting material,
//! to the first column whose material it meets. Changing one means changing
//! the other; the constants they share are held equal by a test of the
//! shader's text (`a_tile_traced_on_the_cpu_is_traced_as_the_shader_traces_it`
//! in `view/viewport/stock_gpu.rs`).

use glam::{IVec2, Vec2, Vec3};

use super::{BeneathTile, NONE};
use crate::stock::gpu_tiles::{APRON, Tile};
use crate::stock::pyramid::Pyramid;

/// Steps a ray may take: the shader's `STEPS`.
pub const STEPS: u32 = 1024;

/// What a ray meets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// A column's top, coming down onto it.
    Top,
    /// A column's side.
    Wall,
    /// A column's bottom, coming up under it.
    Bottom,
    /// The material under a void, coming down onto it.
    VoidFloor,
    /// The material over a void, coming up under it.
    VoidCeiling,
}

/// Where a ray stops.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// The point, in millimetres.
    pub at: Vec3,
    /// The column, in the tile's own cells.
    pub cell: IVec2,
    /// Which way the face it met faces, along an axis.
    pub n: Vec3,
    /// What it met.
    pub face: Face,
}

/// One tile as the shader is given it.
pub struct TileView<'a> {
    /// Its place in the stock.
    pub tile: Tile,
    /// Its tops, level 0, `tile.tex_w` across: the floor past the stock.
    pub tops: &'a [f32],
    /// The tops' maxima, levels 1 and up.
    pub pyramid: &'a Pyramid,
    /// What lies beneath.
    pub beneath: &'a BeneathTile,
    /// Its texel (0, 0)'s centre, in millimetres.
    pub origin: Vec2,
    /// Cell size.
    pub pitch: f32,
    /// The bottom of the block.
    pub floor: f32,
}

/// WGSL's `sign`: none for nought.
fn sign(x: f32) -> f32 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

impl TileView<'_> {
    fn levels(&self) -> i32 {
        self.pyramid.levels.len() as i32
    }

    /// The size of level `l` of every texture: `textureDimensions`.
    fn dims(&self, l: i32) -> IVec2 {
        let (w, h) = (self.tile.tex_w >> l, self.tile.tex_h >> l);
        IVec2::new(w.max(1) as i32, h.max(1) as i32)
    }

    /// `textureLoad(heights, c, l)`.
    fn top_mip(&self, c: IVec2, l: i32) -> f32 {
        let (x, y) = (c.x as u32, c.y as u32);
        if l == 0 {
            return self.tops[y as usize * self.tile.tex_w as usize + x as usize];
        }
        let level = &self.pyramid.levels[l as usize - 1];
        level.data[y as usize * level.w as usize + x as usize]
    }

    /// `textureLoad(bottoms, c, l)`.
    fn bottom_mip(&self, c: IVec2, l: i32) -> f32 {
        self.beneath.bottoms[l as usize]
            .get(c.x as u32, c.y as u32)
            .unwrap()
    }

    /// `textureLoad(voids, c, l)`, or no voids when the tile has none.
    fn voids_mip(&self, c: IVec2, l: i32) -> [f32; 4] {
        match &self.beneath.voids {
            Some(v) => v[l as usize].get(c.x as u32, c.y as u32).unwrap(),
            None => [NONE; 4],
        }
    }

    /// Whether `c` is one of the cells the tile's textures hold.
    fn inside(&self, c: IVec2) -> bool {
        c.x >= 0 && c.y >= 0 && c.x < self.tile.w as i32 && c.y < self.tile.h as i32
    }

    /// The shader's `height`: a cell's top, the floor outside.
    pub fn height(&self, c: IVec2) -> f32 {
        if self.inside(c) {
            self.top_mip(c, 0)
        } else {
            self.floor
        }
    }

    /// The shader's `column`: a cell's three pieces of material, each from
    /// `a` to `b`, none where `a` is not under `b`.
    pub fn column(&self, c: IVec2) -> ([f32; 3], [f32; 3]) {
        let top = self.height(c);
        let (bottom, v) = if self.inside(c) {
            (self.bottom_mip(c, 0), self.voids_mip(c, 0))
        } else {
            (self.floor, [NONE; 4])
        };
        ([bottom, v[1], v[3]], [v[0].min(top), v[2].min(top), top])
    }

    /// The ray from `eye` along `dir` (a unit vector), as the shader's `fs`
    /// starts it, through the tile's box: where it stops, if it does, and
    /// the steps it took.
    pub fn trace(&self, eye: Vec3, dir: Vec3) -> (Option<Hit>, u32) {
        let (o, p) = (self.origin, self.pitch);
        let ro = Vec3::new((eye.x - o.x) / p + 0.5, (eye.y - o.y) / p + 0.5, eye.z);
        let rd = Vec3::new(dir.x / p, dir.y / p, dir.z);
        let a = APRON as f32;
        let mut t0 = 0.0_f32;
        let mut t1 = 1e30_f32;
        let mut n = Vec3::Z;
        let box_lo = Vec3::new(a, a, self.floor);
        let box_hi = Vec3::new(
            a + self.tile.core.width() as f32,
            a + self.tile.core.height() as f32,
            self.pyramid.top().max(self.floor),
        );
        for k in 0..3 {
            if rd[k].abs() < 1e-12 {
                if ro[k] < box_lo[k] || ro[k] > box_hi[k] {
                    return (None, 0);
                }
                continue;
            }
            let ta = (box_lo[k] - ro[k]) / rd[k];
            let tb = (box_hi[k] - ro[k]) / rd[k];
            let near = ta.min(tb);
            if near > t0 {
                t0 = near;
                n = Vec3::ZERO;
                n[k] = -sign(rd[k]);
            }
            t1 = t1.min(ta.max(tb));
        }
        if t0 > t1 {
            return (None, 0);
        }
        let start = t0.max(0.0);
        let o2 = ro + rd * start;
        let (found, steps) = self.march(o2, rd, t1 - start, n);
        let hit = found.map(|(t, cell, n, face)| {
            let first = IVec2::splat(APRON as i32);
            let last = first
                + IVec2::new(
                    self.tile.core.width() as i32,
                    self.tile.core.height() as i32,
                )
                - 1;
            Hit {
                at: eye + dir * (start + t),
                cell: cell.clamp(first, last),
                n,
                face,
            }
        });
        (hit, steps)
    }

    /// The shader's `trace_beneath`: from `o2` along `rd` (cells across,
    /// millimetres up) for `span`, having come in by the face `n0`.
    fn march(
        &self,
        o2: Vec3,
        rd: Vec3,
        span: f32,
        n0: Vec3,
    ) -> (Option<(f32, IVec2, Vec3, Face)>, u32) {
        let top = self.levels();
        let mut level = top;
        let mut t = 0.0_f32;
        let mut n = n0;
        // Where along it the ray last crossed a side across x, and across y.
        let mut crossed = Vec2::new(
            if n0.x != 0.0 { 0.0 } else { -1e30 },
            if n0.y != 0.0 { 0.0 } else { -1e30 },
        );
        for step in 0..STEPS {
            if t > span {
                return (None, step);
            }
            let p = o2 + rd * t;
            // Within a hair past a side it crossed, it is taken to be past it:
            // a hair the way it goes across that side. Not across a side it
            // has not crossed, which would put a ray that crossed near a
            // corner into the cell across both, past the one beside it, which
            // it went through. Kept from the crossing, not from the face it
            // last came onto: going down onto a top just past a side, it must
            // not fall back behind it.
            let near = |k: usize| (t - crossed[k]) * rd[k].abs() < 1e-3;
            let lean = Vec2::new(
                if near(0) { sign(rd.x) * 1e-3 } else { 0.0 },
                if near(1) { sign(rd.y) * 1e-3 } else { 0.0 },
            );
            let s = (1u32 << level as u32) as f32;
            let c = ((p.truncate() + lean) / s).floor().as_ivec2();
            let lo = c.as_vec2() * s;
            let mut tx = 1e30_f32;
            let mut ty = 1e30_f32;
            if rd.x > 0.0 {
                tx = (lo.x + s - o2.x) / rd.x;
            } else if rd.x < 0.0 {
                tx = (lo.x - o2.x) / rd.x;
            }
            if rd.y > 0.0 {
                ty = (lo.y + s - o2.y) / rd.y;
            } else if rd.y < 0.0 {
                ty = (lo.y - o2.y) / rd.y;
            }
            let z_end = o2.z + rd.z * tx.min(ty).min(span);
            let (zlo, zhi) = (p.z.min(z_end), p.z.max(z_end));
            if level > 0 {
                let cc = c.clamp(IVec2::ZERO, self.dims(level) - 1);
                // Read in the order the shader reads them, each only when the
                // one before does not clear the square.
                let h = self.top_mip(cc, level);
                let mut clear = zlo > h;
                let mut b = NONE;
                if !clear {
                    b = self.bottom_mip(cc, level);
                    clear = zhi < b;
                }
                if !clear {
                    let v = self.voids_mip(cc, level);
                    clear = (v[0] < zlo && zhi < v[1]) || (v[2] < zlo && zhi < v[3]);
                }
                if !clear {
                    // Something in it may be met: down onto the highest top
                    // or up to the lowest bottom first, and look closer.
                    if rd.z < 0.0 && p.z > h {
                        t += (h - p.z) / rd.z;
                        n = Vec3::Z;
                    } else if rd.z > 0.0 && p.z < b {
                        t += (b - p.z) / rd.z;
                        n = Vec3::NEG_Z;
                    }
                    level -= 1;
                    continue;
                }
            } else if let Some(hit) = self.meet(c, p, z_end, t, rd, n) {
                return (Some(hit), step + 1);
            }
            // Past it all: on to the next square, and wider.
            if tx < ty {
                t = tx;
                n = Vec3::new(-sign(rd.x), 0.0, 0.0);
                crossed.x = t;
            } else {
                t = ty;
                n = Vec3::new(0.0, -sign(rd.y), 0.0);
                crossed.y = t;
            }
            level = (level + 1).min(top);
        }
        (None, STEPS)
    }

    /// The shader's `solid_at`: whether cell `c` holds material at `z`.
    pub fn solid_at(&self, c: IVec2, z: f32) -> bool {
        let (a, b) = self.column(c);
        (0..3).any(|k| a[k] < b[k] && a[k] <= z && z <= b[k])
    }

    /// The shader's `side_in`: the side of cell `c` a ray along `rd` came in
    /// by at height `z`, having crossed the side `n` last. Through a corner
    /// it leans into the cell across both sides at once, and came in by the
    /// one with no material beside it: the cell beside `n` may hold some.
    fn side_in(&self, c: IVec2, z: f32, rd: Vec3, n: Vec3) -> Vec3 {
        let other = if n.x == 0.0 {
            Vec3::new(-sign(rd.x), 0.0, 0.0)
        } else {
            Vec3::new(0.0, -sign(rd.y), 0.0)
        };
        let beside = |m: Vec3| c + IVec2::new(m.x as i32, m.y as i32);
        if other != Vec3::ZERO && self.solid_at(beside(n), z) && !self.solid_at(beside(other), z) {
            other
        } else {
            n
        }
    }

    /// The shader's `meet`: the first of column `c`'s material the ray meets
    /// between `p`, at `t`, where it came in by the face `n`, and the height
    /// `z_end` where it leaves.
    fn meet(
        &self,
        c: IVec2,
        p: Vec3,
        z_end: f32,
        t: f32,
        rd: Vec3,
        n: Vec3,
    ) -> Option<(f32, IVec2, Vec3, Face)> {
        let (a, b) = self.column(c);
        let top = self.height(c);
        let mut best = 1e30_f32;
        let mut found = None;
        for k in 0..3 {
            if !(a[k] < b[k]) {
                continue;
            }
            if a[k] <= p.z && p.z <= b[k] {
                // In it as it comes in: by the face it came through.
                let face = if n.z > 0.5 {
                    if b[k] == top {
                        Face::Top
                    } else {
                        Face::VoidFloor
                    }
                } else if n.z < -0.5 {
                    if k == 0 {
                        Face::Bottom
                    } else {
                        Face::VoidCeiling
                    }
                } else {
                    return Some((t, c, self.side_in(c, p.z, rd, n), Face::Wall));
                };
                return Some((t, c, n, face));
            }
            if rd.z < 0.0 && p.z > b[k] && z_end <= b[k] {
                let tb = t + (b[k] - p.z) / rd.z;
                if tb < best {
                    best = tb;
                    let face = if b[k] == top {
                        Face::Top
                    } else {
                        Face::VoidFloor
                    };
                    found = Some((tb, c, Vec3::Z, face));
                }
            }
            if rd.z > 0.0 && p.z < a[k] && z_end >= a[k] {
                let ta = t + (a[k] - p.z) / rd.z;
                if ta < best {
                    best = ta;
                    let face = if k == 0 {
                        Face::Bottom
                    } else {
                        Face::VoidCeiling
                    };
                    found = Some((ta, c, Vec3::NEG_Z, face));
                }
            }
        }
        found
    }
}
