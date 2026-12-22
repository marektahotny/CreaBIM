//! The take-offs of the services' trades, as tables: the pipes and ducts
//! by system, type and size with their lengths and the valves on them
//! by kind (ZTI, heating, ventilation), and the electrical devices by
//! kind and type with the cables and breakers of the circuits.

use crate::schedule::{Column, Row, Schedule};
use creabim_core::mep::systems;
use creabim_core::words::tr;
use creabim_core::{ElementId, ElementKind, Model, ScheduleCategory};

fn col(title: &'static str, width: f64, numeric: bool) -> Column {
    Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    }
}

fn columns(first: &'static str) -> Vec<Column> {
    vec![
        col(first, 46.0, false),
        col("Item", 70.0, false),
        col("Size", 30.0, false),
        col("Quantity", 22.0, true),
        col("Unit", 14.0, false),
    ]
}

fn metres(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

fn row(id: ElementId, cells: [String; 5]) -> Row {
    Row {
        id,
        cells: cells.into(),
        group: false,
    }
}

/// What one take-off covers (George 2026-12-03: a bill for each trade
/// to price it, each item in its trade's): a trade's systems, gas apart
/// from the plumber's water and drains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Trade(creabim_core::viewmodes::Trade),
    Gas,
}

impl Part {
    /// The parts in the order the whole list goes through them.
    pub const ALL: [Part; 5] = [
        Part::Trade(creabim_core::viewmodes::Trade::Plumbing),
        Part::Gas,
        Part::Trade(creabim_core::viewmodes::Trade::Heating),
        Part::Trade(creabim_core::viewmodes::Trade::Ventilation),
        Part::Trade(creabim_core::viewmodes::Trade::MedGas),
    ];

    /// Its code, as the drawings' numbers write the trades.
    pub fn code(self) -> &'static str {
        use creabim_core::viewmodes::Trade as T;
        match self {
            Part::Trade(T::Plumbing) => "ZTI",
            Part::Gas => "PLY",
            Part::Trade(T::Heating) => "VYK",
            Part::Trade(T::Ventilation) => "VZT",
            Part::Trade(T::MedGas) => "MED",
            Part::Trade(T::Electrical) => "ELI",
        }
    }

    /// Does it take pipes of the system `kind`?
    pub fn takes(self, kind: creabim_core::mep::SystemKind) -> bool {
        use creabim_core::mep::SystemKind as K;
        match self {
            Part::Gas => kind == K::Gas,
            Part::Trade(t) => kind != K::Other && kind != K::Gas && t.shows(kind),
        }
    }
}

/// The pipes and ducts, all the trades' (`None`, each trade's items
/// together, its code before its systems) or one trade's bill.
pub fn pipes(model: &Model, trade: Option<creabim_core::viewmodes::Trade>) -> Schedule {
    match trade {
        Some(t) => bill(model, Part::Trade(t)),
        None => whole(model),
    }
}

/// The gas's bill of materials (PLY).
pub fn gas(model: &Model) -> Schedule {
    let mut s = bill(model, Part::Gas);
    s.category = ScheduleCategory::GasList;
    s
}

/// Every trade's bill one after the other, never mixed: each row's
/// system with its trade's code before it ("ZTI · SV - Studená voda").
fn whole(model: &Model) -> Schedule {
    let mut rows = vec![];
    for part in Part::ALL {
        for mut r in bill(model, part).rows {
            r.cells[0] = format!("{} · {}", part.code(), r.cells[0]);
            rows.push(r);
        }
    }
    let listed = rows.len();
    Schedule {
        category: ScheduleCategory::PipeList,
        columns: columns("System"),
        rows,
        totals: vec![],
        listed,
        above_totals: vec![],
    }
}

