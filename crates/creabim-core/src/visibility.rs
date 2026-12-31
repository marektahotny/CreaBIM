//! What each view leaves out (Revit's Visibility/Graphics): whole
//! categories, single elements and grid groups. It is stored on the view, so
//! a sheet's viewports, which show their view, leave out the same things;
//! changes go through transactions like any edit, so they undo.

use crate::{Element, ElementId, ElementKind, Model, OpeningKind, ViewKind};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A kind of element a view can leave out. New kinds go at the end of
/// [`Category::ALL`] with a label and a line in [`Category::of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Category {
    Walls,
    Slabs,
    Doors,
    Windows,
    /// Elements used to cut voids into others (their ghost in 3D).
    Openings,
    /// Freeform masses and imported meshes.
    FreeMeshes,
    Grids,
    Levels,
    /// Section and elevation lines drawn in plans.
    SectionMarks,
    Dimensions,
    Tags,
    /// Text notes and their leaders.
    Notes,
    Sketches,
    Guides,
    Columns,
    Beams,
    Roofs,
    Stairs,
    Railings,
    /// Furniture and fixtures from the catalogue.
    Objects,
    /// Strip and pad footings.
    Footings,
    /// Extrusions and sweeps (voids are openings).
    Parts,
    /// Terrain and hard landscape.
    Site,
    /// Trees and shrubs.
    Planting,
    /// Rooms (their colours and picking areas) and room separators.
    Rooms,
    Ceilings,
    /// Pipes and ducts of building services.
    Pipes,
    /// The roof's timber (krov): rafters, purlins, wall plates, posts,
    /// collar ties and the prefabricated trusses with their marks, on a
    /// layer of their own (George 2026-12-08). A storey's plan leaves it
    /// out unless the view turns it on (see [`ViewHidden::shown`]).
    RoofFraming,
    // finer kinds (George 2026-12-21), each part of an older category:
    // what is set for that one holds for them too (see [`Category::parent`])
    Gutters,
    Downpipes,
    /// Chimney flashing and parapet capping.
    Flashing,
    RoofOutlets,
    RoofWindows,
    /// The soffit under the roof's overhang.
    Soffits,
    /// Valves and what else sits on pipes.
    Valves,
    /// The trades' terminals: vents, fans, radiators, floor drains.
    Terminals,
    Terrain,
    /// Hard landscape: paths, drives.
    Paving,
    /// The plot's fences with their gates.
    Fences,
    /// Existing buildings outlined in the site plan.
    ExistingBuildings,
    /// Building pits and platforms.
    Earthworks,
    /// Utility networks and the site plan's symbols.
    Networks,
    /// A category from a newer CreaBIM, kept so older versions still read
    /// the file.
    #[serde(other)]
    Other,
}

