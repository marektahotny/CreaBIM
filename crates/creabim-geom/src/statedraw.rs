//! Elements drawn the way they are set to be, over what their drawing
//! would do by itself ([`creabim_core::display`], George 2026-12-21): the
//! real outline of one set to show that the drawing has no lines for, the
//! fill of what is seen, and the states not drawn at all left out.
//! Weights, line types and colours are the pens' ([`crate::looks`]).

use crate::looks::item_state;
use crate::plan::{Pen, PlanItem};
use crate::scene::SceneItem;
use creabim_core::display::{Display, Own, Scope, StateFill};
use creabim_core::{ElementId, Model, View, ViewKind};
use glam::{DVec2, DVec3, Vec3};
use std::collections::{HashMap, HashSet};

/// How far two heights may differ and be the same, m.
const NEAR: f64 = 0.001;

/// The outlines, in the plan `kind`, of elements set to show that nothing
/// in `items` draws: cut where the plan's cut passes through them, else as
/// they are seen, covered or over the cut. One set to show in more than
/// this view is drawn on the storeys its body passes through.
pub fn outlines(
    model: &Model,
    v: &View,
    kind: &ViewKind,
    own: &Own,
    items: &[PlanItem],
) -> Vec<PlanItem> {
    let ViewKind::Plan { level, cut_height } = kind else {
        return vec![];
    };
    if own.shown.is_empty() {
        return vec![];
    }
    let drawn: HashSet<ElementId> = items
        .iter()
        .filter(|it| !is_underlay(it))
        .map(|it| it.id())
        .collect();
    let missing: HashMap<ElementId, Scope> = own
        .shown
        .iter()
        .filter(|(id, _)| !drawn.contains(id))
        .map(|(id, s)| (*id, *s))
        .collect();
    if missing.is_empty() {
        return vec![];
    }
    let (elevation, height) = model
        .level(*level)
        .map_or((0.0, 3.0), |l| (l.elevation, l.height));
    let above = v.graphics.range.from_above;
    let scene = crate::scene::shared_scene(model);
    let scene: Vec<&SceneItem> = scene
        .iter()
        .filter(|i| !i.ghost && !i.is_lining())
        .collect();
    let mut out = vec![];
    for i in scene.iter() {
        let (Some(scope), Some((lo, hi))) = (missing.get(&i.id), i.mesh.bounds()) else {
            continue;
        };
        let (lo, hi) = (lo.as_dvec3(), hi.as_dvec3());
        let storey = match scope {
            Scope::View => false,
            Scope::Drawing(k) => k.is_storey(),
            // a roof or site plan shows what is set for it by name
            Scope::Everywhere if above => continue,
            Scope::Everywhere => true,
        };
        if storey && (hi.z <= elevation + NEAR || lo.z >= elevation + height - NEAR) {
            continue;
        }
        let cut = if above {
            hi.z + 1.0
        } else {
            elevation + cut_height
        };
        if lo.z >= cut - NEAR {
            crate::parts::edges_flat(i, Pen::Overhead, &mut out, 0.995);
        } else if hi.z <= cut && covered(&scene, i, if above { f64::MAX } else { cut }) {
            crate::parts::edges_flat(i, Pen::Hidden, &mut out, 0.995);
        } else {
            crate::plan::sliced_plan(model, i, cut, &mut out);
        }
    }
    out
}

fn is_underlay(it: &PlanItem) -> bool {
    matches!(
        it,
        PlanItem::Line {
            pen: Pen::Underlay,
            ..
        } | PlanItem::Polygon {
            pen: Pen::Underlay,
            ..
        } | PlanItem::Arc {
            pen: Pen::Underlay,
            ..
        }
    )
}

/// Does something lie over the middle of `item`, under height `top`?
fn covered(scene: &[&SceneItem], item: &SceneItem, top: f64) -> bool {
    let Some((lo, hi)) = item.mesh.bounds() else {
        return false;
    };
    let mid = ((lo + hi) * 0.5).as_dvec3().truncate();
    let hi = hi.z as f64;
    scene.iter().filter(|s| s.id != item.id).any(|s| {
        let Some((a, b)) = s.mesh.bounds() else {
            return false;
        };
        let (a, b) = (a.as_dvec3(), b.as_dvec3());
        if b.z <= hi + NEAR || mid.x < a.x || mid.x > b.x || mid.y < a.y || mid.y > b.y {
            return false;
        }
        s.mesh.indices.chunks_exact(3).any(|t| {
            let p = |k: usize| Vec3::from(s.mesh.positions[t[k] as usize]).as_dvec3();
            height_at([p(0), p(1), p(2)], mid).is_some_and(|z| z > hi + NEAR && z < top)
        })
    })
}

/// The height of a triangle over the plan point `p`, if it is over it.
fn height_at(t: [DVec3; 3], p: DVec2) -> Option<f64> {
    let (a, b, c) = (t[0].truncate(), t[1].truncate(), t[2].truncate());
    let area = (b - a).perp_dot(c - a);
    if area.abs() < 1e-12 {
        return None;
    }
    let u = (b - p).perp_dot(c - p) / area;
    let w = (c - p).perp_dot(a - p) / area;
    let k = 1.0 - u - w;
    (u >= 0.0 && w >= 0.0 && k >= 0.0).then(|| t[0].z * u + t[1].z * w + t[2].z * k)
}

