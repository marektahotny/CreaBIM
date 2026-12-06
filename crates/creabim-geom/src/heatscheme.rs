//! The connection scheme of the plant room (schéma zapojenia kotolne),
//! as George's sample drawings lay it out (VYK_002 Kotolna,
//! S01_VYK_002_SCH, ÚK-2; George 2026-12-04): the heat source with what
//! is built into it, its outdoor unit and the refrigerant set, the hot
//! water cylinder, the manifolds with their circuits and the radiators,
//! and on every pipe the valves, pumps, safety devices and gauges an
//! installer fits, each with its position, product and size, and a
//! legend of the equipment beside it.
//!
//! It is generated from what the model holds, never typed: the units and
//! the manifolds placed, the pipes drawn to them (their systems and
//! sizes), the pumps and valves put on those pipes, the underfloor
//! heating's design and the expansion vessel's calculation. What is
//! drawn on top of the model comes from the makers' documents and is
//! named with its source in the legend:
//! - Midea M thermal Arctic split: the parts built into the indoor unit
//!   (service manual MWAHBT "Arctic Split integrated tank", part 2, 2.2
//!   legend 1–14: plate heat exchanger, flow switch, sensors, automatic
//!   air purge valve, 8 l expansion vessel, pump, 0,3 MPa relief valve,
//!   backup heater, 3-way valve, T5) and the stop valves supplied on
//!   site on its heating outlet and inlet (Engineering Data Book V13,
//!   5 Typical applications, legend "Stop valve (field supplied)"); with
//!   a wall hydrobox and a separate cylinder the motorized 3-way valve
//!   of 5.2; with room valves (the manifold's actuators) the bypass
//!   valve 5.2 asks for.
//! - Dražice OKC: the cold water inlet of a cylinder (operating and
//!   installation manual, connection schemes: U shut-off valve, ZK test
//!   valve, P1 safety valve with check valve, M pressure gauge, V drain
//!   valve), the shut-off valve on the circulation and on the coil's
//!   inlet and outlet, the air vent O over the coil, and the safety
//!   valve's pressure (tables 10 and after).
//!
//! Symbols are those of the office's sheet znaceni_armatur.pdf and of
//! tzb-info (tabulky a výpočty 114, "Grafické značky armatur a uložení
//! potrubí"), as [`crate::valves::symbol`] draws them in the plans, plus
//! the few only a scheme has (safety valve, gauges, vessel, 3-way valve,
//! heat exchanger, heater, cylinder). Drawn on paper, 1 unit = 1 mm,
//! not to scale.

use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem, PlanView};
use creabim_core::catalogue::heat::{self, HeatKind};
use creabim_core::mep::Pipe;
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

const HEAD: f64 = 4.0;
const TEXT: f64 = 2.5;
const SMALL: f64 = 2.0;
const TINY: f64 = 1.7;
/// Half the length of a valve symbol, paper mm.
const SYM: f64 = 1.8;
/// How near a pipe's end must be to a unit's connection to be its, m.
const REACH: f64 = 0.35;

const RED: [f32; 3] = [0.79, 0.16, 0.16];
const BLUE: [f32; 3] = [0.30, 0.43, 0.96];
const GREEN: [f32; 3] = [0.10, 0.62, 0.20];
const BROWN: [f32; 3] = [0.55, 0.35, 0.17];
const ELEC: [f32; 3] = [0.15, 0.15, 0.15];
const INK: [f32; 3] = [0.0, 0.0, 0.0];

fn rgb_of(c: u32) -> [f32; 3] {
    [
        ((c >> 16) & 0xff) as f32 / 255.0,
        ((c >> 8) & 0xff) as f32 / 255.0,
        (c & 0xff) as f32 / 255.0,
    ]
}

fn sys_rgb(code: &str) -> [f32; 3] {
    creabim_core::mep::system(code).map_or(INK, |s| rgb_of(s.color))
}

fn num(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

/// A placed unit of the plant: its element, kind, size, name and the
/// position it is listed under.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub id: ElementId,
    pub kind: HeatKind,
    pub size: u32,
    pub name: String,
    pub pos: String,
    /// Its maker's data for the legend.
    pub params: Vec<(String, String)>,
}

/// A pump placed on a pipe.
#[derive(Clone, Debug, PartialEq)]
pub struct PumpOn {
    pub id: ElementId,
    pub system: String,
    pub name: String,
    pub duty: String,
    /// Its body holds a ball valve and a check valve.
    pub valves: bool,
    pub pos: String,
}

/// One circuit of a manifold.
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub label: String,
    pub radiator: bool,
    pub flow_lmin: f64,
    pub preset: Option<String>,
}

/// A manifold of the underfloor heating with its circuits.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifold {
    pub id: Option<ElementId>,
    pub pos: String,
    pub name: String,
    pub storey: String,
    pub circuits: Vec<Loop>,
    /// The radiators it feeds: code and room.
    pub radiators: Vec<(String, String)>,
    pub feed: Option<String>,
    /// Its mixing set: the pump group's name, placed or chosen.
    pub mixing: Option<String>,
    pub flow_lmin: f64,
}

/// What the scheme draws, read from the model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scheme {
    /// The heat source (an indoor unit or a boiler).
    pub source: Option<Unit>,
    pub outdoor: Option<Unit>,
    /// Hot water cylinders standing apart from the source.
    pub cylinders: Vec<Unit>,
    /// The refrigerant set: liquid and gas tube, insulation, metres.
    pub refrigerant: Option<(String, String, f64, f64)>,
    /// The sizes of the pipes at the source: heating supply and return,
    /// cold water, hot water, circulation.
    pub ukp: Option<String>,
    pub uks: Option<String>,
    pub sv: Option<String>,
    pub tv: Option<String>,
    pub c: Option<String>,
    pub manifolds: Vec<Manifold>,
    pub pumps: Vec<PumpOn>,
    /// The expansion vessel worked out (STN EN 12828 annex D).
    pub vessel: Option<creabim_services::expvessel::Vessel>,
    /// The manifolds' circuits are switched by room valves.
    pub regulation: bool,
    /// Design outside temperature, °C.
    pub te: Option<f64>,
}

impl Scheme {
    /// The hot water is heated in the source itself (a unit with its
    /// tank, a combi boiler).
    pub fn dhw_in_source(&self) -> bool {
        self.source.as_ref().is_some_and(|s| {
            matches!(
                s.kind,
                HeatKind::HpIndoorMideaTank190
                    | HeatKind::HpIndoorMideaTank240
                    | HeatKind::HpIndoorCylinder
                    | HeatKind::BoilerCombi
            )
        })
    }

    /// Anything to draw.
    pub fn is_empty(&self) -> bool {
        self.source.is_none() && self.outdoor.is_none() && self.cylinders.is_empty()
    }
}

/// The size of a pipe as the drawings write it, `40x3,5i`.
fn size_of(p: &Pipe) -> String {
    crate::wateraxo::size_text(p)
}

/// The pipe of `system` that reaches the unit `e`: one whose end lies at
/// one of its connections of that system, else the nearest end of that
/// system close to the unit.
fn pipe_at<'a>(model: &'a Model, e: &creabim_core::Element, system: &str) -> Option<&'a Pipe> {
    let ElementKind::Object(o) = &e.kind else {
        return None;
    };
    let ports: Vec<glam::DVec3> = creabim_core::fixture::connectors(model, e)
        .into_iter()
        .filter(|c| format!("{:?}", c.kind) == system)
        .map(|c| c.at)
        .collect();
    let centre = o.to_plan(DVec2::ZERO);
    let mut best: Option<(f64, &Pipe)> = None;
    for x in model.iter() {
        let ElementKind::Pipe(p) = &x.kind else {
            continue;
        };
        if p.system != system || p.level != o.level || p.length() < 1e-6 {
            continue;
        }
        for end in [p.start, p.end] {
            let d = if ports.is_empty() {
                end.truncate().distance(centre)
            } else {
                ports
                    .iter()
                    .map(|q| q.distance(end))
                    .fold(f64::MAX, f64::min)
            };
            if d < best.map_or(f64::MAX, |b| b.0) {
                best = Some((d, p));
            }
        }
    }
    let limit = if ports.is_empty() { 1.0 } else { REACH };
    best.filter(|b| b.0 <= limit).map(|b| b.1)
}

/// The scheme of the model, worked out once per revision (the sheet
/// redraws every frame).
pub fn scheme(model: &Model) -> Scheme {
    static LAST: std::sync::Mutex<Option<(u64, Scheme)>> = std::sync::Mutex::new(None);
    let rev = model.revision();
    if rev != 0 {
        if let Some((r, s)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if *r == rev {
                return s.clone();
            }
        }
    }
    let s = scheme_now(model);
    if rev != 0 {
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((rev, s.clone()));
    }
    s
}

