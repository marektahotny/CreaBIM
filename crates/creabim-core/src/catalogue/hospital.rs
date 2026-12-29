//! Hospital equipment: beds, stretchers, imaging, theatre, intensive
//! care, newborn, dialysis, examination and sterilisation devices.
//!
//! The overall sizes, loads and electrical inputs are those of makers'
//! data sheets, planning guides and seismic certificates; each object
//! keeps its document in [`CatalogueObject::source`], and its name says
//! no maker (public procurement). The shapes are our own simple solids
//! drawn inside those sizes: how a castor, a column or a cover looks is
//! schematic, the overall width, depth and height are not. What a data
//! sheet doesn't give is left out of the description.
//!
//! Devices on castors that plug into the outlets of a supply unit carry
//! no gas or water connection of their own, so nothing is counted twice;
//! those connected for good (washers, sterilisers) do.

use super::{
    appliance_white, black_glass, chrome, cuboid, cylinder, fabric, glass, linen, look, prism,
    rrect, soft_box, squircle, stack, stainless, v2, v3, Build, Look,
};
use crate::objects::{CatalogueObject, Mount, ObjectCategory, Supply};
use crate::{EditMesh, Hatch};
use glam::{DVec2, DVec3};
use std::f64::consts::TAU;

/// What every key of this module starts with.
pub const KEY: &str = "starter/hosp-";

const DEVICE: (&str, &str) = ("IfcMedicalDevice", "USERDEFINED");
const BED: (&str, &str) = ("IfcFurniture", "BED");
const CHAIR: (&str, &str) = ("IfcFurniture", "CHAIR");
const TABLE: (&str, &str) = ("IfcFurniture", "TABLE");
const CABINET: (&str, &str) = ("IfcFurniture", "USERDEFINED");

// ---- materials ----

fn grey() -> Look {
    look(
        "Plastic, light grey",
        "plastic",
        Hatch::Empty,
        [205, 209, 213],
        0.45,
    )
}
fn dark() -> Look {
    look(
        "Plastic, dark grey",
        "plastic",
        Hatch::Empty,
        [74, 79, 86],
        0.55,
    )
}
fn accent() -> Look {
    look(
        "Plastic, medical blue",
        "plastic",
        Hatch::Empty,
        [58, 126, 176],
        0.45,
    )
}
fn upholstery() -> Look {
    fabric("Upholstery, medical blue", [92, 140, 178])
}

// ---- solids lying down ----

/// A solid made standing up along z laid down towards the front: its
/// plan (x, y) becomes (x, height), its height the depth from the back.
fn lay(mut m: EditMesh) -> EditMesh {
    for v in &mut m.vertices {
        *v = v3(v.x, -v.z, v.y);
    }
    m
}

/// A solid made standing up along z laid down along x: its plan (x, y)
/// becomes (y, height).
fn along_x(mut m: EditMesh) -> EditMesh {
    for v in &mut m.vertices {
        *v = v3(v.z, v.x, v.y);
    }
    m
}

/// Turned about the x axis through (`y`, `z`), what is behind it going up.
fn raise(mut m: EditMesh, y: f64, z: f64, deg: f64) -> EditMesh {
    let r = DVec2::from_angle(deg.to_radians());
    for v in &mut m.vertices {
        let p = r.rotate(v2(v.y - y, v.z - z));
        *v = v3(v.x, y + p.x, z + p.y);
    }
    m
}

/// The housing of a ring scanner: `outer` (in x and height) with a round
/// bore `r` about `c`, flared to `flare` at its front, from the back to
/// `d` deep.
fn ring(outer: &[DVec2], c: DVec2, r: f64, flare: f64, d: f64) -> EditMesh {
    let circle = |r: f64| -> Vec<DVec2> {
        outer
            .iter()
            .map(|p| c + (*p - c).normalize_or_zero() * r)
            .collect()
    };
    let e = (flare - r).max(0.0);
    let rings = [
        (outer.to_vec(), 0.0),
        (outer.to_vec(), d),
        (circle(flare), d),
        (circle(r), d - e.max(0.02)),
        (circle(r), 0.0),
    ];
    let n = outer.len();
    let mut m = EditMesh::default();
    for (pts, z) in &rings {
        m.vertices.extend(pts.iter().map(|p| p.extend(*z)));
    }
    let at = |k: usize, j: usize| ((k % rings.len()) * n + j % n) as u32;
    for k in 0..rings.len() {
        for j in 0..n {
            m.faces
                .push(vec![at(k, j), at(k, j + 1), at(k + 1, j + 1), at(k + 1, j)]);
        }
    }
    lay(m)
}

/// A flat arc (part of a ring) standing in the plane of x and height,
/// about `c`, from angle `a0` to `a1` in degrees, `y0` (back) to `y1`.
fn arc(c: DVec2, r0: f64, r1: f64, a0: f64, a1: f64, y0: f64, y1: f64) -> EditMesh {
    let n = 20;
    let at = |r: f64, i: usize| {
        let a = (a0 + (a1 - a0) * i as f64 / n as f64).to_radians();
        c + DVec2::from_angle(a) * r
    };
    let mut pts: Vec<DVec2> = (0..=n).map(|i| at(r1, i)).collect();
    pts.extend((0..=n).rev().map(|i| at(r0, i)));
    lay(prism(pts, -y0, -y1))
}

// ---- pieces ----

/// A wheel of radius `r` with its middle at (`x`, `y`), rolling front to
/// back.
fn castor(b: &mut Build, x: f64, y: f64, r: f64) {
    b.add(
        "Castor",
        dark(),
        along_x(cylinder(v2(y, r), r, x - 0.02, x + 0.02)),
        false,
    );
}

/// Four castors under a base `w` × (`y0` to `y1`), all of each inside it.
fn castors(b: &mut Build, w: f64, y0: f64, y1: f64, r: f64) {
    for x in [-w / 2.0 + 0.03, w / 2.0 - 0.03] {
        for y in [y0 - r, y1 + r] {
            castor(b, x, y, r);
        }
    }
}

fn block(b: &mut Build, name: &str, l: Look, lo: DVec3, hi: DVec3, plan: bool) {
    let r = ((hi - lo).min_element() * 0.25).min(0.03);
    b.add(name, l, soft_box(lo, hi, r, r * 0.6), plan);
}

/// A screen `w` wide and `h` high facing the front.
fn screen(b: &mut Build, x: f64, y: f64, z: f64, w: f64, h: f64) {
    b.add(
        "Screen",
        black_glass(),
        cuboid(v3(x - w / 2.0, y - 0.04, z), v3(x + w / 2.0, y, z + h)),
        true,
    );
}

/// A pipe's connection on the back, its middle at `x`, its top `z` up.
fn connection(b: &mut Build, code: &str, dn: u32, x: f64, z: f64) {
    let r = (dn as f64 / 2000.0).max(0.01);
    b.add(
        &format!("Connection {code} DN{dn}"),
        stainless(),
        cylinder(v2(x, -r), r, z - 0.03, z),
        false,
    );
}

fn circle(b: &mut Build, c: DVec2, r: f64) {
    b.outline(squircle(c, r, r, 2.0, 24));
}

// ---- what is known of a device ----

/// Its electric supply, by the maker's data.
fn volts230(w: f64) -> Option<Supply> {
    Some(Supply::single(w, false))
}
/// On its own circuit; `w` 0 when the maker's document gives no input.
fn own(w: f64, three_phase: bool) -> Option<Supply> {
    Some(Supply {
        power_w: (w > 0.0).then_some(w),
        three_phase,
        own_circuit: true,
        gas_kw: None,
    })
}

/// An object with the overall size it is drawn at (width, depth, height
/// in mm, 0 where the height depends on the position drawn).
type Item = (CatalogueObject, [f64; 3]);

struct Sheet<'a> {
    key: &'a str,
    name: &'a str,
    text: &'a str,
    ifc: (&'a str, &'a str),
    mount: Mount,
    supply: Option<Supply>,
    /// The maker's document: kept inside, never in an output.
    source: &'a str,
    size: [f64; 3],
}

fn done(b: &mut Build, s: Sheet) -> Item {
    let mut c = b.finish(
        &format!("hosp-{}", s.key),
        s.name,
        s.text,
        ObjectCategory::Hospital,
        s.ifc,
        s.mount,
    );
    c.object.supply = s.supply;
    c.source = s.source.into();
    (c, s.size)
}

// ---- beds and stretchers ----

/// What lies on a bed or stretcher: the mattress in sections from the
/// head (at the back), the backrest raised by `up` degrees.
fn lying(b: &mut Build, w: f64, y0: f64, y1: f64, z: f64, up: f64, cover: Look) {
    let l = y0 - y1;
    let t = 0.12;
    let (y_seat, y_leg) = (y0 - 0.38 * l, y0 - 0.6 * l);
    let part = |a: f64, c: f64| {
        soft_box(
            v3(-w / 2.0, c + 0.005, z),
            v3(w / 2.0, a - 0.005, z + t),
            0.04,
            0.02,
        )
    };
    b.add(
        "Mattress",
        cover.clone(),
        raise(part(y0, y_seat), y_seat, z, up),
        false,
    );
    b.add("Mattress", cover.clone(), part(y_seat, y_leg), false);
    b.add("Mattress", cover, part(y_leg, y1), false);
    let pw = (w * 0.7).min(0.65);
    let pl = (0.17 * l).min(0.36);
    b.add(
        "Pillow",
        linen(),
        raise(
            soft_box(
                v3(-pw / 2.0, y0 - 0.04 - pl, z + t),
                v3(pw / 2.0, y0 - 0.04, z + t + 0.08),
                0.05,
                0.035,
            ),
            y_seat,
            z,
            up,
        ),
        false,
    );
    // the plan symbol: the mattress, its sections, the pillow
    let mid = v2(0.0, (y0 + y1) / 2.0);
    b.outline(rrect(mid, w, l, 0.05, 4));
    b.outline(rrect(v2(0.0, y0 - 0.04 - pl / 2.0), pw, pl, 0.05, 4));
    for y in [y_seat, y_leg] {
        b.line(v2(-w / 2.0, y), v2(w / 2.0, y));
    }
    if up > 0.0 {
        // the raised backrest is marked by an arrow to the head
        let (a, c) = (y_seat + 0.04, y_seat + 0.2 * l - 0.02);
        b.line(v2(0.0, a), v2(0.0, c));
        b.line(v2(-0.05, c - 0.07), v2(0.0, c));
        b.line(v2(0.05, c - 0.07), v2(0.0, c));
    }
}

/// An adjustable hospital bed `w` × `l` with its platform `z` up.
fn bed(w: f64, l: f64, z: f64, up: f64, wheel: f64) -> Build {
    let mut b = Build::new();
    let board = 0.04;
    castors(&mut b, w - 0.16, -0.12, -l + 0.12, wheel);
    let base = 2.0 * wheel;
    block(
        &mut b,
        "Base",
        grey(),
        v3(-w / 2.0 + 0.12, -l + 0.15, base),
        v3(w / 2.0 - 0.12, -0.15, base + 0.07),
        false,
    );
    for y in [-0.27 * l, -0.73 * l] {
        block(
            &mut b,
            "Lifting column",
            stainless(),
            v3(-0.11, y - 0.09, base + 0.07),
            v3(0.11, y + 0.09, z - 0.06),
            false,
        );
    }
    block(
        &mut b,
        "Frame",
        grey(),
        v3(-w / 2.0 + 0.05, -l + board, z - 0.06),
        v3(w / 2.0 - 0.05, -board, z),
        false,
    );
    for (name, y, h) in [("Headboard", 0.0, 0.48), ("Footboard", -l + board, 0.38)] {
        b.add(
            name,
            accent(),
            soft_box(
                v3(-w / 2.0 + 0.03, y - board, z - 0.1),
                v3(w / 2.0 - 0.03, y, z + h),
                0.015,
                0.015,
            ),
            true,
        );
    }
    lying(
        &mut b,
        w - 0.14,
        -board - 0.02,
        -l + board + 0.02,
        z,
        up,
        upholstery(),
    );
    // split side rails, the head ones moving with the backrest
    let ys = -board - 0.02 - 0.38 * (l - 2.0 * board - 0.04);
    for s in [-1.0, 1.0] {
        let (x0, x1) = (s * (w / 2.0 - 0.035), s * w / 2.0);
        for (a, c, up) in [
            (-0.1 * l, ys + 0.02, up),
            (ys - 0.06, ys - 0.06 - 0.32 * l, 0.0),
        ] {
            let m = soft_box(
                v3(x0.min(x1), c, z + 0.05),
                v3(x0.max(x1), a, z + 0.42),
                0.015,
                0.012,
            );
            b.add("Side rail", grey(), raise(m, ys, z, up), false);
            b.outline(rrect(
                v2((x0 + x1) / 2.0, (a + c) / 2.0),
                0.035,
                a - c,
                0.01,
                2,
            ));
        }
    }
    b
}

