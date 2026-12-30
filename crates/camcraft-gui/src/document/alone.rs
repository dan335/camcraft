//! What the view shows ([decision 0091], [decision 0093]): a setup, as it
//! stands its layouts at its places, or one of its operations in it; a
//! layout alone in its own coordinates, its blocks and every part; or a model
//! alone, as its file has it.
//!
//! What is shown is kept, not worked out from the selection each frame:
//! selecting a thing with a shape shows it (a stock or a part its layout, an
//! operation its setup), and selecting anything else (the job, a variable, a
//! group, an NC program) leaves the view as it was. Every selection goes
//! through [`Document::select`], which settles both, so the panel and the
//! view cannot come apart. A setup left is paused: nothing plays unseen.
//!
//! A layout or a model shown alone is laid out as a setup of its own would
//! be, holding it at one place the way it is drawn, from its own zero, so
//! that the view draws it, and picking picks from it, as from a setup.
//!
//! [decision 0091]: ../../../../docs/decisions/0091-layouts.md
//! [decision 0093]: ../../../../docs/decisions/0093-what-is-shown.md

use std::borrow::Cow;

use camcraft_engine::setup::Bodies;
use camcraft_job::stand::{Stand, WHERE_IT_IS};
use camcraft_job::{Job, Layout, LayoutPart, LayoutPlace, Origin, Setup, StockDef};

use super::{Document, Ready, Selection, SetupState, SetupView};

/// What the view shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Showing {
    /// A setup, by name, with every place.
    Setup(String),
    /// A layout, by name, alone in its own coordinates.
    Layout(String),
    /// A model, by name, alone as its file has it.
    Model(String),
}

/// What is selected and shown, as it was, to put back: a choice in the tree
/// put off while a field is still typed in ([`Document::put_back`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    selection: Selection,
    active: Option<String>,
    shown: Option<Showing>,
    shown_op: Option<usize>,
}

impl Chosen {
    /// What was selected.
    pub fn selection(&self) -> &Selection {
        &self.selection
    }
}

/// A layout or a model laid out to be shown alone.
#[derive(Debug)]
pub struct Alone {
    /// What it shows: a layout or a model.
    pub showing: Showing,
    /// What it was laid out from: the job made to lay it out, and each of
    /// its parts' models as loaded, by where it is held, with where its
    /// copies stand; laid out again when any of it changes.
    from: (Job, Vec<(usize, Vec<Stand>)>),
    /// It laid out, and how it is looked at, as a setup's state has them.
    pub state: SetupState,
}

impl Alone {
    /// The job made to lay it out: one setup holding it at one place.
    pub(super) fn job(&self) -> &Job {
        &self.from.0
    }

    /// That job, and its state to change.
    pub(super) fn job_and_state(&mut self) -> (&Job, &mut SetupState) {
        (&self.from.0, &mut self.state)
    }
}

impl Showing {
    /// What `selection` shows, where it has a shape: a setup (an operation,
    /// a fixture or a machine's setup its setup), a layout (a stock or a part its layout) or a model; with
    /// the operation, for an operation.
    pub fn of(selection: &Selection) -> Option<(Self, Option<usize>)> {
        match selection {
            Selection::Setup(s) | Selection::Fixture(s, _) | Selection::OutputSetup(_, s) => {
                Some((Self::Setup(s.clone()), None))
            }
            Selection::Operation(s, i) => Some((Self::Setup(s.clone()), Some(*i))),
            Selection::Model(m) => Some((Self::Model(m.clone()), None)),
            Selection::Layout(l) | Selection::Stock(l, _) | Selection::Part(l, _) => {
                Some((Self::Layout(l.clone()), None))
            }
            Selection::Job
            | Selection::Variables
            | Selection::Variable(_)
            | Selection::Models
            | Selection::Layouts
            | Selection::Setups
            | Selection::Outputs
            | Selection::Output(_) => None,
        }
    }
}

