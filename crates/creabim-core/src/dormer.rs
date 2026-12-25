//! Dormers (vikiere) on a pitched roof's slope (George 2026-12-16: "toto
//! všetko budeme musieť nejakým spôsobom dopracovať, aby sa dalo
//! modelovať všetko korektne a jednoducho"; the kinds from PREFA's chart
//! of dormer shapes: sedlový, valbový, pultový, štítový …).
//!
//! A dormer is drawn as one thing and built of real parts: its front wall
//! and two cheeks (bočnice) are walls of the dormer's build-up (George
//! builds them of "Vikier – drevený rám …", VIK-DR-160), its roof is a
//! roof of its own, and the main roof is cut open under it. The parts are
//! made and kept in step by [`settle`] whenever the dormer, its roof or a
//! part changes: walls and roof then count in the take-off, the data
//! standard, the sections and IFC as any other. A part's build-up and
//! material stay as the designer sets them; its geometry is the dormer's.
//!
//! Geometry: the front wall's outer face stands across the slope at
//! [`Dormer::at`], square to the fall line, on the main roof's top. The
//! dormer's roof rests on the front and cheek walls' outer faces at the
//! eave height [`Dormer::eave`] and runs back until its top meets the main
//! roof's top: the valleys of a gable dormer, the level back edge of a
//! shed dormer. Every surface is a plane, so where two meet is a straight
//! line, and the dormer's roof is a convex polygon clipped by those lines.

use crate::members::{clip_half_plane, offset_edges, Roof, RoofShape, RoofSlope};
use crate::{Element, ElementId, ElementKind, Model, Transaction, Wall};
use glam::DVec2;
use serde::{Deserialize, Serialize};

/// The dormer's shape (PREFA's chart of dormers).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DormerKind {
    /// Sedlový: two slopes meeting at a ridge, a gable over the front.
    #[default]
    Gable,
    /// Valbový: a slope over the front (a hip) and either side.
    Hip,
    /// Pultový: one slope, flatter than the main roof, rising from the
    /// front back into it.
    Shed,
    /// Štítový (trojboký): a gable dormer without cheeks, its slopes
    /// rising straight out of the main roof; the front a triangle.
    Triangle,
    /// Oblúkový: cheeks and a front wall, a half-round (barrel) roof.
    Arched,
    /// Volské oko: an eyebrow, a low arch rising out of the main roof,
    /// no cheeks.
    Eyebrow,
    /// Napoleonský: a wide, flat eyebrow.
    Napoleon,
    /// Trapézový: a shed dormer whose sides are slopes running down onto
    /// the main roof, its front wall a trapezoid.
    Trapezoid,
}

impl DormerKind {
    pub const ALL: [DormerKind; 8] = [
        DormerKind::Gable,
        DormerKind::Hip,
        DormerKind::Shed,
        DormerKind::Triangle,
        DormerKind::Arched,
        DormerKind::Eyebrow,
        DormerKind::Napoleon,
        DormerKind::Trapezoid,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DormerKind::Gable => "Gable dormer",
            DormerKind::Hip => "Hipped dormer",
            DormerKind::Shed => "Shed dormer",
            DormerKind::Triangle => "Triangular gable dormer",
            DormerKind::Arched => "Arched dormer",
            DormerKind::Eyebrow => "Eyebrow dormer",
            DormerKind::Napoleon => "Napoleon dormer",
            DormerKind::Trapezoid => "Trapezoid dormer",
        }
    }

    /// Whether its roof is an arch.
    pub fn arched(self) -> bool {
        matches!(
            self,
            DormerKind::Arched | DormerKind::Eyebrow | DormerKind::Napoleon
        )
    }

    /// Whether its own roof's pitch counts (an arch has a rise instead).
    pub fn has_pitch(self) -> bool {
        !self.arched()
    }

    /// Whether its eave height counts: the walls' top, or a trapezoid's
    /// front.
    pub fn has_eave(self) -> bool {
        self.has_cheeks() || self == DormerKind::Trapezoid
    }

    /// Whether it has cheek walls either side.
    pub fn has_cheeks(self) -> bool {
        matches!(
            self,
            DormerKind::Gable | DormerKind::Hip | DormerKind::Shed | DormerKind::Arched
        )
    }
}

/// The elements a dormer is built of, made by [`settle`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DormerParts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front: Option<ElementId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<ElementId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<ElementId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof: Option<ElementId>,
}