fn beds() -> Vec<Item> {
    let mut out = vec![];
    let icu = "LINET, Multicare LE, brochure_multicare_le_en.pdf: 1050 × 2150 mm, platform 440–820 mm, SWL 250 kg, 370 VA, 230 V";
    for (key, name, up) in [
        ("bed-icu", "Intensive care bed 1050 × 2150", 0.0),
        (
            "bed-icu-raised",
            "Intensive care bed 1050 × 2150, backrest raised",
            45.0,
        ),
    ] {
        out.push(done(
            &mut bed(1.05, 2.15, 0.6, up, 0.075),
            Sheet {
                key,
                name,
                text: "Electric positioning bed of intensive care: platform 440 to 820 mm high, extends to 2370 mm, safe working load 250 kg, 370 VA at 230 V",
                ifc: BED,
                mount: Mount::Wall,
                supply: volts230(370.0),
                source: icu,
                size: [1050.0, 2150.0, 0.0],
            },
        ));
    }
    let ward = "LINET, Eleganza 1, product sheet: 990 × 2180 mm, platform 370–735 mm, 135 kg, castors 125/150 mm";
    for (key, name, up) in [
        ("bed-ward", "Hospital ward bed 990 × 2180", 0.0),
        (
            "bed-ward-raised",
            "Hospital ward bed 990 × 2180, backrest raised",
            45.0,
        ),
    ] {
        out.push(done(
            &mut bed(0.99, 2.18, 0.5, up, 0.075),
            Sheet {
                key,
                name,
                text: "Positioning bed of a standard ward: platform 370 to 735 mm high, weight 135 kg",
                ifc: BED,
                mount: Mount::Wall,
                supply: None,
                source: ward,
                size: [990.0, 2180.0, 0.0],
            },
        ));
    }
    out.push(done(
        &mut bed(1.0, 2.19, 0.55, 0.0, 0.075),
        Sheet {
            key: "bed-acute",
            name: "Acute care bed 1000 × 2190",
            text: "Electric positioning bed of acute care: platform 432 to 813 mm high, extends to 2408 mm, safe working load 250 kg, 370 VA at 230 V",
            ifc: BED,
            mount: Mount::Wall,
            supply: volts230(370.0),
            source: "LINET, Eleganza 5, brochure (US): 39.4 × 86.2 in, extended 94.8 in, 17–32 in, 550 lb, 370 VA",
            size: [1000.0, 2190.0, 0.0],
        },
    ));
    out.push(done(
        &mut bed(1.031, 2.291, 0.5, 0.0, 0.075),
        Sheet {
            key: "bed-bariatric",
            name: "Bariatric bed 1031 × 2291",
            text: "Bed for heavy patients: widens to 1339 mm, extends to 2510 mm, platform 358 to 800 mm high, safe working load 522 kg, 8 A at 230 V",
            ifc: BED,
            mount: Mount::Wall,
            supply: volts230(1840.0),
            source: "Arjo, Citadel Plus Bariatric Care System, data sheet: 40.6–52.7 × 90.2 in, 358–800 mm, SWL 522 kg, 8 A 230 V",
            size: [1031.0, 2291.0, 0.0],
        },
    ));
    out.push(done(
        &mut bed(0.83, 1.51, 0.7, 0.0, 0.0625),
        Sheet {
            key: "bed-child",
            name: "Children's hospital bed 830 × 1510",
            text: "Positioning cot bed for children: platform 580 to 830 mm high, safe working load 80 kg, 370 VA at 230 V",
            ifc: BED,
            mount: Mount::Wall,
            supply: volts230(370.0),
            source: "LINET, Tom 2, product sheet: 830 × 1510 mm, platform 580–830 mm, SWL 80 kg, 370 VA",
            size: [830.0, 1510.0, 0.0],
        },
    ));
    out.push(birthing_bed());
    out.push(cot());
    out
}

fn birthing_bed() -> Item {
    let (w, l, z) = (0.98, 2.121, 0.7);
    let mut b = Build::new();
    castors(&mut b, 0.7, -0.2, -1.4, 0.075);
    block(
        &mut b,
        "Base",
        grey(),
        v3(-0.34, -1.38, 0.15),
        v3(0.34, -0.22, 0.25),
        false,
    );
    block(
        &mut b,
        "Lifting column",
        grey(),
        v3(-0.18, -1.0, 0.25),
        v3(0.18, -0.6, z - 0.06),
        false,
    );
    block(
        &mut b,
        "Frame",
        grey(),
        v3(-w / 2.0 + 0.08, -l + 0.02, z - 0.06),
        v3(w / 2.0 - 0.08, -0.04, z),
        false,
    );
    block(
        &mut b,
        "Headboard",
        accent(),
        v3(-0.42, -0.04, z - 0.1),
        v3(0.42, 0.0, z + 0.4),
        true,
    );
    let ys = -0.06 - 0.38 * (l - 0.06);
    lying(&mut b, w - 0.2, -0.06, -l, z, 45.0, upholstery());
    for s in [-1.0, 1.0] {
        // the side rails with their hand grips and the leg supports
        let x = s * (w / 2.0 - 0.02);
        b.add(
            "Side rail",
            grey(),
            soft_box(
                v3(x - 0.02, ys - 0.5, z + 0.05),
                v3(x + 0.02, ys + 0.2, z + 0.4),
                0.015,
                0.01,
            ),
            true,
        );
        let x = s * (w / 2.0 - 0.13);
        b.add(
            "Leg support",
            accent(),
            soft_box(
                v3(x - 0.08, -l + 0.12, z + 0.3),
                v3(x + 0.08, -l + 0.52, z + 0.42),
                0.05,
                0.03,
            ),
            true,
        );
        b.add(
            "Leg support arm",
            stainless(),
            cylinder(v2(x, -l + 0.32), 0.018, z - 0.02, z + 0.3),
            false,
        );
    }
    done(
        &mut b,
        Sheet {
            key: "bed-birthing",
            name: "Birthing bed 980 × 2121",
            text: "Positioning bed of a delivery room: shortens to 1570 mm, 600 to 1050 mm high, safe working load 240 kg",
            ifc: BED,
            mount: Mount::Wall,
            supply: None,
            source: "LINET, AVE 2 birthing bed, product sheet: 38.6 × 83.5 in (min. 1570 mm), 600–1050 mm, 240 kg",
            size: [980.0, 2121.0, 0.0],
        },
    )
}

/// The newborn cot: length 920 along the wall-to-front axis.
fn cot() -> Item {
    let (w, l, h) = (0.57, 0.92, 1.02);
    let mut b = Build::new();
    castors(&mut b, w - 0.04, -0.03, -l + 0.03, 0.05);
    block(
        &mut b,
        "Base",
        grey(),
        v3(-w / 2.0, -l, 0.1),
        v3(w / 2.0, 0.0, 0.15),
        true,
    );
    b.add(
        "Lifting column",
        stainless(),
        cylinder(v2(0.0, -l / 2.0), 0.04, 0.15, 0.7),
        false,
    );
    let (tw, tl) = (0.465, 0.795);
    let c = v2(0.0, -l / 2.0);
    let r = |d: f64| rrect(c, tw - d, tl - d, 0.06, 4);
    b.add(
        "Tray",
        grey(),
        cuboid(
            v3(-tw / 2.0, c.y - tl / 2.0, 0.7),
            v3(tw / 2.0, c.y + tl / 2.0, 0.73),
        ),
        false,
    );
    b.add(
        "Transparent tub",
        glass(),
        stack(&[(r(0.06), 0.73), (r(0.0), h), (r(0.02), h), (r(0.08), 0.745)]),
        true,
    );
    b.add(
        "Mattress",
        linen(),
        soft_box(
            v3(-0.17, c.y - 0.33, 0.746),
            v3(0.17, c.y + 0.33, 0.8),
            0.04,
            0.02,
        ),
        true,
    );
    done(
        &mut b,
        Sheet {
            key: "cot-newborn",
            name: "Newborn cot 570 × 920",
            text: "Cot with a transparent tub on castors: 1020 mm high, platform 640 to 940 mm, weight 21 kg",
            ifc: BED,
            mount: Mount::Wall,
            supply: None,
            source: "LINET, MiMi newborn cot, product sheet: 920 × 570 × 1020 mm, tub 795 × 465 mm, 640–940 mm, 21 kg",
            size: [570.0, 920.0, 1020.0],
        },
    )
}

/// A transport stretcher `w` × `l`, its litter `lw` wide and `z` up.
fn stretcher(w: f64, l: f64, lw: f64, z: f64, up: f64, wheel: f64, fitted: bool) -> Build {
    let mut b = Build::new();
    castors(&mut b, w - 0.14, -0.2, -l + 0.2, wheel);
    let base = 1.4 * wheel;
    block(
        &mut b,
        "Base",
        accent(),
        v3(-w / 2.0 + 0.13, -l + 0.28, base),
        v3(w / 2.0 - 0.13, -0.28, base + 0.12),
        false,
    );
    for y in [-0.3 * l, -0.7 * l] {
        b.add(
            "Lifting column",
            stainless(),
            cylinder(v2(0.0, y), 0.06, base + 0.12, z - 0.05),
            false,
        );
    }
    block(
        &mut b,
        "Frame",
        grey(),
        v3(-lw / 2.0, -l + 0.06, z - 0.05),
        v3(lw / 2.0, -0.06, z),
        false,
    );
    // bumpers round the ends and push handles at the head
    for y in [0.0, -l + 0.05] {
        block(
            &mut b,
            "Bumper",
            dark(),
            v3(-w / 2.0 + 0.04, y - 0.05, z - 0.07),
            v3(w / 2.0 - 0.04, y, z - 0.01),
            true,
        );
    }
    for s in [-1.0, 1.0] {
        b.add(
            "Push handle",
            stainless(),
            cylinder(v2(s * (lw / 2.0 - 0.03), -0.03), 0.014, z - 0.01, z + 0.25),
            false,
        );
    }
    lying(&mut b, lw - 0.02, -0.08, -l + 0.08, z, up, upholstery());
    // folding rails along the middle
    for s in [-1.0, 1.0] {
        let x = s * (w / 2.0 - 0.015);
        let (a, c) = (-0.27 * l, -0.8 * l);
        for zz in [z + 0.14, z + 0.32] {
            b.add(
                "Side rail",
                stainless(),
                lay(cylinder(v2(x, zz), 0.015, -a, -c)),
                false,
            );
        }
        for y in [a - 0.05, (a + c) / 2.0, c + 0.05] {
            b.add(
                "Side rail",
                stainless(),
                cylinder(v2(x, y), 0.01, z - 0.04, z + 0.32),
                false,
            );
        }
        b.outline(rrect(v2(x, (a + c) / 2.0), 0.03, a - c, 0.01, 2));
    }
    if fitted {
        // the drip pole at the head's corner
        let p = v2(w / 2.0 - 0.1, -0.12);
        b.add(
            "IV pole",
            chrome(),
            cylinder(p, 0.012, z - 0.05, z + 1.1),
            false,
        );
        b.add(
            "IV pole",
            chrome(),
            along_x(cylinder(v2(p.y, z + 1.09), 0.008, p.x - 0.09, p.x + 0.09)),
            false,
        );
        circle(&mut b, p, 0.03);
        // the oxygen bottle lying under the litter
        b.add(
            "Oxygen bottle",
            appliance_white(),
            lay(cylinder(
                v2(0.0, base + 0.12 + 0.08),
                0.07,
                0.38 * l,
                0.62 * l,
            )),
            false,
        );
        // the shelf over the feet with the transport monitor
        let y = -l + 0.3;
        for s in [-1.0, 1.0] {
            b.add(
                "Monitor shelf",
                stainless(),
                cylinder(v2(s * (lw / 2.0 - 0.02), y), 0.012, z, z + 0.36),
                false,
            );
        }
        b.add(
            "Monitor shelf",
            grey(),
            cuboid(
                v3(-lw / 2.0, y - 0.17, z + 0.36),
                v3(lw / 2.0, y + 0.17, z + 0.38),
            ),
            true,
        );
        block(
            &mut b,
            "Transport monitor",
            dark(),
            v3(-0.15, y - 0.07, z + 0.38),
            v3(0.15, y + 0.07, z + 0.62),
            true,
        );
    }
    b
}

fn stretchers() -> Vec<Item> {
    let mut out = vec![];
    let sprint = "LINET, Sprint 200, product sheet: 890 × 2160 mm, platform 530–860 mm, SWL 320 kg, castors 200 mm; accessories IV pole, oxygen bottle holder, 3-in-1 shelf";
    for (key, name, text, up, fitted) in [
        (
            "stretcher",
            "Transport stretcher 890 × 2160",
            "Positioning stretcher for moving patients: platform 530 to 860 mm high, safe working load 320 kg, castors 200 mm",
            0.0,
            false,
        ),
        (
            "stretcher-raised",
            "Transport stretcher 890 × 2160, backrest raised",
            "Positioning stretcher for moving patients: platform 530 to 860 mm high, safe working load 320 kg, castors 200 mm",
            45.0,
            false,
        ),
        (
            "stretcher-fitted",
            "Transport stretcher 890 × 2160 with equipment",
            "Positioning stretcher with a drip pole, an oxygen bottle and a shelf with a monitor: platform 530 to 860 mm high, safe working load 320 kg",
            45.0,
            true,
        ),
    ] {
        out.push(done(
            &mut stretcher(0.89, 2.16, 0.74, 0.7, up, 0.1, fitted),
            Sheet {
                key,
                name,
                text,
                ifc: BED,
                mount: Mount::Wall,
                supply: None,
                source: sprint,
                size: [890.0, 2160.0, 0.0],
            },
        ));
    }
    for (key, name, w, lw, text) in [
        (
            "stretcher-660",
            "Emergency stretcher 864 × 2159",
            0.864,
            0.66,
            "Stretcher of an emergency department, lying surface 660 × 1910: 768 mm wide with the rails down, 527 to 864 mm high, safe working load 318 kg",
        ),
        (
            "stretcher-760",
            "Emergency stretcher 965 × 2159",
            0.965,
            0.76,
            "Stretcher of an emergency department, lying surface 760 × 1910: 775 mm wide with the rails down, 527 to 864 mm high, safe working load 318 kg",
        ),
    ] {
        out.push(done(
            &mut stretcher(w, 2.159, lw, 0.65, 0.0, 0.1, false),
            Sheet {
                key,
                name,
                text,
                ifc: BED,
                mount: Mount::Wall,
                supply: None,
                source: "Stryker, Prime Series stretchers 1105/1115, specification sheet: 2159 mm, 660/760 mm litter, 527–864 mm, 318 kg",
                size: [w * 1000.0, 2159.0, 0.0],
            },
        ));
    }
    out.push(transport_chair());
    out
}

/// A chair's seat, back and arms: `seat` high, `w` between the arms.
fn seat(b: &mut Build, w: f64, y0: f64, y1: f64, seat: f64, top: f64) {
    block(
        b,
        "Seat",
        upholstery(),
        v3(-w / 2.0, y1, seat - 0.09),
        v3(w / 2.0, y0 - 0.08, seat),
        true,
    );
    block(
        b,
        "Backrest",
        upholstery(),
        v3(-w / 2.0, y0 - 0.1, seat - 0.05),
        v3(w / 2.0, y0, top),
        true,
    );
}

