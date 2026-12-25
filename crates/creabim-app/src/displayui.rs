//! How an element is drawn, by state and by drawing, in its Properties
//! (George 2026-12-21, "vlastné zobrazenie"): for the element, its type or
//! its category, in this view, in every drawing of the kind or everywhere;
//! and which setting decided what the view in front shows.

use super::stylesui::{colour_pick, pattern_combo, weight_combo};
use super::*;
use creabim_core::display::{
    self, Decided, Display, LineState, LookFrom, Scope, StateFill, StateLook, Whose,
};
use creabim_core::drawingkinds::{self, DrawingKind};
use creabim_core::styles::{Rgb, Target};
use creabim_core::visibility::Category;

/// Whom the settings are for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum For {
    #[default]
    Element,
    Type,
    Category,
}

/// Where they hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Place {
    #[default]
    View,
    Drawing,
    Everywhere,
}

fn tr(s: &str) -> String {
    crate::i18n::tr(s)
}

/// A choice in the field column as a drop-down: its names are too long to
/// stand side by side without being cut.
fn pick<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut T,
    options: &[(T, &str, &str)],
) -> bool {
    let mut changed = false;
    crate::props::row(ui, label, |ui| {
        let now = options.iter().find(|o| o.0 == *value).map_or("", |o| o.1);
        egui::ComboBox::from_id_salt(("display.pick", label))
            .icon(crate::props::combo_icon)
            .selected_text(tr(now))
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for (v, text, tip) in options {
                    changed |= ui
                        .selectable_value(value, *v, tr(text))
                        .on_hover_text(tr(tip))
                        .changed();
                }
            });
    });
    changed
}

/// Whether a target shows, as its three choices have it.
fn shown_choice(ui: &mut egui::Ui, shown: &mut Option<bool>) -> bool {
    pick(
        ui,
        "Show",
        shown,
        &[
            (
                None,
                "Automatic",
                "As the wider settings and the drawing have it",
            ),
            (Some(true), "Show", "Shows even when its category is off"),
            (Some(false), "Hide", "Not drawn"),
        ],
    )
}

/// The fields of one state. True when one changed.
fn state_fields(ui: &mut egui::Ui, s: LineState, l: &mut StateLook) -> bool {
    let mut changed = pick(
        ui,
        "Draw",
        &mut l.draw,
        &[
            (
                None,
                "As drawn",
                "As the wider settings and the drawing have it",
            ),
            (
                Some(true),
                "Yes",
                "Drawn though a wider setting leaves it out",
            ),
            (
                Some(false),
                "No",
                "Its lines and fill in this state are not drawn",
            ),
        ],
    );
    if l.hidden() {
        return changed;
    }
    crate::props::row(ui, "Weight", |ui| {
        ui.spacing_mut().combo_width = ui.available_width();
        changed |= weight_combo(ui, ("display.weight", s), &mut l.weight);
    });
    crate::props::row(ui, "Line", |ui| {
        ui.spacing_mut().combo_width = ui.available_width();
        changed |= pattern_combo(ui, ("display.pattern", s), &mut l.pattern);
    });
    crate::props::row(ui, "Colour", |ui| {
        changed |= colour_pick(ui, &mut l.colour, false, "A line colour of its own");
    });
    if s.fills() {
        let mut kind = l.fill.map(|f| matches!(f, StateFill::Colour(_)));
        if pick(
            ui,
            "Fill",
            &mut kind,
            &[
                (
                    None,
                    "As drawn",
                    "As the wider settings and the drawing have it",
                ),
                (Some(false), "No fill", "Neither colour nor hatch"),
                (
                    Some(true),
                    "Colour",
                    "A colour of its own, under the hatch where it is cut",
                ),
            ],
        ) {
            l.fill = kind.map(|c| match c {
                true => StateFill::Colour(Rgb([0.85; 3])),
                false => StateFill::None,
            });
            changed = true;
        }
        if let Some(StateFill::Colour(c)) = &mut l.fill {
            crate::props::row(ui, "", |ui| {
                let mut own = Some(*c);
                if colour_pick(
                    ui,
                    &mut own,
                    true,
                    "A colour of its own, under the hatch where it is cut",
                ) {
                    changed = true;
                }
                if let Some(x) = own {
                    *c = x;
                }
            });
        }
    }
    changed
}

