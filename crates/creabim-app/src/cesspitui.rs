//! The window placing a Klartec cesspit (George 2026-12-11: one object
//! "Žumpa Klartec", its name by its size, placed as the water meter
//! shaft): the maker's sizes to pick from with their values, the cover's
//! class, the maker's general technical data; then placed as any
//! catalogue object. A placed one changes its size or cover in its
//! properties.

use super::{CreaBimApp, Tool};
use creabim_core::catalogue::cesspit::{self, Tank, COVERS, DEFAULT_COVER, TANKS};
use creabim_core::{Element, ElementId, ElementKind, Model};
use eframe::egui::{self, Vec2};

/// What the window has chosen.
#[derive(Clone, Debug)]
pub struct CesspitDraft {
    pub code: &'static str,
    pub cover: &'static str,
    /// Its inlet's DN when not the maker's standard one for the size.
    pub dn: Option<u32>,
}

impl Default for CesspitDraft {
    fn default() -> Self {
        Self {
            code: "KL AN 6",
            cover: DEFAULT_COVER,
            dn: None,
        }
    }
}

fn mm(m: f64) -> String {
    format!("{} mm", (m * 1000.0).round() as u32)
}

/// A size as the list offers it: "KL AN 6 · 6 m³ · 2700 × 1600 × 2000".
fn choice(t: &Tank) -> String {
    format!("{} · {} m³ · {}", t.code, t.volume_text(), t.size_text())
}

/// Size `code` with its inlet of DN `dn` (none: the maker's standard
/// one; a DN its slab leaves no room for: the standard one too).
pub(super) fn tank(code: &str, dn: Option<u32>) -> Tank {
    let t = cesspit::by_code(code).unwrap_or(&TANKS[3]);
    match dn {
        Some(d) if t.dns().contains(&d) => t.with_dn(d),
        _ => *t,
    }
}

/// The inlet's DN to pick: the DNs the maker builds sleeves of that fit
/// size `code` (klartec.sk: "šachtové púzdra … požadovaného DN"; George
/// 2026-12-11), its standard one marked.
fn dn_row(ui: &mut egui::Ui, salt: &str, code: &str, dn: &mut Option<u32>, props: bool) {
    let t = crate::i18n::t;
    let std = tank(code, None);
    let now = tank(code, *dn);
    let text = |x: &Tank| {
        let mut s = format!("DN {} (KG DN {})", x.dn, x.kg);
        if x.standard_dn() {
            s = format!("{s} · {}", t("maker's standard"));
        }
        s
    };
    crate::props::row(ui, "Inlet DN", |ui| {
        ui.spacing_mut().combo_width = ui.available_width();
        let mut pick = now.dn;
        let mut combo = egui::ComboBox::from_id_salt(salt).selected_text(text(&now));
        if props {
            combo = combo.icon(crate::props::combo_icon);
        }
        combo
            .show_ui(ui, |ui| {
                for d in std.dns() {
                    ui.selectable_value(&mut pick, d, text(&std.with_dn(d)));
                }
            })
            .response
            .on_hover_text(t("The maker builds the pipe sleeves with the sealing ring of the required DN: order the tank with the inlet of the pipe that comes in, no reducer needed."));
        *dn = (pick != std.dn).then_some(pick);
    });
}

/// The maker's values of size `t` in a grid.
fn values(ui: &mut egui::Ui, t: &Tank) {
    let tr = crate::i18n::t;
    egui::Grid::new("site.cesspit.values")
        .num_columns(2)
        .spacing([14.0, 3.0])
        .striped(true)
        .show(ui, |ui| {
            let mut row = |k: &str, v: String| {
                ui.label(tr(k));
                ui.label(v);
                ui.end_row();
            };
            row("Volume", format!("{} m³", t.volume_text()));
            row("Inlet DN", format!("{} mm (KG DN {})", t.dn, t.kg));
            if t.round {
                row("Outer diameter D", mm(t.l));
            } else {
                row("Outer length L", mm(t.l));
                row("Outer width Š", mm(t.w));
            }
            row("Height V", mm(t.v));
            row("Roof slab thickness B", mm(t.b));
            row("Inlet pipe above the bottom Vn", mm(t.vn));
            row("Height over all", mm(t.height()));
            row(
                "Walls / bottom (off the maker's drawing)",
                if t.wall.0 == t.wall.1 {
                    format!("{} / {}", mm(t.wall.0), mm(t.floor))
                } else {
                    format!(
                        "{}–{} / {}",
                        (t.wall.0 * 1000.0).round(),
                        mm(t.wall.1),
                        mm(t.floor)
                    )
                },
            );
            let mut inlet = tr(if t.two_inlets {
                "two inlets"
            } else {
                "one inlet"
            })
            .to_string();
            if t.dip.is_some() {
                inlet = format!("{inlet}, {}", tr("taken down inside by an elbow"));
            }
            row("Inlet", inlet);
            if t.twin {
                row(
                    "Build",
                    tr("two tanks 3600 × 2600 600 apart, joined by a pipe DN 200").to_string(),
                );
            }
        });
}