fn transport_chair() -> Item {
    let (w, l, h) = (0.718, 1.021, 1.143);
    let mut b = Build::new();
    for s in [-1.0, 1.0] {
        let x = s * (w / 2.0 - 0.02);
        castor(&mut b, x, -0.22, 0.16);
        castor(&mut b, s * (w / 2.0 - 0.06), -l + 0.3, 0.075);
        block(
            &mut b,
            "Armrest",
            dark(),
            v3((x - s * 0.06).min(x), -0.62, 0.72),
            v3((x - s * 0.06).max(x), -0.14, 0.76),
            true,
        );
        b.add(
            "Frame",
            grey(),
            cuboid(v3(x - 0.02, -0.72, 0.3), v3(x + 0.02, -0.14, 0.36)),
            false,
        );
        b.add(
            "Frame",
            grey(),
            cylinder(v2(x, -0.2), 0.015, 0.36, 0.72),
            false,
        );
        b.add(
            "Footrest",
            dark(),
            cuboid(
                v3((s * 0.04).min(s * 0.22), -l, 0.1),
                v3((s * 0.04).max(s * 0.22), -l + 0.24, 0.13),
            ),
            true,
        );
        b.add(
            "Frame",
            grey(),
            cylinder(v2(s * 0.13, -l + 0.23), 0.015, 0.13, 0.46),
            false,
        );
    }
    b.add(
        "Frame",
        grey(),
        cuboid(
            v3(-w / 2.0 + 0.02, -0.72, 0.32),
            v3(w / 2.0 - 0.02, -0.14, 0.443),
        ),
        false,
    );
    seat(&mut b, 0.546, -0.1, -0.8, 0.533, 1.05);
    b.add(
        "Push handle",
        dark(),
        along_x(cylinder(v2(-0.016, h - 0.016), 0.016, -0.3, 0.3)),
        true,
    );
    for s in [-1.0, 1.0] {
        b.add(
            "Push handle",
            dark(),
            cuboid(
                v3(s * 0.28 - 0.015, -0.11, 0.98),
                v3(s * 0.28 + 0.015, -0.016, h - 0.005),
            ),
            false,
        );
    }
    done(
        &mut b,
        Sheet {
            key: "transport-chair",
            name: "Transport chair 718 × 1021",
            text: "Chair for moving sitting patients: seat 546 mm wide and 533 mm high, 1143 mm high, safe working load 227 kg",
            ifc: CHAIR,
            mount: Mount::Floor,
            supply: None,
            source: "Stryker, Prime TC transport chair, specification sheet: 718 × 1021 × 1143 mm, seat 546/533 mm, 227 kg",
            size: [718.0, 1021.0, 1143.0],
        },
    )
}

// ---- imaging ----

/// A patient table on its base in front of a scanner, `z` high.
fn patient_table(b: &mut Build, w: f64, y0: f64, y1: f64, z: f64) {
    let l = y0 - y1;
    let bw = (w - 0.06).min(0.6);
    block(
        b,
        "Table base",
        appliance_white(),
        v3(-bw / 2.0, y1 + 0.03 * l, 0.0),
        v3(bw / 2.0, y1 + 0.7 * l, z - 0.12),
        false,
    );
    block(
        b,
        "Patient table",
        grey(),
        v3(-w / 2.0, y1, z - 0.12),
        v3(w / 2.0, y0, z - 0.05),
        true,
    );
    let mw = (w - 0.08).min(0.45);
    b.add(
        "Mattress",
        upholstery(),
        soft_box(
            v3(-mw / 2.0, y1 + 0.05, z - 0.05),
            v3(mw / 2.0, y0 - 0.02, z),
            0.04,
            0.02,
        ),
        true,
    );
    b.add(
        "Pillow",
        linen(),
        soft_box(
            v3(-0.14, y0 - 0.34, z),
            v3(0.14, y0 - 0.1, z + 0.06),
            0.04,
            0.025,
        ),
        true,
    );
}

struct Scanner {
    /// Gantry width, depth and height, m.
    gantry: [f64; 3],
    bore: f64,
    flare: f64,
    /// Height of the bore's middle.
    iso: f64,
    /// Table width and length and the height it is drawn at.
    table: [f64; 3],
    sign: &'static str,
}

/// How far the table stands in front of the gantry as drawn.
const GAP: f64 = 0.03;

fn scanner(s: &Scanner) -> Build {
    let [w, d, h] = s.gantry;
    let mut b = Build::new();
    let outer = squircle(v2(0.0, h / 2.0), w / 2.0, h / 2.0, 5.0, 64);
    let c = v2(0.0, s.iso);
    b.add(
        "Gantry",
        appliance_white(),
        ring(&outer, c, s.bore / 2.0, s.flare / 2.0, d),
        true,
    );
    // the coloured ring round the opening
    let r = s.flare / 2.0;
    let ring_outer = squircle(c, r + 0.05, r + 0.05, 2.0, 48);
    let mut rim = ring(&ring_outer, c, r + 0.01, r + 0.01, 0.025);
    for v in &mut rim.vertices {
        v.y -= d;
    }
    b.add("Trim ring", accent(), rim, false);
    // a control panel each side of the opening
    let side = r + 0.05 + (w / 2.0 - r - 0.05) / 2.0;
    for x in [-side, side] {
        b.add(
            "Control panel",
            black_glass(),
            cuboid(
                v3(x - 0.07, -d - 0.012, s.iso),
                v3(x + 0.07, -d, s.iso + 0.16),
            ),
            false,
        );
    }
    // the bore, hidden in plan
    for x in [-s.bore / 2.0, s.bore / 2.0] {
        b.line(v2(x, 0.0), v2(x, -d));
    }
    let [tw, tl, tz] = s.table;
    patient_table(&mut b, tw, -d - GAP, -d - GAP - tl, tz);
    b.text(v2(0.0, -d / 2.0), s.sign);
    b
}

fn scanners() -> Vec<Item> {
    let ct = |gantry: [f64; 3], bore: f64, table: [f64; 2]| Scanner {
        gantry,
        bore,
        flare: bore + 0.12,
        iso: gantry[2] * 0.53,
        table: [table[0], table[1], 0.9],
        sign: "CT",
    };
    let mut out = vec![];
    for (key, name, text, s, supply, source) in [
        (
            "ct-70",
            "CT scanner, bore 700",
            "Computed tomography: gantry 2250 × 840 × 1860, 1600 kg, table 700 × 2480 up to 950 mm high, connected load up to 115 kVA",
            ct([2.25, 0.84, 1.86], 0.7, [0.7, 2.48]),
            own(115_000.0, true),
            "Siemens, SOMATOM go.Top, tender technical data: gantry 2250 × 840 × 1860 mm, 1600 kg, table 700 × 2480 mm, ≤ 115 kVA; bore 70 cm (siemens-healthineers.com)",
        ),
        (
            "ct-70-compact",
            "CT scanner, bore 700, compact",
            "Computed tomography: gantry 2042 × 1021 × 1938, 1558 kg, table 650 × 2370, 488 to 1046 mm high",
            ct([2.042, 1.021, 1.938], 0.7, [0.65, 2.37]),
            own(0.0, true),
            "GE, Revolution Maxima, HCAI OSP-0628: gantry 80.4 × 40.2 × 76.3 in, 3434 lb, table 650 × 2370 mm; bore 70 cm (oncologysystems.com comparison chart)",
        ),
        (
            "ct-78",
            "CT scanner, bore 780, wide detector",
            "Computed tomography of a whole organ in one turn: gantry 2271 × 960 × 1925, 2346 kg, table 660 × 2390 (to 4023), 470 to 1041 mm high",
            ct([2.271, 0.96, 1.925], 0.78, [0.66, 2.39]),
            own(0.0, true),
            "Canon, Aquilion ONE PRISM, HCAI OSP-0630: gantry 89.4 × 37.8 × 75.8 in, 5171 lb, couch 660 × 2390 mm; bore 78 cm (us.medical.canon)",
        ),
        (
            "ct-78-dual",
            "CT scanner, bore 780, dual source",
            "Computed tomography with two X-ray tubes: gantry 2400 × 1181 × 1989, 2676 kg, table 749 × 2553 (to 4559), 617 to 1059 mm high",
            ct([2.4, 1.181, 1.989], 0.78, [0.749, 2.553]),
            own(0.0, true),
            "Siemens, SOMATOM Force, HCAI OSP-0679: gantry 94.5 × 46.5 × 78.3 in, 5900 lb, table 749 × 2553 mm; bore 78 cm (oncologysystems.com comparison chart)",
        ),
        (
            "ct-80",
            "CT scanner, bore 800",
            "Computed tomography: gantry 2365 × 1428 × 2005, 2875 kg, table 610 × 2972, 799 kg",
            ct([2.365, 1.4275, 2.005], 0.8, [0.61, 2.972]),
            own(0.0, true),
            "GE, Revolution CT, Pre-Installation Manual 5418654-1EN: gantry 2365 × 1427.5 × 2005 mm, 2874.5 kg, table 610 × 2972 mm, 799 kg; bore 80 cm (oncologysystems.com comparison chart)",
        ),
        (
            "ct-82",
            "CT scanner, bore 820",
            "Computed tomography with a wide opening for interventions: gantry 2535 × 958 × 1984, table 701 × 2479, 610 to 1034 mm high",
            ct([2.535, 0.958, 1.984], 0.82, [0.701, 2.479]),
            own(0.0, true),
            "Siemens, SOMATOM X.ceed, HCAI OSP-0723: gantry 99.8 × 37.7 × 78.1 in, table 701 × 2479 mm; bore 82 cm (oncologysystems.com comparison chart)",
        ),
    ] {
        let size = [
            s.gantry[0] * 1000.0,
            (s.gantry[1] + GAP + s.table[1]) * 1000.0,
            s.gantry[2] * 1000.0,
        ];
        out.push(done(
            &mut scanner(&s),
            Sheet {
                key,
                name,
                text,
                ifc: DEVICE,
                mount: Mount::Floor,
                supply,
                source,
                size,
            },
        ));
    }
    let pet = Scanner {
        gantry: [2.344, 1.359, 2.037],
        bore: 0.78,
        flare: 0.9,
        iso: 1.08,
        table: [0.406, 3.759, 0.95],
        sign: "PET",
    };
    out.push(done(
        &mut scanner(&pet),
        Sheet {
            key: "pet-ct",
            name: "PET/CT scanner",
            text: "Positron emission and computed tomography: gantry 2344 × 1359 × 2037, 3040 kg, table 406 × 3759",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: own(0.0, true),
            source: "Siemens, Biograph Vision 600, HCAI OSP-0439: gantry 92.3 × 53.5 × 80.2 in, 6701 lb, table 16 × 148 × 46 in (bore drawn 780 mm)",
            size: [2344.0, 1359.0 + 30.0 + 3759.0, 2037.0],
        },
    ));
    let mr = Scanner {
        gantry: [2.278, 1.838, 2.505],
        bore: 0.7,
        flare: 0.95,
        iso: 1.07,
        table: [0.56, 2.5, 0.947],
        sign: "MR",
    };
    out.push(done(
        &mut scanner(&mr),
        Sheet {
            key: "mri-15",
            name: "MRI scanner 1.5 T, bore 700",
            text: "Magnetic resonance: magnet 2278 × 1838 × 2505, 3700 kg, table 560 × 2500 × 947, 260 kg; needs a shielded room and its technical cabinets",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: own(0.0, true),
            source: "Philips, Ingenia Ambition 1.5T S/X, Room Requirements and Technical Specifications: magnet 2278 × 1838 × 2505 mm, 3700 kg, table 2500 × 560 × 947 mm, 260 kg; bore 700, flare 950 mm (data sheet)",
            size: [2278.0, 1838.0 + 30.0 + 2500.0, 2505.0],
        },
    ));
    out.push(linac());
    out
}

/// The ring linear accelerator: a six-sided housing, its bore 1000 and
/// isocentre 1100 above the floor, 3400 long with its couch.
fn linac() -> Item {
    let (w, d, h) = (2.82, 1.1, 2.63);
    let mut b = Build::new();
    let c = v2(0.0, 1.1);
    let shape = [
        v2(-0.95, 0.0),
        v2(0.95, 0.0),
        v2(w / 2.0, 0.75),
        v2(w / 2.0, 1.65),
        v2(0.75, h),
        v2(-0.75, h),
        v2(-w / 2.0, 1.65),
        v2(-w / 2.0, 0.75),
    ];
    // more points along each side, for a round bore
    let outer: Vec<DVec2> = (0..shape.len())
        .flat_map(|i| {
            let (p, q) = (shape[i], shape[(i + 1) % shape.len()]);
            (0..8).map(move |k| p.lerp(q, k as f64 / 8.0))
        })
        .collect();
    b.add(
        "Gantry",
        appliance_white(),
        ring(&outer, c, 0.5, 0.56, d),
        true,
    );
    for x in [-0.5, 0.5] {
        b.line(v2(x, 0.0), v2(x, -d));
    }
    patient_table(&mut b, 0.56, -d - GAP, -3.4, 1.0);
    b.text(v2(0.0, -d / 2.0), "LINAC");
    done(
        &mut b,
        Sheet {
            key: "linac-ring",
            name: "Linear accelerator, ring gantry",
            text: "Radiotherapy: gantry 2820 × 1100 × 2630, bore 1000, isocentre 1100 mm above the floor, 3400 mm long with the couch, 4914 kg, 18 kVA at 400 V; needs a shielded bunker",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: own(18_000.0, true),
            source: "Varian, Halcyon, Installation Planning Guide P1029751 fig. 2-1: 2820 × 1100 × 2630 mm, length 3400 mm, isocentre 1100 mm, bore 1000 mm, 4914 kg, 18 kVA 400 V 3N",
            size: [2820.0, 3400.0, 2630.0],
        },
    )
}