fn scheme_now(model: &Model) -> Scheme {
    use creabim_services::{circpump, expvessel, floorheat};
    let mut s = Scheme::default();
    let marks = creabim_core::marks::object_marks(model);
    let mut source_el = None;
    for e in model.iter() {
        if !matches!(e.kind, ElementKind::Object(_)) {
            continue;
        }
        let Some(t) = creabim_core::objects::type_of(model, e) else {
            continue;
        };
        let Some((kind, size)) = t.catalogue.as_deref().and_then(heat::of_key) else {
            continue;
        };
        let u = heat::describe(kind, size);
        let mark = creabim_core::marks::manual(e)
            .map(str::to_string)
            .or_else(|| {
                e.of_type
                    .as_ref()
                    .and_then(|r| marks.get(&r.id))
                    .filter(|m| !m.is_empty())
                    .cloned()
            });
        let unit = |pos: &str| Unit {
            id: e.id,
            kind,
            size,
            name: u.name.clone(),
            pos: mark.clone().unwrap_or_else(|| pos.to_string()),
            params: u.params.clone(),
        };
        match kind {
            HeatKind::HpOutdoor | HeatKind::HpOutdoorMidea => {
                if s.outdoor.is_none() {
                    s.outdoor = Some(unit("1b"));
                }
            }
            HeatKind::Cylinder => {
                let n = s.cylinders.len() + 2;
                s.cylinders.push(unit(&n.to_string()));
            }
            _ => {
                if s.source.is_none() {
                    s.source = Some(unit("1a"));
                    source_el = Some(e);
                }
            }
        }
    }
    // the pipes at the source
    if let Some(e) = source_el {
        let at = |sys: &str| pipe_at(model, e, sys).map(size_of);
        s.ukp = at("UKP");
        s.uks = at("UKS");
        s.sv = at("SV");
        s.tv = at("TV");
        s.c = at("C");
    }
    // the refrigerant set: its tubes, insulation and length
    let ch: Vec<&Pipe> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if p.system == "CH" => Some(p),
            _ => None,
        })
        .collect();
    if let Some(p) = ch.first() {
        let (liquid, gas) = creabim_services::refrigerant::tubes(p);
        let len: f64 = ch.iter().map(|p| p.length()).sum();
        let tube = |t: &creabim_services::refrigerant::Tube| {
            format!("Cu {}x{} ({})", num(t.d, 2), num(t.wall, 1), t.inch)
        };
        s.refrigerant = Some((
            tube(liquid),
            tube(gas),
            creabim_core::mep::refrigerant_insulation_mm(gas.d),
            len,
        ));
    }
    // the pumps placed on pipes
    let mut n_pump = 0;
    for e in model.iter() {
        let ElementKind::Valve(v) = &e.kind else {
            continue;
        };
        if v.kind != "cerpadlo" {
            continue;
        }
        let Some(ElementKind::Pipe(p)) = model.get(v.pipe).map(|x| &x.kind) else {
            continue;
        };
        let product = v.product.as_deref().and_then(circpump::by_id);
        let mut duty = vec![];
        if let Some(q) = v.flow_m3h {
            duty.push(format!("Q = {} m³/h", num(q, 2)));
        }
        if let Some(h) = v.head_m {
            duty.push(format!("H = {} m", num(h, 2)));
        }
        n_pump += 1;
        s.pumps.push(PumpOn {
            id: e.id,
            system: p.system.clone(),
            name: product.map_or_else(|| e.name.clone(), |c| c.full_name()),
            duty: duty.join(", "),
            valves: product.is_some_and(|c| c.valves),
            pos: format!("OČ{n_pump}"),
        });
    }
    // the underfloor heating's manifolds and circuits
    let o = floorheat::heat_opts(model);
    s.te = Some(o.te);
    if model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.ufh.is_some()))
    {
        let fs: floorheat::Settings =
            creabim_core::results::settings_of(model, "floorheat").unwrap_or_default();
        let d = floorheat::design(model, &o, &fs);
        s.regulation = d.regulation;
        for (i, m) in d.manifolds.iter().enumerate() {
            let el = m.element.and_then(|id| model.get(id));
            let name = el.map_or_else(
                || {
                    format!(
                        "Rozdeľovač {} {}",
                        m.config.range.label(),
                        m.config.code().unwrap_or_default()
                    )
                },
                |e| e.name.clone(),
            );
            let pos = el
                .and_then(|e| {
                    creabim_core::marks::manual(e)
                        .map(str::to_string)
                        .or_else(|| {
                            e.of_type
                                .as_ref()
                                .and_then(|r| marks.get(&r.id))
                                .filter(|m| !m.is_empty())
                                .cloned()
                        })
                })
                .unwrap_or_else(|| format!("RZ{}", i + 1));
            let storey = model
                .get(m.level)
                .map(|l| creabim_core::words::tr(&l.name))
                .unwrap_or_default();
            let mut radiators = vec![];
            for r in &m.radiators {
                let code = model
                    .get(r.id)
                    .and_then(|e| creabim_core::objects::type_of(model, e))
                    .and_then(|t| t.catalogue.as_deref())
                    .and_then(creabim_core::catalogue::radiators::Heater::of_key)
                    .map(|h| crate::annotate::radiator_code(&h))
                    .unwrap_or_default();
                radiators.push((code, r.room.clone()));
            }
            let mixing = if m.mixing_placed {
                s.pumps
                    .iter()
                    .find(|p| p.system == "UKP")
                    .map(|p| p.name.clone())
            } else if m.config.mixing {
                m.mixing_pump.map(|p| p.full_name())
            } else {
                None
            };
            s.manifolds.push(Manifold {
                id: m.element,
                pos,
                name,
                storey,
                circuits: m
                    .circuits
                    .iter()
                    .map(|c| Loop {
                        label: c.label.clone(),
                        radiator: c.radiator,
                        flow_lmin: c.flow_lmin(),
                        preset: c.preset.map(|p| p.replace('.', ",")),
                    })
                    .collect(),
                radiators,
                feed: m.feed.as_ref().map(|f| {
                    let n = |v: f64| {
                        if (v - v.round()).abs() < 0.05 {
                            format!("{v:.0}")
                        } else {
                            num(v, 1)
                        }
                    };
                    format!(
                        "{}x{}",
                        n(f.pipe.outer_mm),
                        n((f.pipe.outer_mm - f.pipe.inner_mm) / 2.0)
                    )
                }),
                mixing,
                flow_lmin: m.flow_ls * 60.0,
            });
        }
    }
    // the expansion vessel as its window last worked it out
    if s.source.is_some() {
        let es: expvessel::Settings =
            creabim_core::results::settings_of(model, "expvessel").unwrap_or_default();
        s.vessel = Some(expvessel::design(model, &es));
    }
    s
}

/// The items of the drawing, with the helpers that draw them.
struct Draw {
    view: ElementId,
    items: Vec<PlanItem>,
}

/// A point given down from the top (screen-like), as paper wants it.
fn p(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, -y)
}

impl Draw {
    fn ink(&mut self, a: DVec2, b: DVec2) {
        self.items.push(PlanItem::Line {
            id: self.view,
            pen: Pen::Projection,
            a,
            b,
        });
    }

    fn fine(&mut self, a: DVec2, b: DVec2) {
        self.items.push(PlanItem::Line {
            id: self.view,
            pen: Pen::Fine,
            a,
            b,
        });
    }

    fn rect(&mut self, lo: DVec2, hi: DVec2) {
        let (a, b, c, d) = (lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y));
        self.ink(a, b);
        self.ink(b, c);
        self.ink(c, d);
        self.ink(d, a);
    }

    fn circle(&mut self, c: DVec2, r: f64) {
        self.items.push(PlanItem::Arc {
            id: self.view,
            pen: Pen::Projection,
            center: c,
            radius: r,
            start: 0.0,
            end: std::f64::consts::TAU,
        });
    }

    fn fill(&mut self, points: Vec<DVec2>, rgb: [f32; 3]) {
        self.items.push(PlanItem::Shade {
            id: self.view,
            points,
            rgb,
        });
    }

    fn text_rgb(&mut self, at: DVec2, t: &str, size: f64, align: Anchor, rgb: Option<[f32; 3]>) {
        self.items.push(PlanItem::Text {
            id: self.view,
            at,
            text: t.to_string(),
            size,
            align,
            mm: 1.0,
            rgb,
            bold: false,
        });
    }

    fn text(&mut self, at: DVec2, t: &str, size: f64, align: Anchor) {
        self.text_rgb(at, t, size, align, None);
    }

    fn bold(&mut self, at: DVec2, t: &str, size: f64) {
        self.items.push(PlanItem::Text {
            id: self.view,
            at,
            text: t.to_string(),
            size,
            align: Anchor::Start,
            mm: 1.0,
            rgb: None,
            bold: true,
        });
    }

    /// A pipe from `a` to `b` in its colour, solid or dashed (a return).
    fn pipe(&mut self, a: DVec2, b: DVec2, rgb: [f32; 3], pattern: Option<&[f64]>) {
        for (x, y) in crate::wateraxo::dash(a, b, pattern) {
            self.items.push(PlanItem::Curve {
                id: self.view,
                points: vec![x, y],
                rgb,
                dashed: false,
                width: 0.35,
            });
        }
    }

    /// A run through the points.
    fn run(&mut self, pts: &[DVec2], rgb: [f32; 3], pattern: Option<&[f64]>) {
        for w in pts.windows(2) {
            self.pipe(w[0], w[1], rgb, pattern);
        }
    }

    /// The flow's arrow on a pipe at `c`, pointing along `u`.
    fn arrow(&mut self, c: DVec2, u: DVec2, rgb: [f32; 3]) {
        let n = u.perp();
        self.fill(
            vec![c + u * 1.2, c - u * 1.0 + n * 0.8, c - u * 1.0 - n * 0.8],
            rgb,
        );
    }

    /// A valve or fitting of the plans' kinds at `c` on a pipe along `u`.
    fn symbol(&mut self, kind: &str, c: DVec2, u: DVec2) {
        let s = crate::valves::symbol(kind, c, u, SYM);
        for [a, b] in s.segs {
            self.ink(a, b);
        }
        for f in s.fills {
            self.fill(f, INK);
        }
        for (center, r) in s.circles {
            self.circle(center, r);
        }
    }

    /// A white gap under a symbol so the pipe does not show through it.
    fn blank(&mut self, c: DVec2, u: DVec2, half: f64) {
        let n = u.perp();
        self.fill(
            vec![
                c - u * half - n * 0.4,
                c + u * half - n * 0.4,
                c + u * half + n * 0.4,
                c - u * half + n * 0.4,
            ],
            [1.0, 1.0, 1.0],
        );
    }

    /// A gauge (M) or a thermometer (T) on a stub off the pipe at `c`,
    /// towards `up`.
    fn gauge(&mut self, c: DVec2, up: DVec2, letter: &str) {
        let top = c + up * 4.0;
        self.ink(c, top);
        let r = 1.6;
        self.circle(top + up * r, r);
        self.text(
            top + up * r - DVec2::new(0.0, 0.7),
            letter,
            TINY,
            Anchor::Middle,
        );
    }

    /// A straight safety valve on a stub off the pipe at `c` (a bow tie
    /// across the stub, its spring beside it) and its discharge.
    fn safety(&mut self, c: DVec2, up: DVec2) -> DVec2 {
        let mid = c + up * 5.0;
        self.ink(c, mid - up * SYM);
        self.symbol("uzaver", mid, up);
        // the spring: a zigzag off the valve's side
        let n = up.perp();
        let mut q = mid + n * 1.2;
        for k in 0..4 {
            let side = if k % 2 == 0 { 0.6 } else { -0.6 };
            let r = mid + n * (1.9 + 0.7 * k as f64) + up * side;
            self.ink(q, r);
            q = r;
        }
        mid + up * SYM
    }

    /// A membrane expansion vessel on a stub off the pipe at `c`.
    fn vessel(&mut self, c: DVec2, down: DVec2, text: &str) {
        let bot = c + down * 4.0;
        self.ink(c, bot);
        let r = 3.0;
        let centre = bot + down * r;
        self.circle(centre, r);
        let n = down.perp();
        self.ink(centre - n * r, centre + n * r);
        self.text(
            centre + DVec2::new(r + 1.0, -0.8),
            text,
            SMALL,
            Anchor::Start,
        );
    }

    /// A 3-way valve at `c` on a pipe along `u`, its third way to `side`.
    fn three_way(&mut self, c: DVec2, u: DVec2, side: DVec2) {
        self.symbol("uzaver", c, u);
        let w = SYM * 0.7;
        let tip = c;
        let base = c + side * SYM * 1.2;
        let n = side.perp();
        self.ink(tip, base + n * w);
        self.ink(base + n * w, base - n * w);
        self.ink(base - n * w, tip);
    }

    /// A plate heat exchanger: a box crossed corner to corner.
    fn exchanger(&mut self, lo: DVec2, hi: DVec2) {
        self.rect(lo, hi);
        self.ink(DVec2::new(lo.x, hi.y), DVec2::new(hi.x, lo.y));
    }

    /// An electric heater: a box with a zigzag down it.
    fn heater(&mut self, lo: DVec2, hi: DVec2) {
        self.rect(lo, hi);
        let w = hi.x - lo.x;
        let steps = 4;
        let h = (hi.y - lo.y) / steps as f64;
        let mut q = DVec2::new(lo.x + w * 0.5, hi.y);
        for k in 0..steps {
            let x = if k % 2 == 0 {
                lo.x + w * 0.2
            } else {
                lo.x + w * 0.8
            };
            let r = DVec2::new(x, hi.y - h * (k as f64 + 0.5));
            self.ink(q, r);
            q = r;
        }
        self.ink(q, DVec2::new(lo.x + w * 0.5, lo.y));
    }

    /// A coil in a cylinder: a zigzag between `top` and `bottom`.
    fn coil(&mut self, top: DVec2, bottom: DVec2, w: f64) {
        let turns = 6;
        let h = (top.y - bottom.y) / turns as f64;
        let mut q = top;
        for k in 0..turns {
            let x = if k % 2 == 0 { top.x + w } else { top.x };
            let r = DVec2::new(x, top.y - h * (k as f64 + 1.0));
            self.ink(q, r);
            q = r;
        }
    }
}

