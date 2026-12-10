//! What the view shows ([decision 0091]): a setup, as it stands its layouts
//! at its places; or, while a layout is chosen, or one of its stocks or
//! parts, that layout alone in its own coordinates, its blocks and every
//! part; or, while a model is chosen, that model alone, as its file has it.
//!
//! A layout or a model shown alone is laid out as a setup of its own would
//! be, holding it at one place the way it is drawn, from its own zero, so
//! that the view draws it, and picking picks from it, as from a setup.
//!
//! [decision 0091]: ../../../../docs/decisions/0091-layouts.md

use std::sync::Arc;

use camcraft_core::arrange::{Stand, WHERE_IT_IS};
use camcraft_core::job::{Job, Layout, LayoutPart, LayoutPlace, Origin, Setup, StockDef};
use camcraft_core::setup::Bodies;

use super::{Document, Ready, Selection, SetupState};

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

impl Document {
    /// What the view shows now: the layout or model chosen, alone, else the
    /// setup it shows.
    pub fn showing(&self) -> Option<Showing> {
        match &self.selection {
            Selection::Model(m) if self.job.model(m).is_some() => Some(Showing::Model(m.clone())),
            Selection::Layout(l) | Selection::Stock(l, _) | Selection::Part(l, _)
                if self.job.layout(l).is_some() =>
            {
                Some(Showing::Layout(l.clone()))
            }
            _ => self.active.clone().map(Showing::Setup),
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
            self.alone = None;
            return;
        };
        let Some(layout) = job.layouts.first() else {
            self.alone = None;
            return;
        };
        let blocks = matches!(showing, Showing::Layout(_));
        // Each part's model as loaded, and where its copies stand.
        let loaded: Vec<(usize, Vec<Stand>)> = layout
            .parts
            .iter()
            .map(|p| {
                let model = self.alone_body(&showing, p).map_or(0, |m| m.0);
                let stands = self.alone_stands(&showing, &p.model).to_vec();
                (model, stands)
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
                parts.iter().filter_map(|p| {
                    let (_, body) = self.alone_body(&showing, p)?;
                    Some((
                        p.model.as_str(),
                        body,
                        self.alone_stands(&showing, &p.model),
                    ))
                }),
            )
        };
        let ready = Ready::alone(job, &bodies, blocks);
        // The same thing laid out again keeps how it is looked at.
        let view = self
            .alone
            .take()
            .filter(|a| a.showing == showing)
            .map(|a| a.state.view)
            .unwrap_or_default();
        self.alone = Some(Alone {
            showing,
            from,
            state: SetupState {
                ready: Some(ready),
                view,
                ..SetupState::default()
            },
        });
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

    /// Part `p` of what is shown alone, `showing`, loaded: its model's body,
    /// placed where the layout puts it, or, for a model alone, as its file
    /// has it; with where it is held, to tell when it is loaded again.
    fn alone_body(
        &self,
        showing: &Showing,
        p: &LayoutPart,
    ) -> Option<(usize, &camcraft_geom::topology::Body)> {
        let model = match showing {
            Showing::Layout(l) => self.part_slot(l, p)?.model()?,
            _ => self.models.get(&p.model)?.model()?,
        };
        Some((Arc::as_ptr(model) as usize, &model.body))
    }

    /// Where the copies of model `model` stand in what is shown alone,
    /// `showing`: as its layout's sheet lays them, or, for a model alone,
    /// where it is.
    fn alone_stands(&self, showing: &Showing, model: &str) -> &[Stand] {
        match showing {
            Showing::Layout(l) => self.stands_shown(l, model).unwrap_or(&[]),
            _ => WHERE_IT_IS,
        }
    }
}
