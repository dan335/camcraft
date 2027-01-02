//! A layout: material, and the parts laid out in it ([decision 0091]).
//!
//! A model is a shape alone. A layout owns its stocks and its parts: each
//! part a model and where it is in the layout's own coordinates, its
//! position, rotation and scale. A part a sheet arranges has no position of
//! its own: the sheet says where each of its copies stands. A model may be a
//! part of any number of layouts, placed as each says, and of one layout
//! any number of times ([decision 0114]). A setup holds layouts on the machine, each at a place
//! ([`LayoutPlace`]).
//!
//! Every stock is worked out from its layout's parts: a block around them,
//! or around those it names, a box placed against them, or a sheet that
//! places those that name it. So a stock is one block, the same in every
//! setup that holds its layout.
//!
//! [decision 0091]: ../../../docs/decisions/0091-layouts.md
//! [decision 0114]: ../../../docs/decisions/0114-a-model-in-a-layout-more-than-once.md

use std::borrow::Cow;
use std::collections::BTreeMap;

use camcraft_geom::mesh::Aabb;
use glam::{DVec3, dvec3};
use serde::{Deserialize, Serialize};

use super::model::{Rotation, Transform, is_one, one};
use super::{StockDef, StockSpec, is_default};
use crate::orientation::Orientation;
use crate::stand::{Stand, WHERE_IT_IS};

/// Material and the parts laid out in it.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    /// Name, unique in the job; a setup's places name it.
    pub name: String,
    /// Its parts, in order: what a setup that holds it machines, unless it
    /// says which, and the order its part is merged in.
    #[serde(default, rename = "part", skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<LayoutPart>,
    /// Its blocks of material, each named uniquely within it.
    #[serde(default, rename = "stock", skip_serializing_if = "Vec::is_empty")]
    pub stocks: Vec<StockDef>,
    /// Bridges of stock that hold its parts to the rest of the stock, which
    /// every operation of every setup that holds it leaves standing; none
    /// where not given ([`Tabs`], [decision 0120]).
    ///
    /// [decision 0120]: ../../../docs/decisions/0120-tabs-on-the-layout.md
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Tabs>,
}

