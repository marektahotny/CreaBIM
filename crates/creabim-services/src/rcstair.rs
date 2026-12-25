//! Concrete stairs in the statics (George 2026-12-25, after the office's
//! sample "SCHODISKO R1", vystuz-vzory/schodisko-R1-vzor.png): what they
//! weigh and where it goes, the check of their waist slab and landing,
//! their bars.
//!
//! Each flight is a slab spanning one way along its climb, simply
//! supported: the first flight from its foot to the wall behind the
//! landing, the second from that wall to the edge of the floor it climbs
//! to; a straight stair from its foot to that edge. The span is the
//! horizontal one with the loads per m² of plan (the moment of a sloping
//! slab under upright loads); leff = ln + a1 + a2, ai = min(h/2; t/2)
//! (5.3.2.2(1)).
//!
//! By STN EN 1992-1-1 + SK NA: bending 3.1.7, As,min and As,max 9.2.1.1,
//! shear without reinforcement 6.2.2 (a slab without stirrups that needs
//! them fails), the slenderness 7.4.2 over the slab's own length, cracks
//! 7.3.2 and 7.3.3, the bars' spacing 9.3.1.1(3), distribution bars
//! 9.3.1.1(2), partial fixity on top 9.3.1.2(2): 25 % of the span's
//! moment over 0,2 of the span, the anchorage at the supports 8.4.4.
//!
//! The bars are laid as the sample's: where the underside turns inward
//! (a flight running up into a landing or a floor) no bar follows the
//! bend; the flight's bottom bars go straight on to the landing's top,
//! the landing's bottom bars straight on to the flight's top.

use crate::rcbars::{ElementBars, RebarNorm};
use crate::rclintel::{self, area, bending, crack_items, slender_item, Norm, BARS, T_NDP};
use crate::statics::{self, seg_dist, value, Load, Settings, Support, TakeDown};
use creabim_core::fireparams::ParamTable;
use creabim_core::members::{Stair, StairShape};
use creabim_core::rebar::{self, Bar, BarAt, Role, Shape};
use creabim_core::{polygon, ElementId, ElementKind, Model};
use glam::DVec2;

/// How far the landing goes into its wall in the office's sample, m.
pub const BEARING: f64 = 0.15;
/// The sample's starter bar in the slab under the foot: its upright and
/// lying legs, and how deep it goes into that slab, mm.
const STARTER: (f64, f64, f64) = (400.0, 150.0, 150.0);
/// The sample's spacing of the distribution bars, mm: a flight's, a
/// landing's.
const DIST_S: (f64, f64) = (250.0, 150.0);
/// 9.3.1.2(2): the share of the span's moment the top bars take at a
/// partly fixed edge, and how far they reach as a part of the span.
const EDGE_M: f64 = 0.25;
const EDGE_L: f64 = 0.2;

/// Which flight of its stair a strip is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// A straight stair's only flight.
    Straight,
    /// From the foot up to the landing (nástupné rameno).
    Lower,
    /// From the landing up to the floor (výstupné rameno).
    Upper,
}

impl Part {
    /// The sample's words under the title.
    pub fn words(self) -> &'static str {
        match self {
            Part::Straight => "PRIAME RAMENO",
            Part::Lower => "NÁSTUPNÉ RAMENO",
            Part::Upper => "VÝSTUPNÉ RAMENO",
        }
    }
}

/// What one end of a strip lies on.
#[derive(Clone, Debug, PartialEq)]
pub enum Rest {
    /// The slab on the ground or the ground itself.
    Ground,
    /// A bearing wall or beam: which, how far its near face is from the
    /// flight's end of the strip's part (m), how thick it is.
    On { id: ElementId, thick: f64 },
    /// A floor slab with no wall or beam under its edge there; the wall
    /// or beam nearest under that slab, where there is one.
    Slab { near: Option<ElementId> },
    /// Nothing found.
    None,
}

impl Rest {
    /// The wall or beam the load goes to.
    pub fn takes(&self) -> Option<ElementId> {
        match self {
            Rest::On { id, .. } => Some(*id),
            Rest::Slab { near } => *near,
            _ => None,
        }
    }
}

/// One flight with the landing and floor it joins, along its climb.
/// Lengths in m, from its first riser and from the level it starts at.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    pub flight: usize,
    pub part: Part,
    pub risers: u32,
    pub riser: f64,
    pub tread: f64,
    pub width: f64,
    pub waist: f64,
    /// The landing's thickness.
    pub th: f64,
    /// How far from the flight the wall behind the landing is.
    pub depth: f64,
    /// The landing across the flights.
    pub breadth: f64,
    /// The landing is an L's: both flights span over it.
    pub square: bool,
    /// How far the landing goes into its wall.
    pub bearing: f64,
    /// The level it starts at above ±0,000 (the concrete).
    pub z: f64,
    /// The floor at the top: its thickness and its top over the flight's
    /// start.
    pub floor: Option<(f64, f64)>,
    /// What its lower and its upper end lie on.
    pub rests: [Rest; 2],
    /// The upper support's near face from the first riser, for a strip
    /// climbing to a floor.
    pub face: f64,
}

impl Strip {
    pub fn run(&self) -> f64 {
        self.risers.saturating_sub(1) as f64 * self.tread
    }
    pub fn slope(&self) -> f64 {
        self.riser / self.tread
    }
    pub fn angle(&self) -> f64 {
        self.slope().atan()
    }
    /// The waist measured upright.
    pub fn upright(&self) -> f64 {
        self.waist / self.angle().cos()
    }
    pub fn rise(&self) -> f64 {
        self.risers as f64 * self.riser
    }
    /// The slab at the top end: its underside and top over the start.
    pub fn top_slab(&self) -> (f64, f64) {
        match (self.part, self.floor) {
            (Part::Lower, _) => (self.rise() - self.th, self.rise()),
            (_, Some((t, z))) => (z - t, z),
            (_, None) => (self.rise() - self.waist.max(self.riser), self.rise()),
        }
    }
    /// The supports' near faces, m from the first riser.
    pub fn faces(&self) -> (f64, f64) {
        let a = match self.part {
            Part::Upper => -self.depth,
            // it stands on its foot, as long as the waist cut level
            _ => (self.upright() / self.slope()).min(self.run() / 2.0),
        };
        let b = match self.part {
            Part::Lower => self.run() + self.depth,
            _ => self.face,
        };
        (a, b)
    }
    /// The length each end lies on its support, m.
    fn lies(&self) -> (f64, f64) {
        let foot = self.upright() / self.slope();
        let thick = |r: &Rest| match r {
            Rest::On { thick, .. } => *thick,
            _ => self.waist,
        };
        match self.part {
            Part::Upper => (self.bearing, thick(&self.rests[1])),
            Part::Lower => (foot, self.bearing),
            Part::Straight => (foot, thick(&self.rests[1])),
        }
    }
    /// The effective span from and to, m.
    pub fn span(&self) -> (f64, f64) {
        let (a, b) = self.faces();
        let (ta, tb) = self.lies();
        let (ha, hb) = match self.part {
            Part::Upper => (self.th, self.waist),
            Part::Lower => (self.waist, self.th),
            Part::Straight => (self.waist, self.waist),
        };
        (a - (ha / 2.0).min(ta / 2.0), b + (hb / 2.0).min(tb / 2.0))
    }
    /// Is `x` in the landing?
    fn landing_at(&self, x: f64) -> bool {
        match self.part {
            Part::Upper => x < 0.0,
            Part::Lower => x > self.run(),
            Part::Straight => false,
        }
    }
}

