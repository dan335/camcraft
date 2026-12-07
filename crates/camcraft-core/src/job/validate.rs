//! Checking a job before anything is computed.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Arranged, Boundary, CutDirection, Depths, ExpressionOf, FixedBox, Grain, JOB_VERSION, Job,
    JobError, MOST_COPIES, Machine, Material, Operation, Origin, Retraction, Rotation, StockSpec,
    StockToLeave, StrategySpec, SurfaceAction, ToolSpec,
};
use crate::is_positive;
use crate::must::{AT_LEAST_ZERO, FINITE, POSITIVE};

impl Job {
    /// Check the whole job is runnable before anything is computed: everything
    /// [`check_common`](Self::check_common) checks, and every setup.
    ///
    /// Everything catchable is caught here, so a job fails on its own terms rather
    /// than part-way through an operation with a half-built path in hand.
    pub fn validate(&self) -> Result<(), JobError> {
        self.check_common()?;
        if self.setups.is_empty() {
            return Err(JobError::NoSetups);
        }
        (0..self.setups.len()).try_for_each(|i| self.check_setup(i))?;
        self.check_outputs()
    }

    /// Check machine `name` is one of the job's, and one a machine can be:
    /// what a setup is generated for, and what an NC program names. `owner`
    /// says who named it.
    pub fn check_machine(&self, owner: &str, name: &str) -> Result<&Machine, JobError> {
        let Some(m) = self.machines.get(name) else {
            return Err(JobError::UnknownMachine {
                owner: owner.to_string(),
                machine: name.to_string(),
            });
        };
        match m.fault() {
            Some(super::MachineFault::Nose(segment)) => Err(JobError::BadNose {
                machine: name.to_string(),
                segment,
            }),
            Some(super::MachineFault::FastestFeed) => {
                Err(JobError::BadFastestFeed(name.to_string()))
            }
            Some(super::MachineFault::Spindle(fault)) => Err(JobError::BadSpindle {
                machine: name.to_string(),
                fault,
            }),
            Some(super::MachineFault::Motion(fault)) => Err(JobError::BadMotion {
                machine: name.to_string(),
                fault,
            }),
            None => Ok(m),
        }
    }

    /// Check its NC programs can be written: each named, and once; each
    /// naming a machine of the job's, and setups of the job's, each
    /// once, with their operations and a work offset of `G54` to `G59`; and
    /// no two of its setups' files named alike in one folder, as a file
    /// system that ignores case sees them. Whether a setup can be generated
    /// is the setup's to check.
    pub fn check_outputs(&self) -> Result<(), JobError> {
        unique("NC program", self.outputs.iter().map(|o| o.name.as_str()))?;
        // Each name a setup's files are named after, by folder, and whose.
        let mut files: BTreeMap<(String, String), String> = BTreeMap::new();
        for o in &self.outputs {
            let owner = format!("NC program '{}'", o.name);
            self.check_machine(&owner, &o.machine)?;
            for (k, s) in o.setups.iter().enumerate() {
                let Some(setup) = self.setups.iter().find(|x| x.name == s.name) else {
                    return Err(JobError::UnknownOutputSetup {
                        output: o.name.clone(),
                        setup: s.name.clone(),
                    });
                };
                if o.setups.iter().take(k).any(|x| x.name == s.name) {
                    return Err(JobError::SetupTwice {
                        output: o.name.clone(),
                        setup: s.name.clone(),
                    });
                }
                if !(54..=59).contains(&s.wcs) {
                    return Err(JobError::BadWorkOffset {
                        owner: format!("{owner}, setup '{}'", s.name),
                        wcs: s.wcs,
                    });
                }
                if let Some(ops) = &s.operations {
                    let mut seen = BTreeSet::new();
                    for op in ops {
                        if !setup.operations.iter().any(|x| x.name == *op) || !seen.insert(op) {
                            return Err(JobError::UnknownOutputOperation {
                                output: o.name.clone(),
                                setup: s.name.clone(),
                                operation: op.clone(),
                            });
                        }
                    }
                }
                if let Some(file) = &s.file
                    && !super::is_file_name(file)
                {
                    return Err(JobError::BadFileName {
                        output: o.name.clone(),
                        setup: s.name.clone(),
                        file: file.clone(),
                    });
                }
                let folder = o.folder.clone().unwrap_or_default();
                let file = s.file_name().to_lowercase();
                let whose = format!("{owner}, setup '{}'", s.name);
                if let Some(first) = files.insert((folder, file.clone()), whose.clone()) {
                    return Err(JobError::SameFileName {
                        file,
                        first,
                        second: whose,
                    });
                }
            }
        }
        Ok(())
    }

