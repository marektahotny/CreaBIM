//! How high a chimney's outlet stands above the terrain and above the roof
//! (George 2026-12-12: "pozri, či je nariadenie pre komíny, akú majú mať
//! minimálnu výšku a koľko musia trčať nad strešnou rovinou … a zapracuj
//! kontrolu do aplikácie").
//!
//! The binding numbers are in vyhláška MŽP SR č. 248/2023 Z. z., príloha
//! č. 9 (the only version, in force from 1. 7. 2023), read from Slov-Lex
//! and from Schiedel's copy:
//! - bod 4 a) i., ii.: the outlet at least 4 m above the terrain for
//!   gaseous fuels, 6 m for solid and liquid ones;
//! - bod 5.2.2: over a roof sloping more than 20°, for a rated heat input
//!   (MTP) under 0,3 MW at least 0,6 m above where the chimney leaves the
//!   roof (a)), for 0,3 to 1,2 MW at least 1 m (b)), from 1,2 MW at least
//!   3 m (c)); the clause speaks of the height over the ridge, and only a)
//!   names another reference, so b) and c) are measured over the ridge;
//! - bod 5.2.3: on a flat roof or one of 20° or less, for MTP from 0,3 MW,
//!   0,5 m more;
//! - bod 5.2.4: on a flat roof the parapet counts, and other parts of the
//!   building on it are to be judged by their height and distance.
//!
//! For MTP under 0,3 MW on a flat roof the decree sends to STN EN 15287-1
//! (bod 5.2.1), whose annex D we do not have; the figures Schiedel
//! publishes for it ("Pravidlá pre plochú strechu … podľa STN EN
//! 15287-1", schiedel.com/sk/sluzba/faq) give at least 1,0 m above the
//! roof or its parapet, and at least 1,0 m above a part of the building
//! on the roof of height A that stands nearer than 1,5 × A.
//!
//! Every value is in table [`TABLE`] with its source; a row the designer
//! loads replaces the value built in.

use crate::chimney::Fuel;
use crate::fireparams::{number, ParamTable};
use crate::parts::{Form, Part};
use crate::{ElementId, ElementKind, Model};
use glam::DVec2;

/// The values, columns `key`, `value`, `text`.
pub const TABLE: &str = "chimney_outlet";
pub const TABLES: [&str; 1] = [TABLE];

/// The decree.
pub const DECREE: &str = "vyhl. MŽP SR 248/2023 Z. z., príl. č. 9";
/// The maker's figures for STN EN 15287-1.
pub const SCHIEDEL: &str =
    "Schiedel SK, FAQ, obr. Pravidlá pre plochú strechu (podľa STN EN 15287-1)";

/// The values built in: key, value, where it is from.
pub const BUILT_IN: [(&str, f64, &str); 12] = [
    ("terrain_gas", 4.0, "bod 4 a) i."),
    ("terrain_other", 6.0, "bod 4 a) ii."),
    ("pitch_limit", 20.0, "bod 5.2.2, 5.2.3"),
    ("input_mid", 300.0, "bod 5.2.2 b)"),
    ("input_large", 1200.0, "bod 5.2.2 c)"),
    ("pitched_small", 0.6, "bod 5.2.2 a)"),
    ("pitched_mid", 1.0, "bod 5.2.2 b)"),
    ("pitched_large", 3.0, "bod 5.2.2 c)"),
    ("low_extra", 0.5, "bod 5.2.3"),
    ("flat_small", 1.0, "Schiedel"),
    ("near_factor", 1.5, "Schiedel"),
    ("near_above", 1.0, "Schiedel"),
];

/// The values in use, m (heat input kW, slope °).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub terrain_gas: f64,
    pub terrain_other: f64,
    pub pitch_limit: f64,
    pub input_mid: f64,
    pub input_large: f64,
    pub pitched_small: f64,
    pub pitched_mid: f64,
    pub pitched_large: f64,
    pub low_extra: f64,
    pub flat_small: f64,
    pub near_factor: f64,
    pub near_above: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Rules::read(&[])
    }
}

