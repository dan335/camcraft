//! Several rows of the tree selected at once ([decision 0116]).
//!
//! [`Document::selection`] stays the one row the panel and the view show:
//! the lead, the row last clicked. The others are held beside it, and hold
//! only while it is the lead: anything that selects another row but a Ctrl
//! or Shift click lets them go, without having to say so. Only rows of one
//! kind under one parent go together ([`Group`]); those gone from the job
//! drop out.
//!
//! [decision 0116]: ../../../../docs/decisions/0116-several-rows-selected.md

use super::{Carry, Document, Level, Selection, not_duplicated};

/// Rows of one kind under one parent: those that may be selected together.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Group {
    /// The job's models.
    Models,
    /// The models laid in a layout, by its name.
    Laid(String),
    /// A layout's stocks.
    Stocks(String),
    /// A setup's operations.
    Operations(String),
    /// A setup's fixtures.
    Fixtures(String),
    Setups,
    Layouts,
    Variables,
    Machines,
    /// The programs on a machine.
    Programs(String),
}

impl Group {
    /// The group row `s` is one of, if it may be one of several.
    fn of(s: &Selection) -> Option<Self> {
        Some(match s {
            Selection::Model(_) => Self::Models,
            Selection::Part(l, _) => Self::Laid(l.clone()),
            Selection::Stock(l, _) => Self::Stocks(l.clone()),
            Selection::Operation(s, _) => Self::Operations(s.clone()),
            Selection::Fixture(s, _) => Self::Fixtures(s.clone()),
            Selection::Setup(_) => Self::Setups,
            Selection::Layout(_) => Self::Layouts,
            Selection::Variable(_) => Self::Variables,
            Selection::Machine(_) => Self::Machines,
            Selection::Program(o, _) => Self::Programs(o.clone()),
            Selection::Job
            | Selection::Variables
            | Selection::Models
            | Selection::Layouts
            | Selection::Setups
            | Selection::Programs => return None,
        })
    }

    /// What `n` of its rows are called: *models*, *machines*.
    fn plural(&self, n: usize) -> &'static str {
        let (one, many) = match self {
            Self::Models | Self::Laid(_) => ("model", "models"),
            Self::Stocks(_) => ("stock", "stocks"),
            Self::Operations(_) => ("operation", "operations"),
            Self::Fixtures(_) => ("fixture", "fixtures"),
            Self::Setups | Self::Programs(_) => ("setup", "setups"),
            Self::Layouts => ("layout", "layouts"),
            Self::Variables => ("variable", "variables"),
            Self::Machines => ("machine", "machines"),
        };
        if n == 1 { one } else { many }
    }
}

/// The rows selected beside the lead.
#[derive(Debug, Clone, Default)]
pub struct Several {
    /// The lead they were selected with: they hold while it is
    /// [`Document::selection`].
    lead: Option<Selection>,
    /// The others, in the order they were added.
    others: Vec<Selection>,
    /// The row a Shift click selects from: the last one clicked without
    /// Shift.
    anchor: Option<Selection>,
}