/// A long table lying side on to the wall, on one column.
fn side_table(b: &mut Build, l: f64, d: f64, y0: f64, z: f64, foot: f64) {
    block(
        b,
        "Table base",
        appliance_white(),
        v3(-foot / 2.0, y0 - d + 0.08, 0.0),
        v3(foot / 2.0, y0 - 0.08, z - 0.1),
        true,
    );
    block(
        b,
        "Table top",
        grey(),
        v3(-l / 2.0, y0 - d, z - 0.1),
        v3(l / 2.0, y0, z - 0.04),
        true,
    );
    b.add(
        "Table top",
        upholstery(),
        soft_box(
            v3(-l / 2.0 + 0.04, y0 - d + 0.08, z - 0.04),
            v3(l / 2.0 - 0.04, y0 - 0.08, z),
            0.03,
            0.015,
        ),
        true,
    );
}

fn xray() -> Vec<Item> {
    let ysio = "Siemens, YSIO MAX, HCAI OSP-0712";
    let mut out = vec![];
    // the examination table
    let mut b = Build::new();
    side_table(&mut b, 2.41, 0.8, 0.0, 0.75, 0.9);
    b.line(v2(-1.165, -0.4), v2(1.165, -0.4));
    b.text(v2(-0.8, -0.25), "RTG");
    out.push(done(
        &mut b,
        Sheet {
            key: "xray-table",
            name: "X-ray table 2410 × 800",
            text: "Examination table of an X-ray room: 515 to 955 mm high",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: None,
            source: &format!("{ysio}: patient table 2410 × 800 × 515–955 mm"),
            size: [2410.0, 800.0, 750.0],
        },
    ));
    // the wall stand
    let mut b = Build::new();
    b.add(
        "Base",
        grey(),
        cuboid(v3(-0.381, -0.62, 0.0), v3(0.381, 0.0, 0.05)),
        true,
    );
    block(
        &mut b,
        "Column",
        appliance_white(),
        v3(-0.14, -0.3, 0.05),
        v3(0.14, -0.04, 2.159),
        true,
    );
    block(
        &mut b,
        "Detector arm",
        grey(),
        v3(-0.1, -1.142, 1.15),
        v3(0.1, -0.3, 1.3),
        true,
    );
    block(
        &mut b,
        "Detector",
        appliance_white(),
        v3(-0.33, -1.242, 0.9),
        v3(0.33, -1.142, 1.56),
        true,
    );
    b.text(v2(0.0, -0.32), "RTG");
    out.push(done(
        &mut b,
        Sheet {
            key: "xray-wall-stand",
            name: "X-ray wall stand",
            text: "Vertical stand with the detector for standing patients: 762 × 1242 × 2159",
            ifc: DEVICE,
            mount: Mount::Wall,
            supply: None,
            source: &format!("{ysio}: bucky wall stand 762 × 1242 × 2159 mm"),
            size: [762.0, 1242.0, 2159.0],
        },
    ));
    // the ceiling stand on its rails
    let (w, l, h) = (3.023, 4.242, 1.6);
    let mut b = Build::new();
    for x in [-w / 2.0 + 0.05, w / 2.0 - 0.05] {
        b.add(
            "Ceiling rail",
            stainless(),
            cuboid(v3(x - 0.05, -l, h - 0.08), v3(x + 0.05, 0.0, h)),
            true,
        );
    }
    let y = -l / 2.0;
    b.add(
        "Bridge",
        grey(),
        cuboid(
            v3(-w / 2.0, y - 0.3, h - 0.16),
            v3(w / 2.0, y + 0.3, h - 0.08),
        ),
        true,
    );
    for (r, z0, z1) in [
        (0.16, h - 0.5, h - 0.16),
        (0.12, h - 0.85, h - 0.5),
        (0.08, 0.35, h - 0.85),
    ] {
        b.add(
            "Telescopic column",
            appliance_white(),
            cylinder(v2(0.0, y), r, z0, z1),
            r == 0.16,
        );
    }
    b.add(
        "X-ray tube",
        appliance_white(),
        along_x(cylinder(v2(y, 0.24), 0.12, -0.28, 0.28)),
        true,
    );
    block(
        &mut b,
        "Collimator",
        dark(),
        v3(-0.12, y - 0.12, 0.0),
        v3(0.12, y + 0.12, 0.14),
        false,
    );
    b.text(v2(0.5, y), "RTG");
    out.push(done(
        &mut b,
        Sheet {
            key: "xray-ceiling-stand",
            name: "X-ray tube on a ceiling stand",
            text:
                "X-ray tube on ceiling rails 3023 × 4242: reaches 838 to 2642 mm below the ceiling",
            ifc: DEVICE,
            mount: Mount::Ceiling,
            supply: None,
            source: &format!("{ysio}: ceiling tube stand 3023 × 4242 × 838–2642 mm"),
            size: [3023.0, 4242.0, 0.0],
        },
    ));
    // the generator's cabinet
    let mut b = Build::new();
    cabinet_box(&mut b, 0.711, 0.432, 2.007, 1);
    b.text(v2(0.0, -0.216), "RTG");
    out.push(done(
        &mut b,
        Sheet {
            key: "xray-generator",
            name: "X-ray generator cabinet",
            text: "Cabinet of the X-ray generator: 711 × 432 × 2007, on its own three-phase supply",
            ifc: DEVICE,
            mount: Mount::Wall,
            supply: own(0.0, true),
            source: &format!("{ysio}: generator cabinet 711 × 432 × 2007 mm"),
            size: [711.0, 432.0, 2007.0],
        },
    ));
    // fluoroscopy: the table with its tower over it
    let (w, d, h) = (1.999, 1.651, 1.59);
    let mut b = Build::new();
    side_table(&mut b, w, 0.8, -d + 0.8, 0.85, 1.0);
    block(
        &mut b,
        "Column",
        appliance_white(),
        v3(-0.25, -0.75, 0.0),
        v3(0.25, 0.0, 1.45),
        true,
    );
    block(
        &mut b,
        "Detector arm",
        appliance_white(),
        v3(-0.18, -1.0, 1.25),
        v3(0.18, -0.6, 1.45),
        true,
    );
    block(
        &mut b,
        "Detector",
        grey(),
        v3(-0.3, -1.55, 1.2),
        v3(0.3, -0.95, h),
        true,
    );
    b.text(v2(0.6, -d + 0.4), "RTG");
    out.push(done(
        &mut b,
        Sheet {
            key: "fluoroscopy",
            name: "Fluoroscopy unit",
            text:
                "X-ray unit with continuous imaging, the table with its tower: 1999 × 1651 × 1590",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: own(0.0, true),
            source: "Philips, ProxiDiagnost stand, HCAI OSP-0479: 78.7 × 65.0 × 62.6 in",
            size: [1999.0, 1651.0, 1590.0],
        },
    ));
    // the table of an angiography room
    let (l, d, z) = (3.515, 0.686, 0.965);
    let mut b = Build::new();
    block(
        &mut b,
        "Table base",
        appliance_white(),
        v3(0.35, -d + 0.05, 0.0),
        v3(1.25, -0.05, z - 0.12),
        true,
    );
    block(
        &mut b,
        "Table top",
        grey(),
        v3(-l / 2.0, -d, z - 0.12),
        v3(l / 2.0, 0.0, z - 0.06),
        true,
    );
    b.add(
        "Table top",
        upholstery(),
        soft_box(
            v3(-l / 2.0 + 0.03, -d + 0.08, z - 0.06),
            v3(l / 2.0 - 0.6, -0.08, z),
            0.04,
            0.02,
        ),
        true,
    );
    out.push(done(
        &mut b,
        Sheet {
            key: "angio-table",
            name: "Angiography table 3515 × 686",
            text: "Patient table of an angiography room: 965 mm high; the C-arm is not part of it",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: own(0.0, true),
            source: "Siemens, Artis patient table, HCAI OSP-0545: 138.4 × 27.0 × 38.0 in",
            size: [3515.0, 686.0, 965.0],
        },
    ));
    out.extend(mobile_xray());
    out
}

fn mobile_xray() -> Vec<Item> {
    let mut out = vec![];
    // the C-arm: its cart at the back, the C before it
    let (w, l, h) = (0.8, 1.88, 1.59);
    let mut b = Build::new();
    castors(&mut b, 0.6, -0.05, -1.0, 0.06);
    b.add(
        "Base",
        grey(),
        cuboid(v3(-0.3, -1.05, 0.12), v3(0.3, 0.0, 0.18)),
        false,
    );
    block(
        &mut b,
        "Cart",
        appliance_white(),
        v3(-w / 2.0, -0.62, 0.18),
        v3(w / 2.0, -0.02, 1.0),
        true,
    );
    b.add(
        "Push handle",
        stainless(),
        along_x(cylinder(v2(-0.014, 0.95), 0.014, -0.35, 0.35)),
        true,
    );
    block(
        &mut b,
        "Lifting column",
        grey(),
        v3(-0.12, -0.82, 0.3),
        v3(0.12, -0.6, 1.15),
        true,
    );
    // the C stands in the plane of the cart's axis: made in x and
    // height, turned to face the front
    let (r, zc) = (0.72, 0.84);
    let yc = -l + 0.33;
    let mut c = arc(v2(0.0, zc), r - 0.09, r, -80.0, 80.0, 0.05, -0.05);
    for v in &mut c.vertices {
        // x to the back, y across: a quarter turn anticlockwise
        *v = v3(-v.y, yc + v.x, v.z);
    }
    // the turned C is cut to the space the data sheet gives it
    b.add("C-arm", appliance_white(), c, true);
    let det = |b: &mut Build, name: &str, r: f64, z0: f64, z1: f64, l: Look| {
        b.add(name, l, cylinder(v2(0.0, yc), r, z0, z1), true);
    };
    det(&mut b, "Detector", 0.2, 1.36, h, grey());
    det(&mut b, "X-ray tube", 0.15, 0.1, 0.34, dark());
    b.add(
        "Detector arm",
        grey(),
        cuboid(v3(-0.05, yc, 1.44), v3(0.05, yc + 0.2, 1.54)),
        false,
    );
    b.add(
        "Detector arm",
        grey(),
        cuboid(v3(-0.05, yc, 0.13), v3(0.05, yc + 0.2, 0.23)),
        false,
    );
    b.add(
        "Bumper",
        dark(),
        cuboid(v3(-0.06, -l, 1.42), v3(0.06, yc - 0.15, 1.5)),
        false,
    );
    b.text(v2(0.0, -0.32), "RTG");
    out.push(done(
        &mut b,
        Sheet {
            key: "c-arm",
            name: "Mobile C-arm",
            text: "Mobile X-ray unit for operating theatres: 800 × 1880 × 1590, 396 kg, 16 A at 230 V",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: own(3680.0, false),
            source: "Ziehm, Vision RFD, data sheet: 1880 × 800 × 1590 mm, 396 kg, 16 A 230 V",
            size: [800.0, 1880.0, 1590.0],
        },
    ));
    let mut b = Build::new();
    cart(&mut b, 0.7, 0.71, 0.95);
    b.add(
        "Column",
        stainless(),
        cylinder(v2(0.0, -0.3), 0.03, 0.95, 1.3),
        false,
    );
    screen(&mut b, 0.0, -0.28, 1.3, 0.68, 0.45);
    out.push(done(
        &mut b,
        Sheet {
            key: "c-arm-monitor",
            name: "Monitor cart of a mobile C-arm",
            text: "Cart with the screens of a mobile C-arm: 700 × 710 × 1750",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: None,
            source: "Ziehm, Vision RFD, data sheet: monitor cart 710 × 700 × 1750 mm",
            size: [700.0, 710.0, 1750.0],
        },
    ));
    // the mobile X-ray for wards
    let (w, l, h) = (0.598, 1.278, 1.57);
    let mut b = Build::new();
    castor(&mut b, -w / 2.0 + 0.02, -0.35, 0.16);
    castor(&mut b, w / 2.0 - 0.02, -0.35, 0.16);
    castor(&mut b, -0.2, -1.0, 0.07);
    castor(&mut b, 0.2, -1.0, 0.07);
    block(
        &mut b,
        "Cart",
        appliance_white(),
        v3(-0.25, -0.8, 0.12),
        v3(0.25, -0.03, 0.95),
        true,
    );
    b.add(
        "Push handle",
        dark(),
        along_x(cylinder(v2(-0.016, 0.98), 0.016, -0.25, 0.25)),
        true,
    );
    b.add(
        "Base",
        grey(),
        cuboid(v3(-0.24, -1.05, 0.12), v3(0.24, -0.78, 0.22)),
        true,
    );
    b.add(
        "Column",
        appliance_white(),
        cylinder(v2(0.0, -0.9), 0.08, 0.22, h),
        true,
    );
    block(
        &mut b,
        "Arm",
        appliance_white(),
        v3(-0.06, -1.1, 1.3),
        v3(0.06, -0.9, 1.44),
        false,
    );
    b.add(
        "X-ray tube",
        grey(),
        along_x(cylinder(v2(-l + 0.13, 1.3), 0.13, -0.2, 0.2)),
        true,
    );
    b.text(v2(0.0, -0.4), "RTG");
    out.push(done(
        &mut b,
        Sheet {
            key: "xray-mobile",
            name: "Mobile X-ray unit",
            text: "Mobile X-ray unit for wards and intensive care: 598 × 1278 × 1570, 380 kg",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: None,
            source: "Siemens, Mobilett Elara Max, data sheet: 1278 × 598 × 1570 mm, 380 kg",
            size: [598.0, 1278.0, 1570.0],
        },
    ));
    // the ultrasound scanner
    let (w, d, h) = (0.585, 0.901, 1.3);
    let mut b = Build::new();
    castors(&mut b, w, -0.02, -d + 0.02, 0.07);
    block(
        &mut b,
        "Base",
        grey(),
        v3(-w / 2.0 + 0.04, -d, 0.12),
        v3(w / 2.0 - 0.04, 0.0, 0.2),
        true,
    );
    block(
        &mut b,
        "Cart",
        appliance_white(),
        v3(-0.2, -0.58, 0.2),
        v3(0.2, -0.05, 0.72),
        true,
    );
    block(
        &mut b,
        "Console",
        grey(),
        v3(-w / 2.0, -d + 0.02, 0.72),
        v3(w / 2.0, -0.3, 0.82),
        true,
    );
    b.add(
        "Column",
        dark(),
        cylinder(v2(0.0, -0.36), 0.03, 0.82, 1.0),
        false,
    );
    screen(&mut b, 0.0, -0.36, 0.95, 0.54, h - 0.95);
    b.text(v2(0.0, -0.65), "USG");
    out.push(done(
        &mut b,
        Sheet {
            key: "ultrasound",
            name: "Ultrasound scanner",
            text: "Ultrasound scanner on castors: 585 × 901 × 1300, 126 kg, 900 VA at 230 V",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: volts230(900.0),
            source: "GE, LOGIQ E10, data sheet: 585 × 901 × 1300 mm, 126 kg, 900 VA",
            size: [585.0, 901.0, 1300.0],
        },
    ));
    // the panoramic dental X-ray
    let (w, d, h) = (1.25, 1.27, 2.34);
    let mut b = Build::new();
    b.add(
        "Base",
        grey(),
        cuboid(v3(-0.3, -0.75, 0.0), v3(0.3, 0.0, 0.04)),
        false,
    );
    block(
        &mut b,
        "Column",
        appliance_white(),
        v3(-0.13, -0.2, 0.04),
        v3(0.13, 0.0, h),
        true,
    );
    block(
        &mut b,
        "Arm",
        appliance_white(),
        v3(-0.12, -0.8, h - 0.22),
        v3(0.12, -0.2, h - 0.04),
        true,
    );
    let c = v2(0.0, -d + 0.52);
    b.add(
        "C-arm",
        appliance_white(),
        cuboid(
            v3(-w / 2.0, c.y - 0.1, h - 0.36),
            v3(w / 2.0, c.y + 0.1, h - 0.22),
        ),
        true,
    );
    block(
        &mut b,
        "X-ray tube",
        appliance_white(),
        v3(-w / 2.0, c.y - 0.14, 1.3),
        v3(-w / 2.0 + 0.24, c.y + 0.14, h - 0.36),
        true,
    );
    block(
        &mut b,
        "Detector",
        grey(),
        v3(w / 2.0 - 0.14, c.y - 0.14, 1.35),
        v3(w / 2.0, c.y + 0.14, h - 0.36),
        true,
    );
    block(
        &mut b,
        "Chin rest",
        dark(),
        v3(-0.1, -d, 1.25),
        v3(0.1, -0.2, 1.3),
        true,
    );
    circle(&mut b, c, 0.1);
    b.text(v2(0.34, -0.32), "RTG");
    out.push(done(
        &mut b,
        Sheet {
            key: "xray-dental-panoramic",
            name: "Panoramic dental X-ray unit",
            text: "Panoramic and 3D dental X-ray unit: 1250 × 1270, 1560 to 2340 mm high (drawn at its highest), 113 kg",
            ifc: DEVICE,
            mount: Mount::Wall,
            supply: None,
            source: "Planmeca, ProMax 3D, technical specifications: 1250 × 1270 × 1560–2340 mm, 113 kg",
            size: [1250.0, 1270.0, 2340.0],
        },
    ));
    out
}

