//! An element redrawn by hand in one view ([`creabim_geom::redraw`]): the
//! rows in Properties, and what the menus do.

use super::CreaBimApp;
use creabim_core::{Element, ElementId, ElementKind, Op, Transaction, ViewKind};
use creabim_geom::redraw;
use eframe::egui;

/// What was asked for in Properties or a menu.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Redraw {
    /// Its lines in the view turned into drafting to edit.
    Start,
    /// The drafted lines picked with it stand for it.
    Picked,
    /// Its own lines again, the drawing by hand deleted.
    Back,
    /// The drawing by hand made anew from its lines as they are now.
    Again,
}

impl CreaBimApp {
    /// The view in front when it is a drawing: a plan, a section or an
    /// elevation.
    fn drawing_view(&self) -> Option<ElementId> {
        self.active_view.filter(|v| {
            self.view(*v)
                .is_some_and(|v| matches!(v.kind, ViewKind::Plan { .. } | ViewKind::Section { .. }))
        })
    }

    /// The selected elements that can be redrawn, and the drafted pieces
    /// selected in `view`.
    fn redraw_picked(&self, view: ElementId) -> (Vec<ElementId>, Vec<ElementId>) {
        let model = self.doc.model();
        let mut out = (vec![], vec![]);
        for id in self.selection.all() {
            let Some(e) = model.get(id) else { continue };
            match &e.kind {
                ElementKind::Detail(d) if d.view == view => out.1.push(id),
                _ if redraw::can_redraw(e) => out.0.push(id),
                _ => {}
            }
        }
        out
    }

    /// What the menus offer for the selection: to redraw it, with the
    /// lines picked, or its own lines again.
    pub(super) fn redraw_offers(&self) -> Vec<Redraw> {
        let Some(view) = self.drawing_view() else {
            return vec![];
        };
        let model = self.doc.model();
        let (elements, pieces) = self.redraw_picked(view);
        let redrawn = |id: &ElementId| !redraw::pieces_of(model, view, *id).is_empty();
        let mut out = vec![];
        if elements.len() == 1 && pieces.iter().any(|p| redraw::redraws(model, *p).is_none()) {
            out.push(Redraw::Picked);
        } else if elements.iter().any(|e| !redrawn(e)) {
            out.push(Redraw::Start);
        }
        if elements.iter().any(redrawn)
            || pieces.iter().any(|p| redraw::redraws(model, *p).is_some())
        {
            out.push(Redraw::Back);
        }
        out
    }

    pub(super) fn redraw_selected(&mut self, what: Redraw) {
        let Some(view) = self.drawing_view() else {
            return;
        };
        let model = self.doc.model();
        let (mut elements, pieces) = self.redraw_picked(view);
        // a piece picked stands for its element
        for p in &pieces {
            if let Some(of) = redraw::redraws(model, *p) {
                if !elements.contains(&of) && what != Redraw::Picked {
                    elements.push(of);
                }
            }
        }
        self.redraw(what, view, &elements, &pieces);
    }

    /// Redraw `elements` in `view`, or undo it: one undo step.
    fn redraw(
        &mut self,
        what: Redraw,
        view: ElementId,
        elements: &[ElementId],
        picked: &[ElementId],
    ) {
        let model = self.doc.model();
        let mut tx = Transaction::new(match what {
            Redraw::Back => "Original lines",
            _ => "Redraw in this view",
        });
        let mut why = None;
        // the lines first: with none to draw, what is there stays
        let asked: Vec<ElementId> = elements
            .iter()
            .filter(|id| {
                what == Redraw::Again
                    || what == Redraw::Start && redraw::pieces_of(model, view, **id).is_empty()
            })
            .copied()
            .collect();
        let mut drawn: std::collections::HashMap<_, _> = if asked.is_empty() {
            Default::default()
        } else {
            redraw::pieces_of_all(model, view, &asked)
                .into_iter()
                .collect()
        };
        for id in elements {
            let old = redraw::pieces_of(model, view, *id);
            if what == Redraw::Picked {
                let of = redraw::mark(model, view, *id);
                for e in picked.iter().filter_map(|p| model.get(*p)) {
                    let mut now = e.clone();
                    if let ElementKind::Detail(d) = &mut now.kind {
                        if d.of.is_none() {
                            d.of = Some(of);
                            tx = tx.replace(e.clone(), now);
                        }
                    }
                }
                continue;
            }
            let new = match (what, drawn.remove(id)) {
                (Redraw::Back, _) => vec![],
                (_, Some(Ok(p))) => p,
                (_, Some(Err(e))) => {
                    why = Some(e);
                    continue;
                }
                (_, None) => continue,
            };
            for e in old.iter().filter_map(|p| model.get(*p)) {
                tx.ops.push(Op::Remove(e.clone()));
            }
            for d in new {
                let name = d.kind.label();
                tx = tx.insert(Element::new(name, ElementKind::Detail(d)));
            }
        }
        if tx.ops.is_empty() {
            if let Some(w) = why {
                self.status = crate::i18n::tr(w);
            }
            return;
        }
        let r = self.doc.commit(tx);
        self.report(
            r,
            match what {
                Redraw::Back => "Drawn by its own lines again.",
                _ => "Redrawn in this view: click a line or a fill to change, move or delete it. The model and the other views stay.",
            },
        );
        // what was selected may be gone
        let model = self.doc.model();
        let left: Vec<ElementId> = self
            .selection
            .all()
            .into_iter()
            .filter(|i| model.get(*i).is_some())
            .collect();
        let active = left.first().or(elements.first()).copied();
        self.selection.others = left.into_iter().filter(|i| Some(*i) != active).collect();
        self.selection.active = active;
    }