impl Document {
    /// The rows of `group`, in the tree's order.
    fn rows_of(&self, group: &Group) -> Vec<Selection> {
        let job = &self.job;
        match group {
            Group::Models => job
                .models
                .iter()
                .map(|m| Selection::Model(m.name.clone()))
                .collect(),
            Group::Laid(l) => job.layout(l).map_or_else(Vec::new, |x| {
                (0..x.parts.len())
                    .map(|i| Selection::Part(l.clone(), i))
                    .collect()
            }),
            Group::Stocks(l) => job.layout(l).map_or_else(Vec::new, |x| {
                x.stocks
                    .iter()
                    .map(|s| Selection::Stock(l.clone(), s.name.clone()))
                    .collect()
            }),
            Group::Operations(s) => self.setup(s).map_or_else(Vec::new, |x| {
                (0..x.operations.len())
                    .map(|i| Selection::Operation(s.clone(), i))
                    .collect()
            }),
            Group::Fixtures(s) => self.setup(s).map_or_else(Vec::new, |x| {
                x.fixtures
                    .iter()
                    .map(|f| Selection::Fixture(s.clone(), f.name.clone()))
                    .collect()
            }),
            Group::Setups => job
                .setups
                .iter()
                .map(|s| Selection::Setup(s.name.clone()))
                .collect(),
            Group::Layouts => job
                .layouts
                .iter()
                .map(|l| Selection::Layout(l.name.clone()))
                .collect(),
            Group::Variables => job
                .variables
                .keys()
                .map(|n| Selection::Variable(n.clone()))
                .collect(),
            Group::Machines => job
                .machines
                .iter()
                .map(|o| Selection::Machine(o.name.clone()))
                .collect(),
            Group::Programs(o) => self.machine(o).map_or_else(Vec::new, |x| {
                x.programs
                    .iter()
                    .map(|s| Selection::Program(o.clone(), s.setup.clone()))
                    .collect()
            }),
        }
    }

    /// Whether row `s`, one that may be one of several, is still in the job.
    fn still_there(&self, s: &Selection) -> bool {
        Group::of(s).is_some_and(|g| self.rows_of(&g).contains(s))
    }

    /// The others selected beside the lead, in the order they were added:
    /// none once the lead has changed, and none gone from the job.
    fn others(&self) -> Vec<Selection> {
        if self.several.lead.as_ref() != Some(&self.selection) {
            return Vec::new();
        }
        self.several
            .others
            .iter()
            .filter(|s| **s != self.selection && self.still_there(s))
            .cloned()
            .collect()
    }

    /// Every row selected: the lead first, then the others.
    pub fn selected(&self) -> Vec<Selection> {
        let mut all = vec![self.selection.clone()];
        all.extend(self.others());
        all
    }

    /// Whether row `s` is selected, as the lead or beside it.
    pub fn is_selected(&self, s: &Selection) -> bool {
        self.selection == *s
            || (self.several.lead.as_ref() == Some(&self.selection)
                && self.several.others.contains(s)
                && self.still_there(s))
    }

    /// Whether row `s` is one of several selected: what its menu's commands
    /// act on all of.
    pub fn one_of_several(&self, s: &Selection) -> bool {
        self.is_selected(s) && !self.others().is_empty()
    }

    /// Select `s` alone, as a plain click does.
    pub fn select_alone(&mut self, s: Selection) {
        self.select(s);
        self.several = Several::default();
    }

    /// Select `lead`, with `others` beside it, Shift clicks going from
    /// `anchor`.
    fn select_several(&mut self, lead: Selection, others: Vec<Selection>, anchor: Selection) {
        self.select(lead.clone());
        self.several = Several {
            lead: Some(lead),
            others,
            anchor: Some(anchor),
        };
    }

    /// The rows selected, the lead last.
    fn in_click_order(&self) -> Vec<Selection> {
        let mut rows = self.others();
        rows.push(self.selection.clone());
        rows
    }

    /// A Ctrl click on row `s`: added to the selection, or taken out of it
    /// where it is in it, the row clicked last before it then leading. The
    /// one row selected stays. A row of another kind or under another parent
    /// starts a new selection.
    pub fn select_also(&mut self, s: Selection) {
        let group = Group::of(&s);
        if group.is_none() || group != Group::of(&self.selection) {
            return self.select_alone(s);
        }
        let mut rows = self.in_click_order();
        if let Some(k) = rows.iter().position(|r| *r == s) {
            if rows.len() == 1 {
                return;
            }
            rows.remove(k);
        } else {
            rows.push(s.clone());
        }
        let Some(lead) = rows.pop() else {
            return;
        };
        self.select_several(lead, rows, s);
    }

