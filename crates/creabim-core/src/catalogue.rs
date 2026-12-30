//! The starter catalogue: everyday furniture and fixtures, built from a
//! few simple solids (bevelled boxes, cylinders and lathe-like stacks of
//! outlines for bowls and tubs) with their materials, so a plan can be
//! furnished before anything has been modelled in Blender or FreeCAD.
//!
//! Sizes are the usual European ones. Every object is in its own axes (see
//! [`crate::objects`]): its back on `y = 0`, its front towards `-y`.

use crate::objects::{
    CatalogueObject, IfcKind, Mount, ObjectCategory, ObjectPart, ObjectType, SymbolItem,
};
use crate::{EditMesh, Hatch, Material};
use glam::{DVec2, DVec3};
use std::f64::consts::{FRAC_PI_2, TAU};

pub mod cesspit;
mod entourage;
pub mod fire;
pub(crate) mod fixtures;
pub mod heat;
pub mod hospital;
pub(crate) mod jika;
pub mod living;
pub mod medical;
pub mod midea;
pub mod radiators;
pub mod services;
pub mod site;
pub mod soakaway;
pub mod soakwell;
pub mod stretch;
pub mod towels;
pub mod ufhmanifold;
pub mod valvebox;

// ---- outlines and solids ----

/// A rounded rectangle centred on `c`, anticlockwise, `k` segments per
/// corner (always `4 (k + 1)` points, so outlines of one stack match).
fn rrect(c: DVec2, w: f64, d: f64, r: f64, k: usize) -> Vec<DVec2> {
    let r = r.clamp(1e-4, (w.min(d) / 2.0 - 1e-4).max(1e-4));
    let (hx, hy) = (w / 2.0 - r, d / 2.0 - r);
    let centres = [
        DVec2::new(hx, -hy),
        DVec2::new(hx, hy),
        DVec2::new(-hx, hy),
        DVec2::new(-hx, -hy),
    ];
    let mut out = vec![];
    for (i, cc) in centres.iter().enumerate() {
        let a0 = -FRAC_PI_2 + i as f64 * FRAC_PI_2;
        for j in 0..=k {
            let a = a0 + FRAC_PI_2 * j as f64 / k.max(1) as f64;
            out.push(c + *cc + DVec2::from_angle(a) * r);
        }
    }
    out
}

/// A superellipse (`p` = 2 is an ellipse, larger is squarer), `n` points,
/// anticlockwise from the front.
fn squircle(c: DVec2, rx: f64, ry: f64, p: f64, n: usize) -> Vec<DVec2> {
    (0..n)
        .map(|i| {
            let a = -FRAC_PI_2 + TAU * i as f64 / n as f64;
            let (s, co) = a.sin_cos();
            let f = |v: f64| v.signum() * v.abs().powf(2.0 / p);
            c + DVec2::new(rx * f(co), ry * f(s))
        })
        .collect()
}

/// A closed solid through outlines at heights, all with the same number of
/// points: up the outside, and for a bowl over the rim and down the inside.
/// The first outline is capped facing down, the last facing up.
fn stack(rings: &[(Vec<DVec2>, f64)]) -> EditMesh {
    let n = rings[0].0.len();
    debug_assert!(rings.iter().all(|r| r.0.len() == n));
    let mut m = EditMesh::default();
    for (pts, z) in rings {
        m.vertices.extend(pts.iter().map(|p| p.extend(*z)));
    }
    let at = |r: usize, j: usize| (r * n + j % n) as u32;
    m.faces.push((0..n).rev().map(|j| at(0, j)).collect());
    for r in 0..rings.len() - 1 {
        for j in 0..n {
            m.faces
                .push(vec![at(r, j), at(r, j + 1), at(r + 1, j + 1), at(r + 1, j)]);
        }
    }
    let last = rings.len() - 1;
    m.faces.push((0..n).map(|j| at(last, j)).collect());
    m
}

fn prism(outline: Vec<DVec2>, z0: f64, z1: f64) -> EditMesh {
    stack(&[(outline.clone(), z0), (outline, z1)])
}

/// A box between two corners.
fn cuboid(lo: DVec3, hi: DVec3) -> EditMesh {
    let c = (lo + hi).truncate() / 2.0;
    let s = hi - lo;
    prism(rrect(c, s.x, s.y, 0.0, 0), lo.z, hi.z)
}

/// A box with rounded corners in plan and its top and bottom edges
/// bevelled by `b`: cushions, mattresses, table tops.
fn soft_box(lo: DVec3, hi: DVec3, r: f64, b: f64) -> EditMesh {
    let c = (lo + hi).truncate() / 2.0;
    let s = hi - lo;
    let b = b.min(s.z / 2.0 - 1e-4).max(0.0);
    let full = rrect(c, s.x, s.y, r, 4);
    let inset = rrect(c, s.x - 2.0 * b, s.y - 2.0 * b, (r - b).max(0.002), 4);
    stack(&[
        (inset.clone(), lo.z),
        (full.clone(), lo.z + b),
        (full, hi.z - b),
        (inset, hi.z),
    ])
}

fn cylinder(c: DVec2, r: f64, z0: f64, z1: f64) -> EditMesh {
    prism(squircle(c, r, r, 2.0, 20), z0, z1)
}

fn outline_of(m: &EditMesh) -> Vec<DVec2> {
    let pts: Vec<DVec2> = m.vertices.iter().map(|v| v.truncate()).collect();
    crate::objects::hull(&pts)
}

// ---- materials ----

type Look = (String, Material);

fn look(name: &str, category: &str, hatch: Hatch, rgb: [u8; 3], rough: f32) -> Look {
    (
        name.to_string(),
        Material {
            hatch,
            color: rgb.map(|v| v as f32 / 255.0),
            category: category.into(),
            roughness: rough,
            ..Default::default()
        },
    )
}

fn metal(name: &str, rgb: [u8; 3], rough: f32) -> Look {
    let mut l = look(name, "metal", Hatch::Solid, rgb, rough);
    l.1.metallic = 1.0;
    l
}

fn ceramic() -> Look {
    look(
        "Sanitary ceramic, white",
        "ceramic",
        Hatch::Empty,
        [244, 244, 240],
        0.12,
    )
}
fn acrylic() -> Look {
    look(
        "Acrylic, white",
        "plastic",
        Hatch::Empty,
        [247, 247, 245],
        0.2,
    )
}
fn chrome() -> Look {
    metal("Chrome", [218, 221, 226], 0.12)
}
fn stainless() -> Look {
    metal("Steel, brushed stainless", [190, 193, 196], 0.35)
}
fn black_metal() -> Look {
    let mut l = metal("Metal, black powder coat", [38, 38, 40], 0.55);
    l.1.metallic = 0.4;
    l
}
fn glass() -> Look {
    let mut l = look("Glass, clear", "glass", Hatch::Empty, [210, 230, 235], 0.05);
    l.1.opacity = 0.3;
    l
}
fn black_glass() -> Look {
    look("Glass, black", "glass", Hatch::Empty, [16, 16, 18], 0.05)
}
fn oak() -> Look {
    look("Timber, oak", "wood", Hatch::Timber, [176, 138, 92], 0.6)
}
fn walnut() -> Look {
    look("Walnut veneer", "wood", Hatch::Timber, [104, 70, 46], 0.5)
}
fn laminate() -> Look {
    look(
        "Laminate, white",
        "plastic",
        Hatch::Empty,
        [236, 236, 232],
        0.4,
    )
}
fn kitchen_front() -> Look {
    look(
        "Kitchen front, sage",
        "finish",
        Hatch::Empty,
        [140, 158, 134],
        0.45,
    )
}
fn quartz() -> Look {
    look(
        "Worktop, quartz",
        "stone",
        Hatch::Diagonal,
        [222, 220, 212],
        0.25,
    )
}
fn plinth() -> Look {
    look(
        "Plinth, dark grey",
        "plastic",
        Hatch::Empty,
        [52, 54, 58],
        0.6,
    )
}
fn fabric(name: &str, rgb: [u8; 3]) -> Look {
    look(name, "textile", Hatch::Empty, rgb, 0.95)
}
fn linen() -> Look {
    fabric("Linen, white", [236, 233, 225])
}
fn appliance_white() -> Look {
    look(
        "Appliance, white enamel",
        "metal",
        Hatch::Empty,
        [240, 240, 238],
        0.3,
    )
}

// ---- building an object ----

struct Build {
    parts: Vec<ObjectPart>,
    materials: Vec<Option<Look>>,
    symbol: Vec<SymbolItem>,
    /// The height it is placed at (see [`ObjectType::offset`]).
    offset: f64,
}

impl Build {
    fn new() -> Self {
        Self {
            parts: vec![],
            materials: vec![],
            symbol: vec![],
            offset: 0.0,
        }
    }

    /// Placed at `h`: above the floor to its underside, or for objects
    /// hung from the ceiling, below it to their top.
    fn at(&mut self, h: f64) -> &mut Self {
        self.offset = h;
        self
    }

