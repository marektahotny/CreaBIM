//! A steel column's base plate with its anchor bolts (pätná doska a
//! kotvy, George 2026-12-21): what STN EN 1993-1-8 (6.2.2, 6.2.5,
//! 6.2.6.9–12, 6.2.8, 6.3.4, 5.2.2.5) needs to decide how stiff and how
//! strong the column's foot is. The values of the norm are in the
//! project's tables; here is only what the designer draws.

use crate::{
    framing::Role, members, polygon, Column, Element, ElementId, ElementKind, Model, Slab,
};
use glam::DVec2;
use serde::{Deserialize, Serialize};

/// Where the anchor bolts are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnchorLayout {
    /// Two rows of two bolts, one row past each flange (along the
    /// section's height h): what holds a moment.
    #[default]
    Outside,
    /// Two bolts on the column's axis across the web: a hinge.
    Axis,
}

impl AnchorLayout {
    pub const ALL: [AnchorLayout; 2] = [AnchorLayout::Outside, AnchorLayout::Axis];
    pub fn label(self) -> &'static str {
        match self {
            AnchorLayout::Outside => "4 anchors outside the flanges",
            AnchorLayout::Axis => "2 anchors on the column's axis",
        }
    }
    pub fn count(self) -> u32 {
        match self {
            AnchorLayout::Outside => 4,
            AnchorLayout::Axis => 2,
        }
    }
}

/// How an anchor bolt is held in the concrete (6.2.6.12(4), fig. 6.14).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnchorEnd {
    /// A washer plate (kotevná podložka) under the nut at its foot: no
    /// bond taken (6.2.6.12(6)).
    #[default]
    WasherPlate,
    /// A hook: only for fyb ≤ 300 MPa (6.2.6.12(5)).
    Hook,
}

impl AnchorEnd {
    pub const ALL: [AnchorEnd; 2] = [AnchorEnd::WasherPlate, AnchorEnd::Hook];
    pub fn label(self) -> &'static str {
        match self {
            AnchorEnd::WasherPlate => "Washer plate",
            AnchorEnd::Hook => "Hook",
        }
    }
}

/// The base plate under a steel column's foot. Lengths in mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BasePlate {
    /// Along the section's height h (the strong axis' plane) and across
    /// it (along the flanges' width b).
    pub l: f64,
    pub b: f64,
    pub t: f64,
    /// The plate's steel grade.
    pub grade: String,
    pub layout: AnchorLayout,
    /// "M16"; class "4.6", "5.6", "8.8".
    pub size: String,
    pub class: String,
    /// The bolts' axes from the plate's ends (along l) and its sides
    /// (along b).
    pub ex: f64,
    pub e: f64,
    pub end: AnchorEnd,
    /// Holes larger than normal: the bolts take no shear (6.2.2(5)).
    pub oversized: bool,
    /// The throat of the fillet weld of the column to the plate.
    pub weld_a: f64,
    /// The grout (podliatie) under the plate; its strength at least 0,2
    /// of the foundation's (6.2.5(7)).
    pub grout: f64,
    /// The foundation's concrete and its size round the plate (plan
    /// l × b along the plate's, depth under it); 0: as the plate (no
    /// spreading).
    pub concrete: String,
    pub found_l: f64,
    pub found_b: f64,
    pub found_h: f64,
    /// The plate cast into a concrete floor slab this thick over the
    /// footing (George 2026-12-21: anchored to the strip footing and
    /// encased by a 150 mm slab); 0: not cast in. Not covered by STN EN
    /// 1993-1-8 – waits for his norm pages.
    pub encased: f64,
    /// Its length, width, thickness and steel are those of the plate
    /// drawn under the foot (see [`foot`]); the ones above are then only
    /// what it last was.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub drawn: bool,
}

impl Default for BasePlate {
    fn default() -> Self {
        Self {
            l: 300.0,
            b: 200.0,
            t: 15.0,
            grade: "S235".into(),
            layout: AnchorLayout::Outside,
            size: "M16".into(),
            class: "4.6".into(),
            ex: 40.0,
            e: 40.0,
            end: AnchorEnd::WasherPlate,
            oversized: false,
            weld_a: 5.0,
            grout: 30.0,
            concrete: "C20/25".into(),
            found_l: 0.0,
            found_b: 0.0,
            found_h: 0.0,
            encased: 0.0,
            drawn: false,
        }
    }
}

