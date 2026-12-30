//! What the reports say of the building services, read from the model:
//! the pipes of a system with their types (the maker's product), sizes
//! and insulation, the devices placed (heat source, manifolds,
//! radiators, the water meter shaft), the rooms they stand in, and the
//! calculations' written results (heat loss, underfloor heating, water,
//! circulation, expansion vessel) with the settings they ran with.

use super::{n, thousands, Ctx};
use creabim_core::mep::Pipe;
use creabim_core::objects::{ObjectCategory, ObjectType};
use creabim_core::results::{self, CalcValue};
use creabim_core::{words, Element, ElementId, ElementKind, Model, Object};
use creabim_services::pipe_types;
use creabim_services::waterdemand;

/// The pipes of system `code`, with their elements.
pub fn pipes<'a>(model: &'a Model, code: &str) -> Vec<(&'a Element, &'a Pipe)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if p.system == code => Some((e, p)),
            _ => None,
        })
        .collect()
}

/// The type of a pipe, as the catalogue has it.
pub fn pipe_type(p: &Pipe) -> Option<&'static pipe_types::PipeType> {
    pipe_types::by_id(&p.pipe_type)
}

/// A pipe is laid in the ground (a service pipe, the drains under the
/// floor slab).
pub fn in_ground(p: &Pipe) -> bool {
    pipe_type(p).is_some_and(|t| t.in_ground)
}

/// A pipe lies out of the building: under no slab in plan (its middle).
pub fn outside_building(model: &Model, p: &Pipe) -> bool {
    let mid = (p.start.truncate() + p.end.truncate()) / 2.0;
    !model.iter().any(|e| match &e.kind {
        ElementKind::Slab(s) => {
            s.boundary.len() > 2 && creabim_core::polygon::contains(&s.boundary, mid)
        }
        _ => false,
    })
}

/// An inspection chamber by its kind and size, no maker (George
/// 2026-12-16): "plastová revízna šachta Ø 425 mm" of `site-tegra-425`.
pub fn chamber_kind(model: &Model, e: &Element) -> String {
    let key = catalogue_key(creabim_core::objects::type_of(model, e));
    match key
        .strip_prefix("site-tegra-")
        .and_then(|d| d.split('-').next())
        .and_then(|d| d.parse::<u32>().ok())
    {
        Some(d) => format!("plastová revízna šachta Ø {d} mm"),
        None => object_name(e),
    }
}

/// The vent heads on the foul stacks, by the pipes they end: "vetracou
/// hlavicou na potrubí 110x5,3"; none where none is drawn.
pub fn vent_heads(model: &Model) -> Option<String> {
    let mut on: Vec<(&Element, &Pipe)> = vec![];
    for e in model.iter() {
        let ElementKind::Valve(v) = &e.kind else {
            continue;
        };
        if v.kind != "hlavica" {
            continue;
        }
        if let Some(pe) = model.get(v.pipe) {
            if let ElementKind::Pipe(p) = &pe.kind {
                on.push((pe, p));
            }
        }
    }
    if on.is_empty() {
        return None;
    }
    let sizes = sizes(&on);
    Some(if on.len() == 1 {
        format!("vetracou hlavicou na potrubí {}", sizes.join(", "))
    } else {
        format!(
            "vetracími hlavicami ({} ks) na potrubí {}",
            on.len(),
            sizes.join(", ")
        )
    })
}

/// The air admittance valves on the foul pipes.
pub fn air_valves(model: &Model) -> usize {
    model
        .iter()
        .filter(|e| matches!(&e.kind, ElementKind::Valve(v) if v.kind == "privzdus"))
        .count()
}

