//! How an element is drawn when its drawing's own rules do not suit it
//! (George 2026-12-21, "vlastné zobrazenie prvku"): for each state it can
//! be drawn in (cut, seen under the cut, covered, over the cut) the line's
//! weight, type and colour and the fill, or not drawn at all; and whether
//! it shows though its category does not.
//!
//! It is set for one element, for every element of a type or for a whole
//! category, and holds in one view, in every drawing of a kind
//! ([`DrawingKind`]) or everywhere. Everything not set stays as the
//! drawing has it, so a project that sets nothing draws as it always did.
//! What decides, the first that is set: the element, its type, the view,
//! its template, the table of drawing kinds, the drawing's own rules; and
//! of one target's settings the narrower.

use crate::drawingkinds::DrawingKind;
use crate::styles::{LinePattern, Rgb, StylePack, Target, Weight};
use crate::visibility::{Category, Kinds, ViewHidden};
use crate::{Element, ElementId, ElementKind, Model, View};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Where a line of an element stands to the cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineState {
    /// What the cut passes through.
    Cut,
    /// Under the cut (behind it, in a section) and seen.
    Visible,
    /// Under the cut and covered by something else.
    Covered,
    /// Over the cut.
    Above,
}

impl LineState {
    pub const ALL: [LineState; 4] = [
        LineState::Cut,
        LineState::Visible,
        LineState::Covered,
        LineState::Above,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LineState::Cut => "state\u{4}Cut",
            LineState::Visible => "Seen under the cut",
            LineState::Covered => "Covered under the cut",
            LineState::Above => "Over the cut",
        }
    }

    /// Can what is drawn in it be filled? Dashed outlines are not.
    pub fn fills(self) -> bool {
        matches!(self, LineState::Cut | LineState::Visible)
    }
}

/// The fill chosen for a state.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum StateFill {
    /// Neither colour nor hatch.
    None,
    /// This colour, under the hatch of what is cut.
    Colour(Rgb),
}

/// How one state is drawn; what is not set stays as the drawing has it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StateLook {
    /// `false` not drawn; `true` drawn though a wider setting leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draw: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<Weight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<LinePattern>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Rgb>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<StateFill>,
}

impl StateLook {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Lay `wider` under it: what it does not set comes from there.
    pub fn under(&mut self, wider: &StateLook) {
        self.draw = self.draw.or(wider.draw);
        self.weight = self.weight.or(wider.weight);
        if self.pattern.is_none() {
            self.pattern = wider.pattern.clone();
        }
        self.colour = self.colour.or(wider.colour);
        self.fill = self.fill.or(wider.fill);
    }

    /// Is it left out?
    pub fn hidden(&self) -> bool {
        self.draw == Some(false)
    }
}

/// One setting of how something is drawn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Display {
    /// Shown whatever its category, or hidden; none as its category is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<bool>,
    #[serde(default, skip_serializing_if = "StateLook::is_default")]
    pub cut: StateLook,
    #[serde(default, skip_serializing_if = "StateLook::is_default")]
    pub visible: StateLook,
    #[serde(default, skip_serializing_if = "StateLook::is_default")]
    pub covered: StateLook,
    #[serde(default, skip_serializing_if = "StateLook::is_default")]
    pub above: StateLook,
}

impl Display {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn state(&self, s: LineState) -> &StateLook {
        match s {
            LineState::Cut => &self.cut,
            LineState::Visible => &self.visible,
            LineState::Covered => &self.covered,
            LineState::Above => &self.above,
        }
    }

    pub fn state_mut(&mut self, s: LineState) -> &mut StateLook {
        match s {
            LineState::Cut => &mut self.cut,
            LineState::Visible => &mut self.visible,
            LineState::Covered => &mut self.covered,
            LineState::Above => &mut self.above,
        }
    }

    /// Does it change how any state looks?
    pub fn styles(&self) -> bool {
        LineState::ALL.iter().any(|s| !self.state(*s).is_default())
    }

    /// Lay the lines and fills of `wider` under its own.
    fn under(&mut self, wider: &Display) {
        for s in LineState::ALL {
            self.state_mut(s).under(wider.state(s));
        }
    }
}