/// Where a setting holds, in words.
fn scope_words(s: Scope) -> String {
    match s {
        Scope::View => tr("this view"),
        Scope::Drawing(k) => format!("{} {}", tr("every drawing of the kind"), tr(k.label())),
        Scope::Everywhere => tr("everywhere"),
    }
}

fn whose_words(model: &creabim_core::Model, w: Whose) -> String {
    match w {
        Whose::Element => tr("set on the element"),
        Whose::Type(t) => format!(
            "{} {}",
            tr("set on the type"),
            model.get(t).map_or("", |e| e.name.as_str())
        ),
    }
}

/// "Hidden: table of drawing kinds, Site plan": whether an element shows
/// and which setting decided it.
pub(super) fn decided_words(
    model: &creabim_core::Model,
    v: &creabim_core::View,
    shown: bool,
    by: &Decided,
) -> String {
    let name = |id: ElementId| model.get(id).map_or("", |e| e.name.as_str()).to_string();
    let why = match by {
        Decided::HiddenInView => tr("hidden by hand in this view"),
        Decided::Own(w, s) => format!("{}, {}", whose_words(model, *w), scope_words(*s)),
        Decided::View(c) => format!("{}, {}", tr("the view's settings"), tr(c.label())),
        Decided::Template(t, c) => {
            format!("{} {t}, {}", tr("view template"), tr(c.label()))
        }
        Decided::Table(k, _) => {
            format!("{}, {}", tr("table of drawing kinds"), tr(k.label()))
        }
        Decided::GridGroup(g) => format!("{} {}", tr("grid group hidden in this view:"), name(*g)),
        Decided::Host(h) => format!("{} {}", tr("it goes with"), name(*h)),
        Decided::Profession => tr("it belongs to another profession's drawings"),
        Decided::General => match DrawingKind::of(model, v) {
            Some(k) => format!("{}, {}", tr("the drawing's own rules"), tr(k.label())),
            None => tr("the drawing's own rules"),
        },
    };
    format!("{}: {why}", tr(if shown { "Shown" } else { "Hidden" }))
}

/// Whom and where the setting is that decides about `e` in `v`; none when
/// nothing of the kind is set.
fn deciding(
    model: &creabim_core::Model,
    v: &creabim_core::View,
    e: &creabim_core::Element,
) -> Option<(For, Place)> {
    let place = |s: Scope| match s {
        Scope::View => Place::View,
        Scope::Drawing(_) => Place::Drawing,
        Scope::Everywhere => Place::Everywhere,
    };
    let of = |w: Whose| match w {
        Whose::Element => For::Element,
        Whose::Type(_) => For::Type,
    };
    match display::decided(model, v, e).1 {
        Decided::HiddenInView => return Some((For::Element, Place::View)),
        Decided::Own(w, s) => return Some((of(w), place(s))),
        _ => {}
    }
    match *display::look_from(model, v, e).first()? {
        LookFrom::Own(w, s) => Some((of(w), place(s))),
        LookFrom::Category(_, s) => Some((For::Category, place(s))),
    }
}