impl Document {
    /// Select `selection`, the one way anything is selected: its panel is
    /// shown, and, where it has a shape, the view shows it ([`Showing::of`]);
    /// otherwise the view stays on what it showed.
    pub fn select(&mut self, selection: Selection) {
        if let Some((showing, op)) = Showing::of(&selection) {
            self.show(showing, op);
        }
        self.playhead_to(&selection);
        self.selection = selection;
    }

    /// Show `showing` in the view, operation `op` of it for a setup. A setup
    /// shown is the one in hand ([`Document::active`]); a setup left is
    /// paused, so nothing plays unseen, and is shown again where it was left.
    fn show(&mut self, showing: Showing, op: Option<usize>) {
        if let Showing::Setup(s) = &showing {
            self.active = Some(s.clone());
        }
        if self.shown.as_ref() != Some(&showing)
            && let Some(Showing::Setup(left)) = &self.shown
            && let Some(state) = self.setups.get_mut(left)
        {
            state.view.transport.playing = false;
        }
        self.shown = Some(showing);
        self.shown_op = op;
    }

    /// What is selected and shown now, to put back.
    pub fn chosen(&self) -> Chosen {
        Chosen {
            selection: self.selection.clone(),
            active: self.active.clone(),
            shown: self.shown.clone(),
            shown_op: self.shown_op,
        }
    }

    /// Put back what was selected and shown, `chosen`.
    pub fn put_back(&mut self, chosen: Chosen) {
        let Chosen {
            selection,
            active,
            shown,
            shown_op,
        } = chosen;
        self.selection = selection;
        self.active = active;
        self.shown = shown;
        self.shown_op = shown_op;
    }

    /// What the view shows now, as last selected: a setup, a layout or a
    /// model.
    pub fn showing(&self) -> Option<Showing> {
        self.shown.clone()
    }

    /// The setup the view shows, if it shows one rather than a layout or a
    /// model alone.
    pub fn shown_setup(&self) -> Option<&str> {
        match &self.shown {
            Some(Showing::Setup(s)) => Some(s),
            _ => None,
        }
    }

    /// The operation of setup `name` the view shows, if it shows one of its:
    /// the last operation of it selected, until something else with a shape
    /// is.
    pub fn shown_operation(&self, name: &str) -> Option<usize> {
        self.shown_op.filter(|_| self.shown_setup() == Some(name))
    }

    /// What the view shows, said as its caption says it: `Setup top ›
    /// 2. finish`, `Layout board`, `Model bracket`; and what selecting it
    /// again selects.
    pub fn shown_caption(&self) -> Option<(String, Selection)> {
        Some(match self.shown.as_ref()? {
            Showing::Setup(s) => match self
                .shown_operation(s)
                .and_then(|i| Some((i, self.operation(s, i)?)))
            {
                Some((i, op)) => (
                    format!("Setup {s} \u{203a} {}. {}", i + 1, op.name),
                    Selection::Operation(s.clone(), i),
                ),
                None => (format!("Setup {s}"), Selection::Setup(s.clone())),
            },
            Showing::Layout(l) => (format!("Layout {l}"), Selection::Layout(l.clone())),
            Showing::Model(m) => (format!("Model {m}"), Selection::Model(m.clone())),
        })
    }

    /// What the view shows, where it has been renamed from `from` to `to`.
    pub(super) fn rename_shown(&mut self, from: &Showing, to: Showing) {
        if self.shown.as_ref() == Some(from) {
            self.shown = Some(to.clone());
        }
        for (s, _) in &mut self.alone_views {
            if s == from {
                *s = to.clone();
            }
        }
        if let Some(a) = &mut self.alone
            && a.showing == *from
        {
            a.showing = to;
        }
    }

    /// The operation shown of setup `setup`, which has moved from `from` to
    /// `to` among its operations, with the others closing up and making room.
    pub(super) fn reorder_shown(&mut self, setup: &str, from: usize, to: usize) {
        if self.shown_setup() == Some(setup)
            && let Some(k) = &mut self.shown_op
        {
            *k = super::moved_index(*k, from, to);
        }
    }

