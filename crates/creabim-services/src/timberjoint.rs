//! Timber connections with dowel-type fasteners by STN EN 1995-1-1,
//! chapter 8 (George 2026-12-19 "pusti sa do toho", after the pages of
//! the norm came as screenshots): nails, screws, bolts and dowels in a
//! timber–timber (also panel–timber) or steel–timber joint, single or
//! double shear. The Johansen equations (8.6)–(8.13) with the rope
//! effect (8.2.2(2)), the embedment strengths (8.15, 8.16, 8.20, 8.22,
//! 8.31–8.33, 8.36, 8.37), the yield moments (8.14, 8.30), the
//! effective number in a row (tab. 8.1, 8.34, 8.35, 8.1.2(5)), the
//! least spacings and distances (tab. 8.2, 8.4, 8.5), the nails'
//! predrilling, thickness and penetration (8.3.1) and the splitting by
//! a force at an angle to the grain (8.1.4).
//!
//! Every value of the norm comes from the project's tables (private,
//! user licensed, pbs/statika-parametre.tsv); the formulas are the
//! norm's, written out here.

use crate::jointcheck::{num, BoltLine, BoltResult};
use crate::statics::{value, T_TIMBER, T_TIMBER_GAMMA, T_TIMBER_KMOD};
use creabim_core::fireparams::ParamTable;
use serde::{Deserialize, Serialize};

/// Connections' coefficients (8.2–8.7, 10.4).
pub const T_CONN: &str = "stat_timber_conn";
/// kef of nails in a row (tab. 8.1).
pub const T_KEF: &str = "stat_timber_kef";
/// Least spacings and distances (tab. 8.2–8.6), formulas in the cells.
pub const T_SPACING: &str = "stat_timber_spacing";

/// The fastener.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fastener {
    /// Smooth round nail.
    #[default]
    RoundNail,
    /// Square or grooved nail.
    SquareNail,
    /// Other nails (threaded, ringed).
    OtherNail,
    /// Screw, d the effective diameter def (8.7.1(3)).
    Screw,
    Bolt,
    Dowel,
}

impl Fastener {
    pub const ALL: [Fastener; 6] = [
        Fastener::RoundNail,
        Fastener::SquareNail,
        Fastener::OtherNail,
        Fastener::Screw,
        Fastener::Bolt,
        Fastener::Dowel,
    ];

    /// The English name, the key of its translation.
    pub fn label(self) -> &'static str {
        match self {
            Fastener::RoundNail => "Smooth round nail",
            Fastener::SquareNail => "Square or grooved nail",
            Fastener::OtherNail => "Other nail (threaded, ringed)",
            Fastener::Screw => "Screw (effective diameter)",
            Fastener::Bolt => "Bolt",
            Fastener::Dowel => "Dowel",
        }
    }

    fn is_nail(self) -> bool {
        matches!(
            self,
            Fastener::RoundNail | Fastener::SquareNail | Fastener::OtherNail
        )
    }

    /// The rules of nails apply (nails; screws d ≤ 6 mm, 8.7.1(4)).
    fn nail_rules(self, d: f64) -> bool {
        self.is_nail() || self == Fastener::Screw && d <= 6.0 + 1e-9
    }

    fn rope_key(self) -> &'static str {
        match self {
            Fastener::RoundNail => "rope_round_nails",
            Fastener::SquareNail => "rope_square_nails",
            Fastener::OtherNail => "rope_other_nails",
            Fastener::Screw => "rope_screws",
            Fastener::Bolt => "rope_bolts",
            Fastener::Dowel => "rope_dowels",
        }
    }
}

/// How the members and the shear planes lie.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    /// Two timber members (the side one may be a panel), single shear
    /// (8.6).
    #[default]
    TimberSingle,
    /// Two side members and a middle one, double shear (8.7).
    TimberDouble,
    /// One steel plate on one timber member, single shear (8.9, 8.10).
    SteelSingle,
    /// A steel plate in the middle of two timber side members, double
    /// shear (8.11).
    SteelCentral,
    /// Two outer steel plates on a timber middle member, double shear
    /// (8.12, 8.13).
    SteelOuter,
}

impl Layout {
    pub const ALL: [Layout; 5] = [
        Layout::TimberSingle,
        Layout::TimberDouble,
        Layout::SteelSingle,
        Layout::SteelCentral,
        Layout::SteelOuter,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Layout::TimberSingle => "Timber–timber, single shear",
            Layout::TimberDouble => "Timber–timber, double shear (two side members)",
            Layout::SteelSingle => "Steel plate–timber, single shear",
            Layout::SteelCentral => "Steel plate in the middle of two timbers, double shear",
            Layout::SteelOuter => "Two outer steel plates on a timber, double shear",
        }
    }

    /// Shear planes per fastener.
    pub fn planes(self) -> f64 {
        match self {
            Layout::TimberSingle | Layout::SteelSingle => 1.0,
            _ => 2.0,
        }
    }

    /// The side member is timber (or a panel) in this layout.
    pub fn has_side(self) -> bool {
        !matches!(self, Layout::SteelOuter)
    }

    /// The main (middle or second) member is timber in this layout.
    pub fn has_main(self) -> bool {
        matches!(
            self,
            Layout::TimberSingle | Layout::TimberDouble | Layout::SteelOuter
        )
    }

    pub fn steel(self) -> bool {
        matches!(
            self,
            Layout::SteelSingle | Layout::SteelCentral | Layout::SteelOuter
        )
    }
}

/// A member's material.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Material {
    /// Solid timber or glulam of a strength class of stat_timber.
    #[default]
    Timber,
    /// Plywood, ρk typed (8.20, 8.36).
    Plywood,
    /// OSB/3, OSB/4 (8.22, 8.37).
    Osb,
}

impl Material {
    pub const ALL: [Material; 3] = [Material::Timber, Material::Plywood, Material::Osb];

    pub fn label(self) -> &'static str {
        match self {
            Material::Timber => "Timber (strength class)",
            Material::Plywood => "Plywood",
            Material::Osb => "OSB/3, OSB/4",
        }
    }
}

/// A timber member (or a panel) of the joint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Member {
    pub material: Material,
    /// The strength class (C24, GL24h, D30…) of a timber.
    pub class: String,
    /// ρk of a panel, kg/m³.
    pub rho_k: f64,
    /// Thickness, or the fastener's penetration where less, mm.
    pub t: f64,
    /// The angle between the force and the grain, degrees.
    pub angle: f64,
    /// The member's depth h and the loaded edge's distance to the
    /// farthest fastener he (fig. 8.1), mm; 0: splitting not checked.
    pub h: f64,
    pub he: f64,
}

impl Default for Member {
    fn default() -> Self {
        Self {
            material: Material::Timber,
            class: "C24".into(),
            rho_k: 0.0,
            t: 50.0,
            angle: 0.0,
            h: 0.0,
            he: 0.0,
        }
    }
}

