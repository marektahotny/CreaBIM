//! Detail components and callouts drawn: the 2D drafting of
//! [`creabim_core::detail`], and the box a detail view is called out by on
//! its parent.

use crate::plan::{Pen, PlanItem};
use creabim_core::{DetailItem, DetailKind, ElementId, FillLook, Hatch, MembraneLook};
use glam::DVec2;

/// How far off the line it follows a membrane's heavy line lies, in paper
/// millimetres, and its partner beyond it.
pub const MEMBRANE_OFFSET: f64 = 2.0;
pub const MEMBRANE_PARTNER: f64 = 3.5;

/// How far each arm of a drafted point's cross reaches from it, across
/// and up, in paper millimetres.
pub const POINT_ARM: f64 = 1.0;

/// `pts` moved `by` to their left (right when negative), corners mitred.
pub fn offset_path(pts: &[DVec2], by: f64) -> Vec<DVec2> {
    creabim_core::offset::offset_path(pts, by)
}

/// A fill's material as it is drawn: its hatch and its colour.
pub type FillMaterial = (Hatch, [f32; 3]);

/// The material fill `f` shows, from the model: its hatch and colour.
pub fn fill_material(model: &creabim_core::Model, f: &FillLook) -> Option<FillMaterial> {
    match &model.get(f.material?)?.kind {
        creabim_core::ElementKind::Material(m) => Some((m.hatch, m.color)),
        _ => None,
    }
}

/// How tall a fill's area and perimeter are written, paper mm.
pub const FILL_TEXT: f64 = 2.5;

/// A number with a decimal comma, `places` after it.
fn comma(v: f64, places: usize) -> String {
    format!("{v:.places$}").replace('.', ",")
}

/// What a fill writes about itself: its area, its perimeter.
pub fn fill_texts(d: &DetailItem) -> (String, String) {
    (
        format!("P = {} m²", comma(d.area(), 2)),
        format!("O = {} m", comma(d.perimeter(), 2)),
    )
}

/// Where a fill's area (`perimeter` false) or perimeter text sits: where
/// it was dragged from the fill's middle, else in the middle, the
/// perimeter under the area when both are shown.
pub fn fill_text_at(d: &DetailItem, f: &FillLook, perimeter: bool, mm: f64) -> DVec2 {
    let mid = d.middle();
    let t = if perimeter { f.perimeter } else { f.area };
    if let Some(v) = t.at {
        return mid + v;
    }
    let step = FILL_TEXT * 1.5 * mm;
    match (perimeter, f.area.show && f.perimeter.show) {
        (false, true) => mid + DVec2::Y * step / 2.0,
        (true, true) => mid - DVec2::Y * step / 2.0,
        _ => mid,
    }
}

/// A fill (Výplň, George 2026-12-18) drawn: its background, its hatch in
/// `material`'s pattern (a plain solid without one), its outline in its
/// own pen and line type, and its area and perimeter where they are
/// shown. A see-through fill puts down no background: its hatch is drawn
/// over what is under it (the view keeps it clear, see [`fill_clear`]),
/// and an area it can be picked by is laid under it.
pub fn fill_items(
    id: ElementId,
    d: &DetailItem,
    f: &FillLook,
    material: Option<FillMaterial>,
    mm: f64,
) -> Vec<PlanItem> {
    use creabim_core::FillBack;
    let mut out = vec![];
    let pts = d.points.clone();
    if pts.len() < 3 {
        return out;
    }
    let (hatch, rgb) = material.unwrap_or((Hatch::Solid, [0.75; 3]));
    let hatch = if f.hatch { hatch } else { Hatch::Empty };
    let back = match f.back {
        FillBack::None => None,
        FillBack::White => Some([1.0; 3]),
        FillBack::Colour => Some(rgb),
        FillBack::Own(c) => Some(c.map(|v| v as f32 / 255.0)),
    };
    // picked by a click inside, whatever is drawn
    out.push(PlanItem::Room {
        id,
        points: pts.clone(),
        rgb: None,
    });
    if back.is_some() || hatch != Hatch::Empty {
        out.push(PlanItem::Fill {
            id,
            points: pts.clone(),
            hatch,
            rgb: back,
        });
    }
    if f.outline {
        let n = pts.len();
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            if a.distance(b) > 1e-9 {
                out.push(PlanItem::Line {
                    id,
                    pen: Pen::Drafted(f.line),
                    a,
                    b,
                });
            }
        }
    }
    let (area, perimeter) = fill_texts(d);
    for (t, text, per) in [(f.area, area, false), (f.perimeter, perimeter, true)] {
        if !t.show {
            continue;
        }
        let look = crate::annotation::TextLook {
            size: FILL_TEXT,
            back: t.back,
            align: creabim_core::TextAlign::Centre,
            ..Default::default()
        };
        let w = look.width(&text) * mm;
        let at = fill_text_at(d, f, per, mm) - DVec2::X * w / 2.0;
        out.push(PlanItem::Annotation {
            id,
            item: Box::new(crate::annotation::Annotation {
                shape: crate::annotation::Shape::Note {
                    at,
                    leader: None,
                    elbow: None,
                    angle: 0.0,
                },
                text,
                look,
                mm,
            }),
        });
    }
    out
}

