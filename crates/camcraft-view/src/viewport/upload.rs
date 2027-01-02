//! What is uploaded of the content the viewport is given: each piece kept under
//! the key it was made under, and made again only when that changes.

use std::ops::Range;

use camcraft_geom::mesh::TriMesh;
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use glam::Vec3;
use wgpu::util::DeviceExt;

use super::content::{Content, Outline, OutlineKind, Plane};
use super::gpu::Gpu;
use super::lines::{LineInstance, line_instances, outline_instances, zero_mark_of};
use super::v3;
use camcraft_ui::plane::PlaneKind;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
}

/// Unshared vertices with a face normal each, so every triangle shades flat. Flat
/// shading shows facets, which is honest about what the engine is cutting against.
fn flat_vertices(triangles: impl Iterator<Item = [Vec3; 3]>) -> Vec<Vertex> {
    let mut out = Vec::new();
    for [a, b, c] in triangles {
        let n = (b - a).cross(c - a).normalize_or_zero().to_array();
        for p in [a, b, c] {
            out.push(Vertex {
                position: p.to_array(),
                normal: n,
            });
        }
    }
    out
}

fn mesh_triangles(mesh: &TriMesh) -> impl Iterator<Item = [Vec3; 3]> + '_ {
    (0..mesh.len())
        .filter_map(|i| mesh.triangle(i))
        .map(|t| t.map(|p| Vec3::from(v3(p))))
}

/// Vertices or lines on the GPU, drawn in the order they were given: in as many
/// buffers as they need, a device holding only so much in one (256 MiB, as the
/// app asks for its own), which a part repeated or sheeted soon passes, and one
/// over it ends the program.
pub(super) struct Items {
    buffers: Vec<(wgpu::Buffer, u32)>,
    count: u32,
}

/// How many `T` go in each buffer of at most `limit` bytes, `together` of them
/// never parted, as a triangle's vertices are not.
fn in_each<T>(limit: u64, together: usize) -> usize {
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let group = (together * std::mem::size_of::<T>()).max(1);
    (limit / group).max(1) * together
}

/// The part of `range` in the `n` items from the `start`th, counted from there.
fn overlap(range: &Range<u32>, start: u32, n: u32) -> Option<Range<u32>> {
    let from = range.start.max(start) - start;
    let to = range.end.min(start.saturating_add(n)).saturating_sub(start);
    (from < to).then_some(from..to)
}

impl Items {
    /// `data`, `together` of them never parted.
    fn new<T: bytemuck::Pod>(rs: &RenderState, label: &str, data: &[T], together: usize) -> Self {
        let each = in_each::<T>(rs.device.limits().max_buffer_size, together);
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let buffers = data
            .chunks(each)
            .map(|piece| {
                let buffer = rs
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some(label),
                        contents: bytemuck::cast_slice(piece),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                (buffer, count(piece.len()))
            })
            .collect();
        Self {
            buffers,
            count: count(data.len()),
        }
    }

    /// Triangles, by their vertices.
    fn triangles(rs: &RenderState, label: &str, vertices: &[Vertex]) -> Self {
        Self::new(rs, label, vertices, 3)
    }

    /// Lines, each an instance.
    fn lines(rs: &RenderState, label: &str, lines: &[LineInstance]) -> Self {
        Self::new(rs, label, lines, 1)
    }

    /// Every one.
    pub(super) fn all(&self) -> Range<u32> {
        0..self.count
    }