    /// Check what every setup depends on: the format, the tolerance, the tools,
    /// the names, and the stocks. A setup still being written does not fail this,
    /// so another setup can run.
    pub fn check_common(&self) -> Result<(), JobError> {
        if self.version != JOB_VERSION {
            return Err(JobError::UnsupportedVersion(self.version));
        }
        positive("tolerance", self.tolerance)?;

        for (name, spec) in &self.tools {
            // Its cutter builds, and turns, among the rest.
            if let Some(source) = spec.check().into_iter().next() {
                return Err(JobError::BadToolField {
                    name: name.clone(),
                    source,
                });
            }
        }

        unique("model", self.models.iter().map(|m| m.name.as_str()))?;
        for model in &self.models {
            match (&model.box_size, model.path.is_empty()) {
                (Some(size), true) => {
                    for &v in size {
                        if !(v.is_finite() && v > 0.0) {
                            return Err(bad(
                                format!("model '{}'.box", model.name),
                                v,
                                "finite and above zero",
                            ));
                        }
                    }
                    if model.units.is_some() {
                        return Err(JobError::ModelSource {
                            model: model.name.clone(),
                            why: "is a box, which is in millimetres and takes no units",
                        });
                    }
                }
                (None, false) => {}
                (Some(_), false) => {
                    return Err(JobError::ModelSource {
                        model: model.name.clone(),
                        why: "has a file and is a box too: it is one or the other",
                    });
                }
                (None, true) => {
                    return Err(JobError::ModelSource {
                        model: model.name.clone(),
                        why: "has no file and is not a box: give it a path or a box",
                    });
                }
            }
            let t = &model.transform;
            let field = |f: &str| format!("model '{}'.transform.{f}", model.name);
            let values = [
                ("position", &t.position),
                ("rotation", &t.rotation),
                ("scale", &t.scale),
            ];
            for (f, vs) in values {
                for &v in vs {
                    // A scale of nothing flattens the model to a plane, and one
                    // below it mirrors the part: a left hand cut for a right.
                    if f == "scale" && !(v.is_finite() && v >= 1e-6) {
                        return Err(bad(field(f), v, "finite and at least 0.000001"));
                    }
                    finite(&field(f), v)?;
                }
            }
        }
        unique("stock", self.stocks.iter().map(|s| s.name.as_str()))?;
        unique("setup", self.setups.iter().map(|s| s.name.as_str()))?;

        // Which sheet arranges each model, so another that does too is caught.
        let mut sheet_of: BTreeMap<&str, &str> = BTreeMap::new();
        for stock in &self.stocks {
            let field = |f: &str| format!("stock '{}'.{f}", stock.name);
            self.known_models(&format!("stock '{}'", stock.name), stock.spec.models())?;
            if let Some(material) = &stock.material {
                check_material(&stock.name, material, &field)?;
            }
            match &stock.spec {
                StockSpec::Arranged(a) => {
                    self.check_sheet(&stock.name, a, &field)?;
                    for model in stock.spec.models() {
                        if let Some(first) = sheet_of.insert(model, &stock.name) {
                            return Err(JobError::OnTwoSheets {
                                model: model.to_string(),
                                first: first.to_string(),
                                second: stock.name.clone(),
                            });
                        }
                    }
                }
                StockSpec::AroundModels { margin, below, .. } => {
                    for (i, v) in margin.iter().chain(std::iter::once(below)).enumerate() {
                        at_least_zero(&field(if i < 3 { "margin" } else { "below" }), *v)?;
                    }
                }
                StockSpec::FixedBox(FixedBox { size, place, .. }) => {
                    for v in place.iter().filter_map(|p| p.value()) {
                        finite(&field("place"), v)?;
                    }
                    for v in size {
                        positive(&field("size"), *v)?;
                    }
                }
            }
        }

        // Only tools the operations use reach the machine, so only they must not
        // share a number. A table may keep a spare with any number it likes. The
        // machine's tool table is one, so this is across every setup.
        let mut used: BTreeMap<u32, &str> = BTreeMap::new();
        for op in self.setups.iter().flat_map(|s| &s.operations) {
            let Some((name, spec)) = op.tool.as_deref().and_then(|t| self.tools.get_key_value(t))
            else {
                continue;
            };
            match used.get(&spec.number) {
                Some(first) if *first != name.as_str() => {
                    return Err(JobError::DuplicateToolNumber {
                        number: spec.number,
                        first: (*first).to_string(),
                        second: name.clone(),
                    });
                }
                _ => {
                    used.insert(spec.number, name);
                }
            }
        }
        Ok(())
    }

    /// Check setup `index` can run, given [`check_common`](Self::check_common)
    /// passes. An index past the end is [`JobError::NoSetups`].
    pub fn check_setup(&self, index: usize) -> Result<(), JobError> {
        self.check_setup_where(index, &|_| true)
    }