/// Is detail `d` a fill with nothing under its hatch: the hatch alone is
/// drawn, over what is under it?
pub fn fill_clear(d: &DetailItem) -> bool {
    matches!(d.kind, DetailKind::Fill(f) if f.back == creabim_core::FillBack::None)
}

/// The linework of a detail component, in its view's drawing coordinates;
/// `mm` is drawing units per paper millimetre (a membrane stands off its
/// line by paper millimetres), `look` how membranes are drawn.
pub fn detail_items(id: ElementId, d: &DetailItem, mm: f64, look: MembraneLook) -> Vec<PlanItem> {
    let mut out = Vec::new();
    let line = |out: &mut Vec<PlanItem>, pen: Pen, a: DVec2, b: DVec2| {
        out.push(PlanItem::Line { id, pen, a, b });
    };
    let segs: Vec<(DVec2, DVec2)> = d
        .points
        .windows(2)
        .map(|w| (w[0], w[1]))
        .filter(|(a, b)| a.distance(*b) > 1e-9)
        .collect();
    let w = d.width.max(0.0);
    match d.kind {
        DetailKind::Batt => {
            // a quilt: a wave from face to face, a loop every width along
            let half = w / 2.0;
            for &(a, b) in &segs {
                let len = a.distance(b);
                let dir = (b - a) / len;
                let n = dir.perp();
                for s in [-half, half] {
                    line(&mut out, Pen::Fine, a + n * s, b + n * s);
                }
                if half < 1e-6 {
                    continue;
                }
                let pitch = (w * 0.6).max(1e-3);
                let steps = ((len / pitch) * 16.0).ceil().max(2.0) as usize;
                let at = |t: f64| {
                    let u = t * len;
                    // a figure-of-eight-ish loop: the point runs along and
                    // swings across, doubling back at each face
                    let phase = u / pitch * std::f64::consts::TAU;
                    a + dir * (u - pitch * 0.3 * phase.sin()) + n * (half * 0.95 * phase.cos())
                };
                let mut prev = at(0.0);
                for i in 1..=steps {
                    let p = at(i as f64 / steps as f64);
                    line(&mut out, Pen::Symbol, prev, p);
                    prev = p;
                }
            }
        }
        DetailKind::Membrane => {
            // never on the line it follows: a heavy line just off it, on
            // the side it was clicked, and a partner beyond
            let pts: Vec<DVec2> = d.points.clone();
            let side = d.side() * mm;
            let heavy = offset_path(&pts, side * MEMBRANE_OFFSET);
            let partner = offset_path(&pts, side * MEMBRANE_PARTNER);
            for w in heavy.windows(2) {
                line(&mut out, Pen::Cut, w[0], w[1]);
            }
            match look {
                MembraneLook::Dashed => {
                    for w in partner.windows(2) {
                        line(&mut out, Pen::Hidden, w[0], w[1]);
                    }
                }
                MembraneLook::Double => {
                    for w in partner.windows(2) {
                        line(&mut out, Pen::Fine, w[0], w[1]);
                    }
                }
                MembraneLook::ZigZag => {
                    let pitch = 1.5 * mm;
                    for (h, p) in heavy.windows(2).zip(partner.windows(2)) {
                        let len = h[0].distance(h[1]);
                        let steps = ((len / pitch).ceil() as usize).max(1);
                        let mut prev = h[0];
                        for k in 1..=steps {
                            let t = k as f64 / steps as f64;
                            let q = if k % 2 == 1 {
                                p[0].lerp(p[1], t)
                            } else {
                                h[0].lerp(h[1], t)
                            };
                            line(&mut out, Pen::Symbol, prev, q);
                            prev = q;
                        }
                    }
                }
            }
        }
        DetailKind::Flashing => {
            let half = w.max(1e-4) / 2.0;
            for &(a, b) in &segs {
                let n = (b - a).normalize().perp() * half;
                out.push(PlanItem::Polygon {
                    id,
                    pen: Pen::Cut,
                    points: vec![a - n, b - n, b + n, a + n],
                });
            }
        }
        DetailKind::Blocking => {
            let half = w / 2.0;
            for &(a, b) in &segs {
                let n = (b - a).normalize().perp() * half;
                let c = [a - n, b - n, b + n, a + n];
                out.push(PlanItem::Polygon {
                    id,
                    pen: Pen::Projection,
                    points: c.to_vec(),
                });
                line(&mut out, Pen::Symbol, c[0], c[2]);
                line(&mut out, Pen::Symbol, c[1], c[3]);
            }
        }
        DetailKind::Repeat { module, joint } => {
            let half = w / 2.0;
            let step = (module + joint).max(1e-3);
            for &(a, b) in &segs {
                let len = a.distance(b);
                let dir = (b - a) / len;
                let n = dir.perp() * half;
                let mut u = 0.0;
                while u < len - 1e-6 {
                    let e = (u + module).min(len);
                    let (p, q) = (a + dir * u, a + dir * e);
                    out.push(PlanItem::Polygon {
                        id,
                        pen: Pen::Projection,
                        points: vec![p - n, q - n, q + n, p + n],
                    });
                    u += step;
                }
            }
        }
        DetailKind::Region { hatch } => {
            let pts = d.points.clone();
            if pts.len() >= 3 {
                // a region masks what is under it, then takes its hatch
                out.push(PlanItem::Shade {
                    id,
                    points: pts.clone(),
                    rgb: [1.0, 1.0, 1.0],
                });
                if hatch != Hatch::Empty {
                    out.push(PlanItem::Fill {
                        id,
                        points: pts.clone(),
                        hatch,
                        rgb: None,
                    });
                }
                for i in 0..pts.len() {
                    line(&mut out, Pen::Fine, pts[i], pts[(i + 1) % pts.len()]);
                }
            }
        }
        DetailKind::Fill(f) => out.extend(fill_items(id, d, &f, None, mm)),
        DetailKind::BreakLine => {
            for &(a, b) in &segs {
                let len = a.distance(b);
                let dir = (b - a) / len;
                let n = dir.perp();
                let h = (len * 0.06).clamp(0.02, 0.3);
                let m = (a + b) / 2.0;
                let zig = [
                    a,
                    m - dir * h * 0.5,
                    m - dir * h * 0.15 + n * h,
                    m + dir * h * 0.15 - n * h,
                    m + dir * h * 0.5,
                    b,
                ];
                for z in zig.windows(2) {
                    line(&mut out, Pen::Symbol, z[0], z[1]);
                }
            }
        }
        DetailKind::Line(look) => {
            for &(a, b) in &segs {
                line(&mut out, Pen::Drafted(look), a, b);
            }
        }
        // one true arc, so its centre, quadrants and every point on it
        // snap, and a radius dimension can be put on it (George
        // 2026-12-11); its dashes run on round it on screen and paper
        DetailKind::Circle(look) => {
            if let Some((center, radius, a0, sweep)) = d.circle() {
                let (start, end) = if sweep >= 0.0 {
                    (a0, a0 + sweep)
                } else {
                    (a0 + sweep, a0)
                };
                out.push(PlanItem::Arc {
                    id,
                    pen: Pen::Drafted(look),
                    center,
                    radius,
                    start,
                    end,
                });
            }
        }
        // a small cross on paper, solid in its pen
        DetailKind::Point(look) => {
            if let Some(&p) = d.points.first() {
                let pen = Pen::Drafted(creabim_core::LineLook {
                    kind: creabim_core::LineType::Solid,
                    ..look
                });
                let h = POINT_ARM * mm;
                for v in [DVec2::new(h, h), DVec2::new(h, -h)] {
                    line(&mut out, pen, p - v, p + v);
                }
            }
        }
        DetailKind::Arc(look) | DetailKind::Curve(look) => {
            let path = drafted_path(d.kind, &d.points);
            // a curve's dashes run on round it, not again from each of
            // its short pieces: broken here, on paper's lengths
            let solid = creabim_core::LineLook {
                kind: creabim_core::LineType::Solid,
                ..look
            };
            let pieces = match look.kind.dashes() {
                Some(dashes) => {
                    let d: Vec<f64> = dashes.iter().map(|x| x * mm).collect();
                    crate::looks::dash_polyline(&path, &d, look.pen.mm() * mm)
                }
                None => vec![path],
            };
            for piece in pieces {
                for w in piece.windows(2) {
                    if w[0].distance(w[1]) > 1e-12 {
                        line(&mut out, Pen::Drafted(solid), w[0], w[1]);
                    }
                }
            }
        }
    }
    out
}

