//! Pipe insulation of heating pipes as the makers make it (George
//! 2026-11-27: MIRELON, TUBOLIT): the tubes' inner diameters and wall
//! thicknesses, their order codes, λ; and the least thickness of a
//! product by vyhláška MH SR č. 14/2016 Z. z. (Slov-Lex, in force from
//! January 2016 to the end of 2026, repealed by act 360/2026 Z. z. § 47; no
//! decree replaces it yet, so its thicknesses stay as recommended): príloha č. 1 gives it at λ 0,035 W/(m·K) at 0 °C by the
//! pipe's inner diameter ([`creabim_core::mep::heat_insulation_mm`]);
//! príloha č. 2 reckons it for any other insulation from the same
//! resistance per metre of pipe, the surface's included (α2 =
//! 10 W/(m²·K), α1 and the pipe's own wall cancel out):
//!
//! ln(dI/dR1′)/(2·λI) + 1/(α2·dI) = ln(dIZ/dR1′)/(2·λIZ) + 1/(α2·dIZ),
//! dI = dR1′ + 2·s(príloha 1), sIZ = (dIZ − dR1′)/2,
//!
//! both λ at 0 °C as the vyhláška gives them. Its 50 % less at
//! manifolds, crossings, joints and penetrations of walls and ceilings
//! (príloha 1 bod 2, príloha 2 bod 2) is not taken: the pipes are whole.
//!
//! Sources (copied in the project files, vyrobcovia/izolacia-potrubi.md):
//! - Armacell Tubolit DG Plus, brochure cs-CZ 112026: λd 0,033 at 0 °C,
//!   0,038 at 40 °C for 6–20 mm, λ(θm) = [32,8 + 0,13·θm +
//!   0,0008·(θm − 40)²] / 1000; over 20 mm λ(θm) = (35 + 0,111·θm) /
//!   1000; tubes 2 m, TL-{Ø}/{s}-DGPLUS; B_L-s1,d0; at most 100 °C.
//! - Mirel Vratimov MIRELON PRO, technical sheet of 2. 1. 2026: λD
//!   −20 °C 0,039, 0 °C 0,044, 10 °C 0,046, 20 °C 0,049, 50 °C 0,057,
//!   90 °C 0,069; tubes 2 m; E_L-s3,d2; at most 90 °C.

use serde::{Deserialize, Serialize};

/// A maker's insulation tube: its place in [`products`] (0 Tubolit DG
/// Plus, 1 MIRELON PRO built in, then the element library's). A project
/// keeps it by name ("TubolitDgPlus", "MirelonPro", else the library's
/// code); a name not known reads as the first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Product(pub u16);

#[allow(non_upper_case_globals)]
impl Product {
    pub const TubolitDgPlus: Product = Product(0);
    pub const MirelonPro: Product = Product(1);
}

/// The names the built-in products are kept by in projects.
const BUILT_IN_NAMES: [&str; 2] = ["TubolitDgPlus", "MirelonPro"];

impl Serialize for Product {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match BUILT_IN_NAMES.get(self.0 as usize) {
            Some(name) => s.serialize_str(name),
            None => s.serialize_str(&self.of().id),
        }
    }
}

impl<'de> Deserialize<'de> for Product {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        Ok(match BUILT_IN_NAMES.iter().position(|n| *n == name) {
            Some(i) => Product(i as u16),
            None => products()
                .iter()
                .position(|p| p.id == name)
                .map_or(Product::default(), |i| Product(i as u16)),
        })
    }
}

/// λ of an insulation: a formula by the wall (Armacell's), or a table by
/// the mean temperature (Mirel's), linear between its points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Lambda {
    /// λ = (a + b·θm + c·(θm − t0)²) / 1000 for walls up to `upToWall`
    /// mm (the last piece for any wall).
    Formula(Vec<LambdaPiece>),
    /// (θm °C, λ W/(m·K)), θm rising; outside them the end values.
    Table(Vec<(f64, f64)>),
}

