//! A schedule shown as a live, editable table. Changing a cell edits the
//! model, so plans, sections, sheets and the 3D view update at once.

use crate::selection::Selection;
use creabim_core::takeoff::{self, Rate, RateUnit};
use creabim_core::{Document, ElementId, ElementKind, ScheduleCategory};
use creabim_geom::schedule::{self, Field};
use eframe::egui::{self, Color32, Rect};

const PAPER: Color32 = Color32::from_rgb(252, 252, 250);
const INK: Color32 = Color32::from_rgb(31, 37, 43);
const MUTED: Color32 = Color32::from_rgb(110, 116, 122);
const HEADER: Color32 = Color32::from_rgb(236, 238, 236);
const STRIPE: Color32 = Color32::from_rgb(246, 247, 245);
// a soft tone that dark paper turns dark too, and an accent bar at the
// row's left (MU29: the orange fill stayed light, its text unreadable)
const SELECTED: Color32 = Color32::from_rgb(222, 228, 238);
fn selected_bar() -> Color32 {
    crate::theme::interaction()
}
const RULE: Color32 = Color32::from_rgb(224, 226, 222);
const ACCENT: Color32 = Color32::from_rgb(200, 100, 20);
const ROW_H: f32 = 28.0;
const PAD: f32 = 10.0;

/// Light controls for the paper, whatever the interface's theme.
fn paper_visuals() -> egui::Visuals {
    let mut v = egui::Visuals::light();
    v.override_text_color = Some(INK);
    v.extreme_bg_color = Color32::WHITE;

    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
        w.corner_radius = egui::CornerRadius::same(4);
    }
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(240, 241, 238);
    v.widgets.inactive.bg_fill = Color32::from_rgb(240, 241, 238);
    v
}

/// A pending change to one element.
type Edit = (ElementId, Box<dyn FnOnce(&mut creabim_core::Element)>);

/// A schedule's table, and the rows of a legend of surface finishes.
type Worked = (schedule::Schedule, Vec<creabim_geom::finishlegend::Finish>);

/// A table being kept: what it was worked out from, and the worker on the
/// next one.
struct Kept {
    view: ElementId,
    /// The revision, language and norm tables it is of, and its settings.
    stamp: crate::app::memo::Stamp,
    /// Its category, by type or not, and the parcels of the map.
    asked: (ScheduleCategory, bool, u64),
    worked: Option<std::rc::Rc<Worked>>,
    /// How long it last took, ms.
    cost: f64,
    coming: Option<std::sync::mpsc::Receiver<(crate::app::memo::Stamp, Worked, f64)>>,
}

/// The parcels the areas are measured on: a map read, not in the model.
fn parcels(model: &creabim_core::Model, category: ScheduleCategory) -> u64 {
    use std::hash::{Hash, Hasher};
    if !matches!(
        category,
        ScheduleCategory::BuildingFigures | ScheduleCategory::EnclosedVolume
    ) {
        return 0;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (name, ring) in creabim_geom::parcels::of_model(model) {
        name.hash(&mut h);
        for p in ring {
            (p.x.to_bits(), p.y.to_bits()).hash(&mut h);
        }
    }
    h.finish()
}

/// The tables long to work out go to a worker (set by the app; without it,
/// in tests, every table is worked out on the spot).
pub fn use_workers(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("schedule_workers"), true));
}

