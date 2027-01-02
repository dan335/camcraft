//! A stock's panel, laid out as the tool library lays out a tool: a drawing of
//! the block around the part, its size and corners in figures, then its fields.
//! For a fixed box, those are one row per axis with the size, the place and the
//! offset side by side. For a box around models, they are one row per margin.
//! An arranged sheet has a panel of its own, in `sheet`. A stock is its
//! layout's ([decision 0091]): the models it is around or placed against are
//! that layout's parts, and a sheet lays the parts that name it.
//!
//! [decision 0091]: ../../../../docs/decisions/0091-layouts.md

use camcraft_geom::mesh::Aabb;
use camcraft_job::limits::stock as limits;
use camcraft_job::quantity::Quantity;
use camcraft_job::{
    Arranged, ExpressionOf, FixedBox, Layout, LengthUnit, Place, StockSpec, starting,
};
use eframe::egui;
use glam::DVec3;

use super::material;
use super::parts::{Names, all_model_bounds, model_sizes, names, size_text, used_by};
use super::sheet::{self, on_other_sheets};
use super::{ViewPicks, header};
use crate::document::{Document, Level, Selection};
use camcraft_ui::field::choice;
use camcraft_ui::form::Form;
use camcraft_ui::help::Help;
use camcraft_ui::help::topics::stock as topics;
use camcraft_ui::measure::Measure;
use camcraft_ui::theme;
use camcraft_ui::typed;
use camcraft_ui::widgets::{self, Size, Variant, form, hint};

/// How tall the drawing is, as the tool's.
const PICTURE: f32 = 180.0;
/// How wide a place chooser is, so the rows' offsets line up.
const PLACE_WIDTH: f32 = 116.0;