/// One piece of a [`Lambda::Formula`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LambdaPiece {
    #[serde(default)]
    pub up_to_wall: Option<u32>,
    pub a: f64,
    pub b: f64,
    #[serde(default)]
    pub c: f64,
    #[serde(default)]
    pub t0: f64,
}

/// The tubes of one wall thickness.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Walls {
    pub wall_mm: u32,
    /// The inner diameters it is made in, mm.
    pub inner_mm: Vec<u32>,
    /// Of them, those made to order only.
    #[serde(default)]
    pub to_order: Vec<u32>,
}

/// A maker's insulation as the program and the element library
/// (`izolacie-potrubi`) hold it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Insulation {
    pub id: String,
    pub maker: String,
    /// As the program shows it ("Armacell Tubolit DG Plus").
    pub label: String,
    /// A tube's name and order code, where `{d}` stands for its inner
    /// diameter and `{s}` for its wall, mm; no code where none is given.
    pub name_format: String,
    #[serde(default)]
    pub code_format: String,
    /// The hottest medium it takes, °C.
    pub max_c: f64,
    pub lambda: Lambda,
    /// The tubes made, thinnest wall first.
    pub walls: Vec<Walls>,
    #[serde(default)]
    pub about: String,
    pub source: String,
}

/// The insulations built in: Tubolit DG Plus and MIRELON PRO.
pub fn built_in() -> &'static [Insulation] {
    static B: std::sync::OnceLock<Vec<Insulation>> = std::sync::OnceLock::new();
    B.get_or_init(|| {
        let tubolit = Insulation {
            id: "TubolitDgPlus".into(),
            maker: "Armacell".into(),
            label: "Armacell Tubolit DG Plus".into(),
            name_format: "Tubolit DG Plus {d} × {s}".into(),
            code_format: "TL-{d}/{s}-DGPLUS".into(),
            max_c: 100.0,
            lambda: Lambda::Formula(vec![
                LambdaPiece {
                    up_to_wall: Some(20),
                    a: 32.8,
                    b: 0.13,
                    c: 0.0008,
                    t0: 40.0,
                },
                LambdaPiece {
                    up_to_wall: None,
                    a: 35.0,
                    b: 0.111,
                    c: 0.0,
                    t0: 0.0,
                },
            ]),
            walls: TUBOLIT
                .iter()
                .map(|(w, ds)| Walls {
                    wall_mm: *w,
                    inner_mm: ds.iter().map(|d| d.unsigned_abs()).collect(),
                    to_order: ds.iter().filter(|d| **d < 0).map(|d| d.unsigned_abs()).collect(),
                })
                .collect(),
            about: "tubes 2 m; B_L-s1,d0".into(),
            source: "Armacell Tubolit DG Plus, brochure cs-CZ 112026 (vyrobcovia/izolacia-potrubi.md)".into(),
        };
        let mut walls: Vec<u32> = MIRELON.iter().flat_map(|(_, ws)| ws.iter().copied()).collect();
        walls.sort_unstable();
        walls.dedup();
        let mirelon = Insulation {
            id: "MirelonPro".into(),
            maker: "Mirel Vratimov".into(),
            label: "MIRELON PRO".into(),
            name_format: "MIRELON PRO {d} × {s}".into(),
            code_format: String::new(),
            max_c: 90.0,
            lambda: Lambda::Table(vec![
                (-20.0, 0.039),
                (0.0, 0.044),
                (10.0, 0.046),
                (20.0, 0.049),
                (50.0, 0.057),
                (90.0, 0.069),
            ]),
            walls: walls
                .iter()
                .map(|w| Walls {
                    wall_mm: *w,
                    inner_mm: MIRELON
                        .iter()
                        .filter(|(_, ws)| ws.contains(w))
                        .map(|(d, _)| *d)
                        .collect(),
                    to_order: vec![],
                })
                .collect(),
            about: "tubes 2 m; E_L-s3,d2".into(),
            source: "Mirel Vratimov MIRELON PRO, technical sheet of 2. 1. 2026 (vyrobcovia/izolacia-potrubi.md)".into(),
        };
        vec![tubolit, mirelon]
    })
}

