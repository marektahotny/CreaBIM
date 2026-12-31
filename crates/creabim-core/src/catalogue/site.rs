//! What stands on the plot where the networks come in: the water meter
//! shaft with its whole meter assembly, sewer inspection chambers (Wavin
//! Tegra 425 and 600), the electricity meter pillar and the gas meter box
//! with its main valve and regulator. Their connections are `Connection
//! <code> DN<n>` parts ([`crate::fixture::part_connectors`]).
//!
//! Object axes as every catalogue object's: x to the right, the front
//! towards −y, the back at y = 0. A shaft's top is at the object's top:
//! it is placed its depth below the level (`offset`), so its lid lies on
//! the ground at ±0.

use super::valvebox::rod;
use super::{cuboid, cylinder, look, metal, prism, squircle, stack, v2, v3, Build, Look};
use crate::objects::{CatalogueObject, Mount, ObjectCategory};
use crate::Hatch;
use glam::{DVec2, DVec3};
use std::borrow::Cow;
use std::f64::consts::TAU;

fn plastic(name: &str, rgb: [u8; 3]) -> Look {
    look(name, "plastic", Hatch::Empty, rgb, 0.6)
}

/// A connection stub at `at` (its top), `r` round.
pub(super) fn connection(b: &mut Build, code: &str, dn: u32, at: DVec3) {
    b.add(
        &format!("Connection {code} DN{dn}"),
        metal("Brass", [196, 160, 92], 0.3),
        cylinder(at.truncate(), 0.012, at.z - 0.02, at.z),
        false,
    );
}

/// A round wall from `r0` to `r1` about `c`, `z0` to `z1`, in `n` staves.
pub(super) fn ring(
    b: &mut Build,
    name: &str,
    l: &Look,
    (c, r0, r1): (DVec2, f64, f64),
    z: (f64, f64),
    n: usize,
) {
    for i in 0..n {
        let (a0, a1) = (TAU * i as f64 / n as f64, TAU * (i + 1) as f64 / n as f64);
        let p = |r: f64, a: f64| c + DVec2::from_angle(a) * r;
        b.add(
            name,
            l.clone(),
            prism(vec![p(r0, a0), p(r1, a0), p(r1, a1), p(r0, a1)], z.0, z.1),
            false,
        );
    }
}

/// The water meter shaft of the ZTI.006 sample ("Vodomerná šachta
/// 900/1200/1800 vnútorné, vodovzdorná, monolitická"): inside 1200 × 900
/// × 1800, walls 100, floor 150, roof 120 with a 600 × 600 opening, the
/// concrete riser and the 600 × 600 cover on the ground (its roof 500
/// under the ground), five plastic-coated steps; on a 30 mm sand bed,
/// 150 mm of concrete and 120 mm of gravel. The service pipe D32 comes
/// in and goes out through its side walls 400 above its floor, 150 from
/// its front; inside, the meter assembly of the drawing: transition
/// plastic-steel, ball valve DN 25, reducer 25/20, the wet-dial meter DN
/// 20, reducer 20/25, ball valve DN 25, transition steel-plastic. Every
/// size is the drawing's; where it gives none (the steps' places, the
/// layers' overhang), it is read off the drawing at its scale.
pub fn water_meter_shaft() -> CatalogueObject {
    meter_shaft(false)
}

/// The same shaft with two water meter assemblies (TP BVS 07/2025,
/// Príloha č. 3 "… s umiestnením 2 meradiel", George 2026-12-01: one
/// service connection from the public main, two site pipes to two
/// buildings): inside 1200 × 900 at least 1500 high as for one meter
/// (čl. VI.3v; the ZTI.006 shaft's 1800 kept), the service pipe split by
/// a tee just inside the wall, one branch bent up 200 (Príloha č. 3)
/// to the second assembly over the first; each assembly as the one
/// meter's, each going out through the far wall as its own site pipe,
/// its building to be marked on it in the shaft (čl. VI.3u).
pub fn water_meter_shaft_two() -> CatalogueObject {
    meter_shaft(true)
}

