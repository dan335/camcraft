//! Moving and copying things from one place in the job to another, as the
//! tree's drag and drop and its *Move to* and *Copy to* menus do
//! ([decision 0094]): a stock, or a model laid in a layout, to another
//! layout; a layout placed in a setup; an operation to another place or
//! setup; and the job's setups, layouts and models put in another order.
//!
//! Each is one step to undo, named for what it did ("move stock block to
//! layout board 2"), where the two jobs alone would name it otherwise (a
//! stock deleted here and added there). Each says why not, in words to show,
//! where it would leave a job that cannot be read, or lose what the job says.
//!
//! [decision 0094]: ../../../../docs/decisions/0094-tree-groups-and-drag-and-drop.md

use camcraft_job::{LayoutPlace, StockSpec, starting};

use super::{Document, Level, Selection, edit, free, layouts::place_gap};

/// Why a layout cannot be placed in a setup yet: its blocks are measured
/// once its models are loaded and placed.
pub const PLACE_WAITS: &str = "the models are still loading: it is placed clear of the setup's blocks once they can be measured";

/// Whether a thing is moved, or a copy of it made where it is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carry {
    Move,
    Copy,
}

impl Carry {
    fn verb(self) -> &'static str {
        match self {
            Carry::Move => "move",
            Carry::Copy => "copy",
        }
    }
}

impl Document {
    // ---- stocks ---------------------------------------------------------------

    /// Why stock `stock` of layout `from` cannot be moved, or copied where
    /// `carry` says so, to layout `to`, if it cannot: it is that layout's
    /// already; a box around or against models names one `to` does not hold,
    /// which it could not be around there; or, moved, a sheet lays models of
    /// `from`, which would be left naming a sheet their layout has not.
    pub fn stock_move_refused(
        &self,
        from: &str,
        stock: &str,
        to: &str,
        carry: Carry,
    ) -> Option<String> {
        let (Some(source), Some(target)) = (self.job.layout(from), self.job.layout(to)) else {
            return Some(format!("there is no layout '{from}' or '{to}'"));
        };
        let Some(s) = source.stock(stock) else {
            return Some(format!("layout '{from}' has no stock '{stock}'"));
        };
        if from == to && carry == Carry::Move {
            return Some(format!("it is a stock of layout '{to}' already"));
        }
        let missing: Vec<String> = s
            .spec
            .models()
            .into_iter()
            .filter(|m| !target.holds(m))
            .map(str::to_string)
            .collect();
        if let Some(who) = edit::listed("model", &missing) {
            let verb = if missing.len() == 1 { "is" } else { "are" };
            return Some(format!(
                "it is around {who}, which {verb} not in layout '{to}': lay {} there first",
                if missing.len() == 1 { "it" } else { "them" }
            ));
        }
        let laid: Vec<String> = source.sheet_parts(stock).map(|p| p.model.clone()).collect();
        if carry == Carry::Move
            && let Some(who) = edit::listed("model", &laid)
        {
            return Some(format!(
                "sheet '{stock}' lays {who} of layout '{from}': take {} off it first, or copy \
                 the sheet",
                if laid.len() == 1 { "it" } else { "them" }
            ));
        }
        None
    }

    /// Move stock `stock` of layout `from` to layout `to`, or put a copy of it
    /// there, where `carry` says, before its stock `at` or after its last:
    /// under its own name where `to` has no stock of it, else the next free
    /// one, a copy's as a duplicate's is. A sheet's copy lays none of the
    /// models, each of which a sheet lays once. Refused, and why, as
    /// [`Document::stock_move_refused`] says. One step to undo; the stock it
    /// became is chosen. Its name.
    pub fn move_stock(
        &mut self,
        (from, stock): (&str, &str),
        (to, at): (&str, Option<usize>),
        carry: Carry,
    ) -> Result<String, String> {
        if let Some(why) = self.stock_move_refused(from, stock, to, carry) {
            return Err(why);
        }
        self.checkpoint();
        let Some(source) = self.job.layout_mut(from) else {
            return Err(format!("there is no layout '{from}'"));
        };
        let Some(i) = source.stocks.iter().position(|s| s.name == stock) else {
            return Err(format!("layout '{from}' has no stock '{stock}'"));
        };
        let mut moved = match carry {
            Carry::Move => source.stocks.remove(i),
            Carry::Copy => source
                .stocks
                .get(i)
                .cloned()
                .ok_or_else(|| stock.to_string())?,
        };
        let Some(target) = self.job.layout_mut(to) else {
            return Err(format!("there is no layout '{to}'"));
        };
        let taken = target.stocks.iter().map(|s| s.name.as_str());
        moved.name = match carry {
            Carry::Move => next_free(stock, taken),
            Carry::Copy if target.stock(stock).is_none() => stock.to_string(),
            Carry::Copy => free(&format!("{stock} copy"), taken),
        };
        let name = moved.name.clone();
        let at = at.unwrap_or(target.stocks.len()).min(target.stocks.len());
        target.stocks.insert(at, moved);
        self.select(Selection::Stock(to.to_string(), name.clone()));
        self.step_called(
            format!("{} stock {stock} to layout {to}", carry.verb()),
            Some(Selection::Stock(to.to_string(), name.clone())),
        );
        Ok(name)
    }

