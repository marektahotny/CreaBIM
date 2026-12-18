//! How the project browser lists views: in groups by kind (floor plans, 3D
//! views, sections, elevations, details, schedules), floor plans in the order of
//! their levels, from the lowest up. A view the user drags to another place
//! in its group keeps that place (`View::browser_order`); "Sort by level"
//! (or "Sort automatically") gives the group back its automatic order.

use creabim_core::{ElementId, ElementKind, Model, Transaction, ViewKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewGroup {
    Plans,
    Views3d,
    Sections,
    Elevations,
    Details,
    Schedules,
}

impl ViewGroup {
    pub const ALL: [ViewGroup; 6] = [
        ViewGroup::Plans,
        ViewGroup::Views3d,
        ViewGroup::Sections,
        ViewGroup::Elevations,
        ViewGroup::Details,
        ViewGroup::Schedules,
    ];

    /// A view's group: a callout's detail view is in Details, whatever
    /// it draws.
    pub fn of_view(v: &creabim_core::View) -> Self {
        if v.callout.is_some() {
            ViewGroup::Details
        } else {
            Self::of(&v.kind)
        }
    }

    pub fn of(kind: &ViewKind) -> Self {
        match kind {
            ViewKind::Plan { .. } => ViewGroup::Plans,
            ViewKind::Axonometric { .. } => ViewGroup::Views3d,
            ViewKind::Section { cut: true, .. } => ViewGroup::Sections,
            ViewKind::Section { cut: false, .. } => ViewGroup::Elevations,
            ViewKind::Schedule { .. } => ViewGroup::Schedules,
        }
    }

    /// The group's key in the browser page, also what its messages name.
    pub fn key(self) -> &'static str {
        match self {
            ViewGroup::Plans => "views:plans",
            ViewGroup::Views3d => "views:3d",
            ViewGroup::Sections => "views:sections",
            ViewGroup::Elevations => "views:elevations",
            ViewGroup::Details => "views:details",
            ViewGroup::Schedules => "views:schedules",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.key() == key)
    }

    pub fn title(self) -> &'static str {
        match self {
            ViewGroup::Plans => "Floor plans",
            ViewGroup::Views3d => "3D views",
            ViewGroup::Sections => "Sections",
            ViewGroup::Elevations => "Elevations",
            ViewGroup::Details => "Details",
            ViewGroup::Schedules => "Schedules",
        }
    }

    /// What the automatic order of the group is called.
    pub fn auto_label(self) -> &'static str {
        let _ = self;
        "Sort alphabetically"
    }
}