    /// As [`check_setup`](Self::check_setup), checking only the operations that
    /// will run: those turned on for which `runs` holds, by their place. The
    /// rest are left out of the run, and may be unfinished.
    pub fn check_setup_where(
        &self,
        index: usize,
        runs: &dyn Fn(usize) -> bool,
    ) -> Result<(), JobError> {
        let setup = self.setups.get(index).ok_or(JobError::NoSetups)?;
        let running = || {
            setup
                .operations
                .iter()
                .enumerate()
                .filter(|(i, op)| op.enabled && runs(*i))
                .map(|(_, op)| op)
        };
        let name = &setup.name;
        setup
            .orientation
            .check()
            .map_err(|source| JobError::BadOrientation {
                setup: name.clone(),
                source,
            })?;
        if setup.models.is_empty() {
            return Err(JobError::NoModels(name.clone()));
        }
        self.known_models(
            &format!("setup '{name}'"),
            setup.models.iter().map(String::as_str),
        )?;
        if setup.stocks.is_empty() {
            return Err(JobError::NoStock(name.clone()));
        }
        for s in &setup.stocks {
            if self.stock(s).is_none() {
                return Err(JobError::UnknownStock {
                    setup: name.clone(),
                    stock: s.clone(),
                });
            }
        }
        self.check_starts(index)?;
        self.check_fixtures(index)?;
        // Its chips are read against one material, of one grade.
        let mut stocks = setup.stocks.iter().filter_map(|s| self.stock(s));
        if let Some(first) = stocks.next()
            && let Some(other) = stocks.find(|s| s.material != first.material)
        {
            return Err(JobError::MixedMaterials {
                setup: name.clone(),
                first: first.name.clone(),
                second: other.name.clone(),
            });
        }
        // A model a sheet arranges stands only on that sheet.
        for model in &setup.models {
            if let Some((sheet, _)) = self.sheet_of(model)
                && !setup.stocks.contains(&sheet.name)
            {
                return Err(JobError::SheetNotUsed {
                    setup: name.clone(),
                    model: model.clone(),
                    stock: sheet.name.clone(),
                });
            }
        }
        if setup.operations.is_empty() {
            return Err(JobError::NoOperations(name.clone()));
        }
        let pick = |owner: String, model: &str, at: &[f64; 3]| {
            if !setup.models.iter().any(|m| m == model) {
                return Err(JobError::PickedFromOtherModel {
                    setup: name.clone(),
                    owner,
                    model: model.to_string(),
                });
            }
            if !at.iter().all(|v| v.is_finite()) {
                return Err(JobError::BadPick { owner, at: *at });
            }
            Ok(())
        };
        if let Origin::Point { point, .. } = &setup.origin {
            pick(format!("setup '{name}' work zero"), &point.model, &point.at)?;
            // A pick is on every copy, and the work zero is one place.
            if let (copies @ 2.., Some(stock)) = self.copies_asked(&point.model) {
                return Err(JobError::ZeroOnCopies {
                    setup: name.clone(),
                    model: point.model.clone(),
                    copies,
                    stock: stock.name.clone(),
                });
            }
        }
        // Only picks something reads: ones left over from a boundary or an
        // outline since changed are kept, and not found, so cannot stop it.
        for op in running().filter(|op| op.cuts_selection() || op.heights.measured_from_selection())
        {
            for r in op.selection.iter() {
                pick(format!("operation '{name}/{}'", op.name), &r.model, &r.at)?;
            }
        }
        for op in running() {
            for (k, g) in op.surfaces.groups.iter().enumerate() {
                for r in &g.faces {
                    let owner = format!("operation '{name}/{}' surface group {}", op.name, k + 1);
                    pick(owner, &r.model, &r.at)?;
                }
            }
        }
        // A Morph lays its passes between two curves, which picked on a part
        // of several copies are two on each.
        for op in running().filter(|op| matches!(op.strategy, StrategySpec::Morph { .. })) {
            for r in op.selection.iter() {
                if let (copies @ 2.., Some(stock)) = self.copies_asked(&r.model) {
                    return Err(JobError::MorphOnCopies {
                        op: format!("{name}/{}", op.name),
                        model: r.model.clone(),
                        copies,
                        stock: stock.name.clone(),
                    });
                }
            }
        }

        running().try_for_each(|op| op.check(name, &self.tools))?;
        // Each setting as its formula has it, the setup's models', stocks'
        // and own among them: one that cannot be worked out holds what it
        // last came to, which may be stale.
        if let Some(f) = self.setup_expression_faults(index, runs).into_iter().next() {
            let of = match &f.of {
                ExpressionOf::Operation { index: i, .. } => format!(
                    "operation '{name}/{}'",
                    setup.operations.get(*i).map_or("", |o| o.name.as_str())
                ),
                other => other.to_string(),
            };
            return Err(JobError::BadExpression {
                of,
                setting: f.setting,
                message: f.message,
            });
        }
        Ok(())
    }
}

/// The most passes out to a round wall a bore, circular or thread may make,
/// and the most a trace may make above each curve.
const MOST_STEPOVERS: u32 = 1000;

fn unique<'a>(what: &'static str, names: impl Iterator<Item = &'a str>) -> Result<(), JobError> {
    let mut seen = BTreeSet::new();
    for n in names {
        if n.trim().is_empty() {
            return Err(JobError::NoName { what });
        }
        if !seen.insert(n) {
            return Err(JobError::DuplicateName {
                what,
                name: n.to_string(),
            });
        }
    }
    Ok(())
}

