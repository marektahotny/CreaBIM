//! Forced extraction of single rooms ([`creabim_services::extractfans`]):
//! a window that designs a fan for the rooms picked (an extract valve in
//! the ceiling, Spiro Ø100 through the attic, the fan, a roof outlet)
//! and checks every fan drawn on the exhaust ducts: the air its room
//! needs against the point where the fan's curve meets the ducts', and
//! the undercut of the door the air comes in by; with the bill.

use super::CreaBimApp;
use creabim_core::{ElementId, Transaction};
use creabim_services::extractfans::{self as xf, Opts};
use eframe::egui::{self, Vec2};

/// What the window keeps while it is open.
#[derive(Clone, Debug, PartialEq)]
pub struct ExtractState {
    pub opts: Opts,
    /// The rooms picked for the design; none picks the bathrooms, WCs
    /// and plant rooms.
    pub rooms: Option<Vec<ElementId>>,
    pub fan: String,
    pub speed: String,
    /// One fan and one roof outlet for all the rooms picked, on one
    /// collecting duct (George 2026-11-25); else a fan each.
    pub central: bool,
    /// The prices being typed in the bill, by the line's key: the
    /// project's own until changed (George 2026-12-05).
    pub prices: Option<std::collections::BTreeMap<String, String>>,
}

impl Default for ExtractState {
    fn default() -> Self {
        Self {
            opts: Opts::default(),
            rooms: None,
            fan: xf::CENTRAL_FAN.into(),
            speed: String::new(),
            central: true,
            prices: None,
        }
    }
}

impl CreaBimApp {
    /// Keep the prices typed in a bill as the project's own; true when
    /// they are saved.
    pub(super) fn save_own_prices(
        &mut self,
        typed: &std::collections::BTreeMap<String, String>,
    ) -> bool {
        let t = crate::i18n::tr;
        let Ok(m) = parse_prices(typed) else {
            return false;
        };
        let mut info = self
            .doc
            .model()
            .project_info()
            .map(|(_, p)| p.clone())
            .unwrap_or_default();
        info.prices = m;
        let tx = creabim_core::set_project(self.doc.model(), info);
        match self.doc.commit(tx) {
            Ok(_) => {
                self.status = t("Prices saved in the project. Ctrl+Z to undo.").to_string();
                true
            }
            Err(e) => {
                self.status = format!("Couldn't do that: {e}");
                false
            }
        }
    }

