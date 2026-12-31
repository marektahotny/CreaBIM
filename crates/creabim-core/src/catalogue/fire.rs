//! Fire protection (George 2026-12-15: "dopln do kniznice typy rucnych
//! hasiacich pristrojov a hadicovych navijakov"): portable fire
//! extinguishers, hose reels and a wall hydrant, each one maker's product
//! with the figures its data sheet prints (rating, agent, size, hose), so
//! the fire safety check counts their fire units, how far their hoses
//! reach and how high they hang.
//!
//! Sources, read 2026-12-15:
//! - ČERVINKA (Červinka Fire Group, CZ), product pages and data sheets on
//!   hasicitechnika.com: extinguishers P2 Če EURO (0370), P6 Če (0004),
//!   P6 Če 2 (0213), S2 Če (0007), S5 Če (0006), V9 Če (0009), F6 UNIEX
//!   (0468) — "rozmery" width × height, mm; hydrant systems D19 (0119G),
//!   D25 (0125G), D33 (0119P) — cabinet h × w × d, mm.
//! - SUPRON (PL), wall hydrant S-52-C220-P-3000 (Onninen data): cabinet
//!   520 × 390 × 180 mm, lay-flat hose C52 20 m, PN-EN 671-2.
//!
//! George 2026-12-15: "daj aj nejake jednoduche 3D": an extinguisher
//! is its cylinder, neck, valve head with its lever, the hose down its
//! side and the wall bracket, within the data sheet's width and height;
//! a hose system its cabinet with the door, a window onto the hose and a
//! handle. The plan symbols are the
//! fire protection legend's (George's "Legenda grafických značiek
//! požiarnej ochrany", pbs/znacky-po): a triangle on a base line with the
//! agent's mark in it (powder a solid square, water a crossed circle,
//! CO2 a solid triangle, foam a solid circle) and a half circle on a base
//! line with a crossed circle in it for a hose system.
//!
//! Where they hang is the designer's: placed, an extinguisher's top (its
//! handle) is 1.40 m above the floor and a hose cabinet's top 1.30 m;
//! the fire safety check checks what is drawn (vyhl. 347/2022 § 6 ods. 9:
//! the handle at most 1.5 m; vyhl. 699/2004 § 12 ods. 6: the valve at
//! most 1.3 m).

use super::{cuboid, cylinder, look, v2, Build, Look};
use crate::objects::{
    CatalogueObject, FireAgent, FireEquipment, FireKind, Mount, ObjectCategory, SymbolItem,
};
use crate::Hatch;
use glam::DVec2;

/// An extinguisher's data sheet: code, name, agent, amount (kg, l),
/// rating, width and height (m), total weight (kg, 0 not printed), the
/// maker's product code.
struct Ext {
    key: &'static str,
    name: &'static str,
    agent: FireAgent,
    amount: f64,
    rating: &'static str,
    w: f64,
    h: f64,
    kg: f64,
    code: &'static str,
}

const EXTINGUISHERS: [Ext; 7] = [
    Ext {
        key: "php-p2-ce-euro",
        name: "ČERVINKA P2 Če EURO",
        agent: FireAgent::Powder,
        amount: 2.0,
        rating: "13A 89B C",
        w: 0.125,
        h: 0.370,
        kg: 3.65,
        code: "0370",
    },
    Ext {
        key: "php-p6-ce",
        name: "ČERVINKA P6 Če",
        agent: FireAgent::Powder,
        amount: 6.0,
        rating: "21A 113B C",
        w: 0.190,
        h: 0.530,
        kg: 9.45,
        code: "0004",
    },
    Ext {
        key: "php-p6-ce-2",
        name: "ČERVINKA P6 Če 2",
        agent: FireAgent::Powder,
        amount: 6.0,
        rating: "34A 183B C",
        w: 0.190,
        h: 0.530,
        kg: 9.45,
        code: "0213",
    },
    Ext {
        key: "php-s2-ce",
        name: "ČERVINKA S2 Če",
        agent: FireAgent::Co2,
        amount: 2.0,
        rating: "21B",
        w: 0.270,
        h: 0.475,
        kg: 6.25,
        code: "0007",
    },
    Ext {
        key: "php-s5-ce",
        name: "ČERVINKA S5 Če",
        agent: FireAgent::Co2,
        amount: 5.0,
        rating: "70B",
        w: 0.185,
        h: 0.750,
        kg: 13.15,
        code: "0006",
    },
    Ext {
        key: "php-v9-ce",
        name: "ČERVINKA V9 Če",
        agent: FireAgent::Water,
        amount: 9.0,
        rating: "13A",
        w: 0.210,
        h: 0.622,
        kg: 14.0,
        code: "0009",
    },
    Ext {
        key: "php-f6-uniex",
        name: "ČERVINKA F6 UNIEX",
        agent: FireAgent::Foam,
        amount: 6.0,
        rating: "21A 144B",
        w: 0.185,
        h: 0.530,
        kg: 0.0,
        code: "0468",
    },
];