/// A setting kept on an element, or on a type for all of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DisplayRule {
    /// The drawings it holds in; none is everywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<DrawingKind>,
    pub look: Display,
}

/// A category's setting, kept in the project's style pack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CategoryDisplay {
    pub category: Category,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<DrawingKind>,
    pub look: Display,
}

/// A setting for one view, kept on the view so a copy of it draws alike.
/// A type's is by the type's element.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewDisplay {
    pub target: Target,
    pub look: Display,
}

/// Where a setting holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    View,
    Drawing(DrawingKind),
    Everywhere,
}

/// The setting of an element or type for `drawing` (none everywhere).
pub fn rule(rules: &[DisplayRule], drawing: Option<DrawingKind>) -> Option<&Display> {
    rules.iter().find(|r| r.drawing == drawing).map(|r| &r.look)
}

/// Set it; one that changes nothing is not kept.
pub fn set_rule(rules: &mut Vec<DisplayRule>, drawing: Option<DrawingKind>, look: Display) {
    rules.retain(|r| r.drawing != drawing);
    if !look.is_default() {
        rules.push(DisplayRule { drawing, look });
    }
}

/// A category's own setting in the pack for `drawing`.
pub fn category_rule(
    pack: &StylePack,
    c: Category,
    drawing: Option<DrawingKind>,
) -> Option<&Display> {
    pack.display
        .iter()
        .find(|r| r.category == c && r.drawing == drawing)
        .map(|r| &r.look)
}

/// Set it. Whether a category shows is for the table of drawing kinds to
/// say, so only its lines and fills are kept here.
pub fn set_category_rule(
    pack: &mut StylePack,
    category: Category,
    drawing: Option<DrawingKind>,
    mut look: Display,
) {
    look.shown = None;
    pack.display
        .retain(|r| r.category != category || r.drawing != drawing);
    if !look.is_default() {
        pack.display.push(CategoryDisplay {
            category,
            drawing,
            look,
        });
    }
}

/// The view's setting of `target`.
pub fn view_rule(v: &View, target: Target) -> Option<&Display> {
    v.look
        .display
        .iter()
        .find(|r| r.target == target)
        .map(|r| &r.look)
}

/// Set it; one that changes nothing is not kept.
pub fn set_view_rule(v: &mut View, target: Target, look: Display) {
    v.look.display.retain(|r| r.target != target);
    if !look.is_default() {
        v.look.display.push(ViewDisplay { target, look });
    }
}

/// Whose setting decided, and where it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Element,
    Type(ElementId),
}

/// The settings that bear on `e` in `v` (a drawing of `kind`), the first
/// to decide first: the element's, then its type's, each the narrower
/// first.
fn own_rules<'a>(
    model: &'a Model,
    v: Option<&'a View>,
    kind: Option<DrawingKind>,
    e: &'a Element,
) -> Vec<(Whose, Scope, &'a Display)> {
    let mut out = vec![];
    let mut of = |whose: Whose, x: &'a Element| {
        if let Some(l) = v.and_then(|v| view_rule(v, Target::Element(x.id))) {
            out.push((whose, Scope::View, l));
        }
        if let Some((k, l)) = kind.and_then(|k| Some((k, rule(&x.display, Some(k))?))) {
            out.push((whose, Scope::Drawing(k), l));
        }
        if let Some(l) = rule(&x.display, None) {
            out.push((whose, Scope::Everywhere, l));
        }
    };
    of(Whose::Element, e);
    if let Some((t, _)) = crate::types::type_of(model, e) {
        of(Whose::Type(t.id), t);
    }
    out
}

/// Is `e` shown or hidden by a setting of its own or of its type, and by
/// which? None leaves it to its category.
pub fn shown_by(
    model: &Model,
    v: Option<&View>,
    kind: Option<DrawingKind>,
    e: &Element,
) -> Option<(bool, Whose, Scope)> {
    own_rules(model, v, kind, e)
        .into_iter()
        .find_map(|(w, s, l)| Some((l.shown?, w, s)))
}

/// Does anything in `model` set how elements show? Most projects set
/// nothing, and draw without looking further.
fn any_rules(model: &Model, v: Option<&View>) -> bool {
    v.is_some_and(|v| !v.look.display.is_empty()) || model.iter().any(|e| !e.display.is_empty())
}