impl Job {
    /// Check every one of `models`, named by `owner`, is a model of the job.
    fn known_models<'a>(
        &self,
        owner: &str,
        models: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), JobError> {
        match models.into_iter().find(|m| self.model(m).is_none()) {
            Some(m) => Err(JobError::UnknownModel {
                owner: owner.to_string(),
                model: m.to_string(),
            }),
            None => Ok(()),
        }
    }

    /// Check sheet `stock`, `a`, can be arranged, `field` naming each of its
    /// settings: it has a size, its spacing and border are distances, the
    /// border leaves room inside it, its step and each part's are steps, it
    /// lists each part once and asks for from one to [`MOST_COPIES`] copies
    /// of it, and no part has a position its sheet would only replace.
    fn check_sheet(
        &self,
        stock: &str,
        a: &Arranged,
        field: &dyn Fn(&str) -> String,
    ) -> Result<(), JobError> {
        for v in a.size {
            positive(&field("size"), v)?;
        }
        for v in a.corner {
            finite(&field("corner"), v)?;
        }
        at_least_zero(&field("spacing"), a.spacing)?;
        at_least_zero(&field("border"), a.border)?;
        if 2.0 * a.border >= a.size[0].min(a.size[1]) {
            return Err(bad(
                field("border"),
                a.border,
                "less than half the sheet's length and its width",
            ));
        }
        let step = |r: Rotation, at: String| match r {
            Rotation::Step(step) if r.turns().is_none() => {
                Err(bad(at, step, "from 1 to 180 degrees"))
            }
            _ => Ok(()),
        };
        step(a.rotation, field("rotation.step"))?;
        let mut seen = BTreeSet::new();
        for (k, part) in a.parts.iter().enumerate() {
            if !seen.insert(part.model.as_str()) {
                return Err(JobError::RepeatedPart {
                    stock: stock.to_string(),
                    model: part.model.clone(),
                });
            }
            if !(1..=MOST_COPIES).contains(&part.copies) {
                return Err(JobError::Copies {
                    stock: stock.to_string(),
                    model: part.model.clone(),
                    copies: part.copies,
                });
            }
            // Its grain is held to what the sheet's turns are.
            if let Some(r) = part.rotation {
                step(r, field(&format!("parts.{k}.rotation.step")))?;
            }
            if let Some(m) = self.model(&part.model)
                && m.transform.position.iter().any(|v| *v != 0.0)
            {
                return Err(JobError::PlacedBySheet {
                    model: part.model.clone(),
                    position: m.transform.position,
                    stock: stock.to_string(),
                });
            }
        }
        Ok(())
    }
}

/// `field`'s `value`, which is not `range`.
fn bad(field: impl Into<String>, value: f64, range: &'static str) -> JobError {
    JobError::BadValue {
        field: field.into(),
        value,
        range,
    }
}

/// The lightest and heaviest a density typed in may be, kg/m³: past the
/// lightest balsa and the heaviest wood, a slip of the keys rather than a
/// board.
const DENSITY: (f64, f64) = (50.0, 2000.0);

/// Check stock `stock`'s `material` says what can be, `field` naming each of
/// its settings: a species of its own kind, or a density, not both, and a
/// grain at an angle a number; a metal none of those; a grade only of its
/// own kind.
fn check_material(
    stock: &str,
    material: &Material,
    field: &dyn Fn(&str) -> String,
) -> Result<(), JobError> {
    let bad_material = |why| JobError::BadMaterial {
        stock: stock.to_string(),
        why,
    };
    if material.kind.is_metal() {
        if material.species.is_some() {
            return Err(bad_material(
                "it is a metal and gives a wood's species: leave the species out",
            ));
        }
        if material.density.is_some() {
            return Err(bad_material(
                "it is a metal and gives a density: leave it out, a metal's figures follow its kind and grade",
            ));
        }
        if material.grain.is_some() {
            return Err(bad_material(
                "it is a metal and gives a grain: leave it out, a metal has none",
            ));
        }
    }
    if let Some(grade) = material.grade
        && grade.kind() != material.kind
    {
        return Err(bad_material(
            "its grade is not of its kind: only a steel has a grade; leave it out, or make it a steel",
        ));
    }
    if material.species.is_some() && material.density.is_some() {
        return Err(bad_material(
            "it gives a species and a density: give one, the species' density being known",
        ));
    }
    if let Some(species) = material.species
        && species.kind() != material.kind
    {
        return Err(bad_material(
            "its species is not of its kind: a softwood's species for softwood, a hardwood's for hardwood",
        ));
    }
    if let Some(d) = material.density
        && !(d.is_finite() && (DENSITY.0..=DENSITY.1).contains(&d))
    {
        return Err(bad(field("material.density"), d, "from 50 to 2000 kg/m³"));
    }
    if let Some(Grain::Angle(a)) = material.grain {
        finite(&field("material.grain"), a)?;
    }
    Ok(())
}

/// Check `field`'s `value` is finite and greater than zero.
fn positive(field: &str, value: f64) -> Result<(), JobError> {
    is_positive(value)
        .then_some(())
        .ok_or_else(|| bad(field, value, POSITIVE))
}