fn meter_shaft(two: bool) -> CatalogueObject {
    let mut b = Build::new();
    let concrete = look(
        "Concrete C30/37, watertight",
        "concrete",
        Hatch::Concrete,
        [176, 176, 170],
        0.9,
    );
    let lean = look(
        "Lean concrete",
        "concrete",
        Hatch::Concrete,
        [196, 194, 186],
        0.9,
    );
    let sand = look("Sand bed", "stone", Hatch::Empty, [214, 200, 160], 0.95);
    let gravel = look("Gravel", "stone", Hatch::Diagonal, [190, 180, 160], 0.95);
    let steel = metal("Steel, plastic-coated", [60, 64, 70], 0.5);
    let iron = metal("Cast iron", [70, 72, 74], 0.6);
    // heights from the bottom of the gravel
    let (gv, ln, sd) = (0.12, 0.15, 0.03);
    let z0 = gv + ln + sd; // the shaft's floor underside
    let (floor, inner_h, roof) = (0.15, 1.8, 0.12);
    let zf = z0 + floor; // its floor
    let zr = zf + inner_h; // its roof's underside
    let zt = zr + roof; // its roof's top
    let ground = zt + 0.5;
    let (cover_h, frame) = (0.11, 0.74);
    // the shaft: x along the pipe, the back at y = 0
    let (xo, yo, t) = (0.7, -1.1, 0.1);
    let (xi, yi0, yi1) = (xo - t, yo + t, -t);
    for (name, l, grow, lo, hi) in [
        ("Gravel", &gravel, 0.5, 0.0, gv),
        ("Lean concrete", &lean, 0.39, gv, gv + ln),
        ("Sand bed", &sand, 0.27, gv + ln, z0),
    ] {
        b.add(
            name,
            l.clone(),
            cuboid(v3(-xo - grow, yo - grow, lo), v3(xo + grow, grow, hi)),
            false,
        );
    }
    b.add(
        "Shaft floor",
        concrete.clone(),
        cuboid(v3(-xo, yo, z0), v3(xo, 0.0, zf)),
        false,
    );
    for (lo, hi) in [
        (v3(-xo, yo, zf), v3(xo, yi0, zr)),
        (v3(-xo, yi1, zf), v3(xo, 0.0, zr)),
        (v3(-xo, yi0, zf), v3(-xi, yi1, zr)),
        (v3(xi, yi0, zf), v3(xo, yi1, zr)),
    ] {
        b.add("Shaft wall", concrete.clone(), cuboid(lo, hi), false);
    }
    // the roof round its 600 × 600 opening
    let (ox0, ox1, oy0, oy1) = (-xi + 0.45, -xi + 1.05, yi1 - 0.6, yi1);
    for (lo, hi) in [
        (v3(-xo, yo, zr), v3(ox0, 0.0, zt)),
        (v3(ox1, yo, zr), v3(xo, 0.0, zt)),
        (v3(ox0, yo, zr), v3(ox1, oy0, zt)),
        (v3(ox0, oy1, zr), v3(ox1, 0.0, zt)),
    ] {
        b.add("Shaft roof", concrete.clone(), cuboid(lo, hi), false);
    }
    // the riser up to the cover, 100 thick
    let zc = ground - cover_h;
    for (lo, hi) in [
        (v3(ox0 - t, oy0 - t, zt), v3(ox1 + t, oy0, zc)),
        (v3(ox0 - t, oy1, zt), v3(ox1 + t, oy1 + t, zc)),
        (v3(ox0 - t, oy0, zt), v3(ox0, oy1, zc)),
        (v3(ox1, oy0, zt), v3(ox1 + t, oy1, zc)),
    ] {
        b.add("Concrete riser", concrete.clone(), cuboid(lo, hi), false);
    }
    let m = (frame - 0.6) / 2.0;
    for (lo, hi) in [
        (v3(ox0 - m, oy0 - m, zc), v3(ox1 + m, oy0, ground)),
        (v3(ox0 - m, oy1, zc), v3(ox1 + m, oy1 + m, ground)),
        (v3(ox0 - m, oy0, zc), v3(ox0, oy1, ground)),
        (v3(ox1, oy0, zc), v3(ox1 + m, oy1, ground)),
    ] {
        b.add("Cover frame", iron.clone(), cuboid(lo, hi), false);
    }
    b.add(
        "Cover 600 × 600",
        iron.clone(),
        cuboid(v3(ox0, oy0, ground - 0.04), v3(ox1, oy1, ground)),
        false,
    );
    // the steps on the wall away from the pipe's way in
    for z in [0.33, 0.65, 0.98, 1.29, 1.59] {
        let z = z0 + z;
        b.add(
            "Step",
            steel.clone(),
            cuboid(v3(xi - 0.15, -0.48, z), v3(xi - 0.13, -0.18, z + 0.025)),
            false,
        );
        for y in [-0.48, -0.2] {
            b.add(
                "Step",
                steel.clone(),
                cuboid(v3(xi - 0.15, y, z), v3(xi, y + 0.02, z + 0.025)),
                false,
            );
        }
    }
    // the service pipe and the meter assembly, 400 over the floor, 150
    // from the front
    let (ya, za) = (yi0 + 0.15, zf + 0.4);
    let at = |x: f64| v3(x, ya, za);
    let pe = plastic("PE 100, blue stripe", [24, 30, 38]);
    let brass = metal("Brass", [196, 160, 92], 0.3);
    let out = xo + 0.3;
    b.add(
        "Service pipe in, PE D32",
        pe.clone(),
        rod(at(-out), at(-xi + 0.15), 0.016),
        false,
    );
    b.add(
        "Service pipe out, PE D32",
        pe,
        rod(at(-xi + 0.975), at(out), 0.016),
        false,
    );
    let x = |d: f64| -xi + d; // from the inner face of the wall it comes in by
    let steel = metal("Steel, stainless", [150, 154, 158], 0.4);
    // one assembly, or two: the second 200 over the first (Príloha č. 3)
    let rise = 0.2;
    let levels: Vec<f64> = if two { vec![za, za + rise] } else { vec![za] };
    if two {
        let (tx, top) = (x(0.075), za + rise);
        b.add(
            "Tee PE 100 D32",
            plastic("PE 100, blue stripe", [24, 30, 38]),
            rod(v3(tx - 0.035, ya, za), v3(tx + 0.035, ya, za), 0.021),
            false,
        );
        b.add(
            "Service pipe up to the second meter, PE D32",
            plastic("PE 100, blue stripe", [24, 30, 38]),
            rod(v3(tx, ya, za), v3(tx, ya, top), 0.016),
            false,
        );
        b.add(
            "Service pipe to the second meter, PE D32",
            plastic("PE 100, blue stripe", [24, 30, 38]),
            rod(v3(tx, ya, top), v3(x(0.15), ya, top), 0.016),
            false,
        );
    }
    for (k, &za) in levels.iter().enumerate() {
        let at = |x: f64| v3(x, ya, za);
        if k > 0 {
            b.add(
                "Site pipe out, PE D32",
                plastic("PE 100, blue stripe", [24, 30, 38]),
                rod(at(-xi + 0.975), at(out), 0.016),
                false,
            );
        }
        if two {
            // the building its site pipe goes to, marked in the shaft
            b.add(
                if k == 0 {
                    "Marking plate: site pipe 1 (building 1)"
                } else {
                    "Marking plate: site pipe 2 (building 2)"
                },
                plastic("Marking plate, white", [235, 235, 235]),
                cuboid(
                    v3(x(1.0), ya - 0.03, za + 0.03),
                    v3(x(1.06), ya + 0.03, za + 0.035),
                ),
                false,
            );
        }
        // the meter assembly of TP BVS 07/2025 (Príloha č. 10: uzáver, Y
        // filter, vodomer, uzáver; Príloha č. 1: the meter's console L = 256
        // between the slanted inlet valve and the slanted KFR outlet valve with
        // its drain, 455 over both valves): the service pipe 150 into the
        // shaft, the transitions as ZTI.006 draws them, the HERZ strainer 2662
        // DN 25 (L 90), the straight lengths 3 × DN before the meter and 1 × DN
        // after it (čl. VI.5b)
        for (name, l, a, len, r) in [
            ("Transition PE D32 / G 1\"", &brass, 0.15, 0.1, 0.022),
            (
                "Slanted shut-off valve G 1\", inlet, sealable union nut",
                &brass,
                0.25,
                0.0995,
                0.026,
            ),
            (
                "Strainer HERZ 2662 DN 25 (1 2662 03)",
                &brass,
                0.3495,
                0.09,
                0.024,
            ),
            ("Straight length 3 × DN", &brass, 0.4395, 0.06, 0.016),
            ("Union nut", &brass, 0.4995, 0.0455, 0.02),
            ("Water meter DN 20, 165 long", &brass, 0.545, 0.165, 0.04),
            ("Union nut", &brass, 0.71, 0.0455, 0.02),
            ("Straight length 1 × DN", &brass, 0.7555, 0.02, 0.016),
            (
                "Slanted shut-off valve KFR G 1\", outlet, test plug and drain",
                &brass,
                0.7755,
                0.0995,
                0.026,
            ),
            ("Transition G 1\" / PE D32", &brass, 0.875, 0.1, 0.022),
        ] {
            b.add(name, l.clone(), rod(at(x(a)), at(x(a + len)), r), false);
        }
        // the console under the meter, 256 long, as high as the valves'
        // axis needs (100 to 135)
        b.add(
            "Meter console, adjustable, L = 256",
            steel.clone(),
            cuboid(
                v3(x(0.4995), ya - 0.03, za - 0.12),
                v3(x(0.7555), ya + 0.03, za - 0.1),
            ),
            false,
        );
        b.add(
            "Water meter register",
            plastic("Register, blue", [30, 80, 170]),
            cylinder(v2(x(0.6275), ya), 0.045, za + 0.035, za + 0.08),
            false,
        );
        // the slanted valves' bonnets and handwheels, up at 45°
        for (hx, lean) in [(x(0.30), -1.0), (x(0.825), 1.0)] {
            let top = v3(hx + lean * 0.07, ya, za + 0.07);
            b.add(
                "Valve bonnet",
                brass.clone(),
                rod(at(hx), top, 0.012),
                false,
            );
            b.add(
                "Handwheel",
                plastic("Handwheel, green", [40, 150, 70]),
                cylinder(v2(top.x, ya), 0.03, top.z, top.z + 0.012),
                false,
            );
        }
        // the drain on the outlet valve
        b.add(
            "Drain valve",
            brass.clone(),
            rod(at(x(0.85)), v3(x(0.85), ya - 0.05, za), 0.008),
            false,
        );
    }
    connection(&mut b, "SV", 32, v3(-out, ya, za + 0.016));
    connection(&mut b, "SV", 32, v3(out, ya, za + 0.016));
    if two {
        connection(&mut b, "SV", 32, v3(out, ya, za + rise + 0.016));
    }
    // plan, as a site plan draws it: the walls dashed, the cover thin and
    // solid, in the water main's colour
    let rect =
        |x0: f64, y0: f64, x1: f64, y1: f64| vec![v2(x0, y0), v2(x1, y0), v2(x1, y1), v2(x0, y1)];
    b.net(rect(-xo, yo, xo, 0.0), "V", true);
    b.net(rect(-xi, yi0, xi, yi1), "V", true);
    b.net(rect(ox0, oy0, ox1, oy1), "V", false);
    // the gravel's overhang behind it to y = 0
    b.shift(v3(0.0, -0.5, 0.0));
    b.at(-ground);
    if two {
        return b.finish(
            "site-water-meter-shaft-2",
            "Water meter shaft 1200 × 900 × 1800, two meters",
            "Water meter shaft for one service connection and two site pipes to two buildings (TP BVS 07/2025, Príloha 3: two meters), watertight monolithic concrete, inside 1200 × 900 × 1800 (walls 100, floor 150, roof 120, its top 500 under the ground), concrete riser and cover 600 × 600 on the ground, five plastic-coated steps; on a 30 mm sand bed, 150 mm of lean concrete and 120 mm of gravel. The service pipe PE D32 in through its side wall 400 above its floor, a PE tee D32 inside the wall, one branch bent up 200 to the second assembly; two meter assemblies after TP BVS 07/2025 (Príloha 1, 3 and 10), 400 and 600 above its floor, each: transition PE D32 / G 1\", slanted shut-off valve G 1\" sealable, strainer HERZ 2662 DN 25, straight length 3 × DN, water meter DN 20 (165) on an adjustable console L = 256, straight length 1 × DN, slanted KFR valve G 1\" with test plug and drain, transition G 1\" / PE D32; two site pipes PE D32 out through the opposite wall, each marked with its building (čl. VI.3u)",
            ObjectCategory::Site,
            ("IfcDistributionChamberElement", "METERCHAMBER"),
            Mount::Floor,
        );
    }
    b.finish(
        "site-water-meter-shaft",
        "Water meter shaft 1200 × 900 × 1800",
        "Water meter shaft, watertight monolithic concrete, inside 1200 × 900 × 1800 (walls 100, floor 150, roof 120, its top 500 under the ground), concrete riser and cover 600 × 600 on the ground, five plastic-coated steps; on a 30 mm sand bed, 150 mm of lean concrete and 120 mm of gravel. The meter assembly after TP BVS 07/2025 (Príloha 1 and 10) 400 above its floor: transition PE D32 / G 1\", slanted shut-off valve G 1\" sealable, strainer HERZ 2662 DN 25, straight length 3 × DN, water meter DN 20 (165) on an adjustable console L = 256, straight length 1 × DN, slanted KFR valve G 1\" with test plug and drain, transition G 1\" / PE D32; the service pipe PE D32 150 into the shaft through its side walls",
        ObjectCategory::Site,
        ("IfcDistributionChamberElement", "METERCHAMBER"),
        Mount::Floor,
    )
}

