//! The protocol of the timber joist floor check (posúdenie trámového
//! stropu, George 2026-12-20) as a PDF, in the form of the roof check's:
//! what it rests on, then each joist and beam with its loads, its
//! criteria by STN EN 1995-1-1 + NA, and along its span the design
//! moment, the design shear and its deformed shape (w_inst, w_fin)
//! against the limits of SK NA tab. 7.2.

use crate::paper::Anchor;
use crate::roofreport::{num, Doc, LEFT, RIGHT};
use creabim_services::floorcheck::{Curves, Row};
use glam::DVec2;

/// One diagram along the span: the beam on its supports, the values
/// hatched (or a line for a deflection), the extreme written, a limit
/// dashed. `down`: positive below the beam's axis; `mm`: metres written
/// in millimetres.
#[allow(clippy::too_many_arguments)]
fn strip(
    d: &mut Doc,
    c: &Curves,
    title: &str,
    series: &[(&[f64], f64, bool, &str, bool)],
    limit: Option<(f64, String)>,
    down: bool,
    mm: bool,
    h: f64,
) {
    d.need(h + 4.0);
    let l = c.x.last().copied().unwrap_or(1.0).max(1e-6);
    let (x0, x1) = (LEFT + 12.0, RIGHT - 12.0);
    let y0 = d.y - 9.0 - (h - 12.0) / 2.0;
    let peak = series
        .iter()
        .flat_map(|s| s.0.iter())
        .map(|v| v.abs())
        .chain(limit.as_ref().map(|l| l.0))
        .fold(0.0, f64::max);
    let k = if peak > 1e-12 {
        (h - 14.0) / 2.0 / peak
    } else {
        0.0
    };
    let sx = |x: f64| x0 + (x1 - x0) * x / l;
    let sy = |v: f64| y0 - if down { v } else { -v } * k;
    d.put(DVec2::new(LEFT, d.y - 3.0), 2.6, title, Anchor::Start, true);
    d.line(vec![DVec2::new(x0, y0), DVec2::new(x1, y0)], 0.4);
    for x in [x0, x1] {
        let p = DVec2::new(x, y0);
        d.line(
            vec![p, p + DVec2::new(-1.6, -2.6), p + DVec2::new(1.6, -2.6), p],
            0.2,
        );
    }
    for &px in &c.points {
        let p = DVec2::new(sx(px), y0 + 0.6);
        d.line(vec![p + DVec2::new(0.0, 3.0), p], 0.2);
        d.line(
            vec![p + DVec2::new(-0.6, 1.0), p, p + DVec2::new(0.6, 1.0)],
            0.2,
        );
    }
    if let Some((lim, label)) = &limit {
        let y = sy(*lim);
        d.line_with(
            vec![DVec2::new(x0, y), DVec2::new(x1, y)],
            0.2,
            0.0,
            Some([1.5, 1.0]),
        );
        d.put(DVec2::new(x1, y - 2.6), 1.9, label, Anchor::End, false);
    }
    for (vals, width, hatch, label, left) in series {
        let pts: Vec<DVec2> =
            c.x.iter()
                .zip(vals.iter())
                .map(|(x, v)| DVec2::new(sx(*x), sy(*v)))
                .collect();
        if *hatch {
            for q in pts.iter().step_by(3) {
                d.line_with(vec![DVec2::new(q.x, y0), *q], 0.1, 0.35, None);
            }
        }
        d.line(pts.clone(), *width);
        if let Some((i, v)) = vals
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        {
            if v.abs() > 1e-9 {
                let below = (*v >= 0.0) == down;
                let text = if mm { num(v * 1000.0, 1) } else { num(*v, 2) };
                let text = if label.is_empty() {
                    text
                } else {
                    format!("{label} {text}")
                };
                d.put(
                    pts[i]
                        + DVec2::new(
                            if *left { -1.2 } else { 1.2 },
                            if below { -2.6 } else { 0.8 },
                        ),
                    1.9,
                    &text,
                    if *left { Anchor::End } else { Anchor::Start },
                    false,
                );
            }
        }
    }
    d.y -= h;
}