    /// `calc:extract` from the Ventilation tab: open the window.
    pub(super) fn extract_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "calc" || arg != "extract" {
            return false;
        }
        if self.extract.is_none() {
            self.extract = Some(ExtractState::default());
        }
        true
    }

    /// The window, while it is open.
    pub(super) fn extract_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.extract.clone() else {
            return;
        };
        let t = crate::i18n::tr;
        let num = crate::i18n::num;
        let ho = self.heat_opts();
        let model = self.doc.model();
        let cands = xf::candidates(model);
        let picked = st.rooms.clone().unwrap_or_else(|| default_rooms(model));
        let limits = self.duct_limits();
        let opts = st.opts;
        let found = self
            .memo
            .get("vzt_extract", self.doc.model(), (opts, limits, ho), || {
                let model = self.doc.model();
                (
                    xf::check(model, &ho, &opts),
                    xf::bill(model),
                    xf::recalc(model, &ho, limits),
                )
            });
        let model = self.doc.model();
        let (rows, bill, recalc) = (&found.0, &found.1, &found.2);
        let own: std::collections::BTreeMap<String, f64> = model
            .project_info()
            .map(|(_, p)| p.prices.clone())
            .unwrap_or_default();
        let shown_prices = |own: &std::collections::BTreeMap<String, f64>| {
            own.iter()
                .map(|(k, v)| (k.clone(), num(*v, 2)))
                .collect::<std::collections::BTreeMap<String, String>>()
        };
        let mut prices = st.prices.clone().unwrap_or_else(|| shown_prices(&own));
        let mut save_prices = false;
        let mut apply_recalc = false;
        let mut sketch = false;
        let mut open = true;
        let mut select = None;
        let mut design = false;
        let mut picked_now = picked.clone();
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Forced extraction of rooms"))
            .id(egui::Id::new("vzt.extract"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(380.0, 300.0))
            .default_size(crate::app::shell::at_least(Vec2::new(780.0, 640.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(egui::RichText::new(t("Design")).strong());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(t("Rooms"));
                        for (id, number, name) in &cands {
                            let mut on = picked_now.contains(id);
                            if ui.checkbox(&mut on, format!("{number} {name}")).changed() {
                                if on {
                                    picked_now.push(*id);
                                } else {
                                    picked_now.retain(|x| x != id);
                                }
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(t("Fan"));
                        let shown = xf::fan(&st.fan).map_or(String::new(), |f| {
                            format!("{} {}", f.maker, f.name)
                        });
                        egui::ComboBox::from_id_salt("vzt.extract.fan")
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                for f in xf::fans() {
                                    if ui
                                        .selectable_label(
                                            st.fan == f.id,
                                            format!("{} {}", f.maker, f.name),
                                        )
                                        .on_hover_text(f.about)
                                        .clicked()
                                    {
                                        st.fan = f.id.into();
                                        st.speed.clear();
                                    }
                                }
                            });
                        if let Some(f) = xf::fan(&st.fan).filter(|f| f.speeds.len() > 1) {
                            ui.label(t("Speed"));
                            for s in f.speeds {
                                let text = format!("{} ({} m³/h)", s.name, num(s.q_free, 0));
                                let on = st.speed == s.name
                                    || (st.speed.is_empty() && s.name == f.speeds[0].name);
                                if ui.selectable_label(on, text).clicked() {
                                    st.speed = s.name.into();
                                }
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .checkbox(&mut st.central, t("One fan for all the rooms picked"))
                            .on_hover_text(t("The valves join one collecting duct in the attic with one fan and one roof outlet; the valves are set to share the air by each room's need"))
                            .changed()
                        {
                            st.fan = if st.central {
                                xf::CENTRAL_FAN.into()
                            } else {
                                xf::fans()[0].id.into()
                            };
                            st.speed.clear();
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if st.central
                            && ui
                                .button(t("Sketch the main route"))
                                .on_hover_text(t("Click the collecting duct's route in the plan from the farthest room; the last point is where it goes out through the roof. The valves, branches, ducts, fan and roof outlet are laid along it; replaces what was placed before for those rooms"))
                                .clicked()
                        {
                            sketch = true;
                        }
                        if ui
                            .button(t("Design the route anew"))
                            .on_hover_text(t("The app lays its own route: an extract valve in the ceiling, Spiro up into the attic, the fan, the duct on through the roof and a roof outlet, for every room picked. Replaces what was placed before for those rooms, a route you drew too; to recalculate your route use Recalculate the route drawn below"))
                            .clicked()
                        {
                            design = true;
                        }
                    });
                    ui.weak(t("Valve in the middle of the room's ceiling, up into the attic, on a level run with the fan, then out through the roof; move the valve or the duct as needed, then recalculate the route drawn."));
                    ui.separator();
                    ui.label(egui::RichText::new(t("Route drawn")).strong());
                    if recalc.ducts.is_empty() {
                        ui.weak(t("No fan with extract valves and an outlet on the exhaust ducts yet."));
                    } else {
                        use crate::sheet::{self, Col};
                        let dcols = [
                            Col::text("Duct"),
                            Col::num("L", "m"),
                            Col::num("Flow", "m³/h"),
                            Col::num("Drawn", "Ø mm"),
                            Col::num("Proposed", "Ø mm"),
                            Col::num("v", "m/s"),
                            Col::num("R", "Pa/m"),
                        ];
                        let ducts = &recalc.ducts;
                        sheet::show(ui, "vzt.extract.ducts", &dcols, ducts.len(), |row, i| {
                            let d = &ducts[i];
                            row.cell(|ui| {
                                let what = if d.branch { t("branch") } else { t("main") };
                                let name = d.name.rsplit(" – ").next().unwrap_or(&d.name);
                                if ui.link(format!("{name} ({what}, {})", d.system)).clicked() {
                                    select = Some(d.id);
                                }
                            });
                            row.text(num(d.length, 2));
                            row.text(num(d.flow, 0));
                            row.text(num(d.drawn_mm, 0));
                            let changed = (d.new_mm - d.drawn_mm).abs() > 0.5;
                            if changed {
                                row.cell(|ui| {
                                    ui.colored_label(ui.visuals().warn_fg_color, num(d.new_mm, 0));
                                });
                            } else {
                                row.text(num(d.new_mm, 0));
                            }
                            row.text(num(d.v, 2));
                            row.text(num(d.r_pa_m, 2));
                        }, None);
                        for (id, product) in &recalc.products {
                            let what = model.get(*id).map_or(String::new(), |e| e.name.clone());
                            let to = xf::valve(product).map_or(product.clone(), |a| a.title());
                            ui.colored_label(
                                ui.visuals().warn_fg_color,
                                format!("{what}: {} {to}", t("becomes")),
                            );
                        }
                        for n in &recalc.notes {
                            ui.colored_label(ui.visuals().warn_fg_color, n);
                        }
                        ui.horizontal_wrapped(|ui| {
                            let n = recalc.changed().count() + recalc.products.len();
                            if recalc.is_settled() {
                                ui.weak(t("The route drawn already has the proposed sizes."));
                            } else if ui
                                .button(format!("{} ({n})", t("Recalculate the route drawn")))
                                .on_hover_text(t("Sets the proposed diameters on the ducts as you drew them and the extract valves and roof outlet in those sizes; nothing is moved or added"))
                                .clicked()
                            {
                                apply_recalc = true;
                            }
                        });
                        ui.weak(t("The air each duct carries at the rooms' need: a branch of one room as wide as its extract valve for the branch velocity, a duct of more rooms by the main velocity and never narrower than a branch it takes, from the fan on at least the fan's size (STN EN 1506 series; velocities as in Duct sizing). The fan's working point, the pressures and the valves' throttling are in Fans drawn below."));
                    }
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(t("Bends"));
                        ui.add(
                            egui::DragValue::new(&mut st.opts.zeta_bend)
                                .range(0.0..=2.0)
                                .speed(0.05)
                                .prefix("ζ "),
                        );
                        ui.label(t("Extract valve"));
                        ui.add(
                            egui::DragValue::new(&mut st.opts.zeta_valve)
                                .range(0.0..=50.0)
                                .speed(0.1)
                                .prefix("ζ "),
                        );
                        ui.label(t("Outlet"));
                        ui.add(
                            egui::DragValue::new(&mut st.opts.zeta_outlet)
                                .range(0.0..=10.0)
                                .speed(0.1)
                                .prefix("ζ "),
                        );
                        ui.label(t("air under the door"));
                        ui.add(
                            egui::DragValue::new(&mut st.opts.transfer_v)
                                .range(0.3..=3.0)
                                .speed(0.1)
                                .suffix(" m/s"),
                        );
                    });
                    ui.separator();
                    ui.label(egui::RichText::new(t("Fans drawn")).strong());
                    if rows.is_empty() {
                        ui.weak(t("No fan on the exhaust ducts yet: place the design, or put a Fan valve on an exhaust duct (VZO)."));
                    }
                    use crate::sheet::{self, Col};
                    let cols = [
                        Col::text("Room"),
                        Col::text("Fan"),
                        Col::num("Need", "m³/h"),
                        Col::num("L / bends", "m / ks"),
                        Col::num("Ducts at need", "Pa"),
                        Col::num("Fan at need", "Pa"),
                        Col::num("Working point", "m³/h · Pa"),
                        Col::num("Door undercut", "mm"),
                        Col::num("Valve throttles", "Pa"),
                        Col::num("Valve noise", "LwA dB(A)"),
                    ];
                    sheet::show(ui, "vzt.extract.grid", &cols, rows.len(), |row, i| {
                        let r = &rows[i];
                        let rooms: Vec<String> = r
                            .inlets
                            .iter()
                            .map(|x| {
                                x.room
                                    .as_ref()
                                    .map_or("–".into(), |(_, n, m)| format!("{n} {m}"))
                            })
                            .collect();
                        row.cell(|ui| {
                            if ui.link(rooms.join(", ")).clicked() {
                                select = Some(r.id);
                            }
                        });
                        row.text(if r.speed.name.is_empty() {
                            r.fan.name.to_string()
                        } else {
                            format!("{} ({})", r.fan.name, r.speed.name)
                        });
                        row.text(num(r.need, 0));
                        let (l, b) = r
                            .inlets
                            .iter()
                            .map(|x| (x.length, x.bends))
                            .fold((0.0, 0), |m, x| (f64::max(m.0, x.0), m.1.max(x.1)));
                        row.text(format!("{} / {b}", num(l, 1)));
                        row.text(num(r.dp_need, 1));
                        row.text(num(r.p_need, 1));
                        let wp = format!("{} · {}", num(r.q, 0), num(r.p, 1));
                        if r.ok() {
                            row.text(wp);
                        } else {
                            row.cell(|ui| {
                                ui.colored_label(ui.visuals().warn_fg_color, wp);
                            });
                        }
                        row.text(
                            r.inlets
                                .iter()
                                .filter_map(|x| x.undercut.map(|(g, _)| num(g.ceil(), 0)))
                                .collect::<Vec<_>>()
                                .join(", "),
                        );
                        row.text(
                            r.inlets
                                .iter()
                                .map(|x| num(x.throttle.max(0.0), 0))
                                .collect::<Vec<_>>()
                                .join(", "),
                        );
                        row.text(
                            r.inlets
                                .iter()
                                .map(|x| x.lwa.map_or("–".into(), |l| num(l, 0)))
                                .collect::<Vec<_>>()
                                .join(", "),
                        );
                    }, None);
                    let mut said: Vec<&String> = vec![];
                    for n in rows.iter().flat_map(|r| &r.notes) {
                        if !said.contains(&n) {
                            said.push(n);
                            ui.colored_label(ui.visuals().warn_fg_color, n);
                        }
                    }
                    ui.weak(t("Valve noise: the sound power the extract valve radiates into the room at the flow it gets, fully open (+10 mm), from the maker's calculator (Systemair DESIGN); a valve throttled more is louder. – where the maker gives nothing for that flow."));
                    ui.weak(t("The working point is where the fan's curve (maker's chart) meets the ducts' loss: Spiro friction (k 0.15 mm), bends, the valve and the outlet as the makers give them. Need: the room type's extract flow, or the flow typed on the valve. STN 73 4301 čl. 4.2.2.8 recommends forced extraction for bathrooms and WCs."));
                    ui.separator();
                    ui.label(egui::RichText::new(t("Bill")).strong());
                    if priced_bill(ui, "vzt.extract.bill", bill, &mut prices, &own) {
                        save_prices = true;
                    }
                });
            });
        if picked_now != picked {
            st.rooms = Some(picked_now.clone());
        }
        st.prices = Some(prices);
        if save_prices && self.save_own_prices(&st.prices.clone().unwrap_or_default()) {
            st.prices = None;
        }
        if apply_recalc {
            let mut tx = Transaction::new("Recalculate the extract route");
            for d in recalc.changed() {
                if let Some(before) = self.doc.model().get(d.id).cloned() {
                    let mut after = before.clone();
                    if let creabim_core::ElementKind::Pipe(p) = &mut after.kind {
                        let wall = (p.outer_mm - p.inner_mm).max(0.0);
                        p.nominal_mm = d.new_mm;
                        p.outer_mm = d.new_mm + wall;
                        p.inner_mm = d.new_mm;
                    }
                    // the duct's name says its size
                    if let Some((head, _)) = after.name.rsplit_once(" – potrubie Ø") {
                        after.name = format!("{head} – potrubie Ø{:.0}", d.new_mm);
                    }
                    tx = tx.replace(before, after);
                }
            }
            for (id, product) in &recalc.products {
                if let Some(before) = self.doc.model().get(*id).cloned() {
                    let mut after = before.clone();
                    if let creabim_core::ElementKind::Valve(v) = &mut after.kind {
                        v.product = Some(product.clone());
                    }
                    tx = tx.replace(before, after);
                }
            }
            let n = recalc.changed().count() + recalc.products.len();
            match self.doc.commit(tx) {
                Ok(_) => {
                    self.status = format!(
                        "{}: {n}. {}",
                        t("Route drawn recalculated, changes"),
                        t("Ctrl+Z to undo.")
                    )
                }
                Err(e) => self.status = format!("Couldn't do that: {e}"),
            }
        }
        if sketch {
            self.start_ufh_zone(crate::roomtool::UfhZone::AirRoute);
            self.park(t("Main duct route").to_string());
        }
        if let Some(id) = select {
            self.selection.only(id);
        }
        if design {
            let speed = (!st.speed.is_empty()).then_some(st.speed.as_str());
            let (add, remove, warn) = if st.central {
                xf::propose_central(self.doc.model(), &ho, &picked_now, &st.fan, speed)
            } else {
                xf::propose(self.doc.model(), &picked_now, &st.fan, speed)
            };
            let mut tx = Transaction::new("Design forced extraction");
            tx = tx.remove_all_cascade(self.doc.model(), &remove);
            let n = add
                .iter()
                .filter(|e| e.name.contains(" – ventil\u{e1}tor"))
                .count();
            for e in add {
                tx = tx.insert(e);
            }
            match self.doc.commit(tx) {
                Ok(_) => {
                    // the new devices' position marks, as tags
                    self.tag_trade_rooms();
                    self.status = format!("{}: {n}", t("Extract fans placed"));
                    if !warn.is_empty() {
                        self.status = format!("{} · {}", self.status, warn.join(" "));
                    }
                }
                Err(e) => self.status = format!("Couldn't do that: {e}"),
            }
        }
        self.extract = if open { Some(st) } else { None };
    }
}