    /// A part; `plan` draws its outline in the plan symbol.
    fn add(&mut self, name: &str, look: Look, mesh: EditMesh, plan: bool) -> &mut Self {
        if plan {
            self.symbol.push(SymbolItem::Loop(outline_of(&mesh)));
        }
        self.parts.push(ObjectPart {
            name: name.into(),
            mesh,
            material: None,
        });
        self.materials.push(Some(look));
        self
    }

    fn outline(&mut self, pts: Vec<DVec2>) -> &mut Self {
        self.symbol.push(SymbolItem::Loop(pts));
        self
    }

    /// A closed outline in a utility network's colour (see
    /// [`SymbolItem::Net`]).
    fn net(&mut self, points: Vec<DVec2>, code: &str, dashed: bool) -> &mut Self {
        self.symbol.push(SymbolItem::Net {
            points,
            code: code.into(),
            dashed,
        });
        self
    }

    /// Every part and the symbol moved by `d`.
    fn shift(&mut self, d: DVec3) -> &mut Self {
        for p in &mut self.parts {
            for v in &mut p.mesh.vertices {
                *v += d;
            }
        }
        let m = d.truncate();
        for s in &mut self.symbol {
            match s {
                SymbolItem::Loop(p) | SymbolItem::Net { points: p, .. } | SymbolItem::Fill(p) => {
                    p.iter_mut().for_each(|q| *q += m)
                }
                SymbolItem::Line(a, b) => {
                    *a += m;
                    *b += m;
                }
                SymbolItem::Text { at, .. } => *at += m,
            }
        }
        self
    }

    /// A short name by the symbol.
    fn text(&mut self, at: DVec2, text: &str) -> &mut Self {
        self.symbol.push(SymbolItem::Text {
            at,
            text: text.into(),
        });
        self
    }

    fn line(&mut self, a: DVec2, b: DVec2) -> &mut Self {
        self.symbol.push(SymbolItem::Line(a, b));
        self
    }

    #[allow(clippy::too_many_arguments)]
    fn finish(
        &mut self,
        key: &str,
        name: &str,
        description: &str,
        category: ObjectCategory,
        ifc: (&str, &str),
        mount: Mount,
    ) -> CatalogueObject {
        let key = format!("starter/{key}");
        CatalogueObject {
            source: String::new(),
            key: key.clone(),
            name: name.into(),
            description: description.into(),
            object: ObjectType {
                category,
                ifc: IfcKind::new(ifc.0, ifc.1),
                mount,
                offset: std::mem::take(&mut self.offset),
                parts: std::mem::take(&mut self.parts),
                symbol: std::mem::take(&mut self.symbol),
                catalogue: Some(key),
                supply: None,
                fire: None,
            },
            materials: std::mem::take(&mut self.materials),
        }
    }
}

fn v3(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}
fn v2(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

/// The boards of a WC's pre-wall `p`, its back on the wall: its face, its
/// ends and its shelf, those not left open; hollow behind.
fn pre_wall(b: &mut Build, p: &crate::prewall::PreWall) {
    use crate::prewall::{PART, SHEATHING as T};
    let board = || {
        look(
            "Plasterboard",
            "plaster",
            Hatch::Empty,
            [236, 235, 230],
            0.9,
        )
    };
    let (x0, x1, y0, h) = (-p.left, p.right, -p.depth, p.height);
    b.add(
        PART,
        board(),
        cuboid(v3(x0, y0, 0.0), v3(x1, y0 + T, h)),
        false,
    );
    let under = if p.open_top {
        h
    } else {
        b.add(
            PART,
            board(),
            cuboid(v3(x0, y0 + T, h - T), v3(x1, 0.0, h)),
            false,
        );
        h - T
    };
    let (mut in0, mut in1) = (x0, x1);
    if !p.open_left {
        in0 += T;
        b.add(
            PART,
            board(),
            cuboid(v3(x0, y0 + T, 0.0), v3(in0, 0.0, under)),
            false,
        );
        b.line(v2(in0, 0.0), v2(in0, y0 + T));
    }
    if !p.open_right {
        in1 -= T;
        b.add(
            PART,
            board(),
            cuboid(v3(in1, y0 + T, 0.0), v3(x1, 0.0, under)),
            false,
        );
        b.line(v2(in1, y0 + T), v2(in1, 0.0));
    }
    b.outline(vec![v2(x0, 0.0), v2(x0, y0), v2(x1, y0), v2(x1, 0.0)]);
    b.line(v2(in0, y0 + T), v2(in1, y0 + T));
}

/// The concealed frame behind a pre-wall's face at `y0`: posts `half`
/// each side of the middle, bars, the cistern and the waste bend.
fn wc_frame(b: &mut Build, y0: f64, half: f64) {
    let steel = metal("Steel, galvanised", [150, 156, 160], 0.5);
    let fy = (y0 + 0.025, y0 + 0.122);
    for x in [-half, half - 0.02] {
        b.add(
            "Frame post",
            steel.clone(),
            cuboid(v3(x, fy.0, 0.0), v3(x + 0.02, fy.1, 1.12)),
            false,
        );
    }
    for (z, t) in [(1.1, 0.02), (0.47, 0.02), (0.18, 0.02)] {
        b.add(
            "Frame bar",
            steel.clone(),
            cuboid(v3(-half, fy.0, z), v3(half, fy.0 + 0.03, z + t)),
            false,
        );
    }
    b.add(
        "Cistern",
        look(
            "Plastic, cistern",
            "plastic",
            Hatch::Empty,
            [70, 90, 140],
            0.6,
        ),
        cuboid(v3(-0.18, y0 + 0.035, 0.6), v3(0.18, y0 + 0.115, 1.08)),
        false,
    );
    b.add(
        "Waste bend DN 90/110",
        look("PE, black", "plastic", Hatch::Empty, [30, 30, 32], 0.6),
        stack(&[
            (squircle(v2(0.0, y0 + 0.085), 0.055, 0.055, 2.0, 20), 0.04),
            (squircle(v2(0.0, y0 + 0.065), 0.055, 0.055, 2.0, 20), 0.2),
            (squircle(v2(0.0, y0 + 0.025), 0.055, 0.055, 2.0, 20), 0.26),
        ]),
        false,
    );
}

/// A pillar tap with a spout reaching forward to `reach`, standing at `at`.
fn tap(b: &mut Build, at: DVec2, z: f64, reach: f64) {
    b.add("Tap", chrome(), cylinder(at, 0.022, z, z + 0.16), true);
    b.add(
        "Spout",
        chrome(),
        cuboid(
            v3(at.x - 0.012, at.y - reach, z + 0.13),
            v3(at.x + 0.012, at.y, z + 0.15),
        ),
        true,
    );
}

// ---- bathroom ----

fn washbasin() -> CatalogueObject {
    let mut b = Build::new();
    let (w, d, top, k) = (0.6, 0.46, 0.85, 6);
    let c = v2(0.0, -d / 2.0);
    let bowl = v2(0.0, -0.26);
    b.add(
        "Basin",
        ceramic(),
        stack(&[
            (
                rrect(c + v2(0.0, 0.03), w - 0.1, d - 0.12, 0.05, k),
                top - 0.2,
            ),
            (rrect(c, w, d, 0.07, k), top - 0.04),
            (rrect(c, w, d, 0.07, k), top),
            (rrect(bowl, 0.46, 0.3, 0.13, k), top),
            (rrect(bowl, 0.42, 0.26, 0.12, k), top - 0.07),
            (rrect(bowl, 0.3, 0.17, 0.08, k), top - 0.14),
        ]),
        true,
    );
    b.outline(rrect(bowl, 0.46, 0.3, 0.13, k));
    tap(&mut b, v2(0.0, -0.06), top, 0.1);
    b.finish(
        "washbasin",
        "Washbasin 600",
        "Wall-hung ceramic basin with a pillar tap, rim at 850 mm",
        ObjectCategory::Bathroom,
        ("IfcSanitaryTerminal", "WASHHANDBASIN"),
        Mount::Wall,
    )
}

fn wc() -> CatalogueObject {
    let mut b = Build::new();
    let n = 32;
    let cy = -0.43;
    b.add(
        "Cistern",
        ceramic(),
        soft_box(v3(-0.19, -0.18, 0.4), v3(0.19, 0.0, 0.8), 0.03, 0.01),
        true,
    );
    b.add(
        "Flush button",
        chrome(),
        cylinder(v2(0.0, -0.09), 0.035, 0.8, 0.81),
        false,
    );
    b.add(
        "Pan",
        ceramic(),
        stack(&[
            (squircle(v2(0.0, cy + 0.04), 0.12, 0.17, 2.6, n), 0.0),
            (squircle(v2(0.0, cy + 0.03), 0.13, 0.2, 2.6, n), 0.22),
            (squircle(v2(0.0, cy), 0.18, 0.27, 2.4, n), 0.38),
            (squircle(v2(0.0, cy - 0.01), 0.14, 0.21, 2.4, n), 0.39),
            (squircle(v2(0.0, cy - 0.02), 0.07, 0.1, 2.4, n), 0.24),
        ]),
        true,
    );
    b.add(
        "Seat and lid",
        ceramic(),
        stack(&[
            (squircle(v2(0.0, cy), 0.18, 0.27, 2.4, n), 0.39),
            (squircle(v2(0.0, cy), 0.185, 0.28, 2.4, n), 0.405),
            (squircle(v2(0.0, cy), 0.175, 0.27, 2.4, n), 0.425),
        ]),
        true,
    );
    b.finish(
        "wc",
        "WC, close-coupled",
        "Floor-standing pan with its cistern, seat height 420 mm",
        ObjectCategory::Toilet,
        ("IfcSanitaryTerminal", "TOILETPAN"),
        Mount::Wall,
    )
}

/// The bath sizes sold here, mm (Mexen, Roca, JIKA: 1500 × 700 to
/// 1800 × 800); the 1700 × 750 one keeps the plain key.
pub const BATH_SIZES: [(u32, u32); 4] = [(1500, 700), (1600, 700), (1700, 750), (1800, 800)];

fn bathtub() -> CatalogueObject {
    bathtub_sized(1700, 750)
}

/// A rectangular acrylic bath `w` × `d` mm: the same shape at every size,
/// its rim, basin and floor kept as far in from its edges.
fn bathtub_sized(w: u32, d: u32) -> CatalogueObject {
    let mut b = Build::new();
    let (w, d) = (w as f64 / 1000.0, d as f64 / 1000.0);
    let (h, k) = (0.56, 6);
    let c = v2(0.0, -d / 2.0);
    let inner = c + v2(0.05, 0.0);
    let (iw, id) = (w - 0.18, d - 0.15);
    b.add(
        "Bath",
        acrylic(),
        stack(&[
            (rrect(c, w, d, 0.03, k), 0.0),
            (rrect(c, w, d, 0.03, k), h),
            (rrect(inner, iw, id, 0.26, k), h),
            (rrect(inner, iw - 0.06, id - 0.06, 0.24, k), h - 0.2),
            (
                rrect(inner + v2(0.03, 0.0), iw - 0.24, id - 0.18, 0.19, k),
                0.12,
            ),
        ]),
        true,
    );
    b.outline(rrect(inner, iw, id, 0.26, k));
    b.add(
        "Waste",
        chrome(),
        cylinder(inner + v2(iw / 2.0 - 0.18, 0.0), 0.035, 0.12, 0.125),
        false,
    );
    tap(&mut b, v2(w / 2.0 - 0.06, -d / 2.0 + 0.005), h, 0.12);
    let (wm, dm) = ((w * 1000.0).round(), (d * 1000.0).round());
    let key = Sanitary {
        shower: false,
        width: wm as u32,
        depth: dm as u32,
        shape: ShowerShape::Square,
        mirrored: false,
    }
    .key();
    b.finish(
        &key,
        &format!("Bath {wm:.0} × {dm:.0}"),
        "Acrylic bath with its taps at one end",
        ObjectCategory::Bathroom,
        ("IfcSanitaryTerminal", "BATH"),
        Mount::Wall,
    )
}

fn shower() -> CatalogueObject {
    shower_sized(900, 900, ShowerShape::Square)
}

/// The shape of a shower at its open front corner, as they are sold
/// (George 2026-12-29).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShowerShape {
    #[default]
    Square,
    /// Five-sided: the corner cut at 45°, the door across it.
    Chamfered,
    /// A quarter round corner with a curved door.
    Rounded,
}

