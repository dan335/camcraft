// One tile of the material: see `stock/gpu_tiles.rs`.
struct Grid {
    // The texture's cell (0, 0) in X and Y, cell size, floor.
    origin_pitch_floor: vec4<f32>,
    // Cells the textures hold across and down, levels in the height pyramid,
    // and what lies beneath the tops: 0 nothing, the material solid from each
    // top to the floor; bit 0 bottoms; bit 1 voids too.
    size: vec4<u32>,
    // Top of the material, the step that makes a wall.
    top_wall: vec4<f32>,
    // The tile's own cells across and down, the apron around them, the colours:
    // 0 the material's, 1 the verifier's.
    core: vec4<u32>,
    // Linear colours: below the part, leftover faint and strong, on the part,
    // off the part, and the material.
    palette: array<vec4<f32>, 6>,
    // The material's roughness, metalness.
    finish: vec4<f32>,
};
@group(1) @binding(0) var<uniform> g: Grid;
@group(1) @binding(1) var heights: texture_2d<f32>;
@group(1) @binding(2) var codes: texture_2d<u32>;
// How much sky each cell sees: see `stock/stock_ao.rs`.
@group(1) @binding(3) var sky: texture_2d<f32>;
// What lies beneath the tops (see `stock/beneath.rs`): each column's bottom,
// its mips the lowest of the squares under them; and its two lowest voids,
// (lo, hi, lo, hi), its mips the voids every column of a square holds. One
// texel each, and never read, where the grid says there are none.
@group(1) @binding(4) var bottoms: texture_2d<f32>;
@group(1) @binding(5) var voids: texture_2d<f32>;
// How much of the room under each column's bottom it sees, as `sky` is for its
// top: the bottoms' occlusion, worked out once (`stock/beneath.rs`).
@group(1) @binding(6) var sky_below: texture_2d<f32>;

// Steps a ray may take.
const STEPS: i32 = 1024;
// No void, at both ends: `stock/beneath.rs`'s `NONE`.
const NONE: f32 = 3.0e38;
// What a ray meets beneath the tops (`stock/beneath/trace.rs`'s `Face`).
const TOP: u32 = 0u;
const WALL: u32 = 1u;
const BOTTOM: u32 = 2u;
const VOID_FLOOR: u32 = 3u;
const VOID_CEILING: u32 = 4u;

// How much a cell's occlusion darkens it: some light still comes in from the
// side a pocket's walls do not block, and a wall-to-wall black reads as a hole.
const SKY_STRENGTH: f32 = 0.8;

struct BoxOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
};