/// The legend's rows: position, name and data, pieces.
type Row = (String, String, String);

/// The drawing of the view `view`, named `title`.
pub fn drawing(view: ElementId, title: &str, model: &Model) -> PlanView {
    let s = scheme(model);
    let mut d = Draw {
        view,
        items: vec![],
    };
    d.bold(p(0.0, -6.0), &title.to_uppercase(), HEAD + 0.8);
    if s.is_empty() {
        d.text(
            p(0.0, 4.0),
            "V modeli nie je osadený zdroj tepla ani zásobník TV (Katalóg → Vykurovanie).",
            TEXT,
            Anchor::Start,
        );
        return PlanView { items: d.items };
    }
    // the heading: the source with its output, then what it serves
    let mut rows: Vec<Row> = vec![];
    if let Some(u) = &s.source {
        let kw = s
            .outdoor
            .as_ref()
            .and_then(|o| o.params.iter().find(|p| p.0 == "Tepelný výkon A7/W35"))
            .or_else(|| u.params.iter().find(|p| p.0.starts_with("Tepelný výkon")))
            .map(|p| format!(", {} A7/W35", p.1))
            .unwrap_or_default();
        let mut head = u.name.clone();
        if let Some(o) = &s.outdoor {
            head = format!("{head} + {}", o.name);
        }
        d.bold(p(0.0, 2.0), &format!("{head}{kw}"), TEXT + 0.4);
    }
    let mut serves = vec!["VYKUROVANIE"];
    if !s.manifolds.is_empty() {
        serves.push("PODLAHOVÉ OKRUHY");
    }
    if s.manifolds.iter().any(|m| !m.radiators.is_empty()) {
        serves.push("VYKUROVACIE TELESÁ");
    }
    if s.dhw_in_source() || !s.cylinders.is_empty() || s.sv.is_some() {
        serves.push("PRÍPRAVA TV");
    }
    d.text(p(0.0, 8.0), &serves.join(" – "), TEXT, Anchor::Start);
    // the heading runs long: the legend may stand under its end
    let heading = d.items.len();

    // where things stand on the paper (mm, down from the top)
    let top = 26.0;
    let (ux0, ux1) = (104.0, 162.0);
    let tank = s.dhw_in_source();
    let uy0 = top + 14.0;
    let uy1 = if tank { top + 150.0 } else { top + 92.0 };
    // the heating's supply and return at the top of the unit
    let y_sup = top + 2.0;
    let y_ret = top + 9.0;
    let x_sup = ux1 - 18.0;
    let x_ret = ux1 - 8.0;
    let ret_pat: &[f64] = &[3.0, 1.5];

    // its row goes after the units' and the pipes' equipment
    let mut thermostat: Option<Row> = None;
    if let Some(u) = &s.source {
        d.rect(p(ux0, uy0), p(ux1, uy1));
        d.bold(p(ux0 + 1.5, uy0 + 5.0), &u.pos, TEXT + 0.6);
        let short = u
            .name
            .split(" – ")
            .next()
            .unwrap_or(&u.name)
            .replace("Midea M thermal Arctic ", "Midea ");
        d.text(p(ux0 + 14.0, uy1 + 6.0), &short, TEXT, Anchor::Start);
        rows.push(unit_row(u));
        if u.kind.is_midea() {
            midea_inside(&mut d, u, (ux0, uy0, ux1, uy1), x_sup, x_ret, &mut rows);
        } else {
            // the maker's data of a unit we hold no inside of
            let mut y = uy0 + 12.0;
            for (k, v) in heat::legend_params(&heat::describe(u.kind, u.size))
                .iter()
                .take(10)
            {
                d.text(p(ux0 + 2.0, y), &format!("{k}: {v}"), TINY, Anchor::Start);
                y += 3.2;
            }
        }
        // out of the unit's top up to the field pipes (George
        // 2026-12-05: the supply and the return were not joined)
        d.run(&[p(x_sup, uy0), p(x_sup, y_sup)], RED, None);
        d.run(&[p(x_ret, uy0), p(x_ret, y_ret)], BLUE, Some(ret_pat));
        // the room thermostat on the unit's terminals HT/COM (CN31,
        // Midea service manual, part 4, 2.2: "Control port for room
        // thermostat"), in the reference room (George 2026-12-05)
        if u.kind.is_midea() {
            let (tx0, ty0) = (ux0 - 36.0, uy0 + 26.0);
            d.rect(p(tx0, ty0), p(tx0 + 14.0, ty0 + 8.0));
            d.bold(p(tx0 + 3.6, ty0 + 5.6), "PT", TEXT);
            d.pipe(p(tx0 + 14.0, ty0 + 4.0), p(ux0, ty0 + 4.0), ELEC, None);
            d.text(p(tx0 + 16.0, ty0 + 2.6), "HT/COM", TINY, Anchor::Start);
            d.text(
                p(tx0, ty0 + 11.5),
                "priestorový termostat",
                TINY,
                Anchor::Start,
            );
            thermostat = Some((
                "PT".into(),
                format!("Priestorový termostat v referenčnej miestnosti (dodávka stavby), pripojený na svorky HT/COM (CN31) vnútornej jednotky {} (Midea, servisný manuál, časť 4, 2.2)", u.pos),
                "1".into(),
            ));
        }
    }

    // the outdoor unit and its refrigerant set
    if let Some(o) = &s.outdoor {
        let (ox0, oy0, ox1, oy1) = (2.0, uy0 + 44.0, 50.0, uy0 + 84.0);
        d.rect(p(ox0, oy0), p(ox1, oy1));
        d.circle(p(ox0 + 17.0, (oy0 + oy1) / 2.0), 13.0);
        d.circle(p(ox0 + 17.0, (oy0 + oy1) / 2.0), 3.0);
        d.ink(p(ox1 - 12.0, oy0), p(ox1 - 12.0, oy1));
        d.bold(p(ox0, oy0 - 11.0), &o.pos, TEXT + 0.6);
        let short = o
            .name
            .split(" – ")
            .next()
            .unwrap_or(&o.name)
            .replace("Midea M thermal Arctic ", "Midea ");
        d.text(p(ox0, oy0 - 4.0), &short, TEXT, Anchor::Start);
        rows.push(unit_row(o));
        // its outdoor temperature sensor, built in (Midea service manual,
        // part 2, 2.1, legend 12): the weather the control follows
        if o.kind == HeatKind::HpOutdoorMidea {
            let c = p(ox1 - 6.0, oy0 + 30.0);
            d.circle(c, 1.6);
            d.ink(c + DVec2::new(0.0, 1.6), c + DVec2::new(0.0, 4.0));
            d.text(c + DVec2::new(0.0, 8.0), "T4", TINY, Anchor::Middle);
            rows.push((
                "T4".into(),
                format!("Snímač vonkajšej teploty T4 – súčasť vonkajšej jednotky {} (Midea, servisný manuál, časť 2, 2.1, poz. 12), regulácia podľa vonkajšej teploty", o.pos),
                "–".into(),
            ));
        }
        // the set: gas and liquid tube to the indoor unit's left side
        let ch = sys_rgb("CH");
        let ya = oy0 + 12.0;
        let yb = oy0 + 20.0;
        d.pipe(p(ox1, ya), p(ux0, ya), ch, None);
        d.pipe(p(ox1, yb), p(ux0, yb), ch, Some(&[3.0, 1.5]));
        if let Some((liquid, gas, iz, len)) = &s.refrigerant {
            d.text_rgb(
                p(ox1 + 2.0, ya - 1.0),
                &format!("{gas} plyn, iz. {iz:.0} mm"),
                TINY,
                Anchor::Start,
                Some(ch),
            );
            d.text_rgb(
                p(ox1 + 2.0, yb + 3.0),
                &format!("{liquid} kvapalina"),
                TINY,
                Anchor::Start,
                Some(ch),
            );
            d.text_rgb(
                p(ox1 + 2.0, yb + 6.0),
                &format!("trasa {} m + kábel P, Q, E", num(*len, 1)),
                TINY,
                Anchor::Start,
                Some(ch),
            );
            rows.push((
                "CH".into(),
                format!(
                    "Chladivová sada: {gas} plyn + {liquid} kvapalina, izolácia hr. min. {iz:.0} mm, komunikačný kábel 3-žilový tienený (Midea)"
                ),
                format!("{} m", num(*len, 1)),
            ));
        } else {
            d.text(
                p(ox1 + 2.0, yb + 4.0),
                "chladivová sada – nenakreslená v modeli",
                TINY,
                Anchor::Start,
            );
        }
        // its condensate: down out of its base
        let k = sys_rgb("K");
        let cx = ox0 + 30.0;
        d.pipe(p(cx, oy1), p(cx, oy1 + 12.0), k, Some(&[3.0, 1.5]));
        d.arrow(p(cx, oy1 + 12.0), DVec2::new(0.0, -1.0), k);
        d.text(
            p(cx + 2.0, oy1 + 10.0),
            "odvod kondenzátu (projekt ZTI)",
            TINY,
            Anchor::Start,
        );
    }

    // the heating out to the manifolds
    let mx = ux1 + 72.0;
    let mut legend_y = top;
    if s.source.is_some() {
        let mut y_m = y_sup;
        let field_x = ux1 + 10.0;
        // the stop valves Midea puts in every application, and what the
        // model holds on the supply
        d.pipe(p(x_sup, y_sup), p(mx, y_sup), RED, None);
        d.pipe(p(x_ret, y_ret), p(mx, y_ret), BLUE, Some(ret_pat));
        for (y, x) in [(y_sup, field_x), (y_ret, field_x)] {
            d.blank(p(x, y), DVec2::X, SYM);
            d.symbol("uzaver", p(x, y), DVec2::X);
        }
        d.text(p(field_x, y_sup - 3.0), "GU", TINY, Anchor::Middle);
        d.arrow(p(field_x + 12.0, y_sup), DVec2::X, RED);
        d.arrow(p(field_x + 12.0, y_ret), -DVec2::X, BLUE);
        if let Some(z) = &s.ukp {
            d.text_rgb(
                p(field_x + 22.0, y_sup - 1.0),
                &format!("UKP {z}"),
                TINY,
                Anchor::Start,
                Some(RED),
            );
        }
        if let Some(z) = &s.uks {
            d.text_rgb(
                p(field_x + 22.0, y_ret + 3.0),
                &format!("UKS {z}"),
                TINY,
                Anchor::Start,
                Some(BLUE),
            );
        }
        rows.push((
            "GU".into(),
            "Guľový uzáver na výstupe a vstupe vykurovacej vody zdroja (Midea: stop valve, dodávka stavby)".into(),
            "2".into(),
        ));
        // filling and draining the heating at the source: the filling
        // unit off the return, fed from the cold water, with a ball valve
        // before it and a drain cock on the way
        {
            let xf = x_ret + 10.0;
            let jn = p(xf, y_ret);
            d.fill(
                (0..12)
                    .map(|i| {
                        let a = i as f64 / 12.0 * std::f64::consts::TAU;
                        jn + DVec2::new(a.cos(), a.sin()) * 0.7
                    })
                    .collect(),
                INK,
            );
            let yb = y_ret + 34.0;
            d.pipe(jn, p(xf, yb), BLUE, Some(ret_pat));
            let gv = p(xf, y_ret + 7.0);
            d.blank(gv, DVec2::Y, SYM);
            d.symbol("uzaver", gv, DVec2::Y);
            // the drain cock on a short stub to the right
            let yd = y_ret + 13.0;
            d.ink(p(xf, yd), p(xf + 6.0, yd));
            d.ink(p(xf + 6.0, yd), p(xf + 6.0, yd + 3.0));
            d.symbol("vypustenie", p(xf + 6.0, yd + 3.0 + SYM), -DVec2::Y);
            d.text(p(xf + 8.5, yd + 5.0), "V1", TINY, Anchor::Start);
            // the filling unit: reducing valve and backflow preventer
            let rv = p(xf, y_ret + 21.0);
            d.blank(rv, DVec2::Y, SYM);
            d.symbol("redukcny", rv, -DVec2::Y);
            let bf = p(xf, y_ret + 28.0);
            d.blank(bf, DVec2::Y, SYM);
            d.symbol("spatna", bf, -DVec2::Y);
            d.text(p(xf - 3.0, y_ret + 25.0), "NZ", TINY, Anchor::End);
            // fed from the cold water
            let sv = sys_rgb("SV");
            let pat_sv = creabim_core::mep::system("SV").and_then(|x| x.dashes());
            d.pipe(p(xf, yb), p(xf + 26.0, yb), sv, pat_sv.as_deref());
            d.arrow(p(xf + 6.0, yb), -DVec2::X, sv);
            d.text_rgb(
                p(xf + 28.0, yb + 0.8),
                "SV ← zo studenej vody",
                TINY,
                Anchor::Start,
                Some(sv),
            );
            let fill = s
                .vessel
                .as_ref()
                .map(|v| {
                    format!(
                        ", nastaviť na plniaci tlak {} bar",
                        num(v.p_fil.max(v.p_ini), 2)
                    )
                })
                .unwrap_or_default();
            rows.push((
                "NZ".into(),
                format!(
                    "Napúšťacia zostava Caleffi 573001 G 1/2\" – automatická napúšťacia jednotka s oddeľovačom CAa (EN 14367) a uzáverom, rozsah 0,2–4 bar, max. 10 bar, 5–65 °C{fill}; pred ňou guľový uzáver. Pri vode s prísadami (inhibítor, nemrznúca zmes) oddeľovač typu BA, napr. Resideo NK300S-1/2A"
                ),
                "1".into(),
            ));
            rows.push((
                "V1".into(),
                "Vypúšťací guľový kohút s hadicovou prípojkou HERZ 2512 01, DN 15, PN 10, max. 110 °C – vypúšťanie okruhu zdroja".into(),
                "1".into(),
            ));
        }
        // a heating pump on the supply
        for pm in s.pumps.iter().filter(|x| x.system == "UKP") {
            let c = p(field_x + 32.0, y_sup);
            d.blank(c, DVec2::X, SYM * 1.4);
            d.symbol("cerpadlo", c, DVec2::X);
            d.text(c + DVec2::new(0.0, 3.0), &pm.pos, TINY, Anchor::Middle);
            rows.push(pump_row(pm));
        }
        // the bypass Midea asks for when room valves can shut the
        // circuits (Data Book 5.2)
        if s.regulation {
            let x = mx - 14.0;
            d.ink(p(x, y_sup), p(x, y_ret));
            d.blank(p(x, (y_sup + y_ret) / 2.0), DVec2::Y, SYM);
            d.symbol("redukcny", p(x, (y_sup + y_ret) / 2.0), -DVec2::Y);
            d.text(p(x + 3.0, y_ret + 4.0), "PRV", TINY, Anchor::Start);
            rows.push((
                "PRV".into(),
                "Prepúšťací (bypass) ventil medzi prívodom a spiatočkou – Midea, Data Book 5.2 pri regulácii okruhov ventilmi; typ a nastavenie doplní projektant".into(),
                "1".into(),
            ));
        }
        // the manifolds, one under the other
        for (i, m) in s.manifolds.iter().enumerate() {
            let y0 = y_sup - 6.0 + i as f64 * 70.0;
            let (bx0, bx1) = (mx, mx + 46.0);
            let by1 = y0 + 20.0;
            if i > 0 {
                d.pipe(p(mx - 6.0, y_m), p(mx - 6.0, y0 + 8.0), RED, None);
                d.pipe(p(mx - 6.0, y0 + 8.0), p(mx, y0 + 8.0), RED, None);
                d.pipe(
                    p(mx - 9.0, y_ret),
                    p(mx - 9.0, y0 + 15.0),
                    BLUE,
                    Some(ret_pat),
                );
                d.pipe(
                    p(mx - 9.0, y0 + 15.0),
                    p(mx, y0 + 15.0),
                    BLUE,
                    Some(ret_pat),
                );
            }
            y_m = y0 + 8.0;
            d.rect(p(bx0, y0), p(bx1, by1));
            // the two bars and the circuits off them
            d.pipe(p(bx0 + 4.0, y0 + 8.0), p(bx1 - 4.0, y0 + 8.0), RED, None);
            d.pipe(
                p(bx0 + 4.0, y0 + 15.0),
                p(bx1 - 4.0, y0 + 15.0),
                BLUE,
                Some(ret_pat),
            );
            let n = m.circuits.len().max(1);
            let step = (bx1 - bx0 - 10.0) / n as f64;
            for k in 0..n {
                let x = bx0 + 5.0 + step * (k as f64 + 0.5);
                d.pipe(p(x, y0 + 8.0), p(x, y0 + 4.0), RED, None);
                d.pipe(p(x, y0 + 15.0), p(x, by1 + 3.0), BLUE, None);
            }
            let mut ty = by1 + 9.0;
            d.bold(p(bx0, ty), &m.pos, TEXT + 0.4);
            ty += 4.0;
            let mut lines = vec![
                m.name.clone(),
                format!(
                    "{}, {} okruhov, spolu {} l/min",
                    m.storey,
                    m.circuits.len(),
                    num(m.flow_lmin, 1)
                ),
            ];
            if let Some(f) = &m.feed {
                lines.push(format!("prívod {f}"));
            }
            if let Some(mix) = &m.mixing {
                lines.push(format!("zmiešavacia skupina: {mix}"));
                let c = p(bx0 - 4.0, y0 + 8.0);
                d.three_way(c, DVec2::X, DVec2::new(0.0, -1.0));
            }
            for l in lines {
                d.text(p(bx0, ty), &l, TINY, Anchor::Start);
                ty += 3.0;
            }
            // the circuits' table under it: room, flow, presetting
            ty += 2.0;
            d.text(
                p(bx0, ty),
                "okruh – miestnosť | prietok l/min | nastavenie",
                TINY,
                Anchor::Start,
            );
            ty += 3.0;
            for c in &m.circuits {
                let kind = if c.radiator { " (VT)" } else { "" };
                d.text(
                    p(bx0, ty),
                    &format!(
                        "{}{kind} | {} | {}",
                        c.label,
                        num(c.flow_lmin, 2),
                        c.preset.clone().unwrap_or_else(|| "–".into())
                    ),
                    TINY,
                    Anchor::Start,
                );
                ty += 2.8;
            }
            for (code, room) in &m.radiators {
                d.text_rgb(
                    p(bx0, ty),
                    &format!("VT {code} – m. {room}"),
                    TINY,
                    Anchor::Start,
                    Some(GREEN),
                );
                ty += 2.8;
            }
            let mut what = format!("{} – {}", m.name, m.storey);
            if let Some(mix) = &m.mixing {
                what.push_str(&format!(", zmiešavacia skupina {mix}"));
            }
            rows.push((m.pos.clone(), what, "1".into()));
            legend_y = legend_y.max(ty);
        }
        if s.manifolds.is_empty() {
            d.text(
                p(mx, y_sup + 4.0),
                "→ k vykurovacím okruhom",
                TINY,
                Anchor::Start,
            );
        }
    }

    // the hot water: at the unit's tank, or at a cylinder apart
    let mut dhw_y = uy1 - 30.0;
    if tank {
        // out of the tank to the unit's top-side connections
        for (dy, code) in [(0.0, "TV"), (9.0, "C"), (22.0, "SV")] {
            let pat = creabim_core::mep::system(code).and_then(|x| x.dashes());
            d.pipe(
                p(ux1 - 14.0, dhw_y + dy),
                p(ux1, dhw_y + dy),
                sys_rgb(code),
                pat.as_deref(),
            );
        }
        dhw(&mut d, &s, ux1, dhw_y, None, &mut rows);
    }
    for (i, c) in s.cylinders.iter().enumerate() {
        let (cx0, cy0) = (ux1 + 18.0 + i as f64 * 40.0, uy1 + 20.0);
        let (cx1, cy1) = (cx0 + 26.0, cy0 + 60.0);
        d.rect(p(cx0, cy0), p(cx1, cy1));
        d.coil(p(cx0 + 8.0, cy0 + 28.0), p(cx0 + 8.0, cy1 - 6.0), 10.0);
        d.bold(p(cx0 + 1.5, cy0 + 5.0), &c.pos, TEXT + 0.6);
        d.text(p(cx0, cy1 + 5.0), &c.name, TEXT, Anchor::Start);
        rows.push(unit_row(c));
        // the coil fed from the source's 3-way valve, with its stop
        // valves and the air vent over it (Dražice's schemes)
        let (yi, yo) = (cy0 + 28.0, cy1 - 6.0);
        d.run(
            &[
                p(ux1, uy1 - 20.0),
                p(cx0 - 8.0, uy1 - 20.0),
                p(cx0 - 8.0, yi),
                p(cx0 + 8.0, yi),
            ],
            RED,
            None,
        );
        d.run(
            &[
                p(cx0 + 18.0, yo),
                p(cx0 - 4.0, yo),
                p(cx0 - 4.0, uy1 - 14.0),
                p(ux1, uy1 - 14.0),
            ],
            BLUE,
            Some(ret_pat),
        );
        d.symbol("uzaver", p(cx0 - 8.0, yi - 8.0), DVec2::Y);
        d.symbol("uzaver", p(cx0 - 4.0, yo - 8.0), DVec2::Y);
        d.symbol("odvzdusnenie", p(cx0 - 8.0, yi - 14.0), DVec2::Y);
        dhw_y = cy0 + 10.0;
        dhw(&mut d, &s, cx1, dhw_y, Some(c), &mut rows);
    }

    // the power supplies from the building's board, as Midea's manuals
    // ask for them (the cables themselves are the electrical design's)
    let supply_of = |u: &Unit| match u.kind {
        HeatKind::HpOutdoorMidea => Some(creabim_core::catalogue::midea::outdoor_supply(u.size)),
        HeatKind::HpIndoorMidea => Some(creabim_core::catalogue::midea::indoor_supply(false)),
        HeatKind::HpIndoorMideaTank190 | HeatKind::HpIndoorMideaTank240 => {
            Some(creabim_core::catalogue::midea::indoor_supply(true))
        }
        _ => None,
    };
    let src_supply = s.source.as_ref().and_then(|u| supply_of(u).map(|x| (u, x)));
    let out_supply = s
        .outdoor
        .as_ref()
        .and_then(|u| supply_of(u).map(|x| (u, x)));
    let elec = src_supply.is_some() || out_supply.is_some();
    if elec {
        use creabim_core::catalogue::midea::{breaker, Supply};
        let (rx0, ry0, rx1, ry1) = (2.0, uy0 - 2.0, 30.0, uy0 + 10.0);
        d.rect(p(rx0, ry0), p(rx1, ry1));
        d.bold(p(rx0 + 2.0, ry0 + 7.0), "RE", TEXT + 0.4);
        d.text(
            p(rx0, ry1 + 3.5),
            "rozvádzač objektu (projekt ELI)",
            TINY,
            Anchor::Start,
        );
        let cable = |x: &Supply| format!("{}, {}×{} mm²", x.mains, x.cores, num(x.mm2, 1));
        let guard = |x: &Supply| match breaker(x) {
            Some(a) => format!("istič {a} A, chránič 30 mA"),
            None => "chránič 30 mA".to_string(),
        };
        let mut what = vec![];
        if let Some((u, x)) = &src_supply {
            let y = ry0 + 4.0;
            d.pipe(p(rx1, y), p(ux0, y), ELEC, None);
            d.text(p(rx1 + 3.0, y - 4.6), &cable(x), TINY, Anchor::Start);
            d.text(p(rx1 + 3.0, y - 1.4), &guard(x), TINY, Anchor::Start);
            what.push(format!(
                "{}: {} (MCA {} A{}), {}",
                u.pos,
                cable(x),
                num(x.mca, 1),
                x.mfa
                    .map(|m| format!(", MFA {} A", num(m, 0)))
                    .unwrap_or_default(),
                guard(x)
            ));
        }
        if let (Some((u, x)), Some(_)) = (&out_supply, &s.outdoor) {
            // down beside the outdoor unit and into its right side
            let (xo, oy0) = (56.0, uy0 + 44.0);
            let y = ry0 + 9.0;
            d.run(
                &[p(rx1, y), p(xo, y), p(xo, oy0 + 4.0), p(50.0, oy0 + 4.0)],
                ELEC,
                None,
            );
            d.text(p(xo + 2.0, y + 10.0), &cable(x), TINY, Anchor::Start);
            d.text(p(xo + 2.0, y + 13.2), &guard(x), TINY, Anchor::Start);
            what.push(format!(
                "{}: {} (MCA {} A{}), {}",
                u.pos,
                cable(x),
                num(x.mca, 1),
                x.mfa
                    .map(|m| format!(", MFA {} A", num(m, 0)))
                    .unwrap_or_default(),
                guard(x)
            ));
        }
        rows.extend(thermostat.take());
        rows.push((
            "RE".into(),
            format!(
                "Elektrický rozvádzač objektu (projekt ELI) – napájanie tepelného čerpadla podľa návodov Midea: {}; prúdový chránič rýchly 30 mA (< 0,1 s), napájací kábel H07RN-F (vnútorná jednotka), tienený 3-žilový (vonkajšia jednotka)",
                what.join("; ")
            ),
            "1".into(),
        ));
    }
    rows.extend(thermostat);

    // the legend stands clear of everything drawn so far (not the notes
    // under it, which run long)
    let drawn_right = d.items[heading..]
        .iter()
        .flat_map(|i| i.extent())
        .map(|q| q.x)
        .fold(f64::MIN, f64::max);

    // the kinds of line under the outdoor unit, where the paper is free
    // (George 2026-12-05: everything on a 3×A4); else under the legend
    let mut note_y = uy1 + 14.0;
    let pipes_left = s.outdoor.is_some();
    if pipes_left {
        let end = pipe_key(&mut d, 0.0, uy0 + 106.0, elec);
        note_y = note_y.max(end + 4.0);
    }
    // the expansion vessel's calculation
    if !s.cylinders.is_empty() {
        note_y = note_y.max(uy1 + 95.0);
    }
    if let Some(v) = &s.vessel {
        let built = v.built_in.as_ref().map(|b| b.0).unwrap_or(0.0);
        let line = if v.ok() {
            format!(
                "Expanzná nádoba (STN EN 12828, príl. D): Vsys = {} l, Vex = {} l, VN,min = {} l ≤ {} l, p0 = {} bar, pini = {} bar – vyhovuje",
                num(v.v_system, 1),
                num(v.v_ex, 2),
                num(v.vn_min, 2),
                num(v.vn, 1),
                num(v.p0, 2),
                num(v.p_ini, 2)
            )
        } else {
            format!(
                "Expanzná nádoba (STN EN 12828, príl. D): Vsys = {} l, VN,min = {} l > {} l v sústave – doplniť nádobu min. {} l, p0 = {} bar",
                num(v.v_system, 1),
                num(v.vn_min, 2),
                num(v.vn, 1),
                num(v.more_l(), 1),
                num(v.p0, 2)
            )
        };
        d.text(p(0.0, note_y), &line, SMALL, Anchor::Start);
        note_y += 4.0;
        if !v.ok() && built > 0.0 {
            rows.push((
                "E2".into(),
                format!(
                    "Doplnková expanzná nádoba min. {} l, predplnenie {} bar (typ doplní projektant)",
                    num(v.more_l(), 1),
                    num(v.p0, 2)
                ),
                "1".into(),
            ));
        }
    }
    if let Some(te) = s.te {
        d.text(
            p(0.0, note_y),
            &format!("θe = {} °C", num(te, 0)),
            SMALL,
            Anchor::Start,
        );
        note_y += 4.0;
    }
    d.text(
        p(0.0, note_y),
        "Po montáži sústavu prepláchnuť, vykonať tlakovú skúšku, hydraulicky vyregulovať (nastavenia okruhov podľa tabuliek) a odvzdušniť.",
        SMALL,
        Anchor::Start,
    );

    // the legend of the equipment, beside it all
    let lx = (mx + 60.0).max(drawn_right + 10.0);
    // as wide as a 3×A4's frame leaves beside the scheme
    let lw = (FRAME_3A4 - lx).clamp(130.0, 175.0);
    legend(&mut d, lx, top - 6.0, lw, &rows, elec, !pipes_left);
    let _ = legend_y;
    PlanView {
        items: scaled(d.items, GROW),
    }
}