impl ShowerShape {
    pub const ALL: [ShowerShape; 3] = [Self::Square, Self::Chamfered, Self::Rounded];

    pub fn label(self) -> &'static str {
        match self {
            Self::Square => "Rectangular",
            Self::Chamfered => "Chamfered corner",
            Self::Rounded => "Rounded corner",
        }
    }

    /// What its key and name add.
    fn suffix(self) -> (&'static str, &'static str) {
        match self {
            Self::Square => ("", ""),
            Self::Chamfered => ("-chamfer", ", chamfered"),
            Self::Rounded => ("-round", ", rounded"),
        }
    }

    /// The narrowest and shallowest it is made, mm.
    pub fn min_size(self) -> u32 {
        match self {
            Self::Square => SHOWER_MIN,
            _ => 700,
        }
    }

    /// The tray's outline `w` × `d` m, anticlockwise from the back left,
    /// and where in it the corner starts and ends.
    fn outline(self, w: f64, d: f64) -> (Vec<DVec2>, usize, usize) {
        let hw = w / 2.0;
        let mut p = vec![v2(-hw, 0.0), v2(-hw, -d)];
        match self {
            Self::Square => p.push(v2(hw, -d)),
            Self::Chamfered => {
                p.push(v2(hw - CHAMFER, -d));
                p.push(v2(hw, -d + CHAMFER));
            }
            Self::Rounded => {
                let c = v2(hw - CORNER_R, -d + CORNER_R);
                let n = 12;
                for i in 0..=n {
                    let a = -FRAC_PI_2 + FRAC_PI_2 * i as f64 / n as f64;
                    p.push(c + DVec2::from_angle(a) * CORNER_R);
                }
            }
        }
        let end = p.len() - 1;
        p.push(v2(hw, 0.0));
        (p, 2, end)
    }
}

/// The five-sided shower's cut off each side of the corner, m: a 900 one
/// has 400 mm straight sides and a 707 mm front (Mira Flight Safe
/// pentagon 900 × 900).
pub const CHAMFER: f64 = 0.5;
/// The quarter round shower's radius, m: R550 (RAVAK, the usual one).
pub const CORNER_R: f64 = 0.55;

/// A convex outline drawn `t` m inwards, point for point.
fn inset(p: &[DVec2], t: f64) -> Vec<DVec2> {
    let n = p.len();
    (0..n)
        .map(|i| {
            let a = (p[i] - p[(i + n - 1) % n]).normalize();
            let b = (p[(i + 1) % n] - p[i]).normalize();
            let (na, nb) = (a.perp(), b.perp());
            p[i] + (na + nb) * (t / (1.0 + na.dot(nb)))
        })
        .collect()
}

/// A pane of glass standing along `line`, 8 mm thick inwards, curved or
/// straight: faced segment by segment (a curved one is not convex, so its
/// top cannot be one face).
fn pane(b: &mut Build, name: &str, line: &[DVec2]) {
    let n = line.len();
    let mut mesh = EditMesh {
        vertices: vec![],
        faces: vec![],
    };
    // at each point: outer and inner, at the bottom and at the top
    for i in 0..n {
        let dir = (line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)]).normalize();
        let (o, k) = (line[i], line[i] + dir.perp() * 0.008);
        for z in [0.05, 2.0] {
            mesh.vertices.push(v3(o.x, o.y, z));
            mesh.vertices.push(v3(k.x, k.y, z));
        }
    }
    for i in 0..n as u32 - 1 {
        let (p, q) = (4 * i, 4 * i + 4);
        mesh.faces.push(vec![p, q, q + 2, p + 2]);
        mesh.faces.push(vec![q + 1, p + 1, p + 3, q + 3]);
        mesh.faces.push(vec![p + 2, q + 2, q + 3, p + 3]);
        mesh.faces.push(vec![p, p + 1, q + 1, q]);
    }
    let last = 4 * (n as u32 - 1);
    mesh.faces.push(vec![0, 2, 3, 1]);
    mesh.faces.push(vec![last, last + 1, last + 3, last + 2]);
    // its own footprint in plan, not the hull of a curved one
    let mut plan = line.to_vec();
    plan.extend((0..n).rev().map(|i| {
        let v = mesh.vertices[4 * i + 1];
        v.truncate()
    }));
    b.outline(plan);
    b.add(name, glass(), mesh, false);
}

/// A shower tray `w` × `d` mm with its screen: a fixed panel on the front
/// and along the right side, the open corner between them (a door across
/// it where the corner is cut or round), the head and mixer on the back
/// wall near the closed corner.
fn shower_sized(w: u32, d: u32, shape: ShowerShape) -> CatalogueObject {
    let mut b = Build::new();
    let (wm, dm) = (w, d);
    let (w, d) = (w as f64 / 1000.0, d as f64 / 1000.0);
    let (hw, c) = (w / 2.0, v2(0.0, -d / 2.0));
    let (edge, from, to) = shape.outline(w, d);
    b.add(
        "Tray",
        acrylic(),
        stack(&[
            (edge.clone(), 0.0),
            (edge.clone(), 0.05),
            (inset(&edge, 0.03), 0.05),
            (inset(&edge, 0.06), 0.025),
        ]),
        true,
    );
    b.outline(inset(&edge, 0.03));
    let corner = match shape {
        ShowerShape::Square => v2(hw - 0.03, -d + 0.03),
        _ => {
            let k = inset(&edge, 0.03);
            (k[(from + to) / 2] + k[(from + to).div_ceil(2)]) / 2.0
        }
    };
    b.line(v2(-hw + 0.03, -0.03), corner);
    b.line(v2(hw - 0.03, -0.03), v2(-hw + 0.03, -d + 0.03));
    b.add("Drain", chrome(), cylinder(c, 0.05, 0.025, 0.03), false);
    if shape == ShowerShape::Square {
        pane(&mut b, "Front panel", &[v2(-hw + 0.005, -d), v2(0.0, -d)]);
        pane(&mut b, "Side panel", &[v2(hw, -d), v2(hw, -0.005)]);
    } else {
        pane(&mut b, "Front panel", &[v2(-hw + 0.005, -d), edge[from]]);
        pane(&mut b, "Door", &edge[from..=to]);
        pane(&mut b, "Side panel", &[edge[to], v2(hw, -0.005)]);
    }
    let x = -hw + 0.15;
    b.add(
        "Riser",
        chrome(),
        cylinder(v2(x, -0.03), 0.012, 1.0, 2.0),
        false,
    );
    b.add(
        "Arm",
        chrome(),
        cuboid(v3(x - 0.01, -0.25, 1.98), v3(x + 0.01, -0.03, 2.0)),
        false,
    );
    b.add(
        "Head",
        chrome(),
        cylinder(v2(x, -0.25), 0.1, 1.965, 1.98),
        false,
    );
    b.add(
        "Mixer",
        chrome(),
        soft_box(
            v3(x - 0.06, -0.06, 1.0),
            v3(x + 0.06, -0.01, 1.06),
            0.02,
            0.004,
        ),
        false,
    );
    let key = Sanitary {
        shower: true,
        width: wm,
        depth: dm,
        shape,
        mirrored: false,
    }
    .key();
    b.finish(
        &key,
        &format!("Shower {wm} × {dm}{}", shape.suffix().1),
        "Low tray with a glass screen, a fixed head and a mixer",
        ObjectCategory::Bathroom,
        ("IfcSanitaryTerminal", "SHOWER"),
        Mount::Wall,
    )
}