/// The joint typed by the designer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimberJoint {
    pub fastener: Fastener,
    /// Diameter (screws: def), mm; the fastener's fu, MPa.
    pub d: f64,
    pub fu: f64,
    /// The withdrawal capacity Fax,Rk of one fastener, kN (0: unknown,
    /// no rope effect, 8.2.2(2)).
    pub fax: f64,
    /// Nails predrilled.
    pub predrilled: bool,
    pub layout: Layout,
    /// The side member (t1) and the main one (t2).
    pub side: Member,
    pub main: Member,
    /// The steel plate's thickness, mm, and its holes' tolerance less
    /// than 0,1·d (8.2.3(1)); else the plate counts thin.
    pub steel_t: f64,
    pub tight_holes: bool,
    /// Service class 1–3 and the load-duration class (the kmod table's
    /// column: permanent, long, medium, short, instantaneous).
    pub service: u8,
    pub duration: String,
    /// Fasteners in a row parallel to the grain, the rows.
    pub n_row: usize,
    pub rows: usize,
    /// Spacing along the grain a1, across a2, end distance a3, edge
    /// distance a4, mm; the end and the edge loaded or not.
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
    pub a3_loaded: bool,
    pub a4: f64,
    pub a4_loaded: bool,
    /// The joint's design force, kN.
    pub f_ed: f64,
}

impl Default for TimberJoint {
    fn default() -> Self {
        Self {
            fastener: Fastener::Bolt,
            d: 12.0,
            fu: 400.0,
            fax: 0.0,
            predrilled: false,
            layout: Layout::TimberSingle,
            side: Member::default(),
            main: Member {
                t: 100.0,
                ..Member::default()
            },
            steel_t: 8.0,
            tight_holes: false,
            service: 1,
            duration: "medium".into(),
            n_row: 2,
            rows: 1,
            a1: 60.0,
            a2: 48.0,
            a3: 84.0,
            a3_loaded: true,
            a4: 36.0,
            a4_loaded: false,
            f_ed: 0.0,
        }
    }
}

/// The load-duration columns of the kmod table, with their names.
pub const DURATIONS: [(&str, &str); 5] = [
    ("permanent", "Permanent"),
    ("long", "Long-term"),
    ("medium", "Medium-term"),
    ("short", "Short-term"),
    ("instantaneous", "Instantaneous"),
];

// ---------------------------------------------------------------- spacing

/// The value of a spacing cell of tab. 8.2–8.5 ("(4+|cos α|)d",
/// "max(7d; 80 mm)", "90–150°: (1+6 sin α)d; 150–210°: 4d; …") for the
/// diameter d (mm) and the angle α (degrees, 0–90) of the force to the
/// grain; a cell with angle ranges (the unloaded end, a3,c) is taken at
/// 180° − α. `a3t` stands for "a3,t" in a cell.
pub fn spacing(cell: &str, d: f64, alpha: f64, a3t: f64) -> Option<f64> {
    let cell = cell.trim();
    if cell.is_empty() {
        return None;
    }
    let ranges = range_parts(cell);
    let text = if ranges.is_empty() {
        cell.to_string()
    } else {
        let phi = 180.0 - alpha;
        ranges
            .iter()
            .filter(|(from, to, _)| phi >= *from - 1e-9 && phi <= *to + 1e-9)
            .map(|r| r.2.clone())
            .next_back()
            .or_else(|| ranges.first().map(|r| r.2.clone()))?
    };
    let toks = tokens(&text)?;
    let mut p = Parser {
        toks,
        i: 0,
        d,
        a: alpha.to_radians(),
        a3t,
    };
    let v = p.expr()?;
    (p.i == p.toks.len()).then_some(v)
}

/// "90–150°: X; 150–210°: Y" → (90, 150, X), (150, 210, Y).
fn range_parts(cell: &str) -> Vec<(f64, f64, String)> {
    let chars: Vec<char> = cell.chars().collect();
    // the starts of the labels: digits, a dash, digits, "°:"
    let mut labels = vec![];
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() && (i == 0 || !chars[i - 1].is_ascii_digit()) {
            let s = i;
            let mut j = i;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j < chars.len() && matches!(chars[j], '–' | '-') {
                let k0 = j + 1;
                let mut k = k0;
                while k < chars.len() && chars[k].is_ascii_digit() {
                    k += 1;
                }
                if k > k0 && k + 1 < chars.len() && chars[k] == '°' && chars[k + 1] == ':' {
                    let from: String = chars[s..j].iter().collect();
                    let to: String = chars[k0..k].iter().collect();
                    labels.push((
                        s,
                        k + 2,
                        from.parse().unwrap_or(0.0),
                        to.parse().unwrap_or(0.0),
                    ));
                    i = k + 2;
                    continue;
                }
            }
            i = j;
            continue;
        }
        i += 1;
    }
    let mut out = vec![];
    for (n, (_, body, from, to)) in labels.iter().enumerate() {
        let end = labels.get(n + 1).map_or(chars.len(), |l| l.0);
        let text: String = chars[*body..end].iter().collect();
        let text = text.trim().trim_end_matches(';').trim().to_string();
        out.push((*from, *to, text));
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    D,
    Cos { abs: bool },
    Sin { abs: bool },
    A3t,
    Max,
    Plus,
    Minus,
    Times,
    Open,
    Close,
    Semi,
}

fn tokens(s: &str) -> Option<Vec<Tok>> {
    let c: Vec<char> = s.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    let starts = |i: usize, w: &str| -> bool {
        let w: Vec<char> = w.chars().collect();
        c.len() >= i + w.len() && c[i..i + w.len()] == w[..]
    };
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() || ch == 'α' {
            i += 1;
        } else if ch.is_ascii_digit() {
            let mut t = String::new();
            while i < c.len()
                && (c[i].is_ascii_digit()
                    || c[i] == ',' && i + 1 < c.len() && c[i + 1].is_ascii_digit())
            {
                t.push(if c[i] == ',' { '.' } else { c[i] });
                i += 1;
            }
            out.push(Tok::Num(t.parse().ok()?));
        } else if starts(i, "|cos α|") {
            out.push(Tok::Cos { abs: true });
            i += 7;
        } else if starts(i, "|sin α|") {
            out.push(Tok::Sin { abs: true });
            i += 7;
        } else if starts(i, "cos") {
            out.push(Tok::Cos { abs: false });
            i += 3;
        } else if starts(i, "sin") {
            out.push(Tok::Sin { abs: false });
            i += 3;
        } else if starts(i, "max") {
            out.push(Tok::Max);
            i += 3;
        } else if starts(i, "a3,t") {
            out.push(Tok::A3t);
            i += 4;
        } else if starts(i, "mm") {
            i += 2;
        } else {
            out.push(match ch {
                'd' => Tok::D,
                '+' => Tok::Plus,
                '−' | '-' => Tok::Minus,
                '·' | '*' | '×' => Tok::Times,
                '(' => Tok::Open,
                ')' => Tok::Close,
                ';' => Tok::Semi,
                _ => return None,
            });
            i += 1;
        }
    }
    Some(out)
}