/// The strips of a stair, or why it is not laid out in straight flights.
fn strips_among(
    model: &Model,
    s: &Stair,
    walls: &[Support],
    slabs: &[SlabAt],
) -> Result<Vec<Strip>, String> {
    if s.ramp.is_some() {
        return Err("rampa".into());
    }
    if s.by_steps() {
        return Err(
            "kosé stupne, točité alebo ručne kreslené schodisko: posúdenie a výstuž zatiaľ len pre priame ramená s podestou".into(),
        );
    }
    let rise = s.rise(model);
    let lay = s.layout(rise);
    if lay.flights.iter().any(|f| f.risers < 2) || s.tread < 0.05 {
        return Err("rameno má menej ako 2 stupne".into());
    }
    let base = s.base(model) - s.tread_t();
    let two = lay.flights.len() == 2;
    let th = s.waist.max(lay.riser);
    let u = s.form() == StairShape::U;
    let mut out = vec![];
    for (i, f) in lay.flights.iter().enumerate() {
        let part = match (two, i) {
            (false, _) => Part::Straight,
            (true, 0) => Part::Lower,
            _ => Part::Upper,
        };
        let z = base + f.z0;
        let run = f.run(s.tread);
        let end = f.start + f.dir * run;
        let mut st = Strip {
            flight: i,
            part,
            risers: f.risers,
            riser: lay.riser,
            tread: s.tread,
            width: s.width,
            waist: s.waist,
            th,
            depth: s.width,
            breadth: if u {
                2.0 * s.width + s.well.max(0.0)
            } else {
                s.width
            },
            square: two && !u,
            bearing: 0.0,
            z,
            floor: None,
            rests: [Rest::Ground, Rest::None],
            face: run,
        };
        // the wall behind the landing
        if two {
            let (from, out_dir) = if i == 0 {
                (end, f.dir)
            } else {
                (f.start, -f.dir)
            };
            let under = z + if i == 0 { st.rise() } else { 0.0 } - th;
            let found = behind(walls, from, out_dir, s.width, |w| {
                w.top >= under - 0.05 && w.base < under - 0.3
            })
            .into_iter()
            .filter(|(_, face)| (*face - s.width) > -0.3 && (*face - s.width) < 0.15)
            .min_by(|a, b| (a.1 - s.width).abs().total_cmp(&(b.1 - s.width).abs()));
            let k = if i == 0 { 1 } else { 0 };
            st.rests[k] = Rest::None;
            if let Some((w, face)) = found {
                st.depth = face;
                st.bearing = s.bearing.unwrap_or(BEARING).clamp(0.0, w.thick);
                st.rests[k] = Rest::On {
                    id: w.id,
                    thick: w.thick,
                };
            }
        }
        // the foot: on the ground or on a floor slab
        if part != Part::Upper {
            st.rests[0] = match slab_at(slabs, f.start + f.dir * 0.1, base + s.tread_t()) {
                Some(sl) if !sl.ground => Rest::Slab {
                    near: nearest(walls, sl, f.start),
                },
                _ => Rest::Ground,
            };
        }
        // the floor at the top
        if part != Part::Lower {
            let top = z + st.rise();
            // the floor's edge may lie a little past the last riser
            let sl = [0.1, 0.3]
                .iter()
                .find_map(|d| slab_at(slabs, end + f.dir * *d, top + s.tread_t()));
            if let Some(sl) = sl {
                st.floor = Some((sl.thick, sl.top - z));
                let bottom = sl.top - sl.thick;
                let hit = behind(walls, end, f.dir, s.width, |w| {
                    w.top <= sl.top + 0.01 && w.top >= bottom - 0.6 && w.base < bottom - 0.1
                })
                .into_iter()
                .filter(|(w, face)| *face > -0.6 - w.thick && *face < 0.6)
                .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
                st.rests[1] = match hit {
                    Some((w, face)) => {
                        st.face = run + face;
                        Rest::On {
                            id: w.id,
                            thick: w.thick,
                        }
                    }
                    None => Rest::Slab {
                        near: nearest(walls, sl, end),
                    },
                };
            }
        }
        out.push(st);
    }
    Ok(out)
}

/// The supports across the way from `p` going `dir`, a strip `width`
/// wide: each with how far its near face is.
fn behind(
    walls: &[Support],
    p: DVec2,
    dir: DVec2,
    width: f64,
    ok: impl Fn(&Support) -> bool,
) -> Vec<(&Support, f64)> {
    let across = dir.perp();
    walls
        .iter()
        .filter(|w| !w.joist && ok(w))
        .filter_map(|w| {
            let d = (w.b - w.a).normalize_or_zero();
            if d.dot(dir).abs() > 0.1 {
                return None;
            }
            let (a, b) = ((w.a - p).dot(across), (w.b - p).dot(across));
            let over = a.max(b).min(width / 2.0) - a.min(b).max(-width / 2.0);
            if over < width * 0.5 {
                return None;
            }
            let axis = ((w.a + w.b) / 2.0 - p).dot(dir);
            Some((w, axis - w.thick / 2.0))
        })
        .collect()
}

/// A floor slab as the stairs meet it.
struct SlabAt {
    outline: Vec<DVec2>,
    holes: Vec<Vec<DVec2>>,
    top: f64,
    thick: f64,
    ground: bool,
}

fn slabs_of(model: &Model) -> Vec<SlabAt> {
    use creabim_core::SlabKind as K;
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Slab(sl) = &e.kind else {
                return None;
            };
            if creabim_core::baseplate::is_base_plate(model, sl) || sl.outline().len() < 3 {
                return None;
            }
            let ground = matches!(sl.kind, Some(K::Foundation | K::Base))
                || matches!(
                    creabim_core::slab::kind_of(model, sl),
                    K::Foundation | K::Base
                );
            let elevation = model.level(sl.level).map_or(0.0, |l| l.elevation);
            Some(SlabAt {
                outline: sl.outline(),
                holes: creabim_core::slab::holes_of(model, e),
                top: sl.top(elevation),
                thick: sl.thickness,
                ground,
            })
        })
        .collect()
}

/// The slab under or at `p` whose top is at height `z` or up to 0,35 m
/// under it (the floor's build-up lies between).
fn slab_at(slabs: &[SlabAt], p: DVec2, z: f64) -> Option<&SlabAt> {
    slabs
        .iter()
        .filter(|s| s.top <= z + 0.06 && s.top >= z - 0.35)
        .filter(|s| {
            polygon::contains(&s.outline, p) && !s.holes.iter().any(|h| polygon::contains(h, p))
        })
        .max_by(|a, b| a.top.total_cmp(&b.top))
}

/// The wall or beam under the slab nearest to `p`.
fn nearest(walls: &[Support], sl: &SlabAt, p: DVec2) -> Option<ElementId> {
    let bottom = sl.top - sl.thick;
    let grown = creabim_core::walls::grown(&sl.outline, 0.5);
    walls
        .iter()
        .filter(|w| {
            w.top <= sl.top + 0.01
                && w.top >= bottom - 0.6
                && (w.base < bottom - 0.3 || w.joist)
                && (polygon::contains(&grown, w.a)
                    || polygon::contains(&grown, w.b)
                    || polygon::contains(&grown, (w.a + w.b) / 2.0))
        })
        .min_by(|a, b| seg_dist(p, a.a, a.b).total_cmp(&seg_dist(p, b.a, b.b)))
        .map(|w| w.id)
}

/// The stair's strips in the model.
pub fn strips(model: &Model, s: &Stair) -> Result<Vec<Strip>, String> {
    let (walls, beams) = statics::supports(model);
    let all: Vec<Support> = walls.into_iter().chain(beams).collect();
    strips_among(model, s, &all, &slabs_of(model))
}

// ----------------------------------------------------------------- loads

/// What a stair carries per m² of plan: its flights, its landing.
#[derive(Clone, Debug, PartialEq)]
pub struct Loads {
    pub flight: Load,
    pub landing: Load,
    /// What they are made of, for the check's list.
    pub text: Vec<(String, String)>,
}

/// One stair in the take-down.
#[derive(Clone, Debug, PartialEq)]
pub struct StairRow {
    pub id: ElementId,
    pub loads: Loads,
    /// Each strip's characteristic reactions, kN: lower end, upper end.
    pub reactions: Vec<[Load; 2]>,
    pub strips: Result<Vec<Strip>, String>,
}

/// The category of the stairs' imposed load: stairs of dwellings have
/// their own (STN EN 1991-1-1/NA tab. 6.2), elsewhere the use's own.
fn stair_use(s: &Settings) -> String {
    if s.default_use.starts_with('A') {
        "A_stairs".into()
    } else {
        s.default_use.clone()
    }
}

fn loads_of(
    model: &Model,
    s: &Stair,
    tables: &[ParamTable],
    st: &Settings,
) -> (Loads, Vec<String>) {
    let mut miss = vec![];
    let density = |m: Option<ElementId>| -> Option<f64> {
        match &model.get(m?)?.kind {
            ElementKind::Material(x) => x.density.map(|d| d * statics::GRAVITY / 1000.0),
            _ => None,
        }
    };
    let mut unit = |m: Option<ElementId>, what: &str| -> f64 {
        density(m).unwrap_or_else(|| {
            miss.push(format!("objemová hmotnosť materiálu ({what})"));
            0.0
        })
    };
    let rise = s.rise(model);
    let lay = s.layout(rise);
    let slope = lay.riser / s.tread.max(0.05);
    let k = (1.0 + slope * slope).sqrt();
    let th = s.waist.max(lay.riser);
    let mut text = vec![];
    // reinforced concrete (EN 1991-1-1 tab. A.1: +1 kN/m³), else the
    // material's own
    let rc = value(tables, rclintel::T_UNIT, "concrete_normal", "gamma_max").map(|v| v + 1.0);
    let cast = |unit: &mut dyn FnMut(Option<ElementId>, &str) -> f64| match rc {
        Some(v) => v,
        None => unit(s.material, "betón schodiska"),
    };
    let stringer = s.stringer.as_ref().filter(|_| !s.carrier.is_concrete());
    let (mut g, g_landing) = if let Some(sr) = stringer {
        // the stringers along the flight, spread over its width
        let sect = sr.section(1.0);
        let a = polygon::signed_area2(&sect).abs() / 2.0;
        let n = s.stringer_offsets().len() as f64;
        let w = unit(s.material, "schodnice");
        let g = n * a * w * k / s.width.max(0.1);
        text.push(("Schodnice".into(), format!("{} kN/m²", f2(g))));
        // its landing's slab, of the stringers' material
        let slab = if creabim_core::structural::is_rc_material(model, s.material) {
            cast(&mut unit)
        } else {
            w
        };
        (g, slab * th)
    } else {
        let c = cast(&mut unit);
        let (slab, steps) = (c * s.waist * k, c * lay.riser / 2.0);
        text.push((
            "Doska ramena".into(),
            format!(
                "{} · {:.0} mm / cos α = {} kN/m²",
                f2(c),
                s.waist * 1000.0,
                f2(slab)
            ),
        ));
        text.push((
            "Stupne".into(),
            format!(
                "{} · {:.0} mm / 2 = {} kN/m²",
                f2(c),
                lay.riser * 1000.0,
                f2(steps)
            ),
        ));
        (slab + steps, c * th)
    };
    let mut finish = 0.0;
    if let Some(f) = s.tread_finish.filter(|f| f.thickness > 0.0) {
        let w = unit(f.material, "stupnice") * f.thickness;
        finish = w;
        g += w;
        text.push(("Stupnice".into(), format!("{} kN/m²", f2(w))));
    }
    if s.riser_t() > 0.0 {
        let w = unit(s.riser_finish.and_then(|f| f.material), "podstupnice") * s.riser_t() * slope;
        g += w;
        text.push(("Podstupnice".into(), format!("{} kN/m²", f2(w))));
    }
    let u = stair_use(st);
    let q = value(tables, statics::T_IMPOSED, &u, "qk");
    text.push((
        "Úžitkové".into(),
        match q {
            Some(q) => format!("{u}: qk = {} kN/m² (STN EN 1991-1-1/NA)", f2(q)),
            None => format!("{u}: qk doplní sa z normy"),
        },
    ));
    let load = |g: f64| Load { g, q, s: Some(0.0) };
    (
        Loads {
            flight: load(g),
            landing: load(g_landing + finish),
            text,
        },
        miss,
    )
}