/// The widths and depths a shower is made in, mm: any of them each way,
/// in steps of 100 (George 2026-12-29).
pub const SHOWER_MIN: u32 = 600;
pub const SHOWER_MAX: u32 = 2000;
pub const SHOWER_STEP: u32 = 100;

/// A bath or shower of the catalogue as its key says it: its size, mm,
/// and whether it is the mirror image, its connections on the other side
/// (George 2026-12-29).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sanitary {
    pub shower: bool,
    pub width: u32,
    pub depth: u32,
    /// A shower's open corner; a bath's is always square.
    pub shape: ShowerShape,
    pub mirrored: bool,
}

impl Sanitary {
    /// The usual size of its kind, the one its plain key names.
    fn usual(shower: bool) -> (u32, u32) {
        if shower {
            (900, 900)
        } else {
            (1700, 750)
        }
    }

    /// Its key after `starter/`.
    fn key(&self) -> String {
        let mut key = String::from(if self.shower { "shower" } else { "bathtub" });
        if (self.width, self.depth) != Self::usual(self.shower) {
            key += &format!("-{}x{}", self.width, self.depth);
        }
        key += self.shape.suffix().0;
        if self.mirrored {
            key += "-mirrored";
        }
        key
    }

    /// The bath or shower of a catalogue key, with or without its
    /// `starter/`; none for anything else.
    pub fn of_key(key: &str) -> Option<Sanitary> {
        let key = key.strip_prefix("starter/").unwrap_or(key);
        let (key, mirrored) = match key.strip_suffix("-mirrored") {
            Some(k) => (k, true),
            None => (key, false),
        };
        let (key, shape) = if let Some(k) = key.strip_suffix("-chamfer") {
            (k, ShowerShape::Chamfered)
        } else if let Some(k) = key.strip_suffix("-round") {
            (k, ShowerShape::Rounded)
        } else {
            (key, ShowerShape::Square)
        };
        let (shower, rest) = match key.strip_prefix("shower") {
            Some(rest) => (true, rest),
            None => (false, key.strip_prefix("bathtub")?),
        };
        let (width, depth) = if rest.is_empty() {
            Self::usual(shower)
        } else {
            let (w, d) = rest.strip_prefix('-')?.split_once('x')?;
            (w.parse().ok()?, d.parse().ok()?)
        };
        Some(Sanitary {
            shower,
            width,
            depth,
            shape,
            mirrored,
        })
    }

    /// The catalogue object of it.
    pub fn object(&self) -> CatalogueObject {
        let mut c = if self.shower {
            shower_sized(self.width, self.depth, self.shape)
        } else {
            bathtub_sized(self.width, self.depth)
        };
        if self.mirrored {
            mirror_x(&mut c.object);
            c.key += "-mirrored";
            c.object.catalogue = Some(c.key.clone());
            c.name += ", mirrored";
        }
        c
    }
}

/// Turn a shape over left to right: its parts and plan symbol, each face
/// still looking out.
fn mirror_x(t: &mut ObjectType) {
    for p in &mut t.parts {
        for v in &mut p.mesh.vertices {
            v.x = -v.x;
        }
        for f in &mut p.mesh.faces {
            f.reverse();
        }
    }
    let flip = |p: &mut DVec2| p.x = -p.x;
    for s in &mut t.symbol {
        match s {
            SymbolItem::Loop(pts) => pts.iter_mut().for_each(flip),
            SymbolItem::Line(a, b) => {
                flip(a);
                flip(b);
            }
            _ => {}
        }
    }
}

// ---- kitchen ----

/// A base unit carcass `w` wide with `doors` doors, on its plinth; the
/// worktop is left to the caller.
fn base_unit(b: &mut Build, w: f64, doors: usize, front: Look) {
    b.add(
        "Plinth",
        plinth(),
        cuboid(v3(-w / 2.0, -0.5, 0.0), v3(w / 2.0, 0.0, 0.1)),
        false,
    );
    b.add(
        "Carcass",
        laminate(),
        cuboid(v3(-w / 2.0, -0.56, 0.1), v3(w / 2.0, 0.0, 0.87)),
        false,
    );
    let dw = w / doors as f64;
    for i in 0..doors {
        let x0 = -w / 2.0 + i as f64 * dw;
        b.add(
            "Door",
            front.clone(),
            cuboid(
                v3(x0 + 0.002, -0.58, 0.102),
                v3(x0 + dw - 0.002, -0.56, 0.868),
            ),
            false,
        );
        let hx = if i % 2 == 0 && doors > 1 {
            x0 + dw - 0.05
        } else {
            x0 + 0.05
        };
        b.add(
            "Handle",
            stainless(),
            cuboid(v3(hx - 0.006, -0.6, 0.62), v3(hx + 0.006, -0.58, 0.8)),
            false,
        );
    }
}

fn worktop(b: &mut Build, w: f64) {
    b.add(
        "Worktop",
        quartz(),
        cuboid(v3(-w / 2.0, -0.62, 0.87), v3(w / 2.0, 0.0, 0.91)),
        true,
    );
}

fn base_cabinet() -> CatalogueObject {
    let mut b = Build::new();
    base_unit(&mut b, 0.6, 1, kitchen_front());
    worktop(&mut b, 0.6);
    b.line(v2(-0.3, -0.58), v2(0.3, -0.58));
    b.finish(
        "base-cabinet-600",
        "Base cabinet 600",
        "Kitchen base unit with one door and a 40 mm worktop, 910 mm high",
        ObjectCategory::Kitchen,
        ("IfcFurniture", "USERDEFINED"),
        Mount::Wall,
    )
}

fn sink_unit() -> CatalogueObject {
    let mut b = Build::new();
    let w = 1.0;
    base_unit(&mut b, w, 2, kitchen_front());
    // the worktop round the sink's cut-out
    let (x0, x1, y0, y1) = (-0.42, 0.42, -0.54, -0.08);
    for (lo, hi) in [
        (v3(-w / 2.0, -0.62, 0.87), v3(x0, 0.0, 0.91)),
        (v3(x1, -0.62, 0.87), v3(w / 2.0, 0.0, 0.91)),
        (v3(x0, -0.62, 0.87), v3(x1, y0, 0.91)),
        (v3(x0, y1, 0.87), v3(x1, 0.0, 0.91)),
    ] {
        b.add("Worktop", quartz(), cuboid(lo, hi), false);
    }
    b.outline(rrect(v2(0.0, -0.31), w, 0.62, 0.0, 0));
    let k = 5;
    let bowl = v2(-0.12, -0.31);
    b.add(
        "Sink",
        stainless(),
        stack(&[
            (rrect(bowl, 0.5, 0.4, 0.05, k), 0.72),
            (rrect(bowl, 0.52, 0.42, 0.05, k), 0.905),
            (rrect(v2(0.0, -0.31), x1 - x0, y1 - y0, 0.02, k), 0.905),
            (rrect(v2(0.0, -0.31), x1 - x0, y1 - y0, 0.02, k), 0.915),
            (rrect(bowl, 0.5, 0.4, 0.05, k), 0.915),
            (rrect(bowl, 0.48, 0.38, 0.05, k), 0.73),
        ]),
        true,
    );
    b.outline(rrect(bowl, 0.5, 0.4, 0.05, k));
    // the drainer's grooves
    for i in 0..4 {
        let x = 0.2 + i as f64 * 0.045;
        b.line(v2(x, -0.47), v2(x, -0.15));
    }
    tap(&mut b, v2(-0.12, -0.1), 0.915, 0.2);
    b.finish(
        "sink-unit-1000",
        "Sink unit 1000",
        "Kitchen base unit with two doors, an inset stainless sink with a drainer and a tap",
        ObjectCategory::Kitchen,
        ("IfcSanitaryTerminal", "SINK"),
        Mount::Wall,
    )
}