// ---- carts and cabinets ----

/// A device's cart `w` × `d` on castors, its body up to `z`.
fn cart(b: &mut Build, w: f64, d: f64, z: f64) {
    castors(b, w, -0.02, -d + 0.02, 0.06);
    block(
        b,
        "Base",
        grey(),
        v3(-w / 2.0, -d, 0.1),
        v3(w / 2.0, 0.0, 0.17),
        true,
    );
    block(
        b,
        "Cart",
        appliance_white(),
        v3(-w / 2.0 + 0.06, -d + 0.12, 0.17),
        v3(w / 2.0 - 0.06, -0.04, z),
        true,
    );
}

/// A standing cabinet with `doors` along its front.
fn cabinet_box(b: &mut Build, w: f64, d: f64, h: f64, doors: usize) {
    b.add(
        "Carcass",
        appliance_white(),
        cuboid(v3(-w / 2.0, -d + 0.02, 0.0), v3(w / 2.0, 0.0, h)),
        false,
    );
    let dw = w / doors as f64;
    for i in 0..doors {
        let x0 = -w / 2.0 + i as f64 * dw;
        b.add(
            "Door",
            grey(),
            cuboid(
                v3(x0 + 0.004, -d, 0.06),
                v3(x0 + dw - 0.004, -d + 0.02, h - 0.01),
            ),
            false,
        );
    }
    b.outline(rrect(v2(0.0, -d / 2.0), w, d, 0.0, 0));
    b.line(v2(-w / 2.0, -d + 0.02), v2(w / 2.0, -d + 0.02));
}

// ---- operating theatre and intensive care ----

fn theatre() -> Vec<Item> {
    let mut out = vec![];
    // the operating table, head to the back
    let (w, z) = (0.59, 0.85);
    let mut b = Build::new();
    block(
        &mut b,
        "Base",
        stainless(),
        v3(-0.25, -1.5, 0.0),
        v3(0.25, -0.5, 0.12),
        true,
    );
    block(
        &mut b,
        "Lifting column",
        stainless(),
        v3(-0.13, -1.15, 0.12),
        v3(0.13, -0.8, z - 0.12),
        false,
    );
    let mut y = 0.0;
    for (i, part) in [0.3, 0.6, 0.5, 0.66].into_iter().enumerate() {
        let tw = if i == 0 { 0.36 } else { 0.52 };
        b.add(
            "Table top",
            stainless(),
            cuboid(
                v3(-tw / 2.0, y - part + 0.005, z - 0.12),
                v3(tw / 2.0, y - 0.005_f64.min(i as f64), z - 0.08),
            ),
            false,
        );
        b.add(
            "Mattress",
            dark(),
            soft_box(
                v3(
                    -tw / 2.0,
                    y - part + 0.005_f64.min((3 - i) as f64),
                    z - 0.08,
                ),
                v3(tw / 2.0, y - 0.005_f64.min(i as f64), z),
                0.03,
                0.02,
            ),
            true,
        );
        if i > 0 {
            for s in [-1.0, 1.0] {
                let x = s * (w / 2.0 - 0.006);
                b.add(
                    "Accessory rail",
                    stainless(),
                    cuboid(
                        v3(x - 0.006, y - part + 0.04, z - 0.115),
                        v3(x + 0.006, y - 0.04, z - 0.085),
                    ),
                    true,
                );
                let xm = s * (0.26 + w / 2.0 - 0.012) / 2.0;
                b.add(
                    "Accessory rail",
                    stainless(),
                    cuboid(
                        v3(xm - 0.012, y - part / 2.0 - 0.01, z - 0.11),
                        v3(xm + 0.012, y - part / 2.0 + 0.01, z - 0.09),
                    ),
                    false,
                );
            }
        }
        y -= part;
    }
    out.push(done(
        &mut b,
        Sheet {
            key: "operating-table",
            name: "Operating table 2060 × 590",
            text: "Positioning operating table: top 2060 × 520 (590 with its rails), 600 to 950 mm high",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: None,
            source: "Mindray, HyBase 6100, data sheet: 2060 × 520 mm (590 with rails), 600–950 mm",
            size: [590.0, 2060.0, 850.0],
        },
    ));
    out.push(surgical_light());
    // the anaesthesia machine
    let (w, d, h) = (1.15, 0.79, 1.48);
    let mut b = Build::new();
    castors(&mut b, 0.8, -0.02, -d + 0.02, 0.06);
    b.add(
        "Base",
        grey(),
        cuboid(v3(-0.4, -d, 0.1), v3(0.4, 0.0, 0.17)),
        false,
    );
    block(
        &mut b,
        "Cart",
        appliance_white(),
        v3(-0.38, -0.6, 0.17),
        v3(0.38, -0.04, 0.85),
        true,
    );
    for i in 0..3 {
        let z = 0.22 + i as f64 * 0.2;
        b.add(
            "Drawer",
            grey(),
            cuboid(v3(-0.32, -0.615, z), v3(0.2, -0.6, z + 0.18)),
            false,
        );
    }
    b.add(
        "Worktop",
        stainless(),
        cuboid(v3(-0.4, -d, 0.85), v3(0.4, -0.04, 0.88)),
        true,
    );
    block(
        &mut b,
        "Body",
        appliance_white(),
        v3(-0.38, -0.32, 0.88),
        v3(0.38, -0.04, 1.4),
        true,
    );
    screen(&mut b, -0.05, -0.36, 1.08, 0.45, h - 1.08);
    b.add(
        "Breathing system",
        grey(),
        cylinder(v2(0.5, -0.45), 0.075, 0.7, 1.05),
        true,
    );
    b.add(
        "Arm",
        stainless(),
        cuboid(v3(0.38, -0.47, 0.76), v3(0.5, -0.43, 0.8)),
        false,
    );
    for x in [-0.25, -0.12] {
        b.add(
            "Vaporiser",
            accent(),
            cylinder(v2(x, -0.42), 0.05, 0.9, 1.04),
            false,
        );
    }
    b.add(
        "Side shelf",
        grey(),
        cuboid(v3(-w / 2.0, -0.55, 0.8), v3(-0.38, -0.15, 0.83)),
        true,
    );
    out.push(done(
        &mut b,
        Sheet {
            key: "anaesthesia",
            name: "Anaesthesia machine",
            text: "Anaesthesia workstation on castors: 1150 × 790 × 1480, 150 kg, up to 2.2 kW with its sockets; plugs into O2, AIR, N2O and AGSS outlets",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: volts230(2200.0),
            source: "Dräger, Perseus A500, technical data: 1150 × 790 × 1480 mm, 150 kg, max. 2.2 kW with auxiliary sockets",
            size: [1150.0, 790.0, 1480.0],
        },
    ));
    for (key, name, text, w, d, h, watts, source) in [
        (
            "ventilator",
            "Lung ventilator on a trolley",
            "Intensive care ventilator: 579 × 775 × 1412, 58.5 kg, 300 W at 230 V; plugs into O2 and AIR outlets",
            0.579,
            0.775,
            1.412,
            300.0,
            "Dräger, Evita V800 on trolley, technical data: 22.8 × 30.5 × 55.6 in, 58.5 kg, 300 W",
        ),
        (
            "ventilator-compact",
            "Lung ventilator, compact",
            "Intensive care ventilator: 647 × 547 × 1368, 35 kg, 210 VA at 230 V; plugs into O2 and AIR outlets",
            0.647,
            0.547,
            1.368,
            210.0,
            "Getinge, Servo-u on mobile cart, data sheet: 647 × 547 × 1368 mm, 35 kg, 210 VA",
        ),
    ] {
        let mut b = Build::new();
        castors(&mut b, w, -0.02, -d + 0.02, 0.06);
        b.add(
            "Base",
            grey(),
            cuboid(v3(-w / 2.0, -d, 0.12), v3(w / 2.0, 0.0, 0.17)),
            true,
        );
        b.add(
            "Column",
            appliance_white(),
            cuboid(
                v3(-0.07, -d / 2.0 - 0.07, 0.17),
                v3(0.07, -d / 2.0 + 0.07, 0.8),
            ),
            false,
        );
        block(
            &mut b,
            "Body",
            appliance_white(),
            v3(-0.18, -d / 2.0 - 0.17, 0.75),
            v3(0.18, -d / 2.0 + 0.17, 1.05),
            true,
        );
        screen(&mut b, 0.0, -d / 2.0, 1.05, 0.44, h - 1.05);
        out.push(done(
            &mut b,
            Sheet {
                key,
                name,
                text,
                ifc: DEVICE,
                mount: Mount::Floor,
                supply: volts230(watts),
                source,
                size: [w * 1000.0, d * 1000.0, h * 1000.0],
            },
        ));
    }
    out.extend(theatre_furniture());
    out
}

/// A theatre light hung from the ceiling: its head Ø 620; the arms and
/// the drop below the ceiling are only drawn.
fn surgical_light() -> Item {
    let (r, h) = (0.31, 1.0);
    let mut b = Build::new();
    let (head, pivot) = (v2(0.0, -1.2), v2(0.0, -0.15));
    b.add(
        "Ceiling plate",
        appliance_white(),
        cylinder(pivot, 0.15, h - 0.06, h),
        true,
    );
    b.add(
        "Column",
        appliance_white(),
        cylinder(pivot, 0.045, 0.62, h - 0.06),
        false,
    );
    b.add(
        "Arm",
        appliance_white(),
        cuboid(v3(-0.04, head.y, 0.62), v3(0.04, pivot.y, 0.7)),
        true,
    );
    b.add(
        "Column",
        appliance_white(),
        cylinder(head, 0.025, 0.1, 0.62),
        false,
    );
    b.add(
        "Light head",
        appliance_white(),
        cylinder(head, r, 0.02, 0.1),
        true,
    );
    b.add(
        "Light source",
        look("Light source", "glass", Hatch::Empty, [255, 250, 225], 0.1),
        cylinder(head, r - 0.04, 0.0, 0.02),
        true,
    );
    b.line(head - DVec2::X * r, head + DVec2::X * r);
    b.line(head - DVec2::Y * r, head + DVec2::Y * r);
    done(
        &mut b,
        Sheet {
            key: "surgical-light",
            name: "Surgical light, head 620",
            text: "Ceiling light of an operating theatre, its head 620 mm across; the length of its arms and its height are drawn only by way of example",
            ifc: DEVICE,
            mount: Mount::Ceiling,
            supply: None,
            source: "Dräger, Polaris 600, data sheet: light head Ø 620 mm (arms not given, schematic)",
            size: [620.0, 0.0, 0.0],
        },
    )
}

