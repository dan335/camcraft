//! Picking in the window: which slot is armed, what is under the pointer, and the
//! work that is kept between frames so the pointer can move freely over a large
//! part.
//!
//! The view picks only while a slot is armed, by its button in the
//! panel: otherwise the pointer moves over the part and a click does nothing.
//!
//! Three things are worked out once and kept until what they depend on changes:
//! the setup made ready for picking (its models' edges and points in the setup's
//! frame, redone when the setup made ready is), what the selected setup or operation's picks
//! show (redone when the job's picks, its surface groups, the tool or the setup made ready
//! change, or another group is picked into), and what the
//! thing under the pointer shows (redone when the pointer moves onto something
//! else). Everything else is done as the pointer moves: a ray cast and a look along
//! the edges on the screen.
//!
//! What the pointer hits is found in [`ray`], what a slot takes and what a click
//! does to the job in [`slots`], what the picks made show in [`shown`], what is
//! drawn for what is under the pointer in [`highlight`], and what a pick is
//! called in [`describe`].

pub mod describe;
pub mod highlight;
pub mod ray;
pub mod shown;
pub mod slots;

use std::borrow::Cow;

use camcraft_job::stand::WHERE_IT_IS;
use camcraft_job::{
    Boundary, FeatureRef, MachiningBoundary, Operation, Origin, Outline, StockToLeave,
    StrategySpec, Surfaces, ToolSpec,
};
#[cfg(all(test, feature = "ui-snapshots"))]
use eframe::egui;

use crate::document::{Document, ModelSlot, Selection, Showing, next_key};
use crate::worker::DocId;
use camcraft_ui::measure::Measure;
use camcraft_view::viewport::{Content, Highlight, PointerEvent};
use ray::{PickScene, Target};
use shown::Shown;
use slots::{Kind, PickList, Slot};

/// What the picks shown were worked out from: when any of it changes, they are
/// worked out again, and nothing else makes them. Each frame's is borrowed from
/// the job, to compare with the one kept, and copied only when they differ.
#[derive(Debug, Clone, PartialEq)]
struct ShownFrom<'a> {
    doc: DocId,
    ready: u64,
    setup: Cow<'a, str>,
    op: Option<usize>,
    origin: Cow<'a, Origin>,
    selection: Option<Cow<'a, camcraft_job::Selection>>,
    /// What the operation's boundary or outline is drawn with, besides its picks.
    drawn: Option<Drawn<'a>>,
    /// Its surface groups and the model's action, where its strategy takes
    /// them, and the group being picked into.
    surfaces: Option<Cow<'a, Surfaces>>,
    group: Option<usize>,
    tolerance: u64,
    measure: Measure,
    /// How far the part's silhouette has got: what is drawn from it is drawn
    /// again once it is cast.
    silhouette: Silhouette,
}

/// How far a made-ready setup's part's silhouette has got, cast off the window's thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Silhouette {
    Casting,
    Cast,
    Failed,
}

/// What an operation's boundary or outline is drawn with besides its picks: only
/// what its kind of strategy draws it with, so an edit to anything else (its
/// stepover, a 3D operation's heights) does not work the picks out again.
#[derive(Debug, Clone, PartialEq)]
enum Drawn<'a> {
    /// Facing: the stock's footprint, grown by its offset and each side's
    /// padding (their bits: offset, left, right, front, back).
    Face([u64; 5]),
    /// A 2D operation's outline, drawn at the heights measured from the picks
    /// when they are, with what its tool cuts beside it, which its strategy (a
    /// profile's side) and the stock it leaves decide.
    Outline {
        outline: Outline,
        from_picks: bool,
        strategy: Cow<'a, StrategySpec>,
        leave: StockToLeave,
        tool: Option<Cow<'a, ToolSpec>>,
    },
    /// A 3D operation's machining boundary, where its tool's centre may go against
    /// it, and what the tool cuts outside the part.
    Boundary {
        boundary: MachiningBoundary,
        leave: StockToLeave,
        tool: Option<Cow<'a, ToolSpec>>,
    },
    /// Nothing: a 3D operation kept to the stock.
    Nothing,
}