fn cooker_unit() -> CatalogueObject {
    let mut b = Build::new();
    let w = 0.6;
    b.add(
        "Plinth",
        plinth(),
        cuboid(v3(-w / 2.0, -0.5, 0.0), v3(w / 2.0, 0.0, 0.1)),
        false,
    );
    b.add(
        "Carcass",
        laminate(),
        cuboid(v3(-w / 2.0, -0.56, 0.1), v3(w / 2.0, 0.0, 0.87)),
        false,
    );
    b.add(
        "Drawer",
        kitchen_front(),
        cuboid(v3(-0.298, -0.58, 0.102), v3(0.298, -0.56, 0.25)),
        false,
    );
    b.add(
        "Oven door",
        black_glass(),
        cuboid(v3(-0.298, -0.58, 0.26), v3(0.298, -0.56, 0.84)),
        false,
    );
    b.add(
        "Oven handle",
        stainless(),
        cuboid(v3(-0.22, -0.61, 0.78), v3(0.22, -0.59, 0.8)),
        false,
    );
    worktop(&mut b, w);
    b.add(
        "Hob",
        black_glass(),
        soft_box(v3(-0.29, -0.56, 0.91), v3(0.29, -0.05, 0.916), 0.01, 0.002),
        true,
    );
    for (x, y, r) in [
        (-0.14, -0.18, 0.09),
        (0.14, -0.18, 0.07),
        (-0.14, -0.43, 0.07),
        (0.14, -0.43, 0.09),
    ] {
        b.outline(squircle(v2(x, y), r, r, 2.0, 24));
        b.add(
            "Ring",
            look("Hob ring, grey", "glass", Hatch::Empty, [70, 72, 76], 0.2),
            prism(squircle(v2(x, y), r, r, 2.0, 24), 0.916, 0.917),
            false,
        );
    }
    b.finish(
        "cooker-600",
        "Cooker unit 600",
        "Built-in oven under a four-zone ceramic hob, with a drawer",
        ObjectCategory::Kitchen,
        ("IfcElectricAppliance", "ELECTRICCOOKER"),
        Mount::Wall,
    )
}

/// A dishwasher built into the kitchen row: behind a kitchen front,
/// under the worktop, with its cold water and waste (family "Umývačka
/// riadu").
fn dishwasher_unit() -> CatalogueObject {
    let mut b = Build::new();
    let w = 0.6;
    b.add(
        "Plinth",
        plinth(),
        cuboid(v3(-w / 2.0, -0.5, 0.0), v3(w / 2.0, 0.0, 0.1)),
        false,
    );
    b.add(
        "Dishwasher",
        appliance_white(),
        cuboid(
            v3(-w / 2.0 + 0.002, -0.56, 0.1),
            v3(w / 2.0 - 0.002, 0.0, 0.87),
        ),
        false,
    );
    b.add(
        "Door",
        kitchen_front(),
        cuboid(v3(-0.298, -0.58, 0.102), v3(0.298, -0.56, 0.868)),
        false,
    );
    b.add(
        "Handle",
        stainless(),
        cuboid(v3(-0.2, -0.6, 0.8), v3(0.2, -0.58, 0.812)),
        false,
    );
    worktop(&mut b, w);
    b.line(v2(-0.3, -0.58), v2(0.3, -0.58));
    // the appliance under the worktop: its box crossed
    b.line(v2(-0.3, -0.56), v2(0.3, 0.0));
    b.line(v2(-0.3, 0.0), v2(0.3, -0.56));
    b.finish(
        "dishwasher-600",
        "Built-in dishwasher 600",
        "Fully integrated dishwasher behind a kitchen front, under the worktop, with its cold water, waste and socket",
        ObjectCategory::Kitchen,
        ("IfcElectricAppliance", "DISHWASHER"),
        Mount::Wall,
    )
}

/// A heat pump tumble dryer: electricity only, its condensate in its own
/// tank (or by its hose into the washing machine's trap).
fn dryer() -> CatalogueObject {
    let mut b = Build::new();
    let (w, d, h) = (0.6, 0.62, 0.85);
    b.add(
        "Body",
        appliance_white(),
        soft_box(v3(-w / 2.0, -d, 0.0), v3(w / 2.0, 0.0, h), 0.02, 0.008),
        true,
    );
    // the round door: a disc stood up on the front (turned a quarter
    // about x, which keeps its faces outwards)
    let mut door = prism(squircle(v2(0.0, 0.0), 0.2, 0.2, 2.0, 32), 0.0, 0.03);
    for v in &mut door.vertices {
        *v = v3(v.x, -d - v.z, 0.42 + v.y);
    }
    b.add(
        "Door",
        look(
            "Door ring, grey",
            "plastic",
            Hatch::Empty,
            [150, 154, 160],
            0.4,
        ),
        door,
        false,
    );
    b.add(
        "Controls",
        look(
            "Plastic, charcoal",
            "plastic",
            Hatch::Empty,
            [46, 48, 52],
            0.5,
        ),
        cuboid(
            v3(-0.28, -d - 0.006, h - 0.1),
            v3(0.28, -d + 0.01, h - 0.03),
        ),
        false,
    );
    b.line(v2(-0.2, -d), v2(0.2, -d - 0.03));
    b.line(v2(0.2, -d - 0.03), v2(0.2, -d));
    b.line(v2(-0.2, -d), v2(-0.2, -d - 0.03));
    b.text(v2(0.0, -d / 2.0), "Sušička");
    b.finish(
        "dryer-600",
        "Tumble dryer 600",
        "Heat pump tumble dryer 600 × 620 × 850 on its own socket; its condensate in its tank or by its hose into the washing machine's trap",
        ObjectCategory::Laundry,
        ("IfcElectricAppliance", "TUMBLEDRYER"),
        Mount::Wall,
    )
}

/// A tall kitchen cabinet as IKEA's METOD sets 60 × 60 × 200 (George
/// 2026-11-22, "nič si nevymýšľaj"): its frame 600 wide, 600 deep with
/// the rail, 2000 high on legs to 2080 overall, the fronts out to 621 mm
/// (ikea.com, METOD high cabinet with shelves/2 doors and high cab f
/// micro w 2 doors/shelves). The pantry has its 1200 and 800 doors; the
/// microwave one its two 800 doors with a Bosch BFL524MS0 between them
/// (spec sheet: 382 × 594 × 317 mm, niche 362–365 × 560–568 × 300 mm,
/// 1270 W at 230 V on a 10 A fuse).
fn tall_cabinet(microwave: bool) -> CatalogueObject {
    let mut b = Build::new();
    // METOD: 600 × 600 frame, 2000 high on its legs, 2080 overall
    let (w, d, legs, top) = (0.6, 0.6, 0.08, 2.08);
    let front_d = 0.621 - d;
    b.add(
        "Plinth",
        plinth(),
        cuboid(v3(-w / 2.0, -0.5, 0.0), v3(w / 2.0, 0.0, legs)),
        false,
    );
    b.add(
        "Carcass",
        laminate(),
        cuboid(v3(-w / 2.0, -d, legs), v3(w / 2.0, 0.0, top)),
        true,
    );
    let door = |b: &mut Build, z0: f64, z1: f64| {
        b.add(
            "Door",
            kitchen_front(),
            cuboid(
                v3(-0.298, -d - front_d, z0 + 0.002),
                v3(0.298, -d, z1 - 0.002),
            ),
            false,
        );
    };
    if microwave {
        // two 800 doors, the 400 between them the microwave's
        let (m0, m1) = (legs + 0.8, legs + 1.2);
        door(&mut b, legs, m0);
        // Bosch BFL524MS0: 382 high, 594 wide, 317 deep in a 300 niche
        let (h, mw, md) = (0.382, 0.594, 0.317);
        let z = (m0 + m1 - h) / 2.0;
        b.add(
            "Microwave",
            black_glass(),
            // its 317 in the 300 niche: 17 mm proud of the frame
            cuboid(
                v3(-mw / 2.0, -d - (md - 0.3), z),
                v3(mw / 2.0, -d + 0.3, z + h),
            ),
            false,
        );
        door(&mut b, m1, top);
    } else {
        door(&mut b, legs, legs + 1.2);
        door(&mut b, legs + 1.2, top);
    }
    // a tall unit in plan: its box crossed, its fronts' line
    b.line(v2(-w / 2.0, -d), v2(w / 2.0, 0.0));
    b.line(v2(-w / 2.0, 0.0), v2(w / 2.0, -d));
    b.line(v2(-w / 2.0, -d - front_d), v2(w / 2.0, -d - front_d));
    if microwave {
        // a cabinet (DSS skriňa) whose microwave takes the Bosch's
        // 1270 W at 230 V, on a socket circuit
        let mut c = b.finish(
            "tall-cabinet-microwave-600",
            "Tall cabinet 600 with microwave",
            "IKEA METOD high cabinet 60 × 60 × 200 for a microwave, two 80 cm doors, on legs 208 cm overall, with a built-in Bosch BFL524MS0 (382 × 594 × 317 mm, 1270 W / 230 V, 10 A)",
            ObjectCategory::Kitchen,
            ("IfcFurniture", "USERDEFINED"),
            Mount::Wall,
        );
        c.object.supply = Some(crate::objects::Supply::single(1_270.0, false));
        c
    } else {
        b.finish(
            "tall-pantry-600",
            "Tall pantry cabinet 600",
            "IKEA METOD high cabinet 60 × 60 × 200 with shelves, a 120 and an 80 cm door, on legs 208 cm overall",
            ObjectCategory::Kitchen,
            ("IfcFurniture", "USERDEFINED"),
            Mount::Wall,
        )
    }
}