impl Category {
    pub const ALL: [Category; 42] = [
        Category::Walls,
        Category::Slabs,
        Category::Doors,
        Category::Windows,
        Category::Openings,
        Category::FreeMeshes,
        Category::Grids,
        Category::Levels,
        Category::SectionMarks,
        Category::Dimensions,
        Category::Tags,
        Category::Notes,
        Category::Sketches,
        Category::Guides,
        Category::Columns,
        Category::Beams,
        Category::Roofs,
        Category::Gutters,
        Category::Downpipes,
        Category::Flashing,
        Category::RoofOutlets,
        Category::RoofWindows,
        Category::Soffits,
        Category::Stairs,
        Category::Railings,
        Category::Objects,
        Category::Footings,
        Category::Parts,
        Category::Site,
        Category::Terrain,
        Category::Paving,
        Category::Fences,
        Category::ExistingBuildings,
        Category::Earthworks,
        Category::Networks,
        Category::Planting,
        Category::Rooms,
        Category::Ceilings,
        Category::Pipes,
        Category::Valves,
        Category::Terminals,
        Category::RoofFraming,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Walls => "Walls",
            Category::Slabs => "Slabs",
            Category::Doors => "Doors",
            Category::Windows => "Windows",
            Category::Openings => "Openings, shafts and void cutters",
            Category::FreeMeshes => "Masses and meshes",
            Category::Grids => "Grids",
            Category::Levels => "Levels",
            Category::SectionMarks => "Section marks",
            Category::Dimensions => "Dimensions",
            Category::Tags => "Tags",
            Category::Notes => "Notes",
            Category::Sketches => "Sketches",
            Category::Guides => "Guides",
            Category::Columns => "Columns",
            Category::Beams => "Beams",
            Category::Roofs => "Roofs",
            Category::Stairs => "Stairs",
            Category::Railings => "Railings",
            Category::Objects => "Furniture and fixtures",
            Category::Footings => "Footings",
            Category::Parts => "Extrusions and sweeps",
            Category::Site => "Terrain and hard landscape",
            Category::Planting => "Planting",
            Category::Rooms => "Rooms and room separators",
            Category::Ceilings => "Ceilings",
            Category::Pipes => "Pipes and ducts",
            Category::RoofFraming => "Roof framing (krov)",
            Category::Gutters => "Gutters",
            Category::Downpipes => "Downpipes",
            Category::Flashing => "Flashing and capping",
            Category::RoofOutlets => "Roof outlets",
            Category::RoofWindows => "Roof windows",
            Category::Soffits => "Eaves soffit",
            Category::Valves => "Valves and fittings",
            Category::Terminals => "Terminals of the trades",
            Category::Terrain => "Terrain",
            Category::Paving => "Paved areas",
            Category::Fences => "Fences",
            Category::ExistingBuildings => "Existing buildings",
            Category::Earthworks => "Earthworks",
            Category::Networks => "Utility networks",
            Category::Other => "Other",
        }
    }

    /// The older, wider category this one was split from. What a view, a
    /// template or a style sets for it holds for this one too, unless it
    /// sets this one itself: projects from before the split draw the same.
    pub fn parent(self) -> Option<Category> {
        Some(match self {
            Category::Gutters
            | Category::Downpipes
            | Category::Flashing
            | Category::RoofOutlets
            | Category::RoofWindows
            | Category::Soffits => Category::Roofs,
            Category::Valves => Category::Pipes,
            Category::Terminals => Category::Objects,
            Category::Terrain
            | Category::Paving
            | Category::Fences
            | Category::ExistingBuildings
            | Category::Earthworks => Category::Site,
            Category::Networks => Category::Sketches,
            _ => return None,
        })
    }

    /// Is it `c` or a part of it?
    pub fn is_in(self, c: Category) -> bool {
        self == c || self.parent() == Some(c)
    }

    /// The category an element is in, if views can leave it out. `kinds`
    /// is the model's (see [`cutters`]). Every kind of element has its
    /// line: a new one does not compile without it.
    pub fn of(e: &Element, kinds: &Kinds) -> Option<Category> {
        use crate::flashing::FlashingItem;
        use crate::site::SiteForm;
        Some(match &e.kind {
            ElementKind::Wall(_) => Category::Walls,
            ElementKind::Slab(_) => Category::Slabs,
            ElementKind::Opening(o) => match o.kind {
                OpeningKind::Door => Category::Doors,
                OpeningKind::Window => Category::Windows,
                OpeningKind::Hole => Category::Openings,
                OpeningKind::Niche => Category::Walls,
            },
            ElementKind::RoofWindow(_) => Category::RoofWindows,
            ElementKind::Shaft(_) => Category::Openings,
            ElementKind::Part(p) if p.void => Category::Openings,
            _ if kinds.cutters.contains(&e.id) => Category::Openings,
            ElementKind::FreeMesh(_) => Category::FreeMeshes,
            ElementKind::Grid(_) | ElementKind::GridGroup(_) => Category::Grids,
            ElementKind::Level(_) => Category::Levels,
            ElementKind::View(v) if matches!(v.kind, ViewKind::Section { .. }) => {
                Category::SectionMarks
            }
            ElementKind::Dimension(_) => Category::Dimensions,
            ElementKind::Tag(_) => Category::Tags,
            ElementKind::Note(_) => Category::Notes,
            ElementKind::Sketch(s) if s.net.is_some() || s.mark.is_some() => Category::Networks,
            ElementKind::Sketch(_) => Category::Sketches,
            ElementKind::Guide(_) => Category::Guides,
            ElementKind::Column(c) if is_roof_timber(c.framing.as_ref()) => Category::RoofFraming,
            ElementKind::Beam(b) if is_roof_timber(b.framing.as_ref()) => Category::RoofFraming,
            ElementKind::Column(_) => Category::Columns,
            ElementKind::Beam(_) => Category::Beams,
            ElementKind::Roof(_) => Category::Roofs,
            ElementKind::Flashing(f) => match &f.item {
                FlashingItem::Gutter(_) => Category::Gutters,
                FlashingItem::Downpipe(_) => Category::Downpipes,
                FlashingItem::Capping(_) | FlashingItem::Chimney(_) => Category::Flashing,
                FlashingItem::Outlet(_) => Category::RoofOutlets,
            },
            ElementKind::Soffit(_) => Category::Soffits,
            ElementKind::RetainingWall(_) => Category::Walls,
            ElementKind::Stair(_) | ElementKind::Lift(_) | ElementKind::Escalator(_) => {
                Category::Stairs
            }
            ElementKind::Railing(_) => Category::Railings,
            ElementKind::Fence(_) => Category::Fences,
            ElementKind::Object(_) if kinds.terminals.contains(&e.id) => Category::Terminals,
            ElementKind::Object(_) => Category::Objects,
            ElementKind::Footing(_) => Category::Footings,
            ElementKind::Part(_) => Category::Parts,
            ElementKind::Site(s) => match &s.form {
                SiteForm::Terrain { .. } => Category::Terrain,
                SiteForm::Area { .. } => Category::Paving,
                SiteForm::Building { .. } => Category::ExistingBuildings,
                SiteForm::Earthwork { .. } => Category::Earthworks,
                SiteForm::Plant { .. } => Category::Planting,
            },
            ElementKind::Room(_) | ElementKind::RoomSeparator(_) => Category::Rooms,
            ElementKind::Ceiling(_) => Category::Ceilings,
            ElementKind::Pipe(_) => Category::Pipes,
            ElementKind::Valve(_) => Category::Valves,
            // what draws nothing of its own, or only in the view or on the
            // sheet it belongs to
            ElementKind::View(_)
            | ElementKind::Sheet(_)
            | ElementKind::Viewport(_)
            | ElementKind::Material(_)
            | ElementKind::TextStyle(_)
            | ElementKind::SheetTemplate(_)
            | ElementKind::Cut(_)
            | ElementKind::Assembly(_)
            | ElementKind::Units(_)
            | ElementKind::Project(_)
            | ElementKind::Reference(_)
            | ElementKind::PaperMark(_)
            | ElementKind::MarkRules(_)
            | ElementKind::StylePack(_)
            | ElementKind::CropBox(_)
            | ElementKind::ElementType(_)
            | ElementKind::Join(_)
            | ElementKind::Detail(_)
            | ElementKind::Dormer(_)
            | ElementKind::Circuit(_)
            | ElementKind::Results(_)
            | ElementKind::Dss(_) => return None,
        })
    }
}