/// The load per m of span at `x`, a strip `width` m wide; `share`: how
/// many times its own width of the landing it carries.
fn at(strip: &Strip, l: &Loads, share: f64, x: f64) -> Load {
    let w = strip.width;
    if strip.landing_at(x) {
        l.landing.scaled(w * share)
    } else {
        l.flight.scaled(w)
    }
}

/// How many times a strip's width of the landing it carries: a U's half
/// of it with the part across the well; an L's all of it, for either
/// flight (`design`), or half, so that both together carry it once.
fn landing_share(st: &Strip, design: bool) -> f64 {
    match (st.part, st.square) {
        (Part::Straight, _) => 1.0,
        (_, true) if design => 1.0,
        (_, true) => 0.5,
        _ => st.breadth / 2.0 / st.width,
    }
}

/// The span's pieces of constant load: from, to, load per m.
fn pieces(st: &Strip, l: &Loads, share: f64) -> Vec<(f64, f64, Load)> {
    let (a, b) = st.span();
    let cut = match st.part {
        Part::Lower => st.run(),
        Part::Upper => 0.0,
        Part::Straight => b,
    }
    .clamp(a, b);
    [(a, cut), (cut, b)]
        .into_iter()
        .filter(|(x, y)| y - x > 1e-9)
        .map(|(x, y)| (x, y, at(st, l, share, (x + y) / 2.0)))
        .collect()
}

/// The reactions at both ends of the span, kN.
fn reactions(st: &Strip, ps: &[(f64, f64, Load)]) -> [Load; 2] {
    let (a, b) = st.span();
    let l = (b - a).max(1e-6);
    let mut r = [Load::ZERO; 2];
    for (x, y, w) in ps {
        let f = w.scaled(y - x);
        let mid = (x + y) / 2.0;
        r[0] = r[0].plus(f.scaled((b - mid) / l));
        r[1] = r[1].plus(f.scaled((mid - a) / l));
    }
    r
}

/// The moment at `x`, kNm.
fn moment(st: &Strip, ps: &[(f64, f64, Load)], x: f64) -> Load {
    let a = st.span().0;
    let mut m = reactions(st, ps)[0].scaled(x - a);
    for (p, q, w) in ps {
        let to = q.min(x);
        if to > *p {
            m = m.plus(w.scaled(-(to - p) * (x - (p + to) / 2.0)));
        }
    }
    m
}

/// Every stair's loads and reactions, and what of them goes to which
/// wall or beam, kN; with what there is to say of them.
pub(crate) fn take_down(
    model: &Model,
    supports: &[Support],
    tables: &[ParamTable],
    st: &Settings,
) -> (Vec<StairRow>, Vec<(ElementId, Load)>, Vec<String>) {
    let mut rows = vec![];
    let mut to = vec![];
    let mut warn = vec![];
    let slabs = slabs_of(model);
    let marks = creabim_core::structural::stair_positions(model);
    for e in model.iter() {
        let ElementKind::Stair(s) = &e.kind else {
            continue;
        };
        let name = marks
            .iter()
            .find(|m| m.0 == e.id)
            .map_or(e.name.clone(), |m| format!("Schodisko {}", m.1));
        if s.ramp.is_some() {
            warn.push(format!(
                "{}: rampa sa v zaťažení stien a základov nepočíta.",
                e.name
            ));
            continue;
        }
        let (loads, miss) = loads_of(model, s, tables, st);
        for m in miss {
            warn.push(format!("{name}: chýba {m}, jej tiaž sa nepočíta."));
        }
        let found = strips_among(model, s, supports, &slabs);
        let mut all = vec![];
        match &found {
            Ok(strips) => {
                for x in strips {
                    let r = reactions(x, &pieces(x, &loads, landing_share(x, false)));
                    all.push(r);
                    for (rest, l) in x.rests.iter().zip(r) {
                        match rest.takes() {
                            Some(id) => to.push((id, l)),
                            None if *rest == Rest::Ground => {}
                            None => warn.push(format!(
                                "{name}, {}: koniec nemá podperu (nosnú stenu, prievlak alebo strop), {} kN stáleho zaťaženia sa ďalej neprenáša.",
                                x.part.words().to_lowercase(),
                                f2(l.g)
                            )),
                        }
                    }
                }
            }
            Err(_) => {
                // laid out step by step: its whole load, half to its foot
                // and half to the floor it climbs to
                let rise = s.rise(model);
                let plan = s.step_plan(rise);
                let area: f64 = plan
                    .treads
                    .iter()
                    .map(|t| polygon::signed_area2(t).abs() / 2.0)
                    .sum();
                let half = loads.flight.scaled(area / 2.0);
                all.push([half, half]);
                let base = s.base(model);
                let ends = [
                    (plan.walk.first().copied(), base),
                    (plan.walk.last().copied(), base + rise),
                ];
                for (i, (p, z)) in ends.into_iter().enumerate() {
                    let Some(p) = p else { continue };
                    let sl = slabs
                        .iter()
                        .filter(|s| s.top <= z + 0.06 && s.top >= z - 0.35)
                        .filter(|s| {
                            polygon::contains(&creabim_core::walls::grown(&s.outline, 0.5), p)
                        })
                        .max_by(|a, b| a.top.total_cmp(&b.top));
                    match sl.map(|s| (s.ground, nearest(supports, s, p))) {
                        Some((false, Some(id))) => to.push((id, half)),
                        Some((true, _)) => {}
                        None if i == 0 => {}
                        _ => warn.push(format!(
                            "{name}: horný koniec nemá podperu, {} kN stáleho zaťaženia sa ďalej neprenáša.",
                            f2(half.g)
                        )),
                    }
                }
                warn.push(format!(
                    "{name}: zaťaženie je rozdelené napoly medzi pätu a strop (kosé stupne, točité alebo ručne kreslené schodisko); steny pozdĺž neho posúďte osobitne."
                ));
            }
        }
        rows.push(StairRow {
            id: e.id,
            loads,
            reactions: all,
            strips: found,
        });
    }
    (rows, to, warn)
}

// ----------------------------------------------------------------- check

/// One strip checked, its bars' φ and spacing.
#[derive(Clone, Debug, PartialEq)]
pub struct StripCheck {
    pub strip: Strip,
    pub leff: f64,
    pub m_ed: f64,
    pub v_ed: f64,
    /// Where the flight's and the landing's largest moment are, m.
    pub x_flight: f64,
    pub x_landing: Option<f64>,
    /// The steel needed, mm² in the whole width: under in the flight and
    /// in the landing, on top.
    pub need: (f64, f64, f64),
    /// The distribution bars needed, mm²/m.
    pub need_dist: f64,
    /// The bars along: how many, their spacing.
    pub count: usize,
    pub spacing: f64,
    /// φ of the main, the landing's bottom, the top and the distribution
    /// bars.
    pub main: f64,
    pub land: f64,
    pub top: f64,
    pub dist: f64,
    /// The spacing of the distribution bars: flight, landing.
    pub dist_s: (f64, f64),
    pub cnom: f64,
    pub items: Vec<(String, String, f64)>,
    pub notes: Vec<String>,
}

impl StripCheck {
    pub fn utilisation(&self) -> f64 {
        self.items.iter().map(|i| i.2).fold(0.0, f64::max)
    }
    pub fn ok(&self) -> bool {
        self.utilisation() <= 1.0 + 1e-9
    }
}

/// A stair checked.
#[derive(Clone, Debug, PartialEq)]
pub struct StairCheck {
    pub strips: Vec<StripCheck>,
    /// The thinnest waist that holds, m, when this one does not; NAN when
    /// none up to 300 mm does.
    pub suggest: Option<f64>,
}