/// Check `field`'s `value` is finite and not below zero.
fn at_least_zero(field: &str, value: f64) -> Result<(), JobError> {
    (value.is_finite() && value >= 0.0)
        .then_some(())
        .ok_or_else(|| bad(field, value, AT_LEAST_ZERO))
}

/// Check `field`'s `value` is finite.
fn finite(field: &str, value: f64) -> Result<(), JobError> {
    value
        .is_finite()
        .then_some(())
        .ok_or_else(|| bad(field, value, FINITE))
}

impl StockToLeave {
    /// Check both are numbers, naming `field` if not.
    fn check(&self, field: &str) -> Result<(), JobError> {
        match self.unusable() {
            Some(value) => Err(bad(field, value, FINITE)),
            None => Ok(()),
        }
    }
}

impl Operation {
    /// Check this operation of setup `setup` can run with the job's `tools`: it
    /// names one the job has, the tool can do what it asks, and every value its
    /// strategy uses ([`StrategySpec::uses`]) is usable. One it does not use is
    /// not read, so is not checked. Its picks are checked with the setup's.
    pub(super) fn check(
        &self,
        setup: &str,
        tools: &BTreeMap<String, ToolSpec>,
    ) -> Result<(), JobError> {
        let at = format!("{setup}/{}", self.name);
        let field = |f: &str| format!("{at}.{f}");
        if let Some(why) = self.cannot_measure_from_picks() {
            return Err(JobError::BadHeight { op: at, why });
        }
        let Some(tool) = &self.tool else {
            return Err(JobError::NoTool { op: at });
        };
        let Some(spec) = tools.get(tool) else {
            return Err(JobError::UnknownTool {
                op: at,
                tool: tool.clone(),
            });
        };
        if let Some(why) = self.cannot_use(spec) {
            return Err(JobError::WrongTool {
                op: at,
                tool: tool.clone(),
                why: why.into(),
            });
        }
        let uses = self.strategy.uses();
        self.check_heights(&field)?;
        self.check_passes(&field)?;
        self.check_linking(&field)?;
        self.check_surfaces(&at, &field)?;
        if uses.boundary {
            finite(&field("boundary.margin"), self.boundary.margin)?;
            // Its picks are the curves it runs along, so they cannot be its
            // boundary too.
            if uses.curves.is_some() && self.boundary.kind == Boundary::Selection {
                return Err(JobError::NotOffered {
                    field: field("boundary.kind"),
                    value: "selection",
                    strategy: self.strategy.name(),
                });
            }
        }
        if let Some(stepdown) = self.stepdown() {
            positive(&field("passes.stepdown"), stepdown)?;
            // A fine stepdown no finer than the stepdown would add no level:
            // said, rather than left to do nothing.
            if let Some(fine) = self.passes.fine_stepdown.filter(|_| uses.fine_stepdown) {
                positive(&field("passes.fine_stepdown"), fine)?;
                if fine >= stepdown {
                    return Err(bad(
                        field("passes.fine_stepdown"),
                        fine,
                        "less than the stepdown",
                    ));
                }
            }
        } else if uses.depths == Depths::Required {
            return Err(JobError::NoStepdown { op: at });
        }
        self.check_strategy(&field)
    }

    /// Check the heights its strategy uses are numbers, `field` naming each.
    fn check_heights(&self, field: &dyn Fn(&str) -> String) -> Result<(), JobError> {
        let (uses, h) = (self.strategy.uses(), &self.heights);
        // The retract height is where a full retraction goes, and where a
        // strategy that stays down goes no higher than.
        let retract = uses.stay_down || self.linking.retraction == Retraction::Full;
        let used = [
            ("clearance", Some(h.clearance)),
            ("retract", retract.then_some(h.retract)),
            ("top", h.top.filter(|_| uses.top.is_some())),
            ("bottom", h.bottom.filter(|_| uses.bottom.is_some())),
        ];
        for (name, height) in used {
            if let Some(height) = height {
                finite(&field(&format!("heights.{name}.offset")), height.offset)?;
            }
        }
        Ok(())
    }