/// One trade's bill: a row for each system, type and size with the
/// length laid, in the systems' order, the smallest size first; under a
/// system's pipes its fittings and valves, counted; then the pipes'
/// insulation by tube, the trade's devices by type and (heating) the
/// underfloor heating as designed.
fn bill(model: &Model, part: Part) -> Schedule {
    let trade = match part {
        Part::Trade(t) => Some(t),
        Part::Gas => None,
    };
    let mut rows = vec![];
    let mut total = 0.0;
    let heating = trade == Some(creabim_core::viewmodes::Trade::Heating);
    let fittings = creabim_services::fittings::derive(model);
    // the water pipe in the ground: the service connection apart from
    // the site pipe behind the meter (TP BVS čl. I.3, I.9)
    let parts = creabim_services::servicepart::parts(model);
    for s in systems() {
        if !part.takes(s.kind) {
            continue;
        }
        // (type's name, size's label, nominal, length, first pipe)
        let mut sizes: Vec<(String, String, f64, f64, ElementId)> = vec![];
        // (kind's name, count, first valve)
        let mut valves: Vec<(String, usize, ElementId)> = vec![];
        // the round Spiro ducts are billed as the shop sells them: the
        // duct by Ø, its fittings and couplings (George 2026-12-16)
        let mut spiro: Option<ElementId> = None;
        for e in model.iter() {
            match &e.kind {
                ElementKind::Pipe(p) if p.system == s.code && is_spiro(p) => {
                    spiro.get_or_insert(e.id);
                }
                // the underfloor heating's pipes are in its own bill
                ElementKind::Pipe(p) if p.system == s.code && !creabim_core::mep::is_ufh(e) => {
                    let t = creabim_services::pipe_types::by_id(&p.pipe_type);
                    let mut name = t.map_or(p.pipe_type.clone(), |t| t.name.clone());
                    if let Some(part) = parts.get(&e.id) {
                        name = format!("{name} – {}", tr(part.name()));
                    }
                    let size = t.map_or_else(
                        || format!("{:.0}", p.nominal_mm),
                        |t| t.size_label(p.nominal_mm, p.height_mm),
                    );
                    match sizes.iter_mut().find(|x| x.0 == name && x.1 == size) {
                        Some(x) => x.3 += p.length(),
                        None => sizes.push((name, size, p.nominal_mm, p.length(), e.id)),
                    }
                }
                ElementKind::Valve(v) => {
                    let on = matches!(model.get(v.pipe).map(|h| &h.kind),
                        Some(ElementKind::Pipe(p)) if p.system == s.code);
                    if !on {
                        continue;
                    }
                    let mut name = creabim_core::mep::valve_kind(&v.kind)
                        .map_or(v.kind.clone(), |k| k.name.to_string());
                    // a pump by its make and number, to price it
                    // (George 2026-12-04)
                    if let Some(p) = v
                        .product
                        .as_deref()
                        .and_then(creabim_services::circpump::by_id)
                        .filter(|_| v.kind == "cerpadlo")
                    {
                        name = format!(
                            "{name} {} ({}, {}, {} mm)",
                            p.full_name(),
                            p.article,
                            p.connection,
                            p.port_mm
                        );
                    }
                    // an air valve, outlet or fan as the product chosen
                    // on it (George 2026-12-16: the whole of the VZT's
                    // bill to price)
                    if let Some(title) = v.product.as_deref().and_then(|id| match v.kind.as_str() {
                        "ventilator" => creabim_services::extractfans::fan(id)
                            .map(|f| format!("{name} {} {}", f.maker, f.name)),
                        _ => creabim_services::extractfans::valve(id).map(|a| a.title()),
                    }) {
                        name = title;
                    }
                    // a drain accessory as the product it is, by its
                    // maker's code (George 2026-12-09)
                    if let Some(ElementKind::Pipe(p)) = model.get(v.pipe).map(|h| &h.kind) {
                        if let Some(a) =
                            creabim_services::drainacc::of_valve(&v.kind, p, v.product.as_deref())
                        {
                            name = if a.code.is_empty() {
                                a.label
                            } else {
                                format!("{} ({})", a.label, a.code)
                            };
                        }
                    }
                    match valves.iter_mut().find(|x| x.0 == name) {
                        Some(x) => x.1 += 1,
                        None => valves.push((name, 1, e.id)),
                    }
                }
                _ => {}
            }
        }
        sizes.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.total_cmp(&b.2)));
        let system = format!("{} - {}", s.code, tr(s.name));
        if s.kind == creabim_core::mep::SystemKind::Refrigerant {
            // a split heat pump's set: its tubes by size, their
            // insulation and the cable, each as long as the run
            // (George 2026-11-29)
            refrigerant_rows(model, s.code, &system, &mut rows, &mut total);
            sizes.clear();
        }
        for (name, size, _, length, id) in sizes {
            total += length;
            rows.push(row(
                id,
                [system.clone(), name, size, metres(length), "m".into()],
            ));
        }
        if let Some(id) = spiro {
            for l in creabim_services::extractfans::spiro_bill(model, s.code) {
                let qty = if l.unit == "m" {
                    total += l.qty;
                    metres(l.qty)
                } else {
                    format!("{:.0}", l.qty)
                };
                let unit = if l.unit == "m" { "m".into() } else { tr("pcs") };
                rows.push(row(id, [system.clone(), l.name, String::new(), qty, unit]));
            }
        }
        // the fittings where its pipes meet (heating: George 2026-11-27);
        // a refrigerant set's soft copper is bent, not joined by elbows
        // and in water and gas their reducers, as the drawings mark them
        // (George 2026-12-02)
        // every trade's, to price it exactly (George 2026-12-03: the
        // water's list had its reducers only)
        if s.kind != creabim_core::mep::SystemKind::Refrigerant {
            let found: Vec<creabim_services::fittings::Fitting> = fittings
                .iter()
                .filter(|f| f.system == s.code)
                // a Spiro run's own are in its lines above
                .filter(|f| {
                    !f.pipes.iter().all(|id| {
                        matches!(model.get(*id).map(|e| &e.kind),
                            Some(ElementKind::Pipe(p)) if is_spiro(p))
                    })
                })
                .cloned()
                .collect();
            for l in creabim_services::fittings::summary(&found) {
                let id = found
                    .iter()
                    .find(|f| f.label == l.label)
                    .and_then(|f| f.pipes.first().copied())
                    .unwrap_or_else(ElementId::new);
                let name = if l.code.is_empty() {
                    l.label
                } else {
                    format!("{} ({})", l.label, l.code)
                };
                rows.push(row(
                    id,
                    [
                        system.clone(),
                        name,
                        String::new(),
                        l.count.to_string(),
                        tr("pcs"),
                    ],
                ));
            }
        }
        for (name, n, id) in valves {
            rows.push(row(
                id,
                [
                    system.clone(),
                    name,
                    String::new(),
                    n.to_string(),
                    tr("pcs"),
                ],
            ));
        }
    }
    if heating {
        heating_rows(model, &mut rows);
    } else {
        insulation_rows(model, part, &mut rows);
        device_rows(model, part, &mut rows);
    }
    let listed = rows.len();
    // the heating's list mixes the drawn pipes with the underfloor
    // heating's, insulation and pieces: a sum of the drawn pipes alone
    // read as one of the insulation (George 2026-12-03)
    let totals = if heating {
        vec![]
    } else {
        vec![
            tr("Total"),
            String::new(),
            String::new(),
            metres(total),
            "m".into(),
        ]
    };
    Schedule {
        category: ScheduleCategory::PipeList,
        columns: columns("System"),
        rows,
        totals,
        listed,
        above_totals: vec![],
    }
}