fn theatre_furniture() -> Vec<Item> {
    let mut out = vec![];
    // the instrument table
    let (w, d, z) = (0.74, 0.5, 0.91);
    let mut b = Build::new();
    castors(&mut b, w, 0.0, -d, 0.04);
    for x in [-w / 2.0 + 0.03, w / 2.0 - 0.03] {
        b.add(
            "Frame",
            stainless(),
            cuboid(v3(x - 0.02, -d, 0.08), v3(x + 0.02, 0.0, 0.11)),
            false,
        );
        b.add(
            "Column",
            stainless(),
            cylinder(v2(x, -d / 2.0), 0.018, 0.11, z - 0.03),
            false,
        );
    }
    b.add(
        "Frame",
        stainless(),
        cuboid(
            v3(-w / 2.0 + 0.03, -d / 2.0 - 0.015, 0.2),
            v3(w / 2.0 - 0.03, -d / 2.0 + 0.015, 0.23),
        ),
        false,
    );
    b.add("Table top", stainless(), tray(w, d, z), true);
    out.push(done(
        &mut b,
        Sheet {
            key: "instrument-table",
            name: "Instrument table 740 × 500",
            text: "Stainless instrument table on castors: 910 to 1320 mm high, 30 kg",
            ifc: TABLE,
            mount: Mount::Floor,
            supply: None,
            source: "medifa, instrument table, product sheet: 740 × 500 × 910–1320 mm, 30 kg",
            size: [740.0, 500.0, 910.0],
        },
    ));
    // the Mayo table: a tray held from one side
    let (w, d, z) = (0.6, 0.4, 0.95);
    let mut b = Build::new();
    for x in [-0.26, 0.26] {
        castor(&mut b, x, -0.04, 0.03);
        castor(&mut b, x, -d + 0.04, 0.03);
    }
    b.add(
        "Frame",
        stainless(),
        cuboid(v3(-0.28, -0.05, 0.06), v3(0.28, -0.02, 0.09)),
        false,
    );
    for x in [-0.265, 0.265] {
        b.add(
            "Frame",
            stainless(),
            cuboid(v3(x - 0.015, -d + 0.01, 0.06), v3(x + 0.015, -0.05, 0.09)),
            false,
        );
    }
    b.add(
        "Column",
        stainless(),
        cylinder(v2(0.0, -0.035), 0.015, 0.09, z - 0.03),
        true,
    );
    b.add("Tray", stainless(), tray(w, d, z), true);
    out.push(done(
        &mut b,
        Sheet {
            key: "mayo-table",
            name: "Mayo instrument table 600 × 400",
            text: "Tray 600 × 400 over the operating table, adjustable in height",
            ifc: TABLE,
            mount: Mount::Floor,
            supply: None,
            source: "UNICEF Supply Catalogue, Mayo type instrument table: tray 600 × 400 × 30 mm, height 750/800–1100/1200 mm",
            size: [600.0, 400.0, 950.0],
        },
    ));
    // the drip stand on five legs
    let (r, h) = (0.3425, 2.0);
    let mut b = Build::new();
    let c = v2(0.0, -r);
    for i in 0..5 {
        let a = DVec2::from_angle(TAU * i as f64 / 5.0 + TAU / 4.0);
        let n = a.perp() * 0.015;
        let e = a * (r - 0.03);
        b.add(
            "Leg",
            stainless(),
            prism(vec![c - n, c + e - n, c + e + n, c + n], 0.06, 0.09),
            false,
        );
        b.line(c, c + e);
        castor(&mut b, (c + e).x, (c + e).y.min(-0.03), 0.03);
    }
    b.add("IV pole", chrome(), cylinder(c, 0.0125, 0.06, h), false);
    b.add(
        "IV pole",
        chrome(),
        along_x(cylinder(v2(c.y, h - 0.01), 0.006, -0.1, 0.1)),
        true,
    );
    circle(&mut b, c, r);
    out.push(done(
        &mut b,
        Sheet {
            key: "iv-pole",
            name: "Infusion stand",
            text: "Drip stand on five castors: base 685 mm across, 1560 to 2500 mm high",
            ifc: CABINET,
            mount: Mount::Floor,
            supply: None,
            source: "Provita, infusion stand, product sheet: base Ø 685 mm, 1560–2500 mm",
            size: [0.0, 0.0, 2000.0],
        },
    ));
    // the emergency trolley
    let (w, d, h) = (0.79, 0.61, 1.0);
    let mut b = Build::new();
    castors(&mut b, w - 0.08, -0.03, -d + 0.03, 0.0625);
    b.add(
        "Carcass",
        look(
            "Plastic, emergency red",
            "plastic",
            Hatch::Empty,
            [196, 48, 44],
            0.45,
        ),
        cuboid(
            v3(-w / 2.0 + 0.06, -d + 0.04, 0.125),
            v3(w / 2.0 - 0.06, -0.02, 0.96),
        ),
        false,
    );
    for i in 0..5 {
        let z = 0.17 + i as f64 * 0.155;
        b.add(
            "Drawer",
            grey(),
            cuboid(
                v3(-w / 2.0 + 0.08, -d + 0.025, z),
                v3(w / 2.0 - 0.08, -d + 0.04, z + 0.145),
            ),
            false,
        );
    }
    block(
        &mut b,
        "Worktop",
        grey(),
        v3(-w / 2.0, -d, 0.96),
        v3(w / 2.0, 0.0, h),
        true,
    );
    // a cross on it: the plan symbol of a resuscitation trolley
    let c = v2(0.0, -d / 2.0);
    b.line(c - DVec2::X * 0.12, c + DVec2::X * 0.12);
    b.line(c - DVec2::Y * 0.12, c + DVec2::Y * 0.12);
    out.push(done(
        &mut b,
        Sheet {
            key: "emergency-trolley",
            name: "Emergency trolley 790 × 610",
            text: "Resuscitation trolley with drawers on castors, 1000 mm high",
            ifc: CABINET,
            mount: Mount::Floor,
            supply: None,
            source: "Capsa Healthcare, Avalo medical cart, data sheet: 790 × 610 × 1000 mm",
            size: [790.0, 610.0, 1000.0],
        },
    ));
    out
}

/// A shallow tray `w` × `d`, its rim at `z`.
fn tray(w: f64, d: f64, z: f64) -> EditMesh {
    let c = v2(0.0, -d / 2.0);
    let r = |i: f64| rrect(c, w - i, d - i, 0.02, 3);
    stack(&[
        (r(0.02), z - 0.03),
        (r(0.0), z),
        (r(0.01), z),
        (r(0.03), z - 0.025),
    ])
}

// ---- newborns and dialysis ----

fn newborn() -> Vec<Item> {
    let mut out = vec![];
    for (key, name, text, w, d, h, source) in [
        (
            "incubator",
            "Newborn incubator 1040 × 750",
            "Closed incubator on its stand: 1326 to 1527 mm high, 93 kg",
            1.04,
            0.75,
            1.326,
            "Dräger, Isolette 8000, technical data: 1040 × 750 × 1326–1527 mm, 93 kg",
        ),
        (
            "incubator-hybrid",
            "Newborn incubator with an open bed 1154 × 690",
            "Incubator that opens into a warmed bed: 1850 to 2250 mm high (drawn at 1850), under 140 kg",
            1.154,
            0.69,
            1.85,
            "Dräger, Babyleo TN500, technical data: 1154 × 690 × 1850–2250 mm, < 140 kg",
        ),
    ] {
        let mut b = Build::new();
        let hybrid = h > 1.5;
        castors(&mut b, 0.8, -0.03, -d + 0.03, 0.0625);
        b.add(
            "Base",
            grey(),
            cuboid(v3(-0.42, -d + 0.01, 0.125), v3(0.42, -0.01, 0.19)),
            false,
        );
        block(
            &mut b,
            "Lifting column",
            appliance_white(),
            v3(-0.2, -d / 2.0 - 0.13, 0.19),
            v3(0.2, -d / 2.0 + 0.13, 0.8),
            false,
        );
        block(
            &mut b,
            "Body",
            appliance_white(),
            v3(-w / 2.0, -d, 0.8),
            v3(w / 2.0, 0.0, 0.94),
            true,
        );
        let (hw, hd) = (0.42, 0.24);
        b.add(
            "Mattress",
            linen(),
            soft_box(
                v3(-0.33, -d / 2.0 - 0.18, 0.94),
                v3(0.33, -d / 2.0 + 0.18, 0.98),
                0.03,
                0.015,
            ),
            true,
        );
        let c = v2(0.0, -d / 2.0);
        let top = if hybrid { 1.32 } else { h };
        let o = |x: f64, y: f64| rrect(c, 2.0 * x, 2.0 * y, 0.05, 4);
        b.add(
            "Hood",
            glass(),
            stack(&[(o(hw, hd), 0.985), (o(hw, hd), top - 0.1), (o(hw - 0.08, hd - 0.08), top)]),
            true,
        );
        if hybrid {
            block(
                &mut b,
                "Column",
                appliance_white(),
                v3(-0.09, -0.09, 0.94),
                v3(0.09, 0.0, h - 0.09),
                true,
            );
            block(
                &mut b,
                "Overhead heater",
                appliance_white(),
                v3(-0.28, -d / 2.0 - 0.1, h - 0.09),
                v3(0.28, 0.0, h),
                true,
            );
        }
        // hand ports in the front
        for x in [-0.2, 0.2] {
            b.add(
                "Hand port",
                grey(),
                lay(cylinder(
                    v2(x, 1.12),
                    0.075,
                    d / 2.0 + hd,
                    d / 2.0 + hd + 0.015,
                )),
                false,
            );
        }
        out.push(done(
            &mut b,
            Sheet {
                key,
                name,
                text,
                ifc: DEVICE,
                mount: Mount::Floor,
                supply: None,
                source,
                size: [w * 1000.0, d * 1000.0, h * 1000.0],
            },
        ));
    }
    // the resuscitation warmer
    let (w, l, h) = (0.775, 1.375, 1.8);
    let mut b = Build::new();
    castors(&mut b, 0.7, -0.05, -l + 0.03, 0.0625);
    for x in [-0.32, 0.32] {
        b.add(
            "Base",
            grey(),
            cuboid(v3(x - 0.04, -l, 0.125), v3(x + 0.04, -0.02, 0.18)),
            false,
        );
    }
    block(
        &mut b,
        "Column",
        appliance_white(),
        v3(-0.36, -0.2, 0.125),
        v3(0.36, 0.0, 0.8),
        true,
    );
    block(
        &mut b,
        "Column",
        appliance_white(),
        v3(-0.12, -0.14, 0.8),
        v3(0.12, 0.0, h - 0.1),
        false,
    );
    block(
        &mut b,
        "Overhead heater",
        appliance_white(),
        v3(-0.3, -0.85, h - 0.1),
        v3(0.3, 0.0, h),
        true,
    );
    block(
        &mut b,
        "Body",
        appliance_white(),
        v3(-w / 2.0, -l + 0.2, 0.85),
        v3(w / 2.0, -0.2, 0.97),
        true,
    );
    b.add(
        "Lifting column",
        grey(),
        cuboid(v3(-0.1, -0.55, 0.55), v3(0.1, -0.2, 0.85)),
        false,
    );
    b.add(
        "Mattress",
        linen(),
        soft_box(
            v3(-0.28, -l + 0.3, 0.97),
            v3(0.28, -0.35, 1.01),
            0.03,
            0.015,
        ),
        true,
    );
    out.push(done(
        &mut b,
        Sheet {
            key: "infant-warmer",
            name: "Newborn resuscitation warmer 775 × 1375",
            text: "Open warmed bed with an overhead heater: 1800 to 2200 mm high (drawn at 1800), 1000 W",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: volts230(1000.0),
            source: "Dräger, Babyroo TN300, technical data: 775 × 1375 × 1800–2200 mm, 1000 W",
            size: [775.0, 1375.0, 1800.0],
        },
    ));
    out
}

