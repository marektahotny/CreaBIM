//! The drawing of how the pipes are laid in the ground (George
//! 2026-12-14: "nemáme výkres uloženia potrubí v zemi"): a cross-section
//! of the trench for each kind of pipe the model lays in the ground, the
//! water service pipe of PE and the sewer of PVC-U KG, as the office's
//! sample draws them: the sand bed 150, the pipe, its surround 300 over
//! it, the back-fill of the dug soil, the shoring over 1,5 m of depth,
//! the trench DN + 800 wide, at least 1000; the water pipe with its
//! tracing wire AY-AY.
//!
//! The sizes are the office's sample's, which keep to TP BVS 07/2025,
//! Príloha č. 9 (bed 100, surround 300 over the pipe) and to Wavin's
//! "Pokládka potrubí" (Kanalizační systémy, kap. 9: bed a ≥ 100 in
//! normal ground, cover c ≥ 300, trench at least OD + 0,40 m, 0,8 m from
//! 1,0 m of depth, 0,9 m from 1,75 m); each section takes the largest
//! pipe of its kind drawn in the model.

use crate::cesspitdetail::{mm, Pen2, CUT, EDGE, HEAD, TEXT, THIN, TITLE};
use crate::paper::Anchor;
use crate::plan::PlanView;
use creabim_core::mep::Pipe;
use creabim_core::words::tr;
use creabim_core::{Element, ElementId, ElementKind, Hatch, LineLook, LinePen, LineType, Model};
use creabim_core::{ScheduleCategory, View};
use glam::DVec2;

/// Scale of the drawing.
pub const SCALE: f64 = 20.0;
/// The sand bed under the pipe, m (the office's sample).
pub const BED: f64 = 0.15;
/// The surround over the pipe's top, m (the sample; TP BVS Príloha č. 9,
/// Wavin c ≥ 300).
pub const COVER: f64 = 0.30;
/// The trench's width: the pipe's DN + 0,8 m, at least 1,0 m (the
/// sample).
pub const WIDTH_ADD: f64 = 0.80;
pub const WIDTH_LEAST: f64 = 1.00;
/// Shoring from this depth, m (the sample).
pub const SHORING: f64 = 1.5;

/// The kinds of pipe laid in the ground.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The water service pipe of PE.
    Water,
    /// The sewer of PVC-U KG.
    Sewer,
}

/// The largest pipe of each kind laid in the ground: its kind, outer
/// diameter, m, and its label ("PE 100 32x2,9", "KG DN 150 (160)").
pub fn kinds(model: &Model) -> Vec<(Kind, f64, String)> {
    let mut out: Vec<(Kind, f64, String)> = vec![];
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        let Some((kind, label)) = kind_of(p) else {
            continue;
        };
        let od = p.outer_mm / 1000.0;
        match out.iter_mut().find(|o| o.0 == kind) {
            Some(o) if o.1 >= od => {}
            Some(o) => *o = (kind, od, label),
            None => out.push((kind, od, label)),
        }
    }
    out.sort_by_key(|o| o.0 as u8);
    out
}

fn kind_of(p: &Pipe) -> Option<(Kind, String)> {
    let t = creabim_services::pipe_types::by_id(&p.pipe_type)?;
    let size = t.size_label(p.nominal_mm, p.height_mm);
    let short = t.short.clone().unwrap_or_else(|| t.material.clone());
    let water = t.in_ground
        && t.media
            .contains(&creabim_services::pipe_types::Medium::Voda);
    if water {
        return Some((Kind::Water, format!("{short} {size}")));
    }
    let sewer = t.id == "KG" || t.id.starts_with("KG ") || t.id.starts_with("KG-");
    sewer.then(|| (Kind::Sewer, format!("{short} {size}")))
}

/// Is `v` the drawing of the pipes laid in the ground?
pub fn is_drawing(v: &View) -> bool {
    matches!(v.kind, creabim_core::ViewKind::Schedule { category, .. }
        if category == ScheduleCategory::PipeBedding)
}

/// The drawing made already, if any.
pub fn view(model: &Model) -> Option<ElementId> {
    model
        .iter()
        .find(|e| matches!(&e.kind, ElementKind::View(v) if is_drawing(v)))
        .map(|e| e.id)
}

/// A new drawing of the pipes laid in the ground; none when the model
/// lays none.
pub fn new_view(model: &Model) -> Option<Element> {
    if kinds(model).is_empty() {
        return None;
    }
    let mut v = View::schedule(ScheduleCategory::PipeBedding);
    v.scale = SCALE;
    v.sheet_title.hidden = true;
    Some(Element::new(
        tr("Pipes laid in the ground"),
        ElementKind::View(v),
    ))
}

