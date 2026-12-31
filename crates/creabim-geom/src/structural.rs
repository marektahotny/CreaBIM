//! What the structural drawing (Statika) writes over its plan and its
//! lists: each lintel's outline over its opening with its position and
//! underside (`P1`, `SH=+2,400`), each ring beam's outline with its
//! position (`V1`), as the office's "výkres tvaru" (George 2026-11-23);
//! and the lists of lintels and ring beams by position.

use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem};
use creabim_core::structural::{self, LintelPosition, RingPosition};
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

fn comma(v: f64, places: usize) -> String {
    let s = format!("{v:.places$}");
    // an empty sum is -0 and a tiny minus rounds to it: never "-0,000"
    let s = match s.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_string(),
        _ => s,
    };
    s.replace('.', ",")
}

/// A height above ±0,000 as a drawing writes it: `+2,400`.
fn level_text(z: f64) -> String {
    let s = comma(z.abs(), 3);
    if z < -5e-4 {
        format!("-{s}")
    } else {
        format!("+{s}")
    }
}

/// The insulation laid into each ring beam's and cast lintel's formwork
/// (XPS, VELOX boards), by the beam it lines: part of the beam's shape
/// (see [`creabim_core::wrap::in_formwork`]).
fn formwork_pieces(model: &Model) -> std::collections::HashMap<ElementId, Vec<DVec2>> {
    let mut out: std::collections::HashMap<ElementId, Vec<DVec2>> = Default::default();
    for e in model.iter() {
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        let Some(p) = b.piece else { continue };
        if creabim_core::wrap::in_formwork(model, e) {
            out.entry(p.host).or_default().extend(b.outline());
        }
    }
    out
}