fn dialysis() -> Vec<Item> {
    let mut out = vec![];
    let (w, d, h) = (0.52, 0.78, 1.68);
    let mut b = Build::new();
    castors(&mut b, w, -0.02, -d + 0.02, 0.06);
    b.add(
        "Base",
        grey(),
        cuboid(v3(-w / 2.0, -d, 0.1), v3(w / 2.0, 0.0, 0.17)),
        true,
    );
    block(
        &mut b,
        "Body",
        appliance_white(),
        v3(-0.23, -0.55, 0.17),
        v3(0.23, -0.05, 1.25),
        true,
    );
    b.add(
        "Pump panel",
        accent(),
        cuboid(v3(-0.19, -0.565, 0.75), v3(0.19, -0.55, 1.05)),
        false,
    );
    screen(&mut b, 0.0, -0.4, 1.25, 0.4, 0.3);
    b.add(
        "IV pole",
        chrome(),
        cylinder(v2(0.2, -0.2), 0.01, 1.25, h),
        false,
    );
    b.add(
        "Dialyser",
        accent(),
        cylinder(v2(-0.245, -0.4), 0.02, 0.7, 1.0),
        false,
    );
    b.text(v2(0.0, -0.3), "HD");
    out.push(done(
        &mut b,
        Sheet {
            key: "dialysis",
            name: "Haemodialysis machine",
            text: "Dialysis machine on castors: 520 × 780 × 1680 (900 mm deep with its canister), 115 kg, 8 A at 230 V; joins the wall outlet of treated water and drain",
            ifc: DEVICE,
            mount: Mount::Floor,
            supply: volts230(1840.0),
            source: "Fresenius Medical Care, 6008 CAREsystem, technical data: base 520 mm, depth 780 (900) mm, height 1680 mm, 115 kg, 8 A 230 V",
            size: [520.0, 780.0, 1680.0],
        },
    ));
    let (w, l) = (0.8, 1.48);
    let mut b = Build::new();
    castors(&mut b, 0.6, -0.3, -1.15, 0.05);
    block(
        &mut b,
        "Base",
        grey(),
        v3(-0.28, -1.12, 0.1),
        v3(0.28, -0.33, 0.2),
        false,
    );
    block(
        &mut b,
        "Lifting column",
        grey(),
        v3(-0.18, -0.85, 0.2),
        v3(0.18, -0.55, 0.5),
        false,
    );
    b.add(
        "Seat",
        upholstery(),
        soft_box(v3(-0.3, -1.05, 0.5), v3(0.3, -0.45, 0.62), 0.05, 0.03),
        true,
    );
    let mut back = raise(
        soft_box(v3(-0.3, -0.45, 0.5), v3(0.3, 0.4, 0.62), 0.05, 0.03),
        -0.45,
        0.5,
        62.0,
    );
    let mut legs = raise(
        soft_box(v3(-0.28, -1.6, 0.5), v3(0.28, -1.05, 0.62), 0.05, 0.03),
        -1.05,
        0.62,
        45.0,
    );
    // to the length the data sheet gives the chair sitting up
    let fit = |m: &mut EditMesh, from: f64, to: f64, end: f64| {
        for v in &mut m.vertices {
            v.y = from + (v.y - from) * (to - from) / (end - from);
        }
    };
    let top = back.vertices.iter().map(|v| v.y).fold(f64::MIN, f64::max);
    fit(&mut back, -0.45, 0.0, top);
    let low = legs.vertices.iter().map(|v| v.y).fold(f64::MAX, f64::min);
    fit(&mut legs, -1.05, -l, low);
    b.add("Backrest", upholstery(), back, true);
    b.add("Leg support", upholstery(), legs, true);
    for s in [-1.0, 1.0] {
        let x = s * (w / 2.0 - 0.045);
        block(
            &mut b,
            "Armrest",
            accent(),
            v3(x - 0.045, -1.0, 0.76),
            v3(x + 0.045, -0.4, 0.82),
            true,
        );
        b.add(
            "Frame",
            stainless(),
            cuboid(v3(x - 0.02, -0.72, 0.52), v3(x + 0.02, -0.66, 0.76)),
            false,
        );
    }
    out.push(done(
        &mut b,
        Sheet {
            key: "dialysis-chair",
            name: "Dialysis chair 800 × 1480",
            text: "Positioning chair for dialysis and infusions: 2300 mm long laid flat, seat 540 to 750 mm high and 600 mm wide, safe working load 220 kg",
            ifc: CHAIR,
            mount: Mount::Wall,
            supply: None,
            source: "Greiner, Multiline Next DC, product sheet: 800 × 1480 (2300) mm, seat 540–750 mm, seat width 600 mm, 220 kg",
            size: [800.0, 1480.0, 0.0],
        },
    ));
    out
}

// ---- wards and examination rooms ----

fn rooms() -> Vec<Item> {
    let mut out = vec![];
    // the bedside cabinet with its overbed board
    for (key, name, text, w, d, h, source, board) in [
        (
            "bedside",
            "Hospital bedside cabinet 490 × 555",
            "Bedside cabinet on castors, 925 mm high",
            0.49,
            0.555,
            0.925,
            "LINET, Eleganza Classic bedside cabinet, product sheet: 490 × 555 × 925 mm",
            false,
        ),
        (
            "bedside-board",
            "Hospital bedside cabinet with an overbed board",
            "Bedside cabinet 490 × 555 × 925 on castors with a turning board 600 × 335, 720 to 1090 mm high",
            0.49,
            0.555,
            0.925,
            "LINET, Eleganza Classic bedside cabinet, product sheet: 490 × 555 × 925 mm, board 600 × 335 mm, 720–1090 mm",
            true,
        ),
    ] {
        let mut b = Build::new();
        castors(&mut b, w - 0.04, -0.03, -d + 0.03, 0.04);
        b.add(
            "Carcass",
            appliance_white(),
            cuboid(
                v3(-w / 2.0 + 0.01, -d + 0.03, 0.08),
                v3(w / 2.0 - 0.01, -0.01, h - 0.04),
            ),
            false,
        );
        for (z0, z1) in [(0.1, 0.5), (0.51, 0.68), (0.69, 0.87)] {
            b.add(
                "Drawer",
                accent(),
                cuboid(
                    v3(-w / 2.0 + 0.02, -d + 0.012, z0),
                    v3(w / 2.0 - 0.02, -d + 0.03, z1),
                ),
                false,
            );
        }
        block(
            &mut b,
            "Worktop",
            grey(),
            v3(-w / 2.0, -d, h - 0.04),
            v3(w / 2.0, 0.0, h),
            true,
        );
        let mut size = [w * 1000.0, d * 1000.0, h * 1000.0];
        if board {
            // folded out to the right, over the bed
            let x = w / 2.0;
            b.add(
                "Column",
                stainless(),
                cuboid(v3(x, -d / 2.0 - 0.02, 0.15), v3(x + 0.03, -d / 2.0 + 0.02, 0.98)),
                false,
            );
            block(
                &mut b,
                "Overbed board",
                grey(),
                v3(x, -d / 2.0 - 0.1675, 0.98),
                v3(x + 0.6, -d / 2.0 + 0.1675, 1.0),
                true,
            );
            size = [w * 1000.0 + 600.0, d * 1000.0, 1000.0];
        }
        out.push(done(
            &mut b,
            Sheet {
                key,
                name,
                text,
                ifc: CABINET,
                mount: Mount::Wall,
                supply: None,
                source,
                size,
            },
        ));
    }
    // the examination couch
    let (w, l, z) = (0.7, 2.0, 0.6);
    let mut b = Build::new();
    for y in [-0.3, -l + 0.3] {
        for x in [-0.26, 0.26] {
            b.add(
                "Leg",
                grey(),
                cuboid(v3(x - 0.03, y - 0.03, 0.0), v3(x + 0.03, y + 0.03, 0.12)),
                false,
            );
        }
    }
    b.add(
        "Base",
        grey(),
        cuboid(v3(-0.29, -l + 0.25, 0.12), v3(0.29, -0.25, 0.18)),
        false,
    );
    for y in [-0.65, -1.35] {
        b.add(
            "Lifting column",
            grey(),
            cuboid(v3(-0.1, y - 0.08, 0.18), v3(0.1, y + 0.08, z - 0.12)),
            false,
        );
    }
    b.add(
        "Frame",
        appliance_white(),
        cuboid(v3(-0.3, -l + 0.04, z - 0.12), v3(0.3, -0.04, z - 0.07)),
        false,
    );
    for (y0, y1) in [(0.0, -0.695), (-0.705, -l)] {
        b.add(
            "Mattress",
            upholstery(),
            soft_box(v3(-w / 2.0, y1, z - 0.07), v3(w / 2.0, y0, z), 0.05, 0.02),
            true,
        );
    }
    b.outline(rrect(v2(0.0, -0.18), 0.45, 0.25, 0.05, 4));
    out.push(done(
        &mut b,
        Sheet {
            key: "exam-couch",
            name: "Examination couch 700 × 2000",
            text: "Positioning examination couch: 450 to 920 mm high, back section 700 mm, safe working load 210 kg",
            ifc: BED,
            mount: Mount::Wall,
            supply: None,
            source: "Lojer, Capre EX2, product sheet: 700 × 2000 mm, 450–920 mm, SWL 210 kg, back section 700 mm",
            size: [700.0, 2000.0, 600.0],
        },
    ));
    // the gynaecological chair
    let (w, l) = (0.86, 1.5);
    let mut b = Build::new();
    block(
        &mut b,
        "Base",
        grey(),
        v3(-0.3, -1.15, 0.0),
        v3(0.3, -0.35, 0.1),
        false,
    );
    block(
        &mut b,
        "Lifting column",
        appliance_white(),
        v3(-0.2, -0.95, 0.1),
        v3(0.2, -0.6, 0.66),
        false,
    );
    b.add(
        "Seat",
        upholstery(),
        soft_box(v3(-0.29, -1.05, 0.66), v3(0.29, -0.55, 0.76), 0.05, 0.03),
        true,
    );
    let mut back = raise(
        soft_box(v3(-0.29, -0.55, 0.66), v3(0.29, 0.2, 0.76), 0.05, 0.03),
        -0.55,
        0.66,
        50.0,
    );
    let top = back.vertices.iter().map(|v| v.y).fold(f64::MIN, f64::max);
    for v in &mut back.vertices {
        v.y = -0.55 + (v.y + 0.55) * 0.55 / (top + 0.55);
    }
    b.add("Backrest", upholstery(), back, true);
    for s in [-1.0, 1.0] {
        let x = s * (w / 2.0 - 0.09);
        b.add(
            "Leg support arm",
            stainless(),
            cylinder(v2(x, -l + 0.32), 0.016, 0.7, 1.0),
            false,
        );
        b.add(
            "Leg support arm",
            stainless(),
            cuboid(
                v3((s * 0.28).min(x), -l + 0.3, 0.68),
                v3((s * 0.28).max(x), -l + 0.55, 0.71),
            ),
            false,
        );
        b.add(
            "Leg support",
            accent(),
            soft_box(
                v3(x - 0.09, -l, 1.0),
                v3(x + 0.09, -l + 0.42, 1.09),
                0.05,
                0.03,
            ),
            true,
        );
    }
    out.push(done(
        &mut b,
        Sheet {
            key: "gynae-chair",
            name: "Gynaecological chair 860 × 1500",
            text: "Positioning examination chair with leg supports: seat 660 to 1000 mm high, 173 kg, safe working load 135 kg, 230 V",
            ifc: CHAIR,
            mount: Mount::Floor,
            supply: None,
            source: "Schmitz, medi-matic 115.505, product sheet: 150 × 135 × 86 cm (read as length × height × width), seat 660–1000 mm, 173 kg, 135 kg",
            size: [860.0, 1500.0, 0.0],
        },
    ));
    // the pharmacy refrigerator
    let mut b = Build::new();
    cabinet_box(&mut b, 0.597, 0.654, 1.884, 1);
    b.add(
        "Handle",
        stainless(),
        cuboid(v3(-0.26, -0.654, 0.9), v3(-0.24, -0.636, 1.4)),
        false,
    );
    b.text(v2(0.0, -0.33), "CH");
    out.push(done(
        &mut b,
        Sheet {
            key: "medicine-fridge",
            name: "Medicine refrigerator 597 × 654",
            text: "Refrigerator for medicines and vaccines, 1884 mm high",
            ifc: ("IfcElectricAppliance", "REFRIGERATOR"),
            mount: Mount::Wall,
            supply: None,
            source: "Liebherr, HMFvh 4001, product data: 597 × 654 × 1884 mm",
            size: [597.0, 654.0, 1884.0],
        },
    ));
    out
}

// ---- sterilisation, sluice rooms and laboratory ----