fn wall_cabinet() -> CatalogueObject {
    let mut b = Build::new();
    let (w, z0, z1) = (0.6, 1.45, 2.17);
    b.add(
        "Carcass",
        laminate(),
        cuboid(v3(-w / 2.0, -0.33, z0), v3(w / 2.0, 0.0, z1)),
        true,
    );
    b.add(
        "Door",
        kitchen_front(),
        cuboid(v3(-0.298, -0.35, z0 + 0.002), v3(0.298, -0.33, z1 - 0.002)),
        true,
    );
    b.add(
        "Handle",
        stainless(),
        cuboid(v3(0.23, -0.37, z0 + 0.03), v3(0.242, -0.35, z0 + 0.2)),
        false,
    );
    b.finish(
        "wall-cabinet-600",
        "Wall cabinet 600",
        "Kitchen wall unit 720 mm high, hung at 1450 mm",
        ObjectCategory::Kitchen,
        ("IfcFurniture", "USERDEFINED"),
        Mount::Wall,
    )
}

/// An L-shaped kitchen corner cabinet as IKEA's METOD makes it (George
/// 2026-11-22: "parametrické, ale reálne"): `arm` along each wall (the
/// frame with its rail), `depth` out from the wall (the system depth),
/// `z0` to `z1` high; the fronts close the inner corner, hinged to each
/// other, 21 mm proud as on the METOD high cabinet. Its back runs along
/// y = 0, its other side along x = +arm/2.
fn corner_cabinet(b: &mut Build, arm: f64, depth: f64, z0: f64, z1: f64) {
    let (l, r) = (-arm / 2.0, arm / 2.0);
    let inner = v2(r - depth, -depth);
    // counter-clockwise, seen from above
    let l_shape = vec![
        v2(l, 0.0),
        v2(l, -depth),
        inner,
        v2(r - depth, -arm),
        v2(r, -arm),
        v2(r, 0.0),
    ];
    b.add("Carcass", laminate(), prism(l_shape.clone(), z0, z1), true);
    let f = 0.021;
    // the leaf across the back run, the one across the side run
    b.add(
        "Door",
        kitchen_front(),
        cuboid(
            v3(l + 0.002, -depth - f, z0 + 0.002),
            v3(inner.x - f, -depth, z1 - 0.002),
        ),
        false,
    );
    b.add(
        "Door",
        kitchen_front(),
        cuboid(
            v3(inner.x - f, -arm + 0.002, z0 + 0.002),
            v3(inner.x, -depth - f, z1 - 0.002),
        ),
        false,
    );
    b.outline(l_shape);
    // the fronts' line in plan
    b.line(v2(l, -depth - f), v2(inner.x - f, -depth - f));
    b.line(v2(inner.x - f, -depth - f), v2(inner.x - f, -arm));
}

/// IKEA METOD corner base cabinet 88 × 88 × 80 (ikea.com, METOD corner
/// base cabinet frame: width 87.5, depth with suspension rail 87.5,
/// system depth 60, height 80 cm; legs 8 cm and doors sold separately).
fn corner_base_cabinet() -> CatalogueObject {
    let mut b = Build::new();
    let (arm, depth, legs) = (0.875, 0.6, 0.08);
    // the legs' plinth, set back as on the straight units
    b.add(
        "Plinth",
        plinth(),
        prism(
            vec![
                v2(-arm / 2.0, 0.0),
                v2(-arm / 2.0, -depth + 0.1),
                v2(arm / 2.0 - depth + 0.1, -depth + 0.1),
                v2(arm / 2.0 - depth + 0.1, -arm),
                v2(arm / 2.0, -arm),
                v2(arm / 2.0, 0.0),
            ],
            0.0,
            legs,
        ),
        false,
    );
    corner_cabinet(&mut b, arm, depth, legs, legs + 0.8);
    b.finish(
        "corner-base-cabinet-880",
        "Corner base cabinet 880 × 880",
        "IKEA METOD corner base cabinet 88 × 88 × 80 cm on 8 cm legs (88 cm to the worktop), system depth 60 cm, two hinged fronts in the corner",
        ObjectCategory::Kitchen,
        ("IfcFurniture", "USERDEFINED"),
        Mount::Wall,
    )
}

/// IKEA METOD corner wall cabinet 68 × 68 × 80 (ikea.com, METOD corner
/// wall cabinet: frame width 68, frame depth 68, system depth 37, height
/// 80 cm). Hung with its top level with the wall units' (2170 mm).
fn corner_wall_cabinet() -> CatalogueObject {
    let mut b = Build::new();
    let top = 2.17;
    corner_cabinet(&mut b, 0.68, 0.37, top - 0.8, top);
    b.finish(
        "corner-wall-cabinet-680",
        "Corner wall cabinet 680 × 680",
        "IKEA METOD corner wall cabinet 68 × 68 × 80 cm, system depth 37 cm, its top at 2170 mm",
        ObjectCategory::Kitchen,
        ("IfcFurniture", "USERDEFINED"),
        Mount::Wall,
    )
}

fn fridge() -> CatalogueObject {
    let mut b = Build::new();
    let (w, d, h) = (0.6, 0.65, 1.85);
    b.add(
        "Body",
        appliance_white(),
        soft_box(
            v3(-w / 2.0, -d + 0.04, 0.0),
            v3(w / 2.0, 0.0, h),
            0.02,
            0.01,
        ),
        true,
    );
    b.add(
        "Fridge door",
        appliance_white(),
        soft_box(
            v3(-0.298, -d, 0.71),
            v3(0.298, -d + 0.04, h - 0.005),
            0.01,
            0.006,
        ),
        false,
    );
    b.add(
        "Freezer door",
        appliance_white(),
        soft_box(v3(-0.298, -d, 0.02), v3(0.298, -d + 0.04, 0.7), 0.01, 0.006),
        false,
    );
    for (z0, z1) in [(0.75, 1.1), (0.45, 0.66)] {
        b.add(
            "Handle",
            stainless(),
            cuboid(v3(0.24, -d - 0.03, z0), v3(0.255, -d, z1)),
            false,
        );
    }
    b.line(v2(-w / 2.0, -d), v2(w / 2.0, -d));
    b.line(v2(-w / 2.0, -d + 0.04), v2(w / 2.0, -d));
    b.finish(
        "fridge-freezer",
        "Fridge freezer 600",
        "Freestanding fridge over freezer, 1850 mm high",
        ObjectCategory::Kitchen,
        ("IfcElectricAppliance", "FRIDGE_FREEZER"),
        Mount::Wall,
    )
}

// ---- living ----

/// A sofa or armchair: `seats` cushions between two arms.
fn sofa_like(b: &mut Build, seats: usize, seat_w: f64, cover: Look) {
    let arm = 0.2;
    let d = 0.9;
    let w = seats as f64 * seat_w + 2.0 * arm;
    let x0 = -w / 2.0;
    b.add(
        "Base",
        cover.clone(),
        cuboid(v3(x0 + arm, -d + 0.04, 0.08), v3(-x0 - arm, -0.05, 0.22)),
        false,
    );
    for sx in [x0, -x0 - arm] {
        b.add(
            "Arm",
            cover.clone(),
            soft_box(v3(sx, -d, 0.08), v3(sx + arm, 0.0, 0.62), 0.05, 0.04),
            true,
        );
    }
    b.add(
        "Back",
        cover.clone(),
        soft_box(
            v3(x0 + arm - 0.01, -0.2, 0.08),
            v3(-x0 - arm + 0.01, 0.0, 0.82),
            0.03,
            0.03,
        ),
        true,
    );
    for i in 0..seats {
        let a = x0 + arm + i as f64 * seat_w;
        b.add(
            "Seat cushion",
            cover.clone(),
            soft_box(
                v3(a + 0.005, -d + 0.02, 0.22),
                v3(a + seat_w - 0.005, -0.32, 0.44),
                0.05,
                0.05,
            ),
            true,
        );
        b.add(
            "Back cushion",
            cover.clone(),
            soft_box(
                v3(a + 0.01, -0.36, 0.44),
                v3(a + seat_w - 0.01, -0.18, 0.78),
                0.05,
                0.06,
            ),
            true,
        );
    }
    for (x, y) in [
        (x0 + 0.06, -d + 0.06),
        (-x0 - 0.06, -d + 0.06),
        (x0 + 0.06, -0.06),
        (-x0 - 0.06, -0.06),
    ] {
        b.add(
            "Foot",
            walnut(),
            cylinder(v2(x, y), 0.025, 0.0, 0.08),
            false,
        );
    }
}