    // ---- models laid in layouts -----------------------------------------------

    /// Why the model laid in layout `from` at `index` in its list cannot be
    /// moved, or copied, to layout `to`, if it cannot: a model a sheet
    /// arranges is a part of its layout once, so `to` may not hold the model
    /// already where either it or the model's part there is on a sheet.
    pub fn laid_move_refused(&self, from: &str, index: usize, to: &str) -> Option<String> {
        let (Some(source), Some(target)) = (self.job.layout(from), self.job.layout(to)) else {
            return Some(format!("there is no layout '{from}' or '{to}'"));
        };
        let Some(part) = source.parts.get(index) else {
            return Some(format!("layout '{from}' has no such model"));
        };
        let model = &part.model;
        let stays_on_sheet = part.sheet.as_ref().is_some_and(|sheet| {
            target
                .stock(sheet)
                .is_some_and(|s| matches!(s.spec, StockSpec::Arranged(_)))
        });
        let theirs_on_sheet = target.parts_of(model).any(|(_, p)| p.sheet.is_some());
        (target.holds(model) && (stays_on_sheet || theirs_on_sheet)).then(|| {
            format!(
                "layout '{to}' has model '{model}' already, and a sheet lays it: a sheet lays a \
                 model once, so give its part there more copies"
            )
        })
    }

