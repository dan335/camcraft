//! The proof parts: made-up parts, each built to provoke one of adaptive
//! clearing's guards, caps or fallbacks, or one question of how it cuts, and
//! a job that roughs it with 3D adaptive clearing (decision 0066). Each part
//! is made here in code and written as binary STL beside its job, so it runs
//! through the pipeline a job file does: read, loaded, run, checked.

// Heights are compared as the same values copied, never as worked out.
#![allow(
    clippy::cast_precision_loss,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use glam::{DVec2, DVec3, dvec2, dvec3};

/// A closed triangle mesh, its triangles wound so their normals face out of
/// the part.
#[derive(Debug, Default, Clone)]
pub(crate) struct Mesh {
    vertices: Vec<DVec3>,
    triangles: Vec<[u32; 3]>,
}

impl Mesh {
    /// The vertex at `p`, added.
    fn add(&mut self, p: DVec3) -> u32 {
        self.vertices.push(p);
        u32::try_from(self.vertices.len() - 1).unwrap_or(u32::MAX)
    }

    /// The quad `q`, its corners in turn, as two triangles.
    fn quad(&mut self, q: [u32; 4]) {
        self.triangles.push([q[0], q[1], q[2]]);
        self.triangles.push([q[0], q[2], q[3]]);
    }

    /// As binary STL: an 80-byte header of noughts, the count of triangles,
    /// and each triangle with a normal of noughts (readers work it out), its
    /// three corners as single floats, and no attribute bytes.
    pub(crate) fn stl(&self) -> Vec<u8> {
        let mut bytes = vec![0_u8; 80];
        let count = u32::try_from(self.triangles.len()).unwrap_or(u32::MAX);
        bytes.extend(count.to_le_bytes());
        for t in &self.triangles {
            bytes.extend([0_u8; 12]);
            for &v in t {
                let p = self.vertices[v as usize];
                for c in [p.x, p.y, p.z] {
                    #[allow(clippy::cast_possible_truncation)]
                    bytes.extend((c as f32).to_le_bytes());
                }
            }
            bytes.extend([0_u8; 2]);
        }
        bytes
    }
}

/// Boxes on a grid, standing on Z0: `xs` and `ys` the grid's lines, and each
/// cell's height from `height` at its middle; walls between cells of
/// different heights, and round the outside, each split at every height
/// there is so that the mesh meets itself edge to edge. A cell of height
/// nought is no part.
pub(crate) fn terraced(xs: &[f64], ys: &[f64], height: impl Fn(f64, f64) -> f64) -> Mesh {
    let (nx, ny) = (xs.len() - 1, ys.len() - 1);
    let at = |i: usize, j: usize| height((xs[i] + xs[i + 1]) / 2.0, (ys[j] + ys[j + 1]) / 2.0);
    let mut heights: Vec<f64> = vec![0.0];
    for i in 0..nx {
        for j in 0..ny {
            heights.push(at(i, j));
        }
    }
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    let level = |h: f64| heights.iter().position(|&z| z == h).unwrap_or(0);
    let mut mesh = Mesh::default();
    let mut index: BTreeMap<(usize, usize, usize), u32> = BTreeMap::new();
    let mut vertex = |mesh: &mut Mesh, i: usize, j: usize, k: usize| {
        *index
            .entry((i, j, k))
            .or_insert_with(|| mesh.add(dvec3(xs[i], ys[j], heights[k])))
    };
    for i in 0..nx {
        for j in 0..ny {
            let k = level(at(i, j));
            if k == 0 {
                continue;
            }
            let top = [
                vertex(&mut mesh, i, j, k),
                vertex(&mut mesh, i + 1, j, k),
                vertex(&mut mesh, i + 1, j + 1, k),
                vertex(&mut mesh, i, j + 1, k),
            ];
            mesh.quad(top);
            let under = [
                vertex(&mut mesh, i, j, 0),
                vertex(&mut mesh, i, j + 1, 0),
                vertex(&mut mesh, i + 1, j + 1, 0),
                vertex(&mut mesh, i + 1, j, 0),
            ];
            mesh.quad(under);
        }
    }
    let height_of = |i: isize, j: isize| -> f64 {
        if i < 0 || j < 0 || i as usize >= nx || j as usize >= ny {
            0.0
        } else {
            at(i as usize, j as usize)
        }
    };
    // Walls along each line of X, facing the lower side.
    for line in 0..=nx {
        for j in 0..ny {
            let (a, b) = (
                height_of(line as isize - 1, j as isize),
                height_of(line as isize, j as isize),
            );
            if a == b {
                continue;
            }
            for k in level(a.min(b))..level(a.max(b)) {
                let mut q = [
                    vertex(&mut mesh, line, j, k),
                    vertex(&mut mesh, line, j + 1, k),
                    vertex(&mut mesh, line, j + 1, k + 1),
                    vertex(&mut mesh, line, j, k + 1),
                ];
                // So wound it faces +X: turned round where +X is the higher.
                if b > a {
                    q.reverse();
                }
                mesh.quad(q);
            }
        }
    }
    // Walls along each line of Y.
    for line in 0..=ny {
        for i in 0..nx {
            let (a, b) = (
                height_of(i as isize, line as isize - 1),
                height_of(i as isize, line as isize),
            );
            if a == b {
                continue;
            }
            for k in level(a.min(b))..level(a.max(b)) {
                let mut q = [
                    vertex(&mut mesh, i, line, k),
                    vertex(&mut mesh, i + 1, line, k),
                    vertex(&mut mesh, i + 1, line, k + 1),
                    vertex(&mut mesh, i, line, k + 1),
                ];
                // So wound it faces -Y: turned round where -Y is the higher.
                if a > b {
                    q.reverse();
                }
                mesh.quad(q);
            }
        }
    }
    mesh
}