/// What the elements' and types' own settings show and hide in a view.
#[derive(Clone, Debug, Default)]
pub struct Own {
    /// Shown whatever their category, and by how wide a setting.
    pub shown: HashMap<ElementId, Scope>,
    pub hidden: HashSet<ElementId>,
}

/// [`Own`] for the view `v`, or for the 3D window without one.
pub fn own(model: &Model, v: Option<&View>) -> Own {
    let mut out = Own::default();
    if !any_rules(model, v) {
        return out;
    }
    let kind = match v {
        Some(v) => DrawingKind::of(model, v),
        None => Some(DrawingKind::ThreeD),
    };
    for e in model.iter() {
        match shown_by(model, v, kind, e) {
            // one hidden by hand in the view stays so
            Some((true, _, s)) => {
                if !v.is_some_and(|v| v.hidden.elements.contains(&e.id)) {
                    out.shown.insert(e.id, s);
                }
            }
            Some((false, ..)) => {
                out.hidden.insert(e.id);
            }
            None => {}
        }
    }
    out
}

/// How the lines and fills of one element are set in a view.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resolved {
    /// The element's, its type's and the view's.
    pub strong: Display,
    /// Its category's in the style pack, which a view's own graphic
    /// overrides win over.
    pub weak: Display,
}

/// [`Resolved`] of each element of `model` that sets anything in `v`, the
/// view as [`crate::styles::resolved`] gives it.
pub fn looks(model: &Model, v: &View) -> HashMap<ElementId, Resolved> {
    let mut out = HashMap::new();
    let pack = crate::styles::active_pack(model);
    if pack.display.is_empty() && !any_rules(model, Some(v)) {
        return out;
    }
    let kind = DrawingKind::of(model, v);
    let kinds = crate::visibility::cutters(model);
    for e in model.iter() {
        let mut r = Resolved::default();
        for (_, _, l) in own_rules(model, Some(v), kind, e) {
            r.strong.under(l);
        }
        let cats = categories(e, &kinds);
        for c in &cats {
            if let Some(l) = view_rule(v, Target::Category(*c)) {
                r.strong.under(l);
            }
        }
        for drawing in [kind, None] {
            for c in &cats {
                if let Some(l) = category_rule(&pack, *c, drawing) {
                    r.weak.under(l);
                }
            }
            if kind.is_none() {
                break;
            }
        }
        if r.strong.styles() || r.weak.styles() {
            out.insert(e.id, r);
        }
    }
    out
}

/// Its category, then the wider one that is part of.
fn categories(e: &Element, kinds: &Kinds) -> Vec<Category> {
    let own = Category::of(e, kinds);
    own.into_iter()
        .chain(own.and_then(|c| c.parent()))
        .collect()
}

/// What decided whether an element shows in a view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decided {
    /// Hidden by hand in the view.
    HiddenInView,
    Own(Whose, Scope),
    /// The view's visibility settings.
    View(Category),
    /// The view's template, by name.
    Template(String, Category),
    /// The table of drawing kinds, where it differs from showing
    /// everything.
    Table(DrawingKind, Category),
    GridGroup(ElementId),
    /// It goes with what it is in or marks.
    Host(ElementId),
    /// It belongs to other professions' drawings.
    Profession,
    /// Nothing in particular: the drawing's own rules.
    General,
}

/// Does `e` show in `v`, and what decided it? Whether the view reaches it
/// is not asked.
pub fn decided(model: &Model, v: &View, e: &Element) -> (bool, Decided) {
    decided_from(model, v, e, 0)
}

