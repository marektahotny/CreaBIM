//! A cast lintel's or ring beam's reinforcement in Properties (George
//! 2026-12-09, the reinforcement drawing's first stage): its bar marks as
//! the check designs them, or typed by hand, in one place.

use crate::i18n::tr;
use creabim_core::rebar::{self, Bar, Reinforcement, Role, Shape};
use creabim_core::{Element, ElementKind};
use creabim_services::rcbars::{self, ElementBars};
use creabim_services::statics::Settings;
use eframe::egui;
use std::rc::Rc;

type Marks = Result<Vec<ElementBars>, Vec<String>>;

impl super::CreaBimApp {
    /// What the statics are worked out with: the open window's settings,
    /// else the ones last written, else the defaults.
    fn statics_settings(&self) -> Settings {
        match &self.statics {
            Some(st) => st.s.clone(),
            None => self.saved_settings("statics").unwrap_or_default(),
        }
    }

    /// Every concrete element's bar marks (lintels, ring beams, beams
    /// between supports, columns), worked out once a
    /// change of the model (not every frame).
    fn bar_marks(&mut self) -> Rc<Marks> {
        let s = self.statics_settings();
        let tables = self.statics_tables();
        let model = self.doc.model();
        self.memo.get("rebar.marks", model, s.clone(), || {
            creabim_geom::rebardetail::marks_with(model, &s, &tables)
        })
    }