/// The width a 3×A4's frame holds, in the scheme's units (before
/// [`GROW`]): 630 mm less the binding, the margin and the insets.
const FRAME_3A4: f64 = (630.0 - 20.0 - 10.0 - 6.0) / GROW;

/// Where a 3×A4's title block begins, left and top, in the scheme's
/// units, the scheme set in the frame's top left corner (its heading's
/// top 10,8 above 0): 630 − 5 − 160,6 mm across, 297 − 7 − 54,2 − 5 mm
/// down, less 3 mm to keep clear.
const BLOCK_3A4: DVec2 = DVec2::new(
    (630.0 - 5.0 - 160.6 - 3.0 - 23.0) / GROW,
    (297.0 - 7.0 - 54.2 - 5.0 - 3.0 - 13.0) / GROW - 10.8,
);

/// How much larger than drawn the scheme goes on paper: its texts as
/// large as the samples' (2,5 mm and more).
const GROW: f64 = 1.25;

/// The items `k` times as large about the origin.
fn scaled(items: Vec<PlanItem>, k: f64) -> Vec<PlanItem> {
    items
        .into_iter()
        .map(|it| match it {
            PlanItem::Line { id, pen, a, b } => PlanItem::Line {
                id,
                pen,
                a: a * k,
                b: b * k,
            },
            PlanItem::Arc {
                id,
                pen,
                center,
                radius,
                start,
                end,
            } => PlanItem::Arc {
                id,
                pen,
                center: center * k,
                radius: radius * k,
                start,
                end,
            },
            PlanItem::Text {
                id,
                at,
                text,
                size,
                align,
                mm,
                rgb,
                bold,
            } => PlanItem::Text {
                id,
                at: at * k,
                text,
                size: size * k,
                align,
                mm,
                rgb,
                bold,
            },
            PlanItem::Shade { id, points, rgb } => PlanItem::Shade {
                id,
                points: points.into_iter().map(|q| q * k).collect(),
                rgb,
            },
            PlanItem::Curve {
                id,
                points,
                rgb,
                dashed,
                width,
            } => PlanItem::Curve {
                id,
                points: points.into_iter().map(|q| q * k).collect(),
                rgb,
                dashed,
                width,
            },
            other => other,
        })
        .collect()
}