impl StairCheck {
    pub fn ok(&self) -> bool {
        self.strips.iter().all(StripCheck::ok)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Checks {
    pub stairs: Vec<(ElementId, String, Result<StairCheck, String>)>,
    pub missing: Vec<String>,
}

/// The slab's own values of the norm (SK NA.2.89).
struct SlabNorm {
    main: (f64, f64),
    sec: (f64, f64),
    share: f64,
}

impl SlabNorm {
    fn of(tables: &[ParamTable]) -> Result<SlabNorm, Vec<String>> {
        let mut miss = vec![];
        let mut v = |k: &str| {
            value(tables, T_NDP, k, "value").unwrap_or_else(|| {
                miss.push(format!("{T_NDP}: {k} (value)"));
                f64::NAN
            })
        };
        // the largest moment is within the span: the closer spacing holds
        let n = SlabNorm {
            main: (v("slab_main_s_conc"), v("slab_main_s_conc_mm")),
            sec: (v("slab_sec_s_conc"), v("slab_sec_s_conc_mm")),
            share: v("slab_secondary_As"),
        };
        if miss.is_empty() {
            Ok(n)
        } else {
            Err(miss)
        }
    }
}

/// How many bars at spacing `s` a width `b` takes inside the cover, mm.
fn count_in(b: f64, cover: f64, s: f64) -> usize {
    ((b - 2.0 * cover) / s + 1e-9).floor().max(0.0) as usize + 1
}

fn check_strip(
    n: &Norm,
    sn: &SlabNorm,
    tables: &[ParamTable],
    s: &Settings,
    st: &Strip,
    loads: &Loads,
    altitude: f64,
) -> Result<StripCheck, String> {
    for (i, r) in st.rests.iter().enumerate() {
        if *r == Rest::None {
            return Err(
                if (st.part == Part::Lower) == (i == 1) && st.part != Part::Straight {
                    "za podestou nie je nosná stena ani prievlak kolmo na rameno: rameno s podestou nemá na čom ležať".into()
                } else {
                    "pri hornom konci ramena nie je strop, na ktorý by nadväzovalo".into()
                },
            );
        }
    }
    let ps = pieces(st, loads, landing_share(st, true));
    let (a, b) = st.span();
    let leff = b - a;
    if leff < 0.5 {
        return Err("rozpätie ramena je menšie ako 0,5 m".into());
    }
    let u = stair_use(s);
    let cat = value_text(tables, statics::T_IMPOSED, &u, "psi")
        .unwrap_or_else(|| u.chars().take(1).collect());
    let snow = statics::snow_psi_key(altitude);
    let des = |l: &Load| {
        l.design(tables, &cat, snow)
            .ok_or("γ, ψ alebo qk (STN EN 1990, 1991-1-1) chýbajú v tabuľkách")
    };
    let psi2 = value(tables, statics::T_PSI, &cat, "psi2").ok_or("ψ2 chýba v tabuľkách")?;
    // the largest moment in the flight and in the landing
    let mut fl = (0.0_f64, a);
    let mut la: Option<(f64, f64)> = None;
    let mut qp: f64 = 0.0;
    for i in 0..=200 {
        let x = a + leff * i as f64 / 200.0;
        let m = moment(st, &ps, x);
        let d = des(&m)?;
        qp = qp.max(m.g + psi2 * m.q.unwrap_or(0.0));
        if st.landing_at(x) {
            if la.is_none_or(|l| d > l.0) {
                la = Some((d, x));
            }
        } else if d > fl.0 {
            fl = (d, x);
        }
    }
    let r = reactions(st, &ps);
    let v_ed = des(&r[0])?.max(des(&r[1])?);
    let m_ed = fl.0.max(la.map_or(0.0, |l| l.0));
    let bm = st.width * 1000.0;
    let (h, th) = (st.waist * 1000.0, st.th * 1000.0);
    let cover = |phi: f64| phi.max(n.cmin_dur).max(10.0) + n.dc_dev;
    let min_of = |d: f64| (n.as_min_a * n.fctm / n.fyk * bm * d).max(n.as_min_b * bm * d);
    let least = s.bar_min.max(BARS[0]);
    let smax = (sn.main.0 * h).min(sn.main.1);
    // along its own length: the slab is longer than its plan
    let along = {
        let mut l = 0.0;
        for (x, y, _) in &ps {
            let k = if st.landing_at((x + y) / 2.0) {
                1.0
            } else {
                1.0 / st.angle().cos()
            };
            l += (y - x) * k;
        }
        l
    };
    // every φ and spacing, the least steel first; the first that passes
    let mut tries: Vec<(f64, usize, f64, f64)> = vec![];
    for sp in [100.0, 125.0, 150.0, 200.0, 250.0] {
        if sp > smax + 1e-9 {
            continue;
        }
        for phi in BARS.iter().copied().filter(|p| *p >= least && *p <= 20.0) {
            let c = count_in(bm, cover(phi), sp);
            tries.push((area(c, phi), c, phi, sp));
        }
    }
    tries.sort_by(|x, y| x.0.total_cmp(&y.0).then(y.3.total_cmp(&x.3)));
    let build = |(as_prov, count, phi, sp): (f64, usize, f64, f64)| -> StripCheck {
        let c = cover(phi);
        let d = h - c - phi / 2.0;
        let mut items: Vec<(String, String, f64)> = vec![];
        let mut notes = vec![];
        let (eta, lambda) = n.block();
        let mrd = |as_p: f64, d: f64| {
            let x = as_p * n.fyd / (lambda * eta * n.fcd * bm);
            (as_p * n.fyd * (d - lambda * x / 2.0) / 1e6, x)
        };
        let mut bend = |what: &str, m: f64, as_p: f64, d: f64| {
            let (r, x) = mrd(as_p, d);
            // so much steel that the concrete goes first
            let brittle = if x / d > n.xi_lim() {
                format!("; ξ = {} > ξlim = {}", f2(x / d), f2(n.xi_lim()))
            } else {
                String::new()
            };
            items.push((
                format!("Ohyb {what} (3.1.7)"),
                format!(
                    "MEd = {} kNm ≤ MRd = {} kNm (As = {:.0} mm², d = {:.0} mm){brittle}",
                    f2(m),
                    f2(r),
                    as_p,
                    d
                ),
                (m / r).max(x / d / n.xi_lim()),
            ));
        };
        let need_fl = bending(n, bm, d, fl.0).0;
        let as_min = min_of(d);
        // the first φ whose bars at this spacing give `need`
        let pick = |need: &dyn Fn(f64) -> f64| {
            BARS.iter()
                .copied()
                .filter(|p| *p >= least && *p <= 20.0)
                .find(|p| area(count, *p) + 1e-6 >= need(*p))
        };
        bend("ramena", fl.0, as_prov, d);
        // the landing's bottom bars: the upper flight's own run through
        // it, the lower one has separate ones
        // (in an L's landing the two flights' bars cross: the ones that
        // lie on the others count for both)
        let cross = |p: f64| if st.square { p } else { 0.0 };
        let dl = |p: f64| th - cover(p) - p / 2.0 - cross(p);
        let (mut land, mut need_la) = (phi, 0.0);
        if let Some((m, _)) = la {
            let need = |p: f64| bending(n, bm, dl(p), m).0.max(min_of(dl(p)));
            if st.part == Part::Lower {
                land = pick(&need).unwrap_or(20.0);
            }
            need_la = need(land);
            bend("podesty", m, area(count, land), dl(land));
        }
        // on top: 25 % of the span's moment
        let hmin = h;
        let dt = |p: f64| hmin - cover(p) - p / 2.0;
        let need_t = |p: f64| bending(n, bm, dt(p), EDGE_M * m_ed).0.max(min_of(dt(p)));
        let top = pick(&need_t).unwrap_or(20.0);
        let need_top = need_t(top);
        items.push((
            "Horná výstuž pri podperách (9.3.1.2(2))".into(),
            format!(
                "na 0,25·MEd = {} kNm a aspoň As,min: As,req = {:.0} mm² ≤ {}Ø{:.0} = {:.0} mm²",
                f2(EDGE_M * m_ed),
                need_top,
                count,
                top,
                area(count, top)
            ),
            need_top / area(count, top),
        ));
        items.push((
            "As,min (9.3.1.1(1), 9.2.1.1(1))".into(),
            format!("As,min = {as_min:.0} mm² ≤ As = {as_prov:.0} mm²"),
            as_min / as_prov,
        ));
        items.push((
            "As,max (9.2.1.1(3))".into(),
            format!("As = {as_prov:.0} mm² ≤ {:.0} mm²", n.as_max * bm * h),
            as_prov / (n.as_max * bm * h),
        ));
        items.push((
            "Vzdialenosť prútov (9.3.1.1(3), SK NA.2.89)".into(),
            format!("s = {sp:.0} mm ≤ {smax:.0} mm"),
            sp / smax,
        ));
        // shear, without stirrups
        let k = (1.0 + (200.0 / d).sqrt()).min(2.0);
        let rho = (as_prov / (bm * d)).min(n.rho_l_max);
        let vrdc = (n.crd_c * k * (100.0 * rho * n.fck).cbrt())
            .max(n.vmin * k.powf(1.5) * n.fck.sqrt())
            * bm
            * d
            / 1000.0;
        items.push((
            "Šmyk bez šmykovej výstuže (6.2.2)".into(),
            format!("VEd = {} kN ≤ VRd,c = {} kN", f2(v_ed), f2(vrdc)),
            v_ed / vrdc,
        ));
        // the anchorage of the bars reaching the wall (9.2.1.4, al = d)
        if st.part != Part::Straight {
            let p = land;
            let fe = v_ed / 0.9;
            let sigma = (fe * 1000.0 / area(count, p)).min(n.fyd);
            let rqd = p / 4.0 * sigma / n.bond(p, n.eta1);
            let lbd = rqd.max(n.lb_min * rqd).max(10.0 * p).max(100.0);
            let room = st.bearing * 1000.0 - cover(p);
            items.push((
                "Kotvenie v stene (9.2.1.4, 8.4.4)".into(),
                format!(
                    "FE = {} kN, lbd = {lbd:.0} mm ≤ uloženie − krytie = {room:.0} mm",
                    f2(fe)
                ),
                if room > 0.0 {
                    lbd / room
                } else {
                    f64::INFINITY
                },
            ));
        }
        let need = need_fl.max(as_min);
        items.push(slender_item(n, "", n.k_simple, along, bm, d, need, as_prov));
        items.extend(crack_items(n, "", (bm, h, d), (count, phi), need_fl, c, qp / m_ed).0);
        // the distribution bars: a fifth of the main ones, by metre
        let need_dist = sn.share * as_prov.max(area(count, land)) / st.width;
        let cap = (sn.sec.0 * h).min(sn.sec.1);
        let per_m = |p: f64, s: f64| area(1, p) * 1000.0 / s;
        let steps = [DIST_S.0, 200.0, 150.0, 100.0];
        let (dist, ds) = BARS
            .iter()
            .copied()
            .filter(|p| *p >= least && *p <= 12.0)
            .flat_map(|p| steps.iter().map(move |s| (p, *s)))
            .filter(|(p, s)| *s <= cap + 1e-9 && per_m(*p, *s) + 1e-6 >= need_dist)
            .min_by(|x, y| per_m(x.0, x.1).total_cmp(&per_m(y.0, y.1)))
            .unwrap_or((12.0, 100.0));
        items.push((
            "Rozdeľovacia výstuž (9.3.1.1(2), (3))".into(),
            format!(
                "≥ 20 % hlavnej = {need_dist:.0} mm²/m ≤ Ø{dist:.0} á {ds:.0} = {:.0} mm²/m, s ≤ {cap:.0} mm",
                per_m(dist, ds)
            ),
            need_dist / per_m(dist, ds),
        ));
        if let Rest::Slab { .. } = st.rests[1] {
            notes.push(format!(
                "horný koniec leží na okraji stropu bez steny alebo prievlaku pod ním: strop treba posúdiť na reakciu ramena {} kN/m (návrhová)",
                f2(des(&r[1]).unwrap_or(0.0) / st.width)
            ));
        }
        if let Rest::Slab { .. } = st.rests[0] {
            notes.push(format!(
                "päta stojí na strope: strop treba posúdiť na reakciu ramena {} kN/m (návrhová)",
                f2(des(&r[0]).unwrap_or(0.0) / st.width)
            ));
        }
        StripCheck {
            strip: st.clone(),
            leff,
            m_ed,
            v_ed,
            x_flight: fl.1,
            x_landing: la.map(|l| l.1),
            need: (need, need_la, need_top),
            need_dist,
            count,
            spacing: sp,
            main: phi,
            land,
            top,
            dist,
            dist_s: (ds, ds.min(DIST_S.1)),
            cnom: c.max(cover(land)).max(cover(top)),
            items,
            notes,
        }
    };
    let mut first: Option<StripCheck> = None;
    for t in tries {
        let c = build(t);
        if c.ok() {
            return Ok(c);
        }
        // the first that bends, for a slab too thin otherwise
        let better = first
            .as_ref()
            .is_none_or(|f| c.utilisation() < f.utilisation() - 1e-9);
        if better {
            first = Some(c);
        }
    }
    first.ok_or_else(|| "žiadna výstuž nevyhovuje vzdialenosti prútov".into())
}

/// A table's cell as text.
fn value_text(tables: &[ParamTable], id: &str, key: &str, col: &str) -> Option<String> {
    let t = tables.iter().find(|t| t.id == id)?;
    let v = t.cell(key, col).trim().to_string();
    (!v.is_empty()).then_some(v)
}

/// Every concrete stair of the take-down checked.
pub fn check_all(model: &Model, td: &TakeDown, tables: &[ParamTable], s: &Settings) -> Checks {
    let marks = creabim_core::structural::stair_positions(model);
    if marks.is_empty() {
        return Checks::default();
    }
    let norm = Norm::of(tables, &s.concrete, &s.concrete_exposure);
    let slab = SlabNorm::of(tables);
    let (n, sn) = match (norm, slab) {
        (Ok(n), Ok(sn)) => (n, sn),
        (n, sn) => {
            let mut missing = n.err().unwrap_or_default();
            missing.extend(sn.err().unwrap_or_default());
            return Checks {
                stairs: vec![],
                missing,
            };
        }
    };
    let by = statics::Assessment::new(model, tables, s);
    let mut out = vec![];
    for (id, mark) in marks {
        let (Some(row), Some(ElementKind::Stair(stair))) = (
            td.stairs.iter().find(|r| r.id == id),
            model.get(id).map(|e| &e.kind),
        ) else {
            continue;
        };
        let t = by.tables(id);
        let one = |strips: &[Strip], loads: &Loads| -> Result<Vec<StripCheck>, String> {
            strips
                .iter()
                .map(|x| check_strip(&n, &sn, t, s, x, loads, td.altitude))
                .collect()
        };
        let res = row.strips.clone().and_then(|strips| {
            let mut c = StairCheck {
                strips: one(&strips, &row.loads)?,
                suggest: None,
            };
            let notes: Vec<String> = by
                .note(by.existing(id))
                .into_iter()
                .chain(rclintel::exposure_note(
                    tables,
                    &s.concrete,
                    &s.concrete_exposure,
                ))
                .chain(["zábradlie nie je v zaťažení".to_string()])
                .collect();
            if let Some(f) = c.strips.first_mut() {
                f.notes.extend(notes);
            }
            if !c.ok() {
                c.suggest = Some(thicker(model, stair, &one, tables, s));
            }
            Ok(c)
        });
        out.push((id, mark, res));
    }
    Checks {
        stairs: out,
        missing: vec![],
    }
}

/// Checks a stair's strips under its loads.
type CheckStrips<'a> = dyn Fn(&[Strip], &Loads) -> Result<Vec<StripCheck>, String> + 'a;

/// The thinnest waist, by 10 mm, with which every flight passes.
fn thicker(
    model: &Model,
    s: &Stair,
    one: &CheckStrips,
    tables: &[ParamTable],
    st: &Settings,
) -> f64 {
    let mut mm = (s.waist * 100.0 + 1e-6).floor() * 10.0 + 10.0;
    while mm <= 300.0 {
        let mut t = s.clone();
        t.waist = mm / 1000.0;
        let ok = strips(model, &t)
            .and_then(|x| one(&x, &loads_of(model, &t, tables, st).0))
            .is_ok_and(|c| c.iter().all(StripCheck::ok));
        if ok {
            return t.waist;
        }
        mm += 10.0;
    }
    f64::NAN
}

// ------------------------------------------------------------------ bars

fn ceil10(v: f64) -> f64 {
    (v / 10.0 - 1e-9).ceil() * 10.0
}

fn floor10(v: f64) -> f64 {
    (v / 10.0 + 1e-9).floor() * 10.0
}

/// A bar from the points it goes through, mm: its legs in 10 mm, the leg
/// `free` (one that may be longer) taking up what brings its whole
/// length to 50 mm. It starts at `keep`'s point of the line: the bend
/// that has to stay where it is.
#[allow(clippy::too_many_arguments)]
fn bent(
    role: Role,
    phi: f64,
    count: usize,
    s: f64,
    flight: usize,
    pts: &[DVec2],
    free: usize,
    keep: usize,
) -> Bar {
    let n = pts.len() - 1;
    let mut legs = [0.0; 5];
    let mut turns = [0.0; 4];
    for i in 0..n {
        let l = pts[i].distance(pts[i + 1]);
        legs[i] = if i == free {
            ceil10(l)
        } else {
            floor10(l + 5.0)
        }
        .max(10.0);
        if i > 0 {
            let (a, b) = (pts[i] - pts[i - 1], pts[i + 1] - pts[i]);
            turns[i - 1] = (a.angle_to(b).to_degrees() * 10.0).round() / 10.0;
        }
    }
    let total: f64 = legs.iter().sum();
    legs[free] += rebar::ceil50(total) - total;
    let d = pts[1] - pts[0];
    let dir = (d.y.atan2(d.x).to_degrees() * 10.0).round() / 10.0;
    // walk it from the origin to find where the kept bend comes
    let line = rebar::walk([0.0, 0.0], dir, &legs[..n], &turns);
    let k = line[keep];
    Bar {
        role,
        phi,
        shape: Shape::Bent { legs, turns },
        count,
        spacing: Some(s),
        zones: vec![],
        at: Some(BarAt {
            flight,
            at: [pts[keep].x - k[0], pts[keep].y - k[1]],
            dir,
        }),
    }
}

/// Distribution bars seen end on, from `a` to `b` at `s`, `length` long.
fn dots(phi: f64, length: f64, s: f64, flight: usize, a: DVec2, b: DVec2) -> Option<Bar> {
    let l = a.distance(b);
    let d = b - a;
    (length > 0.0).then(|| Bar {
        role: Role::Distribution,
        phi,
        shape: Shape::Straight { length },
        count: (l / s + 1e-9).floor() as usize + 1,
        spacing: Some(s),
        zones: vec![],
        at: Some(BarAt {
            flight,
            at: [a.x, a.y],
            dir: (d.y.atan2(d.x).to_degrees() * 10.0).round() / 10.0,
        }),
    })
}

/// One strip's bars.
fn strip_bars(n: &Norm, r: &RebarNorm, c: &StripCheck) -> Vec<Bar> {
    let st = &c.strip;
    let m = 1000.0;
    let (run, wv, slope) = (st.run() * m, st.upright() * m, st.slope());
    let (cos, h, th) = (st.angle().cos(), st.waist * m, st.th * m);
    let unit = DVec2::from_angle(st.angle());
    let v = DVec2::new;
    let f = st.flight;
    let (k, s) = (c.count, c.spacing);
    let inset = |phi: f64| c.cnom + phi / 2.0;
    // the flight's bottom and top bar lines: x at height z, z at x
    let under = |phi: f64, x: f64| slope * x - wv + inset(phi) / cos;
    let under_x = |phi: f64, z: f64| (z + wv - inset(phi) / cos) / slope;
    let over_x = |phi: f64, z: f64| (z + inset(phi) / cos) / slope;
    let anchor = |phi: f64| phi / 4.0 * n.fyd / n.bond(phi, n.eta1);
    // how far a top bar reaches past the edge's face (9.3.1.2(2))
    let reach = EDGE_L * c.leff * m;
    let hook_f = floor10(h - 2.0 * c.cnom).max(50.0);
    let hook_l = floor10(th - 2.0 * c.cnom).max(50.0);
    // a leg square to the slope, from its top face down into it
    let into = v(unit.y, -unit.x);
    let mut out = vec![];
    // the end the main bar starts from
    let mut main: Vec<DVec2>;
    let keep;
    if st.part == Part::Upper {
        let far = -(st.depth + st.bearing) * m + c.cnom;
        let zb = -th + inset(c.main);
        main = vec![v(far, zb), v(under_x(c.main, zb), zb)];
        keep = 1;
        // over the lower bend: from the wall along the landing's top and
        // on up the flight
        let zt = -inset(c.top);
        let x = over_x(c.top, zt);
        let up = anchor(c.top).max(reach - st.depth * m);
        out.push(bent(
            Role::Top,
            c.top,
            k,
            s,
            f,
            &[
                v(far, zt - hook_l),
                v(far, zt),
                v(x, zt),
                v(x, zt) + unit * up,
            ],
            2,
            2,
        ));
    } else {
        // the foot: up the first riser, along the foot, up the slope
        let zb = inset(c.main);
        let x = under_x(c.main, zb);
        let front = inset(c.main);
        let rise = floor10(st.riser * m - 2.0 * c.cnom).max(50.0);
        main = vec![v(front, zb + rise), v(front, zb), v(x, zb)];
        keep = 2;
        let (a, b, deep) = STARTER;
        // it comes up behind the first riser, where the steps cover it
        let foot = (st.tread * m + inset(10.0)).min(wv / slope);
        let phi = c.dist.max(10.0);
        out.push(Bar {
            role: Role::Starters,
            phi,
            shape: Shape::Bent {
                legs: [b, a, 0.0, 0.0, 0.0],
                turns: [90.0, 0.0, 0.0, 0.0],
            },
            count: k,
            spacing: Some(s),
            zones: vec![],
            at: Some(BarAt {
                flight: f,
                at: [foot - b, -deep],
                dir: 0.0,
            }),
        });
    }
    // the upper end: into the landing, or lapped with the floor's starters
    let (zb, zt) = st.top_slab();
    let (zb, zt) = (zb * m, zt * m);
    let bend = |phi: f64| v(under_x(phi, zt - inset(phi)), zt - inset(phi));
    let cross = |phi: f64| v(over_x(phi, zb + inset(phi)), zb + inset(phi));
    let knee = |phi: f64| v(over_x(phi, zt - inset(phi)), zt - inset(phi));
    if st.part == Part::Lower {
        let far = (st.run() + st.depth + st.bearing) * m - c.cnom;
        let b = bend(c.main);
        let free = main.len() - 1;
        if b.x < far - 100.0 {
            main.extend([b, v(far, b.y), v(far, b.y - hook_l)]);
        } else {
            main.push(v(run, under(c.main, run)));
        }
        out.push(bent(Role::Bottom, c.main, k, s, f, &main, free, keep));
        // the landing's bottom bars, on up to the flight's top
        let x = cross(c.land);
        let low = x - unit * anchor(c.land);
        out.push(bent(
            Role::Bottom,
            c.land,
            k,
            s,
            f,
            &[
                v(far, x.y + hook_l),
                v(far, x.y),
                x,
                low,
                low + into * hook_f,
            ],
            2,
            1,
        ));
        // over the bend on top
        let o = knee(c.top);
        let down = anchor(c.top).max(reach - (far - o.x));
        let on = (o.x + anchor(c.top)).min(far);
        out.push(bent(
            Role::Top,
            c.top,
            k,
            s,
            f,
            &[o - unit * down, o, v(on, o.y)],
            0,
            1,
        ));
    } else {
        let end = v(run - c.cnom, under(c.main, run - c.cnom));
        let free = main.len() - 1;
        main.push(end);
        // it may not run out of the flight: down to 50 mm in all
        let mut bar = bent(Role::Bottom, c.main, k, s, f, &main, free, keep);
        if let Shape::Bent { legs, .. } = &mut bar.shape {
            let l = main[free].distance(main[free + 1]);
            if legs[free] > l + 5.0 {
                legs[free] -= 50.0;
            }
        }
        let gap = |b: &Bar| b.path().map_or(0.0, |p| (run - p[p.len() - 1][0]) / cos);
        let lap = r.lap(n, c.main, true) + gap(&bar);
        out.push(bar);
        // the floor's starters: from its top down to the flight's bottom
        // bars, lapped with them
        let b = bend(c.main);
        let slab_hook = floor10(zt - zb - 2.0 * c.cnom).max(50.0);
        let down = b.distance(v(run, under(c.main, run))) + lap;
        let on = b.x + ceil10(anchor(c.main));
        out.push(bent(
            Role::Starters,
            c.main,
            k,
            s,
            f,
            &[v(on, b.y - slab_hook), v(on, b.y), b, b - unit * down],
            2,
            2,
        ));
        // from its bottom on to the flight's top
        let x = cross(c.top);
        let on = x.x.max(run) + anchor(c.top);
        let low = x - unit * anchor(c.top).max(reach);
        out.push(bent(
            Role::Starters,
            c.top,
            k,
            s,
            f,
            &[v(on, x.y), x, low, low + into * hook_f],
            0,
            1,
        ));
        // and over the bend on top
        let o = knee(c.top);
        out.push(bent(
            Role::Starters,
            c.top,
            k,
            s,
            f,
            &[v(o.x + anchor(c.top), o.y), o, o - unit * anchor(c.top)],
            1,
            1,
        ));
    }
    // the distribution bars: on the main ones along the flight
    let wide = rebar::floor50(st.width * m - 2.0 * c.cnom);
    let lift = |phi: f64| (phi + c.dist) / 2.0;
    let normal = -into;
    let (ds, dl) = c.dist_s;
    let x0 = if st.part == Part::Upper {
        under_x(c.main, -th + inset(c.main))
    } else {
        under_x(c.main, inset(c.main))
    };
    let x1 = if st.part == Part::Lower {
        bend(c.main).x.min(run + st.depth * m)
    } else {
        run - c.cnom
    };
    let on = |x: f64| v(x, under(c.main, x)) + normal * lift(c.main);
    out.extend(dots(c.dist, wide, ds, f, on(x0 + 30.0), on(x1)));
    // under the top bars along the flight's top
    let below = |p: DVec2| p - normal * lift(c.top);
    let tops: Vec<(Role, Vec<[f64; 2]>)> = out
        .iter()
        .filter(|b| b.at.is_some_and(|a| a.flight == f))
        .filter_map(|b| Some((b.role, b.path()?)))
        .collect();
    // the longest sloping leg near the flight's top face
    let best = tops
        .iter()
        .flat_map(|(_, p)| {
            p.windows(2)
                .map(|w| (v(w[0][0], w[0][1]), v(w[1][0], w[1][1])))
        })
        .filter(|(a, b)| {
            let mid = (*a + *b) / 2.0;
            let d = (*b - *a).normalize_or_zero();
            d.perp_dot(unit).abs() < 0.02 && (slope * mid.x - mid.y) * cos < h / 2.0
        })
        .max_by(|p, q| p.0.distance(p.1).total_cmp(&q.0.distance(q.1)));
    if let Some((a, b)) = best {
        let (a, b) = if a.x < b.x { (a, b) } else { (b, a) };
        out.extend(dots(c.dist, wide, ds, f, below(a + unit * 30.0), below(b)));
    }
    // the landing's: across both flights, under and on top; the lower
    // flight's list has them. An L's flights cross on it: the bars of one
    // are the other's
    if st.part == Part::Lower && !st.square {
        let wide = rebar::floor50(st.breadth * m - 2.0 * c.cnom);
        let far = (st.run() + st.depth + st.bearing) * m - c.cnom - c.dist;
        let zb = zb + inset(c.land) + lift(c.land);
        let zt = zt - inset(c.main) - lift(c.main);
        for z in [zb, zt] {
            out.extend(dots(c.dist, wide, dl, f, v(far, z), v(run + 40.0, z)));
        }
    }
    out
}

/// The steel (mm²) of the bars `bars` of flight `f` crossing the section
/// at `x` (mm), under and over the level `z`.
fn steel_at(bars: &[Bar], f: usize, x: f64, z: f64) -> (f64, f64) {
    let mut a = (0.0, 0.0);
    for b in bars {
        if b.at.is_none_or(|t| t.flight != f) {
            continue;
        }
        let Some(p) = b.path() else { continue };
        for w in p.windows(2) {
            let (lo, hi) = if w[0][0] < w[1][0] {
                (w[0], w[1])
            } else {
                (w[1], w[0])
            };
            if hi[0] - lo[0] < 1.0 || x < lo[0] || x > hi[0] {
                continue;
            }
            let y = lo[1] + (hi[1] - lo[1]) * (x - lo[0]) / (hi[0] - lo[0]);
            if y < z {
                a.0 += area(b.count, b.phi);
            } else {
                a.1 += area(b.count, b.phi);
            }
        }
    }
    a
}

/// Where bars typed by hand give a strip less than its check needs.
fn short_of(c: &StripCheck, bars: &[Bar]) -> Vec<String> {
    let st = &c.strip;
    let m = 1000.0;
    let mut out = vec![];
    let word = st.part.words().to_lowercase();
    let mid = |x: f64| {
        if st.landing_at(x) {
            let top = if st.part == Part::Lower {
                st.rise()
            } else {
                0.0
            };
            (top - st.th / 2.0) * m
        } else {
            (st.slope() * x - st.upright() / 2.0) * m
        }
    };
    let mut say = |what: &str, got: f64, need: f64| {
        if got + 1.0 < need {
            out.push(format!(
                "{word}: {what} As = {got:.0} mm² < potrebná {need:.0} mm²"
            ));
        }
    };
    let x = c.x_flight;
    say(
        "dolná výstuž ramena",
        steel_at(bars, st.flight, x * m, mid(x)).0,
        c.need.0,
    );
    if let Some(x) = c.x_landing {
        // clear of the bend the largest moment lies at
        let x = match st.part {
            Part::Lower => x.max(st.run() + 0.2 * st.depth),
            _ => x.min(-0.2 * st.depth),
        };
        say(
            "dolná výstuž podesty",
            steel_at(bars, st.flight, x * m, mid(x)).0,
            c.need.1,
        );
    }
    let x = match st.part {
        Part::Lower => st.run() + st.depth * 0.8,
        Part::Upper => -st.depth * 0.8,
        Part::Straight => st.run() - 0.15,
    };
    say(
        "horná výstuž pri podpere",
        steel_at(bars, st.flight, x * m, mid(x)).1,
        c.need.2,
    );
    let dist = bars
        .iter()
        .filter(|b| b.role == Role::Distribution && b.at.is_some_and(|a| a.flight == st.flight))
        .filter_map(|b| Some(area(1, b.phi) * 1000.0 / b.spacing?))
        .fold(f64::INFINITY, f64::min);
    let dist = if dist.is_finite() { dist } else { 0.0 };
    if dist + 1.0 < c.need_dist {
        out.push(format!(
            "{word}: rozdeľovacia výstuž {dist:.0} mm²/m < potrebná {:.0} mm²/m",
            c.need_dist
        ));
    }
    out
}

/// The stairs' bar marks: designed by their check, or typed by hand.
pub fn stair_bars(
    model: &Model,
    tables: &[ParamTable],
    checks: &Checks,
    s: &Settings,
) -> Vec<ElementBars> {
    let (Ok(n), Ok(r)) = (
        Norm::of(tables, &s.concrete, &s.concrete_exposure),
        RebarNorm::of(tables),
    ) else {
        return vec![];
    };
    let mut out = vec![];
    for (id, mark, c) in &checks.stairs {
        let own = model.get(*id).and_then(|e| match &e.kind {
            ElementKind::Stair(x) => x.rebar.as_ref(),
            _ => None,
        });
        let name = format!("Schodisko {mark}");
        match c {
            Ok(c) => {
                let designed: Vec<Bar> = c
                    .strips
                    .iter()
                    .flat_map(|x| strip_bars(&n, &r, x))
                    .collect();
                let mut one = crate::rcbars::own_or(*id, &name, own, designed, |bars| {
                    c.strips.iter().flat_map(|x| short_of(x, bars)).collect()
                });
                one.cover = c.strips.iter().map(|x| x.cnom).reduce(f64::max);
                out.push(one);
            }
            // bars typed by hand stay on the drawing and in the weight
            Err(why) if own.is_some() => {
                out.push(crate::rcbars::own_or(*id, &name, own, vec![], |_| {
                    vec![why.clone()]
                }))
            }
            Err(_) => {}
        }
    }
    out
}

/// The check of the stairs for the window and the report.
pub(crate) fn prep(
    model: &Model,
    td: &TakeDown,
    tables: &[ParamTable],
    s: &Settings,
) -> Option<statics::CheckPrep> {
    let all = check_all(model, td, tables, s);
    if all.stairs.is_empty() && all.missing.is_empty() {
        return None;
    }
    let bars = stair_bars(model, tables, &all, s);
    let mut items = vec![];
    let mut ids = vec![];
    for (id, mark, c) in &all.stairs {
        let mut v: Vec<(String, String)> = vec![];
        let mine = bars.iter().find(|b| b.id == *id);
        let row = td.stairs.iter().find(|r| r.id == *id);
        match c {
            Err(e) => v.push(("Posudok".into(), format!("nedá sa: {e}"))),
            Ok(c) => {
                let ok = c.ok() && mine.is_none_or(ElementBars::ok);
                let u = c
                    .strips
                    .iter()
                    .map(StripCheck::utilisation)
                    .fold(0.0, f64::max);
                v.push((
                    "Posudok".into(),
                    format!(
                        "{} – využitie {:.0} %",
                        if ok { "VYHOVUJE" } else { "NEVYHOVUJE" },
                        u * 100.0
                    ),
                ));
                if let Some(w) = c.suggest {
                    v.push((
                        "Návrh rozmerov".into(),
                        if w.is_finite() {
                            format!(
                                "vyhovuje hrúbka dosky schodiska {:.0} mm: zmeniť vo Vlastnostiach schodiska",
                                w * 1000.0
                            )
                        } else {
                            "ani hrúbka dosky 300 mm nevyhovuje: zmeniť rozpätie alebo uloženie".into()
                        },
                    ));
                }
            }
        }
        if let Some(r) = row {
            for (a, b) in &r.loads.text {
                v.push((format!("Zaťaženie – {}", a.to_lowercase()), b.clone()));
            }
            v.push((
                "Zaťaženie spolu (pôdorys)".into(),
                format!(
                    "rameno gk = {} kN/m², podesta gk = {} kN/m²",
                    f2(r.loads.flight.g),
                    f2(r.loads.landing.g)
                ),
            ));
            for (i, x) in r.reactions.iter().enumerate() {
                let q = |l: &Load| l.q.map_or("—".into(), f2);
                v.push((
                    format!("Reakcie {}. ramena (charakt.)", i + 1),
                    format!(
                        "dole G {} | Q {} kN, hore G {} | Q {} kN",
                        f2(x[0].g),
                        q(&x[0]),
                        f2(x[1].g),
                        q(&x[1])
                    ),
                ));
            }
        }
        if let Ok(c) = c {
            for x in &c.strips {
                let st = &x.strip;
                let word = st.part.words().to_lowercase();
                v.push((
                    format!("— {word}"),
                    format!(
                        "leff = {} m, šírka {} m, doska {:.0} mm{}, krytie {:.0} mm, MEd = {} kNm, VEd = {} kN",
                        f2(x.leff),
                        f2(st.width),
                        st.waist * 1000.0,
                        if st.part == Part::Straight {
                            String::new()
                        } else {
                            format!(", podesta {:.0} mm", st.th * 1000.0)
                        },
                        x.cnom,
                        f2(x.m_ed),
                        f2(x.v_ed)
                    ),
                ));
                for (a, b, u) in &x.items {
                    v.push((a.clone(), format!("{b} – využitie {:.0} %", u * 100.0)));
                }
                for t in &x.notes {
                    v.push(("Poznámka".into(), t.clone()));
                }
            }
        }
        if let Some(b) = mine {
            for bar in &b.bars {
                v.push((
                    if b.manual {
                        "Pozícia (zadaná ručne)".into()
                    } else {
                        "Pozícia".into()
                    },
                    crate::rcbars::mark_text(bar, "SCHODISKA"),
                ));
            }
            for sh in &b.short {
                v.push(("Ručne zadaná výstuž".into(), format!("NEVYHOVUJE – {sh}")));
            }
        }
        ids.push(Some(*id));
        items.push((format!("Schodisko {mark}"), v));
    }
    let done = all.missing.is_empty();
    Some(statics::CheckPrep {
        title: "Posudok železobetónových schodísk".into(),
        norm: "STN EN 1992-1-1 + NA:2015 (5.3.2.2, 6.1, 6.2.2, 7.3, 7.4, 8.4, 9.3)".into(),
        items,
        waiting: all.missing,
        results: if done {
            vec![]
        } else {
            vec!["MEd, VEd".into(), "výstuž ramien a podesty".into()]
        },
        done,
        notes: vec![],
        ids,
    })
}

fn f2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::Part;
    use super::*;
    use creabim_core::members::{Landing, StairShape};
    use creabim_core::*;

    /// The norm values from the private parameter file, as in the roof's
    /// check (`CREABIM_ROOF_TSV`): without it the test is skipped.
    fn tables() -> Option<Vec<ParamTable>> {
        let path = std::env::var("CREABIM_ROOF_TSV").ok()?;
        let tsv = std::fs::read_to_string(path).ok()?;
        Some(creabim_core::fireparams::parse(&tsv))
    }

    /// Houses of walls with a stair each, as the office's sample: 18
    /// risers 173/280, 1,0 m wide, 160 mm thick, a landing in the middle.
    fn houses(kinds: &[&str]) -> Model {
        let v = DVec2::new;
        let l0 = Element::new(
            "1NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.12,
            }),
        );
        let l1 = Element::new(
            "2NP",
            ElementKind::Level(Level {
                elevation: 3.12,
                height: 3.0,
            }),
        );
        let (g, f) = (l0.id, l1.id);
        let brick = Element::new(
            "Tehla",
            ElementKind::Material(Material {
                category: "brick".into(),
                ..Material::new(Hatch::Brick, [0.7, 0.5, 0.4])
            }),
        );
        let con = Element::new(
            "Beton",
            ElementKind::Material(Material {
                category: "concrete".into(),
                ..Material::new(Hatch::Concrete, [0.7, 0.7, 0.7])
            }),
        );
        let (b, c) = (brick.id, con.id);
        let mut tx = Transaction::new("x")
            .insert(l0)
            .insert(l1)
            .insert(brick)
            .insert(con);
        for (i, kind) in kinds.iter().enumerate() {
            let o = v(i as f64 * 12.0, 0.0);
            // clear box
            let (lo, hi) = match *kind {
                "U" => (v(-1.5, -0.5), v(3.24, 1.7)),
                "L" => (v(-1.5, -0.5), v(3.24, 4.0)),
                _ => (v(-1.0, -0.5), v(6.3, 0.6)),
            };
            let t = 0.15;
            let (lo, hi) = (lo - t, hi + t);
            let q = [o + lo, o + v(hi.x, lo.y), o + hi, o + v(lo.x, hi.y)];
            for i in 0..4 {
                let mut w = Wall::new(g, q[i], q[(i + 1) % 4], 0.3, 2.87);
                w.material = Some(b);
                tx = tx.insert(Element::new(
                    format!("Stena {kind}{i}"),
                    ElementKind::Wall(w),
                ));
            }
            for (lv, hole) in [(g, false), (f, true)] {
                let holes = if !hole {
                    vec![]
                } else {
                    match *kind {
                        "U" => vec![vec![
                            o + v(0.0, -0.49),
                            o + v(3.23, -0.49),
                            o + v(3.23, 1.69),
                            o + v(0.0, 1.69),
                        ]],
                        "L" => vec![vec![
                            o + v(0.0, -0.49),
                            o + v(3.23, -0.49),
                            o + v(3.23, 2.74),
                            o + v(0.0, 2.74),
                        ]],
                        _ => vec![vec![
                            o + v(0.0, -0.49),
                            o + v(4.76, -0.49),
                            o + v(4.76, 0.55),
                            o + v(0.0, 0.55),
                        ]],
                    }
                };
                tx = tx.insert(Element::new(
                    format!("Strop {kind}"),
                    ElementKind::Slab(Slab {
                        layer_edges: vec![],
                        reinforcement: None,
                        slope: None,
                        kind: None,
                        level: lv,
                        boundary: q
                            .iter()
                            .zip([v(-t, -t), v(t, -t), v(t, t), v(-t, t)])
                            .map(|(a, b)| *a + b)
                            .collect(),
                        thickness: 0.25,
                        material: Some(c),
                        top_offset: 0.0,
                        bulges: vec![],
                        assembly: None,
                        holes,
                    }),
                ));
            }
            let mut s = Stair::new(g, o, 0.0);
            s.max_riser = 0.1734;
            s.waist = 0.16;
            s.material = Some(c);
            s.well = 0.2;
            s.to_norm = false;
            match *kind {
                "U" => {
                    s.shape = StairShape::U;
                    s.landing = Some(Landing {
                        after: 9,
                        left: true,
                    });
                }
                "L" => {
                    s.shape = StairShape::L;
                    s.landing = Some(Landing {
                        after: 9,
                        left: true,
                    });
                }
                _ => {}
            }
            tx = tx.insert(Element::new(
                format!("Schodisko {kind}"),
                ElementKind::Stair(s),
            ));
        }
        let mut doc = Document::new();
        doc.commit(tx).unwrap();
        doc.model().clone()
    }

    fn stairs(m: &Model) -> Vec<&Stair> {
        m.iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Stair(s) => Some(s),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_flight_with_its_landing_spans_to_the_wall_behind_it() {
        let m = houses(&["U", "S"]);
        for s in stairs(&m) {
            let st = strips(&m, s).unwrap();
            if s.form() == StairShape::U {
                assert_eq!(st.len(), 2);
                assert_eq!((st[0].part, st[1].part), (Part::Lower, Part::Upper));
                // the landing 1,0 m deep, 2,2 m across, 150 mm in its wall
                assert!((st[0].depth - 1.0).abs() < 1e-6, "{}", st[0].depth);
                assert!((st[0].breadth - 2.2).abs() < 1e-6);
                assert_eq!(st[0].bearing, BEARING);
                assert_eq!(st[0].rests[0], Rest::Ground);
                assert!(matches!(st[0].rests[1], Rest::On { .. }));
                assert!(matches!(st[1].rests[1], Rest::Slab { .. }));
            } else {
                assert_eq!(st.len(), 1);
                assert_eq!(st[0].part, Part::Straight);
            }
        }
    }

    #[test]
    fn the_reactions_are_the_whole_load() {
        let m = houses(&["U", "L", "S"]);
        let l = Loads {
            flight: Load {
                g: 7.0,
                q: Some(3.0),
                s: Some(0.0),
            },
            landing: Load {
                g: 4.0,
                q: Some(3.0),
                s: Some(0.0),
            },
            text: vec![],
        };
        for s in stairs(&m) {
            for st in strips(&m, s).unwrap() {
                let ps = pieces(&st, &l, landing_share(&st, false));
                let r = reactions(&st, &ps);
                let g: f64 = ps.iter().map(|(a, b, p)| (b - a) * p.g).sum();
                assert!((r[0].g + r[1].g - g).abs() < 1e-9);
                assert!(r[0].g > 0.0 && r[1].g > 0.0);
                // no moment over the supports
                let (a, b) = st.span();
                assert!(moment(&st, &ps, a).g.abs() < 1e-9);
                assert!(moment(&st, &ps, b).g.abs() < 1e-6);
            }
        }
    }

    /// With the real tables only: the sample's stair.
    #[test]
    fn the_samples_stair_is_designed_and_weighs_on_the_walls() {
        let Some(t) = tables() else {
            return;
        };
        let s = Settings::default();
        let m = houses(&["U"]);
        let td = statics::take_down(&m, &s, &t);
        let c = check_all(&m, &td, &t, &s);
        assert!(c.missing.is_empty(), "{:?}", c.missing);
        let all = stair_bars(&m, &t, &c, &s);
        let one = c.stairs[0].2.as_ref().unwrap();
        assert!(one.ok());
        // as the sample: seven bars at 150 along the upper flight
        assert_eq!((one.strips[1].count, one.strips[1].spacing), (7, 150.0));
        assert_eq!(all[0].bars.iter().filter(|b| b.at.is_none()).count(), 0);
        assert!(all[0].short.is_empty());
        // every length in steps of 50 mm, no bar out of the concrete
        for b in &all[0].bars {
            assert!((b.length() / 50.0).fract().abs() < 1e-6, "{}", b.key());
        }
        // the walls carry what they did not without the stair
        let sum = |td: &TakeDown| td.walls.iter().map(|w| w.base.g * w.length).sum::<f64>();
        let mut bare = m.clone();
        Transaction::new("no stair")
            .remove_cascade(&m, c.stairs[0].0)
            .apply(&mut bare)
            .unwrap();
        let td0 = statics::take_down(&bare, &s, &t);
        // the landing's ends and the top end, all but the foot
        let r = &td.stairs[0].reactions;
        let goes = r[0][1].g + r[1][0].g + r[1][1].g;
        let more = sum(&td) - sum(&td0);
        assert!((more - goes).abs() < 0.05, "{more} {goes}");
    }

    /// Bars typed by hand that are too few are named.
    #[test]
    fn bars_typed_too_thin_are_named() {
        let Some(t) = tables() else {
            return;
        };
        let s = Settings::default();
        let mut m = houses(&["U"]);
        let td = statics::take_down(&m, &s, &t);
        let c = check_all(&m, &td, &t, &s);
        let mut bars = stair_bars(&m, &t, &c, &s)[0].bars.clone();
        for b in &mut bars {
            b.count = b.count.div_ceil(2);
        }
        let before = m.get(c.stairs[0].0).unwrap().clone();
        let mut e = before.clone();
        let ElementKind::Stair(x) = &mut e.kind else {
            unreachable!()
        };
        x.rebar = Some(rebar::Reinforcement {
            bars,
            ..Default::default()
        });
        Transaction::new("bars")
            .replace(before, e)
            .apply(&mut m)
            .unwrap();
        let own = &stair_bars(&m, &t, &c, &s)[0];
        assert!(own.manual && !own.short.is_empty());
        let p = prep(&m, &td, &t, &s).unwrap();
        assert!(!p.failing().is_empty());
    }
}