/// Beam `b` (`id`) seen from above as one body with the insulation laid
/// into its formwork: the outline round both, no line between the
/// concrete and the boards (George 2026-12-09: "kreslíš vence aj preklady
/// obrysom aj spolu so zateplením, berie sa to ako vložené do debnenia,
/// takže je to súčasť venca").
fn with_formwork(
    id: ElementId,
    b: &creabim_core::Beam,
    pieces: &std::collections::HashMap<ElementId, Vec<DVec2>>,
) -> Vec<DVec2> {
    let pts = b.outline();
    let Some(more) = pieces.get(&id) else {
        return pts;
    };
    let d = (b.end - b.start).normalize_or_zero();
    let n = d.perp();
    if d == DVec2::ZERO {
        return pts;
    }
    let o = b.start;
    let (mut a0, mut a1, mut c0, mut c1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for q in pts.iter().chain(more) {
        let (a, c) = ((*q - o).dot(d), (*q - o).dot(n));
        a0 = a0.min(a);
        a1 = a1.max(a);
        c0 = c0.min(c);
        c1 = c1.max(c);
    }
    let at = |a: f64, c: f64| o + d * a + n * c;
    vec![at(a0, c0), at(a1, c0), at(a1, c1), at(a0, c1)]
}

fn outline(id: ElementId, pts: &[DVec2], out: &mut Vec<PlanItem>) {
    for k in 0..pts.len() {
        out.push(PlanItem::Line {
            id,
            pen: Pen::Overhead,
            a: pts[k],
            b: pts[(k + 1) % pts.len()],
        });
    }
}

/// The middle of the walls of `level` (of their ends' bounds).
fn walls_centre(model: &Model, level: ElementId) -> Option<DVec2> {
    let (mut lo, mut hi) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
    for e in model.iter() {
        if let ElementKind::Wall(w) = &e.kind {
            if w.level == level {
                for q in [w.start, w.end] {
                    lo = lo.min(q);
                    hi = hi.max(q);
                }
            }
        }
    }
    (lo.x <= hi.x).then(|| (lo + hi) / 2.0)
}

/// The side of a lintel's wall its text goes on: the inside, and how far
/// from the lintel's middle the wall's face is.
fn inside_of(model: &Model, b: &creabim_core::Beam, mid: DVec2) -> (DVec2, f64) {
    let d = (b.end - b.start).normalize_or_zero();
    b.lintel
        .as_ref()
        .and_then(|l| l.opening)
        .and_then(|o| match model.get(o).map(|e| &e.kind) {
            Some(ElementKind::Opening(op)) => match model.get(op.host).map(|e| &e.kind) {
                Some(ElementKind::Wall(w)) => {
                    let left = w.direction().perp();
                    let inside = if w.flip { -left } else { left };
                    let centre =
                        (w.start + w.direction() * (op.offset + op.width / 2.0)).dot(inside);
                    Some((inside, centre + w.thickness / 2.0 - mid.dot(inside)))
                }
                _ => None,
            },
            _ => None,
        })
        .unwrap_or((d.perp(), b.width / 2.0))
}

/// The marks of the structural plan of `level`, `mm` drawing units a
/// paper millimetre.
pub fn plan_marks(model: &Model, level: ElementId, mm: f64) -> Vec<PlanItem> {
    let mut out = vec![];
    let beam = |id: &ElementId| match model.get(*id).map(|e| &e.kind) {
        Some(ElementKind::Beam(b)) => Some(b),
        _ => None,
    };
    let pieces = formwork_pieces(model);
    for p in structural::lintel_positions(model) {
        for ids in &p.groups {
            let beams: Vec<&creabim_core::Beam> = ids.iter().filter_map(beam).collect();
            let Some(first) = beams.first() else { continue };
            if first.level != level {
                continue;
            }
            let cast = structural::is_cast(model, &p);
            for (id, b) in ids.iter().zip(&beams) {
                let pts = with_formwork(*id, b, &pieces);
                if cast {
                    // a reinforced concrete lintel: its outline and one
                    // line corner to corner, very thin dashed (George
                    // 2026-12-10: "železobetónové preklady majú krížom
                    // veľmi tenkú čiarkovanú čiaru")
                    let pen = Pen::Drafted(VERY_THIN_DASHED);
                    for k in 0..pts.len() {
                        out.push(PlanItem::Line {
                            id: *id,
                            pen,
                            a: pts[k],
                            b: pts[(k + 1) % pts.len()],
                        });
                    }
                    if pts.len() == 4 {
                        out.push(PlanItem::Line {
                            id: *id,
                            pen,
                            a: pts[0],
                            b: pts[2],
                        });
                    }
                } else {
                    outline(*id, &pts, &mut out);
                }
            }
            let mid = beams
                .iter()
                .map(|b| (b.start + b.end) / 2.0)
                .fold(DVec2::ZERO, |a, x| a + x)
                / beams.len() as f64;
            let (mut side, half_wall) = inside_of(model, first, mid);
            // an RC beam between supports (a porch's): its mark on the
            // side away from the building, clear of the columns' marks
            // inside the porch
            if first.lintel.is_none() {
                if let Some(c) = walls_centre(model, level) {
                    if (mid - c).dot(side) < 0.0 {
                        side = -side;
                    }
                }
            }
            let sh = format!("SH={}", level_text(p.underside));
            // the mark over its underside, upright on the sheet whichever
            // way the wall runs, the pair clear of the wall's face on its
            // inside (George 2026-11-24: on a wall up the sheet the two
            // were written over each other), or where it was dragged to
            let wide = |t: &str, size: f64| t.chars().count() as f64 * size * 0.72;
            let half = DVec2::new(
                wide(&p.mark, 2.5).max(wide(&sh, 1.8)) / 2.0,
                (1.25 + 3.5 + 0.9) / 2.0,
            ) * mm;
            let reach = half.x * side.x.abs() + half.y * side.y.abs();
            let dragged = model.get(ids[0]).and_then(|e| match &e.kind {
                ElementKind::Beam(b) => match &b.lintel {
                    Some(l) => l.mark_at,
                    None => b.mark_at,
                },
                _ => None,
            });
            let block = mid + side * (half_wall + 2.5 * mm + reach);
            let at = block + DVec2::new(0.0, half.y - 1.25 * mm) + dragged.unwrap_or(DVec2::ZERO);
            out.push(PlanItem::Text {
                id: ids[0],
                at,
                text: p.mark.clone(),
                size: 2.5,
                align: Anchor::Middle,
                mm,
                rgb: None,
                bold: true,
            });
            out.push(PlanItem::Text {
                id: ids[0],
                at: at - DVec2::new(0.0, 3.5 * mm),
                text: sh,
                size: 1.8,
                align: Anchor::Middle,
                mm,
                rgb: None,
                bold: false,
            });
        }
    }
    for p in structural::ring_positions(model) {
        for id in &p.beams {
            let Some(b) = beam(id) else { continue };
            if b.level != level {
                continue;
            }
            // its position is written on the chain along its wall; the
            // beam drawn whole, seen from above on the core of its wall,
            // as the office's "výkres tvaru" draws it
            let pts = with_formwork(*id, b, &pieces);
            for (k, a) in pts.iter().enumerate() {
                out.push(PlanItem::Line {
                    id: *id,
                    pen: Pen::Cut,
                    a: *a,
                    b: pts[(k + 1) % pts.len()],
                });
            }
        }
    }
    out
}

/// A very thin dashed line: a reinforced concrete lintel in the
/// structural plan.
const VERY_THIN_DASHED: creabim_core::LineLook = creabim_core::LineLook {
    pen: creabim_core::LinePen::VeryThin,
    kind: creabim_core::LineType::Dashed,
};

/// The structural plan's own line weights (George 2026-12-10, after the
/// office's drawing: walls very thick, the opening very thin): each
/// opening in a wall drawn across it along the wall's faces by a very
/// thin solid line, from jamb to jamb; a column standing on its own (not
/// in a wall) outlined very thick.
pub fn sta_lines(model: &Model, level: ElementId, items: &mut Vec<PlanItem>) {
    let very_thin = Pen::Drafted(creabim_core::LineLook {
        pen: creabim_core::LinePen::VeryThin,
        kind: creabim_core::LineType::Solid,
    });
    let very_thick = Pen::Drafted(creabim_core::LineLook {
        pen: creabim_core::LinePen::VeryThick,
        kind: creabim_core::LineType::Solid,
    });
    // a column on its own: its outline very thick
    let free_column = |id: ElementId| match model.get(id) {
        Some(e) => match &e.kind {
            ElementKind::Column(c) => {
                c.in_wall.is_none()
                    && c.framing.is_none()
                    && creabim_core::wrap::piece_of(e).is_none()
            }
            _ => false,
        },
        None => false,
    };
    for it in items.iter_mut() {
        if let PlanItem::Line { id, pen, .. } = it {
            if matches!(pen, Pen::Cut | Pen::Projection) && free_column(*id) {
                *pen = very_thick;
            }
        }
    }
    // the openings: the jambs the wall's cut leaves, joined face to face
    let mut add = vec![];
    let mut faces: Vec<(DVec2, DVec2)> = vec![];
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        if w.level != level || w.is_arc() {
            continue;
        }
        let d = w.direction();
        let n = d.perp();
        let along = |q: DVec2| (q - w.start).dot(d);
        // the wall's cut lines square to it at each side of the opening
        let jamb = |u: f64| {
            items.iter().find_map(|it| match it {
                PlanItem::Line {
                    id,
                    pen: Pen::Cut,
                    a,
                    b,
                } if *id == o.host
                    && (along(*a) - u).abs() < 0.02
                    && (along(*b) - u).abs() < 0.02
                    && a.distance(*b) > 0.02 =>
                {
                    let (x, y) = if (*a - w.start).dot(n) < (*b - w.start).dot(n) {
                        (*a, *b)
                    } else {
                        (*b, *a)
                    };
                    Some((x, y))
                }
                _ => None,
            })
        };
        let (Some(j0), Some(j1)) = (jamb(o.offset), jamb(o.offset + o.width)) else {
            continue;
        };
        add.push(PlanItem::Line {
            id: e.id,
            pen: very_thin,
            a: j0.0,
            b: j1.0,
        });
        add.push(PlanItem::Line {
            id: e.id,
            pen: very_thin,
            a: j0.1,
            b: j1.1,
        });
        faces.push((j0.0, j1.0));
        faces.push((j0.1, j1.1));
    }
    // the ring beam drawn whole over the wall's core would cover the
    // opening's very thin faces with its heavy outline: over an opening
    // the faces are the opening's alone, the ring beam's outline broken
    // from jamb to jamb (George 2026-12-11, his "výkres tvaru": the ring
    // beam's outline runs over the masonry only, the opening very thin)
    let ring = |id: ElementId| {
        model.get(id).is_some_and(|e| {
            structural::is_ring_beam(e)
                || creabim_core::wrap::piece_of(e)
                    .is_some_and(|p| model.get(p.host).is_some_and(structural::is_ring_beam))
        })
    };
    if !faces.is_empty() {
        let mut out = Vec::with_capacity(items.len());
        for it in items.drain(..) {
            match it {
                PlanItem::Line {
                    id,
                    pen: Pen::Cut,
                    a,
                    b,
                } if ring(id) => {
                    let mut pieces = vec![(a, b)];
                    for (f0, f1) in &faces {
                        pieces = pieces
                            .into_iter()
                            .flat_map(|(p, q)| without_span(p, q, *f0, *f1))
                            .collect();
                    }
                    out.extend(pieces.into_iter().map(|(a, b)| PlanItem::Line {
                        id,
                        pen: Pen::Cut,
                        a,
                        b,
                    }));
                }
                other => out.push(other),
            }
        }
        *items = out;
    }
    items.extend(add);
}

/// The segment `a`–`b` less the stretch `f0`–`f1` where the two lie on
/// one line (within half a millimetre), else whole; what is left
/// shorter than a millimetre is dropped.
fn without_span(a: DVec2, b: DVec2, f0: DVec2, f1: DVec2) -> Vec<(DVec2, DVec2)> {
    let len = a.distance(b);
    if len < 1e-6 {
        return vec![];
    }
    let d = (b - a) / len;
    let off = |p: DVec2| (p - a).perp_dot(d).abs();
    if off(f0) > 5e-4 || off(f1) > 5e-4 {
        return vec![(a, b)];
    }
    let (mut u0, mut u1) = ((f0 - a).dot(d), (f1 - a).dot(d));
    if u0 > u1 {
        std::mem::swap(&mut u0, &mut u1);
    }
    if u1 <= 1e-6 || u0 >= len - 1e-6 {
        return vec![(a, b)];
    }
    let mut out = vec![];
    if u0 > 1e-3 {
        out.push((a, a + d * u0));
    }
    if u1 < len - 1e-3 {
        out.push((a + d * u1, b));
    }
    out
}