struct Parser {
    toks: Vec<Tok>,
    i: usize,
    d: f64,
    a: f64,
    a3t: f64,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i)
    }

    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        loop {
            match self.peek() {
                Some(Tok::Plus) => {
                    self.i += 1;
                    v += self.term()?;
                }
                Some(Tok::Minus) => {
                    self.i += 1;
                    v -= self.term()?;
                }
                _ => return Some(v),
            }
        }
    }

    fn term(&mut self) -> Option<f64> {
        let mut v = self.factor()?;
        loop {
            match self.peek() {
                Some(Tok::Times) => {
                    self.i += 1;
                    v *= self.factor()?;
                }
                // "(5+7|cos α|)d", "6 sin α": a product without a sign
                Some(
                    Tok::Num(_)
                    | Tok::D
                    | Tok::Cos { .. }
                    | Tok::Sin { .. }
                    | Tok::A3t
                    | Tok::Max
                    | Tok::Open,
                ) => {
                    v *= self.factor()?;
                }
                _ => return Some(v),
            }
        }
    }

    fn factor(&mut self) -> Option<f64> {
        let t = self.peek()?.clone();
        self.i += 1;
        Some(match t {
            Tok::Num(v) => v,
            Tok::D => self.d,
            Tok::Cos { abs } => {
                let v = self.a.cos();
                if abs {
                    v.abs()
                } else {
                    v
                }
            }
            Tok::Sin { abs } => {
                let v = self.a.sin();
                if abs {
                    v.abs()
                } else {
                    v
                }
            }
            Tok::A3t => self.a3t,
            Tok::Open => {
                let v = self.expr()?;
                (self.peek() == Some(&Tok::Close)).then_some(())?;
                self.i += 1;
                v
            }
            Tok::Max => {
                (self.peek() == Some(&Tok::Open)).then_some(())?;
                self.i += 1;
                let mut v = self.expr()?;
                while self.peek() == Some(&Tok::Semi) {
                    self.i += 1;
                    v = v.max(self.expr()?);
                }
                (self.peek() == Some(&Tok::Close)).then_some(())?;
                self.i += 1;
                v
            }
            Tok::Minus => -self.factor()?,
            _ => return None,
        })
    }
}

// ------------------------------------------------------------ the check

/// What a check could not take from the tables.
#[derive(Default)]
struct Miss(Vec<String>);

impl Miss {
    fn v(&mut self, tables: &[ParamTable], id: &str, key: &str, col: &str) -> f64 {
        match value(tables, id, key, col) {
            Some(x) => x,
            None => {
                let s = format!("{id}: {key}");
                if !self.0.contains(&s) {
                    self.0.push(s);
                }
                f64::NAN
            }
        }
    }
}

/// One failure mode: its letter, the Johansen part, rope effect allowed.
struct Mode {
    tag: &'static str,
    j: f64,
    rope: bool,
}

fn modes_value(m: &[Mode], fax4: f64, pct: f64) -> Vec<(&'static str, f64)> {
    m.iter()
        .map(|m| {
            let r = if m.rope {
                fax4.min(pct * m.j).max(0.0)
            } else {
                0.0
            };
            (m.tag, m.j + r)
        })
        .collect()
}

