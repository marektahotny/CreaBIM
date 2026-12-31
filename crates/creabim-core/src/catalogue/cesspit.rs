//! The watertight accumulation tanks (cesspits, "žumpy") KLARTEC KL AN
//! (George 2026-12-11: "izolovaná akumulačná nádrž – žumpa … ako
//! Žumpa Klartec a podľa veľkosti bude mať názov … osadzať ako
//! vodomerná šachta"): one object in ten sizes, as the maker lists them
//! (klartec.sk, Produkty › Akumulačné nádrže, read 2026-12-11): type,
//! volume, DN of the inlet, outer L × Š × V, the roof slab's thickness B
//! and the height of the inlet pipe above the bottom Vn; with the
//! "Všeobecné technické údaje" (technical approval TO-10/0044, precast
//! reinforced concrete C 30/37 or C 35/45 after STN EN 206-1, a tub and
//! its roof slab, pipe sleeves with an oil-resistant sealing ring of the
//! inlet's DN, an inspection opening Ø 600 in the roof slab under a
//! cast-iron cover Ø 600 of class A 15, B 125, C 250 or D 400 by where it
//! lies).
//!
//! Each type's own drawing ("Výkresové schémy") gives the rest: where
//! the inlet and the opening are, that KL AN 0,75, 8, 10, 12 and 24 take
//! the inlet down by an elbow, that KL AN 20 and 33 have two inlets, that
//! KL AN 24 is two tanks 3600 × 2600 600 apart joined by a pipe DN 200,
//! and which height V means: the tub's under its roof slab (V + B over
//! all), but over the slab in the drawings of KL AN 20 and 33 (only so
//! the inlet at Vn lies under the slab in every type). The thickness of
//! the walls and the bottom is in none of them: it is read off the
//! drawings at their scale (their L and Š measure true), as are the
//! inlet's and the opening's places and the elbow's drop.
//!
//! Object axes as every catalogue object's: x to the right (along L, the
//! inlet in the left wall), the front towards −y, the back at y = 0. It
//! is placed its height below the level, so its cover lies on the ground
//! at ±0, as the water meter shaft's.

use super::valvebox::rod;
use super::{cylinder, look, metal, squircle, stack, v2, v3, Build, Look};
use crate::objects::{CatalogueObject, Mount, ObjectCategory};
use crate::EditMesh;
use crate::Hatch;
use glam::DVec2;
use std::f64::consts::TAU;

/// One size of the maker's list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tank {
    /// The maker's type ("KL AN 6").
    pub code: &'static str,
    /// Its volume, m³.
    pub volume: f64,
    /// The inlet's DN as the maker writes it, mm (110, 125, 150, 200,
    /// 315).
    pub dn: u32,
    /// The KG sewer pipe that DN is (its nominal size: DN 110 → KG 100,
    /// DN 315 → KG 300).
    pub kg: u32,
    /// Outer length L and width Š, m; a round tank's outer diameter both.
    pub l: f64,
    pub w: f64,
    pub round: bool,
    /// The maker's height V, the roof slab's thickness B and the inlet
    /// pipe's bottom above the tank's bottom Vn, m.
    pub v: f64,
    pub b: f64,
    pub vn: f64,
    /// V is over the roof slab (KL AN 20, 33), not under it.
    pub v_whole: bool,
    /// The walls' thickness at the top and at the bottom, m (read off the
    /// drawing).
    pub wall: (f64, f64),
    /// The bottom's thickness, m (read off the drawing).
    pub floor: f64,
    /// Two inlets, 600 from either side (KL AN 20, 33).
    pub two_inlets: bool,
    /// The inlet's elbow down inside: its drop below the pipe's axis, m.
    pub dip: Option<f64>,
    /// The inspection opening's centre from the inlet wall's outer face,
    /// m (on the tank's middle, or with two inlets on the back one's
    /// axis).
    pub opening: f64,
    /// Two tanks of 3600 × 2600 one after the other, 600 apart, joined by
    /// a pipe DN 200 (KL AN 24).
    pub twin: bool,
}

const fn tank(
    code: &'static str,
    volume: f64,
    (dn, kg): (u32, u32),
    (l, w, v, b, vn): (f64, f64, f64, f64, f64),
) -> Tank {
    Tank {
        code,
        volume,
        dn,
        kg,
        l,
        w,
        round: false,
        v,
        b,
        vn,
        v_whole: false,
        wall: (0.1, 0.1),
        floor: 0.12,
        two_inlets: false,
        dip: None,
        opening: 0.6,
        twin: false,
    }
}

