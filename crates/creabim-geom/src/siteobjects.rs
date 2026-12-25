//! What stands on the plot (the catalogue's "Prípojky a objekty na
//! pozemku": the water meter shaft, the inspection chambers, the meter
//! pillar, the gas meter box, the pumping shaft, soakaways and retention
//! tanks) in the plans. Each is drawn by its plan symbol in the plans
//! chosen in its properties; by default in the site plans and the
//! plumbing plans of the foundations (George 2026-11-29: "chcem ju na
//! situácii osadenia a asi aj v Základy ZTI, prípadne mať možnosť si
//! vybrať, v ktorých výkresoch má byť viditeľná").

use crate::plan::PlanItem;
use creabim_core::objects::ObjectCategory;
use creabim_core::viewmodes::{DisplayMode, Trade};
use creabim_core::{Element, ElementId, ElementKind, Model, View, ViewKind};

/// Is `e` a site object (an object of the catalogue's site category)?
pub fn is_site_object(model: &Model, e: &Element) -> bool {
    matches!(e.kind, ElementKind::Object(_))
        && creabim_core::objects::type_of(model, e)
            .is_some_and(|t| t.category == ObjectCategory::Site)
}

/// The network the site object `e` is on: its own choice, else its
/// type's.
pub fn network(model: &Model, e: &Element) -> Option<creabim_core::utility::NetKind> {
    let ElementKind::Object(o) = &e.kind else {
        return None;
    };
    o.net.or_else(|| {
        creabim_core::objects::type_of(model, e)
            .and_then(|t| t.catalogue.as_deref())
            .and_then(creabim_core::catalogue::site::network)
    })
}

/// The line a site object is drawn with, paper mm: heavy where proposed,
/// thin where it is there already, as the networks are.
pub fn weight(e: &Element) -> f64 {
    match &e.kind {
        ElementKind::Object(o) if o.existing => 0.25,
        _ => 0.5,
    }
}

/// Is `v` a plan of the foundations: its plane through a footing, or its
/// level named so ("Základy")?
fn foundations(model: &Model, v: &View) -> bool {
    let ViewKind::Plan { level, cut_height } = v.kind else {
        return false;
    };
    crate::plan::is_foundation_plan(model, level, cut_height)
        || model.get(level).is_some_and(|l| {
            let n = l.name.to_lowercase();
            n.starts_with("základ") || n.starts_with("zaklad") || n.starts_with("foundation")
        })
}

/// Does a plan show the site objects when none was chosen for it: every
/// site plan, and a foundation plan drawn for the plumbing (or for all
/// the trades, or the coordination).
pub fn by_default(model: &Model, v: &View) -> bool {
    if !matches!(v.kind, ViewKind::Plan { .. }) {
        return false;
    }
    if v.graphics.range.is_site() {
        return true;
    }
    let services = DisplayMode::of(v) == DisplayMode::Services;
    services
        && (v.coordination || v.trade.is_none_or(|t| t == Trade::Plumbing))
        && foundations(model, v)
}

/// Is the site object `e` drawn in the plan `view`?
pub fn shown(model: &Model, e: &Element, view: ElementId) -> bool {
    let ElementKind::Object(o) = &e.kind else {
        return false;
    };
    match &o.drawings {
        Some(list) => list.contains(&view),
        None => match model.get(view).map(|x| &x.kind) {
            Some(ElementKind::View(v)) => by_default(model, v),
            _ => false,
        },
    }
}

/// The plans a site object may be drawn in, by name: every plan view.
pub fn plan_views(model: &Model) -> Vec<(ElementId, String)> {
    let mut out: Vec<(ElementId, String)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::View(v) if matches!(v.kind, ViewKind::Plan { .. }) => {
                Some((e.id, e.name.clone()))
            }
            _ => None,
        })
        .collect();
    // the site plans first, then by name
    out.sort_by(|a, b| {
        let site = |id: ElementId| {
            !matches!(model.get(id).map(|e| &e.kind),
                Some(ElementKind::View(v)) if v.graphics.range.is_site())
        };
        (site(a.0), &a.1).cmp(&(site(b.0), &b.1))
    });
    out
}

/// The plans the site object `e` is drawn in now (its choice, else the
/// default ones).
pub fn drawings_of(model: &Model, e: &Element) -> Vec<ElementId> {
    plan_views(model)
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| shown(model, e, *id))
        .collect()
}