/// A body of rings round the origin, ring `i` `n` points `rings[i].0` of
/// `theta` from it at height `rings[i].1`, out from the first: closed over
/// from the middle of the first, each strip from a ring to the next, and
/// closed under from below the last.
pub(crate) fn ringed(rings: &[(&dyn Fn(f64) -> f64, f64)], n: u32) -> Mesh {
    let mut mesh = Mesh::default();
    let top = mesh.add(dvec3(0.0, 0.0, rings[0].1));
    for (radius, z) in rings {
        for k in 0..n {
            let theta = TAU * f64::from(k) / f64::from(n);
            let r = radius(theta);
            mesh.add(dvec3(r * theta.cos(), r * theta.sin(), *z));
        }
    }
    let under = mesh.add(dvec3(0.0, 0.0, rings[rings.len() - 1].1));
    let at = |ring: u32, k: u32| 1 + ring * n + k % n;
    let last = u32::try_from(rings.len() - 1).unwrap_or(0);
    for k in 0..n {
        mesh.triangles.push([top, at(0, k), at(0, k + 1)]);
        for ring in 0..last {
            mesh.triangles
                .push([at(ring, k), at(ring + 1, k), at(ring + 1, k + 1)]);
            mesh.triangles
                .push([at(ring, k), at(ring + 1, k + 1), at(ring, k + 1)]);
        }
        mesh.triangles.push([under, at(last, k + 1), at(last, k)]);
    }
    mesh
}

/// A prism of the convex outline `outline`, its corners counter-clockwise
/// seen from above, from Z0 up to `height`.
pub(crate) fn prism(outline: &[DVec2], height: f64) -> Mesh {
    let mut mesh = Mesh::default();
    let n = u32::try_from(outline.len()).unwrap_or(0);
    for p in outline {
        mesh.add(p.extend(0.0));
    }
    for p in outline {
        mesh.add(p.extend(height));
    }
    let (b, t) = (|i: u32| i % n, |i: u32| n + i % n);
    for i in 1..n.saturating_sub(1) {
        mesh.triangles.push([t(0), t(i), t(i + 1)]);
        mesh.triangles.push([b(0), b(i + 1), b(i)]);
    }
    for i in 0..n {
        mesh.quad([b(i), b(i + 1), t(i + 1), t(i)]);
    }
    mesh
}

/// The rounded box `|x/a|^p + |y/b|^p = 1`'s distance from its middle at
/// `theta`.
fn rounded(theta: f64, (a, b): (f64, f64), p: f64) -> f64 {
    ((theta.cos() / a).abs().powf(p) + (theta.sin() / b).abs().powf(p)).powf(-1.0 / p)
}