fn unit_row(u: &Unit) -> Row {
    let data: Vec<String> = heat::legend_params(&heat::describe(u.kind, u.size))
        .into_iter()
        .map(|(k, v)| format!("{k} {v}"))
        .collect();
    let name = if data.is_empty() {
        u.name.clone()
    } else {
        format!("{} – {}", u.name, data.join(", "))
    };
    (u.pos.clone(), name, "1".into())
}

fn pump_row(pm: &PumpOn) -> Row {
    let mut t = format!("Obehové čerpadlo {}", pm.name);
    if !pm.duty.is_empty() {
        t.push_str(&format!(", {}", pm.duty));
    }
    if pm.valves {
        t.push_str(", guľový uzáver a spätná klapka v telese");
    }
    (pm.pos.clone(), t, "1".into())
}

/// What is built into a Midea indoor unit, as its service manual's
/// hydraulic scheme has it (part 2, 2.2), inside its outline: the
/// return in at the top right down to the pump and into the plate
/// exchanger, out of it past the flow switch and the backup heater, the
/// air vent, the relief valve and the vessel to the 3-way valve, which
/// sends it up to the heating or down to the tank's coil.
fn midea_inside(
    d: &mut Draw,
    u: &Unit,
    (x0, y0, x1, y1): (f64, f64, f64, f64),
    x_sup: f64,
    x_ret: f64,
    rows: &mut Vec<Row>,
) {
    let tank = matches!(
        u.kind,
        HeatKind::HpIndoorMideaTank190 | HeatKind::HpIndoorMideaTank240
    );
    let ret: &[f64] = &[3.0, 1.5];
    // the plate exchanger, the refrigerant straight into its left side
    let (hx0, hy0, hx1, hy1) = (x0 + 8.0, y0 + 50.0, x0 + 20.0, y0 + 70.0);
    d.exchanger(p(hx0, hy0), p(hx1, hy1));
    d.text(p(hx1 + 1.5, hy1 - 1.0), "VV", TINY, Anchor::Start);
    let ch = sys_rgb("CH");
    d.pipe(p(x0, y0 + 56.0), p(hx0, y0 + 56.0), ch, None);
    d.pipe(p(x0, y0 + 64.0), p(hx0, y0 + 64.0), ch, Some(ret));
    // the heated water up out of it: flow switch, backup heater
    let xa = hx0 + 9.0;
    let yt = y0 + 12.0;
    d.run(&[p(xa, hy0), p(xa, y0 + 42.0)], RED, None);
    d.circle(p(xa, y0 + 46.0), 1.3);
    d.text(p(xa + 2.0, y0 + 46.8), "FS", TINY, Anchor::Start);
    d.heater(p(xa - 3.0, y0 + 26.0), p(xa + 3.0, y0 + 42.0));
    let backup = u
        .params
        .iter()
        .find(|p| p.0 == "Elektrický dohrev")
        .map(|p| p.1.split(' ').take(2).collect::<Vec<_>>().join(" "))
        .unwrap_or_default();
    // on the drawing only its kW or "optional"; the legend says the rest
    let short = if backup.contains("kW") {
        backup.clone()
    } else if backup.starts_with("voliteľn") {
        "(voliteľný)".to_string()
    } else {
        String::new()
    };
    d.text(
        p(xa + 4.5, y0 + 35.0),
        &format!("IBH {short}"),
        TINY,
        Anchor::Start,
    );
    d.run(
        &[p(xa, y0 + 26.0), p(xa, yt), p(x_sup - SYM * 1.2, yt)],
        RED,
        None,
    );
    // on the way the air vent, the relief valve and the vessel
    d.symbol("odvzdusnenie", p(xa + 7.0, yt), DVec2::X);
    d.text(p(xa + 7.0, yt - 6.5), "AOV", TINY, Anchor::Middle);
    d.safety(p(xa + 15.0, yt), DVec2::Y);
    d.text(p(xa + 15.0, yt - 9.5), "PV 3 bar", TINY, Anchor::Middle);
    d.vessel(p(xa + 7.0, yt), -DVec2::Y, "E 8 l");
    // the relief valve's drain Ø25 out of the unit, with the condensate
    let k = sys_rgb("K");
    let xk = x0 + 4.0;
    // the 3-way valve: up to the heating outlet, down to the tank
    let cv = p(x_sup, yt);
    d.three_way(cv, DVec2::Y, -DVec2::X);
    d.text(cv + DVec2::new(2.5, -1.0), "3CV", TINY, Anchor::Start);
    d.run(&[cv + DVec2::Y * SYM, p(x_sup, y0)], RED, None);
    // the return in at the top right, down to the pump and the exchanger
    let yr = y0 + 80.0;
    d.run(
        &[
            p(x_ret, y0),
            p(x_ret, yr),
            p(hx0 + 3.0, yr),
            p(hx0 + 3.0, hy1),
        ],
        BLUE,
        Some(ret),
    );
    let pc = p((x_ret + hx0) / 2.0, yr);
    d.blank(pc, DVec2::X, SYM * 1.4);
    d.symbol("cerpadlo", pc, -DVec2::X);
    d.text(pc + DVec2::new(0.0, 3.0), "Č", TINY, Anchor::Middle);
    rows.push((
        String::new(),
        format!(
            "– v jednotke (Midea, servisný manuál, časť 2, 2.2): VV doskový výmenník, FS prietokový spínač, Č obehové čerpadlo 9 m, IBH elektrický dohrev {short}, AOV automatický odvzdušňovací ventil, E expanzná nádoba 8 l, PV poistný ventil 0,3 MPa, 3CV trojcestný ventil{}, snímače Tw_in, Tw_out, T2, T2B",
            if tank { ", T5 snímač zásobníka" } else { " (k zásobníku TV)" }
        ),
        String::new(),
    ));
    // the tank with its coil, fed from the 3-way valve
    if tank {
        let (tx0, ty0, tx1, ty1) = (x0 + 6.0, y0 + 92.0, x1 - 14.0, y1 - 6.0);
        d.rect(p(tx0, ty0), p(tx1, ty1));
        let litres = u
            .params
            .iter()
            .find(|p| p.0.starts_with("Objem zásobníka TV"))
            .map(|p| p.1.clone())
            .unwrap_or_default();
        d.text(p(tx0 + 2.0, ty0 + 5.0), "ZÁSOBNÍK TV", TINY, Anchor::Start);
        d.text(p(tx0 + 2.0, ty0 + 8.5), &litres, TINY, Anchor::Start);
        let (cx, ct, cb) = (tx1 - 18.0, ty0 + 16.0, ty1 - 8.0);
        d.coil(p(cx, ct), p(cx, cb), 12.0);
        // the branch hops the return on its way down
        let xs = x_sup;
        d.run(&[cv - DVec2::Y * SYM, p(xs, yr - 2.0)], RED, None);
        d.items.push(PlanItem::Arc {
            id: d.view,
            pen: Pen::Projection,
            center: p(xs, yr),
            radius: 2.0,
            start: -std::f64::consts::FRAC_PI_2,
            end: std::f64::consts::FRAC_PI_2,
        });
        d.run(
            &[p(xs, yr + 2.0), p(xs, ct - 4.0), p(cx, ct - 4.0), p(cx, ct)],
            RED,
            None,
        );
        // out of the coil back to the return
        d.run(
            &[
                p(cx, cb),
                p(cx, cb + 2.0),
                p(x0 + 3.0, cb + 2.0),
                p(x0 + 3.0, yr),
                p(hx0 + 3.0, yr),
            ],
            BLUE,
            Some(ret),
        );
        d.fill(
            (0..12)
                .map(|i| {
                    let a = i as f64 / 12.0 * std::f64::consts::TAU;
                    p(hx0 + 3.0, yr) + DVec2::new(a.cos(), a.sin()) * 0.7
                })
                .collect(),
            INK,
        );
        d.rect(p(tx0 + 3.0, ty0 + 30.0), p(tx0 + 7.0, ty0 + 34.0));
        d.text(p(tx0 + 5.0, ty0 + 33.2), "T5", 1.4, Anchor::Middle);
    } else {
        d.run(&[cv - DVec2::Y * SYM, p(x_sup, yr - 2.0)], RED, None);
        d.text(
            p(x_sup + 1.5, yr - 4.0),
            "→ zásobník TV",
            TINY,
            Anchor::Start,
        );
    }
    // the drain of the relief valve and the condensate, Ø25
    d.pipe(p(xk, y1), p(xk, y1 + 9.0), k, Some(ret));
    d.arrow(p(xk, y1 + 9.0), DVec2::new(0.0, -1.0), k);
    d.text(
        p(xk - 2.0, y1 + 9.0),
        "odvod PV a kondenzátu Ø25 → K",
        TINY,
        Anchor::End,
    );
}