/// Every insulation: the built-in ones (the library's in their place
/// where it replaces one), then the library's own.
pub fn products() -> &'static [Insulation] {
    static ALL: std::sync::OnceLock<&'static [Insulation]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| crate::extlib::devices(crate::extlib::INSULATION, built_in()))
}

impl Insulation {
    /// Whether it is whole and sound, as read from the element library.
    pub fn check_library(&self) -> Result<(), String> {
        use crate::extlib::{check_code, check_number, check_source, check_text};
        check_code(&self.id)?;
        check_text("maker", &self.maker, true, 200)?;
        check_text("label", &self.label, true, 200)?;
        check_text("nameFormat", &self.name_format, true, 200)?;
        check_text("codeFormat", &self.code_format, false, 80)?;
        check_text("about", &self.about, false, 1000)?;
        check_source(&self.source)?;
        check_number("maxC", self.max_c, 20.0, 400.0)?;
        match &self.lambda {
            Lambda::Formula(p) => {
                if p.is_empty() || p.len() > 10 || p.last().is_some_and(|x| x.up_to_wall.is_some())
                {
                    return Err("λ: 1 to 10 pieces, the last for any wall (no upToWall)".into());
                }
                for x in p {
                    for v in [x.a, x.b, x.c, x.t0] {
                        check_number("λ", v, -1000.0, 1000.0)?;
                    }
                }
            }
            Lambda::Table(t) => {
                if t.len() < 2 || t.len() > 100 || t.windows(2).any(|w| w[1].0 <= w[0].0) {
                    return Err("λ: 2 to 100 points, the temperature rising".into());
                }
                for (tm, l) in t {
                    check_number("θm", *tm, -100.0, 400.0)?;
                    check_number("λ", *l, 0.005, 1.0)?;
                }
            }
        }
        for tm in [-20.0, 0.0, 40.0, self.max_c] {
            for w in &self.walls {
                check_number("λ", self.lambda(tm, w.wall_mm), 0.005, 1.0)?;
            }
        }
        if self.walls.is_empty() || self.walls.len() > 40 {
            return Err("1 to 40 walls".into());
        }
        if self.walls.windows(2).any(|w| w[1].wall_mm <= w[0].wall_mm) {
            return Err("the walls must be rising".into());
        }
        for w in &self.walls {
            check_number("wallMm", f64::from(w.wall_mm), 1.0, 200.0)?;
            if w.inner_mm.is_empty() || w.inner_mm.len() > 100 {
                return Err(format!("the wall {} mm has no inner diameters", w.wall_mm));
            }
            for d in w.inner_mm.iter().chain(&w.to_order) {
                check_number("innerMm", f64::from(*d), 4.0, 1000.0)?;
            }
            if w.to_order.iter().any(|d| !w.inner_mm.contains(d)) {
                return Err(format!(
                    "the wall {} mm: a size made to order is not among its sizes",
                    w.wall_mm
                ));
            }
        }
        Ok(())
    }

    /// Whether it may stand in place of the built-in `old`: every tube
    /// `old` makes it still makes.
    pub fn keeps(&self, old: &Insulation) -> Result<(), String> {
        for w in &old.walls {
            for d in &w.inner_mm {
                let made = self
                    .walls
                    .iter()
                    .any(|x| x.wall_mm == w.wall_mm && x.inner_mm.contains(d));
                if !made {
                    return Err(format!(
                        "the tube {d} × {} of the built-in insulation is missing: a project may have it",
                        w.wall_mm
                    ));
                }
            }
        }
        Ok(())
    }