impl Rules {
    /// The values built in, with the rows of `tables`' [`TABLE`] over them.
    pub fn read(tables: &[ParamTable]) -> Rules {
        let t = tables.iter().find(|t| t.id == TABLE);
        let v = |key: &str| {
            t.and_then(|t| number(t.cell(key, "value")))
                .filter(|v| v.is_finite() && *v >= 0.0)
                .or_else(|| BUILT_IN.iter().find(|r| r.0 == key).map(|r| r.1))
                .unwrap_or(0.0)
        };
        Rules {
            terrain_gas: v("terrain_gas"),
            terrain_other: v("terrain_other"),
            pitch_limit: v("pitch_limit"),
            input_mid: v("input_mid"),
            input_large: v("input_large"),
            pitched_small: v("pitched_small"),
            pitched_mid: v("pitched_mid"),
            pitched_large: v("pitched_large"),
            low_extra: v("low_extra"),
            flat_small: v("flat_small"),
            near_factor: v("near_factor"),
            near_above: v("near_above"),
        }
    }
}

/// What a height is measured from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reference {
    /// The terrain at the chimney.
    Terrain,
    /// The highest point where the roof meets the chimney (miesto
    /// vyústenia na streche).
    Penetration,
    /// The roof's ridge, its highest point.
    Ridge,
    /// A flat roof's top at the chimney.
    FlatRoof,
    /// A flat roof's parapet (atika), its highest.
    Parapet(ElementId),
    /// A part of the building standing on or over the flat roof nearer
    /// than `near_factor` × its height `a` above the roof.
    Near {
        id: ElementId,
        distance: f64,
        a: f64,
    },
}

/// The rule a requirement comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// bod 4 a) i.: gas, above the terrain.
    TerrainGas,
    /// bod 4 a) ii.: solid and liquid fuels, above the terrain.
    TerrainOther,
    /// bod 5.2.2 a).
    PitchedSmall,
    /// bod 5.2.2 b).
    PitchedMid,
    /// bod 5.2.2 c).
    PitchedLarge,
    /// bod 5.2.2 b) + 5.2.3 (+ 5.2.4 the parapet).
    FlatMid,
    /// bod 5.2.2 c) + 5.2.3 (+ 5.2.4 the parapet).
    FlatLarge,
    /// Schiedel's figure: 1,0 m above the flat roof or its parapet.
    FlatSmall,
    /// Schiedel's figure: 1,0 m above a near superstructure.
    Near,
}

impl Rule {
    /// Where it is written, short: "príl. 9 bod 5.2.2 a)".
    pub fn clause(self) -> &'static str {
        match self {
            Rule::TerrainGas => "príl. 9 bod 4 a) i.",
            Rule::TerrainOther => "príl. 9 bod 4 a) ii.",
            Rule::PitchedSmall => "príl. 9 bod 5.2.2 a)",
            Rule::PitchedMid => "príl. 9 bod 5.2.2 b)",
            Rule::PitchedLarge => "príl. 9 bod 5.2.2 c)",
            Rule::FlatMid => "príl. 9 bod 5.2.2 b), 5.2.3",
            Rule::FlatLarge => "príl. 9 bod 5.2.2 c), 5.2.3",
            Rule::FlatSmall | Rule::Near => "Schiedel, STN EN 15287-1",
        }
    }

    /// Where it is written.
    pub fn source(self) -> String {
        let d = |b: &str| format!("{DECREE}, {b}");
        match self {
            Rule::TerrainGas => d("bod 4 a) i."),
            Rule::TerrainOther => d("bod 4 a) ii."),
            Rule::PitchedSmall => d("bod 5.2.2 a)"),
            Rule::PitchedMid => d("bod 5.2.2 b)"),
            Rule::PitchedLarge => d("bod 5.2.2 c)"),
            Rule::FlatMid => d("bod 5.2.2 b), 5.2.3, 5.2.4"),
            Rule::FlatLarge => d("bod 5.2.2 c), 5.2.3, 5.2.4"),
            Rule::FlatSmall | Rule::Near => format!("{SCHIEDEL}; {}", d("bod 5.2.1, 5.2.4")),
        }
    }
}