    /// Those of `range`, buffer by buffer.
    fn each(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        range: &Range<u32>,
        draw: impl Fn(&mut wgpu::RenderPass<'_>, Range<u32>),
    ) {
        let mut start = 0;
        for (buffer, n) in &self.buffers {
            if let Some(part) = overlap(range, start, *n) {
                pass.set_vertex_buffer(0, buffer.slice(..));
                draw(pass, part);
            }
            start += n;
        }
    }

    /// Draw the vertices of `range` as triangles.
    pub(super) fn draw_triangles(&self, pass: &mut wgpu::RenderPass<'_>, range: &Range<u32>) {
        self.each(pass, range, |pass, part| pass.draw(part, 0..1));
    }

    /// Draw the lines of `range`, each a quad of two triangles.
    pub(super) fn draw_lines(&self, pass: &mut wgpu::RenderPass<'_>, range: &Range<u32>) {
        self.each(pass, range, |pass, part| pass.draw(0..6, part));
    }
}

/// A highlight on the GPU: its faces and its lines, either of which may be empty.
pub(super) struct HighlightGpu {
    key: u64,
    pub(super) faces: Items,
    pub(super) lines: Items,
}

/// The part's faces tinted by what an operation does to them, on the GPU:
/// those it machines and those it avoids, either of which may be empty.
pub(super) struct TintGpu {
    key: u64,
    pub(super) machined: Items,
    pub(super) avoided: Items,
}

/// The setup's fixtures on the GPU, together: each one's vertices, in
/// order, so the one the panel lights is drawn again from its own.
pub(super) struct FixturesGpu {
    key: u64,
    pub(super) faces: Items,
    /// Each fixture's vertices among them.
    pub(super) each: Vec<Range<u32>>,
}

pub(super) struct Uploaded {
    pub(super) part: Option<(u64, Items)>,
    pub(super) fixtures: Option<FixturesGpu>,
    pub(super) tint: Option<TintGpu>,
    pub(super) selection: Option<HighlightGpu>,
    pub(super) hover: Option<HighlightGpu>,
    pub(super) ghost: Option<HighlightGpu>,
    pub(super) preview: Option<HighlightGpu>,
    pub(super) scene: Option<SceneGpu>,
    /// The stock's edges and the work zero's mark: the key they were made
    /// under, the lines, and which of them are the zero's mark.
    pub(super) outline: Option<(u64, Items, Range<u32>)>,
    /// The height planes as uploaded: each one's fill, and all their edges.
    pub(super) planes: Option<PlanesGpu>,
}

impl Uploaded {
    /// Nothing yet.
    pub(super) fn none() -> Self {
        Self {
            part: None,
            fixtures: None,
            tint: None,
            selection: None,
            hover: None,
            ghost: None,
            preview: None,
            scene: None,
            outline: None,
            planes: None,
        }
    }
}

/// A run's toolpaths and cutters on the GPU, with the key they were made under.
pub(super) struct SceneGpu {
    key: u64,
    pub(super) moves: Items,
    /// How many lines the moves up to each one make.
    pub(super) ends: Vec<u32>,
    /// One per operation, empty where the job named no tool that could be drawn.
    pub(super) cutters: Vec<Items>,
}

/// Height planes on the GPU, with the planes they were made from.
pub(super) struct PlanesGpu {
    from: Vec<Plane>,
    pub(super) fills: Vec<(PlaneKind, Items)>,
    pub(super) lines: Items,
}

/// Keep `slot`, an upload made under a key, in step with `wanted`, the key it
/// should be made under now and what from: made again by `make` when the key has
/// changed, dropped when nothing is wanted, and otherwise left as it is.
fn keep_up<K: PartialEq, W, U>(
    slot: &mut Option<U>,
    key: impl Fn(&U) -> K,
    wanted: Option<(K, W)>,
    make: impl FnOnce(K, W) -> Option<U>,
) {
    match wanted {
        Some((k, w)) if slot.as_ref().map(key).as_ref() != Some(&k) => *slot = make(k, w),
        Some(_) => {}
        None => *slot = None,
    }
}

impl Gpu {
    /// Upload whatever changed since the last frame.
    pub(super) fn upload(&mut self, rs: &RenderState, content: &Content<'_>) {
        self.upload_stock(rs, content.stock.as_ref());

        keep_up(
            &mut self.up.part,
            |p| p.0,
            content.part,
            |key, mesh| {
                let v = flat_vertices(mesh_triangles(mesh));
                Some((key, Items::triangles(rs, "camcraft part", &v)))
            },
        );

        keep_up(
            &mut self.up.fixtures,
            |f| f.key,
            content.fixtures,
            |key, fixtures| {
                let mut v = Vec::new();
                let mut each = Vec::with_capacity(fixtures.len());
                let at = |v: &Vec<Vertex>| u32::try_from(v.len()).unwrap_or(u32::MAX);
                for f in fixtures {
                    let start = at(&v);
                    v.extend(flat_vertices(mesh_triangles(&f.mesh)));
                    each.push(start..at(&v));
                }
                Some(FixturesGpu {
                    key,
                    faces: Items::triangles(rs, "camcraft fixtures", &v),
                    each,
                })
            },
        );

        keep_up(
            &mut self.up.tint,
            |t| t.key,
            content.tint,
            |key, tint| {
                let faces = |label, triangles: &[[Vec3; 3]]| {
                    Items::triangles(rs, label, &flat_vertices(triangles.iter().copied()))
                };
                Some(TintGpu {
                    key,
                    machined: faces("camcraft machined faces", &tint.machined),
                    avoided: faces("camcraft avoided faces", &tint.avoided),
                })
            },
        );

        for (slot, wanted) in [
            (&mut self.up.selection, content.selection),
            (&mut self.up.hover, content.hover),
            (&mut self.up.ghost, content.ghost),
            (&mut self.up.preview, content.preview),
        ] {
            keep_up(
                slot,
                |h| h.key,
                wanted,
                |key, h| {
                    let faces = flat_vertices(h.faces.iter().copied());
                    Some(HighlightGpu {
                        key,
                        faces: Items::triangles(rs, "camcraft picked faces", &faces),
                        lines: Items::lines(
                            rs,
                            "camcraft picked lines",
                            &outline_instances(&h.lines),
                        ),
                    })
                },
            );
        }

        if content.planes.is_empty() {
            self.up.planes = None;
        } else if self
            .up
            .planes
            .as_ref()
            .is_none_or(|p| p.from != content.planes)
        {
            let fills = content
                .planes
                .iter()
                .map(|p| {
                    let [a, b, c, d] = p.corners().map(|c| Vec3::from(v3(c)));
                    let v = flat_vertices([[a, b, c], [a, c, d]].into_iter());
                    (p.kind, Items::triangles(rs, "camcraft plane", &v))
                })
                .collect();
            let edges: Vec<Outline> = content
                .planes
                .iter()
                .flat_map(|p| {
                    let c = p.corners();
                    let next = c.into_iter().cycle().skip(1);
                    c.into_iter().zip(next).map(move |(a, b)| Outline {
                        a,
                        b,
                        kind: OutlineKind::Plane(p.kind),
                    })
                })
                .collect();
            self.up.planes = Some(PlanesGpu {
                from: content.planes.to_vec(),
                fills,
                lines: Items::lines(rs, "camcraft plane edges", &outline_instances(&edges)),
            });
        }

        keep_up(
            &mut self.up.outline,
            |o| o.0,
            content.outline,
            |key, outline| {
                let lines = outline_instances(outline);
                let zero = zero_mark_of(outline);
                Some((key, Items::lines(rs, "camcraft outline", &lines), zero))
            },
        );

        keep_up(
            &mut self.up.scene,
            |s| s.key,
            content.scene,
            |key, scene| {
                let (lines, ends) = line_instances(scene);
                Some(SceneGpu {
                    key,
                    moves: Items::lines(rs, "camcraft moves", &lines),
                    ends,
                    cutters: scene
                        .ops
                        .iter()
                        .map(|op| {
                            let v = flat_vertices(op.cutter.iter().copied());
                            Items::triangles(rs, "camcraft cutter", &v)
                        })
                        .collect(),
                })
            },
        );
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use camcraft_geom::synthetic;

    /// A buffer holds whole triangles and no more than the device's largest,
    /// and a range of them is drawn from each buffer it reaches into.
    #[test]
    fn what_passes_one_buffer_goes_on_in_the_next() {
        let most = wgpu::Limits::default().max_buffer_size;
        let each = in_each::<Vertex>(most, 3);
        assert_eq!(each % 3, 0);
        let bytes = |n: usize| (n * std::mem::size_of::<Vertex>()) as u64;
        assert!(bytes(each) <= most && bytes(each + 3) > most);

        // Ten items, four to a buffer.
        let drawn = |range: Range<u32>| -> Vec<Range<u32>> {
            [(0, 4), (4, 4), (8, 2)]
                .into_iter()
                .filter_map(|(start, n)| overlap(&range, start, n))
                .collect()
        };
        assert_eq!(drawn(0..10), [0..4, 0..4, 0..2]);
        assert_eq!(drawn(3..9), [3..4, 0..4, 0..1]);
        assert_eq!(drawn(5..7), std::slice::from_ref(&(1..3)));
        assert_eq!(drawn(4..4), []);
        assert_eq!(drawn(0..0), []);
    }

    #[test]
    fn every_triangle_becomes_three_flat_shaded_vertices() {
        let mesh = synthetic::plane(0.0, 10.0);
        let v = flat_vertices(mesh_triangles(&mesh));
        assert_eq!(v.len(), mesh.len() * 3);
        for tri in v.chunks(3) {
            // Flat: the three corners share one normal, of unit length.
            assert!(tri.iter().all(|x| x.normal == tri[0].normal));
            let n = Vec3::from(tri[0].normal);
            assert!((n.length() - 1.0).abs() < 1e-5);
            // A plane at Z=0 faces straight up or straight down.
            assert!(n.z.abs() > 0.999);
        }
    }
}