fn hygiene() -> Vec<Item> {
    let mut out = vec![];
    // the low-temperature steriliser
    let (w, d, h) = (0.775, 1.02, 1.791);
    let mut b = Build::new();
    cabinet_box(&mut b, w, d, h, 1);
    b.add(
        "Control panel",
        black_glass(),
        cuboid(v3(-0.2, -d, h - 0.01), v3(0.2, -d + 0.1, h)),
        false,
    );
    b.text(v2(0.0, -d / 2.0), "ST");
    out.push(done(
        &mut b,
        Sheet {
            key: "steriliser-plasma",
            name: "Low-temperature steriliser",
            text: "Hydrogen peroxide plasma steriliser: 775 × 1020 × 1791, up to 436 kg, three-phase supply on its own 30 A circuit",
            ifc: DEVICE,
            mount: Mount::Wall,
            supply: own(0.0, true),
            source: "ASP, STERRAD 100NX, technical data: 775 × 1020 × 1791 mm, 414/436 kg, 380–415 V 3-phase 30 A dedicated circuit",
            size: [775.0, 1020.0, 1791.0],
        },
    ));
    // steam sterilisers: 1250 wide, by their depth, with one or two doors
    let getinge = "Getinge, GSS67H Series steam steriliser, planning data: W 1250, H 1980 mm, depth by model and doors, water DN20, drain DN65, peak 3.5 kW (67H20 5 kW)";
    for (key, name, depth, doors, watts) in [
        (
            "steriliser-1330",
            "Steam steriliser 1250 × 1330, one door",
            1330.0,
            1,
            3500.0,
        ),
        (
            "steriliser-1350",
            "Steam steriliser 1250 × 1350, two doors",
            1350.0,
            2,
            3500.0,
        ),
        (
            "steriliser-1650",
            "Steam steriliser 1250 × 1650, two doors",
            1650.0,
            2,
            3500.0,
        ),
        (
            "steriliser-2050",
            "Steam steriliser 1250 × 2050, two doors",
            2050.0,
            2,
            3500.0,
        ),
        (
            "steriliser-2350",
            "Steam steriliser 1250 × 2350, two doors",
            2350.0,
            2,
            5000.0,
        ),
    ] {
        let (w, d, h) = (1.25, depth / 1000.0, 1.98);
        let mut b = Build::new();
        b.add(
            "Body",
            stainless(),
            cuboid(
                v3(-w / 2.0, -d + 0.03, 0.0),
                v3(w / 2.0, if doors == 2 { -0.03 } else { 0.0 }, h),
            ),
            false,
        );
        let mut face = |y0: f64, y1: f64, out: f64| {
            // the chamber's door; the panel beside it with the controls
            for (name, l, x0, x1, z0, z1) in [
                ("Door", grey(), -w / 2.0 + 0.04, 0.24, 0.72, 1.62),
                (
                    "Control panel",
                    appliance_white(),
                    0.26,
                    w / 2.0,
                    0.05,
                    h - 0.02,
                ),
                ("Front panel", grey(), -w / 2.0, 0.24, 0.05, 0.7),
                ("Front panel", grey(), -w / 2.0, 0.24, 1.64, h - 0.02),
            ] {
                b.add(name, l, cuboid(v3(x0, y0, z0), v3(x1, y1, z1)), false);
            }
            b.line(v2(-w / 2.0, out), v2(w / 2.0, out));
        };
        face(-d, -d + 0.03, -d + 0.03);
        if doors == 2 {
            face(-0.03, 0.0, -0.03);
        }
        b.outline(rrect(v2(0.0, -d / 2.0), w, d, 0.0, 0));
        // the chamber, from door to door
        let back = if doors == 2 { -0.03 } else { -0.15 };
        b.outline(rrect(
            v2(-0.19, (back - d + 0.03) / 2.0),
            0.7,
            back + d - 0.03,
            0.0,
            0,
        ));
        b.text(v2(-0.19, -d / 2.0), "ST");
        connection(&mut b, "SV", 20, 0.5, h);
        connection(&mut b, "K", 65, 0.4, 0.1);
        // inside the walls' line, where the pipes are not in the doors' way
        for p in &mut b.parts {
            if p.name.starts_with("Connection") {
                for v in &mut p.mesh.vertices {
                    v.y -= d / 2.0;
                }
            }
        }
        out.push(done(
            &mut b,
            Sheet {
                key,
                name,
                text: if doors == 2 {
                    "Steam steriliser of a central sterilisation built into the wall between the clean and the sterile side: 1980 mm high, water DN 20, drain DN 65"
                } else {
                    "Steam steriliser of a central sterilisation: 1980 mm high, water DN 20, drain DN 65"
                },
                ifc: DEVICE,
                mount: Mount::Floor,
                supply: own(watts, false),
                source: getinge,
                size: [1250.0, depth, 1980.0],
            },
        ));
    }
    // the washer-disinfector for instruments
    let mut b = Build::new();
    cabinet_box(&mut b, 0.6, 0.6, 0.835, 1);
    circle(&mut b, v2(0.0, -0.3), 0.18);
    connection(&mut b, "SV", 20, -0.2, 0.4);
    connection(&mut b, "TV", 20, -0.12, 0.4);
    connection(&mut b, "K", 22, 0.2, 0.3);
    out.push(done(
        &mut b,
        Sheet {
            key: "washer-disinfector",
            name: "Washer-disinfector 600 × 600",
            text: "Washing and thermal disinfection of instruments: 835 mm high, 74 kg, 9.3 kW at 400 V, cold and hot water 3/4\", drain hose 22 mm",
            ifc: DEVICE,
            mount: Mount::Wall,
            supply: own(9300.0, true),
            source: "Miele, PG 8582, product data and installation plan: 600 × 600 × 835 mm, 74 kg, 9.3 kW 3N AC 400 V, water 3/4\", drain hose 22 mm",
            size: [600.0, 600.0, 835.0],
        },
    ));
    out.extend(bedpan_washers());
    out.push(scrub_trough());
    // the microbiological safety cabinet on its bench
    let (w, d, h) = (1.9, 0.8, 1.536);
    let mut b = Build::new();
    b.at(0.75);
    b.add(
        "Body",
        appliance_white(),
        cuboid(v3(-w / 2.0, -0.2, 0.0), v3(w / 2.0, 0.0, h)),
        false,
    );
    b.add(
        "Worktop",
        stainless(),
        cuboid(v3(-w / 2.0, -d, 0.0), v3(w / 2.0, -0.2, 0.08)),
        false,
    );
    for s in [-1.0, 1.0] {
        let x = s * (w / 2.0 - 0.03);
        b.add(
            "Side panel",
            appliance_white(),
            cuboid(v3(x - 0.03, -d + 0.05, 0.08), v3(x + 0.03, -0.2, 0.95)),
            false,
        );
    }
    b.add(
        "Control panel",
        appliance_white(),
        cuboid(v3(-w / 2.0, -d + 0.05, 0.95), v3(w / 2.0, -0.2, h)),
        false,
    );
    b.add(
        "Glass front",
        glass(),
        cuboid(
            v3(-w / 2.0 + 0.06, -d + 0.05, 0.3),
            v3(w / 2.0 - 0.06, -d + 0.06, 0.95),
        ),
        false,
    );
    b.outline(rrect(v2(0.0, -d / 2.0), w, d, 0.0, 0));
    b.outline(rrect(v2(0.0, -0.48), w - 0.12, 0.54, 0.0, 0));
    b.text(v2(0.0, -0.48), "BHZ");
    out.push(done(
        &mut b,
        Sheet {
            key: "biosafety-cabinet",
            name: "Biological safety cabinet 1900",
            text: "Safety cabinet with filtered air for a laboratory, stands on a bench or a stand: 1900 × 800 × 1536, 280 kg, 230 V",
            ifc: DEVICE,
            mount: Mount::Wall,
            supply: None,
            source: "Thermo Scientific, Herasafe 2030i 1.9 m, technical data: 1900 × 800 × 1536 mm, 280 kg, 230 V",
            size: [1900.0, 800.0, 1536.0],
        },
    ));
    out
}

/// Bedpan washers: cold and hot water DN 15, waste DN 100, 4.6 kW.
fn bedpan_washers() -> Vec<Item> {
    let source = "MEIKO, TopLine bedpan washer-disinfectors, planning data: TopLine 10/20/20 A/30/40 sizes, R 1/2\" cold and hot, drain DN 100, 4.6 kW 3N 400 V";
    let mut out = vec![];
    for (key, name, text, w, d, h, up) in [
        (
            "bedpan-washer-wall",
            "Bedpan washer, wall-hung",
            "Cleans and disinfects bedpans, hung 200 mm above the floor: 500 × 450 × 1630, 4.6 kW at 400 V, water DN 15, drain DN 100",
            0.5,
            0.45,
            1.63,
            0.2,
        ),
        (
            "bedpan-washer",
            "Bedpan washer, floor-standing",
            "Cleans and disinfects bedpans: 500 × 450 × 1730, 4.6 kW at 400 V, water DN 15, drain DN 100",
            0.5,
            0.45,
            1.73,
            0.0,
        ),
        (
            "bedpan-washer-sink",
            "Bedpan washer with a slop sink",
            "Cleans and disinfects bedpans, with a slop sink beside: 1000 × 450 × 1730, 4.6 kW at 400 V, water DN 15, drain DN 100",
            1.0,
            0.45,
            1.73,
            0.0,
        ),
        (
            "bedpan-washer-tall",
            "Bedpan washer, tall",
            "Cleans and disinfects bedpans: 650 × 450 × 2210, 4.6 kW at 400 V, water DN 15, drain DN 100",
            0.65,
            0.45,
            2.21,
            0.0,
        ),
        (
            "bedpan-washer-low",
            "Bedpan washer under a worktop",
            "Cleans and disinfects bedpans: 900 × 600 × 900, 4.6 kW at 400 V, water DN 15, drain DN 100",
            0.9,
            0.6,
            0.9,
            0.0,
        ),
    ] {
        let mut b = Build::new();
        b.at(up);
        let sink = w > 0.95;
        let cx = if sink { -0.25 } else { 0.0 };
        let cw = if sink { 0.5 } else { w };
        b.add(
            "Body",
            stainless(),
            cuboid(
                v3(cx - cw / 2.0, -d + 0.03, 0.0),
                v3(cx + cw / 2.0, 0.0, h),
            ),
            false,
        );
        let low = h < 1.0;
        let (z0, z1) = if low { (0.12, 0.78) } else { (0.55, 1.2) };
        b.add(
            "Door",
            stainless(),
            cuboid(
                v3(cx - cw / 2.0 + 0.03, -d, z0),
                v3(cx + cw / 2.0 - 0.03, -d + 0.03, z1),
            ),
            false,
        );
        b.add(
            "Control panel",
            black_glass(),
            cuboid(
                v3(cx - 0.12, -d + 0.02, z1 + 0.02),
                v3(cx + 0.12, -d + 0.03, z1 + 0.09),
            ),
            false,
        );
        b.outline(rrect(v2(cx, -d / 2.0), cw, d, 0.0, 0));
        b.line(
            v2(cx - cw / 2.0, -d + 0.03),
            v2(cx + cw / 2.0, -d + 0.03),
        );
        // a bedpan: the plan sign
        b.outline(squircle(v2(cx, -d / 2.0), 0.13, 0.13, 2.4, 24));
        circle(&mut b, v2(cx, -d / 2.0), 0.07);
        if sink {
            let c = v2(0.25, -d / 2.0);
            let r = |i: f64| rrect(c, 0.5 - i, d - i, 0.02, 4);
            b.add(
                "Slop sink",
                stainless(),
                stack(&[
                    (r(0.0), 0.0),
                    (r(0.0), 0.7),
                    (r(0.08), 0.7),
                    (r(0.16), 0.45),
                ]),
                false,
            );
            b.outline(r(0.0));
            b.outline(r(0.08));
            circle(&mut b, c, 0.03);
        }
        connection(&mut b, "TV", 15, cx + 0.08, 0.6);
        connection(&mut b, "SV", 15, cx - 0.08, 0.6);
        connection(&mut b, "K", 100, cx, 0.2);
        out.push(done(
            &mut b,
            Sheet {
                key,
                name,
                text,
                ifc: DEVICE,
                mount: Mount::Wall,
                supply: own(4600.0, true),
                source,
                size: [w * 1000.0, d * 1000.0, h * 1000.0],
            },
        ));
    }
    out
}

/// The surgeons' scrub trough for two.
fn scrub_trough() -> Item {
    let (w, d, h) = (1.6, 0.4, 0.645);
    let mut b = Build::new();
    b.at(0.65);
    let c = v2(0.0, -d / 2.0);
    let r = |i: f64, e: f64| rrect(c + DVec2::Y * e, w - i, d - i, 0.03, 4);
    b.add(
        "Bowl",
        stainless(),
        stack(&[
            (r(0.1, 0.0), 0.0),
            (r(0.0, 0.0), 0.12),
            (r(0.0, 0.0), 0.3),
            (r(0.04, 0.0), 0.3),
            (r(0.14, 0.0), 0.04),
        ]),
        true,
    );
    b.outline(r(0.04, 0.0));
    b.add(
        "Splashback",
        stainless(),
        cuboid(v3(-w / 2.0, -0.012, 0.3), v3(w / 2.0, 0.0, h)),
        false,
    );
    for x in [-0.4, 0.4] {
        b.add(
            "Tap",
            chrome(),
            lay(cylinder(v2(x, 0.52), 0.022, 0.012, 0.05)),
            false,
        );
        b.add(
            "Spout",
            chrome(),
            cuboid(v3(x - 0.012, -0.22, 0.51), v3(x + 0.012, -0.05, 0.53)),
            true,
        );
        circle(&mut b, v2(x, -0.05), 0.022);
    }
    circle(&mut b, c, 0.025);
    done(
        &mut b,
        Sheet {
            key: "scrub-trough",
            name: "Surgical scrub trough 1600, two places",
            text: "Stainless trough for washing before surgery: 1600 × 400 × 645; set its mounting height to the project",
            ifc: ("IfcSanitaryTerminal", "WASHHANDBASIN"),
            mount: Mount::Wall,
            supply: None,
            source: "Delabie, surgical scrub trough 2 places, product sheet: 1600 × 400 × 645 mm (mounting height not given)",
            size: [1600.0, 400.0, 645.0],
        },
    )
}

/// Every device with the size it is drawn at.
fn items() -> Vec<Item> {
    [
        beds(),
        stretchers(),
        scanners(),
        xray(),
        theatre(),
        newborn(),
        dialysis(),
        rooms(),
        hygiene(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn starters() -> Vec<CatalogueObject> {
    items().into_iter().map(|i| i.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{part_connectors, ConnKind};

    #[test]
    fn devices_are_drawn_at_their_makers_sizes() {
        let all = items();
        assert!(all.len() >= 60, "{}", all.len());
        for (c, want) in &all {
            let (lo, hi) = c.object.bounds();
            let s = (hi - lo) * 1000.0;
            for (got, want) in [s.x, s.y, s.z].into_iter().zip(want) {
                assert!(
                    *want == 0.0 || (got - want).abs() < 6.0,
                    "{}: {s} is not {want}",
                    c.key
                );
            }
            assert!(c.key.starts_with(KEY), "{}", c.key);
            assert_eq!(c.object.category, ObjectCategory::Hospital);
            // the plan symbol stays inside the device (an infusion
            // stand's is the circle round its five feet)
            if c.key.ends_with("iv-pole") {
                continue;
            }
            for i in c.object.plan_symbol() {
                if let crate::objects::SymbolItem::Loop(p) = i {
                    for q in p {
                        assert!(
                            q.x >= lo.x - 0.006
                                && q.x <= hi.x + 0.006
                                && q.y >= lo.y - 0.006
                                && q.y <= hi.y + 0.006,
                            "{}: {q}",
                            c.key
                        );
                    }
                }
            }
        }
    }

    /// The maker is known inside, and named nowhere it could be printed.
    #[test]
    fn makers_are_only_in_the_source() {
        for (c, _) in items() {
            let maker = c.source.split(',').next().unwrap();
            assert!(!maker.is_empty(), "{}", c.key);
            let said = format!(
                "{} {} {} {}",
                c.key,
                c.name,
                c.description,
                c.object
                    .parts
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<String>()
            )
            .to_lowercase();
            assert!(!said.contains(&maker.to_lowercase()), "{}: {maker}", c.key);
        }
    }

    #[test]
    fn washers_and_sterilisers_join_their_pipes() {
        let all = starters();
        let of = |k: &str| {
            let c = all
                .iter()
                .find(|c| c.key == format!("{KEY}{k}"))
                .unwrap_or_else(|| panic!("{k}"));
            part_connectors(&c.object)
        };
        let kinds =
            |k: &str| -> Vec<(ConnKind, f64)> { of(k).iter().map(|c| (c.kind, c.dn)).collect() };
        assert_eq!(
            kinds("bedpan-washer"),
            vec![
                (ConnKind::TV, 15.0),
                (ConnKind::SV, 15.0),
                (ConnKind::K, 100.0)
            ]
        );
        assert_eq!(
            kinds("steriliser-1650"),
            vec![(ConnKind::SV, 20.0), (ConnKind::K, 65.0)]
        );
        // what plugs into the outlets of a supply unit has none
        assert!(of("ventilator").is_empty() && of("dialysis").is_empty());
    }
}