/// A hose system's data: key, name, kind, hose Ø mm and length m,
/// cabinet width, height and depth (m), weight (kg), source.
struct Hose {
    key: &'static str,
    name: &'static str,
    kind: FireKind,
    hose_mm: f64,
    hose_m: f64,
    w: f64,
    h: f64,
    d: f64,
    kg: f64,
    source: &'static str,
}

const HOSES: [Hose; 4] = [
    Hose {
        key: "navijak-d19-cervinka",
        name: "ČERVINKA hydrantový systém D19/30",
        kind: FireKind::HoseReel,
        hose_mm: 19.0,
        hose_m: 30.0,
        w: 0.650,
        h: 0.650,
        d: 0.175,
        kg: 26.0,
        source: "ČERVINKA, hydrantový systém D19, kód 0119G (hasicitechnika.com, 2026-12-15): skriňa 650 × 650 × 175 mm (v × š × h), tvarovo stála hadica 19 mm, 30 m, EN 671-1:2012",
    },
    Hose {
        key: "navijak-d25-cervinka",
        name: "ČERVINKA hydrantový systém D25/30",
        kind: FireKind::HoseReel,
        hose_mm: 25.0,
        hose_m: 30.0,
        w: 0.650,
        h: 0.650,
        d: 0.285,
        kg: 31.0,
        source: "ČERVINKA, hydrantový systém D25, kód 0125G (hasicitechnika.com, 2026-12-15): skriňa 650 × 650 × 285 mm (v × š × h, tabuľka parametrov; popis uvádza plechovú skriňu 640 × 640 × 265 mm), tvarovo stála hadica 25 mm, 30 m, EN 671-1:2012",
    },
    Hose {
        key: "navijak-d33-cervinka",
        name: "ČERVINKA hydrantový systém D33/30",
        kind: FireKind::HoseReel,
        hose_mm: 33.0,
        hose_m: 30.0,
        w: 0.760,
        h: 0.760,
        d: 0.270,
        kg: 45.0,
        source: "ČERVINKA, hydrantový systém D33, kód 0119P (hasicitechnika.com, 2026-12-15): skriňa 760 × 760 × 270 mm (v × š × h), tvarovo stála hadica 33 mm, 30 m, guľový ventil 33 mm",
    },
    Hose {
        key: "hydrant-c52-supron",
        name: "SUPRON nástenný hydrant C52/20 S-52-C220-P-3000",
        kind: FireKind::WallHydrant,
        hose_mm: 52.0,
        hose_m: 20.0,
        w: 0.390,
        h: 0.520,
        d: 0.180,
        kg: 13.0,
        source: "SUPRON, hydrant DN52 závesný s kolískou S-52-C220-P-3000 (Onninen, index CDF678, 2026-12-15): skriňa v 520, š 390, h 180 mm, plochá hadica 52 mm, 20 m, prúdnica PWh-52, PN-EN 671-2",
    },
];

/// Where the plan symbols of fire protection hang their top: an
/// extinguisher's handle and a hose cabinet's top above the floor, m.
pub const EXTINGUISHER_TOP: f64 = 1.40;
pub const HOSE_TOP: f64 = 1.30;

fn red() -> Look {
    look(
        "Fire equipment, red RAL 3000",
        "metal",
        Hatch::Empty,
        [175, 30, 36],
        0.4,
    )
}

fn black() -> Look {
    look(
        "Fittings, black",
        "plastic",
        Hatch::Empty,
        [30, 30, 30],
        0.6,
    )
}

fn steel() -> Look {
    look(
        "Steel, galvanised",
        "metal",
        Hatch::Empty,
        [170, 172, 175],
        0.4,
    )
}

fn glass() -> Look {
    look("Glass", "glass", Hatch::Empty, [215, 230, 235], 0.05)
}

fn circle(c: DVec2, r: f64) -> Vec<DVec2> {
    (0..20)
        .map(|i| {
            let a = i as f64 / 20.0 * std::f64::consts::TAU;
            c + DVec2::new(a.cos(), a.sin()) * r
        })
        .collect()
}

/// A crossed circle at `c`, radius `r`.
fn crossed(s: &mut Vec<SymbolItem>, c: DVec2, r: f64) {
    s.push(SymbolItem::Loop(circle(c, r)));
    let k = r * std::f64::consts::FRAC_1_SQRT_2;
    s.push(SymbolItem::Line(c + v2(-k, -k), c + v2(k, k)));
    s.push(SymbolItem::Line(c + v2(-k, k), c + v2(k, -k)));
}