impl<'a> Drawn<'a> {
    /// What `op`, of `job`, draws its boundary or outline with.
    fn of(job: &'a camcraft_job::Job, op: &'a Operation) -> Self {
        let tool = || job.tool_for(op).map(Cow::Borrowed);
        if let StrategySpec::Face {
            stock_offset,
            padding_left,
            padding_right,
            padding_front,
            padding_back,
            ..
        } = op.strategy
        {
            return Drawn::Face(
                [
                    stock_offset,
                    padding_left,
                    padding_right,
                    padding_front,
                    padding_back,
                ]
                .map(f64::to_bits),
            );
        }
        let uses = op.strategy.uses();
        if uses.outline {
            Drawn::Outline {
                outline: op.outline,
                from_picks: op.heights.measured_from_selection(),
                strategy: Cow::Borrowed(&op.strategy),
                leave: op.stock_to_leave(),
                tool: tool(),
            }
        } else if uses.boundary && op.boundary.kind != Boundary::Stock {
            Drawn::Boundary {
                boundary: op.boundary,
                leave: op.stock_to_leave(),
                tool: tool(),
            }
        } else {
            Drawn::Nothing
        }
    }

    /// A copy to keep.
    fn into_owned(self) -> Drawn<'static> {
        let owned = |t: Option<Cow<'_, ToolSpec>>| t.map(|t| Cow::Owned(t.into_owned()));
        match self {
            Drawn::Face(grown) => Drawn::Face(grown),
            Drawn::Outline {
                outline,
                from_picks,
                strategy,
                leave,
                tool,
            } => Drawn::Outline {
                outline,
                from_picks,
                strategy: Cow::Owned(strategy.into_owned()),
                leave,
                tool: owned(tool),
            },
            Drawn::Boundary {
                boundary,
                leave,
                tool,
            } => Drawn::Boundary {
                boundary,
                leave,
                tool: owned(tool),
            },
            Drawn::Nothing => Drawn::Nothing,
        }
    }
}

impl ShownFrom<'_> {
    /// A copy to keep.
    fn into_owned(self) -> ShownFrom<'static> {
        ShownFrom {
            doc: self.doc,
            ready: self.ready,
            setup: Cow::Owned(self.setup.into_owned()),
            op: self.op,
            origin: Cow::Owned(self.origin.into_owned()),
            selection: self.selection.map(|s| Cow::Owned(s.into_owned())),
            drawn: self.drawn.map(Drawn::into_owned),
            surfaces: self.surfaces.map(|s| Cow::Owned(s.into_owned())),
            group: self.group,
            tolerance: self.tolerance,
            measure: self.measure,
            silhouette: self.silhouette,
        }
    }
}

/// What the view says while picking waits for a model or part moved, turned
/// or scaled to be placed.
const WAITING: &str = "Waiting for the model to be placed · Esc to stop";

/// Picking, across frames.
#[derive(Default)]
pub struct Picking {
    /// The slot a click fills, for which job.
    armed: Option<(DocId, Slot)>,
    /// What is under the pointer.
    hover: Option<Target>,
    /// A row of one of the panel's lists of picks under the pointer, this
    /// frame, and the one last shown.
    row: Option<(PickList, usize)>,
    shown_row: Option<(PickList, usize)>,
    /// A model the panel lights, for which job: a sheet's part under the
    /// pointer there, or chosen.
    lit: Option<(DocId, String)>,
    /// A fixture the panel lights, for which job: the one being edited or
    /// under the pointer there.
    lit_fixture: Option<(DocId, String)>,
    /// The showing setup, ready to pick from: for which job and which setup made ready.
    scene: Option<(DocId, u64, PickScene)>,
    /// What the selection's picks show, with the key its upload goes by.
    shown: Option<(ShownFrom<'static>, Shown, u64)>,
    /// What the thing under the pointer shows, with its upload key.
    hovered: Option<(Target, Highlight, u64)>,
    /// What could be picked into the armed slot, drawn faintly: for which job,
    /// setup made ready and slot, with its upload key.
    ghost: Option<(DocId, u64, Slot, Highlight, u64)>,
    /// What the selection shows of itself ([`highlight::chosen`]): for which
    /// job, setup made ready and selection, with its upload key.
    chosen: Option<(DocId, u64, Selection, Highlight, u64)>,
    /// The job whose view draws a model or part moved before it is placed
    /// ([`Document::stand_in_drawn`]): nothing is picked from it, nor shown
    /// picked, until it is placed, as what could be picked is where it was.
    waiting: Option<DocId>,
    /// Where the view is in the window, as of the last frame. Only the snapshot
    /// harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    view: Option<egui::Rect>,
}

impl Picking {
    /// Start filling `slot` of job `doc`.
    pub fn arm(&mut self, doc: DocId, slot: Slot) {
        self.armed = Some((doc, slot));
    }

