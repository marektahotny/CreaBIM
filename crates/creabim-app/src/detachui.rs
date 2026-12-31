//! Detaching elements from what shapes them, and following it again
//! ([`creabim_core::detach`]): the rows in Properties, and the model
//! check's list of what is edited by hand.

use super::CreaBimApp;
use crate::sheet::{self, Col};
use creabim_core::detach::{self, Bond};
use creabim_core::{Element, ElementId, ElementKind, Model};
use eframe::egui::{self, Vec2};

/// What the element at the other end of a bond is called.
fn followed(model: &Model, id: ElementId) -> String {
    model
        .get(id)
        .map_or_else(|| crate::i18n::tr("deleted"), |e| e.name.clone())
}

/// What an element follows, said in Properties.
fn follows_text(b: Bond) -> &'static str {
    match b {
        Bond::Stair => "Follows the stair {}: its path is the stair's side.",
        Bond::Wall => "Follows the wall {}: its path runs along the wall.",
        Bond::Member => "Follows {}: it is insulation or render round it.",
        Bond::Members => "Its members are laid out under the roof, between its supports.",
        Bond::Run => "Its fittings follow how the pipes run.",
        Bond::Overhang => "Follows the overhang of the roof {} and its trusses.",
        Bond::Facade => "Turns from the gutter {} to the facade and runs straight down it.",
        Bond::Dormer => "Its walls and roof follow the main roof {} and the sizes below.",
    }
}

/// A button asked to detach these elements, or to follow again.
type Asked = Option<(bool, Vec<ElementId>)>;

impl CreaBimApp {
    /// The bond of element `id` in Properties: what it follows with
    /// *Detach*, or that it is detached with *Follow again*.
    pub(super) fn bond_rows(&mut self, ui: &mut egui::Ui, e: &Element) {
        let model = self.doc.model();
        let mut asked: Asked = None;
        // a dormer's wall or roof: the whole dormer, its parts are one
        // shape
        let owner = creabim_core::dormer::owner_of(model, e.id);
        let on = owner.and_then(|o| model.get(o)).unwrap_or(e);
        if let Some((b, of)) = detach::bond(on) {
            if owner.is_none() {
                crate::props::note(
                    ui,
                    crate::i18n::t(follows_text(b)).replace("{}", &followed(model, of)),
                );
            }
            if detach_button(ui, if owner.is_some() { "Dormer" } else { "Link" }) {
                asked = Some((false, vec![on.id]));
            }
        } else if let Some((b, of)) = detach::detached(on) {
            let said = match b {
                Bond::Facade => {
                    "Goes its own way from the gutter {}: drag its points or set its offsets below."
                }
                Bond::Run => "Fittings at its ends were chosen by hand.",
                Bond::Members => "Its members were set by hand and no longer follow the roof.",
                _ => "Detached: edited by hand. It no longer follows {}.",
            };
            ui.colored_label(
                ui.visuals().warn_fg_color,
                crate::i18n::t(said).replace("{}", &followed(model, of)),
            );
            if rejoin_button(ui, if owner.is_some() { "Dormer" } else { "Link" }) {
                asked = Some((true, vec![on.id]));
            }
        }
        // the boards round a column or beam, all at once
        let wrapped = match &e.kind {
            ElementKind::Column(c) => c.piece.is_none(),
            ElementKind::Beam(b) => b.piece.is_none(),
            _ => false,
        };
        if wrapped {
            let kept = detach::boards(model, e.id, false);
            let own = detach::boards(model, e.id, true);
            if !kept.is_empty() && detach_button(ui, "Insulation") {
                asked = Some((false, kept));
            }
            if !own.is_empty() {
                crate::props::note(
                    ui,
                    crate::i18n::t("Detached boards round it, edited by hand: {}.")
                        .replace("{}", &own.len().to_string()),
                );
                if rejoin_button(ui, "Insulation") {
                    asked = Some((true, own));
                }
            }
        }
        if let Some((back, ids)) = asked {
            self.bond_change(back, &ids);
        }
    }

    /// Detach `ids`, or have them follow again (`back`): one undo step.
    fn bond_change(&mut self, back: bool, ids: &[ElementId]) {
        let model = self.doc.model();
        // one with a shape drawn by hand: from its sizes again
        let drawn = [ids[0]]
            .iter()
            .filter(|_| back && ids.len() == 1)
            .filter_map(|id| model.get(*id))
            .find(|e| creabim_core::checks::own_shape(e).is_some());
        if let Some(e) = drawn {
            let tx = creabim_core::Transaction::new("Shape from its sizes")
                .replace(e.clone(), creabim_core::checks::without_own_shape(e));
            let r = self.doc.commit(tx);
            self.report(r, "Its shape follows from its sizes again.");
            return;
        }
        let tx = if back {
            detach::rejoin(model, ids)
        } else {
            detach::detach(model, ids)
        };
        match tx {
            Ok(tx) => {
                let r = self.doc.commit(tx);
                self.report(
                    r,
                    if back {
                        "It follows its element again."
                    } else {
                        "Detached: it stays where it is and is edited by hand."
                    },
                );
            }
            Err(why) => self.status = crate::i18n::tr(&why),
        }
    }

