//! The VZT drawing's legend, after the office's "LEGENDA VZDUCHOTECHNIKY"
//! (George 2026-12-14): the symbols drawn in the plan (air terminals,
//! fans, hoods, room heat recovery units, the position marks), what the
//! plan's labels mean (Ø, OS … NP, ±Q m3/h, P … sp. …) and, for a simple
//! ventilation without a central unit (a family house's extract fans and
//! room units), the list of machines and equipment ("zoznam strojov a
//! zariadení") in the legend itself, by position as the office's list
//! has it. Only what the model has is listed.

use crate::joinerylist::wrap;
use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem};
use creabim_core::viewmodes::Trade;
use creabim_core::words::tr;
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

/// One position of the list: its number as the plan marks it, what it
/// is (the product, then the maker's data, a line each), its unit and how
/// many.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub pos: String,
    pub lines: Vec<String>,
    pub unit: String,
    pub count: usize,
}

/// One device ("Zar. č. 1 – Odvetranie 1.07+1.08+1.12") and its positions.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub title: String,
    pub items: Vec<Item>,
}

/// A number as the office writes it: no decimals where whole, a comma.
fn num(v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    s.replace('.', ",")
}

/// Is `e` a ventilation unit placed as an object: a room unit in the
/// outer wall or a central unit, any object of the ventilation's own.
fn is_air_object(model: &Model, e: &creabim_core::Element) -> bool {
    matches!(e.kind, ElementKind::Object(_)) && Trade::Ventilation.owns(model, e)
}

/// Whether the model's ventilation has a central unit (an air handling
/// or heat recovery unit with its ducts), so its machines and equipment
/// get a list of their own; else (extract fans, room units) the legend
/// holds the list.
pub fn central(model: &Model) -> bool {
    model.iter().any(|e| {
        is_air_object(model, e)
            && creabim_core::objects::type_of(model, e)
                .is_some_and(|t| !creabim_core::viewmodes::is_room_hrv(t))
    }) || model.iter().any(|e| {
        matches!(e.kind, ElementKind::Object(_))
            && creabim_core::objects::type_of(model, e)
                .and_then(|t| t.catalogue.as_deref())
                .is_some_and(|k| k.starts_with(creabim_services::recuperation::UNIT_KEY))
    })
}

/// Whether the legend `view` holds the list of machines and equipment:
/// as set on it, else for a simple ventilation (no central unit).
pub fn list_in_legend(model: &Model, view: ElementId) -> bool {
    let own = match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => v.equipment_list,
        _ => None,
    };
    own.unwrap_or_else(|| !central(model))
}

/// A device on the ducts described from its maker's data: the fan's
/// speed and where it works on the drawn ducts, an accessory's own words.
fn describe(
    model: &Model,
    valve: ElementId,
    name: &str,
    fans: &[creabim_services::extractfans::Row],
) -> Vec<String> {
    use creabim_services::extractfans as xf;
    let Some(ElementKind::Valve(v)) = model.get(valve).map(|e| &e.kind) else {
        return vec![name.to_string()];
    };
    let product = v.product.as_deref().unwrap_or("");
    if let Some(f) = xf::fan(product) {
        let s = f.speed(v.preset.as_deref());
        let mut out = vec![name.to_string(), f.about.to_string()];
        out.push(format!(
            "{} {}: {} 1/min, Qv {} m³/h ({}), {} {} W",
            tr("speed"),
            s.name,
            num(s.rpm, 0),
            num(s.q_free, 0),
            tr("free blowing"),
            tr("power input"),
            num(s.watts, 1),
        ));
        if let Some(r) = fans.iter().find(|r| r.id == valve) {
            out.push(format!(
                "{}: Qv = {} m³/h, Δp = {} Pa ({} {} m³/h)",
                tr("working point on the drawn ducts"),
                num(r.q, 0),
                num(r.p, 0),
                tr("rooms need"),
                num(r.need, 0),
            ));
        }
        return out;
    }
    if let Some(a) = xf::valve(product) {
        let mut out = vec![name.to_string()];
        if !a.about.is_empty() {
            out.push(a.about.to_string());
        }
        return out;
    }
    vec![name.to_string()]
}