/// One height the outlet must reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Req {
    pub rule: Rule,
    pub reference: Reference,
    /// The reference's height, absolute m.
    pub at: f64,
    /// How far above it the outlet must be, m.
    pub need: f64,
    /// How far above it the outlet is, m (negative below).
    pub have: f64,
}

impl Req {
    pub fn ok(&self) -> bool {
        self.have + 1e-6 >= self.need
    }
}

/// What could not be judged, or was taken as an assumption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// No terrain is drawn under the chimney: its height above the
    /// terrain is not judged.
    NoTerrain,
    /// The chimney passes through no roof and no slab: its height above
    /// the roof is not judged.
    NoRoof,
    /// The heat input is not given: judged as under 0,3 MW.
    InputNotGiven,
    /// From 1,2 MW less than 3 m (at least 1 m) may be allowed by an
    /// expert opinion (bod 5.2.2 c)).
    ExpertMayAllow,
}

/// The roof the chimney passes through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoofAt {
    pub id: ElementId,
    /// Its slope at the chimney, °.
    pub pitch: f64,
    /// Steeper than the limit (šikmá strecha nad 20°).
    pub sloped: bool,
    /// Where it meets the chimney highest, absolute m.
    pub penetration: f64,
    /// Its highest point, absolute m.
    pub ridge: f64,
}

/// One chimney judged.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub id: ElementId,
    /// The outlet: the chimney's top, absolute m.
    pub outlet: f64,
    pub fuel: Fuel,
    pub input_kw: u32,
    /// The terrain at the chimney, absolute m.
    pub terrain: Option<f64>,
    pub roof: Option<RoofAt>,
    pub reqs: Vec<Req>,
    pub notes: Vec<Note>,
}

impl Finding {
    pub fn ok(&self) -> bool {
        self.reqs.iter().all(Req::ok)
    }

    /// The requirement it misses most, else the tightest one.
    pub fn governing(&self) -> Option<&Req> {
        self.reqs
            .iter()
            .min_by(|a, b| (a.have - a.need).total_cmp(&(b.have - b.need)))
    }
}

/// Every chimney of the model.
pub fn check(model: &Model, rules: &Rules) -> Vec<Finding> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Part(p) if p.chimney.is_some() && !p.void => {
                check_part(model, e.id, p, rules)
            }
            _ => None,
        })
        .collect()
}