/// The path a drafted arc or curve runs along, as short straight pieces:
/// an arc from its first point to its second through its third (a
/// straight line while it has only two, or they are in a line); a curve
/// smoothly through all its points (centripetal Catmull-Rom), round
/// again when its last point is its first.
pub fn drafted_path(kind: DetailKind, pts: &[DVec2]) -> Vec<DVec2> {
    match kind {
        DetailKind::Arc(_) => {
            let [s, e, m, ..] = pts[..] else {
                return pts.to_vec();
            };
            let Some((c, r)) = crate::annotation::circle_through(s, m, e) else {
                return vec![s, e];
            };
            let tau = std::f64::consts::TAU;
            let t0 = (s - c).to_angle();
            let ccw = |p: DVec2| ((p - c).to_angle() - t0).rem_euclid(tau);
            let (se, sm) = (ccw(e), ccw(m));
            let sweep = if sm <= se { se } else { se - tau };
            let n = ((sweep.abs() / tau * 96.0).ceil() as usize).clamp(4, 96);
            (0..=n)
                .map(|i| c + DVec2::from_angle(t0 + sweep * i as f64 / n as f64) * r)
                .collect()
        }
        DetailKind::Curve(_) => smooth(pts),
        _ => pts.to_vec(),
    }
}

/// How many straight pieces an arc turning `sweep` radians is drawn in:
/// 96 to a whole circle, so it reads round on paper, and never fewer than
/// 24.
pub fn arc_steps(sweep: f64) -> usize {
    ((sweep.abs() / std::f64::consts::TAU * 96.0).ceil() as usize).clamp(24, 96)
}