fn sofa() -> CatalogueObject {
    let mut b = Build::new();
    sofa_like(&mut b, 3, 0.62, fabric("Fabric, grey", [118, 122, 128]));
    b.finish(
        "sofa-3",
        "Sofa, three seats",
        "Three-seat sofa 2260 × 900, seat height 440 mm",
        ObjectCategory::Living,
        ("IfcFurniture", "SOFA"),
        Mount::Wall,
    )
}

fn armchair() -> CatalogueObject {
    let mut b = Build::new();
    sofa_like(&mut b, 1, 0.6, fabric("Fabric, teal", [52, 106, 112]));
    b.finish(
        "armchair",
        "Armchair",
        "Upholstered armchair 1000 × 900",
        ObjectCategory::Living,
        ("IfcFurniture", "CHAIR"),
        Mount::Floor,
    )
}

/// A table top with four legs set in from its corners.
fn table(b: &mut Build, w: f64, d: f64, h: f64, top: Look, legs: Look, leg: f64) {
    b.add(
        "Top",
        top,
        soft_box(v3(-w / 2.0, -d, h - 0.03), v3(w / 2.0, 0.0, h), 0.02, 0.004),
        true,
    );
    let (ix, iy) = (w / 2.0 - 0.08, 0.08);
    for (x, y) in [(-ix, -iy), (ix, -iy), (-ix, -d + iy), (ix, -d + iy)] {
        b.add(
            "Leg",
            legs.clone(),
            cuboid(
                v3(x - leg / 2.0, y - leg / 2.0, 0.0),
                v3(x + leg / 2.0, y + leg / 2.0, h - 0.03),
            ),
            false,
        );
    }
}

fn coffee_table() -> CatalogueObject {
    let mut b = Build::new();
    table(&mut b, 1.2, 0.6, 0.4, oak(), black_metal(), 0.03);
    b.add(
        "Shelf",
        oak(),
        cuboid(v3(-0.5, -0.52, 0.12), v3(0.5, -0.08, 0.14)),
        false,
    );
    b.finish(
        "coffee-table",
        "Coffee table",
        "Oak coffee table 1200 × 600, 400 mm high, with a shelf",
        ObjectCategory::Living,
        ("IfcFurniture", "TABLE"),
        Mount::Floor,
    )
}

// ---- dining ----

fn dining_table() -> CatalogueObject {
    let mut b = Build::new();
    table(&mut b, 1.8, 0.9, 0.75, oak(), oak(), 0.07);
    b.add(
        "Rail",
        oak(),
        cuboid(v3(-0.8, -0.11, 0.62), v3(0.8, -0.09, 0.72)),
        false,
    );
    b.add(
        "Rail",
        oak(),
        cuboid(v3(-0.8, -0.81, 0.62), v3(0.8, -0.79, 0.72)),
        false,
    );
    b.finish(
        "dining-table",
        "Dining table, six seats",
        "Oak table 1800 × 900, 750 mm high",
        ObjectCategory::Dining,
        ("IfcFurniture", "TABLE"),
        Mount::Floor,
    )
}

fn chair() -> CatalogueObject {
    let mut b = Build::new();
    let (w, d, seat) = (0.45, 0.5, 0.46);
    b.add(
        "Seat",
        oak(),
        soft_box(
            v3(-w / 2.0, -d, seat - 0.03),
            v3(w / 2.0, -0.02, seat),
            0.03,
            0.006,
        ),
        true,
    );
    for (x, y) in [(-0.19, -0.05), (0.19, -0.05), (-0.19, -0.47), (0.19, -0.47)] {
        let top = if y > -0.1 { 0.86 } else { seat - 0.03 };
        b.add(
            "Leg",
            oak(),
            cuboid(v3(x - 0.017, y - 0.017, 0.0), v3(x + 0.017, y + 0.017, top)),
            y > -0.1,
        );
    }
    b.add(
        "Back rail",
        oak(),
        soft_box(v3(-0.21, -0.07, 0.66), v3(0.21, -0.03, 0.86), 0.01, 0.005),
        true,
    );
    b.finish(
        "chair",
        "Dining chair",
        "Oak chair, seat height 460 mm",
        ObjectCategory::Dining,
        ("IfcFurniture", "CHAIR"),
        Mount::Floor,
    )
}

// ---- bedroom ----

fn bed(w: f64, pillows: usize, cover: Look) -> Build {
    let mut b = Build::new();
    let l = 2.0;
    let head = 0.06;
    let fw = w + 0.06;
    b.add(
        "Headboard",
        oak(),
        soft_box(
            v3(-fw / 2.0, -head, 0.0),
            v3(fw / 2.0, 0.0, 1.0),
            0.01,
            0.01,
        ),
        true,
    );
    b.add(
        "Frame",
        oak(),
        cuboid(
            v3(-fw / 2.0, -head - l - 0.03, 0.12),
            v3(fw / 2.0, -head, 0.32),
        ),
        true,
    );
    for (x, y) in [
        (-fw / 2.0 + 0.04, -head - l + 0.01),
        (fw / 2.0 - 0.04, -head - l + 0.01),
    ] {
        b.add(
            "Leg",
            oak(),
            cuboid(v3(x - 0.03, y - 0.03, 0.0), v3(x + 0.03, y + 0.03, 0.12)),
            false,
        );
    }
    b.add(
        "Mattress",
        linen(),
        soft_box(
            v3(-w / 2.0, -head - l, 0.32),
            v3(w / 2.0, -head, 0.54),
            0.05,
            0.04,
        ),
        true,
    );
    let pw = (w - 0.1) / pillows as f64;
    for i in 0..pillows {
        let x0 = -w / 2.0 + 0.05 + i as f64 * pw;
        b.add(
            "Pillow",
            linen(),
            soft_box(
                v3(x0 + 0.02, -head - 0.48, 0.54),
                v3(x0 + pw - 0.02, -head - 0.08, 0.65),
                0.08,
                0.05,
            ),
            true,
        );
    }
    b.add(
        "Duvet",
        cover,
        soft_box(
            v3(-w / 2.0 - 0.03, -head - l - 0.02, 0.48),
            v3(w / 2.0 + 0.03, -head - 0.62, 0.6),
            0.04,
            0.03,
        ),
        true,
    );
    // the duvet turned back
    b.line(v2(-w / 2.0, -head - 0.8), v2(w / 2.0, -head - 0.8));
    b
}

/// The double beds' mattress widths, mm (all 2000 long); the 1600 one
/// keeps the plain key.
pub const DOUBLE_BED_WIDTHS: [u32; 3] = [1600, 1800, 2000];

fn double_bed() -> CatalogueObject {
    double_bed_sized(1600)
}

fn double_bed_sized(width: u32) -> CatalogueObject {
    let key = if width == 1600 {
        "double-bed".to_string()
    } else {
        format!("double-bed-{width}")
    };
    bed(
        width as f64 / 1000.0,
        2,
        fabric("Duvet, blue", [134, 160, 194]),
    )
    .finish(
        &key,
        &format!("Double bed {width}"),
        &format!("Oak bed for a {width} × 2000 mattress, with its headboard"),
        ObjectCategory::Bedroom,
        ("IfcFurniture", "BED"),
        Mount::Wall,
    )
}

fn single_bed() -> CatalogueObject {
    bed(0.9, 1, fabric("Duvet, ochre", [204, 164, 92])).finish(
        "single-bed",
        "Single bed 900",
        "Oak bed for a 900 × 2000 mattress, with its headboard",
        ObjectCategory::Bedroom,
        ("IfcFurniture", "BED"),
        Mount::Wall,
    )
}

fn wardrobe() -> CatalogueObject {
    let mut b = Build::new();
    let (w, d, h) = (1.0, 0.6, 2.1);
    b.add(
        "Carcass",
        laminate(),
        cuboid(v3(-w / 2.0, -d + 0.02, 0.0), v3(w / 2.0, 0.0, h)),
        true,
    );
    for (x0, x1) in [(-0.498, -0.002), (0.002, 0.498)] {
        b.add(
            "Door",
            walnut(),
            cuboid(v3(x0, -d, 0.002), v3(x1, -d + 0.02, h - 0.002)),
            false,
        );
    }
    for x in [-0.03, 0.03] {
        b.add(
            "Handle",
            stainless(),
            cuboid(v3(x - 0.006, -d - 0.025, 0.95), v3(x + 0.006, -d, 1.25)),
            false,
        );
    }
    b.line(v2(-w / 2.0, -d), v2(w / 2.0, -d));
    // the hanging rail
    b.line(v2(-w / 2.0 + 0.05, -d / 2.0), v2(w / 2.0 - 0.05, -d / 2.0));
    b.finish(
        "wardrobe",
        "Wardrobe 1000",
        "Two-door wardrobe 1000 × 600, 2100 mm high",
        ObjectCategory::Bedroom,
        ("IfcFurniture", "USERDEFINED"),
        Mount::Wall,
    )
}