/// The maker's "Všeobecné technické údaje", shortened.
const GENERAL: [&str; 9] = [
    "Made after technical approval TO-10/0044 (§ 26 of Act 90/1998 Coll. on construction products).",
    "Use: rainwater tank, cesspit or septic tank, storage of industrial waste water.",
    "Precast reinforced concrete C 30/37 or C 35/45 (STN EN 206-1): the tank (tub) and its roof slab, or several segments.",
    "Pipe sleeves with an oil-resistant sealing ring of the required DN built in where the inlet and outlet pipes pass.",
    "Inside coated with a three-component polyurethane coating in two layers on request.",
    "Inspection opening Ø 600 in the roof slab, closed by a cast-iron cover Ø 600 of class A 15, B 125, C 250 or D 400 by where it lies; deeper, the access shaft of sewer rings.",
    "Laid by a mobile crane on a level concrete base at least 200 mm larger on every side than the tank, on a 30–50 mm sand bed (fr. 0–4); the base after the soil survey and the statics; anchored against ground water as the structural engineer sets.",
    "The pit's side at least 0,60 m off the tank; reach for the emptying tanker and a short handling area (operating rules).",
    "Warranty 24 months; delivered in 3 to 14 days with installation instructions and operating rules.",
];

impl CreaBimApp {
    /// `site:cesspit`: open the window.
    pub(super) fn cesspit_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "site" || arg != "cesspit" {
            return false;
        }
        self.cesspit.get_or_insert_with(CesspitDraft::default);
        true
    }

    /// The window, while it is open.
    pub(super) fn cesspit_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.cesspit.clone() else {
            return;
        };
        let t = crate::i18n::t;
        let mut open = true;
        let mut place = false;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Cesspit Klartec"))
            .id(egui::Id::new("site.cesspit"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(230.0, 280.0))
            .default_size(crate::app::shell::at_least(Vec2::new(460.0, 560.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.weak(t("Watertight accumulation tank KLARTEC KL AN: pick its size, then place it like the water meter shaft (its cover on the ground at ±0)."));
                    ui.add_space(4.0);
                    let size = cesspit::by_code(d.code).unwrap_or(&TANKS[3]);
                    crate::props::row(ui, "Tank size", |ui| {
                        ui.spacing_mut().combo_width = ui.available_width();
                        egui::ComboBox::from_id_salt("site.cesspit.size")
                            .selected_text(choice(size))
                            .show_ui(ui, |ui| {
                                for x in &TANKS {
                                    ui.selectable_value(&mut d.code, x.code, choice(x));
                                }
                            });
                    });
                    dn_row(ui, "site.cesspit.dn", d.code, &mut d.dn, false);
                    crate::props::row(ui, "Cover Ø 600", |ui| {
                        ui.spacing_mut().combo_width = ui.available_width();
                        egui::ComboBox::from_id_salt("site.cesspit.cover")
                            .selected_text(format!("{} {}", t("class"), d.cover))
                            .show_ui(ui, |ui| {
                                for c in COVERS {
                                    ui.selectable_value(
                                        &mut d.cover,
                                        c,
                                        format!("{} {c} · {}", t("class"), t(cover_use(c))),
                                    );
                                }
                            });
                    });
                    ui.add_space(4.0);
                    values(ui, &tank(d.code, d.dn));
                    ui.add_space(6.0);
                    egui::CollapsingHeader::new(t("General technical data"))
                        .id_salt("site.cesspit.general")
                        .default_open(false)
                        .show(ui, |ui| {
                            for g in GENERAL {
                                ui.label(format!("• {}", t(g)));
                            }
                        });
                    ui.weak(t("Source: klartec.sk, Products › Accumulation tanks, its table and each type's drawing (2026-12-11)."));
                    ui.add_space(6.0);
                    if ui.button(t("Place it")).clicked() {
                        place = true;
                    }
                });
            });
        if place {
            let unit = cesspit::cesspit(&tank(d.code, d.dn), d.cover);
            self.status = format!(
                "{}: {}",
                crate::i18n::tr(&unit.name),
                t("click in a plan or the 3D view to place it. Space turns it; Esc ends.")
            );
            let what = unit.name.clone();
            self.plan.objects.current = Some(unit);
            self.plan.objects.offset = None;
            self.plan.objects.project_type = None;
            self.plan.cancel();
            self.plan.tool = Tool::Object;
            self.park(what);
        }
        self.cesspit = if open { Some(d) } else { None };
    }

    /// A placed cesspit to another size or cover: its type swapped, its
    /// cover staying on the ground (as high as it was).
    pub(super) fn resize_cesspit(
        &mut self,
        id: ElementId,
        code: &'static str,
        cover: &'static str,
        dn: Option<u32>,
    ) {
        if cesspit::by_code(code).is_none() {
            return;
        }
        let c = cesspit::cesspit(&tank(code, dn), cover);
        let model = self.doc.model();
        let Some(before) = model.get(id).cloned() else {
            return;
        };
        let was = creabim_core::objects::type_of(model, &before).map(|t| t.offset);
        let (mut tx, type_id) = creabim_core::objects::add_to_model(model, &c);
        tx.label = "Cesspit size".into();
        let mut after = before.clone();
        after.name = c.name.clone();
        after.of_type = Some(creabim_core::TypeRef::new(type_id));
        // the cover's top where it was: its new depth below
        if let (ElementKind::Object(o), Some(was)) = (&mut after.kind, was) {
            o.offset += c.object.offset - was;
        }
        tx = tx.replace(before, after);
        let name = crate::i18n::tr(&c.name);
        self.status = match self.doc.commit(tx) {
            Ok(_) => name,
            Err(e) => format!("Couldn't do that: {e}"),
        };
        // its drawing, when made, on the paper and at the scale the new
        // size wants
        let model = self.doc.model();
        if !creabim_geom::cesspitdetail::views_of(model, id).is_empty() {
            if let Some((Some(tx), _)) = creabim_geom::docset::cesspit_sheet(model, id) {
                let _ = self.doc.commit(tx);
            }
        }
    }

    /// The drawing of water meter shaft `id` on its ZTI sheet, made when
    /// it has none, and opened.
    pub(super) fn chamber_drawing(&mut self, id: ElementId) {
        match creabim_geom::docset::chamber_sheet(self.doc.model(), id) {
            None => self.status = "Pick a placed Wavin Tegra 425 inspection chamber.".into(),
            Some((tx, sheet)) => {
                if let Some(tx) = tx {
                    let r = self.doc.commit(tx);
                    self.report(
                        r,
                        "Inspection chamber drawing: its sheet made under Drawings to print. It redraws itself when the chamber or its pipe changes.",
                    );
                }
                self.active_view = Some(sheet);
            }
        }
    }

    pub(super) fn shaft_drawing(&mut self, id: ElementId) {
        match creabim_geom::docset::shaft_sheet(self.doc.model(), id) {
            None => self.status = "Pick a placed water meter shaft.".into(),
            Some((tx, sheet)) => {
                if let Some(tx) = tx {
                    let r = self.doc.commit(tx);
                    self.report(
                        r,
                        "Shaft drawing: its sheet made under Drawings to print. It redraws itself when the shaft changes.",
                    );
                }
                self.active_view = Some(sheet);
            }
        }
    }

    /// The drawing of cesspit `id` on its ZTI sheet, made when it has
    /// none, and opened.
    pub(super) fn cesspit_drawing(&mut self, id: ElementId) {
        match creabim_geom::docset::cesspit_sheet(self.doc.model(), id) {
            None => self.status = "Pick a placed Klartec cesspit.".into(),
            Some((tx, sheet)) => {
                if let Some(tx) = tx {
                    let r = self.doc.commit(tx);
                    self.report(
                        r,
                        "Cesspit drawing: its sheet made under Drawings to print. It redraws itself when the type changes.",
                    );
                }
                self.active_view = Some(sheet);
            }
        }
    }
}