    /// The Reinforcement section of a cast lintel, ring beam, RC beam or
    /// RC column (George 2026-12-22: everything editable by hand, for the
    /// weights in the budget); the undo label when it changed `k`. A ring
    /// beam's is its whole position's (V1), whichever piece is picked.
    pub(super) fn rebar_fields(
        &mut self,
        ui: &mut egui::Ui,
        e: &Element,
        k: &mut ElementKind,
    ) -> &'static str {
        let ring = creabim_core::structural::is_ring_beam(e);
        let model = self.doc.model();
        let concrete = match &*k {
            ElementKind::Beam(b) => {
                b.piece.is_none()
                    && (ring
                        || b.lintel.as_ref().is_some_and(|l| l.cast.is_some())
                        || creabim_core::structural::is_rc_beam(model, e))
            }
            ElementKind::Column(c) => {
                c.piece.is_none()
                    && c.in_wall.as_ref().is_none_or(|w| w.of.is_none())
                    && matches!(c.profile, creabim_core::Profile::Rectangle { .. })
                    && creabim_core::structural::is_rc_material(model, c.material)
            }
            ElementKind::Stair(_) => creabim_core::structural::is_rc_stair(model, e),
            _ => false,
        };
        if !concrete {
            return "";
        }
        let marks = self.bar_marks();
        let mine = match &*marks {
            Ok(all) => all.iter().find(|m| m.id == e.id).cloned(),
            Err(_) => None,
        };
        // a ring beam's position as its detail draws it
        let position = if ring {
            creabim_geom::rebardetail::detail_of(self.doc.model(), e.id)
        } else {
            None
        };
        let (ElementKind::Beam(creabim_core::Beam { rebar: own, .. })
        | ElementKind::Column(creabim_core::Column { rebar: own, .. })
        | ElementKind::Stair(creabim_core::members::Stair { rebar: own, .. })) = k
        else {
            return "";
        };
        let mut label = "";
        crate::props::section(ui, "Reinforcement");
        if let Some(d) = &position {
            crate::props::note(
                ui,
                tr("The whole ring beam {}, all its pieces together.").replace("{}", &d.mark),
            );
        }
        match (&mut *own, &mine) {
            (None, Some(m)) => {
                crate::props::note(
                    ui,
                    "Designed by the check (Statics › Checks); lengths in 50 mm steps, steel B500B.",
                );
                let bars = position.as_ref().map_or(&m.bars, |d| &d.bars);
                for bar in bars {
                    show_bar(ui, bar);
                }
                total(ui, bars);
                if crate::props::action(
                    ui,
                    "",
                    "Edit by hand",
                    "Copies the designed bar marks to this element to change them; the check then compares them with what it needs.",
                    true,
                )
                .clicked()
                {
                    *own = Some(Reinforcement {
                        bars: bars.clone(),
                        whole: position.is_some(),
                    });
                    label = "Reinforcement by hand";
                }
            }
            (None, None) => {
                let why = match &*marks {
                    Err(m) if !m.is_empty() => {
                        tr("The check needs these norm values first: {}").replace("{}", &m.join(", "))
                    }
                    _ => tr("Not checked yet: no load reaches it in the take-down (window Statics: loads and take-down)."),
                };
                crate::props::note(ui, why);
            }
            (Some(r), _) => {
                crate::props::note(
                    ui,
                    "Typed by hand: Statics › Checks marks it NOT OK where it gives less than the check needs.",
                );
                if let Some(m) = &mine {
                    let warn = ui.visuals().warn_fg_color;
                    for s in &m.short {
                        ui.colored_label(warn, format!("{} {s}", tr("NOT OK:")));
                    }
                }
                let mut remove = None;
                for (i, bar) in r.bars.iter_mut().enumerate() {
                    if edit_bar(ui, e.id, i, bar) {
                        label = "Reinforcement";
                    }
                    if crate::props::action(ui, "", "Remove", "", true).clicked() {
                        remove = Some(i);
                    }
                }
                if let Some(i) = remove {
                    r.bars.remove(i);
                    label = "Reinforcement";
                }
                total(ui, &r.bars);
                let (add, back) = crate::props::actions2(
                    ui,
                    "",
                    ("Add a bar mark", "", true),
                    (
                        "Design from the check",
                        "Drops the bars typed by hand: the check's design is used again.",
                        true,
                    ),
                );
                if add {
                    // as long as its other straight bars, the top ones first
                    // (a lintel's run on into the ring beam)
                    let length = r
                        .bars
                        .iter()
                        .filter(|b| matches!(b.shape, Shape::Straight { .. }))
                        .map(Bar::length)
                        .reduce(f64::max)
                        .unwrap_or(1000.0);
                    r.bars.push(Bar {
                        role: Role::Distribution,
                        phi: 12.0,
                        shape: Shape::Straight { length },
                        count: 2,
                        spacing: None,
                        zones: vec![],
                        at: None,
                    });
                    label = "Reinforcement";
                }
                if back {
                    *own = None;
                    label = "Reinforcement from the check";
                }
            }
        }
        label
    }
}

fn show_bar(ui: &mut egui::Ui, bar: &Bar) {
    crate::props::row(ui, bar.role.label(), |ui| {
        ui.label(bar.text()).on_hover_text(rcbars::shape_text(bar));
    });
}

fn total(ui: &mut egui::Ui, bars: &[Bar]) {
    let kg: f64 = bars.iter().map(Bar::kg).sum();
    crate::props::row(ui, "Total weight", |ui| {
        ui.label(format!("{:.2} kg", kg).replace('.', ","));
    });
}