    /// Move the model laid in layout `from` at `index` in its list to layout
    /// `to`, or lay it there too, where `carry` says, standing in `to` as it
    /// stood in `from`: its position, rotation, scale and formulas go with
    /// it. On a sheet `to` has not, it stands where its transform puts it,
    /// one copy, as when its sheet is removed. A copy off a sheet into a
    /// layout that lays its model already is set clear of its parts as
    /// Duplicate sets one ([`Document::clear_of_parts`]), where they are
    /// loaded. Moved, it leaves `from` as
    /// *Take out of layout* takes it: where it was `from`'s last part of its
    /// model, `from`'s stocks stop naming the model, and a setup that holds
    /// `from` and not `to` stops naming it, and says so in the log. Refused,
    /// and why, as [`Document::laid_move_refused`] says. One step to undo;
    /// the model as `to` lays it is chosen.
    pub fn move_laid(
        &mut self,
        (from, index): (&str, usize),
        to: &str,
        carry: Carry,
    ) -> Result<(), String> {
        if let Some(why) = self.laid_move_refused(from, index, to) {
            return Err(why);
        }
        self.checkpoint();
        let Some(mut laid) = self
            .job
            .layout(from)
            .and_then(|l| l.parts.get(index))
            .cloned()
        else {
            return Err(format!("layout '{from}' has no such model"));
        };
        let model = laid.model.clone();
        let mut said = Vec::new();
        if let Some(sheet) = laid.sheet.clone() {
            let kept = self
                .job
                .layout(to)
                .and_then(|l| l.stock(&sheet))
                .is_some_and(|s| matches!(s.spec, StockSpec::Arranged(_)));
            if !kept {
                laid.take_off_sheet();
                said.push(format!(
                    "Layout '{to}' has no sheet '{sheet}': it stands where its transform puts \
                     it, one copy."
                ));
            }
        }
        // A copy beside the parts of its model the layout lays already, set
        // clear of them as Duplicate sets it: placed again from its model.
        let mut placed_as_was = true;
        if carry == Carry::Copy
            && laid.sheet.is_none()
            && self.job.layout(to).is_some_and(|l| l.holds(&model))
            && let Some(own) = self.part_model(from, index).map(|m| m.bounds)
            && let Some(x) = self.clear_of_parts(to, own, laid.transform.position[0])
        {
            laid.transform.position[0] = x;
            laid.expressions
                .retain(|k, _| !k.starts_with("transform.position."));
            placed_as_was = false;
        }
        let Some(target) = self.job.layout_mut(to) else {
            return Err(format!("there is no layout '{to}'"));
        };
        target.parts.push(laid);
        let added = target.parts.len() - 1;
        let from_key = (from.to_string(), index);
        let to_key = (to.to_string(), added);
        // As placed and being placed, it is the same model in the same place:
        // nothing is placed again.
        match carry {
            Carry::Move => {
                if let Some(l) = self.job.layout_mut(from) {
                    l.remove_part(index);
                }
                let left = self.job.layout(from).is_some_and(|l| l.holds(&model));
                let losing: Vec<String> = self
                    .job
                    .setups
                    .iter()
                    .filter(|s| !left && s.holds(from) && !s.holds(to))
                    .map(|s| s.name.clone())
                    .collect();
                let holders: Vec<String> = self
                    .job
                    .setups
                    .iter()
                    .filter(|s| s.holds(from))
                    .map(|s| s.name.clone())
                    .collect();
                for setup in &holders {
                    self.keep_to_places(setup);
                }
                if let Some(slot) = self.parts.remove(&from_key) {
                    self.parts.insert(to_key.clone(), slot);
                }
                if let Some(key) = self.placing.remove(&from_key) {
                    self.placing.insert(to_key, key);
                }
                // The parts after it come one place nearer the front.
                let later = |(l, i): &(String, usize)| {
                    (l == from && *i > index).then(|| (l.clone(), i - 1))
                };
                super::layouts::rekey(&mut self.parts, later);
                super::layouts::rekey(&mut self.placing, later);
                if let Some(who) = edit::listed("Setup", &losing) {
                    let (holds, machines) = if losing.len() == 1 {
                        ("cuts", "cuts")
                    } else {
                        ("cut", "cut")
                    };
                    said.push(format!(
                        "{who} {holds} no layout with it now, so no longer {machines} it."
                    ));
                }
            }
            Carry::Copy if placed_as_was => {
                if let Some(slot) = self.parts.get(&from_key).cloned() {
                    self.parts.insert(to_key.clone(), slot);
                }
                if let Some(key) = self.placing.get(&from_key).cloned() {
                    self.placing.insert(to_key, key);
                }
            }
            Carry::Copy => {}
        }
        let done = match carry {
            Carry::Move => "Moved",
            Carry::Copy => "Copied",
        };
        let mut log = format!("{done} model '{model}' from layout '{from}' to layout '{to}'.");
        for s in said {
            log += " ";
            log += &s;
        }
        self.note(Level::Info, log);
        let at = Selection::Part(to.to_string(), added);
        self.select(at.clone());
        self.step_called(
            format!("{} model {model} to layout {to}", carry.verb()),
            Some(at),
        );
        Ok(())
    }

    // ---- a layout placed in a setup --------------------------------------------

    /// Why layout `layout` cannot be placed in setup `setup` now, if it
    /// cannot: a model of it, or of a layout the setup stands, is still
    /// loading or being placed, so its blocks cannot be measured and there is
    /// nowhere known to put it clear of them.
    pub fn place_refused(&self, setup: &str, layout: &str) -> Option<String> {
        let Some(s) = self.setup(setup) else {
            return Some(format!("there is no setup '{setup}'"));
        };
        if self.job.layout(layout).is_none() {
            return Some(format!("there is no layout '{layout}'"));
        }
        let mut held = s.places.iter().map(|p| p.layout.as_str());
        let waiting = held.any(|l| !self.layout_loaded(l)) || !self.layout_loaded(layout);
        waiting.then(|| PLACE_WAITS.to_string())
    }

    /// Whether every model layout `layout` lays is loaded and placed where
    /// it lays it, so that its blocks can be measured.
    fn layout_loaded(&self, layout: &str) -> bool {
        self.job.layout(layout).is_some_and(|l| {
            l.parts.iter().enumerate().all(|(i, p)| {
                matches!(
                    self.part_slot(&l.name, i, p),
                    Some(super::ModelSlot::Ready(..))
                )
            })
        })
    }