fn least(v: &[(&'static str, f64)]) -> (&'static str, f64) {
    v.iter()
        .copied()
        .fold(("", f64::INFINITY), |a, b| if b.1 < a.1 { b } else { a })
}

/// Fastener-and-member values the Johansen equations take.
struct Values {
    d: f64,
    my: f64,
    fax4: f64,
    pct: f64,
}

/// Timber–timber single shear (8.6), per shear plane, N.
fn tt_single(v: &Values, fh1: f64, t1: f64, fh2: f64, t2: f64) -> Vec<(&'static str, f64)> {
    let d = v.d;
    let b = fh2 / fh1;
    let r = t2 / t1;
    let m = [
        Mode {
            tag: "a",
            j: fh1 * t1 * d,
            rope: false,
        },
        Mode {
            tag: "b",
            j: fh2 * t2 * d,
            rope: false,
        },
        Mode {
            tag: "c",
            j: fh1 * t1 * d / (1.0 + b)
                * ((b + 2.0 * b * b * (1.0 + r + r * r) + b.powi(3) * r * r).sqrt()
                    - b * (1.0 + r)),
            rope: true,
        },
        Mode {
            tag: "d",
            j: 1.05 * fh1 * t1 * d / (2.0 + b)
                * ((2.0 * b * (1.0 + b) + 4.0 * b * (2.0 + b) * v.my / (fh1 * d * t1 * t1)).sqrt()
                    - b),
            rope: true,
        },
        Mode {
            tag: "e",
            j: 1.05 * fh1 * t2 * d / (1.0 + 2.0 * b)
                * ((2.0 * b * b * (1.0 + b)
                    + 4.0 * b * (1.0 + 2.0 * b) * v.my / (fh1 * d * t2 * t2))
                    .sqrt()
                    - b),
            rope: true,
        },
        Mode {
            tag: "f",
            j: 1.15 * (2.0 * b / (1.0 + b)).sqrt() * (2.0 * v.my * fh1 * d).sqrt(),
            rope: true,
        },
    ];
    modes_value(&m, v.fax4, v.pct)
}

/// Timber–timber double shear (8.7), per shear plane, N.
fn tt_double(v: &Values, fh1: f64, t1: f64, fh2: f64, t2: f64) -> Vec<(&'static str, f64)> {
    let d = v.d;
    let b = fh2 / fh1;
    let m = [
        Mode {
            tag: "g",
            j: fh1 * t1 * d,
            rope: false,
        },
        Mode {
            tag: "h",
            j: 0.5 * fh2 * t2 * d,
            rope: false,
        },
        Mode {
            tag: "j",
            j: 1.05 * fh1 * t1 * d / (2.0 + b)
                * ((2.0 * b * (1.0 + b) + 4.0 * b * (2.0 + b) * v.my / (fh1 * d * t1 * t1)).sqrt()
                    - b),
            rope: true,
        },
        Mode {
            tag: "k",
            j: 1.15 * (2.0 * b / (1.0 + b)).sqrt() * (2.0 * v.my * fh1 * d).sqrt(),
            rope: true,
        },
    ];
    modes_value(&m, v.fax4, v.pct)
}

/// The share of the thick plate's value between thin (t ≤ 0,5d) and
/// thick (t ≥ d, tight holes) by linear interpolation (8.2.3(1)).
fn thick_share(ts: f64, d: f64, tight: bool, thin_ratio: f64) -> f64 {
    if !tight {
        return 0.0;
    }
    let lo = thin_ratio * d;
    ((ts - lo) / (d - lo)).clamp(0.0, 1.0)
}

/// Johansen modes of the joint per shear plane, N: (the modes shown,
/// the governing tag and value).
fn johansen(
    j: &TimberJoint,
    v: &Values,
    fh1: f64,
    fh2: f64,
    thin_ratio: f64,
) -> (Vec<(String, f64)>, &'static str, f64) {
    let (t1, t2, d) = (j.side.t, j.main.t, v.d);
    let named = |l: Vec<(&'static str, f64)>| -> Vec<(String, f64)> {
        l.into_iter().map(|(t, x)| (format!("{t})"), x)).collect()
    };
    match j.layout {
        Layout::TimberSingle => {
            let m = tt_single(v, fh1, t1, fh2, t2);
            let (g, r) = least(&m);
            (named(m), g, r)
        }
        Layout::TimberDouble => {
            let m = tt_double(v, fh1, t1, fh2, t2);
            let (g, r) = least(&m);
            (named(m), g, r)
        }
        Layout::SteelCentral => {
            let m = modes_value(
                &[
                    Mode {
                        tag: "f",
                        j: fh1 * t1 * d,
                        rope: false,
                    },
                    Mode {
                        tag: "g",
                        j: fh1 * t1 * d * ((2.0 + 4.0 * v.my / (fh1 * d * t1 * t1)).sqrt() - 1.0),
                        rope: true,
                    },
                    Mode {
                        tag: "h",
                        j: 2.3 * (v.my * fh1 * d).sqrt(),
                        rope: true,
                    },
                ],
                v.fax4,
                v.pct,
            );
            let (g, r) = least(&m);
            (named(m), g, r)
        }
        Layout::SteelSingle | Layout::SteelOuter => {
            let k = thick_share(j.steel_t, d, j.tight_holes, thin_ratio);
            let (thin, thick) = if j.layout == Layout::SteelSingle {
                (
                    modes_value(
                        &[
                            Mode {
                                tag: "a",
                                j: 0.4 * fh1 * t1 * d,
                                rope: false,
                            },
                            Mode {
                                tag: "b",
                                j: 1.15 * (2.0 * v.my * fh1 * d).sqrt(),
                                rope: true,
                            },
                        ],
                        v.fax4,
                        v.pct,
                    ),
                    modes_value(
                        &[
                            Mode {
                                tag: "c",
                                j: fh1 * t1 * d,
                                rope: false,
                            },
                            Mode {
                                tag: "d",
                                j: fh1
                                    * t1
                                    * d
                                    * ((2.0 + 4.0 * v.my / (fh1 * d * t1 * t1)).sqrt() - 1.0),
                                rope: true,
                            },
                            Mode {
                                tag: "e",
                                j: 2.3 * (v.my * fh1 * d).sqrt(),
                                rope: true,
                            },
                        ],
                        v.fax4,
                        v.pct,
                    ),
                )
            } else {
                (
                    modes_value(
                        &[
                            Mode {
                                tag: "j",
                                j: 0.5 * fh2 * t2 * d,
                                rope: false,
                            },
                            Mode {
                                tag: "k",
                                j: 1.15 * (2.0 * v.my * fh2 * d).sqrt(),
                                rope: true,
                            },
                        ],
                        v.fax4,
                        v.pct,
                    ),
                    modes_value(
                        &[
                            Mode {
                                tag: "l",
                                j: 0.5 * fh2 * t2 * d,
                                rope: false,
                            },
                            Mode {
                                tag: "m",
                                j: 2.3 * (v.my * fh2 * d).sqrt(),
                                rope: true,
                            },
                        ],
                        v.fax4,
                        v.pct,
                    ),
                )
            };
            let (g0, r0) = least(&thin);
            let (g1, r1) = least(&thick);
            let mut shown = named(thin);
            if k > 0.0 {
                shown.extend(named(thick));
            }
            let r = r0 + (r1 - r0) * k;
            let g = if k <= 0.0 {
                g0
            } else if k >= 1.0 {
                g1
            } else {
                "interpolácia"
            };
            (shown, g, r)
        }
    }
}

/// The joint's check: info, the lines, what the tables lack.
pub fn check(j: &TimberJoint, tables: &[ParamTable]) -> BoltResult {
    let mut m = Miss::default();
    let mut out = BoltResult::default();
    let d = j.d;
    let nail = j.fastener.nail_rules(d);
    let gm = m.v(tables, T_TIMBER_GAMMA, "connections", "value");
    let pct = m.v(tables, T_CONN, j.fastener.rope_key(), "value");
    let thin_ratio = m.v(tables, T_CONN, "thin_plate", "value");
    // the yield moment (8.14, 8.30)
    let my_key = match j.fastener {
        Fastener::SquareNail => "nail_My_square",
        _ if nail => "nail_My_round",
        _ => "bolt_My",
    };
    let my_c = m.v(tables, T_CONN, my_key, "value");
    let my = my_c * j.fu * d.powf(2.6);
    // the members in this layout
    let mut members: Vec<(&str, &Member)> = vec![];
    if j.layout.has_side() {
        members.push(("1", &j.side));
    }
    if j.layout.has_main() {
        members.push(("2", &j.main));
    }
    // ρk and kmod of each member
    let sc = j.service.clamp(1, 3);
    let mut rho = [0.0; 2];
    let mut hardwood = [false; 2];
    let mut kmod = f64::INFINITY;
    for (tag, mb) in &members {
        let i = if *tag == "1" { 0 } else { 1 };
        let row = match mb.material {
            Material::Timber => {
                rho[i] = m.v(tables, T_TIMBER, &mb.class, "rho_k");
                hardwood[i] = mb.class.trim().starts_with('D');
                if mb.class.trim().to_uppercase().starts_with("GL") {
                    format!("glulam_{sc}")
                } else {
                    format!("solid_{sc}")
                }
            }
            Material::Plywood => {
                rho[i] = mb.rho_k;
                format!("plywood_{sc}")
            }
            Material::Osb => format!("osb34_{sc}"),
        };
        kmod = kmod.min(m.v(tables, T_TIMBER_KMOD, &row, &j.duration));
    }
    // the embedment strengths
    let k90_key = |hw: bool| {
        if hw {
            "bolt_k90_hardwood"
        } else {
            "bolt_k90_softwood"
        }
    };
    let fh_at = |m: &mut Miss, i: usize, mb: &Member, alpha: f64| -> f64 {
        match (mb.material, nail) {
            (Material::Plywood, true) => {
                m.v(tables, T_CONN, "nail_fh_plywood", "value") * mb.rho_k * d.powf(-0.3)
            }
            (Material::Osb, true) => {
                m.v(tables, T_CONN, "nail_fh_osb", "value") * d.powf(-0.7) * mb.t.powf(0.1)
            }
            (Material::Plywood, false) => {
                m.v(tables, T_CONN, "bolt_fh_plywood", "value") * (1.0 - 0.01 * d) * mb.rho_k
            }
            (Material::Osb, false) => {
                m.v(tables, T_CONN, "bolt_fh_osb", "value") * d.powf(-0.6) * mb.t.powf(0.2)
            }
            (Material::Timber, true) if d <= 8.0 + 1e-9 => {
                let c = m.v(tables, T_CONN, "nail_fh_coef", "value");
                if j.predrilled {
                    c * (1.0 - 0.01 * d) * rho[i]
                } else {
                    c * rho[i] * d.powf(-0.3)
                }
            }
            (Material::Timber, _) => {
                let f0 = m.v(tables, T_CONN, "bolt_fh_coef", "value") * (1.0 - 0.01 * d) * rho[i];
                let k90 = m.v(tables, T_CONN, k90_key(hardwood[i]), "value") + 0.015 * d;
                let a = alpha.to_radians();
                f0 / (k90 * a.sin().powi(2) + a.cos().powi(2))
            }
        }
    };
    let fh1 = if j.layout.has_side() {
        fh_at(&mut m, 0, &j.side, j.side.angle)
    } else {
        0.0
    };
    let fh2 = if j.layout.has_main() {
        fh_at(&mut m, 1, &j.main, j.main.angle)
    } else {
        0.0
    };
    // parallel to the grain in member i (8.1.2(5))
    let fh1_0 = if j.layout.has_side() {
        fh_at(&mut m, 0, &j.side, 0.0)
    } else {
        0.0
    };
    let fh2_0 = if j.layout.has_main() {
        fh_at(&mut m, 1, &j.main, 0.0)
    } else {
        0.0
    };
    if !m.0.is_empty() {
        out.missing = m.0;
        return out;
    }
    let v = Values {
        d,
        my,
        fax4: j.fax.max(0.0) * 1000.0 / 4.0,
        pct,
    };
    let rule = |out: &mut BoltResult, what: String, ed: String, rd: String, ok: bool| {
        if !ok {
            out.util = f64::INFINITY;
        }
        out.lines.push(BoltLine {
            what,
            ed,
            rd,
            util: f64::NAN,
            ok,
        });
    };
    let push = |out: &mut BoltResult, what: String, ed: String, rd: String, u: f64| {
        out.util = out.util.max(if u.is_finite() { u } else { f64::INFINITY });
        out.lines.push(BoltLine {
            what,
            ed,
            rd,
            util: u,
            ok: u <= 1.0 + 1e-9,
        });
    };
    let mm = |x: f64| num(x, 1) + " mm";
    let kn = |x: f64| num(x / 1000.0, 2) + " kN";

    // ---- the fastener's own rules
    match j.fastener {
        Fastener::Bolt => rule(
            &mut out,
            "Svorník d ≤ 30 mm (8.5.1.1(2))".into(),
            mm(d),
            "≤ 30 mm".into(),
            d <= 30.0 + 1e-9,
        ),
        Fastener::Dowel => {
            let dmin = value(tables, T_CONN, "dowel_d_min", "value").unwrap_or(6.0);
            rule(
                &mut out,
                "Kolík 6 mm < d < 30 mm (8.6(2))".into(),
                mm(d),
                format!("{} – 30 mm", num(dmin, 0)),
                d > dmin && d < 30.0,
            )
        }
        _ => {}
    }
    if j.fastener.is_nail() {
        let pr_rho = m.v(tables, T_CONN, "nail_predrill_rho", "value");
        let pr_d = m.v(tables, T_CONN, "nail_predrill_d", "value");
        let need = d > pr_d + 1e-9
            || members.iter().any(|(tag, mb)| {
                mb.material == Material::Timber
                    && rho[if *tag == "1" { 0 } else { 1 }] > pr_rho + 1e-9
            });
        if need {
            rule(
                &mut out,
                format!(
                    "Predvŕtanie pri ρk > {} kg/m³ alebo d > {} mm (8.3.1.1(2))",
                    num(pr_rho, 0),
                    num(pr_d, 0)
                ),
                if j.predrilled {
                    "predvŕtané"
                } else {
                    "nepredvŕtané"
                }
                .into(),
                "predvŕtať".into(),
                j.predrilled,
            );
        }
        let n_all = j.n_row.max(1) * j.rows.max(1);
        let n_min = m.v(tables, T_CONN, "nail_min", "value");
        rule(
            &mut out,
            "Najmenej 2 klince v spoji (8.3.1.1(9))".into(),
            format!("{n_all}"),
            format!("≥ {}", num(n_min, 0)),
            n_all as f64 >= n_min - 1e-9,
        );
        // the point-side penetration (8.3.1.2(1)(2))
        let pen_key = if j.fastener == Fastener::RoundNail {
            "nail_pen_smooth"
        } else {
            "nail_pen_other"
        };
        let k_pen = m.v(tables, T_CONN, pen_key, "value");
        let t_point = match j.layout {
            Layout::TimberSingle | Layout::SteelOuter => j.main.t,
            _ => j.side.t,
        };
        rule(
            &mut out,
            format!("Prienik hrotu ≥ {}·d (8.3.1.2)", num(k_pen, 0)),
            mm(t_point),
            format!("≥ {}", mm(k_pen * d)),
            t_point >= k_pen * d - 1e-9,
        );
        // the thickness of timber without predrilling (8.18)
        if !j.predrilled {
            let k7 = m.v(tables, T_CONN, "nail_tmin", "value");
            for (tag, mb) in &members {
                if mb.material != Material::Timber {
                    continue;
                }
                let r = rho[if *tag == "1" { 0 } else { 1 }];
                let tmin = (k7 * d).max((13.0 * d - 30.0) * r / 400.0);
                rule(
                    &mut out,
                    format!(
                        "Prvok {tag}: hrúbka bez predvŕtania t ≥ max(7d; (13d − 30)·ρk/400) (8.18)"
                    ),
                    mm(mb.t),
                    format!("≥ {}", mm(tmin)),
                    mb.t >= tmin - 1e-9,
                );
            }
        }
        if !m.0.is_empty() {
            out.missing = m.0;
            return out;
        }
    }

    // ---- one fastener's capacity
    let (shown, gov, rk) = johansen(j, &v, fh1, fh2, thin_ratio);
    out.info.push(format!(
        "My,Rk = {}·fu·d^2,6 = {} Nm; kmod = {} (menšie z prvkov), γM = {}.",
        num(my_c, 2),
        num(my / 1000.0, 1),
        num(kmod, 2),
        num(gm, 2)
    ));
    let mut fh_txt = vec![];
    if j.layout.has_side() {
        fh_txt.push(format!("fh,1,k = {} MPa", num(fh1, 2)));
    }
    if j.layout.has_main() {
        fh_txt.push(format!("fh,2,k = {} MPa", num(fh2, 2)));
    }
    if j.layout.has_side() && j.layout.has_main() {
        fh_txt.push(format!("β = {}", num(fh2 / fh1, 3)));
    }
    out.info.push(fh_txt.join(", ") + ".");
    if j.layout.steel() && j.layout != Layout::SteelCentral {
        let k = thick_share(j.steel_t, d, j.tight_holes, thin_ratio);
        out.info.push(format!(
            "Oceľový plech t = {}: {} (tenký ≤ {}·d, hrubý ≥ d s vôľou otvoru < 0,1·d, 8.2.3).",
            mm(j.steel_t),
            if k <= 0.0 {
                "počíta sa ako tenký".to_string()
            } else if k >= 1.0 {
                "hrubý".to_string()
            } else {
                format!("medzi tenkým a hrubým, podiel hrubého {}", num(k, 2))
            },
            num(thin_ratio, 1)
        ));
    }
    out.info.push(format!(
        "Spôsoby porušenia na strihovú rovinu: {}; rozhoduje {} Fv,Rk = {}{}.",
        shown
            .iter()
            .map(|(t, x)| format!("{t} {}", kn(*x)))
            .collect::<Vec<_>>()
            .join("; "),
        gov,
        kn(rk),
        if v.fax4 > 0.0 {
            format!(
                ", lanový účinok najviac {} % Johansenovej časti",
                num(pct * 100.0, 0)
            )
        } else {
            String::new()
        }
    ));
    let fvrd = kmod * rk / gm;

    // ---- effective number in a row
    let n = j.n_row.max(1) as f64;
    let rows = j.rows.max(1) as f64;
    let planes = j.layout.planes();
    let nef0 = if nail {
        // tab. 8.1: kef by a1/d, linear between
        let col = if j.predrilled {
            "predrilled"
        } else {
            "not_predrilled"
        };
        let pts: Vec<(f64, Option<f64>)> = [
            ("a1_4d", 4.0),
            ("a1_7d", 7.0),
            ("a1_10d", 10.0),
            ("a1_14d", 14.0),
        ]
        .iter()
        .map(|(k, x)| (*x, value(tables, T_KEF, k, col)))
        .collect();
        let r = j.a1 / d;
        let known: Vec<(f64, f64)> = pts.iter().filter_map(|(x, v)| v.map(|v| (*x, v))).collect();
        let kef = if known.is_empty() {
            m.0.push(format!("{T_KEF}: {col}"));
            f64::NAN
        } else if r >= known[known.len() - 1].0 {
            known[known.len() - 1].1
        } else if r < known[0].0 {
            f64::NAN
        } else {
            let w = known
                .windows(2)
                .find(|w| r >= w[0].0 && r <= w[1].0)
                .unwrap_or(&known[..2.min(known.len())]);
            if w.len() < 2 {
                w[0].1
            } else {
                w[0].1 + (w[1].1 - w[0].1) * (r - w[0].0) / (w[1].0 - w[0].0)
            }
        };
        if !kef.is_finite() {
            rule(
                &mut out,
                "Klince v rade: a1 v rozsahu tab. 8.1".into(),
                format!("a1 = {}·d", num(r, 1)),
                format!("≥ {}·d", num(known.first().map_or(4.0, |k| k.0), 0)),
                false,
            );
            1.0
        } else {
            out.info.push(format!(
                "Klince v rade rovnobežne s vláknami: nef = n^kef = {}^{} = {} (8.17, tab. 8.1).",
                j.n_row.max(1),
                num(kef, 2),
                num(n.powf(kef), 2)
            ));
            n.powf(kef)
        }
    } else {
        let e = m.v(tables, T_CONN, "nef_exp", "value");
        let c13 = m.v(tables, T_CONN, "nef_a1", "value");
        // one bolt is no row: a1 has no meaning, nef = 1
        let v0 = if j.n_row <= 1 {
            1.0
        } else {
            n.min(n.powf(e) * (j.a1 / (c13 * d)).powf(0.25))
        };
        out.info.push(format!(
            "Rad rovnobežne s vláknami: nef = min(n; n^{}·(a1/({}·d))^0,25) = {} (8.34); kolmo nef = n (8.35), medzi lineárne.",
            num(e, 1),
            num(c13, 0),
            num(v0, 2)
        ));
        v0
    };
    if !m.0.is_empty() {
        out.missing = m.0;
        return out;
    }
    let timber_angles: Vec<f64> = members
        .iter()
        .filter(|(_, mb)| mb.material == Material::Timber)
        .map(|(_, mb)| mb.angle.abs().min(90.0))
        .collect();
    let all_along = timber_angles.iter().all(|a| *a < 1e-9);
    let nef = if all_along {
        nef0
    } else if nail {
        n
    } else {
        // the least over the timber members, by its angle (8.5.1.1(4))
        timber_angles
            .iter()
            .map(|a| nef0 + (n - nef0) * a / 90.0)
            .fold(n, f64::min)
    };
    let f_ed = j.f_ed.abs() * 1000.0;
    let total = rows * nef * planes * fvrd;
    push(
        &mut out,
        format!(
            "Spoj: Fv,Ed ≤ rady {} × nef {} × roviny {} × Fv,Rd {} (8.1.2, kmod·Fv,Rk/γM)",
            rows,
            num(nef, 2),
            planes,
            kn(fvrd)
        ),
        kn(f_ed),
        kn(total),
        f_ed / total,
    );
    // the force's component along a row with nef (8.1.2(5))
    if !all_along {
        for (tag, mb) in &members {
            if mb.material != Material::Timber {
                continue;
            }
            let a = mb.angle.abs().min(90.0);
            if !(1e-9..=90.0 - 1e-9).contains(&a) {
                continue;
            }
            let (f1, f2) = if *tag == "1" {
                (fh1_0, fh2)
            } else {
                (fh1, fh2_0)
            };
            let (_, _, rk0) = johansen(j, &v, f1, f2, thin_ratio);
            let cap = rows * nef0 * planes * kmod * rk0 / gm;
            let comp = f_ed * a.to_radians().cos();
            push(
                &mut out,
                format!("Prvok {tag}: zložka sily pozdĺž vlákien ≤ rady × nef × Fv,Rd pri 0° (8.1.2(5))"),
                kn(comp),
                kn(cap),
                comp / cap,
            );
        }
    }

    // ---- spacings and distances (tab. 8.2, 8.4, 8.5)
    let row_key = if j.fastener == Fastener::Dowel {
        "dowel".to_string()
    } else if !nail {
        "bolt".to_string()
    } else {
        let small = if d < 5.0 { "_small" } else { "" };
        let r_max = members
            .iter()
            .filter(|(_, mb)| mb.material == Material::Timber)
            .map(|(tag, _)| rho[if *tag == "1" { 0 } else { 1 }])
            .fold(0.0, f64::max);
        if j.predrilled {
            format!("nail_predrilled{small}")
        } else if r_max <= 420.0 + 1e-9 {
            format!("nail_420{small}")
        } else {
            format!("nail_500{small}")
        }
    };
    let sp_factor = if !nail {
        1.0
    } else if j.layout.steel() {
        value(tables, T_CONN, "nail_spacing_steel", "value").unwrap_or(1.0)
    } else if j.side.material != Material::Timber {
        value(tables, T_CONN, "nail_spacing_panel", "value").unwrap_or(1.0)
    } else {
        1.0
    };
    let sp_table = tables.iter().find(|t| t.id == T_SPACING);
    let mut any_spacing = false;
    for (tag, mb) in &members {
        if mb.material != Material::Timber {
            continue;
        }
        let Some(t) = sp_table else {
            out.missing.push(format!("{T_SPACING}: {row_key}"));
            break;
        };
        let a = mb.angle.abs().min(90.0);
        let a3t = spacing(t.cell(&row_key, "a3t"), d, a, 0.0).unwrap_or(f64::NAN);
        let get = |col: &str| spacing(t.cell(&row_key, col), d, a, a3t);
        let (Some(r1), Some(r2), Some(r3), Some(r4)) = (
            get("a1"),
            get("a2"),
            if j.a3_loaded {
                Some(a3t).filter(|x| x.is_finite())
            } else {
                get("a3c")
            },
            get(if j.a4_loaded { "a4t" } else { "a4c" }),
        ) else {
            out.missing.push(format!("{T_SPACING}: {row_key}"));
            break;
        };
        any_spacing = true;
        let (r1, r2) = (r1 * sp_factor, r2 * sp_factor);
        let checks = [
            ("a1 rozstup v rade pozdĺž vlákien", j.a1, r1),
            ("a2 rozstup radov kolmo na vlákna", j.a2, r2),
            (
                if j.a3_loaded {
                    "a3,t vzdialenosť od zaťaženého konca"
                } else {
                    "a3,c vzdialenosť od nezaťaženého konca"
                },
                j.a3,
                r3,
            ),
            (
                if j.a4_loaded {
                    "a4,t vzdialenosť od zaťaženého okraja"
                } else {
                    "a4,c vzdialenosť od nezaťaženého okraja"
                },
                j.a4,
                r4,
            ),
        ];
        for (what, have, need) in checks {
            if what.starts_with("a2") && j.rows <= 1 {
                continue;
            }
            if what.starts_with("a1") && j.n_row <= 1 {
                continue;
            }
            rule(
                &mut out,
                format!(
                    "Prvok {tag}: {what} (tab. {}, α = {}°)",
                    spacing_table_no(j.fastener, nail),
                    num(a, 0)
                ),
                mm(have),
                format!("≥ {}", mm(need)),
                have >= need - 0.05,
            );
        }
    }
    if any_spacing && sp_factor != 1.0 {
        out.info.push(format!(
            "Rozstupy klincov a1, a2 × {} ({}).",
            num(sp_factor, 2),
            if j.layout.steel() {
                "oceľ–drevo, 8.3.1.4"
            } else {
                "doska–drevo, 8.3.1.3"
            }
        ));
    }
    if !j.layout.steel() && j.side.material != Material::Timber {
        out.info.push(
            "Vzdialenosti od okrajov v doske (preglejka 3d nezaťažený, (3 + 4 sin α)d zaťažený, 8.3.1.3) sa tu nekontrolujú."
                .into(),
        );
    }

    // ---- splitting by a force at an angle to the grain (8.1.4)
    let split_c = value(tables, T_CONN, "split_coef", "value");
    for (tag, mb) in &members {
        if mb.material != Material::Timber || mb.h <= 0.0 || mb.he <= 0.0 {
            continue;
        }
        let a = mb.angle.abs().min(90.0);
        if a < 1e-9 {
            continue;
        }
        let hw = hardwood[if *tag == "1" { 0 } else { 1 }];
        if hw {
            out.info.push(format!(
                "Prvok {tag}: rozštiepenie (8.4) platí pre mäkké drevo, pre listnaté sa nekontroluje."
            ));
            continue;
        }
        let Some(c) = split_c else {
            out.missing.push(format!("{T_CONN}: split_coef"));
            continue;
        };
        if mb.he >= mb.h {
            rule(
                &mut out,
                format!("Prvok {tag}: he < h (obr. 8.1)"),
                mm(mb.he),
                format!("< {}", mm(mb.h)),
                false,
            );
            continue;
        }
        // the side members of a double joint each carry half
        let share = if *tag == "1" && planes > 1.5 {
            0.5
        } else {
            1.0
        };
        let f90rk = c * mb.t * 1.0 * (mb.he / (1.0 - mb.he / mb.h)).sqrt();
        let f90rd = kmod * f90rk / gm;
        let fv = share * f_ed * a.to_radians().sin();
        push(
            &mut out,
            format!(
                "Prvok {tag}: rozštiepenie Fv,Ed ≤ F90,Rd, F90,Rk = {}·b·w·√(he/(1 − he/h)), w = 1 (8.2–8.5)",
                num(c, 0)
            ),
            kn(fv),
            kn(f90rd),
            fv / f90rd,
        );
    }
    out
}

fn spacing_table_no(f: Fastener, nail: bool) -> &'static str {
    match f {
        Fastener::Dowel => "8.5",
        _ if nail => "8.2",
        _ => "8.4",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::fireparams;

    fn tables() -> Vec<ParamTable> {
        fireparams::parse(
            "#table stat_timber\n#columns key\tfm_k\trho_k\ttext\nC24\t24\t350\t\nD30\t30\t530\t\n\
             #table stat_timber_kmod\n#columns key\tpermanent\tlong\tmedium\tshort\tinstantaneous\ttext\n\
             solid_1\t0,60\t0,70\t0,80\t0,90\t1,10\t\nsolid_2\t0,60\t0,70\t0,80\t0,90\t1,10\t\n\
             #table stat_timber_gamma\n#columns key\tvalue\ttext\nconnections\t1,30\t\n\
             #table stat_timber_conn\n#columns key\tvalue\ttext\n\
             rope_round_nails\t0,15\t\nrope_square_nails\t0,25\t\nrope_other_nails\t0,50\t\nrope_screws\t1,00\t\n\
             rope_bolts\t0,25\t\nrope_dowels\t0\t\nthin_plate\t0,5\t\nnail_predrill_rho\t500\t\nnail_predrill_d\t6\t\n\
             nail_My_round\t0,3\t\nnail_My_square\t0,45\t\nnail_fh_coef\t0,082\t\nnail_fh_plywood\t0,11\t\nnail_fh_osb\t65\t\n\
             nail_min\t2\t\nnail_pen_smooth\t8\t\nnail_pen_other\t6\t\nnail_tmin\t7\t\nnail_spacing_panel\t0,85\t\n\
             nail_spacing_steel\t0,7\t\nbolt_My\t0,3\t\nbolt_fh_coef\t0,082\t\nbolt_k90_softwood\t1,35\t\n\
             bolt_k90_hardwood\t0,90\t\nbolt_fh_osb\t50\t\nbolt_fh_plywood\t0,11\t\nnef_exp\t0,9\t\nnef_a1\t13\t\n\
             dowel_d_min\t6\t\nsplit_coef\t14\t\n\
             #table stat_timber_kef\n#columns key\tnot_predrilled\tpredrilled\ttext\n\
             a1_14d\t1,0\t1,0\t\na1_10d\t0,85\t0,85\t\na1_7d\t0,7\t0,7\t\na1_4d\t\t0,5\t\n\
             #table stat_timber_spacing\n#columns key\ta1\ta2\ta3t\ta3c\ta4t\ta4c\ttext\n\
             nail_420_small\t(5+5|cos α|)d\t5d\t(10+5cos α)d\t10d\t(5+2sin α)d\t5d\t\n\
             nail_420\t(5+7|cos α|)d\t5d\t(10+5cos α)d\t10d\t(5+5sin α)d\t5d\t\n\
             bolt\t(4+|cos α|)d\t4d\tmax(7d; 80 mm)\t90–150°: (1+6 sin α)d; 150–210°: 4d; 210–270°: (1+6|sin α|)d\tmax((2+2 sin α)d; 3d)\t3d\t\n\
             dowel\t(3+2|cos α|)d\t3d\tmax(7d; 80 mm)\t90–150°: max(a3,t·|sin α|; 3d); 150–210°: 3d; 210–270°: max(a3,t·|sin α|; 3d)\tmax((2+2 sin α)d; 3d)\t3d\t\n",
        )
    }

    #[test]
    fn spacing_cells() {
        let s = |c: &str, a: f64| spacing(c, 12.0, a, 84.0).unwrap();
        assert!((s("(4+|cos α|)d", 0.0) - 60.0).abs() < 1e-9);
        assert!((s("(4+|cos α|)d", 90.0) - 48.0).abs() < 1e-9);
        assert!((s("max(7d; 80 mm)", 0.0) - 84.0).abs() < 1e-9);
        assert!((spacing("max(7d; 80 mm)", 10.0, 0.0, 0.0).unwrap() - 80.0).abs() < 1e-9);
        let a3c = "90–150°: (1+6 sin α)d; 150–210°: 4d; 210–270°: (1+6|sin α|)d";
        assert!((s(a3c, 0.0) - 48.0).abs() < 1e-9);
        assert!((s(a3c, 90.0) - 84.0).abs() < 1e-9);
        let dw = "90–150°: max(a3,t·|sin α|; 3d); 150–210°: 3d; 210–270°: max(a3,t·|sin α|; 3d)";
        assert!((s(dw, 90.0) - 84.0).abs() < 1e-9);
        assert!((s(dw, 10.0) - 36.0).abs() < 1e-9);
        assert!((s("max((2+2 sin α)d; 3d)", 90.0) - 48.0).abs() < 1e-9);
        assert!((s("(10+5cos α)d", 0.0) - 180.0).abs() < 1e-9);
        assert!(spacing("", 12.0, 0.0, 0.0).is_none());
    }

    /// By hand: bolt M12 4.6 (fu 400), C24 (ρk 350) 50 + 100 mm,
    /// single shear along the grain. fh = 0,082·0,88·350 = 25,256 MPa,
    /// My = 0,3·400·12^2,6 = 76 745 Nmm, β = 1. Modes: a 15 154 N,
    /// b 30 307, c 10 297, d 6 809, e 11 400, f 7 843 (no Fax): d
    /// governs; Fv,Rd = 0,8·6 809/1,3 = 4 190 N; one bolt, nef = 1.
    #[test]
    fn a_bolt_by_hand() {
        let j = TimberJoint {
            n_row: 1,
            f_ed: 3.0,
            ..Default::default()
        };
        let r = check(&j, &tables());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        let fh = 0.082 * 0.88 * 350.0;
        let my = 0.3 * 400.0 * 12f64.powf(2.6);
        let (t1, t2, d): (f64, f64, f64) = (50.0, 100.0, 12.0);
        let rr: f64 = t2 / t1;
        let c =
            fh * t1 * d / 2.0 * ((1.0 + 2.0 * (1.0 + rr + rr * rr) + rr * rr).sqrt() - (1.0 + rr));
        let d_mode =
            1.05 * fh * t1 * d / 3.0 * ((4.0 + 12.0 * my / (fh * d * t1 * t1)).sqrt() - 1.0);
        let f_mode = 1.15 * (2.0 * my * fh * d).sqrt();
        let rk = c.min(d_mode).min(f_mode).min(fh * t1 * d);
        let rd = 0.8 * rk / 1.3;
        let line = &r.lines.iter().find(|l| l.what.starts_with("Spoj")).unwrap();
        assert!(
            (line.util - 3000.0 / rd).abs() < 1e-6,
            "{} vs {}",
            line.util,
            3000.0 / rd
        );
        assert!(
            r.info
                .iter()
                .any(|i| i.contains("rozhoduje d Fv,Rk = 6,81 kN")),
            "{:?}",
            r.info
        );
    }

    /// A row of 4 bolts along the grain: nef = min(4; 4^0,9·(60/156)^¼).
    #[test]
    fn a_row_of_bolts() {
        let j = TimberJoint {
            n_row: 4,
            f_ed: 5.0,
            ..Default::default()
        };
        let r = check(&j, &tables());
        let nef = 4f64.powf(0.9) * (60.0 / 156.0f64).powf(0.25);
        assert!(
            r.info.iter().any(|i| i.contains(&num(nef, 2))),
            "{:?}",
            r.info
        );
        // spacings: a1 60 = (4+1)·12 ok, a3,t 84 ok
        assert!(
            r.lines.iter().filter(|l| l.util.is_nan()).all(|l| l.ok),
            "{:?}",
            r.lines
        );
    }

    /// Nails: too thin a timber without predrilling fails 8.18; a steel
    /// plate shortens a1 by 0,7.
    #[test]
    fn nails_rules() {
        let j = TimberJoint {
            fastener: Fastener::RoundNail,
            d: 4.0,
            fu: 600.0,
            layout: Layout::TimberSingle,
            side: Member {
                t: 20.0,
                ..Member::default()
            },
            main: Member {
                t: 40.0,
                ..Member::default()
            },
            n_row: 5,
            rows: 2,
            a1: 40.0,
            a2: 20.0,
            a3: 60.0,
            a4: 20.0,
            f_ed: 2.0,
            ..Default::default()
        };
        let r = check(&j, &tables());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        // 7d = 28 > 20 mm
        assert!(r.lines.iter().any(|l| l.what.contains("8.18") && !l.ok));
        assert!(r.util.is_infinite());
        let j2 = TimberJoint {
            side: Member {
                t: 30.0,
                ..Member::default()
            },
            ..j.clone()
        };
        let r2 = check(&j2, &tables());
        assert!(r2.lines.iter().all(|l| l.ok), "{:?}", r2.lines);
        // kef at a1 = 10d: 0,85
        assert!(r2
            .info
            .iter()
            .any(|i| i.contains("kef") && i.contains("0,85")));
    }

    /// A thick steel plate (t = d, tight holes) in single shear: c, d, e.
    #[test]
    fn steel_plate_thick_and_thin() {
        let base = TimberJoint {
            layout: Layout::SteelSingle,
            steel_t: 12.0,
            n_row: 1,
            f_ed: 1.0,
            ..Default::default()
        };
        let thick = check(
            &TimberJoint {
                tight_holes: true,
                ..base.clone()
            },
            &tables(),
        );
        let thin = check(&base, &tables());
        let u_thick = thick
            .lines
            .iter()
            .find(|l| l.what.starts_with("Spoj"))
            .unwrap()
            .util;
        let u_thin = thin
            .lines
            .iter()
            .find(|l| l.what.starts_with("Spoj"))
            .unwrap()
            .util;
        assert!(u_thick < u_thin);
        let fh = 0.082 * 0.88 * 350.0;
        let my = 0.3 * 400.0 * 12f64.powf(2.6);
        let t1: f64 = 50.0;
        let rk = (fh * t1 * 12.0)
            .min(fh * t1 * 12.0 * ((2.0 + 4.0 * my / (fh * 12.0 * t1 * t1)).sqrt() - 1.0))
            .min(2.3 * (my * fh * 12.0).sqrt());
        assert!((u_thick - 1000.0 / (0.8 * rk / 1.3)).abs() < 1e-6);
    }

    /// A force across the grain of the main member: fh,90 smaller,
    /// splitting checked.
    #[test]
    fn across_the_grain_and_splitting() {
        let j = TimberJoint {
            main: Member {
                t: 100.0,
                angle: 90.0,
                h: 200.0,
                he: 150.0,
                ..Member::default()
            },
            n_row: 1,
            f_ed: 4.0,
            a3: 84.0,
            a4: 48.0,
            a4_loaded: true,
            ..Default::default()
        };
        let r = check(&j, &tables());
        assert!(r.missing.is_empty(), "{:?}", r.missing);
        let split = r
            .lines
            .iter()
            .find(|l| l.what.contains("rozštiepenie"))
            .unwrap();
        let f90 = 14.0 * 100.0 * (150.0f64 / (1.0 - 0.75)).sqrt();
        assert!((split.util - 4000.0 / (0.8 * f90 / 1.3)).abs() < 1e-6);
        let k90 = 1.35 + 0.015 * 12.0;
        let fh90 = 0.082 * 0.88 * 350.0 / k90;
        assert!(
            r.info
                .iter()
                .any(|i| i.contains(&format!("fh,2,k = {}", num(fh90, 2)))),
            "{:?}",
            r.info
        );
    }
}