/// The names of the pipe types of `pipes`, each once, in order.
pub fn type_names(pipes: &[(&Element, &Pipe)]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (_, p) in pipes {
        // by material, no maker named (George 2026-12-16)
        let name = pipe_type(p).map_or(p.pipe_type.clone(), |t| t.neutral_name());
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The sizes of `pipes` as their types label them, smallest first.
pub fn sizes(pipes: &[(&Element, &Pipe)]) -> Vec<String> {
    let mut v: Vec<(f64, String)> = vec![];
    for (_, p) in pipes {
        let label = match pipe_type(p) {
            Some(t) => t.size_label(p.nominal_mm, p.height_mm),
            None => n(p.nominal_mm, 0),
        };
        if !v.iter().any(|(_, l)| *l == label) {
            v.push((p.nominal_mm, label));
        }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().map(|x| x.1).collect()
}

/// The largest of `pipes`: its size as its type labels it.
pub fn largest(pipes: &[(&Element, &Pipe)]) -> Option<String> {
    let (_, p) = pipes
        .iter()
        .max_by(|a, b| a.1.nominal_mm.total_cmp(&b.1.nominal_mm))?;
    Some(match pipe_type(p) {
        Some(t) => t.size_label(p.nominal_mm, p.height_mm),
        None => n(p.nominal_mm, 0),
    })
}

/// The insulation thicknesses of `pipes`, mm, each once.
pub fn insulations(pipes: &[(&Element, &Pipe)]) -> Vec<f64> {
    let mut v: Vec<f64> = vec![];
    for (_, p) in pipes {
        let t = p.insulation();
        if t > 0.0 && !v.iter().any(|x| (x - t).abs() < 0.05) {
            v.push(t);
        }
    }
    v.sort_by(f64::total_cmp);
    v
}

/// The least fall of the runs of `pipes`, per cent (stacks left out).
pub fn least_fall(pipes: &[(&Element, &Pipe)]) -> Option<f64> {
    pipes
        .iter()
        .filter(|(_, p)| !p.is_vertical())
        .filter_map(|(_, p)| {
            let d = p.end - p.start;
            let run = d.truncate().length();
            (run > 0.3).then(|| d.z.abs() / run * 100.0)
        })
        .filter(|f| *f > 0.05)
        .min_by(f64::total_cmp)
}

/// "a, b a c".
pub fn and_list(items: &[String]) -> String {
    match items.len() {
        0 => String::new(),
        1 => items[0].clone(),
        _ => format!(
            "{} a {}",
            items[..items.len() - 1].join(", "),
            items[items.len() - 1]
        ),
    }
}

/// The objects of the model with their types.
pub fn objects(model: &Model) -> Vec<(&Element, &Object, Option<&ObjectType>)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Object(o) => Some((e, o, creabim_core::objects::type_of(model, e))),
            _ => None,
        })
        .collect()
}

/// The catalogue key of an object's type ("heat-tcvonkmidea-10").
pub fn catalogue_key(t: Option<&ObjectType>) -> &str {
    t.and_then(|t| t.catalogue.as_deref())
        .map(|c| c.rsplit('/').next().unwrap_or(c))
        .unwrap_or("")
}

/// The ventilation units and fans of the model by kind, without their
/// makers (George 2026-12-16), counted: "4 ks decentrálna vetracia
/// jednotka s rekuperáciou tepla".
pub fn vent_units(model: &Model) -> Vec<String> {
    let mut v = vec![];
    for (_, _, t) in objects(model) {
        let c = t.and_then(|t| t.catalogue.as_deref()).unwrap_or("");
        let k = catalogue_key(t);
        let name = if c.starts_with("vzt/dec/") {
            "decentrálna vetracia jednotka s rekuperáciou tepla"
        } else if c.starts_with("vzt/duplex/") || c.starts_with("vzt/rek/") {
            "centrálna vetracia jednotka s rekuperáciou tepla"
        } else if k.contains("fan") || k.starts_with("td-") {
            "odsávací ventilátor"
        } else {
            continue;
        };
        v.push(name.to_string());
    }
    counted(v)
}

/// An object's name in Slovak.
pub fn object_name(e: &Element) -> String {
    words::sk(e.name.trim())
}

/// The name of the room `o` stands in, if any.
pub fn room_of(model: &Model, o: &Object) -> Option<String> {
    for e in model.iter() {
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        if r.level != o.level {
            continue;
        }
        let Some(s) = creabim_core::room::shape(model, e.id) else {
            continue;
        };
        if creabim_core::polygon::contains(&s.outline, o.position) {
            return Some(e.name.trim().to_string());
        }
    }
    None
}

/// The names of objects of the same name counted: "2× KORADO …".
pub fn counted(names: Vec<String>) -> Vec<String> {
    let mut v: Vec<(String, usize)> = vec![];
    for n in names {
        match v.iter_mut().find(|x| x.0 == n) {
            Some(x) => x.1 += 1,
            None => v.push((n, 1)),
        }
    }
    v.into_iter()
        .map(|(n, k)| if k > 1 { format!("{k} ks {n}") } else { n })
        .collect()
}