impl Layout {
    /// An empty layout called `name`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            parts: Vec::new(),
            stocks: Vec::new(),
            tabs: None,
        }
    }

    /// Its parts of model `model`, each with its place in its list, in its
    /// order: none where the model is no part of it.
    pub fn parts_of<'a>(
        &'a self,
        model: &'a str,
    ) -> impl Iterator<Item = (usize, &'a LayoutPart)> + 'a {
        self.parts
            .iter()
            .enumerate()
            .filter(move |(_, p)| p.model == model)
    }

    /// Whether model `model` is one of its parts.
    pub fn holds(&self, model: &str) -> bool {
        self.parts.iter().any(|p| p.model == model)
    }

    /// Its parts' models, each once, in the order each is first a part.
    pub fn models(&self) -> impl Iterator<Item = &str> {
        self.parts
            .iter()
            .enumerate()
            .filter(|&(i, p)| !self.parts.iter().take(i).any(|q| q.model == p.model))
            .map(|(_, p)| p.model.as_str())
    }

    /// Its stock called `name`.
    pub fn stock(&self, name: &str) -> Option<&StockDef> {
        self.stocks.iter().find(|s| s.name == name)
    }

    /// Its stock called `name`, to change.
    pub fn stock_mut(&mut self, name: &str) -> Option<&mut StockDef> {
        self.stocks.iter_mut().find(|s| s.name == name)
    }

    /// The parts sheet `stock` arranges, in its order: those that name it.
    pub fn sheet_parts<'a>(&'a self, stock: &'a str) -> impl Iterator<Item = &'a LayoutPart> {
        self.parts
            .iter()
            .filter(move |p| p.sheet.as_deref() == Some(stock))
    }

    /// The parts sheet `stock` arranges, each with its place in its list, in
    /// its order.
    pub fn sheet_parts_at<'a>(
        &'a self,
        stock: &'a str,
    ) -> impl Iterator<Item = (usize, &'a LayoutPart)> {
        self.parts
            .iter()
            .enumerate()
            .filter(move |(_, p)| p.sheet.as_deref() == Some(stock))
    }

    /// How many copies of model `model` it asks for, across its parts of
    /// it, and the sheet that lays them where one part of it is a part a
    /// sheet of its arranges: none for a model that is no part of it.
    pub fn copies<'a>(&'a self, model: &'a str) -> (u32, Option<&'a str>) {
        let mut parts = self.parts_of(model).map(|(_, p)| p);
        match (parts.next(), parts.next()) {
            (Some(p), None) => match &p.sheet {
                Some(sheet) if self.stock(sheet).is_some() => (p.copies, Some(sheet.as_str())),
                _ => (p.count(), None),
            },
            (first, second) => (
                first
                    .into_iter()
                    .chain(second)
                    .chain(parts)
                    .fold(0u32, |n, p| n.saturating_add(p.count())),
                None,
            ),
        }
    }

    /// The models a block of `spec` is worked out from: those it names, or,
    /// naming none, every part; for a sheet, its parts.
    pub fn block_models<'a>(&'a self, stock: &'a StockDef) -> Vec<&'a str> {
        match &stock.spec {
            StockSpec::Arranged(_) => {
                let mut models: Vec<&str> = Vec::new();
                for p in self.sheet_parts(&stock.name) {
                    if !models.contains(&p.model.as_str()) {
                        models.push(&p.model);
                    }
                }
                models
            }
            spec => {
                let named = spec.models();
                if named.is_empty() {
                    self.models().collect()
                } else {
                    named
                }
            }
        }
    }

    /// Stop holding model `model`: every part of it goes, and every stock
    /// stops naming it. Whether it held it.
    pub fn remove_model(&mut self, model: &str) -> bool {
        let before = self.parts.len();
        self.parts.retain(|p| p.model != model);
        for s in &mut self.stocks {
            s.spec.remove_model(model);
        }
        self.parts.len() != before
    }

    /// Name model `to` wherever it names model `from`.
    pub fn rename_model(&mut self, from: &str, to: &str) {
        for p in self.parts.iter_mut().filter(|p| p.model == from) {
            p.model = to.to_string();
        }
        for s in &mut self.stocks {
            s.spec.rename_model(from, to);
        }
    }

    /// Take out its part at `index` in its list, and, where that was the
    /// last part of its model, every stock stops naming the model. The part,
    /// if there was one there.
    pub fn remove_part(&mut self, index: usize) -> Option<LayoutPart> {
        if index >= self.parts.len() {
            return None;
        }
        let part = self.parts.remove(index);
        if !self.holds(&part.model) {
            for s in &mut self.stocks {
                s.spec.remove_model(&part.model);
            }
        }
        Some(part)
    }

    /// Name sheet `to` wherever its parts name sheet `from`, for when the
    /// stock is renamed.
    pub fn rename_sheet(&mut self, from: &str, to: &str) {
        for p in self
            .parts
            .iter_mut()
            .filter(|p| p.sheet.as_deref() == Some(from))
        {
            p.sheet = Some(to.to_string());
        }
    }
}

/// Tabs: bridges of stock left standing between a layout's parts and the
/// stock round them, so a part cut free stays held ([decision 0120]).
///
/// Each tab is a bar `width` wide that runs out from a part's outline, seen
/// from above, until it meets another part or leaves its block, and stands
/// from the stock's bottom up to `height`. They go evenly round each outline,
/// about `spacing` apart and at least two to an outline; round the openings
/// through a part too only where `openings` says so.
///
/// [decision 0120]: ../../../docs/decisions/0120-tabs-on-the-layout.md
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tabs {
    /// Square-sided, or with sides at 45°.
    #[serde(default, skip_serializing_if = "is_default")]
    pub shape: TabShape,
    /// Stock left along the outline, at the tab's top, in millimetres.
    pub width: f64,
    /// How far its top is above the lowest stock left where it stands, in
    /// millimetres: the stock's bottom, or what cuts from the other side
    /// left.
    pub height: f64,
    /// About how far apart they are round each outline, in millimetres: at
    /// least two to an outline.
    pub spacing: f64,
    /// Whether the openings through a part, a window or a hole, have tabs
    /// too, to hold what is cut out of them: not unless asked, as a hole
    /// drilled or bored has nothing in it to hold.
    #[serde(default, skip_serializing_if = "is_default")]
    pub openings: bool,
}