/// A tool for a proof job: a flat end mill `diameter` across, its flutes
/// `flutes` long.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tool {
    pub(crate) diameter: f64,
    pub(crate) flutes: f64,
}

/// The 6 mm flat most of the proof parts are cut with.
const SIX: Tool = Tool {
    diameter: 6.0,
    flutes: 20.0,
};

/// A proof part and its job.
pub(crate) struct Proof {
    /// Its name, its files' names.
    pub(crate) name: &'static str,
    /// What it is built to provoke.
    pub(crate) provokes: &'static str,
    /// The part.
    pub(crate) mesh: Mesh,
    /// The job's text, its model the part's STL beside it.
    pub(crate) job: String,
}

/// What a proof job's adaptive operation asks: its tool, its load and
/// stepdown, and any more of its settings, as lines of the operation.
struct Asked<'a> {
    tool: Tool,
    load: f64,
    stepdown: f64,
    more: &'a str,
}

/// A job roughing `name`'s part with 3D adaptive clearing as `asked`, from
/// `stocks`, the job's stock tables (each `[[stock]]` with its name), the
/// setup naming `stock_names`; `before`, operations cut first, as their
/// tables.
fn job(name: &str, asked: &Asked<'_>, stocks: &str, stock_names: &str, before: &str) -> String {
    let Asked {
        tool,
        load,
        stepdown,
        more,
    } = asked;
    format!(
        r#"# A proof part of decision 0066, made in code
# (crates/camcraft-session/src/proof/parts.rs): {name}.

version = 1
tolerance = 0.05

[tools.flat]
kind = "flat"
diameter = {d}
number = 1
rpm = 18000
flute_length = {f}

[[model]]
name = "part"
path = "{name}.stl"
units = "mm"

{stocks}

[[setup]]
name = "top"
models = ["part"]
stocks = [{stock_names}]
wcs = 54
post = "masso"
{before}
[[setup.operation]]
name = "rough"
strategy = "adaptive"
tool = "flat"
passes = {{ stepover = {load}, stepdown = {stepdown}, feed = 1500.0, stock_to_leave = {{ radial = 0.0, axial = 0.0 }} }}
heights = {{ clearance = {{ ref = "stock-top", offset = 6.0 }} }}
{more}
"#,
        d = tool.diameter,
        f = tool.flutes,
    )
}

/// A stock round the part, `margin` more each side in X and Y, level with
/// its top.
fn around(margin: (f64, f64)) -> String {
    format!(
        "[[stock]]\nname = \"block\"\nkind = \"around-models\"\nmargin = [{}, {}, 0.0]\n",
        margin.0, margin.1
    )
}

/// A block of stock `name`, from `lo` to `hi`, where the job's coordinates
/// say.
fn block(name: &str, lo: DVec3, hi: DVec3) -> String {
    let size = hi - lo;
    format!(
        "[[stock]]\nname = \"{name}\"\nkind = \"fixed-box\"\nsize = [{}, {}, {}]\n\
         x = {{ from = \"at\", coordinate = {} }}\ny = {{ from = \"at\", coordinate = {} }}\n\
         z = {{ from = \"at\", coordinate = {} }}\n",
        size.x, size.y, size.z, lo.x, lo.y, lo.z
    )
}

/// The load most proof parts are cut at, a quarter of the 6 mm tool.
const LOAD: f64 = 1.5;

/// Every proof part, each with its job.
pub(crate) fn all() -> Vec<Proof> {
    vec![
        rib_comb(),
        fin(),
        taper(),
        free_ring(),
        busy_level(),
        light_pocket(),
        light_outside(),
        pocket_at(
            "pocket-10",
            0.6,
            "a load of a tenth of the tool, in a plain pocket",
        ),
        pocket_at(
            "pocket-40",
            2.4,
            "a load of two fifths of the tool, in a plain pocket",
        ),
        full_pocket(),
        cavity_left(),
        full_sheet(),
        gentle_circle(),
        chorded_rounded(),
        narrow_channel(),
        tiny(),
        large(),
        slope(),
        slope_hair(),
    ]
}