/// Stock `name` of layout `layout`'s panel. The model whose every copy it
/// lights, for the view to light too: a sheet's part under the pointer, or
/// chosen.
pub(super) fn stock(
    ui: &mut egui::Ui,
    doc: &mut Document,
    m: Measure,
    (layout, name): (&str, &str),
) -> Option<String> {
    let Some(i) = doc
        .job
        .layout(layout)
        .and_then(|l| l.stocks.iter().position(|x| x.name == name))
    else {
        doc.select(match doc.job.layout(layout) {
            Some(_) => Selection::Layout(layout.to_string()),
            None => Selection::Layouts,
        });
        return None;
    };
    let id = ui.id().with(("stock", layout, name));
    let what = Selection::Stock(layout.to_string(), name.to_string());
    if header(ui, "Stock", id, name, (doc, what)) {
        return None;
    }
    let l = doc.job.layout(layout)?;
    let part_names: Vec<String> = l.models().map(str::to_string).collect();
    // A sheet as it is laid out before this frame's edits: drawn, then edited.
    let shown = l.stocks.get(i).and_then(|s| match &s.spec {
        StockSpec::Arranged(a) => sheet::Shown::of(doc, l, name, a),
        StockSpec::AroundModels { .. } | StockSpec::FixedBox(_) => None,
    });
    // Each part's own size, for a sheet's rows: a sheet is sized against them.
    let sizes = if shown.is_some() {
        model_sizes(doc, layout)
    } else {
        Vec::new()
    };
    let elsewhere = on_other_sheets(l, name);
    let fit = all_model_bounds(doc, layout);
    let seatable = seatable(l, name);
    // Each of its parts' formulas, for a sheet's rows.
    let part_formulas: Vec<(String, camcraft_ui::formulas::Formulas)> = l
        .sheet_parts_at(name)
        .map(|(index, p)| {
            let of = ExpressionOf::Part {
                layout: layout.to_string(),
                index,
                model: p.model.clone(),
            };
            (
                p.model.clone(),
                camcraft_ui::formulas::of(&doc.job, doc.faults_of(&of), p, None, m),
            )
        })
        .collect();
    let was_sheet = l
        .stocks
        .get(i)
        .is_some_and(|s| matches!(s.spec, StockSpec::Arranged(_)));
    let spec = doc
        .job
        .layout_mut(layout)?
        .stocks
        .get_mut(i)
        .map(|s| &mut s.spec)?;
    let mut shape = Form::of(&*spec, &StockSpec::starting(m.length_unit()));
    form(ui, "stock", |ui| {
        shape.row(ui, &topics::SHAPE, "kind", |ui| {
            kind_choice(ui, spec, fit, m.length_unit());
        });
    });
    shape.apply(spec);
    let is_sheet = matches!(spec, StockSpec::Arranged(_));
    // Made a sheet, it lays the parts it can; made a box, it lays none, each
    // then standing where its transform puts it.
    if is_sheet != was_sheet
        && let Some(l) = doc.job.layout_mut(layout)
    {
        for p in &mut l.parts {
            if is_sheet && seatable.contains(&p.model) {
                p.put_on_sheet(name);
            } else if !is_sheet && p.sheet.as_deref() == Some(name) {
                p.take_off_sheet();
            }
        }
    }
    ui.add_space(theme::SPACE_4);

    // The block as it stands before this frame's edits: drawn, then edited. A
    // sheet draws itself.
    if !is_sheet {
        let placed = doc
            .job
            .layout(layout)
            .and_then(|l| placement(doc, l, l.stocks.get(i)?));
        if let Some(p) = &placed {
            paint_stock(ui, p, m);
            ui.add_space(theme::SPACE_3);
        }
        corners(ui, placed.as_ref(), m);
        ui.add_space(theme::SPACE_4);
    }

    let doc_id = doc.id;
    let of = ExpressionOf::Stock {
        layout: layout.to_string(),
        stock: name.to_string(),
    };
    let formulas = doc
        .job
        .layout(layout)
        .and_then(|l| l.stocks.get(i))
        .map(|s| camcraft_ui::formulas::of(&doc.job, doc.faults_of(&of), s, None, m))?;
    let Layout { parts, stocks, .. } = doc.job.layout_mut(layout)?;
    let stock = stocks.get_mut(i)?;
    let (spec, kept) = (&mut stock.spec, &mut stock.expressions);
    let def = default_of(spec, fit, m.length_unit());
    let mut d = Form::of(&*spec, &def).formulas_kept(formulas, kept, "");
    let mut lit = None;
    match spec {
        StockSpec::Arranged(a) => {
            let cx = sheet::Context {
                doc: doc_id,
                layout,
                stock: name,
                id: id.with("parts"),
                models: &part_names,
                elsewhere: elsewhere.as_ref(),
                shown,
                sizes: &sizes,
                formulas: &part_formulas,
            };
            lit = sheet::panel(ui, &mut d, m, (a, parts), &cx);
        }
        StockSpec::AroundModels {
            models,
            margin,
            below,
        } => {
            margins(ui, &mut d, m, margin, below);
            ui.add_space(theme::SPACE_4);
            models_list(ui, (id.with("around"), "Around"), &part_names, models);
        }
        StockSpec::FixedBox(b) => {
            axes(ui, &mut d, m, b);
            ui.add_space(theme::SPACE_3);
            if ui
                .add_enabled_ui(fit.is_some(), |ui| {
                    widgets::button(ui, Variant::Secondary, Size::Sm, None, "Fit to the models")
                })
                .inner
                .on_hover_text("Size it to the models, centered on them")
                .clicked()
                && let Some(f) = fit
            {
                *b = FixedBox {
                    models: std::mem::take(&mut b.models),
                    ..FixedBox::centred(f.extent().to_array())
                };
            }
            ui.add_space(theme::SPACE_4);
            models_list(
                ui,
                (id.with("against"), "Placed against"),
                &part_names,
                &mut b.models,
            );
        }
    }
    d.apply_kept(spec, kept);
    ui.add_space(theme::SPACE_5);
    let mut made_metal = false;
    let unit = doc.job.unit;
    if let Some(stock) = doc.job.layout_mut(layout).and_then(|l| l.stocks.get_mut(i)) {
        let was_metal = stock.material.is_some_and(|m| m.kind.is_metal());
        material::card(ui, &mut stock.material, unit);
        made_metal = !was_metal && stock.material.is_some_and(|m| m.kind.is_metal());
    }
    // Made a metal before the job has operations, the job takes a metal's
    // tolerance ([decision 0083]), and the log says so.
    if made_metal && doc.job.fit_tolerance_to_metal() {
        doc.note(
            Level::Info,
            format!(
                "the job's tolerance is now {}, a metal's default",
                m.length_trimmed(doc.job.tolerance)
            ),
        );
    }
    ui.add_space(theme::SPACE_4);
    used_by(
        ui,
        doc,
        |s| s.holds(layout),
        "No setup cuts its layout yet.",
        "Cut by",
    );
    lit
}