impl BasePlate {
    /// A plate fitted to a column h × b (mm): 50 mm past the section on
    /// the bolts' side for each row of bolts and 30 mm round it across.
    pub fn for_section(h: f64, b: f64) -> Self {
        let round = |v: f64| (v / 10.0).ceil() * 10.0;
        Self {
            l: round(h + 2.0 * 80.0),
            b: round(b + 2.0 * 30.0).max(120.0),
            ..Self::default()
        }
    }

    /// The bolts' places on the plate, mm, from its centre: x along l,
    /// y along b.
    pub fn bolts(&self) -> Vec<(f64, f64)> {
        let (x, y) = (self.l / 2.0 - self.ex, self.b / 2.0 - self.e);
        match self.layout {
            AnchorLayout::Outside => vec![(-x, -y), (-x, y), (x, -y), (x, y)],
            AnchorLayout::Axis => vec![(0.0, -y), (0.0, y)],
        }
    }

    /// "P 300 × 200 × 15, 4× M16 4.6".
    pub fn describe(&self) -> String {
        let n = |v: f64| format!("{v:.0}");
        format!(
            "P {} × {} × {} {}, {}× {} {}",
            n(self.l),
            n(self.b),
            n(self.t),
            self.grade,
            self.layout.count(),
            self.size,
            self.class
        )
    }
}

// ------------------------------------------------- a plate drawn as a slab

/// The thickest plate taken: the norm's strengths end there (STN EN
/// 1993-1-1, tab. 5.1: t ≤ 80 mm). A slab left at a floor's thickness is
/// so not mistaken for a plate that holds anything.
pub const MAX_T: f64 = 0.080;
/// A steel slab longer than this is a deck, not a column's base plate.
const MAX_SIDE: f64 = 2.0;
/// How exactly the foot has to stand on the plate, m.
const PLAY: f64 = 0.005;
/// How far off the plate's middle a column still counts as in it, m: a
/// drawing's inaccuracy.
const CENTRE: f64 = 0.002;
/// How far off a plate is still told to miss the foot, m.
const NEAR: f64 = 0.3;

/// The plate drawn under a column's foot, as the check takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnPlate {
    pub slab: ElementId,
    pub name: String,
    /// Along the section's height h, across it, and the thickness, mm.
    pub l: f64,
    pub b: f64,
    pub t: f64,
    /// The grade its material names ("S235"); none if it names none.
    pub grade: Option<String>,
    /// Holes are drawn in it: the check does not take them off.
    pub holes: bool,
}

/// Why a steel plate drawn under a foot is not taken as its base plate.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// Not a level rectangle with straight sides.
    NotRectangle,
    Sloped,
    /// Its sides do not run along the column's section.
    Turned,
    /// Thicker than [`MAX_T`].
    TooThick,
    /// It does not reach past the column's section all round.
    TooSmall,
    /// The column stands this far off its middle, m: the check knows only
    /// a plate even round the column, and neither the part even round it
    /// nor the whole is always on the safe side (nearer anchors make the
    /// pulled part stronger and stiffer).
    OffCentre(f64),
    /// This many columns stand on it.
    Shared(usize),
    /// Its top lies this far under the foot (negative: its underside over
    /// it), m.
    Apart(f64),
}

/// Whether a material is steel: by its category, or by its name where it
/// has none.
fn is_steel(model: &Model, id: ElementId) -> Option<&Element> {
    let e = model.get(id)?;
    let ElementKind::Material(m) = &e.kind else {
        return None;
    };
    let category = m.category.trim().to_lowercase();
    let steel = match category.as_str() {
        "" => {
            let name = e.name.to_lowercase();
            match crate::library::guess_category(&e.name) {
                "steel" => true,
                "" => name.contains("oceľ") || name.contains("ocel"),
                _ => false,
            }
        }
        c => c == "steel",
    };
    steel.then_some(e)
}

/// The steel a slab is wholly made of: its own material, or its
/// build-up's single layer.
fn steel_of<'a>(model: &'a Model, s: &Slab) -> Option<&'a Element> {
    let layers = s
        .assembly
        .and_then(|a| model.get(a))
        .and_then(|a| match &a.kind {
            ElementKind::Assembly(a) if !a.layers.is_empty() => Some(&a.layers),
            _ => None,
        });
    let material = match layers {
        Some(l) if l.len() == 1 => l[0].material,
        Some(_) => None,
        None => s.material,
    }?;
    is_steel(model, material)
}