/// The abbreviation the site plans write by the site object `e` (VŠ,
/// RŠ), if its type has one.
pub fn abbreviation(model: &Model, e: &Element) -> Option<&'static str> {
    if !is_site_object(model, e) {
        return None;
    }
    creabim_core::objects::type_of(model, e)
        .and_then(|t| t.catalogue.as_deref())
        .and_then(creabim_core::catalogue::site::abbreviation)
}

/// What the site plans write by the site object `e`: its abbreviation,
/// numbered among its kind where they are (R.Š.1, R.Š.2 in the order
/// they were placed).
pub fn abbreviation_text(model: &Model, e: &Element) -> Option<String> {
    let a = abbreviation(model, e)?;
    if !creabim_core::catalogue::site::numbered(a) {
        return Some(a.to_string());
    }
    let n = model
        .iter()
        .filter(|x| abbreviation(model, x) == Some(a))
        .position(|x| x.id == e.id)
        .map_or(1, |i| i + 1);
    Some(format!("{a}{n}"))
}

/// The tags writing each site object's abbreviation in the site plans it
/// is drawn in, for those not tagged yet (George 2026-12-03: "keď sú
/// osadzané do situácie, treba aby bola písomná skratka"): beside it, on
/// an opaque background, moved, sized and its background switched off
/// as any tag. Each object is tagged once; a tag taken off stays off.
pub fn tag_abbreviations(model: &Model) -> creabim_core::Transaction {
    let mut tx = creabim_core::Transaction::new("Site object abbreviations");
    let sites: Vec<ElementId> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::View(v)
                if matches!(v.kind, ViewKind::Plan { .. }) && v.graphics.range.is_site() =>
            {
                Some(e.id)
            }
            _ => None,
        })
        .collect();
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        if o.site_tagged || abbreviation(model, e).is_none() {
            continue;
        }
        let views: Vec<ElementId> = sites
            .iter()
            .copied()
            .filter(|v| shown(model, e, *v))
            .collect();
        if views.is_empty() {
            continue;
        }
        // beside its plan symbol, to the right
        let half = creabim_core::objects::type_of(model, e)
            .map(|t| {
                let (lo, hi) = t.bounds();
                (hi.x - lo.x).max(hi.y - lo.y) / 2.0
            })
            .unwrap_or(0.5);
        for v in views {
            let tagged = model
                .iter()
                .any(|t| matches!(&t.kind, ElementKind::Tag(t) if t.view == v && t.host == e.id));
            if tagged {
                continue;
            }
            let mut t = creabim_core::Tag::new(v, e.id, glam::DVec2::new(half + 0.6, 0.0));
            t.back = true;
            tx = tx.insert(Element::new("Tag", ElementKind::Tag(t)));
        }
        let mut after = e.clone();
        if let ElementKind::Object(o) = &mut after.kind {
            o.site_tagged = true;
        }
        tx = tx.replace(e.clone(), after);
    }
    tx
}

/// What an edit adds: the abbreviations of the site objects it placed.
pub fn settle(model: &Model, tx: &creabim_core::Transaction) -> creabim_core::Transaction {
    use creabim_core::Op;
    let placed = tx.ops.iter().any(|op| match op {
        Op::Insert(e) => matches!(e.kind, ElementKind::Object(_)),
        Op::Replace { after, .. } => matches!(after.kind, ElementKind::Object(_)),
        Op::Remove(_) => false,
    });
    if !placed {
        return creabim_core::Transaction::new("Site object abbreviations");
    }
    tag_abbreviations(model)
}