/// The machines and equipment of the ventilation, by device and
/// position: the devices on the ducts as the plan numbers them ("1.2"),
/// then the units placed as objects under their marks ("M02").
pub fn equipment_list(model: &Model) -> Vec<Group> {
    let positions = crate::mep::air_positions(model);
    let fans = if positions.iter().any(|p| {
        p.valves.iter().any(|v| {
            matches!(model.get(*v).map(|e| &e.kind),
                Some(ElementKind::Valve(x)) if x.kind == "ventilator")
        })
    }) {
        let ho = creabim_services::floorheat::heat_opts(model);
        creabim_services::extractfans::check(model, &ho, &Default::default())
    } else {
        vec![]
    };
    let mut out: Vec<Group> = vec![];
    for p in &positions {
        let title = format!(
            "{} {} – {}",
            tr("Device no."),
            p.device,
            if p.device_name.is_empty() {
                tr("Other devices")
            } else {
                p.device_name.clone()
            }
        );
        let item = Item {
            pos: p.label(),
            lines: describe(model, p.valves[0], &p.name, &fans),
            unit: tr("pcs"),
            count: p.valves.len(),
        };
        match out.iter_mut().find(|g| g.title == title) {
            Some(g) => g.items.push(item),
            None => out.push(Group {
                title,
                items: vec![item],
            }),
        }
    }
    // the units placed as objects, each type once under its mark
    let marks = creabim_core::marks::object_marks(model);
    let mut units: Vec<(ElementId, Option<String>, usize, bool)> = vec![];
    for e in model.iter() {
        if !is_air_object(model, e) {
            continue;
        }
        let Some(r) = &e.of_type else { continue };
        let room = creabim_core::objects::type_of(model, e)
            .is_some_and(creabim_core::viewmodes::is_room_hrv);
        let mark = creabim_core::marks::manual(e)
            .map(str::to_string)
            .or_else(|| marks.get(&r.id).filter(|m| !m.is_empty()).cloned());
        match units.iter_mut().find(|u| u.0 == r.id && u.1 == mark) {
            Some(u) => u.2 += 1,
            None => units.push((r.id, mark, 1, room)),
        }
    }
    // room units first, as a device of their own; central units another
    for room in [true, false] {
        let these: Vec<_> = units.iter().filter(|u| u.3 == room).collect();
        if these.is_empty() {
            continue;
        }
        let device = out.len() + 1;
        let title = format!(
            "{} {device} – {}",
            tr("Device no."),
            tr(if room {
                "Decentral ventilation with heat recovery"
            } else {
                "Ventilation unit"
            })
        );
        let mut items = vec![];
        for (k, (ty, mark, count, _)) in these.into_iter().enumerate() {
            let name = model.get(*ty).map(|t| t.name.clone()).unwrap_or_default();
            let mut lines = vec![name];
            let ru = creabim_core::objects::type_of_id(model, *ty)
                .and_then(|t| t.catalogue.as_deref())
                .and_then(|k| k.strip_prefix(creabim_services::recuperation::ROOM_UNIT_KEY))
                .and_then(|code| {
                    creabim_services::recuperation::catalogue()
                        .room_units
                        .iter()
                        .find(|u| u.code == code)
                });
            if let Some(u) = ru {
                if !u.note.is_empty() {
                    lines.push(u.note.clone());
                }
                let mut data = vec![format!(
                    "Qv {} m³/h {}, {} m³/h {}",
                    num(u.q_hr, 0),
                    tr("with heat recovery"),
                    num(u.q_vent, 0),
                    tr("airing through")
                )];
                if let Some(w) = u.power_w {
                    data.push(format!("{} {} W", tr("power input"), num(w, 1)));
                }
                if let Some(n) = u.noise {
                    data.push(format!("{} {} dB(A)", tr("noise"), num(n, 0)));
                }
                data.push(format!(
                    "{} {}–{} mm, {} Ø{} mm",
                    tr("wall"),
                    num(u.wall_min * 1000.0, 0),
                    num(u.wall_max * 1000.0, 0),
                    tr("core hole"),
                    num(u.hole * 1000.0, 0)
                ));
                lines.push(data.join(", "));
            }
            items.push(Item {
                pos: mark
                    .clone()
                    .unwrap_or_else(|| format!("{device}.{}", k + 1)),
                lines,
                unit: tr("pcs"),
                count: *count,
            });
        }
        out.push(Group { title, items });
    }
    out
}

/// The air of a ventilated room as the VZT plan writes it under its tag
/// (George's office legend: "P: 200 m3/h", "O: 200 m3/h", "I = 2,0 x/h").
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoomAir {
    /// Air supplied and extracted, m³/h.
    pub supply: f64,
    pub extract: f64,
    /// Air changes an hour: the larger flow over the room's volume.
    pub changes: Option<f64>,
}