/// The walls of a structural plan as outlines, without their hatch, as
/// the office's "výkres tvaru" draws them; columns keep theirs.
pub fn outline_walls(model: &Model, items: &mut Vec<PlanItem>) {
    items.retain(|it| match it {
        PlanItem::Fill { id, .. } => {
            !matches!(model.get(*id).map(|e| &e.kind), Some(ElementKind::Wall(_)))
        }
        _ => true,
    });
}

/// Each column's mark by it: its position in a box and its top and
/// bottom (`S1`, `HH=+2,400`, `SH=-0,650`).
pub fn column_marks(model: &Model, level: ElementId, mm: f64) -> Vec<PlanItem> {
    let mut out = vec![];
    for p in structural::column_positions(model) {
        for id in &p.columns {
            let Some(ElementKind::Column(c)) = model.get(*id).map(|e| &e.kind) else {
                continue;
            };
            // its own storey's, and one standing on a level below that
            // runs up through this one (porch posts on the footings)
            if c.level != level && !c.crosses(model, level, 1.0) {
                continue;
            }
            let half = c
                .profile
                .outline(c.position, c.rotation)
                .iter()
                .map(|q| (*q - c.position).abs())
                .fold(DVec2::ZERO, |a, q| a.max(q));
            // up and to the left of it, clear of it
            // or where it was dragged to
            let at = c.position
                + DVec2::new(-half.x - 6.0 * mm, half.y + 6.0 * mm)
                + c.mark_at.unwrap_or(DVec2::ZERO);
            let w = (p.mark.chars().count() as f64 * 0.62 + 1.4) * 2.5 * mm;
            let h = 4.0 * mm;
            out.push(PlanItem::Polygon {
                id: *id,
                pen: Pen::Symbol,
                points: vec![
                    at + DVec2::new(-w / 2.0, -h / 2.0),
                    at + DVec2::new(w / 2.0, -h / 2.0),
                    at + DVec2::new(w / 2.0, h / 2.0),
                    at + DVec2::new(-w / 2.0, h / 2.0),
                ],
            });
            out.push(PlanItem::Text {
                id: *id,
                at,
                text: p.mark.clone(),
                size: 2.5,
                align: Anchor::Middle,
                mm,
                rgb: None,
                bold: true,
            });
            for (k, t) in [
                format!("HH={}", level_text(p.top)),
                format!("SH={}", level_text(p.bottom)),
            ]
            .into_iter()
            .enumerate()
            {
                out.push(PlanItem::Text {
                    id: *id,
                    at: at + DVec2::new(-w / 2.0 - 1.0 * mm, (0.9 - 2.2 * k as f64) * mm),
                    text: t,
                    size: 1.8,
                    align: Anchor::End,
                    mm,
                    rgb: None,
                    bold: false,
                });
            }
            // a leader to the column's corner
            out.push(PlanItem::Line {
                id: *id,
                pen: Pen::Symbol,
                a: at + DVec2::new(w / 2.0, -h / 2.0),
                b: c.position + DVec2::new(-half.x, half.y) * 0.5,
            });
        }
    }
    out
}

/// Along each load-bearing wall of `level` with lintels or a ring beam,
/// on its outer side, a chain of dimensions: each lintel's span written
/// with its position (`P1 800`), the stretches between with the ring
/// beam's (`V1 2720`), as the office's "výkres tvaru" does.
pub fn chains(model: &Model, level: ElementId, mm: f64) -> Vec<PlanItem> {
    let rules = creabim_core::masonry::rules(model);
    let lintels = structural::lintel_positions(model);
    let rings = structural::ring_positions(model);
    let look = crate::annotate::look_of(model, None, None);
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        if w.level != level
            || w.is_arc()
            || w.curtain.is_some()
            || !creabim_core::masonry::is_bearing(model, w, &rules)
        {
            continue;
        }
        let d = w.direction();
        let len = w.length();
        let left = d.perp();
        let outward = if w.flip { left } else { -left };
        // the ring beam along it
        let ring = rings.iter().find_map(|p| {
            p.beams
                .iter()
                .find_map(|id| match model.get(*id).map(|x| &x.kind) {
                    Some(ElementKind::Beam(b)) if b.level == w.level => {
                        let off = |q: DVec2| (q - w.start).dot(left).abs();
                        let along = (b.end - b.start).normalize_or_zero().dot(d).abs();
                        (along > 0.999
                            && off(b.start) < w.thickness / 2.0 + 1e-6
                            && off(b.end) < w.thickness / 2.0 + 1e-6)
                            .then_some(p.mark.clone())
                    }
                    _ => None,
                })
        });
        // the lintels over its openings: their span along it
        let mut spans: Vec<(f64, f64, String)> = vec![];
        for p in &lintels {
            for g in &p.groups {
                let host = g
                    .iter()
                    .find_map(|id| match model.get(*id).map(|x| &x.kind) {
                        Some(ElementKind::Beam(b)) => {
                            b.lintel.as_ref().and_then(|l| l.opening).and_then(|o| {
                                match model.get(o).map(|x| &x.kind) {
                                    Some(ElementKind::Opening(op)) => Some(op.host),
                                    _ => None,
                                }
                            })
                        }
                        _ => None,
                    });
                if host != Some(e.id) {
                    continue;
                }
                let (lo, hi) = g
                    .iter()
                    .filter_map(|id| match model.get(*id).map(|x| &x.kind) {
                        Some(ElementKind::Beam(b)) => Some(b),
                        _ => None,
                    })
                    .flat_map(|b| [b.start, b.end])
                    .map(|q| (q - w.start).dot(d))
                    .fold((f64::MAX, f64::MIN), |(a, b), u| (a.min(u), b.max(u)));
                spans.push((lo.max(0.0), hi.min(len), p.mark.clone()));
            }
        }
        if spans.is_empty() && ring.is_none() {
            continue;
        }
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        // the stretches: between the lintels, the ring beam's
        let mut cuts: Vec<(f64, f64, Option<String>)> = vec![];
        let mut u = 0.0;
        for (lo, hi, mark) in spans {
            if lo > u + 1e-3 {
                cuts.push((u, lo, ring.clone()));
            }
            cuts.push((lo.max(u), hi, Some(mark)));
            u = hi;
        }
        if len > u + 1e-3 {
            cuts.push((u, len, ring.clone()));
        }
        let face = outward * (w.thickness / 2.0);
        let at = |u: f64| w.start + d * u + face;
        for (lo, hi, mark) in cuts {
            let (mut a, mut b) = (at(lo), at(hi));
            // its line to the left of a → b, on the outer side
            if (b - a).perp().dot(outward) < 0.0 {
                std::mem::swap(&mut a, &mut b);
            }
            let n = format!("{:.0}", (hi - lo) * 1000.0);
            out.push(PlanItem::Dimension {
                id: e.id,
                a,
                b,
                offset: 8.0 * mm,
                text: match mark {
                    Some(m) => format!("{m} {n}"),
                    None => n,
                },
                look,
                witness: Some([a, b]),
                breaks: vec![],
                below: None,
                place: crate::plan::DimPlace::default(),
            });
        }
    }
    out
}