/// A slab that is a steel plate with a steel column's foot on it: no
/// floor and no foundation, whatever it lies on.
pub fn is_base_plate(model: &Model, s: &Slab) -> bool {
    is_plate(model, s)
        && model.iter().any(|e| match &e.kind {
            ElementKind::Column(c) => {
                steel_column(c).is_some() && gap(model, s, c.position, c.span(model).0) == Some(0.0)
            }
            _ => false,
        })
}

/// A slab of steel no bigger than a base plate may be.
fn is_plate(model: &Model, s: &Slab) -> bool {
    let (mut lo, mut hi) = (DVec2::INFINITY, DVec2::NEG_INFINITY);
    for p in &s.boundary {
        (lo, hi) = (lo.min(*p), hi.max(*p));
    }
    s.boundary.len() > 2
        && (hi - lo).max_element() <= MAX_SIDE * std::f64::consts::SQRT_2
        && steel_of(model, s).is_some()
}

/// The steel grade a text names: "Oceľ S235", "S355J2+N" → "S235", "S355".
fn grade_in(text: &str) -> Option<String> {
    let c: Vec<char> = text.chars().collect();
    (0..c.len()).find_map(|i| {
        let digits = c.get(i + 1..i + 4)?;
        (matches!(c[i], 'S' | 's')
            && (i == 0 || !c[i - 1].is_alphanumeric())
            && digits.iter().all(char::is_ascii_digit)
            && !c.get(i + 4).is_some_and(char::is_ascii_digit))
        .then(|| format!("S{}", digits.iter().collect::<String>()))
    })
}

/// Whether the column's foot at `at`, height `z`, stands on (or in) the
/// slab: how far its top lies under the foot (0 on or in it), or none when
/// it is elsewhere in plan.
fn gap(model: &Model, s: &Slab, at: DVec2, z: f64) -> Option<f64> {
    if !polygon::contains(&s.outline(), at) {
        return None;
    }
    let top = s.top_at(members::elevation(model, s.level), at);
    let bottom = top - s.vertical_thickness();
    Some(if z > top + PLAY {
        z - top
    } else if z < bottom - PLAY {
        z - bottom
    } else {
        0.0
    })
}

fn steel_column(c: &Column) -> Option<&crate::framing::Framing> {
    c.framing.as_ref().filter(|f| f.role == Role::SteelColumn)
}

/// The steel plate drawn (as a slab of steel) under a steel column's foot,
/// or why the one there is not its base plate; none when there is none.
pub fn drawn_under(model: &Model, c: &Column) -> Option<Result<DrawnPlate, (String, Refusal)>> {
    let f = steel_column(c)?;
    let foot = c.span(model).0;
    let (e, s, apart) = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Slab(s) if is_plate(model, s) => {
                let d = gap(model, s, c.position, foot)?;
                (d.abs() <= NEAR).then_some((e, s, d))
            }
            _ => None,
        })
        .min_by(|a, b| a.2.abs().total_cmp(&b.2.abs()))?;
    let no = |r: Refusal| Some(Err((e.name.clone(), r)));
    if apart != 0.0 {
        return no(Refusal::Apart(apart));
    }
    if s.slope.is_some_and(|k| k.g.length() > 1e-6) {
        return no(Refusal::Sloped);
    }
    if s.thickness > MAX_T + 1e-9 {
        return no(Refusal::TooThick);
    }
    let on_it = model
        .iter()
        .filter(|o| match &o.kind {
            ElementKind::Column(o) => {
                steel_column(o).is_some()
                    && o.position.distance(c.position) > 1e-3
                    && gap(model, s, o.position, o.span(model).0) == Some(0.0)
            }
            _ => false,
        })
        .count();
    if on_it > 0 {
        return no(Refusal::Shared(on_it + 1));
    }
    let Some(corners) = rectangle(s) else {
        return no(Refusal::NotRectangle);
    };
    // the section's height h runs along the column's own y, its width b
    // along x (turned with it)
    let across = DVec2::from_angle(c.rotation.to_radians());
    let along = across.perp();
    let side = (corners[1] - corners[0]).normalize_or_zero();
    // half a degree
    if side.dot(across).abs().min(side.dot(along).abs()) > 0.0087 {
        return no(Refusal::Turned);
    }
    let reach = |d: DVec2| {
        let v = corners.map(|p| (p - c.position).dot(d));
        let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
        // the side's length and how far its middle is from the column
        (hi - lo, (hi + lo) / 2.0)
    };
    let ((l, off_l), (b, off_b)) = (reach(along), reach(across));
    if crate::framing::section(&f.section).is_some_and(|x| {
        let short = |side: f64, off: f64, sec: f64| side / 2.0 - off.abs() < sec / 2.0 - 1e-4;
        short(l, off_l, x.h) || short(b, off_b, x.b)
    }) {
        return no(Refusal::TooSmall);
    }
    let off = off_l.hypot(off_b);
    if off > CENTRE + 1e-6 {
        return no(Refusal::OffCentre(off));
    }
    // to a tenth of a millimetre
    let mm = |m: f64| (m * 1e4).round() / 10.0;
    let grade = steel_of(model, s).and_then(|m| {
        grade_in(&m.name).or_else(|| match &m.kind {
            ElementKind::Material(m) => grade_in(&m.description),
            _ => None,
        })
    });
    Some(Ok(DrawnPlate {
        slab: e.id,
        name: e.name.clone(),
        l: mm(l),
        b: mm(b),
        t: mm(s.thickness),
        grade,
        holes: !s.holes.is_empty(),
    }))
}