impl DormerParts {
    pub fn ids(&self) -> Vec<ElementId> {
        [self.front, self.left, self.right, self.roof]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// A dormer on a slope of roof `roof`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dormer {
    /// The main roof's level: the dormer's walls and roof are on it.
    pub level: ElementId,
    /// The main roof it stands on.
    pub roof: ElementId,
    #[serde(default)]
    pub kind: DormerKind,
    /// The middle of the front wall's outer face, in plan.
    pub at: DVec2,
    /// Across the front wall's outer faces, m.
    pub width: f64,
    /// Where the dormer's roof meets the front wall's outer face (its
    /// eave, the wall plate), m above the level. A triangular dormer has
    /// no front wall under its eaves: they lie on the main roof.
    pub eave: f64,
    /// Its own roof's pitch, degrees.
    pub pitch: f64,
    /// How far its roof runs past the front and the cheeks, in plan, m.
    pub overhang: f64,
    /// An arched dormer's rise over its springing, m (0: as the kind
    /// starts it, [`Dormer::rise`]).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rise: f64,
    /// A trapezoid dormer's side slopes, degrees (0: [`SIDE_PITCH`]).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub side_pitch: f64,
    /// The developed width of its valleys' sheet, mm, typed by the
    /// designer (0: not yet given).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub valley_mm: f64,
    /// The developed width of a level junction's sheet, mm (0: not yet).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub junction_mm: f64,
    #[serde(default)]
    pub parts: DormerParts,
    /// Detached ([`crate::detach`]): the opening in the main roof, in
    /// plan, edited by its corners. The walls and the roof are ordinary
    /// elements and nothing here shapes them any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Vec<DVec2>>,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// A trapezoid dormer's side slopes to start from, degrees (a design
/// value, the designer types the real one).
pub const SIDE_PITCH: f64 = 60.0;

impl Dormer {
    /// The arch's rise, m: as typed, else to start from (design values,
    /// PREFA's chart drawn to scale): an arched dormer half its width (a
    /// half-round), an eyebrow a fifth, a Napoleon dormer an eighth.
    pub fn rise(&self) -> f64 {
        if self.rise > 0.0 {
            return self.rise.min(self.width / 2.0);
        }
        let share = match self.kind {
            DormerKind::Arched => 0.5,
            DormerKind::Eyebrow => 0.2,
            _ => 0.125,
        };
        self.width * share
    }

    /// The trapezoid's side slopes, degrees.
    pub fn side_pitch(&self) -> f64 {
        if self.side_pitch > 0.0 {
            self.side_pitch.clamp(5.0, 85.0)
        } else {
            SIDE_PITCH
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.at.is_finite() {
            return Err("a dormer needs a place".into());
        }
        if let Some(h) = &self.own {
            if h.len() < 3 || h.iter().any(|p| !p.is_finite()) {
                return Err("a dormer's opening needs three corners".into());
            }
        }
        if !(0.3..=20.0).contains(&self.width) {
            return Err("a dormer's width is out of range".into());
        }
        if !(1.0..=80.0).contains(&self.pitch) {
            return Err("a dormer's pitch is out of range".into());
        }
        if !(0.0..=2.0).contains(&self.overhang) {
            return Err("a dormer's overhang is out of range".into());
        }
        Ok(())
    }
}

/// The main roof's slope under a dormer: the planes of its underside and
/// its top, absolute heights `z = c + g · p`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slope {
    pub g: DVec2,
    pub under: f64,
    pub top: f64,
}

impl Slope {
    /// A line in plan carried up onto the slope: its length there, and
    /// how much it rises to the metre.
    pub fn along(&self, a: DVec2, b: DVec2) -> (f64, f64) {
        let u = b - a;
        let l = u.length();
        if l < 1e-9 {
            return (0.0, 0.0);
        }
        let rise = self.g.dot(u / l);
        (l * (1.0 + rise * rise).sqrt(), rise.abs())
    }

    pub fn top_at(&self, p: DVec2) -> f64 {
        self.top + self.g.dot(p)
    }

    pub fn under_at(&self, p: DVec2) -> f64 {
        self.under + self.g.dot(p)
    }

    /// Down the slope, in plan: the way the dormer faces.
    pub fn down(&self) -> DVec2 {
        -self.g.normalize_or_zero()
    }

    /// The pitch, degrees.
    pub fn pitch(&self) -> f64 {
        self.g.length().atan().to_degrees()
    }
}

/// A roof's thickness measured upright on a face falling `g` per metre.
fn upright(thickness: f64, g: DVec2) -> f64 {
    thickness * (1.0 + g.length_squared()).sqrt()
}

/// The slope of roof `roof` under `at`: the face it is over, or the
/// nearest one.
pub fn slope_under(model: &Model, roof: ElementId, at: DVec2) -> Option<Slope> {
    let ElementKind::Roof(r) = &model.get(roof)?.kind else {
        return None;
    };
    let base = r.base(model);
    let faces = r.faces();
    let f = faces
        .iter()
        .find(|f| crate::polygon::contains(&f.outline, at))
        .or_else(|| {
            faces.iter().min_by(|a, b| {
                let d = |f: &&crate::members::RoofFace| {
                    let c = f.outline.iter().copied().sum::<DVec2>() / f.outline.len() as f64;
                    c.distance(at)
                };
                d(a).total_cmp(&d(b))
            })
        })?;
    Some(Slope {
        g: f.g,
        under: base + f.c,
        top: base + f.c + upright(r.thickness, f.g),
    })
}

/// The least pitch a dormer can stand on: below it the slope has no fall
/// line to face down.
pub const MIN_HOST_PITCH: f64 = 5.0;

/// How far back the dormer's roof is looked for before it is said never
/// to meet the main roof, m.
const FAR: f64 = 60.0;

/// The wall thickness a dormer's walls take without a build-up: that of
/// "Vikier – drevený rám …" (VIK-DR-160 of the Slovak base, 197,8 mm).
pub const WALL: f64 = 0.2;

/// A dormer laid out: its roof, its walls' axes and the hole in the main
/// roof.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub slope: Slope,
    /// Down the slope, in plan (the way the front faces).
    pub dir: DVec2,
    /// Along the front, left to right seen from inside.
    pub across: DVec2,
    /// The dormer's own roof, ready to be its roof part.
    pub roof: Roof,
    /// The front wall's axis and its base, absolute.
    pub front: (DVec2, DVec2),
    pub front_base: f64,
    /// The cheeks' axes (start → end, exterior on the right), none for a
    /// triangular dormer.
    pub left: Option<(DVec2, DVec2)>,
    pub right: Option<(DVec2, DVec2)>,
    /// The hole in the main roof: inside the walls, up to where the
    /// dormer's roof meets it.
    pub hole: Vec<DVec2>,
    /// The eave, absolute.
    pub eave: f64,
}

impl Layout {
    /// How far back from the front the dormer reaches, m in plan.
    pub fn depth(&self, at: DVec2) -> f64 {
        self.roof
            .boundary
            .iter()
            .map(|p| (at - *p).dot(self.dir))
            .fold(0.0, f64::max)
    }