/// The hot water at a cylinder whose right side is at `x`: cold water
/// in with the inlet set, hot water out, the circulation back with its
/// pump; `cyl` is the cylinder apart from the source, none the source's
/// own tank.
fn dhw(d: &mut Draw, s: &Scheme, x: f64, y: f64, cyl: Option<&Unit>, rows: &mut Vec<Row>) {
    let (yt, yc, ys) = (y, y + 9.0, y + 22.0);
    let x_end = x + 88.0;
    let tv = sys_rgb("TV");
    let cc = sys_rgb("C");
    let sv = sys_rgb("SV");
    let pat_tv = creabim_core::mep::system("TV").and_then(|x| x.dashes());
    let pat_c = creabim_core::mep::system("C").and_then(|x| x.dashes());
    let pat_sv = creabim_core::mep::system("SV").and_then(|x| x.dashes());
    // hot water out
    d.pipe(p(x, yt), p(x_end, yt), tv, pat_tv.as_deref());
    d.arrow(p(x_end, yt), DVec2::X, tv);
    d.text_rgb(
        p(x_end + 2.0, yt + 0.8),
        &format!(
            "TV {} → k odberným miestam",
            s.tv.clone().unwrap_or_default()
        ),
        TINY,
        Anchor::Start,
        Some(tv),
    );
    // circulation back, its stop valve (Dražice) and its pump
    d.pipe(p(x, yc), p(x_end, yc), cc, pat_c.as_deref());
    d.arrow(p(x + 4.0, yc), -DVec2::X, cc);
    d.text_rgb(
        p(x_end + 2.0, yc + 0.8),
        &format!("C {} ← cirkulácia", s.c.clone().unwrap_or_default()),
        TINY,
        Anchor::Start,
        Some(cc),
    );
    let pumps: Vec<&PumpOn> = s.pumps.iter().filter(|p| p.system == "C").collect();
    let mut xp = x + 14.0;
    for pm in &pumps {
        let c = p(xp, yc);
        d.blank(c, DVec2::X, SYM * 1.4);
        d.symbol("cerpadlo", c, -DVec2::X);
        d.text(c + DVec2::new(0.0, 3.0), &pm.pos, TINY, Anchor::Middle);
        rows.push(pump_row(pm));
        xp += 10.0;
    }
    // with its valves in its body the pump needs no other; else the
    // stop valve and a check valve
    if !pumps.iter().any(|p| p.valves) {
        d.blank(p(xp, yc), DVec2::X, SYM);
        d.symbol("spatna", p(xp, yc), -DVec2::X);
        d.text(p(xp, yc - 3.0), "SK", TINY, Anchor::Middle);
        xp += 8.0;
    }
    d.blank(p(xp, yc), DVec2::X, SYM);
    d.symbol("uzaver", p(xp, yc), DVec2::X);
    d.text(p(xp, yc - 3.0), "U", TINY, Anchor::Middle);
    // cold water in: from the meter, U, ZK, P1, then M and V by the
    // cylinder (Dražice's connection schemes)
    d.pipe(p(x, ys), p(x_end, ys), sv, pat_sv.as_deref());
    d.arrow(p(x + 4.0, ys), -DVec2::X, sv);
    d.text_rgb(
        p(x_end + 2.0, ys + 0.8),
        &format!(
            "SV {} ← od vodomernej zostavy",
            s.sv.clone().unwrap_or_default()
        ),
        TINY,
        Anchor::Start,
        Some(sv),
    );
    let set = [(x + 74.0, "U"), (x + 64.0, "ZK"), (x + 50.0, "P1")];
    for (xx, t) in set {
        let c = p(xx, ys);
        match t {
            "U" => {
                d.blank(c, DVec2::X, SYM);
                d.symbol("uzaver", c, DVec2::X);
                d.text(c + DVec2::new(0.0, 3.0), t, TINY, Anchor::Middle);
            }
            "ZK" => {
                d.ink(c, c - DVec2::new(0.0, 4.0));
                d.symbol("uzaver", c - DVec2::new(0.0, 4.0 + SYM), DVec2::Y);
                d.text(c + DVec2::new(2.0, -7.0), t, TINY, Anchor::Start);
            }
            _ => {
                // the safety valve with its check valve before it
                d.blank(c + DVec2::X * 6.0, DVec2::X, SYM);
                d.symbol("spatna", c + DVec2::X * 6.0, -DVec2::X);
                let tip = d.safety(c, DVec2::Y);
                d.ink(tip, tip + DVec2::new(5.0, 0.0));
                d.ink(tip + DVec2::new(5.0, 0.0), tip + DVec2::new(5.0, 2.0));
                d.text(c + DVec2::new(-2.0, 9.0), "P1", TINY, Anchor::End);
            }
        }
    }
    // the gauge and the drain by the cylinder
    d.gauge(p(x + 26.0, ys), DVec2::Y, "M");
    let v = p(x + 16.0, ys);
    d.ink(v, v - DVec2::new(0.0, 4.0));
    d.symbol("vypustenie", v - DVec2::new(0.0, 4.0 + SYM), DVec2::Y);
    d.text(v + DVec2::new(2.0, -8.0), "V", TINY, Anchor::Start);
    // the safety valve's opening pressure: the cylinder's, from its
    // maker; a unit's tank where its maker's papers we hold give none
    let pressure = match cyl {
        Some(c) => heat::okc(c.size).safety_mpa.map(|v| format!("{v} MPa")),
        None => None,
    };
    let who = match cyl {
        Some(c) => c.pos.clone(),
        None => s.source.as_ref().map_or(String::new(), |u| u.pos.clone()),
    };
    rows.push((
        "U".into(),
        format!("Uzatvárací ventil – prívod SV a cirkulácia zásobníka {who} (Dražice, schéma zapojenia)"),
        "2".into(),
    ));
    rows.push((
        "ZK".into(),
        "Skúšobný ventil spätnej klapky (Dražice)".into(),
        "1".into(),
    ));
    rows.push((
        "P1".into(),
        format!(
            "Poistný ventil so spätnou klapkou na prívode SV, otvárací tlak {}, odtok do K cez lievik (Dražice)",
            pressure.unwrap_or_else(|| "podľa údajov výrobcu".into())
        ),
        "1".into(),
    ));
    rows.push((
        "M".into(),
        "Manometer na prívode SV (Dražice)".into(),
        "1".into(),
    ));
    rows.push((
        "V".into(),
        "Vypúšťací ventil zásobníka (Dražice)".into(),
        "1".into(),
    ));
    if !pumps.iter().any(|p| p.valves) {
        rows.push(("SK".into(), "Spätná klapka cirkulácie".into(), "1".into()));
    }
}

