//! View marks in the Classic family: a split bubble with the view's number
//! over the sheet it is placed on, a solid wedge pointing the way the view
//! looks, heavy line ends and a dash-dot line between them; callouts are a
//! dashed rounded box (a circle in a section) with a leader to the bubble.
//!
//! Every size here is on paper, so the marks read the same at every scale:
//! `mm` is drawing units per paper millimetre.

use crate::plan::{Pen, PlanItem};
use creabim_core::styles::{
    CalloutEdge, MarkerColour, MarkerFill, MarkerHead, MarkerLine, MarkerParts, MarkerPointer,
    MarkerText,
};
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;
use std::f64::consts::{PI, TAU};

/// The bubble's radius: a 10 mm bubble.
pub const BUBBLE: f64 = 5.0;

/// The number of the sheet `view` is placed on, or "–" until it is.
pub fn sheet_ref(model: &Model, view: ElementId) -> String {
    model
        .iter()
        .find_map(|e| match &e.kind {
            ElementKind::Viewport(vp) if vp.view == view => {
                crate::sheet::sheet_of(model, vp.sheet).map(|s| s.number.clone())
            }
            _ => None,
        })
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "–".into())
}

/// The number a view's marks carry: a section's letter ("Section A-A"
/// shows A), a detail's number, and an elevation's place among the
/// project's elevations.
pub fn number_of(model: &Model, view: ElementId) -> String {
    let Some(e) = model.get(view) else {
        return "–".into();
    };
    let elevation = |v: &creabim_core::View| {
        v.callout.is_none() && matches!(v.kind, creabim_core::ViewKind::Section { cut: false, .. })
    };
    if let ElementKind::View(v) = &e.kind {
        if elevation(v) {
            let n = model
                .iter()
                .filter(|x| matches!(&x.kind, ElementKind::View(w) if elevation(w)))
                .position(|x| x.id == view)
                .unwrap_or(0);
            return (n + 1).to_string();
        }
    }
    let tag = crate::detail::tag_of(&e.name);
    match tag.split_once('-') {
        Some((a, b)) if a == b && !a.is_empty() => a.to_string(),
        _ => tag,
    }
}

fn circle(id: ElementId, pen: Pen, c: DVec2, r: f64) -> PlanItem {
    PlanItem::Arc {
        id,
        pen,
        center: c,
        radius: r,
        start: 0.0,
        end: TAU,
    }
}

/// How a mark's text is written: its colour and weight.
#[derive(Clone, Copy)]
struct Ink {
    rgb: Option<[f32; 3]>,
    bold: bool,
}

/// The grey of a sheet number written beside its view's number.
const GREY: [f32; 3] = [0.42, 0.44, 0.41];
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

fn text_in(
    id: ElementId,
    at: DVec2,
    text: &str,
    size: f64,
    align: crate::paper::Anchor,
    ink: Ink,
    mm: f64,
) -> PlanItem {
    PlanItem::Text {
        id,
        at,
        text: text.to_string(),
        size,
        align,
        mm,
        rgb: ink.rgb,
        bold: ink.bold,
    }
}

/// The colour a mark's text takes: white on a filled head, the mark's
/// colour when it isn't ink, else the view's ink.
fn ink_of(parts: &MarkerParts, on_fill: bool) -> Ink {
    Ink {
        rgb: if on_fill {
            Some(WHITE)
        } else if parts.colour == MarkerColour::Ink {
            None
        } else {
            Some(parts.colour.rgb())
        },
        bold: on_fill,
    }
}

/// The points of a rounded box about `c`, `half` its half size and `k`
/// its corners' radius, counter-clockwise.
fn rounded_box(c: DVec2, half: DVec2, k: f64) -> Vec<DVec2> {
    let lo = c - half;
    let hi = c + half;
    let centres = [
        DVec2::new(hi.x - k, lo.y + k),
        hi - DVec2::splat(k),
        DVec2::new(lo.x + k, hi.y - k),
        lo + DVec2::splat(k),
    ];
    let mut pts = vec![];
    for (i, cc) in centres.into_iter().enumerate() {
        let a0 = -PI / 2.0 + i as f64 * PI / 2.0;
        for j in 0..=4 {
            pts.push(cc + DVec2::from_angle(a0 + PI / 2.0 * j as f64 / 4.0) * k);
        }
    }
    pts
}