/// A round galvanised Spiro duct of an air system.
fn is_spiro(p: &creabim_core::mep::Pipe) -> bool {
    p.kind().is_air()
        && p.pipe_type == creabim_services::extractfans::SPIRO_TYPE
        && p.height_mm.is_none()
}

/// The rows of a split heat pump's refrigerant sets: each item of
/// [`creabim_services::refrigerant::bill`] summed over the runs, the
/// copper tubes counted in the total.
fn refrigerant_rows(model: &Model, code: &str, system: &str, rows: &mut Vec<Row>, total: &mut f64) {
    // (item, size, length, first pipe, a tube)
    let mut lines: Vec<(String, String, f64, ElementId, bool)> = vec![];
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        if p.system != code {
            continue;
        }
        for l in creabim_services::refrigerant::bill(p, p.length()) {
            let tube = l.item.starts_with("Rúrka");
            match lines.iter_mut().find(|x| x.0 == l.item && x.1 == l.size) {
                Some(x) => x.2 += l.length,
                None => lines.push((l.item, l.size, l.length, e.id, tube)),
            }
        }
    }
    // tubes first, then the insulation, then the cable, as the bill
    // lists them
    let rank = |s: &str| {
        if s.starts_with("Rúrka") {
            0
        } else if s.starts_with("Izolácia") {
            1
        } else {
            2
        }
    };
    lines.sort_by_key(|a| rank(&a.0));
    for (item, size, length, id, tube) in lines {
        if tube {
            *total += length;
        }
        rows.push(row(
            id,
            [system.to_string(), item, size, metres(length), "m".into()],
        ));
    }
}

/// The insulation of a trade's drawn pipes by the maker's tube (the
/// thickness typed, else its system's: George 2026-12-03, the water's
/// list had none), a duct's or a pipe no tube fits by thickness on size.
fn insulation_rows(model: &Model, part: Part, rows: &mut Vec<Row>) {
    use creabim_core::mep::SystemKind as K;
    let s: creabim_services::floorheat::Settings =
        creabim_core::results::settings_of(model, "floorheat").unwrap_or_default();
    let insulation = tr("Insulation");
    // (item, size, quantity, first pipe, unit)
    let mut lines: Vec<(String, String, f64, ElementId, &str)> = vec![];
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        if creabim_core::mep::is_ufh(e) || !part.takes(p.kind()) {
            continue;
        }
        let mm = p.insulation();
        if mm <= 0.0 || p.kind() == K::Refrigerant {
            continue;
        }
        // a duct's is a mat wrapped round it, sold by its area: the
        // outside of the mat (George 2026-12-16)
        if p.kind().is_air() {
            let t = mm / 1000.0;
            let girth = match p.height_mm {
                Some(h) => 2.0 * (p.nominal_mm + h) / 1000.0 + 8.0 * t,
                None => std::f64::consts::PI * (p.outer_mm / 1000.0 + 2.0 * t),
            };
            let item = format!("{} {:.0} mm", insulation, mm);
            let size = String::new();
            match lines.iter_mut().find(|x| x.0 == item && x.4 == "m²") {
                Some(x) => x.2 += p.length() * girth,
                None => lines.push((item, size, p.length() * girth, e.id, "m²")),
            }
            continue;
        }
        // the water's temperature, for the tube's λ
        let medium = match p.kind() {
            K::ColdWater | K::FireWater | K::CoolingSupply | K::CoolingReturn => 10.0,
            K::HotWater | K::Circulation => 55.0,
            _ => 20.0,
        };
        let tube = if p.height_mm.is_none() && !p.kind().is_air() {
            s.insulation.tube(p.outer_mm, mm, medium)
        } else {
            None
        };
        let (item, size) = match tube {
            Some(t) => (
                if t.code.is_empty() {
                    t.name.clone()
                } else {
                    format!("{} ({})", t.name, t.code)
                },
                // the thickest made under what is asked: both written
                if t.enough {
                    format!("{} mm", t.wall_mm)
                } else {
                    format!("{} mm < {:.0} mm", t.wall_mm, t.least_mm)
                },
            ),
            None => (
                format!("{} {:.0} mm", insulation, mm),
                match p.height_mm {
                    Some(h) => format!("{:.0}/{:.0}", p.nominal_mm, h),
                    None => format!("Ø{:.0}", p.outer_mm),
                },
            ),
        };
        match lines
            .iter_mut()
            .find(|x| x.0 == item && x.1 == size && x.4 == "m")
        {
            Some(x) => x.2 += p.length(),
            None => lines.push((item, size, p.length(), e.id, "m")),
        }
    }
    for (item, size, len, id, unit) in lines {
        rows.push(row(
            id,
            [insulation.clone(), item, size, metres(len), unit.into()],
        ));
    }
}

/// Is `e` a Klartec cesspit ([`creabim_core::catalogue::cesspit`])?
fn is_cesspit(model: &Model, e: &creabim_core::Element) -> bool {
    creabim_core::objects::type_of(model, e)
        .and_then(|t| t.catalogue.as_deref())
        .is_some_and(creabim_core::catalogue::cesspit::is_cesspit)
}