/// The legend of the equipment: position, name and data, pieces, `w`
/// wide. A row with no position goes on with the one before it, and
/// the data run on in lines as wide as the column, so the table stays
/// low (George 2026-12-05: the sheet on 3×A4). The kinds of line go
/// under it unless `pipes` is false (they stand elsewhere), then the
/// symbols, in as many columns as fit.
fn legend(d: &mut Draw, x: f64, y: f64, w: f64, rows: &[Row], elec: bool, pipes: bool) {
    let w = (11.0, w - 21.0, 10.0);
    let pitch = 2.7;
    d.bold(p(x, y), "LEGENDA ZARIADENÍ:", TEXT + 0.6);
    let mut yy = y + 4.0;
    let head = |d: &mut Draw, yy: f64| {
        d.rect(p(x, yy), p(x + w.0 + w.1 + w.2, yy + 5.0));
        d.text(p(x + 1.0, yy + 3.6), "POZ.", SMALL, Anchor::Start);
        d.text(
            p(x + w.0 + 1.0, yy + 3.6),
            "NÁZOV, ROZMER, ÚDAJE",
            SMALL,
            Anchor::Start,
        );
        d.text(p(x + w.0 + w.1 + 1.0, yy + 3.6), "KS", SMALL, Anchor::Start);
    };
    head(d, yy);
    yy += 5.0;
    let top = yy;
    // a row without its position joins the one before it
    let mut joined: Vec<Row> = vec![];
    for r in rows {
        match joined.last_mut() {
            Some(last) if r.0.is_empty() => {
                let more = r.1.trim_start_matches(['–', ' ']);
                last.1 = format!("{}; {more}", last.1);
            }
            _ => joined.push(r.clone()),
        }
    }
    let room = w.1 - 2.0;
    for (pos, name, n) in &joined {
        let lines = wrap_width(name, room, TINY);
        let h = pitch * lines.len() as f64 + 1.2;
        d.text(p(x + 1.0, yy + 2.8), pos, TINY, Anchor::Start);
        for (i, l) in lines.iter().enumerate() {
            d.text(
                p(x + w.0 + 1.0, yy + 2.8 + pitch * i as f64),
                l,
                TINY,
                Anchor::Start,
            );
        }
        d.text(p(x + w.0 + w.1 + 1.0, yy + 2.8), n, TINY, Anchor::Start);
        yy += h;
        d.fine(p(x, yy), p(x + w.0 + w.1 + w.2, yy));
    }
    d.ink(p(x, top), p(x, yy));
    d.ink(p(x + w.0, top - 5.0), p(x + w.0, yy));
    d.ink(p(x + w.0 + w.1, top - 5.0), p(x + w.0 + w.1, yy));
    d.ink(p(x + w.0 + w.1 + w.2, top), p(x + w.0 + w.1 + w.2, yy));
    d.ink(p(x, yy), p(x + w.0 + w.1 + w.2, yy));
    let width = w.0 + w.1 + w.2;
    yy += 6.0;
    if pipes {
        yy = pipe_key(d, x, yy, elec) + 3.0;
    }
    d.bold(p(x, yy), "ZNAČKY:", TEXT);
    yy += 7.0;
    let kinds: [(&str, &str); 9] = [
        ("uzaver", "guľový uzáver / uzatvárací ventil"),
        ("redukcny", "redukčný ventil (napúšťacia jednotka)"),
        ("spatna", "spätná klapka"),
        ("cerpadlo", "obehové čerpadlo"),
        ("odvzdusnenie", "automatický odvzdušňovací ventil"),
        ("vypustenie", "vypúšťací ventil"),
        ("safety", "poistný ventil"),
        ("three", "trojcestný ventil"),
        ("gauge", "manometer (M), teplomer (T)"),
    ];
    // as many columns as their texts allow, clear of a 3×A4's title
    // block: one column left of it when they would run into it
    let widest = kinds
        .iter()
        .map(|(_, t)| crate::paper::text_width(t, TINY))
        .fold(0.0, f64::max)
        + 9.0;
    let most = ((width / widest).floor() as usize).clamp(1, 3);
    let clear = |cols: usize, w: f64| {
        let rows = kinds.len().div_ceil(cols) as f64;
        yy + rows * 8.0 <= BLOCK_3A4.y || x + w <= BLOCK_3A4.x
    };
    let (cols, width) = if clear(most, width) {
        (most, width)
    } else if most > 1 && clear(most - 1, width) {
        (most - 1, width)
    } else if x + widest <= BLOCK_3A4.x {
        (1, BLOCK_3A4.x - x)
    } else {
        (most, width)
    };
    let step = width / cols as f64;
    for (i, (k, t)) in kinds.iter().enumerate() {
        let col = (i % cols) as f64 * step;
        let c = p(x + 3.0 + col, yy);
        match *k {
            "safety" => {
                d.safety(c - DVec2::new(0.0, 3.0), DVec2::Y);
            }
            "three" => d.three_way(c, DVec2::X, DVec2::new(0.0, -1.0)),
            "gauge" => d.gauge(c - DVec2::new(0.0, 3.0), DVec2::Y, "M"),
            _ => d.symbol(k, c, DVec2::X),
        }
        d.text(c + DVec2::new(6.0, -0.8), t, TINY, Anchor::Start);
        if i % cols == cols - 1 {
            yy += 8.0;
        }
    }
}