impl CreaBimApp {
    /// The *Own display* section of the selected element.
    pub(super) fn own_display_section(&mut self, ui: &mut egui::Ui, id: ElementId) {
        let model = self.doc.model();
        let Some(e) = model.get(id) else { return };
        let kinds = creabim_core::visibility::cutters(model);
        let Some(cat) = Category::of(e, &kinds) else {
            return;
        };
        let view = self.active_view.filter(|v| {
            *v != id
                && matches!(model.get(*v).map(|e| &e.kind), Some(ElementKind::View(x))
                    if !matches!(x.kind, ViewKind::Schedule { .. }))
        });
        if !self.prop_header(
            ui,
            "element.display",
            "Own display",
            true,
            Some("graphic-styles#own-display"),
        ) {
            return;
        }
        let model = self.doc.model();
        let e = model.get(id).cloned().expect("looked up above");
        let v = view.and_then(|v| self.view(v)).cloned();
        let kind = match &v {
            Some(v) => DrawingKind::of(model, v),
            None => Some(DrawingKind::ThreeD),
        };
        // what the view in front does with it now, and by whose word
        if let (Some(vid), Some(v)) = (view, &v) {
            let (shown, by) = display::decided(model, v, &e);
            let mut lines = vec![decided_words(model, v, shown, &by)];
            let from = display::look_from(model, v, &e);
            if shown {
                let drawn = self.drawings.get(&vid).is_none_or(|(_, d)| {
                    d.items.iter().any(|it| {
                        it.id() == id && !matches!(it, creabim_geom::plan::PlanItem::Tint { .. })
                    })
                });
                // (redrawn by hand, its lines are the drawing's)
                let redrawn = !creabim_geom::redraw::pieces_of(model, vid, id).is_empty();
                if !drawn && !redrawn && creabim_core::transform::pivot(model, id).is_some() {
                    lines.push(tr(
                        "Not in this drawing all the same: out of its range, or behind something else.",
                    ));
                }
            }
            if let Some(f) = from.first() {
                let who = match f {
                    LookFrom::Own(w, s) => {
                        format!("{}, {}", whose_words(model, *w), scope_words(*s))
                    }
                    LookFrom::Category(c, s) => format!(
                        "{} {}, {}",
                        tr("set on the category"),
                        tr(c.label()),
                        scope_words(*s)
                    ),
                };
                lines.push(format!("{}: {who}", tr("Lines and fills")));
            }
            for l in lines {
                crate::props::note(ui, l);
            }
        }
        let typed = creabim_core::types::type_of(model, &e).map(|t| t.0.id);
        // whom and where: kept for the session
        let key = egui::Id::new("props.display.at");
        let (mut who, mut place) = ui
            .ctx()
            .data(|d| d.get_temp::<(For, Place)>(key))
            .unwrap_or_default();
        // an element just picked: at the setting that decides about it
        let last = egui::Id::new("props.display.of");
        let now = (id, self.active_view);
        if ui.ctx().data(|d| d.get_temp(last)) != Some(now) {
            ui.ctx().data_mut(|d| d.insert_temp(last, now));
            if let Some(at) = v.as_ref().and_then(|v| deciding(model, v, &e)) {
                (who, place) = at;
                ui.ctx().data_mut(|d| d.insert_temp(key, at));
            }
        }
        if typed.is_none() && who == For::Type {
            who = For::Element;
        }
        if view.is_none() && place == Place::View {
            place = Place::Drawing;
        }
        if kind.is_none() && place == Place::Drawing {
            place = Place::Everywhere;
        }
        let was = (who, place);
        let category = format!(
            "{}: {}",
            tr("Every element of the category"),
            tr(cat.label())
        );
        let mut whom = vec![(For::Element, "Element", "This element alone")];
        if typed.is_some() {
            whom.push((For::Type, "Type", "Every element of its type"));
        }
        whom.push((For::Category, "Category", category.as_str()));
        pick(ui, "Set for", &mut who, &whom);
        let every =
            kind.map(|k| format!("{}: {}", tr("Every drawing of this kind"), tr(k.label())));
        let mut places = vec![];
        if view.is_some() {
            places.push((Place::View, "This view", "In this view alone"));
        }
        if let Some(t) = &every {
            places.push((Place::Drawing, "Drawing kind", t.as_str()));
        }
        places.push((Place::Everywhere, "Everywhere", "In every drawing"));
        pick(ui, "Where", &mut place, &places);
        if was != (who, place) {
            ui.ctx().data_mut(|d| d.insert_temp(key, (who, place)));
        }
        if let (Place::Drawing, Some(k)) = (place, kind) {
            crate::props::note(
                ui,
                format!("{}: {}", tr("Every drawing of this kind"), tr(k.label())),
            );
        }
        let drawing = match place {
            Place::Drawing => kind,
            _ => None,
        };
        let target = match (who, typed) {
            (For::Type, Some(t)) => Some(t),
            (For::Category, _) => None,
            _ => Some(id),
        };

        // the setting as it stands
        let (pack_id, mut pack) = self.edited_pack();
        let mut look = match (target, place, &v) {
            (Some(t), Place::View, Some(v)) => {
                let mut l = display::view_rule(v, Target::Element(t))
                    .cloned()
                    .unwrap_or_default();
                if v.hidden.elements.contains(&t) {
                    l.shown = Some(false);
                }
                l
            }
            (Some(t), ..) => self
                .doc
                .model()
                .get(t)
                .and_then(|x| display::rule(&x.display, drawing))
                .cloned()
                .unwrap_or_default(),
            (None, Place::View, Some(v)) => {
                let mut l = display::view_rule(v, Target::Category(cat))
                    .cloned()
                    .unwrap_or_default();
                l.shown = if v.hidden.hides_category(cat) {
                    Some(false)
                } else {
                    v.hidden.shown.contains(&cat).then_some(true)
                };
                l
            }
            (None, ..) => {
                let mut l = display::category_rule(&pack, cat, drawing)
                    .cloned()
                    .unwrap_or_default();
                l.shown = table_choice(&pack.drawings, cat, drawing);
                l
            }
        };
        let before = look.clone();
        shown_choice(ui, &mut look.shown);
        if look.shown != Some(false) {
            for s in LineState::ALL {
                // open where something is set, so it is not overlooked
                let set = !before.state(s).is_default();
                if crate::props::subsection(ui, &format!("display.{s:?}"), s.label(), set) {
                    ui.push_id(("display", s), |ui| {
                        state_fields(ui, s, look.state_mut(s));
                    });
                }
            }
        }
        if crate::props::action(
            ui,
            "",
            "Back to automatic",
            "Drop what is set here for this target",
            before != Display::default(),
        )
        .clicked()
        {
            look = Display::default();
        }
        if look == before {
            return;
        }

        const LABEL: &str = "Own display";
        match (target, place, view) {
            (Some(t), Place::View, Some(vid)) => {
                // every selected element at once, as the other fields do
                let all = if who == For::Element {
                    self.display_targets(id)
                } else {
                    vec![t]
                };
                let r = self.doc.edit_merged(vid, LABEL, |e| {
                    if let ElementKind::View(v) = &mut e.kind {
                        for t in all {
                            // hiding is the view's own Hide in view
                            let mut l = look.clone();
                            v.hidden.set_element(t, l.shown == Some(false));
                            if l.shown == Some(false) {
                                l.shown = None;
                            }
                            display::set_view_rule(v, Target::Element(t), l);
                        }
                    }
                });
                self.report(r, "Own display changed.");
            }
            (Some(t), ..) => {
                let all = if who == For::Element {
                    self.display_targets(id)
                } else {
                    vec![t]
                };
                let r = if let [one] = all[..] {
                    self.doc.edit_merged(one, LABEL, |e| {
                        display::set_rule(&mut e.display, drawing, look.clone())
                    })
                } else {
                    let model = self.doc.model();
                    let mut tx = Transaction::new(LABEL);
                    for e in all.iter().filter_map(|i| model.get(*i)) {
                        let mut now = e.clone();
                        display::set_rule(&mut now.display, drawing, look.clone());
                        if now != *e {
                            tx = tx.replace(e.clone(), now);
                        }
                    }
                    self.doc.commit(tx).map(|_| ())
                };
                self.report(r, "Own display changed.");
            }
            (None, Place::View, Some(vid)) => {
                let shown_changed = look.shown != before.shown;
                let r = self.doc.edit_merged(vid, LABEL, |e| {
                    if let ElementKind::View(v) = &mut e.kind {
                        if shown_changed {
                            match look.shown {
                                Some(false) => v.hidden.set_category(cat, true),
                                Some(true) => v.hidden.show_category(cat),
                                None => {
                                    v.hidden.categories.retain(|c| *c != cat);
                                    v.hidden.shown.retain(|c| *c != cat);
                                }
                            }
                        }
                        let mut l = look.clone();
                        l.shown = None;
                        display::set_view_rule(v, Target::Category(cat), l);
                    }
                });
                self.report(r, "Own display changed.");
            }
            (None, ..) => {
                if look.shown != before.shown {
                    set_table(&mut pack.drawings, cat, drawing, look.shown);
                }
                display::set_category_rule(&mut pack, cat, drawing, look);
                self.commit_pack(pack_id, pack, LABEL);
            }
        }
    }