/// The legend's symbol of a portable extinguisher with `agent`: a
/// triangle standing on a base line along the wall, the agent's mark in
/// it, out from the wall (−y).
pub fn extinguisher_symbol(agent: FireAgent) -> Vec<SymbolItem> {
    let mut s = vec![
        SymbolItem::Line(v2(-0.25, 0.0), v2(0.25, 0.0)),
        SymbolItem::Loop(vec![v2(-0.2, 0.0), v2(0.0, -0.38), v2(0.2, 0.0)]),
    ];
    let c = v2(0.0, -0.12);
    let r = 0.065;
    match agent {
        FireAgent::Powder => s.push(SymbolItem::Fill(vec![
            c + v2(-r, -r),
            c + v2(r, -r),
            c + v2(r, r),
            c + v2(-r, r),
        ])),
        FireAgent::Water => crossed(&mut s, c, r),
        FireAgent::Co2 => s.push(SymbolItem::Fill(vec![
            c + v2(-r, r * 0.9),
            c + v2(r, r * 0.9),
            c + v2(0.0, -r * 1.2),
        ])),
        FireAgent::Foam => s.push(SymbolItem::Fill(circle(c, r))),
    }
    s
}

/// The legend's symbol of a hose system (a hose reel, a wall hydrant): a
/// half circle on a base line along the wall, a crossed circle in it.
pub fn hose_symbol() -> Vec<SymbolItem> {
    let r = 0.25;
    let arc: Vec<DVec2> = (0..=12)
        .map(|i| {
            let a = std::f64::consts::PI + i as f64 / 12.0 * std::f64::consts::PI;
            DVec2::new(a.cos(), a.sin()) * r
        })
        .collect();
    let mut s = vec![SymbolItem::Line(v2(-0.3, 0.0), v2(0.3, 0.0))];
    s.extend(arc.windows(2).map(|w| SymbolItem::Line(w[0], w[1])));
    crossed(&mut s, v2(0.0, -0.11), 0.075);
    s
}

fn extinguisher(e: &Ext) -> CatalogueObject {
    let mut b = Build::new();
    b.at(EXTINGUISHER_TOP - e.h);
    // a simple shape within the data sheet's width and height: the
    // cylinder, its neck, the valve head with its lever, the hose down
    // its side, on the wall
    let (w, h) = (e.w, e.h);
    let rb = 0.42 * w;
    let c = v2(-0.08 * w, -rb - 0.01);
    b.add("Cylinder", red(), cylinder(c, rb, 0.0, 0.80 * h), false);
    b.add(
        "Neck",
        red(),
        cylinder(c, 0.12 * w, 0.80 * h, 0.88 * h),
        false,
    );
    let box3 = |x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64| {
        cuboid(glam::DVec3::new(x0, y0, z0), glam::DVec3::new(x1, y1, z1))
    };
    let (hx, hy) = (0.15 * w, 0.10 * w);
    b.add(
        "Valve head",
        black(),
        box3(c.x - hx, c.x + hx, c.y - hy, c.y + hy, 0.88 * h, 0.95 * h),
        false,
    );
    b.add(
        "Lever",
        black(),
        box3(
            c.x - hx,
            c.x + 0.55 * w,
            c.y - 0.04 * w,
            c.y + 0.04 * w,
            0.95 * h,
            h,
        ),
        false,
    );
    b.add(
        "Hose",
        black(),
        box3(
            w / 2.0 - 0.08 * w,
            w / 2.0,
            c.y - 0.04 * w,
            c.y + 0.04 * w,
            0.35 * h,
            0.90 * h,
        ),
        false,
    );
    b.add(
        "Wall bracket",
        steel(),
        box3(
            c.x - 0.15 * w,
            c.x + 0.15 * w,
            -0.01,
            0.0,
            0.55 * h,
            0.75 * h,
        ),
        false,
    );
    let agent = match e.agent {
        FireAgent::Powder => "prášok",
        FireAgent::Water => "voda",
        FireAgent::Co2 => "CO2",
        FireAgent::Foam => "pena",
    };
    let unit = if matches!(e.agent, FireAgent::Water | FireAgent::Foam) {
        "l"
    } else {
        "kg"
    };
    let amount = format!("{} {unit}", crate::flashing::num(e.amount));
    let weight = if e.kg > 0.0 {
        format!(", celková hmotnosť {} kg", crate::flashing::num(e.kg))
    } else {
        String::new()
    };
    let mut c = b.finish(
        &format!("po/{}", e.key),
        &format!("{} ({agent} {amount}, {})", e.name, e.rating),
        &format!(
            "Prenosný hasiaci prístroj, {agent} {amount}, účinnosť {}, š × v {} × {} mm{weight}",
            e.rating,
            (e.w * 1000.0).round(),
            (e.h * 1000.0).round()
        ),
        ObjectCategory::Fire,
        ("IfcFireSuppressionTerminal", "USERDEFINED"),
        Mount::Wall,
    );
    c.object.symbol = extinguisher_symbol(e.agent);
    c.object.fire = Some(FireEquipment {
        kind: FireKind::Extinguisher,
        agent: e.agent,
        rating: e.rating.into(),
        amount: e.amount,
        hose_mm: 0.0,
        hose_m: 0.0,
    });
    c.source = format!(
        "ČERVINKA, technické údaje {} (kód {}, hasicitechnika.com, 2026-12-15): {agent} {amount}, účinnosť {}, rozmery {} × {} mm{weight}, EN 3",
        e.name.trim_start_matches("ČERVINKA "),
        e.code,
        e.rating,
        (e.w * 1000.0).round(),
        (e.h * 1000.0).round()
    );
    c
}