/// The doors and windows of the load-bearing walls of `level`, which the
/// structural drawing leaves as gaps: each a pick area over its gap, not
/// drawn, so a click in the gap takes the opening (to put its lintels,
/// George 2026-11-24).
pub fn opening_picks(model: &Model, level: ElementId) -> Vec<PlanItem> {
    let rules = creabim_core::masonry::rules(model);
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        let Some(host) = model.get(o.host) else {
            continue;
        };
        let ElementKind::Wall(w) = &host.kind else {
            continue;
        };
        if w.level != level || w.is_arc() || !structural::draws(model, host, &rules) {
            continue;
        }
        let d = w.direction();
        let n = d.perp() * (w.thickness / 2.0);
        let a = w.start + d * o.offset;
        let b = a + d * o.width;
        out.push(PlanItem::Room {
            id: e.id,
            points: vec![a - n, b - n, b + n, a + n],
            rgb: None,
        });
    }
    out
}

/// Keep in a structural plan only what the structural drawing draws
/// (see [`structural::draws`]): openings stay as the gaps they leave.
pub fn keep_structure(model: &Model, items: &mut Vec<PlanItem>) {
    let rules = creabim_core::masonry::rules(model);
    let mut keep: std::collections::HashMap<ElementId, bool> = Default::default();
    items.retain(|it| {
        let id = it.id();
        *keep.entry(id).or_insert_with(|| match model.get(id) {
            // what has no element of its own (view marks, titles) stays
            None => true,
            // the insulation and render put round a column or lintel, and
            // the floors and ceilings, are not drawn: only what carries, as
            // the office's "výkres tvaru" (George 2026-11-24)
            Some(e) if creabim_core::wrap::in_formwork(model, e) => true,
            Some(e) if creabim_core::wrap::piece_of(e).is_some() => false,
            Some(e) if matches!(e.kind, ElementKind::Slab(_) | ElementKind::Ceiling(_)) => false,
            Some(e) => structural::draws(model, e, &rules),
        })
    });
}

/// The position beam `id` is listed by: its lintel position (`P1`) or
/// its ring beam position (`V1`).
pub fn beam_mark(model: &Model, id: ElementId) -> Option<String> {
    if let Some(p) = structural::lintel_positions(model)
        .into_iter()
        .find(|p| p.groups.iter().any(|g| g.contains(&id)))
    {
        return Some(p.mark);
    }
    structural::ring_positions(model)
        .into_iter()
        .find(|p| p.beams.contains(&id))
        .map(|p| p.mark)
}

/// How far above a structural section's highest construction its marks
/// stand in a row, m (as STA_002 has them over its sections).
const MARK_ROW: f64 = 0.8;
/// How far apart marks in that row keep at the least, m.
const MARK_GAP: f64 = 0.9;
/// How far from the construction's outer face a spot level's symbol
/// stands, m.
const SPOT_OUT: f64 = 1.2;

/// The structural sections not yet marked, each given its marks once:
/// a P or V mark in a circle on a leader over each lintel and ring beam
/// it draws, spot levels of the ring beams' top and underside and the
/// base slab's top on the left outer face, of each lintel's underside and
/// ±0,000 (George 2026-11-24, as the sections of STA_002). They are
/// ordinary tags and spot levels: each can be moved, its leader too, or
/// deleted, and they are not made again.
pub fn section_marks(model: &Model) -> Option<creabim_core::Transaction> {
    let mut tx = creabim_core::Transaction::new("Structural section marks");
    for e in model.iter() {
        let ElementKind::View(v) = &e.kind else {
            continue;
        };
        if !v.structural || v.structural_marked {
            continue;
        }
        let creabim_core::ViewKind::Section {
            start,
            end,
            depth,
            cut: true,
        } = v.kind
        else {
            continue;
        };
        let frame = crate::section::SectionFrame::new(start, end, depth);
        for m in marks_of_section(model, e.id, &frame) {
            tx = tx.insert(m);
        }
        let mut after = e.clone();
        if let ElementKind::View(x) = &mut after.kind {
            x.structural_marked = true;
        }
        tx = tx.replace(e.clone(), after);
    }
    (!tx.ops.is_empty()).then_some(tx)
}