/// Who a view is drawn for: the browser lists plans, sections and
/// elevations in a folder for each (George 2026-12-04: "sortovať výkresy
/// na profesie ... rozkliknúť a uvidím ich zoznam").
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Profession {
    Architecture,
    Structural,
    Plumbing,
    Heating,
    Ventilation,
    MedGas,
    Electrical,
    FireSafety,
    /// Another profession of annex 24 of the decree 60/2025 (BLZ, EPS,
    /// KRA…), its plans on the architecture as a blind underlay, told by
    /// the code ending their name ("1. NP BLZ", George 2026-12-09).
    Other(&'static str),
    Services,
    Coordination,
}

impl Profession {
    /// [`Profession::of`] for the view named `name`: a blind or
    /// architecture plan whose name ends in an annex 24 code other than
    /// ASR is that profession's.
    pub fn of_named(v: &creabim_core::View, name: &str) -> Self {
        let p = Self::of(v);
        if p == Profession::Architecture {
            if let Some((code, _)) = name
                .rsplit(' ')
                .next()
                .and_then(creabim_core::project::annex24)
                .filter(|(c, _)| !matches!(*c, "ASR" | "STA"))
            {
                return Profession::Other(code);
            }
        }
        p
    }

    pub fn of(v: &creabim_core::View) -> Self {
        use creabim_core::viewmodes::{Purpose, Trade};
        match Purpose::of(v) {
            Purpose::FireSafety => Profession::FireSafety,
            Purpose::Architecture | Purpose::Blind if v.fire_zones || v.fire_distances => {
                Profession::FireSafety
            }
            Purpose::Architecture | Purpose::Blind => Profession::Architecture,
            Purpose::Structural => Profession::Structural,
            Purpose::Trade(Trade::Plumbing) => Profession::Plumbing,
            Purpose::Trade(Trade::Heating) => Profession::Heating,
            Purpose::Trade(Trade::Ventilation) => Profession::Ventilation,
            Purpose::Trade(Trade::MedGas) => Profession::MedGas,
            Purpose::Trade(Trade::Electrical) => Profession::Electrical,
            Purpose::Services => Profession::Services,
            Purpose::Coordination => Profession::Coordination,
        }
    }

    /// Its key in a group's key: "views:plans:ZTI".
    pub fn key(self) -> &'static str {
        match self {
            Profession::Architecture => "ASR",
            Profession::Structural => "STA",
            Profession::Plumbing => "ZTI",
            Profession::Heating => "VYK",
            Profession::Ventilation => "VZT",
            Profession::MedGas => "MED",
            Profession::Other(code) => code,
            Profession::Electrical => "ELI",
            Profession::FireSafety => "PBS",
            Profession::Services => "TZB",
            Profession::Coordination => "KOO",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Profession::Architecture => "Architecture (ASR)",
            Profession::Structural => "Structural (STA)",
            Profession::Plumbing => "Plumbing and gas (ZTI)",
            Profession::Heating => "Heating and cooling (VYK)",
            Profession::Ventilation => "Ventilation (VZT)",
            Profession::MedGas => "Medical gases (MED)",
            Profession::Other(code) => {
                // "Bleskozvod a uzemnenie (BLZ)", once a code
                static TITLES: std::sync::Mutex<Vec<(&str, &'static str)>> =
                    std::sync::Mutex::new(vec![]);
                let mut t = TITLES.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(x) = t.iter().find(|x| x.0 == code) {
                    return x.1;
                }
                let name = creabim_core::project::annex24(code).map_or(code, |x| x.1);
                let title: &'static str = Box::leak(format!("{name} ({code})").into_boxed_str());
                t.push((code, title));
                title
            }
            Profession::Electrical => "Electrical (ELI)",
            Profession::FireSafety => "Fire safety (PBS)",
            Profession::Services => "All trades",
            Profession::Coordination => "Coordination",
        }
    }
}

/// Is a group of views listed by profession: plans, sections and
/// elevations.
pub fn by_profession(g: ViewGroup) -> bool {
    matches!(
        g,
        ViewGroup::Plans | ViewGroup::Sections | ViewGroup::Elevations
    )
}

/// A group's views by profession, in the professions' order, each in the
/// group's order.
pub fn professions(model: &Model, ids: &[ElementId]) -> Vec<(Profession, Vec<ElementId>)> {
    let mut out: Vec<(Profession, Vec<ElementId>)> = vec![];
    for id in ids {
        let Some(e) = model.get(*id) else { continue };
        let ElementKind::View(v) = &e.kind else {
            continue;
        };
        let p = Profession::of_named(v, &e.name);
        match out.iter_mut().find(|x| x.0 == p) {
            Some(x) => x.1.push(*id),
            None => out.push((p, vec![*id])),
        }
    }
    out.sort_by_key(|x| x.0);
    out
}

/// Every view of the model, grouped by kind in browser order, leaving out
/// empty groups.
pub fn view_groups(model: &Model) -> Vec<(ViewGroup, Vec<ElementId>)> {
    let mut out = vec![];
    for g in ViewGroup::ALL {
        // (manual place, name as listed, model order, id): those never
        // moved by name, alphabetically as Slovak orders words, numbers
        // by their value (George 2026-11-30)
        let mut rows: Vec<(u32, CollationKey, usize, ElementId)> = model
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match &e.kind {
                ElementKind::View(v) if ViewGroup::of_view(v) == g => Some((
                    v.browser_order.unwrap_or(u32::MAX),
                    collation_key(&crate::i18n::tr(&e.name)),
                    i,
                    e.id,
                )),
                _ => None,
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        rows.sort();
        out.push((g, rows.into_iter().map(|r| r.3).collect()));
    }
    out
}

/// A name's place in Slovak alphabetical order: see [`collation_key`].
pub type CollationKey = Vec<(u8, u64, u32)>;

/// A name's key in Slovak alphabetical order (STN 01 0181): ä, č, ch,
/// ô, š and ž letters of their own, the other accents only telling
/// otherwise equal words apart; a run of digits by its value. Each part:
/// (0 a number, 1 a letter, 2 anything else), its value or letter's
/// place, and the accent's rank.
pub fn collation_key(name: &str) -> CollationKey {
    const ORDER: &str = "aäbcčdefghijklmnoôpqrsštuvwxyzž";
    let base = |c: char| -> (char, u32) {
        match c {
            'á' => ('a', 1),
            'ď' => ('d', 1),
            'é' | 'ě' => ('e', 1),
            'í' => ('i', 1),
            'ĺ' => ('l', 1),
            'ľ' => ('l', 2),
            'ň' => ('n', 1),
            'ó' => ('o', 1),
            'ŕ' => ('r', 1),
            'ř' => ('r', 2),
            'ť' => ('t', 1),
            'ú' | 'ů' => ('u', 1),
            'ý' => ('y', 1),
            c => (c, 0),
        }
    };
    let chars: Vec<char> = name.trim().to_lowercase().chars().collect();
    let mut key = vec![];
    let mut accents = vec![];
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let mut n: u64 = 0;
            while i < chars.len() && chars[i].is_ascii_digit() {
                n = n
                    .saturating_mul(10)
                    .saturating_add(chars[i] as u64 - '0' as u64);
                i += 1;
            }
            key.push((0, n, 0));
            continue;
        }
        // "ch" after "h"
        if c == 'c' && chars.get(i + 1) == Some(&'h') {
            key.push((
                1,
                ORDER.chars().position(|x| x == 'h').unwrap_or(0) as u64 * 2 + 1,
                0,
            ));
            i += 2;
            continue;
        }
        let (b, accent) = base(c);
        match ORDER.chars().position(|x| x == b) {
            Some(p) => {
                key.push((1, p as u64 * 2, 0));
                accents.push(accent);
            }
            None => key.push((2, c as u64, 0)),
        }
        i += 1;
    }
    // the accents last: they only tell equal words apart
    key.push((3, 0, 0));
    key.extend(accents.into_iter().map(|a| (3, 0, a)));
    key
}

