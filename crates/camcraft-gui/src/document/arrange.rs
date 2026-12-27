//! A job's sheets arranged, live: worked out off the window's thread whenever
//! what a sheet is arranged from changes, the newest asked for stopping the
//! one in flight, and kept by what each was made from, so an edit undone or
//! redone finds its arrangement at once.
//!
//! A sheet is laid from its own settings and its parts' bodies alone, so each
//! is found by its own key ([`SheetKey`]) among those kept: arranging one
//! sheet again leaves the others standing as they were, and what was run on
//! them current. Where a model on a sheet stands comes only from here; its
//! body is placed again only when its file or its own rotation or scale
//! changes.

use std::borrow::Cow;
use std::sync::Arc;

use camcraft_core::arrange::{Arrangement, Laid, LaidSheet, Outlines};
use camcraft_core::control::{Control, Stopped};
use camcraft_core::job::stand::{Stand, WHERE_IT_IS};
use camcraft_core::job::{Job, Layout, LayoutPart, StockDef, StockSpec};

use super::{Document, Given, ModelKey, ModelSlot, next_key};

/// How many arrangements a job keeps: enough for an edit or two to be undone
/// and redone at once, and never without bound.
const KEPT_ARRANGEMENTS: usize = 8;

/// What one sheet is laid from: its layout, the stock as the job has it, and
/// each of its parts as its layout has it, with what its model was loaded
/// and placed as, or `None` for one not loaded. Not where the parts are
/// placed, which a sheet's parts never are.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetKey {
    layout: String,
    stock: StockDef,
    parts: Vec<(LayoutPart, Option<ModelKey>)>,
}

/// What a job's sheets are arranged from: each of its layouts' arranged
/// stocks, in its order.
#[derive(Debug, Clone, PartialEq)]
pub struct ArrangeKey(Vec<SheetKey>);

/// An arrangement to work out off the window's thread.
pub struct Arranging {
    /// Which it is, to tell it from one since asked for.
    pub seq: u64,
    /// What it is made from, to keep it by.
    pub key: ArrangeKey,
    /// The job as it is now.
    pub job: Job,
    /// The bodies of the sheets' parts, as loaded and placed, by layout and
    /// model.
    pub models: Given,
    /// The outlines kept so far, for it to cast none again.
    pub outlines: Outlines,
    /// What stops it.
    pub control: Control,
}

/// Where one of a job's stocks stands as a sheet, now.
#[derive(Debug, Clone, Copy)]
pub enum SheetNow<'a> {
    /// It is not an arranged stock of the job.
    NotASheet,
    /// It is being arranged, or is about to be: nothing kept is laid as it is
    /// now.
    Arranging,
    /// Laid as it is now, in this arrangement.
    Laid(&'a Arc<Arrangement>, &'a LaidSheet),
    /// Its arrangement ended without an answer, and why.
    Lost(&'a str),
}

impl Document {
    /// What part `p` of layout `layout`, at `index` in its list, is loaded
    /// and placed as, where it is.
    fn laid_key(&self, layout: &str, index: usize, p: &LayoutPart) -> Option<&ModelKey> {
        match self.part_slot(layout, index, p) {
            Some(slot @ ModelSlot::Ready(..)) => Some(slot.key()),
            _ => None,
        }
    }

    /// What sheet `def` of layout `layout` is laid from now, if it is an
    /// arranged stock.
    fn sheet_key(&self, layout: &Layout, def: &StockDef) -> Option<SheetKey> {
        if !matches!(def.spec, StockSpec::Arranged(_)) {
            return None;
        }
        let parts = layout
            .sheet_parts_at(&def.name)
            .map(|(i, p)| (p.clone(), self.laid_key(&layout.name, i, p).cloned()))
            .collect();
        Some(SheetKey {
            layout: layout.name.clone(),
            stock: def.clone(),
            parts,
        })
    }

    /// What the job's sheets are arranged from now; `None` for a job with no
    /// sheets.
    pub fn arrange_key(&self) -> Option<ArrangeKey> {
        let sheets: Vec<SheetKey> = self
            .job
            .stocks()
            .filter_map(|(l, d)| self.sheet_key(l, d))
            .collect();
        (!sheets.is_empty()).then_some(ArrangeKey(sheets))
    }

    /// Whether `key` is what sheet `def` of `layout` is laid from now:
    /// compared in place, as it is asked for every part every frame.
    fn laid_from(&self, key: &SheetKey, layout: &Layout, def: &StockDef) -> bool {
        if !matches!(def.spec, StockSpec::Arranged(_))
            || key.layout != layout.name
            || key.stock != *def
            || key.parts.len() != layout.sheet_parts(&def.name).count()
        {
            return false;
        }
        key.parts
            .iter()
            .zip(layout.sheet_parts_at(&def.name))
            .all(|((kp, kk), (i, p))| kp == p && kk.as_ref() == self.laid_key(&layout.name, i, p))
    }