/// Chimney `p` (element `id`, maybe being edited) in `model`.
pub fn check_part(model: &Model, id: ElementId, p: &Part, rules: &Rules) -> Option<Finding> {
    let c = p.chimney?;
    let Form::Extrusion {
        outline,
        base,
        height,
        plane: None,
        ..
    } = &p.form
    else {
        return None;
    };
    if outline.len() < 3 {
        return None;
    }
    let z0 = crate::members::elevation(model, p.level) + base;
    let outlet = z0 + height;
    let centre = outline.iter().copied().sum::<DVec2>() / outline.len() as f64;
    let mut f = Finding {
        id,
        outlet,
        fuel: c.fuel,
        input_kw: c.input_kw,
        terrain: terrain_at(model, centre),
        roof: None,
        reqs: vec![],
        notes: vec![],
    };
    // bod 4 a)
    match f.terrain {
        Some(t) => {
            let (rule, need) = match c.fuel {
                Fuel::Gas => (Rule::TerrainGas, rules.terrain_gas),
                Fuel::Solid | Fuel::Liquid => (Rule::TerrainOther, rules.terrain_other),
            };
            f.reqs.push(Req {
                rule,
                reference: Reference::Terrain,
                at: t,
                need,
                have: outlet - t,
            });
        }
        None => f.notes.push(Note::NoTerrain),
    }
    // bod 5
    let Some((roof, outline_of_roof)) = roof_at(model, outline, centre, z0, rules) else {
        f.notes.push(Note::NoRoof);
        return Some(f);
    };
    f.roof = Some(roof);
    let kw = c.input_kw as f64;
    if c.input_kw == 0 {
        f.notes.push(Note::InputNotGiven);
    }
    let size = if kw < rules.input_mid {
        0
    } else if kw < rules.input_large {
        1
    } else {
        2
    };
    if size == 2 {
        f.notes.push(Note::ExpertMayAllow);
    }
    if roof.sloped {
        let (rule, reference, at, need) = match size {
            0 => (
                Rule::PitchedSmall,
                Reference::Penetration,
                roof.penetration,
                rules.pitched_small,
            ),
            1 => (
                Rule::PitchedMid,
                Reference::Ridge,
                roof.ridge,
                rules.pitched_mid,
            ),
            _ => (
                Rule::PitchedLarge,
                Reference::Ridge,
                roof.ridge,
                rules.pitched_large,
            ),
        };
        f.reqs.push(Req {
            rule,
            reference,
            at,
            need,
            have: outlet - at,
        });
        return Some(f);
    }
    // a flat roof or one of 20° or less: over the roof, or its parapet
    let parapet = parapets(model, &outline_of_roof, roof.penetration)
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let (reference, at) = match parapet {
        Some((id, top)) if top > roof.penetration => (Reference::Parapet(id), top),
        _ => (Reference::FlatRoof, roof.penetration),
    };
    let (rule, need) = match size {
        0 => (Rule::FlatSmall, rules.flat_small),
        1 => (Rule::FlatMid, rules.pitched_mid + rules.low_extra),
        _ => (Rule::FlatLarge, rules.pitched_large + rules.low_extra),
    };
    f.reqs.push(Req {
        rule,
        reference,
        at,
        need,
        have: outlet - at,
    });
    // parts of the building over the roof near the chimney
    let skip: Vec<ElementId> = parapet.iter().map(|p| p.0).collect();
    for (nid, top, distance) in risers(model, outline, roof.penetration, &skip) {
        let a = top - roof.penetration;
        if a > 1e-3 && distance < rules.near_factor * a {
            f.reqs.push(Req {
                rule: Rule::Near,
                reference: Reference::Near {
                    id: nid,
                    distance,
                    a,
                },
                at: top,
                need: rules.near_above,
                have: outlet - top,
            });
        }
    }
    Some(f)
}

/// The terrain drawn over `p`, absolute m: the highest.
pub fn terrain_at(model: &Model, p: DVec2) -> Option<f64> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Site(s) => match &s.form {
                crate::site::SiteForm::Terrain { boundary, .. }
                    if crate::polygon::contains(boundary, p) =>
                {
                    Some(crate::members::elevation(model, s.level) + s.ground_at(p))
                }
                _ => None,
            },
            _ => None,
        })
        .reduce(f64::max)
}

/// The roof the chimney (outline `o`, centre `c`, underside `z0`) passes
/// through: the highest roof over it whose top there is above the
/// chimney's underside, else the highest slab it passes through (a flat
/// roof drawn as a slab). With the roof's outline in plan.
fn roof_at(
    model: &Model,
    o: &[DVec2],
    c: DVec2,
    z0: f64,
    rules: &Rules,
) -> Option<(RoofAt, Vec<DVec2>)> {
    let mut best: Option<(f64, RoofAt, Vec<DVec2>)> = None;
    for e in model.iter() {
        let ElementKind::Roof(r) = &e.kind else {
            continue;
        };
        let eaves = r.eave_outline();
        if !crate::polygon::contains(&eaves, c) {
            continue;
        }
        let base = r.base(model);
        let vt = r.vertical_thickness();
        let top = |p: DVec2| base + r.underside_at(p) + vt;
        let tc = top(c);
        if tc <= z0 || best.as_ref().is_some_and(|b| b.0 >= tc) {
            continue;
        }
        let penetration = o.iter().map(|p| top(*p)).fold(tc, f64::max);
        let faces = r.faces();
        let g = faces
            .iter()
            .find(|f| crate::polygon::contains(&f.outline, c))
            .map(|f| f.g.length())
            .unwrap_or_else(|| {
                if r.shape == crate::RoofShape::Flat {
                    0.0
                } else {
                    r.pitch.to_radians().tan()
                }
            });
        let pitch = g.atan().to_degrees();
        best = Some((
            tc,
            RoofAt {
                id: e.id,
                pitch,
                sloped: pitch > rules.pitch_limit + 1e-9,
                penetration,
                ridge: (base + r.peak()).max(penetration),
            },
            eaves,
        ));
    }
    if let Some((_, r, o)) = best {
        return Some((r, o));
    }
    // a flat roof drawn as a slab: the highest slab the chimney passes
    for e in model.iter() {
        let ElementKind::Slab(s) = &e.kind else {
            continue;
        };
        let so = s.outline();
        if !crate::polygon::contains(&so, c) {
            continue;
        }
        let el = crate::members::elevation(model, s.level);
        let tc = s.top_at(el, c);
        if tc <= z0 || best.as_ref().is_some_and(|b| b.0 >= tc) {
            continue;
        }
        let penetration = o.iter().map(|p| s.top_at(el, *p)).fold(tc, f64::max);
        let pitch = s.slope.map_or(0.0, |sl| sl.g.length().atan().to_degrees());
        let (_, hi) = s.top_range(el);
        best = Some((
            tc,
            RoofAt {
                id: e.id,
                pitch,
                sloped: pitch > rules.pitch_limit + 1e-9,
                penetration,
                ridge: hi.max(penetration),
            },
            so,
        ));
    }
    best.map(|(_, r, o)| (r, o))
}