fn circle_points(c: DVec2, r: f64) -> Vec<DVec2> {
    (0..32)
        .map(|i| c + DVec2::from_angle(TAU * i as f64 / 32.0) * r)
        .collect()
}

/// A closed outline as lines.
fn outline(id: ElementId, pen: Pen, pts: &[DVec2]) -> Vec<PlanItem> {
    (0..pts.len())
        .map(|i| PlanItem::Line {
            id,
            pen,
            a: pts[i],
            b: pts[(i + 1) % pts.len()],
        })
        .collect()
}

/// The pointer outside a head of radius `r` at `c`, pointing `look`.
fn pointer(id: ElementId, c: DVec2, r: f64, look: DVec2, parts: &MarkerParts, mm: f64) -> PlanItem {
    let rgb = match parts.pointer {
        MarkerPointer::AccentWedge => creabim_core::styles::ACCENT_RGB,
        _ => parts.colour.rgb(),
    };
    let points = match parts.pointer {
        MarkerPointer::Wedge | MarkerPointer::AccentWedge => {
            // from where its sides touch the head out to its tip,
            // following the head round so it never covers the text
            let tip = c + look * r * 2.0;
            let a0 = look.y.atan2(look.x);
            let half = (r / (2.0 * r)).acos(); // the tangents from the tip
            let mut pts = vec![tip];
            let n = 10;
            for i in 0..=n {
                let t = a0 - half + 2.0 * half * i as f64 / n as f64;
                pts.push(c + DVec2::from_angle(t) * r);
            }
            pts.reverse();
            pts
        }
        MarkerPointer::SmallArrow => {
            let base = c + look * (r + 0.8 * mm);
            let side = look.perp() * 1.3 * mm;
            vec![base - side, base + look * 2.0 * mm, base + side]
        }
    };
    PlanItem::Shade { id, points, rgb }
}

/// A head at `c`: `number` and `sheet` in its parts' way, and its pointer
/// toward `look` when there is one.
pub fn head(
    id: ElementId,
    c: DVec2,
    number: &str,
    sheet: &str,
    look: Option<DVec2>,
    parts: &MarkerParts,
    mm: f64,
) -> Vec<PlanItem> {
    use crate::paper::Anchor;
    let r = BUBBLE * mm;
    let mut out = vec![];
    let look = look.and_then(|l| l.try_normalize());
    let filled = parts.fill == MarkerFill::Filled && parts.head != MarkerHead::TextOnly;
    // the pointer first, so the head sits over it
    if let Some(look) = look {
        let reach = if parts.head == MarkerHead::TextOnly {
            0.0
        } else {
            r
        };
        out.push(pointer(id, c, reach.max(0.5 * mm), look, parts, mm));
    }
    let shape = match parts.head {
        MarkerHead::Circle => Some(circle_points(c, r)),
        MarkerHead::RoundedBox => Some(rounded_box(c, DVec2::new(r, r * 0.86), 1.4 * mm)),
        MarkerHead::TextOnly => None,
    };
    if let Some(pts) = &shape {
        if filled {
            out.push(PlanItem::Shade {
                id,
                points: pts.clone(),
                rgb: parts.colour.rgb(),
            });
        }
        match parts.head {
            MarkerHead::Circle => out.push(circle(id, Pen::Symbol, c, r)),
            _ => out.extend(outline(id, Pen::Symbol, pts)),
        }
    }
    let ink = ink_of(parts, filled);
    let long = number.chars().count() > 2;
    match parts.text {
        // no sheet number: the view's number alone, in the middle
        MarkerText::Split if sheet.is_empty() => {
            out.push(text_in(
                id,
                c,
                number,
                if long { 2.6 } else { 3.2 },
                Anchor::Middle,
                Ink {
                    bold: ink.bold || shape.is_none(),
                    ..ink
                },
                mm,
            ));
        }
        MarkerText::Split => {
            if shape.is_some() && !filled {
                out.push(PlanItem::Line {
                    id,
                    pen: Pen::Symbol,
                    a: c - DVec2::X * r,
                    b: c + DVec2::X * r,
                });
            }
            let big = if long { 2.6 } else { 3.2 };
            out.push(text_in(
                id,
                c + DVec2::Y * 2.1 * mm,
                number,
                big,
                Anchor::Middle,
                Ink {
                    bold: ink.bold || shape.is_none(),
                    ..ink
                },
                mm,
            ));
            let sheet_ink = if shape.is_none() && ink.rgb.is_none() {
                Ink {
                    rgb: Some(GREY),
                    bold: false,
                }
            } else {
                Ink { bold: false, ..ink }
            };
            out.push(text_in(
                id,
                c - DVec2::Y * 2.1 * mm,
                sheet,
                1.9,
                Anchor::Middle,
                sheet_ink,
                mm,
            ));
        }
        MarkerText::Inline => {
            if shape.is_some() {
                // "A · A301" across the head
                let size = if long { 1.9 } else { 2.2 };
                out.push(text_in(
                    id,
                    c,
                    &if sheet.is_empty() {
                        number.to_string()
                    } else {
                        format!("{number} · {sheet}")
                    },
                    size,
                    Anchor::Middle,
                    ink,
                    mm,
                ));
            } else {
                // the number in semibold, the sheet beside it in grey
                out.push(text_in(
                    id,
                    c - DVec2::X * 0.4 * mm,
                    number,
                    3.0,
                    Anchor::End,
                    Ink { bold: true, ..ink },
                    mm,
                ));
                out.push(text_in(
                    id,
                    c + DVec2::X * 0.4 * mm,
                    sheet,
                    1.9,
                    Anchor::Start,
                    Ink {
                        rgb: ink.rgb.or(Some(GREY)),
                        bold: false,
                    },
                    mm,
                ));
            }
        }
    }
    out.retain(|it| !matches!(it, PlanItem::Text { text, .. } if text.is_empty()));
    out
}

