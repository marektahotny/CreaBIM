//! The protocol of the steel frame's space calculation (Statika › Oceľová
//! konštrukcia, George 2026-12-07) as a PDF, in the order of his sample
//! (container shelter, Kostolanský 10/2023, Nexis): static scheme,
//! material list, load cases, combinations, the members' forces and
//! deflections, and each foot's forces on its foundation, the input of
//! the anchors' design (Hilti PROFIS). No member or anchor check: what
//! it waits for is said at the end.

use crate::paper::Anchor;
use crate::roofreport::{num, opt, Doc, LEFT, RIGHT};
use creabim_core::fireparams::ParamTable;
use creabim_core::framing::Role;
use creabim_services::steelframe::{self, Kind, Quantity, Settings, SteelFrame, FORCES};
use glam::{DVec2, DVec3};

/// A cabinet view of the model: x to the right, y back at 30°, z up.
pub fn project(p: DVec3) -> DVec2 {
    let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    DVec2::new(p.x + 0.5 * p.y * c, p.z + 0.5 * p.y * s)
}

fn scheme(d: &mut Doc, r: &SteelFrame, h: f64) {
    let pts: Vec<DVec2> = r.fe.nodes.iter().map(|n| project(n.p)).collect();
    if pts.is_empty() {
        return;
    }
    let (lo, hi) = pts.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let span = (hi - lo).max(DVec2::splat(0.5));
    let w = RIGHT - LEFT - 10.0;
    let k = (w / span.x).min((h - 8.0) / span.y);
    d.need(h);
    let top = d.y;
    let origin = DVec2::new(LEFT + 5.0 + (w - span.x * k) / 2.0, top - h + 6.0);
    let at = |p: DVec2| origin + (p - lo) * k;
    for (mi, m) in r.fe.members.iter().enumerate() {
        let (a, b) = (at(pts[m.a]), at(pts[m.b]));
        let rod = m.rod;
        d.line_with(
            vec![a, b],
            if rod { 0.18 } else { 0.35 },
            0.0,
            rod.then_some([1.2, 0.8]),
        );
        let _ = mi;
    }
    // each drawn member's mark at its middle
    for b in &r.bars {
        let mid = at(project((b.a + b.b) / 2.0));
        d.put(
            mid + DVec2::new(0.8, 0.8),
            2.0,
            &b.mark,
            Anchor::Start,
            false,
        );
    }
    for sp in &r.supports {
        let p = at(pts[sp.node]);
        let tri = vec![p, p + DVec2::new(-1.4, -2.2), p + DVec2::new(1.4, -2.2), p];
        d.line(tri, 0.25);
        if sp.fixed {
            d.line(
                vec![p + DVec2::new(-2.0, -2.6), p + DVec2::new(2.0, -2.6)],
                0.35,
            );
        }
        d.put(
            p + DVec2::new(0.0, -5.0),
            2.1,
            &sp.name,
            Anchor::Middle,
            true,
        );
    }
    d.y = top - h;
}