/// The ten sizes, smallest first (klartec.sk 2026-12-11; walls, bottom,
/// places and the elbow's drop off each type's drawing).
pub const TANKS: [Tank; 10] = [
    Tank {
        // its tub tapers: walls 80 at the top, 120 at the bottom
        wall: (0.08, 0.12),
        floor: 0.1,
        dip: Some(0.275),
        opening: 0.64,
        ..tank("KL AN 0,75", 0.75, (110, 100), (1.54, 0.84, 1.1, 0.1, 0.94))
    },
    Tank {
        round: true,
        wall: (0.12, 0.12),
        floor: 0.12,
        opening: 0.815,
        ..tank("KL AN 2", 2.0, (125, 125), (1.63, 1.63, 1.5, 0.15, 1.325))
    },
    tank("KL AN 4", 4.0, (150, 150), (2.7, 1.6, 1.44, 0.12, 1.19)),
    tank("KL AN 6", 6.0, (150, 150), (2.7, 1.6, 2.0, 0.12, 1.71)),
    Tank {
        floor: 0.15,
        dip: Some(0.45),
        opening: 0.88,
        ..tank("KL AN 8", 8.0, (200, 200), (3.3, 2.2, 1.5, 0.15, 1.25))
    },
    Tank {
        wall: (0.11, 0.11),
        floor: 0.13,
        dip: Some(0.45),
        opening: 0.8,
        ..tank("KL AN 10", 10.0, (315, 300), (3.6, 2.6, 1.7, 0.17, 1.335))
    },
    Tank {
        wall: (0.11, 0.11),
        floor: 0.13,
        dip: Some(0.45),
        opening: 0.8,
        ..tank("KL AN 12", 12.0, (200, 200), (3.6, 2.6, 1.7, 0.17, 1.45))
    },
    Tank {
        v_whole: true,
        wall: (0.15, 0.15),
        floor: 0.15,
        two_inlets: true,
        opening: 0.64,
        ..tank("KL AN 20", 20.0, (315, 300), (5.5, 2.8, 2.0, 0.15, 1.52))
    },
    Tank {
        wall: (0.11, 0.11),
        floor: 0.13,
        dip: Some(0.45),
        opening: 0.8,
        twin: true,
        ..tank("KL AN 24", 24.0, (200, 200), (7.8, 2.6, 1.7, 0.17, 1.45))
    },
    Tank {
        v_whole: true,
        wall: (0.15, 0.15),
        floor: 0.15,
        two_inlets: true,
        opening: 0.62,
        ..tank("KL AN 33", 33.0, (315, 300), (5.5, 2.8, 3.0, 0.15, 2.52))
    },
];

/// The classes of the cast-iron cover Ø 600, by where it lies (STN EN
/// 124: A 15 green areas and footways, B 125 pavements and car parks, C
/// 250 kerbsides, D 400 roads).
pub const COVERS: [&str; 4] = ["A 15", "B 125", "C 250", "D 400"];

/// The inlet DNs the maker's list has and the KG pipe each takes (DN 110
/// → KG 100, DN 315 → KG 300). The pipe sleeves are built in "of the
/// required DN" (klartec.sk, Akumulačné nádrže, Technický popis: "šachtové
/// púzdra s olejuvzdorným tesniacim krúžkom požadovaného DN"), so any
/// tank may be ordered with any of them (George 2026-12-11: "áno, pre
/// všetky žumpy").
pub const INLET_DNS: [(u32, u32); 5] = [(110, 100), (125, 125), (150, 150), (200, 200), (315, 300)];

/// The cover class a new cesspit takes: B 125, which a car may cross.
pub const DEFAULT_COVER: &str = "B 125";

/// The connecting pipe of KL AN 24's two tanks: DN 200, its axis 937
/// over their bottom (off its drawing).
pub const TWIN_PIPE: (f64, f64) = (0.2, 0.937);

/// The cover's frame: its flange Ø 780 on the slab, 100 high to the lid's
/// top (off the drawings).
pub const FRAME: (f64, f64) = (0.78, 0.1);