/// A split bubble at `c` in the Classic family: `number` above the line,
/// `sheet` below, and a wedge pointing `look` when there is one.
pub fn bubble(
    id: ElementId,
    c: DVec2,
    number: &str,
    sheet: &str,
    look: Option<DVec2>,
    mm: f64,
) -> Vec<PlanItem> {
    head(id, c, number, sheet, look, &MarkerParts::default(), mm)
}

/// A section line from `a` to `b` looking to its left (or an elevation
/// mark at its middle when `cut` is off), drawn with `parts`.
#[allow(clippy::too_many_arguments)]
pub fn section(
    id: ElementId,
    number: &str,
    sheet: &str,
    a: DVec2,
    b: DVec2,
    cut: bool,
    parts: &MarkerParts,
    mm: f64,
) -> Vec<PlanItem> {
    section_moved(id, number, sheet, a, b, cut, parts, mm, &[])
}

/// How far each head of a section's (or an elevation's) mark was dragged
/// in the plan `plan`, in drawing units: the head at the line's start,
/// then the one at its end (George 2026-12-09: the text "3-3'" lay over
/// its line). Kept in the plan view's [`creabim_core::View::label_moves`]
/// as the section's labels 0 and 1, paper mm.
pub fn head_moves(plan: &creabim_core::View, section: ElementId, mm: f64) -> [DVec2; 2] {
    let by = |n: u32| {
        plan.label_moves
            .iter()
            .find(|m| m.of == section && m.n == n)
            .map_or(DVec2::ZERO, |m| m.by * mm)
    };
    [by(0), by(1)]
}

/// The heads of a mark moved where they were dragged: of each item that
/// belongs to a head (its texts; with a bubble, the bubble and its wedge
/// too, never the line's heavy ends) the head nearest, `ends[k]`, moved
/// by `moved[k]`.
fn move_heads(out: &mut [PlanItem], ends: &[DVec2], moved: &[DVec2], text_only: bool) {
    if moved.iter().all(|m| *m == DVec2::ZERO) {
        return;
    }
    for it in out.iter_mut() {
        let head = match it {
            PlanItem::Text { .. } => true,
            PlanItem::Arc { .. } | PlanItem::Shade { .. } | PlanItem::Polygon { .. } => !text_only,
            PlanItem::Line { pen, .. } => !text_only && *pen == Pen::Symbol,
            _ => false,
        };
        if !head {
            continue;
        }
        let Some((lo, hi)) = it.bounds() else {
            continue;
        };
        let c = (lo + hi) / 2.0;
        let Some(k) = (0..ends.len().min(moved.len()))
            .min_by(|&i, &j| ends[i].distance(c).total_cmp(&ends[j].distance(c)))
        else {
            continue;
        };
        let by = moved[k];
        match it {
            PlanItem::Line { a, b, .. } => {
                *a += by;
                *b += by;
            }
            PlanItem::Arc { center, .. } => *center += by,
            PlanItem::Text { at, .. } => *at += by,
            PlanItem::Shade { points, .. } | PlanItem::Polygon { points, .. } => {
                points.iter_mut().for_each(|p| *p += by)
            }
            _ => {}
        }
    }
}

