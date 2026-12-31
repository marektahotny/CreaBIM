//! Sunlight in dwellings (preslnenie) by STN 73 4301:2021, 5.2.1 and annex
//! B: how long the sun reaches the check point `P` of every window of the
//! living rooms, whether the room and the dwelling count as sunlit.
//!
//! The day is walked a minute at a time in true solar time at the norm's
//! one latitude; every ray from `P` to the sun that gets out of the
//! opening is tried against the whole model (own wings, balconies, eaves,
//! terrain and whatever stands around it).
//!
//! The norm's figures are the user's licensed copy, read from a parameter
//! file into the project ([`RULES`]); without them nothing is judged.

use creabim_core::fireparams::{number, ParamTable};
use creabim_core::site::SiteForm;
use creabim_core::{levels, polygon, room, ElementId, ElementKind, Model, OpeningKind};
use glam::{DVec2, DVec3};

use crate::scene::SceneItem;

/// The norm's figures by `key`, in the column `value`.
pub const RULES: &str = "sunlight_rules";
/// The tables the check reads.
pub const TABLES: [&str; 1] = [RULES];

/// The figures read from the table; lengths m, angles degrees, times h.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// The latitude taken for the whole country.
    pub latitude: f64,
    /// The sun counts from this height above the horizon.
    pub sun_min: f64,
    /// The least time a day, the least in justified cases and the one
    /// recommended in one room of a dwelling with more living rooms.
    pub hours: f64,
    pub hours_reduced: f64,
    pub hours_advised: f64,
    /// The openings' least share of the room's floor area.
    pub opening_share: f64,
    /// The openings' least size; that of a window leaning more than
    /// `lean` from the upright.
    pub opening_min: f64,
    pub leaning_min: f64,
    pub lean: f64,
    /// Existing buildings: the rays' least angle with the façade, and the
    /// opening's furthest turn from the south.
    pub facade_angle: f64,
    pub from_south: f64,
    /// The rays' widest angle with the normal of glazing not upright.
    pub glazing_angle: f64,
    /// The sunlit living rooms' least share of the living area, and the
    /// depth that counts, in clear heights.
    pub living_share: f64,
    pub depth: f64,
    /// `P` over the opening's bottom and its least height over the floor.
    pub over_sill: f64,
    pub over_floor: f64,
    /// A lone obstacle narrower than this is passed over.
    pub narrow: f64,
}

impl Rules {
    pub fn read(tables: &[ParamTable]) -> Option<Rules> {
        let t = tables.iter().find(|t| t.id == RULES)?;
        let v = |k: &str| number(t.cell(k, "value"));
        let mm = |k: &str| v(k).map(|v| v / 1000.0);
        Some(Rules {
            latitude: v("latitude")?,
            sun_min: v("sun_min")?,
            hours: v("hours")?,
            hours_reduced: v("hours_reduced")?,
            hours_advised: v("hours_advised")?,
            opening_share: v("opening_share")?,
            opening_min: mm("opening_min")?,
            leaning_min: mm("leaning_min")?,
            lean: v("lean")?,
            facade_angle: v("facade_angle")?,
            from_south: v("from_south")?,
            glazing_angle: v("glazing_angle")?,
            living_share: v("living_share")?,
            depth: v("depth")?,
            over_sill: mm("over_sill")?,
            over_floor: mm("over_floor")?,
            narrow: v("narrow")?,
        })
    }
}

/// What is judged.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Setup {
    /// The day: the norm's time holds from 21 March to 22 September, and
    /// 21 March alone mostly decides it.
    pub month: u32,
    pub day: u32,
    /// An existing building, judged by the rays' angle with the façade
    /// instead of the opening's reveal.
    pub existing: bool,
    /// The shorter time of justified cases (historic parts, alterations,
    /// gap sites).
    pub reduced: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            month: 3,
            day: 21,
            existing: false,
            reduced: false,
        }
    }
}

impl Setup {
    /// The days the norm's time holds for: 21 March to 22 September.
    pub fn in_season(&self) -> bool {
        ((3, 21)..=(9, 22)).contains(&(self.month, self.day))
    }

    pub fn need(&self, r: &Rules) -> f64 {
        if self.reduced {
            r.hours_reduced
        } else {
            r.hours
        }
    }
}

/// The sun's declination on a day, degrees (the Fourier series of
/// daylight practice: naught at the equinoxes).
pub fn declination(month: u32, day: u32) -> f64 {
    const BEFORE: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let n = BEFORE[(month.clamp(1, 12) - 1) as usize] + day;
    let j = 360.0 * n as f64 / 365.0;
    let c = |k: f64, a: f64| (k * j + a).to_radians().cos();
    0.3948 - 23.2559 * c(1.0, 9.1) - 0.3915 * c(2.0, 5.4) - 0.1764 * c(3.0, 26.0)
}