/// A Wavin Tegra inspection chamber `dia` round (0.425 or 0.6), `depth`
/// deep: the base with its channel in and out (DN 160), the riser pipe
/// and the telescopic cover.
pub fn tegra(dia: f64, depth: f64) -> CatalogueObject {
    let mut b = Build::new();
    let mm = (dia * 1000.0).round() as u32;
    let r = dia / 2.0;
    let wall = 0.02;
    // placed by its axis, the channel's line through it (George
    // 2026-12-12: "uprav osadzanie šachiet na osi šachty")
    let c = v2(0.0, 0.0);
    let pp = plastic("PP, Wavin orange-brown", [176, 92, 46]);
    // the base: a solid bottom with the channel's benching, in and out
    b.add(
        "Chamber base",
        pp.clone(),
        cylinder(c, r + 0.04, 0.0, 0.32),
        false,
    );
    ring(
        &mut b,
        "Riser pipe",
        &pp,
        (c, r - wall, r),
        (0.32, depth - 0.1),
        24,
    );
    b.add(
        "Telescopic cover",
        metal("Cast iron, cover", [50, 50, 54], 0.7),
        cylinder(c, r.min(0.33), depth - 0.12, depth),
        false,
    );
    let ka = plastic("PVC-U KG, orange", [196, 104, 48]);
    let z = 0.16;
    b.add(
        "Sewer pipe in, DN 160",
        ka.clone(),
        rod(v3(c.x - r - 0.3, c.y, z), v3(c.x - r, c.y, z), 0.08),
        false,
    );
    b.add(
        "Sewer pipe out, DN 160",
        ka,
        rod(v3(c.x + r, c.y, z), v3(c.x + r + 0.3, c.y, z), 0.08),
        false,
    );
    connection(&mut b, "K", 150, v3(c.x - r - 0.3, c.y, z + 0.08));
    connection(&mut b, "K", 150, v3(c.x + r + 0.3, c.y, z + 0.08));
    // a sewer manhole in a site plan (6.200): its circle in the foul
    // sewer's colour
    b.net(squircle(c, r + 0.04, r + 0.04, 2.0, 40), "Ks", false);
    b.outline(squircle(c, r - wall, r - wall, 2.0, 40));
    b.line(v2(c.x - r - 0.3, c.y), v2(c.x + r + 0.3, c.y));
    b.at(-depth);
    b.finish(
        &format!("site-tegra-{mm}"),
        &format!("Wavin Tegra {mm} inspection chamber"),
        &format!("Wavin Tegra {mm} plastic inspection chamber, Ø {mm} mm, {depth:.1} m deep: base with the channel in and out DN 160, riser pipe, telescopic cover on the ground; for a building's sewer connection"),
        ObjectCategory::Site,
        ("IfcDistributionChamberElement", "INSPECTIONCHAMBER"),
        Mount::Floor,
    )
}