/// How far a box of half size `half` reaches from its middle toward `d`.
fn reach(half: DVec2, d: DVec2) -> f64 {
    d.x.abs() * half.x + d.y.abs() * half.y
}

/// [`section`] with its heads dragged by `moved` (see [`head_moves`]).
#[allow(clippy::too_many_arguments)]
pub fn section_moved(
    id: ElementId,
    number: &str,
    sheet: &str,
    a: DVec2,
    b: DVec2,
    cut: bool,
    parts: &MarkerParts,
    mm: f64,
    moved: &[DVec2],
) -> Vec<PlanItem> {
    let text_only = parts.head == MarkerHead::TextOnly;
    let mut out = section_items(id, number, sheet, a, b, cut, parts, mm);
    let ends = if cut { vec![a, b] } else { vec![(a + b) / 2.0] };
    move_heads(&mut out, &ends, moved, text_only);
    out
}

#[allow(clippy::too_many_arguments)]
fn section_items(
    id: ElementId,
    number: &str,
    sheet: &str,
    a: DVec2,
    b: DVec2,
    cut: bool,
    parts: &MarkerParts,
    mm: f64,
) -> Vec<PlanItem> {
    let along = (b - a).normalize_or_zero();
    let look = along.perp();
    let mut out = vec![];
    let text_only = parts.head == MarkerHead::TextOnly;
    let r = BUBBLE * mm;
    if !cut {
        let c = (a + b) / 2.0;
        if text_only {
            // the number over a small arrow, the sheet below it
            out.push(pointer(id, c, 0.5 * mm, look, parts, mm));
            let ink = ink_of(parts, false);
            // behind the arrow, clear of the line however it lies
            let half = DVec2::new(crate::paper::text_width(number, 3.0) * 1.1, 3.0) * mm / 2.0;
            out.push(text_in(
                id,
                c - look * (reach(half, look) + 0.8 * mm),
                number,
                3.0,
                crate::paper::Anchor::Middle,
                Ink { bold: true, ..ink },
                mm,
            ));
            if !sheet.is_empty() {
                out.push(text_in(
                    id,
                    c + look * 5.6 * mm,
                    sheet,
                    1.9,
                    crate::paper::Anchor::Middle,
                    Ink {
                        rgb: ink.rgb.or(Some(GREY)),
                        bold: false,
                    },
                    mm,
                ));
            }
        } else {
            out.extend(head(id, c, number, sheet, Some(look), parts, mm));
        }
        return out;
    }
    let stub = 6.0 * mm;
    let len = a.distance(b);
    let heavy_ends = matches!(parts.line, MarkerLine::FullHeavyEnds | MarkerLine::EndsOnly);
    if heavy_ends {
        for (p, d) in [(a, along), (b, -along)] {
            out.push(PlanItem::Line {
                id,
                pen: Pen::Cut,
                a: p,
                b: p + d * stub.min(len / 2.0),
            });
        }
    }
    match parts.line {
        MarkerLine::FullHeavyEnds if len > stub * 2.0 => out.push(PlanItem::Line {
            id,
            pen: Pen::Grid,
            a: a + along * stub,
            b: b - along * stub,
        }),
        MarkerLine::EndsOnly if len > stub * 2.0 => out.push(PlanItem::Line {
            id,
            pen: Pen::Hidden,
            a: a + along * stub,
            b: b - along * stub,
        }),
        MarkerLine::Thin => out.push(PlanItem::Line {
            id,
            pen: Pen::Grid,
            a,
            b,
        }),
        _ => {}
    }
    for p in [a, b] {
        if text_only {
            // the arrow at the line's end, the label beyond the end beside
            // it: clear of the line and the arrow whichever way the line
            // runs (George 2026-12-09: "3-3'" lay over an upright line)
            out.push(pointer(id, p, 0.5 * mm, look, parts, mm));
            let out_dir = if p == a { -along } else { along };
            let width = crate::paper::text_width(number, 3.0) * 1.1
                + if sheet.is_empty() {
                    0.0
                } else {
                    0.8 + crate::paper::text_width(sheet, 1.9)
                };
            let half = DVec2::new(width, 3.0) * mm / 2.0;
            let c = p + out_dir * (reach(half, out_dir) + 1.6 * mm) + look * 2.3 * mm;
            if sheet.is_empty() {
                out.push(text_in(
                    id,
                    c,
                    number,
                    3.0,
                    crate::paper::Anchor::Middle,
                    Ink {
                        bold: true,
                        ..ink_of(parts, false)
                    },
                    mm,
                ));
            } else {
                // "3 A301": the number's end and the sheet's start about
                // the middle, as an inline head writes them
                let shift = (crate::paper::text_width(number, 3.0) * 1.1
                    - crate::paper::text_width(sheet, 1.9))
                    / 2.0
                    * mm;
                out.extend(head(
                    id,
                    c + DVec2::X * shift,
                    number,
                    sheet,
                    None,
                    &MarkerParts {
                        text: MarkerText::Inline,
                        ..*parts
                    },
                    mm,
                ));
            }
        } else {
            let d = if p == a { -along } else { along };
            out.extend(head(id, p + d * r, number, sheet, Some(look), parts, mm));
        }
    }
    out
}