impl Tank {
    /// Its height over all, m: V and the roof slab over it, or V where V
    /// is over the slab (KL AN 20, 33).
    pub fn height(&self) -> f64 {
        if self.v_whole {
            self.v
        } else {
            self.v + self.b
        }
    }

    /// The pipe's outside diameter, m (KG: DN 150 is 160 outside, DN 100
    /// 110, DN 300 315).
    pub fn pipe_od(&self) -> f64 {
        match self.kg {
            100 => 0.11,
            150 => 0.16,
            300 => 0.315,
            n => n as f64 / 1000.0,
        }
    }

    /// This size with its inlet (or inlets) of DN `dn`, one of
    /// [`INLET_DNS`]; the maker's own DN when `dn` is none of them. Vn
    /// stays the inlet pipe's bottom over the tank's bottom.
    pub fn with_dn(&self, dn: u32) -> Tank {
        let mut t = *self;
        if let Some(&(d, kg)) = INLET_DNS.iter().find(|(d, _)| *d == dn) {
            t.dn = d;
            t.kg = kg;
        }
        t
    }

    /// The DNs of [`INLET_DNS`] its inlet may take: those whose pipe,
    /// its bottom at Vn, still passes under the roof slab.
    pub fn dns(&self) -> Vec<u32> {
        INLET_DNS
            .iter()
            .map(|&(d, _)| d)
            .filter(|&d| {
                let t = self.with_dn(d);
                t.vn + t.pipe_od() <= t.height() - t.b + 1e-9
            })
            .collect()
    }

    /// Is its inlet the DN the maker's list gives this size?
    pub fn standard_dn(&self) -> bool {
        by_code(self.code).is_none_or(|s| s.dn == self.dn)
    }

    /// The part of its catalogue key after `site-cesspit-klartec-`
    /// ("kl-an-0-75").
    pub fn slug(&self) -> String {
        self.code.to_lowercase().replace([' ', ','], "-")
    }

    /// The volume as the maker writes it ("0,75", "6").
    pub fn volume_text(&self) -> String {
        format!("{}", self.volume).replace('.', ",")
    }

    /// The tanks along its length, from and to, m (its middle at 0): one,
    /// or KL AN 24's two of 3600, 600 apart.
    pub fn spans(&self) -> Vec<(f64, f64)> {
        let x0 = -self.l / 2.0;
        if self.twin {
            let one = (self.l - 0.6) / 2.0;
            vec![(x0, x0 + one), (self.l / 2.0 - one, self.l / 2.0)]
        } else {
            vec![(x0, self.l / 2.0)]
        }
    }

    /// Where its inlets come in across it, m (`-w..0`): in the middle, or
    /// 600 from either side.
    pub fn inlet_ys(&self) -> Vec<f64> {
        if self.two_inlets {
            vec![-0.6, -self.w + 0.6]
        } else {
            vec![-self.w / 2.0]
        }
    }

    /// The middle of each tank's opening Ø 600 in plan, m: on the first
    /// inlet's axis, [`Tank::opening`] from the tank's inlet end; a round
    /// tank's in its middle.
    pub fn openings(&self) -> Vec<DVec2> {
        self.spans()
            .iter()
            .map(|&(a, _)| {
                if self.round {
                    v2(0.0, -self.w / 2.0)
                } else {
                    v2(a + self.opening, self.inlet_ys()[0])
                }
            })
            .collect()
    }

    /// The inlet pipe's axis over the tank's bottom, m.
    pub fn inlet_axis(&self) -> f64 {
        self.vn + self.pipe_od() / 2.0
    }

    /// The wall's thickness `z` over the bottom, m: the tub's walls taper
    /// from [`Tank::wall`]`.1` on its floor to `.0` under the slab.
    pub fn wall_at(&self, z: f64) -> f64 {
        let (wt, wb) = self.wall;
        let zs = self.height() - self.b;
        let f = ((z - self.floor) / (zs - self.floor)).clamp(0.0, 1.0);
        wb + (wt - wb) * f
    }

    /// Its outer size as the maker writes it ("2700 × 1600 × 2000",
    /// "Ø 1630 × 1500").
    pub fn size_text(&self) -> String {
        let mm = |m: f64| (m * 1000.0).round() as u32;
        if self.round {
            format!("Ø {} × {}", mm(self.l), mm(self.v))
        } else {
            format!("{} × {} × {}", mm(self.l), mm(self.w), mm(self.v))
        }
    }
}

