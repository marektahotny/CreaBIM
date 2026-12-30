//! The section of a drilled soakaway well in the form of George's
//! "Schématický rez vŕtanou vsakovacou studňou" (2026-12-30): the chamber
//! and the inlet to scale, the borehole under them shortened by a break,
//! its lengths written as entered ([`creabim_core::catalogue::soakwell`]).

use crate::cesspitdetail::{level_text, mm, Pen2, AXIS, CUT, EDGE, TEXT, THIN, TITLE};
use crate::paper::Anchor;
use crate::plan::PlanView;
use creabim_core::catalogue::soakwell::{
    self, Well, CASING, CHAMBER, CORRUGATED_TOP, FRAME, FRAME_H, TELESCOPE_FOOT, VENT_OVER,
};
use creabim_core::objects::{base_z, type_of};
use creabim_core::words::tr;
use creabim_core::{
    Element, ElementId, ElementKind, Hatch, Model, ScheduleCategory, Transaction, View,
};
use glam::DVec2;

/// Scale of a new drawing.
pub const SCALE: f64 = 10.0;

/// Is `v` a soakaway well's drawing?
pub fn is_drawing(v: &View) -> bool {
    matches!(v.kind, creabim_core::ViewKind::Schedule { category, .. }
        if category == ScheduleCategory::WellDetail)
}

/// The well placed object `e` is.
fn well_of(model: &Model, e: &Element) -> Option<Well> {
    if !matches!(e.kind, ElementKind::Object(_)) {
        return None;
    }
    soakwell::of_key(type_of(model, e)?.catalogue.as_deref()?)
}

/// The drilled soakaway wells placed.
pub fn wells(model: &Model) -> Vec<ElementId> {
    model
        .iter()
        .filter(|e| well_of(model, e).is_some())
        .map(|e| e.id)
        .collect()
}

/// The drawings made of well `id`.
pub fn views_of(model: &Model, id: ElementId) -> Vec<ElementId> {
    model
        .iter()
        .filter(
            |e| matches!(&e.kind, ElementKind::View(v) if is_drawing(v) && v.detail_of == Some(id)),
        )
        .map(|e| e.id)
        .collect()
}

/// A new drawing of well `id`; none when it is no such well.
pub fn new_view(model: &Model, id: ElementId) -> Option<Element> {
    well_of(model, model.get(id)?)?;
    let mut v = View::schedule(ScheduleCategory::WellDetail);
    v.scale = SCALE;
    v.detail_of = Some(id);
    v.sheet_title.hidden = true;
    Some(Element::new(
        tr("Drilled soakaway well"),
        ElementKind::View(v),
    ))
}

pub fn keep_scale(_model: &Model) -> Option<Transaction> {
    None
}

/// Well `id` and its cover's level, m from ±0,000.
fn placed(model: &Model, id: ElementId) -> Option<(Well, f64)> {
    let e = model.get(id)?;
    let w = well_of(model, e)?;
    Some((w, base_z(model, e)? + w.depth))
}

/// The wells, as a table (for the exports).
pub fn schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let rows: Vec<Row> = wells(model)
        .into_iter()
        .filter_map(|id| {
            let (w, ground) = placed(model, id)?;
            Some(Row {
                id,
                cells: vec![
                    tr(&w.name()),
                    mm(w.depth),
                    level_text(ground - w.depth),
                    level_text(ground),
                ],
                group: false,
            })
        })
        .collect();
    Schedule {
        category: ScheduleCategory::WellDetail,
        columns: vec![
            col("Type", 60.0, false),
            col("H", 14.0, true),
            col("Bottom level", 18.0, true),
            col("Ground level", 18.0, true),
        ],
        listed: rows.len(),
        rows,
        totals: vec![],
        above_totals: vec![],
    }
}