/// A placed water meter shaft's button for its drawing on its own ZTI
/// sheet (George 2026-12-14): pressed or not. None for other objects.
pub(super) fn shaft_drawing_button(ui: &mut egui::Ui, model: &Model, e: &Element) -> bool {
    if !creabim_geom::shaftdetail::shafts(model).contains(&e.id) {
        return false;
    }
    let t = crate::i18n::t;
    let drawn = !creabim_geom::shaftdetail::views_of(model, e.id).is_empty();
    let label = if drawn {
        "Open the shaft drawing"
    } else {
        "Shaft drawing for ZTI"
    };
    ui.button(t(label))
        .on_hover_text(t("Section A-A´ and plan of the water meter shaft read off its parts, dimensioned, its meter assembly numbered and listed, with its levels and the conditions of TP BVS 07/2025, on a sheet of its own under Drawings to print. The drawing set makes it too."))
        .clicked()
}

/// The button that puts a placed Wavin Tegra 425's drawing on a ZTI
/// sheet of its own, or opens it.
pub(super) fn chamber_drawing_button(ui: &mut egui::Ui, model: &Model, e: &Element) -> bool {
    if !creabim_geom::tegradetail::chambers(model).contains(&e.id) {
        return false;
    }
    let t = crate::i18n::t;
    let drawn = !creabim_geom::tegradetail::views_of(model, e.id).is_empty();
    let label = if drawn {
        "Open the inspection chamber drawing"
    } else {
        "Inspection chamber drawing for ZTI"
    };
    ui.button(t(label))
        .on_hover_text(t("Section of the Wavin Tegra 425 with the concrete cover on the concrete cone, the riser cut to length, the base for its KG pipe, the heights H, H1, H2, H3, its levels and Wavin's table of the bases, on a sheet of its own under Drawings to print. The drawing set makes it too."))
        .clicked()
}