/// The catalogue keys' start (after `starter/`).
pub const KEY: &str = "site-cesspit-klartec-";

/// Is `catalogue` (`starter/<key>` or `<key>`) a Klartec cesspit's?
pub fn is_cesspit(catalogue: &str) -> bool {
    catalogue.trim_start_matches("starter/").starts_with(KEY)
}

/// The size (with its inlet's DN) and the cover class of a cesspit's
/// catalogue key: `<size>-<cover>`, and `-dn<DN>` after it where the
/// inlet is not the maker's standard one.
pub fn of_key(catalogue: &str) -> Option<(Tank, &'static str)> {
    let rest = catalogue.trim_start_matches("starter/").strip_prefix(KEY)?;
    TANKS.iter().find_map(|t| {
        let s = t.slug();
        let tail = rest.strip_prefix(s.as_str())?.strip_prefix('-')?;
        let (class, dn) = match tail.split_once("-dn") {
            Some((c, d)) => (c, Some(d.parse::<u32>().ok()?)),
            None => (tail, None),
        };
        let cover = COVERS
            .iter()
            .find(|c| c.to_lowercase().replace(' ', "") == class)?;
        Some((dn.map_or(*t, |d| t.with_dn(d)), *cover))
    })
}

/// The size of maker's type `code` ("KL AN 6").
pub fn by_code(code: &str) -> Option<&'static Tank> {
    TANKS.iter().find(|t| t.code == code)
}

/// Its name: the maker's, the size it is by ("Cesspit Klartec KL AN 6
/// (6 m³)").
/// An inlet not of the maker's standard DN is in it too (the take-off
/// counts by name).
pub fn name(t: &Tank) -> String {
    let mut s = format!("Cesspit Klartec {} ({} m³)", t.code, t.volume_text());
    if !t.standard_dn() {
        s.push_str(&format!(", inlet DN {}", t.dn));
    }
    s
}

fn plastic(name: &str, rgb: [u8; 3]) -> Look {
    look(name, "plastic", Hatch::Empty, rgb, 0.6)
}

/// A rectangle's outline, anticlockwise, as [`super::rrect`] with sharp
/// corners: four points.
fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<DVec2> {
    vec![v2(x1, y0), v2(x1, y1), v2(x0, y1), v2(x0, y0)]
}

/// The outline of a plan `n` points round: a circle `r` about `c`, or
/// the rectangle `[x0, x1] × [y0, y1]` (its points spread as a circle's
/// about its middle would be, so a tub's outlines match).
fn outline(
    round: Option<(DVec2, f64)>,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    n: usize,
) -> Vec<DVec2> {
    match round {
        Some((c, r)) => squircle(c, r, r, 2.0, n),
        None => {
            debug_assert_eq!(n, 4);
            rect(x0, y0, x1, y1)
        }
    }
}

/// The roof slab with its round opening: staves round the opening out to
/// the slab's edge (a rectangle's corners among their ends), so the
/// opening is a true hole.
fn slab_with_opening(
    b: &mut Build,
    l: &Look,
    edge: Option<(DVec2, f64)>,
    (x0, y0, x1, y1): (f64, f64, f64, f64),
    (c, r): (DVec2, f64),
    (z0, z1): (f64, f64),
) {
    // the directions: 32 round, and the rectangle's corners
    let mut dirs: Vec<f64> = (0..32).map(|i| TAU * i as f64 / 32.0).collect();
    if edge.is_none() {
        for p in [v2(x0, y0), v2(x1, y0), v2(x1, y1), v2(x0, y1)] {
            dirs.push((p - c).to_angle().rem_euclid(TAU));
        }
    }
    dirs.sort_by(f64::total_cmp);
    dirs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    // where a direction from the opening's centre leaves the slab
    let out = |a: f64| -> DVec2 {
        let d = DVec2::from_angle(a);
        match edge {
            Some((e, re)) => {
                // the ray from c meeting the circle about e
                let f = c - e;
                let bq = f.dot(d);
                let cq = f.length_squared() - re * re;
                c + d * (-bq + (bq * bq - cq).max(0.0).sqrt())
            }
            None => {
                let tx = if d.x > 1e-12 {
                    (x1 - c.x) / d.x
                } else if d.x < -1e-12 {
                    (x0 - c.x) / d.x
                } else {
                    f64::INFINITY
                };
                let ty = if d.y > 1e-12 {
                    (y1 - c.y) / d.y
                } else if d.y < -1e-12 {
                    (y0 - c.y) / d.y
                } else {
                    f64::INFINITY
                };
                c + d * tx.min(ty)
            }
        }
    };
    // every direction round, a long stave split so each piece of the
    // top stays convex
    let n = dirs.len();
    let mut round = vec![];
    for i in 0..n {
        let (a0, a1) = (
            dirs[i],
            if i + 1 < n {
                dirs[i + 1]
            } else {
                dirs[0] + TAU
            },
        );
        let steps = (((a1 - a0) / (TAU / 32.0)).ceil() as usize).max(1);
        round.extend((0..steps).map(|k| a0 + (a1 - a0) * k as f64 / steps as f64));
    }
    let p = |a: f64| c + DVec2::from_angle(a) * r;
    // one part: the slab round its opening
    b.add(
        "Roof slab",
        l.clone(),
        tube(
            round.iter().map(|a| p(*a)).collect(),
            round.iter().map(|a| out(*a)).collect(),
            z0,
            z1,
        ),
        false,
    );
}