    /// The front wall's height at its outer face, from the main roof's
    /// top to the eave.
    pub fn front_height(&self) -> f64 {
        self.eave - self.front_base
    }
}

/// Lay dormer `d` out on its roof, its walls `wall` thick, its roof built
/// like `template` (thickness, build-up, material: the roof part's own, or
/// the main roof's for a new dormer).
pub fn layout(model: &Model, d: &Dormer, wall: f64, template: &Roof) -> Result<Layout, String> {
    d.validate()?;
    let slope = slope_under(model, d.roof, d.at).ok_or("The dormer's roof is gone")?;
    if slope.pitch() < MIN_HOST_PITCH {
        return Err("A dormer needs a sloped roof under it".into());
    }
    let dir = slope.down();
    let across = dir.perp();
    let level_z = crate::members::elevation(model, d.level);
    let (l, r) = (d.at - across * d.width / 2.0, d.at + across * d.width / 2.0);
    let front_base = slope.top_at(d.at);
    let eave = if d.kind.has_cheeks() {
        level_z + d.eave
    } else {
        front_base
    };
    if d.kind.has_eave() && level_z + d.eave < front_base + 0.1 {
        return Err("The dormer's eave is below the roof at its front".into());
    }
    // a trapezoid's front stands up to the eave, its sides start on the
    // main roof
    let front_rise = level_z + d.eave - front_base;
    let (span, rise) = (d.width, d.rise());
    if matches!(d.kind, DormerKind::Shed | DormerKind::Trapezoid) && d.pitch >= slope.pitch() - 0.5
    {
        return Err("A shed dormer's roof must be flatter than the main roof".into());
    }
    let back = |p: DVec2| p - dir * FAR;
    // its roof as a strip running far back, to find its planes: edges
    // front, right cheek, back, left cheek (counter-clockwise: the inside
    // is behind the front)
    let strip = vec![l, r, back(r), back(l)];
    let mut provisional = template.clone();
    provisional.level = d.level;
    provisional.boundary = strip.clone();
    provisional.pitch = d.pitch;
    provisional.overhang = 0.0;
    provisional.base_offset = eave - level_z;
    provisional.holes.clear();
    provisional.layer_edges.clear();
    provisional.butts.clear();
    provisional.slopes.clear();
    let (shape, edge) = match d.kind {
        DormerKind::Gable
        | DormerKind::Triangle
        | DormerKind::Arched
        | DormerKind::Eyebrow
        | DormerKind::Napoleon => (RoofShape::Gable, 1),
        DormerKind::Hip | DormerKind::Trapezoid => (RoofShape::Hip, 0),
        DormerKind::Shed => (RoofShape::Shed, 0),
    };
    // edge `side`: 0 front, ±1 a side, None running into the main roof
    let slope_of = |side: Option<i32>| match (d.kind, side) {
        (_, None) => RoofSlope::Gable,
        (DormerKind::Trapezoid, Some(0)) => RoofSlope::HalfHip {
            pitch: d.pitch,
            at: front_rise,
        },
        (DormerKind::Trapezoid, Some(_)) => RoofSlope::Pitch(d.side_pitch()),
        (k, Some(0)) if k != DormerKind::Hip && k != DormerKind::Shed => RoofSlope::Gable,
        (k, Some(_)) if k.arched() => RoofSlope::Arch { rise, span },
        _ => RoofSlope::Auto,
    };
    provisional.shape = shape;
    provisional.edge = edge;
    for (i, side) in [Some(0), Some(1), None, Some(-1)].into_iter().enumerate() {
        let s = match (d.kind, side) {
            (DormerKind::Shed, _) => RoofSlope::Auto,
            _ => slope_of(side),
        };
        provisional.set_slope(i, s);
    }
    let mut planes: Vec<(DVec2, f64)> = vec![];
    for f in provisional.faces() {
        if !planes
            .iter()
            .any(|(g, c)| g.distance(f.g) < 1e-9 && (c - f.c).abs() < 1e-9)
        {
            planes.push((f.g, f.c));
        }
    }
    if planes.is_empty() {
        return Err("The dormer's roof has no slope".into());
    }
    // where its top stays over the main roof's top
    let mut plate = strip.clone();
    for (g, c) in &planes {
        let top_c = eave + c + upright(template.thickness, *g);
        // keep (g − slope.g) · p + top_c − slope.top ≥ 0
        plate = clip_half_plane(&plate, slope.g - *g, top_c - slope.top);
        if plate.len() < 3 {
            return Err("The dormer's roof doesn't rise over the main roof".into());
        }
    }
    let reach = |p: &DVec2| (d.at - *p).dot(dir);
    if plate.iter().any(|p| reach(p) > FAR - 1e-3) {
        return Err("The dormer's roof never meets the main roof: make it steeper".into());
    }
    // which of its edges are the front, the cheeks, or run into the main
    // roof
    let n = plate.len();
    let on = |p: DVec2, side: i32| match side {
        0 => reach(&p).abs() < 1e-6,
        s => ((p - d.at).dot(across) - s as f64 * d.width / 2.0).abs() < 1e-6,
    };
    let what = |i: usize| -> Option<i32> {
        let (a, b) = (plate[i], plate[(i + 1) % n]);
        [0, 1, -1].into_iter().find(|s| on(a, *s) && on(b, *s))
    };
    let kinds: Vec<Option<i32>> = (0..n).map(what).collect();
    let front_edge = kinds
        .iter()
        .position(|k| *k == Some(0))
        .ok_or("The dormer's front is under the main roof")?;
    // a triangular dormer's cheeks run into the main roof too: no
    // overhang there
    let butt = |k: Option<i32>| match k {
        None => true,
        Some(0) => false,
        Some(_) => !d.kind.has_cheeks(),
    };
    let mut roof = provisional;
    roof.boundary = plate.clone();
    roof.overhang = d.overhang;
    roof.butts = (0..n).filter(|i| butt(kinds[*i])).collect();
    roof.slopes.clear();
    roof.edge = match d.kind {
        DormerKind::Hip | DormerKind::Shed | DormerKind::Trapezoid => front_edge,
        _ => kinds
            .iter()
            .position(|k| matches!(k, Some(1) | Some(-1)))
            .ok_or("The dormer's roof is too short")?,
    };
    for (i, k) in kinds.iter().enumerate() {
        roof.set_slope(i, slope_of(*k));
    }
    // the walls' axes: the front's and cheeks' outer faces moved in by
    // half the wall
    let half = wall / 2.0;
    let cheeks = d.kind.has_cheeks();
    let inset = if cheeks { half } else { 0.0 };
    let fl = l - dir * half + across * inset;
    let fr = r - dir * half - across * inset;
    // a cheek runs back to where the dormer's underside comes down onto
    // the main roof's top over its axis
    let underside = |p: DVec2| {
        eave + planes
            .iter()
            .map(|(g, c)| c + g.dot(p))
            .fold(f64::INFINITY, f64::min)
    };
    let run_back = |from: DVec2| -> f64 {
        let gap = |s: f64| underside(from - dir * s) - slope.top_at(from - dir * s);
        if gap(0.0) <= 0.0 {
            return 0.0;
        }
        let (mut lo, mut hi) = (0.0, FAR);
        for _ in 0..80 {
            let m = (lo + hi) / 2.0;
            if gap(m) > 0.0 {
                lo = m;
            } else {
                hi = m;
            }
        }
        lo
    };
    let (left, right) = if cheeks {
        let (sl, sr) = (run_back(fl), run_back(fr));
        if sl < 0.05 || sr < 0.05 {
            return Err("The dormer's cheeks would be too short".into());
        }
        (Some((fl - dir * sl, fl)), Some((fr, fr - dir * sr)))
    } else {
        (None, None)
    };
    // the hole: the walls' inner faces, and where the roofs meet
    let by: Vec<f64> = kinds
        .iter()
        .map(|k| match k {
            Some(0) => -wall,
            Some(_) if cheeks => -wall,
            _ => 0.0,
        })
        .collect();
    let hole = offset_edges(&plate, &by);
    Ok(Layout {
        slope,
        dir,
        across,
        roof,
        front: (fl, fr),
        front_base,
        left,
        right,
        hole,
        eave,
    })
}

/// The holes dormers cut in roof `roof`.
pub fn roof_holes(model: &Model, roof: ElementId) -> Vec<Vec<DVec2>> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Dormer(d) if d.roof == roof => Some(d),
            _ => None,
        })
        .filter_map(|d| hole(model, d))
        .collect()
}