    /// The model check's list of elements edited by hand, while open.
    pub(super) fn detached_window(&mut self, ctx: &egui::Context) {
        if !self.detached_list {
            return;
        }
        let t = crate::i18n::tr;
        let mut open = true;
        let mut show: Option<ElementId> = None;
        let mut again: Option<ElementId> = None;
        let mut back: Option<ElementId> = None;
        let mut lines: Option<ElementId> = None;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        let model = self.doc.model();
        let found = self.memo.get("detached", model, (), || {
            creabim_core::checks::hand_edited(model)
        });
        // redrawn in a view and changed since
        let outdated = self.memo.get("detached.redrawn", model, (), || {
            creabim_geom::redraw::outdated(model)
        });
        super::shell::window(t("Elements edited by hand"))
            .id(egui::Id::new("check.detached"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(430.0, 200.0))
            .default_size(crate::app::shell::at_least(Vec2::new(860.0, 360.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                if found.is_empty() {
                    ui.weak(t(
                        "Every element follows what it was made from: none is detached or a free form.",
                    ));
                    return;
                }
                let cols = [
                    Col::text("Element"),
                    Col::text("Level"),
                    Col::text("Edited how"),
                    Col::text("Missing for calculations"),
                    Col::text("Link"),
                ];
                egui::ScrollArea::vertical().show(ui, |ui| {
                    sheet::show(
                        ui,
                        "check.detached.rows",
                        &cols,
                        found.len(),
                        |row, n| {
                            let h = &found[n];
                            let e = model.get(h.id);
                            row.cell(|ui| {
                                let name = e.map_or("?", |e| e.name.as_str());
                                if ui.link(name).clicked() {
                                    show = Some(h.id);
                                }
                            });
                            let level = e
                                .and_then(|e| creabim_core::levels::level_of(&e.kind))
                                .and_then(|l| model.get(l))
                                .map_or(String::new(), |l| crate::i18n::tr(&l.name));
                            row.text(level);
                            let shaped = e
                                .filter(|_| h.from == Some(h.id))
                                .and_then(creabim_core::checks::own_shape);
                            row.text(match h.from {
                                _ if !h.views.is_empty() => {
                                    let views: Vec<String> = h
                                        .views
                                        .iter()
                                        .map(|v| {
                                            let name = followed(model, *v);
                                            match outdated.contains(&(h.id, *v)) {
                                                true => format!(
                                                    "{name} ({})",
                                                    t("the element has changed since")
                                                ),
                                                false => name,
                                            }
                                        })
                                        .collect();
                                    format!("{} {}", t("Redrawn by hand in:"), views.join(", "))
                                }
                                _ if shaped.is_some() => t(shaped.unwrap_or_default()),
                                _ if e.is_some_and(|e| {
                                    creabim_core::downroute::downpipe(e).is_some()
                                }) =>
                                {
                                    t("Own way down")
                                }
                                Some(from) if from == h.id => t(if e.is_some_and(creabim_core::truss::is_truss) {
                                    "Truss members set by hand"
                                } else {"Fittings chosen by hand"
                                }),
                                Some(from) => {
                                    crate::i18n::t("Detached from {}").replace("{}", &followed(model, from))
                                }
                                None => t("Free form"),
                            });
                            row.text(super::freeui::lacks(&h.missing));
                            row.cell(|ui| match h.from {
                                _ if !h.views.is_empty() => {
                                    if ui.small_button(t("Original lines")).clicked() {
                                        lines = Some(h.id);
                                    }
                                }
                                Some(_) => {
                                    if ui.small_button(t("Follow again")).clicked() {
                                        again = Some(h.id);
                                    }
                                }
                                None => {
                                    if ui.small_button(t("Original shape")).clicked() {
                                        back = Some(h.id);
                                    }
                                }
                            });
                        },
                        None,
                    );
                    ui.add_space(4.0);
                    ui.weak(t(
                        "These elements stay as they were set by hand when the element they were made from changes. Click a name to show it.",
                    ));
                });
            });
        if let Some(id) = show {
            self.selection.only(id);
            self.frame_selection();
        }
        if let Some(id) = again {
            self.bond_change(true, &[id]);
        }
        if let Some(id) = back {
            self.free_back(&[id]);
        }
        if let Some(id) = lines {
            self.redraw_back_everywhere(id);
        }
        if !open {
            self.memo.forget("detached");
            self.memo.forget("detached.redrawn");
        }
        self.detached_list = open;
    }
}

fn detach_button(ui: &mut egui::Ui, label: &str) -> bool {
    crate::props::action(
        ui,
        label,
        "Detach element",
        "It stays exactly where it is, with the same sizes, and is then edited by its grips and here like any other element. A change of what it was made from no longer changes it.",
        true,
    )
    .clicked()
}

fn rejoin_button(ui: &mut egui::Ui, label: &str) -> bool {
    crate::props::action(
        ui,
        label,
        "Follow again",
        "Shaped again by what it was made from: changes made by hand to its position and size are lost (Ctrl+Z brings them back)",
        true,
    )
    .clicked()
}