/// What the schedule `view` shows, kept while nothing it depends on
/// changes: the table as it was while a worker does a long one, none while
/// it does the first. The last few are kept: two panes may show two.
fn worked_out(
    ctx: &egui::Context,
    model: &creabim_core::Model,
    view: ElementId,
    category: ScheduleCategory,
    by_type: bool,
) -> Option<std::rc::Rc<Worked>> {
    const KEPT: usize = 4;
    /// Worked out on the spot when it takes less, ms.
    const CHEAP_MS: f64 = 20.0;
    /// What a frame waits for a worker at most, ms.
    const WAITS_MS: u64 = 40;
    thread_local! {
        static KEEP: std::cell::RefCell<Vec<Kept>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let work = move |model: &creabim_core::Model| -> Worked {
        if category == ScheduleCategory::FinishLegend {
            (
                creabim_geom::finishlegend::schedule(model, Some(view)),
                creabim_geom::finishlegend::rows(model, view),
            )
        } else {
            (
                schedule::view_table(model, view)
                    .unwrap_or_else(|| schedule::schedule_by(model, category, by_type)),
                vec![],
            )
        }
    };
    let workers = ctx.data(|d| d.get_temp(egui::Id::new("schedule_workers"))) == Some(true);
    let stamp = crate::app::memo::Stamp::now(model);
    let asked = (category, by_type, parcels(model, category));
    KEEP.with(|m| {
        let mut m = m.borrow_mut();
        let at = m.iter().position(|k| k.view == view && k.asked == asked);
        let mut kept = match at {
            Some(i) => m.remove(i),
            None => Kept {
                view,
                stamp,
                asked,
                worked: None,
                cost: f64::MAX,
                coming: None,
            },
        };
        let mut waited = false;
        while kept.worked.is_none() || kept.stamp != stamp {
            if !workers || kept.cost < CHEAP_MS {
                let t = std::time::Instant::now();
                kept.worked = Some(std::rc::Rc::new(work(model)));
                kept.cost = t.elapsed().as_secs_f64() * 1000.0;
                kept.stamp = stamp;
                kept.coming = None;
                break;
            }
            let fresh = kept.coming.is_none();
            let rx = kept.coming.take().unwrap_or_else(|| {
                let (tx, rx) = std::sync::mpsc::channel();
                let (model, ctx) = (model.clone(), ctx.clone());
                std::thread::spawn(move || {
                    creabim_geom::prio::background();
                    let t = std::time::Instant::now();
                    // a table that fails is empty, not the app closed
                    let done =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&model)))
                            .unwrap_or_else(|_| {
                                crate::actlog::line(format!("worker: schedule {view:?} failed"));
                                (
                                    schedule::Schedule {
                                        category,
                                        columns: vec![],
                                        rows: vec![],
                                        totals: vec![],
                                        listed: 0,
                                        above_totals: vec![],
                                    },
                                    vec![],
                                )
                            });
                    let _ = tx.send((stamp, done, t.elapsed().as_secs_f64() * 1000.0));
                    ctx.request_repaint();
                });
                rx
            });
            // waited for once, when it starts and may be quick
            let wait = if fresh && !waited && (kept.cost == f64::MAX || kept.cost < 100.0) {
                waited = true;
                WAITS_MS
            } else {
                0
            };
            match rx.recv_timeout(std::time::Duration::from_millis(wait)) {
                Ok((of, done, ms)) => {
                    kept.worked = Some(std::rc::Rc::new(done));
                    kept.stamp = of;
                    // a worker is slower than the window's own thread
                    kept.cost = ms;
                }
                Err(_) => {
                    kept.coming = Some(rx);
                    break;
                }
            }
        }
        let out = kept.worked.clone();
        m.push(kept);
        if m.len() > KEPT {
            m.remove(0);
        }
        out
    })
}

