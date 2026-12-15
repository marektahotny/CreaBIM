//! The fire safety check window (PBS concept step 1): every finding of
//! [`creabim_geom::firecheck`] in one table, what fails first, its rows
//! showing the element.

use super::CreaBimApp;
use creabim_geom::firecheck::{self, Verdict};
use eframe::egui::{self, Vec2};

/// The window's state: whether it shows the complying rows too.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FireCheck {
    pub all: bool,
}

impl CreaBimApp {
    /// `fire:check` from the toolbar or Project information: open it.
    pub(super) fn fire_check_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "fire" || arg != "check" {
            return false;
        }
        self.open_fire_check();
        true
    }

    pub(super) fn open_fire_check(&mut self) {
        if self.fire_check.is_none() {
            self.fire_check = Some(FireCheck::default());
        }
    }

    /// The protocol of the masonry walls' fire resistance by STN EN
    /// 1996-1-2 as a PDF.
    pub(super) fn masonry_fire_pdf(&mut self) {
        let t = crate::i18n::tr;
        let project = self
            .doc
            .model()
            .project_info()
            .map(|(_, p)| p.name.clone())
            .unwrap_or_default();
        let bytes = creabim_geom::masonryfirereport::pdf(self.doc.model(), &project);
        let default = super::with_extension(&self.path, "pozarna-odolnost-muriva.pdf");
        let Some(out) = self.export_to(default) else {
            return;
        };
        let res = std::fs::write(&out, bytes);
        self.report(res, format!("{} {out}", t("Saved")));
    }

    pub(super) fn fire_check_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.fire_check else {
            return;
        };
        let t = crate::i18n::tr;
        let mut open = true;
        let mut show: Option<creabim_core::ElementId> = None;
        let mut settings = false;
        let mut protocol = false;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        // worked out again only when the model changed, not every frame
        let found = self.memo.get("fire_check", self.doc.model(), (), || {
            firecheck::check(self.doc.model())
        });
        let count = |v: Verdict| found.iter().filter(|f| f.verdict == v).count();
        let (fails, input, norm, ok) = (
            count(Verdict::Fails),
            count(Verdict::NeedsInput),
            count(Verdict::NeedsNorm),
            count(Verdict::Complies),
        );
        let rows: Vec<_> = found
            .iter()
            .filter(|f| st.all || !matches!(f.verdict, Verdict::Complies))
            .collect();
        super::shell::window(t("Fire safety check"))
            .id(egui::Id::new("fire.check"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(430.0, 260.0))
            .default_size(crate::app::shell::at_least(Vec2::new(860.0, 520.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let err = ui.visuals().error_fg_color;
                    let warn = ui.visuals().warn_fg_color;
                    ui.colored_label(err, format!("{} {fails}", t("Fails:")));
                    ui.colored_label(warn, format!("{} {input}", t("Data missing:")));
                    ui.colored_label(warn, format!("{} {norm}", t("Norm missing:")));
                    ui.label(format!("{} {ok}", t("Complies:")));
                    ui.separator();
                    ui.checkbox(&mut st.all, t("Show what complies too"));
                    if ui
                        .button(t("Masonry fire resistance protocol (PDF)…"))
                        .on_hover_text(t("The fire resistance of the masonry walls worked out by the tables of STN EN 1996-1-2 annex B (Slovak tables N.B, NA.2.8): each build-up with its unit's data, faces, table rows and result, citing the clauses, for the fire inspector"))
                        .clicked()
                    {
                        protocol = true;
                    }
                    if ui
                        .button(t("Fire safety setup…"))
                        .on_hover_text(t("New building or change, kind of building, EPS, fixed extinguishing and voice alarm: in Project information, Fire safety"))
                        .clicked()
                    {
                        settings = true;
                    }
                });
                ui.separator();
                // one finding a row: its part and result in narrow columns,
                // then what it is with what is asked, what the model has
                // and the article under it, wrapped to the window's width
                // all of it in sight: the window scrolls, no short box of its
                // own inside it (George 2026-12-15)
                ui.scope(|ui| {
                    let fixed = |ui: &mut egui::Ui, w: f32, text: egui::RichText| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(w, ui.spacing().interact_size.y),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(w);
                                ui.add(egui::Label::new(text).wrap());
                            },
                        );
                    };
                    for f in &rows {
                        let colour = match f.verdict {
                            Verdict::Fails => Some(ui.visuals().error_fg_color),
                            Verdict::NeedsInput | Verdict::NeedsNorm => Some(ui.visuals().warn_fg_color),
                            _ => None,
                        };
                        ui.horizontal_top(|ui| {
                            fixed(ui, 120.0, egui::RichText::new(t(f.step.label())).weak());
                            let mut verdict = egui::RichText::new(t(f.verdict.label()));
                            if let Some(c) = colour {
                                verdict = verdict.color(c).strong();
                            }
                            fixed(ui, 90.0, verdict);
                            ui.vertical(|ui| {
                                match f.element {
                                    Some(id) => {
                                        if ui.link(&f.what).clicked() {
                                            show = Some(id);
                                        }
                                    }
                                    None => {
                                        ui.add(egui::Label::new(&f.what).wrap());
                                    }
                                }
                                let mut parts = vec![];
                                if !f.need.is_empty() {
                                    parts.push(format!("{} {}", t("Asked:"), f.need));
                                }
                                if !f.have.is_empty() {
                                    parts.push(if f.verdict == Verdict::Info {
                                        f.have.clone()
                                    } else {
                                        format!("{} {}", t("In the model:"), f.have)
                                    });
                                }
                                if !f.article.is_empty() {
                                    parts.push(f.article.clone());
                                }
                                if !parts.is_empty() {
                                    ui.add(egui::Label::new(egui::RichText::new(parts.join(" · ")).weak()).wrap());
                                }
                            });
                        });
                        ui.separator();
                    }
                });
                ui.add_space(4.0);
                ui.weak(t("The fire equipment is checked against decree 94/2004 Z. z. § 87, § 88 and § 90, the portable fire extinguishers are counted by STN 92 0202:2026, the escape routes against § 63 to § 74 and STN 92 0201-3 (the unprotected routes the plans draw), the fire brigade's access against § 83 to § 86 and the water for fire fighting against decree 699/2004 Z. z. and STN 92 0400; the persons are counted by the occupancy table (STN 92 0241), the fire height from the storeys. Click an element to show it. The fire safety grades are found by the kind of building (STN 92 0201-2, 3.2 to 3.6); a change by STN 73 0834 is sorted into group I to III from the renovation states. A change by STN 73 0802 takes the fire load, the grades, the greatest sizes of the zones, the fire resistance of the structures, the unprotected escape routes and the separation distances from that norm (annex A, tables 9 to 13, chapters 8 and 9)."));
            });
        if let Some(id) = show {
            self.selection.only(id);
            self.frame_selection();
        }
        if settings {
            self.project_open = true;
        }
        if protocol {
            self.masonry_fire_pdf();
        }
        if !open {
            self.memo.forget("fire_check");
        }
        self.fire_check = if open { Some(st) } else { None };
    }
}