    /// Stop filling whatever is being filled.
    pub fn disarm(&mut self) {
        self.armed = None;
    }

    /// The slot being filled in job `doc`, if any.
    pub fn armed(&self, doc: DocId) -> Option<&Slot> {
        self.armed
            .as_ref()
            .filter(|(d, _)| *d == doc)
            .map(|(_, s)| s)
    }

    /// What the selection's picks show, in job `doc`.
    pub fn shown(&self, doc: DocId) -> Option<&Shown> {
        self.shown
            .as_ref()
            .filter(|(from, ..)| from.doc == doc)
            .map(|(_, s, _)| s)
    }

    /// Click face `face` of `model`, at the middle of its first triangle, into
    /// the armed slot of `doc`, as a click in the view does, once the scene is
    /// laid out: a slot one click fills is done after it. Whether anything
    /// changed. Only the snapshot harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn click_face_for_snapshot(&mut self, doc: &mut Document, model: &str, face: u32) -> bool {
        let scene = self
            .scene
            .as_ref()
            .filter(|(d, ..)| *d == doc.id)
            .map(|(.., s)| s);
        let (Some(scene), Some(slot)) = (scene, self.armed(doc.id).cloned()) else {
            return false;
        };
        let Some(body) = scene.model(model).map(ray::PickModel::body) else {
            return false;
        };
        let at = body
            .topology()
            .faces()
            .get(face as usize)
            .and_then(|f| f.triangles.first())
            .and_then(|&t| body.mesh().triangle(t as usize))
            .map(|[a, b, c]| (a + b + c) / 3.0)
            .map(|p| glam::DVec3::from_array(camcraft_engine::setup::features::unplaced(body, p)))
            .unwrap_or_default();
        let t = Target::Face {
            model: model.to_string(),
            face,
            at,
        };
        let tolerance = doc.job.tolerance;
        let current = |r: &FeatureRef, kind: Kind| {
            kind.find(scene.model(&r.model)?.body(), r, tolerance).ok()
        };
        let changed = slots::apply(doc, &slot, &t, current);
        if changed && slot.single() {
            self.disarm();
        }
        changed
    }