/// A closed solid between the outline `outer` and the hole `inner`
/// (as many points each, both counterclockwise), `z0` to `z1`: up the
/// outside, over the top, down the hole and back under the bottom.
fn tube(inner: Vec<DVec2>, outer: Vec<DVec2>, z0: f64, z1: f64) -> EditMesh {
    let n = outer.len();
    debug_assert_eq!(inner.len(), n);
    let rings = [(&outer, z0), (&outer, z1), (&inner, z1), (&inner, z0)];
    let mut m = EditMesh::default();
    for (pts, z) in rings {
        m.vertices.extend(pts.iter().map(|q| q.extend(z)));
    }
    let at = |r: usize, j: usize| ((r % 4) * n + j % n) as u32;
    for r in 0..4 {
        for j in 0..n {
            m.faces
                .push(vec![at(r, j), at(r, j + 1), at(r + 1, j + 1), at(r + 1, j)]);
        }
    }
    m
}

/// A round wall from `r0` to `r1` about `c`, `z0` to `z1`, in `n`
/// staves.
fn ring(
    b: &mut Build,
    name: &str,
    l: &Look,
    (c, r0, r1): (DVec2, f64, f64),
    z: (f64, f64),
    n: usize,
) {
    let round = |r: f64| -> Vec<DVec2> {
        (0..n)
            .map(|i| c + DVec2::from_angle(TAU * i as f64 / n as f64) * r)
            .collect()
    };
    b.add(name, l.clone(), tube(round(r0), round(r1), z.0, z.1), false);
}

/// One tank body: the tub (its walls tapering from `wall.1` at the
/// bottom to `wall.0` at the top) and the roof slab with the opening at
/// `opening`, over `x0..x1` × `-w..0`; the cover on the opening. Its
/// plan: the walls' outlines dashed, the cover solid.
#[allow(clippy::too_many_arguments)]
fn body(
    b: &mut Build,
    t: &Tank,
    (x0, x1): (f64, f64),
    opening: DVec2,
    concrete: &Look,
    iron: &Look,
    cover: &str,
) {
    let (w, h) = (t.w, t.height());
    let (wt, wb) = t.wall;
    let zs = h - t.b; // the slab's underside, the tub's top
    let (y0, y1) = (-w, 0.0);
    let round = |grow: f64| {
        t.round
            .then(|| (v2((x0 + x1) / 2.0, -w / 2.0), t.l / 2.0 - grow))
    };
    let n = if t.round { 48 } else { 4 };
    let o = outline(round(0.0), x0, y0, x1, y1, n);
    let inner_top = outline(round(wt), x0 + wt, y0 + wt, x1 - wt, y1 - wt, n);
    let inner_bot = outline(round(wb), x0 + wb, y0 + wb, x1 - wb, y1 - wb, n);
    b.add(
        "Tank (tub)",
        concrete.clone(),
        stack(&[
            (o.clone(), 0.0),
            (o.clone(), zs),
            (inner_top.clone(), zs),
            (inner_bot.clone(), t.floor),
        ]),
        false,
    );
    let (r, ro) = (0.3, FRAME.0 / 2.0);
    slab_with_opening(
        b,
        concrete,
        round(0.0),
        (x0, y0, x1, y1),
        (opening, r),
        (zs, h),
    );
    // the cast-iron cover Ø 600 in its frame on the slab
    ring(b, "Cover frame", iron, (opening, r, ro), (h, h + 0.02), 32);
    ring(
        b,
        "Cover frame",
        iron,
        (opening, r, r + 0.045),
        (h + 0.02, h + FRAME.1),
        32,
    );
    b.add(
        &format!("Cast-iron cover Ø 600, class {cover}"),
        iron.clone(),
        cylinder(opening, r, h + FRAME.1 - 0.04, h + FRAME.1),
        false,
    );
    // the site plan: walls dashed, inside and out, the cover solid
    b.net(o, "K", true);
    b.net(inner_top, "K", true);
    b.net(squircle(opening, r, r, 2.0, 40), "K", false);
}