/// The top of roof (or flat-roof slab) `id` at `p`, absolute m.
pub fn roof_top_at(model: &Model, id: ElementId, p: DVec2) -> Option<f64> {
    match &model.get(id)?.kind {
        ElementKind::Roof(r) => Some(r.base(model) + r.underside_at(p) + r.vertical_thickness()),
        ElementKind::Slab(s) => Some(s.top_at(crate::members::elevation(model, s.level), p)),
        _ => None,
    }
}

/// A wall's top, absolute m.
fn wall_top(model: &Model, w: &crate::Wall) -> f64 {
    crate::walls::base_z(model, w) + crate::walls::constrained_height(model, w).unwrap_or(w.height)
}

/// The parapets of a flat roof with outline `roof`: walls reaching above
/// its top `top` with the roof on one side of them only (0,3 m past their
/// face), with their tops.
fn parapets(model: &Model, roof: &[DVec2], top: f64) -> Vec<(ElementId, f64)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) if !w.is_arc() && w.curtain.is_none() => {
                let wt = wall_top(model, w);
                if wt <= top + 1e-3 || crate::walls::base_z(model, w) > top + 1e-3 {
                    return None;
                }
                let mid = (w.start + w.end) / 2.0;
                let side = w.direction().perp() * (w.thickness / 2.0 + 0.3);
                let a = crate::polygon::contains(roof, mid + side);
                let b = crate::polygon::contains(roof, mid - side);
                (a != b).then_some((e.id, wt))
            }
            _ => None,
        })
        .collect()
}

/// Walls and solid parts (not chimneys) reaching above `top`, but those in
/// `skip`: each with its top and its distance in plan from the chimney's
/// outline `o`.
fn risers(model: &Model, o: &[DVec2], top: f64, skip: &[ElementId]) -> Vec<(ElementId, f64, f64)> {
    let mut out = vec![];
    for e in model.iter() {
        if skip.contains(&e.id) {
            continue;
        }
        match &e.kind {
            ElementKind::Wall(w) if !w.is_arc() => {
                let wt = wall_top(model, w);
                if wt <= top + 1e-3 {
                    continue;
                }
                let d = (poly_segment_distance(o, w.start, w.end) - w.thickness / 2.0).max(0.0);
                out.push((e.id, wt, d));
            }
            ElementKind::Part(p) if !p.void && p.chimney.is_none() => {
                let Form::Extrusion {
                    outline,
                    base,
                    height,
                    plane: None,
                    ..
                } = &p.form
                else {
                    continue;
                };
                if outline.len() < 3 {
                    continue;
                }
                let pt = crate::members::elevation(model, p.level) + base + height;
                if pt <= top + 1e-3 {
                    continue;
                }
                let n = outline.len();
                let d = (0..n)
                    .map(|i| poly_segment_distance(o, outline[i], outline[(i + 1) % n]))
                    .fold(f64::INFINITY, f64::min);
                let inside = o.iter().any(|q| crate::polygon::contains(outline, *q));
                out.push((e.id, pt, if inside { 0.0 } else { d }));
            }
            _ => {}
        }
    }
    out
}