/// Where the sun stands at `hour` of true solar time: its azimuth from
/// the south (west positive) and its height, degrees.
pub fn sun_at(latitude: f64, declination: f64, hour: f64) -> (f64, f64) {
    let (f, d) = (latitude.to_radians(), declination.to_radians());
    let w = ((hour - 12.0) * 15.0).to_radians();
    let height = (f.sin() * d.sin() + f.cos() * d.cos() * w.cos()).asin();
    let az = w.sin().atan2(w.cos() * f.sin() - d.tan() * f.cos());
    (az.to_degrees(), height.to_degrees())
}

/// A stretch of the day, hours of true solar time.
pub type Span = (f64, f64);

/// The step the day is walked in: a minute.
const STEP: f64 = 1.0 / 60.0;

/// The spans of the day in which `free` (given the sun's azimuth clockwise
/// from north and its height) lets the sun in, the narrow obstacles passed
/// over; `may` says whether the opening looks at the sun at all.
fn spans(
    rules: &Rules,
    setup: &Setup,
    may: impl Fn(f64, f64) -> bool,
    free: impl Fn(f64, f64) -> bool,
) -> Vec<Span> {
    let decl = declination(setup.month, setup.day);
    #[derive(Clone, Copy, PartialEq)]
    enum S {
        Off,
        Blocked,
        Lit,
    }
    let n = (24.0 / STEP).round() as usize;
    let mut day: Vec<(S, f64)> = (0..n)
        .map(|i| {
            let (az, h) = sun_at(rules.latitude, decl, (i as f64 + 0.5) * STEP);
            let az = az + 180.0;
            let s = if h < rules.sun_min || !may(az, h) {
                S::Off
            } else if free(az, h) {
                S::Lit
            } else {
                S::Blocked
            };
            (s, az)
        })
        .collect();
    let mut i = 0;
    while i < n {
        if day[i].0 != S::Blocked {
            i += 1;
            continue;
        }
        let from = i;
        while i < n && day[i].0 == S::Blocked {
            i += 1;
        }
        let between = from > 0 && day[from - 1].0 == S::Lit && i < n && day[i].0 == S::Lit;
        if between && day[i].1 - day[from - 1].1 < rules.narrow {
            for d in &mut day[from..i] {
                d.0 = S::Lit;
            }
        }
    }
    let mut out: Vec<Span> = vec![];
    for (i, d) in day.iter().enumerate() {
        if d.0 != S::Lit {
            continue;
        }
        let (a, b) = (i as f64 * STEP, (i + 1) as f64 * STEP);
        match out.last_mut() {
            Some(l) if (l.1 - a).abs() < 1e-6 => l.1 = b,
            _ => out.push((a, b)),
        }
    }
    out
}

/// Spans of several windows put together, what overlaps counted once.
fn union(mut all: Vec<Span>) -> Vec<Span> {
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Span> = vec![];
    for s in all {
        match out.last_mut() {
            Some(l) if s.0 <= l.1 + 1e-6 => l.1 = l.1.max(s.1),
            _ => out.push(s),
        }
    }
    out
}

/// The hours in `spans`.
pub fn hours(spans: &[Span]) -> f64 {
    spans.iter().map(|s| s.1 - s.0).sum()
}

/// The triangles that can shade, in a tree of boxes.
struct Shades {
    tris: Vec<([DVec3; 3], ElementId)>,
    nodes: Vec<Node>,
}

struct Node {
    lo: DVec3,
    hi: DVec3,
    /// Its triangles, or for a branch (`count` 0) its children: the next
    /// node and `first`.
    first: usize,
    count: usize,
}

impl Shades {
    /// What of the model casts a shadow: not glass, plants, loose objects
    /// and what is drawn only.
    fn of(model: &Model, scene: &[SceneItem]) -> Self {
        let mut tris = vec![];
        for item in scene {
            if item.ghost || item.finish == Some("Glass") || item.surface[2] < 0.5 {
                continue;
            }
            let casts = model.get(item.id).is_none_or(|e| match &e.kind {
                ElementKind::Object(_) | ElementKind::Room(_) | ElementKind::Sketch(_) => false,
                ElementKind::Site(s) => !matches!(s.form, SiteForm::Plant { .. }),
                _ => true,
            });
            if !casts {
                continue;
            }
            for t in item.mesh.indices.chunks_exact(3) {
                let p = [t[0], t[1], t[2]]
                    .map(|i| glam::Vec3::from(item.mesh.positions[i as usize]).as_dvec3());
                tris.push((p, item.id));
            }
        }
        Self::build(tris)
    }