    /// Check the passes' values its strategy uses, `field` naming each.
    fn check_passes(&self, field: &dyn Fn(&str) -> String) -> Result<(), JobError> {
        let uses = self.strategy.uses();
        if uses.stepover {
            positive(&field("passes.stepover"), self.passes.stepover)?;
        }
        if uses.feed {
            positive(&field("passes.feed"), self.passes.feed)?;
        }
        if let Some(t) = self.passes.smoothing_tolerance.filter(|_| uses.smoothing) {
            positive(&field("passes.smoothing_tolerance"), t)?;
        }
        if let Some(f) = self
            .passes
            .feed_optimization
            .filter(|_| uses.feed_optimization)
        {
            let turn = f.max_directional_change;
            if !(turn > 0.0 && turn < 180.0) {
                return Err(bad(
                    field("passes.feed_optimization.max_directional_change"),
                    turn,
                    "between 0 and 180 degrees",
                ));
            }
            if let Some(r) = f.reduced_feed_radius {
                at_least_zero(&field("passes.feed_optimization.reduced_feed_radius"), r)?;
            }
            if let Some(d) = f.reduced_feed_distance {
                at_least_zero(&field("passes.feed_optimization.reduced_feed_distance"), d)?;
            }
            if let Some(feed) = f.reduced_feed {
                positive(&field("passes.feed_optimization.reduced_feed"), feed)?;
            }
        }
        if self.passes.rpm == Some(0) {
            return Err(bad(field("passes.rpm"), 0.0, "greater than zero"));
        }
        if uses.cut_step {
            positive(&field("passes.max_cut_step"), self.passes.max_cut_step)?;
        }
        self.stock_to_leave()
            .check(&field("passes.stock_to_leave"))?;
        if let Some(t) = self.passes.tabs.filter(|_| uses.tabs) {
            positive(&field("passes.tabs.width"), t.width)?;
            positive(&field("passes.tabs.height"), t.height)?;
            positive(&field("passes.tabs.spacing"), t.spacing)?;
        }
        if let Some(f) = self.passes.finishing.filter(|_| uses.finishing) {
            if f.passes == Some(0) {
                return Err(bad(field("passes.finishing.passes"), 0.0, "at least one"));
            }
            if let Some(s) = f.stepover {
                positive(&field("passes.finishing.stepover"), s)?;
            }
            if let Some(v) = f.feed {
                positive(&field("passes.finishing.feed"), v)?;
            }
        }
        Ok(())
    }

    /// Check the linking values its strategy uses, `field` naming each.
    fn check_linking(&self, field: &dyn Fn(&str) -> String) -> Result<(), JobError> {
        let (uses, l) = (self.strategy.uses(), &self.linking);
        positive(&field("linking.retract_feed"), l.retract_feed)?;
        positive(&field("linking.plunge_feed"), l.plunge_feed)?;
        // Every strategy's links are made above the material.
        at_least_zero(&field("linking.safe_distance"), l.safe_distance)?;
        if uses.stay_down
            && let Some(d) = l.stay_down
        {
            at_least_zero(&field("linking.stay_down"), d)?;
        }
        if uses.lead_radius
            && let Some(r) = l.lead_radius
        {
            at_least_zero(&field("linking.lead_radius"), r)?;
        }
        if uses.ramp {
            if !(l.ramp_angle > 0.0 && l.ramp_angle < 90.0) {
                return Err(bad(
                    field("linking.ramp_angle"),
                    l.ramp_angle,
                    "greater than 0 and less than 90 degrees",
                ));
            }
            if let Some(f) = l.ramp_feed {
                positive(&field("linking.ramp_feed"), f)?;
            }
            if let Some(d) = l.ramp_stepdown {
                positive(&field("linking.ramp_stepdown"), d)?;
            }
        }
        if let Some(leads) = l.leads.filter(|_| uses.leads) {
            if let Some(r) = leads.radius {
                positive(&field("linking.leads.radius"), r)?;
            }
            if !(leads.sweep > 0.0 && leads.sweep <= 180.0) {
                return Err(bad(
                    field("linking.leads.sweep"),
                    leads.sweep,
                    "greater than 0 and at most 180 degrees",
                ));
            }
            for (name, v) in [("straight", leads.straight), ("vertical", leads.vertical)] {
                if let Some(v) = v {
                    at_least_zero(&field(&format!("linking.leads.{name}")), v)?;
                }
            }
        }
        if let Some(e) = l.entry
            && !uses.entries.is_empty()
            && !uses.entries.contains(&e)
        {
            return Err(JobError::NotOffered {
                field: field("linking.entry"),
                value: e.name(),
                strategy: self.strategy.name(),
            });
        }
        if !uses.entries.is_empty()
            && let Some(d) = l.helix_diameter
        {
            positive(&field("linking.helix_diameter"), d)?;
        }
        Ok(())
    }

    /// Check the faces it machines and avoids, if it is given any, `op` naming
    /// it and `field` each of their settings: its strategy takes them, every
    /// offset is a distance, every group has faces, and something is
    /// machined. Whether the faces are there, and in one group each, is for
    /// the run, which has the models.
    fn check_surfaces(&self, op: &str, field: &dyn Fn(&str) -> String) -> Result<(), JobError> {
        let s = &self.surfaces;
        if s.is_whole() {
            return Ok(());
        }
        // Left unread, an avoided face would be cut.
        if !self.strategy.uses().surfaces {
            return Err(JobError::NotOffered {
                field: field("surfaces"),
                value: "surface groups",
                strategy: self.strategy.name(),
            });
        }
        for (k, g) in s.groups.iter().enumerate() {
            at_least_zero(&field(&format!("surfaces.group.{k}.radial")), g.radial)?;
            at_least_zero(&field(&format!("surfaces.group.{k}.axial")), g.axial)?;
            if g.faces.is_empty() {
                return Err(JobError::EmptyGroup {
                    op: op.to_string(),
                    group: k + 1,
                });
            }
        }
        if s.model.action == SurfaceAction::Avoid
            && !s.groups.iter().any(|g| g.action == SurfaceAction::Machine)
        {
            return Err(JobError::NothingToMachine { op: op.to_string() });
        }
        Ok(())
    }