/// The catalogue shafts placed by their axis (Tegra 425, 600, LAURA).
const ON_AXIS: [&str; 3] = [
    "site-tegra-425",
    "site-tegra-600",
    "site-pumping-shaft-laura-l",
];

/// Is catalogue object `key` placed by its axis, not by its back edge?
pub fn on_axis(key: &str) -> bool {
    ON_AXIS
        .iter()
        .any(|k| key.trim_start_matches("starter/") == *k)
}

/// Shafts placed before they were set by their axis (George 2026-12-12):
/// their types' shapes and symbols those of the catalogue now, and each
/// placed one moved by as much, so that it stays where it stood.
pub fn shafts_on_their_axis(model: &crate::Model) -> crate::Transaction {
    use crate::objects::Object;
    use crate::types::{ElementType, TypeParams};
    use crate::ElementKind;
    let mut tx = crate::Transaction::new("Shafts placed by their axis");
    for e in model.iter() {
        let ElementKind::ElementType(ElementType {
            params: TypeParams::Object(t),
            ..
        }) = &e.kind
        else {
            continue;
        };
        let Some(key) = t.catalogue.as_deref() else {
            continue;
        };
        if !on_axis(key) {
            continue;
        }
        let Some(now) = crate::catalogue::starter(key) else {
            continue;
        };
        let fresh = &now.object;
        if fresh.parts.len() != t.parts.len() {
            continue;
        }
        // how far its shape lies from the catalogue's, in plan
        let mid = |t: &crate::objects::ObjectType| {
            let (lo, hi) = t.bounds();
            ((lo + hi) / 2.0).truncate()
        };
        let d = mid(t) - mid(fresh);
        if d.length() < 1e-6 {
            continue;
        }
        let mut after = e.clone();
        if let ElementKind::ElementType(ElementType {
            params: TypeParams::Object(n),
            ..
        }) = &mut after.kind
        {
            for (p, f) in n.parts.iter_mut().zip(&fresh.parts) {
                p.mesh = f.mesh.clone();
            }
            n.symbol = fresh.symbol.clone();
        }
        tx = tx.replace(e.clone(), after);
        for o in model.iter() {
            let ElementKind::Object(x) = &o.kind else {
                continue;
            };
            if x.own.is_some() || o.of_type.as_ref().is_none_or(|r| r.id != e.id) {
                continue;
            }
            let mut moved = o.clone();
            if let ElementKind::Object(Object { position, .. }) = &mut moved.kind {
                *position = x.to_plan(d);
            }
            tx = tx.replace(o.clone(), moved);
        }
    }
    tx
}

/// The electricity meter pillar at the plot's edge: a plastic pillar
/// with the meter box (RE) at eye height and the main fuse box under it,
/// its foot in the ground; the cable comes in from below.
pub fn electricity_pillar() -> CatalogueObject {
    let mut b = Build::new();
    let (w, d, h, foot) = (0.6, 0.32, 1.3, 0.6);
    let grey = plastic("Laminate, grey", [196, 198, 196]);
    b.add(
        "Pillar foot",
        plastic("Plastic, black", [36, 36, 38]),
        cuboid(
            v3(-w / 2.0 + 0.02, -d + 0.02, 0.0),
            v3(w / 2.0 - 0.02, -0.02, foot),
        ),
        false,
    );
    b.add(
        "Pillar",
        grey.clone(),
        cuboid(v3(-w / 2.0, -d, foot), v3(w / 2.0, 0.0, foot + h)),
        true,
    );
    b.add(
        "Roof",
        grey,
        cuboid(
            v3(-w / 2.0 - 0.02, -d - 0.02, foot + h),
            v3(w / 2.0 + 0.02, 0.0, foot + h + 0.03),
        ),
        false,
    );
    let door = plastic("Door, grey", [176, 178, 176]);
    b.add(
        "Meter box door",
        door.clone(),
        cuboid(
            v3(-0.26, -d - 0.008, foot + 0.65),
            v3(0.26, -d, foot + 1.22),
        ),
        false,
    );
    b.add(
        "Fuse box door",
        door,
        cuboid(v3(-0.26, -d - 0.008, foot + 0.08), v3(0.26, -d, foot + 0.6)),
        false,
    );
    b.add(
        "Meter window",
        look("Glass", "glass", Hatch::Empty, [150, 190, 210], 0.05),
        cuboid(
            v3(-0.08, -d - 0.012, foot + 0.95),
            v3(0.08, -d - 0.008, foot + 1.1),
        ),
        false,
    );
    b.line(v2(-w / 2.0, -d), v2(w / 2.0, 0.0));
    b.line(v2(-w / 2.0, 0.0), v2(w / 2.0, -d));
    b.at(-foot);
    b.finish(
        "site-electricity-pillar",
        "Electricity meter pillar",
        "Electricity meter pillar (pilierový rozvádzač) 600 × 320, 1.3 m above the ground: the meter box with its window at eye height, the main fuse box under it, the foot 0.6 m in the ground where the cable comes in",
        ObjectCategory::Site,
        ("IfcElectricDistributionBoard", "DISTRIBUTIONBOARD"),
        Mount::Floor,
    )
}