/// A written calculation's value for the whole system `code`.
pub fn system_value(model: &Model, calc: &str, code: &str, key: &str) -> Option<CalcValue> {
    let r = results::results(model);
    let set = r.sets.iter().find(|s| s.calc == calc)?;
    set.systems
        .iter()
        .find(|(c, _)| c == code)
        .and_then(|(_, vals)| vals.iter().find(|v| v.key == key).cloned())
}

/// The same, a number in its unit.
pub fn system_num(model: &Model, calc: &str, code: &str, key: &str) -> Option<f64> {
    system_value(model, calc, code, key).and_then(|v| v.number())
}

/// A number the designer set in a written calculation's window
/// (`p_sv` of "expvessel"), read from its saved settings.
pub fn setting_num(model: &Model, calc: &str, key: &str) -> Option<f64> {
    creabim_core::results::settings_of::<serde_json::Value>(model, calc)?
        .get(key)?
        .as_f64()
}

/// The same as text.
pub fn system_text(model: &Model, calc: &str, code: &str, key: &str) -> Option<String> {
    system_value(model, calc, code, key).map(|v| v.shown())
}

/// A written calculation's values of each element: (element, values).
pub fn element_values(model: &Model, calc: &str) -> Vec<(ElementId, Vec<CalcValue>)> {
    let r = results::results(model);
    r.sets
        .iter()
        .find(|s| s.calc == calc)
        .map(|s| s.elements.clone())
        .unwrap_or_default()
}

/// A value of `vals` by its key.
pub fn value(vals: &[CalcValue], key: &str) -> Option<f64> {
    vals.iter().find(|v| v.key == key).and_then(|v| v.number())
}

/// The water demand by vyhláška MŽP SR č. 684/2006 Z. z., as the water
/// calculation's settings hold it (its persons and their flats, the
/// commune): none where it was not set and written.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterDemand {
    pub persons: u32,
    /// Specific demand, l per person a day, the decree's changes taken.
    pub litres: f64,
    /// The flats' kind as the decree words it.
    pub flat: String,
    pub commune: String,
    pub kd: f64,
    pub kh: f64,
    /// Qp, Qm l a day; Qh l an hour; Qr m³ a year.
    pub qp: f64,
    pub qm: f64,
    pub qh: f64,
    pub qr: f64,
    /// The waste water's year, m³.
    pub sewage_qr: f64,
    pub sewage_qp: f64,
}

pub fn water_demand(model: &Model) -> Option<WaterDemand> {
    let inputs: creabim_services::servicecalc::ServiceInputs =
        results::settings_of(model, "water")?;
    if inputs.dwellings.is_empty() {
        return None;
    }
    let v = waterdemand::values_of(model);
    let mut all = vec![];
    let (mut persons, mut litres, mut flat) = (0, 0.0, String::new());
    for (k, d) in inputs.dwellings.iter().enumerate() {
        let c = inputs.consumers.get(k).cloned().unwrap_or_default();
        all.extend(waterdemand::parts(
            d,
            &c,
            inputs.commune,
            inputs.housing_estate,
            &v,
        ));
        if d.persons > 0 {
            persons += d.persons;
            litres = v.dwelling_litres(d);
            flat = words::sk(d.flat.name());
        }
    }
    let t = waterdemand::total(&all);
    if t.qp <= 0.0 {
        return None;
    }
    let s = waterdemand::sewage(&all);
    Some(WaterDemand {
        persons,
        litres,
        flat,
        commune: words::sk(inputs.commune.name()),
        kd: v.kd(inputs.commune),
        kh: v.kh(inputs.housing_estate),
        qp: t.qp,
        qm: t.qm,
        qh: t.qh,
        qr: t.qr_m3,
        sewage_qr: s.qr_m3,
        sewage_qp: s.qp,
    })
}