/// Leave out of `items` the states set not to be drawn.
pub fn leave_out(items: &mut Vec<PlanItem>, looks: &HashMap<ElementId, Display>) {
    if looks.is_empty() {
        return;
    }
    items.retain(|it| {
        !looks
            .get(&it.id())
            .is_some_and(|l| item_state(it).is_some_and(|s| l.state(s).hidden()))
    });
}

/// The fills set for what is seen under or behind the cut: each element's
/// surfaces the view sees, in the colour chosen, to lie under the lines.
pub fn fills(
    model: &Model,
    v: &View,
    kind: &ViewKind,
    items: &[PlanItem],
    looks: &HashMap<ElementId, Display>,
) -> Vec<PlanItem> {
    let mut wanted: Vec<(ElementId, [f32; 3])> = looks
        .iter()
        .filter_map(|(id, l)| match l.visible.fill {
            Some(StateFill::Colour(c)) if !l.visible.hidden() => Some((*id, c.0)),
            _ => None,
        })
        .collect();
    if wanted.is_empty() {
        return vec![];
    }
    // only what this drawing shows so
    let seen: HashSet<ElementId> = items
        .iter()
        .filter(|it| item_state(it) == Some(creabim_core::display::LineState::Visible))
        .map(|it| it.id())
        .collect();
    wanted.retain(|(id, _)| seen.contains(id));
    if wanted.is_empty() {
        return vec![];
    }
    wanted.sort_by_key(|w| w.0);
    // each in a colour no material has, to tell them apart after
    let tag = |n: usize| [2.0 + n as f32, 0.0, 0.0];
    let numbers: HashMap<ElementId, usize> =
        wanted.iter().enumerate().map(|(n, w)| (w.0, n)).collect();
    let scene: Vec<SceneItem> = crate::scene::shared_scene(model)
        .iter()
        .filter(|i| !i.ghost && !i.is_lining())
        .map(|i| SceneItem {
            color: numbers.get(&i.id).map_or([1.0; 3], |n| tag(*n)),
            ..i.clone()
        })
        .collect();
    let surfaces =
        |project: &(dyn Fn(DVec3) -> DVec3 + Sync), depth: f64, crop: Option<(f64, f64)>| {
            crate::sunshade::surfaces(
                &scene,
                &|_| false,
                project,
                depth,
                crop,
                None,
                crate::sunshade::SurfaceFill::Material { wash: 0.0 },
            )
        };
    let mut found = vec![];
    match kind {
        ViewKind::Plan { level, cut_height } => {
            let z = model.level(*level).map_or(0.0, |l| l.elevation);
            let heights = |mine: bool| {
                scene
                    .iter()
                    .filter(|i| !mine || numbers.contains_key(&i.id))
                    .filter_map(|i| i.mesh.bounds())
                    .fold((f64::MAX, f64::MIN), |(lo, hi), (a, b)| {
                        (lo.min(a.z as f64), hi.max(b.z as f64))
                    })
            };
            let top = if v.graphics.range.from_above {
                crate::ranges::from_above_span(model, v, *level, *cut_height).0
            } else {
                z + cut_height
            };
            let depth = top - heights(true).0 + 0.01;
            if depth > 0.0 {
                let project = |p: DVec3| DVec3::new(p.x, p.y, top - p.z);
                found = surfaces(&project, depth, None);
            }
        }
        ViewKind::Section {
            start, end, depth, ..
        } => {
            let frame = crate::section::SectionFrame::new(*start, *end, *depth);
            for (from, to, aside) in v.line.stretches(start.distance(*end)) {
                let frame = crate::section::SectionFrame {
                    origin: frame.origin + frame.look * aside,
                    ..frame
                };
                let project = |p: DVec3| frame.project(p);
                found.extend(surfaces(&project, frame.depth, Some((from, to))));
            }
        }
        ViewKind::Axonometric { azimuth, altitude } => {
            let frame = crate::section::AxoFrame::new(model, *azimuth, *altitude);
            let project = |p: DVec3| frame.project(p);
            found = surfaces(&project, frame.radius * 2.0, None);
        }
        ViewKind::Schedule { .. } => {}
    }
    found
        .into_iter()
        .filter_map(|it| match it {
            PlanItem::Shade { points, rgb, .. } if rgb[0] >= 2.0 => {
                let (id, rgb) = *wanted.get((rgb[0] - 2.0).round() as usize)?;
                Some(PlanItem::Shade { id, points, rgb })
            }
            _ => None,
        })
        .collect()
}

/// Lay `fills` under the linework of `items`, over a shaded image and the
/// rooms' and surfaces' colours.
pub fn lay_under(items: &mut Vec<PlanItem>, fills: Vec<PlanItem>) {
    let at = items
        .iter()
        .take_while(|it| {
            matches!(
                it,
                PlanItem::Image { .. } | PlanItem::Shade { .. } | PlanItem::Room { .. }
            )
        })
        .count();
    items.splice(at..at, fills);
}