/// A prestressed concrete pole of a low voltage overhead line, of
/// table 1 of the SSE standard "Predpäté betónové stožiare" (č.
/// 2.19.01-04.2015, STN EN 12843): type `name` ("9/6": length 9,0 m,
/// 6 kN at its top), `len` m long, `e` m of it in the ground, `d` mm
/// across its top and `d1` mm across its foot; conical with a ring
/// section, smooth, its top closed by a PE cap; the colour band of its
/// force (6 kN green) above the ground.
pub fn nn_pole(name: &str, len: f64, e: f64, d: f64, d1: f64) -> CatalogueObject {
    let mut b = Build::new();
    let (r, r1) = (d / 2000.0, d1 / 2000.0);
    let c = v2(0.0, -r1);
    let n = 32;
    // its radius `z` over its foot
    let at = |z: f64| r1 + (r - r1) * z / len;
    let circle = |rr: f64| squircle(c, rr, rr, 2.0, n);
    let concrete = look(
        "Concrete, pole",
        "concrete",
        Hatch::Concrete,
        [170, 170, 164],
        0.8,
    );
    b.add(
        "Pole, in the ground",
        concrete.clone(),
        stack(&[(circle(r1), 0.0), (circle(at(e)), e)]),
        false,
    );
    b.add(
        "Pole",
        concrete,
        stack(&[(circle(at(e)), e), (circle(r), len)]),
        false,
    );
    b.add(
        "Top cap, PE",
        plastic("PE, cap, black", [36, 36, 38]),
        cylinder(c, r, len, len + 0.02),
        false,
    );
    b.add(
        "Colour band, 6 kN green",
        plastic("Paint, green", [60, 150, 70]),
        stack(&[
            (circle(at(e + 1.0) + 0.002), e + 1.0),
            (circle(at(e + 1.1) + 0.002), e + 1.1),
        ]),
        false,
    );
    // in a site plan: its section where it leaves the ground, in the
    // low voltage's colour
    b.net(circle(at(e)), "E", false);
    b.at(-e);
    let key = format!("site-nn-pole-{}", name.replace([',', '/'], "-"));
    let above = len - e;
    b.finish(
        &key,
        &format!("Concrete pole of a low voltage line {name}"),
        &format!(
            "Prestressed concrete pole {name} of a low voltage overhead line (SSE standard 2.19.01-04.2015, table 1): {len:.1} m long, {e:.1} m in the ground, {above:.1} m above it, Ø {d:.0} mm at the top and Ø {d1:.0} mm at the foot, conical with a ring section, PE cap"
        ),
        ObjectCategory::Site,
        ("IfcColumn", "COLUMN"),
        Mount::Floor,
    )
}

/// The gas meter box on its pillar: the main valve (HUP), the pressure
/// regulator and the meter G4 inside; the service pipe in from below, the
/// pipe to the house out at the side.
pub fn gas_meter_box() -> CatalogueObject {
    let mut b = Build::new();
    let (w, d) = (0.6, 0.32);
    let (z0, z1) = (0.4, 1.15);
    let grey = plastic("Laminate, grey", [196, 198, 196]);
    b.add(
        "Pillar",
        plastic("Concrete, pillar", [150, 150, 146]),
        cuboid(v3(-w / 2.0, -d, 0.0), v3(w / 2.0, 0.0, z0)),
        false,
    );
    b.add(
        "Box",
        grey.clone(),
        cuboid(v3(-w / 2.0, -d, z0), v3(w / 2.0, -0.02, z1)),
        true,
    );
    b.add(
        "Box back",
        grey,
        cuboid(v3(-w / 2.0, -0.02, z0), v3(w / 2.0, 0.0, z1)),
        false,
    );
    b.add(
        "Door, yellow mark",
        plastic("Door, yellow", [226, 190, 40]),
        cuboid(v3(-0.06, -d - 0.006, z1 - 0.12), v3(0.06, -d, z1 - 0.06)),
        false,
    );
    let steel = metal("Steel, yellow", [214, 176, 40], 0.4);
    let brass = metal("Brass", [196, 160, 92], 0.3);
    let y = -d / 2.0;
    b.add(
        "Service pipe in, PE 32",
        plastic("PE 100, yellow", [220, 180, 30]),
        rod(v3(-0.18, y, 0.0), v3(-0.18, y, z0 + 0.12), 0.016),
        false,
    );
    b.add(
        "Main valve (HUP)",
        brass.clone(),
        rod(v3(-0.18, y, z0 + 0.12), v3(-0.18, y, z0 + 0.22), 0.025),
        false,
    );
    b.add(
        "Pressure regulator",
        metal("Regulator, grey", [120, 124, 130], 0.5),
        cylinder(v2(-0.18, y), 0.06, z0 + 0.22, z0 + 0.34),
        false,
    );
    b.add(
        "Pipe to the meter",
        steel.clone(),
        rod(v3(-0.18, y, z0 + 0.34), v3(-0.18, y, z0 + 0.52), 0.014),
        false,
    );
    b.add(
        "Gas meter G4",
        metal("Meter, grey", [200, 200, 196], 0.5),
        cuboid(v3(-0.1, y - 0.08, z0 + 0.25), v3(0.12, y + 0.08, z0 + 0.6)),
        false,
    );
    b.add(
        "Pipe out",
        steel,
        rod(v3(0.12, y, z0 + 0.5), v3(w / 2.0 + 0.1, y, z0 + 0.5), 0.014),
        false,
    );
    connection(&mut b, "P", 25, v3(-0.18, y, 0.02));
    connection(&mut b, "P", 25, v3(w / 2.0 + 0.1, y, z0 + 0.514));
    b.line(v2(-w / 2.0, -d), v2(w / 2.0, 0.0));
    b.finish(
        "site-gas-meter-box",
        "Gas meter box with main valve",
        "Gas meter box 600 × 320 × 750 on a pillar at the plot's edge: the main valve (HUP), the pressure regulator and the meter G4 inside, the service pipe PE 32 in from below, the pipe to the house out at the side",
        ObjectCategory::Site,
        ("IfcFlowMeter", "GASMETER"),
        Mount::Floor,
    )
}

/// A round wall like [`ring`] that narrows from `(r0, r1)` at `z.0` to
/// `(s0, s1)` at `z.1`: a cone.
fn cone(
    b: &mut Build,
    name: &str,
    l: &Look,
    c: DVec2,
    (r0, r1, s0, s1): (f64, f64, f64, f64),
    z: (f64, f64),
    n: usize,
) {
    for i in 0..n {
        let (a0, a1) = (TAU * i as f64 / n as f64, TAU * (i + 1) as f64 / n as f64);
        let p = |r: f64, a: f64| c + DVec2::from_angle(a) * r;
        b.add(
            name,
            l.clone(),
            super::stack(&[
                (vec![p(r0, a0), p(r1, a0), p(r1, a1), p(r0, a1)], z.0),
                (vec![p(s0, a0), p(s1, a0), p(s1, a1), p(s0, a1)], z.1),
            ]),
            false,
        );
    }
}

