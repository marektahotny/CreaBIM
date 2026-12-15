//! The drawing of a sewer inspection chamber Wavin Tegra 425 (George
//! 2026-12-14: "aj schéma kanalizačnej šachty chýba", "pozri prípadne
//! zásady aj z technického listu Wavin"), in the form of the office's
//! sample ("Kanalizačná šachta fi 400 s betónovým poklopom", ZTI-2): its
//! section with the concrete cover on the concrete cone, the corrugated
//! riser, the base with its channel, the heights H, H1, H2, H3 and the
//! table of the bases.
//!
//! Every size is Wavin's ("Gravitační kanalizační systémy", katalog
//! 2026, Wavin Tegra 425, pp. 68–74): the base with its seal, flow-
//! through (Šachtové dno včetně těsnění – průtočné: KG DN/OD, Du, H1, H2,
//! H4, the socket 205 deep and 478 wide, H1 = H2 + H4 + 205), the riser
//! (Šachtová korugovaná roura Dy 425, Du 476, 1,5 / 2 / 3 / 6 m, cut to
//! length), the concrete cone (Betonový konus Du 730, F1 490, F2 80, H1
//! 240) and the concrete cover B125 for 3 t or 7 t on it (F1 680, H1 105,
//! H2 90); the riser's top at least 100 under the cover's top as the
//! sample; the base's lower body's width read off the catalogue's drawing
//! (as George allowed for the Klartec tanks: "odčítaj z výkresov").

use crate::cesspitdetail::{level_text, mm, Pen2, AXIS, CUT, EDGE, HEAD, TEXT, THIN, TITLE};
use crate::paper::Anchor;
use crate::plan::PlanView;
use creabim_core::objects::{base_z, type_of};
use creabim_core::words::tr;
use creabim_core::{
    Element, ElementId, ElementKind, Hatch, Model, ScheduleCategory, Transaction, View,
};
use glam::DVec2;

/// Scale of a new drawing, as the sample.
pub const SCALE: f64 = 10.0;

/// Wavin Tegra 425, the flow-through bases (0°) with their seal: KG
/// DN/OD, Du, H1, H2, H4 (mm) and the code.
pub const BASES: [(u32, u32, u32, u32, u32, &str); 5] = [
    (110, 538, 582, 81, 296, "RF010110"),
    (160, 570, 611, 85, 320, "RF010310"),
    (200, 619, 638, 93, 340, "RF010410"),
    (250, 909, 611, 80, 326, "RF010510"),
    (315, 1005, 668, 79, 383, "RF010610"),
];
/// The base's socket for the riser: deep and wide, m.
const SOCKET: f64 = 0.205;
const SOCKET_W: f64 = 0.478;
/// The base's lower body's width, read off the catalogue's drawing, m.
const BODY_W: f64 = 0.408;
/// The corrugated riser: inside and outside, m.
const RISER_IN: f64 = 0.425;
const RISER_OUT: f64 = 0.476;
/// The riser's lengths sold, m (RP000415, RP000420, RP000430, RP000470).
const RISERS: [(f64, &str); 4] = [
    (1.5, "RP000415"),
    (2.0, "RP000420"),
    (3.0, "RP000430"),
    (6.0, "RP000470"),
];
/// The concrete cone: outside at its foot, its opening, its wall at the
/// top and its height, m (RF000010).
const CONE_DU: f64 = 0.730;
const CONE_F1: f64 = 0.490;
const CONE_F2: f64 = 0.080;
const CONE_H: f64 = 0.240;
/// The concrete cover on the cone: across, over the cone, whole, m.
const COVER_F1: f64 = 0.680;
const COVER_OVER: f64 = 0.090;
#[allow(dead_code)]
const COVER_H: f64 = 0.105;
/// The riser's top at least this under the cover's top (the sample), m.
const RISER_GAP: f64 = 0.100;

/// Is `key` a Wavin Tegra 425?
pub fn is_tegra_key(key: &str) -> bool {
    key.trim_start_matches("starter/")
        .starts_with("site-tegra-425")
}

/// Is `v` a chamber's drawing?
pub fn is_drawing(v: &View) -> bool {
    matches!(v.kind, creabim_core::ViewKind::Schedule { category, .. }
        if category == ScheduleCategory::ChamberDetail)
}