/// The kinds laid in the ground, as a table (for the exports): kind,
/// the largest pipe, the trench's width.
pub fn schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    let col = |title: &'static str, width: f64| Column {
        title,
        field: None,
        width,
        numeric: false,
        align: None,
    };
    let id = view(model).unwrap_or_default();
    let rows: Vec<Row> = kinds(model)
        .into_iter()
        .map(|(kind, od, label)| Row {
            id,
            cells: vec![
                tr(match kind {
                    Kind::Water => "WATER PIPE OF PE",
                    Kind::Sewer => "SEWER PIPE OF PVC-U",
                }),
                label,
                mm(BED),
                mm(COVER),
                mm((od + WIDTH_ADD).max(WIDTH_LEAST)),
            ],
            group: false,
        })
        .collect();
    Schedule {
        category: ScheduleCategory::PipeBedding,
        columns: vec![
            col("Type", 40.0),
            col("Pipe", 30.0),
            col("SAND BED", 16.0),
            col("PIPE SURROUND", 16.0),
            col("Trench width", 18.0),
        ],
        listed: rows.len(),
        rows,
        totals: vec![],
        above_totals: vec![],
    }
}

const SHORE: crate::plan::Pen = crate::plan::Pen::Drafted(LineLook {
    pen: LinePen::Thin,
    kind: LineType::Dashed,
});

/// The drawing of view `view` in paper millimetres, its top left corner
/// at the origin.
pub fn drawing(view: ElementId, model: &Model) -> PlanView {
    let mut items = vec![];
    let mut p = Pen2 {
        items: &mut items,
        id: view,
    };
    let scale = match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => v.scale.max(1.0),
        _ => SCALE,
    };
    let k = 1000.0 / scale;
    let all = kinds(model);
    if all.is_empty() {
        p.text(
            DVec2::ZERO,
            &tr("No pipe of the model is laid in the ground."),
            TEXT,
            Anchor::Start,
        );
        return PlanView { items };
    }
    let mut x = 0.0;
    for (kind, od, label) in &all {
        let w = section(&mut p, *kind, *od, label, k, x);
        x += w + 20.0;
    }
    // where the sizes come from
    let y = -(0.15 + 0.16 + COVER + 1.2) * k - 60.0;
    let mut y = y;
    for note in [
        "Bed and surround as the office's sample: no less than TP BVS 07/2025, Príloha č. 9 (bed 100, surround 300 over the pipe) and Wavin, Pokládka potrubí (bed a ≥ 100 in normal ground, 150 in rock or stiff ground; cover c ≥ 300).",
        "Trench width DN + 800, at least 1000 (the sample): wider than Wavin's least (OD + 400; 0,8 m from 1,0 m of depth, 0,9 m from 1,75 m).",
        "The surround and bed of grains up to 20 mm (DN ≤ 200: up to 22 mm, Wavin); compacted in layers at the sides, not right over the pipe.",
    ] {
        p.text(DVec2::new(0.0, y), &format!("– {}", tr(note)), TEXT, Anchor::Start);
        y -= 4.5;
    }
    PlanView { items }
}