    /// Keep what the view shows on something that exists: a setup, a layout
    /// or a model gone, it shows the setup in hand; an operation gone, its
    /// setup.
    pub(super) fn tidy_shown(&mut self) {
        let there = match &self.shown {
            Some(Showing::Setup(s)) => self.setup(s).is_some(),
            Some(Showing::Layout(l)) => self.job.layout(l).is_some(),
            Some(Showing::Model(m)) => self.job.model(m).is_some(),
            None => false,
        };
        if !there {
            self.shown = self.active.clone().map(Showing::Setup);
            self.shown_op = None;
        }
        if let Some(s) = self.shown_setup()
            && let Some(i) = self.shown_op
            && self.operation(s, i).is_none()
        {
            self.shown_op = None;
        }
    }

    /// How the view looks at `showing`, to keep its camera while something
    /// else is shown: a setup's, or a layout's or a model's, laid out alone
    /// now or kept from when it last was.
    pub fn view_of_mut(&mut self, showing: &Showing) -> Option<&mut SetupView> {
        match showing {
            Showing::Setup(name) => self.setups.get_mut(name).map(|s| &mut s.view),
            alone => {
                if self.alone.as_ref().is_some_and(|a| a.showing == *alone) {
                    return self.alone.as_mut().map(|a| &mut a.state.view);
                }
                self.alone_views
                    .iter_mut()
                    .find(|(s, _)| s == alone)
                    .map(|(_, v)| v)
            }
        }
    }

    /// The state of what the view shows: the setup's, or the layout's or
    /// model's laid out alone, once it is.
    pub fn shown_state(&self) -> Option<&SetupState> {
        match self.showing()? {
            Showing::Setup(s) => self.setups.get(&s),
            other => self
                .alone
                .as_ref()
                .filter(|a| a.showing == other)
                .map(|a| &a.state),
        }
    }

    /// Lay out the layout or model shown alone, where what it is laid out
    /// from has changed; or let it go, where a setup is shown. Asked every
    /// frame, so it builds only the little job it is laid out from to
    /// compare.
    pub fn refresh_alone(&mut self) {
        let showing = self.showing();
        let made = match &showing {
            Some(Showing::Layout(l)) => self.layout_alone(l),
            Some(Showing::Model(m)) => self.model_alone(m),
            _ => None,
        };
        let (Some(showing), Some(job)) = (showing, made) else {
            self.keep_alone_view();
            return;
        };
        let Some(layout) = job.layouts.first() else {
            self.keep_alone_view();
            return;
        };
        let blocks = matches!(showing, Showing::Layout(_));
        // Each part's model as loaded, and where its copies stand.
        let loaded: Vec<(usize, Vec<Stand>)> = layout
            .parts
            .iter()
            .enumerate()
            .map(|(i, p)| match self.alone_body(&showing, i, p) {
                Some((model, body)) => (model, self.alone_stands(&showing, p, body).into_owned()),
                None => (0, Vec::new()),
            })
            .collect();
        let from = (job, loaded);
        if self
            .alone
            .as_ref()
            .is_some_and(|a| a.showing == showing && a.from == from)
        {
            return;
        }
        let (job, _) = &from;
        let bodies = {
            let parts = job.layouts.first().map_or(&[][..], |l| &l.parts);
            let name = job.layouts.first().map_or("", |l| l.name.as_str());
            Bodies::default().and_standing(
                name,
                parts.iter().enumerate().filter_map(|(i, p)| {
                    let (_, body) = self.alone_body(&showing, i, p)?;
                    Some((
                        i,
                        p.model.as_str(),
                        body,
                        self.alone_stands(&showing, p, body),
                    ))
                }),
            )
        };
        let ready = Ready::alone(job, &bodies, blocks);
        // The same thing laid out again keeps how it is looked at; another
        // is looked at as it was when it was last shown.
        if self.alone.as_ref().is_some_and(|a| a.showing != showing) {
            self.keep_alone_view();
        }
        let view = match self.alone.take() {
            Some(a) => a.state.view,
            None => self
                .alone_views
                .iter()
                .position(|(s, _)| *s == showing)
                .map(|i| self.alone_views.swap_remove(i).1)
                .unwrap_or_default(),
        };
        let state = SetupState {
            ready: Some(ready),
            view,
            ..SetupState::new(&self.keep)
        };
        self.alone = Some(Alone {
            showing,
            from,
            state,
        });
    }