/// The plan drawn as `view`: what its own level's plan or its view from
/// above made of the site objects taken out, and each one chosen for it
/// drawn by its plan symbol, over the map and the terrain (a shaft lies
/// under the ground; the site plan looks down onto it).
pub fn apply(model: &Model, view: ElementId, v: &View, cut_height: f64, items: &mut Vec<PlanItem>) {
    let site: Vec<&Element> = model.iter().filter(|e| is_site_object(model, e)).collect();
    if site.is_empty() {
        return;
    }
    items.retain(|it| !site.iter().any(|e| e.id == it.id()));
    let in_site_plan = v.graphics.range.is_site();
    for e in site {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        let on = match &o.drawings {
            Some(list) => list.contains(&view),
            None => by_default(model, v),
        };
        if !on {
            continue;
        }
        let mut own = crate::objects::object_plan(model, e, cut_height);
        // the site plan: no connector discs on the map
        if in_site_plan {
            own.retain(|it| {
                !matches!(it, PlanItem::Tint { .. })
                    && !matches!(it, PlanItem::Arc { radius, .. }
                        if (*radius - crate::objects::CONNECTOR_MARK).abs() < 1e-9)
            });
        }
        // its outlines as lines, so they take the object's network colour
        // and weight; the dashed ones (what lies under the ground) in
        // 2 mm dashes with 1 mm gaps on paper
        let mm = v.scale / 1000.0;
        for it in own {
            match it {
                PlanItem::Curve {
                    id, points, dashed, ..
                } => {
                    let pieces = if dashed {
                        dash(&points, 2.0 * mm, 1.0 * mm)
                    } else {
                        vec![points]
                    };
                    for p in pieces {
                        for w in p.windows(2) {
                            items.push(PlanItem::Line {
                                id,
                                pen: crate::plan::Pen::Projection,
                                a: w[0],
                                b: w[1],
                            });
                        }
                    }
                }
                other => items.push(other),
            }
        }
        // a water meter shaft in a plan: the meter assembly it carries,
        // in the cold water's colour (George 2026-12-04)
        if !in_site_plan {
            items.extend(meter_assembly_plan(model, e, v));
        }
    }
}

/// The meter assembly in a water meter shaft as a plan draws it: the
/// pipe through the shaft and on it the symbols of TP BVS 07/2025
/// (čl. VI.5, Príloha č. 1, as the shaft's catalogue object builds it):
/// the inlet shut-off, the strainer, the meter, the outlet shut-off (KFR,
/// with a check valve and a drain), evenly along the shaft, each as long
/// as the view's valve symbols but no longer than leaves room between
/// them.
pub fn meter_assembly_plan(model: &Model, e: &Element, v: &View) -> Vec<PlanItem> {
    if !matches!(e.kind, ElementKind::Object(_)) {
        return vec![];
    }
    let is_shaft = creabim_core::objects::type_of(model, e)
        .and_then(|t| t.catalogue.as_deref())
        .is_some_and(|c| c.starts_with(creabim_core::autovalves::METER_SHAFT));
    if !is_shaft {
        return vec![];
    }
    // the assembly's axis: from the way in to the (first) way out, 0.3 m
    // outside the walls, 0.1 thick (catalogue::site)
    let Some(t) = creabim_core::objects::type_of(model, e) else {
        return vec![];
    };
    let local = creabim_core::fixture::part_connectors(t);
    let world = creabim_core::fixture::connectors(model, e);
    let (mut a, mut b) = (None, None);
    for (l, w) in local.iter().zip(&world) {
        if l.at.x < 0.0 {
            a = Some(w.at.truncate());
        } else if b.is_none() {
            b = Some(w.at.truncate());
        }
    }
    let (Some(a), Some(b)) = (a, b) else {
        return vec![];
    };
    let u = (b - a).normalize_or_zero();
    let (start, end) = (a + u * 0.4, b - u * 0.4);
    let world = |x: f64, _: f64| start + u * x;
    let (x0, x1, y) = (0.0, start.distance(end), 0.0);
    let kinds = ["uzaver", "filter", "vodomer", "kfr"];
    let step = (x1 - x0) / kinds.len() as f64;
    let paper = v.valve_mm.unwrap_or(creabim_core::VALVE_MM) / 2.0 * v.scale / 1000.0;
    let h = paper.min(step * 0.4);
    let rgb = creabim_core::mep::system("SV").map(|s| {
        let c = s.color;
        [
            ((c >> 16) & 0xff) as f32 / 255.0,
            ((c >> 8) & 0xff) as f32 / 255.0,
            (c & 0xff) as f32 / 255.0,
        ]
    });
    let mut items = vec![PlanItem::Line {
        id: e.id,
        pen: crate::plan::Pen::Symbol,
        a: world(x0, y),
        b: world(x1, y),
    }];
    for (i, k) in kinds.iter().enumerate() {
        let c = world(x0 + step * (i as f64 + 0.5), y);
        items.extend(crate::valves::symbol_items(
            e.id,
            k,
            c,
            u,
            h,
            rgb,
            !v.valve_bare,
            v.scale / 1000.0,
        ));
    }
    items
}