    fn build(mut tris: Vec<([DVec3; 3], ElementId)>) -> Self {
        let mut nodes = vec![];
        let n = tris.len();
        if n > 0 {
            Self::split(&mut tris, 0, n, &mut nodes);
        }
        Self { tris, nodes }
    }

    fn split(tris: &mut [([DVec3; 3], ElementId)], a: usize, b: usize, nodes: &mut Vec<Node>) {
        let (mut lo, mut hi) = (DVec3::MAX, DVec3::MIN);
        for (t, _) in &tris[a..b] {
            for p in t {
                lo = lo.min(*p);
                hi = hi.max(*p);
            }
        }
        let me = nodes.len();
        nodes.push(Node {
            lo,
            hi,
            first: a,
            count: b - a,
        });
        if b - a <= 8 {
            return;
        }
        let size = hi - lo;
        let axis = if size.x >= size.y && size.x >= size.z {
            0
        } else if size.y >= size.z {
            1
        } else {
            2
        };
        let mid = (a + b) / 2;
        let key = |t: &([DVec3; 3], ElementId)| t.0[0][axis] + t.0[1][axis] + t.0[2][axis];
        tris[a..b].select_nth_unstable_by(mid - a, |x, y| key(x).total_cmp(&key(y)));
        Self::split(tris, a, mid, nodes);
        let right = nodes.len();
        Self::split(tris, mid, b, nodes);
        nodes[me].count = 0;
        nodes[me].first = right;
    }

    /// Does anything but `skip` stand on the ray from `o` along `d`,
    /// within `far`?
    fn hit(&self, o: DVec3, d: DVec3, far: f64, skip: ElementId) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv = d.recip();
        let mut stack = vec![0usize];
        while let Some(i) = stack.pop() {
            let n = &self.nodes[i];
            let (a, b) = ((n.lo - o) * inv, (n.hi - o) * inv);
            let (near, out) = (a.min(b).max_element(), a.max(b).min_element());
            if out < near.max(0.0) - 1e-9 || near > far {
                continue;
            }
            if n.count == 0 {
                stack.push(n.first);
                stack.push(i + 1);
                continue;
            }
            let hit = self.tris[n.first..n.first + n.count]
                .iter()
                .any(|(t, id)| *id != skip && meets(o, d, t).is_some_and(|k| k < far));
            if hit {
                return true;
            }
        }
        false
    }
}

/// How far along `d` from `o` the triangle lies (Möller–Trumbore).
fn meets(o: DVec3, d: DVec3, t: &[DVec3; 3]) -> Option<f64> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = o - t[0];
    let u = s.dot(p) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let k = e2.dot(q) / det;
    (k > 1e-6).then_some(k)
}

/// An opening the sun may come in by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Light {
    id: ElementId,
    pub(crate) level: ElementId,
    form: Form,
    width: f64,
    height: f64,
    /// A point of the room behind it.
    pub(crate) inside: DVec2,
}