/// The domestic pumping shaft of the ZTI-06 sample, for a house on a
/// pressure sewer: the plastic sump LAURA "L" (inside Ø 1000, outside
/// Ø 1060), 2700 from the ground to its foot, with the pump NORIA LUCA
/// (with a cutting device) at the bottom, its riser with the check valve,
/// the safety valve and the ball valve, the level sensor; the gravity
/// sewer from the house DN 160 in 1630 under the ground (2 %), the
/// pressure pipe HDPE100 40 × 3.7 out to a ball valve with its trench set
/// in the ground beside it. On 150 of lean concrete and a 200 gravel
/// drainage layer, the pit 400 wider each side. The sizes the drawing
/// does not give (the cone, the collar, the lid, the pump) are read off
/// it by proportion; its control unit hangs on the house and is not here.
pub fn pumping_shaft() -> CatalogueObject {
    let mut b = Build::new();
    let pe = plastic("PE, LAURA black", [44, 46, 48]);
    let lid = plastic("PE, lid, green", [70, 96, 64]);
    let lean = look(
        "Lean concrete",
        "concrete",
        Hatch::Concrete,
        [196, 194, 186],
        0.9,
    );
    let gravel = look("Gravel", "stone", Hatch::Diagonal, [190, 180, 160], 0.95);
    let steel = metal("Stainless steel", [170, 172, 176], 0.4);
    let brass = metal("Brass", [196, 160, 92], 0.3);
    let ka = plastic("PVC-U KG, orange", [196, 104, 48]);
    let hdpe = plastic("HDPE100, black", [30, 30, 32]);
    // heights from the bottom of the gravel
    let (gv, ln) = (0.2, 0.15);
    let zb = gv + ln; // the sump's foot
    let zg = zb + 2.7; // the ground
    let (ri, ro) = (0.5, 0.53);
    let pit = ro + 0.4;
    // placed by its axis (George 2026-12-12)
    let c = v2(0.0, 0.0);
    let sq = |h: f64| (v3(c.x - h, c.y - h, 0.0), v3(c.x + h, c.y + h, 0.0));
    let (lo, hi) = sq(pit);
    b.add(
        "Gravel drainage layer",
        gravel,
        cuboid(lo, v3(hi.x, hi.y, gv)),
        false,
    );
    let (lo, hi) = sq(ro);
    b.add(
        "Lean concrete",
        lean,
        cuboid(v3(lo.x, lo.y, gv), v3(hi.x, hi.y, zb)),
        false,
    );
    // the sump: its foot, the dished bottom, the ribbed body, the cone,
    // the collar and the lid
    ring(
        &mut b,
        "Sump foot",
        &pe,
        (c, 0.32, 0.35),
        (zb, zb + 0.1),
        32,
    );
    b.add(
        "Sump bottom",
        pe.clone(),
        cylinder(c, 0.35, zb + 0.1, zb + 0.13),
        false,
    );
    cone(
        &mut b,
        "Sump bottom",
        &pe,
        c,
        (0.32, 0.35, ri, ro),
        (zb + 0.1, zb + 0.44),
        32,
    );
    ring(
        &mut b,
        "Sump flange",
        &pe,
        (c, ro, ro + 0.07),
        (zb + 0.41, zb + 0.47),
        32,
    );
    let zc = zg - 1.3; // the cone's foot
    ring(&mut b, "Sump body", &pe, (c, ri, ro), (zb + 0.44, zc), 32);
    cone(
        &mut b,
        "Sump cone",
        &pe,
        c,
        (ri, ro, 0.335, 0.365),
        (zc, zg - 0.55),
        32,
    );
    ring(
        &mut b,
        "Collar flange",
        &pe,
        (c, 0.3, 0.425),
        (zg - 0.55, zg - 0.5),
        32,
    );
    ring(
        &mut b,
        "Collar",
        &pe,
        (c, 0.39, 0.42),
        (zg - 0.5, zg + 0.05),
        32,
    );
    b.add("Lid", lid, cylinder(c, 0.46, zg + 0.05, zg + 0.1), false);
    // the gravity sewer from the house, from the left
    let zi = zg - 1.63;
    b.add(
        "Sewer pipe in, DN 160",
        ka,
        rod(v3(-pit, c.y, zi), v3(c.x - ri, c.y, zi), 0.08),
        false,
    );
    connection(&mut b, "K", 150, v3(-pit, c.y, zi + 0.08));
    // the pump at the bottom, its riser and the pressure pipe to the right
    let zp = zb + 0.16;
    b.add(
        "Pump NORIA LUCA with cutting device",
        steel.clone(),
        cylinder(v2(c.x + 0.04, c.y), 0.09, zp, zp + 0.37),
        false,
    );
    let zo = zg - 1.53;
    b.add(
        "Riser",
        steel.clone(),
        rod(v3(c.x, c.y, zp + 0.37), v3(c.x, c.y, zo + 0.1), 0.02),
        false,
    );
    b.add(
        "Safety valve",
        brass.clone(),
        cylinder(c, 0.025, zo + 0.1, zo + 0.2),
        false,
    );
    b.add(
        "Pressure pipe inside",
        steel.clone(),
        rod(v3(c.x, c.y, zo), v3(c.x + ri, c.y, zo), 0.02),
        false,
    );
    for (name, x) in [("Check valve", 0.12), ("Ball valve", 0.3)] {
        b.add(
            name,
            brass.clone(),
            cuboid(
                v3(c.x + x - 0.04, c.y - 0.035, zo - 0.035),
                v3(c.x + x + 0.04, c.y + 0.035, zo + 0.035),
            ),
            false,
        );
    }
    b.add(
        "Level sensor",
        steel,
        rod(
            v3(c.x - 0.28, c.y, zb + 0.52),
            v3(c.x - 0.28, c.y, zg - 0.78),
            0.01,
        ),
        false,
    );
    // outside: the pressure pipe to a ball valve 0.5 off the sump, its
    // trench set's key rod up to the ground
    let xv = c.x + ro + 0.5;
    let out = xv + 0.3;
    b.add(
        "Pressure pipe HDPE100 40 × 3.7",
        hdpe,
        rod(v3(c.x + ri, c.y, zo), v3(out, c.y, zo), 0.02),
        false,
    );
    b.add(
        "Ball valve DN 40",
        brass,
        cuboid(
            v3(xv - 0.06, c.y - 0.04, zo - 0.04),
            v3(xv + 0.06, c.y + 0.04, zo + 0.04),
        ),
        false,
    );
    b.add(
        "Trench set",
        metal("Steel, black", [40, 40, 42], 0.6),
        rod(v3(xv, c.y, zo + 0.04), v3(xv, c.y, zg), 0.015),
        false,
    );
    connection(&mut b, "K", 40, v3(out, c.y, zo + 0.02));
    // plan, as a site plan draws it: a circle in the sewer's colour, its
    // name beside it
    b.net(squircle(c, ro, ro, 2.0, 40), "K", false);
    b.text(c + v2(ro + 0.15, 0.25), "PS PRŠ");
    b.at(-zg);
    b.finish(
        "site-pumping-shaft-laura-l",
        "Domestic pumping shaft LAURA \"L\" with pump NORIA LUCA",
        "Domestic pumping shaft for a pressure sewer: plastic sump LAURA \"L\", inside Ø 1000, outside Ø 1060, 2700 from the ground to its foot, with lid; pump NORIA LUCA with a cutting device, its riser with the check valve, safety valve and ball valve, level sensor; the gravity sewer from the house DN 160 in 1630 under the ground (at least 2 %), the pressure pipe HDPE100 40 × 3.7 out to a ball valve DN 40 with its trench set; on 150 of lean concrete and a 200 gravel drainage layer. The control unit on the house is not part of it",
        ObjectCategory::Site,
        ("IfcDistributionChamberElement", "SUMP"),
        Mount::Floor,
    )
}

