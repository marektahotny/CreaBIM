//! The roof plan as STN drawings have it: the roof and every fold of it
//! in a thin solid line, as all else seen from above outside it or
//! standing up through it; under the roof, the load-bearing layer of the
//! outer walls and the outer columns in a thin dashed line, the
//! load-bearing board of a soffit under the overhang in a very thin one.

use crate::plan::{Pen, PlanItem};
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

/// The plan outlines of every roof face.
fn roof_faces(model: &Model) -> Vec<Vec<DVec2>> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Roof(_) if e.free.is_some() => Some(crate::freeform::seen_faces(model, e)),
            ElementKind::Roof(r) => Some(r.faces().into_iter().map(|f| f.outline).collect()),
            _ => None,
        })
        .flatten()
        .filter(|o| o.len() >= 3)
        .collect()
}

/// The parts of a–b under the roof.
fn under(faces: &[Vec<DVec2>], a: DVec2, b: DVec2) -> Vec<(DVec2, DVec2)> {
    let d = b - a;
    let mut ts = vec![0.0, 1.0];
    for f in faces {
        for i in 0..f.len() {
            let (p, q) = (f[i], f[(i + 1) % f.len()]);
            let e = q - p;
            let den = d.perp_dot(e);
            if den.abs() < 1e-12 {
                continue;
            }
            let t = (p - a).perp_dot(e) / den;
            let u = (p - a).perp_dot(d) / den;
            if (0.0..=1.0).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u) {
                ts.push(t);
            }
        }
    }
    ts.sort_by(f64::total_cmp);
    let inside = |p: DVec2| faces.iter().any(|f| creabim_core::polygon::contains(f, p));
    let mut out: Vec<(DVec2, DVec2)> = vec![];
    for w in ts.windows(2) {
        if w[1] - w[0] < 1e-9 || !inside(a + d * ((w[0] + w[1]) / 2.0)) {
            continue;
        }
        let (p, q) = (a + d * w[0], a + d * w[1]);
        match out.last_mut() {
            Some(last) if last.1.distance(p) < 1e-9 => last.1 = q,
            _ => out.push((p, q)),
        }
    }
    out
}

/// Turn a drawing seen from above into a roof plan. Only a structural
/// one (`structural`) shows the lintels and ring beams under the roof: the
/// architect's does not (George 2026-11-25).
pub fn apply(model: &Model, items: &mut Vec<PlanItem>, structural: bool) {
    let faces = roof_faces(model);
    if faces.is_empty() {
        return;
    }
    // the roof windows in its slopes, from whatever level: frame and
    // glass, seen (George 2026-12-16)
    items.retain(|it| {
        !matches!(
            model.get(it.id()).map(|e| &e.kind),
            Some(ElementKind::RoofWindow(_))
        )
    });
    for e in model.iter() {
        if let ElementKind::RoofWindow(w) = &e.kind {
            items.extend(crate::roofwindow::plan_items(model, e, w, f64::MAX));
        }
    }
    // what is seen, thin and solid
    for it in items.iter_mut() {
        let (PlanItem::Line { id, pen, .. }
        | PlanItem::Polygon { id, pen, .. }
        | PlanItem::Arc { id, pen, .. }) = it
        else {
            continue;
        };
        let building = !matches!(
            model.get(*id).map(|e| &e.kind),
            Some(ElementKind::View(_) | ElementKind::Grid(_) | ElementKind::Level(_)) | None
        );
        if building
            && matches!(
                pen,
                Pen::Cut | Pen::Projection | Pen::Hidden | Pen::Overhead
            )
        {
            *pen = Pen::Symbol;
        }
    }
    // columns and beams under it only as their load-bearing core, dashed
    // (George 2026-11-22: no insulation or render round them)
    items.retain(|it| {
        !matches!(
            model.get(it.id()).map(|e| &e.kind),
            Some(ElementKind::Column(_) | ElementKind::Beam(_))
        )
    });
    // the cores of the outer walls and the outer columns under it
    let joins = creabim_core::wall_joins(model);
    let add = |id: ElementId, a: DVec2, b: DVec2, items: &mut Vec<PlanItem>| {
        for (a, b) in under(&faces, a, b) {
            items.push(PlanItem::Line {
                id,
                pen: Pen::Hidden,
                a,
                b,
            });
        }
    };
    let levels: Vec<ElementId> = model.levels().map(|(e, _)| e.id).collect();
    for level in levels {
        for wid in crate::sitefoot::outer_walls(model, level) {
            let Some(ElementKind::Wall(w)) = model.get(wid).map(|e| &e.kind) else {
                continue;
            };
            let len = w.length();
            if w.is_arc() || len < 1e-6 {
                continue;
            }
            let d = (w.end - w.start) / len;
            let n = d.perp();
            let ends = joins.get(&wid).cloned().unwrap_or_default();
            let (s0, s1) = creabim_core::walls::core_span(model, w);
            for s in [s0, s1] {
                let at = |u: f64| w.start + d * ends.place(w, u, s, true) + n * s;
                add(wid, at(0.0), at(len), items);
            }
        }
        for e in model.iter() {
            let ElementKind::Column(c) = &e.kind else {
                continue;
            };
            // a board of a wrap or the XPS of a wall column is no core
            let board = c.piece.is_some() || c.in_wall.as_ref().is_some_and(|w| w.of.is_some());
            if board || c.level != level || crate::firezones::room_at(model, level, c.position) {
                continue;
            }
            let o = c.outline();
            for i in 0..o.len() {
                add(e.id, o[i], o[(i + 1) % o.len()], items);
            }
        }
    }
    soffit_boards(model, &faces, items);
    if !structural {
        return;
    }
    // the lintels and beams of the top storey under it, their core
    let top = model
        .levels()
        .filter(|(e, _)| {
            model
                .iter()
                .any(|x| matches!(&x.kind, ElementKind::Wall(w) if w.level == e.id))
        })
        .max_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .map(|(e, _)| e.id);
    for e in model.iter() {
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        if b.piece.is_some() || Some(b.level) != top {
            continue;
        }
        let o = b.outline();
        for i in 0..o.len() {
            add(e.id, o[i], o[(i + 1) % o.len()], items);
        }
    }
}