/// The water demand as the reports' list (B: bullets; ZTI the same).
pub fn water_demand_lines(w: &WaterDemand) -> Vec<String> {
    vec![
        format!("Počet obyvateľov: {}", w.persons),
        format!(
            "Špecifická potreba vody ({}): {} l.osoba⁻¹.deň⁻¹",
            w.flat,
            n(w.litres, 2)
        ),
        format!(
            "Priemerná denná potreba vody Qp = {} × {} = {} l/deň = {} l/s",
            w.persons,
            n(w.litres, 2),
            n(w.qp, 2),
            n(w.qp / 86_400.0, 4)
        ),
        format!(
            "Súčiniteľ dennej nerovnomernosti kd ({}) = {}",
            w.commune,
            n(w.kd, 2)
        ),
        format!(
            "Maximálna denná potreba vody Qm = Qp · kd = {} × {} = {} l/deň = {} l/s",
            n(w.qp, 2),
            n(w.kd, 2),
            n(w.qm, 2),
            n(w.qm / 86_400.0, 4)
        ),
        format!("Súčiniteľ hodinovej nerovnomernosti kh = {}", n(w.kh, 2)),
        format!(
            "Maximálna hodinová potreba vody Qh = Qm · kh / 24 = {} × {} / 24 = {} l/h = {} l/s",
            n(w.qm, 2),
            n(w.kh, 2),
            n(w.qh, 2),
            n(w.qh / 3600.0, 4)
        ),
        format!("Ročná potreba vody Qrok = {} m³/rok", n(w.qr, 2)),
    ]
}

/// "Qrok = Qp × 365 = 540 l/deň × 365 = 197 100 l/rok = 197,10 m³/rok"
/// of the waste water.
pub fn sewage_line(w: &WaterDemand) -> String {
    format!(
        "Qrok = Qp × 365 = {} l/deň × 365 = {} l/rok = {} m³/rok",
        n(w.sewage_qp, 2),
        thousands(w.sewage_qp * 365.0),
        n(w.sewage_qr, 2)
    )
}

/// The roofs' rain water as the reports reckon it (STN EN 12056-3 with
/// STN 73 6760, Q = i · A · C, i = 0,03 l/(s·m²), C = 1,0).
#[derive(Clone, Debug, PartialEq)]
pub struct RoofRunoff {
    /// The roofs' plan projection with their overhangs (the eaves'
    /// outline, the faces' plan areas), m²: what the rain falls on.
    pub plan_m2: f64,
    /// The roof planes' own (sloped) area, as the roof drawing's note
    /// "Plocha strešných rovín" gives it, m².
    pub planes_m2: f64,
    pub coef: f64,
    pub q_ls: f64,
    /// Each downpipe drawn: its mark, the plan area draining to it by its
    /// gutter (m²), its flow (l/s).
    pub downpipes: Vec<(String, f64, f64)>,
}

/// The roofs' rain water. The plan area is the roof's whole projection,
/// its overhangs too (the roof's own outline is the walls' line: on RD
/// Baláž 177,14 m² against 223,06 m² of eaves, George 2026-12-16).
pub fn roof_runoff(model: &Model) -> Option<RoofRunoff> {
    let plan: f64 = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Roof(r) if r.boundary.len() > 2 => Some(
                r.faces()
                    .iter()
                    .map(|f| creabim_core::polygon::signed_area2(&f.outline).abs() / 2.0)
                    .sum::<f64>(),
            ),
            _ => None,
        })
        .sum();
    if plan <= 0.0 {
        return None;
    }
    let c = creabim_services::storm::runoff_coef(0.0);
    let i = creabim_services::storm::INTENSITY;
    // the area each downpipe takes off its gutter
    let mut areas: std::collections::HashMap<ElementId, f64> = Default::default();
    for e in model.iter() {
        if let ElementKind::Flashing(f) = &e.kind {
            if matches!(f.item, creabim_core::flashing::FlashingItem::Gutter(_)) {
                for (pipe, a) in creabim_core::flashing::catchment(model, e.id) {
                    *areas.entry(pipe).or_default() += a;
                }
            }
        }
    }
    let mut downpipes: Vec<(String, f64, f64)> = crate::rainplan::feet(model)
        .into_iter()
        .filter_map(|f| {
            let a = *areas.get(&f.id)?;
            Some((f.mark, a, i * a * c))
        })
        .collect();
    downpipes.sort_by(|a, b| {
        let k = |m: &str| {
            m.trim_start_matches(|c: char| !c.is_ascii_digit())
                .parse::<u32>()
                .unwrap_or(0)
        };
        k(&a.0).cmp(&k(&b.0)).then(a.0.cmp(&b.0))
    });
    Some(RoofRunoff {
        plan_m2: plan,
        planes_m2: creabim_core::flashing::roof_figures(model).area,
        coef: c,
        q_ls: i * plan * c,
        downpipes,
    })
}