impl RoomAir {
    /// Its lines as the plan writes them: only the flows it has.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![];
        if self.supply > 0.05 {
            out.push(format!("P: {} m3/h", num(self.supply, 1)));
        }
        if self.extract > 0.05 {
            out.push(format!("O: {} m3/h", num(self.extract, 1)));
        }
        if let Some(i) = self.changes {
            out.push(format!("I = {} x/h", num((i * 10.0).round() / 10.0, 1)));
        }
        out
    }
}

/// What a reversing room unit supplies, and as much it extracts, with
/// heat recovery, m³/h: its `qRekuperacia` as the maker states it. The
/// Blauberg VENTO Expert A50-1 W V.3 datasheet 8769 gives 50 m³/h in the
/// ventilation mode and 25 m³/h in the energy recovery mode at the same
/// fan speed III (8,5 W): the 50 m³/h it moves one way half the cycle,
/// so 25 m³/h in and 25 m³/h out on average; a pair in counter-cycle
/// 50 + 50, the 40–50 m³/h range of the pair in DIBt Z-51.3-399.
pub fn room_unit_air(u: &creabim_services::recuperation::RoomUnit) -> f64 {
    u.q_hr
}

/// The ventilated rooms and their air: the terminals in each room (a
/// valve's own flow, else what the room needs from an extract fan's
/// valve), the room units in its outer wall.
pub fn room_air(model: &Model) -> std::collections::HashMap<ElementId, RoomAir> {
    use std::collections::HashMap;
    let rooms: Vec<(ElementId, ElementId, Vec<DVec2>)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Room(r) => {
                creabim_core::room::outline(model, e.id).map(|o| (e.id, r.level, o))
            }
            _ => None,
        })
        .collect();
    let room_at = |level: ElementId, p: DVec2| {
        rooms
            .iter()
            .find(|(_, l, o)| *l == level && creabim_core::polygon::contains(o, p))
            .map(|r| r.0)
    };
    let mut out: HashMap<ElementId, RoomAir> = HashMap::new();
    // what an extract fan's valves take, by valve, where the valve has
    // no flow of its own
    let terminals: Vec<(ElementId, &creabim_core::mep::Valve)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Valve(v) if v.is_air_terminal() => Some((e.id, v)),
            _ => None,
        })
        .collect();
    let needs: HashMap<ElementId, f64> = if terminals.iter().any(|t| t.1.flow_m3h.is_none())
        && model
            .iter()
            .any(|e| matches!(&e.kind, ElementKind::Valve(v) if v.kind == "ventilator"))
    {
        let ho = creabim_services::floorheat::heat_opts(model);
        creabim_services::extractfans::check(model, &ho, &Default::default())
            .into_iter()
            .flat_map(|r| r.inlets.into_iter().map(|i| (i.id, i.need)))
            .collect()
    } else {
        HashMap::new()
    };
    for (id, v) in &terminals {
        let Some(pipe) = v.host(model) else { continue };
        let Some(q) = v.flow_m3h.or_else(|| needs.get(id).copied()) else {
            continue;
        };
        let Some(room) = room_at(pipe.level, v.at(pipe).truncate()) else {
            continue;
        };
        let a = out.entry(room).or_default();
        if v.kind == "vyustP" {
            a.supply += q;
        } else {
            a.extract += q;
        }
    }
    // the room units: a step in from the wall they stand at
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        let Some(code) = creabim_core::objects::type_of(model, e)
            .and_then(|t| t.catalogue.as_deref())
            .and_then(|k| k.strip_prefix(creabim_services::recuperation::ROOM_UNIT_KEY))
        else {
            continue;
        };
        let Some(u) = creabim_services::recuperation::catalogue()
            .room_units
            .iter()
            .find(|u| u.code == code)
        else {
            continue;
        };
        let a = o.rotation.to_radians();
        let front = DVec2::new(a.sin(), -a.cos());
        let room = [0.15, 0.4, 0.0, -0.15]
            .into_iter()
            .find_map(|d| room_at(o.level, o.position + front * d));
        let Some(room) = room else { continue };
        let q = room_unit_air(u);
        let r = out.entry(room).or_default();
        r.supply += q;
        r.extract += q;
    }
    for (room, a) in out.iter_mut() {
        if let Some(ElementKind::Room(r)) = model.get(*room).map(|e| &e.kind) {
            let v = creabim_core::room::area(model, *room) * creabim_core::room::height(model, r);
            if v > 1e-6 {
                a.changes = Some(a.supply.max(a.extract) / v);
            }
        }
    }
    out
}