/// `pts` cut into dashes `dash` long with `gap` between them, the pattern
/// running on round corners.
pub fn dash(pts: &[glam::DVec2], dash: f64, gap: f64) -> Vec<Vec<glam::DVec2>> {
    if dash <= 0.0 || pts.len() < 2 {
        return vec![pts.to_vec()];
    }
    let period = dash + gap;
    // the position along the line where each point is
    let mut at = vec![0.0];
    for w in pts.windows(2) {
        at.push(at.last().unwrap() + w[0].distance(w[1]));
    }
    let total = *at.last().unwrap();
    let point = |s: f64| {
        let k = at.partition_point(|x| *x <= s).clamp(1, pts.len() - 1);
        let (s0, s1) = (at[k - 1], at[k]);
        let u = if s1 > s0 { (s - s0) / (s1 - s0) } else { 0.0 };
        pts[k - 1].lerp(pts[k], u.clamp(0.0, 1.0))
    };
    let mut out = vec![];
    let mut s0 = 0.0;
    while s0 < total {
        let s1 = (s0 + dash).min(total);
        let mut piece = vec![point(s0)];
        // the corners inside the dash
        for (k, x) in at.iter().enumerate() {
            if *x > s0 && *x < s1 {
                piece.push(pts[k]);
            }
        }
        piece.push(point(s1));
        out.push(piece);
        s0 += period;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec2;

    #[test]
    fn a_dashed_outline_is_cut_into_dashes() {
        let d = dash(&[DVec2::ZERO, DVec2::new(10.0, 0.0)], 2.0, 1.0);
        assert_eq!(d.len(), 4);
        assert!((d[0][1].x - 2.0).abs() < 1e-9);
        assert!((d[1][0].x - 3.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod tag_tests {
    use super::*;
    use creabim_core::Document;

    #[test]
    fn a_site_object_placed_in_a_site_plan_gets_its_abbreviation_once() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        // a site plan: from above, the footprint
        let mut v = creabim_core::View::plan(level);
        v.graphics.range.from_above = true;
        v.graphics.range.footprint = true;
        // as George's site plan: no furniture, doors or windows
        v.hidden
            .categories
            .push(creabim_core::visibility::Category::Objects);
        let site = Element::new("Situácia", ElementKind::View(v));
        let site_id = site.id;
        doc.commit(creabim_core::Transaction::new("site").insert(site))
            .unwrap();
        let shaft = creabim_core::catalogue::starter("starter/site-tegra-425").unwrap();
        let (tx, id) = creabim_core::objects::place(
            doc.model(),
            &shaft,
            level,
            glam::DVec2::new(20.0, 2.0),
            0.0,
        );
        doc.commit(tx).unwrap();
        let tx = tag_abbreviations(doc.model());
        doc.commit(tx).unwrap();
        let tags: Vec<_> = doc
            .model()
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Tag(t) if t.host == id))
            .cloned()
            .collect();
        assert_eq!(tags.len(), 1);
        let ElementKind::Tag(t) = &tags[0].kind else {
            unreachable!()
        };
        assert!(t.view == site_id && t.back);
        assert_eq!(crate::annotate::tag_text(doc.model(), id).0, "R.Š.1");
        // drawn in the site plan, though it hides the objects
        let d = crate::section::view_drawing(doc.model(), site_id).unwrap();
        assert!(d
            .items
            .iter()
            .any(|i| matches!(i, PlanItem::Tag { text, .. } if text == "R.Š.1")));
        // moved off, still no line back to the shaft
        let mut moved = tags[0].clone();
        if let ElementKind::Tag(t) = &mut moved.kind {
            t.offset = glam::DVec2::new(5.0, 3.0);
        }
        doc.commit(creabim_core::Transaction::new("m").replace(tags[0].clone(), moved))
            .unwrap();
        let d = crate::section::view_drawing(doc.model(), site_id).unwrap();
        assert!(d.items.iter().any(|i| matches!(i,
            PlanItem::Tag { text, anchor, at, elbow, .. }
                if text == "R.Š.1" && anchor == at && elbow.is_none())));
        // the legend writes it ahead of what it is
        let rows = crate::serviceslegend::site_objects(doc.model());
        assert!(
            rows.iter().any(|r| r.line.starts_with("R.Š. – ")),
            "{:?}",
            rows.iter().map(|r| &r.line).collect::<Vec<_>>()
        );
        // taken off, it stays off
        let tag = tags[0].clone();
        doc.commit(creabim_core::Transaction::new("off").remove_cascade(doc.model(), tag.id))
            .unwrap();
        assert!(tag_abbreviations(doc.model()).ops.is_empty());
    }
}