/// What [`section_marks`] gives the section `view`.
fn marks_of_section(
    model: &Model,
    view: ElementId,
    frame: &crate::section::SectionFrame,
) -> Vec<creabim_core::Element> {
    use creabim_core::{Dimension, Element, HostPoint, Tag};
    use std::collections::HashMap;
    let Some(d) = crate::section::view_drawing(model, view) else {
        return vec![];
    };
    // what the section draws, each element's extent in it
    let mut seen: HashMap<ElementId, (DVec2, DVec2)> = HashMap::new();
    for it in &d.items {
        if matches!(it, PlanItem::Annotation { .. } | PlanItem::Text { .. }) {
            continue;
        }
        if let Some((lo, hi)) = it.bounds() {
            seen.entry(it.id())
                .and_modify(|b| *b = (b.0.min(lo), b.1.max(hi)))
                .or_insert((lo, hi));
        }
    }
    let kind = |id: &ElementId| model.get(*id).map(|e| &e.kind);
    // the construction's extent: its walls and columns
    let (lo, hi) = seen
        .iter()
        .filter(|(id, _)| {
            matches!(
                kind(id),
                Some(ElementKind::Wall(_) | ElementKind::Column(_))
            )
        })
        .map(|(_, b)| *b)
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
        .unwrap_or((DVec2::ZERO, DVec2::ZERO));
    if hi.x - lo.x < 1e-6 {
        return vec![];
    }
    let mut out = vec![];
    // a point of the section's plane in the model
    let world = |u: f64, z: f64| (frame.origin + frame.along * u).extend(z);
    // a point kept on `host`, so the spot level follows it
    let on = |host: ElementId, p: glam::DVec3| -> HostPoint {
        match crate::annotate::host_frame(model, host) {
            Some(f) => HostPoint {
                host: Some(host),
                body: Some(f.inverse().transform_point3(p)),
                ..HostPoint::free(frame.project(p).truncate())
            },
            None => HostPoint::free(frame.project(p).truncate()),
        }
    };
    let spot = |a: HostPoint, b: DVec2, short: bool| {
        let mut d = Dimension::spot(view, a, HostPoint::free(b), None);
        d.short = short;
        Element::new("Spot level", ElementKind::Dimension(d))
    };
    let beam = |id: &ElementId| match kind(id) {
        Some(ElementKind::Beam(b)) => Some(b),
        _ => None,
    };
    // the marks in a row over the construction
    let mut row: Vec<f64> = vec![];
    let mut tag = |host: ElementId, out: &mut Vec<Element>| {
        let Some(c) = crate::annotate::centre(model, host) else {
            return;
        };
        let c = frame.project(c).truncate();
        let mut x = c.x;
        while row.iter().any(|r| (r - x).abs() < MARK_GAP) {
            x += MARK_GAP;
        }
        row.push(x);
        let t = Tag::new(view, host, DVec2::new(x, hi.y + MARK_ROW) - c);
        out.push(Element::new("Tag", ElementKind::Tag(t)));
    };
    // each lintel over an opening once, with its underside; one of the
    // same position seen behind another (the openings of one wall, one
    // behind the other) not again
    let mut done: Vec<(String, DVec2)> = vec![];
    for p in structural::lintel_positions(model) {
        for g in &p.groups {
            let Some(id) = g.iter().find(|id| seen.contains_key(id)) else {
                continue;
            };
            let Some(b) = beam(id) else { continue };
            let mid = (b.start + b.end) / 2.0;
            let under = mid.extend(b.top(model) - b.depth);
            let at = frame.project(under).truncate();
            if done
                .iter()
                .any(|(m, q)| *m == p.mark && q.distance(at) < 0.6)
            {
                continue;
            }
            done.push((p.mark.clone(), at));
            tag(*id, &mut out);
            out.push(spot(on(*id, under), at + DVec2::new(0.35, -0.3), true));
        }
    }
    // the ring beams: each marked; the outermost cut ones on each side
    // with their top and underside
    let mut cut: Vec<(f64, ElementId, glam::DVec3)> = vec![];
    for p in structural::ring_positions(model) {
        for id in &p.beams {
            if !seen.contains_key(id) {
                continue;
            }
            tag(*id, &mut out);
            let Some(b) = beam(id) else { continue };
            let (s0, s1) = (
                frame.project(b.start.extend(0.0)).z,
                frame.project(b.end.extend(0.0)).z,
            );
            if s0.signum() == s1.signum() || (s1 - s0).abs() < 1e-9 {
                continue;
            }
            let q = b.start.lerp(b.end, s0 / (s0 - s1));
            let n = (b.end - b.start).normalize_or_zero().perp() * b.width / 2.0;
            for f in [q + n, q - n] {
                let p = f.extend(b.top(model));
                cut.push((frame.project(p).x, *id, p));
            }
        }
    }
    // on the left: the storeys' heads stand on the right
    let mut sides = vec![];
    if let Some(l) = cut.iter().min_by(|a, b| a.0.total_cmp(&b.0)) {
        sides.push((*l, -1.0));
    }
    for ((u, id, p), side) in &sides {
        let depth = beam(id).map_or(0.0, |b| b.depth);
        for z in [p.z, p.z - depth] {
            let at = p.truncate().extend(z);
            out.push(spot(on(*id, at), DVec2::new(u + side * SPOT_OUT, z), false));
        }
    }
    // the base slab's top on both outer faces
    let slabs: Vec<(ElementId, (DVec2, DVec2))> = seen
        .iter()
        .filter(|(id, _)| matches!(kind(id), Some(ElementKind::Slab(_))))
        .map(|(id, b)| (*id, *b))
        .collect();
    let low = slabs.iter().map(|s| s.1 .1.y).fold(f64::INFINITY, f64::min);
    let base: Vec<_> = slabs
        .iter()
        .filter(|s| (s.1 .1.y - low).abs() < 0.02)
        .collect();
    if let Some((id, (slo, shi))) = base.iter().min_by(|a, b| a.1 .0.x.total_cmp(&b.1 .0.x)) {
        let p = world(slo.x, shi.y);
        out.push(spot(on(*id, p), DVec2::new(slo.x - SPOT_OUT, shi.y), false));
    }
    // ±0,000 inside, by the storey at it
    if let Some((lid, l)) = model.iter().find_map(|e| match &e.kind {
        ElementKind::Level(l) if l.elevation.abs() < 1e-6 => Some((e.id, l)),
        _ => None,
    }) {
        let u = lo.x + (hi.x - lo.x) * 0.62;
        let a = HostPoint {
            host: Some(lid),
            ..HostPoint::free(DVec2::new(u, 0.0))
        };
        out.push(spot(a, DVec2::new(u, l.elevation + 0.35), true));
    }
    out
}

/// The system lintels cut by a structural section (PORFIX NP, Porotherm
/// KP, YTONG…), each piece on its own: not hatched, its outline thin and
/// one line across it corner to corner, as the office draws a system
/// element (George 2026-11-25: three PORFIX lintels side by side are
/// three crossed pieces).
pub fn cross_system_pieces(model: &Model, items: &mut Vec<PlanItem>) {
    let system = |id: ElementId| {
        matches!(model.get(id).map(|e| &e.kind),
            Some(ElementKind::Beam(b)) if b.lintel.as_ref().is_some_and(|l| l.cast.is_none()))
    };
    let mut out = vec![];
    items.retain(|it| match it {
        PlanItem::Fill { id, points, .. } if system(*id) && points.len() >= 3 => {
            out.push(PlanItem::Polygon {
                id: *id,
                pen: Pen::Symbol,
                points: points.clone(),
            });
            let (lo, hi) = points.iter().fold((points[0], points[0]), |(lo, hi), p| {
                (lo.min(*p), hi.max(*p))
            });
            out.push(PlanItem::Line {
                id: *id,
                pen: Pen::Symbol,
                a: lo,
                b: hi,
            });
            false
        }
        _ => true,
    });
    items.extend(out);
}

/// The dashed ±0,000 line across a structural section, between the
/// faces of what it draws (STA_002).
pub fn zero_line(model: &Model, view: ElementId, items: &[PlanItem]) -> Option<PlanItem> {
    let (lo, hi) = items
        .iter()
        .filter(|it| {
            matches!(
                model.get(it.id()).map(|e| &e.kind),
                Some(ElementKind::Wall(_) | ElementKind::Column(_))
            )
        })
        .filter_map(|it| it.bounds())
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
    (hi.x > lo.x).then_some(PlanItem::Line {
        id: view,
        pen: Pen::Hidden,
        a: DVec2::new(lo.x, 0.0),
        b: DVec2::new(hi.x, 0.0),
    })
}

/// Is scene item `i` a part a structural section draws: a load-bearing
/// layer (or an element of one material), not the insulation, render,
/// plaster or floor build-up, not a window's glass, not the boards
/// wrapped round a column or lintel (George 2026-11-24, as the sections
/// of his výkres tvaru STA_002).
pub fn bearing_part(model: &Model, i: &crate::scene::SceneItem) -> bool {
    i.layer
        .is_none_or(|l| l.function == creabim_core::LayerFunction::Structure)
        && i.finish.is_none()
        && model.get(i.id).is_none_or(|e| {
            creabim_core::wrap::piece_of(e).is_none() || creabim_core::wrap::in_formwork(model, e)
        })
}

/// Is the section mark `id` one a plan of this kind shows: a structural
/// plan the structural sections' marks, every other plan the others.
/// A trade's sections are marked only in that trade's plans and the
/// coordination plans, and a trade's plan marks no other sections
/// (George 2026-12-06: "rezové roviny, ktoré budú vidieť iba na pôdoryse
/// VZT a nebudú v žiadnej inej profesii, má to tak aj STA").
pub fn shows_mark(model: &Model, id: ElementId, plan: &creabim_core::View) -> bool {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::View(v)) if matches!(v.kind, creabim_core::ViewKind::Section { .. }) => {
            let trade_plan = !plan.coordination
                && plan.trade.is_some()
                && creabim_core::viewmodes::DisplayMode::of(plan)
                    == creabim_core::viewmodes::DisplayMode::Services;
            v.structural == plan.structural
                && match v.trade {
                    Some(t) => plan.trade == Some(t) || plan.coordination,
                    None => !trade_plan,
                }
        }
        _ => true,
    }
}

fn col(title: &'static str, width: f64, numeric: bool) -> crate::schedule::Column {
    crate::schedule::Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    }
}