/// Where a cover class lies (STN EN 124).
fn cover_use(c: &str) -> &'static str {
    match c {
        "A 15" => "green areas, footways",
        "B 125" => "pavements, car parks",
        "C 250" => "kerbsides",
        _ => "roads",
    }
}

/// What a placed cesspit's properties ask for.
pub(super) enum CesspitAsk {
    /// Its new size, cover and inlet DN (none: the maker's standard).
    Size(&'static str, &'static str, Option<u32>),
    /// Its drawing on its own ZTI sheet.
    Drawing,
}

/// A placed cesspit's size and cover, to change in its properties, and
/// its dimensioned drawing for the ZTI.
pub(super) fn cesspit_fields(ui: &mut egui::Ui, model: &Model, e: &Element) -> Option<CesspitAsk> {
    let key = creabim_core::objects::type_of(model, e)?
        .catalogue
        .as_deref()?;
    let (now, cover) = cesspit::of_key(key)?;
    let t = crate::i18n::t;
    let size = cesspit::by_code(now.code)?;
    let was_dn = (!now.standard_dn()).then_some(now.dn);
    let (mut code, mut cv, mut dn) = (size.code, cover, was_dn);
    crate::props::row(ui, "Tank size", |ui| {
        ui.spacing_mut().combo_width = ui.available_width();
        egui::ComboBox::from_id_salt("site_cesspit_size")
            .icon(crate::props::combo_icon)
            .selected_text(choice(size))
            .show_ui(ui, |ui| {
                for x in &TANKS {
                    ui.selectable_value(&mut code, x.code, choice(x));
                }
            });
    });
    dn_row(ui, "site_cesspit_dn", code, &mut dn, true);
    crate::props::row(ui, "Cover Ø 600", |ui| {
        ui.spacing_mut().combo_width = ui.available_width();
        egui::ComboBox::from_id_salt("site_cesspit_cover")
            .icon(crate::props::combo_icon)
            .selected_text(format!("{} {cv}", t("class")))
            .show_ui(ui, |ui| {
                for c in COVERS {
                    ui.selectable_value(
                        &mut cv,
                        c,
                        format!("{} {c} · {}", t("class"), t(cover_use(c))),
                    );
                }
            });
    });
    ui.collapsing(t("Maker's values"), |ui| values(ui, &tank(code, dn)));
    // its section and plan with every size, on a sheet of the ZTI
    // (George 2026-12-11)
    let drawn = !creabim_geom::cesspitdetail::views_of(model, e.id).is_empty();
    let label = if drawn {
        "Open the cesspit drawing"
    } else {
        "Cesspit drawing for ZTI"
    };
    let ask = ui
        .button(t(label))
        .on_hover_text(t("Section A-A´ and plan of the cesspit dimensioned by its type (L, Š, V, B, Vn, DN, Ø 600) with its levels, on a sheet of its own under Drawings to print; it redraws itself when the type changes."))
        .clicked();
    // (another size keeps a DN picked for the old one where it fits:
    // dn_row falls back to the new size's standard one)
    if code != size.code || cv != cover || dn != was_dn {
        return Some(CesspitAsk::Size(code, cv, dn));
    }
    ask.then_some(CesspitAsk::Drawing)
}