/// A trade's devices standing in the model, by type, counted: the
/// sanitary ware, the air terminals and units, the medical gas outlets;
/// a gas appliance on the gas's (George 2026-12-03).
fn device_rows(model: &Model, part: Part, rows: &mut Vec<Row>) {
    use creabim_core::fixture::{self, ConnKind};
    let devices = tr("Devices");
    let mut objects: Vec<(String, usize, ElementId)> = vec![];
    for e in model.iter() {
        if !matches!(e.kind, ElementKind::Object(_)) {
            continue;
        }
        let on_gas = fixture::connectors(model, e)
            .iter()
            .any(|c| c.kind == ConnKind::P);
        let ours = match part {
            // a gas boiler is the heating's
            Part::Gas => on_gas && !creabim_core::viewmodes::Trade::Heating.owns(model, e),
            // a cesspit on the plot is the plumber's (George 2026-12-11)
            Part::Trade(t) => {
                (t.owns(model, e)
                    || (t == creabim_core::viewmodes::Trade::Plumbing && is_cesspit(model, e)))
                    && !on_gas
            }
        };
        if !ours {
            continue;
        }
        // a ventilation unit by its product, not by the room it stands
        // in ("… 1.02"), so that each is counted once by type
        let vzt = creabim_core::objects::type_of(model, e).is_some_and(|t| {
            t.catalogue
                .as_deref()
                .is_some_and(|k| k.starts_with(creabim_core::viewmodes::VZT_KEY))
        });
        let name = creabim_core::types::type_of(model, e)
            .filter(|_| vzt)
            .map_or_else(|| tr(&e.name), |(t, _)| tr(&t.name));
        match objects.iter_mut().find(|x| x.0 == name) {
            Some(x) => x.1 += 1,
            None => objects.push((name, 1, e.id)),
        }
    }
    objects.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, n, id) in objects {
        rows.push(row(
            id,
            [
                devices.clone(),
                name,
                String::new(),
                n.to_string(),
                tr("pcs"),
            ],
        ));
    }
    // the fixtures' traps, as the legend names them (George 2026-12-10:
    // "vsetky spotrebice ... cez co sa napajaju na kanalizaciu ... dopln
    // co chyba")
    if part != Part::Trade(creabim_core::viewmodes::Trade::Plumbing) {
        return;
    }
    let traps = tr("Traps");
    let mut items: Vec<(String, usize, ElementId)> = vec![];
    for e in model.iter() {
        if !matches!(e.kind, ElementKind::Object(_))
            || !creabim_core::viewmodes::Trade::Plumbing.owns(model, e)
        {
            continue;
        }
        let Some(trap) = creabim_services::fixturespec::trap_item(model, e) else {
            continue;
        };
        match items.iter_mut().find(|x| x.0 == trap) {
            Some(x) => x.1 += 1,
            None => items.push((trap, 1, e.id)),
        }
    }
    items.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, n, id) in items {
        rows.push(row(
            id,
            [traps.clone(), name, String::new(), n.to_string(), tr("pcs")],
        ));
    }
}