/// Ribs of material standing free on a plate, between gaps the tool can
/// stand in, a tenth, a fifth and more of the load wide up to one and a half
/// loads: what the tool cannot take the load from, side by side.
fn rib_comb() -> Proof {
    let widths = [0.1, 0.2, 0.4, 0.6, 0.8, 1.0, 1.5].map(|k| k * LOAD);
    let plate = terraced(&[-50.0, 50.0], &[-25.0, 25.0], |_, _| 5.0);
    let mut stocks = block("plate", dvec3(-50.0, -25.0, 0.0), dvec3(50.0, 25.0, 5.0));
    let mut names = vec!["\"plate\"".to_string()];
    for (k, w) in widths.iter().enumerate() {
        let x = -36.0 + 12.0 * k as f64;
        let name = format!("rib{k}");
        stocks.push('\n');
        stocks.push_str(&block(
            &name,
            dvec3(x, -20.0, 5.0),
            dvec3(x + w, 20.0, 15.0),
        ));
        names.push(format!("\"{name}\""));
    }
    Proof {
        name: "rib-comb",
        provokes: "thin material: free ribs 0.1 to 1.5 loads wide; orbits, dead starts, take_small",
        mesh: plate,
        job: job(
            "rib-comb",
            &Asked {
                tool: SIX,
                load: LOAD,
                stepdown: 10.0,
                more: "",
            },
            &stocks,
            &names.join(", "),
            "",
        ),
    }
}

/// A fin of stock 0.6 mm wide, under half the load, between a tall wall and
/// the stock's edge, the length of the part.
fn fin() -> Proof {
    let mesh = terraced(&[-30.0, 25.0, 30.0], &[-20.0, 20.0], |x, _| {
        if x > 25.0 { 12.0 } else { 3.0 }
    });
    let stocks = block("block", dvec3(-36.0, -26.0, 0.0), dvec3(30.6, 26.0, 12.0));
    Proof {
        name: "fin",
        provokes: "a fin narrower than the load between a wall and the stock's edge",
        mesh,
        job: job(
            "fin",
            &Asked {
                tool: SIX,
                load: LOAD,
                stepdown: 9.0,
                more: "",
            },
            &stocks,
            "\"block\"",
            "",
        ),
    }
}

/// A strip of stock between a slanted wall and the stock's straight edge,
/// two loads wide at one end and nothing at the other.
fn taper() -> Proof {
    let mesh = prism(
        &[
            dvec2(-30.0, -20.0),
            dvec2(30.0, -20.0),
            dvec2(30.0 - 2.0 * LOAD, 20.0),
            dvec2(-30.0, 20.0),
        ],
        10.0,
    );
    Proof {
        name: "taper",
        provokes: "a strip tapering from two loads wide to nothing",
        mesh,
        job: job(
            "taper",
            &Asked {
                tool: SIX,
                load: LOAD,
                stepdown: 10.0,
                more: "",
            },
            &around((0.0, 6.0)),
            "\"block\"",
            "",
        ),
    }
}

/// A ring of stock 0.06 mm thick standing free round a round boss, left by
/// two waterline passes round it before, which it clears with rest
/// machining.
fn free_ring() -> Proof {
    let mesh = ringed(&[(&|_| 15.0, 10.0), (&|_| 15.0, 0.0)], 1024);
    let contour = |name: &str, radial: f64| {
        format!(
            "\n[[setup.operation]]\nname = \"{name}\"\nstrategy = \"contour\"\ntool = \"flat\"\n\
             passes = {{ stepdown = 10.0, feed = 1500.0, stock_to_leave = {{ radial = {radial}, axial = 0.0 }} }}\n\
             heights = {{ clearance = {{ ref = \"stock-top\", offset = 6.0 }} }}\n"
        )
    };
    let before = format!("{}{}", contour("near", 0.0), contour("far", 6.06));
    let text = job(
        "free-ring",
        &Asked {
            tool: SIX,
            load: LOAD,
            stepdown: 10.0,
            more: "rest_machining = true\nignore_stock_less_than = 0.0",
        },
        &around((14.0, 14.0)),
        "\"block\"",
        &before,
    );
    Proof {
        name: "free-ring",
        provokes: "a free ring of material 0.06 mm thick, with rest machining",
        mesh,
        job: text,
    }
}