/// A callout's box from `lo` to `hi` (a circle when `round`), edged in
/// `parts`' way, with its head: on a leader (outline heads), sitting on
/// the edge (filled heads), or as a dark label tab (text only).
#[allow(clippy::too_many_arguments)]
pub fn callout(
    id: ElementId,
    number: &str,
    sheet: &str,
    lo: DVec2,
    hi: DVec2,
    round: bool,
    parts: &MarkerParts,
    mm: f64,
) -> Vec<PlanItem> {
    let mut out = vec![];
    let (line_pen, arc_pen) = match parts.edge {
        CalloutEdge::Dashed => (Pen::Hidden, Pen::Symbol),
        CalloutEdge::SolidThin => (Pen::Symbol, Pen::Symbol),
        CalloutEdge::Solid2 => (Pen::Cut, Pen::Cut),
    };
    let c = (lo + hi) / 2.0;
    let rad = (hi - lo).abs().min_element() / 2.0;
    // where a head on a leader starts, and where one on the edge sits
    let (corner, top_left) = if round {
        let n = 24;
        let step = if parts.edge == CalloutEdge::Dashed {
            2
        } else {
            1
        };
        for i in (0..n).step_by(step) {
            out.push(PlanItem::Arc {
                id,
                pen: arc_pen,
                center: c,
                radius: rad,
                start: TAU * i as f64 / n as f64,
                end: TAU * (i + 1) as f64 / n as f64,
            });
        }
        (
            c + DVec2::from_angle(PI / 4.0) * rad,
            c + DVec2::from_angle(3.0 * PI / 4.0) * rad,
        )
    } else {
        let size = hi - lo;
        let k = (3.0 * mm).min(size.min_element() / 3.0);
        let cs = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)];
        for i in 0..4 {
            let (p, q) = (cs[i], cs[(i + 1) % 4]);
            let d = (q - p).normalize_or_zero();
            out.push(PlanItem::Line {
                id,
                pen: line_pen,
                a: p + d * k,
                b: q - d * k,
            });
        }
        let centres = [
            lo + DVec2::splat(k),
            DVec2::new(hi.x - k, lo.y + k),
            hi - DVec2::splat(k),
            DVec2::new(lo.x + k, hi.y - k),
        ];
        for (i, cc) in centres.into_iter().enumerate() {
            let start = PI + i as f64 * PI / 2.0;
            out.push(PlanItem::Arc {
                id,
                pen: arc_pen,
                center: cc,
                radius: k,
                start,
                end: start + PI / 2.0,
            });
        }
        (
            hi - DVec2::splat(k) + DVec2::splat(k * std::f64::consts::FRAC_1_SQRT_2),
            DVec2::new(lo.x, hi.y),
        )
    };
    let r = BUBBLE * mm;
    if parts.head == MarkerHead::TextOnly {
        // a dark tab on the top edge: "3 · A501" in white
        let label = format!("{number} · {sheet}");
        let w = crate::paper::text_width(&label, 2.4) * mm + 3.0 * mm;
        let h = 4.2 * mm;
        let at = if round {
            top_left + DVec2::new(rad * 0.9, h * 0.2)
        } else {
            top_left + DVec2::new(2.0 * mm + w / 2.0, h * 0.25)
        };
        let pts = rounded_box(at, DVec2::new(w / 2.0, h / 2.0), 0.8 * mm);
        out.push(PlanItem::Shade {
            id,
            points: pts,
            rgb: parts.colour.rgb(),
        });
        out.push(text_in(
            id,
            at,
            &label,
            2.4,
            crate::paper::Anchor::Middle,
            Ink {
                rgb: Some(WHITE),
                bold: true,
            },
            mm,
        ));
    } else if parts.fill == MarkerFill::Filled {
        // the head sits on the edge
        let at = if round {
            c + DVec2::from_angle(PI / 3.0) * rad
        } else {
            DVec2::new(hi.x, hi.y)
        };
        out.extend(head(id, at, number, sheet, None, parts, mm));
    } else {
        let at = corner + DVec2::new(9.0, 6.0) * mm;
        let d = (at - corner).normalize_or_zero();
        out.push(PlanItem::Line {
            id,
            pen: Pen::Symbol,
            a: corner,
            b: at - d * r,
        });
        out.extend(head(id, at, number, sheet, None, parts, mm));
    }
    out
}