/// The prices typed, by key: empty ones left out; the first that is no
/// number given back.
/// A bill with the shop's price and the project's own typed over it
/// (George 2026-12-05): the table, the total and the button that keeps
/// the prices typed in the project. True when it is pressed.
pub(super) fn priced_bill(
    ui: &mut egui::Ui,
    id: &str,
    bill: &[xf::BillLine],
    prices: &mut std::collections::BTreeMap<String, String>,
    own: &std::collections::BTreeMap<String, f64>,
) -> bool {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    use crate::sheet::{self, Col};
    let mut save = false;
    let bcols = [
        Col::text("Item"),
        Col::num("Qty", ""),
        Col::num("Catalogue price", ""),
        Col::num("Own price", "€ excl. VAT"),
        Col::num("Total", ""),
    ];
    sheet::show(
        ui,
        id,
        &bcols,
        bill.len(),
        |row, i| {
            let b = &bill[i];
            row.cell(|ui| {
                ui.label(&b.name).on_hover_text(&b.source);
            });
            row.text(format!(
                "{} {}",
                num(b.qty, if b.unit == "m" { 1 } else { 0 }),
                b.unit
            ));
            row.text(
                b.catalogue
                    .map_or(t("on request"), |(p, c)| format!("{} {c}", num(p, 2))),
            );
            row.cell(|ui| {
            let text = prices.entry(b.key.clone()).or_default();
            ui.add(
                egui::TextEdit::singleline(text)
                    .desired_width(70.0)
                    .hint_text(t("catalogue")),
            )
            .on_hover_text(t("Your price per piece or metre, € without VAT; empty takes the catalogue's. Kept in the project once saved."));
        });
            row.text(
                b.price
                    .map_or("–".into(), |(p, c)| format!("{} {c}", num(p * b.qty, 2))),
            );
        },
        None,
    );
    let typed = parse_prices(prices);
    ui.horizontal_wrapped(|ui| {
        match &typed {
            Err(k) => {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("{}: {k}", t("Not a price")),
                );
            }
            Ok(m) if m != own => {
                if ui.button(t("Save the prices in the project")).clicked() {
                    save = true;
                }
            }
            Ok(_) => {}
        }
        let (with, without) = bill.iter().fold((0.0, 0.0), |(w, o), b| match b.price {
            Some((p, c)) if c.contains("s DPH") => (w + p * b.qty, o),
            Some((p, _)) => (w, o + p * b.qty),
            None => (w, o),
        });
        ui.label(format!(
            "{}: {} € {} + {} € {}",
            t("Total"),
            num(without, 2),
            t("excl. VAT"),
            num(with, 2),
            t("incl. VAT")
        ));
    });
    ui.weak(t("Catalogue prices are from the shops named in each item's source (move the mouse over it); a price you type replaces it in this project and is saved with it."));
    save
}