fn hose(h: &Hose) -> CatalogueObject {
    let mut b = Build::new();
    b.at(HOSE_TOP - h.h);
    // the cabinet, its door a little proud of it with a window onto the
    // hose and a handle
    let p3 = glam::DVec3::new;
    b.add(
        "Cabinet",
        red(),
        cuboid(p3(-h.w / 2.0, -h.d + 0.012, 0.0), p3(h.w / 2.0, 0.0, h.h)),
        false,
    );
    let m = 0.02;
    b.add(
        "Door",
        red(),
        cuboid(
            p3(-h.w / 2.0 + m, -h.d, m),
            p3(h.w / 2.0 - m, -h.d + 0.012, h.h - m),
        ),
        false,
    );
    b.add(
        "Window",
        glass(),
        cuboid(
            p3(-h.w * 0.3, -h.d - 0.002, h.h * 0.3),
            p3(h.w * 0.3, -h.d, h.h * 0.8),
        ),
        false,
    );
    b.add(
        "Handle",
        black(),
        cuboid(
            p3(h.w / 2.0 - 0.08, -h.d - 0.02, h.h * 0.45),
            p3(h.w / 2.0 - 0.05, -h.d, h.h * 0.6),
        ),
        false,
    );
    let (what, ifc) = match h.kind {
        FireKind::WallHydrant => ("Nástenný hydrant s plochou hadicou", "FIREHYDRANT"),
        _ => ("Hadicový navijak s tvarovo stálou hadicou", "HOSEREEL"),
    };
    let mut c = b.finish(
        &format!("po/{}", h.key),
        h.name,
        &format!(
            "{what} {} mm, {} m, skriňa š × v × h {} × {} × {} mm, {} kg",
            crate::flashing::num(h.hose_mm),
            crate::flashing::num(h.hose_m),
            (h.w * 1000.0).round(),
            (h.h * 1000.0).round(),
            (h.d * 1000.0).round(),
            crate::flashing::num(h.kg)
        ),
        ObjectCategory::Fire,
        ("IfcFireSuppressionTerminal", ifc),
        Mount::Wall,
    );
    c.object.symbol = hose_symbol();
    c.object.fire = Some(FireEquipment {
        kind: h.kind,
        agent: FireAgent::Water,
        rating: String::new(),
        amount: 0.0,
        hose_mm: h.hose_mm,
        hose_m: h.hose_m,
    });
    c.source = h.source.into();
    c
}

/// The fire protection starters.
pub fn starters() -> Vec<CatalogueObject> {
    EXTINGUISHERS
        .iter()
        .map(extinguisher)
        .chain(HOSES.iter().map(hose))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_has_its_data_sheet_and_hangs_its_top_where_said() {
        let all = starters();
        assert_eq!(all.len(), 11);
        for c in &all {
            assert!(!c.source.is_empty(), "{}", c.name);
            let f = c.object.fire.as_ref().unwrap();
            let (lo, hi) = c.object.bounds();
            assert!(lo.z.abs() < 1e-9);
            let top = c.object.offset + hi.z;
            let want = if f.is_hose() {
                HOSE_TOP
            } else {
                EXTINGUISHER_TOP
            };
            assert!((top - want).abs() < 1e-9, "{}: {top}", c.name);
            assert_eq!(c.object.category, ObjectCategory::Fire);
        }
        let p6 = all
            .iter()
            .find(|c| c.key == "starter/po/php-p6-ce-2")
            .unwrap();
        let f = p6.object.fire.as_ref().unwrap();
        assert_eq!(f.class_rating('A').as_deref(), Some("34A"));
        assert_eq!(f.class_rating('B').as_deref(), Some("183B"));
        let s5 = all
            .iter()
            .find(|c| c.key == "starter/po/php-s5-ce")
            .unwrap();
        assert_eq!(s5.object.fire.as_ref().unwrap().class_rating('A'), None);
        // the agent's mark: powder a solid square
        assert!(p6
            .object
            .symbol
            .iter()
            .any(|s| matches!(s, SymbolItem::Fill(p) if p.len() == 4)));
    }
}