/// What a sheet made of stock `name` of layout `l` starts with: its parts
/// that no other sheet lays, but for those of a model it holds more than
/// once, which goes on no sheet ([`on_other_sheets`] says so in its panel).
fn seatable(l: &Layout, name: &str) -> Vec<String> {
    l.parts
        .iter()
        .filter(|p| p.sheet.as_deref().is_none_or(|s| s == name))
        .filter(|p| l.parts_of(&p.model).nth(1).is_none())
        .map(|p| p.model.clone())
        .collect()
}

/// What each setting of a stock shaped `spec` shows as changed from, and goes
/// back to: a new one of its kind's in a job in `unit`, holding the models
/// it holds, a fixed box's sized to the models `fit`.
fn default_of(spec: &StockSpec, fit: Option<Aabb>, unit: LengthUnit) -> StockSpec {
    match spec {
        StockSpec::AroundModels { models, .. } => match StockSpec::starting(unit) {
            StockSpec::AroundModels { margin, below, .. } => StockSpec::AroundModels {
                models: models.clone(),
                margin,
                below,
            },
            other => other,
        },
        StockSpec::FixedBox(b) => StockSpec::FixedBox(FixedBox {
            models: b.models.clone(),
            ..FixedBox::centred(box_size(fit, unit))
        }),
        // Its size is its own, which nothing defaults.
        StockSpec::Arranged(a) => StockSpec::Arranged(Arranged::starting(a.size, unit)),
    }
}

/// The size a fixed box starts at: the models' `fit`, or before any are
/// loaded, [`starting::FIXED_BOX`] in a job in `unit`.
fn box_size(fit: Option<Aabb>, unit: LengthUnit) -> [f64; 3] {
    fit.map_or(starting::FIXED_BOX.of(unit), |f| f.extent().to_array())
}

/// The models a box is around or placed against, under its `title`, by name
/// from `all`; an `id` to keep its list's state by.
fn models_list(
    ui: &mut egui::Ui,
    (id, title): (egui::Id, &str),
    all: &[String],
    models: &mut Vec<String>,
) {
    names(
        ui,
        &Names {
            id,
            title,
            topic: None,
            all,
            empty: "Every model in this layout.",
            pick: None,
            more: None,
            withheld: None,
        },
        models,
        ViewPicks::default(),
        &mut Vec::new(),
    );
}

/// The choice of a stock's kind. A new choice starts as a new one of its kind
/// starts in a job in `unit`: a fixed box sized to the models `fit`, a sheet
/// a whole board as it is sold ([`starting::SHEET`]), laying the parts of
/// its layout no other sheet lays.
fn kind_choice(ui: &mut egui::Ui, spec: &mut StockSpec, fit: Option<Aabb>, unit: LengthUnit) {
    let text = |s: &StockSpec| match s {
        StockSpec::AroundModels { .. } => "around models",
        StockSpec::FixedBox(_) => "fixed box",
        StockSpec::Arranged(_) => "arranged sheet",
    };
    choice::Select::new("stock-kind", text(spec)).show(ui, |list| {
        let size = box_size(fit, unit);
        let choices = [
            (
                StockSpec::starting(unit),
                "A box round the models, grown by margins",
            ),
            (
                StockSpec::FixedBox(FixedBox::centred(size)),
                "A box of a size you give, placed against the models",
            ),
            (
                StockSpec::Arranged(Arranged::starting(starting::SHEET.of(unit), unit)),
                "A board with the models arranged on it to fit",
            ),
        ];
        for (choice, why) in choices {
            let on = std::mem::discriminant(spec) == std::mem::discriminant(&choice);
            if list.option_said(on, text(&choice), why) {
                *spec = choice;
            }
        }
    });
}