/// The opening dormer `d` cuts in its main roof, in plan.
pub fn hole(model: &Model, d: &Dormer) -> Option<Vec<DVec2>> {
    if let Some(h) = &d.own {
        return Some(h.clone());
    }
    let (wall, template) = part_sizes(model, d)?;
    layout(model, d, wall, &template).ok().map(|l| l.hole)
}

/// The corners of a detached dormer's opening, on the main roof's top.
pub fn own_corners(model: &Model, d: &Dormer) -> Vec<glam::DVec3> {
    let level_z = crate::members::elevation(model, d.level);
    let s = slope_under(model, d.roof, d.at);
    d.own
        .iter()
        .flatten()
        .map(|p| p.extend(s.map_or(level_z + d.eave, |s| s.top_at(*p))))
        .collect()
}

/// The dormer whose part `id` is.
pub fn owner_of(model: &Model, id: ElementId) -> Option<ElementId> {
    model
        .iter()
        .find(|e| matches!(&e.kind, ElementKind::Dormer(d) if d.parts.ids().contains(&id)))
        .map(|e| e.id)
}

/// The dormer build-up of the model: a wall build-up named "Vikier …".
pub fn wall_assembly(model: &Model) -> Option<(ElementId, f64)> {
    crate::assembly::assemblies(model)
        .into_iter()
        .find(|(_, n, a)| {
            a.usage == crate::assembly::AssemblyUse::Wall && n.to_lowercase().starts_with("vikier")
        })
        .map(|(id, _, a)| (id, a.total()))
}

/// The wall thickness and roof template a dormer's parts have now (or
/// would have, made new).
fn part_sizes(model: &Model, d: &Dormer) -> Option<(f64, Roof)> {
    let wall = [d.parts.front, d.parts.left, d.parts.right]
        .into_iter()
        .flatten()
        .find_map(|id| match model.get(id).map(|e| &e.kind) {
            Some(ElementKind::Wall(w)) => Some(w.thickness),
            _ => None,
        })
        .or_else(|| wall_assembly(model).map(|(_, t)| t))
        .unwrap_or(WALL);
    let template = match d.parts.roof.and_then(|id| model.get(id)).map(|e| &e.kind) {
        Some(ElementKind::Roof(r)) => r.clone(),
        _ => match &model.get(d.roof)?.kind {
            ElementKind::Roof(r) => {
                let mut t = r.clone();
                t.battens = r.battens.clone();
                t
            }
            _ => return None,
        },
    };
    Some((wall, template))
}

/// A dormer's sheet-metal lengths, m, along the main roof's top: where
/// its front and cheeks stand on the roof (lemovanie, as round a
/// chimney), its roof's valleys into the main roof (úžľabie), and a level
/// junction (a shed dormer's back edge, napojenie).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DormerFlashing {
    pub abutment: f64,
    pub valley: f64,
    pub junction: f64,
}

pub fn flashing(model: &Model, d: &Dormer) -> Option<DormerFlashing> {
    if d.own.is_some() {
        return own_flashing(model, d);
    }
    let (wall, template) = part_sizes(model, d)?;
    let lay = layout(model, d, wall, &template).ok()?;
    let along = |a: DVec2, b: DVec2| lay.slope.along(a, b);
    let mut out = DormerFlashing {
        abutment: d.width,
        ..Default::default()
    };
    for (a, b) in [lay.left, lay.right].into_iter().flatten() {
        out.abutment += along(a, b).0;
    }
    out.butts(&lay.roof, &lay.slope);
    Some(out)
}

/// A detached dormer's flashings, measured on its walls and roof as they
/// are now.
fn own_flashing(model: &Model, d: &Dormer) -> Option<DormerFlashing> {
    let slope = slope_under(model, d.roof, d.at)?;
    let mut out = DormerFlashing::default();
    // the front's axis ends on the cheeks' axes, its face runs on to
    // their outer faces
    for cheek in [d.parts.left, d.parts.right].into_iter().flatten() {
        if let Some(ElementKind::Wall(w)) = model.get(cheek).map(|e| &e.kind) {
            out.abutment += w.thickness / 2.0;
        }
    }
    for id in d.parts.ids() {
        match model.get(id).map(|e| &e.kind) {
            Some(ElementKind::Wall(w)) => out.abutment += slope.along(w.start, w.end).0,
            Some(ElementKind::Roof(r)) => out.butts(r, &slope),
            _ => {}
        }
    }
    Some(out)
}

impl DormerFlashing {
    /// Adds where its roof `r` meets the main roof's slope `s`: a level
    /// line is a junction, a rising one a valley.
    fn butts(&mut self, r: &Roof, s: &Slope) {
        let n = r.boundary.len();
        for &i in r.butts.iter().filter(|i| **i < n) {
            let (l, rise) = s.along(r.boundary[i], r.boundary[(i + 1) % n]);
            if rise < 1e-3 {
                self.junction += l;
            } else {
                self.valley += l;
            }
        }
    }
}

