//! Checking a job before anything is computed.

use std::collections::{BTreeMap, BTreeSet};

use super::entries::{self, Entry};
use super::limits;
use super::{
    Arranged, Boundary, CutDirection, Depths, ExpressionOf, FixedBox, Grain, JOB_VERSION, Job,
    JobError, Layout, MOST_COPIES, Machine, Material, Operation, Origin, Repeat, Retraction,
    Rotation, StockSpec, StockToLeave, StrategySpec, SurfaceAction, ToolSpec, Transform,
};
use crate::must::FINITE;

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
    /// the names, the models, and the layouts with their parts and stocks. A
    /// setup still being written does not fail this, so another setup can run.
    pub fn check_common(&self) -> Result<(), JobError> {
        if self.version != JOB_VERSION {
            return Err(JobError::UnsupportedVersion(self.version));
        }
        limits::TOLERANCE.check("tolerance", self.tolerance)?;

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
            // How its file is read: turned by numbers, and scaled by more
            // than nothing, as a part is, so never flattened or mirrored.
            for &v in &model.rotation {
                limits::model::ROTATION.check(format!("model '{}'.rotation", model.name), v)?;
            }
            limits::model::SCALE.check(format!("model '{}'.scale", model.name), model.scale)?;
            let source = |why: String| JobError::ModelSource {
                model: model.name.clone(),
                why,
            };
            if let Some(super::OwnOrigin::Point { at, .. }) = &model.origin
                && !at.iter().all(|v| v.is_finite())
            {
                return Err(source("has an origin whose point is not a number".into()));
            }
            // What it is made as, where the job makes it.
            let made = match (&model.box_size, &model.shape) {
                (Some(_), Some(_)) => {
                    return Err(source(
                        "is a box and a shape too: it is one or the other".into(),
                    ));
                }
                (Some(size), None) => {
                    for &v in size {
                        limits::model::BOX.check(format!("model '{}'.box", model.name), v)?;
                    }
                    Some("box")
                }
                (None, Some(shape)) => {
                    if let Some(why) = shape.fault() {
                        return Err(source(why));
                    }
                    Some(shape.kind())
                }
                (None, None) => None,
            };
            match (made, model.path.is_empty()) {
                (Some(kind), false) => {
                    return Err(source(format!(
                        "has a file and is a {kind} too: it is one or the other"
                    )));
                }
                (None, true) => {
                    return Err(source(
                        "has no file and is not a box or a shape: give it a path, a box or a shape"
                            .into(),
                    ));
                }
                (Some(kind), true) => {
                    if model.units.is_some() {
                        return Err(source(format!(
                            "is a {kind}, which is in millimetres and takes no units"
                        )));
                    }
                    if model.body.is_some() {
                        return Err(source(format!(
                            "is a {kind}, which has no bodies to choose one of: leave body out"
                        )));
                    }
                }
                (None, false) => match model.body {
                    Some(b) if !limits::model::BODY.holds(f64::from(b)) => {
                        return Err(source(
                            "names body 0, and a file's bodies are counted from 1".into(),
                        ));
                    }
                    Some(_) if model.is_stl() => {
                        return Err(source(
                            "is an STL file, which has no bodies to choose one of: leave body out"
                                .into(),
                        ));
                    }
                    _ => {}
                },
            }
        }
        unique("layout", self.layouts.iter().map(|l| l.name.as_str()))?;
        unique("setup", self.setups.iter().map(|s| s.name.as_str()))?;
        self.layouts.iter().try_for_each(|l| self.check_layout(l))?;

        self.check_tool_numbers()
    }

    /// Check layout `layout`: each part a model of the job's, at a
    /// transform in range, on a sheet of the layout's where it names one,
    /// and saying copies or turns only there, a model a sheet arranges a
    /// part once; each stock named once, naming
    /// only parts of the layout, of a material that can be and a shape
    /// that can be built.
    fn check_layout(&self, layout: &Layout) -> Result<(), JobError> {
        let of = &layout.name;
        for part in &layout.parts {
            self.known_models(&format!("layout '{of}'"), [part.model.as_str()])?;
            let mut parts = layout.parts_of(&part.model);
            if let (Some(_), Some(_)) = (parts.next(), parts.next())
                && layout.parts_of(&part.model).any(|(_, p)| p.sheet.is_some())
            {
                return Err(JobError::RepeatedPart {
                    layout: of.clone(),
                    model: part.model.clone(),
                });
            }
            check_transform(&part.transform, |f| {
                format!("layout '{of}' part '{}'.transform.{f}", part.model)
            })?;
            match &part.sheet {
                Some(sheet) => {
                    let arranges = layout
                        .stock(sheet)
                        .is_some_and(|s| matches!(s.spec, StockSpec::Arranged(_)));
                    if !arranges {
                        return Err(JobError::UnknownSheet {
                            layout: of.clone(),
                            model: part.model.clone(),
                            sheet: sheet.clone(),
                        });
                    }
                    if !limits::stock::COPIES.holds(f64::from(part.copies)) {
                        return Err(JobError::Copies {
                            stock: sheet.clone(),
                            model: part.model.clone(),
                            copies: part.copies,
                        });
                    }
                    // Its grain is held to what the sheet's turns are.
                    if let Some(Rotation::Step(step)) = part.turns {
                        limits::stock::STEP.check(
                            format!("layout '{of}' part '{}'.turns.step", part.model),
                            step,
                        )?;
                    }
                    if part.repeat != Repeat::default() {
                        return Err(JobError::RepeatOnSheet {
                            layout: of.clone(),
                            model: part.model.clone(),
                            stock: sheet.clone(),
                        });
                    }
                    if part.transform.position.iter().any(|v| *v != 0.0) {
                        return Err(JobError::PlacedBySheet {
                            model: part.model.clone(),
                            position: part.transform.position,
                            stock: sheet.clone(),
                        });
                    }
                }
                None if part.copies != 1 || part.turns.is_some() => {
                    return Err(JobError::OffSheet {
                        layout: of.clone(),
                        model: part.model.clone(),
                    });
                }
                None => {
                    let r = &part.repeat;
                    if r.across == 0
                        || r.down == 0
                        || u64::from(r.across) * u64::from(r.down) > u64::from(MOST_COPIES)
                    {
                        return Err(JobError::RepeatCopies {
                            layout: of.clone(),
                            model: part.model.clone(),
                            across: r.across,
                            down: r.down,
                        });
                    }
                    limits::part::GAP.check(
                        format!("layout '{of}' part '{}'.repeat.gap", part.model),
                        r.gap,
                    )?;
                }
            }
        }
        if let Some(t) = &layout.tabs {
            let field = |f: &str| format!("layout '{of}'.tabs.{f}");
            limits::tabs::WIDTH.check(field("width"), t.width)?;
            limits::tabs::HEIGHT.check(field("height"), t.height)?;
            limits::tabs::SPACING.check(field("spacing"), t.spacing)?;
        }
        let mut names = BTreeSet::new();
        for stock in &layout.stocks {
            if stock.name.trim().is_empty() {
                return Err(JobError::NoName { what: "stock" });
            }
            if !names.insert(stock.name.as_str()) {
                return Err(JobError::DuplicateStock {
                    layout: of.clone(),
                    name: stock.name.clone(),
                });
            }
            let field = |f: &str| format!("stock '{}'.{f}", stock.name);
            self.known_models(&format!("stock '{}'", stock.name), stock.spec.models())?;
            if let Some(m) = stock.spec.models().into_iter().find(|m| !layout.holds(m)) {
                return Err(JobError::NotAPart {
                    owner: format!("stock '{}'", stock.name),
                    model: m.to_string(),
                    layout: of.clone(),
                });
            }
            if let Some(material) = &stock.material {
                check_material(&stock.name, material, &field)?;
            }
            match &stock.spec {
                StockSpec::Arranged(a) => check_sheet(a, &field)?,
                StockSpec::AroundModels { margin, below, .. } => {
                    for v in margin {
                        limits::stock::MARGIN.check(field("margin"), *v)?;
                    }
                    limits::stock::BELOW.check(field("below"), *below)?;
                }
                StockSpec::FixedBox(FixedBox { size, place, .. }) => {
                    for v in place.iter().filter_map(|p| p.value()) {
                        limits::stock::PLACE.check(field("place"), v)?;
                    }
                    for v in size {
                        limits::stock::SIZE.check(field("size"), *v)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Check the numbers tools are posted under: each machine's
    /// `tool_numbers` name tools of the job and no number nought; on each
    /// machine an NC program posts for, no two tools its NC programs write
    /// come to one number as it numbers them; and the job's own numbers.
    ///
    /// Only tools the operations use reach a machine, so only they must not
    /// share a number; a table may keep a spare with any number it likes. A
    /// machine's tool table is one, so each is across every setup. Two used
    /// tools of one number of the job's own are refused, across every setup,
    /// unless the job has NC programs and every machine they post for numbers
    /// the two apart ([`Job::numbers_apart`]): a job with no machine's numbers
    /// is checked as it always was.
    pub fn check_tool_numbers(&self) -> Result<(), JobError> {
        for (machine, m) in &self.machines {
            for (tool, &number) in &m.tool_numbers {
                if !self.tools.contains_key(tool) {
                    return Err(JobError::UnknownNumberedTool {
                        machine: machine.clone(),
                        tool: tool.clone(),
                    });
                }
                if !limits::output::TOOL_NUMBER.holds(f64::from(number)) {
                    return Err(JobError::ZeroToolNumberOn {
                        machine: machine.clone(),
                        tool: tool.clone(),
                    });
                }
            }
        }
        // The tools the operations use, each once, in the order first used.
        let mut used: Vec<&str> = Vec::new();
        for op in self.setups.iter().flat_map(|s| &s.operations) {
            if let Some((name, _)) = op.tool.as_deref().and_then(|t| self.tools.get_key_value(t))
                && !used.contains(&name.as_str())
            {
                used.push(name);
            }
        }
        let own = |t: &str| self.tools.get(t).map_or(0, |s| s.number);
        for (j, &second) in used.iter().enumerate() {
            let clash = used
                .iter()
                .take(j)
                .find(|&&first| own(first) == own(second) && !self.numbers_apart(first, second));
            if let Some(first) = clash {
                return Err(JobError::DuplicateToolNumber {
                    number: own(second),
                    first: (*first).to_string(),
                    second: second.to_string(),
                });
            }
        }
        // On each machine, the tools its NC programs write, as it numbers them.
        let mut machines: Vec<&str> = Vec::new();
        for o in &self.outputs {
            if !machines.contains(&o.machine.as_str()) {
                machines.push(&o.machine);
            }
        }
        for machine in machines {
            let mut written: Vec<&str> = Vec::new();
            for o in self.outputs.iter().filter(|o| o.machine == machine) {
                for t in self.tools_written_by(o) {
                    if !written.contains(&t) {
                        written.push(t);
                    }
                }
            }
            let on = |t: &str| self.tool_number_on(machine, t).unwrap_or(0);
            for (j, &second) in written.iter().enumerate() {
                if let Some(first) = written.iter().take(j).find(|&&f| on(f) == on(second)) {
                    return Err(JobError::DuplicateToolNumberOn {
                        machine: machine.to_string(),
                        number: on(second),
                        first: (*first).to_string(),
                        second: second.to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Whether tools `first` and `second` are numbered apart wherever they
    /// are posted: the job has NC programs, and each machine one posts for
    /// gives the two different numbers ([`Job::tool_number_on`]). Two tools of
    /// one number of the job's own may then both be used.
    pub fn numbers_apart(&self, first: &str, second: &str) -> bool {
        !self.outputs.is_empty()
            && self.outputs.iter().all(|o| {
                self.tool_number_on(&o.machine, first) != self.tool_number_on(&o.machine, second)
            })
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
        // Each place: a layout of the job, a square way up, a position.
        if setup.places.is_empty() {
            return Err(JobError::NoLayout(name.clone()));
        }
        let mut layouts: Vec<&Layout> = Vec::with_capacity(setup.places.len());
        for (k, place) in setup.places.iter().enumerate() {
            layouts.push(
                self.layout(&place.layout)
                    .ok_or_else(|| JobError::UnknownLayout {
                        setup: name.clone(),
                        layout: place.layout.clone(),
                    })?,
            );
            place
                .orientation
                .check()
                .map_err(|source| JobError::BadOrientation {
                    setup: name.clone(),
                    source,
                })?;
            for (j, v) in place.position.into_iter().enumerate() {
                limits::setup::OFFSET
                    .check(format!("setup '{name}'.place.{}.position.{j}", k + 1), v)?;
            }
        }
        let holds = |model: &str| layouts.iter().any(|l| l.holds(model));
        for (k, v) in setup.origin.offset().into_iter().enumerate() {
            limits::setup::OFFSET.check(format!("setup '{name}'.origin.offset.{k}"), v)?;
        }
        if let Some(m) = setup.models.iter().find(|m| !holds(m)) {
            self.known_models(&format!("setup '{name}'"), [m.as_str()])?;
            return Err(JobError::NotAPart {
                owner: format!("setup '{name}'"),
                model: m.clone(),
                layout: said_layouts(&layouts),
            });
        }
        if layouts.iter().all(|l| setup.machined(l).is_empty()) {
            return Err(JobError::NoModels(name.clone()));
        }
        if layouts.iter().any(|l| l.stocks.is_empty()) {
            return Err(JobError::NoStock(name.clone()));
        }
        self.check_starts(index)?;
        self.check_fixtures(index)?;
        self.check_locate(index)?;
        // Its chips are read against one material, of one grade, whichever
        // place a block is at.
        let mut stocks = layouts.iter().flat_map(|l| l.stocks.iter());
        if let Some(first) = stocks.next()
            && let Some(other) = stocks.find(|s| s.material != first.material)
        {
            return Err(JobError::MixedMaterials {
                setup: name.clone(),
                first: first.name.clone(),
                second: other.name.clone(),
            });
        }
        if setup.operations.is_empty() {
            return Err(JobError::NoOperations(name.clone()));
        }
        // How many copies of `model` the setup stands, its sheets' and its
        // places' together, and how that is said.
        let standing = |model: &str| -> (u32, String) {
            let mut copies = 0u32;
            let mut sheets: Vec<&str> = Vec::new();
            let mut at = Vec::new();
            for l in layouts.iter().filter(|l| l.holds(model)) {
                let (n, sheet) = l.copies(model);
                copies = copies.saturating_add(n);
                at.push(l.name.as_str());
                sheets.extend(sheet);
            }
            let how = match (sheets.as_slice(), at.as_slice()) {
                ([sheet], [_]) => format!("stock '{sheet}' lays {copies} copies of"),
                ([], [layout]) => format!("layout '{layout}' holds {copies} copies of"),
                _ => format!("the setup's places stand {copies} copies of"),
            };
            (copies, how)
        };
        let pick = |owner: String, model: &str, at: &[f64; 3]| {
            if !holds(model) {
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
            if let (copies @ 2.., how) = standing(&point.model) {
                return Err(JobError::ZeroOnCopies {
                    setup: name.clone(),
                    model: point.model.clone(),
                    copies,
                    how,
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
                if let (copies @ 2.., how) = standing(&r.model) {
                    return Err(JobError::MorphOnCopies {
                        op: format!("{name}/{}", op.name),
                        model: r.model.clone(),
                        copies,
                        how,
                    });
                }
            }
        }

        running().try_for_each(|op| op.check(name, &self.tools))?;
        // Each setting as its formula has it, the setup's models', its
        // layout's parts' and stocks', and its own among them: one that
        // cannot be worked out holds what it last came to, which may be
        // stale.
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
}

/// Check `t` is numbers each in its range, `field` naming each of its
/// settings: a part's transform, or a fixture's.
pub(super) fn check_transform(
    t: &Transform,
    field: impl Fn(&str) -> String,
) -> Result<(), JobError> {
    let values = [
        ("position", &t.position, limits::model::POSITION),
        ("rotation", &t.rotation, limits::model::ROTATION),
        ("scale", &t.scale, limits::model::SCALE),
    ];
    for (f, vs, range) in values {
        for &v in vs {
            range.check(field(f), v)?;
        }
    }
    Ok(())
}

/// The names of `layouts`, each once, as a sentence says them: `board`, or
/// `board' or 'jig` inside the quotes a message puts round one.
fn said_layouts(layouts: &[&Layout]) -> String {
    let mut names: Vec<&str> = Vec::with_capacity(layouts.len());
    for l in layouts {
        if !names.contains(&l.name.as_str()) {
            names.push(&l.name);
        }
    }
    names.join("' or '")
}

/// Check sheet `a` can be arranged, `field` naming each of its settings: it
/// has a size, its spacing and border are distances, the border leaves room
/// inside it, and its step is a step. Its parts are its layout's to check
/// ([`Job::check_layout`]).
fn check_sheet(a: &Arranged, field: &dyn Fn(&str) -> String) -> Result<(), JobError> {
    for v in a.size {
        limits::stock::SIZE.check(field("size"), v)?;
    }
    for v in a.corner {
        limits::stock::CORNER.check(field("corner"), v)?;
    }
    limits::stock::SPACING.check(field("spacing"), a.spacing)?;
    limits::stock::BORDER.check(field("border"), a.border)?;
    // Within its range, and against the sheet's size, which its range
    // alone cannot say.
    if 2.0 * a.border >= a.size[0].min(a.size[1]) {
        return Err(bad(
            field("border"),
            a.border,
            "less than half the sheet's length and its width",
        ));
    }
    let step = |r: Rotation, at: String| match r {
        Rotation::Step(step) => limits::stock::STEP.check(at, step),
        _ => Ok(()),
    };
    step(a.rotation, field("rotation.step"))?;
    Ok(())
}

/// `field`'s `value`, which is not `range`.
fn bad(field: impl Into<String>, value: f64, range: &'static str) -> JobError {
    JobError::BadValue {
        field: field.into(),
        value,
        range,
    }
}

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
    if let Some(d) = material.density {
        limits::material::DENSITY.check(field("material.density"), d)?;
    }
    if let Some(Grain::Angle(a)) = material.grain {
        limits::material::GRAIN.check(field("material.grain"), a)?;
    }
    Ok(())
}

/// Check `value`, the setting `entry` declares, is in the range its entry
/// holds it to, `field` naming its place in the operation.
fn within(field: &dyn Fn(&str) -> String, entry: &Entry, value: f64) -> Result<(), JobError> {
    entry.check(field(entry.path), value)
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
            within(&field, &entries::MARGIN, self.boundary.margin)?;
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
            within(&field, &entries::STEPDOWN, stepdown)?;
            // A fine stepdown no finer than the stepdown would add no level:
            // said, rather than left to do nothing.
            if let Some(fine) = self.passes.fine_stepdown.filter(|_| uses.fine_stepdown) {
                within(&field, &entries::FINE_STEPDOWN, fine)?;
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
            (&entries::CLEARANCE_OFFSET, Some(h.clearance)),
            (&entries::RETRACT_OFFSET, retract.then_some(h.retract)),
            (&entries::TOP_OFFSET, h.top.filter(|_| uses.top.is_some())),
            (
                &entries::BOTTOM_OFFSET,
                h.bottom.filter(|_| uses.bottom.is_some()),
            ),
        ];
        for (entry, height) in used {
            if let Some(height) = height {
                within(field, entry, height.offset)?;
            }
        }
        Ok(())
    }

    /// Check the passes' values its strategy uses, `field` naming each.
    fn check_passes(&self, field: &dyn Fn(&str) -> String) -> Result<(), JobError> {
        let uses = self.strategy.uses();
        if uses.stepover {
            // Adaptive clearing's load and a 3D spiral's most apart are held
            // as every stepover is.
            within(field, &entries::STEPOVER, self.passes.stepover)?;
        }
        if uses.feed {
            within(field, &entries::FEED, self.passes.feed)?;
        }
        if let Some(t) = self.passes.smoothing_tolerance.filter(|_| uses.smoothing) {
            within(field, &entries::SMOOTHING_TOLERANCE, t)?;
        }
        if self.passes.use_grain && uses.grain {
            within(
                field,
                &entries::AGAINST_GRAIN_FEED,
                self.passes.against_grain_feed,
            )?;
        }
        if let Some(f) = self
            .passes
            .feed_optimization
            .filter(|_| uses.feed_optimization)
        {
            within(
                field,
                &entries::MAX_DIRECTIONAL_CHANGE,
                f.max_directional_change,
            )?;
            if let Some(r) = f.reduced_feed_radius {
                within(field, &entries::REDUCED_FEED_RADIUS, r)?;
            }
            if let Some(d) = f.reduced_feed_distance {
                within(field, &entries::REDUCED_FEED_DISTANCE, d)?;
            }
            if let Some(feed) = f.reduced_feed {
                within(field, &entries::REDUCED_FEED, feed)?;
            }
        }
        if let Some(rpm) = self.passes.rpm {
            within(field, &entries::RPM, f64::from(rpm))?;
        }
        if uses.cut_step {
            within(field, &entries::MAX_CUT_STEP, self.passes.max_cut_step)?;
        }
        self.stock_to_leave()
            .check(&field("passes.stock_to_leave"))?;
        if let Some(f) = self.passes.finishing.filter(|_| uses.finishing) {
            if let Some(n) = f.passes {
                within(field, &entries::FINISHING_PASSES, f64::from(n))?;
            }
            if let Some(s) = f.stepover {
                within(field, &entries::FINISHING_STEPOVER, s)?;
            }
            if let Some(v) = f.feed {
                within(field, &entries::FINISHING_FEED, v)?;
            }
        }
        Ok(())
    }

    /// Check the linking values its strategy uses, `field` naming each.
    fn check_linking(&self, field: &dyn Fn(&str) -> String) -> Result<(), JobError> {
        let (uses, l) = (self.strategy.uses(), &self.linking);
        within(field, &entries::RETRACT_FEED, l.retract_feed)?;
        within(field, &entries::PLUNGE_FEED, l.plunge_feed)?;
        // Every strategy's links are made above the material.
        within(field, &entries::SAFE_DISTANCE, l.safe_distance)?;
        if uses.stay_down
            && let Some(d) = l.stay_down
        {
            within(field, &entries::STAY_DOWN, d)?;
        }
        if uses.lead_radius
            && let Some(r) = l.lead_radius
        {
            within(field, &entries::LEAD_RADIUS, r)?;
        }
        if uses.ramp {
            within(field, &entries::RAMP_ANGLE, l.ramp_angle)?;
            if let Some(f) = l.ramp_feed {
                within(field, &entries::RAMP_FEED, f)?;
            }
            // A slot's is held as every other's.
            if let Some(d) = l.ramp_stepdown {
                within(field, &entries::RAMP_STEPDOWN, d)?;
            }
        }
        // Held wherever given: a thread's and a pocket's finishing passes
        // use them too.
        if let Some(leads) = l.leads {
            if let Some(r) = leads.radius {
                within(field, &entries::LEAD_ARC, r)?;
            }
            within(field, &entries::LEAD_SWEEP, leads.sweep)?;
            for (entry, v) in [
                (&entries::LEAD_STRAIGHT, leads.straight),
                (&entries::LEAD_VERTICAL, leads.vertical),
            ] {
                if let Some(v) = v {
                    within(field, entry, v)?;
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
            within(field, &entries::HELIX_DIAMETER, d)?;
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
            let at = |e: &Entry| field(&e.path.replace("group.", &format!("group.{k}.")));
            entries::SURFACE_GROUP_RADIAL.check(at(&entries::SURFACE_GROUP_RADIAL), g.radial)?;
            entries::SURFACE_GROUP_AXIAL.check(at(&entries::SURFACE_GROUP_AXIAL), g.axial)?;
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
            within(field, &entries::ANGLE, angle)?;
            if let Some(e) = pass_extension {
                within(field, &entries::FACE_PASS_EXTENSION, e)?;
            }
            for (entry, value) in [
                (&entries::STOCK_OFFSET, stock_offset),
                (&entries::PADDING_LEFT, padding_left),
                (&entries::PADDING_RIGHT, padding_right),
                (&entries::PADDING_FRONT, padding_front),
                (&entries::PADDING_BACK, padding_back),
            ] {
                within(field, entry, value)?;
            }
        }
        if let Some((slope_from, slope_to)) = self.strategy.slopes() {
            within(field, &entries::SLOPE_FROM, slope_from)?;
            // Above the slope from, which its range alone cannot say.
            if !(slope_to.is_finite() && slope_from < slope_to && slope_to <= 90.0) {
                return Err(bad(
                    field(entries::SLOPE_TO.path),
                    slope_to,
                    entries::SLOPE_TO.range().map_or(FINITE, |r| r.words),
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
        if let StrategySpec::GrainFinish { split, .. } = self.strategy {
            within(field, &entries::SPLIT, split)?;
        }
        if let StrategySpec::MorphedSpiral { centre, .. } = self.strategy {
            // Its centre alone: it has no radii.
            for v in centre.into_iter().flatten() {
                within(field, &entries::MORPH_CENTRE, v)?;
            }
        }
        if let StrategySpec::Radial {
            angle_from,
            angle_to,
            ..
        } = self.strategy
        {
            within(field, &entries::ANGLE_FROM, angle_from)?;
            // Past the angle from, which its range alone cannot say.
            if !(angle_to.is_finite() && angle_from < angle_to && angle_to <= angle_from + 360.0) {
                return Err(bad(
                    field(entries::ANGLE_TO.path),
                    angle_to,
                    entries::ANGLE_TO.range().map_or(FINITE, |r| r.words),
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
            within(field, &entries::MIN_CUTTING_RADIUS, min_cutting_radius)?;
            // Read only with rest machining.
            if rest_machining {
                within(
                    field,
                    &entries::IGNORE_STOCK_LESS_THAN,
                    ignore_stock_less_than,
                )?;
            }
            within(field, &entries::MIN_FLAT_STEPDOWN, min_flat_stepdown)?;
            within(field, &entries::MIN_AXIAL_ENGAGEMENT, min_axial_engagement)?;
            // Read only with shallow areas.
            if shallow_areas {
                within(field, &entries::MIN_SHALLOW_STEPDOWN, min_shallow_stepdown)?;
                within(field, &entries::MAX_SHALLOW_STEPOVER, max_shallow_stepover)?;
            }
            within(field, &entries::ADAPTIVE_STAY_DOWN_LEVEL, stay_down_level)?;
            within(field, &entries::STAY_DOWN_CLEARANCE, stay_down_clearance)?;
            within(field, &entries::LIFT_HEIGHT, lift_height)?;
        }
        if let StrategySpec::Adaptive2d {
            min_cutting_radius,
            stay_down_level,
            stay_down_clearance,
            lift_height,
            ..
        } = self.strategy
        {
            within(field, &entries::MIN_CUTTING_RADIUS, min_cutting_radius)?;
            within(
                field,
                &entries::ADAPTIVE_2D_STAY_DOWN_LEVEL,
                stay_down_level,
            )?;
            within(field, &entries::STAY_DOWN_CLEARANCE, stay_down_clearance)?;
            within(field, &entries::LIFT_HEIGHT, lift_height)?;
        }
        if let StrategySpec::Chamfer2d {
            width,
            tip_offset,
            clearance,
            finishing_overlap,
            ..
        } = self.strategy
        {
            within(field, &entries::CHAMFER_WIDTH, width)?;
            within(field, &entries::TIP_OFFSET, tip_offset)?;
            within(field, &entries::CHAMFER_CLEARANCE, clearance)?;
            within(field, &entries::FINISHING_OVERLAP, finishing_overlap)?;
        }
        if let StrategySpec::Engrave {
            depth,
            sharp_corner_angle,
        } = self.strategy
        {
            if let Some(d) = depth {
                within(field, &entries::DEPTH, d)?;
            }
            within(field, &entries::SHARP_CORNER_ANGLE, sharp_corner_angle)?;
        }
        if let StrategySpec::Pencil {
            bitangency_angle,
            overthickness,
            ..
        } = self.strategy
        {
            within(field, &entries::BITANGENCY_ANGLE, bitangency_angle)?;
            within(field, &entries::OVERTHICKNESS, overthickness)?;
        }
        if let StrategySpec::Project { axial_offset, .. } = self.strategy {
            within(field, &entries::PROJECT_AXIAL_OFFSET, axial_offset)?;
        }
        if let StrategySpec::Drill {
            peck,
            dwell,
            break_through,
            spot,
            ..
        } = self.strategy
        {
            for (entry, value) in [
                (&entries::PECK, peck),
                (&entries::DWELL, dwell),
                (&entries::BREAK_THROUGH, break_through),
                (&entries::SPOT, spot),
            ] {
                if let Some(v) = value {
                    within(field, entry, v)?;
                }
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
                within(field, &entries::BORE_RAMP_ANGLE, ramp_angle)?;
            } else {
                within(field, &entries::BORE_PITCH, pitch)?;
            }
        }
        if let StrategySpec::Thread {
            pitch,
            pitch_diameter_offset,
            ..
        } = self.strategy
        {
            within(field, &entries::THREAD_PITCH, pitch)?;
            within(
                field,
                &entries::PITCH_DIAMETER_OFFSET,
                pitch_diameter_offset,
            )?;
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
        } = self.strategy
        {
            within(field, &entries::STEPOVERS, f64::from(stepovers))?;
        }
        if let StrategySpec::Thread {
            multiple_passes: true,
            stepovers,
            ..
        } = self.strategy
        {
            within(field, &entries::THREAD_STEPOVERS, f64::from(stepovers))?;
        }
        if let StrategySpec::Slot {
            backoff_distance,
            ramp_clearance_height,
            ..
        } = self.strategy
        {
            within(field, &entries::BACKOFF_DISTANCE, backoff_distance)?;
            within(
                field,
                &entries::RAMP_CLEARANCE_HEIGHT,
                ramp_clearance_height,
            )?;
        }
        if let StrategySpec::Trace {
            axial_offset,
            pass_extension,
            max_angle,
            stepdowns,
            ..
        } = self.strategy
        {
            within(field, &entries::TRACE_AXIAL_OFFSET, axial_offset)?;
            within(field, &entries::TRACE_PASS_EXTENSION, pass_extension)?;
            within(field, &entries::MAX_ANGLE, max_angle)?;
            // Read only with multiple depths.
            if self.passes.stepdown.is_some() {
                within(field, &entries::STEPDOWNS, f64::from(stepdowns))?;
            }
        }
        Ok(())
    }
}

/// Check a spiral's or a radial's centre and radii, `field` naming each: a
/// finite centre, and radii from zero with the inner inside the outer where
/// the outer is given.
fn check_centred(
    field: &dyn Fn(&str) -> String,
    centre: Option<[f64; 2]>,
    inner: f64,
    outer: f64,
) -> Result<(), JobError> {
    for v in centre.into_iter().flatten() {
        within(field, &entries::CENTRE, v)?;
    }
    within(field, &entries::INNER_RADIUS, inner)?;
    // Beyond the inner, which its range alone cannot say.
    if !(outer.is_finite() && outer >= 0.0 && (outer == 0.0 || inner < outer)) {
        return Err(bad(
            field(entries::OUTER_RADIUS.path),
            outer,
            entries::OUTER_RADIUS.range().map_or(FINITE, |r| r.words),
        ));
    }
    Ok(())
}