/// One 3D diagram of the frame (the sample's Nexis pictures): the
/// members thin, the values drawn off each axis with hatching, each
/// drawn member's extreme value written at it.
fn diagram(d: &mut Doc, r: &SteelFrame, q: Quantity, h: f64) {
    let dg = steelframe::diagram(r, q, None);
    let what = if q.is_move() {
        format!(
            "Deformácie – {} [{}], obálka charakteristických kombinácií (MSP)",
            q.symbol(),
            q.unit()
        )
    } else {
        format!(
            "Vnútorné sily – {}{} [{}], obálka kombinácií MSÚ",
            q.symbol(),
            if q == Quantity::Mt {
                " (krútiaci moment)"
            } else {
                ""
            },
            q.unit()
        )
    };
    d.need(h);
    let top = d.y;
    d.put(DVec2::new(LEFT, top), 2.8, &what, Anchor::Start, true);
    let pts: Vec<DVec3> = r.fe.nodes.iter().map(|n| n.p).collect();
    if pts.is_empty() {
        d.y = top - h;
        return;
    }
    let (mlo, mhi) = pts.iter().fold(
        (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    // the diagram's largest ordinate: a tenth of the model's size
    let size = (mhi - mlo).max_element().max(0.5);
    let scale = if dg.peak > 1e-9 {
        size / 9.0 / dg.peak
    } else {
        0.0
    };
    let mut all: Vec<DVec2> = pts.iter().map(|p| project(*p)).collect();
    for md in &dg.members {
        for (p, v) in md.pts.iter().zip(&md.vals) {
            all.push(project(*p + md.dir * v * scale));
        }
    }
    let (lo, hi) = all.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let span = (hi - lo).max(DVec2::splat(0.5));
    let w = RIGHT - LEFT - 10.0;
    let k = (w / span.x).min((h - 14.0) / span.y);
    let origin = DVec2::new(LEFT + 5.0 + (w - span.x * k) / 2.0, top - h + 6.0);
    let at = |p: DVec3| origin + (project(p) - lo) * k;
    for m in &r.fe.members {
        let (a, b) = (at(pts[m.a]), at(pts[m.b]));
        d.line_with(vec![a, b], if m.rod { 0.15 } else { 0.3 }, 0.0, None);
    }
    // members carrying nothing of it keep their plain line
    for md in dg
        .members
        .iter()
        .filter(|md| md.vals.iter().any(|v| v.abs() > dg.peak * 1e-3))
    {
        let tips: Vec<DVec2> = md
            .pts
            .iter()
            .zip(&md.vals)
            .map(|(p, v)| at(*p + md.dir * v * scale))
            .collect();
        for (p, t) in md.pts.iter().zip(&tips) {
            if t.distance(at(*p)) > 0.15 {
                d.line_with(vec![at(*p), *t], 0.12, 0.45, None);
            }
        }
        let mut outline = vec![at(md.pts[0])];
        outline.extend(tips.iter().copied());
        outline.push(at(*md.pts.last().expect("points")));
        d.line_with(outline, 0.25, 0.0, None);
    }
    // each drawn member's extreme, where it is
    let mut best: Vec<Option<(f64, DVec3)>> = vec![None; r.bars.len()];
    for md in &dg.members {
        let Some(&bi) = r.owner.get(md.member) else {
            continue;
        };
        for (p, v) in md.pts.iter().zip(&md.vals) {
            if best[bi].is_none_or(|(b, _)| v.abs() > b.abs()) {
                best[bi] = Some((*v, *p + md.dir * v * scale));
            }
        }
    }
    let places = if q.is_move() { 1 } else { 2 };
    let mut placed: Vec<DVec2> = vec![];
    for (v, p) in best.into_iter().flatten() {
        if v.abs() < dg.peak * 0.02 {
            continue;
        }
        let at = at(p);
        // one label where several members share an extreme point
        if placed.iter().any(|o| o.distance(at) < 4.0) {
            continue;
        }
        placed.push(at);
        d.put(
            at + DVec2::new(0.6, 0.6),
            1.9,
            &num(v, places),
            Anchor::Start,
            false,
        );
    }
    d.put(
        DVec2::new(RIGHT, top - h + 2.0),
        2.2,
        &format!(
            "max |{}| = {} {}",
            q.symbol(),
            num(dg.peak, places),
            q.unit()
        ),
        Anchor::End,
        false,
    );
    d.y = top - h;
}

/// The protocol.
pub fn pdf(r: &SteelFrame, s: &Settings, tables: &[ParamTable], project: &str) -> Vec<u8> {
    pdf_with(r, s, tables, project, crate::font::setup())
}

pub fn pdf_with(
    r: &SteelFrame,
    s: &Settings,
    _tables: &[ParamTable],
    project: &str,
    setup: crate::font::TextSetup,
) -> Vec<u8> {
    let head = if project.trim().is_empty() {
        "Statický výpočet – oceľová konštrukcia".to_string()
    } else {
        format!(
            "Statický výpočet – oceľová konštrukcia  ·  {}",
            project.trim()
        )
    };
    let mut d = Doc::new(head, setup);
    d.heading("1. Podklady a predpoklady");
    let base = format!(
        "Konštrukcia je vypočítaná ako priestorový prútový model metódou deformačnou (lineárne, \
         pružne, teória 1. rádu): osi prútov z modelu, uzly v ich priesečníkoch (excentricity \
         zanedbané), konce prútov a päty stĺpov podľa vlastností prvkov (kĺb / votknutie), \
         zavetrovacie tyče len osová sila. Zaťaženie strechy sa delí na nosníky, ktoré nesú \
         krytinu, podľa najbližšieho nosníka v pôdoryse. Kombinácie podľa STN EN 1990 ({}).",
        r.equation
    );
    d.para(&base, 2.7);
    for n in &r.notes {
        d.para(&format!("• {n}"), 2.6);
    }
    d.subheading("Nastavenie výpočtu");
    d.pair("Krytinu nesú:", s.carry.label());
    d.pair(
        "Zavetrovacie tyče:",
        if s.tension_only {
            "len ťah (stlačená tyč vypadne)"
        } else {
            "ťah aj tlak"
        },
    );
    d.pair(
        "Oceľ:",
        &format!("E = {} MPa, G = {} MPa", opt(r.e, 0), opt(r.g, 0)),
    );
    if !r.sources.is_empty() {
        d.para(
            "Zdroje hodnôt z tabuliek noriem sú vypísané na konci protokolu (kap. 7).",
            2.6,
        );
    }
    if let Some(e) = &r.error {
        d.heading("Výpočet sa nedá vykonať");
        d.para(e, 2.8);
        for w in &r.waits {
            d.para(&format!("• {w}"), 2.6);
        }
        sources(&mut d, r);
        return d.write();
    }

    d.heading("2. Statická schéma");
    scheme(&mut d, r, 95.0);
    d.subheading("Výpis materiálu");
    let mut rows = vec![];
    for b in &r.bars {
        rows.push(vec![
            b.mark.clone(),
            match b.role {
                Role::SteelColumn => "stĺp".into(),
                Role::BracingRod => "tyč".into(),
                Role::TieRod => "tiahlo".into(),
                _ if b.carries => "nosník strechy".into(),
                _ => "nosník".into(),
            },
            b.section.name.clone(),
            b.grade.clone(),
            num(b.section.mass.unwrap_or(0.0), 3),
            num(b.length(), 3),
            num(b.mass(), 2),
        ]);
    }
    d.table(
        &[
            ("Ozn.", 18.0, false),
            ("Prvok", 30.0, false),
            ("Prierez", 32.0, false),
            ("Akosť", 18.0, false),
            ("kg/m", 20.0, true),
            ("Dĺžka [m]", 24.0, true),
            ("Hmotnosť [kg]", 28.0, true),
        ],
        &rows,
    );
    d.pair(
        "Celková hmotnosť konštrukcie:",
        &format!("{} kg", num(r.mass(), 2)),
    );
    d.pair(
        "Náterová plocha:",
        &format!("{} m²", num(r.paint_area(), 2)),
    );
    d.subheading("Prierezy");
    let mut seen: Vec<String> = vec![];
    let mut rows = vec![];
    for b in &r.bars {
        if seen.contains(&b.section.name) {
            continue;
        }
        seen.push(b.section.name.clone());
        let sct = &b.section;
        rows.push(vec![
            sct.name.clone(),
            num(sct.area * 1e4, 2),
            num(sct.iy * 1e8, 2),
            num(sct.iz * 1e8, 2),
            creabim_core::steeltables::torsion_constant(&sct.name)
                .map_or("vypočítané".into(), |v| num(v * 1e8, 2)),
            section_source(sct),
        ]);
    }
    d.table(
        &[
            ("Prierez", 32.0, false),
            ("A [cm²]", 20.0, true),
            ("Iy [cm⁴]", 22.0, true),
            ("Iz [cm⁴]", 22.0, true),
            ("It [cm⁴]", 24.0, true),
            ("Zdroj", 50.0, false),
        ],
        &rows,
    );

    d.heading("3. Zaťaženie");
    if !r.roof.form.is_empty() {
        d.pair(
            "Strecha:",
            &format!("{}, sklon {}°", r.roof.form, num(r.roof.pitch, 1)),
        );
    }
    if r.roof.area > 0.0 {
        d.pair(
            "Zaťažená plocha (pôdorys):",
            &format!("{} m²", num(r.roof.area, 2)),
        );
    }
    let rows: Vec<Vec<String>> = r
        .roof
        .rows
        .iter()
        .map(|x| {
            vec![
                x.name.clone(),
                x.thick.map_or(String::new(), |t| num(t * 1000.0, 0)),
                x.unit.map_or(String::new(), |u| num(u, 2)),
                num(x.gk, 3),
            ]
        })
        .collect();
    if !rows.is_empty() {
        d.table(
            &[
                ("Skladba strechy", 80.0, false),
                ("hr. [mm]", 22.0, true),
                ("γ [kN/m³]", 24.0, true),
                ("gk [kN/m²]", 26.0, true),
            ],
            &rows,
        );
    }
    d.pair(
        "Stále zaťaženie strechy gk:",
        &format!("{} kN/m² strechy", num(r.roof.g, 3)),
    );
    d.pair(
        "Sneh na streche s:",
        &r.roof
            .s
            .map_or("—".into(), |v| format!("{} kN/m² pôdorysu", num(v, 3))),
    );
    if !r.roof.s_note.is_empty() {
        d.para(&r.roof.s_note, 2.5);
    }
    if !r.roof.wind_note.is_empty() {
        d.para(&format!("Vietor: {}", r.roof.wind_note), 2.5);
    }
    d.subheading("Zaťažovacie stavy");
    let rows: Vec<Vec<String>> = r
        .cases
        .iter()
        .map(|c| {
            vec![
                c.mark.clone(),
                c.name.clone(),
                match c.kind {
                    Kind::SelfWeight | Kind::Permanent => "stále".into(),
                    Kind::Snow => "premenné – sneh".into(),
                    Kind::Imposed => "premenné – úžitkové H".into(),
                    Kind::Wind => "premenné – vietor".into(),
                },
                num(c.total.z, 2),
            ]
        })
        .collect();
    d.table(
        &[
            ("ZS", 12.0, false),
            ("Názov", 100.0, false),
            ("Druh", 34.0, false),
            ("ΣFz [kN]", 24.0, true),
        ],
        &rows,
    );
    d.subheading("Kombinácie");
    let rows: Vec<Vec<String>> = r
        .combos
        .iter()
        .enumerate()
        .map(|(i, c)| {
            vec![
                format!("{}", i + 1),
                if c.accidental {
                    "MSÚ mimoriadna".into()
                } else if c.uls {
                    "MSÚ".into()
                } else {
                    "MSP".into()
                },
                c.name.clone(),
            ]
        })
        .collect();
    d.table(
        &[
            ("Č.", 10.0, true),
            ("", 12.0, false),
            ("Kombinácia", 148.0, false),
        ],
        &rows,
    );

    d.page();
    d.heading("4. Vnútorné sily – obálka MSÚ");
    d.para(
        "N ťah +; Vy, Vz, Mt, My, Mz v osiach prvku (z = výška prierezu h; My + = ťah na spodných \
         vláknach). Najväčšia a najmenšia hodnota z kombinácií MSÚ, v zátvorke číslo kombinácie.",
        2.5,
    );
    let mut rows = vec![];
    for (bi, b) in r.bars.iter().enumerate() {
        let Some(e) = r.env.get(bi) else { continue };
        let pk =
            |p: steelframe::Peak, places: usize| format!("{} ({})", num(p.v, places), p.combo + 1);
        let abs = |k: usize| {
            if e.max[k].v.abs() >= e.min[k].v.abs() {
                e.max[k]
            } else {
                e.min[k]
            }
        };
        let rod = b.role.is_rod();
        rows.push(vec![
            b.mark.clone(),
            b.section.name.clone(),
            pk(e.max[0], 2),
            pk(e.min[0], 2),
            if rod { "—".into() } else { pk(abs(1), 2) },
            if rod { "—".into() } else { pk(abs(2), 2) },
            if rod { "—".into() } else { pk(abs(3), 2) },
            if rod { "—".into() } else { pk(abs(4), 2) },
            if rod { "—".into() } else { pk(abs(5), 2) },
        ]);
    }
    d.table(
        &[
            ("Ozn.", 13.0, false),
            ("Prierez", 25.0, false),
            ("N max", 19.0, true),
            ("N min", 19.0, true),
            ("Vy [kN]", 18.0, true),
            ("Vz [kN]", 18.0, true),
            ("Mt [kNm]", 19.0, true),
            ("My [kNm]", 19.0, true),
            ("Mz [kNm]", 19.0, true),
        ],
        &rows,
    );
    let _ = FORCES;
    d.subheading("Priehyby – charakteristické kombinácie (MSP)");
    d.para(
        "Najväčší priehyb prvku medzi jeho uzlami (od spojnice koncov). Limity priehybu čakajú na \
         STN EN 1990 / 1993-1-1 + NA.",
        2.5,
    );
    let rows: Vec<Vec<String>> = r
        .bars
        .iter()
        .enumerate()
        .filter(|(_, b)| !b.role.is_rod())
        .filter_map(|(bi, b)| {
            let e = r.env.get(bi)?;
            Some(vec![
                b.mark.clone(),
                b.section.name.clone(),
                num(e.w * 1000.0, 1),
                num(e.span, 3),
                // below 0,1 mm the ratio says nothing
                if e.w >= 1e-4 {
                    format!("L/{}", num(e.span / e.w, 0))
                } else {
                    "—".into()
                },
                format!("{}", e.w_combo + 1),
            ])
        })
        .collect();
    d.table(
        &[
            ("Ozn.", 16.0, false),
            ("Prierez", 32.0, false),
            ("w [mm]", 22.0, true),
            ("L [m]", 22.0, true),
            ("L / w", 24.0, true),
            ("Komb.", 18.0, true),
        ],
        &rows,
    );

    d.page();
    d.subheading("Priestorové diagramy vnútorných síl a deformácií");
    d.para(
        "Hodnoty vynesené kolmo na os prútu (sily v rovine, v ktorej pôsobia; posuny v smere \
         osi, ku ktorej patria), v každom bode prútu hodnota s najväčšou absolútnou veľkosťou \
         zo všetkých kombinácií. Pri každom prvku je napísaná jeho extrémna hodnota.",
        2.5,
    );
    for q in Quantity::ALL {
        diagram(&mut d, r, q, 112.0);
    }

    check(&mut d, r, s);
    joints(&mut d, r, s);
    plates(&mut d, r);

    d.page();
    d.heading("6. Sily do základov – podklad pre kotvenie");
    d.para(
        "Sila päty stĺpa na základ v globálnych osiach (x, y vodorovne, N zvislo: ťah + = päta \
         ťahá kotvy, tlak −). Pre každú podperu kombinácia s najväčším ťahom, najväčším tlakom a \
         najväčším šmykom – zadanie pre Hilti PROFIS (osi kotevnej platne natočiť podľa stĺpa).",
        2.5,
    );
    let mut rows = vec![];
    for (k, sp) in r.supports.iter().enumerate() {
        let Some(f) = r.feet.get(k) else { continue };
        let p = r.fe.nodes[sp.node].p;
        let head = format!(
            "{} {} [{}; {}]",
            sp.name,
            r.bars[sp.bar].mark,
            num(p.x, 2),
            num(p.y, 2)
        );
        for (what, ff) in [
            ("max. ťah", f.tension),
            ("max. tlak", f.compression),
            ("max. šmyk", f.shear),
        ] {
            let Some(ff) = ff else { continue };
            rows.push(vec![
                if what == "max. ťah" {
                    head.clone()
                } else {
                    String::new()
                },
                what.into(),
                num(ff.n, 2),
                num(ff.vx, 2),
                num(ff.vy, 2),
                num(ff.mx, 2),
                num(ff.my, 2),
                num(ff.mz, 2),
                format!("{}", ff.combo + 1),
            ]);
        }
    }
    d.table(
        &[
            ("Podpera", 38.0, false),
            ("", 17.0, false),
            ("N [kN]", 16.0, true),
            ("Vx [kN]", 16.0, true),
            ("Vy [kN]", 16.0, true),
            ("Mx", 14.0, true),
            ("My", 14.0, true),
            ("Mz", 14.0, true),
            ("Komb.", 15.0, true),
        ],
        &rows,
    );
    d.subheading("Zvislé reakcie od zaťažovacích stavov (charakteristické, tlak na základ +) [kN]");
    let mut cols: Vec<(String, f64, bool)> = vec![("Podpera".into(), 20.0, false)];
    let shown: Vec<usize> = (0..r.cases.len()).take(9).collect();
    for &i in &shown {
        cols.push((r.cases[i].mark.clone(), 16.0, true));
    }
    let cols_ref: Vec<(&str, f64, bool)> = cols.iter().map(|c| (c.0.as_str(), c.1, c.2)).collect();
    let rows: Vec<Vec<String>> = r
        .supports
        .iter()
        .enumerate()
        .map(|(k, sp)| {
            let mut v = vec![sp.name.clone()];
            for &i in &shown {
                v.push(num(
                    r.feet
                        .get(k)
                        .and_then(|f| f.per_case.get(i).copied())
                        .unwrap_or(0.0),
                    2,
                ));
            }
            v
        })
        .collect();
    d.table(&cols_ref, &rows);
    if r.cases.len() > shown.len() {
        d.para(
            &format!(
                "Ďalších {} zaťažovacích stavov vetra je v okne výpočtu.",
                r.cases.len() - shown.len()
            ),
            2.4,
        );
    }

    d.heading("7. Čo výpočet zatiaľ neobsahuje");
    d.para(
        "• Klopenie U profilov (Mcr norma neuvádza), vzper skrútením U profilov v tlaku \
         (8.3.1.4), uholníky v tlaku a ohybe (vzper k osi v), únosnosti styčníkov dutých \
         profilov (STN EN 1993-1-8, 7.4–7.7), čelných dosiek v ohybe, pätiek bez zadanej \
         pätnej dosky, závitov tiahel a napínačov, únavy (kap. 10, statické zaťaženie).",
        2.6,
    );
    d.para(
        "• Kotvy v betóne podľa STN EN 1992-4 (vytrhnutie kužeľa, pretlačenie) – sily vyššie sú \
         podklad pre Hilti PROFIS; základ (únosnosť zeminy) sa posudzuje v statike základov.",
        2.6,
    );
    if !(s.wind && s.canopy) {
        d.para(
            "• Vietor na steny a výplne a súčinitele pre prístrešky (STN EN 1991-1-4, 7.3, 7.4) – \
             na strechu je použitá zvislá zložka tlaku podľa tab. 7.2/NA–7.5/NA.",
            2.6,
        );
    }
    for w in &r.waits {
        d.para(&format!("• {w}"), 2.6);
    }
    sources(&mut d, r);
    let _ = (LEFT, RIGHT);
    d.write()
}

/// Where a section's values come from, by its product standard: no maker
/// named in an output (George 2026-12-15, public procurement), the
/// maker's table kept only as the data's source.
fn section_source(s: &creabim_core::framing::SectionData) -> String {
    use creabim_core::framing::Shape;
    match s.shape {
        Shape::Hollow if s.hot_finished => "tabuľka podľa EN 10210-2".into(),
        Shape::Hollow => "tabuľka podľa EN 10219-2".into(),
        Shape::I | Shape::U => "tabuľka podľa EN 10365".into(),
        Shape::L => "tabuľka podľa EN 10056-1".into(),
        _ => s.source.to_string(),
    }
}

/// The members' check by STN EN 1993-1-1:2024.
fn check(d: &mut Doc, r: &SteelFrame, s: &Settings) {
    if r.checks.is_empty() {
        return;
    }
    d.page();
    d.heading("5. Posúdenie prvkov – STN EN 1993-1-1:2024");
    d.para(
        "Posúdenie podľa STN EN 1993-1-1:2024 (2. generácia Eurokódov) s národnou prílohou NA. \
         NA určuje len postup a) v 5.2.1(1) a vlastnú frekvenciu v 9.2(2)B, ostatné parametre sú \
         odporúčané hodnoty normy (γM0 = γM1 = 1,00 pri fy podľa výrobkovej normy). Zaťaženia a kombinácie sú podľa STN EN 1990 a STN EN 1991 \
         (1. generácia, s NA) – kombinácia generácií je zvolená vedome, do vydania 2. generácie \
         EN 1990/1991.",
        2.6,
    );
    d.para(
        "Odolnosť prierezov 8.2 (ťah, tlak, šmyk s krútením 8.2.6–8.2.7, ohyb s osovou silou \
         okolo oboch osí 8.2.9.1(6) a (9), trieda 3 pružne 8.2.9.2; trieda podľa tab. 7.3 pre \
         stav v každom bode). Vzper 8.3.1 (krivky tab. 8.2, 8.3) a ohyb s tlakom 8.3.3 \
         (vzorce 8.88, 8.89, faktory tab. 8.7–8.9, χLT = 1 – duté prierezy nie sú náchylné na \
         klopenie, 8.3.2.1(2)). Vzperná dĺžka Lcr = dĺžka prvku medzi stĺpmi / koncami (β = 1,0, \
         strata stability bez naklonenia – naklonenie je zahrnuté v globálnej analýze).",
        2.6,
    );
    d.para(
        if s.flange_held {
            "Valcované I, H, U profily: trieda pásnic podľa tab. 7.4, šmyková plocha 8.2.6(3) a)–c) \
             (I/H najviac teoretická podľa NA.5.10.1), ohyb s osovou silou I/H 8.2.9.1 (MN,y,Rd, \
             MN,z,Rd; MN,y,Rd najviac podľa presných vzťahov NA.5.7.5/5.7.6), U lineárne. Tlačené pásnice nosníkov \
             sú podľa zadania podopreté zboku (väznice, záklop) – klopenie sa neposudzuje \
             (8.3.2.1(2)), interakcia podľa tab. 8.7. Uholníky len v ťahu (tab. 7.5)."
        } else {
            "Valcované I, H, U profily: trieda pásnic podľa tab. 7.4, šmyková plocha 8.2.6(3) a)–c) \
             (I/H najviac teoretická podľa NA.5.10.1), ohyb s osovou silou I/H 8.2.9.1 (MN,y,Rd, \
             MN,z,Rd; MN,y,Rd najviac podľa presných vzťahov NA.5.7.5/5.7.6), U lineárne. Klopenie I/H \
             zjednodušenou metódou 8.3.2.4 (ekvivalentná tlačená pásnica Af + Aw/2, krivka c, kc \
             tab. 8.6) na dĺžke medzi stĺpmi / koncami s vidlicovým podopretím; χLT = χc,z \
             vo vzorcoch 8.88, 8.89 s kzy podľa tab. 8.8. Konzoly I/H a U v ohybe sa na klopenie \
             neposudzujú. Uholníky len v ťahu (tab. 7.5)."
        },
        2.6,
    );
    if let Some(a) = &r.analysis {
        let alpha = a.alpha_min.map_or("—".into(), |v| num(v, 2));
        let combo = r.combos.get(a.alpha_combo).map_or(String::new(), |c| {
            format!(" (kombinácia {}: {})", a.alpha_combo + 1, c.name)
        });
        d.para(&format!("Najmenšie αcr = {alpha}{combo}."), 2.6);
        let method = if a.ksw > 1.0 {
            format!(
                "analýza 1. rádu, vodorovné zaťaženia a imperfekcia zväčšené ksw = 1/(1 − 1/αcr) ≤ {} (7.2.1(12)B)",
                num(a.ksw, 2)
            )
        } else if a.ns_ok {
            "M1 – analýza 1. rádu (αcr ≥ k0, 7.2.2(5))".into()
        } else {
            "M2 – analýza 1. rádu s imperfekciou naklonením (7.2.2(6))".into()
        };
        d.para(&format!("Metóda: {method}."), 2.6);
        if a.phi > 0.0 {
            d.para(
                &format!(
                    "Imperfekcia naklonením (7.3.2): φ = φ0·αh·αm, αh = {}, αm = {} (H = {} m, m = {}); \
                     φ0 = 1/200 pre plastické posúdenie (φ = 1/{}), φ0 = 1/400 pre pružné posúdenie prvkov \
                     triedy 3 (φ = 1/{}); ako sily φ·NEd v hlave a päte stĺpov, v {} kombináciách \
                     s FH,d < 0,15 FV,d, v smeroch ±x a ±y, v každom zvlášť.",
                    num(a.alpha_h, 2),
                    num(a.alpha_m, 2),
                    num(a.h, 2),
                    a.m,
                    (1.0 / a.phi).round(),
                    (1.0 / a.phi_el.max(1e-12)).round(),
                    a.with_imperf
                ),
                2.6,
            );
        }
    }
    d.pair(
        "Duté prierezy:",
        "krivka podľa prierezu (tab. 8.3): za studena EN 10219 c, za tepla EN 10210",
    );
    d.pair(
        "Návrh prierezu:",
        &format!(
            "ponuka katalógu; duté prierezy so stenou aspoň {} mm",
            num(s.min_wall, 1)
        ),
    );
    d.pair(
        "Priehyb:",
        &s.defl_limit.map_or(
            "limit norma neuvádza (9.2) – len vypísaný v kap. 4".into(),
            |x| format!("limit L/{} dohodnutý pre projekt (9.2)", x.round()),
        ),
    );
    let mut rows = vec![];
    for (b, c) in r.bars.iter().zip(&r.checks) {
        let Some(c) = c else { continue };
        let pct = |v: f64| {
            if v.is_finite() {
                format!("{} %", (v * 100.0).round())
            } else {
                "—".into()
            }
        };
        if c.verdict == steelframe::Verdict::NotChecked {
            rows.push(vec![
                b.mark.clone(),
                b.section.name.clone(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                c.note.clone(),
                String::new(),
            ]);
            continue;
        }
        let lcr = c.lcr.iter().fold(0.0f64, |a, v| a.max(*v));
        rows.push(vec![
            b.mark.clone(),
            b.section.name.clone(),
            if b.role == Role::TieRod {
                "—".into()
            } else {
                format!("{}", c.class)
            },
            if b.role == Role::TieRod {
                "—".into()
            } else {
                num(lcr, 2)
            },
            pct(c.section),
            c.member.map_or("—".into(), pct),
            format!(" {} {}", pct(c.util), c.what),
            c.verdict.short().into(),
            c.proposal
                .as_ref()
                .map_or(String::new(), |(n, u)| format!("{n} ({})", pct(*u))),
        ]);
    }
    d.table(
        &[
            ("Ozn.", 13.0, false),
            ("Prierez", 25.0, false),
            ("Trieda", 11.0, true),
            ("Lcr [m]", 14.0, true),
            ("Prierez", 14.0, true),
            ("Prút", 11.0, true),
            ("Rozhoduje", 31.0, false),
            ("Výsledok", 28.0, false),
            ("Najľahší vyhovujúci", 34.0, false),
        ],
        &rows,
    );
    d.para(
        "Využitie: prierez = najväčšie z kritérií 8.2 v bodoch prvku, prút = vzper a ohyb s tlakom \
         8.3; rozhoduje najväčšie zo všetkých kombinácií MSÚ. Najľahší vyhovujúci = najľahší \
         prierez rovnakého druhu z ponuky, ktorý vyhovie s tými istými vnútornými silami \
         – po zmene prierezu treba výpočet zopakovať (zmení sa vlastná tiaž, tuhosť, αcr a \
         rozdelenie síl) a overiť spoje a kotvenie.",
        2.4,
    );
    // tie rods (George 2026-12-19)
    let ties: Vec<(&steelframe::Bar, &steelframe::BarCheck)> = r
        .bars
        .iter()
        .zip(&r.checks)
        .filter(|(b, _)| b.role == Role::TieRod)
        .filter_map(|(b, c)| c.as_ref().map(|c| (b, c)))
        .collect();
    if !ties.is_empty() {
        d.subheading("Tiahlá");
        d.para(
            "Tiahlo = prefabrikovaný systém tiahiel s európskym technickým posúdením (EAD \
             200032-00-0602): tyč so závitom, vidlicové hlavy s čapmi na styčníkových plechoch, \
             prípadne spojky. Návrhová únosnosť celého systému v ťahu Ft,Rd = min(A·fy,k/γM0; \
             0,9·As·fu,k/γM2) podľa STN EN 1993-1-1 a STN EN 1993-1-8, γM0 = 1,00, γM2 = 1,25, \
             hodnoty z posúdenia systému. Posudzuje sa najväčší ťah z kombinácií MSÚ NEd ≤ Ft,Rd; \
             tiahlo prenáša len ťah, nesmie byť namáhané ohybom a nie je určené na únavové \
             namáhanie. Najmenšia dĺžka systému: vidlicové hlavy naskrutkované na koniec \
             rektifikácie a každý kus tyče aspoň dva závity dlhý.",
            2.4,
        );
        // tie rods alike said once, their marks together
        let mut said: Vec<(String, Vec<String>)> = vec![];
        for (b, c) in ties {
            if c.note.is_empty() {
                continue;
            }
            let what = format!("{} {}: {}", b.section.name, b.grade, c.note);
            match said.iter_mut().find(|x| x.0 == what) {
                Some(x) => x.1.push(b.mark.clone()),
                None => said.push((what, vec![b.mark.clone()])),
            }
        }
        for (what, marks) in said {
            d.para(&format!("• {} {}", marks.join(", "), what), 2.4);
        }
    }
}

/// The welds at the members' ends and the base plates' friction by STN
/// EN 1993-1-8.
fn joints(d: &mut Doc, r: &SteelFrame, s: &Settings) {
    if r.welds.is_empty() && r.base.is_empty() {
        return;
    }
    d.page();
    d.heading("5a. Posúdenie spojov – STN EN 1993-1-8");
    d.para(
        "Podľa textu EN 1993-1-8:2005 bez národnej prílohy – národne voliteľné parametre (γM) sú \
         odporúčané hodnoty EN, SK NA neoverená. Kútový zvar po celom obvode konca každého dutého \
         prvku, ktorý sa stýka s iným prvkom alebo pätkou: zjednodušená metóda 4.5.3.3 – výslednica \
         síl na jednotku dĺžky Fw,Ed ≤ Fw,Rd = fvw,d·a, fvw,d = fu/(√3·βw·γM2) (4.4); fu a βw \
         slabšej spájanej časti (4.5.3.2(6), (7)). Zvar leží na obryse prvku (účinná hrúbka v \
         koreni, 4.5.3.2(3)), započítané len rovné strany – zaoblené rohy profilu tvarovaného za \
         studena nie (na strane bezpečnosti). Sily na konci prvku zo všetkých kombinácií MSÚ: \
         normálová zložka od N, My, Mz na koncoch strán, šmyk Vz po stranách v smere h, Vy po \
         stranách v smere b, krútenie q = Mt/(2·b·h). Potrebné a = najmenšia celá hrúbka, ktorá \
         vyhovie (≥ 3 mm, 4.5.2(2)); a plnej únosnosti = zvar rovnako únosný ako stena prvku \
         t·fy/γM0 (odporúčanie 7.3.1(4) pre styčníky dutých profilov).",
        2.6,
    );
    let pct = |v: f64| {
        if v.is_finite() {
            format!("{} %", (v * 100.0).round())
        } else {
            "—".into()
        }
    };
    if !r.welds.is_empty() {
        d.pair("Hrúbka zvarov a:", &format!("{} mm", num(s.weld_a, 0)));
        d.pair(
            "Jednotky:",
            "fvw,d MPa; Fw,Ed a Fw,Rd kN/m; (k.) = kombinácia",
        );
        let rows: Vec<Vec<String>> = r
            .welds
            .iter()
            .map(|w| {
                let b = &r.bars[w.bar];
                vec![
                    format!("{} {}", b.mark, if w.end == 0 { "zač." } else { "kon." }),
                    w.joint.clone(),
                    num(w.fvwd, 1),
                    num(w.fw_ed, 1),
                    num(w.fw_rd, 1),
                    format!("{} ({})", pct(w.util), w.combo + 1),
                    format!("{} mm", num(w.a_need, 0)),
                    format!("{} mm", num(w.a_full, 1)),
                ]
            })
            .collect();
        d.table(
            &[
                ("Prvok", 22.0, false),
                ("Spoj s", 52.0, false),
                ("fvw,d", 13.0, true),
                ("Fw,Ed", 15.0, true),
                ("Fw,Rd", 15.0, true),
                ("Využitie (k.)", 23.0, true),
                ("Potr. a", 14.0, true),
                ("a pln. ún.", 16.0, true),
            ],
            &rows,
        );
        for w in r.welds.iter().filter(|w| !w.note.is_empty()) {
            d.para(&format!("• {}: {}", r.bars[w.bar].mark, w.note), 2.4);
        }
    }
    if !r.base.is_empty() {
        d.subheading("Trenie pod pätkou (6.2.2(6))");
        d.para(
            "Ff,Rd = Cf,d·Nc,Ed (6.1), pri ťahu v stĺpe Ff,Rd = 0. Ak trenie nestačí, šmyk musia \
             preniesť kotvy (posúdenie kotiev podľa STN EN 1992-4, napr. Hilti PROFIS) alebo \
             zarážka (6.2.2(5)).",
            2.4,
        );
        let rows: Vec<Vec<String>> = r
            .base
            .iter()
            .map(|b| {
                let sp = &r.supports[b.support];
                vec![
                    format!("{} {}", sp.name, r.bars[sp.bar].mark),
                    num(b.cf, 2),
                    num(b.n, 2),
                    num(b.v, 2),
                    num(b.ff, 2),
                    format!("{} ({})", pct(b.util), b.combo + 1),
                    if b.util <= 1.0 {
                        "trenie stačí".into()
                    } else {
                        "šmyk prenesú kotvy".into()
                    },
                ]
            })
            .collect();
        d.table(
            &[
                ("Podpera", 30.0, false),
                ("Cf,d", 12.0, true),
                ("N [kN]", 16.0, true),
                ("V [kN]", 16.0, true),
                ("Ff,Rd [kN]", 18.0, true),
                ("V/Ff,Rd (komb.)", 24.0, true),
                ("Výsledok", 38.0, false),
            ],
            &rows,
        );
    }
}

/// The base plates with anchors (STN EN 1993-1-8, 6.2.8, 6.3.4,
/// 5.2.2.5; a plate cast into a slab as a pocket, STN EN 1992-1-1
/// 10.9.6.3).
fn plates(d: &mut Doc, r: &SteelFrame) {
    use creabim_services::basecheck::Class;
    if r.bases.is_empty() {
        return;
    }
    d.heading("5b. Pätky stĺpov – STN EN 1993-1-8");
    d.para(
        "Pätka sa modeluje ekvivalentnými T-prierezmi: tlak pod pásnicou (6.2.5, 6.2.6.9), ťah \
         pätnej dosky s kotvami (6.2.6.11, tab. 6.6, tab. 6.2), únosnosť Mj,Rd pri danej N \
         (6.2.8.3, tab. 6.7), počiatočná tuhosť Sj,ini (6.3.4, tab. 6.12). Tuhá pätka \
         (Sj,ini ≥ 30·E·Ic/Lc, 5.2.2.5(2)) je v ráme votknutá, polotuhá je pružina s tuhosťou \
         podľa 5.1.2 (Sj,ini, pri M > 2/3·Mj,Rd Sj,ini/η), najmenšou zo všetkých kombinácií MSÚ.",
        2.4,
    );
    for (bi, c) in &r.bases {
        let b = &r.bars[*bi];
        let sp = r.supports.iter().find(|s| s.bar == *bi);
        d.subheading(&format!(
            "{} {} – {}",
            sp.map_or("", |s| s.name.as_str()),
            b.mark,
            c.plate.describe()
        ));
        for i in &c.info {
            d.para(i, 2.4);
        }
        for (k, a) in c.axes.iter().enumerate() {
            let plane = if k == 0 { "y" } else { "z" };
            let class = a.class.sk();
            match (&a.side, a.pocket) {
                (_, Some(_)) => d.para(&format!("Rovina {plane}: {class} – {}", a.why), 2.4),
                (Some(sd), None) => {
                    d.para(
                        &format!(
                            "Rovina {plane}: Sj,ini = {} kNm/rad {} 30·E·Ic/Lc = {} kNm/rad: {class}",
                            num(a.sj_pure, 0),
                            if a.class == Class::Rigid { "≥" } else { "<" },
                            num(a.rigid_limit, 0)
                        ),
                        2.4,
                    );
                    for h in &sd.how {
                        d.para(&format!("  {h}"), 2.4);
                    }
                }
                (None, None) => d.para(&format!("Rovina {plane}: {class} – {}", a.why), 2.4),
            }
        }
        for l in &c.lines {
            let u = if l.util.is_finite() {
                format!("{} %", num(l.util * 100.0, 0))
            } else if l.ok {
                "vyhovuje".into()
            } else {
                "nevyhovuje".into()
            };
            d.para(
                &format!(
                    "• {}: {} | {} | využitie {u}{}",
                    l.what,
                    l.ed,
                    l.rd,
                    if l.ok { "" } else { " – NEVYHOVUJE" }
                ),
                2.6,
            );
        }
        for n in &c.notes {
            d.para(&format!("• {n}"), 2.4);
        }
        if !c.missing.is_empty() {
            d.para(
                &format!("• V tabuľkách chýba: {}", c.missing.join(", ")),
                2.4,
            );
        }
    }
}

/// Where each norm value came from, as the tables name it.
fn sources(d: &mut Doc, r: &SteelFrame) {
    if r.sources.is_empty() {
        return;
    }
    d.heading("8. Zdroje hodnôt");
    for src in &r.sources {
        d.para(&format!("• {src}"), 2.4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_services::{statics, steelframe};

    /// The sample shelter prints; CREABIM_STEEL_TSV (several paths joined
    /// by ';') gives the private norm tables, CREABIM_STEEL_PDF keeps it.
    #[test]
    fn the_sample_shelter_prints() {
        // CREABIM_STEEL_WHICH=bosaniho: George's shelter (PD 11/2023)
        let bos = std::env::var("CREABIM_STEEL_WHICH").is_ok_and(|w| w == "bosaniho");
        let m = if bos {
            steelframe::bosaniho_shelter()
        } else {
            steelframe::sample_shelter(4, 1.5, 4.0, 2.6, 2.2)
        };
        let mut tables: Vec<ParamTable> = std::env::var("CREABIM_STEEL_TSV")
            .ok()
            .map(|ps| {
                ps.split(';')
                    .filter_map(|p| std::fs::read_to_string(p).ok())
                    .flat_map(|t| creabim_core::fireparams::parse(&t))
                    .collect()
            })
            .unwrap_or_default();
        for t in statics::template() {
            if !tables.iter().any(|x| x.id == t.id) {
                tables.push(t);
            }
        }
        let ss = statics::Settings {
            snow_zone: "2".into(),
            wind_zone: "2".into(),
            terrain: "III".into(),
            altitude: Some(if bos { 204.0 } else { 150.0 }),
            ..Default::default()
        };
        let s = steelframe::Settings {
            // the engineer's 0,3 kN/m on the rafters at 1,375 m
            roof_g: Some(if bos { 0.3 / 1.375 } else { 0.2 }),
            // PD 11/2023: galvanised mesh 30/30/3 in every wall
            mesh: bos.then_some((30.0, 3.0)),
            ..Default::default()
        };
        let r = steelframe::calc(&m, &ss, &s, &tables);
        if std::env::var("CREABIM_STEEL_PRINT").is_ok() {
            println!("wind: {}", r.roof.wind_note);
            for n in r.notes.iter().chain(&r.waits) {
                println!("note: {n}");
            }
            for c in &r.cases {
                println!("case {} {}: {:.2?}", c.mark, c.name, c.total);
            }
            for (sp, f) in r.supports.iter().zip(&r.feet) {
                let p = r.fe.nodes[sp.node].p;
                let g = |x: &Option<steelframe::FootForce>| {
                    x.as_ref().map_or(String::new(), |x| {
                        format!(
                            "N {:6.2} Vx {:5.2} Vy {:5.2} V {:5.2} [{}]",
                            x.n,
                            x.vx,
                            x.vy,
                            x.v(),
                            x.combo
                        )
                    })
                };
                println!(
                    "{} ({:.2},{:.2}) tah {} | tlak {} | V {}",
                    sp.name,
                    p.x,
                    p.y,
                    g(&f.tension),
                    g(&f.compression),
                    g(&f.shear)
                );
            }
            if let Some(a) = &r.analysis {
                println!("analysis: {a:?}");
            }
            println!("combos {}", r.combos.len());
            for (b, c) in r.bars.iter().zip(&r.checks) {
                if let Some(c) = c {
                    println!(
                        "{} {} {}: cl {} u {:.3} {} [{}] sec {:.3} mem {:?} lcr {:?} {} {:?} {}",
                        b.mark,
                        b.role.label(),
                        b.section.name,
                        c.class,
                        c.util,
                        c.what,
                        r.combos.get(c.combo).map_or("", |x| x.name.as_str()),
                        c.section,
                        c.member,
                        c.lcr,
                        c.verdict.label(),
                        c.proposal,
                        c.note
                    );
                }
            }
        }
        let face = crate::font::DrawingFont::parse(epaint_default_fonts::UBUNTU_LIGHT.to_vec());
        let setup = crate::font::TextSetup {
            font: face.map(std::sync::Arc::new),
            stretch: 1.0,
        };
        let name = if bos {
            "Kontajnerové stojisko, Bošániho ulica, Bratislava (PD 11/2023)"
        } else {
            "Vzor – kontajnerové stojisko"
        };
        let bytes = pdf_with(&r, &s, &tables, name, setup);
        assert!(bytes.starts_with(b"%PDF"));
        if let Ok(path) = std::env::var("CREABIM_STEEL_PDF") {
            std::fs::write(path, &bytes).unwrap();
        }
    }
}
