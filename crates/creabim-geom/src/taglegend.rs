//! The tags of a drawing in the legend of materials beside it (George
//! 2026-12-30: "ak dam do podorysu nejaku znacku, mala by ta znacka ist aj
//! do legendy materialov a vedla nej popis, ktory sa bude dat ... vybrat"):
//! each tag as the drawing shows it, with a description picked for what it
//! marks. Tags that read the same on the same kind of element are one row:
//! what is set on one of them holds for all.

use crate::annotation::TextLook;
use crate::tagfields::value;
use creabim_core::tagfield::TagField;
use creabim_core::visibility::ViewHidden;
use creabim_core::words::tr;
use creabim_core::{Element, ElementId, ElementKind, Model, OpeningKind, Tag, TagLegend, ViewKind};

/// A tag's row of the legend.
#[derive(Clone, Debug)]
pub struct Row {
    /// The first tag it stands for.
    pub tag: ElementId,
    /// What the tag reads, and whether in a circle.
    pub mark: String,
    pub round: bool,
    pub look: TextLook,
    pub words: String,
    /// Is it listed, or left out?
    pub on: bool,
}

/// Can a legend list tag `t`? Not a room's (the legend of rooms), nor the
/// labels and tables the program writes.
pub fn can_list(model: &Model, t: &Tag) -> bool {
    !(t.ufh || t.underside || t.top || t.labels_penetration(model))
        && model
            .get(t.host)
            .is_some_and(|h| !matches!(h.kind, ElementKind::Room(_)))
}

/// Is a tag on `host` listed unless said otherwise? What has a list of its
/// own is not: doors and windows, sheet-metal work, lintels and ring
/// beams, the timbers of a roof.
fn usually_listed(model: &Model, host: &Element) -> bool {
    if creabim_core::framing::of(host).is_some() {
        return false;
    }
    match &host.kind {
        ElementKind::Opening(o) => !matches!(o.kind, OpeningKind::Door | OpeningKind::Window),
        ElementKind::Flashing(_) | ElementKind::RoofWindow(_) => false,
        ElementKind::Beam(_) => crate::structural::beam_mark(model, host.id).is_none(),
        _ => true,
    }
}

/// What makes tags one row: what they read, on which kind of element.
type Key = (String, std::mem::Discriminant<ElementKind>);

fn key(model: &Model, t: &Tag) -> Option<Key> {
    if !can_list(model, t) {
        return None;
    }
    let mark = crate::annotate::tag_reads(model, t).0;
    (!mark.trim().is_empty()).then_some(())?;
    Some((mark, std::mem::discriminant(&model.get(t.host)?.kind)))
}

/// The other tags of the row tag `id` stands in, in every drawing.
pub fn siblings(model: &Model, id: ElementId) -> Vec<ElementId> {
    let Some(ElementKind::Tag(t)) = model.get(id).map(|e| &e.kind) else {
        return vec![];
    };
    let Some(k) = key(model, t) else {
        return vec![];
    };
    let kind = k.1;
    model
        .iter()
        .filter(|e| e.id != id)
        .filter(|e| match &e.kind {
            // (its kind first: reading every tag costs more)
            ElementKind::Tag(x) => {
                model
                    .get(x.host)
                    .is_some_and(|h| std::mem::discriminant(&h.kind) == kind)
                    && key(model, x).as_ref() == Some(&k)
            }
            _ => false,
        })
        .map(|e| e.id)
        .collect()
}

/// How the legend lists tag `id`: its own setting, else that of a tag of
/// the same row, else as its kind of element usually is.
pub fn setting(model: &Model, id: ElementId) -> TagLegend {
    let Some(ElementKind::Tag(t)) = model.get(id).map(|e| &e.kind) else {
        return TagLegend::default();
    };
    if let Some(l) = &t.legend {
        return l.clone();
    }
    let of = |s: &ElementId| match model.get(*s).map(|e| &e.kind) {
        Some(ElementKind::Tag(x)) => x.legend.clone(),
        _ => None,
    };
    siblings(model, id)
        .iter()
        .find_map(of)
        .unwrap_or_else(|| usual(model, t))
}