impl Light {
    /// The way out of a window in a wall; none for one in a roof.
    pub(crate) fn way_out(&self) -> Option<DVec2> {
        match self.form {
            Form::Wall { out, .. } => Some(out),
            Form::Roof { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    /// In a wall: the middle of its inner face at the floor of the storey,
    /// the way out, the wall's thickness and the opening's bottom over the
    /// floor.
    Wall {
        at: DVec3,
        out: DVec2,
        depth: f64,
        sill: f64,
    },
    /// In a roof: its place's middle of the bottom edge on the window's
    /// plane, up the slope, the way out square to it, how deep under that
    /// plane the inner surface lies, and the floor under it.
    Roof {
        foot: DVec3,
        up: DVec3,
        out: DVec3,
        depth: f64,
        floor: f64,
    },
}

/// The windows and the curtain walls of the model, and its roof windows.
pub(crate) fn lights(model: &Model) -> Vec<Light> {
    let floor = |l: ElementId| model.level(l).map_or(0.0, |l| l.elevation);
    let mut out = vec![];
    for e in model.iter() {
        match &e.kind {
            ElementKind::Opening(o) if o.kind == OpeningKind::Window => {
                let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
                    continue;
                };
                let s = (o.offset + o.width / 2.0).min(w.length());
                let Some(dir) = w.tangent_at(s).try_normalize() else {
                    continue;
                };
                let n = if o.faces_left(w) {
                    dir.perp()
                } else {
                    -dir.perp()
                };
                let inner = w.place(s, 0.0) - n * (w.thickness / 2.0);
                out.push(Light {
                    id: e.id,
                    level: w.level,
                    form: Form::Wall {
                        at: inner.extend(floor(w.level)),
                        out: n,
                        depth: w.thickness,
                        sill: o.sill_from_floor(model),
                    },
                    width: o.width,
                    height: o.height,
                    inside: inner - n * 0.3,
                });
            }
            ElementKind::Wall(w) if w.curtain.is_some() && w.length() > 1e-3 => {
                let s = w.length() / 2.0;
                let Some(dir) = w.tangent_at(s).try_normalize() else {
                    continue;
                };
                // the exterior is the wall's right unless it is flipped
                let n = if w.flip { dir.perp() } else { -dir.perp() };
                let inner = w.place(s, 0.0) - n * (w.thickness / 2.0);
                out.push(Light {
                    id: e.id,
                    level: w.level,
                    form: Form::Wall {
                        at: inner.extend(floor(w.level)),
                        out: n,
                        depth: w.thickness,
                        sill: w.base_offset,
                    },
                    width: w.length(),
                    height: w.height,
                    inside: inner - n * 0.3,
                });
            }
            ElementKind::RoofWindow(w) if !w.is_tunnel() => {
                let Some(p) = creabim_core::roofwindow::place(model, w) else {
                    continue;
                };
                let foot = p.on_plane(p.s0, 0.0, 0.0);
                let cos = p.normal().z;
                let thick = p.plane(p.at) - p.under(p.at);
                out.push(Light {
                    id: e.id,
                    level: w.level,
                    form: Form::Roof {
                        foot,
                        up: p.slope_dir(),
                        out: p.normal(),
                        depth: (thick * cos).max(0.0),
                        floor: floor(w.level),
                    },
                    width: w.width,
                    height: w.length,
                    inside: w.at,
                });
            }
            _ => {}
        }
    }
    out
}

/// One window's sunlight.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowSun {
    pub id: ElementId,
    /// Where it looks, degrees clockwise from the geographic north.
    pub azimuth: f64,
    /// Its check point `P`.
    pub point: DVec3,
    pub area: f64,
    /// Wide and high enough, and (existing buildings) turned near enough
    /// to the south to count.
    pub size: bool,
    pub turned: bool,
    /// When the sun reaches `P`.
    pub spans: Vec<Span>,
}

impl WindowSun {
    pub fn counts(&self) -> bool {
        self.size && self.turned && !self.spans.is_empty()
    }
}

/// One living room's sunlight.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomSun {
    pub id: ElementId,
    /// The dwelling it belongs to (the room's department); empty for a
    /// house of one.
    pub dwelling: String,
    pub area: f64,
    /// What of its area counts as sunlit: not deeper behind the sunlit
    /// windows than the rule's clear heights.
    pub counted: f64,
    /// The openings the sun comes in by, m², and the least there may be.
    pub openings: f64,
    pub openings_need: f64,
    pub windows: Vec<WindowSun>,
    pub spans: Vec<Span>,
    pub sunlit: bool,
}

/// One dwelling's sunlight.
#[derive(Clone, Debug, PartialEq)]
pub struct DwellingSun {
    pub name: String,
    /// The living rooms' area, and the sunlit ones', m².
    pub living: f64,
    pub sunlit: f64,
    pub ok: bool,
    /// The longest time in one of its rooms, h, and its living rooms.
    pub longest: f64,
    pub rooms: usize,
}

/// The whole assessment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sunlight {
    pub rooms: Vec<RoomSun>,
    pub dwellings: Vec<DwellingSun>,
}