    /// λ at the mean temperature `tm` °C of a tube of `wall_mm`.
    pub fn lambda(&self, tm: f64, wall_mm: u32) -> f64 {
        match &self.lambda {
            Lambda::Formula(pieces) => {
                let p = pieces
                    .iter()
                    .find(|p| p.up_to_wall.is_none_or(|w| wall_mm <= w))
                    .unwrap_or(&pieces[pieces.len() - 1]);
                if p.c == 0.0 {
                    (p.a + p.b * tm) / 1000.0
                } else {
                    (p.a + p.b * tm + p.c * (tm - p.t0).powi(2)) / 1000.0
                }
            }
            Lambda::Table(t) => {
                let n = t.len();
                let tt = tm.clamp(t[0].0, t[n - 1].0);
                let k = t.windows(2).position(|w| tt <= w[1].0).unwrap_or(n - 2);
                let (a, b) = (t[k], t[k + 1]);
                a.1 + (b.1 - a.1) * (tt - a.0) / (b.0 - a.0)
            }
        }
    }
}

impl crate::extlib::Device for Insulation {
    type File = Self;
    fn code(&self) -> &str {
        &self.id
    }
    fn from_file(f: Self) -> Result<Self, String> {
        f.check_library()?;
        Ok(f)
    }
    fn to_file(&self) -> Self {
        self.clone()
    }
    fn keeps(&self, old: &Self) -> Result<(), String> {
        Insulation::keeps(self, old)
    }
    fn same(&self, old: &Self) -> bool {
        let mut a = self.clone();
        a.source = old.source.clone();
        a == *old
    }
}

/// Tubolit DG Plus, standard tubes 2,0 m: (wall, inner diameters; * made
/// to order marked by a negative diameter).
const TUBOLIT: &[(u32, &[i32])] = &[
    (6, &[15, 18, 22, 28, 35]),
    (9, &[-12, 15, 18, 22, 28, 35, 42, 48, 54, 60, 64, 76, 89]),
    (
        13,
        &[-12, 15, 18, 22, 28, 35, 42, 48, 54, 60, 64, 76, 89, 114],
    ),
    (
        20,
        &[15, 18, 22, 28, 35, 42, 48, 54, 60, 64, 76, 89, 110, 114],
    ),
    (25, &[-15, 18, 22, 28, 35, 42, 48, 54, -60, 64, 76, 89, 114]),
    (26, &[-18, -22]),
    (27, &[-15]),
];

/// MIRELON PRO: (inner diameter, walls made).
const MIRELON: &[(u32, &[u32])] = &[
    (6, &[6, 9]),
    (8, &[6, 9]),
    (10, &[6, 9]),
    (12, &[6, 9, 13]),
    (15, &[6, 9, 13, 20]),
    (18, &[6, 9, 13, 20]),
    (20, &[6, 9, 13, 20]),
    (22, &[6, 9, 13, 20, 25]),
    (25, &[6, 9, 13, 20, 25]),
    (28, &[6, 9, 13, 20, 25]),
    (32, &[6, 9, 13, 20, 25]),
    (35, &[6, 9, 13, 20, 25]),
    (40, &[6, 9, 13, 20, 25]),
];

/// λ the services' thicknesses are given at, W/(m·K) at 0 °C (vyhláška
/// č. 14/2016 Z. z., § 1).
pub const LAMBDA_RULE: f64 = 0.035;

/// α2 on the insulation's surface, W/(m²·K) (vyhláška č. 14/2016 Z. z.,
/// príloha č. 2 bod 1).
pub const ALPHA_SURFACE: f64 = 10.0;