fn usual(model: &Model, t: &Tag) -> TagLegend {
    TagLegend {
        on: model.get(t.host).is_some_and(|h| usually_listed(model, h)),
        ..TagLegend::default()
    }
}

/// Set how tag `id`, with every tag of its row, is listed.
pub fn set(model: &Model, id: ElementId, legend: &TagLegend) -> creabim_core::Transaction {
    let mut tx = creabim_core::Transaction::new("Tag in the legend of materials");
    for i in std::iter::once(id).chain(siblings(model, id)) {
        let Some(e) = model.get(i) else { continue };
        let mut now = e.clone();
        if let ElementKind::Tag(t) = &mut now.kind {
            t.legend = Some(legend.clone());
        }
        if now != *e {
            tx = tx.replace(e.clone(), now);
        }
    }
    tx
}

/// What describes `host` when nothing is picked: a chimney with its flues
/// and size, a layered element by its build-up, a product by its kind,
/// anything else by its name; with its material or size where that only
/// repeats the tag, `mark`.
pub fn usual_words(model: &Model, host: ElementId, mark: &str) -> String {
    let Some(e) = model.get(host) else {
        return String::new();
    };
    let one = |s: String| s.split('\n').collect::<Vec<_>>().join(", ");
    let v = |f| value(model, e, f).map(one);
    let same = |s: &String| s.trim().to_lowercase() == mark.trim().to_lowercase();
    let first = match &e.kind {
        ElementKind::Part(p) if p.chimney.is_some() && !p.void => {
            return one(crate::tagfields::usual(model, e));
        }
        ElementKind::Valve(_) | ElementKind::Flashing(_) | ElementKind::Fence(_) => {
            v(TagField::Type)
        }
        _ => creabim_core::assembly_of(model, e).map(|(a, _)| tr(a.name.trim())),
    }
    .filter(|s| !s.trim().is_empty())
    .or_else(|| v(TagField::Name))
    .unwrap_or_default();
    if !same(&first) {
        return first;
    }
    match [TagField::Type, TagField::Material, TagField::Size]
        .into_iter()
        .filter_map(v)
        .find(|s| !same(s))
    {
        Some(more) => format!("{first}, {more}"),
        None => first,
    }
}

/// The description a row of `legend` writes for `host`, whose tag reads
/// `mark`: the designer's words, then the parameters picked.
pub fn words(model: &Model, host: ElementId, mark: &str, legend: &TagLegend) -> String {
    let mut out: Vec<String> = vec![];
    if !legend.words.trim().is_empty() {
        out.push(legend.words.trim().to_string());
    }
    if let Some(e) = model.get(host) {
        for f in &legend.shows {
            if let Some(v) = value(model, e, *f) {
                out.push(v.split('\n').collect::<Vec<_>>().join(", "));
            }
        }
    }
    if out.is_empty() {
        return usual_words(model, host, mark);
    }
    out.join(", ")
}

/// The drawings whose tags the legend `view` lists: those on its sheets;
/// placed on none, the architect's plans of the storey it is of.
fn drawings(model: &Model, view: ElementId) -> Vec<ElementId> {
    let of = |id: ElementId| match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => Some(v),
        _ => None,
    };
    let sheets = crate::matlegend::sheets_of(model, view);
    let mut out: Vec<ElementId> = vec![];
    if sheets.is_empty() {
        let Some(level) = of(view).and_then(|v| v.of_level) else {
            return out;
        };
        out.extend(model.iter().filter_map(|e| {
            let ElementKind::View(v) = &e.kind else {
                return None;
            };
            (matches!(v.kind, ViewKind::Plan { level: l, .. } if l == level)
                && !v.ceiling_plan
                && v.trade.is_none()
                && !v.structural
                && v.callout.is_none()
                && v.graphics.range.is_storey())
            .then_some(e.id)
        }));
        return out;
    }
    for e in model.iter() {
        if let ElementKind::Viewport(vp) = &e.kind {
            if sheets.contains(&vp.sheet)
                && !out.contains(&vp.view)
                && of(vp.view).is_some_and(|v| !matches!(v.kind, ViewKind::Schedule { .. }))
            {
                out.push(vp.view);
            }
        }
    }
    out
}