/// One bar mark's fields; whether any changed.
fn edit_bar(ui: &mut egui::Ui, id: creabim_core::ElementId, i: usize, bar: &mut Bar) -> bool {
    let mut changed = false;
    crate::props::row(ui, &format!("{} {}", tr("Bar mark"), i + 1), |ui| {
        ui.label(egui::RichText::new(bar.text()).strong())
            .on_hover_text(rcbars::shape_text(bar));
    });
    crate::props::row(ui, "Role", |ui| {
        egui::ComboBox::from_id_salt(("rebar.role", id, i))
            .selected_text(tr(bar.role.label()))
            .show_ui(ui, |ui| {
                for r in Role::ALL {
                    changed |= ui
                        .selectable_value(&mut bar.role, r, tr(r.label()))
                        .changed();
                }
            });
    });
    crate::props::row(ui, "Diameter", |ui| {
        egui::ComboBox::from_id_salt(("rebar.phi", id, i))
            .selected_text(format!("ØR{:.0}", bar.phi))
            .show_ui(ui, |ui| {
                for d in rebar::DIAMETERS {
                    changed |= ui
                        .selectable_value(&mut bar.phi, d, format!("ØR{d:.0}"))
                        .changed();
                }
            });
    });
    let mm = |ui: &mut egui::Ui, label: &str, v: &mut f64, lo: f64, hi: f64, step: f64| -> bool {
        crate::props::row(ui, label, |ui| {
            crate::props::fill(
                ui,
                egui::DragValue::new(v)
                    .range(lo..=hi)
                    .speed(step)
                    .suffix(" mm"),
            )
            .changed()
        })
    };
    match &mut bar.shape {
        Shape::Straight { length } => {
            if mm(ui, "Length", length, 50.0, 24000.0, 50.0) {
                *length = rebar::ceil50(*length);
                changed = true;
            }
        }
        Shape::Stirrup {
            width,
            height,
            hook,
        } => {
            changed |= mm(ui, "Stirrup width", width, 50.0, 2000.0, 5.0);
            changed |= mm(ui, "Stirrup height", height, 50.0, 2000.0, 5.0);
            changed |= mm(ui, "Hook", hook, 50.0, 300.0, 5.0);
        }
        Shape::Run { metres, lap } => {
            crate::props::row(ui, "Running metres", |ui| {
                changed |= crate::props::fill(
                    ui,
                    egui::DragValue::new(metres)
                        .range(0.0..=10000.0)
                        .speed(0.1)
                        .suffix(" m"),
                )
                .changed();
            });
            changed |= mm(ui, "Lap", lap, 0.0, 3000.0, 10.0);
        }
        Shape::Hooked { length, hook } => {
            if mm(ui, "Length", length, 50.0, 24000.0, 50.0) {
                *length = rebar::ceil50(*length);
                changed = true;
            }
            changed |= mm(ui, "Hook", hook, 50.0, 600.0, 10.0);
        }
        Shape::Bent { legs, turns } => {
            // each leg, and between two how far the bar turns
            let n = legs.iter().filter(|l| **l > 0.0).count();
            for i in 0..n {
                let name = format!("{} {}", tr("Bar leg"), i + 1);
                changed |= mm(ui, &name, &mut legs[i], 10.0, 12000.0, 10.0);
                if i + 1 < n {
                    crate::props::row(ui, "Bend", |ui| {
                        changed |= crate::props::fill(
                            ui,
                            egui::DragValue::new(&mut turns[i])
                                .range(-180.0..=180.0)
                                .speed(1.0)
                                .suffix("°"),
                        )
                        .changed();
                    });
                }
            }
        }
        Shape::Angle { a, b } => {
            for (label, v) in [("Leg a", a), ("Leg b", b)] {
                if mm(ui, label, v, 50.0, 6000.0, 50.0) {
                    *v = rebar::ceil50(*v);
                    changed = true;
                }
            }
        }
    }
    crate::props::row(ui, "Count", |ui| {
        changed |=
            crate::props::fill(ui, egui::DragValue::new(&mut bar.count).range(0..=999)).changed();
    });
    if let Some(s) = &mut bar.spacing {
        changed |= mm(ui, "Spacing", s, 25.0, 1000.0, 25.0);
        // closer stirrups at the ends, zone after zone inward
        let mut drop = None;
        for (z, zone) in bar.zones.iter_mut().enumerate() {
            changed |= mm(
                ui,
                "Closer zone length",
                &mut zone.length,
                25.0,
                6000.0,
                25.0,
            );
            changed |= mm(
                ui,
                "Closer zone spacing",
                &mut zone.spacing,
                25.0,
                1000.0,
                25.0,
            );
            crate::props::row(ui, "Closer zone at", |ui| {
                egui::ComboBox::from_id_salt(("rebar.zone", id, i, z))
                    .selected_text(tr(zone.at.label()))
                    .show_ui(ui, |ui| {
                        for at in rebar::ZoneAt::ALL {
                            changed |= ui
                                .selectable_value(&mut zone.at, at, tr(at.label()))
                                .changed();
                        }
                    });
            });
            if ui.small_button(tr("Remove the zone")).clicked() {
                drop = Some(z);
            }
        }
        if let Some(z) = drop {
            bar.zones.remove(z);
            changed = true;
        }
        if ui
            .small_button(tr("Add a closer zone at the ends"))
            .on_hover_text(tr("Stirrups closer at both ends over this length (zhustenie), the rest at the spacing above"))
            .clicked()
        {
            bar.zones.push(rebar::Zone {
                length: 500.0,
                spacing: (*s - 50.0).max(50.0),
                at: Default::default(),
            });
            changed = true;
        }
    }
    changed
}