/// Does any view of the group have a place set by hand?
pub fn is_manual(model: &Model, group: ViewGroup) -> bool {
    model.iter().any(|e| match &e.kind {
        ElementKind::View(v) => ViewGroup::of_view(v) == group && v.browser_order.is_some(),
        _ => false,
    })
}

/// Move `moved` to just before `before` in its group (to the end with
/// `None`). Every view of the group then keeps its place by hand.
pub fn reorder(model: &Model, moved: ElementId, before: Option<ElementId>) -> Transaction {
    let mut tx = Transaction::new("Reorder views");
    let groups = view_groups(model);
    let Some((_, ids)) = groups.iter().find(|(_, ids)| ids.contains(&moved)) else {
        return tx;
    };
    if before == Some(moved) || before.is_some_and(|b| !ids.contains(&b)) {
        return tx;
    }
    let mut order: Vec<ElementId> = ids.iter().copied().filter(|id| *id != moved).collect();
    let at = before
        .and_then(|b| order.iter().position(|id| *id == b))
        .unwrap_or(order.len());
    order.insert(at, moved);
    for (i, id) in order.into_iter().enumerate() {
        tx = set_order(model, tx, id, Some(i as u32));
    }
    tx
}

/// Give a group back its automatic order.
pub fn sort_auto(model: &Model, group: ViewGroup) -> Transaction {
    let mut tx = Transaction::new(group.auto_label());
    if let Some((_, ids)) = view_groups(model).into_iter().find(|(g, _)| *g == group) {
        for id in ids {
            tx = set_order(model, tx, id, None);
        }
    }
    tx
}