/// The protocol. `settings` are the lines on the check's settings
/// (plaster, vibration limit, deck) written under its head; `project`
/// heads every page. Set in the drawings' face.
pub fn pdf(rows: &[Row], settings: &[(String, String)], project: &str) -> Vec<u8> {
    let head = if project.trim().is_empty() {
        "Statický výpočet – posúdenie dreveného trámového stropu".to_string()
    } else {
        format!(
            "Statický výpočet – posúdenie dreveného trámového stropu  ·  {}",
            project.trim()
        )
    };
    let mut d = Doc::new(head, crate::font::setup());
    d.heading("1. Podklady a predpoklady");
    d.para(
        "Každý stropný trám a prievlak je posúdený ako prostý nosník medzi stredmi podpôr \
         (stena, stĺp, prievlak alebo papuča), zaťažený z roznosu zaťaženia modelu: rovnomerne \
         (strop, vlastná tiaž) a bremenami od trámov, ktoré naň ležia. Posúdenie podľa \
         STN EN 1995-1-1 + NA: ohyb (6.1.6, kcrit = 1 – tlačený okraj drží podlaha), šmyk \
         (6.1.7), tlak kolmo na vlákna v uložení (6.1.5), priehyby w_inst, w_net,fin a w_fin \
         (7.2, 2.2.3, SK NA tab. 7.2) a kmitanie (7.3.3). Hodnoty noriem z tabuliek projektu.",
        2.7,
    );
    for (k, v) in settings {
        d.pair(k, v);
    }
    // members alike (name, section, span) once: the worst of them
    let mut groups: Vec<(&Row, usize)> = vec![];
    for r in rows {
        let key = |x: &Row| {
            (
                x.name.clone(),
                x.sect.clone(),
                (x.span * 100.0).round() as i64,
            )
        };
        match groups.iter_mut().find(|g| key(g.0) == key(r)) {
            Some(g) => {
                g.1 += 1;
                if r.util.unwrap_or(f64::MAX) > g.0.util.unwrap_or(f64::MAX) {
                    g.0 = r;
                }
            }
            None => groups.push((r, 1)),
        }
    }
    let bad = rows.iter().filter(|r| r.ok() == Some(false)).count();
    d.heading("2. Prehľad");
    let table: Vec<Vec<String>> = groups
        .iter()
        .map(|(r, count)| {
            vec![
                r.name.clone(),
                count.to_string(),
                r.sect.clone(),
                num(r.span, 2),
                r.util.map_or("—".into(), |u| num(u, 2)),
                match (r.waits.is_empty(), r.ok()) {
                    (true, Some(true)) => "vyhovuje".into(),
                    (true, Some(false)) => "NEVYHOVUJE".into(),
                    _ => "čaká na hodnoty".into(),
                },
            ]
        })
        .collect();
    d.table(
        &[
            ("Prvok", 50.0, false),
            ("Ks", 10.0, true),
            ("Prierez", 30.0, false),
            ("L [m]", 18.0, true),
            ("Využitie", 20.0, true),
            ("Posudok", 42.0, false),
        ],
        &table,
    );
    if bad > 0 {
        d.para(
            &format!(
                "Nevyhovuje {bad} z {} prvkov: zväčšiť prierez, zmenšiť rozpätie alebo osovú vzdialenosť.",
                rows.len()
            ),
            2.7,
        );
    }
    d.page();
    d.heading("3. Posúdenie prvkov");
    for (n, (r, count)) in (1..).zip(groups.iter().copied()) {
        d.need(120.0);
        d.heading(&format!(
            "3.{n} {} {}, L = {} m",
            r.name,
            r.sect,
            num(r.span, 2)
        ));
        if count > 1 {
            d.pair(
                "Rovnakých prvkov:",
                &format!("{count} ks – uvedený najnepriaznivejší z nich"),
            );
        }
        d.pair("Podpory:", &format!("{} / {}", r.ends[0], r.ends[1]));
        if !r.storey.is_empty() {
            d.pair("Podlažie:", &r.storey);
        }
        if !r.combo.is_empty() {
            d.pair("Rozhodujúca kombinácia:", &r.combo);
        }
        let lines: Vec<Vec<String>> = r
            .lines
            .iter()
            .map(|l| {
                vec![
                    l.0.clone(),
                    l.1.map_or("—".into(), |u| {
                        if u > 1.0 + 1e-9 {
                            format!("{} !", num(u, 2))
                        } else {
                            num(u, 2)
                        }
                    }),
                    l.2.clone(),
                ]
            })
            .collect();
        d.table(
            &[
                ("Posúdenie", 122.0, false),
                ("Využitie", 16.0, true),
                ("Článok", 32.0, false),
            ],
            &lines,
        );
        for l in r.lines.iter().filter(|l| !l.3.is_empty()) {
            d.para(
                &format!("• {}: {}", l.0.split(" =").next().unwrap_or(&l.0), l.3),
                2.4,
            );
        }
        for note in &r.notes {
            d.para(&format!("• {note}"), 2.4);
        }
        for w in &r.waits {
            d.para(&format!("Čaká na: {w}"), 2.5);
        }
        d.pair(
            "Výsledok:",
            &match (r.waits.is_empty(), r.ok(), r.util) {
                (true, Some(true), Some(u)) => format!("VYHOVUJE, využitie {}", num(u, 2)),
                (true, Some(false), Some(u)) => format!("NEVYHOVUJE, využitie {}", num(u, 2)),
                _ => "čaká na hodnoty".into(),
            },
        );
        if let Some(c) = &r.curves {
            d.subheading("Priebehy pozdĺž rozpätia");
            strip(
                &mut d,
                c,
                "Md [kNm] – návrhový ohybový moment",
                &[(&c.m, 0.35, true, "", false)],
                None,
                true,
                false,
                34.0,
            );
            strip(
                &mut d,
                c,
                "Vd [kN] – návrhová posúvajúca sila",
                &[(&c.v, 0.35, true, "", false)],
                None,
                false,
                false,
                34.0,
            );
            if !c.w_fin.is_empty() {
                strip(
                    &mut d,
                    c,
                    "Deformovaný tvar [mm] – w_inst (tenká), w_fin (hrubá), čiarkovane w_fin,lim",
                    &[
                        (&c.w_inst, 0.2, false, "w_inst", true),
                        (&c.w_fin, 0.5, false, "w_fin", false),
                    ],
                    c.lim_fin
                        .map(|v| (v, format!("w_fin,lim = {} mm", num(v * 1000.0, 1)))),
                    true,
                    true,
                    38.0,
                );
            }
        }
    }
    d.write()
}