/// Where the downpipes drawn take the rain water, as a report says it
/// after "zvody, ktoré budú …": onto the ground where no rainwater pipe
/// leads a downpipe on from its foot (the ZTI plans write "Vyviesť nad
/// rastlým terénom" there), into a soakaway or a retention tank placed
/// where all are led on; none where no downpipe is drawn, or where the
/// pipes led on reach nothing the model names.
pub fn rain_destination(model: &Model) -> Option<String> {
    // one ending on a lower roof goes on by that roof's own downpipes
    let mut feet = crate::rainplan::feet(model);
    feet.retain(|f| !f.onto_roof);
    if feet.is_empty() {
        return None;
    }
    let marks = |v: Vec<&crate::rainplan::Foot>| {
        and_list(&v.iter().map(|f| f.mark.clone()).collect::<Vec<_>>())
    };
    let free: Vec<_> = feet.iter().filter(|f| !f.led_away).collect();
    let led: Vec<_> = feet.iter().filter(|f| f.led_away).collect();
    let ground = "vyústené na terén (vyvedené nad rastlým terénom)";
    let placed = objects(model).into_iter().find_map(|(_, _, t)| {
        let k = catalogue_key(t);
        if creabim_core::catalogue::soakwell::is_well(k) {
            Some("do vŕtanej vsakovacej studne")
        } else if k.starts_with("site-retention") {
            Some("do retenčnej nádrže")
        } else if k.starts_with("site-soakaway") {
            Some("do vsakovacieho systému")
        } else {
            None
        }
    });
    let into = placed.map(|p| format!("zaústené dažďovým potrubím {p}"));
    match (free.is_empty(), led.is_empty(), into) {
        (false, true, _) => Some(ground.to_string()),
        (true, false, Some(into)) => Some(into),
        (false, false, Some(into)) => {
            Some(format!("{} {ground}, {} {into}", marks(free), marks(led)))
        }
        _ => None,
    }
}

/// The heat source's units: (catalogue unit, the object's element).
pub fn heat_units(
    model: &Model,
) -> Vec<(creabim_core::catalogue::heat::HeatUnit, &Element, &Object)> {
    use creabim_core::catalogue::heat;
    objects(model)
        .into_iter()
        .filter_map(|(e, o, t)| {
            let (kind, size) = heat::of_key(catalogue_key(t))?;
            Some((heat::describe(kind, size), e, o))
        })
        .collect()
}

/// The objects of category `cat` whose catalogue key starts `prefix`.
pub fn objects_of<'a>(
    model: &'a Model,
    cat: ObjectCategory,
    prefix: &[&str],
) -> Vec<(&'a Element, &'a Object, Option<&'a ObjectType>)> {
    objects(model)
        .into_iter()
        .filter(|(_, _, t)| t.is_some_and(|t| t.category == cat))
        .filter(|(_, _, t)| {
            let k = catalogue_key(*t);
            prefix.is_empty() || prefix.iter().any(|p| k.starts_with(p))
        })
        .collect()
}

/// The radiators and towel rails placed: what each is, by its kind and
/// size, without its maker (George 2026-12-16), with its output at
/// 75/65/20 °C by the maker's table.
pub fn radiators(model: &Model) -> Vec<String> {
    use creabim_core::catalogue::radiators::{cm, Heater};
    objects(model)
        .into_iter()
        .filter_map(|(e, _, t)| {
            let k = catalogue_key(t);
            let named = k.contains("koralux")
                || k.contains("radik")
                || k.contains("rebrik")
                || k.contains("radiator");
            match Heater::of_key(k) {
                Some(Heater::Panel(p)) => Some(format!(
                    "doskové vykurovacie teleso typ {} {}×{} cm ({} W pri 75/65/20 °C)",
                    p.kind.number(),
                    cm(p.height),
                    cm(p.length),
                    thousands(p.nominal_w())
                )),
                Some(Heater::Towel(r)) => Some(format!(
                    "kúpeľňové rebríkové vykurovacie teleso {}×{} cm ({} W pri 75/65/20 °C)",
                    cm(r.height),
                    cm(r.length),
                    thousands(r.nominal_w())
                )),
                None if named => Some(object_name(e)),
                None => None,
            }
        })
        .collect()
}