/// A member of the roof's timber (not a steel frame's).
fn is_roof_timber(f: Option<&crate::framing::Framing>) -> bool {
    // a floor's joists stay with the storey's beams
    f.is_some_and(|f| f.role.is_timber() && f.role != crate::framing::Role::Joist)
}

/// What of a model's elements their own data do not tell, for
/// [`Category::of`].
#[derive(Clone, Debug, Default)]
pub struct Kinds {
    /// Elements that cut others.
    pub cutters: HashSet<ElementId>,
    /// Objects that are a trade's terminals.
    pub terminals: HashSet<ElementId>,
}

/// The model's [`Kinds`].
pub fn cutters(model: &Model) -> Kinds {
    use crate::viewmodes::{belongs, Belongs, Trade};
    let mut k = Kinds::default();
    for e in model.iter() {
        match &e.kind {
            ElementKind::Cut(c) => {
                k.cutters.insert(c.cutter);
            }
            ElementKind::Object(_) => {
                if matches!(belongs(model, e), Belongs::Trade(t) if t != Trade::Electrical) {
                    k.terminals.insert(e.id);
                }
            }
            _ => {}
        }
    }
    k
}

/// What a view leaves out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewHidden {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<Category>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<ElementId>,
    /// Grid groups whose lines are left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grid_groups: Vec<ElementId>,
    /// Categories the view shows though the table of drawing kinds
    /// ([`crate::drawingkinds`]) or a wider category leaves them out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown: Vec<Category>,
}

