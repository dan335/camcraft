//! A setup: the layouts it holds on the machine, each at a place, where its
//! work zero is, and what it machines. What is a particular machine's, its
//! post, work offset and the machine itself, is a machine's
//! ([`super::JobMachine`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{FixtureDef, Layout, LayoutPlace, Locate, Operation, PointRef, is_default};

/// How a part is held and machined from one side.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    /// Name, unique in the job. Programs are named after it.
    pub name: String,
    /// The layouts it holds, each where it stands and which way up
    /// ([`LayoutPlace`], [decision 0091]): one or more, of one layout or of
    /// several, each its own way up and at its own position.
    ///
    /// [decision 0091]: ../../../docs/decisions/0091-layouts.md
    #[serde(default, rename = "place", skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<LayoutPlace>,
    /// The models it machines, by name, in the order its part is merged in,
    /// each a part of its layouts. Empty, the default, is every part, in its
    /// layout's order. The parts it does not machine stand as material,
    /// neither machined nor checked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<String>,
    /// The setup of the job, by name, whose material this one starts from:
    /// its blocks as that setup left them, not fresh blocks. Unset, the
    /// default, is fresh blocks. The setup it names holds the same layout,
    /// runs first wherever it is listed, and may itself start from another
    /// ([decision 0079]).
    ///
    /// [decision 0079]: ../../../docs/decisions/0079-material-beneath-the-top.md
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_from: Option<String>,
    /// Whether its operations are cut tool by tool where they do not depend
    /// on each other, each tool's in the order they are listed: so a tool
    /// that comes back later in the list is changed to once, where nothing
    /// between needs its cut first ([decision 0122]). Off, the default, they
    /// are cut in the order they are listed.
    ///
    /// [decision 0122]: ../../../docs/decisions/0122-group-operations-by-tool.md
    #[serde(default, skip_serializing_if = "is_default")]
    pub group_by_tool: bool,
    /// Where the work zero is.
    #[serde(default, skip_serializing_if = "is_default")]
    pub origin: Origin,
    /// Settings of its work zero worked out from formulas, each by its place
    /// (`"origin.offset.2" = "-target_height"`), as an operation's are
    /// ([`Operation::expressions`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub expressions: BTreeMap<String, String>,
    /// The clamps, screws, fences, vises and jigs standing on the table while
    /// it is cut, each where it stands in this setup ([`FixtureDef`],
    /// [decision 0080]). None, the default, is a setup as every one was
    /// before fixtures.
    ///
    /// [decision 0080]: ../../../docs/decisions/0080-fixtures.md
    #[serde(default, rename = "fixture", skip_serializing_if = "Vec::is_empty")]
    pub fixtures: Vec<FixtureDef>,
    /// Whether the stock is held down from below while it is cut: on a
    /// vacuum table, with double-sided tape or glue, or by screws through it
    /// into the spoilboard. A part cut loose is then still held, and CC121
    /// notes that it relies on it rather than failing ([decision 0123]).
    /// Off, the default, a part is held only by the stock round it, its
    /// layout's tabs and the setup's fixtures.
    ///
    /// [decision 0123]: ../../../docs/decisions/0123-workholding-checks.md
    #[serde(default, skip_serializing_if = "is_default")]
    pub held_from_below: bool,
    /// How it is lined up on the machine where it starts from another setup
    /// with the block turned over: by the block's edges, the default, or on
    /// two dowel pins in holes that setup bores ([`Locate`],
    /// [decision 0125]). Located on pins, its work zero's X and Y are where
    /// that setup's are on the machine.
    ///
    /// [decision 0125]: ../../../docs/decisions/0125-locating-a-block-turned-over.md
    #[serde(default, skip_serializing_if = "is_default")]
    pub locate: Locate,
    /// Operations, in the order they run.
    #[serde(default, rename = "operation")]
    pub operations: Vec<Operation>,
}