/// The heating's bill beyond its pipes and valves (George 2026-11-27):
/// the drawn pipes' insulation as the maker's tubes, the heat sources,
/// manifolds and radiators by type, and the underfloor heating as
/// designed (system boards, loops' pipe and coils, manifolds and their
/// cabinets, the pipes to the radiators on them and their insulation).
fn heating_rows(model: &Model, rows: &mut Vec<Row>) {
    use creabim_core::fixture::{self, ConnKind};
    use creabim_core::mep::SystemKind;
    use creabim_services::floorheat;
    let s: floorheat::Settings =
        creabim_core::results::settings_of(model, "floorheat").unwrap_or_default();
    let qty = |v: f64, unit: &str| {
        if unit == "pcs" {
            format!("{v:.0}")
        } else {
            metres(v)
        }
    };
    // the drawn pipes' insulation, by tube
    let insulation = tr("Insulation");
    let mut tubes: Vec<(String, String, f64, ElementId)> = vec![];
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        if creabim_core::mep::is_ufh(e) {
            continue;
        }
        let medium = match p.kind() {
            SystemKind::HeatingSupply => s.radiator_supply_c,
            SystemKind::HeatingReturn => s.radiator_return_c,
            _ => continue,
        };
        let Some(t) = s.insulation.tube(p.outer_mm, p.insulation(), medium) else {
            continue;
        };
        let label = if t.code.is_empty() {
            t.name.clone()
        } else {
            format!("{} ({})", t.name, t.code)
        };
        // the thickest made still under what the vyhláška asks: both
        // written (George 2026-12-03: 42 × 25 where 30 mm is asked)
        let size = if t.enough {
            format!("{} mm", t.wall_mm)
        } else {
            format!("{} mm < {:.0} mm", t.wall_mm, t.least_mm)
        };
        match tubes.iter_mut().find(|x| x.0 == label) {
            Some(x) => x.2 += p.length(),
            None => tubes.push((label, size, p.length(), e.id)),
        }
    }
    // the underfloor heating's bill: its insulation tubes (on the pipes
    // to the radiators, transit pipes) go with the others under
    // Insulation (George 2026-12-03), the rest under its own heading
    let bill = floorheat::model_bill(model);
    let is_tube = |item: &str| {
        let up = item.to_uppercase();
        up.starts_with("TUBOLIT") || up.starts_with("ARMACELL") || up.starts_with("MIRELON")
    };
    for l in bill.iter().filter(|l| is_tube(&l.item) && l.unit != "pcs") {
        let label = if l.code.is_empty() {
            l.item.clone()
        } else {
            format!("{} ({})", l.item, l.code)
        };
        match tubes.iter_mut().find(|x| x.0 == label) {
            Some(x) => x.2 += l.quantity,
            None => tubes.push((label, l.size.clone(), l.quantity, l.id)),
        }
    }
    for (name, size, len, id) in tubes {
        rows.push(row(
            id,
            [insulation.clone(), name, size, metres(len), "m".into()],
        ));
    }
    // the heat sources, manifolds and radiators: objects on heating
    let devices = tr("Heating devices");
    let mut objects: Vec<(String, usize, ElementId)> = vec![];
    for e in model.iter() {
        if !matches!(e.kind, ElementKind::Object(_)) {
            continue;
        }
        let on_heating = fixture::connectors(model, e)
            .iter()
            .any(|c| matches!(c.kind, ConnKind::UKP | ConnKind::UKS | ConnKind::CH));
        let family = fixture::family_of(model, e);
        if !on_heating && !family.is_some_and(|f| fixture::is_heating(f) || fixture::is_manifold(f))
        {
            continue;
        }
        // a manifold is in the underfloor heating's bill with its cabinet
        // (George 2026-12-03: it was listed twice)
        if !bill.is_empty() && family.is_some_and(fixture::is_manifold) {
            continue;
        }
        let name = tr(&e.name);
        match objects.iter_mut().find(|x| x.0 == name) {
            Some(x) => x.1 += 1,
            None => objects.push((name, 1, e.id)),
        }
    }
    objects.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, n, id) in objects {
        rows.push(row(
            id,
            [
                devices.clone(),
                name,
                String::new(),
                n.to_string(),
                tr("pcs"),
            ],
        ));
    }
    // the control the plant room's scheme draws (George 2026-12-05):
    // the room thermostat on a Midea unit's HT/COM, the outdoor sensor
    // T4 its outdoor unit holds
    let scheme = crate::heatscheme::scheme(model);
    let control = tr("Heating control");
    if let Some(u) = scheme.source.as_ref().filter(|u| u.kind.is_midea()) {
        rows.push(row(
            u.id,
            [
                control.clone(),
                format!("Priestorový termostat (PT), dodávka stavby, na svorky HT/COM (CN31) jednotky {}", u.pos),
                String::new(),
                "1".into(),
                tr("pcs"),
            ],
        ));
    }
    if let Some(o) = scheme
        .outdoor
        .as_ref()
        .filter(|o| o.kind == creabim_core::catalogue::heat::HeatKind::HpOutdoorMidea)
    {
        rows.push(row(
            o.id,
            [
                control,
                format!("Snímač vonkajšej teploty T4 – súčasť vonkajšej jednotky {} (nedodáva sa samostatne)", o.pos),
                String::new(),
                "1".into(),
                tr("pcs"),
            ],
        ));
    }
    // the underfloor heating as designed
    let ufh = tr("Underfloor heating");
    for l in bill
        .into_iter()
        .filter(|l| !(is_tube(&l.item) && l.unit != "pcs"))
    {
        let name = if l.code.is_empty() {
            l.item
        } else {
            format!("{} ({})", l.item, l.code)
        };
        let unit = if l.unit == "pcs" {
            tr("pcs")
        } else {
            l.unit.to_string()
        };
        rows.push(row(
            l.id,
            [ufh.clone(), name, l.size, qty(l.quantity, l.unit), unit],
        ));
    }
}

/// A circuit's cable as the list names it: "CYKY-J 3x2,5".
fn cable(three_phase: bool, mm2: f64) -> String {
    let s = if mm2.fract().abs() < 1e-9 {
        format!("{mm2:.0}")
    } else {
        format!("{mm2}").replace('.', ",")
    };
    format!("CYKY-J {}x{s}", if three_phase { 5 } else { 3 })
}