/// The sunlight of the model's living rooms and dwellings.
pub fn check(model: &Model, scene: &[SceneItem], rules: &Rules, setup: &Setup) -> Sunlight {
    let north = model.project_info().map_or(0.0, |(_, p)| p.sun_north());
    let shades = Shades::of(model, scene);
    let mut all = lights(model);
    let mut out = Sunlight::default();
    for (id, _, _) in levels::sorted(model) {
        let mut rooms: Vec<(String, RoomSun)> = vec![];
        for e in model.iter() {
            let ElementKind::Room(r) = &e.kind else {
                continue;
            };
            if r.level != id {
                continue;
            }
            let Some(shape) = room::shape(model, e.id) else {
                continue;
            };
            let area = room::net_area(model, r, &shape);
            if !room::counts_as_living(&e.name, r, area) {
                continue;
            }
            let mut mine = vec![];
            all.retain(|l| {
                let here = l.level == id && polygon::contains(&shape.outline, l.inside);
                if here {
                    mine.push(*l);
                }
                !here
            });
            let windows: Vec<(Light, WindowSun)> = mine
                .into_iter()
                .map(|l| (l, window_sun(&l, &shades, north, rules, setup)))
                .collect();
            let lit: Vec<&(Light, WindowSun)> = windows.iter().filter(|w| w.1.counts()).collect();
            let spans = union(lit.iter().flat_map(|w| w.1.spans.clone()).collect());
            let openings = lit.iter().map(|w| w.1.area).fold(0.0, |a, b| a + b);
            let need = area * rules.opening_share;
            let sunlit = hours(&spans) >= setup.need(rules) - STEP / 2.0 && openings >= need - 1e-6;
            let depth = rules.depth * room::height(model, r);
            let share = near_windows(&shape.outline, lit.iter().map(|w| &w.0), depth);
            rooms.push((
                r.number.clone(),
                RoomSun {
                    id: e.id,
                    dwelling: r.department.trim().to_string(),
                    area,
                    counted: if sunlit { area * share } else { 0.0 },
                    openings,
                    openings_need: need,
                    windows: windows.into_iter().map(|w| w.1).collect(),
                    spans,
                    sunlit,
                },
            ));
        }
        rooms.sort_by(|a, b| a.0.cmp(&b.0));
        out.rooms.extend(rooms.into_iter().map(|r| r.1));
    }
    for r in &out.rooms {
        // what is too deep behind the windows of a sunlit room counts in
        // neither area
        let living = if r.sunlit { r.counted } else { r.area };
        let i = out.dwellings.iter().position(|d| d.name == r.dwelling);
        let i = i.unwrap_or_else(|| {
            out.dwellings.push(DwellingSun {
                name: r.dwelling.clone(),
                living: 0.0,
                sunlit: 0.0,
                ok: false,
                longest: 0.0,
                rooms: 0,
            });
            out.dwellings.len() - 1
        });
        let d = &mut out.dwellings[i];
        d.living += living;
        d.sunlit += r.counted;
        d.longest = d.longest.max(hours(&r.spans));
        d.rooms += 1;
    }
    for d in &mut out.dwellings {
        d.ok = d.sunlit > 1e-9 && d.sunlit >= d.living * rules.living_share - 1e-6;
    }
    out
}

/// The assessment as results kept on the rooms and the whole building.
pub fn results(s: &Sunlight, setup: &Setup) -> creabim_core::results::ResultSet {
    use creabim_core::results::{CalcValue as V, ResultSet, Unit};
    let mut out = ResultSet::new(CALC, "Preslnenie", "STN 73 4301").with_settings(setup);
    for r in &s.rooms {
        out.put(
            r.id,
            vec![
                V::text("sunlight_time", "Preslnenie", clock(hours(&r.spans))),
                V::num(
                    "sunlight_openings",
                    "Preslnené otvory",
                    r.openings,
                    Unit::M2,
                ),
                V::flag("sunlit", "Preslnená miestnosť", r.sunlit),
            ],
        );
    }
    let whole: Vec<V> = s
        .dwellings
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let name = match d.name.as_str() {
                "" => "Byt preslnený".to_string(),
                n => format!("Byt preslnený ({n})"),
            };
            V::flag(&format!("dwelling_{i}"), &name, d.ok)
        })
        .collect();
    out.put_system("", whole);
    out
}

/// The key the results are kept under.
pub const CALC: &str = "sunlight";

/// Hours as "3 h 53 min".
pub fn clock(h: f64) -> String {
    let m = (h * 60.0).round() as u32;
    format!("{} h {:02} min", m / 60, m % 60)
}