fn parse_prices(
    typed: &std::collections::BTreeMap<String, String>,
) -> Result<std::collections::BTreeMap<String, f64>, String> {
    let mut out = std::collections::BTreeMap::new();
    for (k, v) in typed {
        let v = v.trim().replace(['€', ' ', '\u{a0}'], "").replace(',', ".");
        if v.is_empty() {
            continue;
        }
        match v.parse::<f64>() {
            Ok(p) if p >= 0.0 && p.is_finite() => {
                out.insert(k.clone(), p);
            }
            _ => return Err(v),
        }
    }
    Ok(out)
}

impl CreaBimApp {
    /// The velocities ducts are sized for: the Duct sizing window's while
    /// it is open, else as it was last written, else the residential
    /// table's.
    pub(super) fn duct_limits(&self) -> creabim_services::ductsizing::Limits {
        use creabim_services::ductsizing::{Building, Limits};
        self.ducts
            .or_else(|| self.saved_settings("ducts"))
            .unwrap_or_else(|| {
                Limits::of(
                    Building::Residential,
                    &super::ductsui::velocity_tables(self.doc.model()),
                )
            })
    }

    /// The extract's main route just sketched in the plan: the design laid
    /// along it for the rooms picked in the window (George 2026-12-05).
    pub(super) fn extract_route_drawn(&mut self, line: &crate::outline::EdgeLine) {
        let t = crate::i18n::tr;
        let st = self.extract.clone().unwrap_or_default();
        let ho = self.heat_opts();
        let model = self.doc.model();
        let rooms = st.rooms.clone().unwrap_or_else(|| default_rooms(model));
        let speed = (!st.speed.is_empty()).then_some(st.speed.as_str());
        let (add, remove, warn) =
            xf::propose_route(model, &ho, &rooms, &st.fan, speed, &line.points);
        if add.is_empty() {
            self.status = format!("{} {}", t("Main duct route:"), warn.join(" "));
            return;
        }
        let mut tx = Transaction::new("Extract along the main route");
        tx = tx.remove_all_cascade(self.doc.model(), &remove);
        for e in add {
            tx = tx.insert(e);
        }
        match self.doc.commit(tx) {
            Ok(_) => {
                self.tag_trade_rooms();
                self.status = format!(
                    "{} {}",
                    t("Ducts laid along the main route. Move them as needed and recalculate the route drawn. Ctrl+Z to undo."),
                    warn.join(" ")
                );
            }
            Err(e) => self.status = format!("Couldn't do that: {e}"),
        }
    }
}

/// The rooms a design is for when none are picked: bathrooms, WCs,
/// laundries and plant rooms.
fn default_rooms(model: &creabim_core::Model) -> Vec<ElementId> {
    use creabim_core::roomtype::RoomType as R;
    xf::candidates(model)
        .into_iter()
        .filter(|(id, _, _)| {
            let Some(e) = model.get(*id) else {
                return false;
            };
            let creabim_core::ElementKind::Room(r) = &e.kind else {
                return false;
            };
            matches!(
                R::of(&r.occupancy, &e.name),
                R::Bathroom | R::Toilet | R::Utility | R::Laundry
            )
        })
        .map(|c| c.0)
        .collect()
}