/// The least thickness, mm, of insulation of `lambda` (at 0 °C) on a
/// pipe of `outer_mm` that insulates as `rule_mm` at [`LAMBDA_RULE`]
/// does (vyhláška č. 14/2016 Z. z., príloha č. 2).
pub fn least_mm(outer_mm: f64, rule_mm: f64, lambda: f64) -> f64 {
    if rule_mm <= 0.0 {
        return 0.0;
    }
    let d = outer_mm / 1000.0;
    let r = |dx: f64, l: f64| (dx / d).ln() / (2.0 * l) + 1.0 / (ALPHA_SURFACE * dx);
    let need = r(d + 2.0 * rule_mm / 1000.0, LAMBDA_RULE);
    // r rises with the diameter beyond 2λ/α2 (some 7 mm): halve between
    let (mut lo, mut hi) = (d.max(2.0 * lambda / ALPHA_SURFACE), d + 2.0);
    if r(lo, lambda) >= need {
        return (lo - d) / 2.0 * 1000.0;
    }
    for _ in 0..100 {
        let m = (lo + hi) / 2.0;
        if r(m, lambda) >= need {
            hi = m;
        } else {
            lo = m;
        }
    }
    (hi - d) / 2.0 * 1000.0
}

/// A tube of a product picked for a pipe.
#[derive(Clone, Debug, PartialEq)]
pub struct Tube {
    pub product: Product,
    /// Inner diameter and wall, mm.
    pub inner_mm: u32,
    pub wall_mm: u32,
    /// Its name with the size, and its order code.
    pub name: String,
    pub code: String,
    /// Made to order only.
    pub to_order: bool,
    /// λ at 0 °C, W/(m·K), and the least thickness it takes, mm
    /// ([`least_mm`]).
    pub lambda: f64,
    pub least_mm: f64,
    /// Its wall is that thick at least; else it is the thickest made for
    /// the pipe.
    pub enough: bool,
}

impl Product {
    /// Every product: the built-in ones, then the element library's.
    pub fn all() -> Vec<Product> {
        (0..products().len() as u16).map(Product).collect()
    }