fn point_segment(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn segments_cross(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let o = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

/// The plan distance from closed outline `o` to segment `a`–`b`: 0 where
/// they cross or the segment lies inside.
fn poly_segment_distance(o: &[DVec2], a: DVec2, b: DVec2) -> f64 {
    if crate::polygon::contains(o, a) || crate::polygon::contains(o, b) {
        return 0.0;
    }
    let n = o.len();
    let mut d = f64::INFINITY;
    for i in 0..n {
        let (p, q) = (o[i], o[(i + 1) % n]);
        if segments_cross(p, q, a, b) {
            return 0.0;
        }
        d = d
            .min(point_segment(p, a, b))
            .min(point_segment(q, a, b))
            .min(point_segment(a, p, q))
            .min(point_segment(b, p, q));
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chimney::Chimney;
    use crate::{Element, Level, Roof, RoofShape, Transaction};

    trait Add {
        fn add(&mut self, e: Element) -> ElementId;
    }

    impl Add for Model {
        fn add(&mut self, e: Element) -> ElementId {
            let id = e.id;
            Transaction::new("t").insert(e).apply(self).unwrap();
            id
        }
    }

    fn house(shape: RoofShape, pitch: f64) -> (Model, ElementId) {
        let mut m = Model::new();
        let level = m.add(Element::new(
            "1NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        ));
        let mut r = Roof::new(
            level,
            vec![
                DVec2::new(0.0, 0.0),
                DVec2::new(10.0, 0.0),
                DVec2::new(10.0, 8.0),
                DVec2::new(0.0, 8.0),
            ],
            shape,
        );
        r.pitch = pitch;
        r.overhang = 0.0;
        r.thickness = 0.2;
        r.edge = 0;
        m.add(Element::new("Roof", ElementKind::Roof(r)));
        (m, level)
    }

    fn chimney(
        m: &mut Model,
        level: ElementId,
        at: DVec2,
        height: f64,
        fuel: Fuel,
        kw: u32,
    ) -> ElementId {
        let c = Chimney {
            fuel,
            input_kw: kw,
            ..Default::default()
        };
        let p = Part::chimney(level, c, at, DVec2::X, 0.0, height);
        m.add(Element::new("Komín", ElementKind::Part(p)))
    }

    fn one(m: &Model) -> Finding {
        check(m, &Rules::default()).remove(0)
    }

    #[test]
    fn the_decree_values_are_built_in_and_a_row_replaces_one() {
        let r = Rules::default();
        assert_eq!((r.terrain_gas, r.terrain_other), (4.0, 6.0));
        assert_eq!(
            (r.pitched_small, r.pitched_mid, r.pitched_large),
            (0.6, 1.0, 3.0)
        );
        assert_eq!((r.low_extra, r.pitch_limit), (0.5, 20.0));
        let t = crate::fireparams::parse(
            "#table chimney_outlet\n#norm x\n#edition y\n#columns key\tvalue\ttext\npitched_small\t0,8\tx\n",
        );
        let r = Rules::read(&t);
        assert_eq!(r.pitched_small, 0.8);
        assert_eq!(r.terrain_other, 6.0);
    }

    #[test]
    fn on_a_steep_gable_roof_a_small_chimney_needs_0_6_m_over_where_it_leaves_the_roof() {
        let (mut m, level) = house(RoofShape::Gable, 40.0);
        // half-way up the slope, 1 m from the eave edge 0 (y = 1)
        let id = chimney(&mut m, level, DVec2::new(5.0, 1.0), 9.0, Fuel::Solid, 20);
        let f = one(&m);
        assert_eq!(f.id, id);
        let roof = f.roof.unwrap();
        assert!(roof.sloped && (roof.pitch - 40.0).abs() < 0.5, "{roof:?}");
        let r = f
            .reqs
            .iter()
            .find(|r| r.rule == Rule::PitchedSmall)
            .unwrap();
        assert_eq!(r.reference, Reference::Penetration);
        assert!((r.need - 0.6).abs() < 1e-9);
        // the roof meets the chimney highest at its upper face
        assert!(r.at > 1.0 && r.at < roof.ridge, "{r:?} {roof:?}");
        assert!((r.have - (9.0 - r.at)).abs() < 1e-9);
        assert_eq!(f.notes, vec![Note::NoTerrain]);
    }

    #[test]
    fn a_larger_input_is_measured_over_the_ridge() {
        let (mut m, level) = house(RoofShape::Gable, 40.0);
        chimney(&mut m, level, DVec2::new(5.0, 1.0), 9.0, Fuel::Liquid, 500);
        let f = one(&m);
        let r = f.reqs.iter().find(|r| r.rule == Rule::PitchedMid).unwrap();
        assert_eq!(r.reference, Reference::Ridge);
        assert!((r.at - f.roof.unwrap().ridge).abs() < 1e-9);
        assert!((r.need - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_flat_roof_wants_a_metre_over_its_parapet_and_without_input_says_so() {
        let (mut m, level) = house(RoofShape::Flat, 0.0);
        let mut w = crate::Wall::new(level, DVec2::new(0.0, 0.0), DVec2::new(10.0, 0.0), 0.3, 4.0);
        w.base_offset = 0.0;
        let wid = m.add(Element::new("Atika", ElementKind::Wall(w)));
        chimney(&mut m, level, DVec2::new(5.0, 4.0), 4.5, Fuel::Gas, 0);
        let f = one(&m);
        assert!(!f.roof.unwrap().sloped);
        assert!(f.notes.contains(&Note::InputNotGiven));
        let r = f.reqs.iter().find(|r| r.rule == Rule::FlatSmall).unwrap();
        assert_eq!(r.reference, Reference::Parapet(wid));
        assert!((r.at - 4.0).abs() < 1e-9);
        assert!((r.have - 0.5).abs() < 1e-9);
        assert!(!r.ok());
        assert!(!f.ok());
    }

    #[test]
    fn a_superstructure_near_a_flat_roof_chimney_must_be_cleared_by_a_metre() {
        let (mut m, level) = house(RoofShape::Flat, 0.0);
        // 2 m above the roof's top (0,2), 2 m from the chimney: 2 < 1,5 × 2
        let box_ = Part::extrusion(
            level,
            vec![
                DVec2::new(7.0, 3.0),
                DVec2::new(9.0, 3.0),
                DVec2::new(9.0, 5.0),
                DVec2::new(7.0, 5.0),
            ],
            0.2,
            2.0,
        );
        let bid = m.add(Element::new("Strojovňa", ElementKind::Part(box_)));
        chimney(&mut m, level, DVec2::new(4.8, 4.0), 3.0, Fuel::Solid, 15);
        let f = one(&m);
        let r = f
            .reqs
            .iter()
            .find(|r| matches!(r.reference, Reference::Near { id, .. } if id == bid))
            .unwrap();
        assert!((r.at - 2.2).abs() < 1e-9);
        assert!((r.have - 0.8).abs() < 1e-9 && !r.ok());
    }

    #[test]
    fn the_terrain_height_depends_on_the_fuel() {
        let (mut m, level) = house(RoofShape::Gable, 40.0);
        let t = crate::site::Site::terrain(
            level,
            vec![
                DVec2::new(-20.0, -20.0),
                DVec2::new(30.0, -20.0),
                DVec2::new(30.0, 30.0),
                DVec2::new(-20.0, 30.0),
            ],
            -0.3,
            0.5,
        );
        m.add(Element::new("Terén", ElementKind::Site(t)));
        chimney(&mut m, level, DVec2::new(5.0, 1.0), 5.5, Fuel::Gas, 20);
        let f = one(&m);
        let r = f.reqs.iter().find(|r| r.rule == Rule::TerrainGas).unwrap();
        assert!((r.at + 0.3).abs() < 1e-9 && (r.have - 5.8).abs() < 1e-9 && r.ok());
        let (mut m2, level2) = house(RoofShape::Gable, 40.0);
        chimney(&mut m2, level2, DVec2::new(5.0, 1.0), 5.5, Fuel::Solid, 20);
        assert!(one(&m2).notes.contains(&Note::NoTerrain));
    }
}