impl Default for Tabs {
    /// Two sheet-sized tabs a foot apart, or so: 6 mm wide, 3 mm tall, every
    /// 150 mm.
    fn default() -> Self {
        Self {
            shape: TabShape::default(),
            width: 6.0,
            height: 3.0,
            spacing: 150.0,
            openings: false,
        }
    }
}

impl Tabs {
    /// Tabs as the app starts them in a job in `unit`: as
    /// [`Tabs::default`] in millimetres, round inch values in inches
    /// ([`super::starting::TABS`]).
    pub fn starting(unit: super::LengthUnit) -> Self {
        let [width, height, spacing] = super::starting::TABS.of(unit);
        Self {
            width,
            height,
            spacing,
            ..Self::default()
        }
    }
}

/// A tab's shape.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TabShape {
    /// Square-sided: the tool steps straight up onto it and straight down off it.
    #[default]
    Rectangular,
    /// Sides at 45°: the tool climbs onto it and ramps off, never plunging.
    Triangular,
}

/// One part of a layout: a model, and where it is.
///
/// Left out of its file, a part is where its model's file puts it, on no
/// sheet, one copy. The same model may be several parts of one layout, each
/// where its own transform puts it; a model a sheet arranges is a part of
/// its layout once, its copies being the sheet's to lay.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutPart {
    /// The model, by name.
    pub model: String,
    /// Where it is in the layout, from where its file puts it. A part a
    /// sheet arranges has no position: its rotation and scale only are
    /// read, and the sheet stands each copy.
    #[serde(default, skip_serializing_if = "is_default")]
    pub transform: Transform,
    /// Settings worked out from formulas, each by its place
    /// (`"transform.position.2" = "stock_height"`), as an operation's are
    /// ([`Operation::expressions`](super::Operation::expressions)).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub expressions: BTreeMap<String, String>,
    /// The sheet of its layout that arranges it, by its stock's name; none
    /// for a part that stands where its transform puts it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// How many copies of it its sheet lays: from one to
    /// [`MOST_COPIES`](super::MOST_COPIES). One, off a sheet.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub copies: u32,
    /// The turns its copies may be laid at, used instead of its sheet's: its
    /// grain, where it must run one way. `None` for the sheet's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<Rotation>,
    /// Its copies in a row or a grid, off a sheet: one copy, left out.
    #[serde(default, skip_serializing_if = "is_default")]
    pub repeat: Repeat,
}

/// A part repeated in a row along X, or in a grid, the gap apart
/// ([decision 0114]): the first copy where its transform puts it, each next
/// along X its size as it stands and the gap further on, and each next row
/// along Y the same. A copy is the part moved, never turned.
///
/// [decision 0114]: ../../../docs/decisions/0114-a-model-in-a-layout-more-than-once.md
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Repeat {
    /// How many copies along X, from 1.
    pub across: u32,
    /// How many rows of them along Y, from 1.
    pub down: u32,
    /// The space between one copy and the next, mm, 0 or more.
    pub gap: f64,
}

impl Default for Repeat {
    /// One copy, and 10 mm between copies where there are more.
    fn default() -> Self {
        Self {
            across: 1,
            down: 1,
            gap: 10.0,
        }
    }
}

impl Repeat {
    /// How many copies: across times down.
    pub fn count(&self) -> u32 {
        self.across.saturating_mul(self.down)
    }

    /// How far each copy is from the one before it along X and along Y,
    /// for a part of box `bounds` as it stands: its size and the gap.
    fn pitch(&self, bounds: &Aabb) -> DVec3 {
        let size = bounds.extent();
        dvec3(size.x + self.gap, size.y + self.gap, 0.0)
    }