    /// A Shift click on row `s`: every row from the one last clicked without
    /// Shift to it selected, it leading. A row of another kind or under
    /// another parent starts a new selection.
    pub fn select_through(&mut self, s: Selection) {
        let anchor = match &self.several.anchor {
            Some(a) if self.several.lead.as_ref() == Some(&self.selection) => a.clone(),
            _ => self.selection.clone(),
        };
        let group = Group::of(&s);
        let Some(g) = group.filter(|g| Group::of(&anchor).as_ref() == Some(g)) else {
            return self.select_alone(s);
        };
        let rows = self.rows_of(&g);
        let (Some(a), Some(b)) = (
            rows.iter().position(|r| *r == anchor),
            rows.iter().position(|r| *r == s),
        ) else {
            return self.select_alone(s);
        };
        let others: Vec<Selection> = rows
            .get(a.min(b)..=a.max(b))
            .unwrap_or_default()
            .iter()
            .filter(|r| **r != s)
            .cloned()
            .collect();
        self.select_several(s, others, anchor);
    }

    /// A right-click on row `s`: it leads where it is one of several
    /// selected, the others staying, so its menu acts on them all; else it is
    /// selected alone.
    pub fn select_keeping(&mut self, s: Selection) {
        if !self.one_of_several(&s) {
            return self.select_alone(s);
        }
        let mut rows = self.in_click_order();
        rows.retain(|r| *r != s);
        let anchor = self.several.anchor.clone().unwrap_or_else(|| s.clone());
        self.select_several(s, rows, anchor);
    }

    /// The lead alone, the others let go, as Escape does.
    pub fn select_lead_alone(&mut self) {
        self.several = Several::default();
    }

    /// What the panel says above the lead's where several are selected:
    /// *3 models selected*.
    pub fn several_said(&self) -> Option<String> {
        let n = self.selected().len();
        let group = Group::of(&self.selection)?;
        (n > 1).then(|| format!("{n} {} selected", group.plural(n)))
    }

    /// The rows selected, those placed by number last in their list first,
    /// so taking one out or putting one after it moves none still to come.
    fn last_first(&self) -> Vec<Selection> {
        let mut rows = self.selected();
        rows.sort_by_key(|r| match r {
            Selection::Operation(_, i) | Selection::Part(_, i) => std::cmp::Reverse(*i),
            _ => std::cmp::Reverse(0),
        });
        rows
    }

    /// Delete each row selected, or take each of a layout's models out of
    /// it, as each row's menu does. Several are one step to undo, named for
    /// how many were done (*delete 6 models*); one that cannot be stops
    /// none of the others, and why is said once in the log. One alone is as
    /// its menu's command.
    pub fn delete_selected(&mut self) {
        let Some(group) = Group::of(&self.selection) else {
            return;
        };
        if self.others().is_empty() {
            return self.delete_alone(self.selection.clone());
        }
        let rows = self.last_first();
        self.checkpoint();
        let mut done = 0;
        let mut refused = Vec::new();
        for row in rows {
            match self.delete_one(&row) {
                Ok(()) => done += 1,
                Err(why) => refused.push(why),
            }
        }
        self.several = Several::default();
        if done > 0 {
            let what = match &group {
                Group::Laid(l) => format!("remove {done} {} from layout {l}", group.plural(done)),
                Group::Programs(o) => {
                    format!("remove {done} {} from machine {o}", group.plural(done))
                }
                _ => format!("delete {done} {}", group.plural(done)),
            };
            self.step_called(what, None);
        }
        if !refused.is_empty() {
            self.note(Level::Warn, refused.join(" "));
        }
    }

    /// Delete row `s`, alone, as its menu's command does.
    fn delete_alone(&mut self, s: Selection) {
        match s {
            Selection::Variable(n) => self.ask_delete_variable(&n),
            s => {
                if let Err(why) = self.delete_one(&s) {
                    self.note(Level::Warn, why);
                }
            }
        }
    }