/// One axis of a fixed box, as a person names its sides.
struct Axis {
    letter: &'static str,
    low: &'static str,
    high: &'static str,
    low_hint: &'static str,
    high_hint: &'static str,
}

const AXES: [Axis; 3] = [
    Axis {
        letter: "X",
        low: "from left",
        high: "from right",
        low_hint: "Its left side (−X) this far past the models'",
        high_hint: "Its right side (+X) this far past the models'",
    },
    Axis {
        letter: "Y",
        low: "from front",
        high: "from back",
        low_hint: "Its front (−Y) this far past the models'",
        high_hint: "Its back (+Y) this far past the models'",
    },
    Axis {
        letter: "Z",
        low: "from bottom",
        high: "from top",
        low_hint: "Its bottom this far below the models'",
        high_hint: "Its top this far above the models'",
    },
];

/// A fixed box's size and place, a row an axis: the size, where it sits against
/// the models, and by how much.
fn axes(ui: &mut egui::Ui, d: &mut Form<StockSpec>, m: Measure, b: &mut FixedBox) {
    egui::Grid::new("stock-axes")
        .num_columns(4)
        .spacing([theme::SPACE_3, theme::ROW_GAP])
        .show(ui, |ui| {
            ui.label("");
            for topic in [&topics::SIZE, &topics::POSITION, &topics::OFFSET] {
                ui.label(widgets::section_label(topic.title)).help(topic);
            }
            ui.end_row();
            for (k, ((axis, size), place)) in
                AXES.iter().zip(&mut b.size).zip(&mut b.place).enumerate()
            {
                let letter = axis.letter.to_lowercase();
                let path = format!("size.{k},{letter}");
                ui.label(d.tint(widgets::mono(axis.letter, theme::TEXT_SM), &path));
                d.field(ui, &format!("size.{k}"), |ui| {
                    ui.add(m.field(size, Quantity::Length).within(limits::SIZE))
                        .help(&topics::SIZE);
                });
                typed::named(&letter, || place_choice(ui, axis, place));
                ui.horizontal(|ui| {
                    match place {
                        Place::Center {} => {}
                        Place::Min { offset: v } | Place::Max { offset: v } => {
                            d.field(ui, &format!("{letter}.offset"), |ui| {
                                ui.add(m.field(v, Quantity::Length).within(limits::PLACE))
                                    .help(&topics::OFFSET);
                            });
                        }
                        Place::At { coordinate: v } => {
                            d.field(ui, &format!("{letter}.coordinate"), |ui| {
                                ui.add(m.field(v, Quantity::Length).within(limits::PLACE))
                                    .help(&topics::OFFSET);
                            });
                        }
                    }
                    d.reset(ui, &path);
                });
                ui.end_row();
            }
        });
}

/// Where a fixed box sits on one axis. A new choice keeps the number already
/// there, so a person switching sides does not lose it.
fn place_choice(ui: &mut egui::Ui, axis: &Axis, p: &mut Place) {
    let at = format!("at {}", axis.letter);
    let text = |p: &Place| match p {
        Place::Center {} => "centered",
        Place::Min { .. } => axis.low,
        Place::Max { .. } => axis.high,
        Place::At { .. } => at.as_str(),
    };
    let keep = p.value().unwrap_or(0.0);
    choice::Select::new(("stock-place", axis.letter), text(p))
        .width(PLACE_WIDTH)
        .show(ui, |list| {
            for (choice, why) in [
                (Place::Center {}, "Centered on the models"),
                (Place::Min { offset: keep }, axis.low_hint),
                (Place::Max { offset: keep }, axis.high_hint),
                (
                    Place::At { coordinate: keep },
                    "Its low side at this model coordinate, wherever the models are",
                ),
            ] {
                let on = std::mem::discriminant(p) == std::mem::discriminant(&choice);
                if list.option_said(on, text(&choice), why) {
                    *p = choice;
                }
            }
        })
        .help(&topics::POSITION);
}