/// The cesspit of size `t` under a cover of class `cover` (one of
/// [`COVERS`]).
pub fn cesspit(t: &Tank, cover: &str) -> CatalogueObject {
    let cover = COVERS
        .iter()
        .copied()
        .find(|c| *c == cover)
        .unwrap_or(DEFAULT_COVER);
    let mut b = Build::new();
    let concrete = look(
        "Concrete C30/37, watertight",
        "concrete",
        // precast reinforced concrete: cut as such in sections
        Hatch::Reinforced,
        [176, 176, 170],
        0.9,
    );
    let iron = metal("Cast iron", [70, 72, 74], 0.6);
    let kg = plastic("PVC-U KG, orange", [196, 104, 48]);
    let seal = plastic("Pipe sleeve with sealing ring", [60, 60, 62]);
    let (l, w, h) = (t.l, t.w, t.height());
    let x0 = -l / 2.0;
    let spans = t.spans();
    let ys = t.inlet_ys();
    for (&(a, z), c) in spans.iter().zip(t.openings()) {
        body(&mut b, t, (a, z), c, &concrete, &iron, cover);
    }
    // the inlets through the left wall: the sleeve in the wall, the pipe
    // 150 out of it (where the sewer joins) and, where drawn, the elbow
    // down inside
    let od = t.pipe_od();
    let r = od / 2.0;
    let za = t.inlet_axis();
    let wall = t.wall.0.max(t.wall.1);
    let out = x0 - 0.15;
    for &y in &ys {
        let at = |x: f64| v3(x, y, za);
        b.add(
            &format!("Pipe sleeve DN {} with sealing ring", t.dn),
            seal.clone(),
            rod(at(x0), at(x0 + wall), r + 0.015),
            false,
        );
        let inside = x0 + wall + 0.15;
        b.add(
            &format!("Inlet pipe KG DN {}", t.kg),
            kg.clone(),
            rod(at(out), at(inside), r),
            false,
        );
        if let Some(d) = t.dip {
            b.add(
                &format!("Elbow KG DN {} 87°, down", t.kg),
                kg.clone(),
                rod(v3(inside - r, y, za), v3(inside - r, y, za - d), r),
                false,
            );
        }
        b.add(
            &format!("Connection K DN{}", t.kg),
            metal("Brass", [196, 160, 92], 0.3),
            cylinder(v2(out, y), 0.012, za - 0.02, za),
            false,
        );
    }
    // KL AN 24: the pipe from the first tank into the second
    if t.twin {
        let (d, z) = TWIN_PIPE;
        let (a, bx) = (spans[0].1 - t.wall.0, spans[1].0 + t.wall.0);
        b.add(
            "Connecting pipe KG DN 200",
            kg.clone(),
            rod(v3(a, -w / 2.0, z), v3(bx, -w / 2.0, z), d / 2.0),
            false,
        );
    }
    let top = h + FRAME.1;
    b.at(-top);
    // the description a list of short items, each translated on its own
    let mm = |m: f64| (m * 1000.0).round() as u32;
    let mut d: Vec<String> = vec![
        "Watertight accumulation tank (cesspit) KLARTEC, precast reinforced concrete C 30/37 or C 35/45 (STN EN 206-1), technical approval TO-10/0044".into(),
        if t.round {
            format!("outer Ø {}, V {}, roof slab B {}, {} high over all", mm(l), mm(t.v), mm(t.b), mm(h))
        } else {
            format!(
                "outer {} × {}, V {}, roof slab B {}, {} high over all",
                mm(l),
                mm(w),
                mm(t.v),
                mm(t.b),
                mm(h)
            )
        },
        format!(
            "inlet DN {} (pipe KG DN {}) {} over its bottom, its pipe sleeve with an oil-resistant sealing ring",
            t.dn,
            t.kg,
            mm(t.vn)
        ),
    ];
    if t.dip.is_some() {
        d.push("the inlet taken down inside by an elbow".into());
    }
    if t.two_inlets {
        d.push("two inlets".into());
    }
    if t.twin {
        d.push("two tanks 3600 × 2600 600 apart, joined by a pipe DN 200".into());
    }
    d.push(format!(
        "inspection opening Ø 600 in the roof slab, cast-iron cover Ø 600 class {cover}"
    ));
    d.push(if t.wall.0 != t.wall.1 {
        format!(
            "walls {} at the top, {} at the bottom, bottom {} (read off the maker's drawing)",
            mm(t.wall.0),
            mm(t.wall.1),
            mm(t.floor)
        )
    } else {
        format!(
            "walls {}, bottom {} (read off the maker's drawing)",
            mm(t.wall.0),
            mm(t.floor)
        )
    });
    d.push("laid by a crane on a level concrete base at least 200 larger on every side, on a 30 to 50 sand bed".into());
    d.push("the pit's side at least 600 off the tank, reach for the emptying tanker".into());
    d.push("a deeper one gets an access shaft of sewer rings".into());
    let description = d.join("; ");
    let mut key = format!(
        "{KEY}{}-{}",
        t.slug(),
        cover.to_lowercase().replace(' ', "")
    );
    if !t.standard_dn() {
        key.push_str(&format!("-dn{}", t.dn));
    }
    b.finish(
        &key,
        &name(t),
        &description,
        ObjectCategory::Site,
        ("IfcTank", "STORAGE"),
        Mount::Floor,
    )
}