impl ViewHidden {
    /// Everything shown, also what the table of drawing kinds leaves out.
    pub fn everything() -> Self {
        Self {
            shown: Category::ALL.to_vec(),
            ..Self::default()
        }
    }

    /// Nothing left out and nothing shown by choice: nothing to store.
    pub fn is_default(&self) -> bool {
        self.is_empty() && self.shown.is_empty()
    }

    /// Nothing left out (what is shown by choice leaves nothing out).
    pub fn is_empty(&self) -> bool {
        self.categories.is_empty() && self.elements.is_empty() && self.grid_groups.is_empty()
    }

    pub fn hides_category(&self, c: Category) -> bool {
        self.categories.contains(&c)
            || (!self.shown.contains(&c)
                && c.parent().is_some_and(|p| self.categories.contains(&p)))
    }

    /// Hide or show a category, with those it was split into.
    pub fn set_category(&mut self, c: Category, hidden: bool) {
        self.categories.retain(|x| !x.is_in(c));
        self.shown.retain(|x| !x.is_in(c));
        if hidden {
            self.categories.push(c);
        } else if c == Category::RoofFraming || c.parent().is_some() {
            self.shown.push(c);
        }
    }

    /// Show a category whatever the table of drawing kinds says.
    pub fn show_category(&mut self, c: Category) {
        self.set_category(c, false);
        if !self.shown.contains(&c) {
            self.shown.push(c);
        }
    }

    /// What `view` leaves out, in two: what is gone from the model it is
    /// drawn from, and what the table of drawing kinds leaves out as it
    /// comes, which is only not drawn. The latter still bears on the
    /// rest: the ground under a house's plan, a gutter its downpipe hangs
    /// from, a network that sets how wide a section is.
    pub fn split(model: &Model, view: &crate::View) -> (HashSet<ElementId>, HashSet<ElementId>) {
        let own = crate::display::own(model, Some(view));
        let all = Self::of_view(model, view);
        let kind = crate::drawingkinds::DrawingKind::of(model, view);
        let undrawn: Vec<Category> = all
            .categories
            .iter()
            .copied()
            .filter(|c| !view.hidden.hides_category(*c) && *c != Category::RoofFraming)
            .filter(|c| kind.is_some_and(|k| !k.shows(*c)))
            .collect();
        if undrawn.is_empty() {
            return (all.hidden_set_with(model, &own), HashSet::new());
        }
        let mut gone = all.into_owned();
        gone.categories.retain(|c| !undrawn.contains(c));
        // not off with a wider category that is gone
        gone.shown.extend(undrawn.iter().copied());
        let only = ViewHidden {
            categories: undrawn,
            ..ViewHidden::default()
        };
        (
            gone.hidden_set_with(model, &own),
            only.hidden_set_with(
                model,
                &crate::display::Own {
                    hidden: HashSet::new(),
                    ..own.clone()
                },
            ),
        )
    }

    /// Every element `view` leaves out, whatever the reason.
    pub fn left_out(model: &Model, view: &crate::View) -> HashSet<ElementId> {
        Self::of_view(model, view).hidden_set_with(model, &crate::display::own(model, Some(view)))
    }