/// A section line that is broken in the middle or steps aside (see
/// [`creabim_core::SectionLine`]): its heads at its two ends, heavy
/// strokes there and at each corner, and, unless it is broken, a thin
/// line between them.
#[allow(clippy::too_many_arguments)]
pub fn section_along(
    id: ElementId,
    number: &str,
    sheet: &str,
    a: DVec2,
    b: DVec2,
    line: &creabim_core::SectionLine,
    parts: &MarkerParts,
    mm: f64,
    moved: &[DVec2],
) -> Vec<PlanItem> {
    let along = (b - a).normalize_or_zero();
    let look = along.perp();
    let len = a.distance(b);
    let stretches = line.stretches(len);
    let last = stretches.last().map_or(0.0, |s| s.2);
    // the heads and heavy ends of a straight line, the far one moved to
    // where the line ends
    let ends = MarkerParts {
        line: MarkerLine::EndsOnly,
        ..*parts
    };
    let stub = 6.0 * mm;
    let mut out: Vec<PlanItem> = section(id, number, sheet, a, b, true, &ends, mm)
        .into_iter()
        .filter(|it| {
            !matches!(
                it,
                PlanItem::Line {
                    pen: Pen::Hidden,
                    ..
                }
            )
        })
        .collect();
    for it in out.iter_mut() {
        let Some((lo, hi)) = it.bounds() else {
            continue;
        };
        let c = (lo + hi) / 2.0;
        if c.distance(b) < c.distance(a) {
            let by = look * last;
            match it {
                PlanItem::Line { a, b, .. } => {
                    *a += by;
                    *b += by;
                }
                PlanItem::Arc { center, .. } => *center += by,
                PlanItem::Text { at, .. } => *at += by,
                PlanItem::Shade { points, .. } | PlanItem::Polygon { points, .. } => {
                    points.iter_mut().for_each(|p| *p += by)
                }
                _ => {}
            }
        }
    }
    move_heads(
        &mut out,
        &[a, b + look * last],
        moved,
        parts.head == MarkerHead::TextOnly,
    );
    let at = |x: f64, aside: f64| a + along * x + look * aside;
    let mut thin = |p: DVec2, q: DVec2| {
        if !line.gap && p.distance(q) > 1e-6 && (q - p).dot(along) > 0.0 {
            out.push(PlanItem::Line {
                id,
                pen: Pen::Grid,
                a: p,
                b: q,
            });
        }
    };
    let n = stretches.len();
    let mut corners = vec![];
    for (k, &(from, to, aside)) in stretches.iter().enumerate() {
        let short = stub.min((to - from) / 2.0);
        thin(at(from + short, aside), at(to - short, aside));
        if k + 1 < n {
            let next = stretches[k + 1].2;
            // the corner: heavy in to it, across, and out of it
            corners.push((at(to - short, aside), at(to, aside)));
            corners.push((at(to, aside), at(to, next)));
            let out_short = stub.min((stretches[k + 1].1 - to) / 2.0);
            corners.push((at(to, next), at(to + out_short, next)));
        }
    }
    for (p, q) in corners {
        out.push(PlanItem::Line {
            id,
            pen: Pen::Cut,
            a: p,
            b: q,
        });
    }
    out
}