/// Every size's legend line in a site plan (George 2026-12-11: "ŽUMPA –
/// Navrhovaná izolovaná žumpa KLARTEK KL AN 6, 6 m3").
/// An inlet not of the maker's standard DN is named after it ("…, 20
/// m³, inlet DN 150").
pub fn legend(t: &Tank, existing: bool) -> String {
    let mut s = format!(
        "{} insulated cesspit KLARTEC {}, {} m³",
        if existing { "Existing" } else { "Proposed" },
        t.code,
        t.volume_text()
    );
    if !t.standard_dn() {
        s.push_str(&format!(", inlet DN {}", t.dn));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{part_connectors, ConnKind};

    fn volume(m: &crate::EditMesh) -> f64 {
        let mut v = 0.0;
        for f in 0..m.faces.len() {
            for [a, b, c] in m.face_triangles(f) {
                let (a, b, c) = (
                    m.vertices[a as usize],
                    m.vertices[b as usize],
                    m.vertices[c as usize],
                );
                v += a.dot(b.cross(c)) / 6.0;
            }
        }
        v
    }

    #[test]
    fn every_size_is_the_makers() {
        // klartec.sk 2026-12-11: type, DN, L × Š × V, B, Vn
        let t = by_code("KL AN 6").unwrap();
        assert_eq!(
            (t.dn, t.l, t.w, t.v, t.b, t.vn),
            (150, 2.7, 1.6, 2.0, 0.12, 1.71)
        );
        assert!((t.height() - 2.12).abs() < 1e-9);
        let t = by_code("KL AN 20").unwrap();
        assert!((t.height() - 2.0).abs() < 1e-9 && t.two_inlets);
        // the inlet always under the roof slab
        for t in &TANKS {
            assert!(t.vn + t.pipe_od() < t.height() - t.b + 1e-9, "{}", t.code);
        }
        for (k, t) in TANKS.iter().enumerate() {
            for c in COVERS {
                let o = cesspit(t, c);
                assert_eq!(of_key(&o.key), Some((TANKS[k], c)), "{}", o.key);
                assert!(is_cesspit(&o.key));
                o.object.validate().unwrap();
                assert_eq!(o.materials.len(), o.object.parts.len());
                for p in &o.object.parts {
                    assert!(volume(&p.mesh) > 0.0, "{} {}", o.name, p.name);
                }
                let (lo, hi) = o.object.bounds();
                assert!(lo.z >= -1e-9 && hi.y <= 1e-9, "{}: {lo} {hi}", o.name);
                // the cover on the ground
                assert!((o.object.offset + hi.z).abs() < 1e-9, "{}", o.name);
                assert!(!o.object.plan_symbol().is_empty());
                // its slab one part, not a list of pieces in Properties
                let slabs = o
                    .object
                    .parts
                    .iter()
                    .filter(|p| p.name == "Roof slab")
                    .count();
                assert_eq!(slabs, if t.twin { 2 } else { 1 }, "{}", o.name);
                assert!(o.object.parts.len() <= 16, "{}", o.name);
            }
        }
    }

    #[test]
    fn its_inlets_join_the_sewer_at_their_height() {
        let t = by_code("KL AN 6").unwrap();
        let o = cesspit(t, DEFAULT_COVER);
        let c = part_connectors(&o.object);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].kind, ConnKind::K);
        assert_eq!(c[0].dn, 150.0);
        // the pipe's axis: Vn + its radius over the bottom
        assert!((c[0].at.z - (1.71 + 0.08)).abs() < 1e-9);
        let two = cesspit(by_code("KL AN 33").unwrap(), "D 400");
        assert_eq!(part_connectors(&two.object).len(), 2);
        assert!(two
            .object
            .parts
            .iter()
            .any(|p| p.name.ends_with("class D 400")));
        assert_eq!(name(t), "Cesspit Klartec KL AN 6 (6 m³)");
        assert_eq!(by_code("KL AN 0,75").unwrap().slug(), "kl-an-0-75");
        // KL AN 24: two tanks, two openings, one pipe between them
        let twin = cesspit(by_code("KL AN 24").unwrap(), DEFAULT_COVER);
        let n = |s: &str| {
            twin.object
                .parts
                .iter()
                .filter(|p| p.name.starts_with(s))
                .count()
        };
        assert_eq!(n("Tank (tub)"), 2);
        assert_eq!(n("Cast-iron cover"), 2);
        assert_eq!(n("Connecting pipe"), 1);
    }

    #[test]
    fn any_size_takes_an_inlet_of_any_of_the_makers_dns() {
        // George 2026-12-11: KL AN 20's DN 300 inlet fed by a KG 160
        let t = by_code("KL AN 20").unwrap().with_dn(150);
        assert_eq!((t.dn, t.kg), (150, 150));
        assert!(!t.standard_dn());
        let o = cesspit(&t, "B 125");
        assert!(o.key.ends_with("-kl-an-20-b125-dn150"), "{}", o.key);
        assert_eq!(of_key(&o.key), Some((t, "B 125")));
        let c = part_connectors(&o.object);
        assert_eq!(c.len(), 2);
        assert!(c.iter().all(|c| c.dn == 150.0));
        // Vn stays the pipe's bottom
        assert!((c[0].at.z - (1.52 + 0.08)).abs() < 1e-9);
        assert!(o.description.contains("inlet DN 150 (pipe KG DN 150)"));
        assert_eq!(o.name, "Cesspit Klartec KL AN 20 (20 m³), inlet DN 150");
        assert_eq!(
            legend(&t, false),
            "Proposed insulated cesspit KLARTEC KL AN 20, 20 m³, inlet DN 150"
        );
        // the maker's own DN keeps the old key and legend
        let s = by_code("KL AN 20").unwrap().with_dn(315);
        assert!(s.standard_dn());
        assert!(cesspit(&s, "B 125").key.ends_with("-kl-an-20-b125"));
        assert_eq!(
            legend(&s, false),
            "Proposed insulated cesspit KLARTEC KL AN 20, 20 m³"
        );
        // a DN 315 sleeve doesn't fit under the small one's slab
        assert_eq!(by_code("KL AN 0,75").unwrap().dns(), [110, 125, 150]);
        // a DN not in the list leaves it as it is
        assert_eq!(by_code("KL AN 6").unwrap().with_dn(180).dn, 150);
        for t in &TANKS {
            assert!(t.dns().contains(&t.dn), "{}", t.code);
            for d in t.dns() {
                let x = t.with_dn(d);
                assert!(
                    x.vn + x.pipe_od() < x.height() - x.b + 1e-9,
                    "{} DN {d}",
                    t.code
                );
            }
        }
    }
}