    /// Click edge `edge` of `model` into the armed slot of `doc`, as a click in the
    /// view does, once the scene is laid out. Whether anything changed. Only the
    /// snapshot harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn click_edge_for_snapshot(&mut self, doc: &mut Document, model: &str, edge: u32) -> bool {
        let scene = self
            .scene
            .as_ref()
            .filter(|(d, ..)| *d == doc.id)
            .map(|(.., s)| s);
        let (Some(scene), Some(slot)) = (scene, self.armed(doc.id).cloned()) else {
            return false;
        };
        let Some(body) = scene.model(model).map(ray::PickModel::body) else {
            return false;
        };
        let at = body
            .topology()
            .edge_middle(body.mesh(), edge)
            .map(|p| glam::DVec3::from_array(camcraft_engine::setup::features::unplaced(body, p)))
            .unwrap_or_default();
        let t = slots::widen(
            scene,
            &slot,
            Target::Edge {
                model: model.to_string(),
                edge,
                at,
            },
        );
        let tolerance = doc.job.tolerance;
        let current = |r: &FeatureRef, kind: Kind| {
            kind.find(scene.model(&r.model)?.body(), r, tolerance).ok()
        };
        slots::apply(doc, &slot, &t, current)
    }

    /// What is lit as under the pointer, if anything. Only the snapshot
    /// harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn hovered_for_snapshot(&self) -> Option<&Target> {
        self.hovered.as_ref().map(|(t, ..)| t)
    }

    /// Where the view is in the window: the snapshot harness keeps it up to date.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn view_for_snapshot(&mut self, rect: egui::Rect) {
        self.view = Some(rect);
    }

    /// The highest round rim in the showing setup, as the point of it nearest
    /// `eye` and its centre, in the setup's frame, and where the view is. Only the
    /// snapshot harness asks.
    #[cfg(all(test, feature = "ui-snapshots"))]
    pub fn rim_for_snapshot(
        &self,
        eye: glam::DVec3,
    ) -> Option<(glam::DVec3, glam::DVec3, egui::Rect)> {
        let (_, _, scene) = self.scene.as_ref()?;
        scene
            .models
            .iter()
            .flat_map(|m| m.copies.iter().map(move |copy| (m, copy)))
            .flat_map(|(m, copy)| {
                let t = m.body().topology();
                t.edges()
                    .iter()
                    .zip(&copy.edges)
                    .filter_map(|(e, pts)| match e.circle() {
                        Some(c) if c.full && c.radius > 2.0 => {
                            // A chord's middle, on the side facing the eye.
                            let near = pts
                                .windows(2)
                                .filter_map(|w| match w {
                                    [a, b] => Some((*a + *b) / 2.0),
                                    _ => None,
                                })
                                .min_by(|x, y| x.distance(eye).total_cmp(&y.distance(eye)))?;
                            Some((near, copy.to_setup(c.center)))
                        }
                        _ => None,
                    })
            })
            .max_by(|x, y| x.1.z.total_cmp(&y.1.z))
            .zip(self.view)
            .map(|((rim, centre), view)| (rim, centre, view))
    }

    /// Show the pick in row `i` of the panel's `list` as under the pointer.
    /// The panel is drawn after the view is worked out, so this shows from the
    /// next frame: whether that frame is needed, because the row is a new one.
    pub fn hover_row(&mut self, list: PickList, i: usize) -> bool {
        self.row = Some((list, i));
        self.shown_row != self.row
    }

    /// Light every copy of model `name` of job `doc` as under the pointer, as
    /// the panel lights it, or none. Asked every frame, so what it lit goes
    /// as soon as the panel lights nothing; shown from the next frame, as
    /// [`hover_row`](Self::hover_row): whether that frame is needed, because
    /// what is lit changed.
    pub fn light_model(&mut self, doc: DocId, name: Option<String>) -> bool {
        let lit = name.map(|n| (doc, n));
        let changed = self.lit != lit;
        self.lit = lit;
        changed
    }

    /// Light fixture `name` of job `doc` in the view, as the panel lights it,
    /// or none: asked every frame, as [`light_model`](Self::light_model) is.
    /// Whether what is lit changed.
    pub fn light_fixture(&mut self, doc: DocId, name: Option<String>) -> bool {
        let lit = name.map(|n| (doc, n));
        let changed = self.lit_fixture != lit;
        self.lit_fixture = lit;
        changed
    }

    /// Whether picking in job `doc` waits for a model or part drawn moved to
    /// be placed: nothing is picked from the view until it is. Only the tests
    /// ask; the view hears it in its hint ([`Picking::decorate`]).
    #[cfg(test)]
    pub fn waiting(&self, doc: DocId) -> bool {
        self.waiting == Some(doc)
    }

    /// Esc: stop picking. Whether anything was being picked.
    pub fn escape(&mut self) -> bool {
        self.armed.take().is_some()
    }

    /// Bring everything up to date with `doc`, the job showing, before the frame
    /// is drawn.
    pub fn refresh(&mut self, doc: Option<&Document>, m: Measure) {
        let Some(doc) = doc else {
            *self = Self::default();
            return;
        };
        if let Some((d, slot)) = &self.armed
            && (*d != doc.id || !slot.still_valid(doc))
        {
            self.armed = None;
        }

        // What the view shows, laid out, ready to pick from: the setup
        // showing, or the layout or model shown alone.
        let showing = doc.showing();
        let laid = showing.as_ref().and_then(|showing| {
            let ready = doc.shown_state()?.ready.as_ref()?;
            let prepared = ready.prepared.as_ref().ok()?;
            Some((showing, ready.key, prepared, ready.silhouette()))
        });
        // A model or part drawn moved before it is placed is drawn where
        // what could be picked of it is not yet: picking waits for it.
        self.waiting = doc.stand_in_drawn().then_some(doc.id);
        let laid = laid.filter(|_| self.waiting.is_none());
        let Some((showing, ready, prepared, silhouette)) = laid else {
            self.scene = None;
            self.chosen = None;
            self.shown = None;
            self.hovered = None;
            self.hover = None;
            return;
        };
        // The setup showing, whose picks are shown: none for a layout or a
        // model alone.
        let setup = match showing {
            Showing::Setup(s) => Some(s.as_str()),
            Showing::Layout(_) | Showing::Model(_) => None,
        };
        if self
            .scene
            .as_ref()
            .is_none_or(|(d, k, _)| (*d, *k) != (doc.id, ready))
        {
            // Its layouts' parts, each placed where its layout puts it: any
            // of them may be picked, machined or not. One on a sheet never
            // laid stands nowhere yet. A model alone is its file's, as the
            // one layout of its name holds it.
            let layouts = match showing {
                Showing::Setup(setup) => doc
                    .setup(setup)
                    .map(|s| doc.job.layouts_of(s))
                    .unwrap_or_default(),
                Showing::Layout(l) => doc.job.layout(l).into_iter().collect(),
                Showing::Model(_) => Vec::new(),
            };
            let mut loaded: Vec<_> = layouts
                .iter()
                .flat_map(|l| {
                    l.parts.iter().enumerate().filter_map(|(i, p)| {
                        let (model, bvh) = doc.part_slot(&l.name, i, p)?.loaded()?;
                        let stands = doc
                            .part_stands_shown(&l.name, p, model.bounds)?
                            .into_owned();
                        Some((
                            l.name.clone(),
                            i,
                            p.model.clone(),
                            model.clone(),
                            bvh.clone(),
                            stands,
                        ))
                    })
                })
                .collect();
            if let Showing::Model(name) = showing
                && let Some((model, bvh)) = doc.models.get(name).and_then(ModelSlot::loaded)
            {
                loaded.push((
                    name.clone(),
                    0,
                    name.clone(),
                    model.clone(),
                    bvh.clone(),
                    WHERE_IT_IS.to_vec(),
                ));
            }
            // Where a click would stand each box and cylinder, drawn there.
            let fixtures = setup
                .and_then(|setup| doc.setup(setup))
                .map(|s| {
                    s.fixtures
                        .iter()
                        .filter_map(|f| {
                            let outline = camcraft_view::fixtures::outline_about_middle(f)?;
                            Some((f.name.clone(), outline))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let scene = PickScene::new(prepared, loaded, fixtures);
            self.scene = Some((doc.id, ready, scene));
            self.hovered = None;
            self.hover = None;
        }
        let Some((_, _, scene)) = &self.scene else {
            return;
        };

        // What could be picked in, while parts are being picked.
        match self
            .armed(doc.id)
            .filter(|s| matches!(s, Slot::Models { .. }))
        {
            None => self.ghost = None,
            Some(slot)
                if self
                    .ghost
                    .as_ref()
                    .is_none_or(|(d, k, s, ..)| (*d, *k, s) != (doc.id, ready, slot)) =>
            {
                let h = highlight::ghosts(scene, slot);
                self.ghost = Some((doc.id, ready, slot.clone(), h, next_key()));
            }
            Some(_) => {}
        }

        // What the selection shows of itself: not while the cut is played,
        // which has the view to itself.
        if doc.simulating() {
            self.chosen = None;
        } else if self
            .chosen
            .as_ref()
            .is_none_or(|(d, k, s, ..)| (*d, *k, s) != (doc.id, ready, &doc.selection))
        {
            let h = highlight::chosen(scene, &doc.selection);
            self.chosen = Some((doc.id, ready, doc.selection.clone(), h, next_key()));
        }

        // The selection's picks: the setup's work zero, or an operation's faces and
        // edges, when they belong to the setup showing.
        let op = match &doc.selection {
            Selection::Setup(s) if Some(s.as_str()) == setup => Some(None),
            Selection::Operation(s, i) if Some(s.as_str()) == setup => Some(Some(*i)),
            _ => None,
        };
        // The surface group being picked into, of the operation selected.
        let group = match self.armed(doc.id) {
            Some(Slot::GroupFaces {
                setup: s,
                op: o,
                group,
                ..
            }) if Some(s.as_str()) == setup && op == Some(Some(*o)) => Some(*group),
            _ => None,
        };
        let from = op.and_then(|op| {
            let setup = setup?;
            let s = doc.setup(setup)?;
            let operation = op.and_then(|i| s.operations.get(i));
            Some(ShownFrom {
                doc: doc.id,
                ready,
                setup: Cow::Borrowed(setup),
                op,
                origin: Cow::Borrowed(&s.origin),
                selection: operation.map(|o| Cow::Borrowed(&o.selection)),
                drawn: operation.map(|o| Drawn::of(&doc.job, o)),
                surfaces: operation
                    .filter(|o| o.strategy.uses().surfaces)
                    .map(|o| Cow::Borrowed(&o.surfaces)),
                group,
                tolerance: doc.job.tolerance.to_bits(),
                measure: m,
                silhouette: match &silhouette {
                    Ok(None) => Silhouette::Casting,
                    Ok(Some(_)) => Silhouette::Cast,
                    Err(_) => Silhouette::Failed,
                },
            })
        });
        match from {
            None => self.shown = None,
            Some(from) if self.shown.as_ref().is_none_or(|(f, ..)| *f != from) => {
                let shown = shown::shown(
                    doc,
                    (&from.setup, from.op, from.group),
                    (prepared, silhouette),
                    scene,
                    m,
                );
                self.shown = Some((from.into_owned(), shown, next_key()));
            }
            Some(_) => {}
        }

        // What is under the pointer, or under it in the panel's list.
        self.shown_row = self.row.take();
        let row = self.shown_row.and_then(|(list, i)| {
            let (from, ..) = self.shown.as_ref()?;
            let operation = doc.operation(&from.setup, from.op?)?;
            let r = list.of(operation)?.get(i)?;
            // A trace's edges as the chain they run on along; a chamfer's
            // as the loop, or the chain where there is none; others' loops.
            let curves = operation.strategy.uses().curves;
            row_target(scene, doc, r, list.kind()).map(|t| match curves {
                Some(camcraft_job::Curves::Traced) => slots::whole_chain(scene, t),
                Some(camcraft_job::Curves::Chamfered) => slots::whole_run(scene, t),
                _ => slots::whole_loop(scene, t),
            })
        });
        // Then a model the panel lights, on every copy, as hovering it whole
        // in the view lights it.
        let lit = self
            .lit
            .as_ref()
            .filter(|(d, name)| *d == doc.id && scene.model(name).is_some())
            .map(|(_, name)| Target::Model {
                model: name.clone(),
            });
        let under = row.or(lit).or_else(|| self.hover.clone());
        match under {
            None => self.hovered = None,
            Some(t) if self.hovered.as_ref().is_none_or(|(h, ..)| *h != t) => {
                let h = highlight::hovered(scene, &t);
                self.hovered = Some((t, h, next_key()));
            }
            Some(_) => {}
        }
    }

    /// Add what picking draws, and says, to what the view draws for job `doc`.
    /// An operation's picks, and its faces tinted by what it does to them,
    /// show only while its geometry is being looked at, `geometry`; a setup's
    /// work zero, whenever the setup is selected.
    pub fn decorate<'a>(&'a self, doc: DocId, geometry: bool, content: &mut Content<'a>) {
        if self.waiting == Some(doc) && self.armed(doc).is_some() {
            content.hint = Some(WAITING);
            return;
        }
        if self.scene.as_ref().is_none_or(|(d, ..)| *d != doc) {
            return;
        }
        let shown = self
            .shown
            .as_ref()
            .filter(|(f, ..)| f.doc == doc && (f.op.is_none() || geometry));
        content.selection = shown.map(|(_, s, key)| (*key, &s.highlight)).or_else(|| {
            let (.., h, key) = self.chosen.as_ref().filter(|(d, ..)| *d == doc)?;
            Some((*key, h))
        });
        content.tint = shown.and_then(|(_, s, key)| Some((*key, s.tint.as_ref()?)));
        content.hover = self.hovered.as_ref().map(|(_, h, key)| (*key, h));
        content.ghost = self
            .ghost
            .as_ref()
            .filter(|(d, ..)| *d == doc)
            .map(|(.., h, key)| (*key, h));
        // The fixture being placed, or the one the panel lights.
        let lit = match self.armed(doc) {
            Some(Slot::PlaceFixture { fixture, .. }) => Some(fixture),
            _ => self
                .lit_fixture
                .as_ref()
                .filter(|(d, _)| *d == doc)
                .map(|(_, name)| name),
        };
        content.fixture_lit = lit.and_then(|name| {
            let (_, fixtures) = content.fixtures?;
            fixtures.iter().position(|f| f.name == *name)
        });
        if let Some(slot) = self.armed(doc) {
            content.hint = Some(slot.hint());
            // What is picked is the part: show it, and not the material over it;
            // and not the fixtures either, but while one is being placed among
            // them.
            content.view.part = true;
            content.stock = None;
            content.view.fixtures = matches!(slot, Slot::PlaceFixture { .. });
        }
    }

    /// Where the pointer is over the view this frame, for job `doc`: what is under
    /// it, and what a click there does. Only an armed slot picks. Whether anything
    /// changed that needs the view drawn again.
    pub fn pointer(&mut self, doc: &mut Document, event: Option<PointerEvent>) -> bool {
        let scene = self
            .scene
            .as_ref()
            .filter(|(d, ..)| *d == doc.id)
            .map(|(.., s)| s);
        let (Some(scene), Some(slot)) = (scene, self.armed(doc.id).cloned()) else {
            let changed = self.hover.is_some();
            self.hover = None;
            return changed;
        };
        let target = event
            .and_then(|e| scene.pick(e.ray, e.sight, &e.projector, e.pos, slot.accept()))
            .map(|t| slots::widen(scene, &slot, t));
        let changed = target != self.hover;
        self.hover.clone_from(&target);

        let Some(t) = target.filter(|_| event.is_some_and(|e| e.clicked)) else {
            return changed;
        };
        let tolerance = doc.job.tolerance;
        let current = |r: &FeatureRef, kind: Kind| {
            kind.find(scene.model(&r.model)?.body(), r, tolerance).ok()
        };
        if slots::apply(doc, &slot, &t, current) && slot.single() {
            self.armed = None;
        }
        true
    }
}

/// Where a saved pick is now, as if it were under the pointer.
fn row_target(scene: &PickScene, doc: &Document, r: &FeatureRef, kind: Kind) -> Option<Target> {
    let index = kind
        .find(scene.model(&r.model)?.body(), r, doc.job.tolerance)
        .ok()?;
    let (model, at) = (r.model.clone(), glam::DVec3::from_array(r.at));
    Some(match kind {
        Kind::Face => Target::Face {
            model,
            face: index,
            at,
        },
        Kind::Edge => Target::Edge {
            model,
            edge: index,
            at,
        },
    })
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;
    use camcraft_job::{Height, HeightRef, ProfileSide};

    /// The picks are worked out again only for an edit to what draws them: not a
    /// 3D operation's angle or heights, but its boundary; and a 2D operation's
    /// heights once they are measured from its picks.
    #[test]
    fn picks_are_worked_out_again_only_for_what_draws_them() {
        let mut doc = crate::test_jobs::untitled(1, camcraft_job::LengthUnit::Mm);
        let setup = doc.job.setups[0].name.clone();
        doc.add_operation(&setup, StrategySpec::Parallel { angle: 0.0 });
        doc.add_operation(
            &setup,
            StrategySpec::Profile {
                side: ProfileSide::Outside,
                conventional: false,
            },
        );
        let job = doc.job.clone();
        let mut parallel = job.setups[0].operations[0].clone();
        parallel.boundary.kind = Boundary::Silhouette;
        let profile = job.setups[0].operations[1].clone();
        let drawn = |op: &Operation| Drawn::of(&job, op).into_owned();
        let from_picks = Some(Height {
            reference: HeightRef::Selection,
            offset: 0.0,
        });

        let mut turned = parallel.clone();
        turned.strategy = StrategySpec::Parallel { angle: 45.0 };
        turned.heights.top = from_picks;
        assert_eq!(drawn(&parallel), drawn(&turned));
        let mut kept_in = parallel.clone();
        kept_in.boundary.margin = 2.0;
        assert_ne!(drawn(&parallel), drawn(&kept_in));

        let mut measured = profile.clone();
        measured.heights.top = from_picks;
        assert_ne!(drawn(&profile), drawn(&measured));
        let mut inside = profile.clone();
        inside.strategy = StrategySpec::Profile {
            side: ProfileSide::Inside,
            conventional: false,
        };
        assert_ne!(drawn(&profile), drawn(&inside));
    }
}