/// Forty-two islands, 3 mm square on an 11 mm pitch, on one level.
fn busy_level() -> Proof {
    let (nx, ny) = (7, 6);
    let mut xs = vec![-4.0];
    for i in 0..nx {
        let x = 11.0 * f64::from(i) + 4.0;
        xs.extend([x, x + 3.0]);
    }
    xs.push(11.0 * f64::from(nx) + 4.0);
    let mut ys = vec![-4.0];
    for j in 0..ny {
        let y = 11.0 * f64::from(j) + 4.0;
        ys.extend([y, y + 3.0]);
    }
    ys.push(11.0 * f64::from(ny) + 4.0);
    let island = |v: f64| (v - 4.0).rem_euclid(11.0) < 3.0 && v > 4.0;
    let mesh = terraced(&xs, &ys, |x, y| {
        if island(x)
            && island(y)
            && x < 11.0 * f64::from(nx) + 4.0
            && y < 11.0 * f64::from(ny) + 4.0
        {
            12.0
        } else {
            5.0
        }
    });
    Proof {
        name: "busy-level",
        provokes: "42 islands on one level: starts, links and the route caps",
        mesh,
        job: job(
            "busy-level",
            &Asked {
                tool: SIX,
                load: LOAD,
                stepdown: 8.0,
                more: "",
            },
            &around((6.0, 6.0)),
            "\"block\"",
            "",
        ),
    }
}

/// A block 50 by 40 by 10 with a closed pocket 30 by 20 and 6 deep.
fn pocket_block() -> Mesh {
    terraced(
        &[-25.0, -15.0, 15.0, 25.0],
        &[-20.0, -10.0, 10.0, 20.0],
        |x, y| {
            if x.abs() < 15.0 && y.abs() < 10.0 {
                4.0
            } else {
                10.0
            }
        },
    )
}

/// The plain pocket at a load of 2.5% of the tool.
fn light_pocket() -> Proof {
    Proof {
        name: "light-pocket",
        provokes: "a very light load, 2.5% of the tool, in a plain pocket",
        mesh: pocket_block(),
        job: job(
            "light-pocket",
            &Asked {
                tool: SIX,
                load: 0.15,
                stepdown: 6.0,
                more: "",
            },
            &around((0.0, 0.0)),
            "\"block\"",
            "",
        ),
    }
}

/// A plain boss 30 by 20 by 6 cut round at a load of 2.5% of the tool.
fn light_outside() -> Proof {
    Proof {
        name: "light-outside",
        provokes: "a very light load, 2.5% of the tool, round a plain outside",
        mesh: terraced(&[-15.0, 15.0], &[-10.0, 10.0], |_, _| 6.0),
        job: job(
            "light-outside",
            &Asked {
                tool: SIX,
                load: 0.15,
                stepdown: 6.0,
                more: "",
            },
            &around((6.0, 6.0)),
            "\"block\"",
            "",
        ),
    }
}

/// The plain pocket at a load of `load`, for the engagement at loads between
/// the light and the whole tool.
fn pocket_at(name: &'static str, load: f64, provokes: &'static str) -> Proof {
    Proof {
        name,
        provokes,
        mesh: pocket_block(),
        job: job(
            name,
            &Asked {
                tool: SIX,
                load,
                stepdown: 6.0,
                more: "",
            },
            &around((0.0, 0.0)),
            "\"block\"",
            "",
        ),
    }
}

/// The plain pocket at a load of the whole tool.
fn full_pocket() -> Proof {
    Proof {
        name: "full-pocket",
        provokes: "a load of the whole tool, in a plain pocket",
        mesh: pocket_block(),
        job: job(
            "full-pocket",
            &Asked {
                tool: SIX,
                load: 6.0,
                stepdown: 6.0,
                more: "",
            },
            &around((0.0, 0.0)),
            "\"block\"",
            "",
        ),
    }
}