/// The line a site plan's legend gives an object from the catalogue
/// (`starter/<key>`), if it has one: what the symbol means.
pub fn legend(catalogue: &str) -> Option<Cow<'static, str>> {
    if let Some((t, _)) = super::cesspit::of_key(catalogue) {
        return Some(super::cesspit::legend(&t, false).into());
    }
    if let Some(w) = super::soakwell::of_key(catalogue) {
        return Some(super::soakwell::legend(&w, false).into());
    }
    Some(Cow::Borrowed(
        match catalogue.trim_start_matches("starter/") {
            "site-water-meter-shaft" | "site-water-meter-shaft-2" => {
                "Proposed water meter shaft with the water meter assembly"
            }
            "site-tegra-425" => "6.200 Proposed sewer manhole Wavin Tegra 425",
            "site-tegra-600" => "6.200 Proposed sewer manhole Wavin Tegra 600",
            "site-pumping-shaft-laura-l" => {
                "Proposed domestic pumping shaft fitted with LAURA \"L\" with pump NORIA LUCA"
            }
            "site-electricity-pillar" => "Proposed electricity meter pillar",
            k if k.starts_with("site-nn-pole-") => "Proposed concrete pole of the low voltage line",
            "site-gas-meter-box" => "Proposed gas meter box with the main shut-off valve (HUP)",
            k if k.starts_with("site-soakaway-") => "Proposed rainwater soakaway EKODREN DRENBLOK",
            k if k.starts_with("site-retention-") => {
                "Proposed rainwater retention tank EKODREN DRENBLOK"
            }
            _ => return None,
        },
    ))
}

/// The abbreviation a site plan writes by a site object of the catalogue
/// (`starter/<key>`), if it has one: as George's sample site plans
/// write them (2026-12-03): V.Š. the water meter shaft, R.Š. a sewer
/// manhole (numbered R.Š.1, R.Š.2 …), RE the electricity metering in the
/// fence, MP the gas metering with its regulator and main valve, VZ the
/// soakaway, B.S.NN a concrete pole of the low voltage line.
pub fn abbreviation(catalogue: &str) -> Option<&'static str> {
    Some(match catalogue.trim_start_matches("starter/") {
        "site-water-meter-shaft" | "site-water-meter-shaft-2" => "V.Š.",
        "site-tegra-425" | "site-tegra-600" => "R.Š.",
        // the cesspit (George 2026-12-11: "do situácie stačí popis ŽUMPA")
        k if super::cesspit::is_cesspit(k) => "ŽUMPA",
        "site-electricity-pillar" => "RE",
        "site-gas-meter-box" => "MP",
        k if k.starts_with("site-soakaway-") => "VZ",
        k if k.starts_with("site-nn-pole-") => "B.S.NN",
        _ => return None,
    })
}

/// Are the site objects of abbreviation `a` numbered (R.Š.1, R.Š.2)?
pub fn numbered(a: &str) -> bool {
    a == "R.Š."
}

/// The network a site object of the catalogue (`starter/<key>`) is on,
/// whose colour it is drawn in: the water meter shaft the water's, the
/// chambers and the pumping shaft the foul sewer's, the soakaway and the
/// retention tank the storm sewer's, the meter pillar the low voltage's,
/// the gas meter box the low pressure gas's.
/// The legend line of a site object already there (drawn thin), if its
/// type has one.
pub fn legend_existing(catalogue: &str) -> Option<Cow<'static, str>> {
    if let Some((t, _)) = super::cesspit::of_key(catalogue) {
        return Some(super::cesspit::legend(&t, true).into());
    }
    if let Some(w) = super::soakwell::of_key(catalogue) {
        return Some(super::soakwell::legend(&w, true).into());
    }
    Some(Cow::Borrowed(
        match catalogue.trim_start_matches("starter/") {
            "site-water-meter-shaft" | "site-water-meter-shaft-2" => {
                "Existing water meter shaft with the water meter assembly"
            }
            "site-tegra-425" => "Existing sewer manhole Wavin Tegra 425",
            "site-tegra-600" => "Existing sewer manhole Wavin Tegra 600",
            "site-pumping-shaft-laura-l" => {
                "Existing domestic pumping shaft fitted with LAURA \"L\" with pump NORIA LUCA"
            }
            "site-electricity-pillar" => "Existing electricity meter pillar",
            k if k.starts_with("site-nn-pole-") => "Existing concrete pole of the low voltage line",
            "site-gas-meter-box" => "Existing gas meter box with the main shut-off valve (HUP)",
            k if k.starts_with("site-soakaway-") => "Existing rainwater soakaway EKODREN DRENBLOK",
            k if k.starts_with("site-retention-") => {
                "Existing rainwater retention tank EKODREN DRENBLOK"
            }
            _ => return None,
        },
    ))
}