/// The four corners of a slab that is a rectangle; points on its straight
/// sides do not count.
fn rectangle(s: &Slab) -> Option<[DVec2; 4]> {
    if s.has_arcs() {
        return None;
    }
    let n = s.boundary.len();
    let corners: Vec<DVec2> = (0..n)
        .filter(|&i| {
            let (a, p, b) = (
                s.boundary[(i + n - 1) % n],
                s.boundary[i],
                s.boundary[(i + 1) % n],
            );
            let (u, v) = ((p - a).normalize_or_zero(), (b - p).normalize_or_zero());
            u.perp_dot(v).abs() > 1e-3
        })
        .map(|i| s.boundary[i])
        .collect();
    let r: [DVec2; 4] = corners.try_into().ok()?;
    let square = (0..4).all(|i| {
        let u = (r[(i + 1) % 4] - r[i]).normalize_or_zero();
        let v = (r[(i + 2) % 4] - r[(i + 1) % 4]).normalize_or_zero();
        u.dot(v).abs() < 5e-3
    });
    square.then_some(r)
}

/// What a steel column's foot stands on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foot {
    /// The base plate to check: typed in the column's Properties, or with
    /// the sizes of the one drawn under it.
    pub plate: Option<BasePlate>,
    /// The plate drawn under it, or why it is not taken.
    pub drawn: Option<Result<DrawnPlate, (String, Refusal)>>,
    /// Nobody has seen to its anchors, weld, grout and concrete yet: the
    /// column has no plate of its own, so they are the program's usual.
    pub assumed: bool,
}