/// The elements of dormer `id` as they should be: each part, new or
/// changed, and the dormer with its parts' ids.
fn rebuild(model: &Model, id: ElementId, claimed: &[ElementId]) -> Vec<crate::Op> {
    let Some(e) = model.get(id) else {
        return vec![];
    };
    let ElementKind::Dormer(d) = &e.kind else {
        return vec![];
    };
    // detached: its walls and roof are edited by hand
    if d.own.is_some() {
        return vec![];
    }
    let mut d = d.clone();
    // parts that are gone, or another dormer's (a copied dormer), are made
    // anew
    let keep = |p: Option<ElementId>, wall: bool| {
        p.filter(|p| !claimed.contains(p))
            .filter(|p| match model.get(*p).map(|e| &e.kind) {
                Some(ElementKind::Wall(_)) => wall,
                Some(ElementKind::Roof(_)) => !wall,
                _ => false,
            })
    };
    d.parts = DormerParts {
        front: keep(d.parts.front, true),
        left: keep(d.parts.left, true),
        right: keep(d.parts.right, true),
        roof: keep(d.parts.roof, false),
    };
    let Some((wall, template)) = part_sizes(model, &d) else {
        return vec![];
    };
    let Ok(lay) = layout(model, &d, wall, &template) else {
        // laid out wrong (a value out of reach): the parts stay as they were
        return vec![];
    };
    let mut ops = vec![];
    let level_z = crate::members::elevation(model, d.level);
    let mut put = |slot: Option<ElementId>, name: &str, kind: ElementKind| -> ElementId {
        match slot.and_then(|p| model.get(p)) {
            Some(before) => {
                let mut after = before.clone();
                after.kind = kind;
                if after != *before {
                    ops.push(crate::Op::Replace {
                        before: before.clone(),
                        after,
                    });
                }
                before.id
            }
            None => {
                let e = Element::new(name, kind);
                let id = e.id;
                ops.push(crate::Op::Insert(e));
                id
            }
        }
    };
    // the roof
    let roof_kind = {
        let mut r = lay.roof.clone();
        if let Some(ElementKind::Roof(old)) =
            d.parts.roof.and_then(|p| model.get(p)).map(|e| &e.kind)
        {
            r.material = old.material;
            r.assembly = old.assembly;
            r.thickness = old.thickness;
            r.battens = old.battens.clone();
            r.layer_edges = old.layer_edges.clone();
        }
        ElementKind::Roof(r)
    };
    let roof_id = put(d.parts.roof, "Strecha vikiera", roof_kind);
    let peak = lay.roof.peak();
    let wall_of = |slot: Option<ElementId>, a: DVec2, b: DVec2, base: Option<f64>| {
        let mut w = match slot.and_then(|p| model.get(p)).map(|e| &e.kind) {
            Some(ElementKind::Wall(w)) => w.clone(),
            _ => {
                let mut w = Wall::new(d.level, a, b, wall, 1.0);
                if let Some((asm, t)) = wall_assembly(model) {
                    w.assembly = Some(asm);
                    w.thickness = t;
                }
                w
            }
        };
        w.level = d.level;
        w.start = a;
        w.end = b;
        w.bulge = 0.0;
        w.flip = false;
        w.location = Default::default();
        w.top = Default::default();
        w.attach_top = vec![roof_id];
        match base {
            // the front stands level on the main roof
            Some(z) => {
                w.base_offset = z - level_z;
                w.attach_base.clear();
            }
            // a cheek follows the main roof's slope
            None => {
                w.base_offset = lay.slope.top_at(a).min(lay.slope.top_at(b)) - level_z;
                w.attach_base = vec![d.roof];
            }
        }
        w.height = (lay.eave + peak - (w.base_offset + level_z)).max(0.1);
        ElementKind::Wall(w)
    };
    let (fa, fb) = lay.front;
    let front = wall_of(d.parts.front, fa, fb, Some(lay.front_base));
    let front_id = put(d.parts.front, "Čelo vikiera", front);
    let mut parts = DormerParts {
        front: Some(front_id),
        left: None,
        right: None,
        roof: Some(roof_id),
    };
    if let (Some((la, lb)), Some((ra, rb))) = (lay.left, lay.right) {
        let left = wall_of(d.parts.left, la, lb, None);
        parts.left = Some(put(d.parts.left, "Bočnica vikiera", left));
        let right = wall_of(d.parts.right, ra, rb, None);
        parts.right = Some(put(d.parts.right, "Bočnica vikiera", right));
    }
    // cheeks no longer wanted (a triangular dormer) go
    for old in [d.parts.left, d.parts.right].into_iter().flatten() {
        if !parts.ids().contains(&old) {
            if let Some(e) = model.get(old) {
                ops.push(crate::Op::Remove(e.clone()));
            }
        }
    }
    let mut after = e.clone();
    if let ElementKind::Dormer(x) = &mut after.kind {
        x.parts = parts;
    }
    if after != *e {
        ops.push(crate::Op::Replace {
            before: e.clone(),
            after,
        });
    }
    ops
}

/// After an edit: each dormer touched, or whose roof, level, build-up or
/// part was, made again; a dormer deleted takes its parts with it.
pub fn settle(model: &Model, tx: &Transaction) -> Transaction {
    let mut out = Transaction::new(tx.label.clone());
    let dormers: Vec<(ElementId, &Dormer)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Dormer(d) => Some((e.id, d)),
            _ => None,
        })
        .collect();
    let mut redo: Vec<ElementId> = vec![];
    let mut inserted: Vec<ElementId> = vec![];
    let push = |id: ElementId, redo: &mut Vec<ElementId>| {
        if !redo.contains(&id) {
            redo.push(id);
        }
    };
    for op in &tx.ops {
        let (e, removed) = match op {
            crate::Op::Insert(e) => (e, false),
            crate::Op::Replace { after, .. } => (after, false),
            crate::Op::Remove(e) => (e, true),
        };
        match &e.kind {
            ElementKind::Dormer(d) => {
                if removed {
                    // a detached one leaves its walls and roof
                    if d.own.is_none() && model.get(e.id).is_none() {
                        for p in d.parts.ids() {
                            if let Some(pe) = model.get(p) {
                                out.ops.push(crate::Op::Remove(pe.clone()));
                            }
                        }
                    }
                } else {
                    if matches!(op, crate::Op::Insert(_)) {
                        inserted.push(e.id);
                    }
                    push(e.id, &mut redo);
                }
            }
            ElementKind::Level(_) | ElementKind::Assembly(_) => {
                for (id, _) in &dormers {
                    push(*id, &mut redo);
                }
            }
            ElementKind::Roof(_) | ElementKind::Wall(_) => {
                for (id, d) in &dormers {
                    if d.roof == e.id || d.parts.ids().contains(&e.id) {
                        push(*id, &mut redo);
                    }
                }
            }
            _ => {}
        }
    }
    for id in redo {
        // a dormer just made (pasted) takes no part another dormer has
        let claimed: Vec<ElementId> = if inserted.contains(&id) {
            dormers
                .iter()
                .filter(|(o, _)| *o != id && !inserted.contains(o))
                .flat_map(|(_, d)| d.parts.ids())
                .collect()
        } else {
            vec![]
        };
        out.ops.extend(rebuild(model, id, &claimed));
    }
    out
}

/// A dormer's grips: the middle of its front (moves it on its slope),
/// its two front corners (its width, the other corner staying) and the
/// middle of its eave (up and down: the eave's height). Each with the
/// way it moves in plan, none for anywhere.
pub fn grips(model: &Model, d: &Dormer) -> Vec<(glam::DVec3, Option<DVec2>)> {
    if d.own.is_some() {
        return own_corners(model, d)
            .into_iter()
            .map(|p| (p, None))
            .collect();
    }
    let level_z = crate::members::elevation(model, d.level);
    let Some(s) = slope_under(model, d.roof, d.at) else {
        return vec![(d.at.extend(level_z + d.eave), None)];
    };
    let across = s.down().perp();
    let base = s.top_at(d.at);
    let eave = if d.kind.has_cheeks() {
        level_z + d.eave
    } else {
        base
    };
    let mut out = vec![
        (d.at.extend(base), None),
        ((d.at + across * d.width / 2.0).extend(base), Some(across)),
        ((d.at - across * d.width / 2.0).extend(base), Some(across)),
    ];
    if d.kind.has_cheeks() {
        out.push((d.at.extend(eave), Some(DVec2::ZERO)));
    }
    out
}