fn decided_from(model: &Model, v: &View, e: &Element, depth: u8) -> (bool, Decided) {
    let kind = DrawingKind::of(model, v);
    if v.hidden.elements.contains(&e.id) {
        return (false, Decided::HiddenInView);
    }
    // a door goes with its wall whatever is set for it
    let host = match &e.kind {
        ElementKind::Opening(o) => Some(o.host),
        ElementKind::Tag(t) if t.host != e.id => Some(t.host),
        _ => None,
    };
    if let Some(h) = host.filter(|_| depth < 4).and_then(|h| model.get(h)) {
        // (a penetration's label stays though its pipe goes)
        let label = matches!(&e.kind, ElementKind::Tag(t) if t.labels_penetration(model));
        if !label && !decided_from(model, v, h, depth + 1).0 {
            return (false, Decided::Host(h.id));
        }
    }
    if let Some((shown, w, s)) = shown_by(model, Some(v), kind, e) {
        return (shown, Decided::Own(w, s));
    }
    if let ElementKind::Grid(g) = &e.kind {
        if let Some(g) = g.group.filter(|g| v.hidden.grid_groups.contains(g)) {
            return (false, Decided::GridGroup(g));
        }
    }
    let cat = Category::of(e, &crate::visibility::cutters(model));
    let mut out = (true, Decided::General);
    if let Some(c) = cat {
        let resolved = crate::styles::resolved(model, v);
        let r = resolved.as_ref();
        let template = || {
            let pack = crate::styles::active_pack(model);
            let n = v.look.template.clone();
            n.or_else(|| pack.default_templates.of(v).map(str::to_string))
                .unwrap_or_default()
        };
        if v.hidden.hides_category(c) {
            return (false, Decided::View(c));
        } else if r.hidden.hides_category(c) {
            return (false, Decided::Template(template(), c));
        } else if ViewHidden::of_view(model, r).hides_category(c) {
            if let Some(k) = kind {
                return (false, Decided::Table(k, c));
            }
        } else if v.hidden.shown.contains(&c) {
            out.1 = Decided::View(c);
        } else if r.hidden.shown.contains(&c) {
            out.1 = Decided::Template(template(), c);
        } else if let Some(k) = kind {
            let pack = crate::styles::active_pack(model);
            if pack
                .drawings
                .iter()
                .any(|x| x.drawing == k && x.category == c)
            {
                out.1 = Decided::Table(k, c);
            }
        }
    }
    if off_by_profession(model, v, e.id) {
        return (false, Decided::Profession);
    }
    out
}

/// Is `id` left to other professions' drawings than `v`?
fn off_by_profession(model: &Model, v: &View, id: ElementId) -> bool {
    use crate::viewmodes::{belongs_id, DisplayMode};
    if matches!(v.kind, crate::ViewKind::Axonometric { .. }) && v.trade.is_none()
        || v.graphics.range.is_site()
    {
        return false;
    }
    if DisplayMode::of(v) != DisplayMode::Services {
        belongs_id(model, id).off_building_drawing(v.fire_zones)
    } else {
        !v.coordination && v.trade.is_some_and(|t| !t.shows_element(model, id))
    }
}

/// Whose setting decides how the lines of `e` look in `v`: the first that
/// sets any; none when the drawing's own rules do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookFrom {
    Own(Whose, Scope),
    Category(Category, Scope),
}