/// The list of lintels by position: its mark, what lies over each
/// opening, how many openings, the pieces' length, the underside's
/// height and the storey.
pub fn lintel_schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Row, Schedule};
    use creabim_core::words::tr;
    let columns = vec![
        col("Mark", 12.0, false),
        col("Lintel", 46.0, false),
        // how many openings the position is over
        col("Count", 12.0, true),
        col("Length m", 14.0, true),
        col("Underside", 18.0, false),
        col("Storey", 18.0, false),
    ];
    let positions: Vec<LintelPosition> = structural::lintel_positions(model);
    let rows: Vec<Row> = positions
        .iter()
        .map(|p| Row {
            id: p.groups[0][0],
            cells: vec![
                p.mark.clone(),
                p.label.clone(),
                p.groups.len().to_string(),
                comma(p.length, 3),
                format!("SH={}", level_text(p.underside)),
                p.storey.clone(),
            ],
            group: false,
        })
        .collect();
    let openings: usize = positions.iter().map(|p| p.groups.len()).sum();
    Schedule {
        category: creabim_core::ScheduleCategory::LintelPositions,
        columns,
        listed: rows.len(),
        rows,
        totals: vec![
            tr("Total"),
            String::new(),
            openings.to_string(),
            String::new(),
            String::new(),
            String::new(),
        ],
        above_totals: vec![],
    }
}

/// The list of ring beams by position: its mark, its section with the
/// insulation in its formwork, its top, the storeys it is on, its main
/// bars and stirrups (once the reinforcement is designed), running
/// metres and the concrete in it.
pub fn ring_schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Row, Schedule};
    use creabim_core::words::tr;
    let columns = vec![
        col("Mark", 10.0, false),
        col("Ring beam", 44.0, false),
        col("Top edge", 16.0, false),
        col("Storey", 16.0, false),
        col("Reinforcement", 30.0, false),
        col("Length m", 14.0, true),
        col("Concrete m³", 14.0, true),
    ];
    let positions: Vec<RingPosition> = structural::ring_positions(model);
    let details = crate::rebardetail::details(model);
    let mut concrete = 0.0;
    let rows: Vec<Row> = positions
        .iter()
        .map(|p| {
            let v = p.width * p.depth * p.length;
            concrete += v;
            // the tops and storeys of its beams, lowest first
            let mut on: Vec<(f64, String)> = vec![];
            let mut tops: Vec<f64> = vec![];
            for id in &p.beams {
                let Some(ElementKind::Beam(b)) = model.get(*id).map(|e| &e.kind) else {
                    continue;
                };
                let top = b.top(model);
                if !tops.iter().any(|t| (t - top).abs() < 5e-4) {
                    tops.push(top);
                }
                if let Some(lv) = model.get(b.level) {
                    let z = match &lv.kind {
                        ElementKind::Level(l) => l.elevation,
                        _ => 0.0,
                    };
                    if !on.iter().any(|(_, n)| *n == lv.name) {
                        on.push((z, lv.name.clone()));
                    }
                }
            }
            tops.sort_by(f64::total_cmp);
            on.sort_by(|a, b| a.0.total_cmp(&b.0));
            let top = tops
                .iter()
                .map(|t| format!("HH={}", level_text(*t)))
                .collect::<Vec<_>>()
                .join(", ");
            let storey = on
                .into_iter()
                .map(|(_, n)| n)
                .collect::<Vec<_>>()
                .join(", ");
            let bars = details
                .iter()
                .find(|d| d.ring && d.mark == p.mark)
                .map(|d| ring_bars_text(&d.bars))
                .unwrap_or_default();
            Row {
                id: p.beams[0],
                cells: vec![
                    p.mark.clone(),
                    format!(
                        "{} {:.0}×{:.0} mm{}",
                        creabim_core::masonry::RING_BEAM,
                        p.width * 1000.0,
                        p.depth * 1000.0,
                        creabim_core::masonry::insulation_note(model, p.beams[0])
                    ),
                    top,
                    storey,
                    bars,
                    comma(p.length, 2),
                    comma(v, 2),
                ],
                group: false,
            }
        })
        .collect();
    let length: f64 = positions.iter().map(|p| p.length).sum();
    Schedule {
        category: creabim_core::ScheduleCategory::RingBeamList,
        columns,
        listed: rows.len(),
        rows,
        totals: vec![
            tr("Total"),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            comma(length, 2),
            comma(concrete, 2),
        ],
        above_totals: vec![],
    }
}

/// A ring beam's bars in short: the bars running through it and its
/// stirrups, "4× ØR10, ØR8 á 250 mm" (the bar marks and lengths are on
/// its reinforcement detail).
fn ring_bars_text(bars: &[creabim_core::rebar::Bar]) -> String {
    use creabim_core::rebar::{Role, Shape};
    let num = |v: f64| {
        if (v - v.round()).abs() < 1e-9 {
            format!("{v:.0}")
        } else {
            comma(v, 1)
        }
    };
    let mut parts: Vec<String> = bars
        .iter()
        .filter(|b| matches!(b.shape, Shape::Run { .. }))
        .map(|b| format!("{}× ØR{}", b.count, num(b.phi)))
        .collect();
    parts.extend(
        bars.iter()
            .filter(|b| b.role == Role::Stirrups)
            .map(|b| match b.spacing {
                Some(sp) => format!("ØR{} á {} mm", num(b.phi), num(sp)),
                None => format!("ØR{}", num(b.phi)),
            }),
    );
    parts.join(", ")
}