    /// What `view` leaves out with what the project's table of drawing
    /// kinds leaves out of it added, unless the view shows it: what it
    /// draws by and what its visibility settings show.
    pub fn of_view<'a>(model: &Model, view: &'a crate::View) -> std::borrow::Cow<'a, ViewHidden> {
        let h = &view.hidden;
        let Some(kind) = crate::drawingkinds::DrawingKind::of(model, view) else {
            return std::borrow::Cow::Borrowed(h);
        };
        let pack = crate::styles::active_pack(model);
        let shown = |c| crate::drawingkinds::shown(&pack.drawings, kind, c);
        let add: Vec<Category> = Category::ALL
            .into_iter()
            .filter(|c| !shown(*c) && !h.shown.contains(c) && !h.hides_category(*c))
            .collect();
        if add.is_empty() {
            return std::borrow::Cow::Borrowed(h);
        }
        let mut out = h.clone();
        // a wider category off in the table leaves its parts to their own
        // lines there
        for c in Category::ALL {
            if c.parent().is_some_and(|p| add.contains(&p)) && !add.contains(&c) {
                out.shown.push(c);
            }
        }
        out.categories.extend(add);
        std::borrow::Cow::Owned(out)
    }

    pub fn set_element(&mut self, id: ElementId, hidden: bool) {
        self.elements.retain(|x| *x != id);
        if hidden {
            self.elements.push(id);
        }
    }

    pub fn set_grid_group(&mut self, id: ElementId, hidden: bool) {
        self.grid_groups.retain(|x| *x != id);
        if hidden {
            self.grid_groups.push(id);
        }
    }

    /// Every element of `model` this leaves out: the ones listed, those in
    /// a hidden category or grid group, and what hangs on them (a hidden
    /// wall's doors and windows, the tags of hidden elements).
    pub fn hidden_set(&self, model: &Model) -> HashSet<ElementId> {
        self.hidden_set_with(model, &crate::display::Own::default())
    }

    /// [`ViewHidden::hidden_set`] with what the elements' own settings
    /// show and hide.
    pub fn hidden_set_with(&self, model: &Model, own: &crate::display::Own) -> HashSet<ElementId> {
        let mut out = own.hidden.clone();
        if self.is_empty() && out.is_empty() {
            return out;
        }
        let cutters = cutters(model);
        for e in model.iter() {
            let listed = self.elements.contains(&e.id);
            let category = !own.shown.contains_key(&e.id)
                && Category::of(e, &cutters).is_some_and(|c| self.hides_category(c));
            let group = match &e.kind {
                ElementKind::Grid(g) => g.group.is_some_and(|g| self.grid_groups.contains(&g)),
                _ => false,
            };
            if listed || category || group {
                out.insert(e.id);
            }
        }
        // what hangs on something hidden goes too
        for e in model.iter() {
            let host_hidden = match &e.kind {
                ElementKind::Opening(o) => out.contains(&o.host),
                // a penetration's label on a pipe stays: the architect's
                // plan shows the penetration, not the pipe
                ElementKind::Tag(t) => out.contains(&t.host) && !t.labels_penetration(model),
                ElementKind::Cut(c) => out.contains(&c.target),
                // a railing or profile detached from its stair or wall is
                // left out where that is, as before it was detached,
                // unless shown by a rule of its own
                ElementKind::Railing(_) | ElementKind::Part(_) => {
                    !own.shown.contains_key(&e.id)
                        && crate::detach::detached(e).is_some_and(|(_, from)| out.contains(&from))
                }
                _ => false,
            };
            if host_hidden {
                out.insert(e.id);
            }
        }
        out
    }
}

/// A gutter: its downpipes take their place from it, so it stays in the
/// model a view without gutters is drawn from.
fn is_gutter(e: &Element) -> bool {
    matches!(&e.kind, ElementKind::Flashing(f)
        if matches!(f.item, crate::flashing::FlashingItem::Gutter(_)))
}