    /// Let the layout or model laid out alone go, keeping how it was looked
    /// at for when it is shown again.
    fn keep_alone_view(&mut self) {
        if let Some(a) = self.alone.take() {
            self.alone_views.retain(|(s, _)| *s != a.showing);
            self.alone_views.push((a.showing, a.state.view));
        }
    }

    /// The job that lays layout `name` out alone: one setup holding it at
    /// one place the way it is drawn, its work zero the models' own.
    fn layout_alone(&self, name: &str) -> Option<Job> {
        let layout = self.job.layout(name)?.clone();
        Some(self.alone_job(layout))
    }

    /// The job that lays model `name` out alone, as its file has it: a
    /// layout of it alone, with a block round it that is not drawn, held as
    /// a layout alone is.
    fn model_alone(&self, name: &str) -> Option<Job> {
        self.job.model(name)?;
        let mut layout = Layout::new(name);
        layout.parts.push(LayoutPart::of(name));
        layout.stocks.push(StockDef {
            expressions: Default::default(),
            name: name.to_string(),
            material: None,
            spec: Default::default(),
        });
        Some(self.alone_job(layout))
    }

    /// A job of `layout` alone, held by one setup at one place the way it is
    /// drawn, its work zero the models' own, with the models its parts are.
    fn alone_job(&self, layout: Layout) -> Job {
        let mut setup = Setup::new(layout.name.clone());
        setup.places = vec![LayoutPlace::of(layout.name.clone())];
        setup.origin = Origin::ModelOrigin { offset: [0.0; 3] };
        Job {
            tolerance: self.job.tolerance,
            unit: self.job.unit,
            models: self
                .job
                .models
                .iter()
                .filter(|m| layout.holds(&m.name))
                .cloned()
                .collect(),
            layouts: vec![layout],
            setups: vec![setup],
            ..Job::default()
        }
    }

    /// Part `p` of what is shown alone, `showing`, as drawn: its model's
    /// body, placed where the layout puts it, or, for a model alone, as its
    /// file has it, or its stand-in while it is placed again
    /// ([`Document::keep_stand_ins`]); with where it is held, to tell when it
    /// is loaded again or stood in for otherwise.
    fn alone_body(
        &self,
        showing: &Showing,
        index: usize,
        p: &LayoutPart,
    ) -> Option<(usize, &camcraft_geom::topology::Body)> {
        let (_, body, _) = match showing {
            Showing::Layout(l) => self.drawn_part(l, index, p)?,
            _ => self.drawn_model(&p.model)?,
        };
        Some((std::ptr::from_ref(body) as usize, body))
    }

    /// Where the copies of part `p`, of body `body`, stand in what is shown
    /// alone, `showing`: as its layout's sheet lays them or its row or grid
    /// repeats them, or, for a model alone, where it is.
    fn alone_stands(
        &self,
        showing: &Showing,
        p: &LayoutPart,
        body: &camcraft_geom::topology::Body,
    ) -> Cow<'_, [Stand]> {
        match showing {
            Showing::Layout(l) => p.stands(
                || body.mesh().bounds(),
                self.stands_shown(l, &p.model).unwrap_or(&[]),
            ),
            _ => Cow::Borrowed(WHERE_IT_IS),
        }
    }
}