fn bedside() -> CatalogueObject {
    let mut b = Build::new();
    let (w, d, h) = (0.45, 0.4, 0.5);
    b.add(
        "Body",
        oak(),
        soft_box(
            v3(-w / 2.0, -d + 0.02, 0.0),
            v3(w / 2.0, 0.0, h),
            0.01,
            0.004,
        ),
        true,
    );
    for (z0, z1) in [(0.05, 0.26), (0.28, 0.48)] {
        b.add(
            "Drawer",
            walnut(),
            cuboid(v3(-0.215, -d, z0), v3(0.215, -d + 0.02, z1)),
            false,
        );
        b.add(
            "Knob",
            stainless(),
            cylinder(
                v2(0.0, -d - 0.01),
                0.012,
                (z0 + z1) / 2.0 - 0.012,
                (z0 + z1) / 2.0 + 0.012,
            ),
            false,
        );
    }
    b.finish(
        "bedside-table",
        "Bedside table",
        "Oak bedside table with two drawers",
        ObjectCategory::Bedroom,
        ("IfcFurniture", "USERDEFINED"),
        Mount::Wall,
    )
}

// ---- office ----

fn desk() -> CatalogueObject {
    let mut b = Build::new();
    let (w, d, h) = (1.4, 0.7, 0.74);
    b.add(
        "Top",
        laminate(),
        soft_box(
            v3(-w / 2.0, -d, h - 0.025),
            v3(w / 2.0, 0.0, h),
            0.01,
            0.003,
        ),
        true,
    );
    for x in [-w / 2.0 + 0.05, w / 2.0 - 0.05] {
        for y in [-0.06, -d + 0.06] {
            b.add(
                "Leg",
                black_metal(),
                cuboid(
                    v3(x - 0.02, y - 0.02, 0.0),
                    v3(x + 0.02, y + 0.02, h - 0.025),
                ),
                false,
            );
        }
        b.add(
            "Foot rail",
            black_metal(),
            cuboid(v3(x - 0.02, -d + 0.04, 0.0), v3(x + 0.02, -0.04, 0.04)),
            false,
        );
    }
    b.add(
        "Modesty panel",
        laminate(),
        cuboid(
            v3(-w / 2.0 + 0.08, -0.05, 0.35),
            v3(w / 2.0 - 0.08, -0.032, h - 0.025),
        ),
        false,
    );
    b.finish(
        "desk",
        "Desk 1400",
        "Desk 1400 × 700 on a black steel frame",
        ObjectCategory::Office,
        ("IfcFurniture", "DESK"),
        Mount::Wall,
    )
}

/// Where the element library's objects come from: set as the program
/// starts (see `creabim_services::extlib`), it gives the built-in objects
/// with the library's laid over them, or none when the library changes
/// nothing.
static LIBRARY: std::sync::OnceLock<fn() -> Option<Vec<CatalogueObject>>> =
    std::sync::OnceLock::new();

/// Set where the element library's objects come from, once, before the
/// catalogue is first used. Returns false when it was set already.
pub fn set_library(f: fn() -> Option<Vec<CatalogueObject>>) -> bool {
    LIBRARY.set(f).is_ok()
}

/// Every starter object, by category: the built-in ones with the element
/// library's laid over them, made once.
pub fn all_starters() -> &'static [CatalogueObject] {
    static ALL: std::sync::OnceLock<Vec<CatalogueObject>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = LIBRARY
            .get()
            .and_then(|f| f())
            .unwrap_or_else(|| built_in_starters().to_vec());
        // a towel radiator of each range of the library
        all.extend(towels::library_starters());
        all
    })
}

/// The starter objects the program makes itself, made once.
pub fn built_in_starters() -> &'static [CatalogueObject] {
    static BUILT_IN: std::sync::OnceLock<Vec<CatalogueObject>> = std::sync::OnceLock::new();
    BUILT_IN.get_or_init(make_starters)
}

/// Every starter object, by category (see [`all_starters`]).
pub fn starters() -> Vec<CatalogueObject> {
    all_starters().to_vec()
}

/// The starter objects as the program makes them.
fn make_starters() -> Vec<CatalogueObject> {
    vec![
        washbasin(),
        wc(),
        bathtub_sized(1500, 700),
        bathtub_sized(1600, 700),
        bathtub(),
        bathtub_sized(1800, 800),
        shower(),
        shower_sized(900, 900, ShowerShape::Chamfered),
        shower_sized(900, 900, ShowerShape::Rounded),
        sink_unit(),
        base_cabinet(),
        cooker_unit(),
        dishwasher_unit(),
        tall_cabinet(false),
        tall_cabinet(true),
        wall_cabinet(),
        corner_base_cabinet(),
        corner_wall_cabinet(),
        fridge(),
        dryer(),
        sofa(),
        armchair(),
        coffee_table(),
        dining_table(),
        chair(),
        double_bed(),
        double_bed_sized(1800),
        double_bed_sized(2000),
        single_bed(),
        wardrobe(),
        bedside(),
        desk(),
    ]
    .into_iter()
    .chain(services::starters())
    .chain(living::starters())
    .chain(stretch::starters())
    .chain(fixtures::starters())
    .chain(jika::starters())
    .chain(medical::starters())
    .chain(valvebox::starters())
    .chain(hospital::starters())
    .chain(ufhmanifold::starters())
    .chain(site::starters())
    .chain(soakaway::starters())
    .chain(heat::starters())
    .chain(entourage::starters())
    .chain(fire::starters())
    .collect()
}

/// The starter object with this key.
pub fn starter(key: &str) -> Option<CatalogueObject> {
    all_starters().iter().find(|c| c.key == key).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twice the volume a closed mesh encloses (positive when its faces
    /// point outwards).
    fn volume(m: &EditMesh) -> f64 {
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
    fn every_starter_is_closed_outward_and_in_its_own_axes() {
        let all = starters();
        assert!(all.len() >= 15);
        let mut keys: Vec<&str> = all.iter().map(|c| c.key.as_str()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), all.len(), "keys are unique");
        for c in &all {
            c.object.validate().unwrap();
            assert_eq!(c.materials.len(), c.object.parts.len(), "{}", c.name);
            for p in &c.object.parts {
                let v = volume(&p.mesh);
                assert!(v > 0.0, "{} {}: volume {v}", c.name, p.name);
            }
            let (lo, hi) = c.object.bounds();
            // shafts by their axis (George 2026-12-12), the rest by
            // their back edge
            let back = if site::on_axis(&c.key) {
                hi.y + lo.y
            } else {
                hi.y
            };
            assert!(lo.z >= -1e-9 && back <= 1e-9, "{}: {lo} {hi}", c.name);
            // sockets and switches stand a few millimetres off their wall
            let depth = if c.object.category.is_services() {
                0.005
            } else {
                0.1
            };
            assert!(hi.x > 0.0 && lo.x < 0.0 && lo.y < -depth, "{}", c.name);
            assert!(!c.object.plan_symbol().is_empty());
            let k = c.object.ifc.normalized();
            assert_eq!(k, c.object.ifc, "{}: a predefined type IFC knows", c.name);
            // every material comes with a name and a look
            assert!(c.materials.iter().all(|m| m.is_some()));
        }
        // a bowl's inside is lower than its rim
        let basin = starter("starter/washbasin").unwrap();
        let (lo, hi) = basin.object.bounds();
        assert!(lo.z > 0.6 && (hi.z - 1.01).abs() < 0.01, "{lo} {hi}");
    }

    /// George: baths at the sizes sold, double beds from 1600 wide; each
    /// the same shape, its 3D and its plan symbol as big as it says.
    #[test]
    fn baths_and_double_beds_come_in_their_sizes() {
        let span = |pts: &mut dyn Iterator<Item = glam::DVec2>| {
            let (mut lo, mut hi) = (glam::DVec2::splat(f64::MAX), glam::DVec2::splat(f64::MIN));
            for p in pts {
                lo = lo.min(p);
                hi = hi.max(p);
            }
            hi - lo
        };
        for (w, d) in BATH_SIZES {
            let key = if (w, d) == (1700, 750) {
                "starter/bathtub".to_string()
            } else {
                format!("starter/bathtub-{w}x{d}")
            };
            let c = starter(&key).unwrap_or_else(|| panic!("{key}"));
            let (lo, hi) = c.object.bounds();
            let size = (hi - lo).truncate();
            assert!((size.x - w as f64 / 1000.0).abs() < 0.03, "{key}: {size}");
            assert!((size.y - d as f64 / 1000.0).abs() < 0.03, "{key}: {size}");
            let plan = span(
                &mut c.object.plan_symbol().into_iter().flat_map(|l| match l {
                    crate::objects::SymbolItem::Loop(p) => p,
                    crate::objects::SymbolItem::Line(a, b) => vec![a, b],
                    _ => vec![],
                }),
            );
            assert!(
                plan.x <= w as f64 / 1000.0 + 1e-6 && plan.x > w as f64 / 1000.0 - 0.25,
                "{key}: {plan}"
            );
        }
        for w in DOUBLE_BED_WIDTHS {
            let key = if w == 1600 {
                "starter/double-bed".to_string()
            } else {
                format!("starter/double-bed-{w}")
            };
            let c = starter(&key).unwrap_or_else(|| panic!("{key}"));
            let (lo, hi) = c.object.bounds();
            assert!(
                ((hi.x - lo.x) - (w as f64 / 1000.0 + 0.06)).abs() < 0.07,
                "{key}"
            );
        }
    }
}