/// In a plan's items, the section and elevation marks redrawn with
/// `parts`: each section view's own items are taken out and its marks put
/// in their place.
/// `plan` is the plan drawn, whose [`creabim_core::View::label_moves`]
/// keep where each mark's text was dragged ([`head_moves`]).
pub fn restyle_sections(
    model: &Model,
    plan: Option<&creabim_core::View>,
    items: &mut Vec<PlanItem>,
    parts: &MarkerParts,
    mm: f64,
) {
    let mut seen: Vec<ElementId> = vec![];
    items.retain(|it| {
        let id = it.id();
        let is_section = matches!(
            model.get(id).map(|e| &e.kind),
            Some(ElementKind::View(v)) if v.callout.is_none()
                && matches!(v.kind, creabim_core::ViewKind::Section { .. })
        );
        if is_section && !seen.contains(&id) {
            seen.push(id);
        }
        !is_section
    });
    for id in seen {
        let Some(e) = model.get(id) else { continue };
        let ElementKind::View(v) = &e.kind else {
            continue;
        };
        if let creabim_core::ViewKind::Section {
            start, end, cut, ..
        } = v.kind
        {
            let number = number_of(model, id);
            // a section's or an elevation's mark carries its number only:
            // no sheet reference is printed by it (George, 2026-11-20)
            let sheet = String::new();
            let moved = plan.map_or([DVec2::ZERO; 2], |p| head_moves(p, id, mm));
            if cut && !v.line.is_plain() {
                items.extend(section_along(
                    id, &number, &sheet, start, end, &v.line, parts, mm, &moved,
                ));
            } else {
                items.extend(section_moved(
                    id, &number, &sheet, start, end, cut, parts, mm, &moved,
                ));
            }
        }
    }
}