/// One trench's cross-section at `x0`: its title, the trench with the
/// bed, pipe, surround and back-fill, the shoring, the dimensions and
/// the words on leaders. Its width on paper, mm.
fn section(p: &mut Pen2, kind: Kind, od: f64, label: &str, k: f64, x0: f64) -> f64 {
    let title = match kind {
        Kind::Water => tr("LAYING THE WATER PIPE OF PE IN THE GROUND:"),
        Kind::Sewer => tr("LAYING THE SEWER PIPE OF PVC-U IN THE GROUND:"),
    };
    p.text(DVec2::new(x0, 0.0), &title, HEAD, Anchor::Start);
    // the trench: its width and how deep it is drawn (the back-fill as
    // deep as the dig needs: "podľa hĺbky výkopu")
    let width = (od + WIDTH_ADD).max(WIDTH_LEAST);
    let fill = 1.2;
    let h = BED + od + COVER + fill;
    let left = x0 + 24.0;
    let top = -14.0;
    let at = |x: f64, z: f64| DVec2::new(left + x * k, top - (h - z) * k);
    let (a, b) = (0.0, width);
    // the ground beside it
    for (g0, g1) in [(-0.4, a), (b, b + 0.4)] {
        p.line(at(g0, h), at(g1, h), EDGE);
        p.fill(
            vec![
                at(g0, h),
                at(g1, h),
                at(g1, h) - DVec2::new(0.0, 2.0),
                at(g0, h) - DVec2::new(0.0, 2.0),
            ],
            Hatch::Ground,
            None,
        );
    }
    // the layers: bed, surround, back-fill
    let zp = BED + od / 2.0;
    let zs = BED + od + COVER;
    let rect = |z0: f64, z1: f64| vec![at(a, z0), at(b, z0), at(b, z1), at(a, z1)];
    stipple(p, at(a, 0.0), at(b, BED));
    p.fill(rect(BED, zs), Hatch::Gravel, None);
    p.fill(rect(zs, h), Hatch::EarthFill, None);
    for z in [BED, zs] {
        p.line(at(a, z), at(b, z), THIN);
    }
    // the trench's sides and bottom
    p.lines(&[at(a, h), at(a, 0.0), at(b, 0.0), at(b, h)], CUT);
    // the shoring inside its sides, over the bed
    let s = 0.04;
    for x in [a + s, b - s] {
        p.line(at(x, h - 0.05), at(x, BED), SHORE);
    }
    p.line(at(a + s, h - 0.2), at(b - s, h - 0.2), SHORE);
    // the pipe, its axis cross
    let c = at(width / 2.0, zp);
    let r = od / 2.0 * k;
    p.circle(c, r, CUT);
    p.line(
        c - DVec2::new(r + 1.5, 0.0),
        c + DVec2::new(r + 1.5, 0.0),
        THIN,
    );
    p.line(
        c - DVec2::new(0.0, r + 1.5),
        c + DVec2::new(0.0, r + 1.5),
        THIN,
    );
    // the water pipe's tracing wire on its top
    let wire = c + DVec2::new(0.0, r + 0.5);
    if kind == Kind::Water {
        p.circle(wire, 0.5, CUT);
    }
    // the words on leaders, right of the trench
    let tx = at(b, 0.0).x + 14.0;
    let say = |p: &mut Pen2, from: DVec2, y: f64, lines: &[String]| {
        let end = DVec2::new(tx + 62.0, y);
        p.line(from, DVec2::new(tx - 2.0, y), THIN);
        p.line(DVec2::new(tx - 2.0, y), end, THIN);
        for (i, t) in lines.iter().enumerate() {
            p.text(
                DVec2::new(tx, y + 1.0 - i as f64 * 4.0),
                t,
                TEXT,
                Anchor::Start,
            );
        }
    };
    say(
        p,
        at(b - s, h - 0.2),
        at(0.0, h - 0.2).y + 3.0,
        &[tr("TRENCH SHORING"), tr("WHERE DEEPER THAN 1,5 m")],
    );
    say(
        p,
        at(width * 0.7, zs + fill * 0.45),
        at(0.0, zs + fill * 0.45).y,
        &[tr("BACK-FILL OF THE DUG SOIL")],
    );
    let surround = match kind {
        Kind::Water => vec![
            tr("PIPE SURROUND OF GRAVEL-SAND"),
            tr("- grains up to 20 mm"),
        ],
        Kind::Sewer => vec![tr("PIPE SURROUND")],
    };
    say(
        p,
        at(width * 0.75, BED + od + COVER * 0.6),
        at(0.0, BED + od + COVER * 0.6).y,
        &surround,
    );
    let pipe = match kind {
        Kind::Water => format!("{} {label}", tr("WATER PIPE OF PE")),
        Kind::Sewer => format!("{} {label}", tr("SEWER PIPE OF PVC-U")),
    };
    say(p, c + DVec2::new(r * 0.7, r * 0.7), c.y + 2.0, &[pipe]);
    say(
        p,
        at(width * 0.8, BED / 2.0),
        at(0.0, BED / 2.0).y,
        &[format!("{} - {}mm", tr("SAND BED"), mm(BED))],
    );
    if kind == Kind::Water {
        let y = at(0.0, 0.0).y - 7.0;
        p.line(wire, DVec2::new(tx - 2.0, y), THIN);
        p.line(DVec2::new(tx - 2.0, y), DVec2::new(tx + 40.0, y), THIN);
        p.text(
            DVec2::new(tx, y + 1.0),
            &tr("TRACING WIRE AY-AY"),
            TEXT,
            Anchor::Start,
        );
    }
    // the heights on the left: bed, pipe, surround, the dig
    let xl = at(a, 0.0).x - 8.0;
    let rows = [
        (0.0, BED, mm(BED)),
        (BED, BED + od, "DN".to_string()),
        (BED + od, zs, mm(COVER)),
    ];
    for (z0, z1, t) in rows {
        p.dim(
            DVec2::new(xl + 8.0, at(0.0, z0).y),
            DVec2::new(xl + 8.0, at(0.0, z1).y),
            8.0,
            t,
        );
    }
    p.dim(
        DVec2::new(xl + 8.0, at(0.0, zs).y),
        DVec2::new(xl + 8.0, at(0.0, h).y),
        8.0,
        tr("AS DEEP AS THE DIG"),
    );
    // the width under it
    let yb = at(0.0, 0.0).y;
    p.dim(at(a, 0.0), at(b, 0.0), -8.0, tr("DN+800"));
    p.text(
        DVec2::new((at(a, 0.0).x + at(b, 0.0).x) / 2.0, yb - 14.0),
        &format!("{} {}", tr("AT LEAST"), mm(WIDTH_LEAST)),
        TEXT,
        Anchor::Middle,
    );
    p.text(
        DVec2::new((at(a, 0.0).x + at(b, 0.0).x) / 2.0, yb - 18.5),
        &format!("({} {} mm)", tr("here"), mm(width)),
        2.0,
        Anchor::Middle,
    );
    let _ = TITLE;
    tx + 66.0 - x0
}