struct Hit {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// The box's twelve triangles, as corners: bit 0 is X, bit 1 Y, bit 2 Z.
var<private> BOX: array<u32, 36> = array<u32, 36>(
    0u, 2u, 1u, 1u, 2u, 3u,  4u, 5u, 6u, 5u, 7u, 6u,
    0u, 1u, 4u, 1u, 5u, 4u,  2u, 6u, 3u, 3u, 6u, 7u,
    0u, 4u, 2u, 2u, 4u, 6u,  1u, 3u, 5u, 3u, 7u, 5u,
);

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> BoxOut {
    let c = BOX[vi];
    let o = g.origin_pitch_floor;
    let a = f32(g.core.z);
    let lo = vec3<f32>(o.x + (a - 0.5) * o.z, o.y + (a - 0.5) * o.z, o.w);
    let hi = vec3<f32>(
        o.x + (a + f32(g.core.x) - 0.5) * o.z,
        o.y + (a + f32(g.core.y) - 0.5) * o.z,
        g.top_wall.x,
    );
    let p = select(lo, hi, vec3<bool>((c & 1u) != 0u, (c & 2u) != 0u, (c & 4u) != 0u));
    var out: BoxOut;
    out.clip = f.view_proj * vec4<f32>(p, 1.0);
    out.world = p;
    return out;
}

// A cell's colour from its code: its class times 64, plus a leftover's shade.
fn code_color(c: vec2<i32>) -> vec3<f32> {
    let code = textureLoad(codes, c, 0).r;
    let kind = min(code / 64u, 3u);
    if (g.core.w == 0u) {
        return select(g.palette[5].rgb, g.palette[0].rgb, kind == 0u && code != 255u);
    }
    if (code == 255u) { return g.palette[4].rgb; }
    if (kind == 1u) {
        return mix(g.palette[1].rgb, g.palette[2].rgb, f32(code % 64u) / 63.0);
    }
    return g.palette[array<u32, 4>(0u, 1u, 3u, 4u)[kind]].rgb;
}

// A cell's height; the floor outside the stock.
fn height(c: vec2<i32>) -> f32 {
    if (c.x < 0 || c.y < 0 || c.x >= i32(g.size.x) || c.y >= i32(g.size.y)) {
        return g.origin_pitch_floor.w;
    }
    return textureLoad(heights, c, 0).r;
}

// How much sky a cell sees; all of it past the tile.
fn open_at(c: vec2<i32>) -> f32 {
    if (c.x < 0 || c.y < 0 || c.x >= i32(g.size.x) || c.y >= i32(g.size.y)) {
        return 1.0;
    }
    return textureLoad(sky, c, 0).r;
}

// How much sky is seen at `p` (in cells) on top of cell `own`: between the four
// cells round it, leaving out any across a wall, so a pocket's shade does not
// creep up onto the top beside it.
fn open_between(p: vec2<f32>, own: vec2<i32>) -> f32 {
    let q = p - 0.5;
    let c0 = vec2<i32>(floor(q));
    let t = q - floor(q);
    let h = height(own);
    var sum = 0.0;
    var weight = 0.0;
    for (var j = 0; j < 2; j++) {
        for (var i = 0; i < 2; i++) {
            let c = c0 + vec2<i32>(i, j);
            let w = select(1.0 - t.x, t.x, i == 1) * select(1.0 - t.y, t.y, j == 1);
            if (abs(height(c) - h) < g.top_wall.y) {
                sum += w * open_at(c);
                weight += w;
            }
        }
    }
    if (weight < 1e-4) { return open_at(own); }
    return sum / weight;
}

// A neighbour's height for the slope, or this cell's own across a wall.
fn joined(own: f32, c: vec2<i32>) -> f32 {
    let h = height(c);
    return select(own, h, abs(h - own) < g.top_wall.y);
}

// The surface's slope at a cell, as a normal.
fn smooth_normal(c: vec2<i32>) -> vec3<f32> {
    let own = height(c);
    let p = g.origin_pitch_floor.z;
    let dx = (joined(own, c + vec2<i32>(1, 0)) - joined(own, c - vec2<i32>(1, 0))) / (2.0 * p);
    let dy = (joined(own, c + vec2<i32>(0, 1)) - joined(own, c - vec2<i32>(0, 1))) / (2.0 * p);
    return normalize(vec3<f32>(-dx, -dy, 1.0));
}

// A wall's facing at height `z` of cell `c`: away from the neighbours that are
// lower than that, the nearer counting more. The side of one cell faces along an
// axis, but a round wall is a staircase of cells, and lit by their faces it
// would stripe; the cells around it know which way the wall really faces.
fn wall_normal(c: vec2<i32>, z: f32, fallback: vec3<f32>) -> vec3<f32> {
    var away = vec2<f32>(0.0);
    for (var dy = -3; dy <= 3; dy++) {
        for (var dx = -3; dx <= 3; dx++) {
            let d = vec2<f32>(f32(dx), f32(dy));
            let r2 = dot(d, d);
            if (r2 == 0.0 || r2 > 10.0) { continue; }
            if (height(c + vec2<i32>(dx, dy)) < z) {
                away += d / r2;
            }
        }
    }
    if (dot(away, away) < 1e-6) { return fallback; }
    return vec3<f32>(normalize(away), 0.0);
}

// Whether the tile holds voids.
fn has_voids() -> bool {
    return (g.size.w & 2u) != 0u;
}

// A cell's pieces of material: each from `a` up to `b`, none where `a` is not
// under `b`. Its bottom up to its top, less its voids; nothing outside the
// tile's cells.
struct Column {
    a: vec3<f32>,
    b: vec3<f32>,
};

fn column(c: vec2<i32>) -> Column {
    let top = height(c);
    var bottom = g.origin_pitch_floor.w;
    var v = vec4<f32>(NONE);
    if (c.x >= 0 && c.y >= 0 && c.x < i32(g.size.x) && c.y < i32(g.size.y)) {
        bottom = textureLoad(bottoms, c, 0).r;
        if (has_voids()) { v = textureLoad(voids, c, 0); }
    }
    return Column(vec3<f32>(bottom, v.y, v.w), vec3<f32>(min(v.x, top), min(v.z, top), top));
}

// Whether there is material in cell `c` at height `z`.
fn solid_at(c: vec2<i32>, z: f32) -> bool {
    let col = column(c);
    for (var k = 0; k < 3; k++) {
        if (col.a[k] < col.b[k] && col.a[k] <= z && z <= col.b[k]) { return true; }
    }
    return false;
}

// A wall's facing beneath the tops, as `wall_normal` finds it, from which of
// the cells round it have no material at its height.
fn open_normal(c: vec2<i32>, z: f32, fallback: vec3<f32>) -> vec3<f32> {
    var away = vec2<f32>(0.0);
    for (var dy = -3; dy <= 3; dy++) {
        for (var dx = -3; dx <= 3; dx++) {
            let d = vec2<f32>(f32(dx), f32(dy));
            let r2 = dot(d, d);
            if (r2 == 0.0 || r2 > 10.0) { continue; }
            if (!solid_at(c + vec2<i32>(dx, dy), z)) {
                away += d / r2;
            }
        }
    }
    if (dot(away, away) < 1e-6) { return fallback; }
    return vec3<f32>(normalize(away), 0.0);
}

// A cell's bottom, or the floor outside the tile.
fn bottom_of(c: vec2<i32>) -> f32 {
    if (c.x < 0 || c.y < 0 || c.x >= i32(g.size.x) || c.y >= i32(g.size.y)) {
        return g.origin_pitch_floor.w;
    }
    return textureLoad(bottoms, c, 0).r;
}

// A neighbour's bottom for the slope, or this cell's own across a wall.
fn joined_bottom(own: f32, c: vec2<i32>) -> f32 {
    let b = bottom_of(c);
    return select(own, b, abs(b - own) < g.top_wall.y);
}

// How much of the room below is seen at `p` (in cells) under cell `own`'s
// bottom, as `open_between` finds it over a top: between the four cells round
// it, leaving out any across a step and any with no material; all of it past
// the tile.
fn open_below_between(p: vec2<f32>, own: vec2<i32>) -> f32 {
    let q = p - 0.5;
    let c0 = vec2<i32>(floor(q));
    let t = q - floor(q);
    let b = bottom_of(own);
    var sum = 0.0;
    var weight = 0.0;
    for (var j = 0; j < 2; j++) {
        for (var i = 0; i < 2; i++) {
            let c = c0 + vec2<i32>(i, j);
            let w = select(1.0 - t.x, t.x, i == 1) * select(1.0 - t.y, t.y, j == 1);
            if (abs(bottom_of(c) - b) < g.top_wall.y) {
                sum += w * open_below_at(c);
                weight += w;
            }
        }
    }
    if (weight < 1e-4) { return open_below_at(own); }
    return sum / weight;
}

// How much of the room below a cell's bottom sees; all of it past the tile.
fn open_below_at(c: vec2<i32>) -> f32 {
    if (c.x < 0 || c.y < 0 || c.x >= i32(g.size.x) || c.y >= i32(g.size.y)) {
        return 1.0;
    }
    return textureLoad(sky_below, c, 0).r;
}

// The underside's slope at a cell, facing down, as `smooth_normal` the top's.
fn bottom_normal(c: vec2<i32>) -> vec3<f32> {
    let own = bottom_of(c);
    let p = g.origin_pitch_floor.z;
    let dx = (joined_bottom(own, c + vec2<i32>(1, 0)) - joined_bottom(own, c - vec2<i32>(1, 0))) / (2.0 * p);
    let dy = (joined_bottom(own, c + vec2<i32>(0, 1)) - joined_bottom(own, c - vec2<i32>(0, 1))) / (2.0 * p);
    return normalize(vec3<f32>(dx, dy, -1.0));
}

// Where a ray stops beneath the tops: how far along it, the cell, which way
// the face it met faces along an axis, and what it met.
struct Trace {
    found: bool,
    t: f32,
    cell: vec2<i32>,
    n: vec3<f32>,
    kind: u32,
};

// The side of cell `c` a ray along `rd` came in by at height `z`, having
// crossed the side `n` last. Through a corner it leans into the cell across
// both sides at once, and came in by the one with no material beside it: the
// cell beside `n` may hold some.
fn side_in(c: vec2<i32>, z: f32, rd: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var other = vec3<f32>(0.0, -sign(rd.y), 0.0);
    if (n.x == 0.0) {
        other = vec3<f32>(-sign(rd.x), 0.0, 0.0);
    }
    let beside_n = c + vec2<i32>(i32(n.x), i32(n.y));
    let beside_other = c + vec2<i32>(i32(other.x), i32(other.y));
    if (any(other != vec3<f32>(0.0)) && solid_at(beside_n, z) && !solid_at(beside_other, z)) {
        return other;
    }
    return n;
}

// The first of cell `c`'s material the ray meets between `p`, at `t`, where it
// came in by the face `n`, and the height `z_end` where it leaves the cell.
fn meet(c: vec2<i32>, p: vec3<f32>, z_end: f32, t: f32, rd: vec3<f32>, n: vec3<f32>) -> Trace {
    let col = column(c);
    let top = height(c);
    var out = Trace(false, 1e30, c, n, WALL);
    for (var k = 0; k < 3; k++) {
        let a = col.a[k];
        let b = col.b[k];
        if (!(a < b)) { continue; }
        if (a <= p.z && p.z <= b) {
            // In it as it comes in: by the face it came through.
            if (n.z > 0.5) {
                return Trace(true, t, c, n, select(VOID_FLOOR, TOP, b == top));
            } else if (n.z < -0.5) {
                return Trace(true, t, c, n, select(VOID_CEILING, BOTTOM, k == 0));
            }
            return Trace(true, t, c, side_in(c, p.z, rd, n), WALL);
        }
        if (rd.z < 0.0 && p.z > b && z_end <= b) {
            let tb = t + (b - p.z) / rd.z;
            if (tb < out.t) {
                out = Trace(true, tb, c, vec3<f32>(0.0, 0.0, 1.0), select(VOID_FLOOR, TOP, b == top));
            }
        }
        if (rd.z > 0.0 && p.z < a && z_end >= a) {
            let ta = t + (a - p.z) / rd.z;
            if (ta < out.t) {
                out = Trace(true, ta, c, vec3<f32>(0.0, 0.0, -1.0), select(VOID_CEILING, BOTTOM, k == 0));
            }
        }
    }
    return out;
}

// The ray, from `o2` along `rd` (cells across, millimetres up) for `span`,
// having come in by the face `n0`, through a tile with something beneath its
// tops: down the three pyramids to the first material it meets from any side.
// A square is passed in one step where the ray, across it, stays over its
// highest top, under its lowest bottom, or inside a void every column of it
// holds. `stock/beneath/trace.rs` is this, in Rust, and its tests are these.
fn trace_beneath(o2: vec3<f32>, rd: vec3<f32>, span: f32, n0: vec3<f32>) -> Trace {
    let top = i32(g.size.z) - 1;
    var level = top;
    var t = 0.0;
    var n = n0;
    // Where along it the ray last crossed a side across x, and across y.
    var crossed = vec2<f32>(-1e30);
    if (n0.x != 0.0) { crossed.x = 0.0; }
    if (n0.y != 0.0) { crossed.y = 0.0; }
    for (var step = 0; step < STEPS; step++) {
        if (t > span) { break; }
        let p = o2 + rd * t;
        // Within a hair past a side it crossed, it is taken to be past it: a
        // hair the way it goes across that side. Not across a side it has not
        // crossed, which would put a ray that crossed near a corner into the
        // cell across both, past the one beside it, which it went through.
        // Kept from the crossing, not from the face it last came onto: going
        // down onto a top just past a side, it must not fall back behind it.
        let near = (t - crossed) * abs(rd.xy) < vec2<f32>(1e-3);
        let lean = select(vec2<f32>(0.0), sign(rd.xy) * 1e-3, near);
        let s = f32(1 << u32(level));
        let c = vec2<i32>(floor((p.xy + lean) / s));
        let lo = vec2<f32>(c) * s;
        var tx = 1e30;
        var ty = 1e30;
        if (rd.x > 0.0) { tx = (lo.x + s - o2.x) / rd.x; } else if (rd.x < 0.0) { tx = (lo.x - o2.x) / rd.x; }
        if (rd.y > 0.0) { ty = (lo.y + s - o2.y) / rd.y; } else if (rd.y < 0.0) { ty = (lo.y - o2.y) / rd.y; }
        let z_end = o2.z + rd.z * min(min(tx, ty), span);
        let zlo = min(p.z, z_end);
        let zhi = max(p.z, z_end);
        if (level > 0) {
            let cc = clamp(c, vec2<i32>(0), vec2<i32>(textureDimensions(heights, level)) - 1);
            // Each of the three read only when the one before does not clear
            // the square: most squares a ray passes it passes over.
            let h = textureLoad(heights, cc, level).r;
            var clear = zlo > h;
            var b = NONE;
            if (!clear) {
                b = textureLoad(bottoms, cc, level).r;
                clear = zhi < b;
            }
            if (!clear && has_voids()) {
                let v = textureLoad(voids, cc, level);
                clear = (v.x < zlo && zhi < v.y) || (v.z < zlo && zhi < v.w);
            }
            if (!clear) {
                // Something in it may be met: down onto the highest top or up
                // to the lowest bottom first, and look closer.
                if (rd.z < 0.0 && p.z > h) {
                    t += (h - p.z) / rd.z;
                    n = vec3<f32>(0.0, 0.0, 1.0);
                } else if (rd.z > 0.0 && p.z < b) {
                    t += (b - p.z) / rd.z;
                    n = vec3<f32>(0.0, 0.0, -1.0);
                }
                level -= 1;
                continue;
            }
        } else {
            let hit = meet(c, p, z_end, t, rd, n);
            if (hit.found) { return hit; }
        }
        // Past it all: on to the next square, and wider.
        if (tx < ty) {
            t = tx;
            n = vec3<f32>(-sign(rd.x), 0.0, 0.0);
            crossed.x = t;
        } else {
            t = ty;
            n = vec3<f32>(0.0, -sign(rd.y), 0.0);
            crossed.y = t;
        }
        level = min(level + 1, top);
    }
    return Trace(false, 0.0, vec2<i32>(0), n, WALL);
}

// The colour, lit and shaded, of a top or a column's side where the ray met
// it (`up`: coming down onto the top) at `at`, in cell `cell`, having come in
// by the face `n`, looking along `dir`: as the material is drawn with nothing
// beneath it.
fn surface(cell: vec2<i32>, n: vec3<f32>, up: bool, at: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
    let o = g.origin_pitch_floor;
    var normal = n;
    if (up || n.z > 0.5) {
        normal = smooth_normal(cell);
    }
    let on_grid = vec2<f32>((at.x - o.x) / o.z + 0.5, (at.y - o.y) / o.z + 0.5);
    var seen = open_between(on_grid, cell);
    if (!up && n.z < -0.5) {
        // The stock's bottom, seen from below: what a cell's sky says is how
        // open its top is, and nothing of the material shades its underside.
        seen = 1.0;
    }
    if (!up && n.z == 0.0) {
        // A step too small to be a wall is the surface's slope, seen edge on.
        let behind = cell + vec2<i32>(i32(n.x), i32(n.y));
        let foot = height(behind);
        if (height(cell) - foot < g.top_wall.y) {
            normal = smooth_normal(cell);
        } else {
            normal = wall_normal(cell, at.z, n);
            // A wall sees what the floor at its foot sees, at its foot, and what
            // the top sees at its top. Both are read a little way out from the
            // wall along the way it faces, and blended with their neighbours as
            // a top is: a round wall is a staircase of cells, often with
            // leftover material of all heights at its foot, and read cell by
            // cell at the wall itself they would stripe it.
            let out_from = normal.xy * 2.0;
            let foot_at = on_grid + out_from;
            let foot_cell = vec2<i32>(floor(foot_at));
            let low = min(height(foot_cell), foot);
            let up_it = clamp((at.z - low) / max(height(cell) - low, 1e-6), 0.0, 1.0);
            seen = mix(
                open_between(foot_at, foot_cell),
                open_between(on_grid - out_from * 0.5, cell),
                up_it,
            );
        }
    }
    let color = code_color(cell);
    let shade = mix(1.0, seen, SKY_STRENGTH);
    return to_srgb(lit(color, g.finish, normal, -dir) * shade);
}

// A point's place on the tile's grid, in cells.
fn on_grid_of(at: vec3<f32>) -> vec2<f32> {
    let o = g.origin_pitch_floor;
    return vec2<f32>((at.x - o.x) / o.z + 0.5, (at.y - o.y) / o.z + 0.5);
}

// What a ray that stopped beneath the tops shows. A top, and a column's side
// where the cell it came from is lower, are drawn as with nothing beneath;
// the faces beneath (bottoms, the ends of voids, the walls of cavities) in
// the plain material colour, lit; a bottom shaded by how much of the room
// below it sees, as a top is by how much sky, and the side of a pocket under
// a raised bottom as a wall above is, so a pocket cut from the other side
// reads as a pocket. The ends and sides of voids are not shaded.
fn shade_beneath(hit: Trace, at: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
    let cell = hit.cell;
    var normal = hit.n;
    var seen = 1.0;
    switch hit.kind {
        case TOP: {
            return surface(cell, hit.n, true, at, dir);
        }
        case WALL: {
            let behind = cell + vec2<i32>(i32(hit.n.x), i32(hit.n.y));
            if (height(behind) < at.z) {
                return surface(cell, hit.n, false, at, dir);
            }
            normal = open_normal(cell, at.z, hit.n);
            let raised = bottom_of(behind);
            if (raised > at.z && raised < NONE) {
                // The side of a pocket cut from the other side, under a raised
                // bottom: shaded as a wall above is, upside down. At its deep
                // end it sees what the raised bottom by it sees, at its mouth
                // what its own bottom does, each read a little way out from it.
                let on_grid = on_grid_of(at);
                let out_from = normal.xy * 2.0;
                let deep_at = on_grid + out_from;
                let deep_cell = vec2<i32>(floor(deep_at));
                var deep = raised;
                let there = bottom_of(deep_cell);
                if (there < NONE) { deep = max(deep, there); }
                let mouth = bottom_of(cell);
                let down_it = clamp((deep - at.z) / max(deep - mouth, 1e-6), 0.0, 1.0);
                seen = mix(
                    open_below_between(deep_at, deep_cell),
                    open_below_between(on_grid - out_from * 0.5, cell),
                    down_it,
                );
            }
        }
        case BOTTOM: {
            normal = bottom_normal(cell);
            seen = open_below_between(on_grid_of(at), cell);
        }
        default: {}
    }
    let shade = mix(1.0, seen, SKY_STRENGTH);
    return to_srgb(lit(g.palette[5].rgb, g.finish, normal, -dir) * shade);
}

@fragment
fn fs(i: BoxOut) -> Hit {
    let o = g.origin_pitch_floor;
    // Every line of sight runs the same way when the view is orthographic, from
    // in front of all the stock.
    let eye = select(f.eye.xyz, i.world - f.sight.xyz * f.sight.w, f.sight.w > 0.0);
    let dir = normalize(i.world - eye);
    // In cells across, millimetres up: cell (i, j) spans [i, i + 1) x [j, j + 1).
    let ro = vec3<f32>((eye.x - o.x) / o.z + 0.5, (eye.y - o.y) / o.z + 0.5, eye.z);
    let rd = vec3<f32>(dir.x / o.z, dir.y / o.z, dir.z);
    let a = f32(g.core.z);

    // Where the ray is inside the box, and which face it comes in by.
    var t0 = 0.0;
    var t1 = 1e30;
    var n = vec3<f32>(0.0, 0.0, 1.0);
    let box_lo = vec3<f32>(a, a, o.w);
    let box_hi = vec3<f32>(a + f32(g.core.x), a + f32(g.core.y), g.top_wall.x);
    for (var a = 0; a < 3; a++) {
        if (abs(rd[a]) < 1e-12) {
            if (ro[a] < box_lo[a] || ro[a] > box_hi[a]) { discard; }
            continue;
        }
        let ta = (box_lo[a] - ro[a]) / rd[a];
        let tb = (box_hi[a] - ro[a]) / rd[a];
        let near = min(ta, tb);
        if (near > t0) {
            t0 = near;
            n = vec3<f32>(0.0);
            n[a] = -sign(rd[a]);
        }
        t1 = min(t1, max(ta, tb));
    }
    // The near faces leave the work to the far ones, which every ray has.
    if (t0 > t1 || distance(i.world, eye) < t1 - max(1e-3, t1 * 1e-5)) { discard; }

    // From where the ray comes into the box, so its distances stay small and
    // exact however far off the eye is; and which side of a cell boundary a point
    // on one is taken to be, leaning a hair the way the ray goes.
    let start = max(t0, 0.0);
    let o2 = ro + rd * start;
    let span = t1 - start;
    // The tile's own cells only: its apron is its neighbours' to draw.
    let first = vec2<i32>(i32(g.core.z));
    var out: Hit;
    if ((g.size.w & 1u) != 0u) {
        // Something lies beneath the tops.
        var hit = trace_beneath(o2, rd, span, n);
        if (!hit.found) { discard; }
        hit.cell = clamp(hit.cell, first, first + vec2<i32>(g.core.xy) - 1);
        let at = eye + dir * (start + hit.t);
        out.color = vec4<f32>(shade_beneath(hit, at, dir), 1.0);
        let clip = f.view_proj * vec4<f32>(at, 1.0);
        out.depth = clip.z / clip.w;
        return out;
    }
    let lean = sign(rd.xy) * 1e-3;
    let top = i32(g.size.z) - 1;
    var level = top;
    var t = 0.0;
    var dipped = false;
    var found = false;
    var up = false;
    var cell = vec2<i32>(0);
    for (var step = 0; step < STEPS; step++) {
        if (t > span) { break; }
        let p = o2 + rd * t;
        let s = f32(1 << u32(level));
        let c = vec2<i32>(floor((p.xy + lean) / s));
        let dims = vec2<i32>(textureDimensions(heights, level));
        let h = textureLoad(heights, clamp(c, vec2<i32>(0), dims - 1), level).r;
        // Where the ray leaves this square, and across which side.
        let lo = vec2<f32>(c) * s;
        var tx = 1e30;
        var ty = 1e30;
        if (rd.x > 0.0) { tx = (lo.x + s - o2.x) / rd.x; } else if (rd.x < 0.0) { tx = (lo.x - o2.x) / rd.x; }
        if (rd.y > 0.0) { ty = (lo.y + s - o2.y) / rd.y; } else if (rd.y < 0.0) { ty = (lo.y - o2.y) / rd.y; }
        if (p.z <= h) {
            // In among material: a wall if it came in sideways.
            if (level == 0) { found = true; up = dipped; cell = c; break; }
            level -= 1;
            continue;
        }
        var th = 1e30;
        if (rd.z < 0.0) { th = t + (h - p.z) / rd.z; }
        if (th < min(tx, ty)) {
            // Comes down to this square's highest before leaving it: look closer.
            t = th;
            if (level == 0) { found = true; up = true; cell = c; break; }
            dipped = true;
            level -= 1;
            continue;
        }
        // Over it all: on to the next square, and wider.
        if (tx < ty) {
            t = tx;
            n = vec3<f32>(-sign(rd.x), 0.0, 0.0);
        } else {
            t = ty;
            n = vec3<f32>(0.0, -sign(rd.y), 0.0);
        }
        dipped = false;
        level = min(level + 1, top);
    }
    if (!found) { discard; }
    cell = clamp(cell, first, first + vec2<i32>(g.core.xy) - 1);
    let at = eye + dir * (start + t);
    out.color = vec4<f32>(surface(cell, n, up, at, dir), 1.0);
    let clip = f.view_proj * vec4<f32>(at, 1.0);
    out.depth = clip.z / clip.w;
    return out;
}