/// The parts of a–b no line of `by` runs along (within a millimetre).
fn uncovered(a: DVec2, b: DVec2, by: &[(DVec2, DVec2)]) -> Vec<(DVec2, DVec2)> {
    const EPS: f64 = 1e-3;
    let d = b - a;
    let len = d.length();
    if len < 1e-9 {
        return vec![];
    }
    let u = d / len;
    let mut covered: Vec<(f64, f64)> = by
        .iter()
        .filter(|(p, q)| (*p - a).perp_dot(u).abs() < EPS && (*q - a).perp_dot(u).abs() < EPS)
        .map(|(p, q)| {
            let (s, t) = ((*p - a).dot(u), (*q - a).dot(u));
            (s.min(t).max(0.0), s.max(t).min(len))
        })
        .filter(|(s, t)| t > s)
        .collect();
    covered.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out = vec![];
    let mut at = 0.0;
    for (s, t) in covered {
        if s > at + EPS {
            out.push((a + u * at, a + u * s));
        }
        at = f64::max(at, t);
    }
    if len > at + EPS {
        out.push((a + u * at, b));
    }
    out
}

/// The line of a soffit's load-bearing board: very thin, dashed.
pub const SOFFIT_BOARD: Pen = Pen::Drafted(creabim_core::LineLook {
    pen: creabim_core::LinePen::VeryThin,
    kind: creabim_core::LineType::Dashed,
});