/// The Tegra 425 chambers placed.
pub fn chambers(model: &Model) -> Vec<ElementId> {
    model
        .iter()
        .filter(|e| {
            matches!(e.kind, ElementKind::Object(_))
                && type_of(model, e)
                    .and_then(|t| t.catalogue.as_deref())
                    .is_some_and(is_tegra_key)
        })
        .map(|e| e.id)
        .collect()
}

/// The drawings made of chamber `id`.
pub fn views_of(model: &Model, id: ElementId) -> Vec<ElementId> {
    model
        .iter()
        .filter(
            |e| matches!(&e.kind, ElementKind::View(v) if is_drawing(v) && v.detail_of == Some(id)),
        )
        .map(|e| e.id)
        .collect()
}

/// A new drawing of chamber `id`; none when it is no Tegra 425.
pub fn new_view(model: &Model, id: ElementId) -> Option<Element> {
    if !chambers(model).contains(&id) {
        return None;
    }
    let mut v = View::schedule(ScheduleCategory::ChamberDetail);
    v.scale = SCALE;
    v.detail_of = Some(id);
    v.sheet_title.hidden = true;
    Some(Element::new(
        tr("Inspection chamber Wavin Tegra 425"),
        ElementKind::View(v),
    ))
}

pub fn keep_scale(_model: &Model) -> Option<Transaction> {
    None
}

/// The chamber as placed: its base's bottom and the ground over it, m
/// from ±0,000, and the KG pipe's size it takes (its outside, mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub bottom: f64,
    pub ground: f64,
    pub dn: u32,
}

/// Chamber `id` as placed.
pub fn placed(model: &Model, id: ElementId) -> Option<Placed> {
    let e = model.get(id)?;
    let ElementKind::Object(o) = &e.kind else {
        return None;
    };
    let t = type_of(model, e)?;
    let bottom = base_z(model, e)?;
    let (_, hi) = t.bounds();
    let ground = creabim_services::servicecheck::ground(model, o.position).unwrap_or(bottom + hi.z);
    // the biggest KG pipe ending at it
    let mut dn = 0.0f64;
    for p in model.iter() {
        let ElementKind::Pipe(pipe) = &p.kind else {
            continue;
        };
        let kg = pipe.pipe_type == "KG" || pipe.pipe_type.starts_with("KG");
        if !kg {
            continue;
        }
        let near = [pipe.start, pipe.end]
            .iter()
            .any(|q| q.truncate().distance(o.position) <= RISER_OUT / 2.0 + 0.45);
        if near {
            dn = dn.max(pipe.outer_mm);
        }
    }
    // none joined: the catalogue chamber's own stubs, KG DN 160
    let dn = if dn < 1.0 {
        160
    } else {
        BASES
            .iter()
            .map(|b| b.0)
            .find(|d| *d as f64 >= dn - 1.0)
            .unwrap_or(315)
    };
    Some(Placed { bottom, ground, dn })
}