/// The plain pocket, not to machine cavities: it is left whole, a leftover
/// known by construction. At each level in it, the slab's own at Z5 and the
/// floor's at Z4, the tool reaches all of the pocket, 30 by 20, but the
/// corners its radius rounds: about 592 mm², 20 wide at its widest, about
/// its middle, X0 Y0, left as a cavity.
fn cavity_left() -> Proof {
    Proof {
        name: "cavity-left",
        provokes: "a closed pocket left as a cavity, a leftover known by construction",
        mesh: pocket_block(),
        job: job(
            "cavity-left",
            &Asked {
                tool: SIX,
                load: LOAD,
                stepdown: 6.0,
                more: "machine_cavities = false",
            },
            &around((0.0, 0.0)),
            "\"block\"",
            "",
        ),
    }
}

/// A sheet 1525 by 3050 by 12, five feet by ten, with two pockets 20 by 12
/// and 3 deep at far corners, cut with a 1/16 in bit: the simulator's cell
/// is held to its most cells, coarser than the bit asks.
fn full_sheet() -> Proof {
    let xs = [0.0, 40.0, 60.0, 1465.0, 1485.0, 1525.0];
    let ys = [0.0, 40.0, 52.0, 2998.0, 3010.0, 3050.0];
    let mesh = terraced(&xs, &ys, |x, y| {
        let near = (40.0..60.0).contains(&x) && (40.0..52.0).contains(&y);
        let far = (1465.0..1485.0).contains(&x) && (2998.0..3010.0).contains(&y);
        if near || far { 9.0 } else { 12.0 }
    });
    Proof {
        name: "full-sheet",
        provokes: "a 1/16 in bit on a full sheet: the simulator's cell capped, the stand-off",
        mesh,
        job: job(
            "full-sheet",
            &Asked {
                tool: Tool {
                    diameter: 1.5875,
                    flutes: 6.0,
                },
                load: 0.3,
                stepdown: 3.0,
                more: "",
            },
            &around((0.0, 0.0)),
            "\"block\"",
            "",
        ),
    }
}

/// A round boss 80 across, its outline 4096 chords, roughed in a closed
/// channel round it 8 mm past its outline: a gentle curve, its radius more
/// than thirteen tool radii, and a finely chorded ring.
fn gentle_circle() -> Proof {
    let mesh = ringed(&[(&|_| 40.0, 10.0), (&|_| 40.0, 0.0)], 4096);
    Proof {
        name: "gentle-circle",
        provokes: "a gentle curve, radius 13 tool radii, 4096 chords: the stay-down routes round it",
        mesh,
        job: job(
            "gentle-circle",
            &Asked {
                tool: SIX,
                load: 1.2,
                stepdown: 10.0,
                more: "boundary = { kind = \"silhouette\", containment = \"outside\", margin = 8.0 }",
            },
            &around((10.0, 10.0)),
            "\"block\"",
            "",
        ),
    }
}

/// A rounded box 80 by 60 with a rounded pocket 50 by 30 and 6 deep in its
/// top, each outline 3000 chords.
fn chorded_rounded() -> Proof {
    let pocket = |t: f64| rounded(t, (25.0, 15.0), 4.0);
    let outside = |t: f64| rounded(t, (40.0, 30.0), 6.0);
    let mesh = ringed(
        &[
            (&pocket, 4.0),
            (&pocket, 10.0),
            (&outside, 10.0),
            (&outside, 0.0),
        ],
        3000,
    );
    Proof {
        name: "chorded-rounded",
        provokes: "a rounded pocket whose outline is 3000 short chords",
        mesh,
        job: job(
            "chorded-rounded",
            &Asked {
                tool: SIX,
                load: LOAD,
                stepdown: 6.0,
                more: "",
            },
            &around((0.0, 0.0)),
            "\"block\"",
            "",
        ),
    }
}

/// A closed channel 6.6 mm wide, a tool and a little, 40 long and 15 deep.
fn narrow_channel() -> Proof {
    let mesh = terraced(
        &[-30.0, -20.0, 20.0, 30.0],
        &[-15.0, -3.3, 3.3, 15.0],
        |x, y| {
            if x.abs() < 20.0 && y.abs() < 3.3 {
                5.0
            } else {
                20.0
            }
        },
    );
    Proof {
        name: "narrow-channel",
        provokes: "a deep closed channel one tool and a little wide",
        mesh,
        job: job(
            "narrow-channel",
            &Asked {
                tool: SIX,
                load: LOAD,
                stepdown: 5.0,
                more: "",
            },
            &around((0.0, 0.0)),
            "\"block\"",
            "",
        ),
    }
}