/// A fine stipple of sand in the box `lo`–`hi` (paper mm): short dashes
/// set in a fixed scatter.
fn stipple(p: &mut Pen2, lo: DVec2, hi: DVec2) {
    let (x0, x1) = (lo.x.min(hi.x), lo.x.max(hi.x));
    let (y0, y1) = (lo.y.min(hi.y), lo.y.max(hi.y));
    let mut i = 0u32;
    let mut y = y0 + 0.6;
    while y < y1 - 0.3 {
        let mut x = x0 + 0.5 + (i % 3) as f64 * 0.7;
        while x < x1 - 0.3 {
            let j = (x * 7.0 + y * 13.0) as i64;
            let d = DVec2::new(0.25, if j % 2 == 0 { 0.1 } else { -0.1 });
            p.line(DVec2::new(x, y) - d, DVec2::new(x, y) + d, THIN);
            x += 1.9 + (j.rem_euclid(5)) as f64 * 0.2;
        }
        y += 1.1;
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanItem;
    use creabim_core::Transaction;

    #[test]
    fn a_kg_sewer_and_a_pe_service_pipe_get_their_sections() {
        let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut tx = Transaction::new("pipes");
        for (sys, ty, dn, od) in [("SV", "PE100V", 32.0, 32.0), ("K", "KG", 150.0, 160.0)] {
            let t = creabim_services::pipe_types::by_id(ty).unwrap();
            let s = t.size(dn).unwrap_or(&t.sizes[0]);
            let p = Pipe {
                level,
                system: sys.into(),
                start: glam::DVec3::new(0.0, 0.0, -1.0),
                end: glam::DVec3::new(5.0, 0.0, -1.0),
                pipe_type: ty.into(),
                nominal_mm: s.nominal_mm,
                outer_mm: if s.outer_mm > 0.0 { s.outer_mm } else { od },
                inner_mm: s.inner_mm,
                height_mm: None,
                insulation_mm: 0.0,
                insulation_set: false,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            };
            tx = tx.insert(Element::new("Pipe", ElementKind::Pipe(p)));
        }
        doc.commit(tx).unwrap();
        let k = kinds(doc.model());
        assert_eq!(k.len(), 2, "{k:?}");
        let v = new_view(doc.model()).unwrap();
        let vid = v.id;
        doc.commit(Transaction::new("v").insert(v)).unwrap();
        let d = drawing(vid, doc.model());
        let texts: Vec<String> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } | PlanItem::Dimension { text, .. } => {
                    Some(text.clone())
                }
                _ => None,
            })
            .collect();
        for s in [
            "150",
            "300",
            "DN+800",
            "AT LEAST 1000",
            "TRACING WIRE AY-AY",
        ] {
            assert!(texts.iter().any(|t| t == s), "{s} {texts:?}");
        }
        assert!(texts.iter().any(|t| t.starts_with("SEWER PIPE OF PVC-U")));
        let (lo, hi) = d.bounds().unwrap();
        assert!(lo.x >= -1.0 && hi.y <= 6.0, "{lo} {hi}");
    }
}