    /// Place layout `layout` in setup `setup`, as *Add place* does with the
    /// setup's own: the way up its file has it, after its other places,
    /// moved along X so that its blocks stand [`place_gap`] clear of the
    /// setup's rightmost block, at a whole millimetre or a sixteenth of an
    /// inch, or where it is drawn
    /// where the setup stands nothing yet. A setup that names the models it
    /// machines names the new layout's too, so they are machined as the
    /// setup's others are. Refused, and why, as [`Document::place_refused`]
    /// says. One step to undo; the setup is chosen and the view fits it
    /// again. The place's index.
    pub fn place_layout(&mut self, setup: &str, layout: &str) -> Result<usize, String> {
        if let Some(why) = self.place_refused(setup, layout) {
            return Err(why);
        }
        self.checkpoint();
        let Some(index) = self.setup_index(setup) else {
            return Err(format!("there is no setup '{setup}'"));
        };
        let before = self.setup_parts(setup);
        let Some(s) = self.job.setups.get_mut(index) else {
            return Err(format!("there is no setup '{setup}'"));
        };
        let others = s.places.len();
        s.places.push(LayoutPlace::of(layout));
        let unit = self.job.unit;
        // Clear of every block the setup stands; a layout with no block to
        // measure (no model, or no stock) beside them.
        let boxes = self.place_boxes(index);
        let right = boxes
            .iter()
            .take(others)
            .flatten()
            .map(|b| b.max.x)
            .reduce(f64::max);
        let own = boxes.get(others).copied().flatten();
        let x = match (right, own) {
            (Some(right), Some(own)) => {
                starting::rounded_up(right - own.min.x + place_gap(unit), unit)
            }
            (Some(right), None) => starting::rounded_up(right + place_gap(unit), unit),
            (None, _) => 0.0,
        };
        if let Some(p) = self
            .job
            .setups
            .get_mut(index)
            .and_then(|s| s.places.get_mut(others))
        {
            p.position[0] = x;
        }
        let added: Vec<String> = self
            .setup_parts(setup)
            .into_iter()
            .filter(|m| !before.contains(m))
            .collect();
        if let Some(s) = self.job.setups.get_mut(index)
            && !s.models.is_empty()
        {
            s.models.extend(added);
        }
        self.state_mut(setup).view.framing = super::next_key();
        self.select(Selection::Setup(setup.to_string()));
        self.step_called(
            format!("place layout {layout} in setup {setup}"),
            Some(Selection::Setup(setup.to_string())),
        );
        Ok(others)
    }

    // ---- operations -------------------------------------------------------------

    /// Why operation `index` of setup `from` cannot be moved, or copied where
    /// `carry` says so, to setup `to`, its own or another, if it cannot: it
    /// bores the holes for another setup's pins, and the job keeps one that
    /// does, in the setup that one starts from.
    pub fn operation_carry_refused(
        &self,
        (from, index): (&str, usize),
        to: &str,
        carry: Carry,
    ) -> Option<String> {
        if from == to && carry == Carry::Move {
            return None;
        }
        let op = self.setup(from)?.operations.get(index)?;
        let located = op.locates.as_deref()?;
        Some(format!(
            "it bores the holes for the pins '{located}' is located on, and '{located}' needs \
             them once, here"
        ))
    }