/// The base plate of a steel column (George 2026-12-22: a plate drawn by
/// hand as a slab of steel is checked too). A plate drawn under a foot
/// that has none set is taken; one set and typed by hand stays as typed; one
/// set as drawn follows the drawing.
pub fn foot(model: &Model, c: &Column) -> Foot {
    let Some(f) = steel_column(c) else {
        return Foot::default();
    };
    let drawn = drawn_under(model, c);
    if f.base.is_none() && f.no_plate {
        return Foot {
            drawn: drawn.filter(Result::is_ok),
            ..Default::default()
        };
    }
    let mut plate = f.base.clone();
    let assumed = plate.is_none();
    if let Some(Ok(d)) = &drawn {
        if plate.as_ref().is_none_or(|p| p.drawn) {
            let p = plate.get_or_insert_with(BasePlate::default);
            p.drawn = true;
            (p.l, p.b, p.t) = (d.l, d.b, d.t);
            if let Some(g) = &d.grade {
                p.grade = g.clone();
            }
        }
    }
    Foot {
        assumed: assumed && plate.is_some(),
        plate,
        drawn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{framing::Framing, Level, Material, Transaction};

    struct Site {
        model: Model,
        level: ElementId,
        steel: ElementId,
        column: ElementId,
    }

    /// A HEA 160 at (1, 2) on ±0.
    fn site(material: &str, description: &str, category: &str) -> Site {
        let mut model = Model::new();
        let level = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let steel = Element::new(
            material,
            ElementKind::Material(Material {
                category: category.into(),
                description: description.into(),
                ..Default::default()
            }),
        );
        let (l, s) = (level.id, steel.id);
        let column = Element::new("Stĺp", ElementKind::Column(post(l, DVec2::new(1.0, 2.0))));
        let id = column.id;
        Transaction::new("t")
            .insert(level)
            .insert(steel)
            .insert(column)
            .apply(&mut model)
            .unwrap();
        Site {
            model,
            level: l,
            steel: s,
            column: id,
        }
    }

    fn post(level: ElementId, at: DVec2) -> Column {
        let mut c = Column::new(level, at, crate::Profile::Round { diameter: 0.1 });
        c.framing = Some(Framing::new(Role::SteelColumn));
        crate::framing::fit_column(&mut c);
        c
    }

    fn slab(s: &Site, x: [f64; 2], y: [f64; 2], t: f64) -> Slab {
        let mut p = Slab::new(
            s.level,
            vec![
                DVec2::new(x[0], y[0]),
                DVec2::new(x[1], y[0]),
                DVec2::new(x[1], y[1]),
                DVec2::new(x[0], y[1]),
            ],
            t,
        );
        p.material = Some(s.steel);
        p
    }

    fn with(s: &Site, p: Slab) -> Model {
        let mut m = s.model.clone();
        Transaction::new("p")
            .insert(Element::new("Plech", ElementKind::Slab(p)))
            .apply(&mut m)
            .unwrap();
        m
    }

    fn column(m: &Model, id: ElementId) -> Column {
        match &m.get(id).unwrap().kind {
            ElementKind::Column(c) => c.clone(),
            _ => unreachable!(),
        }
    }

    fn refusal(m: &Model, id: ElementId) -> Refusal {
        let f = foot(m, &column(m, id));
        assert!(f.plate.is_none());
        f.drawn.unwrap().unwrap_err().1
    }

    #[test]
    fn a_plate_drawn_under_the_foot_is_its_base_plate() {
        let s = site("Oceľ S355", "", "steel");
        // 300 along h (the column's y), 220 across
        let m = with(&s, slab(&s, [0.89, 1.11], [1.85, 2.15], 0.015));
        let f = foot(&m, &column(&m, s.column));
        let p = f.plate.unwrap();
        assert_eq!((p.l, p.b, p.t), (300.0, 220.0, 15.0));
        assert_eq!(p.grade, "S355");
        assert!(p.drawn && f.assumed);
        assert!(f.drawn.unwrap().is_ok());
        // turned by 90° the height h runs along x
        let mut c = column(&m, s.column);
        c.rotation = 90.0;
        let p = foot(&m, &c).plate.unwrap();
        assert_eq!((p.l, p.b), (220.0, 300.0));
        // the column standing on the plate's underside, through it
        c.base_offset = -0.015;
        assert!(foot(&m, &c).plate.is_some());
    }

    #[test]
    fn typed_plates_stay_and_drawn_ones_follow() {
        let s = site("Oceľ S235", "", "steel");
        let m = with(&s, slab(&s, [0.89, 1.11], [1.85, 2.15], 0.015));
        let mut c = column(&m, s.column);
        let typed = BasePlate {
            size: "M20".into(),
            ..BasePlate::default()
        };
        c.framing.as_mut().unwrap().base = Some(typed.clone());
        let f = foot(&m, &c);
        assert_eq!(f.plate.as_ref(), Some(&typed));
        assert!(f.drawn.unwrap().is_ok() && !f.assumed);
        // set as drawn: the drawing's sizes, its own anchors
        c.framing.as_mut().unwrap().base.as_mut().unwrap().drawn = true;
        let p = foot(&m, &c).plate.unwrap();
        assert_eq!((p.l, p.b, p.t), (300.0, 220.0, 15.0));
        assert_eq!(p.size, "M20");
        // the drawn plate gone: what it last was
        let p = foot(&s.model, &c).plate.unwrap();
        assert_eq!((p.l, p.b), (typed.l, typed.b));
        // switched off
        c.framing.as_mut().unwrap().base = None;
        c.framing.as_mut().unwrap().no_plate = true;
        let f = foot(&m, &c);
        assert!(f.plate.is_none() && f.drawn.unwrap().is_ok());
    }

    #[test]
    fn a_column_off_the_plates_middle_is_not_checked_on_it() {
        let s = site("Oceľ S235", "", "steel");
        let m = with(&s, slab(&s, [0.89, 1.11], [1.90, 2.30], 0.02));
        assert!(matches!(refusal(&m, s.column), Refusal::OffCentre(d) if (d - 0.1).abs() < 1e-9));
        // a millimetre is the drawing's inaccuracy: the plate as drawn
        let m = with(&s, slab(&s, [0.89, 1.11], [1.851, 2.151], 0.02));
        let d = drawn_under(&m, &column(&m, s.column)).unwrap().unwrap();
        assert_eq!((d.l, d.b), (300.0, 220.0));
    }

    #[test]
    fn what_is_no_base_plate_says_why() {
        let s = site("Oceľ S235", "", "steel");
        let (x, y) = ([0.85, 1.15], [1.85, 2.15]);
        let plate = |t: f64| slab(&s, x, y, t);
        assert_eq!(refusal(&with(&s, plate(0.25)), s.column), Refusal::TooThick);
        assert_eq!(
            refusal(&with(&s, slab(&s, [0.95, 1.05], y, 0.02)), s.column),
            Refusal::TooSmall
        );
        let mut low = plate(0.02);
        low.top_offset = -0.1;
        assert!(
            matches!(refusal(&with(&s, low), s.column), Refusal::Apart(d) if (d - 0.1).abs() < 1e-9)
        );
        let mut cut = plate(0.02);
        cut.boundary[2] = DVec2::new(1.1, 2.15);
        assert_eq!(refusal(&with(&s, cut), s.column), Refusal::NotRectangle);
        let m = with(&s, plate(0.02));
        let mut c = column(&m, s.column);
        c.rotation = 20.0;
        assert_eq!(drawn_under(&m, &c).unwrap().unwrap_err().1, Refusal::Turned);
        // two columns on one plate
        let mut m = with(&s, slab(&s, [0.8, 1.6], y, 0.02));
        Transaction::new("c")
            .insert(Element::new(
                "Stĺp 2",
                ElementKind::Column(post(s.level, DVec2::new(1.4, 2.0))),
            ))
            .apply(&mut m)
            .unwrap();
        assert_eq!(refusal(&m, s.column), Refusal::Shared(2));
        // a steel deck and a concrete slab are no plates at all
        let deck = with(&s, slab(&s, [-3.0, 3.0], [-3.0, 3.0], 0.01));
        assert_eq!(foot(&deck, &column(&deck, s.column)), Foot::default());
        let c = site("Betón C20/25", "vystužený oceľou", "concrete");
        let m = with(&c, slab(&c, x, y, 0.02));
        assert_eq!(foot(&m, &column(&m, c.column)), Foot::default());
    }

    #[test]
    fn steel_and_its_grade_are_read_from_the_material() {
        // the library's structural steel says it in its description
        let s = site(
            "Steel, structural",
            "Structural steel S355, painted",
            "steel",
        );
        let m = with(&s, slab(&s, [0.85, 1.15], [1.85, 2.15], 0.02));
        assert_eq!(foot(&m, &column(&m, s.column)).plate.unwrap().grade, "S355");
        // one made by hand, with no category and no grade
        let s = site("Oceľ", "", "");
        let m = with(&s, slab(&s, [0.85, 1.15], [1.85, 2.15], 0.02));
        let f = foot(&m, &column(&m, s.column));
        assert_eq!(f.drawn.unwrap().unwrap().grade, None);
        assert_eq!(f.plate.unwrap().grade, "S235");
        assert_eq!(grade_in("S235JR"), Some("S235".into()));
        assert_eq!(grade_in("RAL 7016, BS2350, S2350"), None);
    }

    /// Projects saved before open, and are saved, as they were.
    #[test]
    fn a_typed_plate_is_saved_as_before() {
        let json = serde_json::to_string(&BasePlate::default()).unwrap();
        assert!(!json.contains("drawn"));
        let f = serde_json::to_string(&Framing::new(Role::SteelColumn)).unwrap();
        assert!(!f.contains("no_plate"));
    }
}