    /// Where each copy of a part of box `bounds` stands, row by row along
    /// Y, each row along X: the first where the part is.
    pub fn stands(&self, bounds: &Aabb) -> Vec<Stand> {
        let pitch = self.pitch(bounds);
        (0..self.down)
            .flat_map(|row| (0..self.across).map(move |col| (col, row)))
            .map(|(col, row)| Stand {
                offset: dvec3(f64::from(col) * pitch.x, f64::from(row) * pitch.y, 0.0),
                ..Stand::NONE
            })
            .collect()
    }

    /// The box round every copy of a part of box `bounds`.
    pub fn bounds(&self, bounds: &Aabb) -> Aabb {
        let pitch = self.pitch(bounds);
        let far = dvec3(
            f64::from(self.across.saturating_sub(1)) * pitch.x,
            f64::from(self.down.saturating_sub(1)) * pitch.y,
            0.0,
        );
        Aabb {
            min: bounds.min,
            max: bounds.max + far,
        }
    }
}

impl LayoutPart {
    /// Model `model` as a part where its file puts it.
    pub fn of(model: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            transform: Transform::default(),
            expressions: BTreeMap::new(),
            sheet: None,
            copies: 1,
            turns: None,
            repeat: Repeat::default(),
        }
    }

    /// Put it on sheet `sheet`, which places it: a position or a row of
    /// copies would do nothing, and the job refuses either, so they and their
    /// formulas go, with the same edit; the sheet lays its copies.
    pub fn put_on_sheet(&mut self, sheet: &str) {
        self.sheet = Some(sheet.to_string());
        self.transform.position = [0.0; 3];
        self.repeat = Repeat::default();
        self.expressions
            .retain(|k, _| !k.starts_with("transform.position.") && !k.starts_with("repeat."));
    }

    /// Take it off its sheet: it stands where its transform puts it, one
    /// copy. How many the sheet laid and at what turns mean nothing off it,
    /// and the job refuses either, so they and their formulas go too.
    pub fn take_off_sheet(&mut self) {
        self.sheet = None;
        self.copies = 1;
        self.turns = None;
        self.expressions
            .retain(|k, _| k != "copies" && !k.starts_with("turns."));
    }

    /// How many copies of it stand: as many as it asks its sheet for, or
    /// as many as it repeats off a sheet.
    pub fn count(&self) -> u32 {
        if self.sheet.is_some() {
            self.copies
        } else {
            self.repeat.count()
        }
    }

    /// Where each of its copies stands: repeated in a row or a grid off a
    /// sheet, `bounds` the box of its body as it stands, worked out only
    /// then; otherwise as `laid` says, its sheet's copies or the one where
    /// it is. One copy is `laid` itself, so a part not repeated stands bit
    /// for bit as before.
    pub fn stands<'s>(
        &self,
        bounds: impl FnOnce() -> Option<Aabb>,
        laid: &'s [Stand],
    ) -> Cow<'s, [Stand]> {
        if self.sheet.is_some() || self.repeat.count() <= 1 {
            return Cow::Borrowed(laid);
        }
        match bounds() {
            Some(b) => Cow::Owned(self.repeat.stands(&b)),
            None => Cow::Borrowed(WHERE_IT_IS),
        }
    }

    /// Model `model` as a part sheet `sheet` arranges: one copy, turned as
    /// the sheet allows.
    pub fn on_sheet(model: impl Into<String>, sheet: impl Into<String>) -> Self {
        Self {
            sheet: Some(sheet.into()),
            ..Self::of(model)
        }
    }
}

/// Where a setup holds a layout: which way up, and where on the bed.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutPlace {
    /// The layout, by name.
    pub layout: String,
    /// Which of the layout's directions become the machine's Z and X.
    #[serde(default, skip_serializing_if = "is_default")]
    pub orientation: Orientation,
    /// Where it stands on the bed, turned, in millimetres from where it
    /// would stand at none.
    #[serde(default, skip_serializing_if = "is_default")]
    pub position: [f64; 3],
}

impl LayoutPlace {
    /// Layout `layout`, the way it was drawn, where it is.
    pub fn of(layout: impl Into<String>) -> Self {
        Self {
            layout: layout.into(),
            orientation: Orientation::default(),
            position: [0.0; 3],
        }
    }
}