/// Every row the legend `view` can have for the tags of the drawings
/// beside it, those left out too, by what they read.
pub fn candidates(model: &Model, view: ElementId) -> Vec<Row> {
    let views = drawings(model, view);
    if views.is_empty() {
        return vec![];
    }
    // what is set for a row, by any of its tags
    let mut set: std::collections::HashMap<Key, TagLegend> = Default::default();
    let mut shown: Vec<(ElementId, &Tag, Key)> = vec![];
    let hidden: std::collections::HashMap<ElementId, _> = views
        .iter()
        .filter_map(|id| match &model.get(*id)?.kind {
            ElementKind::View(v) => Some((*id, ViewHidden::left_out(model, v))),
            _ => None,
        })
        .collect();
    for e in model.iter() {
        let ElementKind::Tag(t) = &e.kind else {
            continue;
        };
        let here = hidden.get(&t.view).is_some_and(|h| !h.contains(&e.id));
        if !here && t.legend.is_none() {
            continue;
        }
        let Some(k) = key(model, t) else { continue };
        if let Some(l) = &t.legend {
            set.entry(k.clone()).or_insert_with(|| l.clone());
        }
        if here {
            shown.push((e.id, t, k));
        }
    }
    let mut out: Vec<Row> = vec![];
    for (id, t, k) in shown {
        let l = t
            .legend
            .clone()
            .or_else(|| set.get(&k).cloned())
            .unwrap_or_else(|| usual(model, t));
        let words = words(model, t.host, &k.0, &l);
        if out.iter().any(|r| r.mark == k.0 && r.words == words) {
            continue;
        }
        let round = crate::annotate::tag_reads(model, t).1;
        out.push(Row {
            tag: id,
            mark: k.0,
            round,
            look: crate::annotate::tag_look(model, t).look,
            words,
            on: l.on,
        });
    }
    out.sort_by(|a, b| (natural(&a.mark), &a.words).cmp(&(natural(&b.mark), &b.words)));
    out
}

/// The rows the legend `view` writes.
pub fn rows(model: &Model, view: ElementId) -> Vec<Row> {
    let mut all = candidates(model, view);
    all.retain(|r| r.on);
    all
}