    /// The elements a change to `id`'s own display is for: the selected
    /// ones with it.
    fn display_targets(&self, id: ElementId) -> Vec<ElementId> {
        let all = self.selection.all();
        if !all.contains(&id) {
            return vec![id];
        }
        let model = self.doc.model();
        let kinds = creabim_core::visibility::cutters(model);
        all.iter()
            .copied()
            .filter(|i| {
                model
                    .get(*i)
                    .is_some_and(|e| Category::of(e, &kinds).is_some())
            })
            .collect()
    }
}

/// Which drawings a category's *Show* is for: one kind, or all.
fn table_kinds(drawing: Option<DrawingKind>) -> Vec<DrawingKind> {
    drawing.map_or_else(|| DrawingKind::ALL.to_vec(), |k| vec![k])
}

/// A category's *Show* as the table of drawing kinds has it: automatic
/// where the table is as it comes, or says one thing here and another
/// there.
fn table_choice(
    rules: &[drawingkinds::DrawingRule],
    c: Category,
    drawing: Option<DrawingKind>,
) -> Option<bool> {
    let kinds = table_kinds(drawing);
    if kinds
        .iter()
        .all(|k| drawingkinds::shown(rules, *k, c) == k.shows(c))
    {
        return None;
    }
    let first = drawingkinds::shown(rules, kinds[0], c);
    kinds
        .iter()
        .all(|k| drawingkinds::shown(rules, *k, c) == first)
        .then_some(first)
}

