//! A road or footpath in the site plan ([`creabim_core::road`]): its axis
//! dash-dot, each curve's radius and widening, its width dimensioned
//! across, its kerbs and a note naming what it is and its build-up
//! (George 2026-12-18: draw the access road with its curves, radii and
//! build-up by load).

use crate::plan::{Pen, PlanItem};
use creabim_core::road::{self, Road, RoadKind};
use creabim_core::site::SiteForm;
use creabim_core::{ElementId, ElementKind, LineLook, LinePen, LineType, Model};
use glam::DVec2;

/// The road an element is laid from, and its build-up's name.
pub fn road_of(model: &Model, id: ElementId) -> Option<(&Road, &str)> {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Site(s)) => match &s.form {
            SiteForm::Area {
                road: Some(r),
                buildup,
                ..
            } => Some((r, buildup.as_str())),
            _ => None,
        },
        _ => None,
    }
}

fn num(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

/// Draw the roads among `items` (a site plan at `mm` drawing units per
/// paper mm).
pub fn road_lines(model: &Model, items: &mut Vec<PlanItem>, mm: f64) {
    let mut done: Vec<ElementId> = vec![];
    for it in items.iter() {
        let id = it.id();
        if !done.contains(&id) && road_of(model, id).is_some() {
            done.push(id);
        }
    }
    for id in done {
        if let Some((r, b)) = road_of(model, id) {
            items.extend(annotations(id, r, b, mm));
        }
    }
}

/// What a road adds to its area's outline.
pub fn annotations(id: ElementId, r: &Road, buildup: &str, mm: f64) -> Vec<PlanItem> {
    let mut out = vec![];
    let axis = r.axis_points();
    if axis.len() < 2 {
        return out;
    }
    let pen = Pen::Drafted(LineLook {
        pen: LinePen::VeryThin,
        kind: LineType::DashDot,
    });
    for w in axis.windows(2) {
        out.push(PlanItem::Line {
            id,
            pen,
            a: w[0],
            b: w[1],
        });
    }
    let look = crate::annotation::TextLook::default();
    let text = |at: DVec2, text: String| PlanItem::Text {
        id,
        at,
        text,
        size: look.size,
        align: crate::paper::Anchor::Middle,
        mm,
        rgb: None,
        bold: false,
    };
    let (dl, dr) = r.offsets();
    let line = look.size * 1.6 * mm;
    // each curve: its radius and widening inside it, off the axis
    for c in r.curves() {
        if c.radius <= 0.0 {
            continue;
        }
        let Some((p, n)) = r.at((c.from + c.to) / 2.0) else {
            continue;
        };
        let (inside, off) = if c.left { (n, dl) } else { (-n, dr) };
        let w = if c.widen_left == c.left {
            c.widening
        } else {
            0.0
        };
        let at = p + inside * (off + w + 1.5 * line);
        out.push(text(at, format!("R = {}", num(c.axis_radius))));
        if c.widening > 0.0 {
            out.push(text(
                at + inside * line,
                format!("rozšírenie {}", num(c.widening * c.reached.min(1.0))),
            ));
        }
    }
    // its width across the longest straight, in its middle
    let curves = r.curves();
    let len = r.length();
    let mut gaps: Vec<(f64, f64)> = vec![];
    let mut s0 = 0.0;
    for c in &curves {
        let ramp = if c.widening > 0.0 {
            r.ramp() / 2.0
        } else {
            0.0
        };
        gaps.push((s0, c.from - ramp));
        s0 = c.to + ramp;
    }
    gaps.push((s0, len));
    let best = gaps
        .iter()
        .copied()
        .filter(|(a, b)| b > a)
        .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
        .unwrap_or((0.0, len));
    let mid = (best.0 + best.1) / 2.0;
    if let Some((p, n)) = r.at(mid) {
        out.push(PlanItem::Dimension {
            id,
            a: p + n * dl,
            b: p - n * dr,
            offset: 0.0,
            text: num(dl + dr),
            look,
            witness: None,
            breaks: vec![],
            below: None,
            place: Default::default(),
        });
        // the note: what it is and what it is built of, beside the
        // dimension
        let d = (best.1 - best.0).min(12.0) / 4.0;
        let (q, m) = r.at(mid + d).unwrap_or((p, n));
        let side = q - m * (dr + 1.5 * line);
        let what = match r.kind {
            RoadKind::Road => format!(
                "KOMUNIKÁCIA {}{}",
                if r.lanes > 1 {
                    "dvojpruhová"
                } else {
                    "jednopruhová"
                },
                if r.is_fire_access() {
                    ", príjazd pre hasičov"
                } else {
                    ""
                }
            ),
            RoadKind::Footpath => "CHODNÍK".to_string(),
            RoadKind::SharedPath => "CHODNÍK pre chodcov a cyklistov".to_string(),
        };
        let mut lines = vec![what];
        if r.kind.is_road() {
            lines.push(format!(
                "a = {}, e = {}, vn = {} km/h",
                num(r.lane),
                num(r.edge),
                r.speed
            ));
        }
        if let Some(b) = creabim_core::paving::buildup(buildup) {
            lines.push(format!("skladba {}", short(b.name)));
            lines.push(format!(
                "{} mm, {}",
                (b.layers.iter().map(|l| l.thickness).sum::<f64>() * 1000.0).round(),
                b.source
            ));
        }
        for (i, l) in lines.iter().enumerate() {
            out.push(text(side - m * (line * i as f64), l.clone()));
        }
    }
    // kerbs: their height beside each edge, near its start
    let [le, re] = r.edges();
    for (k, (h, edge)) in r.kerbs.iter().zip([&le, &re]).enumerate() {
        let Some(h) = *h else {
            continue;
        };
        let Some((p, n)) = r.at((len * 0.25).min(5.0)) else {
            continue;
        };
        let n = if k == 0 { n } else { -n };
        let foot = edge
            .iter()
            .copied()
            .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
            .unwrap_or(p + n * dl);
        out.push(text(
            foot + n * line,
            format!("obrubník +{:.0} mm", h * 1000.0),
        ));
    }
    let _ = road::MOK;
    out
}

/// A build-up's name short for the drawing: "TP 01/2014 – D".
pub fn short(name: &str) -> String {
    match name.find(':') {
        Some(i) => name[..i].to_string(),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::road::RoadKind;

    #[test]
    fn a_road_draws_its_axis_radius_width_and_build_up() {
        let mut r = Road::new(
            RoadKind::Road,
            vec![DVec2::ZERO, DVec2::new(60.0, 0.0), DVec2::new(60.0, 60.0)],
        );
        r.radii = vec![0.0, 25.0, 0.0];
        r.kerbs = [Some(0.03), None];
        let b = road::default_buildup(RoadKind::Road);
        let items = annotations(ElementId::new(), &r, b.name, 0.2);
        let texts: Vec<&str> = items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"R = 25,00"), "{texts:?}");
        assert!(texts.contains(&"rozšírenie 1,45"), "{texts:?}");
        assert!(texts
            .iter()
            .any(|t| t.starts_with("skladba TP 01/2014 – D")));
        assert!(texts.iter().any(|t| t.starts_with("obrubník +30 mm")));
        assert!(items
            .iter()
            .any(|i| matches!(i, PlanItem::Dimension { text, .. } if text == "3,75")));
        assert!(items
            .iter()
            .any(|i| matches!(i, PlanItem::Line { pen: Pen::Drafted(l), .. } if l.kind == LineType::DashDot)));
    }
}