/// Grip `i` dragged by `by` (model, m), to `now` in plan: see [`grips`].
pub fn drag(
    model: &Model,
    d: &mut Dormer,
    i: usize,
    now: DVec2,
    by: glam::DVec3,
    step: f64,
) -> Result<(), String> {
    if let Some(h) = &mut d.own {
        *h.get_mut(i).ok_or("this handle doesn't fit this element")? = now;
        return Ok(());
    }
    let round = |v: f64| {
        if step > 0.0 {
            (v / step).round() * step
        } else {
            v
        }
    };
    match i {
        0 => d.at = now,
        1 | 2 => {
            let s = slope_under(model, d.roof, d.at).ok_or("the dormer is off its roof")?;
            let across = s.down().perp();
            let sign = if i == 1 { 1.0 } else { -1.0 };
            // the other corner stays
            let other = d.at - across * sign * d.width / 2.0;
            let w = round(((now - other).dot(across) * sign).max(0.6));
            d.at = other + across * sign * w / 2.0;
            d.width = w;
        }
        3 => d.eave = round(d.eave + by.z),
        _ => return Err("this handle doesn't fit this element".into()),
    }
    Ok(())
}

/// What is wrong with dormer `d` as laid out, for its properties.
pub fn check(model: &Model, d: &Dormer) -> Vec<String> {
    if d.own.is_some() {
        return vec![];
    }
    let Some((wall, template)) = part_sizes(model, d) else {
        return vec!["The dormer's roof is gone".into()];
    };
    match layout(model, d, wall, &template) {
        Err(e) => vec![e],
        Ok(lay) => {
            let mut out = vec![];
            // it stays on the slope it stands on
            if let Some(ElementKind::Roof(r)) = model.get(d.roof).map(|e| &e.kind) {
                let faces = r.faces();
                let on = faces
                    .iter()
                    .find(|f| crate::polygon::contains(&f.outline, d.at));
                if let Some(f) = on {
                    let grown = crate::walls::grown(&f.outline, 1e-3);
                    if lay
                        .roof
                        .boundary
                        .iter()
                        .any(|p| !crate::polygon::contains(&grown, *p))
                    {
                        out.push("The dormer reaches past its roof slope".into());
                    }
                } else {
                    out.push("The dormer is not on its roof".into());
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Document, Level};

    /// A gable roof 10 × 8 m, ridge along x, 40°, 300 mm thick, on a
    /// level at 3,0 m; and a dormer on its south slope.
    fn model() -> (Document, ElementId, ElementId) {
        let mut doc = Document::new();
        let level = Element::new(
            "Podkrovie",
            ElementKind::Level(Level {
                elevation: 3.0,
                height: 3.0,
            }),
        );
        let lid = level.id;
        let mut r = Roof::new(
            lid,
            vec![
                DVec2::new(0.0, 0.0),
                DVec2::new(10.0, 0.0),
                DVec2::new(10.0, 8.0),
                DVec2::new(0.0, 8.0),
            ],
            RoofShape::Gable,
        );
        r.pitch = 40.0;
        r.thickness = 0.3;
        r.overhang = 0.5;
        let roof = Element::new("Strecha", ElementKind::Roof(r));
        let rid = roof.id;
        doc.commit(Transaction::new("setup").insert(level).insert(roof))
            .unwrap();
        (doc, lid, rid)
    }

    fn dormer(level: ElementId, roof: ElementId, kind: DormerKind) -> Dormer {
        Dormer {
            level,
            roof,
            kind,
            at: DVec2::new(5.0, 1.5),
            width: 2.0,
            eave: 2.0,
            pitch: if matches!(kind, DormerKind::Shed | DormerKind::Trapezoid) {
                15.0
            } else {
                40.0
            },
            overhang: 0.3,
            rise: 0.0,
            side_pitch: 0.0,
            valley_mm: 0.0,
            junction_mm: 0.0,
            parts: Default::default(),
            own: None,
        }
    }

    #[test]
    fn a_gable_dormer_faces_down_its_slope_and_its_valleys_meet_the_main_roof() {
        let (doc, lid, rid) = model();
        let d = dormer(lid, rid, DormerKind::Gable);
        let lay = layout(
            doc.model(),
            &d,
            0.2,
            &Roof::new(lid, vec![], RoofShape::Gable),
        )
        .unwrap();
        // the south slope falls to -y
        assert!(lay.dir.distance(DVec2::new(0.0, -1.0)) < 1e-9);
        // the front stands on the main roof's top: 1,5 m in from the wall
        // plate, 40°, 0,3 thick
        let t = 0.3 / 40f64.to_radians().cos();
        let expect = 3.0 + 1.5 * 40f64.to_radians().tan() + t;
        assert!((lay.front_base - expect).abs() < 1e-6, "{}", lay.front_base);
        assert!((lay.eave - 5.0).abs() < 1e-9);
        // a pentagon: front, two cheeks, two valleys meeting on the ridge
        // line over the middle
        assert_eq!(lay.roof.boundary.len(), 5);
        assert_eq!(lay.roof.butts.len(), 2);
        let apex = lay
            .roof
            .boundary
            .iter()
            .copied()
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap();
        assert!((apex.x - 5.0).abs() < 1e-6);
        // at the apex the dormer's top meets the main roof's top
        let ridge = lay.roof.underside_at(apex)
            + lay.roof.base(doc.model())
            + lay.roof.thickness / 40f64.to_radians().cos();
        assert!((ridge - lay.slope.top_at(apex)).abs() < 1e-6);
        // the eave all round is the front's and cheeks' overhang, none at
        // the valleys
        let eaves = lay.roof.eave_outline();
        let lowest = eaves.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        assert!((lowest - 1.2).abs() < 1e-6);
        // the cheeks run back from the front corners, the right one
        // uphill, the left one down to the front
        let (ra, rb) = lay.right.unwrap();
        assert!(rb.y > ra.y);
        let (la, lb) = lay.left.unwrap();
        assert!(la.y > lb.y);
        // the hole is inside the walls
        assert!(lay
            .hole
            .iter()
            .all(|p| p.x > 4.2 - 1e-6 && p.x < 5.8 + 1e-6));
        assert!(lay.hole.iter().all(|p| p.y >= 1.7 - 1e-6));
    }

    #[test]
    fn placing_a_dormer_makes_its_walls_and_roof_and_cuts_the_main_roof() {
        let (mut doc, lid, rid) = model();
        let e = Element::new(
            "Vikier",
            ElementKind::Dormer(dormer(lid, rid, DormerKind::Gable)),
        );
        let did = e.id;
        doc.commit(Transaction::new("dormer").insert(e)).unwrap();
        let Some(ElementKind::Dormer(d)) = doc.model().get(did).map(|e| &e.kind) else {
            panic!()
        };
        assert_eq!(d.parts.ids().len(), 4);
        let walls = doc
            .model()
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Wall(_)))
            .count();
        assert_eq!(walls, 3);
        let roofs = doc
            .model()
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Roof(_)))
            .count();
        assert_eq!(roofs, 2);
        // the main roof has the dormer's hole
        let main = doc.model().get(rid).unwrap();
        assert_eq!(crate::slab::holes_of(doc.model(), main).len(), 1);
        // a cheek stands on the main roof and is held up by the dormer's
        let Some(ElementKind::Wall(w)) = d
            .parts
            .left
            .and_then(|p| doc.model().get(p))
            .map(|e| &e.kind)
        else {
            panic!()
        };
        assert_eq!(w.attach_base, vec![rid]);
        assert_eq!(w.attach_top, vec![d.parts.roof.unwrap()]);
        // the main roof's take-off leaves out the opening, tilted
        let area = |m: &Model| -> f64 {
            crate::takeoff::lines(m)
                .iter()
                .filter(|l| l.element == rid)
                .map(|l| l.quantity.area)
                .fold(0.0, f64::max)
        };
        let mut bare = doc.model().clone();
        bare.remove(did).unwrap();
        let hole = crate::dormer::roof_holes(doc.model(), rid).remove(0);
        let cut = crate::polygon::signed_area2(&hole).abs() / 2.0 / 40f64.to_radians().cos();
        assert!((area(&bare) - area(doc.model()) - cut).abs() < 1e-6);
        // made wider, the parts follow; the same parts
        let parts = d.parts;
        doc.edit(did, "wider", |e| {
            if let ElementKind::Dormer(d) = &mut e.kind {
                d.width = 3.0;
            }
        })
        .unwrap();
        let Some(ElementKind::Dormer(d)) = doc.model().get(did).map(|e| &e.kind) else {
            panic!()
        };
        assert_eq!(d.parts, parts);
        let Some(ElementKind::Wall(f)) = d
            .parts
            .front
            .and_then(|p| doc.model().get(p))
            .map(|e| &e.kind)
        else {
            panic!()
        };
        assert!((f.start.distance(f.end) - 2.8).abs() < 1e-6);
        // turned triangular, the cheeks go
        doc.edit(did, "triangle", |e| {
            if let ElementKind::Dormer(d) = &mut e.kind {
                d.kind = DormerKind::Triangle;
            }
        })
        .unwrap();
        let walls = doc
            .model()
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Wall(_)))
            .count();
        assert_eq!(walls, 1);
        // deleted, it takes its parts along
        let e = doc.model().get(did).unwrap().clone();
        doc.commit(Transaction::new("delete").remove_cascade(doc.model(), e.id))
            .unwrap();
        assert_eq!(
            doc.model()
                .iter()
                .filter(|e| matches!(e.kind, ElementKind::Wall(_) | ElementKind::Roof(_)))
                .count(),
            1
        );
    }

    #[test]
    fn a_shed_dormers_back_edge_is_level_and_it_must_be_flatter_than_the_roof() {
        let (doc, lid, rid) = model();
        let d = dormer(lid, rid, DormerKind::Shed);
        let t = Roof::new(lid, vec![], RoofShape::Gable);
        let mut t = t;
        t.thickness = 0.3;
        let lay = layout(doc.model(), &d, 0.2, &t).unwrap();
        assert_eq!(lay.roof.boundary.len(), 4);
        let backs: Vec<DVec2> = lay
            .roof
            .boundary
            .iter()
            .copied()
            .filter(|p| p.y > 1.6)
            .collect();
        assert_eq!(backs.len(), 2);
        assert!((backs[0].y - backs[1].y).abs() < 1e-6);
        let mut steep = d.clone();
        steep.pitch = 45.0;
        assert!(layout(doc.model(), &steep, 0.2, &t).is_err());
    }

    /// What goes into the table of sheet-metal items: the front and the
    /// cheeks flashed onto the roof, the valleys, a shed's level junction.
    #[test]
    fn a_dormers_flashings_are_measured_on_the_main_roof() {
        let (mut doc, lid, rid) = model();
        let id = Element::new(
            "Vikier",
            ElementKind::Dormer(dormer(lid, rid, DormerKind::Gable)),
        );
        let did = id.id;
        doc.commit(Transaction::new("d").insert(id)).unwrap();
        let ElementKind::Dormer(d) = &doc.model().get(did).unwrap().kind else {
            panic!()
        };
        let f = flashing(doc.model(), d).unwrap();
        let ElementKind::Wall(w) = &doc.model().get(d.parts.left.unwrap()).unwrap().kind else {
            panic!()
        };
        // the cheeks along the 40° fall, their plan length / cos 40°
        let cheek = w.start.distance(w.end) / 40f64.to_radians().cos();
        assert!((f.abutment - (2.0 + 2.0 * cheek)).abs() < 1e-6, "{f:?}");
        assert!(f.valley > 0.5 && f.junction == 0.0, "{f:?}");
        let rows = crate::flashing::rows(doc.model());
        let abut = rows
            .iter()
            .find(|r| r.kind == crate::flashing::RowKind::DormerAbutment)
            .unwrap();
        assert_eq!(abut.developed_mm, 340.0);
        assert!(rows
            .iter()
            .any(|r| r.kind == crate::flashing::RowKind::DormerValley));
        // a shed dormer's back edge lies level along the main roof
        let mut s = dormer(lid, rid, DormerKind::Shed);
        s.parts = Default::default();
        let e = Element::new("Pult", ElementKind::Dormer(s));
        let sid = e.id;
        doc.commit(Transaction::new("s").insert(e)).unwrap();
        let ElementKind::Dormer(s) = &doc.model().get(sid).unwrap().kind else {
            panic!()
        };
        let f = flashing(doc.model(), s).unwrap();
        assert!(f.junction > 1.9 && f.valley == 0.0, "{f:?}");
        // a valley's developed width typed: the row and the take-off's
        // sheet follow it
        let mut e = doc.model().get(did).unwrap().clone();
        if let ElementKind::Dormer(d) = &mut e.kind {
            d.valley_mm = 500.0;
        }
        let before = doc.model().get(did).unwrap().clone();
        doc.commit(Transaction::new("rs").replace(before, e))
            .unwrap();
        let rows = crate::flashing::rows(doc.model());
        let valley = rows
            .iter()
            .find(|r| r.kind == crate::flashing::RowKind::DormerValley)
            .unwrap();
        assert_eq!(valley.developed_mm, 500.0);
        assert!(valley.note.is_empty());
        let line = crate::takeoff::lines(doc.model())
            .into_iter()
            .find(|l| {
                l.category == "Sheet-metal items"
                    && l.label.as_deref().is_some_and(|t| t.contains("Úžľabie"))
            })
            .unwrap();
        assert!((line.quantity.area - 0.5 * valley.length).abs() < 1e-9);
    }

    /// PREFA's oblúkový, volské oko, napoleonský and trapézový vikier.
    #[test]
    fn arched_eyebrow_napoleon_and_trapezoid_dormers_lay_out() {
        let (doc, lid, rid) = model();
        let mut t = Roof::new(lid, vec![], RoofShape::Gable);
        t.thickness = 0.3;
        let at = DVec2::new(5.0, 1.5);
        let front = |lay: &Layout, x: f64| lay.roof.underside_at(DVec2::new(5.0 + x, at.y));
        for (kind, rise) in [
            (DormerKind::Arched, 1.0),
            (DormerKind::Eyebrow, 0.4),
            (DormerKind::Napoleon, 0.25),
        ] {
            let d = dormer(lid, rid, kind);
            assert!((d.rise() - rise).abs() < 1e-9);
            let lay = layout(doc.model(), &d, 0.2, &t).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            assert_eq!(lay.left.is_some(), kind == DormerKind::Arched);
            // a circular arch over the front: springing at its corners,
            // the crown `rise` over them
            let crown = front(&lay, 0.0) - front(&lay, -1.0);
            assert!((crown - rise).abs() < 1e-6, "{kind:?} {crown}");
            assert!(lay.roof.faces().len() >= 8, "{kind:?}");
            assert!(lay.hole.len() >= 3);
        }
        // a trapezoid: a level front at the eave, sides from the main roof
        let d = dormer(lid, rid, DormerKind::Trapezoid);
        let lay = layout(doc.model(), &d, 0.2, &t).unwrap();
        assert!(lay.left.is_none());
        let base = lay.roof.underside_at(DVec2::new(4.0, at.y));
        assert!((front(&lay, 0.0) - base - (5.0 - lay.front_base)).abs() < 1e-6);
        let side = 60f64.to_radians().tan();
        assert!((front(&lay, -0.9) - base - 0.1 * side).abs() < 1e-6);
        assert_eq!(lay.roof.faces().len(), 3, "{:?}", lay.roof.faces());
    }

    #[test]
    fn a_hipped_and_a_triangular_dormer_lay_out() {
        let (doc, lid, rid) = model();
        let mut t = Roof::new(lid, vec![], RoofShape::Gable);
        t.thickness = 0.3;
        let hip = layout(doc.model(), &dormer(lid, rid, DormerKind::Hip), 0.2, &t).unwrap();
        // three slopes: the front's and the cheeks'
        assert_eq!(hip.roof.faces().len(), 3);
        let tri = layout(
            doc.model(),
            &dormer(lid, rid, DormerKind::Triangle),
            0.2,
            &t,
        )
        .unwrap();
        assert!(tri.left.is_none() && tri.right.is_none());
        // its eaves lie on the main roof at the front
        assert!((tri.eave - tri.front_base).abs() < 1e-9);
        // no overhang where it runs into the main roof: only the front's
        let eaves = tri.roof.eave_outline();
        let widest = eaves.iter().map(|p| (p.x - 5.0).abs()).fold(0.0, f64::max);
        assert!(widest < 1.0 + 0.3 + 1e-6, "{widest}");
    }

    /// Detached (George 2026-12-21): the same drawing, flashings and
    /// opening, then cheeks of their own, not alike; it can follow again.
    #[test]
    fn a_detached_dormer_keeps_what_is_drawn_and_takes_uneven_cheeks() {
        for kind in DormerKind::ALL {
            let (mut doc, lid, rid) = model();
            let e = Element::new("Vikier", ElementKind::Dormer(dormer(lid, rid, kind)));
            let did = e.id;
            doc.commit(Transaction::new("dormer").insert(e)).unwrap();
            let get = |doc: &Document| match &doc.model().get(did).unwrap().kind {
                ElementKind::Dormer(d) => d.clone(),
                _ => unreachable!(),
            };
            let parts = |doc: &Document| -> Vec<Element> {
                let ids = get(doc).parts.ids();
                ids.iter()
                    .filter_map(|p| doc.model().get(*p).cloned())
                    .collect()
            };
            let (was, made) = (get(&doc), parts(&doc));
            let hole = roof_holes(doc.model(), rid);
            let f = flashing(doc.model(), &was).unwrap();
            let tx = crate::detach::detach(doc.model(), &[did]).unwrap();
            doc.commit(tx).unwrap();
            assert_eq!(parts(&doc), made);
            assert_eq!(roof_holes(doc.model(), rid), hole);
            let g = flashing(doc.model(), &get(&doc)).unwrap();
            for (a, b) in [
                (f.abutment, g.abutment),
                (f.valley, g.valley),
                (f.junction, g.junction),
            ] {
                assert!((a - b).abs() < 1e-6, "{kind:?}: {a} {b}");
            }
            // the main roof moves on its own; nothing is made again
            doc.edit(rid, "steeper", |e| {
                if let ElementKind::Roof(r) = &mut e.kind {
                    r.pitch = 42.0;
                }
            })
            .unwrap();
            assert_eq!(parts(&doc), made);
            assert_eq!(roof_holes(doc.model(), rid), hole);
            if let Some(left) = was.parts.left {
                doc.edit(left, "own cheek", |e| {
                    if let ElementKind::Wall(w) = &mut e.kind {
                        w.start.x -= 0.4;
                        w.end.x -= 0.7;
                    }
                })
                .unwrap();
                let now = parts(&doc);
                assert_ne!(now[1], made[1]);
                assert_eq!(now[2], made[2]);
                // a corner of the opening goes after it
                doc.edit(did, "opening", |e| {
                    if let ElementKind::Dormer(d) = &mut e.kind {
                        d.own.as_mut().unwrap()[0].x -= 0.4;
                    }
                })
                .unwrap();
                assert_ne!(roof_holes(doc.model(), rid), hole);
            }
            let tx = crate::detach::rejoin(doc.model(), &[did]).unwrap();
            doc.commit(tx).unwrap();
            assert_eq!(get(&doc), was);
            doc.edit(rid, "as before", |e| {
                if let ElementKind::Roof(r) = &mut e.kind {
                    r.pitch = 40.0;
                }
            })
            .unwrap();
            assert_eq!(parts(&doc), made);
            // detached again, the walls and the roof outlive it
            let tx = crate::detach::detach(doc.model(), &[did]).unwrap();
            doc.commit(tx).unwrap();
            let tx = Transaction::new("delete").remove_cascade(doc.model(), did);
            doc.commit(tx).unwrap();
            for p in &made {
                assert!(doc.model().get(p.id).is_some());
            }
            assert!(roof_holes(doc.model(), rid).is_empty());
        }
    }
}