    /// Sheet `stock` of layout `layout` as it is now: laid in the latest
    /// arrangement kept that laid it as it is, if one does.
    pub fn sheet_now(&self, layout: &str, stock: &str) -> SheetNow<'_> {
        let Some(l) = self.job.layout(layout) else {
            return SheetNow::NotASheet;
        };
        let Some(def) = l
            .stock(stock)
            .filter(|d| matches!(d.spec, StockSpec::Arranged(_)))
        else {
            return SheetNow::NotASheet;
        };
        for (kept, result) in self.arrangements.iter().rev() {
            if !kept.0.iter().any(|k| self.laid_from(k, l, def)) {
                continue;
            }
            return match result {
                Ok(arrangement) => match arrangement.sheet(layout, stock) {
                    Some(sheet) => SheetNow::Laid(arrangement, sheet),
                    None => SheetNow::Arranging,
                },
                Err(why) => SheetNow::Lost(why),
            };
        }
        SheetNow::Arranging
    }

    /// The latest arrangement kept that laid sheet `stock` of layout `layout`
    /// out, whatever it was laid from: what the sheet is drawn as while it is
    /// being arranged again, so it is not lost from view meanwhile.
    pub fn sheet_last_laid(&self, layout: &str, stock: &str) -> Option<Arc<Arrangement>> {
        self.arrangements
            .iter()
            .rev()
            .filter_map(|(_, r)| r.as_ref().ok())
            .find(|a| {
                a.sheet(layout, stock)
                    .is_some_and(|s| matches!(s.laid, Laid::Done { .. }))
            })
            .cloned()
    }

    /// Where each copy of layout `layout`'s part of model `name` stands now:
    /// once where it is, for one no sheet lays; as its sheet is laid now, for
    /// one on a sheet; `None` while that sheet is being arranged.
    pub fn stands_now(&self, layout: &str, name: &str) -> Option<&[Stand]> {
        let sheet = self.job.layout(layout).and_then(|l| l.copies(name).1);
        let Some(sheet) = sheet else {
            return Some(WHERE_IT_IS);
        };
        match self.sheet_now(layout, sheet) {
            SheetNow::Laid(arrangement, _) => arrangement.stands(layout, name),
            SheetNow::NotASheet | SheetNow::Arranging | SheetNow::Lost(_) => None,
        }
    }

    /// Where each copy of layout `layout`'s part of model `name` stands, to
    /// draw it: as now, or while its sheet is being arranged, as it was last
    /// laid, so it is not lost from view meanwhile.
    pub(crate) fn stands_shown(&self, layout: &str, name: &str) -> Option<&[Stand]> {
        if let Some(now) = self.stands_now(layout, name) {
            return Some(now);
        }
        // As the latest arrangement that had it on a sheet laid it.
        self.arrangements
            .iter()
            .rev()
            .filter_map(|(_, r)| r.as_ref().ok())
            .filter(|a| {
                a.sheets()
                    .iter()
                    .any(|s| s.layout == layout && s.models.iter().any(|m| m == name))
            })
            .find_map(|a| a.stands(layout, name))
    }

    /// Where each copy of layout `layout`'s part `p` stands, to draw it,
    /// `bounds` those of the part as drawn: as [`Document::stands_shown`] has its
    /// sheet's, and in its row or grid where it is repeated.
    pub(crate) fn part_stands_shown(
        &self,
        layout: &str,
        p: &LayoutPart,
        bounds: camcraft_geom::mesh::Aabb,
    ) -> Option<Cow<'_, [Stand]>> {
        Some(p.stands(|| Some(bounds), self.stands_shown(layout, &p.model)?))
    }

    /// What each sheet of each layout setup `index` holds is laid from now.
    fn setup_sheets(&self, index: usize) -> Vec<SheetKey> {
        let layouts = self
            .job
            .setups
            .get(index)
            .map(|s| self.job.layouts_of(s))
            .unwrap_or_default();
        layouts
            .into_iter()
            .flat_map(|layout| {
                layout
                    .stocks
                    .iter()
                    .filter_map(move |s| self.sheet_key(layout, s))
            })
            .collect()
    }

    /// The arrangement a run of setup `index` stands its parts by: the
    /// latest kept that lays every sheet of its layout as it is now. For a
    /// setup on no sheet, none at all, as every part of it stands where it
    /// is. `None` while one of its sheets is being arranged.
    pub fn arrangement_for(&self, index: usize) -> Option<Arc<Arrangement>> {
        let keys = self.setup_sheets(index);
        if keys.is_empty() {
            return Some(Arc::new(Arrangement::default()));
        }
        self.laying(&keys).cloned()
    }

    /// The latest arrangement kept that lays every one of `keys` as it is.
    fn laying(&self, keys: &[SheetKey]) -> Option<&Arc<Arrangement>> {
        self.arrangements
            .iter()
            .rev()
            .filter(|(kept, _)| keys.iter().all(|k| kept.0.contains(k)))
            .find_map(|(_, r)| r.as_ref().ok())
    }

    /// Whether every sheet of the layout setup `index` holds is laid as it
    /// is now, all in one arrangement: where its parts stand is known. So
    /// for a setup on no sheet.
    pub(super) fn sheets_laid(&self, index: usize) -> bool {
        let keys = self.setup_sheets(index);
        keys.is_empty() || self.laying(&keys).is_some()
    }

    /// Why setup `index` waits for its layouts' sheets, if it does: one being
    /// arranged, or one that cannot be.
    pub(super) fn sheets_hold_back(&self, index: usize) -> Option<String> {
        let layouts = self.job.layouts_of(self.job.setups.get(index)?);
        let keys = self.setup_sheets(index);
        if keys.is_empty() {
            return None;
        }
        let mut sheets = Vec::new();
        for (layout, stock) in layouts
            .iter()
            .flat_map(|l| l.stocks.iter().map(move |s| (*l, s)))
        {
            match self.sheet_now(&layout.name, &stock.name) {
                SheetNow::NotASheet => continue,
                SheetNow::Arranging => {
                    return Some(format!("'{}' is being arranged", stock.name));
                }
                SheetNow::Lost(why) => {
                    return Some(format!(
                        "sheet '{}' could not be arranged: {why}",
                        stock.name
                    ));
                }
                SheetNow::Laid(_, sheet) => match &sheet.laid {
                    Laid::Done { .. } => {}
                    Laid::Failed(e) => {
                        return Some(format!("sheet '{}' cannot be arranged: {e}", stock.name));
                    }
                    Laid::Waiting(_) => {
                        return Some(format!("'{}' waits for its models to load", stock.name));
                    }
                },
            }
            sheets.push(stock.name.as_str());
        }
        // Each is laid as it is, but not yet all in one arrangement.
        if self.laying(&keys).is_none() {
            return Some(format!("'{}' is being arranged", sheets.join("', '")));
        }
        None
    }

    /// The arrangement the job wants worked out, if it wants one: its sheets
    /// as they are now are neither kept, together, nor being worked out. One
    /// in flight for anything else is stopped, as the newest asked for is the
    /// one wanted.
    pub fn arrange_wanted(&mut self) -> Option<Arranging> {
        let Some(key) = self.arrange_key() else {
            self.stop_arranging();
            return None;
        };
        if self.arrangements.iter().any(|(kept, _)| *kept == key) {
            self.stop_arranging();
            return None;
        }
        // A part being placed, or placed again, is laid once it is, not as
        // it was.
        let placing = self.job.layouts.iter().any(|l| {
            l.parts.iter().enumerate().any(|(i, p)| {
                let at = (l.name.clone(), i);
                p.sheet.is_some()
                    && (self.placing.contains_key(&at)
                        || matches!(self.parts.get(&at), Some(ModelSlot::Loading(_))))
            })
        });
        if placing {
            return None;
        }
        if self.arranging.as_ref().is_some_and(|(_, k, _)| *k == key) {
            return None;
        }
        self.stop_arranging();
        let control = Control::new(1);
        let seq = next_key();
        self.arranging = Some((seq, key.clone(), control.clone()));
        let mut models = Given::default();
        for l in &self.job.layouts {
            for (i, p) in l
                .parts
                .iter()
                .enumerate()
                .filter(|(_, p)| p.sheet.is_some())
            {
                if let Some(m) = self.part_slot(&l.name, i, p).and_then(ModelSlot::model) {
                    models.parts.insert((l.name.clone(), i), m.clone());
                }
            }
        }
        Some(Arranging {
            seq,
            key,
            job: self.job.clone(),
            models,
            outlines: self.outlines.clone(),
            control,
        })
    }

    /// Stop the arrangement in flight, if any.
    fn stop_arranging(&mut self) {
        if let Some((.., control)) = self.arranging.take() {
            control.stop();
        }
    }

    /// Arrangement `seq`, of the sheets made from `key`, is `result`, and
    /// the outlines cast for it are `outlines`: kept, whether or not it is
    /// still the one wanted, as an undo may want it again. One stopped is
    /// dropped.
    pub fn arranged(
        &mut self,
        seq: u64,
        key: ArrangeKey,
        result: Result<Arrangement, Stopped>,
        outlines: Outlines,
    ) {
        self.outlines.merge(outlines);
        if self.arranging.as_ref().is_some_and(|(s, ..)| *s == seq) {
            self.arranging = None;
        }
        if let Ok(arrangement) = result {
            self.keep_arrangement(key, Ok(Arc::new(arrangement)));
        }
    }

    /// Arrangement `seq` ended without an answer, for `why`: kept as that,
    /// where it is the one wanted, so it is not asked for again until
    /// something changes.
    pub fn arrangement_lost(&mut self, seq: u64, why: String) {
        if self.arranging.as_ref().is_some_and(|(s, ..)| *s == seq)
            && let Some((_, key, _)) = self.arranging.take()
        {
            self.keep_arrangement(key, Err(why));
        }
    }

    fn keep_arrangement(&mut self, key: ArrangeKey, result: Result<Arc<Arrangement>, String>) {
        self.arrangements.retain(|(k, _)| *k != key);
        self.arrangements.push((key, result));
        if self.arrangements.len() > KEPT_ARRANGEMENTS {
            self.arrangements.drain(..1);
        }
    }
}