/// The underfloor heating manifolds placed: the number of circuits of
/// each (its catalogue key `ufh-manifold-<range>-<n>[-wall|-bare][-right]`),
/// none where the key does not tell.
pub fn manifolds(model: &Model) -> Vec<Option<u32>> {
    objects(model)
        .into_iter()
        .filter(|(_, _, t)| catalogue_key(*t).starts_with("ufh-manifold"))
        .map(|(_, _, t)| {
            let mut k = catalogue_key(t);
            for end in ["-right", "-wall", "-bare"] {
                k = k.strip_suffix(end).unwrap_or(k);
            }
            k.rsplit('-').next().and_then(|n| n.parse().ok())
        })
        .collect()
}

/// The site objects whose catalogue key starts `prefix`.
pub fn site_objects<'a>(model: &'a Model, prefix: &str) -> Vec<(&'a Element, &'a Object)> {
    objects(model)
        .into_iter()
        .filter(|(_, _, t)| catalogue_key(*t).starts_with(prefix))
        .map(|(e, o, _)| (e, o))
        .collect()
}

/// The materials of the floors over heated rooms whose name tells an
/// underfloor heating system board ("systémová doska", HERZ, Wavin).
pub fn ufh_boards(model: &Model) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for e in model.iter() {
        if !matches!(e.kind, ElementKind::Slab(_)) {
            continue;
        }
        let Some((_, a)) = creabim_core::assembly_of(model, e) else {
            continue;
        };
        for l in &a.layers {
            let Some(m) = l.material.and_then(|m| model.get(m)) else {
                continue;
            };
            let low = m.name.to_lowercase();
            if low.contains("systémov") || low.contains("system board") || low.contains("noppen") {
                // what it is, its maker left out (George 2026-12-16)
                let name = match creabim_services::floorheat::board_kind(&m.name) {
                    Some(k) => format!("{k}, izolácia hr. {} mm", n(l.thickness * 1000.0, 0)),
                    None => words::sk(&m.name),
                };
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
    }
    out
}

/// A heating report's view of the heat loss calculation written into
/// the model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeatLoss {
    pub phi_w: f64,
    pub area_m2: f64,
    pub te: f64,
    pub te_heating: Option<f64>,
    pub days: Option<f64>,
    pub detailed: bool,
    /// The rooms by their inside temperature: (θint, names).
    pub temps: Vec<(f64, Vec<String>)>,
}

pub fn heat_loss(model: &Model) -> Option<HeatLoss> {
    let phi_w = system_num(model, "heatloss", "", "phi_hl")?;
    let mut h = HeatLoss {
        phi_w,
        area_m2: system_num(model, "heatloss", "", "area").unwrap_or(0.0),
        te: system_num(model, "heatloss", "", "te").unwrap_or(f64::NAN),
        ..Default::default()
    };
    if let Some(s) = results::settings_of::<serde_json::Value>(model, "heatloss") {
        h.te_heating = s.get("te_heating").and_then(|v| v.as_f64());
        h.days = s.get("heating_days").and_then(|v| v.as_f64());
        h.detailed = s.get("method").and_then(|v| v.as_str()) == Some("Detailed");
    }
    for (id, vals) in element_values(model, "heatloss") {
        let (Some(ti), Some(e)) = (value(&vals, "ti"), model.get(id)) else {
            continue;
        };
        let name = e.name.trim().to_lowercase();
        match h.temps.iter_mut().find(|t| (t.0 - ti).abs() < 0.05) {
            Some(t) => {
                if !t.1.contains(&name) {
                    t.1.push(name)
                }
            }
            None => h.temps.push((ti, vec![name])),
        }
    }
    h.temps.sort_by(|a, b| a.0.total_cmp(&b.0));
    Some(h)
}

/// The underfloor heating's design as written into the model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FloorHeat {
    pub power_kw: f64,
    pub loops: usize,
    pub supply_c: f64,
    pub return_c: f64,
    pub mixing: bool,
    pub regulation: bool,
    pub insulation: String,
    pub spacings_mm: Vec<f64>,
    pub longest_loop_m: f64,
    /// Rooms whose floor does not give the heat they lose.
    pub short: Vec<String>,
    pub radiator_supply_c: Option<f64>,
    pub radiator_return_c: Option<f64>,
    pub has_radiators: bool,
    pub head_kpa: Option<f64>,
}