/// The kinds of line as the drawing draws them, from `y` down; where
/// they end.
fn pipe_key(d: &mut Draw, x: f64, y: f64, elec: bool) -> f64 {
    let mut yy = y;
    d.bold(p(x, yy), "POTRUBIA:", TEXT);
    yy += 4.0;
    let ret: &[f64] = &[3.0, 1.5];
    type Sample<'a> = (&'a str, [f32; 3], Option<Vec<f64>>);
    let mut samples: Vec<Sample> = vec![
        ("UKP – vykurovacia voda prívod", RED, None),
        ("UKS – vykurovacia voda spiatočka", BLUE, Some(ret.to_vec())),
        (
            "SV – studená voda",
            sys_rgb("SV"),
            creabim_core::mep::system("SV").and_then(|s| s.dashes()),
        ),
        (
            "TV – teplá voda",
            sys_rgb("TV"),
            creabim_core::mep::system("TV").and_then(|s| s.dashes()),
        ),
        (
            "C – cirkulácia TV",
            sys_rgb("C"),
            creabim_core::mep::system("C").and_then(|s| s.dashes()),
        ),
        ("CH – chladivo plyn / kvapalina", sys_rgb("CH"), None),
        (
            "K – odvod kondenzátu a poistného ventilu",
            BROWN,
            Some(ret.to_vec()),
        ),
    ];
    if elec {
        samples.push((
            "E – elektrické napájanie a ovládanie (projekt ELI)",
            ELEC,
            None,
        ));
    }
    for (t, rgb, pat) in samples {
        d.pipe(p(x, yy), p(x + 14.0, yy), rgb, pat.as_deref());
        d.text(p(x + 17.0, yy + 0.8), t, TINY, Anchor::Start);
        yy += 3.4;
    }
    yy
}

/// `t` broken at spaces into lines no wider than `room` at `size`.
fn wrap_width(t: &str, room: f64, size: f64) -> Vec<String> {
    let mut out = vec![];
    let mut line = String::new();
    for w in t.split(' ') {
        let next = if line.is_empty() {
            w.to_string()
        } else {
            format!("{line} {w}")
        };
        if !line.is_empty() && crate::paper::text_width(&next, size) > room {
            out.push(std::mem::replace(&mut line, w.to_string()));
        } else {
            line = next;
        }
    }
    if !line.is_empty() || out.is_empty() {
        out.push(line);
    }
    out
}

/// The scheme's equipment as a table, for the export to a spreadsheet.
pub fn schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row as SRow, Schedule};
    let s = scheme(model);
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let mut rows = vec![];
    for u in s
        .source
        .iter()
        .chain(s.outdoor.iter())
        .chain(s.cylinders.iter())
    {
        rows.push(SRow {
            id: u.id,
            cells: vec![u.pos.clone(), u.name.clone(), "1".into()],
            group: false,
        });
    }
    for m in &s.manifolds {
        rows.push(SRow {
            id: m.id.unwrap_or_default(),
            cells: vec![m.pos.clone(), m.name.clone(), "1".into()],
            group: false,
        });
    }
    for pm in &s.pumps {
        rows.push(SRow {
            id: pm.id,
            cells: vec![pm.pos.clone(), pm.name.clone(), "1".into()],
            group: false,
        });
    }
    let listed = rows.len();
    Schedule {
        category: creabim_core::ScheduleCategory::HeatingScheme,
        columns: vec![
            col("Position", 15.0, false),
            col("Name", 80.0, false),
            col("Count", 12.0, true),
        ],
        rows,
        totals: vec![],
        listed,
        above_totals: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_model_says_so() {
        let m = Model::default();
        let d = drawing(ElementId::default(), "Schéma", &m);
        assert!(d
            .items
            .iter()
            .any(|i| matches!(i, PlanItem::Text { text, .. } if text.contains("zdroj tepla"))));
    }

    fn with_units(units: &[(HeatKind, u32)]) -> Model {
        use creabim_core::catalogue::heat::unit;
        use creabim_core::document::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let l = doc.model().levels().next().unwrap().0.id;
        for (i, (k, s)) in units.iter().enumerate() {
            let (tx, _) = creabim_core::objects::place(
                doc.model(),
                &unit(*k, *s),
                l,
                glam::DVec2::new(1.0 + 2.0 * i as f64, 2.0),
                0.0,
            );
            doc.commit(tx).unwrap();
        }
        doc.model().clone()
    }

    fn texts(d: &PlanView) -> Vec<String> {
        d.items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_split_heat_pump_with_a_cylinder_is_drawn_whole() {
        let m = with_units(&[
            (HeatKind::HpOutdoorMidea, 8),
            (HeatKind::HpIndoorMidea, 8),
            (HeatKind::Cylinder, 200),
        ]);
        let s = scheme_now(&m);
        assert_eq!(s.source.as_ref().unwrap().kind, HeatKind::HpIndoorMidea);
        assert_eq!(s.outdoor.as_ref().unwrap().kind, HeatKind::HpOutdoorMidea);
        assert_eq!(s.cylinders.len(), 1);
        let t = texts(&drawing(ElementId::default(), "Schéma", &m)).join("\n");
        // the units by name, the cylinder's own safety set
        assert!(t.contains("Midea"), "{t}");
        assert!(t.contains("OKC"), "{t}");
        assert!(!t.contains("zdroj tepla"), "{t}");
    }

    #[test]
    fn a_tank_unit_needs_no_cylinder_apart() {
        let m = with_units(&[
            (HeatKind::HpOutdoorMidea, 8),
            (HeatKind::HpIndoorMideaTank190, 8),
        ]);
        let s = scheme_now(&m);
        assert!(s.cylinders.is_empty());
        let d = drawing(ElementId::default(), "Schéma", &m);
        assert!(d.items.len() > 50);
    }

    #[test]
    fn long_names_wrap_at_spaces() {
        let room = crate::paper::text_width("a bb ccc", 2.0) + 0.01;
        let w = wrap_width("a bb ccc dddd eeeee", room, 2.0);
        assert_eq!(w, vec!["a bb ccc", "dddd", "eeeee"]);
    }
}