    /// In Properties: that `e` is redrawn in the view in front, or that a
    /// piece redraws an element, with the way back. `offer` also the
    /// button to redraw it (in *Graphics*).
    pub(super) fn redraw_rows(&mut self, ui: &mut egui::Ui, e: &Element, offer: bool) {
        let model = self.doc.model();
        let name = |id: ElementId| {
            model
                .get(id)
                .map_or_else(|| crate::i18n::tr("deleted"), |e| e.name.clone())
        };
        let piece = redraw::redraws(model, e.id);
        let view = match &e.kind {
            ElementKind::Detail(d) => Some(d.view),
            _ => self.drawing_view(),
        };
        let host = piece.unwrap_or(e.id);
        if piece.is_none() && !redraw::can_redraw(e) {
            return;
        }
        let elsewhere: Vec<String> = creabim_core::detail::redrawn_views(model, host)
            .into_keys()
            .filter(|v| Some(*v) != view)
            .map(name)
            .collect();
        let mut asked = None;
        let mut show = false;
        if let Some(view) = view {
            let redrawn = piece.is_some() || !redraw::pieces_of(model, view, host).is_empty();
            if redrawn {
                match piece {
                    Some(of) => crate::props::note(
                        ui,
                        crate::i18n::t("Redraws {} in this view alone.").replace("{}", &name(of)),
                    ),
                    None => {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            crate::i18n::t(
                                "Redrawn by hand in this view: the drawing does not follow the model.",
                            ),
                        );
                    }
                }
                let old = *self.memo.get("redraw.outdated", model, (view, host), || {
                    redraw::is_outdated(model, view, host)
                });
                if old {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        crate::i18n::t(
                            "The element has changed since: check the drawing or redraw it anew.",
                        ),
                    );
                    if crate::props::action(
                        ui,
                        "Drawing",
                        "Redraw anew",
                        "The drawing by hand is replaced by the element's lines as they are now, to edit again.",
                        true,
                    )
                    .clicked()
                    {
                        asked = Some(Redraw::Again);
                    }
                }
                if crate::props::action(
                    ui,
                    if old { "" } else { "Drawing" },
                    "Original lines",
                    "Deletes the drawing by hand; the element is drawn by its own lines again.",
                    true,
                )
                .clicked()
                {
                    asked = Some(Redraw::Back);
                }
                if piece.is_some()
                    && crate::props::action(
                        ui,
                        "",
                        "Select the element",
                        "The element these lines are drawn for, with its own properties",
                        true,
                    )
                    .clicked()
                {
                    show = true;
                }
            } else if offer {
                let offers = self.redraw_offers();
                if offers.contains(&Redraw::Picked) {
                    if crate::props::action(
                        ui,
                        "Drawing",
                        "Use the picked lines",
                        "The drafted lines and fills selected with it are drawn instead of its own lines, in this view alone.",
                        true,
                    )
                    .clicked()
                    {
                        asked = Some(Redraw::Picked);
                    }
                } else if crate::props::action(
                    ui,
                    "Drawing",
                    "Redraw by hand",
                    "Its lines and fills in this view become drafted ones: change, move or delete them and draw more. The model, the schedules and the other views stay as they are.",
                    true,
                )
                .clicked()
                {
                    asked = Some(Redraw::Start);
                }
            }
        }
        if offer && !elsewhere.is_empty() {
            crate::props::note(
                ui,
                format!(
                    "{} {}",
                    crate::i18n::t("Redrawn by hand in:"),
                    elsewhere.join(", ")
                ),
            );
        }
        if show {
            self.selection.only(host);
        }
        match (asked, view) {
            (Some(Redraw::Picked), _) => self.redraw_selected(Redraw::Picked),
            (Some(what), Some(view)) => self.redraw(what, view, &[host], &[]),
            _ => {}
        }
    }

    /// The element's own lines again in every view it is redrawn in.
    pub(super) fn redraw_back_everywhere(&mut self, id: ElementId) {
        let model = self.doc.model();
        let mut tx = Transaction::new("Original lines");
        for p in creabim_core::detail::redrawn_views(model, id)
            .into_values()
            .flatten()
        {
            if let Some(e) = model.get(p) {
                tx.ops.push(Op::Remove(e.clone()));
            }
        }
        let r = self.doc.commit(tx);
        self.report(r, "Drawn by its own lines again.");
    }
}