/// A box around models' margins, a row each, by the axis it grows along.
fn margins(
    ui: &mut egui::Ui,
    d: &mut Form<StockSpec>,
    m: Measure,
    margin: &mut [f64; 3],
    below: &mut f64,
) {
    egui::Grid::new("stock-margins")
        .num_columns(3)
        .spacing([theme::SPACE_3, theme::ROW_GAP])
        .show(ui, |ui| {
            ui.label("");
            ui.label(widgets::section_label("Margin"));
            ui.label("");
            ui.end_row();
            let [x, y, z] = margin;
            let (margin, under) = (limits::MARGIN, limits::BELOW);
            for (letter, side, v, topic, (path, range)) in [
                ("X", "each side", x, &topics::MARGIN_X, ("margin.0", margin)),
                ("Y", "each side", y, &topics::MARGIN_Y, ("margin.1", margin)),
                ("Z", "on top", z, &topics::MARGIN_TOP, ("margin.2", margin)),
                (
                    "",
                    "underneath",
                    below,
                    &topics::MARGIN_UNDER,
                    ("below", under),
                ),
            ] {
                ui.label(widgets::mono(letter, theme::TEXT_SM));
                let label = widgets::hint_text(side);
                ui.label(d.tint(label, path)).help(topic);
                ui.horizontal(|ui| {
                    d.field(ui, path, |ui| {
                        ui.add(m.field(v, Quantity::Length).within(range))
                            .help(topic);
                    });
                    d.reset(ui, path);
                });
                ui.end_row();
            }
        });
}

/// Where a stock is: the block and the models it is around or placed
/// against, in model coordinates.
struct Placement {
    stock: Aabb,
    /// The models, when the block depends on them.
    part: Option<Aabb>,
}

/// Stock `stock` of layout `l`, a box, where its layout's parts loaded put
/// it; `None` while one it is around is not loaded.
fn placement(doc: &Document, l: &Layout, stock: &camcraft_job::StockDef) -> Option<Placement> {
    let bodies = doc.bodies_of(&l.name);
    let block = camcraft_engine::setup::stock_block(l, stock, &bodies).ok()?;
    let around: Vec<String> = l
        .block_models(stock)
        .into_iter()
        .map(str::to_string)
        .collect();
    let part = camcraft_engine::setup::bounds_of(l, &around, &bodies).ok();
    Some(Placement { stock: block, part })
}

/// The block's size, the size of the models it is around or placed against,
/// and its corners in model coordinates.
fn corners(ui: &mut egui::Ui, placed: Option<&Placement>, m: Measure) {
    let Some(p) = placed else {
        hint(ui, "Its size shows once its layout's models are loaded.");
        return;
    };
    let point = |p: DVec3| {
        format!(
            "{}, {}, {}",
            m.number(p.x, 2),
            m.number(p.y, 2),
            m.number(p.z, 2)
        )
    };
    let value = |text: String| widgets::mono(text, theme::TEXT_SM);
    form(ui, "stock-corners", |ui| {
        widgets::key_label(ui, "Stock");
        ui.label(value(size_text(m, p.stock.extent(), 2)));
        ui.end_row();
        if let Some(part) = &p.part {
            widgets::key_label(ui, "Models");
            ui.label(value(size_text(m, part.extent(), 2)))
                .on_hover_text("The box round the models it is sized or placed against");
            ui.end_row();
        }
        widgets::key_label(ui, "From");
        ui.label(value(point(p.stock.min)));
        ui.end_row();
        widgets::key_label(ui, "To");
        ui.label(value(point(p.stock.max)));
        ui.end_row();
    });
}