    /// Check its strategy's own values, `field` naming each.
    fn check_strategy(&self, field: &dyn Fn(&str) -> String) -> Result<(), JobError> {
        if let StrategySpec::Face {
            angle,
            pass_extension,
            stock_offset,
            padding_left,
            padding_right,
            padding_front,
            padding_back,
            ..
        } = self.strategy
        {
            finite(&field("angle"), angle)?;
            if let Some(e) = pass_extension {
                at_least_zero(&field("pass_extension"), e)?;
            }
            for (name, value) in [
                ("stock_offset", stock_offset),
                ("padding_left", padding_left),
                ("padding_right", padding_right),
                ("padding_front", padding_front),
                ("padding_back", padding_back),
            ] {
                finite(&field(name), value)?;
            }
        }
        if let Some((slope_from, slope_to)) = self.strategy.slopes() {
            if !(slope_from.is_finite() && (0.0..90.0).contains(&slope_from)) {
                return Err(bad(
                    field("slope_from"),
                    slope_from,
                    "at least 0 and less than 90 degrees",
                ));
            }
            if !(slope_to.is_finite() && slope_from < slope_to && slope_to <= 90.0) {
                return Err(bad(
                    field("slope_to"),
                    slope_to,
                    "greater than slope_from and at most 90 degrees",
                ));
            }
        }
        if let StrategySpec::Spiral {
            centre,
            inner_radius,
            outer_radius,
            ..
        }
        | StrategySpec::Radial {
            centre,
            inner_radius,
            outer_radius,
            ..
        } = self.strategy
        {
            check_centred(field, centre, inner_radius, outer_radius)?;
        }
        // One spiral goes round one way, climbing on an inside wall and so
        // conventional on an outside one, or the other way: never both.
        if let StrategySpec::Spiral3d {
            direction: CutDirection::BothWays,
            ..
        }
        | StrategySpec::GrainFinish {
            direction: CutDirection::BothWays,
            ..
        } = self.strategy
        {
            return Err(JobError::NotOffered {
                field: field("direction"),
                value: "both-ways",
                strategy: self.strategy.name(),
            });
        }
        // The split is a slope: above level and short of upright, or one
        // side of it would be no ground at all.
        if let StrategySpec::GrainFinish { split, .. } = self.strategy
            && !(split.is_finite() && split > 0.0 && split < 90.0)
        {
            return Err(bad(field("split"), split, "between 0 and 90 degrees"));
        }
        if let StrategySpec::MorphedSpiral { centre, .. } = self.strategy {
            // Its centre alone: it has no radii.
            check_centred(field, centre, 0.0, 0.0)?;
        }
        if let StrategySpec::Radial {
            angle_from,
            angle_to,
            ..
        } = self.strategy
        {
            finite(&field("angle_from"), angle_from)?;
            if !(angle_to.is_finite() && angle_from < angle_to && angle_to <= angle_from + 360.0) {
                return Err(bad(
                    field("angle_to"),
                    angle_to,
                    "greater than angle_from and at most a turn past it",
                ));
            }
        }
        if let StrategySpec::Adaptive {
            min_cutting_radius,
            rest_machining,
            ignore_stock_less_than,
            min_flat_stepdown,
            min_axial_engagement,
            shallow_areas,
            min_shallow_stepdown,
            max_shallow_stepover,
            stay_down_level,
            stay_down_clearance,
            lift_height,
            ..
        } = self.strategy
        {
            at_least_zero(&field("min_cutting_radius"), min_cutting_radius)?;
            // Read only with rest machining.
            if rest_machining {
                at_least_zero(&field("ignore_stock_less_than"), ignore_stock_less_than)?;
            }
            at_least_zero(&field("min_flat_stepdown"), min_flat_stepdown)?;
            at_least_zero(&field("min_axial_engagement"), min_axial_engagement)?;
            // Read only with shallow areas.
            if shallow_areas {
                positive(&field("min_shallow_stepdown"), min_shallow_stepdown)?;
                positive(&field("max_shallow_stepover"), max_shallow_stepover)?;
            }
            if !(0.0..=100.0).contains(&stay_down_level) {
                return Err(bad(
                    field("stay_down_level"),
                    stay_down_level,
                    "a percentage from 0 to 100",
                ));
            }
            at_least_zero(&field("stay_down_clearance"), stay_down_clearance)?;
            at_least_zero(&field("lift_height"), lift_height)?;
        }
        if let StrategySpec::Adaptive2d {
            min_cutting_radius,
            stay_down_level,
            stay_down_clearance,
            lift_height,
            ..
        } = self.strategy
        {
            at_least_zero(&field("min_cutting_radius"), min_cutting_radius)?;
            if !(0.0..=100.0).contains(&stay_down_level) {
                return Err(bad(
                    field("stay_down_level"),
                    stay_down_level,
                    "a percentage from 0 to 100",
                ));
            }
            at_least_zero(&field("stay_down_clearance"), stay_down_clearance)?;
            at_least_zero(&field("lift_height"), lift_height)?;
        }
        if let StrategySpec::Chamfer2d {
            width,
            tip_offset,
            clearance,
            finishing_overlap,
            ..
        } = self.strategy
        {
            at_least_zero(&field("width"), width)?;
            at_least_zero(&field("tip_offset"), tip_offset)?;
            at_least_zero(&field("clearance"), clearance)?;
            at_least_zero(&field("finishing_overlap"), finishing_overlap)?;
        }
        if let StrategySpec::Engrave {
            depth,
            sharp_corner_angle,
        } = self.strategy
        {
            if let Some(d) = depth {
                positive(&field("depth"), d)?;
            }
            if !(0.0..=180.0).contains(&sharp_corner_angle) {
                return Err(bad(
                    field("sharp_corner_angle"),
                    sharp_corner_angle,
                    "from 0 to 180 degrees",
                ));
            }
        }
        if let StrategySpec::Pencil {
            bitangency_angle,
            overthickness,
            ..
        } = self.strategy
        {
            if !(bitangency_angle > 0.0 && bitangency_angle < 180.0) {
                return Err(bad(
                    field("bitangency_angle"),
                    bitangency_angle,
                    "greater than 0 and less than 180 degrees",
                ));
            }
            at_least_zero(&field("overthickness"), overthickness)?;
        }
        if let StrategySpec::Project { axial_offset, .. } = self.strategy {
            finite(&field("axial_offset"), axial_offset)?;
        }
        if let StrategySpec::Drill {
            peck,
            dwell,
            break_through,
            spot,
            ..
        } = self.strategy
        {
            if let Some(p) = peck {
                positive(&field("peck"), p)?;
            }
            if let Some(d) = dwell {
                at_least_zero(&field("dwell"), d)?;
            }
            if let Some(b) = break_through {
                at_least_zero(&field("break_through"), b)?;
            }
            if let Some(s) = spot {
                positive(&field("spot"), s)?;
            }
        }
        if let StrategySpec::Bore {
            use_ramp_angle,
            ramp_angle,
            pitch,
            ..
        } = self.strategy
        {
            // The angle is what it goes down by, or the pitch: the other is
            // not read.
            if use_ramp_angle {
                if !(ramp_angle > 0.0 && ramp_angle < 90.0) {
                    return Err(bad(
                        field("ramp_angle"),
                        ramp_angle,
                        "greater than 0 and less than 90 degrees",
                    ));
                }
            } else {
                positive(&field("pitch"), pitch)?;
            }
        }
        if let StrategySpec::Thread {
            pitch,
            pitch_diameter_offset,
            ..
        } = self.strategy
        {
            positive(&field("pitch"), pitch)?;
            finite(&field("pitch_diameter_offset"), pitch_diameter_offset)?;
        }
        if let StrategySpec::Bore {
            multiple_passes: true,
            stepovers,
            ..
        }
        | StrategySpec::Circular {
            multiple_passes: true,
            stepovers,
            ..
        }
        | StrategySpec::Thread {
            multiple_passes: true,
            stepovers,
            ..
        } = self.strategy
            && !(1..=MOST_STEPOVERS).contains(&stepovers)
        {
            return Err(bad(
                field("stepovers"),
                f64::from(stepovers),
                "from 1 to 1000",
            ));
        }
        if let StrategySpec::Slot {
            backoff_distance,
            ramp_clearance_height,
            ..
        } = self.strategy
        {
            at_least_zero(&field("backoff_distance"), backoff_distance)?;
            at_least_zero(&field("ramp_clearance_height"), ramp_clearance_height)?;
        }
        if let StrategySpec::Trace {
            axial_offset,
            pass_extension,
            max_angle,
            stepdowns,
            ..
        } = self.strategy
        {
            finite(&field("axial_offset"), axial_offset)?;
            at_least_zero(&field("pass_extension"), pass_extension)?;
            if !(max_angle > 0.0 && max_angle <= 90.0) {
                return Err(bad(
                    field("max_angle"),
                    max_angle,
                    "greater than 0 and at most 90 degrees",
                ));
            }
            // Read only with multiple depths.
            if self.passes.stepdown.is_some() && !(1..=MOST_STEPOVERS).contains(&stepdowns) {
                return Err(bad(
                    field("stepdowns"),
                    f64::from(stepdowns),
                    "from 1 to 1000",
                ));
            }
        }
        Ok(())
    }
}

/// Check a pattern about a centre's centre and radii, `field` naming each: a
/// finite centre, and radii from zero with the inner inside the outer where the
/// outer is given.
fn check_centred(
    field: &dyn Fn(&str) -> String,
    centre: Option<[f64; 2]>,
    inner: f64,
    outer: f64,
) -> Result<(), JobError> {
    for v in centre.into_iter().flatten() {
        finite(&field("centre"), v)?;
    }
    at_least_zero(&field("inner_radius"), inner)?;
    if !(outer.is_finite() && outer >= 0.0 && (outer == 0.0 || inner < outer)) {
        return Err(bad(
            field("outer_radius"),
            outer,
            "zero, or finite and greater than inner_radius",
        ));
    }
    Ok(())
}
