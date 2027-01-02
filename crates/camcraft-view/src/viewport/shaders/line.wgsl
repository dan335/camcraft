struct LineIn {
    @location(0) a: vec3<f32>,
    @location(1) b: vec3<f32>,
    @location(2) kind: u32,
    @location(3) op: u32,
    @location(4) shade: u32,
};
struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, l: LineIn) -> LineOut {
    var out: LineOut;
    out.color = vec4<f32>(0.0);
    let kind_on = ((f.masks.x >> l.kind) & 1u) == 1u;
    let is_move = l.kind < MOVE_KINDS;
    // The one operation shown alone, if there is one; otherwise by the mask,
    // operations past its 128 always.
    let by_mask = l.op >= 128u || ((f.ops[(l.op / 32u) & 3u] >> (l.op % 32u)) & 1u) == 1u;
    let op_on = select(by_mask, l.op + 1u == f.masks.y, f.masks.y != 0u);
    // A line on a face of the block, as the grain on its underside, seen from
    // an eye: drawn a thousandth of the way to the eye, which is where it is on
    // the screen and just in front of the face it lies on. The pull below is
    // constant in depth, which seen from an eye is about a fiftieth of the way:
    // a part's floor a few millimetres over the grain would show it through.
    let on_face = ((ON_FACE_KINDS >> l.kind) & 1u) == 1u && f.sight.w <= 0.0;
    var a = l.a;
    var b = l.b;
    if (on_face) {
        a = mix(a, f.eye.xyz, 1e-3);
        b = mix(b, f.eye.xyz, 1e-3);
    }
    var ca = f.view_proj * vec4<f32>(a, 1.0);
    var cb = f.view_proj * vec4<f32>(b, 1.0);
    // Hidden, or nearer than anything is drawn: put it outside the clip volume.
    if (!kind_on || (is_move && !op_on) || (ca.z < 0.0 && cb.z < 0.0)) {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }

    // A line that passes the eye is drawn from where it is first in front of
    // it: behind, a point has no place on the screen to draw it towards.
    if (ca.z < 0.0) {
        ca = mix(ca, cb, ca.z / (ca.z - cb.z));
    } else if (cb.z < 0.0) {
        cb = mix(cb, ca, cb.z / (cb.z - ca.z));
    }

    let half = f.viewport.xy * 0.5;
    let sa = ca.xy / ca.w * half;
    let sb = cb.xy / cb.w * half;
    var dir = sb - sa;
    if (length(dir) < 1e-6) {
        dir = vec2<f32>(1.0, 0.0);
    }
    dir = normalize(dir);
    let normal = vec2<f32>(-dir.y, dir.x);

    // Two triangles: which end, which side.
    var ends = array<f32, 6>(0.0, 1.0, 1.0, 0.0, 1.0, 0.0);
    var sides = array<f32, 6>(-1.0, -1.0, 1.0, -1.0, 1.0, 1.0);
    let t = ends[vi];
    var clip = mix(ca, cb, t);
    // Each kind its own width: picks and the boundary wider, to read over the
    // part, and the work zero's axes wider still.
    var times = kind_width(l.kind);
    var color = f.colors[l.kind];
    // A move coloured by a measure: its class under it, four bits each, picks
    // its colour, and the class to look at first is drawn wide.
    let measure = f.shading.x;
    if (is_move && measure != 0u) {
        let rank = (l.shade >> (4u * (measure - 1u))) & 15u;
        let slot = min((measure - 1u) * SHADES + rank, SHADE_SLOTS - 1u);
        color = f.shades[slot];
        times = select(1.0, WIDE, ((WIDE_SHADES >> slot) & 1u) == 1u);
    }
    let width = f.viewport.z * times;
    let offset = normal * sides[vi] * width * 0.5 + dir * (t * 2.0 - 1.0) * width * 0.5;
    clip = vec4<f32>(clip.xy + offset / half * clip.w, clip.z, clip.w);
    // A cut runs exactly on the surface it follows; pull it towards the eye so the
    // surface cannot flicker through it. Scaled by w, so the pull is constant in NDC.
    // What lies under a part of the work zero's mark is pulled half as far, so
    // the mark, pulled the whole way, is always in front of it.
    if (!on_face) {
        let under = ((UNDER_KINDS >> l.kind) & 1u) == 1u;
        clip.z = clip.z - f.viewport.w * clip.w * select(1.0, 0.5, under);
    }
    out.clip = clip;
    out.color = color;
    return out;
}

@fragment
fn fs(i: LineOut) -> @location(0) vec4<f32> {
    return vec4<f32>(to_srgb(i.color.rgb), 1.0);
}