/// A boss 15 by 12 by 5, a few tool diameters across, in a block 2 mm
/// bigger each side.
fn tiny() -> Proof {
    Proof {
        name: "tiny",
        provokes: "a part a few tool diameters across",
        mesh: terraced(&[-7.5, 7.5], &[-6.0, 6.0], |_, _| 5.0),
        job: job(
            "tiny",
            &Asked {
                tool: SIX,
                load: LOAD,
                stepdown: 5.0,
                more: "",
            },
            &around((2.0, 2.0)),
            "\"block\"",
            "",
        ),
    }
}

/// A block 200 by 150 by 8 with a plain pocket 180 by 130 and 6 deep.
fn large() -> Proof {
    let mesh = terraced(
        &[-100.0, -90.0, 90.0, 100.0],
        &[-75.0, -65.0, 65.0, 75.0],
        |x, y| {
            if x.abs() < 90.0 && y.abs() < 65.0 {
                2.0
            } else {
                8.0
            }
        },
    );
    Proof {
        name: "large",
        provokes: "a large plain pocket",
        mesh,
        job: job(
            "large",
            &Asked {
                tool: SIX,
                load: 2.0,
                stepdown: 6.0,
                more: "",
            },
            &around((0.0, 0.0)),
            "\"block\"",
            "",
        ),
    }
}

/// A cone 60 across at its foot and 10 at its top, 20 high, roughed 10 mm a
/// level with a fine stepdown of 1 mm up each slab.
fn slope() -> Proof {
    let mesh = ringed(&[(&|_| 5.0, 20.0), (&|_| 30.0, 0.0)], 720);
    Proof {
        name: "slope",
        provokes: "a slope where the fine stepdown adds levels",
        mesh,
        job: job(
            "slope",
            &Asked {
                tool: SIX,
                load: LOAD,
                stepdown: 10.0,
                more: "",
            },
            &around((6.0, 6.0)),
            "\"block\"",
            "",
        )
        .replacen(
            &format!("stepdown = {},", 10.0),
            &format!("stepdown = {}, fine_stepdown = {},", 10.0, 1.0),
            1,
        ),
    }
}

/// The cone, its fine stepdown 1.664 mm: six of them up from a level 10 mm
/// below the next fall 0.016 mm short of it, nearer than the sliver, a half
/// of the tolerance, where fine levels are counted up from below rather
/// than spaced evenly (decision 0066, stage 3).
fn slope_hair() -> Proof {
    let mut p = slope();
    p.name = "slope-hair";
    p.provokes = "fine levels counted up from below falling a hair short of the level above";
    p.job = p
        .job
        .replace(
            &format!("fine_stepdown = {},", 1.0),
            &format!("fine_stepdown = {},", 1.664),
        )
        .replace("path = \"slope.stl\"", "path = \"slope-hair.stl\"")
        .replace("parts.rs): slope.", "parts.rs): slope-hair.");
    p
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// The slopes' jobs ask for their fine stepdown: a job's numbers are
    /// written as Rust writes them, 10 for 10.0, and a replace that missed
    /// would leave it out.
    #[test]
    fn the_slopes_ask_for_a_fine_stepdown() {
        for proof in all().iter().filter(|p| p.name.starts_with("slope")) {
            assert!(proof.job.contains("fine_stepdown = "), "{}", proof.job);
        }
        let hair = all().into_iter().find(|p| p.name == "slope-hair").unwrap();
        assert!(hair.job.contains("fine_stepdown = 1.664"), "{}", hair.job);
    }

    /// Every part is closed: each edge of it is two triangles', once each
    /// way round.
    #[test]
    fn every_proof_part_is_closed() {
        for proof in all() {
            let mut edges: BTreeMap<(u32, u32), i32> = BTreeMap::new();
            for t in &proof.mesh.triangles {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    let (key, way) = if a < b { ((a, b), 1) } else { ((b, a), -1) };
                    *edges.entry(key).or_default() += way;
                }
            }
            let open = edges.values().filter(|&&n| n != 0).count();
            assert_eq!(open, 0, "{}: {open} edges not closed", proof.name);
        }
    }
}