/// The electrical take-off: the devices by kind and type, counted; the
/// cables of the circuits by their cross-section with the length; the
/// breakers and the residual current devices by their rating.
pub fn electrical(model: &Model) -> Schedule {
    use creabim_core::electrical as el;
    let mut rows = vec![];
    // (kind, type's name, count, first)
    let mut devices: Vec<(el::DeviceKind, String, usize, ElementId)> = vec![];
    // another trade's devices are in its own bill
    for (e, _, kind) in el::devices(model)
        .into_iter()
        .filter(|d| !el::is_others(model, d.0))
    {
        let name = e
            .of_type
            .as_ref()
            .and_then(|r| model.get(r.id))
            .map_or(e.name.clone(), |t| t.name.clone());
        match devices.iter_mut().find(|d| d.0 == kind && d.1 == name) {
            Some(d) => d.2 += 1,
            None => devices.push((kind, name, 1, e.id)),
        }
    }
    devices.sort_by_key(|d| d.0 as u8);
    for (kind, name, n, id) in devices {
        rows.push(row(
            id,
            [
                tr(kind.label()),
                name,
                String::new(),
                n.to_string(),
                tr("pcs"),
            ],
        ));
    }
    // (cable, length, first circuit)
    let mut cables: Vec<(String, f64, ElementId)> = vec![];
    for (e, c) in el::circuits(model) {
        if let Some(mm2) = c.cable_mm2 {
            let name = cable(c.three_phase, mm2);
            let length = c
                .length
                .unwrap_or_else(|| creabim_services::circuits::measured_length(model, c));
            match cables.iter_mut().find(|x| x.0 == name) {
                Some(x) => x.1 += length,
                None => cables.push((name, length, e.id)),
            }
        }
    }
    // the boards' enclosures and gear (George 2026-12-17): the main
    // switch, a breaker per circuit, with residual current protection
    // where the circuit has an RCD, the widths of the reference range
    use creabim_core::boardbox;
    // (what, rating, count, first board)
    let mut gear: Vec<(String, String, u32, ElementId)> = vec![];
    let mut add = |what: String, rating: String, n: u32, id: ElementId| match gear
        .iter_mut()
        .find(|g| g.0 == what && g.1 == rating)
    {
        Some(g) => g.2 += n,
        None => gear.push((what, rating, n, id)),
    };
    let boards: Vec<&creabim_core::Element> = model
        .iter()
        .filter(|e| boardbox::is_board(model, e) && !el::is_others(model, e))
        .collect();
    for b in &boards {
        if let Some(x) = boardbox::fitted(model, b) {
            add(
                format!(
                    "{}, {}",
                    tr("Distribution board enclosure"),
                    tr(x.mounting.label()).to_lowercase()
                ),
                format!("{}×12 mod., IP30", x.rows),
                1,
                b.id,
            );
        }
    }
    for board in boards
        .iter()
        .map(|b| Some(b.id))
        .chain(std::iter::once(None))
    {
        for l in boardbox::gear(model, board) {
            let poles = match l.gear {
                boardbox::Gear::MainSwitch { poles } | boardbox::Gear::Breaker { poles } => {
                    format!(" {poles}P")
                }
                boardbox::Gear::Rcbo => " 1+N".into(),
                boardbox::Gear::Rcd4 => " 4P".into(),
            };
            add(
                tr(l.gear.label()),
                format!("{}{poles}", l.rating),
                l.count,
                board.unwrap_or_default(),
            );
        }
    }
    // the protective bonding (George 2026-12-18): the main earthing
    // terminals, the foundation earth electrode's leads, the conductors
    // by cross-section and a clamp on each pipe bonded
    {
        use creabim_services::bonding as bd;
        let terminals = bd::terminals(model);
        if let Some(t) = terminals.first() {
            add(
                tr("Main earthing terminal"),
                "10× 2,5–95 mm², 1× FeZn 30×4".into(),
                terminals.len() as u32,
                t.id,
            );
        }
        let bonds = bd::all(model);
        let mut conductors: Vec<(String, f64, ElementId)> = vec![];
        let mut clamps = 0u32;
        for b in &bonds {
            let name = format!("{} mm²", b.conductor());
            match conductors.iter_mut().find(|c| c.0 == name) {
                Some(c) => c.1 += b.length(),
                None => conductors.push((name, b.length(), b.target)),
            }
            if b.what != "PE" {
                clamps += 1;
            }
        }
        for (name, length, id) in conductors {
            cables.push((name, length, id));
        }
        // the feeder from the meter pillar, as written with the circuits
        if let Some(f) = creabim_services::feeder::of_model(model) {
            cables.push((
                format!("{} ({})", f.cable(), tr("feeder from the meter pillar")),
                f.length,
                f.board_id,
            ));
            if f.hdo {
                cables.push((
                    format!(
                        "{} ({})",
                        creabim_services::feeder::HDO_CABLE,
                        tr("HDO control cable")
                    ),
                    f.length,
                    f.board_id,
                ));
            }
        }
        if let Some(t) = terminals.first() {
            cables.push((
                format!("{} FeZn 30×3,5", tr("Foundation earth electrode lead")),
                bd::EARTH_LEAD_M * terminals.len() as f64,
                t.id,
            ));
        }
        if clamps > 0 {
            add(
                tr("Earthing clamp on a pipe"),
                String::new(),
                clamps,
                bonds[0].target,
            );
        }
    }
    for (name, length, id) in cables {
        rows.push(row(
            id,
            [tr("Cable"), name, String::new(), metres(length), "m".into()],
        ));
    }
    for (what, rating, n, id) in gear {
        rows.push(row(
            id,
            [what, String::new(), rating, n.to_string(), tr("pcs")],
        ));
    }
    let listed = rows.len();
    Schedule {
        category: ScheduleCategory::ElectricalList,
        columns: columns("Kind"),
        rows,
        totals: vec![],
        listed,
        above_totals: vec![],
    }
}