/// See [`LookFrom`]; every setting that bears on it, the first to decide
/// first.
pub fn look_from(model: &Model, v: &View, e: &Element) -> Vec<LookFrom> {
    let kind = DrawingKind::of(model, v);
    let mut out: Vec<LookFrom> = own_rules(model, Some(v), kind, e)
        .into_iter()
        .filter(|(_, _, l)| l.styles())
        .map(|(w, s, _)| LookFrom::Own(w, s))
        .collect();
    let pack = crate::styles::active_pack(model);
    let cats = categories(e, &crate::visibility::cutters(model));
    let mut push = |c: Category, s: Scope, l: Option<&Display>| {
        if l.is_some_and(Display::styles) {
            out.push(LookFrom::Category(c, s));
        }
    };
    for c in &cats {
        push(*c, Scope::View, view_rule(v, Target::Category(*c)));
    }
    for c in &cats {
        if let Some(k) = kind {
            push(*c, Scope::Drawing(k), category_rule(&pack, *c, kind));
        }
    }
    for c in &cats {
        push(*c, Scope::Everywhere, category_rule(&pack, *c, None));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Level, Wall};
    use glam::DVec2;

    fn model() -> (Model, ElementId, View) {
        let mut m = Model::new();
        let level = Element::new(
            "1.NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = level.id;
        m.insert(level).unwrap();
        let w = Element::new(
            "Wall",
            ElementKind::Wall(Wall::new(l, DVec2::ZERO, DVec2::new(4.0, 0.0), 0.3, 3.0)),
        );
        let id = w.id;
        m.insert(w).unwrap();
        let v = View::plan(l);
        (m, id, v)
    }

    fn red(weight: f64) -> Display {
        Display {
            cut: StateLook {
                weight: Some(Weight::Mm(weight)),
                ..StateLook::default()
            },
            ..Display::default()
        }
    }

    fn set(m: &mut Model, id: ElementId, drawing: Option<DrawingKind>, l: Display) {
        let mut e = m.get(id).unwrap().clone();
        set_rule(&mut e.display, drawing, l);
        m.replace(e).unwrap();
    }

    #[test]
    fn the_narrower_setting_wins_field_by_field() {
        let (mut m, id, mut v) = model();
        assert!(looks(&m, &v).is_empty());
        let mut wide = red(0.1);
        wide.cut.colour = Some(Rgb([1.0, 0.0, 0.0]));
        set(&mut m, id, None, wide);
        set(&mut m, id, Some(DrawingKind::Plan), red(0.2));
        // another drawing's does not bear on it
        set(&mut m, id, Some(DrawingKind::Roof), red(0.9));
        let cut = |m: &Model, v: &View| looks(m, v)[&id].strong.cut.clone();
        assert_eq!(cut(&m, &v).weight, Some(Weight::Mm(0.2)));
        assert_eq!(cut(&m, &v).colour, Some(Rgb([1.0, 0.0, 0.0])));
        set_view_rule(&mut v, Target::Element(id), red(0.3));
        assert_eq!(cut(&m, &v).weight, Some(Weight::Mm(0.3)));
        // its category's in the view stands under its own
        set_view_rule(&mut v, Target::Category(Category::Walls), red(0.7));
        assert_eq!(cut(&m, &v).weight, Some(Weight::Mm(0.3)));
        assert_eq!(
            look_from(&m, &v, m.get(id).unwrap())[0],
            LookFrom::Own(Whose::Element, Scope::View)
        );
        // cleared, nothing is kept
        set_view_rule(&mut v, Target::Element(id), Display::default());
        assert_eq!(v.look.display.len(), 1);
    }

    #[test]
    fn an_element_shows_though_its_category_does_not() {
        let (mut m, id, mut v) = model();
        v.hidden.set_category(Category::Walls, true);
        assert_eq!(
            decided(&m, &v, m.get(id).unwrap()),
            (false, Decided::View(Category::Walls))
        );
        assert!(ViewHidden::split(&m, &v).0.contains(&id));
        let show = Display {
            shown: Some(true),
            ..Display::default()
        };
        set(&mut m, id, Some(DrawingKind::Plan), show);
        assert!(!ViewHidden::split(&m, &v).0.contains(&id));
        let by = Decided::Own(Whose::Element, Scope::Drawing(DrawingKind::Plan));
        assert_eq!(decided(&m, &v, m.get(id).unwrap()), (true, by));
        // hidden by hand in this view it goes all the same
        v.hidden.set_element(id, true);
        assert!(ViewHidden::split(&m, &v).0.contains(&id));
        assert_eq!(
            decided(&m, &v, m.get(id).unwrap()),
            (false, Decided::HiddenInView)
        );
    }

    #[test]
    fn a_project_without_settings_reads_and_writes_as_before() {
        let (m, id, _) = model();
        let e = m.get(id).unwrap();
        let s = serde_json::to_string(e).unwrap();
        assert!(!s.contains("display"));
        assert_eq!(serde_json::from_str::<Element>(&s).unwrap(), *e);
        let mut e = e.clone();
        let mut l = red(0.3);
        l.visible.draw = Some(false);
        l.cut.fill = Some(StateFill::Colour(Rgb([1.0, 0.0, 0.0])));
        set_rule(&mut e.display, Some(DrawingKind::Roof), l);
        let s = serde_json::to_string(&e).unwrap();
        assert_eq!(serde_json::from_str::<Element>(&s).unwrap(), e);
    }
}