pub fn network(catalogue: &str) -> Option<crate::utility::NetKind> {
    use crate::utility::NetKind;
    let k = catalogue.trim_start_matches("starter/");
    Some(match k {
        "site-water-meter-shaft" | "site-water-meter-shaft-2" => NetKind::Water,
        "site-tegra-425" | "site-tegra-600" | "site-pumping-shaft-laura-l" => NetKind::FoulSewer,
        k if super::cesspit::is_cesspit(k) => NetKind::FoulSewer,
        "site-electricity-pillar" => NetKind::PowerLow,
        k if k.starts_with("site-nn-pole-") => NetKind::PowerLow,
        "site-gas-meter-box" => NetKind::GasLow,
        k if k.starts_with("site-soakaway-") || k.starts_with("site-retention-") => {
            NetKind::StormSewer
        }
        _ => return None,
    })
}

pub fn starters() -> Vec<CatalogueObject> {
    vec![
        water_meter_shaft(),
        water_meter_shaft_two(),
        tegra(0.425, 1.2),
        tegra(0.6, 1.5),
        electricity_pillar(),
        // SSE 2.19.01-04.2015 table 1: Lc, E, D, D1
        nn_pole("9/6", 9.0, 1.6, 220.0, 349.0),
        nn_pole("10,5/6", 10.5, 1.8, 220.0, 370.0),
        gas_meter_box(),
        pumping_shaft(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{part_connectors, ConnKind};

    #[test]
    fn a_shaft_placed_before_stays_where_it_stood_set_by_its_axis() {
        // George 2026-12-12: shafts placed by their axis
        let mut doc = crate::Document::from_model(crate::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let c = crate::catalogue::starter("starter/site-tegra-600").unwrap();
        // its axis is its origin: both channel connections on it
        let k = part_connectors(&c.object);
        assert!(k.iter().all(|k| k.at.y.abs() < 1e-9), "{k:?}");
        let at = DVec2::new(3.0, 4.0);
        let (tx, id) = crate::objects::place(doc.model(), &c, level, at, 30.0);
        doc.commit(tx).unwrap();
        let ends = |m: &crate::Model| -> Vec<DVec3> {
            crate::fixture::connectors(m, m.get(id).unwrap())
                .into_iter()
                .map(|c| c.at)
                .collect()
        };
        let now = ends(doc.model());
        // as it was before: its shape 0,42 m behind its origin
        let back = DVec3::new(0.0, -0.42, 0.0);
        let ty = doc.model().get(id).unwrap().of_type.clone().unwrap().id;
        let mut old = doc.model().get(ty).unwrap().clone();
        if let crate::ElementKind::ElementType(crate::types::ElementType {
            params: crate::types::TypeParams::Object(t),
            ..
        }) = &mut old.kind
        {
            for p in &mut t.parts {
                for v in &mut p.mesh.vertices {
                    *v += back;
                }
            }
        }
        let mut was = doc.model().get(id).unwrap().clone();
        if let crate::ElementKind::Object(o) = &mut was.kind {
            o.position = o.to_plan(-back.truncate());
        }
        let tx = crate::Transaction::new("old")
            .replace(doc.model().get(ty).unwrap().clone(), old)
            .replace(doc.model().get(id).unwrap().clone(), was);
        doc.commit(tx).unwrap();
        let before = ends(doc.model());
        for (a, b) in before.iter().zip(&now) {
            assert!(a.distance(*b) < 1e-9, "{a} {b}");
        }
        let tx = shafts_on_their_axis(doc.model());
        assert_eq!(tx.ops.len(), 2);
        doc.commit(tx).unwrap();
        for (a, b) in ends(doc.model()).iter().zip(&now) {
            assert!(a.distance(*b) < 1e-9, "{a} {b}");
        }
        let o = match &doc.model().get(id).unwrap().kind {
            crate::ElementKind::Object(o) => o.clone(),
            _ => panic!(),
        };
        assert!(o.position.distance(at) < 1e-9, "{:?}", o.position);
        assert!(shafts_on_their_axis(doc.model()).ops.is_empty());
    }

    #[test]
    fn the_site_objects_join_their_networks() {
        let shaft = water_meter_shaft();
        let c = part_connectors(&shaft.object);
        assert_eq!(c.len(), 2);
        assert!(c.iter().all(|c| c.kind == ConnKind::SV));
        // its lid on the ground: placed its depth below
        assert!((shaft.object.offset + 2.87).abs() < 1e-9);
        // two meters (TP BVS Príloha č. 3): one way in, two ways out, the
        // second 200 over the first; two of each part of the assembly
        let two = water_meter_shaft_two();
        let c = part_connectors(&two.object);
        assert_eq!(c.len(), 3);
        let mut z: Vec<f64> = c.iter().map(|c| c.at.z).collect();
        z.sort_by(f64::total_cmp);
        assert!((z[0] - z[1]).abs() < 1e-9 && (z[2] - z[0] - 0.2).abs() < 1e-9);
        let meters = two
            .object
            .parts
            .iter()
            .filter(|p| p.name.starts_with("Water meter DN 20"))
            .count();
        assert_eq!(meters, 2);
        assert_eq!(two.object.offset, shaft.object.offset);
        assert!(legend("starter/site-water-meter-shaft-2").is_some());
        let t = tegra(0.6, 1.5);
        assert!(t.name.contains("600"));
        assert!(part_connectors(&t.object)
            .iter()
            .all(|c| c.kind == ConnKind::K));
        let ps = pumping_shaft();
        let c = part_connectors(&ps.object);
        assert_eq!(c.len(), 2);
        assert!(c.iter().all(|c| c.kind == ConnKind::K));
        // the ground 2700 over its foot, on 150 + 200
        assert!((ps.object.offset + 3.05).abs() < 1e-9);
        assert!(legend("starter/site-pumping-shaft-laura-l").is_some());
        assert_eq!(
            crate::dss::object_class("IfcDistributionChamberElement", "SUMP", &ps.key),
            Some("GPA006")
        );
        let wm =
            crate::dss::object_class("IfcDistributionChamberElement", "METERCHAMBER", &shaft.key);
        assert_eq!(wm, Some("XMC001"));
        let pole = nn_pole("9/6", 9.0, 1.6, 220.0, 349.0);
        assert_eq!(pole.key, "starter/site-nn-pole-9-6");
        assert!((pole.object.offset + 1.6).abs() < 1e-9);
        assert_eq!(
            network("starter/site-nn-pole-9-6"),
            Some(crate::utility::NetKind::PowerLow)
        );
        assert!(legend("starter/site-nn-pole-10-5-6").is_some());
        let gas = gas_meter_box();
        assert!(part_connectors(&gas.object)
            .iter()
            .all(|c| c.kind == ConnKind::P));
    }
}