/// A house with system lintels over each opening of its
/// load-bearing walls and ring beams along them, for tests and shots.
pub fn sample(model: &mut Model) {
    use creabim_core::masonry::{self as m, Family};
    let rules = m::rules(model);
    let mut tx = creabim_core::Transaction::new("lintels");
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        if !m::is_bearing(model, w, &rules) || !m::lintels_over(model, e.id).is_empty() {
            continue;
        }
        let set = m::usual_set(model, w, Family::PorfixNp);
        if let Ok(ls) = m::lintels_for(model, e.id, set) {
            for l in ls {
                tx = tx.insert(l);
            }
        }
    }
    for r in m::ring_beams(model, None) {
        tx = tx.insert(r);
    }
    // an RC column out on the terrace
    if let Some(level) = model.iter().find_map(|e| match &e.kind {
        ElementKind::Level(l) if l.elevation.abs() < 1e-9 => Some(e.id),
        _ => None,
    }) {
        let c = creabim_core::Column::new(
            level,
            DVec2::new(12.0, -1.5),
            creabim_core::Profile::Rectangle {
                width: 0.25,
                depth: 0.25,
            },
        );
        tx = tx.insert(creabim_core::Element::new("Stĺp", ElementKind::Column(c)));
    }
    tx.apply(model).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over an opening the ring beam's heavy face line is broken from
    /// jamb to jamb, the rest kept (George 2026-12-11).
    #[test]
    fn ring_face_broken_over_an_opening() {
        let a = DVec2::new(0.0, 0.0);
        let b = DVec2::new(10.0, 0.0);
        let left = without_span(a, b, DVec2::new(3.0, 0.0), DVec2::new(5.0, 0.0));
        assert_eq!(left.len(), 2);
        assert!((left[0].1.x - 3.0).abs() < 1e-9);
        assert!((left[1].0.x - 5.0).abs() < 1e-9);
        // a face on another line stays whole
        let other = without_span(a, b, DVec2::new(3.0, 0.3), DVec2::new(5.0, 0.3));
        assert_eq!(other, vec![(a, b)]);
        // an opening past its end leaves it whole
        let past = without_span(a, b, DVec2::new(11.0, 0.0), DVec2::new(12.0, 0.0));
        assert_eq!(past, vec![(a, b)]);
    }
    use creabim_core::{Element, Transaction, View, ViewKind};

    #[test]
    fn no_minus_zero_in_the_lists() {
        assert_eq!(comma(-0.0, 3), "0,000");
        assert_eq!(comma(-0.0001, 3), "0,000");
        assert_eq!(comma(-0.25, 2), "-0,25");
        assert_eq!(comma([0.0f64; 0].iter().sum::<f64>(), 6), "0,000000");
    }

    #[test]
    fn a_ring_beams_bars_are_written_short_in_its_list() {
        use creabim_core::rebar::{Bar, Role, Shape};
        let bar = |role, phi, shape, count, spacing| Bar {
            role,
            phi,
            shape,
            count,
            spacing,
            zones: vec![],
            at: None,
        };
        let bars = vec![
            bar(
                Role::Corner,
                10.0,
                Shape::Angle { a: 600.0, b: 600.0 },
                8,
                None,
            ),
            bar(
                Role::Stirrups,
                8.0,
                Shape::Stirrup {
                    width: 240.0,
                    height: 190.0,
                    hook: 80.0,
                },
                200,
                Some(250.0),
            ),
            bar(
                Role::Bottom,
                10.0,
                Shape::Run {
                    metres: 200.0,
                    lap: 600.0,
                },
                4,
                None,
            ),
        ];
        assert_eq!(ring_bars_text(&bars), "4× ØR10, ØR8 á 250 mm");
        assert_eq!(ring_bars_text(&[]), "");
    }

    #[test]
    fn a_structural_section_gets_its_marks_and_spot_levels_once() {
        let mut m = creabim_core::sample::sample_house();
        sample(&mut m);
        let mut sec = View::section(
            glam::DVec2::new(-1.0, 2.0),
            glam::DVec2::new(20.0, 2.0),
            30.0,
            true,
        );
        creabim_core::viewmodes::Purpose::Structural.apply(&mut sec);
        let s = Element::new("Rez S", ElementKind::View(sec));
        let sid = s.id;
        Transaction::new("v").insert(s).apply(&mut m).unwrap();
        section_marks(&m).unwrap().apply(&mut m).unwrap();
        // P and V marks in circles over its lintels and ring beams
        let marks: Vec<(String, bool)> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Tag(t) if t.view == sid => Some(crate::annotate::tag_text(&m, t.host)),
                _ => None,
            })
            .collect();
        assert!(
            marks.iter().any(|(t, r)| t.starts_with('V') && *r),
            "{marks:?}"
        );
        assert!(marks
            .iter()
            .all(|(t, r)| (t.starts_with('V') || t.starts_with('K') || t.starts_with('P')) && *r));
        // spot levels, ±0,000 among them, drawn
        let spots = m
            .iter()
            .filter(|e| {
                matches!(&e.kind, ElementKind::Dimension(d)
                    if d.view == sid && d.kind == creabim_core::DimensionKind::Spot)
            })
            .count();
        assert!(spots >= 3, "{spots}");
        let d = crate::section::view_drawing(&m, sid).unwrap();
        assert!(d.items.iter().any(
            |it| matches!(it, PlanItem::Annotation { item, .. } if item.text.contains("0,000"))
        ));
        // and not again: they are the user's now
        assert!(section_marks(&m).is_none());
    }

    #[test]
    fn cut_system_lintels_are_thin_crossed_pieces() {
        let mut m = creabim_core::sample::sample_house();
        sample(&mut m);
        let pieces: Vec<ElementId> = structural::lintel_positions(&m)[0].groups[0].clone();
        assert!(pieces.len() > 1);
        let square = |x: f64| {
            vec![
                DVec2::new(x, 2.3),
                DVec2::new(x + 0.1, 2.3),
                DVec2::new(x + 0.1, 2.55),
                DVec2::new(x, 2.55),
            ]
        };
        let mut items: Vec<PlanItem> = pieces
            .iter()
            .enumerate()
            .map(|(k, id)| PlanItem::Fill {
                id: *id,
                points: square(k as f64 * 0.1),
                hatch: creabim_core::Hatch::Diagonal,
                rgb: None,
            })
            .collect();
        cross_system_pieces(&m, &mut items);
        assert!(!items.iter().any(|it| matches!(it, PlanItem::Fill { .. })));
        for (k, id) in pieces.iter().enumerate() {
            let x = k as f64 * 0.1;
            assert!(items.iter().any(|it| matches!(it,
                PlanItem::Polygon { id: i, pen: Pen::Symbol, .. } if i == id)));
            assert!(items.iter().any(|it| matches!(it,
                PlanItem::Line { id: i, pen: Pen::Symbol, a, b } if i == id
                    && a.distance(DVec2::new(x, 2.3)) < 1e-9
                    && b.distance(DVec2::new(x + 0.1, 2.55)) < 1e-9)));
        }
    }

    #[test]
    fn a_structural_section_draws_the_load_bearing_layers_only() {
        let m = creabim_core::starter::starter_house();
        let scene = crate::scene::shared_scene(&m);
        let layered: Vec<_> = scene.iter().filter(|i| i.layer.is_some()).collect();
        // the sample's walls and slabs have insulation, plaster, screed…
        assert!(layered.iter().any(|i| !bearing_part(&m, i)));
        // …and a core that stays
        assert!(layered.iter().any(|i| bearing_part(&m, i)));
        assert!(scene.iter().filter(|i| bearing_part(&m, i)).all(|i| i
            .layer
            .is_none_or(|l| l.function == creabim_core::LayerFunction::Structure)));
    }

    #[test]
    fn a_ring_beam_and_its_formwork_insulation_are_one_outline() {
        // George 2026-12-09: the XPS laid into a ring beam's formwork is
        // part of the beam, so the structural plan draws one outline
        // round both, no line between the concrete and the insulation
        let mut m = creabim_core::sample::sample_house();
        sample(&mut m);
        let ring = structural::ring_positions(&m)[0].beams[0];
        let before = m.get(ring).unwrap().clone();
        let ElementKind::Beam(b) = &before.kind else {
            panic!()
        };
        let core = b.width;
        let mut wrapped = b.clone();
        let (w, mats) = creabim_core::wrap::new_wrap(&m, [0.05; 4]);
        wrapped.wrap = Some(w);
        let fitted = creabim_core::masonry::fitted_ring(&m, &wrapped).unwrap();
        assert!(
            (fitted.width - (core - 0.05)).abs() < 1e-9,
            "{}",
            fitted.width
        );
        let mut after = before.clone();
        after.kind = ElementKind::Beam(fitted.clone());
        let mut tx = Transaction::new("xps").replace(before, after);
        for e in mats {
            tx = tx.insert(e);
        }
        tx.apply(&mut m).unwrap();
        creabim_core::wrap::settle(&m).apply(&mut m).unwrap();
        assert!(m.iter().any(
            |e| creabim_core::wrap::piece_of(e).is_some_and(|p| p.host == ring)
                && creabim_core::wrap::in_formwork(&m, e)
        ));
        let items = plan_marks(&m, fitted.level, 0.05);
        let d = (fitted.end - fitted.start).normalize();
        let n = d.perp();
        let across: Vec<f64> = items
            .iter()
            .filter_map(|it| match it {
                PlanItem::Line { id, a, b, .. } if *id == ring => Some([*a, *b]),
                _ => None,
            })
            .flatten()
            .map(|q| (q - fitted.start).dot(n))
            .collect();
        assert!(!across.is_empty());
        let lo = across.iter().copied().fold(f64::MAX, f64::min);
        let hi = across.iter().copied().fold(f64::MIN, f64::max);
        // the whole core: concrete and insulation
        assert!((hi - lo - core).abs() < 1e-9, "{lo} {hi}");
        // no line on the concrete's outer face
        assert!(
            across
                .iter()
                .all(|c| (c - lo).abs() < 1e-9 || (c - hi).abs() < 1e-9),
            "{across:?}"
        );
    }

    #[test]
    fn the_structural_plan_draws_what_carries_with_its_positions_and_lists() {
        let mut m = creabim_core::sample::sample_house();
        sample(&mut m);
        let lintels = structural::lintel_positions(&m);
        let rings = structural::ring_positions(&m);
        assert!(!lintels.is_empty() && !rings.is_empty());
        // system lintels K1…, reinforced concrete P1… (George 2026-12-10)
        assert_eq!(lintels[0].mark, "K1");
        for p in &lintels {
            let cast = structural::is_cast(&m, p);
            assert!(
                p.mark.starts_with(if cast { 'P' } else { 'K' }),
                "{}",
                p.mark
            );
        }
        // a plan of the ground floor, the structural engineer's
        let (pid, _) = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) => match v.kind {
                    ViewKind::Plan { level, .. } if !v.graphics.range.from_above => {
                        Some((e.id, level))
                    }
                    _ => None,
                },
                _ => None,
            })
            .unwrap();
        let mut v = match &m.get(pid).unwrap().kind {
            ElementKind::View(v) => v.clone(),
            _ => unreachable!(),
        };
        creabim_core::viewmodes::Purpose::Structural.apply(&mut v);
        let sta = Element::new("Statika", ElementKind::View(v));
        let sid = sta.id;
        // a structural section and an architect's one
        let mut sec = View::section(
            glam::DVec2::new(-1.0, 2.0),
            glam::DVec2::new(20.0, 2.0),
            30.0,
            true,
        );
        creabim_core::viewmodes::Purpose::Structural.apply(&mut sec);
        let s1 = Element::new("Rez S", ElementKind::View(sec));
        let s1id = s1.id;
        Transaction::new("v")
            .insert(sta)
            .insert(s1)
            .apply(&mut m)
            .unwrap();
        let d = crate::section::view_drawing(&m, sid).unwrap();
        let rules = creabim_core::masonry::rules(&m);
        let of = |it: &PlanItem| m.get(it.id());
        // no partition, door or window, furniture drawn; a door or window
        // only as the pick area over its gap and the wall's faces across
        // it, very thin (George 2026-12-10)
        let very_thin = Pen::Drafted(creabim_core::LineLook {
            pen: creabim_core::LinePen::VeryThin,
            kind: creabim_core::LineType::Solid,
        });
        assert!(d
            .items
            .iter()
            .any(|it| matches!(it, PlanItem::Line { pen, .. } if *pen == very_thin)));
        assert!(d
            .items
            .iter()
            .all(|it| of(it).is_none_or(|e| match &e.kind {
                ElementKind::Wall(w) => creabim_core::masonry::is_bearing(&m, w, &rules),
                ElementKind::Opening(_) => {
                    matches!(it, PlanItem::Room { rgb: None, .. })
                        || matches!(it, PlanItem::Line { pen, .. } if *pen == very_thin)
                }
                ElementKind::Object(_) | ElementKind::Room(_) => false,
                _ => true,
            })));
        // each door and window of a load-bearing wall can be picked in
        // its gap (for its lintels)
        let picks = d
            .items
            .iter()
            .filter(|it| {
                matches!(it, PlanItem::Room { .. })
                    && matches!(of(it).map(|e| &e.kind), Some(ElementKind::Opening(_)))
            })
            .count();
        assert!(picks > 0);
        let texts: Vec<&str> = d
            .items
            .iter()
            .filter_map(|it| match it {
                PlanItem::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"K1"), "{texts:?}");
        assert!(texts.iter().any(|t| t.starts_with("SH=+")), "{texts:?}");
        assert!(texts.contains(&"S1"), "{texts:?}");
        assert!(texts.iter().any(|t| t.starts_with("HH=+")), "{texts:?}");
        // each lintel's mark over its SH, upright, on walls either way
        // (George 2026-11-24: on a wall up the sheet they overlapped)
        let lintel_texts: Vec<(&str, DVec2)> = d
            .items
            .iter()
            .filter_map(|it| match it {
                PlanItem::Text { id, text, at, .. }
                    if matches!(m.get(*id).map(|e| &e.kind),
                        Some(ElementKind::Beam(b)) if b.lintel.is_some()) =>
                {
                    Some((text.as_str(), *at))
                }
                _ => None,
            })
            .collect();
        let mm = m.get(sid).map_or(0.05, |e| match &e.kind {
            ElementKind::View(v) => v.scale / 1000.0,
            _ => 0.05,
        });
        for pair in lintel_texts.chunks(2) {
            let [(p, a), (sh, b)] = pair else {
                panic!("{pair:?}")
            };
            assert!(
                (p.starts_with('K') || p.starts_with('P')) && sh.starts_with("SH="),
                "{pair:?}"
            );
            assert!((a.x - b.x).abs() < 1e-9 && (a.y - b.y - 3.5 * mm).abs() < 1e-9);
        }
        if let Ok(out) = std::env::var("CREABIM_TEST_SVG") {
            std::fs::write(
                out,
                d.to_svg(m.get(sid).map_or(50.0, |e| match &e.kind {
                    ElementKind::View(v) => v.scale,
                    _ => 50.0,
                })),
            )
            .unwrap();
        }
        // walls as outlines, a chain with the positions along them
        assert!(!d.items.iter().any(|it| matches!(it,
            PlanItem::Fill { id, .. } if matches!(m.get(*id).map(|e| &e.kind), Some(ElementKind::Wall(_))))));
        let dims: Vec<&str> = d
            .items
            .iter()
            .filter_map(|it| match it {
                PlanItem::Dimension { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(dims.iter().any(|t| t.starts_with("K1 ")), "{dims:?}");
        assert!(dims.iter().any(|t| t.starts_with("V1 ")), "{dims:?}");
        // its own section's mark there, not in the architect's plan
        assert!(d.items.iter().any(|it| it.id() == s1id));
        let a = crate::section::view_drawing(&m, pid).unwrap();
        assert!(!a.items.iter().any(|it| it.id() == s1id));
        // the lists
        let l = lintel_schedule(&m);
        assert_eq!(l.rows.len(), lintels.len());
        assert_eq!(l.rows[0].cells[0], "K1");
        let r = ring_schedule(&m);
        assert_eq!(r.rows[0].cells[0], "V1");
    }
}
