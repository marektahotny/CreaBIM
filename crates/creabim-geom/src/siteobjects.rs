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
    }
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