/// The block and the models it is around, to scale: from the top on the left,
/// from the front on the right, on the grid the tool's drawing is on, with the
/// block's size under each. The block is amber, as the cutter is in the tool's:
/// it is what the panel edits.
fn paint_stock(ui: &mut egui::Ui, p: &Placement, m: Measure) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), PICTURE),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, theme::RADIUS_SM, theme::egui_color(theme::bg()));
    widgets::grid_background(&painter, rect);
    painter.rect_stroke(
        rect,
        theme::RADIUS_SM,
        egui::Stroke::new(1.0, theme::egui_color(theme::border())),
        egui::StrokeKind::Inside,
    );
    let caption = theme::caption(ui.style());
    let quiet = theme::egui_color(theme::text_3());
    let s = p.stock;
    let all = p.part.map_or(s, |part| s.union(&part));
    let e = all.extent();

    // Two views side by side, one scale for both, a label over each and the
    // block's size under it.
    let pad = 16.0_f32;
    let (above, below) = (26.0_f32, 30.0_f32);
    let half = (rect.width() - 3.0 * pad) / 2.0;
    let tall = rect.height() - above - below;
    let scale = (f64::from(half) / e.x.max(1e-6))
        .min(f64::from(tall) / e.y.max(1e-6))
        .min(f64::from(tall) / e.z.max(1e-6));
    // Millimetres at most a few metres across, at a scale that fits a panel.
    #[allow(clippy::cast_possible_truncation)]
    let px = |v: f64| (v * scale) as f32;
    let view_at = |left: f32| {
        egui::Rect::from_min_size(
            egui::pos2(rect.left() + left, rect.top() + above),
            egui::vec2(half, tall),
        )
    };
    let (top_view, front_view) = (view_at(pad), view_at(2.0 * pad + half));

    let block = egui::Stroke::new(1.5, theme::egui_color(theme::accent()));
    let block_fill = theme::egui_color(theme::accent()).gamma_multiply(0.22);
    let model = egui::Stroke::new(1.0, theme::egui_color(theme::text_3()));
    let model_fill = theme::egui_color(theme::text_4());
    for (view, [u, v], label) in [
        (top_view, [0_usize, 1], "top"),
        (front_view, [0, 2], "front"),
    ] {
        // Centred in the view, `v` up.
        let origin = view.center() + egui::vec2(-px(e[u]), px(e[v])) / 2.0;
        let r = |b: &Aabb| {
            egui::Rect::from_two_pos(
                origin + egui::vec2(px(b.min[u] - all.min[u]), -px(b.min[v] - all.min[v])),
                origin + egui::vec2(px(b.max[u] - all.min[u]), -px(b.max[v] - all.min[v])),
            )
        };
        if let Some(part) = &p.part {
            painter.rect_filled(r(part), 0.0, model_fill);
        }
        painter.rect_filled(r(&s), 0.0, block_fill);
        if let Some(part) = &p.part {
            painter.rect_stroke(r(part), 0.0, model, egui::StrokeKind::Inside);
        }
        painter.rect_stroke(r(&s), 0.0, block, egui::StrokeKind::Inside);
        painter.text(
            egui::pos2(view.left(), rect.top() + 8.0),
            egui::Align2::LEFT_TOP,
            label,
            caption.clone(),
            quiet,
        );
    }
    let size = s.extent();
    let under = |view: egui::Rect| egui::pos2(view.center().x, rect.bottom() - 8.0);
    painter.text(
        under(top_view),
        egui::Align2::CENTER_BOTTOM,
        format!("{} × {}", m.number(size.x, 2), m.length(size.y, 2)),
        caption.clone(),
        ui.visuals().text_color(),
    );
    painter.text(
        under(front_view),
        egui::Align2::CENTER_BOTTOM,
        format!("{} tall", m.length(size.z, 2)),
        caption,
        ui.visuals().text_color(),
    );
}