    /// Move operation `from` of setup `from_setup` to place `to` of setup
    /// `to_setup`, or put a copy of it there, where `carry` says
    /// ([`Document::move_operation_to`] for a move): a copy under its own name
    /// where the setup has none of it, else as a duplicate is named. One
    /// step to undo, named for it; the operation is chosen where it went.
    pub fn carry_operation(
        &mut self,
        (from_setup, from): (&str, usize),
        (to_setup, to): (&str, usize),
        carry: Carry,
    ) -> bool {
        let Some(op) = self
            .setup(from_setup)
            .and_then(|s| s.operations.get(from))
            .cloned()
        else {
            return false;
        };
        if self.setup(to_setup).is_none() {
            return false;
        }
        if let Some(why) = self.operation_carry_refused((from_setup, from), to_setup, carry) {
            self.note(
                Level::Warn,
                format!("Operation '{}' stayed: {why}.", op.name),
            );
            return false;
        }
        self.checkpoint();
        match carry {
            Carry::Move => {
                self.move_operation_to(from_setup, from, to_setup, to);
                // Within its setup, too, the drop chooses what it moved.
                if from_setup == to_setup {
                    let last = self
                        .setup(to_setup)
                        .map_or(0, |s| s.operations.len().saturating_sub(1));
                    self.select(Selection::Operation(to_setup.to_string(), to.min(last)));
                }
            }
            Carry::Copy => {
                let Some(target) = self.setup_mut(to_setup) else {
                    return false;
                };
                let mut copy = op.clone();
                let taken = target.operations.iter().map(|o| o.name.as_str());
                copy.name = if target.operations.iter().any(|o| o.name == op.name) {
                    free(&format!("{} copy", op.name), taken)
                } else {
                    op.name.clone()
                };
                let at = to.min(target.operations.len());
                target.operations.insert(at, copy);
                self.select(Selection::Operation(to_setup.to_string(), at));
            }
        }
        let at = match &self.selection {
            Selection::Operation(s, i) if s == to_setup => Some(*i),
            _ => None,
        };
        let what = if from_setup == to_setup && carry == Carry::Move {
            format!(
                "move operation {} to place {}",
                op.name,
                at.unwrap_or(to) + 1
            )
        } else {
            format!("{} operation {} to setup {to_setup}", carry.verb(), op.name)
        };
        self.step_called(
            what,
            at.map(|i| Selection::Operation(to_setup.to_string(), i)),
        );
        true
    }

    // ---- the order of setups, layouts and models --------------------------------

    /// Move setup `name` to place `to` among the setups, the others closing
    /// up behind it. One step to undo, named for it.
    pub fn move_setup_to(&mut self, name: &str, to: usize) -> bool {
        let Some(from) = self.setup_index(name) else {
            return false;
        };
        self.checkpoint();
        if !reorder(&mut self.job.setups, from, to) {
            return false;
        }
        self.step_called(
            format!("move setup {name} to place {}", to + 1),
            Some(Selection::Setup(name.to_string())),
        );
        true
    }

    /// Move layout `name` to place `to` among the layouts: their order is
    /// the tree's and the job file's, and nothing is made from it. One step
    /// to undo, named for it.
    pub fn move_layout_to(&mut self, name: &str, to: usize) -> bool {
        let Some(from) = self.job.layouts.iter().position(|l| l.name == name) else {
            return false;
        };
        self.checkpoint();
        if !reorder(&mut self.job.layouts, from, to) {
            return false;
        }
        self.step_called(
            format!("move layout {name} to place {}", to + 1),
            Some(Selection::Layout(name.to_string())),
        );
        true
    }

    /// Move the job's model `name` to place `to` among its models: their
    /// order is the tree's and the job file's, and nothing is made from it.
    /// One step to undo, named for it.
    pub fn move_model_to(&mut self, name: &str, to: usize) -> bool {
        let Some(from) = self.job.models.iter().position(|m| m.name == name) else {
            return false;
        };
        self.checkpoint();
        if !reorder(&mut self.job.models, from, to) {
            return false;
        }
        self.step_called(
            format!("move model {name} to place {}", to + 1),
            Some(Selection::Model(name.to_string())),
        );
        true
    }
}

/// Move item `from` of `items` to place `to`, the others closing up behind
/// it: whether it moved.
fn reorder<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    let to = to.min(items.len().saturating_sub(1));
    if from >= items.len() || from == to {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    true
}

/// `name`, or where one of `taken` has it, the next name free: its number
/// counted on ("Stock 1" to "Stock 2"), or a number put after it ("block" to
/// "block 2").
fn next_free<'a>(name: &str, taken: impl Iterator<Item = &'a str>) -> String {
    let taken: Vec<&str> = taken.collect();
    if !taken.contains(&name) {
        return name.to_string();
    }
    let (base, n) = match name.rsplit_once(' ').map(|(b, n)| (b, n.parse::<u32>())) {
        Some((base, Ok(n))) => (base, n),
        _ => (name, 1),
    };
    (n.saturating_add(1)..u32::MAX)
        .map(|k| format!("{base} {k}"))
        .find(|c| !taken.contains(&c.as_str()))
        .unwrap_or_else(|| free(name, taken.into_iter()))
}