/// A copy of `model` for drawing a view that leaves out `hidden`. Levels,
/// doors and windows stay in it (walls still take their height from their
/// level and keep their holes) and cutters stay while what they cut is
/// shown: callers drop those from the drawing by id instead. The copy may
/// hold references to elements it left out, so it is for reading only.
pub fn without(model: &Model, hidden: &HashSet<ElementId>) -> Model {
    let mut m = model.clone();
    if hidden.is_empty() {
        return m;
    }
    let mut keep_cutters = HashSet::new();
    for e in model.iter() {
        if let ElementKind::Cut(c) = &e.kind {
            if !hidden.contains(&c.target) {
                keep_cutters.insert(c.cutter);
            }
        }
    }
    let removed: HashSet<ElementId> = model
        .iter()
        .filter(|e| hidden.contains(&e.id))
        .filter(|e| {
            !matches!(
                e.kind,
                ElementKind::Level(_)
                    | ElementKind::Opening(_)
                    | ElementKind::View(_)
                    | ElementKind::Sheet(_)
                    | ElementKind::Viewport(_)
                    | ElementKind::Material(_)
                    // ceilings over a hidden room still take its outline
                    | ElementKind::Room(_)
            ) && !is_gutter(e)
                && !keep_cutters.contains(&e.id)
        })
        .map(|e| e.id)
        .collect();
    // nothing that is in the model left out: the model itself, with its
    // revision (and the 3D scene already built for it)
    if removed.is_empty() {
        return m;
    }
    // what was left out, in a fixed order: the same for the same copy
    let key = {
        use std::hash::{Hash, Hasher};
        let mut ids: Vec<&ElementId> = removed.iter().collect();
        ids.sort();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        ids.hash(&mut h);
        h.finish()
    };
    // a footing under a wall or column left out lies where that one put it
    for e in model.iter() {
        if let ElementKind::Footing(f) = &e.kind {
            if f.host.is_some_and(|h| removed.contains(&h)) && !removed.contains(&e.id) {
                let mut free = e.clone();
                free.kind = ElementKind::Footing(crate::footing::detached(model, f));
                m.put(free);
            }
        }
    }
    m.retain_derived(key, |e| match &e.kind {
        ElementKind::Cut(c) => !removed.contains(&c.target) && !removed.contains(&c.cutter),
        _ => !removed.contains(&e.id),
    });
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::sample_house;

    fn count(model: &Model, set: &HashSet<ElementId>, f: impl Fn(&ElementKind) -> bool) -> usize {
        model
            .iter()
            .filter(|e| set.contains(&e.id) && f(&e.kind))
            .count()
    }

    #[test]
    fn hiding_a_category_hides_its_elements_and_what_hangs_on_them() {
        let m = sample_house();
        let mut h = ViewHidden::default();
        assert!(h.hidden_set(&m).is_empty());
        h.set_category(Category::Windows, true);
        let set = h.hidden_set(&m);
        let windows = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Window))
            .count();
        assert!(windows > 0);
        assert_eq!(
            count(&m, &set, |k| matches!(k, ElementKind::Opening(_))),
            windows
        );
        assert_eq!(count(&m, &set, |k| matches!(k, ElementKind::Wall(_))), 0);

        // a hidden wall takes its doors and windows along
        let wall = m
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Wall(_)) && !m.dependents(e.id).is_empty())
            .unwrap();
        let mut h = ViewHidden::default();
        h.set_element(wall.id, true);
        let set = h.hidden_set(&m);
        assert!(set.contains(&wall.id));
        for d in m.dependents(wall.id) {
            if matches!(m.get(d).unwrap().kind, ElementKind::Opening(_)) {
                assert!(set.contains(&d));
            }
        }
        // the copy for drawing loses the wall but keeps levels and openings
        let copy = without(&m, &set);
        assert!(copy.get(wall.id).is_none());
        assert_eq!(copy.levels().count(), m.levels().count());
        h.set_element(wall.id, false);
        assert!(h.is_empty());
    }

    #[test]
    fn a_storeys_plan_leaves_the_krov_out_till_switched_on() {
        use crate::framing::{self, Framing, Role};
        let mut m = crate::sample::sample_house();
        let level = m.levels().next().unwrap().0.id;
        let mut rafter = Element::new(
            "Krokva",
            ElementKind::Beam(crate::Beam::new(level, glam::DVec2::ZERO, glam::DVec2::X)),
        );
        framing::apply(&mut rafter, Framing::new(Role::Rafter));
        let mut steel = Element::new(
            "HEA",
            ElementKind::Beam(crate::Beam::new(level, glam::DVec2::Y, glam::DVec2::ONE)),
        );
        framing::apply(&mut steel, Framing::new(Role::SteelBeam));
        let plain = Element::new(
            "Trám",
            ElementKind::Beam(crate::Beam::new(level, glam::DVec2::NEG_Y, glam::DVec2::X)),
        );
        for e in [&rafter, &steel, &plain] {
            m.insert(e.clone()).unwrap();
        }
        let cut = cutters(&m);
        assert_eq!(Category::of(&rafter, &cut), Some(Category::RoofFraming));
        assert_eq!(Category::of(&steel, &cut), Some(Category::Beams));
        assert_eq!(Category::of(&plain, &cut), Some(Category::Beams));

        // a storey's plan: the krov is off, the rest of the beams stay
        let mut plan = crate::View::plan(level);
        let set = ViewHidden::of_view(&m, &plan).hidden_set(&m);
        assert!(set.contains(&rafter.id));
        assert!(!set.contains(&steel.id) && !set.contains(&plain.id));
        assert!(ViewHidden::of_view(&m, &plan).hides_category(Category::RoofFraming));
        // and nothing of it is stored on the view
        assert!(plan.hidden.is_default());

        // switched on, it shows, and stays so in the file
        plan.hidden.set_category(Category::RoofFraming, false);
        assert!(!ViewHidden::of_view(&m, &plan).hides_category(Category::RoofFraming));
        let back: crate::View =
            serde_json::from_str(&serde_json::to_string(&plan).unwrap()).unwrap();
        assert!(!ViewHidden::of_view(&m, &back)
            .hidden_set(&m)
            .contains(&rafter.id));
        // and off again
        plan.hidden.set_category(Category::RoofFraming, true);
        assert!(ViewHidden::of_view(&m, &plan)
            .hidden_set(&m)
            .contains(&rafter.id));
        // "show everything" shows it too
        plan.hidden = ViewHidden::everything();
        assert!(!ViewHidden::of_view(&m, &plan).hides_category(Category::RoofFraming));

        // the krov drawing, a roof plan, a section and 3D show it
        let mut krov = crate::View::plan(level);
        krov.graphics.range.roof_framing = true;
        let mut roof = crate::View::plan(level);
        roof.graphics.range.from_above = true;
        let mut section = crate::View::plan(level);
        section.kind = ViewKind::Section {
            start: glam::DVec2::ZERO,
            end: glam::DVec2::X,
            depth: 1.0,
            cut: true,
        };
        let mut axo = crate::View::plan(level);
        axo.kind = ViewKind::Axonometric {
            azimuth: 30.0,
            altitude: 30.0,
        };
        for v in [&krov, &roof, &section, &axo] {
            assert!(!ViewHidden::of_view(&m, v)
                .hidden_set(&m)
                .contains(&rafter.id));
        }
    }

    fn gutter(level: ElementId) -> Element {
        let path = vec![glam::DVec2::ZERO, glam::DVec2::X];
        Element::new(
            "Žľab",
            ElementKind::Flashing(crate::flashing::Flashing::gutter(level, None, path)),
        )
    }

    #[test]
    fn the_view_wins_over_its_template_and_that_over_the_table() {
        use crate::drawingkinds::{self, DrawingKind};
        let mut m = sample_house();
        let level = m.levels().next().unwrap().0.id;
        let mut site = crate::View::plan(level);
        site.graphics.range.from_above = true;
        site.graphics.range.footprint = true;
        assert_eq!(DrawingKind::of(&m, &site), Some(DrawingKind::Site));
        let off = |m: &Model, v: &crate::View| {
            ViewHidden::of_view(m, v).hides_category(Category::Gutters)
        };
        // as it comes, then switched on in the project's table
        assert!(off(&m, &site));
        let mut pack = crate::styles::StylePack::standard();
        drawingkinds::set(
            &mut pack.drawings,
            DrawingKind::Site,
            Category::Gutters,
            true,
        );
        m.insert(Element::new(
            "Balík",
            ElementKind::StylePack(Box::new(pack)),
        ))
        .unwrap();
        assert!(!off(&m, &site));
        // the other drawings keep their own line
        assert!(off(&m, &crate::View::plan(level)));
        // its template says no, and the view yes again
        let id = m
            .iter()
            .find(|e| matches!(e.kind, ElementKind::StylePack(_)))
            .unwrap()
            .id;
        let mut e = m.remove(id).unwrap();
        if let ElementKind::StylePack(p) = &mut e.kind {
            let mut t = crate::styles::ViewTemplate::new("Bez žľabov");
            t.hidden.push(Category::Gutters);
            p.templates.push(t);
        }
        m.insert(e).unwrap();
        site.look.template = Some("Bez žľabov".into());
        assert!(off(&m, &crate::styles::resolved(&m, &site)));
        site.hidden.show_category(Category::Gutters);
        assert!(!off(&m, &crate::styles::resolved(&m, &site)));
        // the view says no
        site.hidden.set_category(Category::Gutters, true);
        assert!(off(&m, &site));
        // and shows in a floor plan what the table leaves out
        let mut plan = crate::View::plan(level);
        plan.hidden.show_category(Category::Gutters);
        assert!(!off(&m, &plan));
    }

    #[test]
    fn a_wider_category_hidden_in_an_older_file_hides_its_parts() {
        let h: ViewHidden = serde_json::from_str(r#"{"categories":["Roofs","Site"]}"#).unwrap();
        for c in Category::ALL {
            let wide = c.is_in(Category::Roofs) || c.is_in(Category::Site);
            assert_eq!(h.hides_category(c), wide, "{c:?}");
        }
        // one of them back on its own
        let mut h = h;
        h.show_category(Category::Gutters);
        assert!(!h.hides_category(Category::Gutters));
        assert!(h.hides_category(Category::Downpipes) && h.hides_category(Category::Roofs));
    }

    #[test]
    fn what_a_drawing_leaves_out_as_it_comes_stays_in_the_model_it_is_drawn_from() {
        let mut m = sample_house();
        let level = m.levels().next().unwrap().0.id;
        let g = gutter(level);
        m.insert(g.clone()).unwrap();
        let mut plan = crate::View::plan(level);
        let (gone, undrawn) = ViewHidden::split(&m, &plan);
        assert!(!gone.contains(&g.id) && undrawn.contains(&g.id));
        // hidden by hand, it is gone
        plan.hidden.set_category(Category::Gutters, true);
        let (gone, undrawn) = ViewHidden::split(&m, &plan);
        assert!(gone.contains(&g.id) && !undrawn.contains(&g.id));
        // though a downpipe still finds it
        assert!(without(&m, &gone).get(g.id).is_some());
    }

    #[test]
    fn hidden_grid_groups_hide_only_their_lines() {
        let mut m = Model::new();
        let a = crate::grids::new_group(&m);
        m.insert(a.clone()).unwrap();
        let ga = crate::grids::new_grid(&m, Some(a.id), glam::DVec2::ZERO, glam::DVec2::Y);
        m.insert(ga.clone()).unwrap();
        let free = crate::grids::new_grid(&m, None, glam::DVec2::X, glam::DVec2::ONE);
        m.insert(free.clone()).unwrap();
        let mut h = ViewHidden::default();
        h.set_grid_group(a.id, true);
        let set = h.hidden_set(&m);
        assert!(set.contains(&ga.id));
        assert!(!set.contains(&free.id));
        h.set_category(Category::Grids, true);
        assert!(h.hidden_set(&m).contains(&free.id));
    }

    #[test]
    fn a_footing_stays_put_when_its_wall_is_hidden() {
        let mut m = sample_house();
        let wall = m
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Wall(w) if !w.is_arc()))
            .unwrap()
            .clone();
        let ElementKind::Wall(w) = &wall.kind else {
            unreachable!()
        };
        // its own line is where the wall once was
        let mut f = crate::Footing::strip(w.level, glam::DVec2::ZERO, glam::DVec2::X);
        f.host = Some(wall.id);
        let e = crate::Element::new("Strip footing", ElementKind::Footing(f.clone()));
        let id = e.id;
        crate::Transaction::new("t")
            .insert(e)
            .apply(&mut m)
            .unwrap();
        let less = without(&m, &HashSet::from([wall.id]));
        let Some(ElementKind::Footing(g)) = less.get(id).map(|e| &e.kind) else {
            panic!("the footing is gone");
        };
        assert_eq!(g.line(&less), f.line(&m));
        assert_eq!(g.top(&less), f.top(&m));
    }

    #[test]
    fn views_from_older_files_read_with_nothing_hidden() {
        let old = r#"{"kind":{"Axonometric":{"azimuth":30.0,"altitude":30.0}},"scale":100.0}"#;
        let v: crate::View = serde_json::from_str(old).unwrap();
        assert!(v.hidden.is_empty());
        assert!(!v.show_hidden && !v.hidden_in_colour);
        // nothing hidden writes nothing
        assert!(!serde_json::to_string(&v).unwrap().contains("hidden"));
        // showing elements hidden inside others is kept
        let shown = crate::View {
            show_hidden: true,
            hidden_in_colour: true,
            ..v.clone()
        };
        let back: crate::View =
            serde_json::from_str(&serde_json::to_string(&shown).unwrap()).unwrap();
        assert!(back.show_hidden && back.hidden_in_colour);
        // a category this version doesn't know still reads
        let h: ViewHidden =
            serde_json::from_str(r#"{"categories":["Walls","StructuralColumns"]}"#).unwrap();
        assert_eq!(h.categories, vec![Category::Walls, Category::Other]);
    }
}