fn set_order(model: &Model, tx: Transaction, id: ElementId, order: Option<u32>) -> Transaction {
    let Some(e) = model.get(id) else { return tx };
    let mut after = e.clone();
    if let ElementKind::View(v) = &mut after.kind {
        v.browser_order = order;
    }
    if after == *e {
        tx
    } else {
        tx.replace(e.clone(), after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{levels, sample::sample_house, Document, Element, View};

    fn names(model: &Model, group: ViewGroup) -> Vec<String> {
        view_groups(model)
            .into_iter()
            .find(|(g, _)| *g == group)
            .map(|(_, ids)| {
                ids.iter()
                    .map(|id| model.get(*id).unwrap().name.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn views_go_alphabetically_the_slovak_way() {
        let mut names = vec![
            "Rez 10", "Rez 2", "Čelo", "Cesta", "Chodba", "Hala", "Žabka", "Zima",
        ];
        names.sort_by_key(|n| collation_key(n));
        assert_eq!(
            names,
            ["Cesta", "Čelo", "Hala", "Chodba", "Rez 2", "Rez 10", "Zima", "Žabka"]
        );
    }

    #[test]
    fn plans_follow_their_levels_and_views_group_by_kind() {
        let mut doc = Document::from_model(sample_house());
        // a level below the others, added last: its plan still comes first
        let (tx, _, _) = levels::add(doc.model(), "Basement", -3.0, 3.0, true);
        doc.commit(tx).unwrap();
        let plans = names(doc.model(), ViewGroup::Plans);
        assert_eq!(plans.first().unwrap(), "Basement plan");
        let groups: Vec<ViewGroup> = view_groups(doc.model()).iter().map(|g| g.0).collect();
        assert_eq!(groups[0], ViewGroup::Plans);
        assert!(groups.contains(&ViewGroup::Sections) && groups.contains(&ViewGroup::Elevations));
        // nothing is in two groups
        let n: usize = view_groups(doc.model()).iter().map(|g| g.1.len()).sum();
        let views = doc
            .model()
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::View(_)))
            .count();
        assert_eq!(n, views);
    }

    #[test]
    fn a_plan_dragged_keeps_its_place_until_sorted_by_level() {
        let mut doc = Document::from_model(sample_house());
        let before = names(doc.model(), ViewGroup::Plans);
        let ids = view_groups(doc.model())[0].1.clone();
        // the last plan to the top
        let last = *ids.last().unwrap();
        doc.commit(reorder(doc.model(), last, Some(ids[0])))
            .unwrap();
        let moved = names(doc.model(), ViewGroup::Plans);
        assert_eq!(moved[0], *before.last().unwrap());
        assert!(is_manual(doc.model(), ViewGroup::Plans));
        // it survives saving: the order is in the model
        let text = serde_json::to_string(doc.model()).unwrap();
        let read: Model = serde_json::from_str(&text).unwrap();
        assert_eq!(names(&read, ViewGroup::Plans), moved);
        // a plan made now goes after the ones placed by hand
        let lvl = levels::sorted(doc.model())[0].0;
        let extra = Element::new("Extra plan", ElementKind::View(View::plan(lvl)));
        doc.commit(Transaction::new("Add").insert(extra)).unwrap();
        assert_eq!(
            names(doc.model(), ViewGroup::Plans).last().unwrap(),
            "Extra plan"
        );
        // back to the levels' order, and undo brings the hand order back
        doc.commit(sort_auto(doc.model(), ViewGroup::Plans))
            .unwrap();
        assert!(!is_manual(doc.model(), ViewGroup::Plans));
        assert_eq!(names(doc.model(), ViewGroup::Plans)[0], before[0]);
        doc.undo();
        assert_eq!(
            names(doc.model(), ViewGroup::Plans)[0],
            *before.last().unwrap()
        );
    }

    #[test]
    fn reordering_across_groups_does_nothing() {
        let doc = Document::from_model(sample_house());
        let groups = view_groups(doc.model());
        let plan = groups[0].1[0];
        let other = groups[1].1[0];
        assert!(reorder(doc.model(), plan, Some(other)).ops.is_empty());
    }

    /// Plans of one storey for architecture, a trade and the fire drawing
    /// go to folders of their own, in the professions' order (George
    /// 2026-12-04).
    #[test]
    fn plans_are_listed_by_profession() {
        use creabim_core::viewmodes::{Purpose, Trade};
        let mut model = sample_house();
        let plan = view_groups(&model)
            .into_iter()
            .find(|(g, _)| *g == ViewGroup::Plans)
            .unwrap()
            .1[0];
        let base = model.get(plan).unwrap().clone();
        let mut tx = creabim_core::Transaction::new("views");
        for (name, how) in [("ZTI", 0), ("PBS", 1), ("VYK", 2)] {
            let mut e = Element::new(format!("1. NP {name}"), base.kind.clone());
            if let ElementKind::View(v) = &mut e.kind {
                match how {
                    0 => Purpose::Trade(Trade::Plumbing).apply(v),
                    1 => Purpose::FireSafety.apply(v),
                    _ => Purpose::Trade(Trade::Heating).apply(v),
                }
            }
            tx = tx.insert(e);
        }
        tx.apply(&mut model).unwrap();
        let ids = view_groups(&model)
            .into_iter()
            .find(|(g, _)| *g == ViewGroup::Plans)
            .unwrap()
            .1;
        let by: Vec<(&str, Vec<String>)> = professions(&model, &ids)
            .into_iter()
            .map(|(p, ids)| {
                (
                    p.key(),
                    ids.iter()
                        .map(|id| model.get(*id).unwrap().name.clone())
                        .collect(),
                )
            })
            .collect();
        let keys: Vec<&str> = by.iter().map(|x| x.0).collect();
        assert_eq!(keys, ["ASR", "ZTI", "VYK", "PBS"], "{by:?}");
        assert_eq!(by[1].1, ["1. NP ZTI"]);
        assert!(by_profession(ViewGroup::Sections) && !by_profession(ViewGroup::Schedules));
    }
}