/// A mark to sort by: P2 before P10.
fn natural(s: &str) -> (String, u64, String) {
    let at = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let digits: String = s[at..].chars().take_while(char::is_ascii_digit).collect();
    (
        s[..at].to_lowercase(),
        digits.parse().unwrap_or(0),
        s.to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{ScheduleCategory, Sheet, Transaction, View};
    use glam::DVec2;

    fn add(m: &mut Model, name: &str, kind: ElementKind) -> ElementId {
        let e = Element::new(name, kind);
        let id = e.id;
        Transaction::new("t").insert(e).apply(m).unwrap();
        id
    }

    /// The starter house with a plan and a legend of materials on one
    /// sheet, two of its walls marked the same.
    fn house() -> (Model, ElementId, ElementId, Vec<ElementId>) {
        let mut m = creabim_core::starter::starter_house();
        let level = creabim_core::levels::sorted(&m)[0].0;
        let plan = add(&mut m, "Plan", ElementKind::View(View::plan(level)));
        let legend = add(
            &mut m,
            "Legend",
            ElementKind::View(View::schedule(ScheduleCategory::MaterialLegend)),
        );
        let sheet = add(&mut m, "Sheet", ElementKind::Sheet(Sheet::a("T1", "A3")));
        for v in [plan, legend] {
            let vp = crate::sheet::new_viewport(&m, sheet, v, DVec2::ZERO);
            add(&mut m, "Viewport", ElementKind::Viewport(vp));
        }
        let hosts: Vec<Element> = m
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Wall(_)))
            .take(2)
            .cloned()
            .collect();
        for h in &hosts {
            let mut now = h.clone();
            now.mark = Some("K.T.".into());
            Transaction::new("t")
                .replace(h.clone(), now)
                .apply(&mut m)
                .unwrap();
        }
        (m, plan, legend, hosts.iter().map(|h| h.id).collect())
    }

    fn tag(m: &mut Model, view: ElementId, host: ElementId) -> ElementId {
        add(
            m,
            "Tag",
            ElementKind::Tag(Tag::new(view, host, DVec2::new(1.0, 1.0))),
        )
    }

    #[test]
    fn a_tag_in_the_plan_gives_the_legend_its_row_with_the_words_picked() {
        let (mut m, plan, legend, hosts) = house();
        assert!(rows(&m, legend).is_empty());
        let a = tag(&mut m, plan, hosts[0]);
        let r = rows(&m, legend);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].mark, "K.T.");
        assert!(!r[0].words.is_empty());
        // its words, then its thickness
        let l = TagLegend {
            on: true,
            words: "Obvodová stena".into(),
            shows: vec![TagField::Thickness],
        };
        set(&m, a, &l).apply(&mut m).unwrap();
        let host = m.get(hosts[0]).unwrap();
        let t = value(&m, host, TagField::Thickness).unwrap();
        assert_eq!(rows(&m, legend)[0].words, format!("Obvodová stena, {t}"));
        // drawn as a tag in the legend
        let d = crate::section::view_drawing(&m, legend).unwrap();
        assert!(d
            .items
            .iter()
            .any(|i| matches!(i, crate::plan::PlanItem::Tag { text, .. } if text == "K.T.")));
    }

    #[test]
    fn tags_that_read_the_same_are_one_row_set_together() {
        let (mut m, plan, legend, hosts) = house();
        let a = tag(&mut m, plan, hosts[0]);
        let own = TagLegend {
            on: true,
            words: "Own".into(),
            shows: vec![],
        };
        set(&m, a, &own).apply(&mut m).unwrap();
        // one placed later goes by the row's setting
        let b = tag(&mut m, plan, hosts[1]);
        assert_eq!(setting(&m, b), own);
        assert_eq!(rows(&m, legend).len(), 1);
        // left out by either, the row is gone, and offered still
        let off = TagLegend { on: false, ..own };
        set(&m, b, &off).apply(&mut m).unwrap();
        assert!(rows(&m, legend).is_empty());
        assert_eq!(candidates(&m, legend).len(), 1);
        // a project saved before opens with the usual setting
        let json = serde_json::to_string(&Tag::new(plan, hosts[0], DVec2::ZERO)).unwrap();
        assert!(!json.contains("legend"));
    }

    #[test]
    fn doors_and_windows_are_listed_only_when_asked_and_hidden_tags_never() {
        let (mut m, plan, legend, hosts) = house();
        let door = m
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Door))
            .unwrap()
            .id;
        let d = tag(&mut m, plan, door);
        assert!(rows(&m, legend).is_empty());
        let l = TagLegend {
            on: true,
            ..TagLegend::default()
        };
        set(&m, d, &l).apply(&mut m).unwrap();
        assert_eq!(rows(&m, legend).len(), 1);
        // a tag hidden in the plan is not in the legend
        let a = tag(&mut m, plan, hosts[0]);
        assert_eq!(rows(&m, legend).len(), 2);
        let was = m.get(plan).unwrap().clone();
        let mut now = was.clone();
        if let ElementKind::View(v) = &mut now.kind {
            v.hidden.elements.push(a);
        }
        Transaction::new("t")
            .replace(was, now)
            .apply(&mut m)
            .unwrap();
        assert_eq!(rows(&m, legend).len(), 1);
    }
}