impl Setup {
    /// An empty setup with the usual defaults, holding no layout.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            places: Vec::new(),
            models: Vec::new(),
            starts_from: None,
            group_by_tool: false,
            origin: Origin::default(),
            expressions: BTreeMap::new(),
            fixtures: Vec::new(),
            held_from_below: false,
            locate: Locate::Edges,
            operations: Vec::new(),
        }
    }

    /// An empty setup holding layout `layout` at one place, where it is, the
    /// way it is drawn.
    pub fn holding(name: impl Into<String>, layout: impl Into<String>) -> Self {
        Self {
            places: vec![LayoutPlace::of(layout)],
            ..Self::new(name)
        }
    }

    /// It with its operations in `order`, each by its place as listed
    /// ([`Setup::group_by_tool`]): any it leaves out are put after, as
    /// listed, so none is lost.
    #[must_use]
    pub fn in_order(&self, order: &[usize]) -> Setup {
        let mut operations: Vec<Operation> = order
            .iter()
            .filter_map(|&i| self.operations.get(i).cloned())
            .collect();
        operations.extend(
            self.operations
                .iter()
                .enumerate()
                .filter(|(i, _)| !order.contains(i))
                .map(|(_, op)| op.clone()),
        );
        Setup {
            operations,
            ..self.clone()
        }
    }

    /// The layout of its first place, by name.
    pub fn layout(&self) -> Option<&str> {
        self.places.first().map(|p| p.layout.as_str())
    }

    /// Whether it holds layout `name` at any of its places.
    pub fn holds(&self, name: &str) -> bool {
        self.places.iter().any(|p| p.layout == name)
    }

    /// The models it machines of `layout`'s parts, in the order its part is
    /// merged in: those it names that are parts of it, or, naming none,
    /// every part in the layout's order.
    pub fn machined<'a>(&'a self, layout: &'a Layout) -> Vec<&'a str> {
        if self.models.is_empty() {
            layout.models().collect()
        } else {
            self.models
                .iter()
                .map(String::as_str)
                .filter(|m| layout.holds(m))
                .collect()
        }
    }

    /// Take place `k` out of it, with its settings' formulas.
    pub fn remove_place(&mut self, k: usize) {
        if k < self.places.len() {
            self.places.remove(k);
            crate::expressions::taken_out(&mut self.expressions, "place", k);
        }
    }

    /// Take model `name` out of it: out of the models it machines, and every
    /// pick on it, which nothing here could read any more and which would
    /// stop the setup running: a work zero picked on it, which goes back to
    /// the design's own zero, and its operations' faces and edges picked on
    /// it, and its surface groups' faces on it, each group kept with what is
    /// left of it. Whether it named it at all.
    pub fn take_model_out(&mut self, name: &str) -> bool {
        let before = self.clone();
        self.models.retain(|m| m != name);
        if matches!(&self.origin, Origin::Point { point, .. } if point.model == name) {
            self.origin = Origin::default();
        }
        for op in &mut self.operations {
            op.selection.faces.retain(|r| r.model != name);
            op.selection.edges.retain(|r| r.model != name);
            for g in &mut op.surfaces.groups {
                g.faces.retain(|r| r.model != name);
            }
        }
        *self != before
    }
}

/// Where a setup's work zero is.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Origin {
    /// The design's own zero, turned with the part, moved by `offset` along the
    /// setup's axes.
    ModelOrigin {
        /// Millimetres along the setup's X, Y and Z.
        #[serde(default, skip_serializing_if = "is_default")]
        offset: [f64; 3],
    },
    /// A point on the box around the setup's stock or models, as the part sits on
    /// the machine, moved by `offset`.
    BoxPoint {
        /// Which box.
        of: BoxOf,
        /// Where along X.
        x: Along,
        /// Where along Y.
        y: Along,
        /// Where along Z.
        z: Along,
        /// Millimetres along the setup's X, Y and Z.
        #[serde(default, skip_serializing_if = "is_default")]
        offset: [f64; 3],
    },
    /// A point picked on a model: a corner, the centre of a round edge, or the
    /// middle of an edge, moved by `offset`.
    Point {
        /// The point.
        point: PointRef,
        /// Millimetres along the setup's X, Y and Z.
        #[serde(default, skip_serializing_if = "is_default")]
        offset: [f64; 3],
    },
}

impl Origin {
    /// Millimetres the work zero is moved by, along the setup's axes.
    pub fn offset(&self) -> [f64; 3] {
        match self {
            Origin::ModelOrigin { offset }
            | Origin::BoxPoint { offset, .. }
            | Origin::Point { offset, .. } => *offset,
        }
    }

    /// The same work zero, moved by `to` instead.
    pub fn with_offset(mut self, to: [f64; 3]) -> Self {
        match &mut self {
            Origin::ModelOrigin { offset }
            | Origin::BoxPoint { offset, .. }
            | Origin::Point { offset, .. } => *offset = to,
        }
        self
    }

    /// The front-left corner on the bottom of box `of`, so X and Y run into
    /// the part and Z up from under it.
    pub fn corner(of: BoxOf) -> Self {
        Origin::BoxPoint {
            of,
            x: Along::Min,
            y: Along::Min,
            z: Along::Min,
            offset: [0.0; 3],
        }
    }

    /// Where a new setup's work zero is: the stock's front-left corner on its
    /// bottom, so the tool is touched off on the bed the stock stands on.
    pub fn stock_corner() -> Self {
        Self::corner(BoxOf::Stock)
    }
}

impl Default for Origin {
    /// The design's own zero, as models are drawn.
    fn default() -> Self {
        Origin::ModelOrigin { offset: [0.0; 3] }
    }
}

/// Which box an origin is placed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BoxOf {
    /// The setup's stock.
    Stock,
    /// The setup's models.
    Model,
}

/// Where along one side of a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Along {
    /// The low end: left, front or bottom.
    Min,
    /// The middle.
    Center,
    /// The high end: right, back or top.
    Max,
}

impl Along {
    /// The point along `lo..hi`.
    pub fn pick(self, lo: f64, hi: f64) -> f64 {
        match self {
            Along::Min => lo,
            Along::Center => (lo + hi) * 0.5,
            Along::Max => hi,
        }
    }
}