/// Whether some VZT plan writes the rooms' air under their tags.
pub fn room_air_drawn(model: &Model) -> bool {
    use creabim_core::viewmodes::DisplayMode;
    let plans = model.iter().any(|e| {
        matches!(&e.kind, ElementKind::View(v)
            if matches!(v.kind, creabim_core::ViewKind::Plan { .. })
                && v.trade == Some(Trade::Ventilation)
                && DisplayMode::of(v) == DisplayMode::Services
                && !v.room_air_off)
    });
    plans
        && room_air(model).keys().any(|r| {
            !matches!(model.get(*r).map(|e| &e.kind), Some(ElementKind::Room(x)) if x.air_tag_off)
        })
}

/// A row of the symbols: what it is and how to draw it.
enum Symbol {
    /// A valve kind on a duct, in its system's colour.
    Valve(&'static str, [f32; 3]),
    /// An object's plan symbol, strokes in metres.
    Object(Vec<(DVec2, DVec2)>),
    /// The position mark "1.1".
    Position(String),
}

/// The symbols the ventilation drawing shows: each air valve kind on
/// the ducts, each kind of unit placed, the position marks.
fn symbols(model: &Model) -> Vec<(Symbol, String)> {
    use creabim_services::extractfans as xf;
    let mut out = vec![];
    // each product drawn once, by its real name (George 2026-12-14:
    // "legendy s reálnym popisom našich prvkov, ako sú v projekte"): the
    // maker's product and, for a fan, what the maker says it is
    let mut kinds: Vec<(&str, String, [f32; 3])> = vec![];
    for e in model.iter() {
        let ElementKind::Valve(v) = &e.kind else {
            continue;
        };
        let Some(p) = v.host(model).filter(|p| p.kind().is_air()) else {
            continue;
        };
        let product = v.product.as_deref().unwrap_or("");
        let words = if let Some(f) = xf::fan(product) {
            let what = f.about.split([',', ';', '(']).next().unwrap_or("").trim();
            if what.is_empty() {
                format!("{} {}", f.maker, f.name)
            } else {
                format!("{} {} – {}", f.maker, f.name, what.to_lowercase())
            }
        } else if let Some(a) = xf::valve(product) {
            format!("{} {}", a.maker, a.name)
        } else {
            let kind = v.kind_def().map_or(v.kind.clone(), |k| k.name.to_string());
            format!("{kind} Ø{}", num(p.nominal_mm, 0))
        };
        if !kinds.iter().any(|k| k.0 == v.kind && k.1 == words) {
            kinds.push((v.kind.as_str(), words, crate::mep::color(p)));
        }
    }
    for k in creabim_core::mep::VALVE_KINDS {
        let mut these: Vec<_> = kinds.iter().filter(|x| x.0 == k.code).collect();
        these.sort_by(|a, b| a.1.cmp(&b.1));
        for (_, words, rgb) in these {
            out.push((Symbol::Valve(k.code, *rgb), words.clone()));
        }
    }
    // the units placed, each type once with its plan symbol
    let mut types: Vec<ElementId> = vec![];
    for e in model.iter() {
        if !is_air_object(model, e) {
            continue;
        }
        let Some(r) = &e.of_type else { continue };
        if types.contains(&r.id) {
            continue;
        }
        types.push(r.id);
        let Some(t) = creabim_core::objects::type_of(model, e) else {
            continue;
        };
        let strokes: Vec<(DVec2, DVec2)> =
            t.plan_symbol().iter().flat_map(|s| s.segments()).collect();
        let name = model.get(r.id).map(|x| x.name.clone()).unwrap_or_default();
        let words = if creabim_core::viewmodes::is_room_hrv(t) {
            format!(
                "{name} – {}",
                tr("decentral heat recovery unit in the outer wall")
            )
        } else {
            name
        };
        out.push((Symbol::Object(strokes), words));
    }
    if let Some(p) = crate::mep::air_positions(model).first() {
        out.push((
            Symbol::Position(p.label()),
            tr("Position number: device.item, see the list of machines and equipment"),
        ));
    }
    out
}

/// What the plan's labels of the ducts, terminals and holes mean, each
/// with one as the plan writes it: "OS 2800 NP - …".
fn abbreviations(model: &Model) -> Vec<String> {
    let mut round: Option<f64> = None;
    let mut rect: Option<(f64, f64)> = None;
    let mut axis: Option<f64> = None;
    let mut bottom: Option<f64> = None;
    let mut supply: Option<f64> = None;
    let mut extract: Option<f64> = None;
    let mut hole: Option<String> = None;
    for e in model.iter() {
        match &e.kind {
            ElementKind::Pipe(p) if p.kind().is_air() => {
                let level = !p.is_vertical() && (p.start.z - p.end.z).abs() < 1e-3;
                match p.height_mm {
                    Some(h) => {
                        rect.get_or_insert((p.nominal_mm, h));
                        if level {
                            bottom.get_or_insert(p.start.z * 1000.0 - h / 2.0);
                        }
                    }
                    None => {
                        round.get_or_insert(p.nominal_mm);
                        if level {
                            axis.get_or_insert(p.start.z * 1000.0);
                        }
                    }
                }
            }
            ElementKind::Valve(v) if v.is_air_terminal() => {
                if let Some(q) = v.flow_m3h {
                    if v.kind == "vyustP" {
                        supply.get_or_insert(q);
                    } else {
                        extract.get_or_insert(q);
                    }
                }
            }
            ElementKind::Opening(o) if o.is_penetration() && hole.is_none() => {
                if let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) {
                    let t = o.penetration_label(o.sill + w.base_offset);
                    if !t.is_empty() {
                        hole = Some(t);
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    if let Some(d) = round {
        out.push(format!(
            "Ø{} - {}",
            num(d, 0),
            tr("diameter of a round duct, mm")
        ));
    }
    if let Some((w, h)) = rect {
        out.push(format!(
            "{}/{} - {}",
            num(w, 0),
            num(h, 0),
            tr("width/height of a rectangular duct, mm")
        ));
    }
    if let Some(z) = axis {
        out.push(format!(
            "OS {} NP - {}",
            num(z, 0),
            tr("height of the duct's axis above the floor (NP), mm")
        ));
    }
    if let Some(z) = bottom {
        out.push(format!(
            "SH {} NP - {}",
            num(z, 0),
            tr("height of the duct's bottom edge above the floor (NP), mm")
        ));
    }
    if let Some(q) = supply {
        out.push(format!(
            "+{} m3/h - {}",
            num(q, 0),
            tr("volume flow of the air supplied")
        ));
    }
    if let Some(q) = extract {
        out.push(format!(
            "-{} m3/h - {}",
            num(q, 0),
            tr("volume flow of the air extracted")
        ));
    }
    // the rooms' air under their tags, as the office's legend explains it
    if room_air_drawn(model) {
        let air = room_air(model);
        let mut rooms: Vec<_> = air
            .iter()
            .filter(|(r, _)| {
                !matches!(model.get(**r).map(|e| &e.kind), Some(ElementKind::Room(x)) if x.air_tag_off)
            })
            .collect();
        rooms.sort_by_key(|(id, _)| **id);
        let q = |f: fn(&RoomAir) -> f64| rooms.iter().map(|(_, a)| f(a)).find(|q| *q > 0.05);
        if let Some(p) = q(|a| a.supply) {
            out.push(format!(
                "P: {} m3/h - {}",
                num(p, 1),
                tr("volume flow of the air supplied into the room")
            ));
        }
        if let Some(o) = q(|a| a.extract) {
            out.push(format!(
                "O: {} m3/h - {}",
                num(o, 1),
                tr("volume flow of the air extracted from the room")
            ));
        }
        if let Some(i) = rooms.iter().find_map(|(_, a)| a.changes) {
            out.push(format!(
                "I = {} x/h - {}",
                num((i * 10.0).round() / 10.0, 1),
                tr("air changes in the room an hour")
            ));
        }
    }
    if let Some(t) = hole {
        out.push(format!(
            "{t} - {}",
            tr("hole through the wall: its size, mm; sp. = its bottom edge above the floor, mm")
        ));
    }
    out
}

/// The notes of a VZT legend, as the office's legend closes.
pub fn notes() -> Vec<String> {
    [
        "Before starting work on site and making any element for the building, measure the actual dimensions on site!",
        "The designer bears no responsibility for changes made without the designer's written consent!",
        "The contractor must inform the designer without delay of any errors found in the documentation!",
        "The technical report is an inseparable part of the project documentation!",
    ]
    .into_iter()
    .map(tr)
    .collect()
}

const HEAD: f64 = 3.2;
const TEXT: f64 = 2.2;
const LINE: f64 = 3.6;
/// The symbols' height on paper, mm: as a 1:50 plan draws them.
const SYMBOL_H: f64 = 2.0;

#[allow(clippy::too_many_arguments)]
fn text(
    items: &mut Vec<PlanItem>,
    id: ElementId,
    at: DVec2,
    t: &str,
    size: f64,
    rgb: Option<[f32; 3]>,
    align: Anchor,
    bold: bool,
) {
    items.push(PlanItem::Text {
        id,
        at,
        text: t.to_string(),
        size,
        align,
        mm: 1.0,
        rgb,
        bold,
    });
}

/// A circle of `r` about `c` as a closed line in `rgb`.
fn ring(c: DVec2, r: f64) -> Vec<DVec2> {
    (0..=32)
        .map(|i| {
            let a = i as f64 / 32.0 * std::f64::consts::TAU;
            c + DVec2::new(a.cos(), a.sin()) * r
        })
        .collect()
}

/// The symbols' rows from `y` down, the sample in the first column
/// (`ind` wide), the words `tw` wide; the next row's top.
pub fn draw_symbols(
    items: &mut Vec<PlanItem>,
    view: ElementId,
    model: &Model,
    mut y: f64,
    ind: f64,
    tw: f64,
) -> f64 {
    let rows = symbols(model);
    if rows.is_empty() {
        return y;
    }
    text(
        items,
        view,
        DVec2::new(0.0, y - HEAD / 2.0),
        &tr("SYMBOLS"),
        HEAD,
        None,
        Anchor::Start,
        false,
    );
    y -= HEAD + 3.0;
    for (s, words) in &rows {
        let lines = wrap(words, tw, TEXT);
        let words_h = lines.len() as f64 * LINE;
        let tall = words_h.max(7.0);
        let c = DVec2::new((ind - 4.0) / 2.0, y - tall / 2.0);
        match s {
            Symbol::Valve(kind, rgb) => {
                let sym = crate::valves::symbol(kind, c, DVec2::X, SYMBOL_H);
                for [a, b] in sym.segs {
                    items.push(PlanItem::Curve {
                        id: view,
                        points: vec![a, b],
                        rgb: *rgb,
                        dashed: false,
                        width: 0.0,
                    });
                }
                for (o, r) in sym.circles {
                    items.push(PlanItem::Curve {
                        id: view,
                        points: ring(o, r),
                        rgb: *rgb,
                        dashed: false,
                        width: 0.0,
                    });
                }
                for points in sym.fills {
                    items.push(PlanItem::Shade {
                        id: view,
                        points,
                        rgb: *rgb,
                    });
                }
                if let Some(t) = sym.text {
                    // as the plan letters it: beside the symbol
                    text(
                        items,
                        view,
                        c + DVec2::new(0.0, -0.4),
                        t,
                        1.2,
                        Some(*rgb),
                        Anchor::Middle,
                        true,
                    );
                }
            }
            Symbol::Object(strokes) => {
                let Some(first) = strokes.first() else {
                    continue;
                };
                let (lo, hi) = strokes
                    .iter()
                    .flat_map(|(a, b)| [*a, *b])
                    .fold((first.0, first.0), |(lo, hi), p| (lo.min(p), hi.max(p)));
                let size = (hi - lo).max(DVec2::splat(1e-6));
                // as a 1:50 plan draws it, shrunk to fit its row
                let k = 20.0_f64.min((ind - 6.0) / size.x).min(6.5 / size.y);
                let mid = (lo + hi) / 2.0;
                for (a, b) in strokes {
                    items.push(PlanItem::Line {
                        id: view,
                        pen: Pen::Projection,
                        a: c + (*a - mid) * k,
                        b: c + (*b - mid) * k,
                    });
                }
            }
            Symbol::Position(label) => {
                let green = crate::mep::LABEL_GREEN;
                let r = 2.6;
                items.push(PlanItem::Curve {
                    id: view,
                    points: ring(c, r),
                    rgb: green,
                    dashed: false,
                    width: 0.0,
                });
                text(
                    items,
                    view,
                    c,
                    label,
                    2.2,
                    Some(green),
                    Anchor::Middle,
                    false,
                );
            }
        }
        let mut ty = y - (tall - words_h) / 2.0;
        for l in lines {
            text(
                items,
                view,
                DVec2::new(ind, ty - LINE / 2.0),
                &l,
                TEXT,
                None,
                Anchor::Start,
                false,
            );
            ty -= LINE;
        }
        y -= tall + 1.0;
    }
    y - 3.0
}

/// What the plan's labels mean, a line each over the legend's width;
/// the next row's top.
pub fn draw_abbreviations(
    items: &mut Vec<PlanItem>,
    view: ElementId,
    model: &Model,
    mut y: f64,
    width: f64,
) -> f64 {
    let rows = abbreviations(model);
    if rows.is_empty() {
        return y;
    }
    for r in &rows {
        // the explanation in capitals as the office's legend, the label
        // as the plan writes it ("sp.", "m3/h")
        let r = match r.split_once(" - ") {
            Some((label, what)) => format!("{label} - {}", what.to_uppercase()),
            None => r.clone(),
        };
        for l in wrap(&r, width, TEXT) {
            text(
                items,
                view,
                DVec2::new(0.0, y - LINE / 2.0),
                &l,
                TEXT,
                None,
                Anchor::Start,
                false,
            );
            y -= LINE;
        }
        y -= 0.6;
    }
    y - 3.0
}

/// The list of machines and equipment as a table `width` wide from
/// `x0`: position, description, unit, how many; the next row's top.
pub fn draw_list(
    items: &mut Vec<PlanItem>,
    view: ElementId,
    groups: &[Group],
    mut y: f64,
    x0: f64,
    width: f64,
) -> f64 {
    if groups.is_empty() {
        return y;
    }
    text(
        items,
        view,
        DVec2::new(x0 + 0.0, y - HEAD / 2.0),
        &tr("LIST OF MACHINES AND EQUIPMENT"),
        HEAD,
        None,
        Anchor::Start,
        false,
    );
    y -= HEAD + 2.5;
    let (pos_w, unit_w, count_w) = (12.0, 10.0, 16.0);
    let desc_x = pos_w;
    let desc_w = (width - pos_w - unit_w - count_w - 2.0).max(30.0);
    let unit_x = desc_x + desc_w + 2.0 + unit_w / 2.0;
    let count_x = width - 1.0;
    let rule = |items: &mut Vec<PlanItem>, y: f64, heavy: bool| {
        items.push(PlanItem::Line {
            id: view,
            pen: if heavy { Pen::Cut } else { Pen::Projection },
            a: DVec2::new(x0 + 0.0, y),
            b: DVec2::new(x0 + width, y),
        })
    };
    rule(items, y, true);
    let head_y = y - LINE / 2.0 - 0.4;
    text(
        items,
        view,
        DVec2::new(x0 + 0.5, head_y),
        &tr("Pos."),
        TEXT,
        None,
        Anchor::Start,
        true,
    );
    text(
        items,
        view,
        DVec2::new(x0 + desc_x, head_y),
        &tr("Description"),
        TEXT,
        None,
        Anchor::Start,
        true,
    );
    text(
        items,
        view,
        DVec2::new(x0 + unit_x, head_y),
        &tr("M. u."),
        TEXT,
        None,
        Anchor::Middle,
        true,
    );
    text(
        items,
        view,
        DVec2::new(x0 + count_x, head_y),
        &tr("Amount"),
        TEXT,
        None,
        Anchor::End,
        true,
    );
    y -= LINE + 0.8;
    rule(items, y, false);
    y -= 0.8;
    for g in groups {
        y -= 0.6;
        for l in wrap(&g.title, width, TEXT) {
            text(
                items,
                view,
                DVec2::new(x0 + width / 2.0, y - LINE / 2.0),
                &l,
                TEXT,
                None,
                Anchor::Middle,
                true,
            );
            y -= LINE;
        }
        y -= 0.4;
        for it in &g.items {
            let top = y;
            text(
                items,
                view,
                DVec2::new(x0 + 0.5, top - LINE / 2.0),
                &it.pos,
                TEXT,
                Some(crate::mep::LABEL_GREEN),
                Anchor::Start,
                false,
            );
            text(
                items,
                view,
                DVec2::new(x0 + unit_x, top - LINE / 2.0),
                &it.unit,
                TEXT,
                None,
                Anchor::Middle,
                false,
            );
            text(
                items,
                view,
                DVec2::new(x0 + count_x, top - LINE / 2.0),
                &it.count.to_string(),
                TEXT,
                None,
                Anchor::End,
                false,
            );
            for (k, line) in it.lines.iter().enumerate() {
                let line = if k == 0 {
                    line.clone()
                } else {
                    format!("- {line}")
                };
                for l in wrap(&line, desc_w, TEXT) {
                    text(
                        items,
                        view,
                        DVec2::new(x0 + desc_x, y - LINE / 2.0),
                        &l,
                        TEXT,
                        None,
                        Anchor::Start,
                        false,
                    );
                    y -= LINE;
                }
            }
            y -= 0.8;
            rule(items, y + 0.4, false);
        }
    }
    y - 3.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_the_office_writes_them() {
        assert_eq!(num(8.5, 1), "8,5");
        assert_eq!(num(27.0, 1), "27");
        assert_eq!(num(3283.0, 0), "3283");
    }

    /// P, O and I under a room's tag only in a VZT plan, and only where
    /// the plan and the room have them on (George 2026-12-14: "musí sa
    /// to dať zapnúť vypnúť, niekedy odvetrávam iba niektoré miestnosti").
    #[test]
    fn the_rooms_air_shows_only_in_vzt_plans_and_can_be_switched_off() {
        use creabim_core::mep::Pipe;
        use creabim_core::{Document, Element, Transaction, View};
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let room = Element::new(
            "Izba",
            ElementKind::Room(creabim_core::Room::new(level, DVec2::new(2.5, 3.0))),
        );
        let room_id = room.id;
        doc.commit(Transaction::new("room").insert(room)).unwrap();
        let room = room_id;
        let o = creabim_core::room::outline(doc.model(), room).unwrap();
        let mid = o.iter().copied().sum::<DVec2>() / o.len() as f64;
        let duct = Element::new(
            "Duct",
            ElementKind::Pipe(Pipe {
                level,
                system: "VZP".into(),
                start: (mid - DVec2::X * 0.3).extend(2.5),
                end: (mid + DVec2::X * 0.3).extend(2.5),
                pipe_type: "VZK".into(),
                nominal_mm: 125.0,
                outer_mm: 125.0,
                inner_mm: 125.0,
                height_mm: None,
                insulation_mm: 0.0,
                insulation_set: true,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            }),
        );
        let mut inlet = creabim_core::mep::Valve::new(duct.id, 0.5, "vyustP");
        inlet.flow_m3h = Some(60.0);
        let inlet = Element::new("Inlet", ElementKind::Valve(inlet));
        let mut plan = Element::new("VZT", ElementKind::View(View::plan(level)));
        if let ElementKind::View(v) = &mut plan.kind {
            creabim_core::viewmodes::Purpose::Trade(Trade::Ventilation).apply(v);
            v.trade = Some(Trade::Ventilation);
        }
        let mut arch = Element::new("ASR", ElementKind::View(View::plan(level)));
        let plan_id = plan.id;
        let arch_id = arch.id;
        if let ElementKind::View(v) = &mut arch.kind {
            v.trade = None;
        }
        let tags = [plan_id, arch_id].map(|v| {
            Element::new(
                "Room tag",
                ElementKind::Tag(creabim_core::Tag::new(v, room, DVec2::ZERO)),
            )
        });
        let [t1, t2] = tags;
        doc.commit(
            Transaction::new("t")
                .insert(duct)
                .insert(inlet)
                .insert(plan)
                .insert(arch)
                .insert(t1)
                .insert(t2),
        )
        .unwrap();
        let air = room_air(doc.model());
        let a = &air[&room];
        assert_eq!(a.supply, 60.0);
        assert_eq!(a.lines()[0], "P: 60 m3/h");
        assert!(a.lines()[1].starts_with("I = "));
        assert!(room_air_drawn(doc.model()));
        let tag_has_air = |m: &Model, view: ElementId| {
            let ElementKind::View(v) = &m.get(view).unwrap().kind else {
                unreachable!()
            };
            crate::annotate::annotations(m, view, v).iter().any(
                |i| matches!(i, crate::PlanItem::Annotation { item, .. } if item.text.contains("P: 60 m3/h")),
            )
        };
        assert!(tag_has_air(doc.model(), plan_id));
        assert!(!tag_has_air(doc.model(), arch_id));
        // the room switched off
        let mut m = doc.model().clone();
        let old = m.get(room).unwrap().clone();
        let mut now = old.clone();
        if let ElementKind::Room(r) = &mut now.kind {
            r.air_tag_off = true;
        }
        Transaction::new("t")
            .replace(old, now)
            .apply(&mut m)
            .unwrap();
        assert!(!tag_has_air(&m, plan_id));
        assert!(!room_air_drawn(&m));
        // the plan switched off
        let mut m = doc.model().clone();
        let old = m.get(plan_id).unwrap().clone();
        let mut now = old.clone();
        if let ElementKind::View(v) = &mut now.kind {
            v.room_air_off = true;
        }
        Transaction::new("t")
            .replace(old, now)
            .apply(&mut m)
            .unwrap();
        assert!(!tag_has_air(&m, plan_id));
        assert!(!room_air_drawn(&m));
    }
}