/// The outline of each soffit's load-bearing part (its OSB board) under
/// the overhang, in a very thin dashed line (George 2026-12-10): from its
/// upright part at the eave in to the walls' core. Its layers marked
/// load-bearing; without one, the board against the trusses.
fn soffit_boards(model: &Model, faces: &[Vec<DVec2>], items: &mut Vec<PlanItem>) {
    // nothing else of it: it hangs under the roof (its fascia's top edges
    // showed through at the eave)
    items.retain(|it| {
        !matches!(
            model.get(it.id()).map(|e| &e.kind),
            Some(ElementKind::Soffit(_))
        )
    });
    // the walls' cores drawn already: where the board ends on one, its
    // line is that one
    let cores: Vec<(DVec2, DVec2)> = items
        .iter()
        .filter_map(|it| match it {
            PlanItem::Line {
                pen: Pen::Hidden,
                a,
                b,
                ..
            } => Some((*a, *b)),
            _ => None,
        })
        .collect();
    for e in model.iter() {
        let Some(s) = creabim_core::soffit::of(e) else {
            continue;
        };
        let Some(p) = s.place(model) else {
            continue;
        };
        let layers = s.layers(model);
        let structure: Vec<_> = layers
            .iter()
            .filter(|l| l.function == creabim_core::LayerFunction::Structure)
            .collect();
        // (without an assembly the soffit is one solid to the walls' face)
        let (outer, core) = if structure.is_empty() || s.assembly.is_none() {
            match layers.iter().min_by(|a, b| a.from.total_cmp(&b.from)) {
                Some(l) => (l.to, false),
                None => continue,
            }
        } else {
            (structure.iter().map(|l| l.to).fold(0.0, f64::max), true)
        };
        let out = s.inset(&p, |_| p.total - outer);
        let inn = if core {
            s.inset(&p, |k| p.core_depth[k])
        } else {
            s.inset(&p, |k| p.depth[k])
        };
        let mut lines: Vec<(DVec2, DVec2)> = vec![];
        for path in [&out, &inn] {
            lines.extend(path.windows(2).map(|w| (w[0], w[1])));
        }
        if !p.closed {
            let k = out.len().min(inn.len());
            if k >= 2 {
                lines.push((out[0], inn[0]));
                lines.push((out[k - 1], inn[k - 1]));
            }
        }
        for (a, b) in lines {
            if a.distance(b) < 1e-9 {
                continue;
            }
            for (a, b) in under(faces, a, b)
                .into_iter()
                .flat_map(|(a, b)| uncovered(a, b, &cores))
            {
                items.push(PlanItem::Line {
                    id: e.id,
                    pen: SOFFIT_BOARD,
                    a,
                    b,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use creabim_core::{ElementKind, Transaction, View};

    #[test]
    fn a_roof_plan_draws() {
        let mut m = creabim_core::starter::starter_house();
        let top = m
            .levels()
            .max_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
            .map(|(e, _)| e.id)
            .unwrap();
        let mut v = View::plan(top);
        v.graphics.range.from_above = true;
        let e = creabim_core::Element::new("Roof plan", ElementKind::View(v));
        let id = e.id;
        Transaction::new("roof").insert(e).apply(&mut m).unwrap();
        let d = crate::section::view_drawing(&m, id).unwrap();
        let dashed = d
            .items
            .iter()
            .filter(|it| {
                matches!(
                    it,
                    crate::plan::PlanItem::Line {
                        pen: crate::plan::Pen::Hidden,
                        ..
                    }
                )
            })
            .count();
        assert!(dashed >= 4, "{dashed}");
        // nothing heavy: the roof and all seen in a thin line
        assert!(!d.items.iter().any(|it| matches!(
            it,
            crate::plan::PlanItem::Line { pen: crate::plan::Pen::Cut | crate::plan::Pen::Projection, id, .. }
                | crate::plan::PlanItem::Polygon { pen: crate::plan::Pen::Cut | crate::plan::Pen::Projection, id, .. }
                if matches!(m.get(*id).map(|e| &e.kind), Some(ElementKind::Roof(_) | ElementKind::Wall(_)))
        )));
        if let Ok(dir) = std::env::var("CREABIM_ROOF_SVG") {
            std::fs::write(dir, d.to_svg(40.0)).unwrap();
        }
    }

    #[test]
    fn the_architects_roof_plan_draws_no_ring_beams_or_lintels() {
        let mut m = creabim_core::starter::starter_house();
        let (top, _) = m
            .levels()
            .max_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
            .map(|(e, l)| (e.id, l.elevation))
            .unwrap();
        // a ring beam on the top storey's walls
        let walls_level = m
            .levels()
            .filter(|(e, _)| {
                m.iter()
                    .any(|x| matches!(&x.kind, ElementKind::Wall(w) if w.level == e.id))
            })
            .max_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
            .map(|(e, _)| e.id)
            .unwrap();
        let wall = m
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Wall(w) if w.level == walls_level))
            .map(|e| e.id)
            .unwrap();
        let ring = creabim_core::masonry::ring_beam(&m, wall).unwrap();
        let ring_id = ring.id;
        let plan = |structural: bool, m: &mut creabim_core::Model| {
            let mut v = View::plan(top);
            v.graphics.range.from_above = true;
            v.structural = structural;
            let e = creabim_core::Element::new("Roof plan", ElementKind::View(v));
            let id = e.id;
            Transaction::new("roof").insert(e).apply(m).unwrap();
            id
        };
        Transaction::new("ring").insert(ring).apply(&mut m).unwrap();
        let (asr, sta) = (plan(false, &mut m), plan(true, &mut m));
        let shows = |v| {
            crate::section::view_drawing(&m, v)
                .unwrap()
                .items
                .iter()
                .any(|it| it.id() == ring_id)
        };
        assert!(!shows(asr));
        assert!(shows(sta));
    }
}