/// The chambers, as a table (for the exports).
pub fn schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let rows: Vec<Row> = chambers(model)
        .into_iter()
        .filter_map(|id| {
            let p = placed(model, id)?;
            let base = BASES.iter().find(|b| b.0 == p.dn)?;
            Some(Row {
                id,
                cells: vec![
                    format!("Wavin Tegra 425, KG {}", p.dn),
                    mm(p.ground - p.bottom),
                    level_text(p.bottom + base.3 as f64 / 1000.0),
                    level_text(p.ground),
                ],
                group: false,
            })
        })
        .collect();
    Schedule {
        category: ScheduleCategory::ChamberDetail,
        columns: vec![
            col("Type", 40.0, false),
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
    let Some(pl) = of.and_then(|id| placed(model, id)) else {
        p.text(
            DVec2::ZERO,
            &tr("The chamber of this drawing is no longer in the model."),
            TEXT,
            Anchor::Start,
        );
        return PlanView { items };
    };
    let k = 1000.0 / scale;
    let base = BASES
        .iter()
        .find(|b| b.0 == pl.dn)
        .copied()
        .unwrap_or(BASES[1]);
    let (dn, du, h1, h2, _h4, code) = base;
    let (od, du, h1, h2) = (
        dn as f64 / 1000.0,
        du as f64 / 1000.0,
        h1 as f64 / 1000.0,
        h2 as f64 / 1000.0,
    );
    let h = pl.ground - pl.bottom;
    p.text(
        DVec2::new(0.0, 0.0),
        &tr("INSPECTION CHAMBER WAVIN TEGRA 425 WITH A CONCRETE COVER"),
        TITLE,
        Anchor::Start,
    );
    // the section, its axis at cx, the base's bottom at y0
    let cx = 0.5 * k + 30.0;
    let y0 = -(h * k) - 30.0;
    let at = |x: f64, z: f64| DVec2::new(cx + x * k, y0 + z * k);
    // the ground on both sides, the cover between
    let ground_w = COVER_F1 / 2.0 + 0.35;
    for side in [-1.0, 1.0] {
        let a = at(side * COVER_F1 / 2.0, h);
        let b = at(side * ground_w, h);
        p.line(a, b, EDGE);
        let strip = [a, b, b - DVec2::new(0.0, 2.0), a - DVec2::new(0.0, 2.0)];
        p.fill(strip.to_vec(), Hatch::Ground, None);
    }
    // the cover: on the cone, 90 over it
    let cover = [
        at(-COVER_F1 / 2.0, h),
        at(COVER_F1 / 2.0, h),
        at(COVER_F1 / 2.0, h - COVER_OVER),
        at(-COVER_F1 / 2.0, h - COVER_OVER),
    ];
    p.fill(cover.to_vec(), Hatch::Reinforced, None);
    p.lines(&[cover[0], cover[1], cover[2], cover[3], cover[0]], CUT);
    // the cone under it, both sides cut
    let (ct, cb) = (h - COVER_OVER, h - COVER_OVER - CONE_H);
    let top_out = CONE_F1 / 2.0 + CONE_F2;
    for side in [-1.0, 1.0] {
        let ring = [
            at(side * CONE_F1 / 2.0, ct),
            at(side * top_out, ct),
            at(side * CONE_DU / 2.0, cb),
            at(side * CONE_F1 / 2.0, cb),
        ];
        p.fill(ring.to_vec(), Hatch::Concrete, None);
        p.lines(&[ring[0], ring[1], ring[2], ring[3], ring[0]], CUT);
    }
    // the riser: from the base's socket up to 100 under the cover's top
    let (rb, rt) = (h1 - SOCKET, h - RISER_GAP);
    for side in [-1.0, 1.0] {
        let wall = [
            at(side * RISER_IN / 2.0, rb),
            at(side * RISER_OUT / 2.0, rb),
            at(side * RISER_OUT / 2.0, rt),
            at(side * RISER_IN / 2.0, rt),
        ];
        p.fill(wall.to_vec(), Hatch::Solid, Some([0.75, 0.45, 0.25]));
        p.lines(&[wall[0], wall[1], wall[2], wall[3], wall[0]], EDGE);
    }
    // its ribs across, every 40 mm (drawn, as the sample)
    let mut z = rb + 0.04;
    while z < rt - 0.02 {
        p.line(at(-RISER_IN / 2.0, z), at(RISER_IN / 2.0, z), THIN);
        z += 0.04;
    }
    // the base: the socket, the body, the channel's pipe through it
    let socket = [
        at(-SOCKET_W / 2.0, h1 - SOCKET),
        at(SOCKET_W / 2.0, h1 - SOCKET),
        at(SOCKET_W / 2.0, h1),
        at(-SOCKET_W / 2.0, h1),
    ];
    p.lines(
        &[socket[0], socket[1], socket[2], socket[3], socket[0]],
        CUT,
    );
    let body = [
        at(-BODY_W / 2.0, 0.0),
        at(BODY_W / 2.0, 0.0),
        at(BODY_W / 2.0, h1 - SOCKET),
        at(-BODY_W / 2.0, h1 - SOCKET),
    ];
    p.lines(&[body[0], body[1], body[2], body[3], body[0]], CUT);
    // the seals of the riser in the socket
    for side in [-1.0, 1.0] {
        let c = at(side * (RISER_OUT / 2.0 + 0.004), h1 - SOCKET + 0.07);
        p.items.push(crate::plan::PlanItem::Fill {
            id: p.id,
            points: (0..12)
                .map(|i| {
                    let a = i as f64 / 12.0 * std::f64::consts::TAU;
                    c + DVec2::new(a.cos(), a.sin()) * 0.008 * k
                })
                .collect(),
            hatch: Hatch::Solid,
            rgb: None,
        });
    }
    // the pipe in and out: its bottom inside at H2, out to the sockets
    let wall = 0.004_f64.max(od * 0.03);
    let (pb, pt) = (h2 - wall, h2 - wall + od);
    for side in [-1.0, 1.0] {
        let pipe = [
            at(side * BODY_W / 2.0, pb),
            at(side * du / 2.0, pb),
            at(side * du / 2.0, pt),
            at(side * BODY_W / 2.0, pt),
        ];
        p.lines(&[pipe[0], pipe[1], pipe[2], pipe[3]], EDGE);
    }
    // the channel through the body, seen
    p.line(at(-BODY_W / 2.0, h2), at(BODY_W / 2.0, h2), THIN);
    let axis_z = h2 - wall + od / 2.0;
    p.line(
        at(-du / 2.0 - 0.05, axis_z),
        at(du / 2.0 + 0.05, axis_z),
        AXIS,
    );
    // the chamber's axis
    p.line(at(0.0, -0.05), at(0.0, h + 0.15), AXIS);
    // the heights, left: cover, cone; the base's H2, H1
    let left = -CONE_DU / 2.0 - 0.06;
    p.chain(
        &[
            (at(left, h), String::new()),
            (at(left, ct), mm(COVER_OVER)),
            (at(left, cb), mm(CONE_H)),
        ],
        0.0,
    );
    let lx = -du / 2.0 - 0.08;
    p.dim(at(lx, 0.0), at(lx, h2), 0.0, format!("H2 = {}", mm(h2)));
    p.dim(
        at(lx - 0.12, 0.0),
        at(lx - 0.12, h1),
        0.0,
        format!("H1 = {}", mm(h1)),
    );
    // right: min. 100, H3 (the riser), H
    let right = CONE_DU / 2.0 + 0.08;
    p.chain(
        &[
            (at(right, rb), String::new()),
            (at(right, rt), format!("H3 = {}", mm(rt - rb))),
            (at(right, h), format!("{} {}", tr("min."), mm(RISER_GAP))),
        ],
        0.0,
    );
    p.dim(
        at(right + 0.15, 0.0),
        at(right + 0.15, h),
        0.0,
        format!("H = {}", mm(h)),
    );
    // the pipe's size
    let px = du / 2.0 + 0.06;
    p.dim(at(px, pb), at(px, pt), 0.0, format!("DN {dn}"));
    // the levels, Bpv after ±0
    let bpv = |z: f64| creabim_core::annotation::bpv(model, z);
    let lv = |p: &mut Pen2, z: f64, label: String| {
        let a = at(ground_w, z);
        p.line(a, a + DVec2::new(18.0, 0.0), THIN);
        p.text(a + DVec2::new(19.0, -1.0), &label, 2.2, Anchor::Start);
    };
    lv(
        &mut p,
        h,
        format!(
            "{} {} ({})",
            tr("Ground level"),
            level_text(pl.ground),
            bpv(pl.ground)
        ),
    );
    lv(
        &mut p,
        h2,
        format!(
            "{} {} ({})",
            tr("Channel bottom"),
            level_text(pl.bottom + h2),
            bpv(pl.bottom + h2)
        ),
    );
    // the words on leaders, right of the section
    let tx = at(right, 0.0).x + 34.0;
    let say = |p: &mut Pen2, from: DVec2, z: f64, lines: &[String]| {
        let y = y0 + z * k;
        let to = DVec2::new(tx, y);
        p.line(from, to, THIN);
        p.line(to, to + DVec2::new(60.0, 0.0), THIN);
        for (i, l) in lines.iter().enumerate() {
            p.text(
                DVec2::new(tx + 1.0, y + 1.0 - i as f64 * 3.4),
                l,
                TEXT,
                Anchor::Start,
            );
        }
    };
    say(
        &mut p,
        at(COVER_F1 / 4.0, h - COVER_OVER / 2.0),
        h + 0.10,
        &[
            tr("CONCRETE COVER B125 FOR 3 t / 7 t"),
            "Wavin RF000020 / RF000035".into(),
        ],
    );
    say(
        &mut p,
        at((CONE_F1 / 2.0 + CONE_DU / 2.0) / 2.0, cb + CONE_H / 3.0),
        cb - 0.02,
        &[tr("CONCRETE CONE"), "Wavin RF000010".into()],
    );
    let riser = RISERS
        .iter()
        .find(|r| r.0 + 1e-6 >= rt - rb)
        .copied()
        .unwrap_or(RISERS[3]);
    say(
        &mut p,
        at(RISER_IN / 4.0, (rb + rt) / 2.0),
        (rb + rt) / 2.0,
        &[
            tr("CORRUGATED RISER PIPE PP Ø 425"),
            format!(
                "425 × {} (Wavin {}), {} {}",
                mm(riser.0),
                riser.1,
                tr("cut to"),
                mm(rt - rb)
            ),
        ],
    );
    say(
        &mut p,
        at(RISER_OUT / 2.0 + 0.004, h1 - SOCKET + 0.07),
        h1 + 0.02,
        &[tr("SEAL")],
    );
    say(
        &mut p,
        at(BODY_W / 4.0, (h1 - SOCKET) / 2.0),
        (h1 - SOCKET) / 2.0 - 0.05,
        &[
            tr("CHAMBER BASE TEGRA 425 WITH ITS SEAL, FLOW-THROUGH"),
            format!("KG DN/OD {dn} (Wavin {code})"),
        ],
    );
    // the table of the bases, right
    let table_x = tx + 75.0;
    let mut y = -12.0;
    p.text(
        DVec2::new(table_x, y),
        &tr("Wavin Tegra 425 – chamber bases with their seal, flow-through"),
        HEAD,
        Anchor::Start,
    );
    y -= 6.0;
    let cols = [
        ("KG DN/OD", 18.0),
        ("Du", 14.0),
        ("H1", 14.0),
        ("H2", 14.0),
        ("H4", 14.0),
        (&*tr("Code"), 22.0),
    ];
    let row_h = 6.0;
    let width: f64 = cols.iter().map(|c| c.1).sum();
    let mut x = table_x;
    for (title, w) in cols.iter() {
        p.rect(DVec2::new(x, y - row_h), DVec2::new(x + w, y), THIN);
        p.text(
            DVec2::new(x + w / 2.0, y - row_h / 2.0 - 1.0),
            title,
            TEXT,
            Anchor::Middle,
        );
        x += w;
    }
    y -= row_h;
    for b in BASES {
        let mut x = table_x;
        let cells = [
            b.0.to_string(),
            b.1.to_string(),
            b.2.to_string(),
            b.3.to_string(),
            b.4.to_string(),
            b.5.to_string(),
        ];
        if b.0 == dn {
            p.fill(
                vec![
                    DVec2::new(table_x, y - row_h),
                    DVec2::new(table_x + width, y - row_h),
                    DVec2::new(table_x + width, y),
                    DVec2::new(table_x, y),
                ],
                Hatch::Solid,
                Some([0.88, 0.88, 0.88]),
            );
        }
        for ((_, w), c) in cols.iter().zip(cells) {
            p.rect(DVec2::new(x, y - row_h), DVec2::new(x + w, y), THIN);
            p.text(
                DVec2::new(x + w / 2.0, y - row_h / 2.0 - 1.0),
                &c,
                TEXT,
                Anchor::Middle,
            );
            x += w;
        }
        y -= row_h;
    }
    y -= 6.0;
    for note in [
        "H1 = H2 + H4 + 205 (the riser's socket); H2: the channel's bottom over the base's underside.",
        "The riser cut to length H3; its top at least 100 under the cover's top (sample ZTI-2).",
        "Cover and cone per Wavin, katalog 2026, Tegra 425, p. 72; base p. 68; riser p. 70.",
        "The base laid flat on a compacted bed at the trench's bottom (Wavin: flat base).",
    ] {
        p.text(DVec2::new(table_x, y), &format!("– {}", tr(note)), 2.2, Anchor::Start);
        y -= 4.0;
    }
    PlanView { items }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanItem;

    #[test]
    fn a_tegra_425_is_drawn_with_wavins_sizes() {
        let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let c = creabim_core::catalogue::starter("starter/site-tegra-425").unwrap();
        let (tx, id) =
            creabim_core::objects::place(doc.model(), &c, level, DVec2::new(-10.0, -25.0), 0.0);
        doc.commit(tx).unwrap();
        assert!(
            chambers(doc.model()).contains(&id),
            "{:?} {id:?}",
            chambers(doc.model())
        );
        let pl = placed(doc.model(), id).unwrap();
        assert_eq!(pl.dn, 160);
        let view = new_view(doc.model(), id).unwrap();
        let vid = view.id;
        doc.commit(Transaction::new("v").insert(view)).unwrap();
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
        for s in ["H1 = 611", "H2 = 85", "90", "240", "RF010310", "DN 160"] {
            assert!(texts.iter().any(|t| t == s), "{s} {texts:?}");
        }
        assert_eq!(schedule(doc.model()).rows.len(), 1);
    }
}