/// The texts of the section and elevation marks in a plan's `items`:
/// the section, the text's number among its texts (0 at the line's
/// start, 1 at its end, as [`head_moves`] counts them) and the corners of
/// its text, for dragging the text on its own.
pub fn section_texts(model: &Model, items: &[PlanItem]) -> Vec<(ElementId, u32, DVec2, DVec2)> {
    let mut count: std::collections::HashMap<ElementId, u32> = Default::default();
    let mut out = vec![];
    for it in items {
        let PlanItem::Text { id, .. } = it else {
            continue;
        };
        let section = matches!(
            model.get(*id).map(|e| &e.kind),
            Some(ElementKind::View(v)) if v.callout.is_none()
                && matches!(v.kind, creabim_core::ViewKind::Section { .. })
        );
        if !section {
            continue;
        }
        let n = count.entry(*id).or_default();
        let pts = it.extent();
        if let Some(first) = pts.first() {
            let (lo, hi) = pts
                .iter()
                .fold((*first, *first), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            out.push((*id, *n, lo, hi));
        }
        *n += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_without_a_sheet_shows_only_its_number() {
        for parts in creabim_core::styles::MarkerFamily::ALL
            .iter()
            .filter_map(|f| f.parts())
        {
            for cut in [true, false] {
                let items = section(
                    ElementId::new(),
                    "A",
                    "",
                    DVec2::ZERO,
                    DVec2::new(10.0, 0.0),
                    cut,
                    &parts,
                    0.1,
                );
                let texts: Vec<&str> = items
                    .iter()
                    .filter_map(|i| match i {
                        PlanItem::Text { text, .. } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect();
                assert!(texts.iter().all(|t| *t == "A"), "{texts:?}");
                assert!(!texts.is_empty());
            }
        }
    }

    #[test]
    fn a_classic_section_has_two_split_bubbles_and_heavy_ends() {
        let id = ElementId::new();
        let items = section(
            id,
            "A",
            "A301",
            DVec2::ZERO,
            DVec2::new(10.0, 0.0),
            true,
            &MarkerParts::default(),
            0.1,
        );
        let texts: Vec<&str> = items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, ["A", "A301", "A", "A301"]);
        let heavy = items
            .iter()
            .filter(|i| matches!(i, PlanItem::Line { pen: Pen::Cut, .. }))
            .count();
        assert_eq!(heavy, 2);
        // the wedges point the way the view looks: to the left of the line
        for i in &items {
            if let PlanItem::Shade { points, .. } = i {
                assert!(points.iter().any(|p| p.y > 0.9), "{points:?}");
                assert!(points.iter().all(|p| p.y > -1e-9));
            }
        }
    }

    /// George 2026-12-09: in the Minimal family the "3-3'" of an upright
    /// section lay over its line; it stands clear of the line whichever
    /// way the line runs, and a dragged text moves on its own.
    #[test]
    fn a_text_only_mark_stands_clear_of_its_line_and_moves_alone() {
        let parts = creabim_core::styles::MarkerFamily::Minimal.parts().unwrap();
        let mm = 0.05;
        for (a, b) in [
            (DVec2::ZERO, DVec2::new(0.0, 12.0)),
            (DVec2::ZERO, DVec2::new(12.0, 0.0)),
            (DVec2::new(3.0, 1.0), DVec2::new(-5.0, 9.0)),
        ] {
            let id = ElementId::new();
            let items = section(id, "3-3´", "", a, b, true, &parts, mm);
            let along = (b - a).normalize();
            for it in &items {
                if let PlanItem::Text { .. } = it {
                    let (lo, hi) = it.bounds().unwrap();
                    // every corner of the text lies past one of the ends
                    let corners = [lo, hi, DVec2::new(lo.x, hi.y), DVec2::new(hi.x, lo.y)];
                    let past_a = corners.iter().all(|p| (*p - a).dot(along) < 0.0);
                    let past_b = corners.iter().all(|p| (*p - b).dot(along) > 0.0);
                    assert!(past_a || past_b, "{a} {b}: {lo} {hi}");
                }
            }
            let by = DVec2::new(1.0, 0.5);
            let moved = section_moved(id, "3-3´", "", a, b, true, &parts, mm, &[DVec2::ZERO, by]);
            let texts = |v: &[PlanItem]| -> Vec<DVec2> {
                v.iter()
                    .filter_map(|i| match i {
                        PlanItem::Text { at, .. } => Some(*at),
                        _ => None,
                    })
                    .collect()
            };
            let (t0, t1) = (texts(&items), texts(&moved));
            assert_eq!(t1, vec![t0[0], t0[1] + by]);
            // the line and the arrows stay
            let rest = |v: &[PlanItem]| {
                v.iter()
                    .filter(|i| !matches!(i, PlanItem::Text { .. }))
                    .map(|i| format!("{i:?}"))
                    .collect::<Vec<_>>()
            };
            assert_eq!(rest(&items), rest(&moved));
        }
    }

    #[test]
    fn the_sheet_reference_waits_for_a_sheet() {
        let m = creabim_core::sample::sample_house();
        let placed = m.iter().find_map(|e| match &e.kind {
            ElementKind::Viewport(vp) => Some(vp.view),
            _ => None,
        });
        if let Some(v) = placed {
            assert_ne!(sheet_ref(&m, v), "–");
        }
        assert_eq!(sheet_ref(&m, ElementId::new()), "–");
    }

    #[test]
    fn a_bubbles_text_fits_inside_the_bubble() {
        // at 1:50 in metres, 0.05 units to a paper millimetre
        let mm = 0.05;
        let c = DVec2::new(3.0, 4.0);
        let r = BUBBLE * mm;
        let items = bubble(ElementId::new(), c, "12", "A-101", None, mm);
        let texts: Vec<_> = items
            .iter()
            .filter(|i| matches!(i, PlanItem::Text { .. }))
            .collect();
        assert_eq!(texts.len(), 2);
        for t in texts {
            let (lo, hi) = t.bounds().unwrap();
            for p in [lo, hi, DVec2::new(lo.x, hi.y), DVec2::new(hi.x, lo.y)] {
                assert!(
                    p.distance(c) <= r * 1.05,
                    "{t:?} reaches {} from the centre of a bubble of {r}",
                    p.distance(c)
                );
            }
        }
    }
}