/// The share of the room no deeper than `depth` behind one of `lights`.
fn near_windows<'a>(outline: &[DVec2], lights: impl Iterator<Item = &'a Light>, depth: f64) -> f64 {
    let faces: Vec<(DVec2, DVec2)> = lights
        .filter_map(|l| match l.form {
            Form::Wall { at, out, .. } => Some((at.truncate(), out)),
            Form::Roof { foot, out, .. } => {
                Some((foot.truncate(), out.truncate().try_normalize()?))
            }
        })
        .collect();
    let (lo, hi) = outline
        .iter()
        .fold((DVec2::MAX, DVec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    const N: usize = 100;
    let (mut all, mut near) = (0usize, 0usize);
    for i in 0..N {
        for j in 0..N {
            let f = DVec2::new(i as f64 + 0.5, j as f64 + 0.5) / N as f64;
            let p = lo + (hi - lo) * f;
            if !polygon::contains(outline, p) {
                continue;
            }
            all += 1;
            near += usize::from(faces.iter().any(|(a, n)| (*a - p).dot(*n) <= depth));
        }
    }
    if all == 0 {
        1.0
    } else {
        near as f64 / all as f64
    }
}

/// The time the sun reaches the check point of one opening.
fn window_sun(l: &Light, shades: &Shades, north: f64, rules: &Rules, setup: &Setup) -> WindowSun {
    // clockwise from the geographic north, which is `north` anticlockwise
    // of the model's y axis
    let toward = |az: f64, h: f64| {
        let a = (north + 90.0 - az).to_radians();
        let h = h.to_radians();
        DVec3::new(a.cos() * h.cos(), a.sin() * h.cos(), h.sin())
    };
    let azimuth = |n: DVec2| (90.0 + north - n.y.atan2(n.x).to_degrees()).rem_euclid(360.0);
    let least = |lean: f64| {
        if lean > rules.lean {
            rules.leaning_min
        } else {
            rules.opening_min
        }
    };
    let turned = |az: f64| {
        !setup.existing || {
            let off = (az - 180.0).abs();
            off <= rules.from_south + 1e-6
        }
    };
    const FAR: f64 = 1e6;
    match l.form {
        Form::Wall {
            at,
            out,
            depth,
            sill,
        } => {
            let az = azimuth(out);
            let up = (sill + rules.over_sill).max(rules.over_floor);
            let mut p = at + DVec3::Z * up;
            let n = out.extend(0.0);
            // under a balcony or in a loggia an existing building is judged
            // in the outer face
            let over = p + n * (depth + 0.3);
            let covered = setup.existing && shades.hit(over, DVec3::Z, 4.0, l.id);
            if covered {
                p += n * depth;
            }
            let deep = if covered { 0.0 } else { depth };
            let head = at.z + sill + l.height;
            let side = out.perp();
            let may = |az: f64, h: f64| {
                let d = toward(az, h);
                let go = d.dot(n);
                if go <= 1e-6 {
                    return false;
                }
                let k = deep / go;
                let clear = p.z + d.z * k <= head + 1e-6;
                if setup.existing {
                    clear && go >= rules.facade_angle.to_radians().sin() - 1e-9
                } else {
                    clear && (d.truncate().dot(side) * k).abs() <= l.width / 2.0 + 1e-6
                }
            };
            let free = |az: f64, h: f64| {
                let d = toward(az, h);
                let k = (deep + 0.02) / d.dot(n);
                !shades.hit(p + d * k, d, FAR, l.id)
            };
            WindowSun {
                id: l.id,
                azimuth: az,
                point: p,
                area: l.width * l.height,
                size: l.width.min(l.height) >= least(0.0) - 1e-6,
                turned: turned(az),
                spans: spans(rules, setup, may, free),
            }
        }
        Form::Roof {
            foot,
            up,
            out,
            depth,
            floor,
        } => {
            let flat = out.truncate().length() < 1e-3;
            let az = if flat { 180.0 } else { azimuth(out.truncate()) };
            let across = out.cross(up);
            // up the slope to the check point's height
            let rise = rules.over_sill.max(floor + rules.over_floor - foot.z);
            let s = if up.z > 1e-3 {
                (rise / up.z).min(l.height - 0.05)
            } else {
                l.height / 2.0
            };
            let p = foot + up * s - out * depth;
            let cos_max = rules.glazing_angle.to_radians().cos();
            let may = |az: f64, h: f64| {
                let d = toward(az, h);
                let go = d.dot(out);
                if go <= cos_max {
                    return false;
                }
                let q = p + d * (depth / go) - foot;
                let (s, t) = (q.dot(up), q.dot(across));
                (0.0..=l.height).contains(&s) && t.abs() <= l.width / 2.0 + 1e-6
            };
            let free = |az: f64, h: f64| {
                let d = toward(az, h);
                // past the frame, its flashing and the roofing beside it
                let k = (depth + 0.3) / d.dot(out);
                !shades.hit(p + d * k, d, FAR, l.id)
            };
            WindowSun {
                id: l.id,
                azimuth: az,
                point: p,
                area: l.width * l.height,
                size: l.width.min(l.height)
                    >= least(out.z.clamp(-1.0, 1.0).asin().to_degrees()) - 1e-6,
                turned: turned(az),
                spans: spans(rules, setup, may, free),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Element, Level, Opening, Transaction, Wall};

    /// Figures shaped as the user's file (the norm's own are licensed and
    /// stay out of the repository).
    fn rules() -> Rules {
        Rules {
            latitude: 48.2,
            sun_min: 14.0,
            hours: 1.25,
            hours_reduced: 0.75,
            hours_advised: 2.5,
            opening_share: 0.1,
            opening_min: 0.8,
            leaning_min: 0.7,
            lean: 12.0,
            facade_angle: 20.0,
            from_south: 110.0,
            glazing_angle: 65.0,
            living_share: 0.3,
            depth: 2.0,
            over_sill: 0.3,
            over_floor: 1.2,
            narrow: 1.0,
        }
    }

    /// A box as twelve triangles.
    fn block(at: DVec2, along: DVec2, size: DVec2, top: f64) -> Vec<([DVec3; 3], ElementId)> {
        let id = ElementId::new();
        let (u, v) = (along * size.x, along.perp() * size.y);
        let c = [at, at + u, at + u + v, at + v];
        let mut out = vec![];
        for i in 0..4 {
            let (a, b) = (c[i], c[(i + 1) % 4]);
            let q = [
                a.extend(-50.0),
                b.extend(-50.0),
                b.extend(top),
                a.extend(top),
            ];
            out.push(([q[0], q[1], q[2]], id));
            out.push(([q[0], q[2], q[3]], id));
        }
        let t = c.map(|p| p.extend(top));
        out.push(([t[0], t[1], t[2]], id));
        out.push(([t[0], t[2], t[3]], id));
        out
    }

    fn south_window() -> Light {
        let id = ElementId::new();
        Light {
            id,
            level: id,
            form: Form::Wall {
                at: DVec3::new(0.0, 0.0, -1.2),
                out: -DVec2::Y,
                depth: 0.4,
                sill: 0.9,
            },
            width: 2.4,
            height: 50.0,
            inside: DVec2::new(0.0, 0.3),
        }
    }

    #[test]
    fn the_sun_stands_in_the_south_at_noon_and_as_high_as_the_latitude_says() {
        assert!(declination(3, 21).abs() < 0.1, "{}", declination(3, 21));
        assert!((declination(6, 21) - 23.44).abs() < 0.05);
        let (az, h) = sun_at(48.2, 0.0, 12.0);
        assert!(az.abs() < 1e-9 && (h - 41.8).abs() < 1e-9);
        // six in the evening of the equinox: due west on the horizon
        let (az, h) = sun_at(48.2, 0.0, 18.0);
        assert!((az - 90.0).abs() < 1e-6 && h.abs() < 1e-6);
    }

    /// STN 73 4301:2021, B.5: a window 2,4 m wide in a reveal of 0,4 m
    /// facing south, two blocks 25 and 35 m above it, read off fig. B.4.
    /// The norm reads 7,85 h, 10,00 to 13,50 h; the morning's start the
    /// reveal gives exactly (7,61 h) where the diagram is read at 7,47 h.
    #[test]
    fn the_norms_own_example_comes_out() {
        let mut t = block(
            DVec2::new(21.7, -35.7),
            DVec2::X,
            DVec2::new(52.3 - 21.7, 35.7 - 20.8),
            25.0,
        );
        let (g, e) = (DVec2::new(-52.6, -13.1), DVec2::new(-14.6, -45.7));
        let dir = (e - g).normalize();
        // its body lies beyond the edge from G to E
        t.extend(block(e, -dir, DVec2::new(g.distance(e), 13.0), 35.0));
        let s = Shades::build(t);
        let w = window_sun(&south_window(), &s, 0.0, &rules(), &Setup::default());
        assert!(w.size && (w.azimuth - 180.0).abs() < 1e-6);
        assert_eq!(w.spans.len(), 2, "{:?}", w.spans);
        let near = |a: f64, b: f64| (a - b).abs() < 0.06;
        assert!(near(w.spans[0].0, 7.61), "{:?}", w.spans);
        assert!(near(w.spans[0].1, 7.85), "{:?}", w.spans);
        assert!(near(w.spans[1].0, 10.0), "{:?}", w.spans);
        assert!(near(w.spans[1].1, 13.5), "{:?}", w.spans);
    }

    #[test]
    fn an_open_window_has_the_sun_as_long_as_its_reveal_or_the_facade_angle_lets_it() {
        let none = Shades::build(vec![]);
        let r = rules();
        let w = window_sun(&south_window(), &none, 0.0, &r, &Setup::default());
        // the reveal cuts at 71,6° either side of the south
        let (az, _) = sun_at(48.2, declination(3, 21), w.spans[0].0);
        assert!((az + 71.57).abs() < 0.4, "{az}");
        // turned with the drawings by a quarter: a window facing east
        let e = window_sun(&south_window(), &none, 90.0, &r, &Setup::default());
        assert!((e.azimuth - 270.0).abs() < 1e-6, "{}", e.azimuth);
        assert!(e.spans[0].0 > 12.0, "{:?}", e.spans);
        // an existing building facing north is not judged at all
        let old = Setup {
            existing: true,
            ..Setup::default()
        };
        assert!(!window_sun(&south_window(), &none, 180.0, &r, &old).turned);
        assert!(window_sun(&south_window(), &none, 90.0, &r, &old).turned);
    }

    #[test]
    fn a_mast_narrower_than_a_degree_is_passed_over_and_a_chimney_is_not() {
        let at = |w: f64| {
            let t = block(
                DVec2::new(-w / 2.0, -20.0),
                DVec2::X,
                DVec2::new(w, 0.1),
                60.0,
            );
            window_sun(
                &south_window(),
                &Shades::build(t),
                0.0,
                &rules(),
                &Setup::default(),
            )
            .spans
            .len()
        };
        assert_eq!(at(0.1), 1);
        assert_eq!(at(1.5), 2);
    }

    /// A house of one room 6 × 5 m, a window in its south wall.
    fn house(window: f64) -> Model {
        let level = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = level.id;
        let c = [(0.0, 0.0), (6.0, 0.0), (6.0, 5.0), (0.0, 5.0)].map(DVec2::from);
        let mut tx = Transaction::new("t").insert(level);
        for i in 0..4 {
            let w = Wall::new(l, c[i], c[(i + 1) % 4], 0.4, 3.0);
            let e = Element::new("W", ElementKind::Wall(w));
            if i == 0 {
                let o: Opening = serde_json::from_value(serde_json::json!({
                    "host": e.id, "kind": "Window", "offset": 2.0,
                    "sill": 0.9, "width": window, "height": 1.5,
                }))
                .unwrap();
                tx = tx
                    .insert(e)
                    .insert(Element::new("O", ElementKind::Opening(o)));
            } else {
                tx = tx.insert(e);
            }
        }
        let r = room::Room::new(l, DVec2::new(3.0, 2.5));
        tx = tx.insert(Element::new("Obývacia izba", ElementKind::Room(r)));
        let mut m = Model::new();
        tx.apply(&mut m).unwrap();
        m
    }

    #[test]
    fn a_room_is_sunlit_by_the_time_and_by_its_windows_share_of_the_floor() {
        let r = rules();
        let run = |m: &Model| check(m, &crate::scene::build_scene(m), &r, &Setup::default());
        let s = run(&house(2.0));
        assert_eq!(s.rooms.len(), 1);
        let one = &s.rooms[0];
        assert_eq!(one.windows.len(), 1);
        assert!((one.windows[0].azimuth - 180.0).abs() < 1e-6);
        assert!((one.openings - 3.0).abs() < 1e-9);
        assert!(one.sunlit && s.dwellings[0].ok, "{one:?}");
        assert!(hours(&one.spans) > 7.0, "{:?}", one.spans);
        // 1,5 m² for a floor of 25,8: too little, though the sun is there
        let s = run(&house(1.0));
        assert!(!s.rooms[0].sunlit && !s.dwellings[0].ok);
        assert!(!s.rooms[0].spans.is_empty());
    }

    /// A neighbour drawn as a mass shades by its roof, not only its walls:
    /// at noon of the equinox the sun stands 41,8° high, so from the check
    /// point (1,2 m up, 0,4 m behind the façade) a ridge 15 m before the
    /// façade cuts it off from 1,2 + 15,2 · tg 41,8° = 14,8 m up.
    #[test]
    fn a_neighbours_ridge_shades_the_window_from_the_height_the_sun_stands_at() {
        let r = rules();
        let noon = |ridge: Option<f64>| {
            let mut m = house(2.0);
            if let Some(ridge) = ridge {
                let mut f = creabim_core::MassForm {
                    wall: 9.0,
                    ..Default::default()
                };
                f.outline = polygon::rectangle(DVec2::new(-20.0, -5.0), DVec2::new(20.0, 5.0));
                f.set_ridge(ridge);
                let o: Vec<DVec2> = f
                    .outline
                    .iter()
                    .map(|p| *p + DVec2::new(3.0, -15.0))
                    .collect();
                let mut mass = f.mass(None, &o, 0.0).unwrap();
                mass.context = true;
                assert!((mass.live_form().unwrap().ridge() - ridge).abs() < 1e-6);
                Transaction::new("n")
                    .insert(Element::new("N", ElementKind::FreeMesh(mass)))
                    .apply(&mut m)
                    .unwrap();
            }
            let s = check(&m, &crate::scene::build_scene(&m), &r, &Setup::default());
            let w = &s.rooms[0].windows[0];
            assert!((w.point.z - 1.2).abs() < 1e-6, "{:?}", w.point);
            w.spans.iter().any(|s| (s.0..s.1).contains(&12.0))
        };
        assert!(noon(None));
        assert!(noon(Some(14.4)));
        assert!(!noon(Some(15.2)));
    }
}