/// The take-off VZT – recuperation: the units, boxes, ducts and
/// terminals of the ventilation with heat recovery as the model has
/// them, priced from the catalogue (without VAT, the VAT under it).
pub fn recuperation(model: &Model) -> Schedule {
    let bill = creabim_services::recuperation::bill(model);
    let money = |v: f64| format!("{v:.2}").replace('.', ",");
    let qty = |v: f64| {
        if v.fract() == 0.0 {
            format!("{v:.0}")
        } else {
            format!("{v:.1}").replace('.', ",")
        }
    };
    let rows: Vec<Row> = bill
        .lines
        .iter()
        .map(|l| Row {
            id: ElementId::NIL,
            cells: vec![
                l.group.to_string(),
                l.name.clone(),
                qty(l.qty),
                l.unit.clone(),
                l.price.map_or_else(|| tr("on request"), money),
                l.total().map_or(String::new(), money),
            ],
            group: false,
        })
        .collect();
    let listed = rows.len();
    let mut rows = rows;
    let cat = creabim_services::recuperation::catalogue();
    for (what, v) in [
        (tr("Without VAT"), bill.net),
        (format!("{} {:.0} %", tr("VAT"), cat.vat * 100.0), bill.vat),
    ] {
        rows.push(Row {
            id: ElementId::NIL,
            cells: vec![
                what,
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                money(v),
            ],
            group: true,
        });
    }
    Schedule {
        category: ScheduleCategory::VentilationHrv,
        columns: vec![
            col("Group", 30.0, false),
            col("Item", 116.0, false),
            col("Qty", 16.0, true),
            col("Unit of measure", 10.0, false),
            col("€/unit", 18.0, true),
            col("€", 22.0, true),
        ],
        rows,
        totals: vec![
            tr("with VAT"),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            money(bill.gross),
        ],
        listed,
        above_totals: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::mep::Pipe;
    use creabim_core::{Document, Element, Transaction};
    use glam::DVec3;

    #[test]
    fn pipes_of_one_system_type_and_size_add_up_to_one_row() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        assert!(pipes(doc.model(), None).rows.is_empty());
        let mut tx = Transaction::new("pipes");
        for (system, len) in [("TV", 2.0), ("SV", 1.5), ("SV", 2.5)] {
            tx = tx.insert(Element::new(
                "Pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: system.into(),
                    start: DVec3::ZERO,
                    end: DVec3::X * len,
                    pipe_type: "HERZ".into(),
                    nominal_mm: 16.0,
                    outer_mm: 20.0,
                    inner_mm: 16.0,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            ));
        }
        doc.commit(tx).unwrap();
        let s = pipes(doc.model(), None);
        let pipe_rows: Vec<&Row> = s
            .rows
            .iter()
            .filter(|r| r.cells[1].contains("PipeFix (") && r.cells[4] == "m")
            .collect();
        assert_eq!(pipe_rows.len(), 2);
        // cold water first, its two pipes together, the trade's code before
        assert!(pipe_rows[0].cells[0].starts_with("ZTI · SV"));
        assert_eq!(pipe_rows[0].cells[3], "4,0");
        assert_eq!(pipe_rows[1].cells[3], "2,0");
        // where three meet a fitting, and their insulation by its system
        // (George 2026-12-03: the water's list had neither)
        assert!(s.rows.iter().any(|r| r.cells[4] == tr("pcs")));
        assert!(s
            .rows
            .iter()
            .any(|r| r.cells[0].ends_with(&tr("Insulation"))));
        // one trade's list leaves the others' pipes out
        use creabim_core::viewmodes::Trade;
        let zti = pipes(doc.model(), Some(Trade::Plumbing));
        assert_eq!(zti.rows.len(), s.rows.len());
        assert!(pipes(doc.model(), Some(Trade::Heating)).rows.is_empty());
        assert!(gas(doc.model()).rows.is_empty());
        // through the schedules' door too
        let by = crate::schedule::schedule(doc.model(), ScheduleCategory::PipeList);
        assert_eq!(by.rows.len(), s.rows.len());
    }

    /// A duct of `system` and `kind` from `a` to `b`, Ø `d` mm.
    fn duct(level: ElementId, system: &str, kind: &str, a: DVec3, b: DVec3, d: f64) -> Element {
        let gp = kind == "GP";
        Element::new(
            "Duct",
            ElementKind::Pipe(Pipe {
                level,
                system: system.into(),
                start: a,
                end: b,
                pipe_type: kind.into(),
                nominal_mm: d,
                outer_mm: if gp { 90.0 } else { d + 1.0 },
                inner_mm: d,
                height_mm: None,
                insulation_mm: if gp { 0.0 } else { 30.0 },
                insulation_set: true,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            }),
        )
    }

    #[test]
    fn the_ventilation_bills_its_spiro_as_sold_and_bends_its_hoses() {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let (z, o) = (2.5 * DVec3::Z, DVec3::new(20.0, 20.0, 0.0));
        let p = |x: f64, y: f64| o + z + DVec3::new(x, y, 0.0);
        // an exhaust Spiro Ø125: 2,5 m straight on (two pieces), a
        // square turn, 1 m on; out past the fan as the exhaust to
        // outdoors Ø125 turning up
        let mut tx = Transaction::new("ducts");
        for (sys, a, b) in [
            ("VZO", p(0.0, 0.0), p(1.5, 0.0)),
            ("VZO", p(1.5, 0.0), p(2.5, 0.0)),
            ("VZO", p(2.5, 0.0), p(2.5, 1.0)),
            ("VZE", p(2.5, 1.0), p(2.5, 1.0) + DVec3::Z),
        ] {
            tx = tx.insert(duct(level, sys, "VZK", a, b, 125.0));
        }
        // a radial hose turning twice, drawn in three pieces
        for (a, b) in [
            (p(0.0, 5.0), p(2.0, 5.0)),
            (p(2.0, 5.0), p(2.0, 7.0)),
            (p(2.0, 7.0), p(4.0, 7.0)),
        ] {
            tx = tx.insert(duct(level, "VZO", "GP", a, b, 75.0));
        }
        doc.commit(tx).unwrap();
        let s = pipes(
            doc.model(),
            Some(creabim_core::viewmodes::Trade::Ventilation),
        );
        let qty = |item: &str| {
            s.rows
                .iter()
                .filter(|r| r.cells[1] == item)
                .map(|r| r.cells[3].clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            qty("Potrubie Spiro Ø125 (pozink, STN EN 1506), bez tvaroviek"),
            ["3,5", "1,0"]
        );
        // the bend where the run turns, and the one where the exhaust
        // goes on out to the outdoors, each once
        assert_eq!(qty("Spiro koleno 90° Ø125"), ["2"]);
        // 2,5 m in 1 m pieces, 1 m in one
        assert_eq!(qty("Spiro spojka na potrubie Ø125"), ["2"]);
        // the hose bends: no elbow, no cross of its own
        assert!(
            s.rows.iter().all(|r| !r.cells[1].contains("PE-HD")),
            "{:?}",
            s.rows
        );
        assert_eq!(
            qty("VZT flexibilné PE potrubie ATREA GP (radiálny rozvod)"),
            ["6,0"]
        );
        // the Spiro's mat by its area: π·(0,126 + 0,06)·4,5 m
        let ins: Vec<&Row> = s.rows.iter().filter(|r| r.cells[4] == "m²").collect();
        assert_eq!(ins.len(), 1);
        assert_eq!(ins[0].cells[3], "2,6");
    }

    #[test]
    fn a_cable_is_named_by_its_wires_and_cross_section() {
        assert_eq!(cable(false, 2.5), "CYKY-J 3x2,5");
        assert_eq!(cable(true, 4.0), "CYKY-J 5x4");
        let m = creabim_core::sample::sample_house();
        // no devices, no rows; the table still has its columns
        let s = electrical(&m);
        assert_eq!(s.columns.len(), 5);
        assert_eq!(s.listed, s.rows.len());
    }
}

/// The heaters standing in the model, KORADO radiators and towel
/// radiators by size, with their output at 75/65/20 °C, and under them
/// the fittings each is connected with, by order code, counted.
pub fn heaters(model: &Model) -> Schedule {
    use creabim_core::catalogue::radiators::{cm, Heater};
    let mut by_size: Vec<(Heater, Vec<ElementId>)> = vec![];
    for e in model.iter() {
        if !matches!(e.kind, ElementKind::Object(_)) {
            continue;
        }
        let Some(h) = creabim_core::objects::type_of(model, e)
            .and_then(|t| t.catalogue.as_deref())
            .and_then(Heater::of_key)
        else {
            continue;
        };
        match by_size.iter_mut().find(|x| x.0 == h) {
            Some(x) => x.1.push(e.id),
            None => by_size.push((h, vec![e.id])),
        }
    }
    by_size.sort_by_key(|x| x.0.label());
    let mut rows = vec![];
    let mut fittings: Vec<(String, String, usize)> = vec![];
    for (h, ids) in &by_size {
        let what = match h {
            Heater::Panel(p) => format!(
                "{} {} {} × {} cm, typ {}",
                p.range().maker,
                p.range().name,
                cm(p.height),
                cm(p.length),
                p.kind.number()
            ),
            Heater::Towel(t) => format!(
                "{} {} {} × {} cm",
                t.range().maker,
                t.range().name,
                cm(t.height),
                cm(t.length)
            ),
        };
        let n = h
            .exponent()
            .map_or_else(String::new, |n| format!("{n:.4}").replace('.', ","));
        rows.push(Row {
            id: ids[0],
            cells: vec![
                h.label(),
                h.code().unwrap_or_default(),
                what,
                format!("{:.0}", h.nominal_w()),
                n,
                ids.len().to_string(),
                tr("pcs"),
            ],
            group: false,
        });
        for (code, name) in h.fittings() {
            match fittings.iter_mut().find(|f| f.0 == code) {
                Some(f) => f.2 += ids.len(),
                None => fittings.push((code, name, ids.len())),
            }
        }
    }
    let listed = rows.len();
    if !fittings.is_empty() {
        rows.push(Row {
            id: ElementId::NIL,
            cells: vec![
                tr("Fittings"),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ],
            group: true,
        });
    }
    for (code, name, n) in fittings {
        rows.push(Row {
            id: ElementId::NIL,
            cells: vec![
                String::new(),
                code,
                name,
                String::new(),
                String::new(),
                n.to_string(),
                tr("pcs"),
            ],
            group: false,
        });
    }
    Schedule {
        category: ScheduleCategory::HeaterList,
        columns: vec![
            col("Mark", 24.0, false),
            col("Code", 30.0, false),
            col("Item", 84.0, false),
            col("Qn 75/65/20 W", 20.0, true),
            col("n", 14.0, true),
            col("Qty", 12.0, true),
            col("Unit of measure", 10.0, false),
        ],
        rows,
        totals: vec![],
        listed,
        above_totals: vec![],
    }
}

#[cfg(test)]
mod heater_tests {
    use super::*;

    #[test]
    fn heaters_are_listed_with_their_fittings() {
        use creabim_core::catalogue::radiators::{Panel, PanelKind};
        use creabim_core::catalogue::towels::TowelRail;
        let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let p = Panel {
            kind: PanelKind::K22,
            height: 600,
            length: 1000,
            range: 0,
        };
        let t = TowelRail {
            height: 1220,
            length: 600,
            range: 0,
        };
        for (c, x) in [(p.object(), 1.0), (p.object(), 3.0), (t.object(), 5.0)] {
            let (tx, _) =
                creabim_core::objects::place(doc.model(), &c, level, glam::DVec2::new(x, 1.0), 0.0);
            doc.commit(tx).unwrap();
        }
        let s = heaters(doc.model());
        assert_eq!(s.listed, 2);
        let cell = |code: &str| {
            s.rows
                .iter()
                .find(|r| r.cells[1] == code)
                .map(|r| r.cells[5].clone())
        };
        assert_eq!(cell("KLC-122060-00M10").as_deref(), Some("1"));
        assert_eq!(cell("0530-50.000").as_deref(), Some("2"));
        assert_eq!(cell("6000-09.500").as_deref(), Some("2"));
        assert_eq!(cell("Z-D040").as_deref(), Some("1"));
        assert_eq!(cell("Z-KT7R-0500-10").as_deref(), Some("1"));
        let radik = s
            .rows
            .iter()
            .find(|r| r.cells[0] == "RADIK VK 22-60×100 cm")
            .unwrap();
        assert_eq!(radik.cells[3], "1679");
    }
}