/// A centripetal Catmull-Rom curve through `pts`.
fn smooth(pts: &[DVec2]) -> Vec<DVec2> {
    let mut p: Vec<DVec2> = pts.to_vec();
    p.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if p.len() < 3 {
        return p;
    }
    let closed = p.len() > 3 && p[0].distance(p[p.len() - 1]) < 1e-9;
    if closed {
        p.pop();
    }
    let n = p.len();
    let at = |i: isize| -> DVec2 {
        if closed {
            p[i.rem_euclid(n as isize) as usize]
        } else if i < 0 {
            // reflected past the ends, so the curve starts along its
            // first stretch
            p[0] * 2.0 - p[1]
        } else if i as usize >= n {
            p[n - 1] * 2.0 - p[n - 2]
        } else {
            p[i as usize]
        }
    };
    let spans = if closed { n } else { n - 1 };
    let steps = 16;
    let mut out = vec![p[0]];
    for k in 0..spans as isize {
        let (p0, p1, p2, p3) = (at(k - 1), at(k), at(k + 1), at(k + 2));
        let knot = |a: DVec2, b: DVec2| a.distance(b).sqrt().max(1e-9);
        let t1 = knot(p0, p1);
        let t2 = t1 + knot(p1, p2);
        let t3 = t2 + knot(p2, p3);
        for j in 1..=steps {
            let t = t1 + (t2 - t1) * j as f64 / steps as f64;
            let a1 = p0 * ((t1 - t) / t1) + p1 * (t / t1);
            let a2 = p1 * ((t2 - t) / (t2 - t1)) + p2 * ((t - t1) / (t2 - t1));
            let a3 = p2 * ((t3 - t) / (t3 - t2)) + p3 * ((t - t2) / (t3 - t2));
            let b1 = a1 * ((t2 - t) / t2) + a2 * (t / t2);
            let b2 = a2 * ((t3 - t) / (t3 - t1)) + a3 * ((t - t1) / (t3 - t1));
            out.push(b1 * ((t2 - t) / (t2 - t1)) + b2 * ((t - t1) / (t2 - t1)));
        }
    }
    out
}