    /// Delete row `s`, one of several, or say why not.
    fn delete_one(&mut self, s: &Selection) -> Result<(), String> {
        match s {
            Selection::Model(n) => self.remove_model(n),
            Selection::Part(l, i) => {
                self.remove_part(l, *i);
            }
            Selection::Stock(l, n) => self.remove_stock(l, n),
            Selection::Operation(setup, i) => self.remove_operation(setup, *i),
            Selection::Fixture(setup, f) => self.remove_fixture(setup, f),
            Selection::Setup(n) => self.remove_setup(n),
            Selection::Layout(n) => {
                if let Err(why) = self.remove_layout(n) {
                    return Err(format!("Layout '{n}' was not deleted: {why}."));
                }
            }
            Selection::Variable(n) => {
                if !self.readers_of_variable(n).is_empty() {
                    return Err(format!(
                        "Variable '{n}' was not deleted: a formula reads it. Delete it alone \
                         to choose what that formula keeps."
                    ));
                }
                self.delete_variable(n);
            }
            Selection::Machine(n) => self.remove_machine(n),
            Selection::Program(o, s) => self.cut_setup(o, s, false),
            Selection::Job
            | Selection::Variables
            | Selection::Models
            | Selection::Layouts
            | Selection::Setups
            | Selection::Programs => {}
        }
        Ok(())
    }

    /// Duplicate each row selected, as each row's menu does: several are
    /// one step to undo (*duplicate 3 stocks*), the last copy made selected.
    /// A row with no *Duplicate* (a variable) is left as it is.
    pub fn duplicate_selected(&mut self) {
        let Some(group) = Group::of(&self.selection) else {
            return;
        };
        let several = !self.others().is_empty();
        let rows = self.last_first();
        if several {
            self.checkpoint();
        }
        let mut done = 0;
        let mut refused = Vec::new();
        for row in rows {
            match self.duplicate_one(&row) {
                Some(Ok(())) => done += 1,
                Some(Err(why)) => refused.push(why),
                None => {}
            }
        }
        self.several = Several::default();
        if several && done > 0 {
            self.step_called(format!("duplicate {done} {}", group.plural(done)), None);
        }
        if !refused.is_empty() {
            self.note(Level::Warn, refused.join(" "));
        }
    }

    /// Duplicate row `s`, its copy selected: whether it has a copy to make,
    /// and why not where it cannot be made now.
    fn duplicate_one(&mut self, s: &Selection) -> Option<Result<(), String>> {
        match s {
            Selection::Model(n) => {
                self.duplicate_model(n);
            }
            Selection::Part(l, i) => {
                if self.duplicate_part(l, *i).is_none() {
                    return Some(Err(not_duplicated(l)));
                }
            }
            Selection::Stock(l, n) => {
                self.duplicate_stock(l, n);
            }
            Selection::Operation(setup, i) => {
                let refused = self.operation_carry_refused((setup, *i), setup, Carry::Copy);
                if let Some(why) = refused {
                    return Some(Err(format!("The operation was not duplicated: {why}.")));
                }
                self.duplicate_operation(setup, *i);
            }
            Selection::Fixture(setup, f) => {
                if let Some(copy) = self.duplicate_fixture(setup, f) {
                    self.select(Selection::Fixture(setup.clone(), copy));
                }
            }
            Selection::Setup(n) => {
                self.duplicate_setup(n);
            }
            Selection::Layout(n) => {
                self.duplicate_layout(n);
            }
            _ => return None,
        }
        Some(Ok(()))
    }

    /// Turn each operation selected on or off, `on`: several are one step to
    /// undo (*turn off 3 operations*).
    pub fn enable_selected(&mut self, on: bool) {
        let rows = self.selected();
        let several = rows.len() > 1;
        if several {
            self.checkpoint();
        }
        let mut done = 0;
        for row in &rows {
            if let Selection::Operation(setup, i) = row {
                self.set_enabled(setup, *i, on);
                done += 1;
            }
        }
        if several && done > 0 {
            let turn = if on { "turn on" } else { "turn off" };
            self.step_called(format!("{turn} {done} operations"), None);
        }
    }

    /// The others let go, the job having changed under them by an undo or a
    /// redo, which may have moved rows known by their place.
    pub(super) fn several_gone(&mut self) {
        self.several = Several::default();
    }
}
