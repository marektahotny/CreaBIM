//! A turning area in the site plan (draft STN 73 6110, 14.1): its outline
//! without the line across the road's mouth, the free zone dashed 1,00 m
//! round it, an island's kerb, the figure's dimensions and radii, and a
//! note naming the figure (George 2026-12-17: draw and describe the road
//! and the turning area in their right sizes).

use crate::plan::{Pen, PlanItem};
use creabim_core::sketch::SegmentKind;
use creabim_core::turning::{self, TurningArea};
use creabim_core::{ElementId, ElementKind, Model, Sketch};
use glam::DVec2;

/// The turning area a sketch is laid from, if any.
pub fn turning_of(model: &Model, id: ElementId) -> Option<(&Sketch, TurningArea)> {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Sketch(sk)) if sk.net.is_none() && sk.mark.is_none() => {
            Some((sk, sk.surface.as_ref()?.turning?))
        }
        _ => None,
    }
}

/// Lines and arcs of a chain in the drawing, `to` taking the figure's
/// axes to the drawing.
fn chain_items(
    id: ElementId,
    pen: Pen,
    (points, kinds): &(Vec<DVec2>, Vec<SegmentKind>),
    closed: bool,
    sk: &Sketch,
    to: &dyn Fn(DVec2) -> DVec2,
) -> Vec<PlanItem> {
    let mut tmp = Sketch::polyline(
        None,
        sk.plane,
        points.iter().map(|p| to(*p)).collect(),
        closed,
    );
    tmp.kinds = kinds.clone();
    crate::plan::sketch_items(id, &tmp, &|p| p)
        .into_iter()
        .filter_map(|mut it| match &mut it {
            PlanItem::Line { pen: p, .. } | PlanItem::Arc { pen: p, .. } => {
                *p = pen;
                Some(it)
            }
            _ => None,
        })
        .collect()
}

/// Draw the turning areas among `items` (a site plan at `mm` drawing
/// units per paper mm).
pub fn turning_lines(model: &Model, items: &mut Vec<PlanItem>, mm: f64) {
    let mut done: Vec<ElementId> = vec![];
    let mut out = vec![];
    items.retain(|it| {
        let id = it.id();
        let Some((sk, area)) = turning_of(model, id) else {
            return true;
        };
        let model_pt = |p: DVec2| sk.plane.to_model(p).truncate();
        // the line across the mouth: the road goes on there
        if let (PlanItem::Line { a, b, .. }, [first, .., last]) = (it, &sk.points[..]) {
            let (f, l) = (model_pt(*first), model_pt(*last));
            let on = |p: DVec2| p.distance(f) < 1e-6 || p.distance(l) < 1e-6;
            if on(*a) && on(*b) {
                return false;
            }
        }
        if !done.contains(&id) {
            done.push(id);
            out.extend(annotations(id, sk, area, mm));
        }
        true
    });
    items.extend(out);
}

/// What a turning area adds to its outline.
fn annotations(id: ElementId, sk: &Sketch, area: TurningArea, mm: f64) -> Vec<PlanItem> {
    let Some((o, x)) = turning::frame_of(area, &sk.points) else {
        // reshaped by hand: the outline alone, no figure's sizes on it
        return vec![];
    };
    let s = turning::shape(area);
    // the figure's axes to the sketch's plane
    let to = |p: DVec2| o + x.rotate(p);
    let model_pt = |p: DVec2| sk.plane.to_model(to(p)).truncate();
    let mut out = chain_items(id, Pen::Hidden, &s.free_zone, false, sk, &to);
    for (isl, zone) in s.islands.iter().zip(&s.island_zones) {
        out.extend(chain_items(id, Pen::Symbol, isl, true, sk, &to));
        out.extend(chain_items(id, Pen::Hidden, zone, true, sk, &to));
    }
    let look = crate::annotation::TextLook::default();
    for d in &s.dims {
        out.push(PlanItem::Dimension {
            id,
            a: model_pt(d.a),
            b: model_pt(d.b),
            offset: d.offset,
            text: d.text.clone(),
            look,
            witness: Some([model_pt(d.from[0]), model_pt(d.from[1])]),
            breaks: vec![],
            below: None,
            place: Default::default(),
        });
    }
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
    for t in &s.texts {
        out.push(text(model_pt(t.at), t.text.clone()));
    }
    // the note naming the figure
    let mid = model_pt(s.note);
    let step = look.size * 1.6 * mm;
    let lines = [
        format!("OBRATISKO – obr. {}", area.figure.number()),
        "návrh STN 73 6110".to_string(),
        area.figure.vehicle_sk().to_string(),
        format!(
            "voľná zóna {} m",
            format!("{:.2}", turning::FREE_ZONE).replace('.', ",")
        ),
    ];
    for (i, l) in lines.iter().enumerate() {
        out.push(text(
            mid - DVec2::Y * (step * i as f64 - step * 1.5),
            l.clone(),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::turning::TurningFigure;
    use creabim_core::utility::{GroundSurface, SurfaceKind};
    use creabim_core::{Element, Transaction, Workplane};

    /// A figure 38 laid at the end of a road along +y: the mouth not
    /// drawn, the free zone dashed, the 13,00 and 15,50 written.
    #[test]
    fn a_turning_area_is_drawn_with_its_sizes() {
        let mut m = Model::new();
        let area = TurningArea {
            figure: TurningFigure::Fig38,
            mirrored: false,
        };
        let s = turning::shape(area);
        let o = DVec2::new(10.0, 20.0);
        let x = DVec2::Y;
        let pts: Vec<DVec2> = s.points.iter().map(|p| o + x.rotate(*p)).collect();
        let mut sk = Sketch::polyline(None, Workplane::ground(0.0), pts.clone(), true);
        sk.kinds = s.kinds.clone();
        sk.surface = Some(GroundSurface {
            kind: SurfaceKind::AsphaltRoad,
            note: String::new(),
            fire_access: None,
            turning: Some(area),
        });
        let e = Element::new("Turning area", ElementKind::Sketch(sk.clone()));
        let id = e.id;
        Transaction::new("t").insert(e).apply(&mut m).unwrap();
        let mut items = crate::plan::sketch_items(id, &sk, &|p| p);
        items.retain(|i| !matches!(i, PlanItem::Tint { .. }));
        turning_lines(&m, &mut items, 0.2);
        let (f, l) = (pts[0], *pts.last().unwrap());
        assert!(
            !items.iter().any(|i| matches!(i, PlanItem::Line { a, b, .. }
            if (a.distance(f) < 1e-6 && b.distance(l) < 1e-6)
                || (a.distance(l) < 1e-6 && b.distance(f) < 1e-6)))
        );
        assert!(items.iter().any(|i| matches!(
            i,
            PlanItem::Line {
                pen: Pen::Hidden,
                ..
            }
        )));
        let texts: Vec<&str> = items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Dimension { text, .. } | PlanItem::Text { text, .. } => {
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect();
        for t in [
            "13,00",
            "15,50",
            "2,50",
            "5,50",
            "R = 1,00",
            "OBRATISKO – obr. 38",
        ] {
            assert!(texts.contains(&t), "{t} {texts:?}");
        }
        // a 13,00 dimension really 13 m long
        assert!(items
            .iter()
            .any(|i| matches!(i, PlanItem::Dimension { a, b, text, .. }
            if text == "13,00" && (a.distance(*b) - 13.0).abs() < 1e-6)));
    }
}