fn set_table(
    rules: &mut Vec<drawingkinds::DrawingRule>,
    c: Category,
    drawing: Option<DrawingKind>,
    shown: Option<bool>,
) {
    for k in table_kinds(drawing) {
        drawingkinds::set(rules, k, c, shown.unwrap_or_else(|| k.shows(c)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_categorys_choice_is_the_tables_cells() {
        let mut r = vec![];
        let site = Some(DrawingKind::Site);
        assert_eq!(table_choice(&r, Category::Gutters, site), None);
        set_table(&mut r, Category::Gutters, site, Some(true));
        assert_eq!(table_choice(&r, Category::Gutters, site), Some(true));
        // one cell is not every drawing
        assert_eq!(table_choice(&r, Category::Gutters, None), None);
        set_table(&mut r, Category::Gutters, None, Some(false));
        assert_eq!(table_choice(&r, Category::Gutters, None), Some(false));
        set_table(&mut r, Category::Gutters, None, None);
        assert!(r.is_empty());
    }

    #[test]
    fn the_reason_names_the_table_and_the_drawing() {
        let m = creabim_core::sample::sample_house();
        let v = creabim_core::View::plan(m.levels().next().unwrap().0.id);
        let by = Decided::Table(DrawingKind::Site, Category::Gutters);
        assert_eq!(
            decided_words(&m, &v, false, &by),
            format!(
                "{}: {}, {}",
                tr("Hidden"),
                tr("table of drawing kinds"),
                tr("Site plan")
            )
        );
    }
}