    /// Its data (the first product's where the place is not known).
    pub fn of(self) -> &'static Insulation {
        let all = products();
        all.get(self.0 as usize).unwrap_or(&all[0])
    }

    pub fn label(self) -> &'static str {
        &self.of().label
    }

    /// The hottest medium it takes, °C.
    pub fn max_c(self) -> f64 {
        self.of().max_c
    }

    /// λ at the mean temperature `tm` °C of a tube of `wall_mm`.
    pub fn lambda(self, tm: f64, wall_mm: u32) -> f64 {
        self.of().lambda(tm, wall_mm)
    }

    /// The walls it is made in for a pipe of `inner` mm across, thinnest
    /// first, with made to order.
    fn walls(self, inner: u32) -> Vec<(u32, bool)> {
        self.of()
            .walls
            .iter()
            .filter(|w| w.inner_mm.contains(&inner))
            .map(|w| (w.wall_mm, w.to_order.contains(&inner)))
            .collect()
    }

    /// The inner diameters it is made in, smallest first.
    fn inners(self) -> Vec<u32> {
        let mut v: Vec<u32> = self
            .of()
            .walls
            .iter()
            .flat_map(|w| w.inner_mm.iter().copied())
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The tube for a pipe of `outer_mm` that insulates at least as well
    /// as `rule_mm` at [`LAMBDA_RULE`] (vyhláška č. 14/2016 Z. z.): the
    /// smallest inner diameter the pipe goes into, the thinnest wall of
    /// the least thickness at λ of 0 °C; the thickest made when none is.
    /// None for no insulation, no tube the pipe goes into, or a medium
    /// hotter than the product takes.
    pub fn tube(self, outer_mm: f64, rule_mm: f64, medium_c: f64) -> Option<Tube> {
        if rule_mm <= 0.0 {
            return None;
        }
        let inner = self
            .inners()
            .into_iter()
            .find(|d| *d as f64 + 1e-6 >= outer_mm)?;
        if medium_c > self.max_c() {
            return None;
        }
        let walls = self.walls(inner);
        let least = |w: u32| least_mm(outer_mm, rule_mm, self.lambda(0.0, w));
        let found = walls
            .iter()
            .copied()
            .find(|(w, _)| *w as f64 + 1e-6 >= least(*w));
        let enough = found.is_some();
        let (wall, to_order) = found.or_else(|| walls.last().copied())?;
        let fill = |f: &str| {
            f.replace("{d}", &inner.to_string())
                .replace("{s}", &wall.to_string())
        };
        let (name, code) = (fill(&self.of().name_format), fill(&self.of().code_format));
        Some(Tube {
            product: self,
            inner_mm: inner,
            wall_mm: wall,
            name,
            code,
            to_order,
            lambda: self.lambda(0.0, wall),
            least_mm: least(wall),
            enough,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_makers_lambdas() {
        let t = Product::TubolitDgPlus;
        assert!(
            (t.lambda(0.0, 9) - 0.0341).abs() < 2e-4,
            "{}",
            t.lambda(0.0, 9)
        );
        assert!((t.lambda(40.0, 9) - 0.038).abs() < 1e-4);
        assert!((t.lambda(40.0, 25) - 0.0394).abs() < 1e-4);
        let m = Product::MirelonPro;
        assert!((m.lambda(50.0, 9) - 0.057).abs() < 1e-9);
        assert!((m.lambda(35.0, 9) - 0.053).abs() < 1e-9);
    }

    #[test]
    fn the_least_thickness_of_the_vyhlaska() {
        // λ 0,035: the table's own
        assert!((least_mm(16.0, 20.0, 0.035) - 20.0).abs() < 1e-6);
        // poorer insulation wants more, better less
        let more = least_mm(16.0, 20.0, 0.044);
        let less = least_mm(16.0, 20.0, 0.030);
        assert!(more > 26.0 && more < 40.0, "{more}");
        assert!(less < 20.0 && less > 14.0, "{less}");
        // the resistance is the same
        let r = |s: f64, l: f64| {
            let (d, dx) = (0.016, 0.016 + 2.0 * s / 1000.0);
            (dx / d).ln() / (2.0 * l) + 1.0 / (ALPHA_SURFACE * dx)
        };
        assert!((r(more, 0.044) - r(20.0, 0.035)).abs() < 1e-9);
        assert_eq!(least_mm(16.0, 0.0, 0.044), 0.0);
    }

    #[test]
    fn a_tube_insulates_as_well_as_the_rule() {
        // 16 × 2 pipe (12 inside): 20 mm at λ 0,035; Tubolit 0,0341 at
        // 0 °C wants a little less, its 20 mm wall does
        let t = Product::TubolitDgPlus.tube(16.0, 20.0, 35.0).unwrap();
        assert_eq!(
            (t.inner_mm, t.wall_mm, t.code.as_str(), t.enough),
            (18, 20, "TL-18/20-DGPLUS", true)
        );
        assert!(t.least_mm < 20.0);
        // 32 mm pipe, 30 mm asked: Tubolit's thickest for 35 is 25
        let t = Product::TubolitDgPlus.tube(32.0, 30.0, 55.0).unwrap();
        assert_eq!((t.inner_mm, t.wall_mm, t.enough), (35, 25, false));
        // MIRELON (0,044 at 0 °C) needs more than its 20 mm for 18
        let m = Product::MirelonPro.tube(16.0, 20.0, 55.0).unwrap();
        assert_eq!((m.inner_mm, m.wall_mm, m.enough), (18, 20, false));
        assert!(m.least_mm > 25.0);
        // 40 mm pipe into 42
        let t = Product::TubolitDgPlus.tube(40.0, 34.0, 55.0).unwrap();
        assert_eq!(t.inner_mm, 42);
        assert!(Product::TubolitDgPlus.tube(16.0, 0.0, 55.0).is_none());
        // too hot for MIRELON
        assert!(Product::MirelonPro.tube(16.0, 20.0, 95.0).is_none());
    }
}