/// Show the schedule `view` of `category` (grouped by type with
/// `by_type`) in `rect`. Returns a status
/// message when an edit fails or the schedule is exported.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    rect: Rect,
    doc: &mut Document,
    view: ElementId,
    (category, by_type): (ScheduleCategory, bool),
    selection: &mut Selection,
    (csv_path, xlsx_path): (&str, &str),
    export: Option<&str>,
) -> Option<String> {
    if category == ScheduleCategory::Materials {
        // the take-off: a spreadsheet of its own; CSV as it is laid out
        let mut message = None;
        match export {
            Some("csv") => {
                let table = schedule::view_table(doc.model(), view)
                    .unwrap_or_else(|| schedule::schedule_by(doc.model(), category, by_type));
                let r = std::fs::write(csv_path, schedule::to_csv(&table));
                message = Some(match r {
                    Ok(()) => format!("{} {csv_path}", crate::i18n::tr("Exported")),
                    Err(e) => format!("{} {csv_path}: {e}", crate::i18n::tr("Couldn't export")),
                });
            }
            Some("xlsx") => {
                let project = std::path::Path::new(xlsx_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Project")
                    .to_string();
                let r = creabim_geom::xlsx::schedules_xlsx(doc.model(), &project)
                    .and_then(|b| std::fs::write(xlsx_path, b).map_err(|e| e.to_string()));
                message = Some(match r {
                    Ok(()) => format!("{} {xlsx_path}", crate::i18n::tr("Exported")),
                    Err(e) => format!("{} {xlsx_path}: {e}", crate::i18n::tr("Couldn't export")),
                });
            }
            _ => {}
        }
        let m = crate::takeoffpane::show(ui, rect, doc, view, by_type, selection);
        return m.or(message);
    }
    // as the view lays it out (a room schedule's perimeter switched off);
    // the surface finishes as the legend on the sheet numbers them. Worked
    // out once a change, not on every move of the mouse (George
    // 2026-12-30: the area data took 0.4 s a frame)
    let Some(worked) = worked_out(ui.ctx(), doc.model(), view, category, by_type) else {
        ui.painter().rect_filled(rect, 0.0, PAPER);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            crate::i18n::tr("Calculating the table…"),
            egui::FontId::proportional(14.0),
            MUTED,
        );
        return None;
    };
    let (table, finishes) = (&worked.0, &worked.1);
    let listed = table.listed;
    let materials: Vec<(ElementId, String)> = doc
        .model()
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Material(_)))
        .map(|e| (e.id, e.name.clone()))
        .collect();
    let mut message = None;
    let mut edit: Option<Edit> = None;
    ui.painter().rect_filled(rect, 0.0, PAPER);
    let mut child =
        ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(20.0, 14.0))));
    let ui = &mut child;
    // the table sits on paper whatever the interface's theme
    ui.style_mut().visuals = paper_visuals();
    // the fade at a scrolled edge takes the pane's dark colour, not the paper's
    ui.spacing_mut().scroll.fade.strength = 0.0;
    ui.add_space(20.0);
    let takeoff = category == ScheduleCategory::Materials;
    let t = crate::i18n::tr;
    let count = format!(
        "{} {} · {} · {}",
        listed,
        t(if listed == 1 { "row" } else { "rows" }),
        t("read live from the model"),
        t(if takeoff {
            "set a material's rate in the table to price it"
        } else {
            "edit a cell to change it"
        })
    );
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(if takeoff {
                t("Take-off")
            } else {
                format!("{}: {}", t("Schedule"), t(category.label()))
            })
            .size(17.0)
            .strong()
            .color(INK),
        );
    });
    ui.label(egui::RichText::new(count).color(MUTED));
    // Export CSV / Excel sit in the view's header now (MU29)
    match export {
        Some("xlsx") => {
            let project = std::path::Path::new(xlsx_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Project")
                .to_string();
            let r = creabim_geom::xlsx::schedules_xlsx(doc.model(), &project)
                .and_then(|b| std::fs::write(xlsx_path, b).map_err(|e| e.to_string()));
            message = Some(match r {
                Ok(()) => format!("{} {xlsx_path}", crate::i18n::tr("Exported")),
                Err(e) => format!("{} {xlsx_path}: {e}", crate::i18n::tr("Couldn't export")),
            });
        }
        Some("csv") => {
            let r = std::fs::write(csv_path, schedule::to_csv(table));
            message = Some(match r {
                Ok(()) => format!("{} {csv_path}", crate::i18n::tr("Exported")),
                Err(e) => format!("{} {csv_path}: {e}", crate::i18n::tr("Couldn't export")),
            });
        }
        _ => {}
    }
    ui.add_space(12.0);

    // each column as wide as its widest cell, editors a little wider
    let font = egui::TextStyle::Body.resolve(ui.style());
    let measure = |ui: &egui::Ui, t: &str, strong: bool| {
        let f = if strong {
            egui::FontId::new(font.size, font.family.clone())
        } else {
            font.clone()
        };
        ui.fonts_mut(|f2| f2.layout_no_wrap(t.to_string(), f, INK).size().x)
    };
    let widths: Vec<f32> = table
        .columns
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let cells = table
                .rows
                .iter()
                .map(|r| measure(ui, &crate::i18n::tr(&r.cells[i]), false))
                .chain(
                    table
                        .totals
                        .get(i)
                        .map(|t| measure(ui, &crate::i18n::tr(t), false)),
                )
                .fold(
                    measure(ui, &crate::i18n::tr(c.title).to_uppercase(), true),
                    f32::max,
                );
            let editor: f32 = match c.field {
                Some(f) if f.is_length() => 64.0,
                Some(Field::Name) | Some(Field::Material) => 120.0,
                Some(Field::Rate) => 64.0,
                Some(Field::RatePer) => 70.0,
                _ => 0.0,
            };
            cells.max(editor)
                + 2.0 * PAD
                + if matches!(c.field, Some(Field::Material) | Some(Field::RatePer)) {
                    22.0
                } else {
                    0.0
                }
        })
        .collect();
    let total: f32 = widths.iter().sum();

    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        let row = |ui: &mut egui::Ui, fill: Option<Color32>| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(total, ROW_H), egui::Sense::hover());
            if let Some(f) = fill {
                ui.painter().rect_filled(r, 0.0, f);
            }
            ui.painter()
                .hline(r.x_range(), r.bottom(), egui::Stroke::new(1.0, RULE));
            r
        };
        let cells = |r: Rect| {
            let mut x = r.left();
            widths
                .iter()
                .map(|w| {
                    let c = Rect::from_min_size(egui::pos2(x, r.top()), egui::vec2(*w, r.height()));
                    x += w;
                    c
                })
                .collect::<Vec<_>>()
        };
        let text_at =
            |ui: &egui::Ui, c: Rect, t: &str, numeric: bool, color: Color32, strong: bool| {
                // values the model gives in English (a frame's kind,
                // "12 walls") read in the interface's language
                let t = &crate::i18n::tr(t);
                let (anchor, at) = if numeric {
                    (
                        egui::Align2::RIGHT_CENTER,
                        c.right_center() - egui::vec2(PAD, 0.0),
                    )
                } else {
                    (
                        egui::Align2::LEFT_CENTER,
                        c.left_center() + egui::vec2(PAD, 0.0),
                    )
                };
                let f = if strong {
                    egui::FontId::new(font.size - 0.5, font.family.clone())
                } else {
                    font.clone()
                };
                ui.painter().with_clip_rect(c).text(at, anchor, t, f, color);
            };

        // header
        let h = row(ui, Some(HEADER));
        for (c, col) in cells(h).into_iter().zip(&table.columns) {
            text_at(
                ui,
                c,
                &crate::i18n::tr(col.title).to_uppercase(),
                col.numeric,
                INK,
                true,
            );
        }
        for (n, r) in table.rows.iter().enumerate() {
            if r.group {
                // a type's heading: clicking it selects all its instances
                let rr = row(ui, Some(HEADER));
                let resp = ui.interact(
                    rr,
                    egui::Id::new(("schedule_group", view, n)),
                    egui::Sense::click(),
                );
                let color = if resp.hovered() { ACCENT } else { INK };
                text_at(ui, rr, &r.cells[0], false, color, true);
                // a level's totals in the take-off sit in their columns
                for (i, (c, col)) in cells(rr)
                    .into_iter()
                    .zip(&table.columns)
                    .enumerate()
                    .skip(1)
                {
                    if let Some(t) = r.cells.get(i).filter(|t| !t.is_empty()) {
                        text_at(ui, c, t, col.numeric, INK, true);
                    }
                }
                if r.id != ElementId::NIL
                    && resp
                        .on_hover_text(crate::i18n::t(
                            "Click to select every instance of this type",
                        ))
                        .clicked()
                {
                    selection.extend(creabim_core::types::instances(doc.model(), r.id), false);
                }
                continue;
            }
            let Some(e) = doc.model().get(r.id).cloned() else {
                // a take-off line with no material: shown, not editable
                let rr = row(ui, (n % 2 == 1).then_some(STRIPE));
                for ((c, col), t) in cells(rr).into_iter().zip(&table.columns).zip(&r.cells) {
                    text_at(ui, c, t, col.numeric, MUTED, false);
                }
                continue;
            };
            let selected = selection.contains(r.id);
            let fill = if selected {
                Some(SELECTED)
            } else if n % 2 == 1 {
                Some(STRIPE)
            } else {
                None
            };
            let rr = row(ui, fill);
            if selected {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(rr.min, egui::vec2(3.0, rr.height())),
                    1.0,
                    selected_bar(),
                );
            }
            for (i, (c, col)) in cells(rr).into_iter().zip(&table.columns).enumerate() {
                let text = &r.cells[i];
                let inner = c.shrink2(egui::vec2(PAD - 3.0, 3.0));
                match col.field {
                    // a finish's words in the legend, the designer's own
                    None if i == 1 && finishes.get(n).is_some() => {
                        let key = finishes[n].key.clone();
                        let own = match &e.kind {
                            ElementKind::View(v) => v.row_texts.get(&key).cloned(),
                            _ => None,
                        };
                        let mut words = own.unwrap_or_else(|| text.clone());
                        let resp = ui.push_id(("finish_words", &key), |ui| {
                            ui.put(
                                inner,
                                egui::TextEdit::singleline(&mut words)
                                    .vertical_align(egui::Align::Center),
                            )
                        });
                        if resp
                            .inner
                            .on_hover_text(crate::i18n::t("Empty: the material's name"))
                            .changed()
                        {
                            edit = Some((
                                r.id,
                                Box::new(move |e| {
                                    if let ElementKind::View(v) = &mut e.kind {
                                        if words.trim().is_empty() {
                                            v.row_texts.remove(&key);
                                        } else {
                                            v.row_texts.insert(key, words);
                                        }
                                    }
                                }),
                            ));
                        }
                    }
                    Some(f) if f.is_length() && schedule::value(doc.model(), &e, f).is_some() => {
                        // lengths show and read in the project units; a
                        // sill from the floor, kept from the wall's base
                        let mut m = schedule::value(doc.model(), &e, f).unwrap_or_default();
                        let off = match &e.kind {
                            ElementKind::Opening(o) if f == Field::Sill => {
                                o.sill_from_floor(doc.model()) - o.sill
                            }
                            _ => 0.0,
                        };
                        let resp = ui.put(inner, crate::units::drag(&mut m).range(0.0..=50.0));
                        if resp.changed() {
                            edit =
                                Some((r.id, Box::new(move |e| schedule::set_value(e, f, m - off))));
                        }
                    }
                    Some(Field::Name) => {
                        let mut name = e.name.clone();
                        if ui
                            .put(
                                inner,
                                egui::TextEdit::singleline(&mut name)
                                    .vertical_align(egui::Align::Center),
                            )
                            .changed()
                        {
                            edit = Some((r.id, Box::new(move |e| e.name = name)));
                        }
                    }
                    Some(Field::Rate) => {
                        let ElementKind::Material(m) = &e.kind else {
                            continue;
                        };
                        let per = m.rate.map_or(RateUnit::Area, |r| r.per);
                        let mut amount = m.rate.map_or(0.0, |r| r.amount);
                        let resp = ui.put(
                            inner,
                            egui::DragValue::new(&mut amount)
                                .range(0.0..=1.0e9)
                                .speed(0.5)
                                .max_decimals(2),
                        );
                        if resp
                            .on_hover_text(crate::i18n::t(
                                "Its price, in the currency you price the project in",
                            ))
                            .changed()
                        {
                            edit = Some((
                                r.id,
                                Box::new(move |e| set_rate(e, Some(Rate { amount, per }))),
                            ));
                        }
                    }
                    Some(Field::RatePer) => {
                        let ElementKind::Material(m) = &e.kind else {
                            continue;
                        };
                        let current = m.rate;
                        let per = current.map_or(RateUnit::Area, |r| r.per);
                        let mut chosen = per;
                        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                            egui::ComboBox::from_id_salt(("rate_per", n, r.id))
                                .icon(crate::props::combo_icon)
                                .selected_text(crate::i18n::tw(per.label()))
                                .width(inner.width())
                                .show_ui(ui, |ui| {
                                    for u in RateUnit::ALL {
                                        ui.selectable_value(
                                            &mut chosen,
                                            u,
                                            crate::i18n::tw(u.label()),
                                        );
                                    }
                                });
                        });
                        if chosen != per {
                            let amount = current.map_or(0.0, |r| r.amount);
                            edit = Some((
                                r.id,
                                Box::new(move |e| {
                                    set_rate(
                                        e,
                                        Some(Rate {
                                            amount,
                                            per: chosen,
                                        }),
                                    )
                                }),
                            ));
                        }
                    }
                    Some(Field::Material) => {
                        let current = creabim_core::material_of(doc.model(), &e).map(|(m, _)| m.id);
                        let mut chosen = current;
                        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                            egui::ComboBox::from_id_salt(("material", r.id))
                                .icon(crate::props::combo_icon)
                                .selected_text(crate::i18n::tw(text.as_str()))
                                .width(inner.width())
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut chosen, None, crate::i18n::tw("-"));
                                    for (id, name) in &materials {
                                        ui.selectable_value(
                                            &mut chosen,
                                            Some(*id),
                                            crate::i18n::tw(name),
                                        );
                                    }
                                });
                        });
                        if chosen != current {
                            edit =
                                Some((r.id, Box::new(move |e| schedule::set_material(e, chosen))));
                        }
                    }
                    _ if i == 0 => {
                        // the first column selects the row's element
                        let resp = ui.interact(
                            c,
                            egui::Id::new(("schedule_pick", view, n, r.id)),
                            egui::Sense::click(),
                        );
                        let color = if resp.hovered() { ACCENT } else { INK };
                        text_at(ui, c, text, col.numeric, color, false);
                        // a count of furniture or fixtures selects what it counts
                        let counted = matches!(e.kind, ElementKind::ElementType(_));
                        // a take-off material selects what is made of it
                        let material = matches!(e.kind, ElementKind::Material(_));
                        let hint = if counted {
                            "Click to select every one of this type"
                        } else if material {
                            "Click to select everything made of it"
                        } else {
                            "Click to select it"
                        };
                        if resp.on_hover_text(crate::i18n::tr(hint)).clicked() {
                            if material {
                                let made = takeoff::lines(doc.model())
                                    .into_iter()
                                    .filter(|l| l.material == Some(r.id))
                                    .map(|l| l.element);
                                selection.extend(made, false);
                            } else if counted {
                                let all = creabim_core::types::instances(doc.model(), r.id);
                                selection.extend(all, false);
                            } else {
                                selection.only(r.id);
                            }
                        }
                    }
                    _ => text_at(ui, c, text, col.numeric, INK, false),
                }
            }
        }
        // the sums over the totals (living area), then the totals
        for sum in table.above_totals.iter().chain([&table.totals]) {
            let t = row(ui, Some(HEADER));
            let cs = cells(t);
            let n = cs.len().min(sum.len());
            let mut i = 0;
            while i < n {
                // a label runs on across the empty cells after it, up to
                // its value ("Latovanie pod strešnú krytinu ... 1,006979")
                let mut j = i + 1;
                if !sum[i].is_empty() && !table.columns[i].numeric {
                    while j < n && sum[j].is_empty() {
                        j += 1;
                    }
                }
                let c = cs[i].union(cs[j - 1]);
                text_at(ui, c, &sum[i], table.columns[i].numeric, MUTED, false);
                i = j;
            }
        }
    });
    if let Some((id, f)) = edit {
        // a rate is edited on the material: what is selected stays
        let on_material = matches!(
            doc.model().get(id).map(|e| &e.kind),
            Some(ElementKind::Material(_))
        );
        if !on_material {
            selection.only(id);
        }
        if let Err(e) = doc.edit_merged(id, "Edit in schedule", f) {
            message = Some(format!("Couldn't do that: {e}"));
        }
    }
    message
}

/// Set a material's rate.
fn set_rate(e: &mut creabim_core::Element, rate: Option<Rate>) {
    if let ElementKind::Material(m) = &mut e.kind {
        m.rate = rate;
    }
}