/// The drawing of view `view` in paper millimetres, its top left corner
/// at the origin.
pub fn drawing(view: ElementId, model: &Model) -> PlanView {
    let mut items = vec![];
    let mut p = Pen2 {
        items: &mut items,
        id: view,
    };
    let (scale, of) = match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => (v.scale.max(1.0), v.detail_of),
        _ => (SCALE, None),
    };
    let Some((w, ground)) = of.and_then(|id| placed(model, id)) else {
        p.text(
            DVec2::ZERO,
            &tr("The soakaway well of this drawing is no longer in the model."),
            TEXT,
            Anchor::Start,
        );
        return PlanView { items };
    };
    let k = 1000.0 / scale;
    p.text(
        DVec2::ZERO,
        &tr("SCHEMATIC SECTION OF THE DRILLED SOAKAWAY WELL"),
        TITLE,
        Anchor::Start,
    );
    // x from the well's axis, y under the ground
    let origin = DVec2::new(1.75 * k + 75.0, -0.2 * k - 12.0);
    let at = |x: f64, under: f64| origin + DVec2::new(x * k, -under * k);
    let sides = [-1.0, 1.0];
    let r = CHAMBER / 2.0;
    let pipe = CASING as f64 / 2000.0;
    let bore = w.bore / 2.0;
    let inlet = w.inlet;
    let foot = w.chamber();
    // the borehole under the chamber, shortened: drawn, not to scale
    let cut = foot + 0.35;
    let below = cut + 0.05;
    let perforated = below + 0.25;
    let sump = perforated + 0.65;
    let bottom = if w.sump > 0.0 { sump + 0.35 } else { sump };
    let ground_w = r + 0.35;
    // the ground, cut round the chamber and the drain
    let (drain_top, drain) = (inlet - 2.0 * pipe, inlet);
    let mut earth = |x0: f64, x1: f64, y0: f64, y1: f64| {
        p.fill(
            vec![at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)],
            Hatch::Ground,
            None,
        );
    };
    let f = FRAME / 2.0;
    earth(f, ground_w, 0.0, FRAME_H);
    earth(-ground_w, -f, 0.0, FRAME_H);
    earth(r, ground_w, FRAME_H, foot);
    earth(-ground_w, -r, FRAME_H, drain_top);
    earth(-ground_w, -r, drain, foot);
    if bore < ground_w {
        earth(bore, ground_w, foot, foot + 0.12);
        earth(-ground_w, -bore, foot, foot + 0.12);
    }
    for s in sides {
        p.line(at(s * f, 0.0), at(s * (ground_w + 0.1), 0.0), CUT);
    }
    // the cover in its frame
    let lid = [
        at(-f + 0.1, 0.0),
        at(f - 0.1, 0.0),
        at(f - 0.1, 0.03),
        at(-f + 0.1, 0.03),
    ];
    p.fill(lid.to_vec(), Hatch::Solid, Some([0.55; 3]));
    p.lines(&[lid[0], lid[1], lid[2], lid[3], lid[0]], EDGE);
    for s in sides {
        let frame = [
            at(s * (f - 0.1), 0.0),
            at(s * (f - 0.06), 0.0),
            at(s * (f - 0.06), FRAME_H - 0.02),
            at(s * f, FRAME_H - 0.02),
            at(s * f, FRAME_H),
            at(s * (r - 0.045), FRAME_H),
            at(s * (r - 0.045), 0.03),
            at(s * (f - 0.1), 0.03),
        ];
        p.fill(frame.to_vec(), Hatch::Diagonal, None);
        p.lines(&frame, EDGE);
        p.line(frame[7], frame[0], EDGE);
        // the telescopic pipe
        let t = [
            at(s * (r - 0.045), FRAME_H),
            at(s * (r - 0.03), FRAME_H),
            at(s * (r - 0.03), TELESCOPE_FOOT),
            at(s * (r - 0.045), TELESCOPE_FOOT),
        ];
        p.fill(t.to_vec(), Hatch::Diagonal, None);
        p.lines(&[t[0], t[1], t[2], t[3], t[0]], EDGE);
        // the corrugated pipe's waves
        let n = ((foot - CORRUGATED_TOP) / 0.05).round().max(2.0) as usize;
        let step = (foot - CORRUGATED_TOP) / n as f64;
        let mut wave = vec![at(s * r, CORRUGATED_TOP)];
        for i in 0..n {
            let y = CORRUGATED_TOP + i as f64 * step;
            let x = if i % 2 == 0 { r } else { r - 0.025 };
            wave.push(at(s * x, y + step * 0.15));
            wave.push(at(s * x, y + step * 0.85));
        }
        wave.push(at(s * r, foot));
        // the drain comes in through the left side
        for q in wave.windows(2) {
            let mid = (origin.y - (q[0].y + q[1].y) / 2.0) / k;
            if s > 0.0 || mid < drain_top || mid > drain {
                p.line(q[0], q[1], EDGE);
            }
        }
        // the seal between the two
        let c = at(s * (r - 0.016), CORRUGATED_TOP + 0.1);
        p.fill(
            (0..12)
                .map(|i| {
                    let a = i as f64 / 12.0 * std::f64::consts::TAU;
                    c + DVec2::new(a.cos(), a.sin()) * 0.012 * k
                })
                .collect(),
            Hatch::Solid,
            None,
        );
        // the gravel bottom
        p.fill(
            vec![
                at(s * pipe, foot - 0.05),
                at(s * (r - 0.025), foot - 0.05),
                at(s * (r - 0.025), foot),
                at(s * pipe, foot),
            ],
            Hatch::Gravel,
            None,
        );
        p.line(
            at(s * pipe, foot - 0.05),
            at(s * (r - 0.025), foot - 0.05),
            THIN,
        );
        p.line(at(s * pipe, foot), at(s * r, foot), EDGE);
        // the borehole and the casing, down to the break and past it
        p.line(at(s * bore, foot), at(s * bore, cut - s * bore * 0.2), THIN);
        p.line(
            at(s * bore, below - s * bore * 0.2),
            at(s * bore, bottom),
            THIN,
        );
        p.line(
            at(s * pipe, inlet + 0.1),
            at(s * pipe, cut - s * pipe * 0.2),
            EDGE,
        );
        p.line(
            at(s * pipe, below - s * pipe * 0.2),
            at(s * pipe, bottom),
            EDGE,
        );
        // the tee's body and the reducer over it
        if s > 0.0 {
            p.line(at(pipe, inlet - 0.26), at(pipe, inlet + 0.1), EDGE);
        } else {
            p.line(at(-pipe, inlet - 0.26), at(-pipe, drain_top), EDGE);
            p.line(at(-pipe, drain), at(-pipe, inlet + 0.1), EDGE);
        }
        let v = inlet - VENT_OVER;
        p.lines(
            &[
                at(s * pipe, inlet - 0.26),
                at(s * 0.055, inlet - 0.33),
                at(s * 0.055, v + 0.04),
            ],
            EDGE,
        );
        // the vent head
        p.lines(
            &[
                at(s * 0.055, v + 0.04),
                at(s * 0.085, v + 0.04),
                at(s * 0.045, v),
                at(0.0, v),
            ],
            EDGE,
        );
        // the drain's two sides, up to the tee
        let y = if s > 0.0 { drain } else { drain_top };
        p.line(at(-1.65, y), at(-pipe, y), EDGE);
        // the break
        let d = 0.05 * (s + 1.0) / 2.0;
        let b = bore + 0.08;
        p.line(at(-b, cut + d + b * 0.2), at(b, cut + d - b * 0.2), THIN);
    }
    // the sockets of the tee
    let socket = 0.012;
    p.rect(
        at(-pipe - socket, inlet + 0.1),
        at(pipe + socket, inlet + 0.05),
        EDGE,
    );
    p.rect(
        at(-pipe - socket, inlet - 0.23),
        at(pipe + socket, inlet - 0.27),
        EDGE,
    );
    p.rect(
        at(-pipe - 0.09, drain + socket),
        at(-pipe - 0.04, drain_top - socket),
        EDGE,
    );
    // the drain goes on to the left
    p.line(at(-1.67, drain + 0.05), at(-1.63, drain_top - 0.05), THIN);
    p.line(at(-1.70, inlet - pipe), at(0.0, inlet - pipe), AXIS);
    // the borehole's bottom, the perforated casing's slots, the sump
    p.line(at(-bore, bottom), at(bore, bottom), EDGE);
    p.line(at(-pipe, perforated), at(pipe, perforated), THIN);
    let mut y = perforated + 0.03;
    while y < sump - 0.015 {
        for x in [-0.07, -0.015, 0.04] {
            p.line(at(x, y), at(x + 0.03, y), THIN);
        }
        y += 0.03;
    }
    if w.sump > 0.0 {
        p.line(at(-pipe, sump), at(pipe, sump), THIN);
        let mut y = sump + 0.05;
        let mut odd = false;
        while y < bottom - 0.02 {
            let x = if odd { -0.08 } else { -0.03 };
            p.line(at(x, y), at(x + 0.11, y), THIN);
            odd = !odd;
            y += 0.05;
        }
    }
    p.line(at(0.0, -0.1), at(0.0, bottom + 0.08), AXIS);
    // the sizes: the drain's depth, the casing's lengths, the whole
    let left = -r - 0.55;
    p.dim(at(left, inlet), at(left, 0.0), 0.0, mm(inlet));
    let by = -bore - 0.15;
    let mut chain = vec![(at(by, bottom), String::new())];
    if w.sump > 0.0 {
        chain.push((at(by, sump), mm(w.sump)));
    }
    chain.push((at(by, perforated), mm(w.perforated)));
    p.chain(&chain, 0.0);
    let far = left - 0.18;
    // the solid casing from the drain's bottom, outside the chamber
    p.dim(at(left, perforated), at(left, inlet), 0.0, mm(w.solid()));
    p.dim(at(far, bottom), at(far, 0.0), 0.0, mm(w.depth));
    p.line(at(left - 0.03, perforated), at(-pipe, perforated), THIN);
    p.dim(
        at(-bore, bottom + 0.12),
        at(bore, bottom + 0.12),
        0.0,
        format!("Ø {}", mm(w.bore)),
    );
    // its levels, Bpv after ±0
    let bpv = |z: f64| creabim_core::annotation::bpv(model, z);
    for (under, y, what) in [
        (0.0, 0.0, "Ground level"),
        (w.inlet, inlet, "Bottom of the storm drain"),
        (w.depth, bottom, "Bottom of the borehole"),
    ] {
        let z = ground - under;
        let a = at(-1.75, y);
        p.line(a, a - DVec2::new(8.0, 0.0), THIN);
        p.text(
            a + DVec2::new(0.0, 1.0),
            &format!("{} {} ({})", tr(what), level_text(z), bpv(z)),
            2.2,
            Anchor::End,
        );
    }
    // the words on leaders, on the right as in the sample
    let tx = at(ground_w, 0.0).x + 14.0;
    let mut say = |x: f64, y: f64, to: f64, text: String| {
        let e = DVec2::new(tx, at(0.0, to).y);
        p.line(at(x, y), e, THIN);
        p.line(e, e + DVec2::new(62.0, 0.0), THIN);
        p.text(e + DVec2::new(1.0, 1.0), &text, TEXT, Anchor::Start);
    };
    say(
        f - 0.15,
        0.015,
        -0.1,
        format!("{} {}", tr("CAST IRON COVER"), w.cover),
    );
    say(r - 0.037, 0.18, 0.14, tr("TELESCOPIC PIPE D600"));
    say(r - 0.016, CORRUGATED_TOP + 0.1, 0.28, tr("SEAL"));
    say(r, inlet - 0.5, 0.42, tr("CORRUGATED PIPE D600"));
    say(0.05, inlet - VENT_OVER + 0.03, 0.56, tr("VENT HEAD"));
    say(0.075, inlet - 0.3, 0.70, tr("REDUCER 100/200"));
    say(0.2, foot - 0.02, foot + 0.02, tr("GRAVEL BOTTOM"));
    say(0.05, cut - 0.12, cut - 0.08, tr("SOLID CASING DN200"));
    say(
        0.05,
        perforated + 0.3,
        perforated + 0.3,
        tr("PERFORATED CASING DN200"),
    );
    if w.sump > 0.0 {
        say(0.05, sump + 0.17, sump + 0.17, tr("SUMP"));
    }
    let e = at(-1.52, drain + 0.12);
    p.line(at(-1.57, drain), e, THIN);
    p.line(e, at(-1.52, drain + 0.12) + DVec2::new(44.0, 0.0), THIN);
    p.text(
        e + DVec2::new(1.0, 1.0),
        &tr("STORM DRAIN D200"),
        TEXT,
        Anchor::Start,
    );
    p.text(
        DVec2::new(at(-1.75, 0.0).x, at(0.0, bottom + 0.3).y),
        &tr("The borehole is drawn shortened; its depth and the casing's lengths are the hydrogeological survey's."),
        2.2,
        Anchor::Start,
    );
    PlanView { items }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanItem;

    #[test]
    fn a_well_is_drawn_with_the_values_entered() {
        let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let w = Well {
            depth: 9.0,
            perforated: 5.0,
            sump: 1.0,
            bore: 0.35,
            ..Well::default()
        };
        let (tx, id) = creabim_core::objects::place(
            doc.model(),
            &soakwell::well(&w),
            level,
            DVec2::new(-10.0, -25.0),
            0.0,
        );
        doc.commit(tx).unwrap();
        assert_eq!(wells(doc.model()), vec![id]);
        let (tx, _) = crate::docset::well_sheet(doc.model(), id).unwrap();
        doc.commit(tx.unwrap()).unwrap();
        let view = views_of(doc.model(), id)[0];
        let texts: Vec<String> = drawing(view, doc.model())
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } | PlanItem::Dimension { text, .. } => {
                    Some(text.clone())
                }
                _ => None,
            })
            .collect();
        // 9000 = 1000 to the drain + 2000 solid + 5000 perforated + 1000
        for s in ["9000", "1000", "2000", "5000", "Ø 350", "REDUCER 100/200"] {
            assert!(texts.iter().any(|t| t == s), "{s} {texts:?}");
        }
        assert!(texts.iter().all(|t| !t.contains("Wavin")));
    }
}