pub fn floor_heat(model: &Model) -> Option<FloorHeat> {
    let power = system_num(model, "floorheat", "", "power")?;
    let s: creabim_services::floorheat::Settings = results::settings_of(model, "floorheat")?;
    let mut f = FloorHeat {
        power_kw: power,
        loops: system_num(model, "floorheat", "", "loops")
            .unwrap_or(0.0)
            .round() as usize,
        supply_c: s.supply_c,
        return_c: s.supply_c - s.sigma_k,
        mixing: s.mixing,
        regulation: s.regulation,
        insulation: insulation_kind(s.insulation),
        head_kpa: system_num(model, "floorheat", "", "head"),
        has_radiators: !s.radiators.is_empty(),
        ..Default::default()
    };
    if f.has_radiators {
        f.radiator_supply_c = Some(s.radiator_supply_c);
        f.radiator_return_c = Some(s.radiator_return_c);
    }
    let heated = element_values(model, "floorheat");
    let short = short_spaces(model, &heated);
    for (id, vals) in heated {
        if let Some(sp) = value(&vals, "ufh_spacing") {
            if !f.spacings_mm.iter().any(|x| (x - sp).abs() < 0.5) {
                f.spacings_mm.push(sp);
            }
        }
        if let Some(l) = value(&vals, "ufh_loop_len") {
            f.longest_loop_m = f.longest_loop_m.max(l);
        }
        if short.contains(&id) {
            if let Some(e) = model.get(id) {
                f.short.push(e.name.trim().to_string());
            }
        }
    }
    f.spacings_mm.sort_by(f64::total_cmp);
    Some(f)
}

/// What a pipe insulation is made of, its maker left out (George
/// 2026-12-16): the built-in tubes (Tubolit DG Plus, MIRELON PRO) are
/// both polyethylene foam; a tube of the element library by nothing.
pub fn insulation_kind(p: creabim_services::pipeinsul::Product) -> String {
    match p.of().id.as_str() {
        "TubolitDgPlus" | "MirelonPro" => "z penového polyetylénu (PE)".into(),
        _ => String::new(),
    }
}

/// The rooms whose floor does not give the heat they lose. Rooms open to
/// each other (a room separator between them, no wall) are one space
/// and judged together: the kitchen open to the living room is heated
/// by the living room's floor too (George 2026-12-05: "je dokurena
/// obyvackovou castou, je to jedna spojena miestnost").
fn short_spaces(model: &Model, heated: &[(ElementId, Vec<CalcValue>)]) -> Vec<ElementId> {
    let loss: std::collections::HashMap<ElementId, f64> = element_values(model, "heatloss")
        .into_iter()
        .filter_map(|(id, v)| value(&v, "phi_hl").map(|x| (id, x)))
        .collect();
    let failed = |vals: &[CalcValue]| {
        let ok = vals
            .iter()
            .find(|v| v.key == "ok")
            .map(|v| v.shown())
            .unwrap_or_default();
        matches!(ok.as_str(), "nie" | "no" | "false" | "False" | "✗")
    };
    // the room separators along each heated room's outline
    let seps: Vec<Vec<ElementId>> = heated
        .iter()
        .map(|(id, _)| {
            creabim_core::room::shape(model, *id)
                .map(|s| {
                    s.bounded_by
                        .into_iter()
                        .flatten()
                        .filter(|b| {
                            matches!(
                                model.get(*b).map(|e| &e.kind),
                                Some(ElementKind::RoomSeparator(_))
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    let mut out = vec![];
    for (i, (id, vals)) in heated.iter().enumerate() {
        if !failed(vals) {
            continue;
        }
        // the space: the rooms reached over shared separators
        let mut space = vec![i];
        let mut k = 0;
        while k < space.len() {
            let a = space[k];
            for b in 0..heated.len() {
                if !space.contains(&b) && seps[a].iter().any(|s| seps[b].contains(s)) {
                    space.push(b);
                }
            }
            k += 1;
        }
        let together =
            space.len() > 1 && space.iter().all(|j| loss.contains_key(&heated[*j].0)) && {
                let phi: f64 = space.iter().map(|j| loss[&heated[*j].0]).sum();
                let given: f64 = space
                    .iter()
                    .map(|j| value(&heated[*j].1, "power").unwrap_or(0.0))
                    .sum();
                given >= phi * 0.98
            };
        if !together {
            out.push(*id);
        }
    }
    out
}

/// A context's shorthand: a pipe system's description "type sizes".
pub fn described(cx: &Ctx, code: &str) -> Option<String> {
    let p = pipes(cx.model, code);
    if p.is_empty() {
        return None;
    }
    Some(format!(
        "{} ({})",
        and_list(&type_names(&p)),
        sizes(&p).join(", ")
    ))
}