/// The short reference a callout shows: the first word of the view's name
/// with a digit in it ("Detail 3 Eaves" shows 3), else its last word.
pub fn tag_of(name: &str) -> String {
    name.split_whitespace()
        .find(|w| w.chars().any(|c| c.is_ascii_digit()))
        .or_else(|| name.rsplit(' ').next())
        .unwrap_or(name)
        .to_string()
}

/// A callout's box on its parent view, and its number in a bubble at the
/// box's top right corner; `mm` is drawing units per paper millimetre.
pub fn callout_items(id: ElementId, name: &str, lo: DVec2, hi: DVec2, mm: f64) -> Vec<PlanItem> {
    let c = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)];
    let mut out: Vec<PlanItem> = (0..4)
        .map(|i| PlanItem::Line {
            id,
            pen: Pen::Symbol,
            a: c[i],
            b: c[(i + 1) % 4],
        })
        .collect();
    // a short leader out of the corner to the bubble
    let bubble = hi + DVec2::splat(4.5 * mm);
    out.push(PlanItem::Line {
        id,
        pen: Pen::Symbol,
        a: hi,
        b: bubble - DVec2::splat(2.5 * mm * std::f64::consts::FRAC_1_SQRT_2),
    });
    out.push(PlanItem::Label {
        id,
        at: bubble,
        text: tag_of(name),
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: DetailKind, pts: &[(f64, f64)]) -> DetailItem {
        DetailItem::new(
            ElementId::new(),
            kind,
            pts.iter().map(|&(x, y)| DVec2::new(x, y)).collect(),
        )
    }

    /// A fill draws its pick area, its hatch over its chosen background,
    /// its outline and its two texts; see-through puts no background down.
    #[test]
    fn a_fill_draws_as_chosen() {
        use creabim_core::{FillBack, FillLook};
        let pts = [(0.0, 0.0), (4.0, 0.0), (4.0, 2.5), (0.0, 2.5)];
        let mut f = FillLook::default();
        let d = item(DetailKind::Fill(f), &pts);
        let (area, per) = fill_texts(&d);
        assert_eq!(
            (area.as_str(), per.as_str()),
            ("P = 10,00 m²", "O = 13,00 m")
        );
        let ground = Some((Hatch::Ground, [0.5, 0.4, 0.3]));
        let id = ElementId::new();
        let fills = |items: &[PlanItem]| -> Vec<(Hatch, Option<[f32; 3]>)> {
            items
                .iter()
                .filter_map(|i| match i {
                    PlanItem::Fill { hatch, rgb, .. } => Some((*hatch, *rgb)),
                    _ => None,
                })
                .collect()
        };
        let texts = |items: &[PlanItem]| {
            items
                .iter()
                .filter(|i| matches!(i, PlanItem::Annotation { .. }))
                .count()
        };
        let lines = |items: &[PlanItem]| {
            items
                .iter()
                .filter(|i| {
                    matches!(
                        i,
                        PlanItem::Line {
                            pen: Pen::Drafted(_),
                            ..
                        }
                    )
                })
                .count()
        };
        let items = fill_items(id, &d, &f, ground, 0.05);
        assert!(items
            .iter()
            .any(|i| matches!(i, PlanItem::Room { rgb: None, .. })));
        assert_eq!(fills(&items), [(Hatch::Ground, None)]);
        assert!(fill_clear(&d));
        // the area written, the perimeter when asked for
        assert_eq!((lines(&items), texts(&items)), (4, 1));
        f.perimeter.show = true;
        assert_eq!(texts(&fill_items(id, &d, &f, ground, 0.05)), 2);
        f.back = FillBack::Colour;
        assert_eq!(
            fills(&fill_items(id, &d, &f, ground, 0.05)),
            [(Hatch::Ground, Some([0.5, 0.4, 0.3]))]
        );
        f.back = FillBack::White;
        f.hatch = false;
        assert_eq!(
            fills(&fill_items(id, &d, &f, ground, 0.05)),
            [(Hatch::Empty, Some([1.0; 3]))]
        );
        // no hatch, no background, no outline, no texts: only what picks it
        f.back = FillBack::None;
        f.outline = false;
        f.area.show = false;
        f.perimeter.show = false;
        let items = fill_items(id, &d, &f, ground, 0.05);
        assert_eq!(items.len(), 1);
        // the area over the perimeter in the middle; one dragged stays put
        f.area.show = true;
        f.perimeter.show = true;
        let (a, p) = (
            fill_text_at(&d, &f, false, 0.05),
            fill_text_at(&d, &f, true, 0.05),
        );
        assert!(a.y > p.y && (a.x - 2.0).abs() < 1e-9);
        f.perimeter.at = Some(DVec2::new(1.0, -0.5));
        assert!(fill_text_at(&d, &f, true, 0.05).distance(DVec2::new(3.0, 0.75)) < 1e-9);
    }

    #[test]
    fn each_kind_draws_within_its_band() {
        for kind in DetailKind::ALL {
            let pts: &[(f64, f64)] = if kind.is_area() {
                &[(0.0, 0.0), (1.0, 0.0), (1.0, 0.5)]
            } else {
                &[(0.0, 0.0), (1.0, 0.0)]
            };
            let d = item(kind, pts);
            let items = detail_items(ElementId::new(), &d, 0.01, MembraneLook::default());
            assert!(!items.is_empty(), "{kind:?} draws something");
            let (lo, hi) = crate::plan::PlanView { items }.bounds().unwrap();
            let reach = d.width.max(0.06) + 0.6;
            assert!(lo.y > -reach && hi.y < reach, "{kind:?}: {lo} {hi}");
            assert!(lo.x > -0.2 && hi.x < 1.2, "{kind:?}: {lo} {hi}");
        }
    }

    #[test]
    fn a_membrane_never_lies_on_the_line_it_follows() {
        let mut d = item(DetailKind::Membrane, &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]);
        // 1:10, a paper millimetre is 10 mm
        for look in MembraneLook::ALL {
            let items = detail_items(ElementId::new(), &d, 0.01, look);
            let lines: Vec<(Pen, DVec2, DVec2)> = items
                .iter()
                .filter_map(|i| match i {
                    PlanItem::Line { pen, a, b, .. } => Some((*pen, *a, *b)),
                    _ => None,
                })
                .collect();
            // the heavy line is 2 mm on paper to the left, mitred round the corner
            let heavy: Vec<_> = lines.iter().filter(|l| l.0 == Pen::Cut).collect();
            assert_eq!(heavy.len(), 2);
            assert!(heavy[0].1.distance(DVec2::new(0.0, 0.02)) < 1e-9);
            assert!(heavy[0].2.distance(DVec2::new(0.98, 0.02)) < 1e-9);
            assert!(
                lines.iter().all(|l| l.1.y > 1e-6 || l.1.x < 1.0 - 1e-6),
                "{look:?}"
            );
            assert!(
                lines.iter().any(|l| l.0 != Pen::Cut),
                "{look:?} has a partner"
            );
        }
        // flipped, it goes the other way
        d.flip = true;
        let items = detail_items(ElementId::new(), &d, 0.01, MembraneLook::Dashed);
        assert!(items.iter().any(|i| matches!(i,
            PlanItem::Line { pen: Pen::Cut, a, .. } if a.distance(DVec2::new(0.0, -0.02)) < 1e-9)));
    }

    #[test]
    fn bricks_repeat_along_the_path() {
        let d = item(
            DetailKind::Repeat {
                module: 0.215,
                joint: 0.01,
            },
            &[(0.0, 0.0), (0.9, 0.0)],
        );
        let units = detail_items(ElementId::new(), &d, 0.01, MembraneLook::default())
            .iter()
            .filter(|i| matches!(i, PlanItem::Polygon { .. }))
            .count();
        assert_eq!(units, 4);
    }

    #[test]
    fn a_drafted_line_keeps_its_pen_and_line_type() {
        let look = creabim_core::LineLook {
            pen: creabim_core::LinePen::Thick,
            kind: creabim_core::LineType::DashDotDot,
        };
        let d = item(
            DetailKind::Line(look),
            &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)],
        );
        let items = detail_items(ElementId::new(), &d, 0.01, MembraneLook::default());
        assert_eq!(items.len(), 2);
        assert!(items
            .iter()
            .all(|i| matches!(i, PlanItem::Line { pen: Pen::Drafted(l), .. } if *l == look)));
        // on paper: 0.20 mm, broken into a dash and two dots
        let s = crate::paper::pen_stroke(Pen::Drafted(look));
        assert!((s.width - 0.2).abs() < 1e-9);
        let (_, _, long) = crate::looks::Looks::plain(creabim_core::LineWeights::for_scale(100.0))
            .stroke(ElementId::new(), Pen::Drafted(look));
        assert_eq!(long.unwrap().len(), 6);
    }

    #[test]
    fn an_arc_runs_through_its_three_points_and_a_curve_through_all() {
        let look = creabim_core::LineLook::default();
        let p = DVec2::new;
        // start, end, a point on it: a half circle over the top
        let arc = drafted_path(
            DetailKind::Arc(look),
            &[p(-1.0, 0.0), p(1.0, 0.0), p(0.0, 1.0)],
        );
        assert!(arc.first().unwrap().distance(p(-1.0, 0.0)) < 1e-9);
        assert!(arc.last().unwrap().distance(p(1.0, 0.0)) < 1e-9);
        assert!(arc
            .iter()
            .all(|q| (q.length() - 1.0).abs() < 1e-9 && q.y > -1e-9));
        // the other way round when the point is underneath
        let under = drafted_path(
            DetailKind::Arc(look),
            &[p(-1.0, 0.0), p(1.0, 0.0), p(0.0, -1.0)],
        );
        assert!(under.iter().all(|q| q.y < 1e-9));
        let pts = [p(0.0, 0.0), p(1.0, 1.0), p(2.0, 0.0), p(3.0, 1.0)];
        let curve = drafted_path(DetailKind::Curve(look), &pts);
        for q in pts {
            assert!(curve.iter().any(|c| c.distance(q) < 1e-9), "{q}");
        }
        assert!(curve.len() > 30);
        // dashed: broken along the curve, in solid pieces
        let dashed = creabim_core::LineLook {
            kind: creabim_core::LineType::Dashed,
            ..look
        };
        let d = item(
            DetailKind::Curve(dashed),
            &[(0.0, 0.0), (1.0, 1.0), (2.0, 0.0)],
        );
        let items = detail_items(ElementId::new(), &d, 0.05, MembraneLook::default());
        assert!(items.iter().all(|i| matches!(i, PlanItem::Line { pen: Pen::Drafted(l), .. } if l.kind == creabim_core::LineType::Solid)));
    }
}