/// The window placing the reinforcement details on a drawing (George
/// 2026-12-09, the reinforcement drawing's second stage).
#[derive(Default)]
pub struct RebarPlaceState {
    /// The details ticked, by the first element each draws.
    picked: std::collections::BTreeSet<creabim_core::ElementId>,
    /// The sheet they go on; none: a new reinforcement drawing.
    sheet: Option<creabim_core::ElementId>,
    /// The sheet was chosen (else the last reinforcement drawing is).
    chosen: bool,
    /// The list as worked out for a revision of the model: each detail's
    /// first element, title and the drawing it is on.
    rows: Option<(u64, Rows)>,
}

type Rows = Vec<(creabim_core::ElementId, String, Option<String>)>;

/// The part of the documentation the reinforcement drawings go in.
const STA_PART: &str = "D.2 Structure (STA)";

impl super::CreaBimApp {
    /// `statics:rebar`: the window placing reinforcement details.
    pub(super) fn rebar_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "statics" || !matches!(arg, "rebar" | "rebar-all") {
            return false;
        }
        let mut st = self.rebar_place.take().unwrap_or_default();
        // "rebar-all": every detail not placed yet onto a new drawing
        if arg == "rebar-all" {
            use creabim_geom::rebardetail;
            let model = self.doc.model();
            // (a view placed nowhere, its drawing deleted, goes on again)
            let on_sheet = |v: &creabim_core::ElementId| {
                model
                    .iter()
                    .any(|e| matches!(&e.kind, ElementKind::Viewport(vp) if vp.view == *v))
            };
            let ids: Vec<creabim_core::ElementId> = rebardetail::details(model)
                .iter()
                .filter(|d| !rebardetail::views_of(model, d.ids[0]).iter().any(on_sheet))
                .map(|d| d.ids[0])
                .collect();
            self.place_rebar_details(&mut st, &ids);
        }
        self.rebar_place = Some(st);
        true
    }

    pub(super) fn rebar_window(&mut self, ctx: &egui::Context) {
        use creabim_geom::rebardetail;
        let Some(mut st) = self.rebar_place.take() else {
            return;
        };
        let model = self.doc.model();
        let marks = rebardetail::marks(model);
        let sheets: Vec<(creabim_core::ElementId, String)> = creabim_geom::sheet::sheets(model)
            .into_iter()
            .map(|(id, s)| {
                let name = model.get(id).map_or(String::new(), |e| e.name.clone());
                (id, format!("{} {}", s.number, name))
            })
            .collect();
        // the sheet the details were last put on, until one is chosen
        if !st.chosen {
            st.sheet = rebardetail::placed(model).last().and_then(|(v, _)| {
                model.iter().find_map(|e| match &e.kind {
                    ElementKind::Viewport(vp) if vp.view == *v => Some(vp.sheet),
                    _ => None,
                })
            });
        }
        let rev = model.revision();
        if st.rows.as_ref().is_none_or(|r| r.0 != rev) {
            // each detail view's sheet
            let mut on: std::collections::HashMap<creabim_core::ElementId, String> =
                Default::default();
            for e in model.iter() {
                if let ElementKind::Viewport(vp) = &e.kind {
                    if let Some(s) = sheets.iter().find(|s| s.0 == vp.sheet) {
                        on.insert(vp.view, s.1.clone());
                    }
                }
            }
            let rows: Rows = rebardetail::details(model)
                .iter()
                .map(|d| {
                    let title = if d.ring {
                        format!("{} – {} bm", d.title(), crate::i18n::num(d.length, 2))
                    } else {
                        format!("{} – {} ks", d.title(), d.pieces())
                    };
                    let placed = rebardetail::views_of(model, d.ids[0])
                        .iter()
                        .find_map(|v| on.get(v).cloned());
                    (d.ids[0], title, placed)
                })
                .collect();
            st.rows = Some((rev, rows));
        }
        let rows: Rows = st.rows.as_ref().map(|r| r.1.clone()).unwrap_or_default();
        let mut open = true;
        let (mut place, mut all, mut renumber) = (false, false, false);
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(tr("Reinforcement of members on a drawing"))
            .id(egui::Id::new("rebar_place"))
            .open(&mut open)
            .default_pos(area.center() - egui::Vec2::new(260.0, 240.0))
            .default_size(egui::Vec2::new(520.0, 480.0))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.label(tr("Each cast lintel, RC beam, ring beam, RC column and concrete stair position as a reinforcement detail at 1:25, as the sample drawing: its elevation and section, the bars drawn out with their numbers. Members of one position with the same bars are one detail with their pieces. The bar marks are numbered for the whole project."));
                if let Err(miss) = &*marks {
                    ui.colored_label(
                        egui::Color32::from_rgb(200, 60, 40),
                        format!("{}: {}", tr("The norm tables lack"), miss.join(", ")),
                    );
                    return;
                }
                ui.horizontal(|ui| {
                    ui.label(tr("Drawing"));
                    let shown = st
                        .sheet
                        .and_then(|id| sheets.iter().find(|s| s.0 == id))
                        .map_or(tr("New reinforcement drawing"), |s| s.1.clone());
                    egui::ComboBox::from_id_salt("rebar_sheet")
                        .selected_text(shown)
                        .width(320.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(st.sheet.is_none(), tr("New reinforcement drawing"))
                                .clicked()
                            {
                                st.sheet = None;
                                st.chosen = true;
                            }
                            for (id, name) in &sheets {
                                if ui.selectable_label(st.sheet == Some(*id), name).clicked() {
                                    st.sheet = Some(*id);
                                    st.chosen = true;
                                }
                            }
                        });
                });
                ui.separator();
                if rows.is_empty() {
                    ui.label(tr("The model has no cast lintels or ring beams with a check yet."));
                }
                // all of it in sight: the window scrolls, no short box of its
                // own inside it (George 2026-12-15)
                ui.scope(|ui| {
                        for (id, title, placed) in &rows {
                            ui.horizontal(|ui| {
                                let mut on = st.picked.contains(id);
                                let enabled = placed.is_none();
                                if ui
                                    .add_enabled(enabled, egui::Checkbox::new(&mut on, title.as_str()))
                                    .changed()
                                {
                                    if on {
                                        st.picked.insert(*id);
                                    } else {
                                        st.picked.remove(id);
                                    }
                                }
                                match placed {
                                    Some(s) => ui.weak(format!("{} {s}", tr("on the drawing"))),
                                    None => ui.weak(tr("not placed")),
                                };
                            });
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    place = ui
                        .add_enabled(!st.picked.is_empty(), egui::Button::new(tr("Place the ticked")))
                        .on_hover_text(tr("Puts the ticked details on the drawing, each in the next free spot; move them there as any view"))
                        .clicked();
                    all = ui
                        .add_enabled(rows.iter().any(|r| r.2.is_none()), egui::Button::new(tr("Place all not placed")))
                        .clicked();
                    renumber = ui
                        .button(tr("Renumber the bar marks"))
                        .on_hover_text(tr("Numbers the bar marks afresh from 1 in the order the details lie on the drawings (top to bottom, left to right); otherwise a number once given stays"))
                        .clicked();
                });
            });
        if place || all {
            let ids: Vec<creabim_core::ElementId> = if all {
                rows.iter().filter(|r| r.2.is_none()).map(|r| r.0).collect()
            } else {
                st.picked.iter().copied().collect()
            };
            self.place_rebar_details(&mut st, &ids);
        }
        if renumber {
            match creabim_geom::rebardetail::renumber(self.doc.model()) {
                Some(tx) => {
                    let r = self.doc.commit(tx);
                    self.report(r, tr("The bar marks are numbered afresh."));
                }
                None => self.status = tr("The bar marks are numbered in order already."),
            }
        }
        if open {
            self.rebar_place = Some(st);
        }
    }

    /// Puts the details of `ids` on the chosen drawing (a new one in the
    /// structural part when none is), and opens it.
    fn place_rebar_details(&mut self, st: &mut RebarPlaceState, ids: &[creabim_core::ElementId]) {
        use creabim_core::{Element, Sheet, Transaction};
        let model = self.doc.model();
        let mut work = model.clone();
        let mut tx = Transaction::new("Place reinforcement details");
        // a new reinforcement drawing in the structure's part, A2; a
        // stair's detail takes A1
        let stairs = ids
            .iter()
            .filter(|id| {
                matches!(
                    model.get(**id).map(|e| &e.kind),
                    Some(ElementKind::Stair(_))
                )
            })
            .count();
        let size = if stairs > 0 { "A1" } else { "A2" };
        let name = if stairs > 0 && stairs == ids.len() {
            tr("Reinforcement drawing of the stair")
        } else {
            tr("Reinforcement drawing of lintels and ring beams")
        };
        let new_sheet = |work: &mut creabim_core::Model, tx: &mut Transaction| {
            let number = creabim_geom::docset::next_in_part(work, STA_PART)
                .unwrap_or_else(|| "S01_STA_001".into());
            let e = Element::new(name.clone(), ElementKind::Sheet(Sheet::a(number, size)));
            let id = e.id;
            let one = Transaction::new("sheet").insert(e.clone());
            one.apply(work).ok()?;
            tx.ops.extend(Transaction::new("sheet").insert(e).ops);
            Some(id)
        };
        let Some(first) = st.sheet.or_else(|| new_sheet(&mut work, &mut tx)) else {
            return;
        };
        // what a sheet has no room for goes on the next new one
        let mut sheet = first;
        let mut todo = ids.to_vec();
        let mut placed_any = false;
        for _ in 0..20 {
            let Some((more, left)) = creabim_geom::rebardetail::place(&work, sheet, &todo) else {
                break;
            };
            placed_any |= left.len() < todo.len();
            if more.clone().apply(&mut work).is_err() {
                break;
            }
            tx.ops.extend(more.ops);
            if left.is_empty() || left.len() == todo.len() && sheet != first {
                break;
            }
            todo = left;
            let Some(next) = new_sheet(&mut work, &mut tx) else {
                break;
            };
            sheet = next;
        }
        if !placed_any {
            self.status = tr("Those details are on a drawing already.");
            return;
        }
        let r = self.doc.commit(tx);
        st.sheet = Some(first);
        st.chosen = true;
        st.picked.clear();
        self.active_view = Some(first);
        self.report(r, tr("The reinforcement details are on the drawing."));
    }
}
